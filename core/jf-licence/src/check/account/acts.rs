//! What the person does with accounts, and what the apps show of it: which
//! [`Act`]s run, why the last one failed, and what the server listed. The core
//! and Jellyfesh Web keep [`Acts`] beside [`Kept`], fetch what each act asks
//! for, and do with the secrets what its end ([`Over`]) says.

use super::{AccountError, Act, Doing, Ended, Joined, Told, joined, leave, no_secret};
use crate::account::{AccountId, Device, Name, Outcome, Pass, Secret, ShownCode, SignUp};
use crate::check::{Asks, Kept, server};
use crate::codes::Code;
use crate::server::Server;

/// Why something can't even start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// What was typed can't be right: [`Acts::error`] says why.
    Error(AccountError),
    /// This device isn't signed in to an account.
    NotSignedIn,
}

/// How an act goes on once something came for it.
#[derive(Debug)]
pub enum Next {
    /// Nobody waits for it any more.
    Nothing,
    /// There is more to ask ([`Acts::act`]).
    Ask,
    /// It is over.
    Over(Box<Over>),
}

/// What is left to do after an act.
#[derive(Debug, Default)]
pub struct Over {
    /// Why it failed, for whoever waits for this act alone.
    pub failed: Option<Failed>,
    /// This device's new secret, to keep with the other secrets in place of any
    /// other.
    pub keep: Option<Secret>,
    /// The account is gone from here: its secret is forgotten.
    pub forget: bool,
    /// This device leaves an account: the server should hear so.
    pub leave: Option<Leave>,
    /// What Enter Code does next, when it joined the code to the account.
    pub joined: Option<(Code, Joined)>,
}

/// Why an act failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failed {
    Error(AccountError),
    /// This device is signed out of the account, which its state says.
    SignedOut,
}

/// An account this device leaves, to tell the server (`/v1/leave`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leave {
    pub server: Server,
    pub id: AccountId,
    /// The secret that shows it was signed in; `None`: the one kept until now.
    pub secret: Option<Secret>,
}

#[derive(Debug)]
struct Running {
    number: u64,
    act: Act,
    /// Enter Code while signed in: the code, which may be kept here instead.
    code: Option<Code>,
    /// The person signed out meanwhile: a sign-in that works all the same is
    /// undone.
    cancelled: bool,
}

/// What the person does with accounts, beside what this device keeps.
#[derive(Debug, Default)]
pub struct Acts {
    running: Vec<Running>,
    /// The number of the act started last.
    last: u64,
    error: Option<AccountError>,
    wait_ms: Option<i64>,
    devices: Option<Vec<Device>>,
    sign_up: Option<SignUp>,
}

impl Acts {
    // ---- what the apps show ------------------------------------------------------------------------

    /// What is being done: the newest thing, and the look-up that an open sheet
    /// makes only when there is nothing else. Enter Code says itself that it
    /// runs ([`Acts::joining`]).
    pub fn doing(&self) -> Option<Doing> {
        let newest = self
            .running
            .iter()
            .rev()
            .filter(|running| !running.cancelled)
            .map(|running| running.act.doing())
            .find(|doing| !matches!(doing, Doing::LookingUp | Doing::Joining));
        newest.or_else(|| self.does(Doing::LookingUp).then_some(Doing::LookingUp))
    }

    /// Whether Enter Code waits for the account.
    pub fn joining(&self) -> bool {
        self.does(Doing::Joining)
    }

    /// Why the last thing done failed, until the next try or
    /// [`Acts::forget_error`].
    pub fn error(&self) -> Option<AccountError> {
        self.error
    }

    /// With [`AccountError::TooManyTries`]: how long to wait.
    pub fn wait_ms(&self) -> Option<i64> {
        self.wait_ms
    }

    /// The account's devices as the server listed them last, or with
    /// [`AccountError::Limit`] those of the account this device didn't get in
    /// to.
    pub fn devices(&self) -> Option<&[Device]> {
        self.devices.as_deref()
    }

    /// Who makes accounts, once the server said it.
    pub fn sign_up(&self) -> Option<SignUp> {
        self.sign_up
    }

    /// The person read why it failed.
    pub fn forget_error(&mut self) {
        // The devices that came with it are another account's.
        if self.error == Some(AccountError::Limit) {
            self.devices = None;
        }
        self.clear_error();
    }

    fn clear_error(&mut self) {
        self.error = None;
        self.wait_ms = None;
    }

