// The Jellyfesh Pro server (ADR-0043): a Cloudflare Worker with a D1 database, deployed to the
// owner's own Cloudflare account by .github/workflows/pro-server.yml, or the same code on a machine
// of the owner's (src/nas, ADR-0058).
//
// * Apps: POST /v1/activate (Enter Code), /v1/check (the launch check) and /v1/leave (Remove
//   Code), each with the code's hash and proof (never the code), the install's random id, a nonce
//   and the device (platform, system, model, Jellyfesh version). The server checks the code against
//   the owner's signed list (read from GitHub, verified with the owner's public keys, cached for a
//   minute and kept in the database), enforces the code's expiry and device limit, records the
//   device with the IP address it came from and Cloudflare's guess of its country and city, and
//   answers with a signed answer that repeats the nonce, hash and id.
// * Apps with an account (src/accounts.ts, ADR-0057): POST /v1/account/… makes one, signs this device
//   in with its name and password, and lets it manage the account; /v1/check and /v1/leave take the
//   account's id where a code's hash stands.
// * The owner's control panel: POST /v1/admin, a request signed with the owner's list key, with its
//   time and a nonce (src/admin.ts: sessions, history, activity, signing devices out, …).
// * GET /v1/status: the server's public key and the list it reads, for the owner, the panel and the
//   workflow.
//
// Nothing is logged about requests: no addresses, no bodies. What is kept (src/records.ts), and
// for how long: src/retention.ts.

import { account, checkAccount, signUp } from './accounts';
import { operate } from './admin';
import {
  ADMIN_SKEW_MS,
  isHex,
  type List,
  lockOf,
  parsePublicKeys,
  type SigningKey,
  signAccountAnswer,
  signAnswer,
  signingKey,
  type Verdict,
  verifyAdmin,
  verifyList,
} from './protocol';
import { activeCount, eventStatement, network, type Origin, type Places, record, signInStatement, touch, useStatement } from './records';
import { type AccountPath, accountRequest, codeRequest } from './requests';
import { utcDay } from './days';
import { sweep } from './retention';

export interface Env {
  DB: D1Database;
  /** Requests per address and minute from the apps (each Cloudflare location counts apart). */
  APP_LIMIT?: RateLimit;
  /** Requests per address and minute to the admin endpoint. */
  ADMIN_LIMIT?: RateLimit;
  /** Where the owner's signed list is (JF_PRO_CODES_URL, or the repository's pro-codes branch). */
  LIST_URL: string;
  /** The owner's public keys (JF_LICENCE_PUBLIC_KEYS): they sign the list and admin requests. */
  LIST_KEYS: string;
  /** The controller's origins, comma-separated (https://OWNER.github.io): the only pages whose
   * scripts may read admin answers. */
  ADMIN_ORIGINS?: string;
  /** The server's signing key, `id:64 hex digits` (a secret the workflow sets). */
  SERVER_KEY?: string;
}

/** What this server can do, for the panel, which may be newer or older: 2 has the sessions
 * (ADR-0054), 3 accounts (ADR-0057). Count it up when the panel needs something an older server
 * lacks. */
const API = 3;
/** The app endpoints, by path. */
const APP_PATHS: Record<string, 'activate' | 'check' | 'leave'> = {
  '/v1/activate': 'activate',
  '/v1/check': 'check',
  '/v1/leave': 'leave',
};
const ACCOUNT_PATHS: Record<string, AccountPath> = {
  '/v1/account/make': 'make',
  '/v1/account/sign-in': 'sign-in',
  '/v1/account/code': 'code',
  '/v1/account/devices': 'devices',
  '/v1/account/sign-out': 'sign-out',
  '/v1/account/password': 'password',
  '/v1/account/delete': 'delete',
};
/** The most an app request may carry, and an admin request. */
const MAX_APP_BODY = 4096;
const MAX_ADMIN_BODY = 16384;
/** How long a verified list is used before it is read again, and how long reading it may take. */
const LIST_TTL_MS = 60_000;
const LIST_WAIT_MS = 10_000;
/** The same event of one device (a refusal, Enter Code once more) is recorded at most once an hour. */
const SAME_EVENT_MS = 60 * 60 * 1000;
/** The most devices signed in with a code the list has no lock for: anyone who reads the public
 * list can show such a code's hash, so without this one person could fill the database. */
