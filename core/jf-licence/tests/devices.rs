//! Format 2 lists, the Pro server's signed answers and the check's rules for expiry, device limits
//! and sign-outs (ADR-0043), with key pairs made in the test and the fixed test seeds of the golden
//! vectors (never release keys). The golden vectors (`tests/contract/pro-server.json`) are shared
//! with the controller's tests (Node) and the Worker's (workerd).

use std::path::Path;

use ed25519_dalek::Signer;
use jf_licence::check::{self, CodeState, DAY_MS, EntryError, Fetched, GRACE_MS, Kept, Plan, Problem};
use jf_licence::codes::{Code, CodeHash, CodeLock, CodeProof};
use jf_licence::list::{self, EntryV2, List, ListError, Standing};
use jf_licence::server::{self, Answer, AnswerError, AnswerOut, Device, Expected, Kind, Verdict};

/// The list's TEST SEED (the golden vectors' of ADR-0032 too), never a release key.
const TEST_SEED: [u8; 32] = [7; 32];
const TEST_KEY_ID: u8 = 3;
/// The Pro server's TEST SEED, never a release key: the Worker's tests sign with it.
const SERVER_SEED: [u8; 32] = [5; 32];
const SERVER_KEY_ID: u8 = 1;

const T0: i64 = 1_796_688_000_000; // 2026-12-08T00:00:00Z
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";
const DEVICE: &str = "0123456789abcdef0123456789abcdef";

fn code(text: &str) -> Code {
    Code::parse(text).unwrap()
}

/// A format 2 entry for `code` with the lock its proof gives.
fn entry(code: &Code) -> EntryV2 {
    EntryV2 {
        hash: code.hash().to_hex(),
        lock: Some(code.proof().lock().to_hex()),
        added: "2026-12-07".into(),
        ..EntryV2::default()
    }
}

/// A verified format 2 list of `codes`.
fn list_v2(updated_ms: i64, check_at_launch: bool, codes: &[EntryV2]) -> List {
    let file = list::sign_v2(
        &list::payload_v2(1, updated_ms, check_at_launch, codes),
        &TEST_SEED,
        TEST_KEY_ID,
    );
    list::verify(
        file.as_bytes(),
        &[jf_licence::public_key(&TEST_SEED, TEST_KEY_ID)],
    )
    .unwrap()
}

fn with_field(file: &str, field: &str, value: serde_json::Value) -> String {
    let mut json: serde_json::Value = serde_json::from_str(file).unwrap();
    json[field] = value;
    json.to_string()
}

// ---- format 2 ---------------------------------------------------------------------------------

#[test]
fn a_format_2_list_carries_expiry_limits_removals_and_locks() {
    let (secret, public) = jf_licence::generate_keypair_with_id(1);
    let (a, b, c) = (Code::generate(), Code::generate(), Code::generate());
    let entries = vec![
        EntryV2 {
            expires_ms: Some(T0 + 30 * DAY_MS),
            devices: Some(3),
            note: Some(list::seal_note(&secret, &a.hash().to_hex(), "Kim", [1; 12])),
            code: Some(list::seal_code(&secret, &a.hash().to_hex(), a.as_str(), [2; 12])),
            ..entry(&a)
        },
        entry(&b),
        EntryV2 {
            removed: Some("2026-12-09".into()),
            ..entry(&c)
        },
    ];
    let text = list::sign_v2(&list::payload_v2(4, T0, true, &entries), &secret, 1);
    let list = list::verify(text.as_bytes(), &[public]).unwrap();
    assert_eq!((list.format, list.version, list.updated_ms), (2, 4, T0));
    assert_eq!(list.len(), 2, "a removed entry is not counted");
    let first = list.entry(&a.hash()).unwrap();
    assert_eq!(first.expires_ms, Some(T0 + 30 * DAY_MS));
    assert_eq!(first.devices, Some(3));
    assert_eq!(first.lock, Some(a.proof().lock()));
    assert!(!first.removed);
    assert_eq!(list.entry(&b.hash()).unwrap().devices, None, "no limit");
    assert!(list.entry(&c.hash()).unwrap().removed);
    assert!(!list.contains(&c.hash()) && list.contains(&a.hash()));
    // What the list says at a moment: working until the expiry, then expired.
    assert_eq!(
        list.standing(&a.hash(), T0),
        Standing::Listed {
            expires_ms: Some(T0 + 30 * DAY_MS)
        }
    );
    assert_eq!(
        list.standing(&a.hash(), T0 + 30 * DAY_MS),
        Standing::Expired {
            expires_ms: T0 + 30 * DAY_MS
        }
    );
    assert_eq!(
        list.standing(&b.hash(), T0 + 10_000 * DAY_MS),
        Standing::Listed { expires_ms: None }
    );
    assert_eq!(list.standing(&c.hash(), T0), Standing::NotListed);
    assert_eq!(list.standing(&Code::generate().hash(), T0), Standing::NotListed);
    // The payload keeps the controller's field order, and nothing it leaves out.
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["format"], 2);
    let payload = json["payload"].as_str().unwrap();
    assert!(payload.starts_with("{\"version\":4,\"updated_ms\":"), "{payload}");
    assert!(payload.contains(&format!(
        "{{\"hash\":\"{}\",\"lock\":\"{}\",\"added\":\"2026-12-07\",\"expires_ms\":",
        a.hash().to_hex(),
        a.proof().lock().to_hex()
    )));
    assert!(!payload.contains(a.as_str()), "the code is only sealed");
    assert!(!payload.contains("null"));
}

