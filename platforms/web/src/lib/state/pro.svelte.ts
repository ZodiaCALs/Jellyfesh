// Jellyfesh Pro in Jellyfesh Web (ADR-0021, ADR-0032, ADR-0043, ADR-0054; docs/ui.md "The Pro
// sheet"): jf-web's Pro rules (core/jf-web/src/pro.rs: the core's own jf_licence::check) decide, and
// say what to fetch. While no Pro server is known, that is the owner's code list: a simple GET of a
// public file, with no code, no identifier, no cookie and no referrer (raw.githubusercontent.com
// answers a CORS preflight 403, so no headers of our own either). With one (the list names it), Enter
// Code, Sign In This Device and a signed-in browser's checks POST to it the body jf-web makes (the
// code's hash and proof, never the code; this browser's random id; a nonce; and the browser as
// proDevice.ts describes it), as text so the browser needs no preflight; Remove Code tells it this
// browser leaves the code. It keeps what the rules keep in local storage (the code's hash, proof and
// last group, the server and the browser's id, never the code), the code itself with the encrypted
// secrets (space `~pro`, which no plugin id can be), and opens the Pro sheet from any Pro action while
// Pro is inactive.

import type { Jf } from '../core/wasm';
import type { Store } from '../plugins/storage';
import { describeDevice, type DeviceDescription } from './proDevice';

const KEPT = 'jellyfesh.pro-code';
/** Where earlier versions kept a licence key: forgotten (ADR-0032 §1). */
const OLD_LICENCE = 'jellyfesh.licence';
/** The secrets' space for the code: plugin ids never start with `~`. */
const SECRET_SPACE = '~pro';
/** The longest a timer waits before the status is looked at again (a sleeping computer's timers lag). */
const LONGEST_WAIT = 60 * 60 * 1000;

export type CodeError = 'Malformed' | 'NotListed' | 'Offline' | 'Unavailable' | 'Invalid' | 'Limit' | 'Expired';
export type CodeProblem = 'Offline' | 'Unavailable' | 'Invalid';
export type CodeState = 'On' | 'Checking' | 'Unchecked' | 'Paused' | 'Removed' | 'Expired' | 'SignedOut';

export type ProSource = 'None' | 'Preview' | { Code: { suffix: string } };

/** The code kept in this browser and what its checks said (jf_licence::check::CodeStatus). */
export interface CodeStatus {
  suffix: string;
  state: CodeState;
  active: boolean;
  checked_ms: number;
  until_ms: number | null;
  problem: CodeProblem | null;
  check_at_launch: boolean;
  /** When the code stops working, if it has an expiry (ADR-0043 §4). */
  expires_ms: number | null;
  /** This browser is signed in with the Pro server. */
  signed_in: boolean;
}

export interface ProSnapshot {
  active: boolean;
  source: ProSource;
  preview: boolean;
  /** Enter Code… is offered (always on the web). */
  codes: boolean;
  code: CodeStatus | null;
  /** Enter Code is waiting for its answer. */
  entering: boolean;
  code_error: CodeError | null;
  /** With code_error Limit: how many devices the code is signed in on. */
  devices_in_use: number | null;
  /** Entering a code signs this browser in with the Jellyfesh Pro server (Settings says what is sent). */
  signs_in: boolean;
  /** The offer to sign this browser in with it (ADR-0054), while there is one. */
  sign_in: ProSignIn | null;
}

/** The offer to sign this browser in with the Jellyfesh Pro server (the core's ProSignIn). */
export interface ProSignIn {
  /** When Pro pauses unless this browser signs in. */
  until_ms: number;
  /** Pro is paused until this browser signs in. */
  needed: boolean;
  /** The person hasn't seen the offer: show it now, by itself (Not Now is `putOffSignIn`). */
  prompt: boolean;
  /** The sign-in is running. */
  signing_in: boolean;
  /** Why the last try didn't sign this browser in, worded as Enter Code's refusals. */
  error: CodeError | null;
  /** With `error` Limit: how many devices the code is signed in on. */
  devices_in_use: number | null;
  /** The code isn't with the secrets any more: open Enter Code. */
  code_needed: boolean;
}

/** What jf-web asks the page to fetch: the list (GET) or the Pro server (POST, with its body). */
export interface ProRequest {
  method: 'GET' | 'POST';
  url: string;
  body: string | null;
  content_type: string | null;
}

/** What fetching gave: the HTTP status (0 when it could not be reached) and the text. */
export interface ListAnswer {
  status: number;
  body: string | null;
}

