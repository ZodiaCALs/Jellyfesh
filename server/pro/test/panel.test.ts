// What the owner's control panel asks the Jellyfesh Pro server (ADR-0054), in workerd against a
// local D1 database: the overview, every session a page at a time, a code's devices with those its
// limit kept out, the history of one code and of all, the daily counts, signing out one device or
// all of them, and codes the list has no lock for: what is kept so the owner can lock them, and
// what someone who only read the public list can do with them. Codes, devices and addresses are
// invented; the keys are the golden vectors' TEST keys.

import { env } from 'cloudflare:workers';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DAY_MS, sweep, utcDay } from '../src/retention';
import { admin, ask, call, codeOf, type Device, fresh, golden, LAPTOP, listFile, MAC, PHONE } from './helpers';

const CODE = '7K3QF9XH2MR4TWZ0CBND';
const OTHER = 'A1B2CD3E4FG5H6JK7M8N';

type Code = Awaited<ReturnType<typeof codeOf>>;
let code: Code;
let other: Code;

beforeEach(async () => {
  code = await codeOf(CODE);
  other = await codeOf(OTHER);
});

afterEach(() => {
  vi.restoreAllMocks();
});

async function daily() {
  return (await env.DB.prepare('SELECT hash, day, platform, uses, devices FROM daily ORDER BY day, hash, platform').all<any>()).results;
}

/** Moves what the server knows about `device` back by `ms`, as if that much time had passed. */
async function age(device: Device, ms: number) {
  await env.DB.prepare('UPDATE devices SET first_ms = first_ms - ?2, last_ms = last_ms - ?2 WHERE device = ?1').bind(device.id, ms).run();
}

/** `n` made-up devices signed in with `hash`, straight into the database. */
async function crowd(hash: string, n: number, { lock = null as string | null, last = Date.now() - 1000 } = {}) {
  const row = env.DB.prepare(
    `INSERT INTO devices (hash, device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, lock)
     VALUES (?1, ?2, 'active', 'linux', 'Linux', '', '0.1.2', '192.0.2.9', 'DE', 'Berlin', ?3, ?3, ?4)`,
  );
  const rows = Array.from({ length: n }, (_, i) => row.bind(hash, i.toString(16).padStart(32, '0'), last, lock));
  for (let i = 0; i < rows.length; i += 100) await env.DB.batch(rows.slice(i, i + 100));
}

describe('the daily counts', () => {
  it('count every use by day and system, and each device once a day', async () => {
    await fresh([{ hash: code.hash, lock: code.lock, devices: 3 }]);
    const today = utcDay(Date.now());
    await ask('activate', code, MAC);
    await ask('check', code, MAC);
    await ask('check', code, MAC);
    await ask('activate', code, PHONE);
    expect(await daily()).toEqual([
      { hash: code.hash, day: today, platform: 'android', uses: 1, devices: 1 },
      { hash: code.hash, day: today, platform: 'macos', uses: 3, devices: 1 },
    ]);
    // The Mac's last use was yesterday: today it counts as a device again.
    await env.DB.prepare("UPDATE daily SET day = ?1 WHERE platform = 'macos'").bind(utcDay(Date.now() - DAY_MS)).run();
    await age(MAC, DAY_MS);
    await ask('check', code, MAC);
    expect((await daily()).filter((d: any) => d.platform === 'macos')).toEqual([
      { hash: code.hash, day: utcDay(Date.now() - DAY_MS), platform: 'macos', uses: 3, devices: 1 },
      { hash: code.hash, day: today, platform: 'macos', uses: 1, devices: 1 },
    ]);
    // Refusals, unknown devices and signing out are no uses.
    const before = await daily();
    await ask('check', code, LAPTOP);
    await ask('leave', code, PHONE);
    await ask('check', code, PHONE);
    await ask('activate', { ...code, proof: 'ab'.repeat(32) }, LAPTOP);
    expect(await daily()).toEqual(before);
    // A device that signed out and in again on the same day is still one device.
    await ask('activate', code, PHONE);
    expect((await daily()).find((d: any) => d.platform === 'android')).toMatchObject({ uses: 2, devices: 1 });
  });

  it('are what the activity shows, for a code or for all, and only counts', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }, { hash: other.hash, lock: other.lock }]);
    await ask('activate', code, MAC);
    await ask('activate', other, { ...LAPTOP, platform: 'macos' });
    const day = (ago: number) => utcDay(Date.now() - ago * DAY_MS);
    await env.DB.batch([
      env.DB.prepare('INSERT INTO daily VALUES (?1, ?2, ?3, 4, 2)').bind(code.hash, day(6), 'windows'),
      env.DB.prepare('INSERT INTO daily VALUES (?1, ?2, ?3, 9, 9)').bind(code.hash, day(40), 'windows'),
    ]);
    const all = await admin({ op: 'activity', days: 7 });
    expect(all.json.days).toEqual([
      { day: day(6), platform: 'windows', uses: 4, devices: 2 },
      { day: day(0), platform: 'macos', uses: 2, devices: 2 },
    ]);
    expect(all.json.now_ms).toBeGreaterThan(Date.now() - 60_000);
    const one = await admin({ op: 'activity', days: 90, hash: code.hash });
    expect(one.json.days.map((d: any) => [d.day, d.uses])).toEqual([
      [day(40), 9],
      [day(6), 4],
      [day(0), 1],
    ]);
    for (const days of [0, 91, 1.5, '7']) expect((await admin({ op: 'activity', days })).status).toBe(400);
    expect((await admin({ op: 'activity', hash: 'nope' })).status).toBe(400);
  });
});

