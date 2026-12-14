# ADR-0032: Pro codes, a signed list on GitHub, and the owner's controller

* Status: **Accepted** (the owner's decisions of 2026-12-07)
* Date: 2026-12-07
* Amends: ADR-0021 §2 (licence keys give way to codes in the apps), §4 (App
  Store and Google Play builds hide **Enter Code…** as they hid **Enter
  Licence Key…**), §6 (the privacy policy names the launch check)
* Numbered 0032: ADR-0031 is CSV playlists, For You and faster sources.
* Amended by: the owner's decision of 2026-12-14 (v0.1.0 ships with every
  Pro feature free for everyone, built with Pro Preview; the codes stay for
  later versions: §3)

## Context

For v0.1.0, the first official release, the owner asked: "separate the pro
and normal functions for this release v0.1.0, this is the first official
release, in settings enter code to unlock the pro function, make a
controller where i can add or remove codes and only I have the access,
check the pro availability every when the users opening the app, leave the
function a switch in the controller".

Their decisions (2026-12-07):
* **The controller is GitHub only**: no new account or service. It is an
  admin page on the Jellyfesh website that works only with the owner's
  GitHub token and signing key, both kept in the owner's browser. It
  publishes a signed list of valid codes, as hashes, to the repository. The
  owner accepts that a removal reaches apps within about 5 minutes and that
  anyone can see how many codes exist.
* **The switch** in the controller turns the launch check on and off. Off:
  apps stop checking codes at launch and keep their last answer. On: every
  launch checks.
* **Pro stays AI Lyrics, AI Sorting and Customize.** Everything else is
  free, including the coming Radio, QR sign-in and download settings.

What exists (ADR-0021): JFP1 licence keys verified offline against
`JF_LICENCE_PUBLIC_KEYS`, Pro Preview, store entitlements, and App Store and
Google Play builds that hide key entry. No licence key was ever sold.

### Facts checked on 2026-12-07

