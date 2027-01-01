//! Accounts (ADR-0057): the golden vectors that the Pro server and the control
//! panel check too (`tests/contract/pro-accounts.json`), and the rules for the
//! account a device is signed in to, with the times spelt out. The keys are
//! TEST SEEDS, never release keys; names, passwords and accounts are invented.

use jf_licence::PublicKey;
use jf_licence::account::{
    self, Account, AccountId, Answer, Device, Key, Name, Outcome, Pass, Password, Request, Secret, ShownCode,
    SignUp,
};
use jf_licence::check::account::acts::{Acts, Failed, Next, Over, Refusal};
use jf_licence::check::account::{
    AccountError, AccountState, Act, Doing, Ended, Joined, Told, apply, asks, at_launch, at_wake, joined,
    leave, let_code_go, network_back, next_wake, no_secret, on_request, status,
};
use jf_licence::check::{
    self, Asks, DAY_MS, Entry, EntryError, Fetched, GRACE_MS, Kept, Plan, Problem, RETRY_MS, SWITCH_READ_MS,
};
use jf_licence::codes::{Code, CodeHash, CodeProof};
use jf_licence::list::{self, EntryV2, List, ServerEntry};
use jf_licence::server::{self, Answer as Checked, AnswerError, Expected, Server, Verdict};
use serde_json::{Value, json};

// ---- the golden vectors --------------------------------------------------------------------------

