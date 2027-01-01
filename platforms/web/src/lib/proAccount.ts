// What the page says of a Jellyfesh Pro account: the line under Jellyfesh Pro, why something failed, and a
// device's two lines. The tables of docs/accounts.md are this file; the rules are jf-web's.

import type { AccountDevice, AccountError, ProAccount, ProSnapshot } from './state/pro.svelte';

type Say = (text: string, args?: Record<string, string>) => string;

/** Whether two moments fall on the same calendar day here. */
export function sameDay(a: number, b: number): boolean {
  return new Date(a).toDateString() === new Date(b).toDateString();
}

/** The last moment something with this end works: its day is the one the apps name. */
export function lastDay(expiresMs: number): number {
  return expiresMs - 1;
}

/** Who is signed in, and how its Pro stands. `date` writes a moment as the page's medium date. */
export function accountText(account: ProAccount, t: Say, date: (ms: number) => string, now: number = Date.now()): string {
  const { name } = account;
  switch (account.state) {
    case 'On':
      return sameDay(account.checked_ms, now)
        ? t('Signed in as {name} · Pro is on · checked today', { name })
        : t('Signed in as {name} · Pro is on · checked {date}', { name, date: date(account.checked_ms) });
    case 'NoPro':
      return t('Signed in as {name}. This account has no Pro yet.', { name });
    case 'Checking':
      return t('Checking your account…');
    case 'Unchecked':
      return t('Couldn’t check your account; Pro stays on until {date}.', { date: date(account.until_ms ?? account.checked_ms) });
    case 'Paused':
      switch (account.problem ?? 'Offline') {
        case 'Unavailable':
          return t('Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later.');
        case 'Invalid':
          return t('Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.');
        default:
          return t('Pro is paused: connect to the internet so Jellyfesh can check your account.');
      }
    case 'Expired':
      return t('Signed in as {name}. Pro of this account ended on {date}.', { name, date: date(lastDay(account.expires_ms ?? account.checked_ms)) });
    case 'SignedOut':
      return t('This device was signed out of {name}, so Pro is off. Sign in again to use it here.', { name });
  }
}

/** The line under it while the account's Pro works and has an end, or null. */
export function accountEndText(account: ProAccount, t: Say, date: (ms: number) => string): string | null {
  if (account.expires_ms === null || (account.state !== 'On' && account.state !== 'Unchecked')) return null;
  return t('Pro of this account works until {date}.', { date: date(lastDay(account.expires_ms)) });
}

/** Why Check Again brought nothing for an account without Pro, or whose Pro ended; null while nothing failed. */
export function accountProblemText(account: ProAccount, t: Say): string | null {
  if (!account.problem || (account.state !== 'NoPro' && account.state !== 'Expired')) return null;
  return accountErrorText(account.problem, t);
}

/** Sign In… is offered: nobody is signed in and nothing else gives Pro, or this browser was signed out from
 *  elsewhere. */
export function canSignIn(pro: ProSnapshot): boolean {
  if (!pro.accounts || pro.preview) return false;
  return pro.account ? pro.account.state === 'SignedOut' : !pro.active;
}

/** Why something wasn't done. `devices`: how many the account is signed in on; `waitMs`: how long the server wants
 *  to be left alone. */
export function accountErrorText(error: AccountError, t: Say, { devices = 0, waitMs = null }: { devices?: number; waitMs?: number | null } = {}): string {
  switch (error) {
    case 'Name':
      return t('This name can’t be used. Use 3 to 64 letters, numbers and . _ - @ +, without spaces.');
    case 'Password':
      return t('Use at least 8 characters for the password.');
    case 'Wrong':
      return t('That name or password isn’t right.');
    case 'Taken':
      return t('This name is taken. Choose another, or sign in if it is yours.');
    case 'Closed':
      return t('New accounts are made by the seller. Ask them for one.');
    case 'CodeNeeded':
      return t('To make an account, enter your Jellyfesh Pro code.');
    case 'CodeInvalid':
      return t('This code can’t be used for an account. Check it, or ask the seller.');
    case 'CodeTaken':
      return t('This code belongs to another account. Sign in to that one.');
    case 'Limit':
      return t('This account is signed in on as many devices as it allows ({count}). Choose one to sign out:', { count: String(devices) });
    case 'Blocked':
      return t('This account can’t sign in now. Ask the seller.');
    case 'TooManyTries': {
      const count = Math.max(1, Math.ceil((waitMs ?? 0) / 60_000));
      return t('Too many tries. Try again in {count} minutes.', { count: String(count) });
    }
    case 'Full':
      return t('No new accounts can be made right now. Try again later, or enter a code.');
    case 'NoServer':
      return t('Accounts aren’t set up yet. Enter a code instead.');
    case 'Offline':
      return t('Couldn’t sign in: connect to the internet and try again.');
    case 'Unavailable':
      return t('Couldn’t sign in: the Jellyfesh Pro server didn’t answer. Try again later.');
    case 'Invalid':
      return t('Couldn’t sign in: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.');
  }
}

/** "Devices (2 of 3)", or "Devices" while any number may be signed in. */
export function devicesText(account: ProAccount, shown: number | null, t: Say): string {
  if (account.limit === null) return t('Devices');
  return t('Devices ({count} of {limit})', { count: String(shown ?? account.devices), limit: String(account.limit) });
}

/** What is known of a device: "Chrome 131 · Linux". */
export function deviceName(device: AccountDevice): string {
  return [device.model, device.os].filter(Boolean).join(' · ') || device.platform;
}

const UNITS: [unit: Intl.RelativeTimeFormatUnit, ms: number][] = [
  ['year', 365 * 86_400_000],
  ['month', 30 * 86_400_000],
  ['week', 7 * 86_400_000],
  ['day', 86_400_000],
  ['hour', 3_600_000],
  ['minute', 60_000],
];

/** How long ago something was, in a language's own words: "yesterday", "3 hours ago", "now". */
export function ago(ms: number, language: string, now: number = Date.now()): string {
  const words = new Intl.RelativeTimeFormat(language, { numeric: 'auto' });
  const since = Math.max(0, now - ms);
  for (const [unit, length] of UNITS) if (since >= length) return words.format(-Math.floor(since / length), unit);
  return words.format(0, 'second');
}

/** "Jellyfesh 0.2.0 · last used yesterday". */
export function deviceUse(device: AccountDevice, t: Say, language: string, now: number = Date.now()): string {
  return t('Jellyfesh {version} · last used {time}', { version: device.app, time: ago(device.last_ms, language, now) });
}

/** The picture of a device (components/Icon.svelte). */
export function deviceIcon(platform: string): string {
  switch (platform) {
    case 'macos':
      return 'laptop';
    case 'android':
    case 'ios':
      return 'phone';
    case 'web':
      return 'globe';
    default:
      return 'desktop';
  }
}

/** This browser before the others. */
export function ownFirst(devices: readonly AccountDevice[]): AccountDevice[] {
  return [...devices.filter((device) => device.this_device), ...devices.filter((device) => !device.this_device)];
}
