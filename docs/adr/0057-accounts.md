# ADR-0057: Accounts: sign in with a name and a password instead of entering a code

* Status: **Accepted** (the owner's v0.2.0 request)
* Date: 2026-12-31
* Amends: ADR-0032 §5 and ADR-0043 §8 (what Settings offers), ADR-0043 §1 and §7 (the server's
  endpoints and the panel's operations), ADR-0054 §2 (who signs in), §5 (a page more in the panel)
* Codes go on working as they do, in every version.

## Context

For v0.2.0 the owner asked: "allow sign in instead of code, make accounts if it is easier to manage".

A code is 20 characters that a person types or pastes on every device and keeps somewhere. The owner
makes each one, publishes the signed list to GitHub, waits up to five minutes, sends the code and
later wonders who has it. An account is a name the person chose and a password they know; the owner
sees names, turns Pro on and off at once, and the person signs their old devices out themselves.

The Pro server (ADR-0043) has never been deployed when this is written, so no server of an earlier
version has to be served.

### Facts checked on 2026-12-31

* Cloudflare's free plan gives a request 10 ms of CPU time; WebCrypto's PBKDF2 there takes at most
  100,000 rounds. So the slow part of hashing a password cannot be the server's.
* OWASP's advice for PBKDF2 with HMAC-SHA-256 is 600,000 rounds. WebCrypto has it in every browser on
  a secure page, which the panel needs; `hmac` and `sha2` are in the workspace already.

## Decision

### 1. An account is a second way to hold Pro

* An account has a **name**, a **password**, and Pro or not: given by the owner (for good or until a
  day), or by a **code joined to it**. It allows a number of devices, as a code does.
* A device signed in to an account is recorded, counted, checked and signed out as one signed in with a
  code (ADR-0043 §2 and §3): the same table, the same answers, the same 14 days offline. In them the
  account stands under its **id**, 64 random hex digits, where a code stands under its hash.
* A device has one or the other: signing in takes the place of a code kept there, entering a code
  while signed in joins it to the account.
* Accounts need the Pro server. While none is known the apps offer codes only.
* Music, sources and settings have nothing to do with it: no account is ever needed to use Jellyfesh,
  and nothing of the person's library is sent.

### 2. Names and passwords

* **A name** has 3 to 64 letters, digits and `. _ - @ +`, of any script, without spaces; an e-mail
  address fits, and is not asked for. Names are the same when their **folded** forms are: NFKC, then
  lower case. A name stays: only a new account has another.
* **A password** has at least 8 characters and at most 128; any character counts, in NFKC.
* **The password never leaves the device.** The app makes a key from it:
  `PBKDF2-HMAC-SHA-256(password, salt, 600,000 rounds, 32 bytes)` with the salt
  `SHA-256("jellyfesh pro account salt v1\0" ‖ the folded name)`, and sends that key over https. The
  server keeps only the **verifier** `SHA-256("jellyfesh pro account verifier v1\0" ‖ the id's 32
  bytes ‖ the key)`, so a copy of the database signs nobody in, and guessing a password from it costs
  600,000 rounds a try.
* **A device's secret.** For each sign-in the app makes 32 random bytes, sends them with it and at every
  check, and keeps them with the other secrets. The server keeps their lock (ADR-0043 §3's). After the
  sign-in the password is not needed again and is not kept.
* A forgotten password: the owner makes a new one in the panel. Such a password, like the first one of an
  account the owner made, is **temporary**: the app asks the person to choose their own.

### 3. Who makes accounts

The panel has the choice, on its Accounts page: **People Can Make Accounts**

* **With a Code** (the default): who has a valid code makes an account in the app, and the code is
  joined to it. This turns the codes that are out there into accounts without any work for the owner.
* **Anyone**: an account made without a code has no Pro until the owner turns it on or a code is
  joined.
* **Only Me**: the owner makes every account.

The owner can always make one: a name, how long it has Pro, how many devices, a note; the panel makes a
password and shows it once, with the words to send.

A code is joined to one account at most, and only one whose lock the server knows (a code without a lock
can be claimed by whoever read the list; the panel gives it one). Devices signed in with the code itself
go on, and count with the account's devices within the code's limit; the code's expiry, removal and limit
in the list hold for the account as well.

### 4. The server

New tables (`migrations/0003_accounts.sql`): `accounts` (id, name, folded name, verifier, who made it,
Pro and until when, device limit, the joined code's hash, temporary, blocked, the owner's sealed note,
when it was made and last used) and `tries` (wrong passwords, for a day). `devices.lock` holds the lock of
the device's secret for a device of an account.

`POST /v1/account/…`, limited and answered as the apps' other endpoints. Every request has `nonce`,
`device`, `platform`, `os`, `model`, `app` as ADR-0043 §1 has them, and `proof`, this device's secret for
the account (64 hex digits). `code` is `{"hash", "proof"}` as `/v1/activate` takes them.

| Path | Also takes | Does |
| --- | --- | --- |
| `make` | `name`, `key`, maybe `code` | makes the account and signs this device in |
| `sign-in` | `name`, `key`, maybe `code`, maybe `instead_of` | signs this device in, within the limit; `instead_of` (a device's id) signs that one out first; `code` is joined when the account has no Pro |
| `code` | `hash` (the account's id), `code` | joins the code |
| `devices` | `hash` | the account's devices |
| `sign-out` | `hash`, `other` or `others: true` | signs out another device, or all others |
| `password` | `hash`, `key`, `new_key` | changes the password; the other devices stay |
| `delete` | `hash`, `key` | deletes the account with its devices and history |

`/v1/check` and `/v1/leave` take an account's id as `hash` with the device's secret as `proof`, and are
answered as for a code. Two verdicts are new: `no_pro` (signed in; the account has no Pro) and, for an
account whose Pro had an end, `expired`. An account the owner blocked answers `signed_out`.

The answers of `/v1/account/…` are signed as the others, over `"jellyfesh pro account v1\0" ‖ payload`,
whose fields are, in this order: `nonce`, `device`, `at_ms`, `result`, `account`, `list`, `wait_ms`,
`check_at_launch`, `list_ms`.

* `account`: null, or `{"id", "name", "pro", "until_ms", "limit", "devices", "code", "temporary"}`:
  whether Pro works now and until when (null: no end), the limit that holds (null: none), how many devices are
  signed in, whether its Pro comes from a code, whether its password is temporary.
* `list`: null, or the devices `{"device", "platform", "os", "model", "app", "first_ms", "last_ms"}`, the last
  used first (after `devices`, `sign-out` and `limit`).
* `result`: `ok`; `wrong` (no such name, or not its password: never which); `name` (it cannot be used);
  `taken`; `closed` (only the owner makes accounts); `code_needed`; `code_invalid` (not listed, expired,
  removed, or without a lock); `code_taken`; `limit`; `blocked` (after the right password only); `wait` (too
  many wrong tries: `wait_ms`); `full` (no more accounts without Pro now); `signed_out` (this device is not
  signed in to that account).

`tests/contract/pro-accounts.json` holds the server, the core, Jellyfesh Web and the panel to the same names, keys and
answers, and says the rest in its `rules` and `results`. What is easy to miss:

* `account` comes with `ok` (but after `delete`) and with `limit`; its `limit` and `devices` count the account's devices and
  those signed in with its code itself.
* `limit` after `make` means that the account **was** made, with its code, and only this device is not signed in yet:
  `sign-in` with `instead_of` does that.
* A device of an account is signed out when a check says `signed_out`, `unknown` or `not_listed` (the account is gone).
* A code kept on the device is let go of only once the account's own Pro works.
* An IPv6 network (/64) counts as one address.
* A blocked account's joined code goes on working by itself: who wants that to end too removes the code.

Against guessing and filling: 10 wrong passwords for a name from one address, 30 from one address and 50 for a
name in 15 minutes, then `wait`; 5 new accounts a day from one address; at most 1,000 accounts that have
neither Pro nor a code. An account without Pro that nobody used for a year is deleted. The rest is kept as
ADR-0043 §2 says; the owner's Delete Account and the person's delete everything at once.

`GET /v1/status` says `api: 3` and `accounts: {"sign_up": "code" | "open" | "off"}`.

### 5. The panel's operations

`POST /v1/admin`, signed as before (ADR-0043 §7):

| `op` | Does |
| --- | --- |
| `accounts` | every account with its devices in use and last use, and who may make accounts |
| `account_add` | `id` (the panel's 32 random bytes), `name`, `key`, `pro`, `pro_until_ms`, `devices`, `note`: makes one, its password temporary |
| `account_set` | `id` and any of `pro`, `pro_until_ms`, `devices`, `note`, `blocked`; blocking signs its devices out |
| `account_password` | `id`, `key`, `sign_out`: a new temporary password, and all devices signed out if asked |
| `account_forget` | `id`: deletes it with its records |
| `sign_up` | `value`: `code`, `open` or `off` |

`devices`, `history`, `activity`, `sign_out` and `sessions` take or give an account's id where they have a
code's hash; `overview` counts the accounts. The history has the accounts' events: `account_made`,
`account_added`, `pro_on`, `pro_off`, `password`, `blocked`, `unblocked`, `code_joined`, beside those there are.
Notes are sealed for the owner as the codes' are (ADR-0032 §2), with the id as additional data: the server
cannot read them.

What it answers:

* `accounts`: `{"now_ms", "sign_up", "accounts": [{"id", "name", "made_by": "owner" | "person", "pro",
  "pro_until_ms", "devices", "code", "temporary", "blocked", "note", "made_ms", "last_ms", "active", "signed_out"}]}`.
  `pro`, `pro_until_ms` and `devices` (the limit, or null) are what the owner gave, as `account_set` takes them;
  `code` is the joined code's hash or null; `active` and `signed_out` count the devices.
* The other five: `{"ok": true}`, and `"devices": n`, how many were signed out, with `blocked: true` and with
  `sign_out: true`. Refused: `{"error": …}` with `taken` (409), `name` (400) or `unknown-account` (404).
* `overview.accounts`: `{"total", "pro", "waiting", "blocked", "new"}`: with Pro now, without Pro and without a
  code, blocked (and in neither of those two), made by people in the last 7 days. `overview.codes` has codes only.
* The history's `detail`: `pro_on` `{"to": pro_until_ms}`, `pro_off` `{}`, `password` `{"by": "owner" | "person"}`,
  `code_joined` `{"code": hash}`, `account_made` and `account_added` `{"name"}`. A limit, day or note that
  `account_set` changes is written as the codes' `limit_changed`, `expiry` and `note`.

### 6. The rules in the apps

In `jf_licence::check`, shared by the core and Jellyfesh Web as before. What is kept is an account
instead of a code: its id, name, this device's secret, and what the last answer said. As for a code: a
check at each launch while the switch is on, 14 days when none succeeds, an expiry that ends it whatever
else holds, a retry when the network comes back. Different:

* The signed list says nothing about an account. It is read only to see the switch and to find a server
  that moved; when it names none any more, the 14 days run.
* A server with other keys does not know the device: the person signs in again.
* `no_pro` keeps the device signed in with Pro off; the next check may turn it on. Check Again asks at once.
* Signing in is always the person's act, so there is no offer to sign in (ADR-0054 §2) for an account.

### 7. The apps

Settings › Extensions › Jellyfesh Pro and the Pro sheet offer **Sign In…** first, then **Enter Code…**
(`docs/ui.md`, "Accounts"). Store builds have neither, as before.

## Consequences

* The owner manages people, not strings: a change of an account holds at the device's next check, without
  GitHub in between.
* The server's database is now worth keeping: it holds who has Pro. On a NAS it is one file to copy
  (ADR-0058); D1 keeps 7 days of its own on the free plan ("Time Travel").
* The server's own key could always say "active" to any device (ADR-0043 §6); accounts add no trust to it.
* A person who tells others their name and password shares their Pro, within the device limit, as with a code.

## Not chosen

* **E-mail with a link or a code to sign in**: it needs a service that sends mail, an address of every
  person, and a second place that can be down.
* **Sign in with GitHub, Google or Apple**: each needs the owner's registration there, not all work in every
  country, and the owner's people have different ones.
* **Codes hidden behind a name** (the password opens a sealed code): the list on GitHub would stay between the
  owner and every change.
* **The password itself sent to the server**: https would carry it, but the owner's server would see it, and
  people use passwords twice.