#[test]
fn every_format_2_error_and_the_domains_of_the_two_formats() {
    let (secret, public) = jf_licence::generate_keypair_with_id(1);
    let a = Code::generate();
    let keys = [public];
    let check = |text: &str| list::verify(text.as_bytes(), &keys).map(|_| ());
    let payload = list::payload_v2(1, T0, true, &[entry(&a)]);
    assert_eq!(check(&list::sign_v2(&payload, &secret, 1)), Ok(()));
    // A format 2 payload signed in format 1's domain, labelled either way, never verifies.
    let in_v1 = list::sign(&payload, &secret, 1);
    assert!(
        check(&in_v1).is_ok(),
        "format 1 reads a format 2 payload's hashes"
    );
    assert_eq!(
        check(&with_field(&in_v1, "format", 2.into())),
        Err(ListError::BadSignature)
    );
    let in_v2 = list::sign_v2(&payload, &secret, 1);
    assert_eq!(
        check(&with_field(&in_v2, "format", 1.into())),
        Err(ListError::BadSignature)
    );
    // Odd entries.
    let signed = |payload: &str| list::sign_v2(payload, &secret, 1);
    let hash = a.hash().to_hex();
    for (bad, what) in [
        (
            format!("{{\"hash\":\"{hash}\",\"lock\":\"xyz\"}}"),
            "a lock that is not hex",
        ),
        (format!("{{\"hash\":\"{hash}\",\"devices\":0}}"), "a limit of 0"),
        (
            format!("{{\"hash\":\"{hash}\",\"devices\":1001}}"),
            "a limit over 1000",
        ),
        (
            format!("{{\"hash\":\"{hash}\",\"devices\":-1}}"),
            "a negative limit",
        ),
        (
            format!("{{\"hash\":\"{hash}\",\"expires_ms\":\"soon\"}}"),
            "an expiry that is not a number",
        ),
        (
            format!("{{\"hash\":\"{hash}\"}},{{\"hash\":\"{hash}\"}}"),
            "a hash twice",
        ),
    ] {
        let payload =
            format!("{{\"version\":1,\"updated_ms\":0,\"check_at_launch\":true,\"codes\":[{bad}]}}");
        assert!(
            matches!(check(&signed(&payload)), Err(ListError::Malformed(_))),
            "{what}"
        );
    }
    // Fields this build doesn't know are left alone.
    let payload = format!(
        "{{\"version\":1,\"updated_ms\":0,\"check_at_launch\":true,\"future\":1,\"codes\":[{{\"hash\":\"{hash}\",\"colour\":\"teal\"}}]}}"
    );
    assert_eq!(check(&signed(&payload)), Ok(()));
}

#[test]
fn sealed_codes_open_only_with_the_code_key_and_their_entry() {
    let (secret, _) = jf_licence::generate_keypair_with_id(1);
    let (other, _) = jf_licence::generate_keypair_with_id(1);
    let a = Code::generate();
    let hash = a.hash().to_hex();
    let sealed = list::seal_code(&secret, &hash, a.as_str(), [3; 12]);
    assert_eq!(
        list::open_code(&secret, &hash, &sealed).as_deref(),
        Some(a.as_str())
    );
    assert_eq!(list::open_code(&other, &hash, &sealed), None, "another key");
    assert_eq!(
        list::open_code(&secret, &Code::generate().hash().to_hex(), &sealed),
        None
    );
    // A note can't open as a code, nor a code as a note.
    assert_eq!(list::open_note(&secret, &hash, &sealed), None);
    let note = list::seal_note(&secret, &hash, "Kim", [3; 12]);
    assert_eq!(list::open_code(&secret, &hash, &note), None);
    assert_ne!(list::code_key(&secret), list::note_key(&secret));
}

// ---- the server's answers -------------------------------------------------------------------

