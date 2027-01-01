// Accounts on the Jellyfesh Pro server (ADR-0057), against a local database and a stubbed GitHub:
// the golden vectors, making an account, signing in and out with it, its checks, codes joined to it,
// guessing and filling, what the owner's panel does with accounts, and how long they are kept.
// Names, passwords, devices and addresses are invented; the keys are the golden vectors' TEST keys.

import { env } from 'cloudflare:workers';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import vectors from '../../../tests/contract/pro-accounts.json';
import { DEVICES, rightOf } from '../src/accounts';
import { foldName, lockOf, parsePublicKeys, readName, same, signAccountAnswer, signAnswer, signingKey, verifierOf, verifyAdmin } from '../src/protocol';
import { network } from '../src/records';
import { type AccountPath, accountRequest as readRequest } from '../src/requests';
import { DAY_MS, sweep, utcDay } from '../src/retention';
import {
  accountRequest,
  admin,
  ask,
  askAccount,
  call,
  codeOf,
  type Device,
  fresh,
  type From,
  golden,
  keyOf,
  LAPTOP,
  listFile,
  MAC,
  nextAddress,
  nonce,
  PHONE,
  secretOf,
  type TestEntry,
} from './helpers';

const CODE = '7K3QF9XH2MR4TWZ0CBND';
const OTHER = 'A1B2CD3E4FG5H6JK7M8N';
const MINUTE = 60_000;

type Code = Awaited<ReturnType<typeof codeOf>>;
let code: Code;
let other: Code;
let key: string;

beforeEach(async () => {
  code = await codeOf(CODE);
  other = await codeOf(OTHER);
  key = await keyOf('correct horse');
});

afterEach(() => {
  vi.restoreAllMocks();
});

const shown = ({ hash, proof }: Code) => ({ hash, proof });
const listed = ({ hash, lock }: Code, more: Partial<TestEntry> = {}): TestEntry => ({ hash, lock, ...more });
const device = (n: number): Device => ({ ...PHONE, id: n.toString(16).padStart(32, '0') });

async function signUp(value: 'code' | 'open' | 'off') {
  expect((await admin({ op: 'sign_up', value })).json).toEqual({ ok: true });
}

/** Makes an account on `on`, and returns its id. */
async function make(name: string, on: Device, fields: object = {}, from: From = {}): Promise<string> {
  const answer = await askAccount('make', on, { name, key, ...fields }, from);
  expect(answer.result).toBe('ok');
  return answer.account!.id;
}

/** An account the owner makes. */
async function add(name: string, fields: object = {}): Promise<string> {
  const id = nonce() + nonce();
  expect((await admin({ op: 'account_add', id, name, key, pro: true, devices: 3, ...fields })).json).toEqual({ ok: true });
  return id;
}

/** The launch check of a device that is signed in to an account. */
const check = async (id: string, on: Device, { proof, ...from }: From = {}) => ask('check', { hash: id, proof: proof ?? (await secretOf(on)) }, on, from);
const leave = async (id: string, on: Device, proof?: string) => ask('leave', { hash: id, proof: proof ?? (await secretOf(on)) }, on);

const rows = async (sql: string, ...values: unknown[]) => (await env.DB.prepare(sql).bind(...values).all<any>()).results;
const kinds = async (hash: string) => (await rows('SELECT kind FROM events WHERE hash = ?1 ORDER BY id', hash)).map((e) => e.kind);
/** As if `ms` had gone by since the wrong passwords and the accounts made so far. */
const tryAge = (ms: number) => env.DB.prepare('UPDATE tries SET at_ms = at_ms - ?1').bind(ms).run();

describe('the golden vectors of accounts', () => {
  it('hold for names, verifiers and secrets', async () => {
    for (const { name, kept, folded } of vectors.names) {
      expect(readName(name), name).toBe(kept);
      expect(foldName(name), name).toBe(folded);
    }
    for (const { name, why } of vectors.bad_names) expect(readName(name), why).toBeNull();
    for (const { id, key, verifier } of vectors.verifiers) expect(await verifierOf(id, key)).toBe(verifier);
    for (const { proof, lock } of vectors.secrets) expect(await lockOf(proof)).toBe(lock);
    expect(same('ab', 'ab')).toBe(true);
    expect(same('ab', 'ac') || same('ab', 'abc') || same('', 'a')).toBe(false);
  });

  it('hold for every answer, to the byte, and for the requests', async () => {
    const signing = (await signingKey(`1:${vectors.server_seed}`))!;
    for (const { answer, file } of vectors.answers) expect(await signAccountAnswer(answer as any, signing)).toBe(file);
    for (const { answer, file } of vectors.checks) expect(await signAnswer(answer as any, signing)).toBe(file);
    for (const { path, body } of vectors.requests) {
      const read = readRequest(path as AccountPath, body);
      expect(read, path).toMatchObject({ path, platform: 'macos', app: '0.2.0' });
    }
    const keys = parsePublicKeys(vectors.public_key)!;
    const signed = await verifyAdmin(vectors.admin, keys);
    expect('payload' in signed && signed.payload).toMatchObject({ op: 'account_add', name: 'Mio+Music@Example.COM', pro: true });
  });

  it('are what the server answers the panel: the same fields, no more and no less', async () => {
    await fresh([listed(code)]);
    const made = JSON.parse(vectors.admin_payload);
    expect((await admin({ op: 'account_add', id: made.id, name: made.name, key: made.key, pro: made.pro, pro_until_ms: made.pro_until_ms, devices: made.devices, note: made.note })).json).toEqual({ ok: true });
    const [mio] = vectors.panel.accounts.accounts;
    const { json } = await admin({ op: 'accounts' });
    expect(json).toEqual({ now_ms: expect.any(Number), sign_up: 'code', accounts: [{ ...mio, made_ms: expect.any(Number) }] });
    expect(Object.keys((await admin({ op: 'overview' })).json.accounts).sort()).toEqual(Object.keys(vectors.panel.overview_accounts).sort());
  });
});

