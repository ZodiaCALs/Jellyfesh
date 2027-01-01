// What only the server on a NAS has (ADR-0058 §1), part by part: who a visitor is by the way in, what
// its http server does with requests that aren't ones, the database's file and its tables, the limits,
// the key's file, the settings and the clean-up's hour.

import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { type IncomingMessage, request } from 'node:http';
import { type AddressInfo, connect } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { nextCleanup } from '../../src/nas/cleanup';
import { Database } from '../../src/nas/d1';
import { type Behind, serve, visitor } from '../../src/nas/http';
import { keyIn } from '../../src/nas/key';
import { ADMIN_LIMIT, APP_LIMIT, Limit } from '../../src/nas/limits';
import { settings } from '../../src/nas/settings';
import { env, MIGRATIONS } from '../home/nas';

let folder: string;
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'jellyfesh-pro-parts-'));
});
afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

describe('who a visitor is', () => {
  const from = (behind: Behind, headers: Record<string, string>, remoteAddress = '172.18.0.3') =>
    visitor({ headers, socket: { remoteAddress } } as unknown as IncomingMessage, behind);

  it('is said by the header of the way in, and by no other', () => {
    const everything = { 'x-forwarded-for': '198.51.100.1, 203.0.113.7', 'cf-connecting-ip': '192.0.2.9', 'cf-ipcountry': 'NZ', 'cf-ipcity': 'Wellington' };
    expect(from('tailscale', everything)).toEqual({ ip: '203.0.113.7', country: null, city: null });
    expect(from('proxy', everything)).toEqual({ ip: '203.0.113.7', country: null, city: null });
    expect(from('cloudflare', everything)).toEqual({ ip: '192.0.2.9', country: 'NZ', city: 'Wellington' });
    expect(from('', everything)).toEqual({ ip: '172.18.0.3', country: null, city: null });
  });

  it('is the connection’s own address when the header isn’t there or is no address', () => {
    for (const behind of ['tailscale', 'proxy', 'cloudflare'] as const) {
      expect(from(behind, {}).ip).toBe('172.18.0.3');
      expect(from(behind, { 'x-forwarded-for': '203.0.113.7, <script>', 'cf-connecting-ip': 'x'.repeat(500) }).ip).toBe('172.18.0.3');
    }
    expect(from('', {}, '::ffff:192.168.1.20').ip).toBe('192.168.1.20');
    expect(from('proxy', { 'x-forwarded-for': '2001:db8::7' }).ip).toBe('2001:db8::7');
  });

  it('has a city in any script, and no country where Cloudflare knows none', () => {
    const city = Buffer.from('São Paulo 聖保羅', 'utf8').toString('latin1');
    expect(from('cloudflare', { 'cf-connecting-ip': '192.0.2.9', 'cf-ipcountry': 'XX', 'cf-ipcity': city })).toEqual({ ip: '192.0.2.9', country: null, city: 'São Paulo 聖保羅' });
  });
});

