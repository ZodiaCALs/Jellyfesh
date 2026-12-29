//! The Pro server a signed list names, and the offer to sign in a device whose code was entered
//! before there was one (ADR-0054), step by step on a test clock. The keys are made in the test or
//! are the fixed test seeds of the golden vectors, never release keys.

use jf_licence::PublicKey;
use jf_licence::check::{
    self, Asks, CodeState, DAY_MS, Entry, EntryError, Fetched, GRACE_MS, Kept, Offer, Plan, Problem,
};
use jf_licence::codes::Code;
use jf_licence::list::{self, EntryV2, List, ListError, ServerEntry};
use jf_licence::server::{Answer, Server, Verdict};

/// The list's TEST SEED, never a release key.
const TEST_SEED: [u8; 32] = [7; 32];
/// Two servers' TEST SEEDS, never release keys.
const SERVER_SEED: [u8; 32] = [5; 32];
const OTHER_SEED: [u8; 32] = [6; 32];

const T0: i64 = 1_796_688_000_000; // 2026-12-08T00:00:00Z
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";
const HOME: &str = "https://jellyfesh-pro.example.workers.dev";
const MOVED: &str = "https://pro.example.com";

fn code() -> Code {
    Code::parse(CODE).unwrap()
}

fn key(seed: &[u8; 32], id: u8) -> PublicKey {
    jf_licence::public_key(seed, id)
}

fn entry(code: &Code) -> EntryV2 {
    EntryV2 {
        hash: code.hash().to_hex(),
        lock: Some(code.proof().lock().to_hex()),
        added: "2026-12-07".into(),
        ..EntryV2::default()
    }
}

fn names(url: &str, keys: &[PublicKey]) -> ServerEntry {
    let keys: Vec<String> = keys.iter().map(jf_licence::public_key_text).collect();
    ServerEntry {
        url: url.into(),
        keys: keys.join(","),
    }
}

/// The owner's list `updated_ms` after T0, naming `server`.
fn publish(updated_ms: i64, on: bool, server: Option<&ServerEntry>, codes: &[EntryV2]) -> List {
    let payload = list::payload_v2_with(1, T0 + updated_ms, on, server, codes);
    let file = list::sign_v2(&payload, &TEST_SEED, 3);
    list::verify(file.as_bytes(), &[key(&TEST_SEED, 3)]).unwrap()
}

/// What a server says, signed by its key `seed`.
fn says(verdict: Verdict, seed: &[u8; 32]) -> Answer {
    Answer {
        key: key(seed, 1),
        verdict,
        devices: 1,
        limit: Some(3),
        expires_ms: None,
        check_at_launch: true,
        list_ms: T0,
        at_ms: T0,
    }
}

/// A device that entered the code in v0.1.1, against a list that named no server.
fn entered_before() -> Kept {
    let mut kept = Kept::default();
    let list = publish(0, true, None, &[entry(&code())]);
    check::enter(&mut kept, &code(), Fetched::List(&list), T0).unwrap();
    kept
}

/// A device signed in with the server at `HOME`.
fn signed_in() -> Kept {
    let mut kept = entered_before();
    let list = publish(
        1,
        true,
        Some(&names(HOME, &[key(&SERVER_SEED, 1)])),
        &[entry(&code())],
    );
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), T0 + 1);
    let mut entry = Entry::sign_in(&kept, code()).unwrap();
    let answer = says(Verdict::Active, &SERVER_SEED);
    assert_eq!(
        entry.answered(&mut kept, Fetched::Server(&answer), T0 + 2),
        Some(Ok(()))
    );
    kept
}

fn shown(kept: &Kept, at: i64) -> check::CodeStatus {
    check::status(kept, at, false).unwrap()
}

fn offer(kept: &Kept, at: i64) -> Option<Offer> {
    shown(kept, at).sign_in
}

// ---- the list ---------------------------------------------------------------------------------