fn server_keys() -> Vec<jf_licence::PublicKey> {
    vec![jf_licence::public_key(&SERVER_SEED, SERVER_KEY_ID)]
}

fn answer_out(nonce: &str, code: &Code, verdict: Verdict) -> AnswerOut {
    AnswerOut {
        nonce: nonce.into(),
        hash: code.hash().to_hex(),
        device: DEVICE.into(),
        at_ms: T0,
        verdict,
        devices: 1,
        limit: Some(3),
        expires_ms: None,
        check_at_launch: true,
        list_ms: T0,
    }
}

fn verify(file: &str, nonce: &str, code: &Code) -> Result<Answer, AnswerError> {
    server::verify_answer(
        file.as_bytes(),
        &server_keys(),
        &Expected {
            nonce,
            hash: &code.hash().to_hex(),
            device: DEVICE,
        },
    )
}

#[test]
fn a_signed_answer_verifies_only_for_its_own_request() {
    let mine = code(CODE);
    let nonce = server::new_nonce();
    let file = server::sign_answer(
        &answer_out(&nonce, &mine, Verdict::Active),
        &SERVER_SEED,
        SERVER_KEY_ID,
    );
    let answer = verify(&file, &nonce, &mine).unwrap();
    assert_eq!(answer.verdict, Verdict::Active);
    assert_eq!((answer.devices, answer.limit, answer.list_ms), (1, Some(3), T0));
    // Another nonce, another code, another device: an answer to someone else's request.
    assert_eq!(
        verify(&file, &server::new_nonce(), &mine),
        Err(AnswerError::NotOurs)
    );
    assert_eq!(
        verify(&file, &nonce, &Code::generate()),
        Err(AnswerError::NotOurs)
    );
    assert_eq!(
        server::verify_answer(
            file.as_bytes(),
            &server_keys(),
            &Expected {
                nonce: &nonce,
                hash: &mine.hash().to_hex(),
                device: "ffffffffffffffffffffffffffffffff",
            },
        ),
        Err(AnswerError::NotOurs)
    );
    // A changed verdict, another key, unknown keys, odd files.
    let json: serde_json::Value = serde_json::from_str(&file).unwrap();
    let forged = json["payload"]
        .as_str()
        .unwrap()
        .replace("\"active\"", "\"signed_out\"");
    assert_eq!(
        verify(&with_field(&file, "payload", forged.into()), &nonce, &mine),
        Err(AnswerError::BadSignature)
    );
    let (other, _) = jf_licence::generate_keypair_with_id(SERVER_KEY_ID);
    let by_other = server::sign_answer(&answer_out(&nonce, &mine, Verdict::Active), &other, SERVER_KEY_ID);
    assert_eq!(verify(&by_other, &nonce, &mine), Err(AnswerError::BadSignature));
    assert_eq!(
        verify(&with_field(&file, "key_id", 9.into()), &nonce, &mine),
        Err(AnswerError::UnknownKey)
    );
    for (bad, what) in [
        ("".to_owned(), "empty"),
        (with_field(&file, "format", 2.into()), "another format"),
        (with_field(&file, "signature", "abc".into()), "a short signature"),
        (with_field(&file, "key_id", 300.into()), "a key id over 255"),
    ] {
        assert!(
            matches!(verify(&bad, &nonce, &mine), Err(AnswerError::Malformed(_))),
            "{what}"
        );
    }
    // The list's key can't speak for the server, nor an admin request's signature for an answer.
    let by_list_key = server::sign_answer(
        &answer_out(&nonce, &mine, Verdict::Active),
        &TEST_SEED,
        SERVER_KEY_ID,
    );
    assert_eq!(
        verify(&by_list_key, &nonce, &mine),
        Err(AnswerError::BadSignature)
    );
    let payload = json["payload"].as_str().unwrap();
    let admin: serde_json::Value =
        serde_json::from_str(&server::sign_admin(payload, &SERVER_SEED, SERVER_KEY_ID)).unwrap();
    assert_eq!(
        verify(
            &with_field(&file, "signature", admin["signature"].clone()),
            &nonce,
            &mine
        ),
        Err(AnswerError::BadSignature),
        "the admin domain is not the answers'"
    );
    // An answer signed in the admin domain directly is refused too.
    let mut message = server::ADMIN_CONTEXT.to_vec();
    message.extend_from_slice(payload.as_bytes());
    let signature = ed25519_dalek::SigningKey::from_bytes(&SERVER_SEED).sign(&message);
    let hex: String = signature.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        verify(&with_field(&file, "signature", hex.into()), &nonce, &mine),
        Err(AnswerError::BadSignature)
    );
}

