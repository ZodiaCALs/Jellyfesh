//! Jellyfesh Pro accounts (ADR-0057) in the core, end to end against the mock Pro server: what is sent,
//! what is kept and where, what the slice says, and the account's checks at launch. The rules with
//! explicit times are in `core/jf-licence/tests/accounts.rs`. Names, passwords and codes are made up.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use jf_core::{
    AccountError, AccountState, AccountTask, CodeError, CodeProblem, CodeState, Command, Config,
    Distribution, Event, Password, ProAccount, ProSnapshot, ProSource, SecretError, SecretStore, SignUp,
};
use jf_licence::account::{Key, Name};
use jf_licence::check::{DAY_MS, GRACE_MS, Kept};
use jf_licence::codes::Code;
use serde_json::Value;

const T0: i64 = 1_796_688_000_000;
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";
const PASSWORD: &str = "correct horse battery staple";
const PHONE: &str = "fedcba9876543210fedcba9876543210";
const ACCOUNT_SECRET: &str = "jellyfesh/~pro-account";
const CODE_SECRET: &str = "jellyfesh/~pro-code";

fn code() -> Code {
    Code::parse(CODE).unwrap()
}

/// The owner's list of [`CODE`], naming a server that knows it.
fn owner() -> (CodeList, ProServer) {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), Some(3), None)], true);
    list.name_server(Some(&server));
    (list, server)
}

/// A direct download at `at` that only the list tells of the server, whose clock says the same.
fn launch(list: &CodeList, server: &ProServer, at: i64) -> impl FnOnce(&mut Config) + use<> {
    server.set_now(at);
    let direct = list.direct(at);
    move |c: &mut Config| {
        direct(c);
        c.device = jf_core::DeviceDetails {
            platform: "linux".into(),
            os: "Example Linux 24.04".into(),
            model: "Example Laptop".into(),
        };
    }
}

fn pro(env: &Env) -> Arc<ProSnapshot> {
    env.core.snapshot().pro
}

/// Waits until the slice passes `check`, and returns it.
fn pro_until(env: &Env, check: impl Fn(&ProSnapshot) -> bool) -> Arc<ProSnapshot> {
    assert!(
        until(Duration::from_secs(30), || check(&pro(env))),
        "the slice never got there: {:?}",
        pro(env)
    );
    pro(env)
}

/// Sends a command and waits until nothing is being done with accounts and the slice passes `check`.
fn run(env: &Env, command: Command, check: impl Fn(&ProSnapshot) -> bool) -> Arc<ProSnapshot> {
    env.run(
        command,
        |e| matches!(e, Event::Pro(p) if p.account_task.is_none() && !p.entering && check(p)),
    );
    pro(env)
}

fn sign_in(name: &str, password: &str) -> Command {
    Command::SignInAccount {
        name: name.into(),
        password: password.into(),
        instead_of: None,
    }
}

fn make(name: &str, code: Option<&str>) -> Command {
    Command::MakeAccount {
        name: name.into(),
        password: PASSWORD.into(),
        code: code.map(str::to_owned),
    }
}

fn account(env: &Env) -> ProAccount {
    pro(env).account.clone().expect("signed in")
}

/// Waits for the account to be in `state` with no check running.
fn settled(env: &Env, state: AccountState) -> ProAccount {
    pro_until(env, |p| p.account.as_ref().is_some_and(|a| a.state == state));
    account(env)
}

