// The Jellyfesh Pro server (ADR-0043): a Cloudflare Worker with a D1 database, deployed to the
// owner's own Cloudflare account by .github/workflows/pro-server.yml.
//
// * Apps: POST /v1/activate (Enter Code), /v1/check (the launch check) and /v1/leave (Remove
//   Code), each with the code's hash and proof (never the code), the install's random id, a nonce
//   and the device (platform, system, model, Jellyfesh version). The server checks the code against
//   the owner's signed list (read from GitHub, verified with the owner's public keys, cached for a
//   minute and kept in the database), enforces the code's expiry and device limit, records the
//   device with the IP address it came from and Cloudflare's guess of its country and city, and
//   answers with a signed answer that repeats the nonce, hash and id.
// * The owner's control panel: POST /v1/admin, a request signed with the owner's list key, with its
//   time and a nonce (src/admin.ts: sessions, history, activity, signing devices out, …).
// * GET /v1/status: the server's public key and the list it reads, for the owner, the panel and the
//   workflow.
//
// Nothing is logged about requests: no addresses, no bodies. What is kept (src/records.ts), and
// for how long: src/retention.ts.

import { operate } from './admin';
import {
  ADMIN_SKEW_MS,
  isHex,
  type List,
  lockOf,
  parsePublicKeys,
  type SigningKey,
  signAnswer,
  signingKey,
  type Verdict,
  verifyAdmin,
  verifyList,
} from './protocol';
import { activeCount, eventStatement, type Origin, record, signIn, touch, useStatement } from './records';
import { sweep, utcDay } from './retention';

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

/** What this server can do, for the panel, which may be newer or older: 2 is the first one deployed
 * (ADR-0054). Count it up when the panel needs something an older server lacks. */
const API = 2;
/** The platforms apps say they are. */
const PLATFORMS = new Set(['macos', 'windows', 'linux', 'android', 'web']);
/** The app endpoints, by path. */
const APP_PATHS: Record<string, 'activate' | 'check' | 'leave'> = {
  '/v1/activate': 'activate',
  '/v1/check': 'check',
  '/v1/leave': 'leave',
};
/** The most an app request may carry, and an admin request. */
const MAX_APP_BODY = 4096;
const MAX_ADMIN_BODY = 16384;
/** How long a verified list is used before it is read again. */
const LIST_TTL_MS = 60_000;
/** The same event of one device (a refusal, Enter Code once more) is recorded at most once an hour. */
const SAME_EVENT_MS = 60 * 60 * 1000;
/** The most devices signed in with a code the list has no lock for: anyone who reads the public
 * list can show such a code's hash, so without this one person could fill the database. */
const MAX_UNPROVEN = 500;
/** The longest system and model texts, as the apps cut them. */
const MAX_TEXT = 64;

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

/** A text field: a string of at most `max` characters, without control characters. */
function field(value: unknown, max: number): string | null {
  if (typeof value !== 'string' || [...value].length > max || /[\u0000-\u001f\u007f-\u009f]/.test(value)) return null;
  return value;
}

interface AppRequest {
  hash: string;
  proof: string;
  device: string;
  nonce: string;
  platform: string;
  os: string;
  model: string;
  app: string;
}

/** An app's request, checked field by field; null when anything is off. */
function appRequest(text: string): AppRequest | null {
  let input: any;
  try {
    input = JSON.parse(text);
  } catch {
    return null;
  }
  if (!input || typeof input !== 'object' || Array.isArray(input)) return null;
  const { hash, proof, device, nonce, platform } = input;
  if (!isHex(hash, 32) || !isHex(proof, 32) || !isHex(device, 16) || !isHex(nonce, 16)) return null;
  if (typeof platform !== 'string' || !PLATFORMS.has(platform)) return null;
  const os = field(input.os, MAX_TEXT);
  const model = field(input.model, MAX_TEXT);
  const app = field(input.app, 32);
  if (os === null || model === null || app === null || !/^[0-9A-Za-z.+-]*$/.test(app)) return null;
  return { hash, proof, device, nonce, platform, os, model, app };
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
      const response = await fetch(env.LIST_URL, { headers: { 'user-agent': 'jellyfesh-pro-server' } });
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

async function app(kind: 'activate' | 'check' | 'leave', request: Request, env: Env, now: number): Promise<Response> {
  const from = origin(request);
  if (!(await allowed(env.APP_LIMIT, `app:${from.ip}`))) return json({ error: 'rate-limited' }, 429, { ...APP_CORS, 'retry-after': '60' });
  const text = await body(request, MAX_APP_BODY);
  if (text === null) return json({ error: 'too-large' }, 413, APP_CORS);
  const input = appRequest(text);
  if (!input) return json({ error: 'bad-request' }, 400, APP_CORS);
  const key = await serverKey(env);
  if (!key) return json({ error: 'no-signing-key' }, 503, APP_CORS);
  const list = await currentList(env, now);
  if (!list) return json({ error: 'no-list' }, 503, APP_CORS);

  const entry = list.entries.get(input.hash);
  const lock = entry?.lock ?? null;
  const shown = await lockOf(input.proof);
  const proven = !!entry && (lock === null || shown === lock);
  // A code without a lock can't tell its holder from someone who read the list: what the device
  // showed is kept, so the owner can give the code its lock later.
  const locks = { lock, shown: lock === null ? shown : null };
  const listed = proven && !entry!.removed;
  const expired = listed && entry!.expires_ms !== null && now >= entry!.expires_ms;
  const detail = { platform: input.platform, os: input.os, model: input.model, app: input.app };
  const event = (kind: string) => ({ hash: input.hash, at: now, kind, device: input.device, detail, ...from });
  const refusal = (kind: string) => record(env.DB, event(kind), SAME_EVENT_MS, lock === null);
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
      await env.DB.batch(touch(env.DB, input, locks.shown, from, now, first));
      if (kind === 'activate') await record(env.DB, event('sign_in'), SAME_EVENT_MS);
      verdict = 'active';
    } else if (kind === 'check') {
      verdict = known ? 'signed_out' : 'unknown';
    } else if (await signIn(env.DB, input, limit, locks, from, now)) {
      await env.DB.batch([useStatement(env.DB, input, now, first), eventStatement(env.DB, event('sign_in'))]);
      verdict = 'active';
    } else {
      await refusal('limit');
      verdict = 'limit';
    }
  }
  // Someone without the code learns nothing about it.
  const about = proven ? entry! : null;
  const answer = await signAnswer(
    {
      nonce: input.nonce,
      hash: input.hash,
      device: input.device,
      at_ms: now,
      verdict,
      devices: about ? await activeCount(env.DB, input.hash, lock) : 0,
      limit: about?.devices ?? null,
      expires_ms: about?.expires_ms ?? null,
      check_at_launch: list.check_at_launch,
      list_ms: list.updated_ms,
    },
    key,
  );
  return new Response(answer, { status: 200, headers: { 'content-type': 'application/json; charset=utf-8', ...SECURITY_HEADERS, ...APP_CORS } });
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
  if (!(await allowed(env.ADMIN_LIMIT, `admin:${clientIp(request)}`))) return json({ error: 'rate-limited' }, 429, { ...cors, 'retry-after': '60' });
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
  const answer = await operate(env.DB, payload, now);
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
  if (path in APP_PATHS || path === '/v1/status') {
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
  if (!(await allowed(env.APP_LIMIT, `app:${clientIp(request)}`))) return json({ error: 'rate-limited' }, 429, APP_CORS);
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
    ctx.waitUntil(sweep(env.DB, Date.now()));
  },
} satisfies ExportedHandler<Env>;