#[test]
fn a_request_carries_the_hash_and_proof_never_the_code() {
    let mine = code(CODE);
    let device = Device {
        platform: "macos".into(),
        os: "macOS 15.2".into(),
        model: "Mac14,2".into(),
        app: "0.1.1".into(),
    };
    let body = server::request_body(
        &mine.hash(),
        &mine.proof(),
        DEVICE,
        "aa".repeat(16).as_str(),
        &device,
    );
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["hash"], mine.hash().to_hex());
    assert_eq!(json["proof"], mine.proof().to_hex());
    assert_eq!(json["device"], DEVICE);
    assert_eq!(json["platform"], "macos");
    assert!(!body.contains(mine.as_str()) && !body.contains("0CBND"), "{body}");
    assert_eq!(
        server::endpoint("https://p.example/", Kind::Leave),
        "https://p.example/v1/leave"
    );
}

// ---- the rules: expiry ----------------------------------------------------------------------

fn state(kept: &Kept, at: i64) -> CodeState {
    check::status(kept, at, false).unwrap().state
}

#[test]
fn a_code_stops_at_its_expiry_and_the_grace_period_never_runs_past_it() {
    let mine = code(CODE);
    let expires = T0 + 5 * DAY_MS;
    let listed = list_v2(
        T0,
        true,
        &[EntryV2 {
            expires_ms: Some(expires),
            ..entry(&mine)
        }],
    );
    let mut kept = Kept::default();
    check::enter(&mut kept, &mine, Fetched::List(&listed), T0).unwrap();
    let status = check::status(&kept, T0, false).unwrap();
    assert_eq!((status.state, status.expires_ms), (CodeState::On, Some(expires)));
    assert!(!status.signed_in, "a list alone signs nothing in");
    assert_eq!(
        check::next_wake(&kept, T0),
        Some(expires),
        "the status changes then"
    );
    // Offline a day later: the grace period ends at the expiry, not 14 days on.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Failed(Problem::Offline),
        T0 + DAY_MS,
    );
    let status = check::status(&kept, T0 + DAY_MS, false).unwrap();
    assert_eq!(
        (status.state, status.until_ms),
        (CodeState::Unchecked, Some(expires))
    );
    assert_eq!(state(&kept, expires), CodeState::Expired);
    assert!(!check::status(&kept, expires, false).unwrap().active);
    // An expired code is still checked, so an extension brings it back.
    assert_eq!(check::at_launch(&kept, expires + 1), Plan::Check);
    assert_eq!(
        check::status(&kept, expires, true).unwrap().state,
        CodeState::Checking
    );
    let extended = list_v2(
        T0 + 1,
        true,
        &[EntryV2 {
            expires_ms: Some(T0 + 50 * DAY_MS),
            ..entry(&mine)
        }],
    );
    check::apply(&mut kept, Plan::Check, Fetched::List(&extended), expires + 1);
    assert_eq!(state(&kept, expires + 1), CodeState::On);
    // The owner removes the expiry.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&list_v2(T0 + 2, true, &[entry(&mine)])),
        expires + 2,
    );
    assert_eq!(
        check::status(&kept, T0 + 1000 * DAY_MS, false)
            .unwrap()
            .expires_ms,
        None
    );
    // Enter Code refuses an expired code.
    let mut fresh = Kept::default();
    assert_eq!(
        check::enter(&mut fresh, &mine, Fetched::List(&listed), expires),
        Err(EntryError::Expired)
    );
    assert_eq!(fresh.code, None);
}

#[test]
fn with_the_switch_off_a_code_still_expires_and_the_daily_read_learns_its_expiry() {
    let mine = code(CODE);
    let mut kept = Kept::default();
    check::enter(
        &mut kept,
        &mine,
        Fetched::List(&list_v2(T0, false, &[entry(&mine)])),
        T0,
    )
    .unwrap();
    assert!(!kept.check_at_launch);
    // The owner sets an expiry; the daily read sees it, and nothing else.
    let expires = T0 + 3 * DAY_MS;
    let with_expiry = list_v2(
        T0 + 1,
        false,
        &[EntryV2 {
            expires_ms: Some(expires),
            ..entry(&mine)
        }],
    );
    assert_eq!(check::at_launch(&kept, T0 + DAY_MS), Plan::ReadSwitch);
    assert_eq!(
        check::apply(
            &mut kept,
            Plan::ReadSwitch,
            Fetched::List(&with_expiry),
            T0 + DAY_MS
        ),
        Plan::Nothing
    );
    assert_eq!(state(&kept, T0 + DAY_MS), CodeState::On);
    assert_eq!(
        state(&kept, expires),
        CodeState::Expired,
        "off doesn't keep it on"
    );
    // A removal read while the switch is off revokes nothing and keeps the expiry known.
    check::apply(
        &mut kept,
        Plan::ReadSwitch,
        Fetched::List(&list_v2(T0 + 2, false, &[])),
        T0 + 2 * DAY_MS,
    );
    assert_eq!(state(&kept, T0 + 2 * DAY_MS), CodeState::On);
    assert_eq!(kept.code.as_ref().unwrap().expires_ms, Some(expires));
}