/** Fetches what jf-web asked for: the list as the core reads it (a simple GET, nothing of ours sent
 * along), or a POST to the Pro server with jf-web's body as text (a simple request: no preflight). */
export async function sendRequest(request: ProRequest): Promise<ListAnswer> {
  try {
    const response =
      request.method === 'POST'
        ? await fetch(request.url, {
            method: 'POST',
            headers: { 'Content-Type': request.content_type ?? 'text/plain;charset=UTF-8' },
            body: request.body ?? '',
            cache: 'no-store',
            credentials: 'omit',
            referrerPolicy: 'no-referrer',
          })
        : await fetch(request.url, { cache: 'no-cache', credentials: 'omit', referrerPolicy: 'no-referrer' });
    return { status: response.status, body: await response.text() };
  } catch {
    return { status: 0, body: null };
  }
}

type Plan = 'none' | 'check' | 'switch' | 'server';

/** The most answers one check follows: the switch, the server, the list it may have moved in, and
 * the server there. (A guard: the rules end sooner.) */
const MAX_STEPS = 6;

export class Pro {
  snapshot = $state.raw<ProSnapshot>({
    active: false,
    source: 'None',
    preview: false,
    codes: true,
    code: null,
    entering: false,
    code_error: null,
    devices_in_use: null,
    signs_in: false,
    sign_in: null,
  });
  /** The Pro sheet is open. */
  sheet = $state(false);
  /** Enter Code is open. */
  codeSheet = $state(false);
  /** Sign In This Device is open; it goes with the offer. */
  signInSheet = $state(false);
  private readonly inner: InstanceType<Jf['Pro']>;
  private listeners = new Set<(active: boolean) => void>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private started = false;
  /** The browser described for the Pro server (Client Hints answer asynchronously). */
  private readonly described: Promise<void>;

  constructor(
    jf: Jf,
    private readonly store: Pick<Store, 'setSecret' | 'load'>,
    private readonly now: () => number = () => Date.now(),
    private readonly send: (request: ProRequest) => Promise<ListAnswer> = sendRequest,
    describe: () => Promise<DeviceDescription> = describeDevice,
  ) {
    let kept: string | undefined;
    try {
      kept = localStorage.getItem(KEPT) ?? undefined;
      localStorage.removeItem(OLD_LICENCE);
    } catch {
      // Storage blocked: nothing kept this visit.
    }
    this.inner = new jf.Pro(kept);
    this.described = describe()
      .then(({ os, model }) => this.inner.set_device(os, model))
      .catch(() => {});
    this.refresh();
  }

  get active(): boolean {
    return this.snapshot.active;
  }

  /** The visit's check (ADR-0032 §3), in the background: the page never waits for it. */
  start(): Promise<void> {
    if (!this.started && typeof window !== 'undefined') {
      this.started = true;
      window.addEventListener('online', () => void this.run(this.inner.network_back() as Plan));
    }
    return this.run(this.inner.at_launch(this.now()) as Plan);
  }

  /** Runs `action` with Pro, or opens the Pro sheet. */
  require(action: () => void) {
    if (this.active) action();
    else this.sheet = true;
  }

  /** Fetches what jf-web asks for the step that waits, or says nothing waits (status 0). */
  private async fetchAsked(): Promise<ListAnswer> {
    await this.described;
    const request = this.inner.request();
    if (request === undefined || request === null) return { status: 0, body: null };
    return this.send(JSON.parse(request) as ProRequest);
  }

  /** Fetches what Enter Code or Sign In This Device waits for, until it is over. */
  private async finishEntry(): Promise<{ ok: string } | { err: CodeError }> {
    for (;;) {
      const { status, body } = await this.fetchAsked();
      const answer = JSON.parse(this.inner.entered(status, body ?? undefined, this.now())) as { ok: string } | { err: CodeError } | { again: true };
      this.save();
      this.refresh();
      // The server didn't answer, so the list is read to see whether it has moved.
      if ('again' in answer) continue;
      this.schedule();
      return answer;
    }
  }

  /** Enter Code: null once the code is kept, else why not (with Limit, `snapshot.devices_in_use`
   * says how many devices the code is signed in on). A code kept can still wait for Sign In This
   * Device: `snapshot.active` says whether Pro is on. */
  async enter(code: string): Promise<CodeError | null> {
    const refused = this.inner.enter(code);
    this.refresh();
    if (refused) return refused as CodeError;
    const answer = await this.finishEntry();
    if ('err' in answer) return answer.err;
    try {
      await this.store.setSecret(SECRET_SPACE, 'code', answer.ok);
    } catch {
      // Kept for its checks all the same: they need only its hash.
    }
    return null;
  }