/// The JSON bodies sent to `path`.
fn bodies(server: &ProServer, path: &str) -> Vec<Value> {
    let requests = server.server.with_path(path);
    requests
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

fn kept_file(env: &Env) -> String {
    std::fs::read_to_string(env.dir.path().join("data/pro-code.json")).unwrap_or_default()
}

fn secret(env: &Env, name: &str) -> Option<String> {
    env.secrets.get(name).unwrap()
}

#[test]
fn the_sheet_finds_the_server_and_says_nothing_about_the_person() {
    let (list, server) = owner();
    let env = Env::with(launch(&list, &server, T0));
    let before = pro(&env);
    assert!(before.accounts && before.account.is_none() && before.sign_up.is_none());
    assert_eq!(list.reads(), 0, "nothing is read before the sheet opens");
    let found = run(&env, Command::LookForAccounts, |p| p.sign_up.is_some());
    assert_eq!(
        (found.sign_up, found.account_error),
        (Some(SignUp::WithCode), None)
    );
    let requests = server.server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        (requests[0].method.as_str(), requests[0].target.as_str()),
        ("GET", "/v1/status")
    );
    assert!(requests[0].body.is_empty());
    // The server is known now: the list is not read again, and the owner's new choice shows.
    server.accounts(|a| a.sign_up = Some("open"));
    run(&env, Command::LookForAccounts, |p| {
        p.sign_up == Some(SignUp::Open)
    });
    assert_eq!(list.reads(), 1);
    // A server that knows no accounts, and one that doesn't answer.
    server.accounts(|a| a.sign_up = None);
    let error = env.fails(Command::LookForAccounts);
    assert!(error.contains("no Pro server"), "{error}");
    assert_eq!(pro(&env).account_error, Some(AccountError::NoServer));
    server.answer(ListMode::Status(503));
    env.fails(Command::LookForAccounts);
    assert_eq!(pro(&env).account_error, Some(AccountError::Unavailable));
    assert_eq!(list.reads(), 2, "it may have moved");
    run(&env, Command::ForgetAccountError, |p| p.account_error.is_none());
    // No server at all: a code still works.
    let alone = CodeList::start(&[&code()], true);
    let env = Env::with(alone.direct(T0));
    env.fails(Command::LookForAccounts);
    assert_eq!(pro(&env).account_error, Some(AccountError::NoServer));
    env.fails(sign_in("Taro", PASSWORD));
    assert_eq!(pro(&env).account_error, Some(AccountError::NoServer));
}

