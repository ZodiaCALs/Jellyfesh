// What the page says of a Jellyfesh Pro account (docs/accounts.md, whose tables these are): the line for each state,
// what stands under it, why something failed, a device's two lines, and when Sign In… and Check Again are offered.

import { describe, expect, it } from 'vitest';
import {
  accountEndText,
  accountErrorText,
  accountProblemText,
  accountText,
  ago,
  canSignIn,
  deviceName,
  devicesText,
  deviceUse,
  ownFirst,
} from '../../src/lib/proAccount';
import { type AccountDevice, type AccountState, canCheckAgain, type CodeStatus, isChecking, type ProAccount, type ProSnapshot, statusText } from '../../src/lib/state/pro.svelte';

const t = (text: string, args?: Record<string, string>) => text.replace(/\{(\w+)\}/g, (_, name: string) => args?.[name] ?? `{${name}}`);
const date = (ms: number) => new Date(ms).toISOString().slice(0, 10);
const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const NOW = new Date(2027, 0, 20, 15).getTime();

const account = (state: AccountState, more: Partial<ProAccount> = {}): ProAccount => ({
  name: 'Taro',
  state,
  active: state === 'On' || state === 'Unchecked',
  checked_ms: NOW - HOUR,
  until_ms: null,
  problem: null,
  expires_ms: null,
  devices: 2,
  limit: 3,
  from_code: false,
  temporary_password: false,
  ...more,
});
const code = (state: CodeStatus['state']): CodeStatus => ({
  suffix: 'JFWEB',
  state,
  active: state === 'On',
  checked_ms: NOW - HOUR,
  until_ms: null,
  problem: null,
  check_at_launch: true,
  expires_ms: null,
  signed_in: false,
});
const pro = (more: Partial<ProSnapshot> = {}): ProSnapshot => ({
  active: more.account?.active ?? more.code?.active ?? false,
  source: 'None',
  preview: false,
  codes: true,
  code: null,
  entering: false,
  code_error: null,
  devices_in_use: null,
  signs_in: true,
  sign_in: null,
  accounts: true,
  account: null,
  account_task: null,
  account_error: null,
  account_wait_ms: null,
  account_devices: null,
  sign_up: null,
  ...more,
});
const device = (more: Partial<AccountDevice>): AccountDevice => ({
  id: 'a',
  platform: 'macos',
  os: 'macOS 15.2',
  model: 'Mac14,2',
  app: '0.2.0',
  first_ms: NOW - 9 * DAY,
  last_ms: NOW - 2 * DAY,
  this_device: false,
  ...more,
});

describe('the line for an account', () => {
  it.each<[AccountState, Partial<ProAccount>, string]>([
    ['On', {}, 'Signed in as Taro · Pro is on · checked today'],
    ['On', { checked_ms: Date.UTC(2027, 0, 11, 12) }, 'Signed in as Taro · Pro is on · checked 2027-01-11'],
    ['NoPro', {}, 'Signed in as Taro. This account has no Pro yet.'],
    ['Checking', {}, 'Checking your account…'],
    ['Unchecked', { until_ms: Date.UTC(2027, 0, 25, 12) }, 'Couldn’t check your account; Pro stays on until 2027-01-25.'],
    ['Paused', {}, 'Pro is paused: connect to the internet so Jellyfesh can check your account.'],
    ['Paused', { problem: 'Unavailable' }, 'Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later.'],
    ['Paused', { problem: 'Invalid' }, 'Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.'],
    // The day of the last moment it worked: an end at midnight names the day before.
    ['Expired', { expires_ms: Date.UTC(2027, 0, 10) }, 'Signed in as Taro. Pro of this account ended on 2027-01-09.'],
    ['SignedOut', {}, 'This device was signed out of Taro, so Pro is off. Sign in again to use it here.'],
  ])('%s %o', (state, more, line) => {
    expect(accountText(account(state, more), t, date, NOW)).toBe(line);
    // It stands before a code's, which may be kept beside it.
    expect(statusText(pro({ account: account(state, more), code: code('On') }), t, date, NOW)).toBe(line);
  });

  it('says when its Pro ends while it works, and why a check brought nothing for one without', () => {
    const ends = { expires_ms: Date.UTC(2027, 5, 1) };
    expect(accountEndText(account('On', ends), t, date)).toBe('Pro of this account works until 2027-05-31.');
    expect(accountEndText(account('Unchecked', ends), t, date)).toBe('Pro of this account works until 2027-05-31.');
    for (const state of ['Expired', 'Paused', 'NoPro'] as const) expect(accountEndText(account(state, ends), t, date)).toBeNull();
    expect(accountEndText(account('On'), t, date)).toBeNull();
    expect(accountProblemText(account('NoPro', { problem: 'Offline' }), t)).toBe('Couldn’t sign in: connect to the internet and try again.');
    expect(accountProblemText(account('NoPro'), t)).toBeNull();
    // Its own line says it there.
    expect(accountProblemText(account('Paused', { problem: 'Offline' }), t)).toBeNull();
  });
});

