# ADR-0036: QR and key sign-in: a QR code beside Jellyfin's Quick Connect code (plugin API 1.5), API keys for Subsonic, and where no QR code is possible

* Status: **Accepted**
* Date: 2026-12-10
* Amends: ADR-0004 (the `qr` login kind gains an optional QR code beside a
  code), ADR-0015 §3 (Subsonic's API-key errors in words); keeps ADR-0011
  (Spotify's browser sign-in) and ADR-0015's "API key first" for Subsonic

## Context

For v0.1.0 the owner asked: "add qr code signin available for all
platforms", and clarified on 2026-12-07: **every music service** gets QR
sign-in where the service allows it, in all five apps. The research of
2026-12-07 (V: read in a primary source; U: secondary source only) found:

| Service | QR sign-in today | What the service allows |
| --- | --- | --- |
| Jellyfin | Quick Connect shows a six-digit code to approve in Jellyfin; no QR code | jellyfin-web (checked in 12.4) fills in the code from `<server>/web/#/quickconnect?code=NNNNNN`: the web client's behaviour, not a documented API. The phone must reach the server and be signed in to its web client. (V) |
| Subsonic, Navidrome | none | No QR or code flow in OpenSubsonic. OpenSubsonic `apiKeyAuthentication` instead, in Navidrome since 0.65.0 (2026-11-29): one key per player, `apiKey=` without `u`, errors 42, 43 and 44, the extension listed by `getOpenSubsonicExtensions`. (V) |
| QQ Music (official) | none: `qqmusic-skills` takes a personal API key only | QR sign-in exists only on Tencent's partner Open Platform, with an app id and key Tencent assigns to business partners (car and TV makers), and a device flow that needs the phone to reach the device on the network. **Not possible.** (V) |
| Spotify | browser sign-in with PKCE and the loopback redirect `http://127.0.0.1:29817/callback` | No device flow (RFC 8628) for third parties. A QR code of the authorisation URL would need a hosted bridge page registered as each person's redirect URI that forwards to the desktop's local address, with the phone on the same network; whether browsers' local-network rules allow it is unverified. **Out of scope.** |
| NetEase Cloud Music (official) | QR code for the NetEase Cloud Music app, after the App ID and key | Built. Risk (U): other developers' live tests say the open platform's gateway answers only requests that identify as NetEase's own `ncmcli`, with the real public client address and an anonymous token. Posing as `ncmcli` would be impersonation. |
| NetEase Cloud Music, QQ Music (unofficial) | QR code (NetEase's web QR; WeChat's for QQ Music) | Built (ADR-0012, ADR-0033). |

The plugin API's `qr` kind already carries a QR code (`show-qr`, as NetEase
uses it) or a code to type elsewhere (`show-code`, as Jellyfin uses it), but
not both at once. Jellyfin needs both: the code stays the way to sign in from
a TV or another app, and the QR code is the quick way from a phone. WIT
records and variants cannot grow: a plugin built for API 1.0–1.4 exports
`auth` with today's `code-display`, and the host must keep loading it.

The Subsonic plugin has signed in with API keys since v0.0.4 (manifest
`auth = ["api-key", "password-exchange"]`, ADR-0015 §3): the key form only
when the server lists the extension, `apiKey` without `u` in every request,
`tokenInfo` for the account's name, and a password sign-in that tells the
person to make a key when the server offers keys. Error 42 had one vague
sentence for both kinds, 43 became an internal error, and 44 said only
"did not accept this API key".

## Decision

### 1. Plugin API 1.5: `code-link`, a QR code beside a code

* **The export** (`plugins/wit/code-link.wit`, world `code-link-part`):
  `link(code, state) -> result<option<string>, plugin-error>` gives the
  page where a code shown with `show-code` goes, with the code filled in:
  what RFC 8628 calls `verification_uri_complete`, which its §3.3.1 suggests
  showing as a QR code. `code` is the code as the step shows it; `state` is
  the `flow-step.state` returned with that step (a device flow can keep the
  service's own `verification_uri_complete` there).
* **Declared, not guessed**: the manifest's `[qr] code_link = true` (with
  `auth = ["qr"]` and `api_version = "1.5"`). The host looks the export up
  only for such packages, as every export since ADR-0018; a component
  without it cannot declare it (install and `jf-plugin pack` refuse). Nothing
  of 1.0–1.4 changed, so their plugins load unchanged; the SDK's
  `Plugin::code_link` answers none by default.
* **The login machine asks** (`jf_plugin_model::auth`, shared by the native
  host and Jellyfesh Web): once per code shown, under the usual call limits
  (200 ms of CPU, 10 s), before the step is shown; the same code polled again
  keeps its page. The code it passes is the one the step shows (cut to 64
  characters, control characters removed). The page is used only when it is an `http` or `https` URL
  with a host, without a user name or password (a QR code is seen by whoever
  looks at the screen), of at most 2 KiB, on the plugin's allowlist, as
  pages a flow opens are. A missing page, an error, a trap or a timeout only
  leaves the QR code out; the login goes on with the code.
* **The step**: `AuthStep::ShowCode` gains `qr: Option<String>` in the model,
  the core and the FFI (UniFFI and the C# JSON mirror; the contract's code
  step carries one).
* **Merging with Radio's 1.5.** The Radio branch also raises the plugin API
  to 1.5 (its `similar` export, ADR-0035). Both changes add exports and
  manifest keys only, so v0.1.0's API 1.5 is both; the WIT version lines and
  the API-version tests are the same edits in both branches.

### 2. The apps: the same words and layout everywhere

When the code step has a `qr`, every app shows, under the code and the
plugin's sentence: the QR code (dark modules on white with the quiet zone,
whatever the appearance), then "Scan with your phone, sign in to {service}
there, then approve." and "Your phone must reach {service} at the same
address as this device.", then "Waiting for approval…". `{service}` is the
source's name. Without a `qr` the step is as before. The words are the
apps' own, translated into ja, zh-Hans and zh-Hant (`docs/translations.md`);
the plugin's sentences stay the plugin's. Each app draws the QR code with the
encoder it already uses for `show-qr`.