#[test]
fn a_list_names_the_server_and_its_signature_covers_it() {
    let keys = [key(&TEST_SEED, 3)];
    let server = names(HOME, &[key(&SERVER_SEED, 1), key(&OTHER_SEED, 2)]);
    let payload = list::payload_v2_with(4, T0, true, Some(&server), &[entry(&code())]);
    assert!(
        payload.starts_with(&format!(
            "{{\"version\":4,\"updated_ms\":{T0},\"check_at_launch\":true,\"server\":{{\"url\":\"{HOME}\",\"keys\":\"1:"
        )),
        "{payload}"
    );
    let file = list::sign_v2(&payload, &TEST_SEED, 3);
    let read = list::verify(file.as_bytes(), &keys).unwrap();
    assert_eq!(
        read.server,
        Some(Server {
            url: HOME.into(),
            keys: vec![key(&SERVER_SEED, 1), key(&OTHER_SEED, 2)],
        })
    );
    assert!(read.contains(&code().hash()));
    let forged = file.replace("jellyfesh-pro.example", "jellyfesh-pro.examp1e");
    assert_ne!(forged, file);
    assert_eq!(
        list::verify(forged.as_bytes(), &keys),
        Err(ListError::BadSignature)
    );
    // Without one, the payload is what the controller wrote before.
    let plain = list::payload_v2_with(4, T0, true, None, &[entry(&code())]);
    assert_eq!(plain, list::payload_v2(4, T0, true, &[entry(&code())]));
    assert!(!plain.contains("server"));
}

#[test]
fn a_server_an_app_cannot_use_counts_as_none_and_never_spoils_the_list() {
    let keys = [key(&TEST_SEED, 3)];
    let good = jf_licence::public_key_text(&key(&SERVER_SEED, 1));
    let hash = code().hash().to_hex();
    let read = |url: Option<&str>, server: &str| {
        let payload = format!(
            "{{\"version\":1,\"updated_ms\":0,\"check_at_launch\":true,\"server\":{server},\"codes\":[{{\"hash\":\"{hash}\"}}]}}"
        );
        let file = list::sign_v2(&payload, &TEST_SEED, 3);
        let list = match url {
            Some(url) => list::verify_from(url, file.as_bytes(), &keys),
            None => list::verify(file.as_bytes(), &keys),
        }
        .unwrap_or_else(|e| panic!("{server}: {e}"));
        assert!(list.contains(&code().hash()), "{server}");
        list.server
    };
    for odd in [
        "null".to_owned(),
        "7".into(),
        "\"https://pro.example.com\"".into(),
        "{}".into(),
        "[]".into(),
        "{\"url\":\"https://pro.example.com\"}".into(),
        "{\"url\":\"https://pro.example.com\",\"keys\":[]}".into(),
        "{\"url\":\"https://pro.example.com\",\"keys\":\"\"}".into(),
        "{\"url\":\"https://pro.example.com\",\"keys\":\"1:abc\"}".into(),
        format!("{{\"url\":\"http://pro.example.com\",\"keys\":\"{good}\"}}"),
        format!("{{\"url\":\"https://pro.example.com/x\",\"keys\":\"{good}\"}}"),
    ] {
        assert_eq!(read(None, &odd), None, "{odd}");
    }
    // What a later version may add beside them is left alone.
    let more = format!("{{\"url\":\"{MOVED}\",\"keys\":\"{good}\",\"colour\":\"teal\"}}");
    assert_eq!(read(None, &more).unwrap().url, MOVED);
    // Without https only on this computer, and only for a list served there (the tests').
    let here = format!("{{\"url\":\"http://127.0.0.1:4651\",\"keys\":\"{good}\"}}");
    assert_eq!(read(None, &here), None);
    assert_eq!(
        read(Some("https://raw.githubusercontent.com/a/b/c/d.json"), &here),
        None
    );
    assert!(read(Some("http://127.0.0.1:4650/d.json"), &here).is_some());
}

#[test]
fn a_format_1_list_names_no_server() {
    let payload = list::payload_v2_with(1, T0, true, Some(&names(HOME, &[key(&SERVER_SEED, 1)])), &[]);
    let file = list::sign(&payload, &TEST_SEED, 3);
    let read = list::verify(file.as_bytes(), &[key(&TEST_SEED, 3)]).unwrap();
    assert_eq!((read.format, read.server), (1, None));
}