fn vectors() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contract/pro-accounts.json"
    );
    serde_json::from_slice(&std::fs::read(path).expect("the golden vectors")).expect("their JSON")
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field]
        .as_str()
        .unwrap_or_else(|| panic!("{field} in {value}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn names_read_as_the_server_reads_them() {
    let vectors = vectors();
    for name in vectors["names"].as_array().unwrap() {
        let parsed = Name::parse(text(name, "name")).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(parsed.as_str(), text(name, "kept"));
        assert_eq!(parsed.folded(), text(name, "folded"));
        assert_eq!(hex(&parsed.salt()), text(name, "salt"), "{name}");
        // What the server answers with is the same name.
        assert_eq!(Name::parse(parsed.as_str()), Some(parsed));
    }
    for name in vectors["bad_names"].as_array().unwrap() {
        assert_eq!(Name::parse(text(name, "name")), None, "{name}");
    }
}

#[test]
fn passwords_become_the_keys_the_server_expects() {
    let vectors = vectors();
    for password in vectors["passwords"].as_array().unwrap() {
        let typed = Password::from(text(password, "password"));
        assert_eq!(typed.fits(), password["ok"].as_bool().unwrap(), "{password}");
        if typed.fits() {
            assert_eq!(typed.normalized().as_str(), text(password, "nfkc"));
        }
    }
    assert_eq!(vectors["rounds"], account::ROUNDS);
    for key in vectors["keys"].as_array().unwrap() {
        let salt = Name::parse(text(key, "name")).unwrap().salt();
        assert_eq!(hex(&salt), text(key, "salt"));
        let made = Password::from(text(key, "password")).key(&salt);
        assert_eq!(made.to_hex().as_str(), text(key, "key"), "{key}");
        assert_eq!(Key::from_hex(text(key, "key")), Some(made));
    }
    for verifier in vectors["verifiers"].as_array().unwrap() {
        let id = AccountId::from_hex(text(verifier, "id")).unwrap();
        let key = Key::from_hex(text(verifier, "key")).unwrap();
        assert_eq!(hex(&key.verifier(&id)), text(verifier, "verifier"));
    }
    for secret in vectors["secrets"].as_array().unwrap() {
        let proof = Secret::from_hex(text(secret, "proof")).unwrap();
        assert_eq!(proof.lock().to_hex(), text(secret, "lock"));
    }
}

/// The server key of the vectors.
fn vector_keys(vectors: &Value) -> Vec<PublicKey> {
    jf_licence::parse_public_keys(text(vectors, "server_key")).unwrap()
}

#[test]
fn requests_are_what_the_server_takes() {
    let vectors = vectors();
    let key = |i: usize| Pass::Key(Key::from_hex(text(&vectors["keys"][i], "key")).unwrap());
    let taro = || Name::parse("Taro").unwrap();
    for sample in vectors["requests"].as_array().unwrap() {
        let body: Value = serde_json::from_str(text(sample, "body")).unwrap();
        let code = body.get("code").map(|code| ShownCode {
            hash: CodeHash::from_hex(text(code, "hash")).unwrap(),
            proof: CodeProof::from_hex(text(code, "proof")).unwrap(),
        });
        let id = || AccountId::from_hex(text(&body, "hash")).unwrap();
        let optional = |field: &str| body.get(field).and_then(Value::as_str).map(str::to_owned);
        let request = match text(sample, "path") {
            "make" => Request::Make {
                name: taro(),
                pass: key(0),
                code,
            },
            "sign-in" => Request::SignIn {
                name: taro(),
                pass: key(0),
                code,
                instead_of: optional("instead_of"),
            },
            "code" => Request::Join {
                id: id(),
                code: code.unwrap(),
            },
            "devices" => Request::Devices { id: id() },
            "sign-out" => Request::SignOut {
                id: id(),
                other: optional("other"),
            },
            "password" => Request::Password {
                id: id(),
                name: taro(),
                current: key(0),
                new: key(2),
            },
            "delete" => Request::Delete {
                id: id(),
                name: taro(),
                pass: key(0),
            },
            other => panic!("{other}"),
        };
        let device = server::Device {
            platform: text(&body, "platform").into(),
            os: text(&body, "os").into(),
            model: text(&body, "model").into(),
            app: text(&body, "app").into(),
        };
        let secret = Secret::from_hex(text(&body, "proof")).unwrap();
        let made = request.body(&secret, text(&body, "device"), text(&body, "nonce"), &device);
        assert_eq!(serde_json::from_str::<Value>(&made).unwrap(), body, "{sample}");
        assert_eq!(
            request.path(),
            format!("/v1/account/{}", text(sample, "path")),
            "its path"
        );
    }
}

#[test]
fn every_answer_of_the_server_verifies_and_is_read() {
    let vectors = vectors();
    let keys = vector_keys(&vectors);
    for sample in vectors["answers"].as_array().unwrap() {
        let says = &sample["answer"];
        let (file, nonce, device) = (
            text(sample, "file").as_bytes(),
            text(says, "nonce"),
            text(says, "device"),
        );
        let answer = account::verify_answer(file, &keys, nonce, device).unwrap();
        assert_eq!(serde_json::to_value(answer.result).unwrap(), says["result"]);
        assert_eq!(serde_json::to_value(&answer.account).unwrap(), says["account"]);
        assert_eq!(serde_json::to_value(&answer.list).unwrap(), says["list"]);
        assert_eq!(answer.wait_ms, says["wait_ms"].as_i64());
        assert_eq!(
            (answer.check_at_launch, answer.list_ms, answer.at_ms),
            (
                says["check_at_launch"].as_bool().unwrap(),
                says["list_ms"].as_i64().unwrap(),
                says["at_ms"].as_i64().unwrap()
            )
        );
        // For another request, another device, or from another key, it is none.
        let other = "00".repeat(16);
        for (nonce, device) in [(other.as_str(), device), (nonce, other.as_str())] {
            assert_eq!(
                account::verify_answer(file, &keys, nonce, device),
                Err(AnswerError::NotOurs)
            );
        }
        let impostor = jf_licence::public_key(&[6; 32], keys[0].id);
        assert_eq!(
            account::verify_answer(file, &[impostor], nonce, device),
            Err(AnswerError::BadSignature)
        );
        // An answer about a code is signed in another domain.
        let expected = Expected {
            nonce,
            hash: "",
            device,
        };
        assert_eq!(
            server::verify_answer(file, &keys, &expected),
            Err(AnswerError::BadSignature)
        );
    }
}

#[test]
fn checks_of_an_account_are_answered_as_a_codes() {
    let vectors = vectors();
    let keys = vector_keys(&vectors);
    for sample in vectors["checks"].as_array().unwrap() {
        let says = &sample["answer"];
        let expected = Expected {
            nonce: text(says, "nonce"),
            hash: text(says, "hash"),
            device: text(says, "device"),
        };
        let answer = server::verify_answer(text(sample, "file").as_bytes(), &keys, &expected).unwrap();
        assert_eq!(serde_json::to_value(answer.verdict).unwrap(), says["verdict"]);
        assert_eq!(answer.expires_ms, says["expires_ms"].as_i64());
    }
    // And asked with the account's id and this device's secret.
    let device = server::Device {
        platform: "linux".into(),
        ..server::Device::default()
    };
    let body = account::check_body(
        &AccountId([1; 32]),
        &Secret::from_hex(&"5e".repeat(32)).unwrap(),
        "d",
        "n",
        &device,
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        body,
        json!({
            "hash": "01".repeat(32), "proof": "5e".repeat(32), "device": "d", "nonce": "n",
            "platform": "linux", "os": "", "model": "", "app": ""
        })
    );
}

// ---- the rules -------------------------------------------------------------------------------------

const T0: i64 = 1_796_688_000_000;
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";
const OTHER_CODE: &str = "A1B2C-D3E4F-G5H6J-K7M8N";
const TARO: AccountId = AccountId([0x10; 32]);
const PHONE: &str = "fedcba9876543210fedcba9876543210";

fn code() -> Code {
    Code::parse(CODE).unwrap()
}

/// A server of the tests, with key `id` made from a TEST SEED.
fn server_at(url: &str, seed: u8) -> Server {
    Server {
        url: url.into(),
        keys: vec![jf_licence::public_key(&[seed; 32], seed)],
    }
}

fn home() -> Server {
    server_at("https://pro.example.workers.dev", 5)
}

/// What a device keeps that has read a list naming [`home`] at `T0`.
fn knows_home() -> Kept {
    let mut kept = Kept::default();
    let list = list_of(T0, true, Some(&home()), &[]);
    apply(&mut kept, Plan::ReadSwitch, Fetched::List(&list), T0);
    assert_eq!(check::server(&kept), Some(home()));
    kept
}

fn list_of(updated_ms: i64, check_at_launch: bool, server: Option<&Server>, codes: &[&Code]) -> List {
    let entries: Vec<EntryV2> = codes
        .iter()
        .map(|code| EntryV2 {
            hash: code.hash().to_hex(),
            lock: Some(code.proof().lock().to_hex()),
            added: "2026-12-08".into(),
            ..EntryV2::default()
        })
        .collect();
    let server = server.map(|server| ServerEntry {
        url: server.url.clone(),
        keys: jf_licence::public_key_text(&server.keys[0]),
    });
    let payload = list::payload_v2_with(1, updated_ms, check_at_launch, server.as_ref(), &entries);
    let file = list::sign_v2(&payload, &[7; 32], 3);
    list::verify(file.as_bytes(), &[jf_licence::public_key(&[7; 32], 3)]).unwrap()
}

fn taro(pro: bool, until_ms: Option<i64>) -> Account {
    Account {
        id: TARO,
        name: "Taro".into(),
        pro,
        until_ms,
        limit: Some(3),
        devices: 1,
        code: false,
        temporary: false,
    }
}

fn answer(result: Outcome, account: Option<Account>, at_ms: i64) -> Answer {
    Answer {
        key: home().keys[0],
        result,
        account,
        list: None,
        wait_ms: None,
        check_at_launch: true,
        list_ms: T0,
        at_ms,
    }
}

fn verdict(verdict: Verdict, expires_ms: Option<i64>, check_at_launch: bool, at_ms: i64) -> Checked {
    Checked {
        key: home().keys[0],
        verdict,
        devices: 2,
        limit: Some(4),
        expires_ms,
        check_at_launch,
        list_ms: T0,
        at_ms,
    }
}

fn pass() -> Pass {
    Pass::Key(Key::from_hex(&"ab".repeat(32)).unwrap())
}

fn name() -> Name {
    Name::parse("Taro").unwrap()
}

/// What a device keeps that signed in at `T0` to an account with Pro or not.
fn signed_in(pro: bool, until_ms: Option<i64>) -> Kept {
    let mut kept = knows_home();
    let mut act = Act::sign_in(&kept, name(), pass(), None, T0);
    let ended = act
        .answered(
            &mut kept,
            Told::Answer(&answer(Outcome::Ok, Some(taro(pro, until_ms)), T0)),
            T0,
        )
        .expect("signed in");
    assert!(ended.done());
    kept
}

fn state(kept: &Kept, now_ms: i64) -> AccountState {
    status(kept, now_ms, false).unwrap().state
}

fn check_says(kept: &mut Kept, says: Verdict, expires_ms: Option<i64>, at_ms: i64) {
    let answer = verdict(says, expires_ms, true, at_ms);
    assert_eq!(
        apply(kept, Plan::Check, Fetched::Server(&answer), at_ms),
        Plan::Nothing
    );
}

#[test]
fn signing_in_keeps_the_account_and_each_launch_asks_the_server() {
    let kept = signed_in(true, None);
    let shown = status(&kept, T0, false).unwrap();
    assert_eq!(
        (
            shown.state,
            shown.active,
            shown.name.as_str(),
            shown.devices,
            shown.limit
        ),
        (AccountState::On, true, "Taro", 1, Some(3))
    );
    // What is kept says who, never the secret, and reads back as it was.
    let saved = serde_json::to_string(&kept).unwrap();
    assert_eq!(serde_json::from_str::<Kept>(&saved).unwrap(), kept);
    // The next launch asks; the code's own rules have nothing to ask.
    let day = T0 + DAY_MS;
    assert_eq!(at_launch(&kept, day), Plan::Check);
    assert_eq!(asks(&kept, Plan::Check), Asks::Server(home()));
    assert_eq!(check::at_launch(&kept, day), Plan::Nothing);
    let mut kept = kept;
    check_says(&mut kept, Verdict::Active, Some(day + 30 * DAY_MS), day);
    let shown = status(&kept, day, false).unwrap();
    assert_eq!(
        (shown.checked_ms, shown.expires_ms, shown.devices, shown.limit),
        (day, Some(day + 30 * DAY_MS), 2, Some(4))
    );
}

#[test]
fn an_account_without_pro_stays_signed_in_and_a_check_may_turn_it_on() {
    let mut kept = signed_in(false, None);
    assert_eq!(state(&kept, T0), AccountState::NoPro);
    assert_eq!(
        status(&kept, T0, true).unwrap().state,
        AccountState::Checking,
        "it may turn on"
    );
    check_says(&mut kept, Verdict::NoPro, None, T0 + DAY_MS);
    assert_eq!(state(&kept, T0 + DAY_MS), AccountState::NoPro);
    // Check Again that fails says why; Pro was off and stays off.
    assert_eq!(on_request(&kept), Plan::Check);
    apply(
        &mut kept,
        Plan::Check,
        Fetched::ServerFailed(Problem::Offline),
        T0 + DAY_MS,
    );
    let shown = status(&kept, T0 + DAY_MS, false).unwrap();
    assert_eq!(
        (shown.state, shown.active, shown.problem),
        (AccountState::NoPro, false, Some(Problem::Offline))
    );
    // The owner turned it on.
    check_says(&mut kept, Verdict::Active, None, T0 + 2 * DAY_MS);
    assert_eq!(state(&kept, T0 + 2 * DAY_MS), AccountState::On);
    // And off again, for good or because its time is over.
    check_says(
        &mut kept,
        Verdict::Expired,
        Some(T0 + 2 * DAY_MS),
        T0 + 3 * DAY_MS,
    );
    let shown = status(&kept, T0 + 3 * DAY_MS, false).unwrap();
    assert_eq!(
        (shown.state, shown.expires_ms),
        (AccountState::Expired, Some(T0 + 2 * DAY_MS))
    );
    assert_eq!(on_request(&kept), Plan::Check, "the owner may extend it");
    check_says(&mut kept, Verdict::NoPro, None, T0 + 4 * DAY_MS);
    assert_eq!(state(&kept, T0 + 4 * DAY_MS), AccountState::NoPro);
}

#[test]
fn signed_out_forgotten_and_deleted_all_mean_signing_in_again() {
    for says in [Verdict::SignedOut, Verdict::Unknown, Verdict::NotListed] {
        let mut kept = signed_in(true, None);
        check_says(&mut kept, says, None, T0 + DAY_MS);
        let shown = status(&kept, T0 + DAY_MS, false).unwrap();
        assert_eq!(
            (shown.state, shown.active, shown.name.as_str()),
            (AccountState::SignedOut, false, "Taro"),
            "{says:?}"
        );
        for plan in [
            at_launch(&kept, T0 + 2 * DAY_MS),
            on_request(&kept),
            network_back(&kept),
        ] {
            assert_eq!(plan, Plan::Nothing, "it stops asking");
        }
        assert_eq!(next_wake(&kept, T0 + DAY_MS), None);
        assert_eq!(Act::devices(&kept).map(|act| act.doing()), None);
        // Signing in again brings it back.
        let mut act = Act::sign_in(&kept, name(), pass(), None, T0 + 2 * DAY_MS);
        let ended = act
            .answered(
                &mut kept,
                Told::Answer(&answer(Outcome::Ok, Some(taro(true, None)), T0 + 2 * DAY_MS)),
                T0 + 2 * DAY_MS,
            )
            .unwrap();
        assert!(ended.done() && ended.secret.is_some() && ended.left.is_none());
        assert_eq!(state(&kept, T0 + 2 * DAY_MS), AccountState::On);
    }
}

#[test]
fn without_an_answer_pro_holds_fourteen_days_and_never_past_its_end() {
    let mut kept = signed_in(true, None);
    let failed = T0 + 2 * DAY_MS;
    assert_eq!(
        apply(
            &mut kept,
            Plan::Check,
            Fetched::ServerFailed(Problem::Offline),
            failed
        ),
        Plan::FindServer,
        "the list may name another address"
    );
    let same = list_of(T0, true, Some(&home()), &[]);
    assert_eq!(
        apply(&mut kept, Plan::FindServer, Fetched::List(&same), failed),
        Plan::Nothing
    );
    let shown = status(&kept, failed, false).unwrap();
    assert_eq!(
        (shown.state, shown.active, shown.until_ms, shown.problem),
        (
            AccountState::Unchecked,
            true,
            Some(T0 + GRACE_MS),
            Some(Problem::Offline)
        )
    );
    // Tried again every six hours, when the network comes back, and looked at when the days end.
    assert_eq!(network_back(&kept), Plan::Check);
    assert_eq!(next_wake(&kept, failed + 1), Some(failed + RETRY_MS));
    assert_eq!(at_wake(&kept, failed + RETRY_MS - 1), Plan::Nothing);
    assert_eq!(at_wake(&kept, failed + RETRY_MS), Plan::Check);
    assert_eq!(state(&kept, T0 + GRACE_MS - 1), AccountState::Unchecked);
    let paused = status(&kept, T0 + GRACE_MS, false).unwrap();
    assert_eq!((paused.state, paused.active), (AccountState::Paused, false));
    // Its end comes first when it is sooner.
    let end = T0 + 5 * DAY_MS;
    let mut kept = signed_in(true, Some(end));
    assert_eq!(next_wake(&kept, T0), Some(end), "looked at when it ends");
    apply(
        &mut kept,
        Plan::Check,
        Fetched::ServerFailed(Problem::Unavailable),
        failed,
    );
    assert_eq!(status(&kept, failed, false).unwrap().until_ms, Some(end));
    let shown = status(&kept, end, false).unwrap();
    assert_eq!(
        (shown.state, shown.active, shown.expires_ms),
        (AccountState::Expired, false, Some(end))
    );
}

#[test]
fn a_server_that_moved_is_found_and_another_one_wants_a_sign_in() {
    let mut kept = signed_in(true, None);
    let day = T0 + DAY_MS;
    // The same key at another address: asked at once.
    let moved = server_at("https://pro.example.com", 5);
    apply(
        &mut kept,
        Plan::Check,
        Fetched::ServerFailed(Problem::Offline),
        day,
    );
    let list = list_of(T0 + 1, true, Some(&moved), &[]);
    assert_eq!(
        apply(&mut kept, Plan::FindServer, Fetched::List(&list), day),
        Plan::Check
    );
    assert_eq!(asks(&kept, Plan::Check), Asks::Server(moved));
    check_says(&mut kept, Verdict::Active, None, day);
    assert_eq!(state(&kept, day), AccountState::On);
    // The list names none any more: the days of grace run from the last answer.
    apply(
        &mut kept,
        Plan::Check,
        Fetched::ServerFailed(Problem::Offline),
        day + 1,
    );
    let none = list_of(T0 + 2, true, None, &[]);
    assert_eq!(
        apply(&mut kept, Plan::FindServer, Fetched::List(&none), day + 1),
        Plan::Nothing
    );
    assert_eq!(state(&kept, day + 1), AccountState::Unchecked);
    assert_eq!(at_launch(&kept, day + DAY_MS), Plan::Check);
    assert_eq!(
        asks(&kept, Plan::Check),
        Asks::List,
        "the list may name one again"
    );
    assert_eq!(
        apply(&mut kept, Plan::Check, Fetched::List(&none), day + DAY_MS),
        Plan::Nothing
    );
    let shown = status(&kept, day + DAY_MS, false).unwrap();
    assert_eq!(
        (shown.state, shown.until_ms),
        (AccountState::Unchecked, Some(day + GRACE_MS))
    );
    assert_eq!(state(&kept, day + GRACE_MS), AccountState::Paused);
    // It does: asked again.
    let again = list_of(T0 + 3, true, Some(&home()), &[]);
    assert_eq!(
        apply(&mut kept, Plan::Check, Fetched::List(&again), day + GRACE_MS + 1),
        Plan::Check
    );
    check_says(&mut kept, Verdict::Active, None, day + GRACE_MS + 1);
    // Another server in its place has never heard of this device.
    apply(
        &mut kept,
        Plan::Check,
        Fetched::ServerFailed(Problem::Offline),
        day + GRACE_MS + 2,
    );
    let another = list_of(T0 + 4, true, Some(&server_at("https://new.example.com", 6)), &[]);
    assert_eq!(
        apply(
            &mut kept,
            Plan::FindServer,
            Fetched::List(&another),
            day + GRACE_MS + 2
        ),
        Plan::Nothing
    );
    assert_eq!(state(&kept, day + GRACE_MS + 2), AccountState::SignedOut);
}

#[test]
fn while_the_switch_is_off_nothing_is_taken_away_and_check_again_still_asks() {
    let mut kept = signed_in(true, None);
    let off = list_of(T0 + 1, false, Some(&home()), &[]);
    apply(&mut kept, Plan::ReadSwitch, Fetched::List(&off), T0);
    // Once a day the list is read for the switch, and nothing else is asked.
    assert_eq!(at_launch(&kept, T0 + 1), Plan::Nothing);
    assert_eq!(at_launch(&kept, T0 + SWITCH_READ_MS), Plan::ReadSwitch);
    assert_eq!(asks(&kept, Plan::ReadSwitch), Asks::List);
    assert_eq!(
        state(&kept, T0 + 90 * DAY_MS),
        AccountState::On,
        "no days of grace run"
    );
    // What the server says to Check Again takes nothing away either.
    assert_eq!(on_request(&kept), Plan::Check);
    for says in [Verdict::NoPro, Verdict::SignedOut] {
        let answer = Checked {
            list_ms: T0 + 1,
            ..verdict(says, None, false, T0 + DAY_MS)
        };
        apply(&mut kept, Plan::Check, Fetched::Server(&answer), T0 + DAY_MS);
        assert_eq!(state(&kept, T0 + DAY_MS), AccountState::On);
    }
    // But it can give: an account without Pro asks with the switch off too.
    let mut kept = signed_in(false, None);
    apply(&mut kept, Plan::ReadSwitch, Fetched::List(&off), T0);
    let on = Checked {
        list_ms: T0 + 1,
        ..verdict(Verdict::Active, None, false, T0 + DAY_MS)
    };
    apply(&mut kept, Plan::Check, Fetched::Server(&on), T0 + DAY_MS);
    assert_eq!(state(&kept, T0 + DAY_MS), AccountState::On);
    // The switch on again: the read that sees it asks for a check.
    let list = list_of(T0 + 2, true, Some(&home()), &[]);
    assert_eq!(
        apply(&mut kept, Plan::ReadSwitch, Fetched::List(&list), T0 + 2 * DAY_MS),
        Plan::Check
    );
}

#[test]
fn a_lost_secret_means_signing_in_again_and_a_locked_keystore_does_not() {
    let mut kept = signed_in(true, None);
    no_secret(&mut kept, false, T0 + DAY_MS);
    let shown = status(&kept, T0 + DAY_MS, false).unwrap();
    assert_eq!(
        (shown.state, shown.problem),
        (AccountState::Unchecked, Some(Problem::Unavailable))
    );
    no_secret(&mut kept, true, T0 + DAY_MS);
    assert_eq!(state(&kept, T0 + DAY_MS), AccountState::SignedOut);
}

// ---- what the person does ------------------------------------------------------------------------

#[test]
fn looking_up_finds_the_server_and_says_who_makes_accounts() {
    // Nothing was ever read: the list says where the server is, its status the rest.
    let mut kept = Kept::default();
    let mut act = Act::look_up(&kept);
    assert_eq!((act.asks(), act.request()), (Asks::List, None));
    let list = list_of(T0, true, Some(&home()), &[]);
    assert_eq!(act.answered(&mut kept, Told::List(&list), T0), None);
    assert_eq!(act.asks(), Asks::Server(home()));
    let ended = act
        .answered(&mut kept, Told::Status(Some(SignUp::Open)), T0)
        .unwrap();
    assert!(ended.done() && ended.sign_up == Some(SignUp::Open));
    // It is known from now on.
    assert_eq!(Act::look_up(&kept).asks(), Asks::Server(home()));
    // A list that names none, a server without accounts, and no answer at all.
    let none = list_of(T0, true, None, &[]);
    let mut kept = Kept::default();
    let refused = |kept: &mut Kept, act: &mut Act, told: Told<'_>| {
        act.answered(kept, told, T0).expect("it is over").error
    };
    let mut act = Act::look_up(&kept);
    assert_eq!(
        refused(&mut kept, &mut act, Told::List(&none)),
        Some(AccountError::NoServer)
    );
    let mut act = Act::look_up(&kept);
    assert_eq!(
        refused(&mut kept, &mut act, Told::Failed(Problem::Offline)),
        Some(AccountError::Offline)
    );
    let mut kept = knows_home();
    let mut act = Act::look_up(&kept);
    assert_eq!(
        refused(&mut kept, &mut act, Told::Status(None)),
        Some(AccountError::NoServer)
    );
    let mut act = Act::look_up(&kept);
    assert_eq!(
        act.answered(&mut kept, Told::ServerFailed(Problem::Unavailable), T0),
        None
    );
    assert_eq!(act.asks(), Asks::List, "it may have moved");
    assert_eq!(
        refused(&mut kept, &mut act, Told::Failed(Problem::Offline)),
        Some(AccountError::Unavailable),
        "why the server wasn't asked, not the list"
    );
}

