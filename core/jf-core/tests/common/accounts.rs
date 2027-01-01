//! Accounts on the mock Pro server (ADR-0057 §4), as the real one keeps and answers them: names by
//! their folded form, verifiers and locks instead of keys and secrets, the devices of an account
//! together with those of its code, and every `result`.

use std::collections::BTreeMap;

use jf_licence::account::{
    Account, AccountId, AnswerOut, Device, Key, Name, Outcome, Password, Secret, sign_answer,
};
use jf_licence::codes::CodeProof;
use jf_licence::server::Verdict;
use serde_json::{Value, json};

use super::{Response, ServedCode, ServedDevice};

/// An account as the server keeps it.
#[derive(Debug, Clone)]
pub struct ServedAccount {
    pub id: AccountId,
    pub name: String,
    verifier: [u8; 32],
    /// The owner's grant.
    pub pro: bool,
    pub until_ms: Option<i64>,
    pub limit: Option<u32>,
    /// The hash of the code joined to it.
    pub code: Option<String>,
    pub temporary: bool,
    pub blocked: bool,
    /// By install: the lock of its secret, whether it is signed in, and what it said of itself.
    pub devices: BTreeMap<String, (String, bool, Device)>,
}

/// The server's accounts, and who makes them.
#[derive(Debug)]
pub struct ServedAccounts {
    /// `code`, `open` or `off`; `None`: a server that knows no accounts.
    pub sign_up: Option<&'static str>,
    pub accounts: Vec<ServedAccount>,
    /// Wrong passwords until the server says `wait`.
    pub tries: u32,
}

impl Default for ServedAccounts {
    fn default() -> ServedAccounts {
        ServedAccounts {
            sign_up: Some("code"),
            accounts: Vec::new(),
            tries: 10,
        }
    }
}

/// What the accounts need of the rest of the server.
pub struct Rest<'a> {
    pub codes: &'a BTreeMap<String, ServedCode>,
    pub devices: &'a BTreeMap<(String, String), ServedDevice>,
    pub now_ms: i64,
    pub check_at_launch: bool,
    pub list_ms: i64,
}

impl Rest<'_> {
    /// The code `{"hash", "proof"}` names, if it works and is shown by who has it.
    fn code(&self, shown: &Value) -> Option<String> {
        let hash = shown["hash"].as_str()?;
        let code = self.codes.get(hash)?;
        let proof = CodeProof::from_hex(shown["proof"].as_str()?)?;
        let works = !code.removed
            && proof.lock().to_hex() == code.lock
            && code.expires_ms.is_none_or(|at| self.now_ms < at);
        works.then(|| hash.to_owned())
    }
}

impl ServedAccount {
    /// Whether its Pro works now and until when, from the owner's grant and its code, and its limit.
    fn stands(&self, rest: &Rest<'_>) -> (bool, Option<i64>, Option<u32>) {
        let works = |at: Option<i64>| at.is_none_or(|at| rest.now_ms < at);
        let granted = self.pro && works(self.until_ms);
        let code = self
            .code
            .as_ref()
            .and_then(|hash| rest.codes.get(hash))
            .filter(|code| !code.removed && works(code.expires_ms));
        let later = |a: Option<i64>, b: Option<i64>| a.zip(b).map(|(a, b)| a.max(b));
        match (granted, code) {
            (true, Some(code)) => (
                true,
                later(self.until_ms, code.expires_ms),
                self.limit.zip(code.limit).map(|(a, b)| a.max(b)),
            ),
            (true, None) => (true, self.until_ms, self.limit),
            (false, Some(code)) => (true, code.expires_ms, code.limit),
            // `until_ms`: when it ended, if it ever had an end.
            (false, None) => (false, self.until_ms, self.limit),
        }
    }

    /// Everything signed in to it, and with its code, the last used first.
    fn list(&self, rest: &Rest<'_>) -> Vec<Device> {
        let mut list: Vec<Device> = self
            .devices
            .values()
            .filter(|(_, active, _)| *active)
            .map(|(_, _, device)| device.clone())
            .collect();
        for ((hash, id), device) in rest.devices {
            if device.active && self.code.as_ref() == Some(hash) && !list.iter().any(|d| d.device == *id) {
                list.push(described(&device.request, id, rest.now_ms));
            }
        }
        list.sort_by_key(|device| std::cmp::Reverse(device.last_ms));
        list
    }

    fn account(&self, rest: &Rest<'_>) -> Account {
        let (pro, until_ms, limit) = self.stands(rest);
        Account {
            id: self.id,
            name: self.name.clone(),
            pro,
            until_ms,
            limit,
            devices: self.list(rest).len() as u32,
            code: self.code.is_some(),
            temporary: self.temporary,
        }
    }

    /// Whether `device` is signed in with this secret.
    fn knows(&self, device: &str, proof: &str) -> bool {
        let lock = Secret::from_hex(proof).map(|secret| secret.lock().to_hex());
        self.devices
            .get(device)
            .is_some_and(|(kept, active, _)| *active && Some(kept) == lock.as_ref())
    }

