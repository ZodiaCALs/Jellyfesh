// Jellyfesh Pro codes in the page (ADR-0032): the Pro state with jf-web (the wasm build, `npm run
// wasm`), a fake code list signed by the controller's own code with the TEST SEED [7; 32] (key id
// 3, never a release key), a fake clock and a fake secret store; and the words of the status line
// and of each refusal. The list checks need a build that knows the test key, as web.yml builds it
// for the tests (JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63…).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import * as codes from '../../../../website/admin/codes.js';
import type { Jf } from '../../src/lib/core/wasm';
import { canCheckAgain, codeErrorText, type ListAnswer, Pro, type ProSnapshot, statusText } from '../../src/lib/state/pro.svelte';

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

/** A visit at `now()`, answering reads with `answer()`; the secrets it keeps go to `secrets`. */
function visit(now: () => number, answer: () => Promise<ListAnswer>, secrets = new Map<string, string | null>()) {
  const reads: string[] = [];
  const pro = new Pro(jf as unknown as Jf, { setSecret: async (space, name, value) => void secrets.set(`${space}/${name}`, value) }, now, async (url) => {
    reads.push(url);
    return answer();
  });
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
    const base: ProSnapshot = { active: false, source: 'None', preview: false, codes: true, code: null, entering: false, code_error: null };
    const code = { suffix: 'ABCDE', active: true, checked_ms: T0, until_ms: null, problem: null, check_at_launch: true } as const;
    expect(statusText(base, t, date, T0)).toBe('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.');
    expect(statusText({ ...base, preview: true, source: 'Preview' }, t, date, T0)).toBe('Pro features are free during the public beta.');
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
  });
});