#[test]
fn an_account_made_with_a_code_has_its_pro_and_every_launch_asks_about_it() {
    let (list, server) = owner();
    let env = Env::with(launch(&list, &server, T0));
    // What can't be right is refused without asking anyone.
    for (command, error) in [
        (make("two words", None), AccountError::Name),
        (make("ab", None), AccountError::Name),
        (make("Taro", Some("not a code")), AccountError::CodeInvalid),
        (
            Command::MakeAccount {
                name: "Taro".into(),
                password: "1234567".into(),
                code: None,
            },
            AccountError::Password,
        ),
        (sign_in("Taro", "1234567"), AccountError::Wrong),
    ] {
        env.fails(command);
        assert_eq!(pro(&env).account_error, Some(error));
    }
    assert!(server.server.requests().is_empty() && list.reads() == 0);
    // This server wants a code.
    env.fails(make("Taro", None));
    assert_eq!(pro(&env).account_error, Some(AccountError::CodeNeeded));
    let made = run(&env, make("  Taro ", Some("7k3qf 9xh2m r4twz ocbnd")), |p| {
        p.active
    });
    assert_eq!(made.source, ProSource::Account { name: "Taro".into() });
    assert_eq!((made.account_error, made.code.is_none()), (None, true));
    let taro = account(&env);
    assert_eq!(
        (taro.state, taro.from_code, taro.devices, taro.limit),
        (AccountState::On, true, 1, Some(3))
    );
    assert!(!taro.temporary_password && taro.checked_at_ms == T0);

    // What was sent: a key made from the password, this device's new secret, and the code's hash and
    // proof. Never the password or the code.
    let request = server.server.with_path("/v1/account/make").pop().unwrap();
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    let name = Name::parse("taro").unwrap();
    let key = Password::from(PASSWORD).key(&name.salt());
    assert_eq!(
        (
            body["name"].as_str(),
            Key::from_hex(body["key"].as_str().unwrap())
        ),
        (Some("Taro"), Some(key.clone()))
    );
    assert_eq!(body["code"]["proof"], code().proof().to_hex());
    assert_eq!(body["model"], "Example Laptop");
    let sent = String::from_utf8_lossy(&request.body).to_lowercase();
    assert!(!sent.contains("horse") && !sent.contains("7k3qf"), "{sent}");

    // What is kept: the secret in the keystore, the rest in the file, and nothing of the password.
    let proof = body["proof"].as_str().unwrap().to_owned();
    assert!(until(Duration::from_secs(10), || {
        secret(&env, ACCOUNT_SECRET).as_ref() == Some(&proof)
    }));
    assert_eq!(secret(&env, CODE_SECRET), None, "the code is the account's");
    let file = kept_file(&env);
    assert!(file.contains("Taro"));
    for never in [proof.as_str(), key.to_hex().as_str(), "horse", "7K3QF"] {
        assert!(!file.contains(never), "{never} in {file}");
    }

    // The next launch asks the server, with the account's id and this device's secret.
    let id = server.accounts(|a| a.named("taro").id.to_hex());
    let env = env.restart_with(launch(&list, &server, T0 + DAY_MS));
    pro_until(&env, |p| {
        p.account.as_ref().is_some_and(|a| a.checked_at_ms == T0 + DAY_MS)
    });
    let checks = bodies(&server, "/v1/check");
    assert_eq!(checks.len(), 1);
    assert_eq!(
        (checks[0]["hash"].as_str(), checks[0]["proof"].as_str()),
        (Some(id.as_str()), Some(proof.as_str()))
    );
    assert_eq!(list.reads(), 1, "only to find the server");
    // The owner blocks it: this device is signed out, and asks no more.
    server.accounts(|a| a.named("taro").blocked = true);
    let env = env.restart_with(launch(&list, &server, T0 + 2 * DAY_MS));
    settled(&env, AccountState::SignedOut);
    let after = pro(&env);
    assert!(!after.active && after.source == ProSource::None);
    assert_eq!(account(&env).name, "Taro", "the app says whose it was");
    let asked = server.server.requests().len();
    let env = env.restart_with(launch(&list, &server, T0 + 3 * DAY_MS));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(server.server.requests().len(), asked);
    env.fails(sign_in("Taro", PASSWORD));
    assert_eq!(pro(&env).account_error, Some(AccountError::Blocked));
}

#[test]
fn signing_in_asks_for_the_right_password_and_makes_room_at_the_limit() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("山田太郎", PASSWORD, true, Some(2));
        a.tries = 2;
    });
    for device in [PHONE, "aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb"] {
        server.accounts(|a| a.sign_in_elsewhere("山田太郎", device, T0 - DAY_MS));
    }
    let env = Env::with(launch(&list, &server, T0));
    for (name, password) in [("山田太郎", "another password"), ("花子さん", PASSWORD)] {
        let error = env.fails(sign_in(name, password));
        assert!(
            error.contains("name or the password"),
            "never which of them: {error}"
        );
        assert_eq!(pro(&env).account_error, Some(AccountError::Wrong));
    }
    env.fails(sign_in("花子さん", PASSWORD));
    let refused = pro(&env);
    assert_eq!(
        (refused.account_error, refused.account_wait_ms),
        (Some(AccountError::TooManyTries), Some(540_000))
    );
    // Full: the devices it is signed in on, and this one in the place of one of them.
    env.fails(sign_in("山田太郎", PASSWORD));
    let refused = pro(&env);
    assert_eq!(
        (refused.account_error, refused.account_wait_ms),
        (Some(AccountError::Limit), None)
    );
    let devices = refused.account_devices.clone().unwrap();
    assert_eq!(devices.len(), 2);
    assert!(
        devices
            .iter()
            .all(|d| !d.this_device && d.model == "Pixel 9" && d.os == "Android 15")
    );
    assert!(refused.account.is_none() && !refused.active);
    let signed_in = run(
        &env,
        Command::SignInAccount {
            name: "山田太郎".into(),
            password: PASSWORD.into(),
            instead_of: Some(PHONE.into()),
        },
        |p| p.active,
    );
    assert_eq!(
        (signed_in.account_error, signed_in.account_devices.is_none()),
        (None, true)
    );
    assert!(server.accounts(|a| !a.named("山田太郎").devices[PHONE].1));
    // Its password was made by the owner: the app asks for another.
    assert!(account(&env).temporary_password);
}

