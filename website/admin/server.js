// The control panel's side of the Jellyfesh Pro server (ADR-0043, ADR-0054): its public status, and
// requests to its admin endpoint, each signed with the owner's list key (the key the page already
// holds), with the time and a random nonce so none can be replayed. There is no admin password: the
// server checks the signature with the owner's public keys. The server is the one the signed list
// names, else the one the site was built with (JF_PRO_SERVER_URL).

import { adminPayload, signAdmin } from './codes.js';

/** What the panel needs of a server's `api` number (server/pro/src/index.ts). */
export const SERVER_API = 2;

/** What went wrong, for the page to say: network, refused, rate, old, or other. */
export class ServerError extends Error {
  constructor(kind, message, status = 0) {
    super(message);
    this.kind = kind;
    this.status = status;
  }
}

/** How long the page waits for the server. */
const TIMEOUT_MS = 20_000;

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
      throw new ServerError('refused', 'The Pro server doesn’t accept requests from this page’s address: deploy it again with JF_PRO_ADMIN_ORIGIN set to this page’s origin.', 403);
    }
    if (response.status === 429) throw new ServerError('rate', 'Too many requests to the Pro server just now. Wait a minute, then try again.', 429);
    if (error === 'unknown-op') {
      throw new ServerError('old', 'The Pro server is from an earlier version and can’t answer this. Deploy it again (the Server page).', response.status);
    }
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
}
