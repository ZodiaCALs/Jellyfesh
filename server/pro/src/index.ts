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
// * The owner's controller: POST /v1/admin, a request signed with the owner's list key, with its
//   time and a nonce: a code's devices and history, signing a device out, logging the owner's
//   changes, and forgetting a deleted code.
// * GET /v1/status: the server's public key and the list it reads, for the owner and the workflow.
//
// Nothing is logged about requests: no addresses, no bodies. What is kept, and for how long:
// src/retention.ts.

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
/** Refusals of one device are recorded at most once an hour. */
const REFUSAL_EVERY_MS = 60 * 60 * 1000;
/** The longest system and model texts, as the apps cut them. */
const MAX_TEXT = 64;
/** What the history and device lists return at most. */
const MAX_ROWS = 500;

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

/** Cloudflare's guess of where the address is: a country code and a city, when it has them. */
function place(request: Request): { country: string | null; city: string | null } {
  const cf = (request as Request & { cf?: IncomingRequestCfProperties }).cf;
  const tidy = (value: unknown, max: number) => (typeof value === 'string' && value ? value.slice(0, max) : null);
  return { country: tidy(cf?.country, 2), city: tidy(cf?.city, 64) };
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

interface DeviceDetails {
  platform: string;
  os: string;
  model: string;
  app: string;
}

/** Records an event; a refusal at most once an hour for the same device. */
async function record(
  env: Env,
  event: { hash: string; at: number; kind: string; device?: string | null; detail?: object; ip?: string | null; country?: string | null; city?: string | null },
  every?: number,
): Promise<void> {
  if (every && event.device) {
    const seen = await env.DB.prepare('SELECT 1 FROM events WHERE hash = ?1 AND device = ?2 AND kind = ?3 AND at_ms > ?4 LIMIT 1')
      .bind(event.hash, event.device, event.kind, event.at - every)
      .first();
    if (seen) return;
  }
  await env.DB.prepare('INSERT INTO events (hash, at_ms, kind, device, detail, ip, country, city) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)')
    .bind(
      event.hash,
      event.at,
      event.kind,
      event.device ?? null,
      JSON.stringify(event.detail ?? {}),
      event.ip || null,
      event.country ?? null,
      event.city ?? null,
    )
    .run();
}

async function activeCount(env: Env, hash: string): Promise<number> {
  const row = await env.DB.prepare("SELECT COUNT(*) AS n FROM devices WHERE hash = ?1 AND state = 'active'").bind(hash).first<{ n: number }>();
  return row?.n ?? 0;
}

/** Signs this device in within `limit` (null: no limit), in one statement, so two devices signing
 * in at once can't both take the last place. Returns whether it is signed in. */
async function signIn(env: Env, input: AppRequest, limit: number | null, ip: string, where: ReturnType<typeof place>, now: number) {
  const result = await env.DB.prepare(
    `INSERT INTO devices (hash, device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms)
     SELECT ?1, ?2, 'active', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, NULL
     WHERE ?11 IS NULL OR (SELECT COUNT(*) FROM devices WHERE hash = ?1 AND state = 'active' AND device != ?2) < ?11
     ON CONFLICT (hash, device) DO UPDATE SET state = 'active', platform = excluded.platform, os = excluded.os,
       model = excluded.model, app = excluded.app, ip = excluded.ip, country = excluded.country, city = excluded.city,
       last_ms = excluded.last_ms, signed_out_ms = NULL`,
  )
    .bind(input.hash, input.device, input.platform, input.os, input.model, input.app, ip || null, where.country, where.city, now, limit)
    .run();
  return (result.meta.changes ?? 0) > 0;
}

/** A check from a device that is signed in: what it says about itself now. */
async function touch(env: Env, input: AppRequest, ip: string, where: ReturnType<typeof place>, now: number) {
  await env.DB.prepare(
    "UPDATE devices SET platform = ?3, os = ?4, model = ?5, app = ?6, ip = ?7, country = ?8, city = ?9, last_ms = ?10 WHERE hash = ?1 AND device = ?2 AND state = 'active'",
  )
    .bind(input.hash, input.device, input.platform, input.os, input.model, input.app, ip || null, where.country, where.city, now)
    .run();
}

async function app(kind: 'activate' | 'check' | 'leave', request: Request, env: Env, now: number): Promise<Response> {
  const ip = clientIp(request);
  if (!(await allowed(env.APP_LIMIT, `app:${ip}`))) return json({ error: 'rate-limited' }, 429, { ...APP_CORS, 'retry-after': '60' });
  const text = await body(request, MAX_APP_BODY);
  if (text === null) return json({ error: 'too-large' }, 413, APP_CORS);
  const input = appRequest(text);
  if (!input) return json({ error: 'bad-request' }, 400, APP_CORS);
  const key = await serverKey(env);
  if (!key) return json({ error: 'no-signing-key' }, 503, APP_CORS);
  const list = await currentList(env, now);
  if (!list) return json({ error: 'no-list' }, 503, APP_CORS);

  const where = place(request);
  const details: DeviceDetails = { platform: input.platform, os: input.os, model: input.model, app: input.app };
  const entry = list.entries.get(input.hash);
  const proven = !!entry && (entry.lock === null || (await lockOf(input.proof)) === entry.lock);
  const listed = proven && !entry!.removed;
  const expired = listed && entry!.expires_ms !== null && now >= entry!.expires_ms;
  const event = (kind: string) => ({ hash: input.hash, at: now, kind, device: input.device, detail: details, ip, ...where });
  let verdict: Verdict;
  if (kind === 'leave') {
    // A code whose lock the proof doesn't open is not this device's to leave.
    if (entry && entry.lock !== null && !proven) {
      verdict = 'not_listed';
    } else {
      const left = await env.DB.prepare(
        "UPDATE devices SET state = 'signed_out', signed_out_ms = ?3 WHERE hash = ?1 AND device = ?2 AND state = 'active'",
      )
        .bind(input.hash, input.device, now)
        .run();
      if ((left.meta.changes ?? 0) > 0) await record(env, event('left'));
      verdict = 'left';
    }
  } else if (!listed) {
    verdict = 'not_listed';
  } else if (expired) {
    verdict = 'expired';
    if (kind === 'activate') await record(env, event('expired'), REFUSAL_EVERY_MS);
  } else {
    const known = await env.DB.prepare('SELECT state FROM devices WHERE hash = ?1 AND device = ?2')
      .bind(input.hash, input.device)
      .first<{ state: string }>();
    if (kind === 'check') {
      if (!known) verdict = 'unknown';
      else if (known.state !== 'active') verdict = 'signed_out';
      else {
        await touch(env, input, ip, where, now);
        verdict = 'active';
      }
    } else if (known?.state === 'active') {
      // Signed in already: Enter Code again changes nothing but what it says about itself.
      await touch(env, input, ip, where, now);
      await record(env, event('sign_in'));
      verdict = 'active';
    } else if (await signIn(env, input, entry!.devices, ip, where, now)) {
      await record(env, event('sign_in'));
      verdict = 'active';
    } else {
      await record(env, event('limit'), REFUSAL_EVERY_MS);
      verdict = 'limit';
    }
  }
  // Someone without the code learns nothing about it.
  const shown = proven ? entry! : null;
  const answer = await signAnswer(
    {
      nonce: input.nonce,
      hash: input.hash,
      device: input.device,
      at_ms: now,
      verdict,
      devices: shown ? await activeCount(env, input.hash) : 0,
      limit: shown?.devices ?? null,
      expires_ms: shown?.expires_ms ?? null,
      check_at_launch: list.check_at_launch,
      list_ms: list.updated_ms,
    },
    key,
  );
  return new Response(answer, { status: 200, headers: { 'content-type': 'application/json; charset=utf-8', ...SECURITY_HEADERS, ...APP_CORS } });
}

// ---- the owner's controller ---------------------------------------------------------------------

/** The controller's origins this server answers. */
function adminOrigins(env: Env): string[] {
  return (env.ADMIN_ORIGINS ?? '')
    .split(',')
    .map((o) => o.trim().toLowerCase().replace(/\/+$/, ''))
    .filter(Boolean);
}

function adminCors(origin: string | null): Record<string, string> {
  return origin ? { 'access-control-allow-origin': origin, vary: 'Origin' } : {};
}

/** The owner's events, and what their `from` and `to` may hold. */
const OWNER_EVENTS = new Set(['added', 'expiry', 'limit_changed', 'removed', 'restored', 'note']);

async function admin(request: Request, env: Env, now: number): Promise<Response> {
  const origin = request.headers.get('origin');
  if (origin && !adminOrigins(env).includes(origin.toLowerCase())) return json({ error: 'origin' }, 403);
  const cors = adminCors(origin);
  const ip = clientIp(request);
  if (!(await allowed(env.ADMIN_LIMIT, `admin:${ip}`))) return json({ error: 'rate-limited' }, 429, { ...cors, 'retry-after': '60' });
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
  const hash = payload.hash;
  const needsHash = ['devices', 'history', 'sign_out', 'log', 'forget'].includes(payload.op);
  if (needsHash && !isHex(hash, 32)) return json({ error: 'bad-request' }, 400, cors);
  switch (payload.op) {
    case 'summary': {
      const { results } = await env.DB.prepare(
        `SELECT hash, SUM(CASE WHEN state = 'active' THEN 1 ELSE 0 END) AS active,
           SUM(CASE WHEN state = 'signed_out' THEN 1 ELSE 0 END) AS signed_out, MAX(last_ms) AS last_ms
         FROM devices GROUP BY hash`,
      ).all();
      return json({ codes: results }, 200, cors);
    }
    case 'devices': {
      const { results } = await env.DB.prepare(
        `SELECT device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms
         FROM devices WHERE hash = ?1 ORDER BY state, last_ms DESC LIMIT ${MAX_ROWS}`,
      )
        .bind(hash)
        .all();
      return json({ devices: results }, 200, cors);
    }
    case 'history': {
      const { results } = await env.DB.prepare(
        `SELECT at_ms, kind, device, detail, ip, country, city FROM events WHERE hash = ?1 ORDER BY at_ms DESC, id DESC LIMIT ${MAX_ROWS}`,
      )
        .bind(hash)
        .all<{ detail: string }>();
      const events = results.map((row) => {
        let detail = {};
        try {
          detail = JSON.parse(row.detail);
        } catch {
          // Written by this server: always JSON.
        }
        return { ...row, detail };
      });
      return json({ events }, 200, cors);
    }
    case 'sign_out': {
      if (!isHex(payload.device, 16)) return json({ error: 'bad-request' }, 400, cors);
      const known = await env.DB.prepare("SELECT platform, os, model, app FROM devices WHERE hash = ?1 AND device = ?2 AND state = 'active'")
        .bind(hash, payload.device)
        .first<DeviceDetails>();
      if (!known) return json({ signed_out: false }, 200, cors);
      await env.DB.prepare("UPDATE devices SET state = 'signed_out', signed_out_ms = ?3 WHERE hash = ?1 AND device = ?2 AND state = 'active'")
        .bind(hash, payload.device, now)
        .run();
      await record(env, { hash, at: now, kind: 'sign_out', device: payload.device, detail: known });
      return json({ signed_out: true }, 200, cors);
    }
    case 'log': {
      const number = (v: unknown) => v === undefined || v === null || Number.isSafeInteger(v);
      if (!OWNER_EVENTS.has(payload.kind) || !number(payload.from) || !number(payload.to)) return json({ error: 'bad-request' }, 400, cors);
      await record(env, { hash, at: now, kind: payload.kind, detail: { from: payload.from ?? null, to: payload.to ?? null } });
      return json({ ok: true }, 200, cors);
    }
    case 'forget': {
      await env.DB.batch([
        env.DB.prepare('DELETE FROM devices WHERE hash = ?1').bind(hash),
        env.DB.prepare('DELETE FROM events WHERE hash = ?1').bind(hash),
      ]);
      return json({ ok: true }, 200, cors);
    }
    default:
      return json({ error: 'unknown-op' }, 400, cors);
  }
}

// ---- the rest -----------------------------------------------------------------------------------

function preflight(request: Request, env: Env, path: string): Response {
  if (path === '/v1/admin') {
    const origin = request.headers.get('origin');
    if (!origin || !adminOrigins(env).includes(origin.toLowerCase())) return new Response(null, { status: 403 });
    return new Response(null, {
      status: 204,
      headers: {
        ...adminCors(origin),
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
  return json(
    {
      server: 'jellyfesh-pro',
      keys: key?.publicText ?? null,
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
