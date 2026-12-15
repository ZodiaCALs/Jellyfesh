//! Pro codes, the signed list and the check's rules (ADR-0032), with key pairs made in the test
//! and the fixed test seed of the golden vectors (never a release key).

use std::path::Path;

use ed25519_dalek::Signer;
use jf_licence::CONTEXT;
use jf_licence::check::{
    self, CodeState, DAY_MS, EntryError, Fetched, GRACE_MS, Kept, Plan, Problem, RETRY_MS, SWITCH_READ_MS,
};
use jf_licence::codes::{Code, CodeHash};
use jf_licence::list::{self, Entry, List, ListError};

/// The golden vectors' signing seed. A TEST SEED, never a release key: the same seed jf-web's
/// licence tests and `web.yml`'s test build use (public key `3:ea4a6c63…`).
const TEST_SEED: [u8; 32] = [7; 32];
const TEST_KEY_ID: u8 = 3;

const T0: i64 = 1_796_688_000_000; // 2026-12-08T00:00:00Z

fn code(text: &str) -> Code {
    Code::parse(text).unwrap()
}

fn entries(codes: &[&Code]) -> Vec<Entry> {
    codes
        .iter()
        .map(|c| Entry {
            hash: c.hash().to_hex(),
            added: "2026-12-07".into(),
            note: None,
        })
        .collect()
}

/// A list signed with `secret` as key `id`.
fn file(secret: &[u8; 32], id: u8, updated_ms: i64, check_at_launch: bool, codes: &[&Code]) -> String {
    list::sign(
        &list::payload(1, updated_ms, check_at_launch, &entries(codes)),
        secret,
        id,
    )
}

/// A verified list, as the apps hold one.
fn verified(updated_ms: i64, check_at_launch: bool, codes: &[&Code]) -> List {
    let public = jf_licence::public_key(&TEST_SEED, TEST_KEY_ID);
    list::verify(
        file(&TEST_SEED, TEST_KEY_ID, updated_ms, check_at_launch, codes).as_bytes(),
        &[public],
    )
    .unwrap()
}

fn with_field(file: &str, field: &str, value: serde_json::Value) -> String {
    let mut json: serde_json::Value = serde_json::from_str(file).unwrap();
    json[field] = value;
    json.to_string()
}

// ---- the list ---------------------------------------------------------------------------------

#[test]
fn a_signed_list_verifies_and_lists_its_codes() {
    let (secret, public) = jf_licence::generate_keypair_with_id(1);
    let a = Code::generate();
    let b = Code::generate();
    let text = file(&secret, 1, T0, true, &[&a, &b]);
    let list = list::verify(text.as_bytes(), &[public]).unwrap();
    assert_eq!((list.key_id, list.version, list.updated_ms), (1, 1, T0));
    assert!(list.check_at_launch);
    assert_eq!(list.len(), 2);
    assert!(list.contains(&a.hash()) && list.contains(&b.hash()));
    assert!(!list.contains(&Code::generate().hash()));
    // The payload is kept as a string: the signature covers its exact bytes.
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(
        json["payload"]
            .as_str()
            .unwrap()
            .starts_with("{\"version\":1,\"updated_ms\":")
    );
    assert_eq!(json["signature"].as_str().unwrap().len(), 128);
    assert!(text.ends_with("}\n"));
}

