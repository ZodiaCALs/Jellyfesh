# Accounts in the apps (v0.2.0)

For whoever works on one of the apps: what the core says about Jellyfesh Pro accounts, what an app shows
when, and the calls. Why it is so: [ADR-0057](adr/0057-accounts.md). How it looks: [`ui.md`](ui.md),
"Accounts". The words in four languages: [`translations.md`](translations.md), "Accounts"; the English
ones below are the keys of that table.

A person signs in with a name and a password instead of entering a code; codes go on working. The rules,
the requests, the key made from the password and the checks at launch are the core's. An app shows what
`ProSnapshot` says and sends commands. Store builds have no accounts, as they have no codes.

## What the core says

| `ProSnapshot` | |
|---|---|
| `accounts` | this build can sign in: show **Sign In…** before Enter Code… |
| `account` | the account this device is signed in to, or was until the server said otherwise; none: nobody signed in here |
| `account_task` | what runs: `LookingUp`, `SigningIn` ("Signing In…"), `Making` ("Making the Account…"), `ChangingPassword`, `LoadingDevices`, `SigningOut` (other devices), `Deleting` |
| `account_error` | why the last thing failed, until the next try or `ForgetAccountError` |
| `account_wait_ms` | with `TooManyTries`: how long to wait, in ms |
| `account_devices` | the account's devices, the last used first: after `LoadAccountDevices`, and with `Limit` |
| `sign_up` | who makes accounts: `Open`, `WithCode`, `Closed`; none until the server said it |
| `source` | `Account { name }` when Pro comes from the account |

`account` and `code` can both be there. A code goes along when a person signs in, and is joined to an
account without Pro. One that can't be joined stays on the device and works on, beside an account without
Pro: `source` says which one gives Pro. Once the account's own Pro works, the code goes by itself.

### The line for the account

| `account.state` | Line |
|---|---|
| `On` | Signed in as {name} · Pro is on · checked today, or checked {date} (`checked_at_ms`) |
| `NoPro` | Signed in as {name}. This account has no Pro yet. |
| `Checking` | Checking your account… |
| `Unchecked` | Couldn’t check your account; Pro stays on until {date}. (`until_ms`) |
| `Paused` | by `problem`: `Offline` Pro is paused: connect to the internet so Jellyfesh can check your account. `Unavailable` Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later. `Invalid` Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again. |
| `Expired` | Signed in as {name}. Pro of this account ended on {date}. (`expires_ms`) |
| `SignedOut` | This device was signed out of {name}, so Pro is off. Sign in again to use it here. |

* Under the line, while `expires_ms` is there and the state is `On` or `Unchecked`: "Pro of this account works
  until {date}." As for a code, name the day of the last moment it works: `expires_ms` − 1.
* While `temporary_password`: "Your password was made for you. Choose your own.", with **Change Password…**.
* `problem` is there with `NoPro` and `Expired` too, when Check Again failed: say then why, in the words of
  `Paused` without its first half or as `account_error`'s.
* **Check Again** (`CheckCode`) asks about the account and the code; offer it while the state is anything but
  `On` and `SignedOut`. An account without Pro may have got it meanwhile.
* With `SignedOut` offer **Sign In…** again, with the name filled in, and Sign Out…, which only forgets the
  account here.

### Why something failed

| `account_error` | Words |
|---|---|
| `Name` | This name can’t be used. Use 3 to 64 letters, numbers and . _ - @ +, without spaces. |
| `Password` | Use at least 8 characters for the password. |
| `Wrong` | That name or password isn’t right. (Never which of them.) |
| `Taken` | This name is taken. Choose another, or sign in if it is yours. |
| `Closed` | New accounts are made by the seller. Ask them for one. |
| `CodeNeeded` | To make an account, enter your Jellyfesh Pro code. |
| `CodeInvalid` | This code can’t be used for an account. Check it, or ask the seller. |
| `CodeTaken` | This code belongs to another account. Sign in to that one. |
| `Limit` | This account is signed in on as many devices as it allows ({count}). Choose one to sign out: |
| `Blocked` | This account can’t sign in now. Ask the seller. |
| `TooManyTries` | Too many tries. Try again in {count} minutes. (`account_wait_ms` in minutes, rounded up) |
| `Full` | No new accounts can be made right now. Try again later, or enter a code. |
| `NoServer` | Accounts aren’t set up yet. Enter a code instead. |
| `Offline`, `Unavailable`, `Invalid` | Couldn’t sign in: … (the three sentences of the table) |