    /// Signs `device` in unless the account is full.
    fn sign_in(&mut self, device: &str, body: &Value, rest: &Rest<'_>) -> bool {
        let others = self.list(rest).iter().filter(|d| d.device != device).count() as u32;
        if self.stands(rest).2.is_some_and(|limit| others >= limit) {
            return false;
        }
        let lock = Secret::from_hex(text(body, "proof")).map(|s| s.lock().to_hex());
        let about = described(body, device, rest.now_ms);
        self.devices
            .insert(device.to_owned(), (lock.unwrap_or_default(), true, about));
        true
    }
}

fn text<'a>(body: &'a Value, field: &str) -> &'a str {
    body[field].as_str().unwrap_or_default()
}

fn described(body: &Value, device: &str, now_ms: i64) -> Device {
    Device {
        device: device.to_owned(),
        platform: text(body, "platform").into(),
        os: text(body, "os").into(),
        model: text(body, "model").into(),
        app: text(body, "app").into(),
        first_ms: now_ms,
        last_ms: now_ms,
    }
}

/// How an account's request ends.
type Said = (Outcome, Option<Account>, Option<Vec<Device>>, Option<i64>);

impl ServedAccounts {
    /// `GET /v1/status`.
    pub fn status(&self) -> Response {
        let mut status = json!({ "server": "jellyfesh-pro", "api": 3 });
        if let Some(sign_up) = self.sign_up {
            status["accounts"] = json!({ "sign_up": sign_up });
        }
        Response::json(status)
    }

    /// `POST /v1/account/<what>`, answered with `secret` as key 2.
    pub fn answer(&mut self, what: &str, body: &Value, rest: &Rest<'_>, secret: &[u8; 32]) -> Response {
        let (result, account, list, wait_ms) = self.said(what, body, rest);
        let answer = AnswerOut {
            nonce: text(body, "nonce").into(),
            device: text(body, "device").into(),
            at_ms: rest.now_ms,
            result,
            account,
            list,
            wait_ms,
            check_at_launch: rest.check_at_launch,
            list_ms: rest.list_ms,
        };
        Response::new(200, sign_answer(&answer, secret, 2)).header("content-type", "application/json")
    }

    fn said(&mut self, what: &str, body: &Value, rest: &Rest<'_>) -> Said {
        let only = |result| (result, None, None, None);
        let device = text(body, "device");
        let key = Key::from_hex(text(body, "key"));
        match what {
            "make" => {
                let Some(name) = Name::parse(text(body, "name")) else {
                    return only(Outcome::Name);
                };
                let code = body.get("code").filter(|code| !code.is_null());
                match (self.sign_up, code) {
                    (Some("off") | None, _) => return only(Outcome::Closed),
                    (Some("code"), None) => return only(Outcome::CodeNeeded),
                    _ => {}
                }
                let hash = code.map(|code| rest.code(code));
                if hash == Some(None) {
                    return only(Outcome::CodeInvalid);
                }
                let hash = hash.flatten();
                if hash.is_some() && self.accounts.iter().any(|a| a.code == hash) {
                    return only(Outcome::CodeTaken);
                }
                if self.find(&name).is_some() {
                    return only(Outcome::Taken);
                }
                let id = AccountId(Secret::random().lock().0);
                let mut account = ServedAccount {
                    id,
                    name: name.as_str().into(),
                    verifier: key.expect("a key").verifier(&id),
                    pro: false,
                    until_ms: None,
                    limit: Some(3),
                    code: hash,
                    temporary: false,
                    blocked: false,
                    devices: BTreeMap::new(),
                };
                let fits = account.sign_in(device, body, rest);
                let said = (Some(account.account(rest)), (!fits).then(|| account.list(rest)));
                self.accounts.push(account);
                let result = if fits { Outcome::Ok } else { Outcome::Limit };
                (result, said.0, said.1, None)
            }
            "sign-in" => {
                let found = Name::parse(text(body, "name")).and_then(|name| self.find(&name));
                let right = found.filter(|i| {
                    let account = &self.accounts[*i];
                    key.is_some_and(|key| key.verifier(&account.id) == account.verifier)
                });
                let Some(i) = right else {
                    if self.tries == 0 {
                        return (Outcome::Wait, None, None, Some(540_000));
                    }
                    self.tries -= 1;
                    return only(Outcome::Wrong);
                };
                if self.accounts[i].blocked {
                    return only(Outcome::Blocked);
                }
                if let Some(code) = body.get("code").and_then(|code| rest.code(code))
                    && !self.accounts[i].stands(rest).0
                    && !self.accounts.iter().any(|a| a.code.as_ref() == Some(&code))
                {
                    self.accounts[i].code = Some(code);
                }
                let account = &mut self.accounts[i];
                if let Some(other) = body["instead_of"].as_str()
                    && let Some(row) = account.devices.get_mut(other)
                {
                    row.1 = false;
                }
                if account.sign_in(device, body, rest) {
                    (Outcome::Ok, Some(account.account(rest)), None, None)
                } else {
                    let list = account.list(rest);
                    (Outcome::Limit, Some(account.account(rest)), Some(list), None)
                }
            }
            _ => {
                let id = AccountId::from_hex(text(body, "hash"));
                let Some(i) = self
                    .accounts
                    .iter()
                    .position(|a| Some(a.id) == id && !a.blocked && a.knows(device, text(body, "proof")))
                else {
                    return only(Outcome::SignedOut);
                };
                let right = |account: &ServedAccount| {
                    key.as_ref()
                        .is_some_and(|key| key.verifier(&account.id) == account.verifier)
                };
                match what {
                    "code" => {
                        let Some(code) = rest.code(&body["code"]) else {
                            return only(Outcome::CodeInvalid);
                        };
                        let taken = |a: &ServedAccount| a.code.as_ref() == Some(&code);
                        if self.accounts.iter().enumerate().any(|(j, a)| j != i && taken(a)) {
                            return only(Outcome::CodeTaken);
                        }
                        self.accounts[i].code = Some(code);
                        (Outcome::Ok, Some(self.accounts[i].account(rest)), None, None)
                    }
                    "devices" | "sign-out" => {
                        let account = &mut self.accounts[i];
                        for (id, row) in &mut account.devices {
                            let goes = body["others"] == true && id != device || body["other"] == id.as_str();
                            row.1 &= !(what == "sign-out" && goes);
                        }
                        let list = account.list(rest);
                        (Outcome::Ok, Some(account.account(rest)), Some(list), None)
                    }
                    "password" if right(&self.accounts[i]) => {
                        let account = &mut self.accounts[i];
                        let new = Key::from_hex(text(body, "new_key")).expect("a new key");
                        account.verifier = new.verifier(&account.id);
                        account.temporary = false;
                        (Outcome::Ok, Some(account.account(rest)), None, None)
                    }
                    "delete" if right(&self.accounts[i]) => {
                        self.accounts.remove(i);
                        only(Outcome::Ok)
                    }
                    _ => only(Outcome::Wrong),
                }
            }
        }
    }