// ---- a code entered before there was a server ----------------------------------------------------

#[test]
fn a_code_entered_before_works_on_and_the_app_offers_once_to_sign_the_device_in() {
    let mut kept = entered_before();
    assert_eq!(offer(&kept, T0), None, "no server: nothing to offer");
    assert_eq!(check::asks(&kept, Plan::Check), Asks::List);
    // The owner sets the server up and the list names it: the launch check learns it.
    let day = T0 + 3 * DAY_MS;
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(1, true, Some(&server), &[entry(&code())]);
    assert_eq!(check::at_launch(&kept, day), Plan::Check);
    assert_eq!(
        check::apply(&mut kept, Plan::Check, Fetched::List(&list), day),
        Plan::Nothing
    );
    let status = shown(&kept, day);
    assert!(status.active && status.state == CodeState::On && !status.signed_in);
    assert_eq!(
        status.sign_in,
        Some(Offer {
            until_ms: day + GRACE_MS,
            needed: false,
            prompt: true
        })
    );
    // Nothing is sent to it: this device goes on asking the list.
    assert_eq!(check::server(&kept).unwrap().url, HOME);
    assert_eq!(check::asks(&kept, Plan::Check), Asks::List);
    assert_eq!(kept.device_id, None);
    // Not Now: seen, with the same day. Another check changes neither.
    check::put_off(&mut kept);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), day + 5 * DAY_MS);
    assert_eq!(
        offer(&kept, day + 5 * DAY_MS),
        Some(Offer {
            until_ms: day + GRACE_MS,
            needed: false,
            prompt: false
        })
    );
    // What is kept says all this at the next launch.
    let kept: Kept = serde_json::from_str(&serde_json::to_string(&kept).unwrap()).unwrap();
    assert_eq!(check::server(&kept).unwrap().url, HOME);
    // The 14 days are over: Pro pauses while the app runs, and the list still answers.
    assert_eq!(check::next_wake(&kept, day + 5 * DAY_MS), Some(day + GRACE_MS));
    let late = shown(&kept, day + GRACE_MS);
    assert_eq!(
        (late.state, late.active, late.problem),
        (CodeState::Paused, false, None)
    );
    assert!(late.sign_in.is_some_and(|offer| offer.needed && !offer.prompt));
    assert_eq!(check::next_wake(&kept, day + GRACE_MS), None);
    assert_eq!(check::at_launch(&kept, day + GRACE_MS), Plan::Check);
    let mut kept = kept;
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), day + GRACE_MS + 1);
    assert_eq!(shown(&kept, day + GRACE_MS + 1).state, CodeState::Paused);
}

#[test]
fn signing_in_keeps_the_code_and_asks_the_server_from_then_on() {
    let mut kept = entered_before();
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(1, true, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), T0 + DAY_MS);
    let mut entry = Entry::sign_in(&kept, code()).unwrap();
    assert!(entry.is_sign_in());
    assert_eq!(
        entry.asks(),
        Asks::Server(Server {
            url: HOME.into(),
            keys: vec![key(&SERVER_SEED, 1)]
        })
    );
    // Full: refused; the code and its days stay as they were.
    let before = kept.clone();
    let full = says(Verdict::Limit, &SERVER_SEED);
    assert_eq!(
        entry.answered(&mut kept, Fetched::Server(&full), T0 + DAY_MS),
        Some(Err(EntryError::Limit))
    );
    assert_eq!(kept.code, before.code);
    assert!(shown(&kept, T0 + DAY_MS).active);
    // Room again.
    let mut entry = Entry::sign_in(&kept, code()).unwrap();
    let active = says(Verdict::Active, &SERVER_SEED);
    assert_eq!(
        entry.answered(&mut kept, Fetched::Server(&active), T0 + 2 * DAY_MS),
        Some(Ok(()))
    );
    let status = shown(&kept, T0 + 2 * DAY_MS);
    assert!(status.signed_in && status.active && status.sign_in.is_none());
    assert_eq!(status.checked_ms, T0 + 2 * DAY_MS);
    let code_kept = kept.code.clone().unwrap();
    assert_eq!(code_kept.entered_ms, T0, "it is the code entered then");
    assert_eq!(code_kept.proof, Some(code().proof().to_hex()));
    assert!(matches!(check::asks(&kept, Plan::Check), Asks::Server(_)));
    assert_eq!(check::asks(&kept, Plan::ReadSwitch), Asks::List);
    // The 14 days are over: nothing pauses.
    assert!(shown(&kept, T0 + 40 * DAY_MS).active);
}