#[test]
fn a_code_kept_here_goes_along_and_goes_once_the_accounts_pro_works() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", PASSWORD, false, Some(3));
    });
    let env = Env::with(launch(&list, &server, T0));
    // Signed in with the code itself first: it is this device's, and its text is in the keystore.
    env.core.send(Command::EnterCode { code: CODE.into() });
    pro_until(&env, |p| p.sign_in.is_some());
    env.core.send(Command::SignInDevice);
    pro_until(&env, |p| p.code.as_ref().is_some_and(|c| c.signed_in));
    // The account has no Pro: the code is joined, and its Pro is the account's.
    let signed_in = run(&env, sign_in("taro", PASSWORD), |p| p.account.is_some());
    assert_eq!(signed_in.source, ProSource::Account { name: "taro".into() });
    assert!(signed_in.code.is_none() && signed_in.sign_in.is_none());
    assert!(account(&env).from_code);
    let body = bodies(&server, "/v1/account/sign-in").pop().unwrap();
    assert_eq!(body["code"]["hash"], code().hash().to_hex());
    // This device leaves the code, here and at the server.
    assert!(until(Duration::from_secs(10), || {
        secret(&env, CODE_SECRET).is_none() && server.count("/v1/leave") == 1
    }));
    assert_eq!(bodies(&server, "/v1/leave")[0]["hash"], code().hash().to_hex());
    assert!(server.devices(&code()).iter().all(|(_, device)| !device.active));
    assert_eq!(account(&env).devices, 1, "one device, counted once");
}

#[test]
fn a_code_that_cannot_be_joined_works_on_until_the_account_has_pro() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("mio", PASSWORD, false, None);
        a.add("taro", PASSWORD, false, None);
        a.named("mio").code = Some(code().hash().to_hex());
    });
    let env = Env::with(launch(&list, &server, T0));
    env.core.send(Command::EnterCode { code: CODE.into() });
    pro_until(&env, |p| p.sign_in.is_some());
    env.core.send(Command::SignInDevice);
    pro_until(&env, |p| p.active);
    let both = run(&env, sign_in("taro", PASSWORD), |p| p.account.is_some());
    assert_eq!(account(&env).state, AccountState::NoPro);
    assert!(both.active && matches!(both.source, ProSource::Code { .. }));
    assert!(both.code.is_some());
    // Each is asked about at the next launch.
    let env = env.restart_with(launch(&list, &server, T0 + DAY_MS));
    pro_until(&env, |p| {
        p.account.as_ref().is_some_and(|a| a.checked_at_ms == T0 + DAY_MS)
            && p.code.as_ref().is_some_and(|c| c.checked_at_ms == T0 + DAY_MS)
    });
    assert!(pro(&env).active);
    // The owner turns the account's Pro on: Check Again finds it, and the code has done its part.
    server.accounts(|a| a.named("taro").pro = true);
    run(&env, Command::CheckCode, |p| {
        matches!(&p.source, ProSource::Account { name } if name == "taro") && p.code.is_none()
    });
    assert!(until(Duration::from_secs(10), || {
        secret(&env, CODE_SECRET).is_none() && server.count("/v1/leave") == 1
    }));
}