#[test]
fn a_sign_in_that_is_refused_says_why_and_changes_nothing() {
    let mut kept = knows_home();
    for (result, error) in [
        (Outcome::Wrong, AccountError::Wrong),
        (Outcome::Name, AccountError::Name),
        (Outcome::Taken, AccountError::Taken),
        (Outcome::Closed, AccountError::Closed),
        (Outcome::CodeNeeded, AccountError::CodeNeeded),
        (Outcome::CodeInvalid, AccountError::CodeInvalid),
        (Outcome::CodeTaken, AccountError::CodeTaken),
        (Outcome::Blocked, AccountError::Blocked),
        (Outcome::Full, AccountError::Full),
    ] {
        let before = kept.clone();
        let mut act = Act::sign_in(&kept, name(), pass(), None, T0);
        let ended = act
            .answered(&mut kept, Told::Answer(&answer(result, None, T0)), T0)
            .unwrap();
        assert_eq!(ended.error, Some(error));
        assert!(!ended.done() && ended.secret.is_none());
        assert_eq!(kept, before);
    }
    // Too many tries says how long to wait.
    let wait = Answer {
        wait_ms: Some(540_000),
        ..answer(Outcome::Wait, None, T0)
    };
    let mut act = Act::sign_in(&kept, name(), pass(), None, T0);
    let ended = act.answered(&mut kept, Told::Answer(&wait), T0).unwrap();
    assert_eq!(
        (ended.error, ended.wait_ms),
        (Some(AccountError::TooManyTries), Some(540_000))
    );
    // At the limit, the devices: one of them makes room.
    let phone = Device {
        device: PHONE.into(),
        platform: "android".into(),
        os: "Android 15".into(),
        model: "Google Pixel 9".into(),
        app: "0.2.0".into(),
        first_ms: T0,
        last_ms: T0,
    };
    let full = Answer {
        list: Some(vec![phone.clone()]),
        ..answer(Outcome::Limit, Some(taro(true, None)), T0)
    };
    let mut act = Act::make(&kept, name(), pass(), Some(&code()), T0);
    let ended = act.answered(&mut kept, Told::Answer(&full), T0).unwrap();
    assert_eq!(
        (ended.error, ended.devices),
        (Some(AccountError::Limit), Some(vec![phone]))
    );
    assert_eq!(kept.account, None, "made, but this device isn't in");
    let act = Act::sign_in(&kept, name(), pass(), Some(PHONE.into()), T0);
    assert!(
        matches!(act.request(), Some(Request::SignIn { instead_of: Some(device), .. }) if device == PHONE)
    );
}