#[test]
fn only_the_kept_code_signs_in_and_only_with_a_server() {
    let mut kept = entered_before();
    assert!(Entry::sign_in(&kept, code()).is_none(), "no server");
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(1, true, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), T0);
    assert!(Entry::sign_in(&kept, Code::generate()).is_none(), "another code");
    let mut entry = Entry::sign_in(&kept, code()).unwrap();
    // Remove Code while the server answers: the answer brings no code back.
    check::remove(&mut kept);
    let active = says(Verdict::Active, &SERVER_SEED);
    assert_eq!(
        entry.answered(&mut kept, Fetched::Server(&active), T0),
        Some(Ok(()))
    );
    assert_eq!(kept.code, None);
}

#[test]
fn while_the_switch_is_off_nothing_waits_and_the_days_start_again_when_it_is_on() {
    let mut kept = entered_before();
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let on = publish(1, true, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&on), T0 + DAY_MS);
    assert!(offer(&kept, T0 + DAY_MS).is_some());
    let off = publish(2, false, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&off), T0 + 2 * DAY_MS);
    assert_eq!(offer(&kept, T0 + 2 * DAY_MS), None);
    assert!(shown(&kept, T0 + 90 * DAY_MS).active, "nothing pauses");
    let on = publish(3, true, Some(&server), &[entry(&code())]);
    let later = T0 + 90 * DAY_MS;
    assert_eq!(
        check::apply(&mut kept, Plan::ReadSwitch, Fetched::List(&on), later),
        Plan::Check
    );
    assert_eq!(check::asks(&kept, Plan::Check), Asks::List);
    check::apply(&mut kept, Plan::Check, Fetched::List(&on), later);
    assert_eq!(offer(&kept, later).unwrap().until_ms, later + GRACE_MS);
}

#[test]
fn a_removed_or_expired_code_offers_nothing_and_an_offline_grace_ends_no_later_than_the_offer() {
    let mut kept = entered_before();
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let listed = publish(1, true, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&listed), T0 + DAY_MS);
    // Offline two days later: Pro stays on until the offer's day, not two days longer.
    let mut offline = kept.clone();
    check::apply(&mut offline, Plan::Check, Fetched::List(&listed), T0 + 3 * DAY_MS);
    check::apply(
        &mut offline,
        Plan::Check,
        Fetched::Failed(Problem::Offline),
        T0 + 4 * DAY_MS,
    );
    let status = shown(&offline, T0 + 4 * DAY_MS);
    assert_eq!(
        (status.state, status.until_ms),
        (CodeState::Unchecked, Some(T0 + DAY_MS + GRACE_MS))
    );
    // Removed: nothing to sign in; listed again later, the days start then.
    let removed = publish(2, true, Some(&server), &[]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&removed), T0 + 2 * DAY_MS);
    assert_eq!(shown(&kept, T0 + 2 * DAY_MS).state, CodeState::Removed);
    assert_eq!(offer(&kept, T0 + 2 * DAY_MS), None);
    let again = publish(3, true, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&again), T0 + 30 * DAY_MS);
    assert_eq!(
        offer(&kept, T0 + 30 * DAY_MS).unwrap().until_ms,
        T0 + 30 * DAY_MS + GRACE_MS
    );
    // Past its expiry: nothing to sign in.
    let short = publish(
        4,
        true,
        Some(&server),
        &[EntryV2 {
            expires_ms: Some(T0 + 32 * DAY_MS),
            ..entry(&code())
        }],
    );
    check::apply(&mut kept, Plan::Check, Fetched::List(&short), T0 + 31 * DAY_MS);
    assert!(offer(&kept, T0 + 31 * DAY_MS).is_some());
    let status = shown(&kept, T0 + 32 * DAY_MS);
    assert_eq!((status.state, status.sign_in), (CodeState::Expired, None));
}