    fn does(&self, doing: Doing) -> bool {
        self.running
            .iter()
            .any(|running| !running.cancelled && running.act.doing() == doing)
    }

    // ---- what the person does ----------------------------------------------------------------------
    //
    // Each returns the number of the act that now runs, or `None` while the same is being done
    // already: asking again changes nothing.

    /// Sign In… was opened ([`Act::look_up`]).
    pub fn look_up(&mut self, kept: &Kept) -> Option<u64> {
        self.start(Act::look_up(kept), None)
    }

    /// Sign In. What surrounds the name is not part of it.
    pub fn sign_in(
        &mut self,
        kept: &Kept,
        name: &str,
        pass: Pass,
        instead_of: Option<String>,
        now_ms: i64,
    ) -> Result<Option<u64>, Refusal> {
        let name = self.name(name)?;
        // No account has such a password.
        if !pass.fits() {
            return self.refuse(AccountError::Wrong);
        }
        Ok(self.start(Act::sign_in(kept, name, pass, instead_of, now_ms), None))
    }

    /// Make an Account, with the code that was typed or the one kept here.
    pub fn make(
        &mut self,
        kept: &Kept,
        name: &str,
        pass: Pass,
        code: Option<&str>,
        now_ms: i64,
    ) -> Result<Option<u64>, Refusal> {
        let name = self.name(name)?;
        if !pass.fits() {
            return self.refuse(AccountError::Password);
        }
        let typed = code.filter(|code| !code.trim().is_empty());
        let code = typed.and_then(Code::parse);
        if typed.is_some() && code.is_none() {
            return self.refuse(AccountError::CodeInvalid);
        }
        Ok(self.start(Act::make(kept, name, pass, code.as_ref(), now_ms), None))
    }

    /// Enter Code while signed in: joins `code` to the account. An error when
    /// this device isn't signed in to one.
    pub fn join(&mut self, kept: &Kept, code: &Code) -> Result<Option<u64>, Refusal> {
        let act = Act::join(kept, code).ok_or(Refusal::NotSignedIn)?;
        Ok(self.start(act, Some(code.clone())))
    }

    /// Change Password….
    pub fn change_password(&mut self, kept: &Kept, current: Pass, new: Pass) -> Result<Option<u64>, Refusal> {
        if !new.fits() {
            return self.refuse(AccountError::Password);
        }
        if !current.fits() {
            return self.refuse(AccountError::Wrong);
        }
        let act = Act::change_password(kept, current, new).ok_or(Refusal::NotSignedIn)?;
        Ok(self.start(act, None))
    }

    /// The account's devices.
    pub fn load_devices(&mut self, kept: &Kept) -> Result<Option<u64>, Refusal> {
        let act = Act::devices(kept).ok_or(Refusal::NotSignedIn)?;
        Ok(self.start(act, None))
    }

    /// Signs the device `other` out of the account, or all but this one.
    pub fn sign_out(&mut self, kept: &Kept, other: Option<String>) -> Result<Option<u64>, Refusal> {
        let act = Act::sign_out(kept, other).ok_or(Refusal::NotSignedIn)?;
        Ok(self.start(act, None))
    }

    /// Delete Account….
    pub fn delete(&mut self, kept: &Kept, pass: Pass) -> Result<Option<u64>, Refusal> {
        if !pass.fits() {
            return self.refuse(AccountError::Wrong);
        }
        let act = Act::delete(kept, pass).ok_or(Refusal::NotSignedIn)?;
        Ok(self.start(act, None))
    }

    /// Sign Out: this device leaves the account at once. The server should hear
    /// so, if there is one, and the account's secret is forgotten.
    pub fn leave(&mut self, kept: &mut Kept) -> Result<Option<Leave>, Refusal> {
        let signs_in = self.does(Doing::SigningIn) || self.does(Doing::Making);
        if kept.account.is_none() && !signs_in {
            return Err(Refusal::NotSignedIn);
        }
        let server = server(kept);
        let id = leave(kept);
        for running in &mut self.running {
            running.cancelled |= running.act.doing() != Doing::LookingUp;
        }
        self.devices = None;
        self.clear_error();
        Ok(id.zip(server).map(|(id, server)| Leave {
            server,
            id,
            secret: None,
        }))
    }

    /// The name that was typed.
    fn name(&mut self, typed: &str) -> Result<Name, Refusal> {
        match Name::parse(typed.trim()) {
            Some(name) => Ok(name),
            None => self.refuse(AccountError::Name),
        }
    }

