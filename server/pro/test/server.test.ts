// The Jellyfesh Pro server (ADR-0043) in workerd, against a local D1 database and a stubbed GitHub:
// sign-ins within each code's limit, expiry, removals, proofs that don't open a code's lock,
// sign-outs by the owner and by Remove Code, what is recorded about each device, the signed answers
// the apps check, the owner's signed admin requests (and replays, stale times, other keys and other
// origins), input checks, rate limits, the list's fallbacks and the retention sweep. What the
// control panel's pages ask (ADR-0054): panel.test.ts. Codes, devices and addresses are invented;
// the keys are the golden vectors' TEST keys.

import { env } from 'cloudflare:workers';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import pro1 from '../../../tests/contract/pro-codes.json';
import { DAY_MS, sweep } from '../src/retention';
import { lockOf, parsePublicKeys, signAnswer, signingKey, verifyAdmin, verifyList } from '../src/protocol';
import { admin, adminRequest, appRequest, ask, call, codeOf, fresh, github, golden, LAPTOP, listFile, MAC, PHONE } from './helpers';

const CODE = '7K3QF9XH2MR4TWZ0CBND';
const OTHER = 'A1B2CD3E4FG5H6JK7M8N';

afterEach(() => {
  vi.restoreAllMocks();
});

describe('the protocol agrees with the Rust side and the controller', () => {
  it('verifies the golden lists, locks and admin request, and signs answers to the same bytes', async () => {
    const keys = parsePublicKeys(golden.public_key)!;
    const checked = await verifyList(golden.list, keys);
    if (!('list' in checked)) throw new Error(checked.error);
    expect(checked.list.format).toBe(2);
    expect(checked.list.version).toBe(9);
    for (const code of golden.codes) {
      expect(await lockOf(code.proof)).toBe(code.lock);
      expect(checked.list.entries.get(code.hash)?.lock).toBe(code.lock);
    }
    expect([...checked.list.entries.values()].map((e) => [e.devices, e.removed])).toEqual([
      [3, false],
      [1, false],
      [null, true],
    ]);
    // Format 1 (v0.1.0's lists) still reads, with no limits or expiry.
    const v1 = await verifyList(pro1.list, parsePublicKeys(pro1.public_key)!);
    if (!('list' in v1)) throw new Error(v1.error);
    expect(v1.list.format).toBe(1);
    expect([...v1.list.entries.values()].every((e) => e.devices === null && e.lock === null)).toBe(true);
    // Ed25519 is deterministic: the server signs each golden answer to the same file.
    const key = (await signingKey(`1:${golden.server_seed}`))!;
    expect(key.publicText).toBe(golden.server_key);
    for (const answer of golden.answers) expect(await signAnswer(answer.answer as any, key)).toBe(answer.file);
    const admin = await verifyAdmin(golden.admin, keys);
    expect('payload' in admin && admin.payload.op).toBe('devices');
    // A list that names this server for the apps (ADR-0054) reads as the same list without it.
    const named = await verifyList(golden.list_with_server, keys);
    if (!('list' in named)) throw new Error(named.error);
    expect(named.list.entries).toEqual(checked.list.entries);
  });

  it('refuses lists that are not the owner’s', async () => {
    const keys = parsePublicKeys(golden.public_key)!;
    const file = JSON.parse(golden.list);
    const tampered = JSON.stringify({ ...file, payload: file.payload.replace('"devices":1', '"devices":9') });
    expect(await verifyList(tampered, keys)).toEqual({ error: 'bad-signature' });
    expect(await verifyList(JSON.stringify({ ...file, format: 1 }), keys)).toEqual({ error: 'bad-signature' });
    expect(await verifyList(JSON.stringify({ ...file, format: 3 }), keys)).toEqual({ error: 'malformed' });
    expect(await verifyList(golden.list, [])).toEqual({ error: 'unknown-key' });
    expect(await verifyList('{}', keys)).toEqual({ error: 'malformed' });
    expect(await verifyAdmin(golden.admin, parsePublicKeys(golden.server_key)!)).toEqual({ error: 'unknown-key' });
  });
});