describe('making an account', () => {
  it('with a code signs this device in, and keeps neither the password’s key nor the secret', async () => {
    const expires = Date.now() + 90 * DAY_MS;
    await fresh([listed(code, { devices: 2, expires_ms: expires })]);
    const answer = await askAccount('make', MAC, { name: 'Ｔａｒｏ.Yamada', key, code: shown(code) }, { ip: '203.0.113.7' });
    expect(answer).toMatchObject({ result: 'ok', list: null, wait_ms: null, check_at_launch: true });
    expect(answer.account).toEqual({ id: expect.stringMatching(/^[0-9a-f]{64}$/), name: 'Taro.Yamada', pro: true, until_ms: expires, limit: 2, devices: 1, code: true, temporary: false });
    const { id } = answer.account!;
    const [account] = await rows('SELECT * FROM accounts');
    expect(account).toMatchObject({ id, name: 'Taro.Yamada', folded: 'taro.yamada', verifier: await verifierOf(id, key), made_by: 'person', pro: 0, pro_until_ms: null, devices: DEVICES, code: code.hash, temporary: 0, blocked: 0, note: null });
    const [row] = await rows('SELECT * FROM devices');
    expect(row).toMatchObject({ hash: id, device: MAC.id, state: 'active', os: 'macOS 15.2', model: 'Mac14,2', ip: '203.0.113.7', city: 'Wellington', lock: await lockOf(await secretOf(MAC)) });
    const events = await rows('SELECT kind, device, detail, ip FROM events WHERE hash = ?1 ORDER BY id', id);
    expect(events.map((e) => [e.kind, JSON.parse(e.detail)])).toEqual([
      ['account_made', { name: 'Taro.Yamada' }],
      ['code_joined', { code: code.hash }],
      ['sign_in', { platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1' }],
    ]);
    expect(events.every((e) => e.device === MAC.id && e.ip === '203.0.113.7')).toBe(true);
    expect(await rows('SELECT hash, uses, devices FROM daily')).toEqual([{ hash: id, uses: 1, devices: 1 }]);
    const everything = JSON.stringify([...(await rows('SELECT * FROM accounts')), ...(await rows('SELECT * FROM devices')), ...(await rows('SELECT * FROM events')), ...(await rows('SELECT * FROM tries'))]);
    for (const secret of [key, await secretOf(MAC), code.proof, CODE]) expect(everything).not.toContain(secret);
  });

  it('takes a code unless anyone may, and none at all when only the owner makes them', async () => {
    await fresh([listed(code)]);
    expect(await askAccount('make', MAC, { name: 'taro', key })).toMatchObject({ result: 'code_needed', account: null, list: null });
    await signUp('open');
    expect((await askAccount('make', MAC, { name: 'taro', key })).account).toMatchObject({ pro: false, until_ms: null, limit: DEVICES, devices: 1, code: false });
    await signUp('off');
    expect((await askAccount('make', MAC, { name: 'mio', key, code: shown(code) })).result).toBe('closed');
    expect((await askAccount('make', MAC, { name: '??', key })).result).toBe('closed');
    await signUp('code');
    expect((await askAccount('make', MAC, { name: 'mio', key, code: shown(code) })).result).toBe('ok');
  });

  it('refuses a code that is not listed, has expired, was removed, has no lock or isn’t the holder’s, and makes nothing', async () => {
    const [expired, removed, lockless] = await Promise.all(['EEEEEEEEEEEEEEEEEEEE', 'RRRRRRRRRRRRRRRRRRRR', 'NNNNNNNNNNNNNNNNNNNN'].map(codeOf));
    await fresh([listed(code), listed(expired, { expires_ms: Date.now() - 1000 }), listed(removed, { removed: '2026-12-09' }), { hash: lockless.hash }]);
    await signUp('open');
    const wrong = { hash: code.hash, proof: 'ab'.repeat(32) };
    for (const bad of [shown(other), shown(expired), shown(removed), shown(lockless), wrong]) {
      expect((await askAccount('make', MAC, { name: 'taro', key, code: bad })).result).toBe('code_invalid');
    }
    expect(await rows('SELECT 1 FROM accounts UNION SELECT 1 FROM devices UNION SELECT 1 FROM tries')).toEqual([]);
    // A code is joined to one account.
    await make('taro', MAC, { code: shown(code) });
    expect((await askAccount('make', PHONE, { name: 'mio', key, code: shown(code) })).result).toBe('code_taken');
    expect(await rows('SELECT name FROM accounts')).toEqual([{ name: 'taro' }]);
  });

  it('refuses a name that can’t be one, and one that is taken in any form', async () => {
    await fresh();
    await signUp('open');
    for (const { name, why } of vectors.bad_names) expect((await askAccount('make', MAC, { name, key })).result, why).toBe('name');
    await make('José', MAC);
    for (const name of ['José', 'JOSÉ', 'Jose\u0301', 'ｊｏｓé']) expect((await askAccount('make', PHONE, { name, key })).result, name).toBe('taken');
    expect((await askAccount('make', PHONE, { name: 'Jose', key })).result).toBe('ok');
    expect(await rows('SELECT COUNT(*) AS n FROM accounts')).toEqual([{ n: 2 }]);
  });

  it('happens once when two want the same name or the same code at once', async () => {
    await fresh([listed(code)]);
    await signUp('open');
    const names = await Promise.all([askAccount('make', MAC, { name: 'taro', key }), askAccount('make', PHONE, { name: 'TARO', key })]);
    expect(names.map((a) => a.result).sort()).toEqual(['ok', 'taken']);
    const codes = await Promise.all([askAccount('make', MAC, { name: 'mio', key, code: shown(code) }), askAccount('make', PHONE, { name: 'rin', key, code: shown(code) })]);
    expect(codes.map((a) => a.result).sort()).toEqual(['code_taken', 'ok']);
  });
});

describe('against filling', () => {
  it('lets one address make 5 accounts a day, and an IPv6 network is one address', async () => {
    await fresh([listed(code)]);
    await signUp('open');
    const from = (n: number) => ({ ip: n % 2 ? '2001:db8:1:2::7' : '2001:db8:1:2:aaaa:bbbb:cccc:dddd' });
    for (let i = 0; i < 5; i++) await make(`person${i}`, device(i), {}, from(i));
    const refused = await askAccount('make', MAC, { name: 'person5', key }, from(5));
    expect(refused).toMatchObject({ result: 'wait', account: null });
    expect(refused.wait_ms).toBeGreaterThan(DAY_MS - MINUTE);
    expect(refused.wait_ms).toBeLessThanOrEqual(DAY_MS);
    // With a code too, and it doesn't say whether a name is taken any more.
    expect((await askAccount('make', MAC, { name: 'person5', key, code: shown(code) }, from(5))).result).toBe('wait');
    expect((await askAccount('make', MAC, { name: 'person0', key }, from(5))).result).toBe('wait');
    expect((await askAccount('make', MAC, { name: 'person5', key }, { ip: '2001:db8:1:3::7' })).result).toBe('ok');
    // A day later there is room again.
    await tryAge(DAY_MS);
    expect((await askAccount('make', MAC, { name: 'person6', key }, from(6))).result).toBe('ok');
  });

  it('keeps at most 1,000 accounts that have neither Pro nor a code', async () => {
    await fresh([listed(code)]);
    await signUp('open');
    const row = env.DB.prepare("INSERT INTO accounts (id, name, folded, verifier, made_by, pro, devices, made_ms) VALUES (?1, ?1, ?1, 'v', 'person', ?2, 3, 1)");
    for (let i = 0; i < 1000; i += 100) await env.DB.batch(Array.from({ length: 100 }, (_, n) => row.bind(`waiting${i + n}`, 0)));
    expect((await askAccount('make', MAC, { name: 'taro', key })).result).toBe('full');
    expect((await askAccount('make', MAC, { name: 'taro', key, code: shown(code) })).result).toBe('ok');
    // One that gets Pro makes room.
    await env.DB.prepare("UPDATE accounts SET pro = 1 WHERE id = 'waiting7'").run();
    expect((await askAccount('make', PHONE, { name: 'mio', key })).result).toBe('ok');
    expect((await askAccount('make', LAPTOP, { name: 'rin', key })).result).toBe('full');
  });

  it('counts addresses as networks', () => {
    expect(network('203.0.113.7')).toBe('203.0.113.7');
    expect(network('::ffff:203.0.113.7')).toBe('203.0.113.7');
    expect(network('2001:0DB8:0000:0042::1')).toBe('2001:db8:0:42::/64');
    expect(network('2001:db8:0:42:1:2:3:4')).toBe('2001:db8:0:42::/64');
    expect(network('2001:db8::1')).toBe('2001:db8:0:0::/64');
    expect(network('fe80::1%eth0')).toBe('fe80:0:0:0::/64');
    expect(network('::1')).toBe('0:0:0:0::/64');
    expect(network('')).toBe('');
  });
});

describe('signing in', () => {
  it('takes the name in any form and its password, and says what the account has', async () => {
    await fresh();
    const id = await add('Mio+Music@Example.COM', { pro_until_ms: 1_900_000_000_000, devices: 2 });
    const answer = await askAccount('sign-in', MAC, { name: 'ＭＩＯ+music@example.com', key });
    expect(answer).toMatchObject({ result: 'ok', list: null, wait_ms: null });
    expect(answer.account).toEqual({ id, name: 'Mio+Music@Example.COM', pro: true, until_ms: 1_900_000_000_000, limit: 2, devices: 1, code: false, temporary: true });
    expect(await kinds(id)).toEqual(['account_added', 'pro_on', 'sign_in']);
    expect(await check(id, MAC)).toMatchObject({ verdict: 'active', devices: 1, limit: 2, expires_ms: 1_900_000_000_000 });
  });

  it('says the same of a wrong name and a wrong password, after the same work', async () => {
    await fresh();
    await add('taro');
    const work = async (fields: object) => {
      const statements: string[] = [];
      const hashes = vi.spyOn(crypto.subtle, 'digest');
      const before = hashes.mock.calls.length;
      const prepare = env.DB.prepare.bind(env.DB);
      const spy = vi.spyOn(env.DB, 'prepare').mockImplementation((sql: string) => {
        statements.push(sql);
        return prepare(sql);
      });
      const { at_ms: _, nonce: __, ...answer } = await askAccount('sign-in', MAC, fields as any);
      spy.mockRestore();
      return { answer, statements, hashes: hashes.mock.calls.length - before };
    };
    await work({ name: 'taro', key }); // The first request reads the list.
    const wrongPassword = await work({ name: 'taro', key: await keyOf('wrong') });
    const wrongName = await work({ name: 'hanako', key });
    expect(wrongPassword.answer).toMatchObject({ result: 'wrong', account: null, list: null });
    expect(wrongPassword.statements.length).toBeGreaterThan(1);
    expect(wrongName).toEqual(wrongPassword);
    // A name that can't be one is no special case.
    expect((await askAccount('sign-in', MAC, { name: 'no spaces here', key })).result).toBe('wrong');
  });

  it('stays within the limit, lists the devices, and takes the place of one of them', async () => {
    await fresh();
    const id = await add('taro', { devices: 2 });
    await askAccount('sign-in', MAC, { name: 'taro', key });
    await env.DB.prepare('UPDATE devices SET first_ms = first_ms - ?1, last_ms = last_ms - ?1').bind(3 * DAY_MS).run();
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    const full = await askAccount('sign-in', LAPTOP, { name: 'taro', key });
    expect(full).toMatchObject({ result: 'limit', account: { id, devices: 2, limit: 2 } });
    expect(full.list).toEqual([
      { device: PHONE.id, platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1', first_ms: expect.any(Number), last_ms: expect.any(Number) },
      { device: MAC.id, platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1', first_ms: expect.any(Number), last_ms: expect.any(Number) },
    ]);
    expect((await check(id, LAPTOP)).verdict).toBe('unknown');
    // The refusal is an event once an hour, and the panel sees the device that was kept out.
    await askAccount('sign-in', LAPTOP, { name: 'taro', key });
    expect((await kinds(id)).filter((kind) => kind === 'limit')).toHaveLength(1);
    expect((await admin({ op: 'sessions' })).json.refused).toEqual([expect.objectContaining({ hash: id, device: LAPTOP.id })]);
    const instead = await askAccount('sign-in', LAPTOP, { name: 'taro', key, instead_of: MAC.id });
    expect(instead).toMatchObject({ result: 'ok', account: { devices: 2 } });
    expect((await check(id, MAC)).verdict).toBe('signed_out');
    expect((await check(id, PHONE)).verdict).toBe('active');
    const [out] = await rows("SELECT device, detail FROM events WHERE kind = 'sign_out'");
    expect([out.device, JSON.parse(out.detail)]).toEqual([MAC.id, { platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1', by: 'person' }]);
    // A device the account isn't signed in on makes no room.
    expect((await askAccount('sign-in', MAC, { name: 'taro', key, instead_of: 'ee'.repeat(16) })).result).toBe('limit');
  });

  it('lets only one of two devices take the last place', async () => {
    await fresh();
    await add('taro', { devices: 1 });
    const answers = await Promise.all([askAccount('sign-in', MAC, { name: 'taro', key }), askAccount('sign-in', PHONE, { name: 'taro', key })]);
    expect(answers.map((a) => a.result).sort()).toEqual(['limit', 'ok']);
    expect(await rows("SELECT COUNT(*) AS n FROM devices WHERE state = 'active'")).toEqual([{ n: 1 }]);
  });

  it('again on a device that is signed in keeps its place under a lower limit, with its new secret', async () => {
    await fresh();
    const id = await add('taro', { devices: 2 });
    await askAccount('sign-in', MAC, { name: 'taro', key });
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    await admin({ op: 'account_set', id, devices: 1 });
    const proof = 'c5'.repeat(32);
    expect(await askAccount('sign-in', MAC, { name: 'taro', key }, { proof })).toMatchObject({ result: 'ok', account: { devices: 2, limit: 1 } });
    expect((await check(id, MAC)).verdict).toBe('unknown');
    expect((await check(id, MAC, { proof })).verdict).toBe('active');
    expect((await kinds(id)).filter((kind) => kind === 'sign_in')).toHaveLength(2);
  });

  it('tells of a block only after the right password', async () => {
    await fresh();
    const id = await add('taro');
    await askAccount('sign-in', MAC, { name: 'taro', key });
    await admin({ op: 'account_set', id, blocked: true });
    expect((await askAccount('sign-in', PHONE, { name: 'taro', key: await keyOf('wrong') })).result).toBe('wrong');
    expect(await askAccount('sign-in', PHONE, { name: 'taro', key })).toMatchObject({ result: 'blocked', account: null });
    expect((await check(id, MAC)).verdict).toBe('signed_out');
    expect((await askAccount('devices', MAC, { hash: id })).result).toBe('signed_out');
  });
});

describe('against guessing', () => {
  // The rate limit counts all of this file's requests: each test has addresses of its own.
  let here: string;
  let there: string;
  beforeEach(() => {
    here = nextAddress();
    there = nextAddress();
  });

  const wrongly = async (name: string, ip: string) => (await askAccount('sign-in', MAC, { name, key: await keyOf('a guess') }, { ip })).result;
  /** `n` wrong tries `ago`, straight into the database. */
  async function tried(n: number, name: string, ip: (i: number) => string, ago = 0) {
    // The server counts a name under a hash of its own: learn it from one try.
    await wrongly(name, nextAddress());
    const [{ id, name: hashed }] = await rows('SELECT id, name FROM tries ORDER BY id DESC LIMIT 1');
    await env.DB.prepare('DELETE FROM tries WHERE id = ?1').bind(id).run();
    const row = env.DB.prepare("INSERT INTO tries (at_ms, kind, name, address) VALUES (?1, 'password', ?2, ?3)");
    await env.DB.batch(Array.from({ length: n }, (_, i) => row.bind(Date.now() - ago - i, hashed, ip(i))));
  }

  it('lets 10 wrong passwords for a name through from one address in 15 minutes, whether there is such a name or not', async () => {
    await fresh();
    await add('taro');
    for (const name of ['taro', 'nobody']) {
      const ip = name === 'taro' ? here : there;
      for (let i = 0; i < 10; i++) expect(await wrongly(name, ip)).toBe('wrong');
      const waits = await askAccount('sign-in', MAC, { name: name.toUpperCase(), key }, { ip });
      // Not even the right password is looked at now.
      expect(waits).toMatchObject({ result: 'wait', account: null, list: null });
      expect(waits.wait_ms).toBeGreaterThan(14 * MINUTE);
      expect(waits.wait_ms).toBeLessThanOrEqual(15 * MINUTE);
    }
    // Asking while it waits doesn't make it longer; elsewhere the person gets in; here, later.
    expect(await rows('SELECT COUNT(*) AS n FROM tries')).toEqual([{ n: 20 }]);
    expect((await askAccount('sign-in', MAC, { name: 'taro', key })).result).toBe('ok');
    await tryAge(10 * MINUTE);
    const later = await askAccount('sign-in', PHONE, { name: 'taro', key }, { ip: here });
    expect(later.result).toBe('wait');
    expect(later.wait_ms).toBeLessThanOrEqual(5 * MINUTE);
    await tryAge(5 * MINUTE);
    expect((await askAccount('sign-in', PHONE, { name: 'taro', key }, { ip: here })).result).toBe('ok');
  });

  it('lets 30 through from one address, whatever the names', async () => {
    await fresh();
    await add('taro');
    for (const name of ['mio', 'rin', 'ken']) await tried(9, name, () => here);
    for (let i = 0; i < 3; i++) expect(await wrongly(`name${i}`, here)).toBe('wrong');
    expect((await askAccount('sign-in', MAC, { name: 'taro', key }, { ip: here })).result).toBe('wait');
    expect((await askAccount('sign-in', MAC, { name: 'taro', key }, { ip: there })).result).toBe('ok');
  });

  it('lets 50 through for a name, wherever they come from', async () => {
    await fresh();
    await add('taro');
    await add('mio');
    await tried(49, 'taro', (i) => `198.51.100.${i + 1}`);
    expect(await wrongly('taro', here)).toBe('wrong');
    expect((await askAccount('sign-in', MAC, { name: 'taro', key }, { ip: there })).result).toBe('wait');
    expect((await askAccount('sign-in', MAC, { name: 'mio', key }, { ip: there })).result).toBe('ok');
  });

  it('counts many at once as one after another, and a right password not at all', async () => {
    await fresh();
    const id = await add('taro', { devices: null });
    const atOnce = await Promise.all(Array.from({ length: 16 }, () => wrongly('taro', here)));
    expect(atOnce.filter((result) => result === 'wrong')).toHaveLength(10);
    expect(atOnce.filter((result) => result === 'wait')).toHaveLength(6);
    for (let i = 0; i < 12; i++) expect((await askAccount('sign-in', device(i), { name: 'taro', key }, { ip: there })).result).toBe('ok');
    expect(await rows('SELECT COUNT(*) AS n FROM tries')).toEqual([{ n: 10 }]);
    // The password asked for before a change or a deletion is counted with them.
    await env.DB.prepare('DELETE FROM tries').run();
    const ip = nextAddress();
    const wrong = { hash: id, key: await keyOf('a guess') };
    for (let i = 0; i < 5; i++) {
      expect((await askAccount('password', device(1), { ...wrong, new_key: key }, { ip })).result).toBe('wrong');
      expect((await askAccount('delete', device(1), wrong, { ip })).result).toBe('wrong');
    }
    expect((await askAccount('delete', device(1), { hash: id, key }, { ip })).result).toBe('wait');
    expect((await askAccount('sign-in', device(1), { name: 'taro', key }, { ip })).result).toBe('wait');
  });

  it('keeps no name that was tried, and says nothing in the log', async () => {
    await fresh();
    const said = (['log', 'info', 'warn', 'error', 'debug'] as const).map((level) => vi.spyOn(console, level));
    await wrongly('my-password-by-mistake', here);
    await add('taro');
    await askAccount('sign-in', MAC, { name: 'taro', key });
    expect(JSON.stringify(await rows('SELECT * FROM tries'))).not.toContain('mistake');
    for (const spy of said) expect(spy).not.toHaveBeenCalled();
  });
});

describe('the launch check and signing out of an account', () => {
  it('turns Pro on and off as the owner does, without signing in again', async () => {
    await fresh();
    await signUp('open');
    const id = await make('taro', MAC);
    expect(await check(id, MAC)).toMatchObject({ verdict: 'no_pro', devices: 1, limit: DEVICES, expires_ms: null });
    await admin({ op: 'account_set', id, pro: true });
    expect(await check(id, MAC)).toMatchObject({ verdict: 'active', expires_ms: null });
    const ended = Date.now() - 1000;
    await admin({ op: 'account_set', id, pro_until_ms: ended });
    expect(await check(id, MAC)).toMatchObject({ verdict: 'expired', expires_ms: ended });
    expect((await askAccount('sign-in', PHONE, { name: 'taro', key })).account).toMatchObject({ pro: false, until_ms: ended });
    await admin({ op: 'account_set', id, pro: false });
    expect(await check(id, MAC)).toMatchObject({ verdict: 'no_pro', expires_ms: null });
  });

  it('records the use as a code’s, whatever the verdict', async () => {
    await fresh();
    await signUp('open');
    const id = await make('taro', MAC);
    await env.DB.batch([
      env.DB.prepare('UPDATE devices SET last_ms = last_ms - ?1').bind(DAY_MS),
      env.DB.prepare('UPDATE accounts SET last_ms = last_ms - ?1').bind(DAY_MS),
      env.DB.prepare('UPDATE daily SET day = ?1').bind(utcDay(Date.now() - DAY_MS)),
    ]);
    await check(id, { ...MAC, os: 'macOS 15.3' }, { ip: '203.0.113.50', city: 'Auckland' });
    await check(id, { ...MAC, os: 'macOS 15.3' }, { ip: '203.0.113.50', city: 'Auckland' });
    const [row] = await rows('SELECT os, ip, city, lock, last_ms FROM devices');
    expect(row).toMatchObject({ os: 'macOS 15.3', ip: '203.0.113.50', city: 'Auckland', lock: await lockOf(await secretOf(MAC)) });
    expect(Date.now() - row.last_ms).toBeLessThan(MINUTE);
    expect(Date.now() - (await rows('SELECT last_ms FROM accounts'))[0].last_ms).toBeLessThan(MINUTE);
    expect((await admin({ op: 'activity', hash: id, days: 7 })).json.days).toEqual([
      { day: utcDay(Date.now() - DAY_MS), platform: 'macos', uses: 1, devices: 1 },
      { day: utcDay(Date.now()), platform: 'macos', uses: 2, devices: 1 },
    ]);
  });

  it('knows a device by its secret, and tells others nothing', async () => {
    await fresh();
    const id = await add('taro');
    await askAccount('sign-in', MAC, { name: 'taro', key });
    const nothing = { devices: 0, limit: null, expires_ms: null };
    expect(await check(id, MAC, { proof: 'ab'.repeat(32) })).toMatchObject({ verdict: 'unknown', ...nothing });
    expect(await check(id, PHONE)).toMatchObject({ verdict: 'unknown', ...nothing });
    expect(await leave(id, MAC, 'ab'.repeat(32))).toMatchObject({ verdict: 'not_listed', ...nothing });
    for (const path of ['devices', 'sign-out', 'code', 'password', 'delete'] as const) {
      const fields = { devices: {}, 'sign-out': { others: true }, code: { code: shown(code) }, password: { key, new_key: key }, delete: { key } }[path];
      expect(await askAccount(path, MAC, { hash: id, ...fields }, { proof: 'ab'.repeat(32) }), path).toMatchObject({ result: 'signed_out', account: null, list: null });
      expect(await askAccount(path, PHONE, { hash: id, ...fields }), path).toMatchObject({ result: 'signed_out', account: null, list: null });
    }
    expect((await check(id, MAC)).verdict).toBe('active');
    // An id is no code: it can't be activated, and an unknown one is not listed.
    expect((await ask('activate', { hash: id, proof: await secretOf(MAC) }, MAC)).verdict).toBe('not_listed');
    expect((await check('ab'.repeat(32), MAC)).verdict).toBe('not_listed');
  });

  it('frees the place when a device signs out', async () => {
    await fresh();
    const id = await add('taro', { devices: 1 });
    await askAccount('sign-in', MAC, { name: 'taro', key });
    expect(await leave(id, MAC)).toMatchObject({ verdict: 'left', devices: 0, limit: 1 });
    expect((await check(id, MAC)).verdict).toBe('signed_out');
    expect(await leave(id, MAC)).toMatchObject({ verdict: 'left', devices: 0, limit: null });
    expect((await kinds(id)).filter((kind) => kind === 'left')).toHaveLength(1);
    expect((await askAccount('sign-in', PHONE, { name: 'taro', key })).result).toBe('ok');
  });
});

describe('what a person does with their account', () => {
  it('lists its devices and signs out one or all others', async () => {
    await fresh();
    const id = await add('taro', { devices: null });
    for (const on of [MAC, PHONE, LAPTOP]) await askAccount('sign-in', on, { name: 'taro', key });
    await env.DB.prepare('UPDATE devices SET last_ms = last_ms - 5000 WHERE device = ?1').bind(LAPTOP.id).run();
    await env.DB.prepare('UPDATE devices SET last_ms = last_ms - 9000 WHERE device = ?1').bind(MAC.id).run();
    const all = await askAccount('devices', MAC, { hash: id });
    expect(all).toMatchObject({ result: 'ok', account: { devices: 3, limit: null } });
    expect(all.list!.map((d) => d.device)).toEqual([PHONE.id, LAPTOP.id, MAC.id]);
    const one = await askAccount('sign-out', MAC, { hash: id, other: PHONE.id });
    expect(one).toMatchObject({ result: 'ok', account: { devices: 2 } });
    expect(one.list!.map((d) => d.device)).toEqual([LAPTOP.id, MAC.id]);
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    const rest = await askAccount('sign-out', MAC, { hash: id, others: true });
    expect(rest.list!.map((d) => d.device)).toEqual([MAC.id]);
    expect((await check(id, PHONE)).verdict).toBe('signed_out');
    expect((await check(id, MAC)).verdict).toBe('active');
  });

  it('lists at most 100 devices and still says how many there are', async () => {
    await fresh();
    const id = await add('taro', { devices: null });
    const row = env.DB.prepare("INSERT INTO devices (hash, device, state, platform, os, model, app, first_ms, last_ms, lock) VALUES (?1, ?2, 'active', 'linux', 'Linux', '', '0.2.0', 1, 1, 'x')");
    await env.DB.batch(Array.from({ length: 100 }, (_, i) => row.bind(id, device(i).id)));
    await askAccount('sign-in', MAC, { name: 'taro', key });
    const all = await askAccount('devices', MAC, { hash: id });
    expect(all.list).toHaveLength(100);
    expect(all.list![0].device).toBe(MAC.id);
    expect(all.account!.devices).toBe(101);
  });

  it('changes the password with the old one, keeps the devices, and the owner’s password is gone', async () => {
    await fresh();
    const id = await add('taro');
    await askAccount('sign-in', MAC, { name: 'taro', key });
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    const new_key = await keyOf('battery staple');
    expect((await askAccount('password', MAC, { hash: id, key: await keyOf('wrong'), new_key })).result).toBe('wrong');
    expect(await askAccount('password', MAC, { hash: id, key, new_key })).toMatchObject({ result: 'ok', account: { temporary: false, devices: 2 }, list: null });
    expect((await check(id, PHONE)).verdict).toBe('active');
    expect((await askAccount('sign-in', LAPTOP, { name: 'taro', key })).result).toBe('wrong');
    expect(await askAccount('sign-in', LAPTOP, { name: 'taro', key: new_key })).toMatchObject({ result: 'ok', account: { temporary: false } });
    const [event] = (await admin({ op: 'history', hash: id })).json.events.filter((e: any) => e.kind === 'password');
    expect(event).toMatchObject({ device: MAC.id, detail: { by: 'person' } });
  });

  it('deletes the account with everything about it, and frees its name and its code', async () => {
    await fresh([listed(code)]);
    const id = await make('taro', MAC, { code: shown(code) });
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    await askAccount('sign-in', PHONE, { name: 'taro', key: await keyOf('wrong') });
    expect((await askAccount('delete', MAC, { hash: id, key: await keyOf('wrong') })).result).toBe('wrong');
    expect(await askAccount('delete', MAC, { hash: id, key })).toMatchObject({ result: 'ok', account: null, list: null });
    for (const table of ['accounts', 'devices', 'events', 'daily']) expect(await rows(`SELECT * FROM ${table}`), table).toEqual([]);
    expect(await rows("SELECT * FROM tries WHERE kind = 'password'")).toEqual([]);
    expect((await check(id, PHONE)).verdict).toBe('not_listed');
    expect((await askAccount('sign-in', MAC, { name: 'taro', key })).result).toBe('wrong');
    await make('Taro', MAC, { code: shown(code) });
  });
});

describe('a code joined to an account', () => {
  it('counts its own devices and the account’s within its limit, each device once', async () => {
    await fresh([listed(code, { devices: 3 })]);
    for (const on of [MAC, PHONE, LAPTOP]) expect((await ask('activate', code, on)).verdict).toBe('active');
    // The Mac has one of the three places already: making the account takes no fourth.
    const made = await askAccount('make', MAC, { name: 'taro', key, code: shown(code) });
    expect(made).toMatchObject({ result: 'ok', account: { devices: 3, limit: 3, code: true } });
    const { id } = made.account!;
    // Nor does letting go of the code there free one.
    await ask('leave', code, MAC);
    expect(await ask('check', code, PHONE)).toMatchObject({ verdict: 'active', devices: 3, limit: 3 });
    const fourth = { ...LAPTOP, id: 'd'.repeat(32) };
    expect((await ask('activate', code, fourth)).verdict).toBe('limit');
    const full = await askAccount('sign-in', fourth, { name: 'taro', key });
    expect(full).toMatchObject({ result: 'limit', account: { devices: 3, limit: 3 } });
    expect(new Set(full.list!.map((d) => d.device))).toEqual(new Set([MAC.id, PHONE.id, LAPTOP.id]));
    // A device that only entered the code gives its place up as well as one of the account's.
    expect((await askAccount('sign-in', fourth, { name: 'taro', key, instead_of: PHONE.id })).result).toBe('ok');
    expect((await ask('check', code, PHONE)).verdict).toBe('signed_out');
    const rest = await askAccount('sign-out', fourth, { hash: id, others: true });
    expect(rest.list!.map((d) => d.device)).toEqual([fourth.id]);
    expect((await ask('check', code, LAPTOP)).verdict).toBe('signed_out');
    expect((await check(id, MAC)).verdict).toBe('signed_out');
  });

  it('whose places are taken still makes the account: this device then signs in instead of another', async () => {
    await fresh([listed(code, { devices: 1 })]);
    await ask('activate', code, PHONE);
    const made = await askAccount('make', MAC, { name: 'taro', key, code: shown(code) });
    expect(made).toMatchObject({ result: 'limit', account: { name: 'taro', devices: 1, limit: 1, pro: true }, list: [{ device: PHONE.id }] });
    expect((await check(made.account!.id, MAC)).verdict).toBe('unknown');
    expect((await askAccount('make', MAC, { name: 'taro', key, code: shown(code) })).result).toBe('code_taken');
    expect((await askAccount('sign-in', MAC, { name: 'taro', key, instead_of: PHONE.id })).result).toBe('ok');
    expect((await check(made.account!.id, MAC)).verdict).toBe('active');
  });

  it('holds for the account: its expiry, its removal and its limit', async () => {
    const expires = Date.now() + DAY_MS;
    await fresh([listed(code, { devices: 2, expires_ms: expires })]);
    const id = await make('taro', MAC, { code: shown(code) });
    const relist = async (entries: TestEntry[], version: number) => {
      const { forgetCaches } = await import('../src/index');
      const { github } = await import('./helpers');
      forgetCaches();
      github.text = await listFile(entries, { updated_ms: Date.now() + version, version });
    };
    expect(await check(id, MAC)).toMatchObject({ verdict: 'active', expires_ms: expires, limit: 2 });
    const ended = Date.now() - 1000;
    await relist([listed(code, { devices: 5, expires_ms: ended })], 2);
    expect(await check(id, MAC)).toMatchObject({ verdict: 'expired', expires_ms: ended, limit: 5 });
    await relist([listed(code, { removed: '2027-01-02' })], 3);
    expect(await check(id, MAC)).toMatchObject({ verdict: 'no_pro', expires_ms: null, limit: DEVICES });
    await relist([listed(code)], 4);
    expect(await check(id, MAC)).toMatchObject({ verdict: 'active', expires_ms: null, limit: null });
  });

  it('is joined by entering it, in place of the one before, and by signing in with it while there is no Pro', async () => {
    await fresh([listed(code), listed(other, { devices: 4 })]);
    await signUp('open');
    const id = await make('taro', MAC);
    expect((await askAccount('code', MAC, { hash: id, code: { hash: code.hash, proof: 'ab'.repeat(32) } })).result).toBe('code_invalid');
    expect(await askAccount('code', MAC, { hash: id, code: shown(code) })).toMatchObject({ result: 'ok', account: { pro: true, code: true, limit: null } });
    expect(await askAccount('code', MAC, { hash: id, code: shown(code) })).toMatchObject({ result: 'ok' });
    expect((await kinds(id)).filter((kind) => kind === 'code_joined')).toHaveLength(1);
    // Mio signs in with the same code: it is taken, and she is signed in all the same.
    const mio = await make('mio', PHONE);
    expect((await askAccount('code', PHONE, { hash: mio, code: shown(code) })).result).toBe('code_taken');
    expect(await askAccount('sign-in', LAPTOP, { name: 'mio', key, code: shown(code) })).toMatchObject({ result: 'ok', account: { pro: false, code: false } });
    expect(await askAccount('sign-in', LAPTOP, { name: 'mio', key, code: { hash: other.hash, proof: 'ab'.repeat(32) } })).toMatchObject({ result: 'ok', account: { pro: false } });
    expect(await askAccount('sign-in', LAPTOP, { name: 'mio', key, code: shown(other) })).toMatchObject({ result: 'ok', account: { pro: true, code: true, limit: 4 } });
    // Taro has Pro: what he signs in with is left alone, and entering another code frees the first.
    const third = await codeOf('CCCCCCCCCCCCCCCCCCCC');
    await admin({ op: 'account_forget', id: mio });
    expect(await askAccount('sign-in', PHONE, { name: 'taro', key, code: shown(other) })).toMatchObject({ result: 'ok', account: { limit: null } });
    expect((await rows('SELECT code FROM accounts'))[0].code).toBe(code.hash);
    expect((await askAccount('code', MAC, { hash: id, code: shown(third) })).result).toBe('code_invalid');
    expect(await askAccount('code', MAC, { hash: id, code: shown(other) })).toMatchObject({ result: 'ok', account: { limit: 4 } });
    expect((await askAccount('make', LAPTOP, { name: 'rin', key, code: shown(code) })).result).toBe('ok');
  });

  it('and what the owner gave: the account has the better of each', async () => {
    const now = Date.now();
    const id = 'ab'.repeat(32);
    const list = (entry: object | null) => ({ entries: new Map(entry ? [[code.hash, { lock: code.lock, expires_ms: null, devices: null, removed: false, ...entry }]] : []) }) as any;
    const right = (given: object, entry: object | null) => {
      const { places: _, ...rest } = rightOf({ id, pro: 0, pro_until_ms: null, devices: 3, code: code.hash, ...given }, list(entry), now);
      return rest;
    };
    const day = (n: number) => now + n * DAY_MS;
    expect(right({}, null)).toEqual({ pro: false, until_ms: null, limit: 3, code: false });
    expect(right({ pro: 1 }, null)).toEqual({ pro: true, until_ms: null, limit: 3, code: false });
    expect(right({}, { devices: 5, expires_ms: day(2) })).toEqual({ pro: true, until_ms: day(2), limit: 5, code: true });
    expect(right({ pro: 1, pro_until_ms: day(9) }, { devices: 5, expires_ms: day(2) })).toEqual({ pro: true, until_ms: day(9), limit: 5, code: false });
    expect(right({ pro: 1, pro_until_ms: day(1), devices: 8 }, { devices: 5 })).toEqual({ pro: true, until_ms: null, limit: 8, code: false });
    expect(right({ pro: 1, devices: null }, { devices: 5 })).toEqual({ pro: true, until_ms: null, limit: null, code: false });
    // One of them over: the other holds alone. Both over: the later end is when it ended.
    expect(right({ pro: 1, pro_until_ms: day(-1), devices: 8 }, { devices: 5, expires_ms: day(3) })).toEqual({ pro: true, until_ms: day(3), limit: 5, code: true });
    expect(right({ pro: 1, pro_until_ms: day(-1) }, { devices: 1, expires_ms: day(-3) })).toEqual({ pro: false, until_ms: day(-1), limit: 3, code: false });
    expect(right({}, { expires_ms: now, devices: 2 })).toEqual({ pro: false, until_ms: now, limit: 2, code: true });
    expect(right({}, { removed: true })).toEqual({ pro: false, until_ms: null, limit: 3, code: false });
  });
});

describe('the owner’s panel', () => {
  it('makes accounts, and refuses names and values that can’t be', async () => {
    await fresh();
    const id = nonce() + nonce();
    const good = { op: 'account_add', id, name: '山田太郎', key, pro: true, pro_until_ms: null, devices: 3, note: 'c2VhbGVk' };
    expect(await admin(good)).toMatchObject({ status: 200, json: { ok: true } });
    // The same request again, its answer lost on the way: done already.
    expect(await admin(good)).toMatchObject({ status: 200, json: { ok: true } });
    expect(await rows('SELECT COUNT(*) AS n FROM accounts')).toEqual([{ n: 1 }]);
    expect(await admin({ ...good, id: nonce() + nonce() })).toMatchObject({ status: 409, json: { error: 'taken' } });
    expect(await admin({ ...good, key: await keyOf('another') })).toMatchObject({ status: 409, json: { error: 'taken' } });
    expect(await admin({ ...good, id: nonce() + nonce(), name: 'a b' })).toMatchObject({ status: 400, json: { error: 'name' } });
    const other = { ...good, id: nonce() + nonce(), name: 'mio' };
    for (const bad of [{ id: 'x' }, { key: 'x' }, { name: 7 }, { pro: 1 }, { pro_until_ms: '2027' }, { pro: false, pro_until_ms: 5 }, { devices: 0 }, { devices: 1001 }, { devices: 1.5 }, { note: 7 }, { note: 'x'.repeat(4097) }]) {
      expect(await admin({ ...other, ...bad }), JSON.stringify(bad)).toMatchObject({ status: 400, json: { error: 'bad-request' } });
    }
    expect((await admin({ op: 'history', hash: id })).json.events.map((e: any) => [e.kind, e.detail])).toEqual([
      ['pro_on', { to: null }],
      ['account_added', { name: '山田太郎' }],
    ]);
    // No limit is only what the owner says it is.
    const limits = async (fields: object) => {
      const added = nonce() + nonce();
      await admin({ op: 'account_add', id: added, name: `name${added}`.slice(0, 40), key, ...fields });
      return (await rows('SELECT devices, pro FROM accounts WHERE id = ?1', added))[0];
    };
    expect(await limits({})).toEqual({ devices: DEVICES, pro: 0 });
    expect(await limits({ devices: null })).toEqual({ devices: null, pro: 0 });
  });

  it('lists every account with what the owner gave it, its devices and its last use', async () => {
    await fresh([listed(code)]);
    const mio = await add('mio', { pro: false, devices: null });
    await env.DB.prepare('UPDATE accounts SET made_ms = made_ms - 5000').run();
    const taro = await make('taro', MAC, { code: shown(code) });
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    await leave(taro, MAC);
    await env.DB.prepare('UPDATE accounts SET last_ms = 5 WHERE id = ?1').bind(taro).run();
    const { json } = await admin({ op: 'accounts' });
    const [{ last_ms }] = await rows('SELECT MAX(last_ms) AS last_ms FROM devices');
    expect(json.accounts).toEqual([
      { id: taro, name: 'taro', made_by: 'person', pro: false, pro_until_ms: null, devices: DEVICES, code: code.hash, temporary: false, blocked: false, note: null, made_ms: expect.any(Number), last_ms, active: 1, signed_out: 1 },
      { id: mio, name: 'mio', made_by: 'owner', pro: false, pro_until_ms: null, devices: null, code: null, temporary: true, blocked: false, note: null, made_ms: expect.any(Number), last_ms: null, active: 0, signed_out: 0 },
    ]);
    expect(JSON.stringify(json)).not.toContain('verifier');
  });

  it('changes what an account may do, each change in the history', async () => {
    await fresh();
    await signUp('open');
    const id = await make('taro', MAC);
    await askAccount('sign-in', PHONE, { name: 'taro', key });
    const set = async (fields: object) => admin({ op: 'account_set', id, ...fields });
    const until = Date.now() + 30 * DAY_MS;
    expect((await set({ pro: true, pro_until_ms: until })).json).toEqual({ ok: true });
    expect((await set({ pro_until_ms: null })).json).toEqual({ ok: true });
    expect((await set({ devices: 5, note: 'c2VhbGVk' })).json).toEqual({ ok: true });
    expect((await set({ devices: 5, note: 'c2VhbGVk', pro: true })).json).toEqual({ ok: true });
    expect((await set({ pro: false, note: null })).json).toEqual({ ok: true });
    expect((await set({ blocked: true })).json).toEqual({ ok: true, devices: 2 });
    expect((await set({ blocked: true })).json).toEqual({ ok: true, devices: 0 });
    expect((await set({ blocked: false })).json).toEqual({ ok: true });
    const events = (await admin({ op: 'history', hash: id })).json.events.reverse().slice(3);
    expect(events.map((e: any) => [e.kind, e.kind === 'sign_out' ? null : e.detail])).toEqual([
      ['pro_on', { to: until }],
      ['expiry', { from: until, to: null }],
      ['limit_changed', { from: DEVICES, to: 5 }],
      ['note', { from: null, to: null }],
      ['pro_off', {}],
      ['note', { from: null, to: null }],
      ['blocked', {}],
      ['sign_out', null],
      ['sign_out', null],
      ['unblocked', {}],
    ]);
    // Unblocked, the devices stay signed out until the person signs in again.
    expect((await check(id, MAC)).verdict).toBe('signed_out');
    expect((await askAccount('sign-in', MAC, { name: 'taro', key })).result).toBe('ok');
    for (const bad of [{}, { pro: 'yes' }, { pro_until_ms: 5 }, { pro: false, pro_until_ms: 5 }, { devices: -1 }, { blocked: 1 }, { note: {} }]) expect((await set(bad)).status, JSON.stringify(bad)).toBe(400);
    for (const op of ['account_set', 'account_password', 'account_forget']) {
      expect(await admin({ op, id: 'ab'.repeat(32), pro: true, key })).toMatchObject({ status: 404, json: { error: 'unknown-account' } });
      expect((await admin({ op, id: 'x', pro: true, key })).status).toBe(400);
    }
  });

  it('gives a new password, which is temporary and ends the waiting, and signs the devices out if asked', async () => {
    await fresh();
    await signUp('open');
    const id = await make('taro', MAC);
    const ip = nextAddress();
    for (let i = 0; i < 10; i++) await askAccount('sign-in', PHONE, { name: 'taro', key: await keyOf('forgotten') }, { ip });
    const fresh_key = await keyOf('kfwm-7r3t');
    expect((await admin({ op: 'account_password', id, key: fresh_key })).json).toEqual({ ok: true });
    expect((await check(id, MAC)).verdict).toBe('no_pro');
    expect(await askAccount('sign-in', PHONE, { name: 'taro', key: fresh_key }, { ip })).toMatchObject({ result: 'ok', account: { temporary: true } });
    expect((await admin({ op: 'account_password', id, key, sign_out: true })).json).toEqual({ ok: true, devices: 2 });
    expect((await check(id, MAC)).verdict).toBe('signed_out');
    expect((await admin({ op: 'account_password', id, key: 'x' })).status).toBe(400);
    expect((await admin({ op: 'account_password', id, key, sign_out: 'yes' })).status).toBe(400);
    const [event] = (await admin({ op: 'history', hash: id })).json.events.filter((e: any) => e.kind === 'password');
    expect(event).toMatchObject({ device: null, ip: null, detail: { by: 'owner' } });
  });

  it('sees accounts among the sessions, the activity and the history, and apart from the codes in the overview', async () => {
    await fresh([listed(code), listed(other)]);
    await ask('activate', code, LAPTOP);
    const taro = await make('taro', MAC, { code: shown(code) });
    const mio = await add('mio', { pro: false });
    await askAccount('sign-in', PHONE, { name: 'mio', key });
    const gone = await add('gone', { pro_until_ms: 5 });
    const blocked = await add('blocked');
    await admin({ op: 'account_set', id: blocked, blocked: true });
    await signUp('open');
    await make('new', { ...MAC, id: 'e'.repeat(32) });
    await env.DB.prepare('UPDATE accounts SET made_ms = made_ms - ?1 WHERE id = ?2').bind(8 * DAY_MS, taro).run();
    const overview = (await admin({ op: 'overview' })).json;
    // Pro now: taro. Waiting: mio, gone (its Pro ended) and new. People made taro (long ago) and new.
    expect(overview.accounts).toEqual({ total: 5, pro: 1, waiting: 3, blocked: 1, new: 1 });
    expect(overview.codes.map((c: any) => c.hash)).toEqual([code.hash]);
    expect(overview.used.active).toBe(4);
    expect(overview.events[0]).toMatchObject({ kind: 'sign_in' });
    expect((await admin({ op: 'summary' })).json.codes.map((c: any) => c.hash)).toEqual([code.hash]);
    const sessions = (await admin({ op: 'sessions' })).json.sessions;
    expect(new Set(sessions.map((s: any) => s.hash))).toEqual(new Set([code.hash, taro, mio, overview.events[0].hash]));
    // The lock of a device's secret is nobody's business.
    expect(sessions.every((s: any) => s.lock === null)).toBe(true);
    const { devices } = (await admin({ op: 'devices', hash: taro })).json;
    expect(devices).toEqual([expect.objectContaining({ device: MAC.id, state: 'active', city: 'Wellington', lock: null })]);
    expect((await admin({ op: 'activity', hash: mio, days: 1 })).json.days).toEqual([{ day: utcDay(Date.now()), platform: 'android', uses: 1, devices: 1 }]);
    expect((await admin({ op: 'sign_out', hash: taro, device: MAC.id })).json).toEqual({ signed_out: true });
    expect((await check(taro, MAC)).verdict).toBe('signed_out');
    expect((await admin({ op: 'sign_out', hash: mio, all: true })).json).toEqual({ signed_out: true, devices: 1 });
    // What a code's devices showed means nothing for an account.
    await askAccount('sign-in', PHONE, { name: 'mio', key });
    expect((await admin({ op: 'sign_out', hash: mio, all: true, lock: code.lock })).json).toEqual({ signed_out: false, devices: 0 });
    expect(gone).toHaveLength(64);
  });

  it('forgets an account at once, and a deleted code leaves its account without one', async () => {
    await fresh([listed(code), listed(other)]);
    const taro = await make('taro', MAC, { code: shown(code) });
    const mio = await make('mio', PHONE, { code: shown(other) });
    expect((await admin({ op: 'account_forget', id: taro })).json).toEqual({ ok: true });
    for (const table of ['devices', 'events', 'daily']) expect(await rows(`SELECT DISTINCT hash FROM ${table}`), table).toEqual([{ hash: mio }]);
    expect((await check(taro, MAC)).verdict).toBe('not_listed');
    await admin({ op: 'forget', hash: other.hash });
    expect(await rows('SELECT id, code FROM accounts')).toEqual([{ id: mio, code: null }]);
    expect((await check(mio, PHONE)).verdict).toBe('no_pro');
  });

  it('says who may make accounts, to the panel and to anyone who asks', async () => {
    await fresh();
    const status = async () => ((await (await call(new Request('https://pro.example.workers.dev/v1/status'))).json()) as any).accounts;
    expect(await status()).toEqual({ sign_up: 'code' });
    for (const value of ['open', 'off', 'code'] as const) {
      await signUp(value);
      expect(await status()).toEqual({ sign_up: value });
      expect((await admin({ op: 'accounts' })).json.sign_up).toBe(value);
    }
    for (const value of ['anyone', null, undefined, 1]) expect((await admin({ op: 'sign_up', value })).status).toBe(400);
  });
});

describe('what /v1/account/… accepts', () => {
  const good = { name: 'taro', key: 'ab'.repeat(32), hash: 'cd'.repeat(32), new_key: 'ef'.repeat(32) };

  it('refuses bodies that are not an app’s request', async () => {
    await fresh();
    const bad: [AccountPath, object][] = [
      ['make', { key: good.key }],
      ['make', { ...good, name: 7 }],
      ['make', { ...good, key: 'AB'.repeat(32) }],
      ['make', { ...good, code: 'x' }],
      ['make', { ...good, code: { hash: good.hash } }],
      ['sign-in', { ...good, key: undefined }],
      ['sign-in', { ...good, instead_of: 'x' }],
      ['code', { hash: good.hash }],
      ['code', { hash: good.hash, code: null }],
      ['devices', {}],
      ['devices', { hash: 'x' }],
      ['sign-out', { hash: good.hash }],
      ['sign-out', { hash: good.hash, others: 'yes' }],
      ['sign-out', { hash: good.hash, others: true, other: PHONE.id }],
      ['sign-out', { hash: good.hash, other: MAC.id }],
      ['password', { hash: good.hash, key: good.key }],
      ['delete', { hash: good.hash }],
    ];
    for (const [path, fields] of bad) {
      const response = await call(await accountRequest(path, MAC, fields as any));
      expect(response.status, `${path} ${JSON.stringify(fields)}`).toBe(400);
      expect(response.headers.get('access-control-allow-origin')).toBe('*');
    }
    for (const proof of ['x', 'AB'.repeat(32)]) expect((await call(await accountRequest('devices', MAC, good, { proof }))).status).toBe(400);
    expect((await call(await accountRequest('devices', { ...MAC, platform: 'beos' }, good))).status).toBe(400);
    expect((await call(await accountRequest('make', MAC, { ...good, name: 'x'.repeat(5000) }))).status).toBe(413);
    expect((await call(await accountRequest('nothing' as any, MAC, good))).status).toBe(404);
    expect((await call(new Request('https://pro.example.workers.dev/v1/account/make'))).status).toBe(404);
    // What only may be there is not there when it is null.
    expect((await askAccount('sign-in', MAC, { ...good, code: null, instead_of: null })).result).toBe('wrong');
  });

  it('answers the preflight, and counts with the other requests of an address', async () => {
    await fresh();
    const preflight = await call(new Request('https://pro.example.workers.dev/v1/account/sign-in', { method: 'OPTIONS', headers: { origin: 'https://anyone.example' } }));
    expect(preflight.status).toBe(204);
    expect(preflight.headers.get('access-control-allow-origin')).toBe('*');
    const statuses: number[] = [];
    for (let i = 0; i < 24; i++) statuses.push((await call(await accountRequest('devices', MAC, good, { ip: `2001:db8:77:1::${i + 1}` }))).status);
    expect(statuses.slice(0, 20).every((status) => status === 200)).toBe(true);
    expect(statuses.slice(20)).toContain(429);
  });
});

describe('how long accounts are kept', () => {
  it('forgets the tries after a day, and after a year an account without Pro that nobody used', async () => {
    const gone = await codeOf('GGGGGGGGGGGGGGGGGGGG');
    await fresh([listed(code), listed(gone, { removed: '2026-12-09' })]);
    const now = Date.now();
    const year = 365 * DAY_MS;
    const insert = (name: string, { pro = 0, until = null as number | null, joined = null as string | null, made = now - 2 * year, last = null as number | null } = {}) =>
      env.DB.prepare(
        "INSERT INTO accounts (id, name, folded, verifier, made_by, pro, pro_until_ms, devices, code, made_ms, last_ms) VALUES (?1, ?1, ?1, 'v', 'person', ?2, ?3, 3, ?4, ?5, ?6)",
      ).bind(name, pro, until, joined, made, last);
    await env.DB.batch([
      insert('waited'),
      insert('used-long-ago', { last: now - year - DAY_MS }),
      insert('used', { last: now - year + DAY_MS }),
      insert('new', { made: now - DAY_MS }),
      insert('for-good', { pro: 1 }),
      insert('until-later', { pro: 1, until: now + DAY_MS }),
      insert('ended', { pro: 1, until: now - DAY_MS }),
      insert('with-code', { joined: code.hash }),
      insert('with-removed-code', { joined: gone.hash }),
      env.DB.prepare("INSERT INTO devices (hash, device, state, platform, os, model, app, first_ms, last_ms) VALUES ('waited', 'd', 'signed_out', 'linux', '', '', '', 1, 1), ('used', 'd', 'active', 'linux', '', '', '', 1, 1)"),
      env.DB.prepare("INSERT INTO events (hash, at_ms, kind) VALUES ('waited', ?1, 'note')").bind(now),
      env.DB.prepare("INSERT INTO tries (at_ms, kind, name, address) VALUES (?1, 'password', 'n', 'a'), (?2, 'password', 'n', 'a')").bind(now - DAY_MS - 1000, now - DAY_MS + MINUTE),
    ]);
    const left = async () => (await rows('SELECT id FROM accounts ORDER BY id')).map((a) => a.id);
    // Without the list nobody knows whether a code works: those accounts stay.
    await sweep(env.DB, now);
    expect(await left()).toEqual(['for-good', 'new', 'until-later', 'used', 'with-code', 'with-removed-code']);
    expect(await rows("SELECT hash FROM events UNION SELECT hash FROM devices WHERE state = 'active'")).toEqual([{ hash: 'used' }]);
    expect(await rows('SELECT at_ms FROM tries')).toEqual([{ at_ms: now - DAY_MS + MINUTE }]);
    const { verifyList } = await import('../src/protocol');
    const { github } = await import('./helpers');
    const read = await verifyList(github.text!, parsePublicKeys(golden.public_key)!);
    await sweep(env.DB, now, 'list' in read ? read.list : null);
    expect(await left()).toEqual(['for-good', 'new', 'until-later', 'used', 'with-code']);
  });
});