#[test]
fn without_an_answer_pro_holds_fourteen_days_and_comes_back_with_the_network() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", PASSWORD, true, None);
    });
    let env = Env::with(launch(&list, &server, T0));
    run(&env, sign_in("taro", PASSWORD), |p| p.active);
    server.answer(ListMode::Status(503));
    let env = env.restart_with(launch(&list, &server, T0 + 3 * DAY_MS));
    let unchecked = settled(&env, AccountState::Unchecked);
    assert_eq!(
        (unchecked.problem, unchecked.until_ms, unchecked.checked_at_ms),
        (Some(CodeProblem::Unavailable), Some(T0 + GRACE_MS), T0)
    );
    assert!(pro(&env).active);
    let env = env.restart_with(launch(&list, &server, T0 + GRACE_MS));
    settled(&env, AccountState::Paused);
    assert!(!pro(&env).active);
    server.answer(ListMode::Serve);
    for online in [false, true] {
        env.core.send(Command::SetNetworkState {
            online,
            metered: false,
        });
    }
    let on = settled(&env, AccountState::On);
    assert_eq!(on.checked_at_ms, T0 + GRACE_MS);
    // An answer signed with another key is none.
    server.answer(ListMode::BadSignature);
    let env = env.restart_with(launch(&list, &server, T0 + GRACE_MS + DAY_MS));
    assert_eq!(
        settled(&env, AccountState::Unchecked).problem,
        Some(CodeProblem::Invalid)
    );
    // A server with another key in its place doesn't know this device.
    let other = ProServer::start(&[], true);
    list.name_server(Some(&other));
    let env = env.restart_with(launch(&list, &server, T0 + GRACE_MS + 2 * DAY_MS));
    settled(&env, AccountState::SignedOut);
    assert!(
        other.server.requests().is_empty(),
        "and is never shown its secret"
    );
}

#[test]
fn a_device_manages_its_account() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", "made for taro", true, Some(5));
    });
    let env = Env::with(launch(&list, &server, T0));
    run(&env, sign_in("taro", "made for taro"), |p| p.active);
    for device in [PHONE, "aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb"] {
        server.accounts(|a| a.sign_in_elsewhere("taro", device, T0 - DAY_MS));
    }
    // Its devices, this one marked and first: it was used last.
    let listed = run(&env, Command::LoadAccountDevices, |p| p.account_devices.is_some());
    let devices = listed.account_devices.clone().unwrap();
    assert_eq!(
        devices.iter().map(|d| d.this_device).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(devices[0].model, "Example Laptop");
    assert_eq!(account(&env).devices, 3, "an answer is as good as a check");
    // One of them, then all others.
    let one = Command::SignOutAccountDevices {
        device: Some(PHONE.into()),
    };
    let left = run(&env, one, |p| {
        p.account_devices.as_ref().is_some_and(|d| d.len() == 2)
    });
    assert!(left.active);
    run(&env, Command::SignOutAccountDevices { device: None }, |p| {
        p.account_devices.as_ref().is_some_and(|d| d.len() == 1)
    });
    // A password of their own.
    let change = |current: &str, new: &str| Command::ChangeAccountPassword {
        current: current.into(),
        new: new.into(),
    };
    for (command, error) in [
        (change("made for taro", "short"), AccountError::Password),
        (change("short", PASSWORD), AccountError::Wrong),
        (change("not made for taro", PASSWORD), AccountError::Wrong),
    ] {
        env.fails(command);
        assert_eq!(pro(&env).account_error, Some(error));
    }
    run(&env, change("made for taro", PASSWORD), |p| {
        p.account.as_ref().is_some_and(|a| !a.temporary_password)
    });
    assert_eq!(pro(&env).account_error, None);
    // Deleted with it, and with nothing else.
    env.fails(Command::DeleteAccount {
        password: "made for taro".into(),
    });
    assert_eq!(pro(&env).account_error, Some(AccountError::Wrong));
    let gone = run(
        &env,
        Command::DeleteAccount {
            password: PASSWORD.into(),
        },
        |p| p.account.is_none(),
    );
    assert!(!gone.active && gone.account_devices.is_none());
    assert!(server.accounts(|a| a.accounts.is_empty()));
    assert!(until(Duration::from_secs(10), || secret(&env, ACCOUNT_SECRET).is_none()));
    assert!(env.fails(Command::LoadAccountDevices).contains("not signed in"));
}

