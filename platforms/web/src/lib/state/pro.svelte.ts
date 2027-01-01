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
//
// Accounts (ADR-0057; docs/accounts.md) are the same rules' (core/jf-web/src/pro/accounts.rs): the page
// makes the key of a password (proKey.ts: the password never leaves it), fetches what each step asks,
// keeps this browser's secret for the account with the encrypted secrets, and keeps no password. The
// account's checks go beside the code's.

import type { Jf } from '../core/wasm';
import type { Store } from '../plugins/storage';
import { accountText, lastDay, sameDay } from '../proAccount';
import { describeDevice, type DeviceDescription } from './proDevice';
import { accountKey } from './proKey';

const KEPT = 'jellyfesh.pro-code';
/** Where earlier versions kept a licence key: forgotten (ADR-0032 §1). */
const OLD_LICENCE = 'jellyfesh.licence';
/** The secrets' space for the code: plugin ids never start with `~`. */
const SECRET_SPACE = '~pro';
/** The longest a timer waits before the status is looked at again (a sleeping computer's timers lag). */
const LONGEST_WAIT = 60 * 60 * 1000;

/** `Taken`: this browser is signed in to an account whose Pro works, and the code belongs to another
 * account (ADR-0057). */
export type CodeError = 'Malformed' | 'NotListed' | 'Offline' | 'Unavailable' | 'Invalid' | 'Limit' | 'Expired' | 'Taken';
export type CodeProblem = 'Offline' | 'Unavailable' | 'Invalid';
export type CodeState = 'On' | 'Checking' | 'Unchecked' | 'Paused' | 'Removed' | 'Expired' | 'SignedOut';

export type ProSource = 'None' | 'Preview' | { Code: { suffix: string } } | { Account: { name: string } };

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
  /** Sign In… is offered, before Enter Code… (ADR-0057; always on the web). */
  accounts: boolean;
  /** The account this browser is signed in to, or was until the server said otherwise. A code may be
   * kept beside it: `source` says which one gives Pro. */
  account: ProAccount | null;
  /** What is being done with accounts now. */
  account_task: AccountTask | null;
  /** Why the last thing done with accounts failed, until the next try or `forgetAccountError`. */
  account_error: AccountError | null;
  /** With account_error TooManyTries: how long to wait, in ms. */
  account_wait_ms: number | null;
  /** The devices the account is signed in on, the last used first: after `loadAccountDevices`, and with
   * account_error Limit, when one of them has to go for this browser. */
  account_devices: AccountDevice[] | null;
  /** Who makes accounts, once the server said it (`lookForAccounts`). */
  sign_up: SignUp | null;
}

/** How the account this browser is signed in to stands: its Pro works (On); it has none (NoPro); the
 * last check failed and Pro stays on until `until_ms` (Unchecked), or checks failed for 14 days
 * (Paused); its Pro ended (Expired); or this browser was signed out of it (SignedOut). */
export type AccountState = 'On' | 'NoPro' | 'Checking' | 'Unchecked' | 'Paused' | 'Expired' | 'SignedOut';

/** The account this browser is signed in to (the core's ProAccount). */
export interface ProAccount {
  name: string;
  state: AccountState;
  active: boolean;
  /** When the server last answered for it. */
  checked_ms: number;
  /** While Unchecked: when Pro pauses. */
  until_ms: number | null;
  /** Why the last check failed, until one succeeds; null while On or SignedOut. */
  problem: CodeProblem | null;
  /** When the account's Pro ends; while Expired, when it ended. Null: it has no end. */
  expires_ms: number | null;
  /** How many devices are signed in, this one among them. */
  devices: number;
  /** How many may be; null: any number. */
  limit: number | null;
  /** Its Pro comes from a code that is joined to it. */
  from_code: boolean;
  /** The seller made its password: ask the person to choose their own. */
  temporary_password: boolean;
}

/** A device that is signed in to the account, or with its code (the core's AccountDevice). */
export interface AccountDevice {
  /** For `signOutAccountDevices` and `signInAccount`; never shown. */
  id: string;
  platform: string;
  /** "macOS 15.2"; may be empty. */
  os: string;
  /** "Mac14,2", "Chrome 131"; may be empty. */
  model: string;
  /** The Jellyfesh version it has; may be empty. */
  app: string;
  first_ms: number;
  last_ms: number;
  this_device: boolean;
}

/** What is being done with accounts; SigningOut is of other devices. */
export type AccountTask = 'LookingUp' | 'SigningIn' | 'Making' | 'ChangingPassword' | 'LoadingDevices' | 'SigningOut' | 'Deleting';