describe('the http server', () => {
  let heard: { request?: Request & { cf?: object }; body?: string };
  let failed: string[];
  let port: number;
  let close: () => void;
  beforeEach(async () => {
    heard = {};
    failed = [];
    const server = serve(
      async (asked) => {
        heard = { request: asked, body: asked.body ? await asked.clone().text() : '' };
        if (new URL(asked.url).pathname === '/fails') throw new RangeError('something broke');
        return new Response('hello', { status: 201, headers: { 'content-type': 'text/plain', 'x-own': 'yes' } });
      },
      'proxy',
      (what) => failed.push(what),
    );
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    port = (server.address() as AddressInfo).port;
    close = () => (server.close(), server.closeAllConnections());
  });
  afterEach(() => close());

  /** What is answered to `text`, sent as it is. */
  const raw = (text: string) =>
    new Promise<string>((resolve, reject) => {
      let answer = '';
      const socket = connect(port, '127.0.0.1', () => socket.write(text));
      socket.on('data', (part) => (answer += part)).on('end', () => resolve(answer)).on('error', reject);
      setTimeout(() => socket.end(), 300);
    });

  it('hands over the path, the headers, the body and where it came from, and hands back the answer', async () => {
    const answer = await raw('POST /v1/check?x=1 HTTP/1.1\r\nHost: a.example\r\nX-Forwarded-For: 203.0.113.7\r\nCF-Connecting-IP: 192.0.2.1\r\nContent-Type: text/plain\r\nContent-Length: 5\r\nConnection: close\r\n\r\nabcde');
    expect(answer).toMatch(/^HTTP\/1\.1 201 /);
    expect(answer.toLowerCase()).toContain('x-own: yes');
    expect(answer.toLowerCase()).toContain('content-length: 5');
    expect(answer.endsWith('\r\n\r\nhello')).toBe(true);
    const { request: asked, body } = heard;
    expect(new URL(asked!.url).pathname).toBe('/v1/check');
    expect([asked!.method, body, asked!.headers.get('content-type')]).toEqual(['POST', 'abcde', 'text/plain']);
    // The address of the way in replaces what the visitor wrote.
    expect(asked!.headers.get('cf-connecting-ip')).toBe('203.0.113.7');
    expect(asked!.cf).toEqual({ country: undefined, city: undefined });
  });

  it('keeps a path that looks like an address a path', async () => {
    await raw('GET //evil.example/v1/status HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n');
    expect(new URL(heard.request!.url).pathname).toBe('//evil.example/v1/status');
  });

  it('reads no more of a large body than it takes to refuse it, and still answers', async () => {
    const answer = await new Promise<{ status: number; connection: string | undefined }>((resolve, reject) => {
      const sent = request({ host: '127.0.0.1', port, method: 'POST', path: '/' }, (response) => {
        response.resume().on('end', () => resolve({ status: response.statusCode!, connection: response.headers.connection }));
      });
      sent.on('error', reject);
      for (let i = 0; i < 64; i++) sent.write(Buffer.alloc(64 * 1024, 'x'));
      sent.end();
    });
    expect(answer).toEqual({ status: 201, connection: 'close' });
    expect(heard.body!.length).toBeGreaterThan(32 * 1024);
    expect(heard.body!.length).toBeLessThan(512 * 1024);
  });

  it('answers what is no request with 400, and says only what broke, never what was asked', async () => {
    expect(await raw('TRACE / HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n')).toMatch(/^HTTP\/1\.1 400 /);
    expect(await raw('OPTIONS * HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n')).toMatch(/^HTTP\/1\.1 400 /);
    expect(await raw('nonsense\r\n\r\n')).toMatch(/^HTTP\/1\.1 400 /);
    expect(failed).toEqual([]);
    expect(await raw('GET /fails HTTP/1.1\r\nHost: a\r\nX-Forwarded-For: 203.0.113.7\r\nConnection: close\r\n\r\n')).toMatch(/^HTTP\/1\.1 400 /);
    expect(failed).toEqual(['something broke']);
    // A line that breaks in the middle of a body is no failure of the server's.
    await new Promise<void>((resolve) => {
      const socket = connect(port, '127.0.0.1', () => {
        socket.write('POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 100\r\n\r\nabc', () => setTimeout(() => (socket.destroy(), setTimeout(resolve, 50)), 50));
      });
    });
    expect(failed).toHaveLength(1);
    expect(await raw('HEAD / HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n')).toMatch(/content-length: 5\r\n(.*\r\n)*\r\n$/i);
  });
});