A failed command fails with `CommandFailed` too, for the log: don't show that one as well. When the server says
that this device is signed out of the account, `account_error` stays none and `account.state` is `SignedOut`:
close the sheet, the line says it.

`CodeError` has one more case, `Taken`: Enter Code while signed in to an account whose Pro works, with a code of
another account. Its words are `CodeTaken`'s.

## When to show what

1. **The sheet opens** (Sign In…): send `LookForAccounts`. It finds the Pro server, reading the public list of
   codes if none is known, and asks it who makes accounts; nothing about the person is sent. Nothing waits for it:
   the person can type and sign in meanwhile.
2. **Sign In** sends `SignInAccount`. The name may have spaces around it; the password goes as it was typed. Once
   `account` is there and `account_task` is none, close the sheet: "Jellyfesh Pro is on." while `active`, else the
   line for `NoPro` or `Expired`.
3. **Too many devices** (`Limit`): list `account_devices`; `{count}` is how many there are. **Sign Out and Sign In
   Here** sends `SignInAccount` again with that device's `id` as `instead_of`, so keep the two fields until the sheet
   closes.
4. **Make an Account…** is there while `sign_up` is not `Closed`. The code: while `code` is there, no field (it goes
   along); with `WithCode` a field that must be filled; with `Open`, or while `sign_up` is none, an optional one. Send
   what was typed in `code`. `Limit` after it means that the account **was** made and only this device isn't in yet: go
   on as in 3, with `SignInAccount`, never with `MakeAccount` again (it would say `Taken`).
5. **Your Account…** sends `LoadAccountDevices` when it opens. This device has `this_device` and no Sign Out button of
   its own there. `SignOutAccountDevices` with an `id`, or with none for all others, answers with the new list.
6. **Change Password** sends `ChangeAccountPassword`. It is done when `account_task` is none and `account_error` is none:
   "Your password is changed." The other devices stay signed in.
7. **Delete Account…** sends `DeleteAccount` with the password; `account` is gone when it is done.
8. **Sign Out…** sends `LeaveAccount` after the question. It works offline too.
9. **Enter Code** while signed in joins the code to the account: `entering` runs as always, and then `active` comes from
   the account, or `code_error` says why not.
10. **When a sheet closes**, and when the person types again after an error, send `ForgetAccountError`, so that the next
    sheet doesn't show it.

Commands that run already change nothing when they are sent again, so a double click does no harm. Passwords are the
field's and the command's alone: keep them in no setting, no saved state, no log and no crash report. The text of a
command in C# and Kotlin leaves them out; don't log Swift's.

## The calls

**Rust** (Linux; `jf_core`):

```rust
core.send(Command::LookForAccounts);
core.send(Command::SignInAccount { name, password: text.into(), instead_of: None });
core.send(Command::MakeAccount { name, password: text.into(), code: Some(code) });
core.send(Command::LoadAccountDevices);
core.send(Command::SignOutAccountDevices { device: Some(id) }); // None: all others
core.send(Command::ChangeAccountPassword { current: old.into(), new: new.into() });
core.send(Command::DeleteAccount { password: text.into() });
core.send(Command::LeaveAccount); // Sign Out; `SignOutAccount` is for a source's accounts
core.send(Command::ForgetAccountError);
if let Some(account) = &snapshot.pro.account { /* account.state */ }
```

`Password` is made from a `String`, is wiped when it is let go of, and shows nothing in `Debug`.

