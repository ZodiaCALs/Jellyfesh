# The Jellyfesh Pro server

One server with two homes: a Cloudflare Worker with a D1 database on the owner's own Cloudflare
account (ADR-0043, ADR-0054), or the same code in a container on the owner's NAS (ADR-0058). It signs
devices in with a Pro code or an account (ADR-0057) within its device limit, refuses expired and
removed codes, and gives the owner's control panel (`website/admin/`) the sessions, the history, the
daily counts and the accounts. The owner's guide to both is `docs/pro-server.md`;
`.github/workflows/pro-server.yml` tests, deploys and publishes it.

| File | What |
| --- | --- |
| `src/index.ts` | the endpoints: `POST /v1/activate`, `/v1/check`, `/v1/leave` and `/v1/account/…` (apps), `POST /v1/admin` (the panel), `GET /v1/status` |
| `src/requests.ts` | what the apps send, checked field by field |
| `src/accounts.ts` | accounts: making one, signing in, its devices, its password, codes joined to it, and the limits against guessing and filling |
| `src/admin.ts` | what the panel asks: `overview`, `summary`, `sessions`, `devices`, `history`, `activity`, `sign_out`, `log`, `forget`, `accounts`, `account_add`, `account_set`, `account_password`, `account_forget`, `sign_up` |
| `src/records.ts` | what is written about a device, the history and the daily counts; the device limit, in one statement |
| `src/protocol.ts` | the list (formats 1 and 2), locks, names, verifiers, signed answers and admin requests, as `core/jf-licence` |
| `src/retention.ts` | how long records are kept; run once a day |
| `src/nas/` | what Cloudflare gives a Worker, for a NAS: the http server, D1's interface over one SQLite file, the limits, the key's file, the daily clean-up |
| `migrations/` | the database's tables: applied by the workflow before each deploy, and by the NAS version when it starts |
| `nas/` | `build.mjs`, which makes `dist/jellyfesh-pro-server.mjs`, and a compose file for each way in |
| `Dockerfile` | the image: Node's small one and that file |
| `deploy/account.mjs` | the workflow's first step on Cloudflare: whether it accepts the two secrets, in words the panel shows, and a workers.dev name for an account that has none |
| `wrangler.jsonc` | the Worker's settings (no secrets: the workflow adds the database id, `--var`s and the key) |

The tests need no account and no network, and run against both homes: in workerd, the runtime
Cloudflare uses, with a local D1 database, and in Node over http against the NAS version, so that
what one answers the other does too. `test/nas/` has what only the NAS version does, the built file
among it.

```bash
npm ci
npm test              # workerd: vitest with @cloudflare/vitest-plugin
npm run test:nas      # Node: builds the NAS version, then the same tests and its own
npm run test:deploy   # the deploy's own script, in Node
npm run check         # TypeScript, and whether the golden vectors of accounts are up to date
npm run build:nas     # dist/jellyfesh-pro-server.mjs
```

The tests use the golden vectors in `tests/contract/pro-server.json` and `pro-accounts.json` (TEST
keys, never release keys), the same ones the Rust side and the panel check. The second file is
written by `node test/golden-accounts.mjs`; its `rules` and `results` say what ADR-0057 leaves open:
which characters a name has, when an answer holds an account or a list, and which results each path
can have.

`GET /v1/status` says `api`: a number the panel compares with what it needs. Count it up in
`src/index.ts` when the panel starts to use something an older server lacks; the panel then asks
the owner to update the server.

A new table or column is a new file in `migrations/`, never a change to one that is there. The NAS
version notes what it applied where D1 does, and doesn't start with a database that a newer version
made.

Cloudflare's free plan is enough: a check reads and writes a handful of rows (the plan allows
100,000 requests, 5 million rows read and 100,000 written a day), and each of the panel's pages is
one request.