// ---- Enter Code -------------------------------------------------------------------------------

#[test]
fn enter_code_with_a_server_known_signs_in_at_once() {
    let mut kept = signed_in();
    check::remove(&mut kept);
    assert_eq!(
        check::server(&kept).unwrap().url,
        HOME,
        "Remove Code forgets no server"
    );
    let mut entry = Entry::enter(&kept, code());
    assert!(matches!(entry.asks(), Asks::Server(_)) && !entry.is_sign_in());
    let active = says(Verdict::Active, &SERVER_SEED);
    assert_eq!(
        entry.answered(&mut kept, Fetched::Server(&active), T0 + DAY_MS),
        Some(Ok(()))
    );
    assert!(shown(&kept, T0 + DAY_MS).signed_in);
}

#[test]
fn a_code_entered_when_only_the_list_knows_the_server_waits_for_the_sign_in() {
    let mut kept = Kept::default();
    let mut enter = Entry::enter(&kept, code());
    assert_eq!(enter.asks(), Asks::List, "no server is known: nothing is sent");
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(0, true, Some(&server), &[entry(&code())]);
    assert_eq!(enter.answered(&mut kept, Fetched::List(&list), T0), Some(Ok(())));
    // Kept, with Pro off and the offer shown at once: no 14 days for a new code.
    let status = shown(&kept, T0);
    assert_eq!((status.state, status.active), (CodeState::Paused, false));
    assert_eq!(
        status.sign_in,
        Some(Offer {
            until_ms: T0,
            needed: true,
            prompt: true
        })
    );
    // A switch that goes off changes nothing for it: a new code always signs in.
    let off = publish(1, false, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&off), T0 + 1);
    assert!(offer(&kept, T0 + 1).is_some_and(|offer| offer.needed));
    // Signed in: on.
    let mut sign_in = Entry::sign_in(&kept, code()).unwrap();
    let active = says(Verdict::Active, &SERVER_SEED);
    assert_eq!(
        sign_in.answered(&mut kept, Fetched::Server(&active), T0 + 2),
        Some(Ok(()))
    );
    assert!(shown(&kept, T0 + 2).active);
    // A code that list doesn't list is refused without the server.
    let mut kept = Kept::default();
    let mut enter = Entry::enter(&kept, Code::generate());
    assert_eq!(
        enter.answered(&mut kept, Fetched::List(&list), T0),
        Some(Err(EntryError::NotListed))
    );
    assert_eq!(kept.code, None);
    assert!(check::server(&kept).is_some(), "the next try knows the server");
}

#[test]
fn a_new_code_waits_no_longer_once_the_owner_gives_the_server_up() {
    let mut kept = Kept::default();
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(0, true, Some(&server), &[entry(&code())]);
    Entry::enter(&kept, code())
        .answered(&mut kept, Fetched::List(&list), T0)
        .unwrap()
        .unwrap();
    assert!(!shown(&kept, T0).active);
    let without = publish(1, true, None, &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&without), T0 + DAY_MS);
    let status = shown(&kept, T0 + DAY_MS);
    assert!(status.active && status.sign_in.is_none());
}

// ---- a server that moves, changes its key, or stops -----------------------------------------------