#[test]
fn every_list_error() {
    let (secret, public) = jf_licence::generate_keypair_with_id(1);
    let (other, _) = jf_licence::generate_keypair_with_id(1);
    let a = Code::generate();
    let good = file(&secret, 1, T0, true, &[&a]);
    let keys = [public];
    let check = |text: &str| list::verify(text.as_bytes(), &keys).map(|_| ());
    assert_eq!(check(&good), Ok(()));
    // Another key pair with the same id, and an id this build does not know.
    assert_eq!(
        check(&file(&other, 1, T0, true, &[&a])),
        Err(ListError::BadSignature)
    );
    assert_eq!(
        check(&file(&secret, 2, T0, true, &[&a])),
        Err(ListError::UnknownKey)
    );
    assert_eq!(
        list::verify(good.as_bytes(), &[]).map(|_| ()),
        Err(ListError::UnknownKey)
    );
    // One changed byte of the payload or the signature.
    let json: serde_json::Value = serde_json::from_str(&good).unwrap();
    let payload = json["payload"].as_str().unwrap();
    let tampered = payload.replace("\"check_at_launch\":true", "\"check_at_launch\":false");
    assert_ne!(tampered, payload);
    assert_eq!(
        check(&with_field(&good, "payload", tampered.into())),
        Err(ListError::BadSignature)
    );
    let signature = json["signature"].as_str().unwrap();
    let flipped = format!(
        "{}{}",
        if signature.starts_with('0') { "1" } else { "0" },
        &signature[1..]
    );
    assert_eq!(
        check(&with_field(&good, "signature", flipped.into())),
        Err(ListError::BadSignature)
    );
    // Reformatting the outer file changes nothing; re-serialising the payload would.
    let reformatted = serde_json::to_string(&json).unwrap();
    assert_eq!(check(&reformatted), Ok(()));
    let payload_value: serde_json::Value = serde_json::from_str(payload).unwrap();
    let pretty_payload = serde_json::to_string_pretty(&payload_value).unwrap();
    assert_eq!(
        check(&with_field(&good, "payload", pretty_payload.into())),
        Err(ListError::BadSignature)
    );
    // Not the list's JSON, another format, odd fields.
    for (bad, what) in [
        ("", "empty"),
        ("[]", "an array"),
        ("{\"format\":1}", "no payload"),
    ] {
        assert!(matches!(check(bad), Err(ListError::Malformed(_))), "{what}");
    }
    // A format 1 list relabelled as format 2 is checked in format 2's domain, and fails there.
    assert_eq!(
        check(&with_field(&good, "format", 2.into())),
        Err(ListError::BadSignature)
    );
    assert!(matches!(
        check(&with_field(&good, "format", 3.into())),
        Err(ListError::Malformed(_))
    ));
    assert!(matches!(
        check(&with_field(&good, "key_id", 256.into())),
        Err(ListError::Malformed(_))
    ));
    assert!(matches!(
        check(&with_field(&good, "signature", "abc".into())),
        Err(ListError::Malformed(_))
    ));
    // A signed payload whose hash is not 64 hex digits, or that is not a payload.
    let odd = list::sign(
        "{\"version\":1,\"updated_ms\":0,\"check_at_launch\":true,\"codes\":[{\"hash\":\"xyz\"}]}",
        &secret,
        1,
    );
    assert!(matches!(check(&odd), Err(ListError::Malformed(_))));
    let odd = list::sign("{\"codes\":[]}", &secret, 1);
    assert!(matches!(check(&odd), Err(ListError::Malformed(_))));
    // Too large to read.
    let big = format!("{}{}", good.trim_end(), " ".repeat(list::MAX_LIST_BYTES));
    assert!(matches!(check(&big), Err(ListError::Malformed(_))));
}

