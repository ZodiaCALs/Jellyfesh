// Jellyfesh Pro codes in the page (ADR-0032, ADR-0043, ADR-0054): the Pro state with jf-web (the wasm
// build, `npm run wasm`), a fake code list signed by the control panel's own code with the TEST SEED
// [7; 32] (key id 3, never a release key), a fake clock and a fake secret store; a Pro server the
// list names, whose answers are signed with the TEST SEED [5; 32] (key id 1); the page's side of a
// built-in one (the requests it sends, with a stand-in for jf-web: the test build has none);
// the browser it describes; and the words of the status line, the expiry line, what is sent, and each
// refusal. The list checks need a build that knows the test key, as web.yml builds it for the tests
// (JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63…).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import * as codes from '../../../../website/admin/codes.js';
import type { Jf } from '../../src/lib/core/wasm';
import { canCheckAgain, codeErrorText, expiryText, type ListAnswer, Pro, type ProRequest, type ProSignIn, type ProSnapshot, sentText, signInText, statusText } from '../../src/lib/state/pro.svelte';
import { describeDevice, describeUserAgent } from '../../src/lib/state/proDevice';

const DAY = 86_400_000;
const T0 = Date.UTC(2026, 11, 8, 10);
const CODE = '7K3QF-9XH2M-R4TWZ-0CBND';

/** localStorage for Node: what the page keeps between visits. */
const kept = new Map<string, string>();
(globalThis as any).localStorage = {
  getItem: (k: string) => kept.get(k) ?? null,
  setItem: (k: string, v: string) => kept.set(k, v),
  removeItem: (k: string) => kept.delete(k),
};

let key: Awaited<ReturnType<typeof codes.signingKey>>;
let knowsTestKey = false;
let updated = T0 - DAY;

async function list(listed: string[], checkAtLaunch = true): Promise<string> {
  const entries: { hash: string; added: string }[] = [];
  for (const code of listed) entries.push({ hash: await codes.hashCode(codes.normalise(code)!), added: '2026-12-07' });
  updated += 60_000;
  return codes.signList(codes.payloadText({ version: 1, updated_ms: updated, check_at_launch: checkAtLaunch, codes: entries }), key);
}

beforeAll(async () => {
  jf.initSync({ module: readFileSync(fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url))) });
  key = await codes.signingKey('07'.repeat(32), 3);
  const probe = new jf.Pro(undefined);
  probe.enter(CODE);
  knowsTestKey = !probe.entered(200, await list([CODE]), T0).includes('Invalid');
});

/** What the slice says of accounts while there is none (ADR-0057). */
const NO_ACCOUNT = { accounts: true, account: null, account_task: null, account_error: null, account_wait_ms: null, account_devices: null, sign_up: null };

/** The page's secret store over `secrets` (`space/name` → value). */
function storeOf(secrets: Map<string, string | null>, keepsSecrets = true) {
  return {
    keepsSecrets,
    setSecret: async (space: string, name: string, value: string | null) => void secrets.set(`${space}/${name}`, value),
    load: async (space: string) => ({
      state: null,
      kv: [],
      secrets: [...secrets].flatMap(([key, value]): [string, string][] => (key.startsWith(`${space}/`) && value !== null ? [[key.slice(space.length + 1), value]] : [])),
    }),
  };
}

/** A visit at `now()`, answering what the page fetches with `answer()`; the secrets it keeps go to
 * `secrets`. */
function visit(now: () => number, answer: () => Promise<ListAnswer>, secrets = new Map<string, string | null>()) {
  const reads: string[] = [];
  const pro = new Pro(
    jf as unknown as Jf,
    storeOf(secrets),
    now,
    async (request) => {
      expect(request.method).toBe('GET');
      reads.push(request.url);
      return answer();
    },
    async () => ({ os: 'Linux', model: 'Firefox 133' }),
  );
  return { pro, reads, secrets };
}