describe('the sessions', () => {
  it('are everything the devices said, for all codes, the last used first', async () => {
    await fresh([{ hash: code.hash, lock: code.lock, devices: 2 }, { hash: other.hash, lock: other.lock }]);
    await ask('activate', code, MAC, { ip: '203.0.113.7' });
    await age(MAC, 3 * DAY_MS);
    await ask('activate', other, PHONE, { ip: '2001:db8::1', country: 'JP', city: 'Osaka' });
    await age(PHONE, 60_000);
    await ask('activate', code, LAPTOP);
    await ask('leave', code, LAPTOP);
    const { json } = await admin({ op: 'sessions' });
    expect(json.sessions.map((s: any) => [s.hash, s.device, s.state])).toEqual([
      [code.hash, LAPTOP.id, 'signed_out'],
      [other.hash, PHONE.id, 'active'],
      [code.hash, MAC.id, 'active'],
    ]);
    expect(json.sessions[1]).toMatchObject({ platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1', ip: '2001:db8::1', country: 'JP', city: 'Osaka', lock: null });
    expect(json.next).toBeNull();
    expect(json.refused).toEqual([]);
    expect(JSON.stringify(json)).not.toContain(code.proof);
  });

  it('come a page at a time, none twice and none missing, even when many were used at once', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }]);
    const same = Date.now() - 5000;
    await crowd(code.hash, 1203, { last: same });
    const seen = new Set<string>();
    let before: unknown = null;
    const pages: number[] = [];
    do {
      const { json } = await admin({ op: 'sessions', before });
      pages.push(json.sessions.length);
      for (const session of json.sessions) seen.add(session.device);
      before = json.next;
    } while (before);
    expect(pages).toEqual([500, 500, 203]);
    expect(seen.size).toBe(1203);
    expect((await admin({ op: 'sessions', before: { last_ms: 1 } })).status).toBe(400);
  });

  it('say which devices a code’s limit kept out, until they are signed in', async () => {
    await fresh([{ hash: code.hash, lock: code.lock, devices: 1 }]);
    await ask('activate', code, MAC);
    expect((await ask('activate', code, PHONE, { ip: '2001:db8::1', country: 'JP', city: 'Osaka' })).verdict).toBe('limit');
    const all = await admin({ op: 'sessions' });
    expect(all.json.sessions).toHaveLength(1);
    expect(all.json.refused).toEqual([
      expect.objectContaining({ hash: code.hash, device: PHONE.id, ip: '2001:db8::1', city: 'Osaka', detail: { platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1' } }),
    ]);
    const one = await admin({ op: 'devices', hash: code.hash });
    expect(one.json.refused).toEqual(all.json.refused);
    expect((await admin({ op: 'devices', hash: other.hash })).json.refused).toEqual([]);
    // Room for it, and it is no longer among them.
    await admin({ op: 'sign_out', hash: code.hash, device: MAC.id });
    await ask('activate', code, PHONE);
    expect((await admin({ op: 'sessions' })).json.refused).toEqual([]);
  });
});

describe('signing out', () => {
  it('signs every device out of one code at once, each in the history', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }, { hash: other.hash, lock: other.lock }]);
    await ask('activate', code, MAC);
    await ask('activate', code, PHONE);
    await ask('activate', other, LAPTOP);
    expect((await admin({ op: 'sign_out', hash: code.hash, all: true })).json).toEqual({ signed_out: true, devices: 2 });
    expect((await ask('check', code, MAC)).verdict).toBe('signed_out');
    expect((await ask('check', code, PHONE)).verdict).toBe('signed_out');
    expect((await ask('check', other, LAPTOP)).verdict).toBe('active');
    const { json } = await admin({ op: 'history', hash: code.hash });
    const out = json.events.filter((e: any) => e.kind === 'sign_out');
    expect(out.map((e: any) => e.device).sort()).toEqual([MAC.id, PHONE.id].sort());
    expect(out.find((e: any) => e.device === MAC.id).detail).toEqual({ platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1' });
    expect((await admin({ op: 'sign_out', hash: code.hash, all: true })).json).toEqual({ signed_out: false, devices: 0 });
    // One or all, never both or neither.
    for (const op of [{}, { all: true, device: MAC.id }, { all: 'yes' }, { lock: code.lock }, { all: true, lock: 'x' }]) {
      expect((await admin({ op: 'sign_out', hash: code.hash, ...op })).status).toBe(400);
    }
  });
});