// ---- the rules: the server ------------------------------------------------------------------

fn answer(verdict: Verdict, list_ms: i64, check_at_launch: bool) -> Answer {
    Answer {
        key: jf_licence::public_key(&SERVER_SEED, SERVER_KEY_ID),
        verdict,
        devices: 3,
        limit: Some(3),
        expires_ms: None,
        check_at_launch,
        list_ms,
        at_ms: T0,
    }
}

#[test]
fn the_server_signs_a_device_in_and_refuses_a_full_code() {
    let mine = code(CODE);
    let mut kept = Kept::default();
    let id = check::device_id(&mut kept);
    assert!(server::is_hex_id(&id, server::DEVICE_ID_BYTES));
    assert_eq!(check::device_id(&mut kept), id, "one id per install");
    // Full: refused, and nothing kept.
    assert_eq!(
        check::enter(
            &mut kept,
            &mine,
            Fetched::Server(&answer(Verdict::Limit, T0, true)),
            T0
        ),
        Err(EntryError::Limit)
    );
    assert_eq!(
        check::enter(
            &mut kept,
            &mine,
            Fetched::Server(&answer(Verdict::Expired, T0, true)),
            T0
        ),
        Err(EntryError::Expired)
    );
    assert_eq!(
        check::enter(
            &mut kept,
            &mine,
            Fetched::Server(&answer(Verdict::NotListed, T0, true)),
            T0
        ),
        Err(EntryError::NotListed)
    );
    assert_eq!(
        check::enter(
            &mut kept,
            &mine,
            Fetched::Server(&answer(Verdict::Unknown, T0, true)),
            T0
        ),
        Err(EntryError::Unavailable),
        "not an answer to Enter Code"
    );
    assert_eq!(kept.code, None);
    // Signed in.
    let signed_in = Answer {
        expires_ms: Some(T0 + 9 * DAY_MS),
        devices: 2,
        ..answer(Verdict::Active, T0, true)
    };
    check::enter(&mut kept, &mine, Fetched::Server(&signed_in), T0).unwrap();
    let status = check::status(&kept, T0, false).unwrap();
    assert_eq!(status.state, CodeState::On);
    assert!(status.signed_in && status.active);
    assert_eq!(status.expires_ms, Some(T0 + 9 * DAY_MS));
    let code = kept.code.clone().unwrap();
    assert_eq!(
        CodeProof::from_hex(code.proof.as_deref().unwrap()),
        Some(mine.proof())
    );
    assert!(!serde_json::to_string(&kept).unwrap().contains(mine.as_str()));
    // Remove Code keeps the install's id.
    check::remove(&mut kept);
    assert_eq!(kept.device_id.as_deref(), Some(id.as_str()));
}

#[test]
fn a_device_the_owner_signed_out_loses_pro_at_its_next_check_and_stops_asking() {
    let mine = code(CODE);
    let mut kept = Kept::default();
    check::enter(
        &mut kept,
        &mine,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        T0,
    )
    .unwrap();
    let day = T0 + DAY_MS;
    assert_eq!(check::at_launch(&kept, day), Plan::Check);
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        day,
    );
    assert_eq!(check::status(&kept, day, false).unwrap().checked_ms, day);
    // Signed out by the owner: off at once, and the app stops asking until the code is entered again.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Server(&answer(Verdict::SignedOut, T0, true)),
        day + 1,
    );
    let status = check::status(&kept, day + 1, false).unwrap();
    assert_eq!(status.state, CodeState::SignedOut);
    assert!(!status.active && !status.signed_in);
    assert_eq!(check::at_launch(&kept, day + DAY_MS), Plan::Nothing);
    assert_eq!(check::on_request(&kept), Plan::Nothing);
    assert_eq!(check::network_back(&kept), Plan::Nothing);
    assert_eq!(check::next_wake(&kept, day + 1), None);
    // Entering the code again signs it back in.
    check::enter(
        &mut kept,
        &mine,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        day + 2,
    )
    .unwrap();
    assert_eq!(state(&kept, day + 2), CodeState::On);
    // A device the server no longer knows, or a full code at a check, ends the same way.
    for verdict in [Verdict::Unknown, Verdict::Limit] {
        let mut kept = kept.clone();
        check::apply(
            &mut kept,
            Plan::Check,
            Fetched::Server(&answer(verdict, T0, true)),
            day + 3,
        );
        assert_eq!(state(&kept, day + 3), CodeState::SignedOut, "{verdict:?}");
    }
    // Removed, and listed again later.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Server(&answer(Verdict::NotListed, T0, true)),
        day + 4,
    );
    assert_eq!(state(&kept, day + 4), CodeState::Removed);
    assert_eq!(
        check::at_launch(&kept, day + 5),
        Plan::Check,
        "a removed code is still checked"
    );
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        day + 5,
    );
    assert_eq!(state(&kept, day + 5), CodeState::On);
}