describe('Pro codes in the page', () => {
  it('reads nothing without a code, then keeps a listed code and checks it at the next visit', async ({ skip }) => {
    if (!knowsTestKey) skip('this wasm build does not know the test key');
    kept.clear();
    let body = await list([CODE]);
    const first = visit(() => T0, async () => ({ status: 200, body }));
    await first.pro.start();
    expect(first.reads).toEqual([]);
    expect(await first.pro.enter('JFP1-NOPE')).toBe('Malformed');
    expect(await first.pro.enter('A1B2C-D3E4F-G5H6J-K7M8N')).toBe('NotListed');
    expect(await first.pro.enter('7k3qf 9xh2m r4twz ocbnd')).toBeNull();
    expect(first.pro.active).toBe(true);
    expect(first.secrets.get('~pro/code')).toBe('7K3QF9XH2MR4TWZ0CBND');
    expect(kept.get('jellyfesh.pro-code')).not.toContain('7K3QF');
    expect(first.reads[0]).toBe(jf.Pro.list_url());

    // The next visit: removed by the owner.
    body = await list([]);
    const second = visit(() => T0 + DAY, async () => ({ status: 200, body }));
    expect(second.pro.active).toBe(true);
    await second.pro.start();
    expect(second.reads).toHaveLength(1);
    expect(second.pro.snapshot.code?.state).toBe('Removed');
    expect(second.pro.active).toBe(false);
    await second.pro.removeCode();
    expect(second.secrets.get('~pro/code')).toBeNull();
    expect(second.pro.snapshot.code).toBeNull();
  });

  it('keeps Pro for 14 days when the list can’t be read, then pauses, and Check Again tries again', async ({ skip }) => {
    if (!knowsTestKey) skip('this wasm build does not know the test key');
    kept.clear();
    const body = await list([CODE]);
    const first = visit(() => T0, async () => ({ status: 200, body }));
    expect(await first.pro.enter(CODE)).toBeNull();
    const offline = visit(() => T0 + 3 * DAY, async () => ({ status: 0, body: null }));
    await offline.pro.start();
    expect(offline.pro.snapshot.code).toMatchObject({ state: 'Unchecked', problem: 'Offline', until_ms: T0 + 14 * DAY });
    expect(offline.pro.active).toBe(true);
    let now = T0 + 15 * DAY;
    let answer: ListAnswer = { status: 503, body: 'busy' };
    const late = visit(() => now, async () => answer);
    await late.pro.start();
    expect(late.pro.snapshot.code).toMatchObject({ state: 'Paused', problem: 'Unavailable' });
    expect(late.pro.active).toBe(false);
    answer = { status: 200, body: await list([CODE]) };
    now += 1000;
    await late.pro.checkAgain();
    expect(late.pro.snapshot.code).toMatchObject({ state: 'On', checked_ms: now });
    expect(late.pro.active).toBe(true);
  });

  it('says what the slice says, in the apps’ words', () => {
    const t = (text: string, args?: Record<string, string>) => text.replace(/\{(\w+)\}/g, (_, k) => args?.[k] ?? '');
    const date = (ms: number) => new Date(ms).toISOString().slice(0, 10);
    const base: ProSnapshot = { active: false, source: 'None', preview: false, codes: true, code: null, entering: false, code_error: null, devices_in_use: null, signs_in: false, sign_in: null, ...NO_ACCOUNT };
    const code = { suffix: 'ABCDE', active: true, checked_ms: T0, until_ms: null, problem: null, check_at_launch: true, expires_ms: null, signed_in: false } as const;
    expect(statusText(base, t, date, T0)).toBe('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.');
    expect(statusText({ ...base, preview: true, source: 'Preview' }, t, date, T0)).toBe('Pro features are free in this preview build.');
    expect(statusText({ ...base, code: { ...code, state: 'On' } }, t, date, T0 + 1000)).toBe('Pro is on · code …-ABCDE · checked today');
    expect(statusText({ ...base, code: { ...code, state: 'On' } }, t, date, T0 + 2 * DAY)).toBe('Pro is on · code …-ABCDE · checked 2026-12-08');
    expect(statusText({ ...base, code: { ...code, state: 'Unchecked', until_ms: T0 + 14 * DAY, problem: 'Offline' } }, t, date, T0)).toBe(
      'Couldn’t check your code; Pro stays on until 2026-12-22.',
    );
    expect(statusText({ ...base, code: { ...code, state: 'Paused', problem: 'Invalid' } }, t, date, T0)).toBe(
      'Pro is paused: the code list couldn’t be verified. Update Jellyfesh, then try again.',
    );
    expect(statusText({ ...base, code: { ...code, state: 'Removed' } }, t, date, T0)).toBe('This code was removed, so Pro is off.');
    expect(statusText({ ...base, code: { ...code, state: 'Checking' } }, t, date, T0)).toBe('Checking your code…');
    expect(canCheckAgain({ ...base, code: { ...code, state: 'Paused', problem: 'Offline' } })).toBe(true);
    expect(canCheckAgain({ ...base, code: { ...code, state: 'On' } })).toBe(false);
    expect(codeErrorText('NotListed', t)).toBe('This code isn’t valid. If you just got it, try again in a few minutes.');
    expect(codeErrorText('Offline', t)).toBe('Couldn’t check the code: connect to the internet and try again.');
    // The Pro server (ADR-0043): signed in, an expiry, expired, signed out, a full code.
    const expires = Date.UTC(2027, 0, 16);
    expect(statusText({ ...base, code: { ...code, state: 'On', signed_in: true } }, t, date, T0 + 1000)).toBe(
      'Pro is on · code …-ABCDE · signed in on this device · checked today',
    );
    expect(statusText({ ...base, code: { ...code, state: 'On', signed_in: true } }, t, date, T0 + 2 * DAY)).toBe(
      'Pro is on · code …-ABCDE · signed in on this device · checked 2026-12-08',
    );
    expect(expiryText({ ...base, code: { ...code, state: 'On', expires_ms: expires } }, t, date)).toBe('This code works until 2027-01-15.');
    expect(expiryText({ ...base, code: { ...code, state: 'On' } }, t, date)).toBeNull();
    expect(statusText({ ...base, code: { ...code, state: 'Expired', active: false, expires_ms: expires } }, t, date, T0)).toBe(
      'This code expired on 2027-01-15, so Pro is off.',
    );
    expect(expiryText({ ...base, code: { ...code, state: 'Expired', expires_ms: expires } }, t, date)).toBeNull();
    expect(canCheckAgain({ ...base, code: { ...code, state: 'Expired', expires_ms: expires } })).toBe(true);
    expect(statusText({ ...base, code: { ...code, state: 'SignedOut', active: false } }, t, date, T0)).toBe(
      'This device was signed out of this code, so Pro is off. Enter the code again to sign it back in.',
    );
    expect(codeErrorText('Limit', t, 3)).toBe('This code has reached its device limit (3). Remove it from one of its devices, or ask the seller to sign one out.');
    expect(codeErrorText('Expired', t)).toBe('This code has expired.');
    expect(sentText({ ...base, signs_in: true }, t)).toMatch(/^Entering a code signs this device in with the Jellyfesh Pro server/);
    expect(sentText(base, t)).toBe(
      'Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code. If the code signs devices in, Jellyfesh asks you first.',
    );
    expect(sentText({ ...base, preview: true }, t)).toBeNull();
    expect(sentText({ ...base, codes: false }, t)).toBeNull();
    // The offer to sign in (ADR-0054): until its day beside the usual line, then in its place.
    const offer: ProSignIn = { until_ms: T0 + 14 * DAY, needed: false, prompt: false, signing_in: false, error: null, devices_in_use: null, code_needed: false };
    const offered: ProSnapshot = { ...base, active: true, code: { ...code, state: 'On' }, sign_in: offer };
    expect(statusText(offered, t, date, T0 + 1000)).toBe('Pro is on · code …-ABCDE · checked today');
    expect(signInText(offered, t, date)).toBe('Sign in this device by 2026-12-22 to keep Pro on.');
    const needed: ProSnapshot = { ...base, code: { ...code, active: false, state: 'Paused', problem: 'Offline' }, sign_in: { ...offer, needed: true } };
    expect(statusText(needed, t, date, T0)).toBe('Pro is paused: sign in this device to use your code.');
    expect(signInText(needed, t, date)).toBeNull();
    expect(signInText(base, t, date)).toBeNull();
  });

  it('opens the offer while there is one, and Enter Code where the code must be entered again', () => {
    const { pro } = visit(() => T0, async () => ({ status: 0, body: null }));
    const offer: ProSignIn = { until_ms: T0, needed: true, prompt: true, signing_in: false, error: null, devices_in_use: null, code_needed: false };
    pro.openSignIn();
    expect([pro.signInSheet, pro.codeSheet]).toEqual([false, false]);
    pro.snapshot = { ...pro.snapshot, sign_in: offer };
    pro.openSignIn();
    expect([pro.signInSheet, pro.codeSheet]).toEqual([true, false]);
    pro.closeSignIn();
    expect(pro.signInSheet).toBe(false);
    pro.snapshot = { ...pro.snapshot, sign_in: { ...offer, code_needed: true } };
    pro.openSignIn();
    expect([pro.signInSheet, pro.codeSheet]).toEqual([false, true]);
  });
});