/// The Crockford base32 of a licence key's 80 bytes (the test's own decoder).
fn licence_bytes(key: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let body: String = key
        .trim_start_matches("JFP1")
        .chars()
        .filter(|c| *c != '-')
        .collect();
    let (mut out, mut buffer, mut bits) = (Vec::new(), 0u32, 0);
    for c in body.bytes() {
        buffer = (buffer << 5) | ALPHABET.iter().position(|&a| a == c).unwrap() as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    out
}

#[test]
fn a_licence_key_signature_never_verifies_as_a_list_and_the_reverse() {
    let (secret, public) = jf_licence::generate_keypair_with_id(3);
    // A real licence key whose 16-byte payload is text: id "AAAAAAAA", issued on day 0x4142.
    let licence = jf_licence::Licence {
        id: u64::from_be_bytes(*b"AAAAAAAA"),
        key_id: 3,
        product: jf_licence::Product::Pro,
        issued_day: 0x4142,
        flags: 0,
    };
    let key = jf_licence::issue(&secret, 3, &licence);
    assert!(jf_licence::verify(&key, &[public]).is_ok());
    let bytes = licence_bytes(&key);
    let (payload, signature) = bytes.split_at(16);
    let as_text = String::from_utf8(payload.to_vec()).unwrap();
    // Offered as a list: the same key, the same bytes, the licence key's signature.
    let offered = serde_json::json!({
        "format": 1,
        "key_id": 3,
        "payload": as_text,
        "signature": signature.iter().map(|b| format!("{b:02x}")).collect::<String>(),
    })
    .to_string();
    assert_eq!(
        list::verify(offered.as_bytes(), &[public]),
        Err(ListError::BadSignature)
    );
    // A list payload signed in the licence domain does not verify as a list either.
    let payload = list::payload(1, T0, true, &[]);
    let mut message = CONTEXT.to_vec();
    message.extend_from_slice(payload.as_bytes());
    let licence_domain = ed25519_dalek::SigningKey::from_bytes(&secret).sign(&message);
    let offered = serde_json::json!({
        "format": 1,
        "key_id": 3,
        "payload": payload,
        "signature": licence_domain.to_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>(),
    })
    .to_string();
    assert_eq!(
        list::verify(offered.as_bytes(), &[public]),
        Err(ListError::BadSignature)
    );
    // The reverse: a list's signature over a licence key's payload is not a licence key.
    let licence_payload = &bytes[..16];
    let mut message = list::LIST_CONTEXT.to_vec();
    message.extend_from_slice(licence_payload);
    let list_domain = ed25519_dalek::SigningKey::from_bytes(&secret).sign(&message);
    let mut forged = licence_payload.to_vec();
    forged.extend_from_slice(&list_domain.to_bytes());
    assert_eq!(
        jf_licence::verify(&jf_licence::format_key(&forged), &[public]),
        Err(jf_licence::LicenceError::BadSignature)
    );
}

#[test]
fn notes_open_only_with_their_key_and_their_entry() {
    let (secret, _) = jf_licence::generate_keypair_with_id(1);
    let (other, _) = jf_licence::generate_keypair_with_id(1);
    let hash = Code::generate().hash().to_hex();
    let sealed = list::seal_note(&secret, &hash, "Kim · bought 2026-12-07", [9; 12]);
    assert_eq!(
        list::open_note(&secret, &hash, &sealed).as_deref(),
        Some("Kim · bought 2026-12-07")
    );
    assert_eq!(list::open_note(&other, &hash, &sealed), None, "another key");
    let elsewhere = Code::generate().hash().to_hex();
    assert_eq!(
        list::open_note(&secret, &elsewhere, &sealed),
        None,
        "another entry"
    );
    assert_eq!(list::open_note(&secret, &hash, "not base64!"), None);
    assert_ne!(list::note_key(&secret), list::note_key(&other));
    assert_ne!(list::note_key(&secret), secret, "derived, not the seed");
}

// ---- the check's rules --------------------------------------------------------------------------

fn entered(listed: &List, code: &Code, at: i64) -> Kept {
    let mut kept = Kept::default();
    check::enter(&mut kept, code, Fetched::List(listed), at).unwrap();
    kept
}

fn state(kept: &Kept, at: i64) -> CodeState {
    check::status(kept, at, false).unwrap().state
}

#[test]
fn enter_code_keeps_a_listed_code_only() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let other = Code::generate();
    let list = verified(T0, true, &[&mine]);
    let mut kept = Kept::default();
    assert_eq!(
        check::at_launch(&kept, T0),
        Plan::Nothing,
        "no code: nothing to read"
    );
    assert_eq!(
        check::enter(&mut kept, &other, Fetched::List(&list), T0),
        Err(EntryError::NotListed)
    );
    assert_eq!(kept.code, None);
    for (problem, error) in [
        (Problem::Offline, EntryError::Offline),
        (Problem::Unavailable, EntryError::Unavailable),
        (Problem::Invalid, EntryError::Invalid),
    ] {
        assert_eq!(
            check::enter(&mut kept, &mine, Fetched::Failed(problem), T0),
            Err(error)
        );
    }
    assert_eq!(Problem::from(ListError::BadSignature), Problem::Invalid);
    check::enter(&mut kept, &mine, Fetched::List(&list), T0).unwrap();
    let status = check::status(&kept, T0, false).unwrap();
    assert_eq!(status.state, CodeState::On);
    assert!(status.active);
    assert_eq!((status.suffix.as_str(), status.checked_ms), ("0CBND", T0));
    let code = kept.code.clone().unwrap();
    assert_eq!(code.hash, mine.hash().to_hex());
    assert!(
        !format!("{kept:?}").contains("7K3QF"),
        "only the hash and the last group are kept"
    );
    // A refused code leaves the one there was.
    assert_eq!(
        check::enter(&mut kept, &other, Fetched::List(&list), T0 + 1),
        Err(EntryError::NotListed)
    );
    assert_eq!(kept.code, Some(code));
    // An older list than the newest read is a cached copy.
    let older = verified(T0 - 1, true, &[&other]);
    assert_eq!(
        check::enter(&mut kept, &other, Fetched::List(&older), T0 + 2),
        Err(EntryError::Unavailable)
    );
    check::remove(&mut kept);
    assert_eq!(check::status(&kept, T0, false), None);
}