    fn find(&self, name: &Name) -> Option<usize> {
        self.accounts
            .iter()
            .position(|a| Name::parse(&a.name).is_some_and(|n| n.folded() == name.folded()))
    }

    /// `/v1/check` and `/v1/leave` when `hash` is an account's id: the verdict, the devices, the limit
    /// and the end. `None`: no account has it.
    pub fn check(
        &mut self,
        leave: bool,
        body: &Value,
        rest: &Rest<'_>,
    ) -> Option<(Verdict, u32, Option<u32>, Option<i64>)> {
        let id = AccountId::from_hex(text(body, "hash"))?;
        let device = text(body, "device");
        let account = self.accounts.iter_mut().find(|a| a.id == id)?;
        let nothing = |verdict| Some((verdict, 0, None, None));
        if account.blocked || !account.knows(device, text(body, "proof")) {
            return nothing(if account.devices.contains_key(device) {
                Verdict::SignedOut
            } else {
                Verdict::Unknown
            });
        }
        if leave {
            if let Some(row) = account.devices.get_mut(device) {
                row.1 = false;
            }
            return nothing(Verdict::Left);
        }
        let (pro, until_ms, limit) = account.stands(rest);
        let devices = account.list(rest).len() as u32;
        let verdict = match (pro, until_ms) {
            (true, _) => Verdict::Active,
            (false, Some(_)) => Verdict::Expired,
            (false, None) => Verdict::NoPro,
        };
        Some((verdict, devices, limit, until_ms))
    }

    /// The owner makes an account in the control panel, with a temporary password.
    pub fn add(&mut self, name: &str, password: &str, pro: bool, limit: Option<u32>) -> AccountId {
        let id = AccountId(Secret::random().lock().0);
        let name = Name::parse(name).expect("a name");
        self.accounts.push(ServedAccount {
            id,
            name: name.as_str().into(),
            verifier: Password::from(password).key(&name.salt()).verifier(&id),
            pro,
            until_ms: None,
            limit,
            code: None,
            temporary: true,
            blocked: false,
            devices: BTreeMap::new(),
        });
        id
    }

    /// The account of this name.
    pub fn named(&mut self, name: &str) -> &mut ServedAccount {
        let at = self.find(&Name::parse(name).expect("a name"));
        &mut self.accounts[at.expect("there is such an account")]
    }

    /// Another device signs in to it.
    pub fn sign_in_elsewhere(&mut self, name: &str, device: &str, now_ms: i64) {
        let about = json!({ "platform": "android", "os": "Android 15", "model": "Pixel 9", "app": "0.2.0" });
        let row = (String::new(), true, described(&about, device, now_ms));
        self.named(name).devices.insert(device.to_owned(), row);
    }
}
