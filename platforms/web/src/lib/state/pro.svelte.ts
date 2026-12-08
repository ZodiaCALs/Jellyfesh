// Jellyfesh Pro in Jellyfesh Web (ADR-0021, ADR-0032; docs/ui.md "The Pro sheet"): jf-web's Pro
// rules (core/jf-web/src/pro.rs: the core's own jf_licence::check) decide. This reads the owner's
// code list when they say so: a simple GET of a public file, with no code, no identifier, no cookie
// and no referrer (raw.githubusercontent.com answers a CORS preflight 403, so no headers of our
// own either). It keeps what the rules keep in local storage (the code's hash and last group,
// never the code), the code itself with the encrypted secrets (space `~pro`, which no plugin id
// can be), and opens the Pro sheet from any Pro action while Pro is inactive.

import type { Jf } from '../core/wasm';
import type { Store } from '../plugins/storage';

const KEPT = 'jellyfesh.pro-code';
/** Where earlier versions kept a licence key: forgotten (ADR-0032 §1). */
const OLD_LICENCE = 'jellyfesh.licence';
/** The secrets' space for the code: plugin ids never start with `~`. */
const SECRET_SPACE = '~pro';
/** The longest a timer waits before the status is looked at again (a sleeping computer's timers lag). */
const LONGEST_WAIT = 60 * 60 * 1000;

export type CodeError = 'Malformed' | 'NotListed' | 'Offline' | 'Unavailable' | 'Invalid';
export type CodeProblem = 'Offline' | 'Unavailable' | 'Invalid';
export type CodeState = 'On' | 'Checking' | 'Unchecked' | 'Paused' | 'Removed';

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
}

export interface ProSnapshot {
  active: boolean;
  source: ProSource;
  preview: boolean;
  /** Enter Code… is offered (always on the web). */
  codes: boolean;
  code: CodeStatus | null;
  /** Enter Code is reading the list. */
  entering: boolean;
  code_error: CodeError | null;
}

/** What reading the list gave: the HTTP status (0 when it could not be reached) and the text. */
export interface ListAnswer {
  status: number;
  body: string | null;
}

/** Reads the owner's list as the core does: a simple GET, nothing of ours sent along. */
export async function readList(url: string): Promise<ListAnswer> {
  try {
    const response = await fetch(url, { cache: 'no-cache', credentials: 'omit', referrerPolicy: 'no-referrer' });
    return { status: response.status, body: await response.text() };
  } catch {
    return { status: 0, body: null };
  }
}

type Plan = 'none' | 'check' | 'switch';

export class Pro {
  snapshot = $state.raw<ProSnapshot>({
    active: false,
    source: 'None',
    preview: false,
    codes: true,
    code: null,
    entering: false,
    code_error: null,
  });
  /** The Pro sheet is open. */
  sheet = $state(false);
  /** Enter Code is open. */
  codeSheet = $state(false);
  private readonly inner: InstanceType<Jf['Pro']>;
  private readonly url: string;
  private listeners = new Set<(active: boolean) => void>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private started = false;

  constructor(
    jf: Jf,
    private readonly store: Pick<Store, 'setSecret'>,
    private readonly now: () => number = () => Date.now(),
    private readonly read: (url: string) => Promise<ListAnswer> = readList,
  ) {
    let kept: string | undefined;
    try {
      kept = localStorage.getItem(KEPT) ?? undefined;
      localStorage.removeItem(OLD_LICENCE);
    } catch {
      // Storage blocked: nothing kept this visit.
    }
    this.inner = new jf.Pro(kept);
    this.url = jf.Pro.list_url();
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

  /** Enter Code: null once the code is kept, else why not. */
  async enter(code: string): Promise<CodeError | null> {
    const refused = this.inner.enter(code);
    this.refresh();
    if (refused) return refused as CodeError;
    const { status, body } = await this.read(this.url);
    const answer = JSON.parse(this.inner.entered(status, body ?? undefined, this.now())) as { ok: string } | { err: CodeError };
    this.save();
    this.refresh();
    this.schedule();
    if ('err' in answer) return answer.err;
    try {
      await this.store.setSecret(SECRET_SPACE, 'code', answer.ok);
    } catch {
      // Kept for its checks all the same: they need only its hash.
    }
    return null;
  }

  /** Check Again. */
  checkAgain(): Promise<void> {
    return this.run(this.inner.on_request() as Plan);
  }

  /** Remove Code: forgets it here and in the secrets. */
  async removeCode(): Promise<void> {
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

  /** Reads the list for `plan`, if any, and applies its answer. */
  private async run(plan: Plan): Promise<void> {
    if (plan !== 'none') {
      this.refresh();
      const { status, body } = await this.read(this.url);
      this.inner.apply(status, body ?? undefined, this.now());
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
  if (pro.preview || pro.source === 'Preview') return t('Pro features are free during the public beta.');
  const code = pro.code;
  if (!code) return t('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.');
  switch (code.state) {
    case 'On':
      return sameDay(code.checked_ms, now)
        ? t('Pro is on · code …-{suffix} · checked today', { suffix: code.suffix })
        : t('Pro is on · code …-{suffix} · checked {date}', { suffix: code.suffix, date: date(code.checked_ms) });
    case 'Checking':
      return t('Checking your code…');
    case 'Unchecked':
      return t('Couldn’t check your code; Pro stays on until {date}.', { date: date(code.until_ms ?? code.checked_ms) });
    case 'Paused':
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
  }
}

/** Check Again: the line is about a code whose last check failed. */
export function canCheckAgain(pro: ProSnapshot): boolean {
  return !pro.preview && !!pro.code && ['Unchecked', 'Paused', 'Checking'].includes(pro.code.state);
}

/** A refused code in the apps' words. */
export function codeErrorText(error: CodeError, t: (text: string) => string): string {
  switch (error) {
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
