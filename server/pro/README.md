# The Jellyfesh Pro server

A Cloudflare Worker with a D1 database, on the owner's own Cloudflare account (ADR-0043). It signs
devices in with a Pro code within the code's device limit, refuses expired and removed codes, and
lets the owner's controller (`website/admin/`) list a code's devices and history and sign a device
out. The owner's steps to set it up are in `docs/github.md` ("The Pro server on Cloudflare");
`.github/workflows/pro-server.yml` deploys it.

| File | What |
| --- | --- |
| `src/index.ts` | the endpoints: `POST /v1/activate`, `/v1/check`, `/v1/leave` (apps), `POST /v1/admin` (the controller), `GET /v1/status` |
| `src/protocol.ts` | the list (formats 1 and 2), locks, signed answers and admin requests, as `core/jf-licence` |
| `src/retention.ts` | how long records are kept; run daily by the cron trigger |
| `migrations/` | the database's tables, applied by the workflow before each deploy |
| `wrangler.jsonc` | the Worker's settings (no secrets: the workflow adds the database id, `--var`s and the key) |

Tests run in workerd, the runtime Cloudflare uses, with a local database and no account or network:

```bash
npm ci
npm test        # vitest with @cloudflare/vitest-plugin
npm run check   # TypeScript
```

The tests use the golden vectors in `tests/contract/pro-server.json` (TEST keys, never release
keys), the same ones the Rust side and the controller check.