describe('what is offered', () => {
  it('is Sign In… while nothing gives Pro, and again once signed out from elsewhere', () => {
    expect(canSignIn(pro())).toBe(true);
    expect(canSignIn(pro({ code: code('Removed') }))).toBe(true);
    expect(canSignIn(pro({ account: account('SignedOut') }))).toBe(true);
    expect(canSignIn(pro({ code: code('On') }))).toBe(false);
    for (const state of ['On', 'NoPro', 'Expired', 'Paused'] as const) expect(canSignIn(pro({ account: account(state) }))).toBe(false);
    expect(canSignIn(pro({ accounts: false }))).toBe(false);
    expect(canSignIn(pro({ preview: true, active: true }))).toBe(false);
  });

  it('is Check Again while an account isn’t simply on', () => {
    for (const state of ['NoPro', 'Checking', 'Unchecked', 'Paused', 'Expired'] as const) expect(canCheckAgain(pro({ account: account(state) })), state).toBe(true);
    for (const state of ['On', 'SignedOut'] as const) expect(canCheckAgain(pro({ account: account(state) })), state).toBe(false);
    // For a code beside it as before.
    expect(canCheckAgain(pro({ account: account('On'), code: code('Unchecked') }))).toBe(true);
    expect(canCheckAgain(pro({ code: code('On') }))).toBe(false);
    expect(isChecking(pro({ account: account('Checking') }))).toBe(true);
    expect(isChecking(pro({ account: account('NoPro') }))).toBe(false);
  });
});

describe('why something failed', () => {
  it('is said without saying which of the two was wrong', () => {
    expect(accountErrorText('Wrong', t)).toBe('That name or password isn’t right.');
    expect(accountErrorText('Limit', t, { devices: 3 })).toBe('This account is signed in on as many devices as it allows (3). Choose one to sign out:');
    for (const [waitMs, minutes] of [[null, 1], [1, 1], [60_000, 1], [60_001, 2], [15 * 60_000, 15]] as const) {
      expect(accountErrorText('TooManyTries', t, { waitMs })).toBe(`Too many tries. Try again in ${minutes} minutes.`);
    }
  });
});

describe('a device', () => {
  it('has its model and system, and when it was used last', () => {
    expect(deviceName(device({}))).toBe('Mac14,2 · macOS 15.2');
    expect(deviceName(device({ model: '', os: '' }))).toBe('macos');
    expect(deviceUse(device({}), t, 'en', NOW)).toBe('Jellyfesh 0.2.0 · last used 2 days ago');
    expect(deviceUse(device({ last_ms: NOW - 3 * HOUR }), t, 'ja', NOW)).toBe('Jellyfesh 0.2.0 · last used 3 時間前');
  });

  it('was used a while ago in the language’s own words', () => {
    for (const [past, words] of [
      [-5_000, 'now'],
      [59_000, 'now'],
      [60_000, '1 minute ago'],
      [HOUR * 23, '23 hours ago'],
      [DAY, 'yesterday'],
      [8 * DAY, 'last week'],
      [40 * DAY, 'last month'],
      [800 * DAY, '2 years ago'],
    ] as const) {
      expect(ago(NOW - past, 'en', NOW)).toBe(words);
    }
  });

  it('comes first when it is this one, and is counted against the account’s limit', () => {
    const list = [device({ id: 'a' }), device({ id: 'b', this_device: true }), device({ id: 'c' })];
    expect(ownFirst(list).map(({ id }) => id)).toEqual(['b', 'a', 'c']);
    expect(devicesText(account('On'), 2, t)).toBe('Devices (2 of 3)');
    expect(devicesText(account('On', { devices: 1 }), null, t)).toBe('Devices (1 of 3)');
    expect(devicesText(account('On', { limit: null }), 2, t)).toBe('Devices');
  });
});