#[test]
fn every_launch_checks_while_the_switch_is_on() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let mut kept = entered(&verified(T0, true, &[&mine]), &mine, T0);
    let day = T0 + DAY_MS;
    assert_eq!(check::at_launch(&kept, day), Plan::Check);
    // Still listed: checked today.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 + 10, true, &[&mine])),
        day,
    );
    assert_eq!(state(&kept, day), CodeState::On);
    assert_eq!(check::status(&kept, day, false).unwrap().checked_ms, day);
    // Removed: Pro off at once.
    assert_eq!(check::at_launch(&kept, day + 1), Plan::Check);
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 + 20, true, &[])),
        day + 1,
    );
    let status = check::status(&kept, day + 1, false).unwrap();
    assert_eq!(status.state, CodeState::Removed);
    assert!(!status.active);
    // Listed again later: back on.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 + 30, true, &[&mine])),
        day + 2,
    );
    assert_eq!(state(&kept, day + 2), CodeState::On);
}

#[test]
fn failed_checks_keep_the_last_answer_for_fourteen_days_then_pause() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let mut kept = entered(&verified(T0, true, &[&mine]), &mine, T0);
    // Unreachable within 14 days of the last successful check: still on, until when it says.
    let later = T0 + 3 * DAY_MS;
    check::apply(&mut kept, Plan::Check, Fetched::Failed(Problem::Offline), later);
    let status = check::status(&kept, later, false).unwrap();
    assert_eq!(status.state, CodeState::Unchecked);
    assert!(status.active);
    assert_eq!(status.until_ms, Some(T0 + GRACE_MS));
    assert_eq!(status.problem, Some(Problem::Offline));
    assert_eq!(status.checked_ms, T0, "the last successful check");
    // The grace period ends, whatever the launches in between.
    assert_eq!(state(&kept, T0 + GRACE_MS - 1), CodeState::Unchecked);
    let past = T0 + GRACE_MS;
    let status = check::status(&kept, past, false).unwrap();
    assert_eq!(status.state, CodeState::Paused);
    assert!(!status.active);
    assert_eq!(status.problem, Some(Problem::Offline));
    // A bad signature reads as Invalid, and a running check shows.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Failed(Problem::Invalid),
        past + 1,
    );
    assert_eq!(
        check::status(&kept, past + 1, false).unwrap().problem,
        Some(Problem::Invalid)
    );
    let checking = check::status(&kept, past + 1, true).unwrap();
    assert_eq!(checking.state, CodeState::Checking);
    assert!(!checking.active, "still paused while it checks");
    // A check that succeeds turns Pro back on.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 + 5, true, &[&mine])),
        past + 2,
    );
    let status = check::status(&kept, past + 2, false).unwrap();
    assert_eq!(
        (status.state, status.problem, status.until_ms),
        (CodeState::On, None, None)
    );
    // A running check doesn't hide a code that is on.
    assert_eq!(check::status(&kept, past + 2, true).unwrap().state, CodeState::On);
}