/** Why it wasn't done (docs/accounts.md has the words). */
export type AccountError =
  | 'Name'
  | 'Password'
  | 'Wrong'
  | 'Taken'
  | 'Closed'
  | 'CodeNeeded'
  | 'CodeInvalid'
  | 'CodeTaken'
  | 'Limit'
  | 'Blocked'
  | 'TooManyTries'
  | 'Full'
  | 'NoServer'
  | 'Offline'
  | 'Unavailable'
  | 'Invalid';

/** Who makes accounts: anyone (Open), whoever has a code (WithCode), or only the seller (Closed). */
export type SignUp = 'Open' | 'WithCode' | 'Closed';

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

/** What jf-web leaves to the page after an answer: requests whose answers can be left unread, and
 * secrets to keep or (null) to forget. */
interface Errands {
  send: ProRequest[];
  secrets: ['account' | 'code', string | null][];
}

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
    accounts: true,
    account: null,
    account_task: null,
    account_error: null,
    account_wait_ms: null,
    account_devices: null,
    sign_up: null,
  });
  /** The Pro sheet is open. */
  sheet = $state(false);
  /** Enter Code is open. */
  codeSheet = $state(false);
  /** Sign In This Device is open; it goes with the offer. */
  signInSheet = $state(false);
  /** Sign In to Jellyfesh Pro is open. */
  accountSheet = $state(false);
  /** Your Account is open; `password`: where another password is chosen. */
  yourAccount = $state<'account' | 'password' | null>(null);
  private readonly inner: InstanceType<Jf['Pro']>;
  private listeners = new Set<(active: boolean) => void>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private accountTimer: ReturnType<typeof setTimeout> | undefined;
  private started = false;
  /** What is being done with accounts, each once. */
  private readonly acting = new Map<AccountTask, Promise<AccountError | null>>();
  /** What waits for the key of its password, before jf-web hears of it. */
  private preparing: AccountTask | null = null;
  /** The page's errands, one after another. */
  private errands: Promise<void> = Promise.resolve();
  /** The browser described for the Pro server (Client Hints answer asynchronously). */
  private readonly described: Promise<void>;

  constructor(
    private readonly jf: Jf,
    private readonly store: Pick<Store, 'setSecret' | 'load' | 'keepsSecrets'>,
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

  /** The visit's check (ADR-0032 §3), in the background: the page never waits for it. The account's is
   * beside it (ADR-0057 §6). */
  async start(): Promise<void> {
    if (!this.started && typeof window !== 'undefined') {
      this.started = true;
      window.addEventListener('online', () => {
        void this.run(this.inner.network_back() as Plan);
        void this.runAccount(this.inner.account_network_back(this.now()) as Plan);
      });
    }
    await Promise.all([this.run(this.inner.at_launch(this.now()) as Plan), this.startAccount()]);
  }

  private async startAccount(): Promise<void> {
    if (!this.snapshot.account) return;
    try {
      this.inner.set_account_secret(await this.secret('account'), this.store.keepsSecrets);
    } catch {
      // Unreadable now: a check that fails, not a sign-in that is gone.
      this.inner.set_account_secret(undefined, false);
    }
    await this.runAccount(this.inner.account_at_launch(this.now()) as Plan);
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

  /** Fetches what Enter Code or Sign In This Device waits for, until it is over. `ok` is null for a code
   * that is the account's now: none is kept here. */
  private async finishEntry(): Promise<{ ok: string | null } | { err: CodeError }> {
    for (;;) {
      const { status, body } = await this.fetchAsked();
      const answer = JSON.parse(this.inner.entered(status, body ?? undefined, this.now())) as { ok: string | null } | { err: CodeError } | { again: true };
      this.save();
      this.refresh();
      // The server didn't answer, so the list is read to see whether it has moved.
      if ('again' in answer) continue;
      if ('ok' in answer && answer.ok !== null) this.keep('code', answer.ok);
      this.runErrands();
      this.schedule();
      return answer;
    }
  }

  /** What the page's secrets have under `name`. */
  private async secret(name: 'account' | 'code'): Promise<string | undefined> {
    return (await this.store.load(SECRET_SPACE)).secrets.find(([key]) => key === name)?.[1];
  }

  /** Keeps a secret, or forgets it, after whatever was to be kept before. */
  private keep(name: 'account' | 'code', value: string | null) {
    this.errands = this.errands.then(async () => {
      try {
        await this.store.setSecret(SECRET_SPACE, name, value);
      } catch {
        // Kept for this visit all the same: a code's checks need only its hash, and jf-web has the
        // account's secret.
      }
    });
  }

  /** Does what jf-web leaves to the page after an answer. */
  private runErrands() {
    const { send, secrets } = JSON.parse(this.inner.errands()) as Errands;
    for (const request of send) void this.send(request).catch(() => {});
    for (const [name, value] of secrets) this.keep(name, value);
  }

  /** Enter Code: null once the code is kept, else why not (with Limit, `snapshot.devices_in_use`
   * says how many devices the code is signed in on). A code kept can still wait for Sign In This
   * Device: `snapshot.active` says whether Pro is on. While this browser is signed in to an account, the
   * code is joined to it. */
  async enter(code: string): Promise<CodeError | null> {
    const refused = this.inner.enter(code);
    this.refresh();
    if (refused) return refused as CodeError;
    const answer = await this.finishEntry();
    await this.errands;
    return 'err' in answer ? answer.err : null;
  }

  /** Sign In This Device (ADR-0054 §2), with the code kept with the secrets. `snapshot.sign_in` is
   * null once this browser is signed in, else says why not: `error`, or `code_needed` when the code
   * must be entered again. */
  async signIn(): Promise<void> {
    if (!this.snapshot.sign_in || this.snapshot.sign_in.signing_in || this.snapshot.entering) return;
    // (Unreadable: the person enters it again.)
    const starts = this.inner.sign_in(await this.secret('code').catch(() => undefined));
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

  /** Check Again: the code, and the account. */
  async checkAgain(): Promise<void> {
    await Promise.all([
      this.run(this.inner.on_request() as Plan),
      this.runAccount(this.inner.account_on_request(this.now()) as Plan),
    ]);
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
    this.keep('code', null);
    await this.errands;
  }

  // ---- accounts (ADR-0057; docs/accounts.md) -----------------------------------------------------
  //
  // Each answers null once it is done, else why it wasn't: also in `snapshot.account_error`. Asked for
  // again while it runs, it is the same one, with the same answer: a button pressed twice does no harm.

  /** Sign In… was opened: finds the Pro server and asks it who makes accounts (`snapshot.sign_up`).
   * Nothing about the person is sent. */
  lookForAccounts(): Promise<AccountError | null> {
    return this.act('LookingUp', async () => () => this.inner.look_for_accounts());
  }

  /** Sign In. `insteadOf` is a device of `snapshot.account_devices` to sign out first, after Limit. */
  signInAccount(name: string, password: string, insteadOf?: string): Promise<AccountError | null> {
    return this.act('SigningIn', async () => {
      const [key, code] = [await accountKey(this.jf, name, password), await this.keptCode()];
      return () => this.inner.sign_in_account(name, key, insteadOf, code, this.now());
    });
  }

  /** Make an Account, and sign this browser in to it, with the code that was typed or the one kept here.
   * After Limit the account was made all the same: `signInAccount` with `insteadOf` goes on. */
  makeAccount(name: string, password: string, typed?: string): Promise<AccountError | null> {
    return this.act('Making', async () => {
      const [key, code] = [await accountKey(this.jf, name, password), await this.keptCode()];
      return () => this.inner.make_account(name, key, typed, code, this.now());
    });
  }

  /** Change Password…; the account's other devices stay signed in. */
  changeAccountPassword(current: string, next: string): Promise<AccountError | null> {
    const name = this.snapshot.account?.name ?? '';
    return this.act('ChangingPassword', async () => {
      const [key, newKey] = [await accountKey(this.jf, name, current), await accountKey(this.jf, name, next)];
      return () => this.inner.change_account_password(key, newKey);
    });
  }

  /** Loads `snapshot.account_devices`. */
  loadAccountDevices(): Promise<AccountError | null> {
    return this.act('LoadingDevices', async () => () => this.inner.load_account_devices());
  }

  /** Signs another device out of the account (its `id`), or all others. */
  signOutAccountDevices(device?: string): Promise<AccountError | null> {
    return this.act('SigningOut', async () => () => this.inner.sign_out_account_devices(device));
  }

  /** Delete Account…: the account, its devices and its history, at once. */
  deleteAccount(password: string): Promise<AccountError | null> {
    const name = this.snapshot.account?.name ?? '';
    return this.act('Deleting', async () => {
      const key = await accountKey(this.jf, name, password);
      return () => this.inner.delete_account(key);
    });
  }

  /** Sign Out: this browser leaves the account at once, offline too. */
  async leaveAccount(): Promise<void> {
    this.inner.leave_account();
    clearTimeout(this.accountTimer);
    this.runErrands();
    this.save();
    this.refresh();
    await this.errands;
  }

  /** `snapshot.account_error` was read, or its sheet closed. */
  forgetAccountError() {
    this.inner.forget_account_error();
    this.refresh();
  }

  /** The code kept with the secrets, which goes along into an account. */
  private keptCode(): Promise<string | undefined> {
    return this.secret('code').catch(() => undefined);
  }

  /** Does `task`, or waits for the one that runs: `prepare` makes the keys it needs, and says how it
   * starts. */
  private act(task: AccountTask, prepare: () => Promise<() => number | undefined>): Promise<AccountError | null> {
    const running = this.acting.get(task);
    if (running) return running;
    const act = this.follow(task, prepare).finally(() => this.acting.delete(task));
    this.acting.set(task, act);
    return act;
  }

  /** Starts something with an account, and fetches what it asks until it is over. */
  private async follow(task: AccountTask, prepare: () => Promise<() => number | undefined>): Promise<AccountError | null> {
    // (The look-up of an open sheet needs no key, and isn't shown over what the person does in it.)
    if (task !== 'LookingUp') this.preparing = task;
    this.refresh();
    let start: () => number | undefined;
    try {
      start = await prepare();
    } finally {
      if (this.preparing === task) this.preparing = null;
      this.refresh();
    }
    const number = start();
    this.refresh();
    if (number === undefined) return this.snapshot.account_error;
    await this.described;
    for (let more = true; more; ) {
      const request = this.inner.act_request(number);
      this.save();
      const { status, body } = request === undefined ? { status: 0, body: null } : await this.send(JSON.parse(request) as ProRequest);
      more = this.inner.act_answered(number, status, body ?? undefined, this.now());
      this.runErrands();
      this.save();
      this.refresh();
    }
    this.schedule();
    await this.errands;
    return this.snapshot.account_error;
  }

  /** `run` for the account's check. */
  private async runAccount(plan: Plan): Promise<void> {
    let steps = 0;
    await this.described;
    while (plan !== 'none' && steps++ < MAX_STEPS) {
      this.refresh();
      const request = this.inner.account_request();
      const { status, body } = request === undefined ? { status: 0, body: null } : await this.send(JSON.parse(request) as ProRequest);
      plan = this.inner.account_apply(status, body ?? undefined, this.now()) as Plan;
      this.runErrands();
      this.save();
    }
    this.save();
    this.refresh();
    this.schedule();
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
    clearTimeout(this.accountTimer);
    const now = this.now();
    const after = (wake: number | undefined, look: () => void) =>
      wake === undefined || wake === null ? undefined : setTimeout(look, Math.min(Math.max(wake - now, 0), LONGEST_WAIT));
    this.timer = after(this.inner.next_wake(now), () => void this.run(this.inner.at_wake(this.now()) as Plan));
    this.accountTimer = after(this.inner.account_next_wake(now), () => void this.runAccount(this.inner.account_at_wake(this.now()) as Plan));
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
    const snapshot = JSON.parse(this.inner.snapshot(this.now())) as ProSnapshot;
    this.snapshot = this.preparing ? { ...snapshot, account_task: this.preparing, account_error: null } : snapshot;
    if (!this.snapshot.sign_in) this.signInSheet = false;
    if (was !== this.snapshot.active) for (const listener of this.listeners) listener(this.snapshot.active);
  }
}

/**
 * The Jellyfesh Pro group's status line (docs/ui.md "Settings"; ADR-0032 §5): the account's, else the
 * code's. `date` writes a moment as the page's medium date.
 */
export function statusText(
  pro: ProSnapshot,
  t: (text: string, args?: Record<string, string>) => string,
  date: (ms: number) => string,
  now: number = Date.now(),
): string {
  if (pro.preview || pro.source === 'Preview') return t('Pro features are free in this preview build.');
  if (pro.account) return accountText(pro.account, t, date, now);
  return codeText(pro, t, date, now) ?? t('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.');
}

/** What the checks said of the code that is kept, or null without one. Beside an account without Pro it may be what
 * gives Pro. */
export function codeText(
  pro: ProSnapshot,
  t: (text: string, args?: Record<string, string>) => string,
  date: (ms: number) => string,
  now: number = Date.now(),
): string | null {
  const code = pro.code;
  if (!code) return null;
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

/** Check Again: a code whose last check failed, or that expired (an extension brings it back); an account that is not
 * simply on (one without Pro may have got it meanwhile), while this browser is signed in to it. */
export function canCheckAgain(pro: ProSnapshot): boolean {
  if (pro.preview) return false;
  const code = !!pro.code && ['Unchecked', 'Paused', 'Checking', 'Expired'].includes(pro.code.state);
  return code || (!!pro.account && pro.account.state !== 'On' && pro.account.state !== 'SignedOut');
}

/** One of them is being checked now. */
export function isChecking(pro: ProSnapshot): boolean {
  return pro.code?.state === 'Checking' || pro.account?.state === 'Checking';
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
    case 'Taken':
      return t('This code belongs to another account. Sign in to that one.');
    case 'Offline':
      return t('Couldn’t check the code: connect to the internet and try again.');
    case 'Unavailable':
      return t('Couldn’t check the code: Jellyfesh couldn’t get the code list. Try again later.');
    case 'Invalid':
      return t('Couldn’t check the code: the code list couldn’t be verified. Update Jellyfesh, then try again.');
  }
}