#[test]
fn a_sign_in_follows_a_server_that_moved() {
    let mut kept = knows_home();
    let mut act = Act::sign_in(&kept, name(), pass(), None, T0);
    let secret = act.secret().cloned().expect("a new secret");
    assert_eq!(
        act.answered(&mut kept, Told::ServerFailed(Problem::Offline), T0),
        None
    );
    // The list still names the same one: it is down.
    let same = list_of(T0, true, Some(&home()), &[]);
    let mut down = act.clone();
    assert_eq!(
        down.answered(&mut kept, Told::List(&same), T0).unwrap().error,
        Some(AccountError::Offline)
    );
    // Another: asked there, once.
    let moved = server_at("https://pro.example.com", 6);
    let list = list_of(T0 + 1, true, Some(&moved), &[]);
    assert_eq!(act.answered(&mut kept, Told::List(&list), T0), None);
    assert_eq!(act.asks(), Asks::Server(moved.clone()));
    let mut gone = act.clone();
    assert_eq!(
        gone.answered(&mut kept, Told::ServerFailed(Problem::Unavailable), T0)
            .unwrap()
            .error,
        Some(AccountError::Unavailable)
    );
    let ok = Answer {
        key: moved.keys[0],
        ..answer(Outcome::Ok, Some(taro(true, None)), T0)
    };
    let ended = act.answered(&mut kept, Told::Answer(&ok), T0).unwrap();
    assert_eq!(ended.secret, Some(secret));
    assert_eq!(asks(&kept, Plan::Check), Asks::Server(moved));
}