#[test]
fn a_cached_older_list_counts_as_not_reached() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let mut kept = entered(&verified(T0, true, &[&mine]), &mine, T0);
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 - 60_000, true, &[])),
        T0 + 1,
    );
    let status = check::status(&kept, T0 + 1, false).unwrap();
    assert_eq!(status.state, CodeState::Unchecked, "not removed by a stale copy");
    assert_eq!(status.problem, Some(Problem::Unavailable));
    assert_eq!(kept.newest_list_ms, Some(T0));
}

#[test]
fn with_the_switch_off_nothing_is_checked_and_the_switch_is_read_once_a_day() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let mut kept = entered(&verified(T0, true, &[&mine]), &mine, T0);
    // A check whose list turned the switch off: no revocation, even though it no longer lists the code.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 + 1, false, &[])),
        T0 + 10,
    );
    assert!(!kept.check_at_launch);
    let status = check::status(&kept, T0 + 10, false).unwrap();
    assert_eq!((status.state, status.checked_ms), (CodeState::On, T0));
    assert!(!status.check_at_launch);
    // The next launch reads the list only to see the switch, then not again for a day.
    let launch = T0 + 20;
    assert_eq!(check::at_launch(&kept, launch), Plan::ReadSwitch);
    check::apply(
        &mut kept,
        Plan::ReadSwitch,
        Fetched::List(&verified(T0 + 1, false, &[])),
        launch,
    );
    assert_eq!(kept.switch_read_ms, Some(launch));
    assert_eq!(state(&kept, launch), CodeState::On, "still no revocation");
    assert_eq!(check::at_launch(&kept, launch + 1), Plan::Nothing);
    assert_eq!(
        check::at_launch(&kept, launch + SWITCH_READ_MS - 1),
        Plan::Nothing
    );
    assert_eq!(check::at_launch(&kept, launch + SWITCH_READ_MS), Plan::ReadSwitch);
    assert_eq!(
        check::at_launch(&kept, launch - 1),
        Plan::ReadSwitch,
        "a clock that went back"
    );
    // A failed read changes nothing, and waits a day too; no grace period runs while it is off.
    let tomorrow = launch + SWITCH_READ_MS;
    check::apply(
        &mut kept,
        Plan::ReadSwitch,
        Fetched::Failed(Problem::Offline),
        tomorrow,
    );
    assert_eq!(check::at_launch(&kept, tomorrow + 1), Plan::Nothing);
    assert_eq!(state(&kept, tomorrow + 100 * DAY_MS), CodeState::On);
    assert_eq!(check::next_wake(&kept, tomorrow), None);
    // Check Again reads the switch too.
    assert_eq!(check::on_request(&kept), Plan::ReadSwitch);
    // The switch is on again and the code was removed: the read asks for a check at once, which
    // a build without a server answers with the same list.
    let back = tomorrow + SWITCH_READ_MS;
    let again = verified(T0 + 2, true, &[]);
    let follow = check::apply(&mut kept, Plan::ReadSwitch, Fetched::List(&again), back);
    assert_eq!(follow, Plan::Check);
    assert!(kept.check_at_launch);
    assert_eq!(
        state(&kept, back),
        CodeState::On,
        "the read itself revokes nothing"
    );
    assert_eq!(
        check::apply(&mut kept, follow, Fetched::List(&again), back),
        Plan::Nothing
    );
    assert_eq!(state(&kept, back), CodeState::Removed);
    assert_eq!(check::at_launch(&kept, back + 1), Plan::Check);
    // Entering a new code still reads the list, with the switch off as well.
    let mut kept = Kept::default();
    let off = verified(T0 + 3, false, &[&mine]);
    assert_eq!(check::enter(&mut kept, &mine, Fetched::List(&off), back), Ok(()));
    assert!(!kept.check_at_launch);
    assert_eq!(check::at_launch(&kept, back + 1), Plan::ReadSwitch);
}