describe('signing devices in', () => {
  let code: Awaited<ReturnType<typeof codeOf>>;
  beforeEach(async () => {
    code = await codeOf(CODE);
  });

  it('signs a device in, records what it says and where it is, and answers signed', async () => {
    await fresh([{ hash: code.hash, lock: code.lock, devices: 3 }]);
    const answer = await ask('activate', code, MAC, { ip: '203.0.113.7' });
    expect(answer).toMatchObject({ verdict: 'active', devices: 1, limit: 3, expires_ms: null, check_at_launch: true });
    const row = await env.DB.prepare('SELECT * FROM devices WHERE hash = ?1').bind(code.hash).first<any>();
    expect(row).toMatchObject({
      device: MAC.id,
      state: 'active',
      platform: 'macos',
      os: 'macOS 15.2',
      model: 'Mac14,2',
      app: '0.1.1',
      ip: '203.0.113.7',
      country: 'NZ',
      city: 'Wellington',
      signed_out_ms: null,
    });
    expect(row.first_ms).toBe(row.last_ms);
    // No code and no proof are kept.
    const everything = JSON.stringify(await env.DB.prepare('SELECT * FROM devices').all()) + JSON.stringify(await env.DB.prepare('SELECT * FROM events').all());
    expect(everything).not.toContain(code.proof);
    expect(everything).not.toContain(CODE);
    const events = (await env.DB.prepare('SELECT kind, device, ip FROM events').all()).results;
    expect(events).toEqual([{ kind: 'sign_in', device: MAC.id, ip: '203.0.113.7' }]);
    // A check from it: still signed in, with what it says now.
    const later = await ask('check', code, { ...MAC, app: '0.1.2', os: 'macOS 15.3' }, { ip: '203.0.113.99', city: 'Auckland' });
    expect(later.verdict).toBe('active');
    const updated = await env.DB.prepare('SELECT app, os, ip, city FROM devices WHERE device = ?1').bind(MAC.id).first();
    expect(updated).toEqual({ app: '0.1.2', os: 'macOS 15.3', ip: '203.0.113.99', city: 'Auckland' });
  });

  it('refuses a device past the limit, saying how many are signed in, until one leaves', async () => {
    await fresh([{ hash: code.hash, lock: code.lock, devices: 2 }]);
    expect((await ask('activate', code, MAC)).verdict).toBe('active');
    expect((await ask('activate', code, PHONE)).verdict).toBe('active');
    const refused = await ask('activate', code, LAPTOP);
    expect(refused).toMatchObject({ verdict: 'limit', devices: 2, limit: 2 });
    // A refusal is recorded once an hour, however often it is tried.
    await ask('activate', code, LAPTOP);
    const limits = await env.DB.prepare("SELECT COUNT(*) AS n FROM events WHERE kind = 'limit'").first<{ n: number }>();
    expect(limits?.n).toBe(1);
    // Signing in again from a device that is signed in changes nothing.
    expect(await ask('activate', code, MAC)).toMatchObject({ verdict: 'active', devices: 2 });
    // Remove Code on the phone frees its place.
    expect((await ask('leave', code, PHONE)).verdict).toBe('left');
    expect((await env.DB.prepare('SELECT state FROM devices WHERE device = ?1').bind(PHONE.id).first<any>()).state).toBe('signed_out');
    expect((await ask('check', code, PHONE)).verdict).toBe('signed_out');
    expect(await ask('activate', code, LAPTOP)).toMatchObject({ verdict: 'active', devices: 2 });
    // And the phone, entering the code again, finds it full.
    expect((await ask('activate', code, PHONE)).verdict).toBe('limit');
  });

  it('lets only one of two devices take the last place', async () => {
    await fresh([{ hash: code.hash, lock: code.lock, devices: 1 }]);
    const verdicts = await Promise.all([ask('activate', code, MAC), ask('activate', code, PHONE)]);
    expect(verdicts.map((a) => a.verdict).sort()).toEqual(['active', 'limit']);
  });

  it('refuses expired codes, removed codes, unknown codes, and proofs that do not open the lock', async () => {
    const other = await codeOf(OTHER);
    const expired = Date.now() - DAY_MS;
    await fresh([
      { hash: code.hash, lock: code.lock, expires_ms: expired },
      { hash: other.hash, lock: other.lock, removed: '2026-12-09' },
    ]);
    expect(await ask('activate', code, MAC)).toMatchObject({ verdict: 'expired', expires_ms: expired });
    expect((await ask('check', code, MAC)).verdict).toBe('expired');
    expect(await ask('activate', other, MAC)).toMatchObject({ verdict: 'not_listed', devices: 0, limit: null });
    const unknown = await codeOf('ZZZZZYYYYYXXXXXWWWWW');
    expect((await ask('activate', unknown, MAC)).verdict).toBe('not_listed');
    // The public hash with a made-up proof: nothing about the code is said, nothing is recorded.
    const guessed = { hash: code.hash, proof: 'ab'.repeat(32) };
    await fresh([{ hash: code.hash, lock: code.lock, devices: 5, expires_ms: Date.now() + DAY_MS }]);
    expect(await ask('activate', guessed, MAC)).toMatchObject({ verdict: 'not_listed', devices: 0, limit: null, expires_ms: null });
    expect((await ask('leave', guessed, MAC)).verdict).toBe('not_listed');
    expect((await env.DB.prepare('SELECT COUNT(*) AS n FROM devices').first<{ n: number }>())?.n).toBe(0);
    // A code without a lock (a format 1 list's) signs in by its hash, with no limit.
    await fresh([{ hash: code.hash }], { format: 1 });
    expect(await ask('activate', code, MAC)).toMatchObject({ verdict: 'active', limit: null });
  });

  it('knows a device only after Enter Code, and a signed-out device stays out until it enters the code again', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }]);
    expect((await ask('check', code, MAC)).verdict).toBe('unknown');
    expect((await env.DB.prepare('SELECT COUNT(*) AS n FROM devices').first<{ n: number }>())?.n).toBe(0);
    await ask('activate', code, MAC);
    const out = await admin({ op: 'sign_out', hash: code.hash, device: MAC.id });
    expect(out).toMatchObject({ status: 200, json: { signed_out: true } });
    expect((await ask('check', code, MAC)).verdict).toBe('signed_out');
    expect((await ask('activate', code, MAC)).verdict).toBe('active');
  });

  it('answers with the switch and the list it read', async () => {
    const updated = Date.now() - 5000;
    await fresh([{ hash: code.hash, lock: code.lock }], { check_at_launch: false, updated_ms: updated });
    expect(await ask('activate', code, MAC)).toMatchObject({ check_at_launch: false, list_ms: updated });
  });
});

