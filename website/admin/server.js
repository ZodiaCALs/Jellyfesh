// The control panel's side of the Jellyfesh Pro server (ADR-0043, ADR-0054, ADR-0057 §5): its public
// status, and requests to its admin endpoint, each signed with the owner's list key (the key the page
// already holds), with the time and a random nonce so none can be replayed. There is no admin
// password: the server checks the signature with the owner's public keys. The server is the one the
// signed list names, else the one the site was built with (JF_PRO_SERVER_URL).

import { adminPayload, signAdmin } from './codes.js';
import { onWorkers } from './deploy.js';

/** What the panel needs of a server's `api` number (server/pro/src/index.ts): 3 has accounts. */
export const SERVER_API = 3;

/** What went wrong, for the page to say: network, refused, rate, old, taken, name, gone, or other. */
export class ServerError extends Error {
  constructor(kind, message, status = 0) {
    super(message);
    this.kind = kind;
    this.status = status;
  }
}

/** How long the page waits for the server, and for anything at all at an address. */
const TIMEOUT_MS = 20_000;
const KNOCK_MS = 8_000;

/** What a name can be, for the field that takes it and for one that can't be used. */
export const NAME_RULE = 'A name has 3 to 64 letters, numbers and . _ - @ +, without spaces. An email address fits.';

/**
 * What a server says about itself to anyone, `{api, keys, admin, list}`: whether it is a Jellyfesh
 * Pro server at all, its public key, whether it takes this page's requests, and the list it reads.
 */