describe('the history', () => {
  it('is one code’s or every code’s, a page at a time', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }, { hash: other.hash, lock: other.lock }]);
    await ask('activate', code, MAC);
    await ask('activate', other, PHONE);
    await admin({ op: 'log', hash: code.hash, kind: 'locked' });
    const all = await admin({ op: 'history' });
    expect(all.json.events.map((e: any) => [e.kind, e.hash])).toEqual([
      ['locked', code.hash],
      ['sign_in', other.hash],
      ['sign_in', code.hash],
    ]);
    expect((await admin({ op: 'history', hash: other.hash })).json.events).toHaveLength(1);
    const rest = await admin({ op: 'history', before: all.json.events[0].id });
    expect(rest.json.events).toEqual(all.json.events.slice(1));
    expect(rest.json.next).toBeNull();
    const insert = env.DB.prepare("INSERT INTO events (hash, at_ms, kind) VALUES (?1, ?2, 'note')").bind(code.hash, Date.now());
    for (let i = 0; i < 6; i++) await env.DB.batch(Array.from({ length: 100 }, () => insert));
    const first = await admin({ op: 'history' });
    expect(first.json.events).toHaveLength(500);
    const second = await admin({ op: 'history', before: first.json.next });
    expect(second.json.events).toHaveLength(103);
    expect((await admin({ op: 'history', before: 'x' })).status).toBe(400);
    expect((await admin({ op: 'history', hash: 'x' })).status).toBe(400);
  });

  it('holds Enter Code once an hour, however often a device that is signed in enters the code', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }]);
    for (let i = 0; i < 3; i++) await ask('activate', code, MAC);
    expect((await admin({ op: 'history', hash: code.hash })).json.events).toHaveLength(1);
    await env.DB.prepare('UPDATE events SET at_ms = at_ms - ?1').bind(61 * 60 * 1000).run();
    await ask('activate', code, MAC);
    expect((await admin({ op: 'history', hash: code.hash })).json.events).toHaveLength(2);
  });
});

describe('the overview', () => {
  it('counts what is there and nothing else', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }, { hash: other.hash, lock: other.lock }]);
    const empty = (await admin({ op: 'overview' })).json;
    expect(empty).toMatchObject({ codes: [], used: { active: 0, day: 0, week: 0, month: 0 }, platforms: [], versions: [], places: [], days: [], events: [] });
    await ask('activate', code, MAC);
    await ask('activate', code, PHONE, { country: 'JP', city: 'Osaka' });
    await ask('activate', other, { ...LAPTOP, app: '0.1.2' });
    await ask('activate', other, { ...MAC, id: 'c'.repeat(32) });
    await ask('leave', other, { ...MAC, id: 'c'.repeat(32) });
    await age(PHONE, 3 * DAY_MS);
    await age(LAPTOP, 20 * DAY_MS);
    const { json } = await admin({ op: 'overview' });
    expect(json.used).toEqual({ active: 3, day: 1, week: 2, month: 3 });
    expect(json.codes.find((c: any) => c.hash === other.hash)).toMatchObject({ active: 1, signed_out: 1 });
    expect(json.platforms).toEqual([
      { platform: 'android', active: 1 },
      { platform: 'macos', active: 1 },
      { platform: 'windows', active: 1 },
    ]);
    expect(json.versions).toEqual([
      { app: '0.1.1', active: 2 },
      { app: '0.1.2', active: 1 },
    ]);
    expect(json.places).toEqual([
      { country: 'NZ', city: 'Wellington', active: 2 },
      { country: 'JP', city: 'Osaka', active: 1 },
    ]);
    expect(json.days.map((d: any) => [d.platform, d.uses])).toEqual([
      ['android', 1],
      ['macos', 2],
      ['windows', 1],
    ]);
    expect(json.events.map((e: any) => e.kind)).toEqual(['left', 'sign_in', 'sign_in', 'sign_in', 'sign_in']);
  });
});