describe('what the server accepts', () => {
  it('refuses bodies that are not an app’s request', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }]);
    const good = { hash: code.hash, proof: code.proof, device: MAC.id, nonce: 'ab'.repeat(16), platform: 'macos', os: 'macOS', model: '', app: '0.1.1' };
    const bad = [
      'not json',
      '[]',
      JSON.stringify({ ...good, hash: code.hash.toUpperCase() }),
      JSON.stringify({ ...good, proof: 'xyz' }),
      JSON.stringify({ ...good, device: 'short' }),
      JSON.stringify({ ...good, nonce: undefined }),
      JSON.stringify({ ...good, platform: 'beos' }),
      JSON.stringify({ ...good, os: 'mac\u0000OS' }),
      JSON.stringify({ ...good, model: 'x'.repeat(65) }),
      JSON.stringify({ ...good, app: '0.1.1; drop table' }),
      JSON.stringify({ ...good, os: 7 }),
    ];
    for (const body of bad) {
      const response = await call(appRequest('activate', code, MAC, { body }));
      expect(response.status, body).toBe(400);
      expect(response.headers.get('access-control-allow-origin')).toBe('*');
    }
    const huge = await call(appRequest('activate', code, MAC, { body: JSON.stringify({ ...good, model: 'x'.repeat(5000) }) }));
    expect(huge.status).toBe(413);
    expect((await call(new Request('https://pro.example.workers.dev/v1/activate'))).status).toBe(404);
    expect((await call(new Request('https://pro.example.workers.dev/v1/nothing', { method: 'POST' }))).status).toBe(404);
    expect((await env.DB.prepare('SELECT COUNT(*) AS n FROM devices').first<{ n: number }>())?.n).toBe(0);
  });

  it('limits each address’s requests', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }]);
    const statuses: number[] = [];
    for (let i = 0; i < 25; i++) statuses.push((await call(appRequest('check', code, MAC, { ip: '192.0.2.50' }))).status);
    expect(statuses.slice(0, 20).every((s) => s === 200)).toBe(true);
    expect(statuses.slice(20)).toContain(429);
    // Another address is not held back.
    expect((await call(appRequest('check', code, MAC, { ip: '192.0.2.51' }))).status).toBe(200);
  });

  it('answers the apps’ preflight and the status for anyone, and says what it reads', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }, { hash: (await codeOf(OTHER)).hash, removed: '2026-12-01' }]);
    const preflight = await call(new Request('https://pro.example.workers.dev/v1/activate', { method: 'OPTIONS', headers: { origin: 'https://anyone.example' } }));
    expect(preflight.status).toBe(204);
    expect(preflight.headers.get('access-control-allow-origin')).toBe('*');
    const status = await call(new Request('https://pro.example.workers.dev/v1/status'));
    const json: any = await status.json();
    expect(json).toMatchObject({ server: 'jellyfesh-pro', keys: golden.server_key, list: { format: 2, codes: 1, check_at_launch: true } });
    expect(status.headers.get('cache-control')).toBe('no-store');
  });
});