export async function serverStatus(url, fetch = (...args) => globalThis.fetch(...args)) {
  let response;
  try {
    response = await fetch(`${url.replace(/\/+$/, '')}/v1/status`, {
      cache: 'no-store',
      credentials: 'omit',
      referrerPolicy: 'no-referrer',
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch {
    throw new ServerError('network', 'The Pro server could not be reached. Check the connection, then try again.');
  }
  const json = await response.json().catch(() => null);
  if (response.status === 429) throw new ServerError('rate', 'Too many requests to the Pro server just now. Wait a minute, then try again.', 429);
  if (!response.ok || json?.server !== 'jellyfesh-pro') {
    throw new ServerError('other', `What answers at ${url} is not a Jellyfesh Pro server (it answered ${response.status}).`, response.status);
  }
  return { api: json.api ?? 1, keys: json.keys ?? null, admin: json.admin === true, list: json.list ?? null };
}

/** Whether anything at all answers at `url` over https, whatever it is: its answer can't be read. Told
 * apart from nothing, it says where to look: at the tunnel, or at the server behind it. */
export async function answersAt(url, fetch = (...args) => globalThis.fetch(...args)) {
  try {
    await fetch(`${url}/v1/status`, { mode: 'no-cors', cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(KNOCK_MS) });
    return true;
  } catch {
    return false;
  }
}

export class ProServer {
  /** `url` is the server's address; `key` the signing key (codes.js signingKey); `fetch` and `now`
   * are the tests' to replace. */
  constructor({ url, key, fetch = (...args) => globalThis.fetch(...args), now = () => Date.now() }) {
    this.url = url.replace(/\/+$/, '');
    this.key = key;
    this.fetch = fetch;
    this.now = now;
  }

  /** Runs `op` with `fields` and returns the server's JSON. */
  async call(op, fields = {}) {
    const body = await signAdmin(adminPayload(op, fields, this.now()), this.key);
    let response;
    try {
      // Text, not JSON, so the browser sends it without a preflight; the server reads the JSON.
      response = await this.fetch(`${this.url}/v1/admin`, {
        method: 'POST',
        headers: { 'Content-Type': 'text/plain;charset=UTF-8' },
        body,
        cache: 'no-store',
        credentials: 'omit',
        referrerPolicy: 'no-referrer',
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
    } catch {
      throw new ServerError('network', 'The Pro server could not be reached. Check the connection, then try again.');
    }
    let json = null;
    try {
      json = await response.json();
    } catch {
      // An answer without JSON: said below.
    }
    if (response.ok && json) return json;
    const error = json?.error ?? '';
    if (response.status === 401 && error === 'clock') {
      throw new ServerError('refused', 'The Pro server refused the request: this computer’s clock is more than 5 minutes off. Set it right, then try again.', 401);
    }
    if (response.status === 401) {
      throw new ServerError('refused', `The Pro server refused this signing key (${error || 'not accepted'}): it accepts only the keys of JF_LICENCE_PUBLIC_KEYS it was deployed with.`, 401);
    }
    if (response.status === 403) {
      throw new ServerError('refused', `The Pro server doesn’t accept requests from this page’s address: ${onWorkers(this.url) ? 'deploy it again with JF_PRO_ADMIN_ORIGIN set to this page’s origin' : 'set ADMIN_ORIGINS to this page’s origin in its compose text (the repository’s variable JF_PRO_ADMIN_ORIGIN does it for every new image)'}.`, 403);
    }
    if (response.status === 429) throw new ServerError('rate', 'Too many requests to the Pro server just now. Wait a minute, then try again.', 429);
    if (error === 'unknown-op') {
      throw new ServerError('old', `The Pro server is from an earlier version and can’t answer this. ${onWorkers(this.url) ? 'Deploy it again' : 'Update it'} (the Server page).`, response.status);
    }
    if (error === 'taken') throw new ServerError('taken', 'There is an account with this name already (capital letters make no difference).', response.status);
    if (error === 'name') throw new ServerError('name', NAME_RULE, response.status);
    if (error === 'unknown-account') throw new ServerError('gone', 'The Pro server has no such account any more: it was deleted meanwhile. Reload to see what there is.', response.status);
    throw new ServerError('other', `The Pro server answered ${response.status}${error ? ` (${error})` : ''}.`, response.status);
  }

  /** Every code the server knows a device for: `[{hash, active, signed_out, last_ms}]`. */
  async summary() {
    return (await this.call('summary')).codes ?? [];
  }

  /** What the Overview shows, in one answer: the counts by code, system, version and place, the last
   * 30 days' uses and the newest events. */
  overview() {
    return this.call('overview');
  }

  /** Every session, the last used first, and the devices a limit kept out: all pages, up to `most`
   * sessions. `more`: there are others the server used longer ago. */
  async sessions(most = 5000) {
    const sessions = [];
    let refused = [];
    let now_ms = this.now();
    let before = null;
    do {
      const page = await this.call('sessions', before ? { before } : {});
      sessions.push(...(page.sessions ?? []));
      if (!before) {
        refused = page.refused ?? [];
        now_ms = page.now_ms ?? now_ms;
      }
      before = page.next ?? null;
    } while (before && sessions.length < most);
    return { now_ms, sessions, refused, more: before !== null };
  }

  /** A code's sessions, with everything the server recorded about each, and the devices its limit
   * kept out. */
  async devices(hash) {
    const { now_ms, devices, refused } = await this.call('devices', { hash });
    return { now_ms: now_ms ?? this.now(), devices: devices ?? [], refused: refused ?? [] };
  }

  /** A page of the history, newest first: a code's (`hash`) or every code's; `next` asks for the
   * page after it (`before`). */
  async history({ hash = null, before = null } = {}) {
    const answer = await this.call('history', { ...(hash ? { hash } : {}), ...(before ? { before } : {}) });
    return { events: answer.events ?? [], next: answer.next ?? null };
  }

  /** The uses on each of the last `days` days, by system: of a code (`hash`) or of all of them. */
  async activity({ hash = null, days = 30 } = {}) {
    const answer = await this.call('activity', { days, ...(hash ? { hash } : {}) });
    return { now_ms: answer.now_ms ?? this.now(), days: answer.days ?? [] };
  }

  /** Signs `device` out of the code `hash`: it loses Pro at its next check. */
  async signOut(hash, device) {
    return (await this.call('sign_out', { hash, device })).signed_out === true;
  }

  /** Signs every device out of the code `hash`, or, with `lock`, those that showed another code than
   * the one with this lock; returns how many. */
  async signOutAll(hash, lock = null) {
    return (await this.call('sign_out', { hash, all: true, ...(lock ? { lock } : {}) })).devices ?? 0;
  }

  /**
   * Puts the owner's change into the code's history: added, expiry, limit_changed, removed,
   * restored, note or locked, with what it was and what it is now (ms or a device count, or null).
   * @param {string} hash
   * @param {string} kind
   * @param {number | null} [from]
   * @param {number | null} [to]
   */
  async log(hash, kind, from = null, to = null) {
    await this.call('log', { hash, kind, from, to });
  }

  /** Deletes everything the server keeps about the code (after Delete for Good). */
  async forget(hash) {
    await this.call('forget', { hash });
  }

  // ---- accounts (ADR-0057 §5) ----
  // `devices`, `history`, `activity`, `signOut` and `signOutAll` take an account's id as they take a
  // code's hash.

  /** Every account, the newest first, and who may make one (`sign_up`: code, open or off). */
  async accounts() {
    const answer = await this.call('accounts');
    return { now_ms: answer.now_ms ?? this.now(), sign_up: answer.sign_up ?? 'code', accounts: answer.accounts ?? [] };
  }

  /** Makes an account: its `id`, `name` and the `key` of its password, which the panel made, and what
   * the owner gives it. */
  async addAccount({ id, name, key, pro, pro_until_ms, devices, note }) {
    await this.call('account_add', { id, name, key, pro, pro_until_ms, devices, note });
  }

  /** Changes what `changes` names of `pro`, `pro_until_ms`, `devices`, `note` and `blocked`. Returns how
   * many devices blocking signed out. */
  async setAccount(id, changes) {
    return (await this.call('account_set', { id, ...changes })).devices ?? 0;
  }

  /** A new password for the account, as its `key`; with `signOut` its devices are signed out. Returns how
   * many were. */
  async setPassword(id, key, signOut) {
    return (await this.call('account_password', { id, key, sign_out: signOut })).devices ?? 0;
  }

  /** Deletes the account and everything recorded about it. */
  async forgetAccount(id) {
    await this.call('account_forget', { id });
  }

  /** Who may make accounts: who has a code (`code`), anyone (`open`), or only the owner (`off`). */
  async setSignUp(value) {
    await this.call('sign_up', { value });
  }
}