/// A device that entered [`CODE`] while only the list was asked, which now
/// names [`home`]; with `proof`, it signed in with it there.
fn with_code(proof: bool) -> Kept {
    let mut kept = Kept::default();
    let list = list_of(T0, true, None, &[&code()]);
    check::enter(&mut kept, &code(), Fetched::List(&list), T0).unwrap();
    let list = list_of(T0 + 1, true, Some(&home()), &[&code()]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&list), T0);
    if proof {
        let mut entry = Entry::sign_in(&kept, code()).unwrap();
        let active = Checked {
            list_ms: T0 + 1,
            ..verdict(Verdict::Active, None, true, T0)
        };
        assert_eq!(
            entry.answered(&mut kept, Fetched::Server(&active), T0),
            Some(Ok(()))
        );
    }
    assert!(check::status(&kept, T0, false).unwrap().active);
    kept
}

/// An `ok` from a server that read the newest list of [`with_code`].
fn ok(account: Account) -> Answer {
    Answer {
        list_ms: T0 + 1,
        ..answer(Outcome::Ok, Some(account), T0)
    }
}

#[test]
fn a_code_kept_here_goes_along_and_goes_once_the_accounts_pro_works() {
    // Signed in with the code: its proof is kept beside its hash.
    let mut kept = with_code(true);
    let mut act = Act::sign_in(&kept, name(), pass(), None, T0);
    assert_eq!(
        act.request().unwrap().code(),
        Some(&ShownCode::of(&code())),
        "the code goes along"
    );
    assert!(!act.wants_kept_code());
    let joined = Account {
        code: true,
        ..taro(true, None)
    };
    assert!(
        act.answered(&mut kept, Told::Answer(&ok(joined)), T0)
            .unwrap()
            .done()
    );
    let gone = let_code_go(&mut kept, T0).expect("its part is done");
    assert!(gone.signed_in && gone.hash == code().hash().to_hex());
    assert!(kept.code.is_none() && let_code_go(&mut kept, T0).is_none());
    assert!(status(&kept, T0, false).unwrap().from_code);

    // Never signed in with it: only the code itself says how to show it.
    let mut kept = with_code(false);
    let mut act = Act::sign_in(&kept, name(), pass(), None, T0);
    assert!(act.wants_kept_code() && act.request().unwrap().code().is_none());
    act.take_kept_code(Some(ShownCode::of(&code())));
    assert!(!act.wants_kept_code());
    // It can't be joined, and the account has no Pro: both stay, and the code works on.
    assert!(
        act.answered(&mut kept, Told::Answer(&ok(taro(false, None))), T0)
            .unwrap()
            .done()
    );
    assert!(let_code_go(&mut kept, T0).is_none());
    assert!(check::status(&kept, T0, false).unwrap().active);
    assert_eq!(state(&kept, T0), AccountState::NoPro);
    assert_eq!(check::at_launch(&kept, T0 + DAY_MS), Plan::Check);
    assert_eq!(at_launch(&kept, T0 + DAY_MS), Plan::Check);
    // The owner turns the account's Pro on: the code has done its part.
    let active = Checked {
        list_ms: T0 + 1,
        ..verdict(Verdict::Active, None, true, T0 + DAY_MS)
    };
    apply(&mut kept, Plan::Check, Fetched::Server(&active), T0 + DAY_MS);
    assert!(let_code_go(&mut kept, T0 + DAY_MS).is_some());

    // A code that no longer works goes nowhere.
    let mut kept = with_code(true);
    let removed = list_of(T0 + 2, true, None, &[]);
    check::apply(&mut kept, Plan::Check, Fetched::List(&removed), T0);
    kept.server = with_code(false).server;
    let act = Act::sign_in(&kept, name(), pass(), None, T0);
    assert!(act.request().unwrap().code().is_none() && !act.wants_kept_code());
}