describe('the list', () => {
  it('is read at most once a minute, and the newest one verified stands when GitHub fails or lags', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }], { updated_ms: Date.now() - 10_000, version: 2 });
    await ask('activate', code, MAC);
    await ask('check', code, MAC);
    expect(github.reads).toBe(1);
    // GitHub down: the stored list answers.
    const { forgetCaches } = await import('../src/index');
    forgetCaches();
    github.status = 0;
    expect((await ask('check', code, MAC)).verdict).toBe('active');
    // A cached older copy (the code not in it yet) doesn't undo the newer one.
    forgetCaches();
    github.status = 200;
    github.text = await listFile([], { updated_ms: Date.now() - 60_000, version: 1 });
    expect((await ask('check', code, MAC)).verdict).toBe('active');
    // A list that doesn't verify is not used either.
    forgetCaches();
    github.text = (await listFile([], { updated_ms: Date.now() })).replace('"signature": "', '"signature": "00');
    expect((await ask('check', code, MAC)).verdict).toBe('active');
    // A newer list that removes it: removed.
    forgetCaches();
    github.text = await listFile([{ hash: code.hash, lock: code.lock, removed: '2026-12-16' }], { updated_ms: Date.now(), version: 3 });
    expect((await ask('check', code, MAC)).verdict).toBe('not_listed');
  });

  it('without any list, the server says it is unavailable', async () => {
    const code = await codeOf(CODE);
    await fresh();
    github.text = null;
    const response = await call(appRequest('activate', code, MAC));
    expect(response.status).toBe(503);
  });
});