#[test]
fn sign_out_leaves_the_account_at_once_offline_too() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", PASSWORD, true, None);
    });
    let env = Env::with(launch(&list, &server, T0));
    run(&env, sign_in("taro", PASSWORD), |p| p.active);
    let out = run(&env, Command::LeaveAccount, |p| p.account.is_none());
    assert!(!out.active);
    assert!(until(Duration::from_secs(10), || {
        secret(&env, ACCOUNT_SECRET).is_none() && server.count("/v1/leave") == 1
    }));
    assert!(server.accounts(|a| a.named("taro").devices.values().all(|(_, active, _)| !active)));
    assert!(env.fails(Command::LeaveAccount).contains("not signed in"));
    // Offline the account goes from here all the same.
    run(&env, sign_in("taro", PASSWORD), |p| p.active);
    server.answer(ListMode::Status(503));
    run(&env, Command::LeaveAccount, |p| p.account.is_none());
    assert!(until(Duration::from_secs(10), || secret(&env, ACCOUNT_SECRET).is_none()));
    assert!(!kept_file(&env).contains("taro"));
    // Signed out from another device meanwhile: this one learns it when it asks.
    server.answer(ListMode::Serve);
    run(&env, sign_in("taro", PASSWORD), |p| p.active);
    server.accounts(|a| a.named("taro").devices.clear());
    let error = env.fails(Command::LoadAccountDevices);
    assert!(error.contains("signed out"), "{error}");
    assert_eq!(account(&env).state, AccountState::SignedOut);
    assert_eq!(pro(&env).account_error, None, "the account's state says it");
    // And signs in again.
    run(&env, sign_in("taro", PASSWORD), |p| p.active);
}

#[test]
fn enter_code_while_signed_in_joins_the_code_to_the_account() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", PASSWORD, false, None);
        a.add("mio", PASSWORD, true, None);
    });
    let env = Env::with(launch(&list, &server, T0));
    run(&env, sign_in("taro", PASSWORD), |p| p.account.is_some());
    assert_eq!(account(&env).state, AccountState::NoPro);
    // A code nobody has: said as Enter Code says it, by the list or the server.
    env.fails(Command::EnterCode {
        code: "A1B2C-D3E4F-G5H6J-K7M8N".into(),
    });
    assert_eq!(pro(&env).code_error, Some(CodeError::NotListed));
    let joined = run(&env, Command::EnterCode { code: CODE.into() }, |p| p.active);
    assert_eq!(joined.source, ProSource::Account { name: "taro".into() });
    assert!(joined.code.is_none() && joined.code_error.is_none());
    assert_eq!(server.count("/v1/activate"), 1, "only for the one that isn't any");
    assert_eq!(secret(&env, CODE_SECRET), None);
    // To an account whose Pro works, a code of another account is refused.
    run(&env, sign_in("mio", PASSWORD), |p| {
        p.account.as_ref().is_some_and(|a| a.name == "mio")
    });
    assert!(until(Duration::from_secs(10), || server.count("/v1/leave") == 1));
    let error = env.fails(Command::EnterCode { code: CODE.into() });
    assert!(error.contains("another account"), "{error}");
    assert_eq!(pro(&env).code_error, Some(CodeError::Taken));
    assert!(pro(&env).active);
    // Remove Code has nothing to do with the account.
    env.core.send(Command::RemoveCode);
    pro_until(&env, |p| p.code_error.is_none());
    assert_eq!(account(&env).name, "mio");
}