#[test]
fn a_running_app_tries_again_while_a_check_fails() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let mut kept = entered(&verified(T0, true, &[&mine]), &mine, T0);
    assert_eq!(
        check::next_wake(&kept, T0),
        None,
        "nothing to wait for while all is well"
    );
    assert_eq!(check::network_back(&kept), Plan::Nothing);
    let failed_at = T0 + 13 * DAY_MS + 23 * 3_600_000; // an hour before the grace period ends
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Failed(Problem::Offline),
        failed_at,
    );
    assert_eq!(check::network_back(&kept), Plan::Check);
    // The grace period's end comes first, then the retry every 6 hours.
    assert_eq!(check::next_wake(&kept, failed_at), Some(T0 + GRACE_MS));
    assert_eq!(check::at_wake(&kept, T0 + GRACE_MS), Plan::Nothing, "not due yet");
    assert_eq!(state(&kept, T0 + GRACE_MS), CodeState::Paused);
    assert_eq!(check::next_wake(&kept, T0 + GRACE_MS), Some(failed_at + RETRY_MS));
    assert_eq!(check::at_wake(&kept, failed_at + RETRY_MS), Plan::Check);
    // A removed code waits for the next launch.
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::List(&verified(T0 + 1, true, &[])),
        failed_at + RETRY_MS,
    );
    assert_eq!(check::next_wake(&kept, failed_at + RETRY_MS), None);
    assert_eq!(check::network_back(&kept), Plan::Nothing);
}

#[test]
fn what_a_device_keeps_reads_back_and_tolerates_missing_fields() {
    let mine = code("7K3QF-9XH2M-R4TWZ-0CBND");
    let mut kept = entered(&verified(T0, true, &[&mine]), &mine, T0);
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::Failed(Problem::Unavailable),
        T0 + 5,
    );
    let json = serde_json::to_string(&kept).unwrap();
    assert!(!json.contains("7K3QF"));
    assert_eq!(serde_json::from_str::<Kept>(&json).unwrap(), kept);
    let empty: Kept = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Kept::default());
    assert!(empty.check_at_launch, "on until a list says otherwise");
}

// ---- the golden vectors -------------------------------------------------------------------------

/// Codes as they might be typed, each with the code it reads as.
const TYPED: &[&str] = &[
    "7K3QF-9XH2M-R4TWZ-0CBND",
    "7k3qf 9xh2m r4twz ocbnd",
    "７Ｋ３ＱＦ－９ＸＨ２Ｍ－Ｒ４ＴＷＺ－０ＣＢＮＤ",
    "7K3QFー9XH2M—R4TWZ\u{200b}0CBND",
    "A1B2C-D3E4F-G5H6J-K7M8N",
    "aibzc-d3e4f-g5h6j-k7m8n",
    "ZZZZZ-YYYYY-XXXXX-WWWWW",
];

const MALFORMED: &[&str] = &[
    "",
    "7K3QF-9XH2M-R4TWZ-0CBN",
    "7K3QF-9XH2M-R4TWZ-0CBNDQ",
    "UUUUU-UUUUU-UUUUU-UUUUU",
    "7K3QF_9XH2M_R4TWZ_0CBND",
];

/// The notes of the golden list: (code, note, nonce).
const NOTES: &[(&str, &str, [u8; 12])] = &[
    ("7K3QF-9XH2M-R4TWZ-0CBND", "Kim, Kickstarter backer", [1; 12]),
    ("A1B2C-D3E4F-G5H6J-K7M8N", "佐藤さん · 2026-12-07", [2; 12]),
];