### 3. Jellyfin: the server's Quick Connect page

The plugin (0.0.9, API 1.5) answers `<server>/web/#/quickconnect?code=NNNNNN`
from the address the person entered, base path and IPv6 brackets included,
and none for a code of anything but digits or an address only this device
can open (`localhost`, `127.0.0.0/8`, `::1`, `0.0.0.0`, link-local IPv6,
which needs this device's zone). Other names pass: the second sentence says
the phone must reach the server at that address. The page is jellyfin-web's
behaviour, not a documented API, so the code stays on screen; if a future
jellyfin-web drops it, the page opens empty and the person types the code.

### 4. Subsonic and Navidrome: API keys, no QR code

* No QR code: OpenSubsonic has no such sign-in. **Enter API Key** stays the
  way that keeps the password off the device.
* Offered only when the server lists `apiKeyAuthentication`; requests carry
  `apiKey` and never `u`, `t`, `s` or `p` (unchanged).
* The extension's errors in words, each followed by the server's `helpUrl`
  as "More: …" when it is an http or https address of printable ASCII (at
  most 512 bytes):
  * **42** with a key: "The server does not accept API keys for signing in,
    although it lists them. Sign in with your user name and password
    instead."; with a password: "The server no longer accepts signing in with
    a password. Create an API key … and sign in with "Enter API Key".";
  * **43**: "The server received two kinds of sign-in at once and refused
    both. Jellyfesh sends only one, so a proxy between Jellyfesh and the
    server may be adding the other." (also after signing in, where it was an
    internal error);
  * **44**: "The server did not accept this API key. Check that you copied
    all of it and that it was not revoked; you can make a new one in the
    server's settings."
* On Navidrome the API Key field says where keys are made: "In Navidrome,
  open Players & API keys, choose or create a player and generate an API key
  for it." (Navidrome's own words for the page and button, read in its
  sources of 2026-11-29, the day of the 0.65.0 release.)
* **Password sign-in is kept**, as ADR-0015 decided. *Amended for v0.1.0 by
  the owner's answer below:* a server that lists API keys is offered the
  password beside the key, not refused it. The key stays first, and the
  password form says the key is the recommended way ("{server} supports API
  keys, which are safer than signing in with your password, so “Enter API
  Key” is the recommended way."), since the extension recommends that
  servers drop token sign-in and a token is password-equivalent. A server
  that no longer takes tokens says so in words (41, 42).

### 5. Where no QR code is possible, nothing suggests one

* **QQ Music (official)**: Enter API Key only, as before. Its manifest has
  no `qr` kind, so no app shows Sign In with QR Code for it.
* **Spotify**: Sign In in Browser with the loopback redirect, as ADR-0011
  decided. No QR code, no bridge page.
* **NetEase Cloud Music (official)**: the QR code stays. When NetEase gives
  no code, the message says so with NetEase's words and adds: "Other
  developers report that NetEase's open platform may answer only NetEase's
  own command-line client. Jellyfesh signs in as itself and does not pretend
  to be that client, so signing in may not work until NetEase allows other
  apps." The README says the same. Jellyfesh never sends `ncmcli`'s identity.
* **The unofficial NetEase and QQ Music plugins**: unchanged.
* `docs/sources-report.md` records these findings.

## Alternatives not taken

* **A QR code of Spotify's authorisation URL** through a hosted bridge:
  needs hosting, each person's own redirect URI, the phone on the desktop's
  network, and local-network access rules nobody has verified.
* **A new field in `code-display`, or a new `step` case**: breaks every 1.0–1.4
  plugin, since WIT types cannot grow.
* **A link template in the manifest** (`${settings.server_url}/web/…`): puts
  the service's addresses in the host, and the plugin knows its server.
* **The code in the QR code's sentence** (`show-qr` alone): loses the large,
  selectable code that TVs and other apps need.
* **A Quick Connect QR code for any address**: a phone cannot follow
  `localhost`; showing it there would only fail.

## Consequences

* Jellyfin sign-in from a phone is a scan and a tap, where the phone reaches
  the server. The code still works everywhere, including Jellyfesh Web.
* Plugin authors get a declared, checked way to put a QR code beside a code
  (a device flow's `verification_uri_complete` fits it too).
* The Subsonic plugin explains every refusal of a key; the person sees the
  server's own help page when it names one.
* Tests: the machine's rules (`jf-plugin-model`), the host with a test plugin
  that answers well, badly, slowly, endlessly or not at all
  (`core/jf-plugin-host/tests/api_1_5_code_link.rs`), the manifest rules, the
  FFI contract, Jellyfin's page from addresses with a base path and IPv6 and
  against its mock server, Subsonic's errors 42, 43 and 44 against a small
  server, the web's flow and sheet (unit and Playwright), and each app's
  logic.

## The owner's answer

* Asked whether the Subsonic plugin should also offer the password sign-in
  on servers that list API keys (Navidrome 0.65 and later still accept
  tokens): yes, for v0.1.0, beside the API key, with the key first and
  recommended (§4; Subsonic plugin 0.0.9).
