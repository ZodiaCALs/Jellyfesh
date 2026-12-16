// Jellyfesh Pro codes in the page (ADR-0032, ADR-0043): the Pro state with jf-web (the wasm build,
// `npm run wasm`), a fake code list signed by the controller's own code with the TEST SEED [7; 32]
// (key id 3, never a release key), a fake clock and a fake secret store; the page's side of a Pro
// server (the requests it sends, with a stand-in for jf-web: the test build has no server built in);
// the browser it describes; and the words of the status line, the expiry line, what is sent, and each
// refusal. The list checks need a build that knows the test key, as web.yml builds it for the tests
// (JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63…).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import * as codes from '../../../../website/admin/codes.js';
import type { Jf } from '../../src/lib/core/wasm';
import { canCheckAgain, codeErrorText, expiryText, type ListAnswer, Pro, type ProRequest, type ProSnapshot, sentText, statusText } from '../../src/lib/state/pro.svelte';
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

/** A visit at `now()`, answering what the page fetches with `answer()`; the secrets it keeps go to
 * `secrets`. */
function visit(now: () => number, answer: () => Promise<ListAnswer>, secrets = new Map<string, string | null>()) {
  const reads: string[] = [];
  const pro = new Pro(
    jf as unknown as Jf,
    { setSecret: async (space, name, value) => void secrets.set(`${space}/${name}`, value) },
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
    const base: ProSnapshot = { active: false, source: 'None', preview: false, codes: true, code: null, entering: false, code_error: null, devices_in_use: null, signs_in: false };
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
    expect(sentText(base, t)).toBe('Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code.');
    expect(sentText({ ...base, preview: true }, t)).toBeNull();
    expect(sentText({ ...base, codes: false }, t)).toBeNull();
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
  removed = false;
  constructor(plans: string[] = []) {
    this.plans = plans;
  }
  set_device(os: string, model: string) {
    this.device = [os, model];
  }
  snapshot() {
    return JSON.stringify({ active: false, source: 'None', preview: false, codes: true, code: null, entering: false, code_error: null, devices_in_use: null, signs_in: true });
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
    const pro = new Pro(fakeJf, { setSecret: async () => {} }, () => T0, async (request) => {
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
