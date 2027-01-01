# ADR-0058: The Pro server on a NAS: one server, two homes, and three ways to reach it

* Status: **Accepted** (the owner's v0.2.0 request)
* Date: 2026-12-31
* Extends: ADR-0043 §1, ADR-0054 §6 (the Server page), and its §5 (what the panel's page may reach)

## Context

The owner asked twice whether the Pro server can run on their NAS, and for v0.2.0 to "give both free tunnel
and cloudflare ways". `server/pro` was written for Cloudflare Workers with a D1 database. The apps of people
everywhere must reach it over https, day and night.

### Facts checked on 2026-12-31

* **Node** 26 is the newest long-term line (since 2026-10-28, kept until April 2029). It has SQLite built in
  (`node:sqlite`, "release candidate" in 24 and 26), so a server needs no package beside Node's own.
* **Tailscale Funnel** is on every plan, the free Personal one included ("beta" in its documentation, for
  non-commercial use on that plan). It gives a machine `https://<name>.<tailnet>.ts.net` on the ports 443, 8443 or
  10000, with a certificate, without a port opened on the router; the tailnet needs HTTPS certificates and the
  `funnel` attribute turned on. Its container reads the configuration from `TS_SERVE_CONFIG`, puts the machine's name
  for `${TS_CERT_DOMAIN}`, and passes the visitor's address on in `X-Forwarded-For`
  (tailscale/tailscale at b3c6c81, `cmd/containerboot`, `ipn/ipnlocal/serve.go`).
* **Cloudflare Tunnel** publishes a service of a private network under a name of a domain that is on
  Cloudflare (their free plan does): a tunnel is made under Networking › Tunnels, its token starts `cloudflared`, and
  "Published application" maps the name to `http://…`. Requests come with `CF-Connecting-IP` and `CF-IPCountry`; the
  city needs the managed transform "Add visitor location headers" (cloudflare/cloudflare-docs at 4e015b4).
* **Quick tunnels** (`trycloudflare.com`) need no account, but the name changes at every start and Cloudflare
  says they are for testing only.
* **GitHub's container registry** is free for public images. A package made by this repository's workflow is linked
  to it; whether it starts public is not clear from the documentation, so the guide says where to look.

## Decision

### 1. One server, two homes

The same code (`server/pro/src/index.ts` and what it uses) runs on both. For the NAS a second entry point,
`server/pro/src/nas/`, gives it what Cloudflare gives a Worker:

* an http server (`node:http`) that hands each request to the Worker's own `fetch`;
* the database: D1's interface over one SQLite file, `/data/pro.db` (write-ahead log on, foreign keys as D1 has
  them), with `migrations/` applied at the start;
* the rate limits, in memory, with the same numbers;
* the daily clean-up, at 03:23 UTC;
* the signing key: made at the first start, kept in `/data/server-key` (readable by the server only), never
  printed. Its public half is in `/v1/status`, as on Cloudflare;
* where a visitor comes from, by the way in (`JF_PRO_BEHIND`): `tailscale` (the last address of
  `X-Forwarded-For`), `cloudflare` (`CF-Connecting-IP`, `CF-IPCountry`, `CF-IPCity`), `proxy` (the last address of
  `X-Forwarded-For`), or nothing (the connection's own). A header of a way in that isn't named is not believed.

It is one file of JavaScript, made by the build, with nothing installed beside it. The tests that run in
Cloudflare's runtime run against it as well: what one home answers, the other does.

### 2. The container

`ghcr.io/zodiacals/jellyfesh-pro-server`, for x64 and Arm64 (Synology, QNAP, TrueNAS, Unraid, a Raspberry Pi), from
Node's own small image, not as root, with `/data` as its one folder and a health check. The Pro server's workflow
builds and publishes it from `main` and from release tags (`:0.2.0`, `:latest`). The list's address, the owner's
public keys and the panel's address are built in from the repository's variables, so the container needs no
settings; each can be set by hand (`LIST_URL`, `LIST_KEYS`, `ADMIN_ORIGINS`). Nothing in it is secret.

For a NAS without a registry, the same file comes in the release as `Jellyfesh-{version}-Pro-Server.zip`, with the
compose files and the guide; it runs with `node:26-alpine` or Node itself.

### 3. The ways in

`server/pro/nas/` has a compose file for each, complete by itself, so that it can be pasted into a NAS's own
Docker page:

| Way | File | What it costs | What it needs |
| --- | --- | --- | --- |
| **Free tunnel** (Tailscale Funnel) | `tailscale.yaml` | nothing for non-commercial use; who sells codes needs one of Tailscale's paid plans | a Tailscale account; one key |
| **Cloudflare Tunnel** | `cloudflare.yaml` | a domain | a domain on Cloudflare; the tunnel's token |
| Your own https (a reverse proxy, the NAS's own DDNS name) | `plain.yaml` | nothing or a domain | a port reachable from outside |
| No NAS: Cloudflare Workers | the workflow | nothing | the two secrets of ADR-0054 §6 |

The tunnel's program runs beside the server in the same file; the server itself opens no port to the network with
the first two.

### 4. The panel

* The Server page asks first where the server should run: **On Cloudflare** (ADR-0054's five steps) or **On My
  NAS**. The second leads through: choose the way in; copy or download the compose file, made with this
  repository's names; start it; enter the address it got; **Use This Server**, which asks the server for its key and
  publishes both in the signed list, as before.
* `connect-src` of the page becomes `'self' https:`. A NAS's address can be any, and is not known when the site is built.
  This gives an attacker nothing new: `*.workers.dev`, which was allowed, is open to everyone too, and what the page
  sends to the server is a signed request that holds no secret and is good once. Jellyfesh Web's page may reach
  the server the same way.
* Moving from one home to the other: the panel's **Copy the Records** is not made. A new server starts empty; codes
  and the list are not touched; accounts would have to be made again, so the page says to choose first.

### 5. Keeping it

* **Copies**: the folder `data` is everything (`pro.db`, `server-key`). The guide says to add it to the NAS's
  own backup, and that a lost `server-key` means every device signs in again.
* **Updates**: `docker compose pull` and `up -d`, or the NAS's own button. The panel says when the server is older than
  it needs (`api`).
* The server keeps no request log, and says in the container's log only that it started, where the list is and what
  failed, without addresses.

## Consequences

* The owner chooses; both homes have the same pages in the panel.
* A NAS that is off, or a home connection that is down, means no sign-in and no check meanwhile: who is signed in
  keeps Pro for 14 days. Cloudflare Workers has no such worry, and stays what the guide recommends.
* The visitor's city shows only with the transform, the country not at all behind Tailscale.

## Not chosen

* **workerd or wrangler in a container**: the first has no D1 of its own, the second is a developer's tool of hundreds of
  megabytes.
* **A quick tunnel**: every start would need a new list.