describe('the database', () => {
  it('gets every table once, and keeps what is in it from one start to the next', async () => {
    const path = join(folder, 'pro.db');
    const first = new Database(path, MIGRATIONS);
    await first.prepare('INSERT INTO meta (key, value) VALUES (?1, ?2)').bind('kept', 'yes').run();
    first.settle();
    first.close();
    const second = new Database(path, MIGRATIONS);
    expect(await second.prepare('SELECT value FROM meta').first()).toEqual({ value: 'yes' });
    expect((await second.prepare('SELECT name FROM d1_migrations ORDER BY id').all()).results.map((row) => row.name)).toEqual(MIGRATIONS.map((m) => m.name));
    expect(await second.prepare('PRAGMA journal_mode').first()).toEqual({ journal_mode: 'wal' });
    expect(await second.prepare('PRAGMA foreign_keys').first()).toEqual({ foreign_keys: 1 });
    second.close();
  });

  it('brings an older one up to date, and leaves a newer one alone', async () => {
    const path = join(folder, 'pro.db');
    const old = new Database(path, MIGRATIONS.slice(0, 2));
    await old.prepare("INSERT INTO devices (hash, device, state, platform, os, model, app, first_ms, last_ms) VALUES ('h', 'd', 'active', 'linux', '', '', '', 1, 1)").run();
    old.close();
    const now = new Database(path, [...MIGRATIONS, { name: '0009_later.sql', sql: 'CREATE TABLE later (a)' }]);
    expect(await now.prepare('SELECT device FROM devices').first()).toEqual({ device: 'd' });
    expect(await now.prepare('SELECT COUNT(*) AS n FROM accounts').first()).toEqual({ n: 0 });
    now.close();
    expect(() => new Database(path, MIGRATIONS)).toThrow(/a newer version of this server made it \(0009_later\.sql\)/);
  });

  it('takes a migration whole or not at all', () => {
    const path = join(folder, 'pro.db');
    const broken = { name: '0009_broken.sql', sql: 'CREATE TABLE half (a); CREATE TABLE half (a);' };
    expect(() => new Database(path, [...MIGRATIONS, broken])).toThrow();
    new Database(path, [...MIGRATIONS, { ...broken, sql: 'CREATE TABLE half (a);' }]).close();
  });

  it('runs a batch whole or not at all, and is as strict about values as D1', async () => {
    const db = env.DB;
    await db.prepare('DELETE FROM nonces').run();
    const add = (nonce: string) => db.prepare('INSERT INTO nonces (nonce, at_ms) VALUES (?1, ?2)').bind(nonce, 1);
    await expect(db.batch([add('a'), add('b'), add('a')])).rejects.toThrow(/UNIQUE/);
    expect((await db.prepare('SELECT * FROM nonces').all()).results).toEqual([]);
    const [one, none] = await db.batch([add('a'), db.prepare('INSERT INTO nonces (nonce, at_ms) SELECT ?1, 1 WHERE 0').bind('c')]);
    expect([one.meta.changes, none.meta.changes]).toEqual([1, 0]);
    await expect(db.prepare('SELECT ?1 AS a, ?2 AS b').bind(1).first()).rejects.toThrow(/number of values/);
    await expect(db.prepare('SELECT ?1 AS a').bind(1, 2).first()).rejects.toThrow(/number of values/);
    await expect(db.prepare('SELECT ?1 AS a').bind(undefined).first()).rejects.toThrow(/undefined/);
    expect(await db.prepare('SELECT ?1 AS a, ?2 AS b').bind(true, null).first()).toEqual({ a: 1, b: null });
    expect(await db.prepare('SELECT 1 WHERE 0').first()).toBeNull();
  });
});

describe('the limits', () => {
  it('have the numbers Cloudflare has (wrangler.jsonc)', () => {
    const text = readFileSync(new URL('../../wrangler.jsonc', import.meta.url), 'utf8');
    for (const [name, here] of Object.entries({ APP_LIMIT, ADMIN_LIMIT })) {
      const there = new RegExp(`"name": "${name}".*"limit": (\\d+), "period": (\\d+)`).exec(text)!;
      expect({ limit: Number(there[1]), period: Number(there[2]) }, name).toEqual(here);
    }
    expect(text).toContain('"crons": ["23 3 * * *"]');
  });

  it('let so many through in a period, for each address apart, and forget addresses in time', async () => {
    let now = 0;
    const limit = new Limit({ limit: 2, period: 60 }, () => now);
    const ask = async (key: string) => (await limit.limit({ key })).success;
    expect([await ask('a'), await ask('a'), await ask('a'), await ask('b')]).toEqual([true, true, false, true]);
    now = 59_999;
    expect(await ask('a')).toBe(false);
    now = 60_000;
    expect(await ask('a')).toBe(true);
    for (let i = 0; i < 10_000; i++) await ask(`many${i}`);
    now = 200_000;
    await ask('one more');
    expect((limit as any).seen.size).toBe(1);
  });
});