#[test]
fn the_server_decides_expiry_whatever_this_clock_says() {
    let mine = code(CODE);
    let mut kept = Kept::default();
    check::enter(
        &mut kept,
        &mine,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        T0,
    )
    .unwrap();
    // The server says expired at an expiry this device's clock hasn't reached.
    let expired = Answer {
        expires_ms: Some(T0 + DAY_MS),
        ..answer(Verdict::Expired, T0, true)
    };
    check::apply(&mut kept, Plan::Check, Fetched::Server(&expired), T0 + 10);
    let status = check::status(&kept, T0 + 10, false).unwrap();
    assert_eq!(
        (status.state, status.expires_ms),
        (CodeState::Expired, Some(T0 + DAY_MS))
    );
    // Extended: back on.
    let extended = Answer {
        expires_ms: Some(T0 + 60 * DAY_MS),
        ..answer(Verdict::Active, T0, true)
    };
    check::apply(&mut kept, Plan::Check, Fetched::Server(&extended), T0 + 20);
    assert_eq!(state(&kept, T0 + 20), CodeState::On);
}

#[test]
fn a_server_check_with_the_switch_off_revokes_nothing_and_an_older_list_leaves_the_switch() {
    let mine = code(CODE);
    let mut kept = Kept::default();
    check::enter(
        &mut kept,
        &mine,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        T0,
    )
    .unwrap();
    // The switch went off: the verdict is ignored.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Server(&answer(Verdict::SignedOut, T0 + 5, false)),
        T0 + 1,
    );
    assert_eq!(state(&kept, T0 + 1), CodeState::On);
    assert!(!kept.check_at_launch);
    // A newer list read for the switch turns it on and asks for a server check at once.
    let on = list_v2(T0 + 9, true, &[entry(&mine)]);
    assert_eq!(
        check::apply(&mut kept, Plan::ReadSwitch, Fetched::List(&on), T0 + 2),
        Plan::Check
    );
    // An answer whose list is older than that one still counts, but keeps the newer switch.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Server(&answer(Verdict::Active, T0 + 1, false)),
        T0 + 3,
    );
    assert!(kept.check_at_launch, "the newer list's switch stays");
    assert_eq!(kept.newest_list_ms, Some(T0 + 9));
    assert_eq!(check::status(&kept, T0 + 3, false).unwrap().checked_ms, T0 + 3);
}

#[test]
fn offline_with_the_server_keeps_the_grace_period() {
    let mine = code(CODE);
    let mut kept = Kept::default();
    check::enter(
        &mut kept,
        &mine,
        Fetched::Server(&answer(Verdict::Active, T0, true)),
        T0,
    )
    .unwrap();
    for problem in [Problem::Offline, Problem::Unavailable, Problem::Invalid] {
        let mut kept = kept.clone();
        check::apply(&mut kept, Plan::Check, Fetched::Failed(problem), T0 + DAY_MS);
        let status = check::status(&kept, T0 + DAY_MS, false).unwrap();
        assert_eq!(
            (status.state, status.until_ms),
            (CodeState::Unchecked, Some(T0 + GRACE_MS))
        );
        assert!(status.signed_in, "still signed in as far as it knows");
        assert_eq!(state(&kept, T0 + GRACE_MS), CodeState::Paused);
        assert_eq!(check::network_back(&kept), Plan::Check);
    }
    assert_eq!(Problem::from(AnswerError::NotOurs), Problem::Invalid);
}

#[test]
fn what_a_v0_1_0_device_kept_still_reads() {
    // A v0.1.0 device's file: no device id, no proof, no expiry.
    let old = r#"{"code":{"hash":"ab","suffix":"0CBND","entered_ms":1,"removed":false,"checked_ms":1,"problem":null,"attempt_ms":1},"check_at_launch":true,"newest_list_ms":1,"switch_read_ms":null}"#;
    let kept: Kept = serde_json::from_str(old).unwrap();
    let code = kept.code.clone().unwrap();
    assert_eq!(
        (code.proof, code.expires_ms, code.signed_in, code.signed_out),
        (None, None, false, false)
    );
    assert_eq!(kept.device_id, None);
    assert_eq!(state(&kept, 2), CodeState::On);
}

