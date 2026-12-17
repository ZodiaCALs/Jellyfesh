# ADR-0043: Pro devices, device limits, expiry dates and reviewing codes

* Status: **Accepted** (the owner's answers for v0.1.1)
* Date: 2026-12-16
* Amends: ADR-0032 §2 (list format 2), §3 (the Pro server signs devices in;
  expiry), §4 (the controller), §5 (new status lines and refusals), §6 (the
  core's surface); ADR-0021 §6 (the privacy policy names the Pro server)
* Numbered 0043: 0038 to 0042 are the other v0.1.1 changes.

## Context

For v0.1.1 the owner asked: "add signin devices for each code in the
controller with more detailed information (ip, os, etc), allow setting the
expiration date and review the code".

Their answers:

1. **A server on Cloudflare Workers**, on the owner's own account and its
   free plan: a Worker and a database, with wrangler's version pinned,
   deployed from a GitHub workflow with the secrets `CLOUDFLARE_API_TOKEN`
   and `CLOUDFLARE_ACCOUNT_ID`, and skipped with a notice without them. Apps
   learn the server's address from a build variable, as they learn the
   list's.
2. **Recorded per device**: the IP address, the approximate location
   Cloudflare gives (country and city) if documented, the system and its
   version, the device's model, the Jellyfesh version and platform, the
   first sign-in and the last check. Each install has a random device ID.
   Retention short and sensible, and documented.
3. **A device limit per code**, chosen by the owner (for example 3). A new
   device past it is refused with a clear message; the controller can sign a
   device out, which loses Pro at its next check. Offline, the existing
   grace stays.
4. **Expiry dates**, optional per code, set when it is added or later
   (extended, shortened, removed). Apps stop accepting a code after its
   expiry; the offline grace never runs past it; the server refuses expired
   codes. The signed list carries it.
5. **Review**: a details view per code (status, added, expiry, limit, note,
   devices with every field and **Sign Out**, a history of sign-ins,
   sign-outs and changes), and the code shown again on request.
6. **Security**: admin calls signed with the owner's Pro signing key, with a
   time and a nonce, no admin password; the server validates codes against
   the signed list; apps send the code's hash, never the code; every input
   validated; a rate limit per IP; answers apps trust signed by a key the
   server holds.
7. **All five apps and the core**: the core talks to the server; the apps
   give it the device's details; Jellyfesh Web uses User-Agent Client
   Hints. Settings says what is sent. Store builds take no codes and send
   nothing.
8. **Privacy and terms**: the drafts say what is sent, where it is kept,
   why, for how long, and how a device is removed.

### Facts checked on 2026-12-15 and 16

Cloudflare's documentation was read from its source,
`github.com/cloudflare/cloudflare-docs` (production branch), since
developers.cloudflare.com was not reachable from this session; the API
token permissions from Cloudflare's OpenAPI description in the same
repository; versions from the npm registry.

* **Workers Free**: 100,000 requests a day; 10 ms of CPU time per request
  and per cron run (waiting on the network or the database doesn't count).
* **D1 Free**: 10 databases, 500 MB each, 5 GB per account; 5 million rows
  read and 100,000 rows written a day (an index adds a written row; the
  limits reset at 00:00 UTC); 50 queries per invocation, a `batch()`
  counting once.
* **KV Free**: 1,000 writes a day to different keys, one per second to the
  same key, and reads that can lag writes: no way to count a code's devices
  and refuse the one too many atomically. **Durable Objects** are on the
  Free plan with SQLite storage (5 GB per account) and are atomic, but one
  object per code would scatter the controller's summary and the daily
  clean-up across objects. **D1** is one SQLite database: one
  `INSERT … SELECT … WHERE (count of the code's devices) < limit` is atomic,
  so two devices signing in at once can't both take the last place. D1 it
  is.
* **request.cf** documents `country` (the two-letter code, as in the
  `CF-IPCountry` header) and `city`; `CF-Connecting-IP` carries the client's
  address.
* **The Rate Limiting binding** needs wrangler 4.36.0 or later; a period is
  10 or 60 seconds; counts are approximate, eventually consistent, and kept
  apart in each Cloudflare location.
* **Cron Triggers** run on the Free plan, 5 per account; the server uses one
  (the daily clean-up).
* **API token permissions**: D1's endpoints need "D1 Write" (shown as
  Account → D1: Edit); uploading a Worker, its secrets and its workers.dev
  route need "Workers Scripts Write" (Account → Workers Scripts: Edit).
  Nothing else is needed when the account ID is given.
* **workers.dev**: an account gets its `*.workers.dev` subdomain when
  Workers & Pages is first opened in the dashboard; a deploy before that
  fails asking for one.
* **Versions** (pinned in `server/pro/package.json` and its lock file):
  wrangler 4.170.0 (2026-12-01), @cloudflare/vitest-plugin 1.10.2,
  @cloudflare/workers-types 5.20261129.1, vitest 5.1.0, vite 8.3.7,
  TypeScript 6.0.3; `compatibility_date` 2026-11-28, which the workerd of
  that wrangler (1.20261129.1) supports.

## Decision

### 1. The Pro server

`server/pro/`: a Worker named `jellyfesh-pro` with a D1 database of the same
name, at `https://jellyfesh-pro.<the account's subdomain>.workers.dev`.
`.github/workflows/pro-server.yml` tests it on pull requests and pushes
that change it (in workerd, with no account) and deploys it when started by
hand on the default branch or on pushes to `main` that change it: it finds
or makes the database, applies `server/pro/migrations/`, and deploys with
the list's address (`JF_PRO_CODES_URL`, else this repository's
`pro-codes` branch), the owner's public keys (`JF_LICENCE_PUBLIC_KEYS`) and
the controller's origin (`JF_PRO_ADMIN_ORIGIN`, else
`https://OWNER.github.io`). Without the two Cloudflare secrets the deploy
is skipped with a notice.

