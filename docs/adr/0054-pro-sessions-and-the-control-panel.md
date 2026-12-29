# ADR-0054: Sessions of every Pro code, a server the list names, and the control panel as an app

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Amends: ADR-0043 §2 (daily counts, codes without a lock), §3 (who signs in
  and when), §7 (the panel's operations), §8 (how apps learn the server);
  ADR-0032 §4 (the panel's look and its Content-Security-Policy)
* Extends: ADR-0013 (the panel wears the apps' look)

## Context

For v0.1.2 the owner asked: "for the pro code control, i want to know the
loggin session of each code (system, location, last usage, etc), make the
control panel more beautiful".

What was there: the Pro server of ADR-0043 records exactly this for every
device, and the controller could show it. But the server was never deployed
(its workflow passed its tests and skipped the deploy: the two Cloudflare
secrets were never set), so no session exists anywhere. And the apps learn the
server's address only when they are built, so even after a deploy no
installed app would have used it.

Asked how to go on, the owner chose: **yes, on Cloudflare**, on their own
free account, with the new panel guiding them through it.

### Facts checked on 2026-12-28

Cloudflare's and GitHub's documentation were read from their public sources
(`cloudflare/cloudflare-docs`, `github/docs` and its OpenAPI data): their
documentation sites were not reachable from this session.

* **v0.1.1 reads a list that names a server.** The `jf-licence` of the tag
  v0.1.1 was run on a new list: it verifies the signature over the whole
  payload, reads the same codes, and leaves the field it doesn't know alone;
  a changed address breaks the signature. So one list serves every version.
* **Cloudflare's token form** can be opened with the permissions and the name
  filled in (`dash.cloudflare.com/?to=/:account/api-tokens&permissionGroupKeys=…`).
  A token of the account (`cfat_…`) can deploy Workers and make D1 databases.
* **GitHub's form for a fine-grained token** can be opened filled in too
  (`github.com/settings/personal-access-tokens/new?contents=write&…`).
* **What a fine-grained token needs**: Secrets: Read-only to list the names of
  the Actions secrets (their values are never readable); Actions: Read and
  write to start a workflow. Runs and jobs of a public repository can be read
  without either. The notices a run leaves (check run annotations) are given to
  no fine-grained token, but to anyone who asks without one (60 requests an
  hour per address).

## Decision

### 1. The signed list names the server

A format 2 payload may hold `"server": {"url": "https://…", "keys": "1:…"}`,
between the switch and the codes. The list's signature covers it, so nobody but
the owner can send a device's details elsewhere.

* Only `https`, only a host (and a port), at least one public key. A server
  that is not that counts as none; the rest of the list holds.
* The newest list's server wins over the one built into the app
  (`JF_PRO_SERVER_URL`, `JF_PRO_SERVER_KEYS`), which stays as the fallback
  while no list names one. Nobody has to build or update an app after the
  server is deployed or moves.
* v0.1.1 and v0.1.0 don't look at the field and go on as they were.

### 2. Who signs in, and when

Until now the apps said that checking a code sends nothing about the person. So
a device that has its code already is **never signed in silently**.

* **A code entered from now on** signs its device in at Enter Code when a
  server is known, as ADR-0043 has it; the app says beforehand what that keeps.
  When only the list that Enter Code reads names the server, the code is kept
  with Pro off, and the offer below comes at once.
* **A code entered before** works on. The app offers **Sign In This Device**
  once, says what is kept and why, and sends nothing until the person chooses
  it. They have 14 days from the day this device first read a list that names a
  server (with the switch on); then Pro pauses until they do. Not Now puts the
  offer away; it stays in Settings. Music is never affected.
* **Only a signed-in device asks the server.** Every other one goes on asking
  the list, as in v0.1.0.
* **A server that doesn't answer may have moved**, so the app reads the list
  before it calls the check failed: another address with the same key is asked
  at once; a server with other keys doesn't know the device, which is offered
  the sign-in again, with its 14 days. The grace of ADR-0032 (14 days from the last
  successful check) runs on meanwhile; reading the list doesn't stretch it.
* **When the list stops naming a server**, devices signed in with it go on
  asking it while it answers. Once it doesn't, the list alone decides.
* A device the owner signed out is not offered anything: it enters the code
  again, as before.

The rules are in `jf_licence::check`, run by the core and by Jellyfesh Web step by
step alike (`cargo test -p jf-web --test pro`). Apps get them as
`ProSnapshot::sign_in` and two commands, `SignInDevice` and `PutOffSignIn`.

### 3. Codes without a lock

Codes made before v0.1.1 have no lock (ADR-0043 §3), so the server cannot
tell their holder from someone who only read the public list. The owner should
not have to send them new codes:

* They sign in all the same, without a limit but at most 500 devices, so that
  a stranger can't fill the database.
* The server keeps, for such a code only, the lock of what each device showed.
* The panel offers three ways to a lock: **paste the code** once (certain, and
  it keeps a sealed copy too); **lock it to the devices** that showed the same
  code, when the owner knows they are the holder's; or **make a replacement**
  with the same note and expiry. Devices that showed something else are signed
  out and can't check any more.

### 4. What the server keeps besides, and what it answers

* `daily`: how often each code was used on each day, by system: a count of
  sign-ins and checks, and of the devices they came from. No device, no
  address. Kept 90 days, so the panel can draw activity.
* The panel's operations (`POST /v1/admin`, signed as before):

  | `op` | Answers |
  | --- | --- |
  | `overview` | everything the first page shows, in one request: devices per code, system, version and place, uses per day for 30 days, the newest events |
  | `sessions` | every device of every code, 500 at a time, and the devices a limit kept out in the last 30 days |
  | `devices`, `history` | of one code, as before; `history` of all codes, and further back |
  | `activity` | uses per day, of one code or all, up to 90 days |
  | `sign_out` | one device, all of a code's, or those that showed another code than its lock |
  | `log` | the owner's changes, now also `locked` |

* `GET /v1/status` says a number (`api`), so the panel can ask for a new deploy
  when it needs one, and whether it takes requests from the page that asks.
* It stays within the free plan: a check reads and writes a handful of rows,
  and each page of the panel is one request.

### 5. The control panel

`website/admin/` becomes a small app: a sidebar (a bar at the bottom of a
phone) with **Overview, Codes, Sessions, Activity, Server and Settings**, in the
website's colours and the apps' glass and capsules, light and dark, from 390 px
up. Plain modules, no framework, no script, font or picture from elsewhere.

* **Sessions**: for each device its model, system, Jellyfesh version, place,
  address, first sign-in, last use ("3 minutes ago", the exact time on hover) and
  its state: Signed In, Over the Limit (the limit was lowered; these signed in
  last), Locked Out, Refused, Signed Out. A search and filters by code, system,
  place, state and last use; Sign Out for one, and for all of a code.
* **Real numbers only.** Without a server the pages show what the list knows and
  say what the server would add; a server that doesn't answer is said, over what
  it answered last.
* **Charts** have one hue, checked for contrast on both surfaces, values on
  hover, with the arrow keys and as a table.
* **What the page may reach**: `connect-src 'self' https://api.github.com
  https://*.workers.dev`. The deploy puts the server at a workers.dev address nobody
  knows when the site is built, and a policy can't be widened later by the
  page. What it sends there is a signed request that holds no secret and is good
  once. A server at another address needs `JF_PRO_SERVER_URL` at the site's build,
  as before.
* The signing key stays in the tab's memory, and the GitHub token there or
  sealed (ADR-0032 §4), as before. Everything a device says about itself is shown
  as text.

### 6. Setting the server up

The Server page leads through five steps and shows where each stands, from what
GitHub and the server say, not from what was clicked:

1. **Make a Cloudflare token** (a link that fills Cloudflare's form in) and copy
   the account ID.
2. **Add two secrets on GitHub**, `CLOUDFLARE_API_TOKEN` and
   `CLOUDFLARE_ACCOUNT_ID`. The page never takes the Cloudflare token: it goes from
   Cloudflare to GitHub by the owner's hand, and only the workflow can read it.
3. **Deploy the server**: started and followed from the page, or on GitHub.
4. **Use this server**: the deploy's notice says the address and the public key;
   the page asks the server for its key, and only if both agree publishes them in
   the signed list.
5. **Test the connection**: it answers, has the key the list says, takes this
   page's requests and this signing key, and reads the newest list.

The workflow checks the two secrets with Cloudflare first and says in plain
words what is wrong with them, and gives an account without a workers.dev name
one. The server makes its own signing key at its first deploy, which stays with
it; there is no password: the owner's signing key signs every request.

Only Contents: Read and write is needed on the GitHub token, for the codes and
step 4. With Secrets: Read-only the page sees whether the secrets are there; with
Actions: Read and write it starts the deploy. Without them it links to the place
on GitHub, and the address and key can be entered by hand.

## Consequences

* The owner sets the server up once; installed apps of v0.1.2 and later learn it at
  their next launch. Older apps go on without it and don't show in Sessions.
* People with a code are asked once whether this device may be signed in. Who
  doesn't want to can remove the code; music goes on either way.
* The privacy policy says what a sign-in keeps, the daily counts, and that
  Jellyfesh asks first.
* A wrong lock (ways two of §3) shuts the holder out until the owner pastes the
  code; the panel says so before.
* The panel may send its signed requests to any workers.dev address. An address
  gets into the list only by the owner's hand, and only when that server has the
  key it should have.

## Alternatives considered

* **The server's address only in the build**, as in ADR-0043: every owner's step
  would need a release and an update by every user before one session showed.
* **Sign devices in at their next check**: simplest, and the panel would fill by
  itself. But people entered their code when the app said it sends nothing about
  them.
* **The panel asks for the Cloudflare token** and deploys by itself: fewer steps, but
  a page would hold a key to the owner's Cloudflare account.
* **Send every holder of an old code a new one**: the panel can do that, but it is
  the last of the three ways, not the first.
* **A chart library or a framework** for the panel: it would weigh more than the
  whole page and need a looser policy.