  /** Sign In This Device (ADR-0054 §2), with the code kept with the secrets. `snapshot.sign_in` is
   * null once this browser is signed in, else says why not: `error`, or `code_needed` when the code
   * must be entered again. */
  async signIn(): Promise<void> {
    if (!this.snapshot.sign_in || this.snapshot.sign_in.signing_in || this.snapshot.entering) return;
    let code: string | undefined;
    try {
      code = (await this.store.load(SECRET_SPACE)).secrets.find(([name]) => name === 'code')?.[1];
    } catch {
      // Unreadable: the person enters it again.
    }
    const starts = this.inner.sign_in(code);
    this.refresh();
    if (starts) await this.finishEntry();
  }

  /** Sign In This Device…: the offer, or Enter Code where the code must be entered again. */
  openSignIn() {
    if (this.snapshot.sign_in?.code_needed) this.codeSheet = true;
    else if (this.snapshot.sign_in) this.signInSheet = true;
  }

  /** The offer was closed, in any way. */
  closeSignIn() {
    this.signInSheet = false;
    if (this.snapshot.sign_in) this.putOffSignIn();
  }

  /** Not Now: the offer was seen, so it isn't shown by itself again; Settings keeps it. */
  putOffSignIn() {
    this.inner.put_off_sign_in();
    this.save();
    this.refresh();
  }

  /** Check Again. */
  checkAgain(): Promise<void> {
    return this.run(this.inner.on_request() as Plan);
  }

  /** Remove Code: tells the Pro server this browser leaves the code (when there is one; its answer
   * isn't waited for), and forgets the code here and in the secrets. */
  async removeCode(): Promise<void> {
    const leave = this.inner.leave_request();
    if (leave) void this.send(JSON.parse(leave) as ProRequest).catch(() => {});
    this.inner.remove();
    clearTimeout(this.timer);
    this.save();
    this.refresh();
    try {
      await this.store.setSecret(SECRET_SPACE, 'code', null);
    } catch {
      // Nothing kept.
    }
  }