| Endpoint | Who | What |
| --- | --- | --- |
| `POST /v1/activate` | Enter Code | signs this device in with the code, within its limit |
| `POST /v1/check` | the launch check, Check Again | says whether this device is still signed in; never signs it in |
| `POST /v1/leave` | Remove Code | signs this device out |
| `POST /v1/admin` | the controller | a code's devices and history, Sign Out, the owner's changes, forgetting a deleted code |
| `GET /v1/status` | the owner, the workflow | the server's public key and the list it reads |

An app's request is JSON: `hash` and `proof` (64 hex digits each), `device`
(this installation's ID) and `nonce` (32 hex digits each), `platform`
(`macos`, `windows`, `linux`, `android`, `web`), `os` and `model` (at most
64 characters, no control characters) and `app` (the Jellyfesh version, at
most 32 of `0-9 A-Z a-z . + -`). Anything else, or more than 4 KiB, is
refused with 400 or 413. Requests are limited to 20 a minute per address
for the apps and 120 for the controller, per Cloudflare location (the
binding is approximate). The core sends `User-Agent: jellyfesh/<version>`
and `Content-Type: application/json`; Jellyfesh Web sends a `text/plain`
body, so a browser needs no preflight.

The server reads the owner's list from its address at most once a minute,
verifies it with the owner's public keys exactly as the apps do, and keeps
the newest one it verified in the database: GitHub being unreachable leaves
it answering from that copy, and an older copy from a cache never replaces
a newer one. It answers "not listed" to anyone without the code (below), so
the public list's hashes can't be used to fill a code's places.

### 2. What it records, and for how long

| Record | Holds | Kept |
| --- | --- | --- |
| a device | the code's hash, the install's ID, signed in or out, platform, system, model, Jellyfesh version, first sign-in, last sign-in or check, when it was signed out | signed in: until 90 days after its last check, counting only time while the controller's switch is on (devices don't check while it is off); signed out: 90 days after the sign-out |
| its address and place | the IP address it last came from, and the country and city Cloudflare gives for it | 30 days after it was seen, then cleared |
| the history | sign-ins, refusals (at most one an hour per device), sign-outs, Remove Code, and the owner's changes, each with its time, device and address | 90 days (addresses cleared after 30) |
| admin nonces | the nonce of each admin request | 10 minutes |
| the list | the newest verified list, and since when the switch is on | until replaced |

A cron trigger deletes what is past its time once a day (03:23 UTC).
**Delete for Good** in the controller deletes the code's devices and
history at once. The server never stores a code or a proof, never the name a
person gave a device (no app sends one), and keeps no request logs: Workers
Logs and wrangler's metrics are off, and errors are logged without
addresses or bodies. A device the server has forgotten is unknown: its next
check signs it out, and entering the code again signs it back in if there
is room.

Why: to keep each code within its device limit, and to show the owner
which devices use a code so they can answer a buyer and sign a lost device
out. The address and place show the owner where a sign-in came from (a
code shared far and wide shows), and go after 30 days.

### 3. Device limits and sign-outs