const MAX_UNPROVEN = 500;

// Per isolate: the list read last and the signing key.
let listCache: { list: List; at: number; url: string } | null = null;
let keyCache: { secret: string; key: SigningKey } | null = null;

/** Forgets what this isolate cached (the tests' fresh start). */
export function forgetCaches(): void {
  listCache = null;
  keyCache = null;
}

const SECURITY_HEADERS = {
  'cache-control': 'no-store',
  'x-content-type-options': 'nosniff',
  'referrer-policy': 'no-referrer',
};
const APP_CORS = { 'access-control-allow-origin': '*' };

function json(value: unknown, status: number, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(value), {
    status,
    headers: { 'content-type': 'application/json; charset=utf-8', ...SECURITY_HEADERS, ...headers },
  });
}

/** The address the request came from, as Cloudflare saw it. */
function clientIp(request: Request): string {
  return request.headers.get('cf-connecting-ip') ?? '';
}

/** The address, and Cloudflare's guess of where it is: a country code and a city, when it has them. */
function origin(request: Request): Origin {
  const cf = (request as Request & { cf?: IncomingRequestCfProperties }).cf;
  const tidy = (value: unknown, max: number) => (typeof value === 'string' && value ? value.slice(0, max) : null);
  return { ip: clientIp(request), country: tidy(cf?.country, 2), city: tidy(cf?.city, 64) };
}

/** Whether the rate limit lets this request through (always, without the binding). */
async function allowed(limit: RateLimit | undefined, key: string): Promise<boolean> {
  if (!limit) return true;
  try {
    return (await limit.limit({ key })).success;
  } catch {
    return true;
  }
}

/** The body as text, or null when it is larger than `max` bytes. */
async function body(request: Request, max: number): Promise<string | null> {
  const declared = Number(request.headers.get('content-length') ?? '0');
  if (declared > max) return null;
  const bytes = new Uint8Array(await request.arrayBuffer());
  if (bytes.length > max) return null;
  try {
    return new TextDecoder('utf-8', { fatal: true, ignoreBOM: false }).decode(bytes);
  } catch {
    return null;
  }
}

/** The server's signing key, from its secret. */
async function serverKey(env: Env): Promise<SigningKey | null> {
  const secret = env.SERVER_KEY ?? '';
  if (keyCache?.secret === secret) return keyCache.key;
  const key = await signingKey(secret).catch(() => null);
  keyCache = key ? { secret, key } : null;
  return key;
}

/** The list stored in the database (the newest one verified), checked again. */
async function storedList(env: Env, keys: ReturnType<typeof parsePublicKeys>): Promise<List | null> {
  const row = await env.DB.prepare("SELECT value FROM meta WHERE key = 'list'").first<{ value: string }>();
  if (!row) return null;
  const checked = await verifyList(row.value, keys ?? []);
  return 'list' in checked ? checked.list : null;
}

/** The list to answer with: read from GitHub at most once a minute, verified, never older than the
 * newest one this server verified (kept in the database, which also answers when GitHub can't). */