describe('the key', () => {
  it('is made once, readable by the server only, and stays', async () => {
    const path = join(folder, 'server-key');
    const key = await keyIn(path);
    expect(key).toMatch(/^1:[0-9a-f]{64}$/);
    expect(statSync(path).mode & 0o777).toBe(0o600);
    expect(await keyIn(path)).toBe(key);
    expect(await keyIn(join(folder, 'another'))).not.toBe(key);
  });

  it('is not replaced when its file holds something else', async () => {
    const path = join(folder, 'server-key');
    for (const wrong of ['', 'hello', `1:${'0'.repeat(63)}`, `1:${'0'.repeat(64)} x`]) {
      writeFileSync(path, wrong);
      await expect(keyIn(path), wrong).rejects.toThrow(/holds no key of this server/);
      expect(readFileSync(path, 'utf8')).toBe(wrong);
    }
    writeFileSync(path, `7:${'AB'.repeat(32)}\r\n`);
    expect(await keyIn(path)).toBe(`7:${'AB'.repeat(32)}`);
  });
});

describe('the settings', () => {
  const built = { version: '0.2.0', list_url: 'https://raw.example/pro-codes.json', list_keys: `1:${'ab'.repeat(32)}`, admin_origins: 'https://owner.github.io' };

  it('are what was built in, unless the environment says otherwise', () => {
    expect(settings({}, built)).toEqual({ listUrl: built.list_url, listKeys: built.list_keys, adminOrigins: built.admin_origins, behind: '', data: 'data', port: 8787 });
    const set = { LIST_URL: 'https://a.example/list.json', LIST_KEYS: `2:${'cd'.repeat(32)}`, ADMIN_ORIGINS: 'https://a.example, https://b.example', JF_PRO_BEHIND: 'Tailscale', JF_PRO_DATA: '/data', JF_PRO_PORT: '80' };
    expect(settings(set, built)).toEqual({ listUrl: set.LIST_URL, listKeys: set.LIST_KEYS, adminOrigins: set.ADMIN_ORIGINS, behind: 'tailscale', data: '/data', port: 80 });
    // An empty value in a compose file is none.
    expect(settings({ LIST_URL: '', LIST_KEYS: ' ', JF_PRO_BEHIND: '' }, built).listUrl).toBe(built.list_url);
  });

  it('say what to put right', () => {
    const nothing = { ...built, list_url: '', list_keys: '', admin_origins: '' };
    expect(() => settings({}, nothing)).toThrow(/LIST_URL/);
    expect(() => settings({ LIST_URL: 'x' }, built)).toThrow(/LIST_URL/);
    expect(() => settings({ LIST_KEYS: 'ab' }, built)).toThrow(/LIST_KEYS/);
    expect(() => settings({ ADMIN_ORIGINS: 'https://a.example/admin/' }, built)).toThrow(/ADMIN_ORIGINS/);
    expect(() => settings({ JF_PRO_BEHIND: 'funnel' }, built)).toThrow(/JF_PRO_BEHIND/);
    for (const port of ['0', '70000', 'http']) expect(() => settings({ JF_PRO_PORT: port }, built)).toThrow(/JF_PRO_PORT/);
  });
});

describe('the clean-up', () => {
  it('is due at 03:23 UTC, or at once when a night was missed', () => {
    const at = (text: string) => Date.parse(`${text}Z`);
    expect(nextCleanup(at('2027-01-05T02:00'), at('2027-01-04T03:23'))).toBe(at('2027-01-05T03:23'));
    expect(nextCleanup(at('2027-01-05T03:23'), at('2027-01-05T03:23'))).toBe(at('2027-01-06T03:23'));
    expect(nextCleanup(at('2027-01-05T12:00'), at('2027-01-05T10:00'))).toBe(at('2027-01-06T03:23'));
    // Off at night: done in the morning.
    expect(nextCleanup(at('2027-01-06T08:00'), at('2027-01-05T10:00'))).toBe(at('2027-01-06T08:00'));
    expect(nextCleanup(at('2027-01-06T01:00'), at('2027-01-04T08:00'))).toBe(at('2027-01-06T01:00'));
  });
});