#[test]
fn a_server_that_moved_is_found_in_the_list_and_asked_at_once() {
    let mut kept = signed_in();
    let day = T0 + DAY_MS;
    assert_eq!(
        check::apply(
            &mut kept,
            Plan::Check,
            Fetched::ServerFailed(Problem::Offline),
            day
        ),
        Plan::FindServer
    );
    assert_eq!(check::asks(&kept, Plan::FindServer), Asks::List);
    // The same database behind another address, with the same key: this device is still signed in.
    let moved = names(MOVED, &[key(&SERVER_SEED, 1)]);
    let list = publish(9, true, Some(&moved), &[entry(&code())]);
    assert_eq!(
        check::apply(&mut kept, Plan::FindServer, Fetched::List(&list), day),
        Plan::Check
    );
    match check::asks(&kept, Plan::Check) {
        Asks::Server(server) => assert_eq!(server.url, MOVED),
        Asks::List => panic!("still signed in"),
    }
    let active = says(Verdict::Active, &SERVER_SEED);
    check::apply(&mut kept, Plan::Check, Fetched::Server(&active), day);
    let status = shown(&kept, day);
    assert!(status.signed_in && status.state == CodeState::On && status.checked_ms == day);
    assert_eq!(status.sign_in, None);
}

#[test]
fn a_server_that_is_only_down_keeps_the_grace_period_and_what_the_owner_did_to_the_code_holds() {
    let mut kept = signed_in();
    let (since, day) = (T0 + 2, T0 + DAY_MS);
    let same = names(HOME, &[key(&SERVER_SEED, 1)]);
    let down = |kept: &mut Kept, list: &List, at| {
        assert_eq!(
            check::apply(kept, Plan::Check, Fetched::ServerFailed(Problem::Offline), at),
            Plan::FindServer
        );
        assert_eq!(
            check::apply(kept, Plan::FindServer, Fetched::List(list), at),
            Plan::Nothing
        );
    };
    let list = publish(9, true, Some(&same), &[entry(&code())]);
    down(&mut kept, &list, day);
    let status = shown(&kept, day);
    assert_eq!(
        (status.state, status.until_ms, status.problem),
        (
            CodeState::Unchecked,
            Some(since + GRACE_MS),
            Some(Problem::Offline)
        ),
        "a list that can be read is no answer from the server"
    );
    assert!(status.signed_in);
    // The list is out of reach too: the same.
    let mut both = kept.clone();
    assert_eq!(
        check::apply(
            &mut both,
            Plan::FindServer,
            Fetched::Failed(Problem::Offline),
            day
        ),
        Plan::Nothing
    );
    assert_eq!(both, kept);
    // The owner set an expiry, then removed the code: both hold though the server is down.
    let ends = EntryV2 {
        expires_ms: Some(day + DAY_MS),
        ..entry(&code())
    };
    down(&mut kept, &publish(10, true, Some(&same), &[ends]), day + 1);
    assert_eq!(shown(&kept, day + 1).until_ms, Some(day + DAY_MS));
    assert_eq!(shown(&kept, day + DAY_MS).state, CodeState::Expired);
    down(&mut kept, &publish(11, true, Some(&same), &[]), day + 2);
    assert_eq!(shown(&kept, day + 2).state, CodeState::Removed);
    // The switch off: nothing is taken away.
    let mut kept = signed_in();
    down(&mut kept, &publish(12, false, Some(&same), &[]), day);
    assert_eq!(shown(&kept, day).state, CodeState::On);
}