* **A proof and a lock.** Apps send the code's hash (ADR-0032) and its
  **proof**, `SHA-256("jellyfesh pro code proof v1\0" ‖ the 20
  characters)`, never the code. The list publishes each code's **lock**,
  `SHA-256("jellyfesh pro code lock v1\0" ‖ the proof's 32 bytes)`. The
  server signs a device in only when the proof's lock is the listed one, so
  knowing a hash from the public list isn't enough to take a place. The
  proof is sent only to the server, which never stores it.
* **Enter Code** asks `/v1/activate`. A device already signed in stays so;
  a new one is signed in if fewer devices than the limit are; otherwise the
  answer is `limit`, with the number of devices: "This code has reached its
  device limit ({count}). Remove it from one of its devices, or ask the
  seller to sign one out." The code is not kept, and any earlier code stays
  as it was.
* **The launch check** (while the switch is on) asks `/v1/check`. Signed
  in: Pro stays on, and the record shows the check. Signed out by the owner,
  or unknown to the server (its record aged out or was deleted): Pro turns
  off,
  "This device was signed out of this code, so Pro is off. Enter the code
  again to sign it back in.", and the device stops checking. A check never
  signs a device in, so a forgotten device has to enter the code again,
  within the limit.
* **Remove Code** forgets the code at once and tells `/v1/leave`, which
  frees the device's place; offline, the place stays taken until the owner
  signs the device out or the record ages out.
* **The controller's Sign Out** marks the device signed out; it loses Pro at
  its next launch check. Lowering a limit signs no device out: the owner
  chooses which.
* **Offline**, nothing changes from ADR-0032: the last answer holds for 14
  days from the last successful check, then Pro pauses until a check
  succeeds. **While the switch is off** the apps send the server nothing:
  they read the list once a day to see the switch and the code's expiry,
  and keep their last answer.
* A code without a limit is signed in on any number of devices, each still
  recorded. Builds without a Pro server can't count devices: the limit binds
  builds that have one.

### 4. Expiry dates