* **raw.githubusercontent.com** (`curl -D -` on this repository's files):
  * `access-control-allow-origin: *` and `cross-origin-resource-policy:
    cross-origin`, on 200 and on 404 alike, so Jellyfesh Web can read the
    list and tell "not there" from "offline";
  * a preflight (`OPTIONS` with `Access-Control-Request-Headers`) is
    answered **403**: the page must send a simple `GET` with no headers of
    its own (no `If-None-Match`; the browser's own revalidation is fine);
  * `cache-control: max-age=300`, an `etag`, and Fastly in front
    (`x-cache: HIT`, `source-age`): a change shows within about 5 minutes;
  * a query string does not get past the cache (`?v=<random>` was a HIT
    with the same `source-age`), so nothing can bypass those 5 minutes;
  * owner and repository names are not case-sensitive there.
* **WebCrypto Ed25519**: Firefox 129 (August 2024), Safari 17 and Chrome 137
  (2025) sign and verify with `{name: "Ed25519"}` (the browsers' release
  notes as search results quote them; MDN and caniuse were not reachable
  from this session). Private keys import as `pkcs8` (a fixed 16-byte
  prefix and the 32-byte seed); a private key exported as `jwk` carries its
  public key `x`. Checked in Node 22's WebCrypto with the test seed: the
  public key of `[7; 32]` is `ea4a6c63…d22c`, the one `web.yml`'s test build
  already knows. No library is needed. HKDF and AES-GCM are in WebCrypto
  everywhere.
* **api.github.com** answers a browser's simple request with
  `access-control-allow-origin: *` and exposes `X-RateLimit-Remaining`
  (checked 2026-12-08). Its answer to a preflight (the controller sends
  `Authorization`, and `Content-Type` on writes) could not be checked from
  this session, whose network refuses `OPTIONS`; the controller's tests
  mock the API, so its first real use is the check.
* **Rust**: `sha2` 0.11 and `aes-gcm` 0.11.1 are workspace dependencies;
  `hkdf` 0.13.0 (2026-03-30, MIT OR Apache-2.0, the newest release) is
  already in `Cargo.lock` through `secret-service`.

## Decision

### 1. Codes replace licence keys in the apps

The apps say **Enter Code…** where they said **Enter Licence Key…**. The
core no longer takes licence keys (`ActivateLicence` and `RemoveLicence` are
gone; a `pro_licence_key` kept from a beta is forgotten at start).
`core/jf-licence` keeps the JFP1 format and `tools/jf-licence` keeps making
key pairs: the same keys now sign the code list.

A **code** is 20 Crockford base32 characters, 100 random bits, shown as
`XXXXX-XXXXX-XXXXX-XXXXX`. Entry ignores case, white space (including the
ideographic space), hyphens and their look-alikes (`‐ ‑ ‒ – — ― − ー ｰ`),
zero-width characters and the soft hyphen; reads full-width letters and
digits as ASCII; and reads `O` as `0` and `I` or `L` as `1`. `U` is not a
Crockford digit. Anything else, or another length, is "That doesn't look
like a Jellyfesh code."

Only a hash is ever published: `SHA-256("jellyfesh pro code v1\0" ‖ the 20
characters)`, in lower-case hex. The code itself never leaves the device.

### 2. The list

One JSON file, `pro-codes.json`, on the branch `pro-codes` of the
repository. The branch is an orphan that holds only that file, so a change
starts no workflow (a push runs the workflows of the commit pushed, and
this one has none) and deploys nothing.

```json
{
  "format": 1,
  "key_id": 1,
  "payload": "{\"version\":3,\"updated_ms\":1796675000000,\"check_at_launch\":true,\"codes\":[{\"hash\":\"9f…\",\"added\":\"2026-12-07\",\"note\":\"base64…\"}]}",
  "signature": "128 hex digits"
}
```

* **The payload** is a JSON text kept as a string, and the signature covers
  its exact bytes: nothing is re-serialised before checking. It holds
  `version` (one more at each publish), `updated_ms` (when it was
  published, never earlier than the list it replaces), `check_at_launch`
  (the switch) and `codes`: each `hash`, the day it was `added` (UTC) and an
  optional encrypted `note`.
* **The signature** is Ed25519 over `"jellyfesh pro codes v1\0" ‖ payload`,
  by the key `key_id`. Licence keys sign `"jellyfesh licence v1\0" ‖ 16
  bytes`. The two prefixes differ at their 11th byte, so no message is valid
  in both, and a signature for one can never verify as the other. The keys
  are jf-licence's: `tools/jf-licence keygen` makes the pair and the public
  keys come from `JF_LICENCE_PUBLIC_KEYS`.
* **Notes** say who holds a code, for the owner only. The note key is
  HKDF-SHA256 of the 32-byte signing seed (no salt, info `"jellyfesh pro
  code notes v1"`); each note is AES-256-GCM with a random 12-byte nonce and
  the code's hash (its hex text) as additional data, stored as base64 of
  nonce ‖ ciphertext and tag. Apps ignore notes. A note sealed with another
  key stays as it is and the controller says it can't read it.
* **The address** is built into each app at build time: `JF_PRO_CODES_URL`
  when set, else
  `https://raw.githubusercontent.com/$GITHUB_REPOSITORY/pro-codes/pro-codes.json`
  for the repository the build ran in, else this project's
  (`ZodiaCALs/Jellyfesh`) for builds made outside GitHub Actions. The
  release and website workflows set `JF_PRO_CODES_URL` (from the variable of
  that name, else the default), because the Flatpak build sees only the
  variables its manifest gives it.
* Apps read at most 4 MiB and refuse a list with another `format`, a key id
  they don't know, a bad signature, a hash that is not 64 hex digits, or
  JSON that isn't the shape above (`Invalid`). A list older than the newest
  one the device has read (an `updated_ms` before it: a cached copy) is
  treated as not reached (`Unavailable`).

### 3. The check

The rules are one module, `jf_licence::check`, used by the core and by
Jellyfesh Web's jf-web alike; jf-web's comparison tests run the same
scenarios through both. The device keeps (`<data>/pro-code.json` in the
apps, local storage in the web) the code's hash and last group, when it was
entered, the last answer (listed or removed), when a list last answered for
it, why the last check failed, the switch as the newest list said it, that
list's `updated_ms`, and when the switch was last read. The code itself
goes where the core keeps other secrets: the keystore entry
`jellyfesh/~pro-code` (no plugin can name it), and in the web the
encrypted secret store. The check needs only the hash, so a device whose
keystore is unavailable keeps working.

* **Enter Code** reads the list (switch on or off) and accepts the code only
  if its hash is listed. A refusal says why (below) and leaves any code
  there was as it was.
* **At launch, while the switch is on**, the core checks in the background;
  start-up never waits. Listed: Pro stays on. Not listed: Pro turns off,
  "This code was removed, so Pro is off." (listed again later, it comes
  back). Not reached, or not verified: the last answer holds for **14 days
  from the last successful check**; after that Pro is paused until a check
  succeeds, saying why and what to do. While a check has failed, the core
  tries again when the platform reports the network back
  (`SetNetworkState`), at most every 6 hours while running, and on **Check
  Again**. A grace period that ends while the app runs pauses Pro then.
* **While the switch is off**: no checks and no revocation; the last answer
  holds, with no 14-day limit. The list is read at most once a day, only to
  see the switch. A list that says the switch is on again is used for the
  check at once.
* People without a code never contact GitHub.
* **Unchanged from ADR-0021**: Pro Preview comes first, then a store
  entitlement, then a code. App Store and Google Play builds hide code
  entry, and the core refuses `EnterCode` there. The Pro Preview defaults
  in `release.yml` and `web.yml` stay; v0.1.0's release prep turns Preview
  off.

  *Amended by the owner's decision of 2026-12-14,* "first release with all
  pro functions available": v0.1.0 is built with Pro Preview after all.
  `tools/release/release_kind.py` lists the versions that ship with every
  Pro feature free for everyone (`PRO_FREE`, which holds 0.1.0), and their
  full releases are Pro Preview builds that need no
  `JF_LICENCE_PUBLIC_KEYS`. Since Preview comes first, Pro is active for
  everyone in them and Enter Code… doesn't show; their status line says
  "Pro features are free in this version." The codes, the list, the check
  and the controller stay as decided here for later versions: a full
  release of a version left off the list is built without Pro Preview and
  requires them (docs/github.md, "Full release or pre-release").

The request is a plain `GET` of a public file: no code, no hash, no
identifier, no cookie (the core sends `User-Agent: jellyfesh/<version>`,
as its update check does).

### 4. The controller

`website/admin/` on the website, not linked from any page, `noindex`, no
build step (the site's build only adds `admin/config.json`: the repository,
branch, file and `JF_LICENCE_PUBLIC_KEYS`, so the page can tell whether the
signing key is one the apps know).

* **Credentials.** A fine-grained GitHub token with Contents read and write
  on this repository only, and the signing key as `tools/jf-licence keygen`
  writes it (64 hex digits, pasted or read from the file) with its key id.
  Both stay in the tab's memory, never in `sessionStorage`, which other
  pages of the site's origin could read in the same tab. With **Remember
  the token on this device**, `localStorage` keeps the token only sealed:
  AES-256-GCM with a random 12-byte nonce, under a key that is HKDF-SHA256
  of the 32-byte signing seed (no salt, info `"jellyfesh controller token
  v1"`, apart from the notes' key), stored as base64 of nonce ‖ ciphertext
  and tag. The next visit says a token is remembered and opens it once the
  signing key is entered (the owner enters it each session anyway). A
  token that doesn't open (another key, or changed) or that GitHub refuses
  is forgotten and asked for again. **Forget Token** removes it, and **Sign
  Out** leaves it sealed.
* **What it shows**: the switch, the number of codes, and each code's added
  date and note; **Add Code** makes a code with `crypto.getRandomValues`,
  shows it once with **Copy**, and publishes; **Remove** takes one code
  out; **Check a Code** says whether a pasted code is listed.
* **GitHub**: the contents API reads and writes the file; on first use the
  page makes the orphan branch with the git data API (blob, tree, a commit
  with no parent, then the ref), or adds the file to a `pro-codes` branch
  made by hand. A bad token, a missing permission, a used-up rate limit and
  a conflict (the file changed since it was read: reload) each say so.
* It signs with WebCrypto Ed25519, the same bytes the apps verify, and the
  same notes the Rust side seals (golden vectors).

### 5. Settings › Extensions › Jellyfesh Pro, in all five apps

**Enter Code…** opens **Enter Code** ("Code", placeholder
`XXXXX-XXXXX-XXXXX-XXXXX`; Cancel, **Activate**, which reads "Checking…"
while the list is read). The status line, from the `Pro` slice:

| State | Words |
| --- | --- |
| On, checked today | Pro is on · code …-{suffix} · checked today |
| On | Pro is on · code …-{suffix} · checked {date} |
| A check is running (not On) | Checking your code… |
| Unchecked | Couldn't check your code; Pro stays on until {date}. |
| Paused, offline | Pro is paused: connect to the internet so Jellyfesh can check your code. |
| Paused, unavailable | Pro is paused: Jellyfesh couldn't get the code list. Try again later. |
| Paused, invalid | Pro is paused: the code list couldn't be verified. Update Jellyfesh, then try again. |
| Removed | This code was removed, so Pro is off. |

**Check Again** (Unchecked, Paused, Checking) and **Remove Code…** ("Remove
the Code?", "Pro features stop until you enter a code or buy Jellyfesh
Pro.", **Remove Code**). Enter Code's refusals: "That doesn't look like a
Jellyfesh code.", "This code isn't valid. If you just got it, try again in a
few minutes.", "Couldn't check the code: connect to the internet and try
again.", "Couldn't check the code: Jellyfesh couldn't get the code list.
Try again later." and "Couldn't check the code: the code list couldn't be
verified. Update Jellyfesh, then try again." An accepted code says
"Jellyfesh Pro is on." The words are the same in every app and translated
into ja, zh-Hans and zh-Hant (docs/translations.md); `{date}` is the
platform's medium date in the person's locale, and "today" is the device's
calendar day.

### 6. The core's surface

* `Command::EnterCode { code }`, `RemoveCode`, `CheckCode` (Check Again).
* `ProSnapshot`: `active`, `source` (`None`, `Preview`, `Store { store }`,
  `Code { suffix }`), `preview`, `stores`, `codes` (show Enter Code…),
  `code: Option<ProCodeStatus>` (`suffix`, `state`: `On`, `Checking`,
  `Unchecked`, `Paused`, `Removed`; `checked_at_ms`, `until_ms`, `problem`:
  `Offline`, `Unavailable`, `Invalid`; `check_at_launch`), `entering` and
  `code_error` (`Malformed`, `NotListed`, `Offline`, `Unavailable`,
  `Invalid`).
* `ProConfig { preview, keys, codes_url, clock }`; tests set the address and
  a clock of their own.

## Consequences

* The owner manages codes from any browser with nothing to run or pay for.
  GitHub is the only service, and the list is public: anyone can count the
  codes and see when they were added, never who holds them.
* A removal or a new code reaches apps within about 5 minutes (GitHub's
  cache), and a running app sees it at its next launch. A code given out
  minutes after it was added may need a second try; the refusal says so.
* Losing the signing key means making a new pair, adding it to
  `JF_LICENCE_PUBLIC_KEYS` and releasing before lists signed by it are
  accepted; the switch can be turned off first so nobody is paused meanwhile.
* The controller's token has Contents write, which reaches every branch,
  `main` included; it is the owner's to keep short-lived. The pages of the
  `OWNER.github.io` origin (Jellyfesh Web at `/app/` and the owner's other
  Pages sites) share its storage, so the page keeps the token in memory, and
  a remembered one only sealed with a key from the signing key, which is
  never stored: those pages can read the sealed text but not the token.
* As before, the source is public and someone who builds it can remove the
  gate: the check keeps honest people honest.

## Tests

* `jf-licence`: normalisation (each look-alike, full-width input, wrong
  lengths), hashing, list signatures (another key, a changed byte, a
  licence key's signature offered as a list's and the reverse), and every
  rule of the check with explicit times: listed, removed, unreachable
  within and past 14 days, a bad signature, the switch off, the once-a-day
  read, an older list, retries.
* Golden vectors, `tests/contract/pro-codes.json`, made with the fixed
  **test** seed `[7; 32]` (never a release key): the Rust tests make and
  verify them; the controller's tests (Node's WebCrypto) verify the list,
  sign the payload to the same signature, seal the notes to the same bytes
  and read them.
* The core: the same rules end to end with a local mock server and a test
  clock (the request carries no code), keystore storage, store builds,
  precedence. jf-web: the same scenarios, compared with the core's.
* FFI contract tests for the new types and commands.
* The apps' logic tests; web unit tests; Playwright tests of the web app
  against a mock list and of the controller against a mocked GitHub API.
