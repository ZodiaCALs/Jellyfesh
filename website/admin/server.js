// The controller's side of the Jellyfesh Pro server (ADR-0043): requests to its admin endpoint,
// each signed with the owner's list key (the key the page already holds), with the time and a random
// nonce so none can be replayed. There is no admin password: the server checks the signature with
// the owner's public keys. Only the server's address (admin/config.json, JF_PRO_SERVER_URL) is
// contacted; the page's Content-Security-Policy allows it alongside GitHub's API.

import { adminPayload, signAdmin } from './codes.js';

/** What went wrong, for the page to say: network, refused, rate, or other. */
export class ServerError extends Error {
  constructor(kind, message, status = 0) {
    super(message);
    this.kind = kind;
    this.status = status;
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
    throw new ServerError('other', `The Pro server answered ${response.status}${error ? ` (${error})` : ''}.`, response.status);
  }

  /** Every code the server knows a device for: `[{hash, active, signed_out, last_ms}]`. */
  async summary() {
    return (await this.call('summary')).codes ?? [];
  }

  /** A code's devices, with everything the server recorded about each. */
  async devices(hash) {
    return (await this.call('devices', { hash })).devices ?? [];
  }

  /** A code's history, newest first. */
  async history(hash) {
    return (await this.call('history', { hash })).events ?? [];
  }

  /** Signs `device` out of the code `hash`: it loses Pro at its next check. */
  async signOut(hash, device) {
    return (await this.call('sign_out', { hash, device })).signed_out === true;
  }

  /**
   * Puts the owner's change into the code's history: added, expiry, limit_changed, removed,
   * restored or note, with what it was and what it is now (ms or a device count, or null).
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