async function currentList(env: Env, now: number): Promise<List | null> {
  if (listCache && listCache.url === env.LIST_URL && now - listCache.at < LIST_TTL_MS && now >= listCache.at) {
    return listCache.list;
  }
  const keys = parsePublicKeys(env.LIST_KEYS ?? '') ?? [];
  let fetched: { list: List; text: string } | null = null;
  if (env.LIST_URL) {
    try {
      const response = await fetch(env.LIST_URL, { headers: { 'user-agent': 'jellyfesh-pro-server' }, signal: AbortSignal.timeout(LIST_WAIT_MS) });
      if (response.ok) {
        const text = await response.text();
        const checked = await verifyList(text, keys);
        if ('list' in checked) fetched = { list: checked.list, text };
        else console.warn(`the code list was not accepted: ${checked.error}`);
      } else {
        console.warn(`the code list answered ${response.status}`);
      }
    } catch {
      console.warn('the code list could not be reached');
    }
  }
  const stored = await storedList(env, keys);
  let list = fetched?.list ?? stored;
  if (fetched && stored && stored.updated_ms > fetched.list.updated_ms) {
    // A cached older copy: the newer one stands.
    list = stored;
  } else if (fetched && (!stored || fetched.list.updated_ms > stored.updated_ms) && fetched.text.length < 1_900_000) {
    await env.DB.prepare("INSERT INTO meta (key, value) VALUES ('list', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
      .bind(fetched.text)
      .run();
  }
  if (!list) return null;
  // Since when the switch is on, for the retention of devices that stopped checking.
  if (list.check_at_launch) {
    await env.DB.prepare("INSERT OR IGNORE INTO meta (key, value) VALUES ('switch_on_since_ms', ?1)").bind(String(now)).run();
  } else {
    await env.DB.prepare("DELETE FROM meta WHERE key = 'switch_on_since_ms'").run();
  }
  listCache = { list, at: now, url: env.LIST_URL };
  return list;
}

/** A request of an app that got as far as being answered: what it asks, where it came from, and what
 * an answer takes. Otherwise why not. */
async function asked<T>(read: (text: string) => T | null, request: Request, env: Env, now: number): Promise<{ input: T; from: Origin; key: SigningKey; list: List } | Response> {
  const from = origin(request);
  if (!(await allowed(env.APP_LIMIT, `app:${network(from.ip)}`))) return json({ error: 'rate-limited' }, 429, { ...APP_CORS, 'retry-after': '60' });
  const text = await body(request, MAX_APP_BODY);
  if (text === null) return json({ error: 'too-large' }, 413, APP_CORS);
  const input = read(text);
  if (!input) return json({ error: 'bad-request' }, 400, APP_CORS);
  const key = await serverKey(env);
  if (!key) return json({ error: 'no-signing-key' }, 503, APP_CORS);
  const list = await currentList(env, now);
  if (!list) return json({ error: 'no-list' }, 503, APP_CORS);
  return { input, from, key, list };
}

/** A signed answer, as the apps get it. */
function signedAnswer(text: string): Response {
  return new Response(text, { status: 200, headers: { 'content-type': 'application/json; charset=utf-8', ...SECURITY_HEADERS, ...APP_CORS } });
}

async function app(kind: 'activate' | 'check' | 'leave', request: Request, env: Env, now: number): Promise<Response> {
  const good = await asked(codeRequest, request, env, now);
  if (good instanceof Response) return good;
  const { input, from, key, list } = good;
  const { nonce, hash, device } = input;
  const read = { check_at_launch: list.check_at_launch, list_ms: list.updated_ms };
  const entry = list.entries.get(input.hash);
  // What the list doesn't have may be an account's id.
  const checked = entry || kind === 'activate' ? null : await checkAccount(env.DB, list, kind, input, from, now);
  if (checked) return signedAnswer(await signAnswer({ nonce, hash, device, at_ms: now, ...checked, ...read }, key));

  const lock = entry?.lock ?? null;
  const shown = await lockOf(input.proof);
  const proven = !!entry && (lock === null || shown === lock);
  // A code without a lock can't tell its holder from someone who read the list: what the device
  // showed is kept, so the owner can give the code its lock later.
  const shownLock = lock === null ? shown : null;
  const listed = proven && !entry!.removed;
  const expired = listed && entry!.expires_ms !== null && now >= entry!.expires_ms;
  const detail = { platform: input.platform, os: input.os, model: input.model, app: input.app };
  const event = (kind: string) => ({ hash: input.hash, at: now, kind, device: input.device, detail, ...from });
  const refusal = (kind: string) => record(env.DB, event(kind), SAME_EVENT_MS, lock === null);
  // The devices of the account the code is joined to count within its limit too (ADR-0057 §3).
  const joined = proven && lock !== null ? await env.DB.prepare('SELECT id FROM accounts WHERE code = ?1').bind(input.hash).first<{ id: string }>() : null;
  const places: Places = { account: joined?.id ?? null, code: input.hash, lock };
  let verdict: Verdict;
  if (kind === 'leave') {
    // A code whose lock the proof doesn't open is not this device's to leave.
    if (entry && !proven) {
      verdict = 'not_listed';
    } else {
      const left = await env.DB.prepare(
        "UPDATE devices SET state = 'signed_out', signed_out_ms = ?3 WHERE hash = ?1 AND device = ?2 AND state = 'active'",
      )
        .bind(input.hash, input.device, now)
        .run();
      if ((left.meta.changes ?? 0) > 0) await eventStatement(env.DB, event('left')).run();
      verdict = 'left';
    }
  } else if (!listed) {
    verdict = 'not_listed';
  } else if (expired) {
    verdict = 'expired';
    if (kind === 'activate') await refusal('expired');
  } else {
    const known = await env.DB.prepare('SELECT state, last_ms FROM devices WHERE hash = ?1 AND device = ?2')
      .bind(input.hash, input.device)
      .first<{ state: string; last_ms: number }>();
    const first = !known || utcDay(known.last_ms) !== utcDay(now);
    const limit = lock === null ? Math.min(entry!.devices ?? MAX_UNPROVEN, MAX_UNPROVEN) : entry!.devices;
    if (known?.state === 'active') {
      // Signed in already: Enter Code again changes nothing but what it says about itself.
      await env.DB.batch(touch(env.DB, input, shownLock, from, now, first));
      if (kind === 'activate') await record(env.DB, event('sign_in'), SAME_EVENT_MS);
      verdict = 'active';
    } else if (kind === 'check') {
      verdict = known ? 'signed_out' : 'unknown';
    } else if (((await signInStatement(env.DB, input, places, limit, shownLock, from, now).run()).meta.changes ?? 0) > 0) {
      await env.DB.batch([useStatement(env.DB, input, now, first), eventStatement(env.DB, event('sign_in'))]);
      verdict = 'active';
    } else {
      await refusal('limit');
      verdict = 'limit';
    }
  }
  // Someone without the code learns nothing about it.
  const about = proven ? entry! : null;
  const devices = about ? await activeCount(env.DB, places) : 0;
  return signedAnswer(
    await signAnswer({ nonce, hash, device, at_ms: now, verdict, devices, limit: about?.devices ?? null, expires_ms: about?.expires_ms ?? null, ...read }, key),
  );
}

/** What an app asks about an account (ADR-0057 §4). */
async function aboutAccount(path: AccountPath, request: Request, env: Env, now: number): Promise<Response> {
  const good = await asked((text) => accountRequest(path, text), request, env, now);
  if (good instanceof Response) return good;
  const { input, from, key, list } = good;
  const outcome = await account(env.DB, list, input, from, now);
  return signedAnswer(
    await signAccountAnswer(
      {
        nonce: input.nonce,
        device: input.device,
        at_ms: now,
        result: outcome.result,
        account: outcome.account ?? null,
        list: outcome.list ?? null,
        wait_ms: outcome.wait_ms ?? null,
        check_at_launch: list.check_at_launch,
        list_ms: list.updated_ms,
      },
      key,
    ),
  );
}

// ---- the owner's control panel ------------------------------------------------------------------

/** Whether the panel's requests may come from the page at `page` (an Origin header). */
function isPanel(env: Env, page: string): boolean {
  return (env.ADMIN_ORIGINS ?? '')
    .split(',')
    .map((o) => o.trim().toLowerCase().replace(/\/+$/, ''))
    .filter(Boolean)
    .includes(page.toLowerCase());
}

function adminCors(origin: string | null): Record<string, string> {
  return origin ? { 'access-control-allow-origin': origin, vary: 'Origin' } : {};
}

async function admin(request: Request, env: Env, now: number): Promise<Response> {
  const page = request.headers.get('origin');
  if (page && !isPanel(env, page)) return json({ error: 'origin' }, 403);
  const cors = adminCors(page);
  if (!(await allowed(env.ADMIN_LIMIT, `admin:${network(clientIp(request))}`))) return json({ error: 'rate-limited' }, 429, { ...cors, 'retry-after': '60' });
  const text = await body(request, MAX_ADMIN_BODY);
  if (text === null) return json({ error: 'too-large' }, 413, cors);
  const keys = parsePublicKeys(env.LIST_KEYS ?? '') ?? [];
  if (keys.length === 0) return json({ error: 'no-keys' }, 503, cors);
  const checked = await verifyAdmin(text, keys);
  if ('error' in checked) return json({ error: checked.error }, 401, cors);
  const payload = checked.payload;
  if (!Number.isSafeInteger(payload.at_ms) || Math.abs(now - payload.at_ms) > ADMIN_SKEW_MS) return json({ error: 'clock' }, 401, cors);
  if (!isHex(payload.nonce, 16)) return json({ error: 'bad-request' }, 400, cors);
  try {
    // A nonce is good once: the key is the nonce, so a second use fails.
    await env.DB.prepare('INSERT INTO nonces (nonce, at_ms) VALUES (?1, ?2)').bind(payload.nonce, now).run();
  } catch {
    return json({ error: 'replayed' }, 401, cors);
  }
  const answer = await operate(env.DB, payload, now, () => currentList(env, now));
  return json(answer.body, answer.status, cors);
}

// ---- the rest -----------------------------------------------------------------------------------

function preflight(request: Request, env: Env, path: string): Response {
  if (path === '/v1/admin') {
    const page = request.headers.get('origin');
    if (!page || !isPanel(env, page)) return new Response(null, { status: 403 });
    return new Response(null, {
      status: 204,
      headers: {
        ...adminCors(page),
        'access-control-allow-methods': 'POST',
        'access-control-allow-headers': 'content-type',
        'access-control-max-age': '86400',
      },
    });
  }
  if (path in APP_PATHS || path in ACCOUNT_PATHS || path === '/v1/status') {
    return new Response(null, {
      status: 204,
      headers: {
        ...APP_CORS,
        'access-control-allow-methods': 'GET, POST',
        'access-control-allow-headers': 'content-type',
        'access-control-max-age': '86400',
      },
    });
  }
  return new Response(null, { status: 404 });
}

async function status(request: Request, env: Env, now: number): Promise<Response> {
  if (!(await allowed(env.APP_LIMIT, `app:${network(clientIp(request))}`))) return json({ error: 'rate-limited' }, 429, APP_CORS);
  const key = await serverKey(env);
  const list = await currentList(env, now);
  const page = request.headers.get('origin');
  return json(
    {
      server: 'jellyfesh-pro',
      api: API,
      keys: key?.publicText ?? null,
      // Whether the page that asks is the owner's panel, which alone may send admin requests.
      ...(page ? { admin: isPanel(env, page) } : {}),
      // Who may make an account: who has a code, anyone, or only the owner.
      accounts: { sign_up: await signUp(env.DB) },
      list: list
        ? {
            format: list.format,
            version: list.version,
            updated_ms: list.updated_ms,
            check_at_launch: list.check_at_launch,
            codes: [...list.entries.values()].filter((e) => !e.removed).length,
          }
        : null,
    },
    200,
    APP_CORS,
  );
}

async function handle(request: Request, env: Env): Promise<Response> {
  const now = Date.now();
  const path = new URL(request.url).pathname;
  if (request.method === 'OPTIONS') return preflight(request, env, path);
  if (request.method === 'GET' && path === '/') {
    return new Response('Jellyfesh Pro server (https://github.com/ZodiaCALs/Jellyfesh, ADR-0043)\n', {
      headers: { 'content-type': 'text/plain; charset=utf-8', ...SECURITY_HEADERS },
    });
  }
  if (request.method === 'GET' && path === '/v1/status') return status(request, env, now);
  if (request.method === 'POST' && path in APP_PATHS) return app(APP_PATHS[path], request, env, now);
  if (request.method === 'POST' && path in ACCOUNT_PATHS) return aboutAccount(ACCOUNT_PATHS[path], request, env, now);
  if (request.method === 'POST' && path === '/v1/admin') return admin(request, env, now);
  return json({ error: 'not-found' }, 404);
}

export default {
  async fetch(request, env): Promise<Response> {
    try {
      return await handle(request, env);
    } catch (error) {
      console.error(`unexpected error: ${error instanceof Error ? error.message : 'unknown'}`);
      return json({ error: 'server-error' }, 500);
    }
  },
  async scheduled(_controller, env, ctx): Promise<void> {
    const now = Date.now();
    ctx.waitUntil(currentList(env, now).then((list) => sweep(env.DB, now, list)));
  },
} satisfies ExportedHandler<Env>;