#[test]
fn an_account_is_made_with_the_code_typed_or_the_one_kept_here() {
    let typed = Code::parse(OTHER_CODE).unwrap();
    let kept = with_code(true);
    let act = Act::make(&kept, name(), pass(), Some(&typed), T0);
    assert_eq!(act.request().unwrap().code(), Some(&ShownCode::of(&typed)));
    // The one kept here can't be joined: where anyone makes accounts, it is made without.
    let mut kept = with_code(true);
    let mut act = Act::make(&kept, name(), pass(), None, T0);
    assert!(act.request().unwrap().code().is_some());
    let invalid = answer(Outcome::CodeInvalid, None, T0);
    assert_eq!(act.answered(&mut kept, Told::Answer(&invalid), T0), None);
    assert!(act.request().unwrap().code().is_none() && !act.wants_kept_code());
    let mut open = act.clone();
    let ended = open.answered(&mut kept, Told::Answer(&ok(taro(false, None))), T0);
    assert!(ended.unwrap().done());
    assert!(kept.code.is_some() && let_code_go(&mut kept, T0).is_none());
    // Where a code is needed, the person hears what is wrong with theirs.
    let ended = act.answered(
        &mut kept,
        Told::Answer(&answer(Outcome::CodeNeeded, None, T0)),
        T0,
    );
    assert_eq!(ended.unwrap().error, Some(AccountError::CodeInvalid));
    // A typed one that is refused is the person's to change.
    let mut act = Act::make(&kept, name(), pass(), Some(&typed), T0);
    let taken = answer(Outcome::CodeTaken, None, T0);
    let ended = act.answered(&mut kept, Told::Answer(&taken), T0);
    assert_eq!(ended.unwrap().error, Some(AccountError::CodeTaken));
}