/** A stand-in for jf-web's Pro in a build with a Pro server: says what to fetch as jf-web does, and
 * records what the page hands back. (The wasm test build has no server built in.) */
class ServerPro {
  static list_url = () => 'https://raw.example/pro-codes.json';
  answers: { status: number; body: string | undefined; kind: string }[] = [];
  device: [string, string] | null = null;
  pending: string | null = null;
  plans: string[];
  /** What `entered` says, in turn; then that the code is full. */
  entries: object[] = [];
  removed = false;
  constructor(plans: string[] = []) {
    this.plans = plans;
  }
  set_device(os: string, model: string) {
    this.device = [os, model];
  }
  snapshot() {
    const code = { codes: true, code: null, entering: false, code_error: null, devices_in_use: null, signs_in: true, sign_in: null };
    return JSON.stringify({ active: false, source: 'None', preview: false, ...code, ...NO_ACCOUNT });
  }
  kept() {
    return '{}';
  }
  at_launch() {
    return 'check';
  }
  next_wake() {
    return undefined;
  }
  // No account: nothing to check, and nothing left to do after an answer.
  account_next_wake() {
    return undefined;
  }
  errands() {
    return JSON.stringify({ send: [], secrets: [] });
  }
  request() {
    this.pending = this.pending === 'enter' ? 'enter' : 'check';
    return JSON.stringify({ method: 'POST', url: `https://pro.example/v1/${this.pending === 'enter' ? 'activate' : 'check'}`, body: '{"hash":"h"}', content_type: 'text/plain;charset=UTF-8' });
  }
  apply(status: number, body: string | undefined) {
    this.answers.push({ status, body, kind: 'apply' });
    return this.plans.shift() ?? 'none';
  }
  enter() {
    this.pending = 'enter';
    return undefined;
  }
  entered(status: number, body: string | undefined) {
    this.answers.push({ status, body, kind: 'entered' });
    const next = this.entries.shift();
    if (next) return JSON.stringify(next);
    this.pending = null;
    return JSON.stringify({ err: 'Limit', devices: 3 });
  }
  leave_request() {
    return JSON.stringify({ method: 'POST', url: 'https://pro.example/v1/leave', body: '{"hash":"h"}', content_type: 'text/plain;charset=UTF-8' });
  }
  remove() {
    this.removed = true;
  }
}