* A code may have an expiry, `expires_ms` in the list: the controller takes
  a day and stores the next midnight UTC, so the code works through that
  day in UTC. The apps word it by the last moment it works ("This code
  works until {date}."), in the person's time zone.
* Past it the code ends, whatever else holds: Pro turns off, "This code
  expired on {date}, so Pro is off.", offline or not, switch on or off. The
  14-day grace never runs past it. Enter Code refuses an expired code ("This
  code has expired."), from the list in builds without a server and from
  the server in builds with one, which answers `expired` and records the
  attempt.
* The owner can extend, shorten or remove an expiry in the code's details.
  Apps learn it at their next check (with the switch off, at their daily
  read of the list); an expired code that is extended comes back at the next
  check, and **Check Again** shows for it.

### 5. The list, format 2

```json
{
  "format": 2,
  "key_id": 1,
  "payload": "{\"version\":4,\"updated_ms\":1797000000000,\"check_at_launch\":true,\"codes\":[{\"hash\":\"9f…\",\"lock\":\"3c…\",\"added\":\"2026-12-16\",\"expires_ms\":1798761600000,\"devices\":3,\"note\":\"base64…\",\"code\":\"base64…\"}]}",
  "signature": "128 hex digits"
}
```

* The signature is Ed25519 over `"jellyfesh pro codes v2\0" ‖ payload`.
  The prefix differs from format 1's at its 22nd byte and from licence
  keys' at its 11th, so a signature for one is never valid for another.
* Each entry: `hash`, `lock` (absent for codes added before v0.1.1),
  `added`, and optionally `expires_ms`, `devices` (1 to 1000), `removed`
  (the day the owner removed it: the entry stays so the controller can show
  and restore it, and apps treat it as not listed), `note` and `code`. A
  hash listed twice makes the list malformed.
* **`code`** is the code itself, sealed for the owner: AES-256-GCM under
  HKDF-SHA256 of the signing seed (no salt, info `"jellyfesh pro code text
  v1"`), with a random 12-byte nonce and the hash's hex as additional data,
  as the notes are (ADR-0032 §2). Only the controller, with the signing key,
  can show it again. Codes added before v0.1.1 have none ("This code was
  added before codes were kept in the list, so it can't be shown again"),
  and no lock, so they can't take a device limit.
* v0.1.1 apps and the server read formats 1 and 2. The controller reads
  both and publishes format 2 at its next change, saying so first.
* **v0.1.0 apps refuse format 2** as a list that doesn't verify, as
  ADR-0032 §2 says of any other `format`. With the switch on, their launch
  check fails: Pro holds for 14 days from their last successful check, then
  pauses with "Pro is paused: the code list couldn't be verified. Update
  Jellyfesh, then try again."; Enter Code says "Couldn't check the code:
  the code list couldn't be verified. Update Jellyfesh, then try again."
  With the switch off they keep their answer, as they do whenever a read
  fails. An owner who wants v0.1.0 users undisturbed turns the switch off
  before the first format 2 list and on again once most have updated.

### 6. Answers signed by the server

An answer is `{"format": 1, "key_id", "payload", "signature"}`, Ed25519 over
`"jellyfesh pro server v1\0" ‖ payload`, where the payload holds the
request's `nonce`, `hash` and `device`, the time, the `verdict` (`active`,
`limit`, `signed_out`, `expired`, `not_listed`, `unknown`, `left`), the
number of devices signed in, the code's `limit` and `expires_ms`, the
switch, and the list's `updated_ms`. Apps accept an answer only if it
verifies with a key built into them (`JF_PRO_SERVER_KEYS`) and repeats
their nonce, hash and ID.

Why sign: TLS alone would leave the answer as strong as the weakest trusted
certificate on the device, and anyone who can add one (a company proxy, a
person on their own computer) could answer "active" for any code. v0.1.0's
list is signed, so an unsigned server would make the check weaker than it
was. The nonce stops an old answer being replayed, and the hash and ID stop
one device's answer being used by another. The key is the server's own, not
the owner's list key, which never leaves the owner's hands: the workflow
makes it at the first deploy (`1:` and 64 random hex digits), keeps it only
as the Worker's secret `SERVER_KEY`, never prints it, and never replaces
it; the run's summary shows its public half for `JF_PRO_SERVER_KEYS`. The
secret `JF_PRO_SERVER_SIGNING_KEY`, if set, is used instead. A new key takes
a release that knows it: `JF_PRO_SERVER_KEYS` takes several (`1:…,2:…`).

### 7. The controller's requests

`POST /v1/admin` takes `{"key_id", "payload", "signature"}`: Ed25519 over
`"jellyfesh pro admin v1\0" ‖ payload` with the owner's list key, verified
with `JF_LICENCE_PUBLIC_KEYS`. The payload has `op`, `at_ms` (within 5
minutes of the server's clock) and a `nonce` accepted once (the server
remembers nonces for 10 minutes, past the 5 minutes a request is good
for). No password: the signing key the controller already asks for is the
credential.

| `op` | Does |
| --- | --- |
| `summary` | each code's signed-in and signed-out devices and last check |
| `devices` | a code's devices with every field |
| `history` | a code's history, newest first (at most 500 rows) |
| `sign_out` | signs a device out |
| `log` | records the owner's change: `added`, `expiry`, `limit_changed`, `removed`, `restored`, `note`, with `from` and `to` |
| `forget` | deletes a code's devices and history (Delete for Good) |

Answers to the controller go only to the origins in `ADMIN_ORIGINS`
(`Access-Control-Allow-Origin` echoes the page's origin); apps' endpoints
allow any origin. Admin answers aren't signed: they are read by the owner's
own page over TLS and decide nothing in an app.

### 8. The apps and the core

* **Build variables**: `JF_PRO_SERVER_URL` (an `https://` origin; `http://`
  only for 127.0.0.1 and localhost, for tests) and `JF_PRO_SERVER_KEYS`
  (`id:hex`, like `JF_LICENCE_PUBLIC_KEYS`), both or neither. With both,
  builds sign devices in with the server; without, they read the list as in
  v0.1.0 and send nothing about the device. `release.yml` and `web.yml` pass
  them from the repository variables; a release with only one stops at its
  first job.
* **The core** (`jf_licence::check`, `jf_licence::server`, `jf-core`,
  `jf-web`) makes the requests, checks the answers and applies the rules
  above; the platforms give it `DeviceDetails { platform, os, model }` and
  show what it says. Each install's ID is 16 random bytes kept with the
  code's state (`pro-code.json`; `localStorage` on the web), made when a
  code is first entered in a build with a server and kept after Remove
  Code, so an install keeps one record per code.
* **What each app sends** as `os` and `model`:

  | App | System | Model |
  | --- | --- | --- |
  | macOS | "macOS 15.2" (`ProcessInfo`) | the `hw.model` sysctl ("Mac14,2") |
  | Windows | "Windows 11 (10.0.26100)" | the firmware's manufacturer and product ("Microsoft Surface Laptop 7") |
  | Linux | os-release's `PRETTY_NAME` (the host's in the Flatpak) | the firmware's DMI vendor and product ("LENOVO 21CB00A2US") |
  | Android | "Android 15" | manufacturer and model ("Google Pixel 9") |
  | Jellyfesh Web | from User-Agent Client Hints: "Windows 11", "macOS 15.2", "Android 15" | the device model where the browser gives one, and the browser: "Pixel 9 · Chrome 131"; from the user agent string in Firefox and Safari |

  Placeholder firmware texts ("To be filled by O.E.M.") are left out; no app
  sends the device's name.
* **Settings › Extensions › Jellyfesh Pro** adds, in all five apps and four
  languages (docs/ui.md, docs/translations.md): "Pro is on · code
  …-{suffix} · signed in on this device · checked today" (or `{date}`);
  "This code works until {date}." under the line while a code with an
  expiry works; the Expired and Signed-out lines; and a note saying what
  entering a code sends (with a server: the fingerprint of the code, a
  random ID, the system and model and the Jellyfesh version, and that the
  server sees the IP address and approximate location; without: that
  nothing about the person or the code is sent). Enter Code adds the
  `limit` and `expired` refusals. App Store, Microsoft Store and Google Play
  builds still take no codes and send nothing.
* **The first-launch welcome** (another v0.1.1 change) can say, in builds
  with a server: "If you enter a Jellyfesh Pro code, this device signs in
  with the Jellyfesh Pro server, which keeps its details and your IP address
  to enforce the code’s device limit." (translated in docs/translations.md).

### 9. The controller

* **Add Code** takes a device limit (3 by default; empty for none) and an
  optional expiry day, besides the note; the code is shown once and kept
  sealed in the list.
* **The list** shows each code's added day, note, status (Active, Expired,
  Removed), expiry and devices in use (with the server).
* **Details** for each code: its facts; **Show Code** and **Copy**; forms
  for the expiry, the device limit and the note; the devices (system and
  model, platform, Jellyfesh version, address and place, first sign-in,
  last check) with **Sign Out**; the history; and **Remove Code**,
  **Restore Code** and **Delete for Good** (which also forgets the code's
  records on the server). The owner's changes are logged in the history.
* `admin/config.json` gains `server_url`, and the site's build adds the
  server's origin to the page's `connect-src` (`tools/release/build_site.py`).
  Without a server the controller manages the list as before and says that
  devices need the Pro server.

## Consequences

* The owner runs one more service, on their own Cloudflare account, free at
  a seller's scale: each check writes a few rows, and the 100,000 rows a day
  cover tens of thousands of launches. CPU time per request (10 ms on the
  free plan) grows with the list, which is verified at most once a minute;
  lists of thousands of codes were not measured on Cloudflare.
* A device limit is as strong as the build that enforces it: builds without
  the server don't count devices, and a modified build can skip any check
  (as ADR-0032 said, the check keeps honest people honest).
* Buyers' devices, addresses and places are personal data held for the
  seller: the privacy policy says what, why, where and for how long, and how
  to have a device removed (Remove Code, or asking the seller).
* v0.1.0 users need v0.1.1 once the list is in format 2 and the switch is
  on (§5).
* Losing the server's key means a new key and a release; until then, turn
  the switch off so apps don't ask.

## Tests

* `jf-licence`: proofs and locks, format 2 lists (expiry, limits, removals,
  duplicates, both domains, a format 1 list relabelled), sealed codes,
  answers (another key, a changed byte, another nonce, hash or device), and
  every new rule of the check; golden vectors in
  `tests/contract/pro-server.json` made with the **test** seeds (list key
  `[7; 32]`, server key `[5; 32]`), checked by the Rust tests, the Worker's
  and the controller's.
* The core end to end against a mock Pro server (limits, expiry, removal,
  sign-outs, unknown devices, Remove Code), and jf-web's comparison with it.
* The Worker in workerd with a local D1 (`@cloudflare/vitest-plugin`): every
  verdict, the lock, the limit under concurrent sign-ins, input validation,
  admin signatures, clock skew and replays, CORS, rate limits and the
  retention sweep, with the list served by a stub and no network.
* FFI contract tests; the apps' logic tests; Jellyfesh Web's unit tests;
  the controller's unit tests and Playwright tests against a mocked GitHub
  API and a mock Pro server on 127.0.0.1, with every other host blocked.