#[test]
fn a_device_manages_its_account() {
    let mut kept = signed_in(true, None);
    let mut act = Act::devices(&kept).unwrap();
    assert_eq!(
        (act.doing(), act.secret()),
        (Doing::LoadingDevices, None),
        "with the secret kept"
    );
    let phone = Device {
        device: PHONE.into(),
        platform: "android".into(),
        os: "Android 15".into(),
        model: "Pixel 9".into(),
        app: "0.2.0".into(),
        first_ms: T0,
        last_ms: T0,
    };
    let two = Answer {
        list: Some(vec![phone.clone()]),
        ..answer(
            Outcome::Ok,
            Some(Account {
                devices: 2,
                temporary: true,
                ..taro(true, Some(T0 + 9 * DAY_MS))
            }),
            T0 + 1,
        )
    };
    let ended = act.answered(&mut kept, Told::Answer(&two), T0 + 1).unwrap();
    assert_eq!(ended.devices, Some(vec![phone]));
    // The answer is as good as a check.
    let shown = status(&kept, T0 + 1, false).unwrap();
    assert_eq!(
        (shown.devices, shown.expires_ms, shown.checked_ms),
        (2, Some(T0 + 9 * DAY_MS), T0 + 1)
    );
    assert!(shown.temporary_password, "the person should choose one");
    // All others, or one of them.
    assert!(matches!(
        Act::sign_out(&kept, None).unwrap().request(),
        Some(Request::SignOut { other: None, .. })
    ));
    // A new password: with the name's own salt, whatever was typed at the sign-in.
    let mut act = Act::change_password(&kept, pass(), pass()).unwrap();
    let wrong = answer(Outcome::Wrong, None, T0);
    assert_eq!(
        act.clone()
            .answered(&mut kept, Told::Answer(&wrong), T0)
            .unwrap()
            .error,
        Some(AccountError::Wrong)
    );
    let changed = answer(Outcome::Ok, Some(taro(true, None)), T0 + 2);
    assert!(
        act.answered(&mut kept, Told::Answer(&changed), T0 + 2)
            .unwrap()
            .done()
    );
    assert!(!status(&kept, T0 + 2, false).unwrap().temporary_password);
    // Signed out from another device meanwhile: that is what it learns.
    let mut signed_out = kept.clone();
    let mut act = Act::devices(&signed_out).unwrap();
    let ended = act
        .answered(
            &mut signed_out,
            Told::Answer(&answer(Outcome::SignedOut, None, T0)),
            T0,
        )
        .unwrap();
    assert!(ended.signed_out && ended.error.is_none() && !ended.done());
    assert_eq!(state(&signed_out, T0), AccountState::SignedOut);
    // Another server in its place says the same by being there.
    let mut elsewhere = kept.clone();
    let mut act = Act::devices(&elsewhere).unwrap();
    act.answered(&mut elsewhere, Told::ServerFailed(Problem::Offline), T0);
    let list = list_of(T0 + 1, true, Some(&server_at("https://new.example.com", 6)), &[]);
    let ended = act.answered(&mut elsewhere, Told::List(&list), T0).unwrap();
    assert!(ended.signed_out);
    // Deleted, or signed out here: nothing is left of it.
    let mut deleted = kept.clone();
    let mut act = Act::delete(&deleted, pass()).unwrap();
    let ended = act
        .answered(&mut deleted, Told::Answer(&answer(Outcome::Ok, None, T0)), T0)
        .unwrap();
    assert!(ended.deleted && deleted.account.is_none());
    assert_eq!(leave(&mut kept), Some(TARO));
    assert!(kept.account.is_none() && leave(&mut kept).is_none());
}

#[test]
fn signing_in_to_another_account_leaves_the_one_before() {
    let mut kept = signed_in(true, None);
    let mio = Account {
        id: AccountId([0x20; 32]),
        name: "Mio".into(),
        ..taro(true, None)
    };
    let mut act = Act::sign_in(&kept, Name::parse("mio").unwrap(), pass(), None, T0);
    let ended = act
        .answered(&mut kept, Told::Answer(&answer(Outcome::Ok, Some(mio), T0)), T0)
        .unwrap();
    assert_eq!(ended.left, Some(TARO));
    assert_eq!(status(&kept, T0, false).unwrap().name, "Mio");
}

#[test]
fn enter_code_while_signed_in_joins_it_or_keeps_it_here() {
    let ended = |kept: &mut Kept, told: Told<'_>| {
        let mut act = Act::join(kept, &code()).expect("signed in");
        assert_eq!(act.doing(), Doing::Joining);
        act.answered(kept, told, T0).expect("it is over")
    };
    let joined_to = Account {
        code: true,
        ..taro(true, Some(T0 + 30 * DAY_MS))
    };
    // Joined: the account's Pro is on, and no code is kept.
    let mut kept = signed_in(false, None);
    let done = ended(&mut kept, Told::Answer(&answer(Outcome::Ok, Some(joined_to), T0)));
    assert_eq!(joined(&kept, &done, T0), Joined::Yes);
    assert_eq!(state(&kept, T0), AccountState::On);
    // It can't be, and the account gives no Pro: the code is entered for this device.
    for result in [Outcome::CodeInvalid, Outcome::CodeTaken, Outcome::SignedOut] {
        let mut kept = signed_in(false, None);
        let refused = ended(&mut kept, Told::Answer(&answer(result, None, T0)));
        assert_eq!(joined(&kept, &refused, T0), Joined::EnterHere, "{result:?}");
    }
    // It can't be, and Pro works without it: refused.
    for (result, error) in [
        (Outcome::CodeInvalid, EntryError::NotListed),
        (Outcome::CodeTaken, EntryError::Taken),
    ] {
        let mut kept = signed_in(true, None);
        let refused = ended(&mut kept, Told::Answer(&answer(result, None, T0)));
        assert_eq!(joined(&kept, &refused, T0), Joined::Refused(error));
    }
    // No answer is no reason to keep it here instead.
    let mut kept = signed_in(false, None);
    let mut act = Act::join(&kept, &code()).unwrap();
    act.answered(&mut kept, Told::ServerFailed(Problem::Offline), T0);
    let list = list_of(T0, true, Some(&home()), &[]);
    let refused = act.answered(&mut kept, Told::List(&list), T0).unwrap();
    assert_eq!(joined(&kept, &refused, T0), Joined::Refused(EntryError::Offline));
    assert!(Act::join(&knows_home(), &code()).is_none(), "not signed in");
    assert!(joined(&kept, &Ended::default(), T0) == Joined::Yes);
}

// ---- what runs, and what is shown of it ------------------------------------------------------------