describe('the owner’s controller', () => {
  it('lists a code’s devices with all they said, and its history', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock, devices: 1 }]);
    await ask('activate', code, MAC, { ip: '203.0.113.7' });
    await ask('activate', code, PHONE, { ip: '2001:db8::1', country: 'JP', city: 'Osaka' });
    const devices = await admin({ op: 'devices', hash: code.hash });
    expect(devices.status).toBe(200);
    expect(devices.headers.get('access-control-allow-origin')).toBe('https://owner.github.io');
    expect(devices.json.devices).toHaveLength(1);
    expect(devices.json.devices[0]).toMatchObject({ device: MAC.id, state: 'active', platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1', ip: '203.0.113.7', country: 'NZ', city: 'Wellington' });
    // The owner's changes go into the history too.
    expect((await admin({ op: 'log', hash: code.hash, kind: 'expiry', from: null, to: 1_800_000_000_000 })).status).toBe(200);
    expect((await admin({ op: 'log', hash: code.hash, kind: 'limit_changed', from: 1, to: 2 })).status).toBe(200);
    expect((await admin({ op: 'log', hash: code.hash, kind: 'hacked', from: 1 })).status).toBe(400);
    const history = await admin({ op: 'history', hash: code.hash });
    expect(history.json.events.map((e: any) => e.kind)).toEqual(['limit_changed', 'expiry', 'limit', 'sign_in']);
    const refused = history.json.events.find((e: any) => e.kind === 'limit');
    expect(refused).toMatchObject({ device: PHONE.id, ip: '2001:db8::1', country: 'JP', city: 'Osaka', detail: { platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1' } });
    expect(history.json.events[0].detail).toEqual({ from: 1, to: 2 });
    expect(history.json.events[0].ip).toBeNull();
    const summary = await admin({ op: 'summary' });
    expect(summary.json.codes).toEqual([{ hash: code.hash, active: 1, signed_out: 0, last_ms: expect.any(Number) }]);
  });

  it('signs a device out, and forgets a deleted code’s devices and history', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }]);
    await ask('activate', code, MAC);
    expect((await admin({ op: 'sign_out', hash: code.hash, device: PHONE.id })).json).toEqual({ signed_out: false });
    expect((await admin({ op: 'sign_out', hash: code.hash, device: MAC.id })).json).toEqual({ signed_out: true });
    const history = await admin({ op: 'history', hash: code.hash });
    expect(history.json.events[0]).toMatchObject({ kind: 'sign_out', device: MAC.id, detail: { model: 'Mac14,2' } });
    expect((await admin({ op: 'forget', hash: code.hash })).json).toEqual({ ok: true });
    expect((await admin({ op: 'devices', hash: code.hash })).json.devices).toEqual([]);
    expect((await admin({ op: 'history', hash: code.hash })).json.events).toEqual([]);
  });

  it('refuses requests that are replayed, stale, signed by another key, or from another page', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }]);
    const request = await adminRequest({ op: 'devices', hash: code.hash });
    expect((await call(request.clone())).status).toBe(200);
    const replay = await call(request);
    expect(replay.status).toBe(401);
    expect(await replay.json()).toEqual({ error: 'replayed' });
    expect((await admin({ op: 'devices', hash: code.hash }, { at_ms: Date.now() - 6 * 60 * 1000 })).json).toEqual({ error: 'clock' });
    expect((await admin({ op: 'devices', hash: code.hash }, { seed: '09'.repeat(32) })).json).toEqual({ error: 'bad-signature' });
    expect((await admin({ op: 'devices', hash: code.hash }, { keyId: 4 })).json).toEqual({ error: 'unknown-key' });
    const elsewhere = await admin({ op: 'devices', hash: code.hash }, { origin: 'https://evil.example' });
    expect(elsewhere.status).toBe(403);
    expect(elsewhere.headers.get('access-control-allow-origin')).toBeNull();
    expect((await admin({ op: 'devices', hash: 'nope' })).status).toBe(400);
    expect((await admin({ op: 'steal' })).json).toEqual({ error: 'unknown-op' });
    // A tampered payload doesn't verify.
    const body = JSON.parse(await (await adminRequest({ op: 'devices', hash: code.hash })).text());
    const tampered = new Request('https://pro.example.workers.dev/v1/admin', {
      method: 'POST',
      body: JSON.stringify({ ...body, payload: body.payload.replace('"devices"', '"forget"') }),
    });
    expect((await call(tampered)).status).toBe(401);
    // Preflight: only the controller's origin.
    const ok = await call(new Request('https://pro.example.workers.dev/v1/admin', { method: 'OPTIONS', headers: { origin: 'https://owner.github.io' } }));
    expect(ok.status).toBe(204);
    expect(ok.headers.get('access-control-allow-origin')).toBe('https://owner.github.io');
    const no = await call(new Request('https://pro.example.workers.dev/v1/admin', { method: 'OPTIONS', headers: { origin: 'https://evil.example' } }));
    expect(no.status).toBe(403);
  });
});