describe('a code the list has no lock for', () => {
  it('keeps the lock of what each device showed, so the owner can lock the code to its holders', async () => {
    await fresh([{ hash: code.hash }]);
    const stranger = { ...code, proof: 'ab'.repeat(32) };
    expect((await ask('activate', code, MAC)).verdict).toBe('active');
    expect((await ask('activate', stranger, PHONE)).verdict).toBe('active');
    const rows = (await admin({ op: 'devices', hash: code.hash })).json.devices;
    expect(rows.find((d: any) => d.device === MAC.id).lock).toBe(code.lock);
    expect(rows.find((d: any) => d.device === PHONE.id).lock).not.toBe(code.lock);
    // The owner adds the lock, with a limit of one: only the Mac showed the code.
    const { forgetCaches } = await import('../src/index');
    const { github } = await import('./helpers');
    forgetCaches();
    github.text = await listFile([{ hash: code.hash, lock: code.lock, devices: 1 }], { updated_ms: Date.now(), version: 2 });
    expect(await ask('check', code, MAC)).toMatchObject({ verdict: 'active', devices: 1, limit: 1 });
    expect((await ask('check', stranger, PHONE)).verdict).toBe('not_listed');
    expect((await env.DB.prepare('SELECT lock FROM devices WHERE device = ?1').bind(MAC.id).first<any>()).lock).toBeNull();
    // The stranger holds no place, and one request signs out everyone who showed something else.
    expect((await ask('activate', code, LAPTOP)).verdict).toBe('limit');
    expect((await admin({ op: 'sign_out', hash: code.hash, all: true, lock: code.lock })).json).toEqual({ signed_out: true, devices: 1 });
    const after = (await admin({ op: 'devices', hash: code.hash })).json.devices;
    expect(after.map((d: any) => [d.device, d.state])).toEqual([
      [MAC.id, 'active'],
      [PHONE.id, 'signed_out'],
    ]);
  });

  it('can’t be used to fill the database', async () => {
    await fresh([{ hash: code.hash }]);
    await crowd(code.hash, 499, { lock: 'cd'.repeat(32) });
    expect((await ask('activate', code, MAC)).verdict).toBe('active');
    expect((await ask('activate', code, PHONE)).verdict).toBe('limit');
    expect((await ask('activate', code, LAPTOP)).verdict).toBe('limit');
    // The refusals of a code anyone can show are recorded once an hour together.
    const limits = await env.DB.prepare("SELECT COUNT(*) AS n FROM events WHERE kind = 'limit'").first<{ n: number }>();
    expect(limits?.n).toBe(1);
    // A code with a lock and no limit has no such bound: only its holders sign in.
    await fresh([{ hash: code.hash, lock: code.lock }]);
    await crowd(code.hash, 500);
    expect((await ask('activate', code, MAC)).verdict).toBe('active');
  });
});

describe('what goes with a code, and with time', () => {
  it('forgets a deleted code’s counts too, and keeps the counts for 90 days', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }, { hash: other.hash, lock: other.lock }]);
    await ask('activate', code, MAC);
    await ask('activate', other, PHONE);
    await admin({ op: 'forget', hash: code.hash });
    expect((await daily()).map((d: any) => d.hash)).toEqual([other.hash]);
    const now = Date.now();
    const add = (ago: number) => env.DB.prepare('INSERT INTO daily VALUES (?1, ?2, ?3, 1, 1)').bind(other.hash, utcDay(now - ago * DAY_MS), 'linux');
    await env.DB.batch([add(89), add(90), add(200)]);
    await sweep(env.DB, now);
    expect((await daily()).filter((d: any) => d.platform === 'linux').map((d: any) => d.day)).toEqual([utcDay(now - 89 * DAY_MS)]);
    expect((await admin({ op: 'activity', days: 90 })).json.days).toHaveLength(2);
  });
});

describe('the status', () => {
  it('says what the server can do, its key, and whether the page that asks is the panel', async () => {
    await fresh([{ hash: code.hash, lock: code.lock }]);
    const from = async (origin: string | null) => {
      const response = await call(new Request('https://pro.example.workers.dev/v1/status', { headers: origin ? { origin } : {} }));
      expect(response.headers.get('access-control-allow-origin')).toBe('*');
      return (await response.json()) as any;
    };
    expect(await from('https://owner.github.io')).toMatchObject({ server: 'jellyfesh-pro', api: 3, accounts: { sign_up: 'code' }, admin: true, keys: golden.server_key });
    expect(await from('https://evil.example')).toMatchObject({ admin: false });
    expect(await from(null)).not.toHaveProperty('admin');
  });
});