describe('the page’s side of a Pro server', () => {
  function serverVisit(plans: string[] = []) {
    const inner = new ServerPro(plans);
    const fakeJf = { Pro: Object.assign(function () { return inner; }, { list_url: ServerPro.list_url }) } as unknown as Jf;
    const sent: ProRequest[] = [];
    const pro = new Pro(fakeJf, storeOf(new Map()), () => T0, async (request) => {
      sent.push(request);
      return { status: 200, body: `answer ${sent.length}` };
    }, async () => ({ os: 'Windows 11', model: 'Chrome 131' }));
    return { pro, inner, sent };
  }

  it('describes the browser before it asks, posts what jf-web says, and follows an answer that asks for more', async () => {
    const { pro, inner, sent } = serverVisit(['check']);
    await pro.start();
    expect(inner.device).toEqual(['Windows 11', 'Chrome 131']);
    expect(sent.map((r) => [r.method, r.url, r.content_type])).toEqual([
      ['POST', 'https://pro.example/v1/check', 'text/plain;charset=UTF-8'],
      ['POST', 'https://pro.example/v1/check', 'text/plain;charset=UTF-8'],
    ]);
    expect(inner.answers.map((a) => a.body)).toEqual(['answer 1', 'answer 2']);
  });

  it('says how many devices a full code is in use on, and tells the server when the code is removed', async () => {
    const { pro, inner, sent } = serverVisit();
    expect(await pro.enter('7K3QF-9XH2M-R4TWZ-0CBND')).toBe('Limit');
    expect(sent[0].url).toBe('https://pro.example/v1/activate');
    await pro.removeCode();
    expect(sent.at(-1)?.url).toBe('https://pro.example/v1/leave');
    expect(inner.removed).toBe(true);
  });

  it('goes on asking while Enter Code needs another answer', async () => {
    const { pro, inner, sent } = serverVisit();
    // The server didn't answer; the list was read to see whether it moved; the server there refused.
    inner.entries = [{ again: true }, { again: true }];
    expect(await pro.enter('7K3QF-9XH2M-R4TWZ-0CBND')).toBe('Limit');
    expect(sent).toHaveLength(3);
    expect(inner.answers.map((a) => a.kind)).toEqual(['entered', 'entered', 'entered']);
  });
});