describe('retention', () => {
  it('drops addresses after 30 days, history and signed-out devices after 90, idle devices after 90 days of the switch on', async () => {
    await fresh();
    const now = Date.now();
    const insert = (device: string, state: string, last: number, signedOut: number | null) =>
      env.DB.prepare(
        "INSERT INTO devices (hash, device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms) VALUES ('h', ?1, ?2, 'linux', 'Linux', '', '0.1.1', '192.0.2.1', 'DE', 'Berlin', ?3, ?3, ?4)",
      ).bind(device, state, last, signedOut);
    await env.DB.batch([
      insert('recent', 'active', now - DAY_MS, null),
      insert('month', 'active', now - 31 * DAY_MS, null),
      insert('idle', 'active', now - 91 * DAY_MS, null),
      insert('out-recent', 'signed_out', now - 40 * DAY_MS, now - 40 * DAY_MS),
      insert('out-old', 'signed_out', now - 100 * DAY_MS, now - 91 * DAY_MS),
      env.DB.prepare("INSERT INTO events (hash, at_ms, kind, ip) VALUES ('h', ?1, 'sign_in', '192.0.2.1'), ('h', ?2, 'sign_in', '192.0.2.1'), ('h', ?3, 'sign_in', '192.0.2.1')").bind(
        now - DAY_MS,
        now - 31 * DAY_MS,
        now - 91 * DAY_MS,
      ),
      env.DB.prepare('INSERT INTO nonces (nonce, at_ms) VALUES (?1, ?2), (?3, ?4)').bind('a'.repeat(32), now - 11 * 60 * 1000, 'b'.repeat(32), now),
    ]);
    // The switch on for only 10 days: idle devices stay (they couldn't check while it was off).
    await env.DB.prepare("INSERT INTO meta (key, value) VALUES ('switch_on_since_ms', ?1)").bind(String(now - 10 * DAY_MS)).run();
    await sweep(env.DB, now);
    const devices = async () => (await env.DB.prepare('SELECT device, ip, city FROM devices ORDER BY device').all<any>()).results;
    expect(await devices()).toEqual([
      { device: 'idle', ip: null, city: null },
      { device: 'month', ip: null, city: null },
      { device: 'out-recent', ip: null, city: null },
      { device: 'recent', ip: '192.0.2.1', city: 'Berlin' },
    ]);
    const events = (await env.DB.prepare('SELECT at_ms, ip FROM events ORDER BY at_ms DESC').all<any>()).results;
    expect(events).toEqual([
      { at_ms: now - DAY_MS, ip: '192.0.2.1' },
      { at_ms: now - 31 * DAY_MS, ip: null },
    ]);
    expect((await env.DB.prepare('SELECT nonce FROM nonces').all<any>()).results).toEqual([{ nonce: 'b'.repeat(32) }]);
    // On for 90 days: the idle device goes.
    await env.DB.prepare("UPDATE meta SET value = ?1 WHERE key = 'switch_on_since_ms'").bind(String(now - 95 * DAY_MS)).run();
    await sweep(env.DB, now);
    expect((await devices()).map((d: any) => d.device)).toEqual(['month', 'out-recent', 'recent']);
    // Off: nothing idles out.
    await env.DB.prepare("DELETE FROM meta WHERE key = 'switch_on_since_ms'").run();
    await env.DB.prepare("UPDATE devices SET last_ms = ?1 WHERE device = 'month'").bind(now - 200 * DAY_MS).run();
    await sweep(env.DB, now);
    expect((await devices()).map((d: any) => d.device)).toEqual(['month', 'out-recent', 'recent']);
  });

  it('notes since when the switch is on, from the list it reads', async () => {
    const code = await codeOf(CODE);
    await fresh([{ hash: code.hash, lock: code.lock }], { check_at_launch: true });
    await ask('activate', code, MAC);
    const on = await env.DB.prepare("SELECT value FROM meta WHERE key = 'switch_on_since_ms'").first<any>();
    expect(Number(on.value)).toBeGreaterThan(Date.now() - 60_000);
    await fresh([{ hash: code.hash, lock: code.lock }], { check_at_launch: false });
    await ask('activate', code, MAC);
    expect(await env.DB.prepare("SELECT value FROM meta WHERE key = 'switch_on_since_ms'").first()).toBeNull();
  });
});