/// A keystore that can be locked.
#[derive(Debug, Default)]
struct Locked {
    inner: jf_core::MemorySecretStore,
    locked: std::sync::atomic::AtomicBool,
}

impl Locked {
    fn open(&self) -> Result<(), SecretError> {
        if self.locked.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(SecretError("the keystore is locked".into()));
        }
        Ok(())
    }
}

impl SecretStore for Locked {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        self.open()?;
        self.inner.get(key)
    }
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.open()?;
        self.inner.set(key, value)
    }
    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.open()?;
        self.inner.delete(key)
    }
}

#[test]
fn a_locked_keystore_is_a_failed_check_and_a_lost_secret_a_sign_out() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", PASSWORD, true, None);
    });
    let keystore = Arc::new(Locked::default());
    let with = |at: i64, c: &mut Config| {
        launch(&list, &server, at)(c);
        c.sources.secrets = Some(keystore.clone() as Arc<dyn SecretStore>);
    };
    let env = Env::with(|c| with(T0, c));
    run(&env, sign_in("taro", PASSWORD), |p| p.active);
    assert!(until(Duration::from_secs(10), || {
        keystore.inner.get(ACCOUNT_SECRET).unwrap().is_some()
    }));
    keystore.locked.store(true, std::sync::atomic::Ordering::SeqCst);
    let env = env.restart_with(|c| with(T0 + DAY_MS, c));
    let unchecked = settled(&env, AccountState::Unchecked);
    assert_eq!(unchecked.problem, Some(CodeProblem::Unavailable));
    assert!(pro(&env).active, "it may be open again later");
    keystore.locked.store(false, std::sync::atomic::Ordering::SeqCst);
    let env = env.restart_with(|c| with(T0 + 2 * DAY_MS, c));
    settled(&env, AccountState::On);
    // The data folder on another computer, whose keystore never had the secret.
    keystore.inner.delete(ACCOUNT_SECRET).unwrap();
    let asked = server.server.requests().len();
    let env = env.restart_with(|c| with(T0 + 3 * DAY_MS, c));
    settled(&env, AccountState::SignedOut);
    assert!(!pro(&env).active);
    assert_eq!(server.server.requests().len(), asked, "there is nothing to show");
}

#[test]
fn store_builds_have_no_accounts() {
    let (list, server) = owner();
    let env = Env::with(|c| {
        launch(&list, &server, T0)(c);
        c.distribution = Distribution::GooglePlay;
    });
    assert!(!pro(&env).accounts);
    for command in [
        Command::LookForAccounts,
        sign_in("taro", PASSWORD),
        make("taro", Some(CODE)),
        Command::LeaveAccount,
        Command::LoadAccountDevices,
    ] {
        assert!(env.fails(command).contains("store"));
    }
    assert!(server.server.requests().is_empty() && list.reads() == 0);
}

#[test]
fn nothing_shows_a_password_and_the_slice_says_what_is_being_done() {
    let (list, server) = owner();
    server.accounts(|a| {
        a.add("taro", PASSWORD, true, None);
    });
    let env = Env::with(launch(&list, &server, T0));
    let command = sign_in("taro", PASSWORD);
    assert!(!format!("{command:?}").contains("horse"));
    let seen = env.run(command, |e| matches!(e, Event::Pro(p) if p.active));
    assert!(
        seen.iter().any(
            |e| matches!(e, Event::Pro(p) if p.account_task == Some(AccountTask::SigningIn) && !p.active)
        )
    );
    for event in &seen {
        assert!(!format!("{event:?}").contains("horse"));
    }
    // What v0.1.2 reads of the file is what it knows: no code, and nothing it can't read.
    let kept: Kept = serde_json::from_str(&kept_file(&env)).unwrap();
    assert!(kept.code.is_none() && kept.account.is_some_and(|a| a.name == "taro"));
    assert_eq!(
        pro(&env).code.as_ref().map(|c| c.state),
        None::<CodeState>,
        "no code is kept"
    );
}