    /// Refuses at once what the server would.
    fn refuse<T>(&mut self, error: AccountError) -> Result<T, Refusal> {
        self.clear_error();
        self.error = Some(error);
        Err(Refusal::Error(error))
    }

    fn start(&mut self, act: Act, code: Option<Code>) -> Option<u64> {
        if self.does(act.doing()) {
            return None;
        }
        if act.doing() != Doing::Joining {
            self.clear_error();
        }
        self.last += 1;
        self.running.push(Running {
            number: self.last,
            act,
            code,
            cancelled: false,
        });
        Some(self.last)
    }

    // ---- what comes of it --------------------------------------------------------------------------

    /// The act with this number, which says what to ask.
    pub fn act(&self, number: u64) -> Option<&Act> {
        let running = self.running.iter().find(|running| running.number == number)?;
        Some(&running.act)
    }

    /// The code kept here, as the server takes it, for an act that should take it
    /// along ([`Act::wants_kept_code`]).
    pub fn take_kept_code(&mut self, number: u64, code: Option<ShownCode>) {
        if let Some(running) = self.running.iter_mut().find(|running| running.number == number)
            && running.act.wants_kept_code()
        {
            running.act.take_kept_code(code);
        }
    }

    /// Takes what came for the act with this number.
    pub fn take(&mut self, kept: &mut Kept, number: u64, told: Told<'_>, now_ms: i64) -> Next {
        let Some(at) = self.running.iter().position(|running| running.number == number) else {
            return Next::Nothing;
        };
        if self.running[at].cancelled {
            let running = self.running.remove(at);
            return Next::Over(Box::new(Over {
                leave: undone(&running.act, told),
                ..Over::default()
            }));
        }
        match self.running[at].act.answered(kept, told, now_ms) {
            None => Next::Ask,
            Some(ended) => self.over(kept, at, ended, now_ms),
        }
    }

    /// The act with this number had no secret to ask with ([`no_secret`]).
    pub fn take_no_secret(&mut self, kept: &mut Kept, number: u64, gone: bool, now_ms: i64) -> Next {
        let Some(at) = self.running.iter().position(|running| running.number == number) else {
            return Next::Nothing;
        };
        if self.running[at].cancelled {
            self.running.remove(at);
            return Next::Nothing;
        }
        no_secret(kept, gone, now_ms);
        let ended = Ended {
            error: (!gone).then_some(AccountError::Unavailable),
            signed_out: gone,
            ..Ended::default()
        };
        self.over(kept, at, ended, now_ms)
    }

    fn over(&mut self, kept: &Kept, at: usize, ended: Ended, now_ms: i64) -> Next {
        let Running { act, code, .. } = self.running.remove(at);
        let doing = act.doing();
        let failed = if ended.signed_out {
            Some(Failed::SignedOut)
        } else {
            ended.error.map(Failed::Error)
        };
        let joined = code.map(|code| (code, joined(kept, &ended, now_ms)));
        if joined.is_none() {
            self.show(doing, &ended);
        }
        Next::Over(Box::new(Over {
            failed,
            keep: ended.secret,
            forget: ended.deleted,
            leave: ended.left.zip(server(kept)).map(|(id, server)| Leave {
                server,
                id,
                secret: None,
            }),
            joined,
        }))
    }

    /// Shows what an act that is over says.
    fn show(&mut self, doing: Doing, ended: &Ended) {
        if ended.sign_up.is_some() {
            self.sign_up = ended.sign_up;
        }
        if doing == Doing::LookingUp {
            // It says nothing over what the person does in the open sheet meanwhile.
            if self.doing().is_none() {
                self.error = ended.error;
            }
            return;
        }
        // What was listed before is another account's now, or nobody's.
        if ended.signed_out || ended.deleted || matches!(doing, Doing::SigningIn | Doing::Making) {
            self.devices = None;
        }
        if ended.devices.is_some() {
            self.devices.clone_from(&ended.devices);
        }
        self.error = ended.error;
        self.wait_ms = ended.wait_ms;
    }
}

/// What a sign-in did after the person signed out: this device leaves again.
fn undone(act: &Act, told: Told<'_>) -> Option<Leave> {
    let Told::Answer(answer) = told else { return None };
    let Asks::Server(server) = act.asks() else {
        return None;
    };
    let account = answer.account.as_ref().filter(|_| answer.result == Outcome::Ok)?;
    Some(Leave {
        server,
        id: account.id,
        secret: Some(act.secret()?.clone()),
    })
}