  onChange(listener: (active: boolean) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Fetches what `plan` needs and applies the answer, as long as an answer asks for more (a read of
   * the switch that finds it on asks the Pro server at once; a server that doesn't answer is looked up
   * in the list). */
  private async run(plan: Plan): Promise<void> {
    let steps = 0;
    while (plan !== 'none' && steps++ < MAX_STEPS) {
      this.refresh();
      const { status, body } = await this.fetchAsked();
      plan = this.inner.apply(status, body ?? undefined, this.now()) as Plan;
      this.save();
    }
    this.refresh();
    this.schedule();
  }

  /** The next look at the status: the grace period's end, or a retry while a check fails. */
  private schedule() {
    clearTimeout(this.timer);
    const now = this.now();
    const wake = this.inner.next_wake(now);
    if (wake === undefined || wake === null) return;
    this.timer = setTimeout(() => void this.run(this.inner.at_wake(this.now()) as Plan), Math.min(Math.max(wake - now, 0), LONGEST_WAIT));
  }

  private save() {
    try {
      localStorage.setItem(KEPT, this.inner.kept());
    } catch {
      // Kept for this visit only.
    }
  }

  private refresh() {
    const was = this.snapshot.active;
    this.snapshot = JSON.parse(this.inner.snapshot(this.now()));
    if (!this.snapshot.sign_in) this.signInSheet = false;
    if (was !== this.snapshot.active) for (const listener of this.listeners) listener(this.snapshot.active);
  }
}

/** Whether two moments fall on the same calendar day here. */
export function sameDay(a: number, b: number): boolean {
  return new Date(a).toDateString() === new Date(b).toDateString();
}

/**
 * The Jellyfesh Pro group's status line (docs/ui.md "Settings"; ADR-0032 §5). `date` writes a
 * moment as the page's medium date.
 */
export function statusText(
  pro: ProSnapshot,
  t: (text: string, args?: Record<string, string>) => string,
  date: (ms: number) => string,
  now: number = Date.now(),
): string {
  if (pro.preview || pro.source === 'Preview') return t('Pro features are free in this preview build.');
  const code = pro.code;
  if (!code) return t('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.');
  switch (code.state) {
    case 'On':
      if (code.signed_in) {
        return sameDay(code.checked_ms, now)
          ? t('Pro is on · code …-{suffix} · signed in on this device · checked today', { suffix: code.suffix })
          : t('Pro is on · code …-{suffix} · signed in on this device · checked {date}', { suffix: code.suffix, date: date(code.checked_ms) });
      }
      return sameDay(code.checked_ms, now)
        ? t('Pro is on · code …-{suffix} · checked today', { suffix: code.suffix })
        : t('Pro is on · code …-{suffix} · checked {date}', { suffix: code.suffix, date: date(code.checked_ms) });
    case 'Checking':
      return t('Checking your code…');
    case 'Unchecked':
      return t('Couldn’t check your code; Pro stays on until {date}.', { date: date(code.until_ms ?? code.checked_ms) });
    case 'Paused':
      if (pro.sign_in?.needed) return t('Pro is paused: sign in this device to use your code.');
      switch (code.problem ?? 'Offline') {
        case 'Unavailable':
          return t('Pro is paused: Jellyfesh couldn’t get the code list. Try again later.');
        case 'Invalid':
          return t('Pro is paused: the code list couldn’t be verified. Update Jellyfesh, then try again.');
        default:
          return t('Pro is paused: connect to the internet so Jellyfesh can check your code.');
      }
    case 'Removed':
      return t('This code was removed, so Pro is off.');
    case 'Expired':
      return t('This code expired on {date}, so Pro is off.', { date: date(lastDay(code.expires_ms ?? code.checked_ms)) });
    case 'SignedOut':
      return t('This device was signed out of this code, so Pro is off. Enter the code again to sign it back in.');
  }
}

/** The last moment a code with this expiry works: its day is the one the apps name. */
function lastDay(expiresMs: number): number {
  return expiresMs - 1;
}

/** The line under the status while a code with an expiry works (ADR-0043 §4), or null. */
export function expiryText(pro: ProSnapshot, t: (text: string, args?: Record<string, string>) => string, date: (ms: number) => string): string | null {
  const code = pro.code;
  if (pro.preview || !code || code.expires_ms === null || !['On', 'Checking', 'Unchecked', 'Paused'].includes(code.state)) return null;
  return t('This code works until {date}.', { date: date(lastDay(code.expires_ms)) });
}

/** The line under the status while Pro is on without this browser's sign-in (ADR-0054 §2), or null. */
export function signInText(pro: ProSnapshot, t: (text: string, args?: Record<string, string>) => string, date: (ms: number) => string): string | null {
  if (!pro.sign_in || pro.sign_in.needed) return null;
  return t('Sign in this device by {date} to keep Pro on.', { date: date(pro.sign_in.until_ms) });
}

/** What entering a code sends, in Settings and in Enter Code (ADR-0043 §7): the owner's list can name a
 * server while the page is open. */
export function sentText(pro: ProSnapshot, t: (text: string) => string): string | null {
  if (pro.preview || !pro.codes) return null;
  return pro.signs_in
    ? t(
        'Entering a code signs this device in with the Jellyfesh Pro server: Jellyfesh sends it a fingerprint of the code (never the code), a random ID for this installation, the device’s system and model, and the Jellyfesh version, and the server sees your IP address and approximate location. Checks at launch ask it again. Remove Code signs this device out.',
      )
    : t(
        'Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code. If the code signs devices in, Jellyfesh asks you first.',
      );
}

/** Check Again: the line is about a code whose last check failed, or that expired (an extension
 * brings it back). */
export function canCheckAgain(pro: ProSnapshot): boolean {
  return !pro.preview && !!pro.code && ['Unchecked', 'Paused', 'Checking', 'Expired'].includes(pro.code.state);
}

/** A refused code in the apps' words; `devices` is how many devices a code at its limit is signed in on. */
export function codeErrorText(error: CodeError, t: (text: string, args?: Record<string, string>) => string, devices: number | null = null): string {
  switch (error) {
    case 'Limit':
      return t('This code has reached its device limit ({count}). Remove it from one of its devices, or ask the seller to sign one out.', {
        count: String(devices ?? '?'),
      });
    case 'Expired':
      return t('This code has expired.');
    case 'Malformed':
      return t('That doesn’t look like a Jellyfesh code.');
    case 'NotListed':
      return t('This code isn’t valid. If you just got it, try again in a few minutes.');
    case 'Offline':
      return t('Couldn’t check the code: connect to the internet and try again.');
    case 'Unavailable':
      return t('Couldn’t check the code: Jellyfesh couldn’t get the code list. Try again later.');
    case 'Invalid':
      return t('Couldn’t check the code: the code list couldn’t be verified. Update Jellyfesh, then try again.');
  }
}