// ---- the golden vectors ---------------------------------------------------------------------

const CODES: &[&str] = &[
    "7K3QF-9XH2M-R4TWZ-0CBND",
    "A1B2C-D3E4F-G5H6J-K7M8N",
    "ZZZZZ-YYYYY-XXXXX-WWWWW",
];
const NONCE: &str = "00112233445566778899aabbccddeeff";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn golden() -> String {
    let codes: Vec<serde_json::Value> = CODES
        .iter()
        .map(|c| {
            let code = code(c);
            serde_json::json!({
                "code": code.display(),
                "hash": code.hash().to_hex(),
                "proof": code.proof().to_hex(),
                "lock": code.proof().lock().to_hex(),
            })
        })
        .collect();
    let [a, b, c] = [code(CODES[0]), code(CODES[1]), code(CODES[2])];
    let sealed_code = |code: &Code, nonce: u8| {
        list::seal_code(&TEST_SEED, &code.hash().to_hex(), code.as_str(), [nonce; 12])
    };
    let entries = vec![
        EntryV2 {
            expires_ms: Some(T0 + 30 * DAY_MS),
            devices: Some(3),
            note: Some(list::seal_note(
                &TEST_SEED,
                &a.hash().to_hex(),
                "Kim, Kickstarter backer",
                [1; 12],
            )),
            code: Some(sealed_code(&a, 4)),
            ..entry(&a)
        },
        EntryV2 {
            added: "2026-12-06".into(),
            devices: Some(1),
            code: Some(sealed_code(&b, 5)),
            ..entry(&b)
        },
        EntryV2 {
            added: "2026-12-05".into(),
            removed: Some("2026-12-08".into()),
            code: Some(sealed_code(&c, 6)),
            ..entry(&c)
        },
    ];
    let payload = list::payload_v2(9, T0, true, &entries);
    let list_file = list::sign_v2(&payload, &TEST_SEED, TEST_KEY_ID);
    // The same list, naming the Pro server (ADR-0054).
    let named = list::ServerEntry {
        url: "https://jellyfesh-pro.example.workers.dev".into(),
        keys: jf_licence::public_key_text(&jf_licence::public_key(&SERVER_SEED, SERVER_KEY_ID)),
    };
    let payload_with_server = list::payload_v2_with(10, T0 + 60_000, true, Some(&named), &entries);
    let list_with_server = list::sign_v2(&payload_with_server, &TEST_SEED, TEST_KEY_ID);
    let sealed: Vec<serde_json::Value> = [(&a, 4u8), (&b, 5), (&c, 6)]
        .iter()
        .map(|(code, nonce)| {
            serde_json::json!({
                "hash": code.hash().to_hex(),
                "code": code.as_str(),
                "nonce": hex(&[*nonce; 12]),
                "sealed": sealed_code(code, *nonce),
            })
        })
        .collect();
    let answers: Vec<serde_json::Value> = [
        (Verdict::Active, 2, Some(3), Some(T0 + 30 * DAY_MS)),
        (Verdict::Limit, 3, Some(3), None),
        (Verdict::SignedOut, 1, Some(3), None),
        (Verdict::Expired, 0, None, Some(T0 - DAY_MS)),
        (Verdict::NotListed, 0, None, None),
    ]
    .iter()
    .map(|(verdict, devices, limit, expires_ms)| {
        let out = AnswerOut {
            nonce: NONCE.into(),
            hash: a.hash().to_hex(),
            device: DEVICE.into(),
            at_ms: T0 + 1234,
            verdict: *verdict,
            devices: *devices,
            limit: *limit,
            expires_ms: *expires_ms,
            check_at_launch: true,
            list_ms: T0,
        };
        let file = server::sign_answer(&out, &SERVER_SEED, SERVER_KEY_ID);
        let payload: serde_json::Value = serde_json::from_str(&file).unwrap();
        serde_json::json!({ "answer": out, "payload": payload["payload"], "file": file })
    })
    .collect();
    let device = Device {
        platform: "macos".into(),
        os: "macOS 15.2".into(),
        model: "Mac14,2".into(),
        app: "0.1.1".into(),
    };
    let request = server::request_body(&a.hash(), &a.proof(), DEVICE, NONCE, &device);
    let admin_payload = format!(
        "{{\"op\":\"devices\",\"at_ms\":{},\"nonce\":\"{NONCE}\",\"hash\":\"{}\"}}",
        T0 + 1234,
        a.hash().to_hex()
    );
    let admin = server::sign_admin(&admin_payload, &TEST_SEED, TEST_KEY_ID);
    let golden = serde_json::json!({
        "about": "Golden vectors of the Jellyfesh Pro server and format 2 code lists (ADR-0043, ADR-0054), for the \
                  Rust side (core/jf-licence/tests/devices.rs, which writes this file with UPDATE_GOLDEN=1), \
                  the controller's (website/admin, platforms/web/tests/unit/proAdmin.test.ts) and the \
                  Worker's (server/pro/test). The keys are fixed TEST SEEDS, never release keys: the \
                  list's [7; 32] as key 3, the server's [5; 32] as key 1.",
        "test_seed": hex(&TEST_SEED),
        "public_key": jf_licence::public_key_text(&jf_licence::public_key(&TEST_SEED, TEST_KEY_ID)),
        "server_seed": hex(&SERVER_SEED),
        "server_key": jf_licence::public_key_text(&jf_licence::public_key(&SERVER_SEED, SERVER_KEY_ID)),
        "contexts": {
            "hash": "jellyfesh pro code v1\\0",
            "proof": "jellyfesh pro code proof v1\\0",
            "lock": "jellyfesh pro code lock v1\\0",
            "list_v2": "jellyfesh pro codes v2\\0",
            "answer": "jellyfesh pro server v1\\0",
            "admin": "jellyfesh pro admin v1\\0",
        },
        "code_key": hex(&list::code_key(&TEST_SEED)),
        "codes": codes,
        "sealed_codes": sealed,
        "now_ms": T0,
        "payload": payload,
        "list": list_file,
        "server": named,
        "payload_with_server": payload_with_server,
        "list_with_server": list_with_server,
        "device": DEVICE,
        "nonce": NONCE,
        "request": request,
        "answers": answers,
        "admin_payload": admin_payload,
        "admin": admin,
    });
    let mut text = serde_json::to_string_pretty(&golden).unwrap();
    text.push('\n');
    text
}

