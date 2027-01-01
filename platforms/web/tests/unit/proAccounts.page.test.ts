// Accounts in the page (ADR-0057; docs/accounts.md): the Pro state with jf-web (the wasm build, `npm run
// wasm`) against a small Pro server in this file, whose answers are signed with the TEST SEED [5; 32]
// (key id 1) and which the owner's list, signed with the TEST SEED [7; 32] (key id 3), names. What is
// held here is the page's part: the key it makes of a password, what it posts, which secrets it keeps
// where, and that it follows each act to its end. The rules are tested in Rust
// (core/jf-licence/tests/accounts.rs, core/jf-web/tests/accounts.rs). Names and passwords are made up.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import * as codes from '../../../../website/admin/codes.js';
import type { Jf } from '../../src/lib/core/wasm';
import { Pro, type ProRequest } from '../../src/lib/state/pro.svelte';
import { accountKey } from '../../src/lib/state/proKey';

const DAY = 86_400_000;
const T0 = Date.UTC(2026, 11, 8, 10);
const CODE = '7K3QF-9XH2M-R4TWZ-0CBND';
const PASSWORD = 'correct horse battery staple';
const SERVER = { url: 'https://jellyfesh-pro.example.workers.dev', keys: '1:6e7a1cdd29b0b78fd13af4c5598feff4ef2a97166e3ca6f2e4fbfccd80505bf1' };
const ID = '10'.repeat(32);
const PHONE = 'fedcba9876543210fedcba9876543210';

const golden = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/contract/pro-accounts.json', import.meta.url)), 'utf8'));

/** localStorage for Node: what the page keeps between visits. */
const kept = new Map<string, string>();
(globalThis as any).localStorage = {
  getItem: (k: string) => kept.get(k) ?? null,
  setItem: (k: string, v: string) => kept.set(k, v),
  removeItem: (k: string) => kept.delete(k),
};

let list = '';
let knowsTestKey = false;

beforeAll(async () => {
  jf.initSync({ module: readFileSync(fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url))) });
  const key = await codes.signingKey('07'.repeat(32), 3);
  const code = codes.normalise(CODE)!;
  const entry = { hash: await codes.hashCode(code), lock: await codes.lockOf(code), added: '2026-12-07', devices: 3 };
  list = await codes.signListV2(codes.payloadTextV2({ version: 2, updated_ms: T0 - DAY, check_at_launch: true, server: SERVER, codes: [entry] }), key);
  const probe = new jf.Pro(undefined);
  probe.enter(CODE);
  knowsTestKey = !probe.entered(200, list, T0).includes('Invalid');
});

/** `payload` signed by the server in `context`. */
async function signed(context: string, fields: object): Promise<string> {
  const payload = JSON.stringify(fields);
  const pkcs8 = Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), Buffer.alloc(32, 5)]);
  const seed = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, false, ['sign']);
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, seed, Buffer.from(`${context}\0${payload}`));
  return JSON.stringify({ format: 1, key_id: 1, payload, signature: codes.hex(signature) });
}

/** The server: one account, "Taro", without Pro until a code is joined, and room for one device. */
class Server {
  pro = true;
  key = golden.keys[0].key as string;
  /** The secret of the device that is signed in. */
  secret: string | null = null;
  device: string | null = null;
  /** Another device has the account's one place. */
  phone = false;
  sent: ProRequest[] = [];

  /** What was posted to `path`, parsed. */
  posted(path: string): any[] {
    return this.sent.filter((r) => r.url.endsWith(path)).map((r) => JSON.parse(r.body!));
  }