describe('a Pro server the list names (ADR-0054)', () => {
  const SERVER = { url: 'https://jellyfesh-pro.example.workers.dev', keys: '1:6e7a1cdd29b0b78fd13af4c5598feff4ef2a97166e3ca6f2e4fbfccd80505bf1' };

  /** A list as the control panel publishes it, naming `server` when there is one. */
  async function published(server: typeof SERVER | null): Promise<string> {
    const code = codes.normalise(CODE)!;
    const entry = { hash: await codes.hashCode(code), lock: await codes.lockOf(code), added: '2026-12-07', devices: 3 };
    updated += 60_000;
    return codes.signListV2(codes.payloadTextV2({ version: 2, updated_ms: updated, check_at_launch: true, server, codes: [entry] }), key);
  }

  /** The server's answer to `body`, signed with its TEST SEED. */
  async function answer(body: string, at: number, verdict = 'active', devices = 1): Promise<string> {
    const asked = JSON.parse(body);
    const payload = JSON.stringify({ nonce: asked.nonce, hash: asked.hash, device: asked.device, at_ms: at, verdict, devices, limit: 3, expires_ms: null, check_at_launch: true, list_ms: updated });
    const pkcs8 = Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), Buffer.alloc(32, 5)]);
    const seed = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, false, ['sign']);
    const signature = await crypto.subtle.sign({ name: 'Ed25519' }, seed, Buffer.from(`jellyfesh pro server v1\0${payload}`));
    return JSON.stringify({ format: 1, key_id: 1, payload, signature: codes.hex(signature) });
  }

  /** A visit that reads the list `list` and asks the server, which answers `verdict`. */
  function visitWith(at: number, list: string, secrets: Map<string, string | null>, verdict = 'active') {
    const sent: ProRequest[] = [];
    const pro = new Pro(
      jf as unknown as Jf,
      storeOf(secrets),
      () => at,
      async (request) => {
        sent.push(request);
        if (request.method === 'GET') return { status: 200, body: list };
        return { status: 200, body: await answer(request.body!, at, verdict, 3) };
      },
      async () => ({ os: 'Linux', model: 'Firefox 133' }),
    );
    return { pro, sent };
  }

  it('is offered once to a browser whose code was entered before, and never signed in unasked', async ({ skip }) => {
    if (!knowsTestKey) skip('this wasm build does not know the test key');
    kept.clear();
    const secrets = new Map<string, string | null>();
    const first = visitWith(T0, await published(null), secrets);
    expect(await first.pro.enter(CODE)).toBeNull();
    expect(first.pro.snapshot).toMatchObject({ active: true, signs_in: false, sign_in: null });

    // The owner names a server: the code works on, and the page has something to ask.
    const named = await published(SERVER);
    const second = visitWith(T0 + DAY, named, secrets);
    await second.pro.start();
    const until_ms = T0 + 15 * DAY;
    expect(second.pro.snapshot).toMatchObject({ active: true, signs_in: true });
    const offer: ProSignIn = { until_ms, needed: false, prompt: true, signing_in: false, error: null, devices_in_use: null, code_needed: false };
    expect(second.pro.snapshot.sign_in).toEqual(offer);
    expect(second.sent.map((r) => r.method)).toEqual(['GET']);
    // Not Now: still there for Settings, but not shown by itself again, at the next visit either.
    second.pro.putOffSignIn();
    expect(second.pro.snapshot.sign_in).toEqual({ ...offer, prompt: false });
    const third = visitWith(T0 + 2 * DAY, named, secrets);
    await third.pro.start();
    expect(third.pro.snapshot.sign_in).toEqual({ ...offer, prompt: false });
    expect(third.sent.every((r) => r.method === 'GET')).toBe(true);

    // The code is full: said beside the offer, and Pro stays on for its days.
    const full = visitWith(T0 + 2 * DAY, named, secrets, 'limit');
    await full.pro.signIn();
    expect(full.pro.snapshot).toMatchObject({ active: true, sign_in: { error: 'Limit', devices_in_use: 3, until_ms } });
    // Sign In This Device: the server is asked with the code's proof, never the code.
    await third.pro.signIn();
    const asked = third.sent.at(-1)!;
    expect([asked.method, asked.url]).toEqual(['POST', `${SERVER.url}/v1/activate`]);
    expect(asked.body).toContain('"model":"Firefox 133"');
    expect(asked.body).not.toContain('7K3QF');
    expect(third.pro.snapshot).toMatchObject({ active: true, sign_in: null, code: { signed_in: true, state: 'On' } });
    // From then on the server is asked, not the list.
    const later = visitWith(T0 + 3 * DAY, named, secrets);
    await later.pro.start();
    expect(later.sent.map((r) => r.url)).toEqual([`${SERVER.url}/v1/check`]);
  });

  it('pauses Pro after 14 days without it, and asks for the code when it isn’t kept any more', async ({ skip }) => {
    if (!knowsTestKey) skip('this wasm build does not know the test key');
    kept.clear();
    const secrets = new Map<string, string | null>();
    expect(await visitWith(T0, await published(null), secrets).pro.enter(CODE)).toBeNull();
    const named = await published(SERVER);
    await visitWith(T0 + DAY, named, secrets).pro.start();
    const late = visitWith(T0 + 16 * DAY, named, secrets);
    await late.pro.start();
    expect(late.pro.snapshot).toMatchObject({ active: false, code: { state: 'Paused' }, sign_in: { needed: true } });
    secrets.clear();
    await late.pro.signIn();
    expect(late.pro.snapshot.sign_in).toMatchObject({ code_needed: true, signing_in: false });
    expect(late.sent.every((r) => r.method === 'GET')).toBe(true);
  });

  it('a code entered while only the list knows the server is kept, and waits for the sign-in', async ({ skip }) => {
    if (!knowsTestKey) skip('this wasm build does not know the test key');
    kept.clear();
    const secrets = new Map<string, string | null>();
    const { pro, sent } = visitWith(T0, await published(SERVER), secrets);
    expect(pro.snapshot.signs_in).toBe(false);
    expect(await pro.enter(CODE)).toBeNull();
    // Kept, but Pro isn't on yet: the page says so and offers the sign-in.
    expect(pro.snapshot).toMatchObject({ active: false, signs_in: true, sign_in: { needed: true, prompt: true } });
    expect(sent.map((r) => r.method)).toEqual(['GET']);
    await pro.signIn();
    expect(pro.snapshot).toMatchObject({ active: true, sign_in: null });
  });
});