#[test]
fn golden_vectors_are_current_and_verify() {
    let fresh = golden();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contract/pro-server.json");
    if std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &fresh).unwrap();
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run with UPDATE_GOLDEN=1 to create it)", path.display()));
    assert!(
        stored.replace("\r\n", "\n") == fresh,
        "{} is out of date: run UPDATE_GOLDEN=1 cargo test -p jf-licence --test devices and review the diff",
        path.display()
    );
    let golden: serde_json::Value = serde_json::from_str(&stored).unwrap();
    let keys = jf_licence::parse_public_keys(golden["public_key"].as_str().unwrap()).unwrap();
    let list = list::verify(golden["list"].as_str().unwrap().as_bytes(), &keys).unwrap();
    assert_eq!((list.format, list.version, list.len()), (2, 9, 2));
    assert_eq!(list.server, None);
    let with_server = golden["list_with_server"].as_str().unwrap().as_bytes();
    let with_server = list::verify(with_server, &keys).unwrap();
    assert_eq!((with_server.version, with_server.len()), (10, 2));
    let server = with_server.server.unwrap();
    assert_eq!(Some(server.url.as_str()), golden["server"]["url"].as_str());
    assert!(server.has_key(golden["server_key"].as_str().unwrap()));
    for entry in golden["codes"].as_array().unwrap() {
        let code = code(entry["code"].as_str().unwrap());
        assert_eq!(code.proof().to_hex(), entry["proof"].as_str().unwrap());
        let lock = CodeLock::from_hex(entry["lock"].as_str().unwrap()).unwrap();
        assert_eq!(list.entry(&code.hash()).unwrap().lock, Some(lock));
        assert_eq!(
            CodeHash::from_hex(entry["hash"].as_str().unwrap()),
            Some(code.hash())
        );
    }
    for sealed in golden["sealed_codes"].as_array().unwrap() {
        let opened = list::open_code(
            &TEST_SEED,
            sealed["hash"].as_str().unwrap(),
            sealed["sealed"].as_str().unwrap(),
        );
        assert_eq!(opened.as_deref(), sealed["code"].as_str());
    }
    let server_keys = jf_licence::parse_public_keys(golden["server_key"].as_str().unwrap()).unwrap();
    let a = code(CODES[0]);
    for answer in golden["answers"].as_array().unwrap() {
        let checked = server::verify_answer(
            answer["file"].as_str().unwrap().as_bytes(),
            &server_keys,
            &Expected {
                nonce: NONCE,
                hash: &a.hash().to_hex(),
                device: DEVICE,
            },
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(checked.verdict).unwrap(),
            answer["answer"]["verdict"]
        );
    }
}