  async answer(request: ProRequest): Promise<{ status: number; body: string }> {
    this.sent.push(request);
    const path = request.url.startsWith(SERVER.url) ? request.url.slice(SERVER.url.length) : 'list';
    if (path === 'list') return { status: 200, body: list };
    if (path === '/v1/status') return { status: 200, body: JSON.stringify({ server: 'jellyfesh-pro', api: 3, accounts: { sign_up: 'open' } }) };
    const body = JSON.parse(request.body!);
    const from = { nonce: body.nonce, device: body.device, at_ms: T0 };
    const read = { check_at_launch: true, list_ms: T0 - DAY };
    const known = body.proof === this.secret && body.device === this.device;
    if (path === '/v1/check' || path === '/v1/leave') {
      if (path === '/v1/leave' && known) this.secret = null;
      const verdict = path === '/v1/leave' ? 'left' : !known ? 'signed_out' : this.pro ? 'active' : 'no_pro';
      const { nonce, device, at_ms } = from;
      return { status: 200, body: await signed('jellyfesh pro server v1', { nonce, hash: body.hash, device, at_ms, verdict, devices: 1, limit: 1, expires_ms: null, ...read }) };
    }
    const phone = { device: PHONE, platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.2.0', first_ms: T0, last_ms: T0 };
    let result = 'ok';
    let devices: object[] | null = null;
    if (path === '/v1/account/sign-in') {
      if (body.instead_of === PHONE) this.phone = false;
      if (body.key !== this.key) result = 'wrong';
      else if (this.phone) [result, devices] = ['limit', [phone]];
      else {
        [this.secret, this.device] = [body.proof, body.device];
        if (body.code) this.pro = true;
      }
    } else if (!known) result = 'signed_out';
    else if (path === '/v1/account/password') this.key = body.new_key;
    const account = { id: ID, name: 'Taro', pro: this.pro, until_ms: null, limit: 1, devices: 1, code: false, temporary: false };
    const said = { ...from, result, account: result === 'ok' || result === 'limit' ? account : null, list: devices, wait_ms: null, ...read };
    return { status: 200, body: await signed('jellyfesh pro account v1', said) };
  }
}

/** A visit at `at` whose secrets are `secrets` (`~pro/account`, `~pro/code`). */
function visit(server: Server, secrets: Map<string, string | null>, at = T0, keepsSecrets = true): Pro {
  return new Pro(
    jf as unknown as Jf,
    {
      keepsSecrets,
      setSecret: async (space, name, value) => void secrets.set(`${space}/${name}`, value),
      load: async (space) => ({
        state: null,
        kv: [],
        secrets: [...secrets].flatMap(([key, value]): [string, string][] => (key.startsWith(`${space}/`) && value !== null ? [[key.slice(space.length + 1), value]] : [])),
      }),
    },
    () => at,
    (request) => server.answer(request),
    async () => ({ os: 'Linux', model: 'Firefox 133' }),
  );
}

describe('the key of a password', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('is the one the server and the other apps have, with WebCrypto and without', async () => {
    for (const { name, password, key } of golden.keys) expect(await accountKey(jf as unknown as Jf, name, password)).toBe(key);
    // A page over plain http has no WebCrypto, and a browser's may refuse.
    const [{ name, password, key }] = golden.keys;
    for (const subtle of [undefined, { importKey: () => Promise.reject(new Error('refused')) }]) {
      vi.stubGlobal('crypto', { getRandomValues: crypto.getRandomValues.bind(crypto), subtle });
      expect(await accountKey(jf as unknown as Jf, name, password)).toBe(key);
      vi.unstubAllGlobals();
    }
  }, 60_000);

  it('is none when this can’t be a name or a password', async () => {
    expect(await accountKey(jf as unknown as Jf, 'two words', PASSWORD)).toBeUndefined();
    expect(await accountKey(jf as unknown as Jf, 'Taro', '1234567')).toBeUndefined();
  });
});