describe('the browser described to the Pro server', () => {
  it('reads Client Hints where the browser has them', async () => {
    const nav = (platform: string, platformVersion: string, model = '', brands = [{ brand: 'Google Chrome', version: '131.0.6778.86' }, { brand: 'Chromium', version: '131.0.6778.86' }, { brand: 'Not_A Brand', version: '24.0.0.0' }]) => ({
      userAgent: 'Mozilla/5.0',
      userAgentData: { platform, brands, getHighEntropyValues: async () => ({ platformVersion, model, fullVersionList: brands }) },
    });
    expect(await describeDevice(nav('Windows', '15.0.0'))).toEqual({ os: 'Windows 11', model: 'Chrome 131' });
    expect(await describeDevice(nav('Windows', '10.0.0'))).toEqual({ os: 'Windows 10', model: 'Chrome 131' });
    expect(await describeDevice(nav('macOS', '15.2.0'))).toEqual({ os: 'macOS 15.2', model: 'Chrome 131' });
    expect(await describeDevice(nav('macOS', '15.2.1'))).toEqual({ os: 'macOS 15.2.1', model: 'Chrome 131' });
    expect(await describeDevice(nav('Android', '15.0.0', 'Pixel 9'))).toEqual({ os: 'Android 15', model: 'Pixel 9 · Chrome 131' });
    expect(await describeDevice(nav('Windows', '15.0.0', '', [{ brand: 'Microsoft Edge', version: '131.0.2903.86' }, { brand: 'Chromium', version: '131.0.0.0' }]))).toEqual({
      os: 'Windows 11',
      model: 'Edge 131',
    });
    // A browser that refuses the detailed hints still says the system and the browser.
    const refusing = { userAgent: '', userAgentData: { platform: 'Linux', brands: [{ brand: 'Chromium', version: '130' }], getHighEntropyValues: async () => Promise.reject(new Error('no')) } };
    expect(await describeDevice(refusing)).toEqual({ os: 'Linux', model: 'Chromium 130' });
  });

  it('falls back to the user agent string in Firefox and Safari', () => {
    expect(describeUserAgent('Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0')).toEqual({ os: 'Linux', model: 'Firefox 133' });
    expect(describeUserAgent('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Safari/605.1.15')).toEqual({
      os: 'macOS',
      model: 'Safari 18',
    });
    expect(describeUserAgent('Mozilla/5.0 (iPhone; CPU iPhone OS 18_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Mobile/15E148 Safari/604.1')).toEqual({
      os: 'iOS',
      model: 'Safari 18',
    });
    expect(describeUserAgent('Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0')).toEqual({ os: 'Windows', model: 'Firefox 133' });
    expect(describeUserAgent('Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36')).toEqual({ os: 'Android 14', model: 'Chrome 131' });
  });
});