fn golden() -> String {
    let public = jf_licence::public_key(&TEST_SEED, TEST_KEY_ID);
    let codes: Vec<serde_json::Value> = TYPED
        .iter()
        .map(|typed| {
            let code = code(typed);
            serde_json::json!({ "typed": typed, "code": code.display(), "hash": code.hash().to_hex() })
        })
        .collect();
    let notes: Vec<serde_json::Value> = NOTES
        .iter()
        .map(|(c, note, nonce)| {
            let hash = code(c).hash().to_hex();
            serde_json::json!({
                "hash": hash,
                "note": note,
                "nonce": nonce.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                "sealed": list::seal_note(&TEST_SEED, &hash, note, *nonce),
            })
        })
        .collect();
    let entries: Vec<Entry> = [
        "7K3QF-9XH2M-R4TWZ-0CBND",
        "A1B2C-D3E4F-G5H6J-K7M8N",
        "ZZZZZ-YYYYY-XXXXX-WWWWW",
    ]
    .iter()
    .enumerate()
    .map(|(i, c)| {
        let hash = code(c).hash().to_hex();
        let note = NOTES
            .iter()
            .find(|(n, _, _)| n == c)
            .map(|(_, note, nonce)| list::seal_note(&TEST_SEED, &hash, note, *nonce));
        Entry {
            hash,
            added: format!("2026-12-0{}", 5 + i),
            note,
        }
    })
    .collect();
    let payload = list::payload(7, T0, true, &entries);
    let file = list::sign(&payload, &TEST_SEED, TEST_KEY_ID);
    let golden = serde_json::json!({
        "about": "Golden vectors of Jellyfesh Pro codes and the code list (ADR-0032), for the Rust side \
                  (core/jf-licence/tests/codes.rs, which writes this file with UPDATE_GOLDEN=1) and the \
                  controller's (website/admin, platforms/web/tests/unit/proAdmin.test.ts). The signing key \
                  is a fixed TEST SEED, [7; 32], never a release key.",
        "test_seed": jf_licence_hex(&TEST_SEED),
        "public_key": jf_licence::public_key_text(&public),
        "codes": codes,
        "malformed": MALFORMED,
        "note_key": jf_licence_hex(&list::note_key(&TEST_SEED)),
        "notes": notes,
        "payload": payload,
        "list": file,
    });
    let mut text = serde_json::to_string_pretty(&golden).unwrap();
    text.push('\n');
    text
}

fn jf_licence_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn golden_vectors_are_current_and_verify() {
    let fresh = golden();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contract/pro-codes.json");
    if std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &fresh).unwrap();
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run with UPDATE_GOLDEN=1 to create it)", path.display()));
    assert!(
        stored.replace("\r\n", "\n") == fresh,
        "{} is out of date: run UPDATE_GOLDEN=1 cargo test -p jf-licence --test codes and review the diff",
        path.display()
    );
    // What the file holds checks out on its own terms.
    let golden: serde_json::Value = serde_json::from_str(&stored).unwrap();
    let keys = jf_licence::parse_public_keys(golden["public_key"].as_str().unwrap()).unwrap();
    assert_eq!(
        keys[0].bytes[..4],
        [0xea, 0x4a, 0x6c, 0x63],
        "the test seed's key, as web.yml's test build has it"
    );
    let list = list::verify(golden["list"].as_str().unwrap().as_bytes(), &keys).unwrap();
    assert_eq!((list.version, list.updated_ms, list.len()), (7, T0, 3));
    for entry in golden["codes"].as_array().unwrap() {
        let code = code(entry["typed"].as_str().unwrap());
        assert_eq!(code.display(), entry["code"].as_str().unwrap());
        let hash = CodeHash::from_hex(entry["hash"].as_str().unwrap()).unwrap();
        assert_eq!(code.hash(), hash);
    }
    for text in golden["malformed"].as_array().unwrap() {
        assert_eq!(Code::parse(text.as_str().unwrap()), None, "{text}");
    }
    for note in golden["notes"].as_array().unwrap() {
        let opened = list::open_note(
            &TEST_SEED,
            note["hash"].as_str().unwrap(),
            note["sealed"].as_str().unwrap(),
        );
        assert_eq!(opened.as_deref(), note["note"].as_str());
    }
    assert!(list.contains(&code("7K3QF-9XH2M-R4TWZ-0CBND").hash()));
    assert!(!list.contains(&code("ZZZZZ-YYYYY-XXXXX-WWWWV").hash()));
}