describe('accounts in the page', () => {
  beforeEach(({ skip }) => {
    if (!knowsTestKey) skip('this wasm build does not know the test key');
    kept.clear();
  });

  it('signs in with a key, keeps the secret with the secrets, and asks about the account at the next visit', async () => {
    const server = new Server();
    const secrets = new Map<string, string | null>();
    const pro = visit(server, secrets);
    await pro.start();
    expect(server.sent, 'a visit without an account or a code asks nobody').toEqual([]);
    expect(await pro.lookForAccounts()).toBeNull();
    expect(pro.snapshot).toMatchObject({ accounts: true, sign_up: 'Open', account: null });
    expect(server.sent.map((r) => [r.method, r.body])).toEqual([['GET', null], ['GET', null]]);

    expect(await pro.signInAccount('Taro', 'another password')).toBe('Wrong');
    expect(pro.snapshot).toMatchObject({ account_error: 'Wrong', account_task: null, account: null });
    pro.forgetAccountError();
    expect(pro.snapshot.account_error).toBeNull();
    expect(await pro.signInAccount(' taro ', PASSWORD)).toBeNull();
    expect(pro.snapshot).toMatchObject({ active: true, source: { Account: { name: 'Taro' } }, account: { name: 'Taro', state: 'On' } });

    const posted = server.sent.at(-1)!;
    expect([posted.method, posted.content_type]).toEqual(['POST', 'text/plain;charset=UTF-8']);
    expect(posted.body).not.toContain('horse');
    expect(JSON.parse(posted.body!)).toMatchObject({ name: 'taro', key: golden.keys[0].key, platform: 'web', model: 'Firefox 133' });
    const secret = secrets.get('~pro/account')!;
    expect(secret).toBe(server.secret);
    for (const text of kept.values()) expect([text.includes(secret), text.includes('horse')]).toEqual([false, false]);

    // The next visit shows the secret that was kept, and hears that the owner signed this browser out.
    const next = visit(server, secrets, T0 + DAY);
    expect(next.active).toBe(true);
    await next.start();
    expect(server.posted('/v1/check')).toMatchObject([{ hash: ID, proof: secret }]);
    expect(next.snapshot.account).toMatchObject({ state: 'On', checked_ms: T0 + DAY });
    server.secret = null;
    const later = visit(server, secrets, T0 + 2 * DAY);
    await later.start();
    expect(later.snapshot).toMatchObject({ active: false, account: { state: 'SignedOut' } });
  });

  it('does a thing once however often it is asked for, and shows it while the key is made', async () => {
    const server = new Server();
    const pro = visit(server, new Map());
    expect(await pro.signInAccount('Taro', 'another password')).toBe('Wrong');
    const clicks = [pro.signInAccount('Taro', PASSWORD), pro.signInAccount('Taro', PASSWORD)];
    expect(pro.snapshot).toMatchObject({ account_task: 'SigningIn', account_error: null });
    // What is refused at once says so, and leaves the other alone.
    expect(await pro.changeAccountPassword(PASSWORD, 'short')).toBe('Password');
    expect(await Promise.all(clicks)).toEqual([null, null]);
    expect(pro.snapshot).toMatchObject({ active: true, account_task: null, account_error: null });
    expect(server.posted('/v1/account/sign-in')).toHaveLength(2);
  });

  it('makes room at the limit, changes the password and signs out', async () => {
    const server = new Server();
    server.phone = true;
    const secrets = new Map<string, string | null>();
    const pro = visit(server, secrets);
    expect(await pro.signInAccount('Taro', PASSWORD)).toBe('Limit');
    expect(pro.snapshot.account_devices).toMatchObject([{ id: PHONE, model: 'Pixel 9', this_device: false }]);
    expect(await pro.signInAccount('Taro', PASSWORD, PHONE)).toBeNull();
    expect(pro.snapshot).toMatchObject({ active: true, account_devices: null });
    expect(await pro.changeAccountPassword(PASSWORD, 'short')).toBe('Password');
    expect(await pro.changeAccountPassword(PASSWORD, 'パスワードです！')).toBeNull();
    const salted = await accountKey(jf as unknown as Jf, 'TARO', 'パスワードです!');
    expect(server.key, 'with the account’s own name').toBe(salted);
    await pro.leaveAccount();
    expect(pro.snapshot).toMatchObject({ active: false, account: null });
    expect(secrets.get('~pro/account')).toBeNull();
    await vi.waitFor(() => expect(server.posted('/v1/leave')).toMatchObject([{ hash: ID }]));
    expect(server.secret).toBeNull();
  });

  it('takes the code kept here along, and forgets it once the account’s Pro works', async () => {
    const server = new Server();
    server.pro = false;
    const secrets = new Map<string, string | null>();
    const pro = visit(server, secrets);
    await pro.enter(CODE);
    expect(secrets.get('~pro/code')).toBe('7K3QF9XH2MR4TWZ0CBND');
    expect(await pro.signInAccount('Taro', PASSWORD)).toBeNull();
    const [sent] = server.posted('/v1/account/sign-in');
    const code = codes.normalise(CODE)!;
    expect(sent.code.hash).toBe(await codes.hashCode(code));
    expect(pro.snapshot).toMatchObject({ active: true, code: null, source: { Account: { name: 'Taro' } } });
    expect(secrets.get('~pro/code')).toBeNull();
  });

  it('a page that can’t keep secrets stays signed in for the visit and its Pro for fourteen days', async () => {
    const server = new Server();
    const first = visit(server, new Map(), T0, false);
    expect(await first.signInAccount('Taro', PASSWORD)).toBeNull();
    const next = visit(server, new Map(), T0 + DAY, false);
    await next.start();
    expect(next.snapshot).toMatchObject({ active: true, account: { state: 'Unchecked', problem: 'Unavailable', until_ms: T0 + 14 * DAY } });
    expect(server.posted('/v1/check')).toEqual([]);
  });
});