#[test]
fn a_new_key_beside_the_old_one_keeps_devices_signed_in_and_another_server_offers_again() {
    let day = T0 + DAY_MS;
    let fails = |kept: &mut Kept| {
        // An answer signed with a key this device doesn't know yet doesn't verify.
        check::apply(kept, Plan::Check, Fetched::ServerFailed(Problem::Invalid), day)
    };
    // The key changes: the list names both for a while.
    let mut kept = signed_in();
    assert_eq!(fails(&mut kept), Plan::FindServer);
    let both = names(HOME, &[key(&SERVER_SEED, 1), key(&OTHER_SEED, 2)]);
    let list = publish(9, true, Some(&both), &[entry(&code())]);
    assert_eq!(
        check::apply(&mut kept, Plan::FindServer, Fetched::List(&list), day),
        Plan::Check
    );
    let by_new = Answer {
        key: key(&OTHER_SEED, 2),
        ..says(Verdict::Active, &OTHER_SEED)
    };
    check::apply(&mut kept, Plan::Check, Fetched::Server(&by_new), day);
    assert!(shown(&kept, day).signed_in);
    // Later the list names only the new one: still the server this device knows.
    let new = names(HOME, &[key(&OTHER_SEED, 2)]);
    let list = publish(10, true, Some(&new), &[entry(&code())]);
    fails(&mut kept);
    check::apply(&mut kept, Plan::FindServer, Fetched::List(&list), day);
    assert!(matches!(check::asks(&kept, Plan::Check), Asks::Server(_)));

    // Another server altogether, with another key and no devices: nobody is locked out, and
    // nobody signed in with it unasked. The list answers, and the offer is made again.
    let mut kept = signed_in();
    assert_eq!(fails(&mut kept), Plan::FindServer);
    let other = names(MOVED, &[key(&OTHER_SEED, 1)]);
    let list = publish(9, true, Some(&other), &[entry(&code())]);
    assert_eq!(
        check::apply(&mut kept, Plan::FindServer, Fetched::List(&list), day),
        Plan::Check
    );
    assert_eq!(check::asks(&kept, Plan::Check), Asks::List);
    assert_eq!(
        check::apply(&mut kept, Plan::Check, Fetched::List(&list), day),
        Plan::Nothing
    );
    let status = shown(&kept, day);
    assert!(status.active && !status.signed_in && status.problem.is_none());
    assert_eq!(
        status.sign_in,
        Some(Offer {
            until_ms: day + GRACE_MS,
            needed: false,
            prompt: true
        })
    );
}

#[test]
fn without_a_server_any_more_the_list_decides_again() {
    let mut kept = signed_in();
    let day = T0 + DAY_MS;
    check::apply(
        &mut kept,
        Plan::Check,
        Fetched::ServerFailed(Problem::Offline),
        day,
    );
    let list = publish(9, true, None, &[entry(&code())]);
    assert_eq!(
        check::apply(&mut kept, Plan::FindServer, Fetched::List(&list), day),
        Plan::Check
    );
    assert_eq!(check::asks(&kept, Plan::Check), Asks::List);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), day);
    let status = shown(&kept, day);
    assert!(status.active && !status.signed_in && status.sign_in.is_none());
    assert_eq!(check::server(&kept), None);
}

#[test]
fn enter_code_follows_a_server_that_moved_or_stopped() {
    let day = T0 + DAY_MS;
    let known = || {
        let mut kept = signed_in();
        check::remove(&mut kept);
        kept
    };
    let step = |kept: &mut Kept, entry: &mut Entry| {
        assert_eq!(
            entry.answered(kept, Fetched::ServerFailed(Problem::Unavailable), day),
            None
        );
        assert_eq!(entry.asks(), Asks::List);
    };
    // Moved: asked at its new address, once.
    let mut kept = known();
    let mut entering = Entry::enter(&kept, code());
    step(&mut kept, &mut entering);
    let moved = names(MOVED, &[key(&OTHER_SEED, 1)]);
    let list = publish(9, true, Some(&moved), &[entry(&code())]);
    assert_eq!(entering.answered(&mut kept, Fetched::List(&list), day), None);
    match entering.asks() {
        Asks::Server(server) => assert_eq!(server.url, MOVED),
        Asks::List => panic!("the new address"),
    }
    let mut fails = entering.clone();
    assert_eq!(
        fails.answered(&mut kept.clone(), Fetched::ServerFailed(Problem::Offline), day),
        Some(Err(EntryError::Offline)),
        "not round and round"
    );
    let active = says(Verdict::Active, &OTHER_SEED);
    assert_eq!(
        entering.answered(&mut kept, Fetched::Server(&active), day),
        Some(Ok(()))
    );
    assert!(shown(&kept, day).signed_in);
    // Only down: why the server didn't answer, whatever the list says.
    let mut kept = known();
    let mut entering = Entry::enter(&kept, code());
    step(&mut kept, &mut entering);
    let same = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(9, true, Some(&same), &[entry(&code())]);
    assert_eq!(
        entering.answered(&mut kept, Fetched::List(&list), day),
        Some(Err(EntryError::Unavailable))
    );
    assert_eq!(kept.code, None);
    // The list out of reach too, or an old copy of it.
    for fetched in [
        Fetched::Failed(Problem::Offline),
        Fetched::List(&publish(0, true, None, &[])),
    ] {
        let mut kept = known();
        let mut entering = Entry::enter(&kept, code());
        step(&mut kept, &mut entering);
        assert_eq!(
            entering.answered(&mut kept, fetched, day),
            Some(Err(EntryError::Unavailable))
        );
        assert!(check::server(&kept).is_some());
    }
    // Stopped: the list decides alone, and the code is on.
    let mut kept = known();
    let mut entering = Entry::enter(&kept, code());
    step(&mut kept, &mut entering);
    let list = publish(9, true, None, &[entry(&code())]);
    assert_eq!(
        entering.answered(&mut kept, Fetched::List(&list), day),
        Some(Ok(()))
    );
    let status = shown(&kept, day);
    assert!(status.active && !status.signed_in && status.sign_in.is_none());
}