**Swift** (the app's own model): `ProState.accounts`, `account: ProAccountInfo?` (its `state` is an
`AccountStanding`), `accountActivity`, `accountRefusal`, `accountWaitMs`, `accountDevices: [AccountDeviceInfo]?`, `signUp:
SignUpPolicy?`; `ProOrigin.account(name:)`; `CodeRefusal.taken`. Commands: `.lookForAccounts`,
`.signInAccount(name:password:insteadOf:)`, `.makeAccount(name:password:code:)`, `.leaveAccount`,
`.changeAccountPassword(current:new:)`, `.loadAccountDevices`, `.signOutAccountDevices(device:)`,
`.deleteAccount(password:)`, `.forgetAccountRefusal`.

**C#** (the app's own model): `ProState.Accounts`, `Account` (`ProAccount`), `AccountTask`, `AccountError`,
`AccountWaitMs`, `AccountDevices`, `SignUp`; `ProSource.Account(Name)`; `CodeError.Taken`. Commands: `new
CoreCommand.LookForAccounts()`, `SignInAccount(name, password, insteadOf)`, `MakeAccount(name, password, code)`,
`LeaveAccount()`, `ChangeAccountPassword(current, new)`, `LoadAccountDevices()`, `SignOutAccountDevices(device)`,
`DeleteAccount(password)`, `ForgetAccountError()`.

**Kotlin** (the app's own model): `ProSnapshot.accounts`, `account: ProAccount?`, `accountTask`, `accountError`,
`accountWaitMs`, `accountDevices`, `signUp`; `ProSource.Account(name)`; `CodeError.Taken`. The commands have the names
above, in `Command`.

**The web**: `pro.snapshot` has the core's names (`account.checked_ms` where the core has `checked_at_ms`). The calls are
in `lib/state/pro.svelte.ts` and each answers `null` once it is done, else the `AccountError`: `await
pro.lookForAccounts()`, `pro.signInAccount(name, password, insteadOf?)`, `pro.makeAccount(name, password, code?)`,
`pro.changeAccountPassword(current, next)`, `pro.loadAccountDevices()`, `pro.signOutAccountDevices(id?)`,
`pro.deleteAccount(password)`, `pro.leaveAccount()`, `pro.forgetAccountError()`. Asked for again while it runs, a call is the
same one and answers with it. When the server says that this browser is signed out, the answer is `null` too: look at
`pro.snapshot.account`. The page makes the key with WebCrypto (`lib/state/proKey.ts`); served over plain http it has none, and
the page stands still for a second while jf-web makes it. Such a page can't keep secrets either, so there the account lasts for
the visit, and Pro for 14 days after it.

## Names, passwords and secrets

* A name has 3 to 64 letters, marks and digits of any script and `. _ - @ +`, in NFKC; upper and lower case are the same. An
  e-mail address fits and is not asked for. The app need not check it: `Name` comes back at once, without asking the server.
* A password has 8 to 128 characters, any at all. It becomes a key on the device (PBKDF2 with HMAC-SHA-256, 600,000
  rounds), and only the key is sent. Nothing keeps either.
* Each sign-in makes a secret of 32 random bytes for this device. It is kept in the keystore entry
  `jellyfesh/~pro-account` and shown to the server at every check. If the entry is gone (another computer's copy of the data
  folder), this device is signed out; if the keystore can't be read, that is a check that failed.
* The rest (the account's id, its name, what the last check said) is in `pro-code.json` beside the code's state. v0.1.2 reads
  that file as before and doesn't see the account.

## Tests

* A stand-in snapshot is enough for every state: the samples in `core/jf-ffi/tests/common/mod.rs` (`account`,
  `account_devices`) and in `tests/contract/ffi-types.json` have one of each kind.
* What to hold in an app: the sheet keeps what was typed after an error, closes once signed in, goes on with `instead_of` after
  `Limit` in both forms, sends `ForgetAccountError` when it closes, and never shows a password outside its field.
* The rules are tested in `core/jf-licence/tests/accounts.rs` (with the golden vectors of
  `tests/contract/pro-accounts.json`, which the server and the control panel check too), the core end to end in
  `core/jf-core/tests/accounts.rs`, Jellyfesh Web's core beside it in `core/jf-web/tests/accounts.rs`, and the page's own part
  in `platforms/web/tests/unit/proAccounts.page.test.ts`.