/// Hands `says` to the act `number`, which is then over.
fn over(acts: &mut Acts, kept: &mut Kept, number: u64, says: &Answer) -> Over {
    match acts.take(kept, number, Told::Answer(says), T0) {
        Next::Over(over) => *over,
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_cannot_be_right_is_refused_before_anything_runs() {
    let (mut acts, kept) = (Acts::default(), knows_home());
    let short = || Pass::Word(Password::from("1234567"));
    for (refused, error) in [
        (
            acts.sign_in(&kept, "two words", pass(), None, T0),
            AccountError::Name,
        ),
        // No account has such a password: saying more would tell what isn't known.
        (
            acts.sign_in(&kept, "Taro", short(), None, T0),
            AccountError::Wrong,
        ),
        (
            acts.make(&kept, "Taro", short(), None, T0),
            AccountError::Password,
        ),
        (
            acts.make(&kept, "Taro", pass(), Some("nope"), T0),
            AccountError::CodeInvalid,
        ),
    ] {
        assert_eq!(refused, Err(Refusal::Error(error)));
    }
    assert_eq!(
        (acts.error(), acts.doing()),
        (Some(AccountError::CodeInvalid), None)
    );
    // Without an account there is nothing to manage, and that is no error of what was typed.
    acts.forget_error();
    assert_eq!(acts.load_devices(&kept), Err(Refusal::NotSignedIn));
    assert_eq!(acts.delete(&kept, pass()), Err(Refusal::NotSignedIn));
    assert_eq!(acts.error(), None);
    // Spaces around a name are the keyboard's, and a blank code is none.
    let number = acts
        .make(&kept, " Taro ", pass(), Some("  "), T0)
        .unwrap()
        .unwrap();
    assert!(matches!(
        acts.act(number).unwrap().request(),
        Some(Request::Make { name, code: None, .. }) if name.as_str() == "Taro"
    ));
}

#[test]
fn the_same_thing_runs_once_and_an_open_sheets_look_up_never_speaks_over_the_person() {
    let (mut acts, mut kept) = (Acts::default(), knows_home());
    let look = acts.look_up(&kept).unwrap();
    assert_eq!(acts.look_up(&kept), None, "it runs already");
    assert_eq!(acts.doing(), Some(Doing::LookingUp));
    let sign_in = acts.sign_in(&kept, "Taro", pass(), None, T0).unwrap().unwrap();
    assert_eq!(acts.sign_in(&kept, "Taro", pass(), None, T0), Ok(None));
    assert_eq!(acts.doing(), Some(Doing::SigningIn));
    // The look-up fails while the person signs in: whoever asked hears it, and the sheet doesn't.
    let failed = match acts.take(&mut kept, look, Told::Status(None), T0) {
        Next::Over(over) => over.failed,
        other => panic!("{other:?}"),
    };
    assert_eq!(failed, Some(Failed::Error(AccountError::NoServer)));
    assert_eq!((acts.error(), acts.doing()), (None, Some(Doing::SigningIn)));
    let done = over(
        &mut acts,
        &mut kept,
        sign_in,
        &answer(Outcome::Ok, Some(taro(true, None)), T0),
    );
    assert!(done.failed.is_none() && done.keep.is_some() && done.leave.is_none());
    assert_eq!(acts.doing(), None);
    assert!(matches!(
        acts.take(&mut kept, sign_in, Told::Failed(Problem::Offline), T0),
        Next::Nothing
    ));
}

#[test]
fn the_devices_of_a_refusal_go_with_it_and_an_accounts_own_stay() {
    let (mut acts, mut kept) = (Acts::default(), knows_home());
    let phone = Device {
        device: PHONE.into(),
        platform: "android".into(),
        os: String::new(),
        model: String::new(),
        app: String::new(),
        first_ms: T0,
        last_ms: T0,
    };
    let listed = |result| Answer {
        list: Some(vec![phone.clone()]),
        ..answer(result, Some(taro(true, None)), T0)
    };
    let number = acts.sign_in(&kept, "Taro", pass(), None, T0).unwrap().unwrap();
    over(&mut acts, &mut kept, number, &listed(Outcome::Limit));
    assert_eq!(acts.devices().map(<[Device]>::len), Some(1));
    acts.forget_error();
    assert_eq!((acts.error(), acts.devices()), (None, None));
    let number = acts.sign_in(&kept, "Taro", pass(), None, T0).unwrap().unwrap();
    over(
        &mut acts,
        &mut kept,
        number,
        &answer(Outcome::Ok, Some(taro(true, None)), T0),
    );
    let number = acts.load_devices(&kept).unwrap().unwrap();
    over(&mut acts, &mut kept, number, &listed(Outcome::Ok));
    // A wrong password elsewhere on the page leaves them.
    let number = acts.delete(&kept, pass()).unwrap().unwrap();
    over(&mut acts, &mut kept, number, &answer(Outcome::Wrong, None, T0));
    acts.forget_error();
    assert!(acts.devices().is_some());
    // Signed out elsewhere: they are nobody's here, and the state says why.
    let number = acts.load_devices(&kept).unwrap().unwrap();
    let out = over(
        &mut acts,
        &mut kept,
        number,
        &answer(Outcome::SignedOut, None, T0),
    );
    assert_eq!(out.failed, Some(Failed::SignedOut));
    assert_eq!((acts.error(), acts.devices()), (None, None));
}

#[test]
fn signing_out_while_a_sign_in_runs_undoes_it() {
    let (mut acts, mut kept) = (Acts::default(), knows_home());
    let number = acts.sign_in(&kept, "Taro", pass(), None, T0).unwrap().unwrap();
    let secret = acts.act(number).unwrap().secret().cloned();
    assert_eq!(acts.leave(&mut kept), Ok(None), "there is nothing to leave yet");
    assert_eq!(acts.doing(), None);
    // The server signed this device in all the same: it leaves with the secret it had then.
    let ok = answer(Outcome::Ok, Some(taro(true, None)), T0);
    let undone = over(&mut acts, &mut kept, number, &ok);
    let leave = undone.leave.expect("it leaves");
    assert_eq!((leave.id, leave.server, leave.secret), (TARO, home(), secret));
    assert!(undone.keep.is_none() && kept.account.is_none());
    // Refused by the server: nothing to undo. With nothing at all, nothing to sign out of.
    let number = acts.sign_in(&kept, "Taro", pass(), None, T0).unwrap().unwrap();
    acts.leave(&mut kept).unwrap();
    let wrong = over(&mut acts, &mut kept, number, &answer(Outcome::Wrong, None, T0));
    assert!(wrong.leave.is_none() && acts.error().is_none());
    assert_eq!(acts.leave(&mut kept), Err(Refusal::NotSignedIn));
    // Signed in, it leaves with the secret that is kept.
    let mut kept = signed_in(true, None);
    let leave = acts.leave(&mut kept).unwrap().expect("it leaves");
    assert_eq!((leave.id, leave.secret), (TARO, None));
}

#[test]
fn what_v0_1_2_kept_reads_as_before() {
    let old = json!({
        "code": {
            "hash": code().hash().to_hex(), "suffix": "0CBND", "entered_ms": T0, "removed": false,
            "checked_ms": T0, "problem": null, "attempt_ms": T0, "proof": null, "expires_ms": null,
            "expired": false, "signed_in": false, "signed_out": false, "server_key": null,
            "sign_in_by_ms": null, "offer_seen": false
        },
        "check_at_launch": true, "newest_list_ms": T0, "switch_read_ms": null,
        "device_id": "00112233445566778899aabbccddeeff", "server": null
    });
    let kept: Kept = serde_json::from_value(old).unwrap();
    assert_eq!(kept.account, None);
    assert!(check::status(&kept, T0, false).unwrap().active);
    assert_eq!(status(&kept, T0, false), None);
}