#[test]
fn sign_in_this_device_with_a_server_that_stopped_has_nothing_left_to_do() {
    let mut kept = entered_before();
    let server = names(HOME, &[key(&SERVER_SEED, 1)]);
    let list = publish(1, true, Some(&server), &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), T0);
    let mut signing = Entry::sign_in(&kept, code()).unwrap();
    assert_eq!(
        signing.answered(&mut kept, Fetched::ServerFailed(Problem::Offline), T0),
        None
    );
    let list = publish(2, true, None, &[entry(&code())]);
    assert_eq!(
        signing.answered(&mut kept, Fetched::List(&list), T0),
        Some(Ok(()))
    );
    let status = shown(&kept, T0 + 90 * DAY_MS);
    assert!(status.active && status.sign_in.is_none() && !status.signed_in);
}

// ---- the server built in ------------------------------------------------------------------------

#[test]
fn the_server_built_in_holds_while_no_list_names_one() {
    let built_in = Server {
        url: MOVED.into(),
        keys: vec![key(&OTHER_SEED, 1)],
    };
    let mut kept = Kept {
        built_in: Some(built_in.clone()),
        ..Kept::default()
    };
    assert_eq!(check::server(&kept), Some(built_in.clone()));
    assert_eq!(Entry::enter(&kept, code()).asks(), Asks::Server(built_in.clone()));
    // A list that names none leaves it; one that names another comes first; it is never saved.
    let plain = publish(1, false, None, &[]);
    check::apply(&mut kept, Plan::ReadSwitch, Fetched::List(&plain), T0);
    assert_eq!(check::server(&kept), Some(built_in));
    let named = publish(2, false, Some(&names(HOME, &[key(&SERVER_SEED, 1)])), &[]);
    check::apply(&mut kept, Plan::ReadSwitch, Fetched::List(&named), T0);
    assert_eq!(check::server(&kept).unwrap().url, HOME);
    let saved = serde_json::to_string(&kept).unwrap();
    assert!(!saved.contains(MOVED), "{saved}");
    // A code kept from before the build had a server gets the offer, at its first check.
    let mut kept = Kept {
        built_in: Some(Server {
            url: MOVED.into(),
            keys: vec![key(&OTHER_SEED, 1)],
        }),
        ..entered_before()
    };
    assert_eq!(check::asks(&kept, Plan::Check), Asks::List);
    let list = publish(3, true, None, &[entry(&code())]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), T0 + DAY_MS);
    assert_eq!(
        offer(&kept, T0 + DAY_MS).unwrap().until_ms,
        T0 + DAY_MS + GRACE_MS
    );
}

#[test]
fn a_device_the_owner_signed_out_is_not_offered_to_sign_in_unasked() {
    let mut kept = signed_in();
    let day = T0 + DAY_MS;
    let out = says(Verdict::SignedOut, &SERVER_SEED);
    check::apply(&mut kept, Plan::Check, Fetched::Server(&out), day);
    let status = shown(&kept, day);
    assert_eq!((status.state, status.sign_in), (CodeState::SignedOut, None));
    assert_eq!(check::at_launch(&kept, day + DAY_MS), Plan::Nothing);
}
