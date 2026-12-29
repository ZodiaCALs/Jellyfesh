# The Jellyfesh Pro server

A Cloudflare Worker with a D1 database, on the owner's own Cloudflare account (ADR-0043, ADR-0054).
It signs devices in with a Pro code within the code's device limit, refuses expired and removed
codes, and gives the owner's control panel (`website/admin/`) the sessions, the history and the
daily counts, and signs devices out for it. The owner's steps to set it up are in `docs/github.md`
("The Pro server on Cloudflare"), and the panel's Server page leads through them;
`.github/workflows/pro-server.yml` deploys it.

| File | What |
| --- | --- |
| `src/index.ts` | the endpoints: `POST /v1/activate`, `/v1/check`, `/v1/leave` (apps), `POST /v1/admin` (the panel), `GET /v1/status` |
| `src/admin.ts` | what the panel asks: `overview`, `summary`, `sessions`, `devices`, `history`, `activity`, `sign_out`, `log`, `forget` |
| `src/records.ts` | what is written about a device, the history and the daily counts |
| `src/protocol.ts` | the list (formats 1 and 2), locks, signed answers and admin requests, as `core/jf-licence` |
| `src/retention.ts` | how long records are kept; run daily by the cron trigger |
| `migrations/` | the database's tables, applied by the workflow before each deploy |
| `deploy/account.mjs` | the workflow's first step: whether Cloudflare accepts the two secrets, in words the panel shows, and a workers.dev name for an account that has none |
| `wrangler.jsonc` | the Worker's settings (no secrets: the workflow adds the database id, `--var`s and the key) |

Tests run in workerd, the runtime Cloudflare uses, with a local database and no account or network:

```bash
npm ci
npm test              # vitest with @cloudflare/vitest-plugin
npm run test:deploy   # the deploy's own script, in Node
npm run check         # TypeScript
```

The tests use the golden vectors in `tests/contract/pro-server.json` (TEST keys, never release
keys), the same ones the Rust side and the panel check.

`GET /v1/status` says `api`: a number the panel compares with what it needs. Count it up in
`src/index.ts` when the panel starts to use something an older server lacks; the panel then asks
the owner to deploy the server again.

Cloudflare's free plan is enough: a check reads and writes a handful of rows (the plan allows
100,000 requests, 5 million rows read and 100,000 written a day), and each of the panel's pages is
one request.
