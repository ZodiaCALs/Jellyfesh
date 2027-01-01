// The Jellyfesh Pro server as far as accounts go (ADR-0057; docs/accounts.md), for a test that stands in for it at
// PRO_SERVER.url (./procodes.mjs, whose list names it). It knows the accounts a test gives it and the ones people make,
// keeps them in memory, and answers as the real one does (server/pro), signed with the TEST SEED of ./procodes.mjs.
// Names, passwords and devices are invented.

import { foldName, keyOf, newId } from '../../../../website/admin/accounts.js';
import { signed } from './procodes.mjs';

const DAY = 86_400_000;

/** A phone that is signed in to an account; `more` changes it. */
export function phone(more = {}) {
  const now = Date.now();
  return { device: 'fe'.repeat(16), platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.2.0', first_ms: now - 9 * DAY, last_ms: now - DAY - 3_600_000, ...more };
}

export class ProAccounts {
  /** Who makes accounts, in the server's words: `open`, `code`, or `off` (only the seller). */
  signUp = 'open';
  /** @type {any[]} */
  accounts = [];
  /** What was asked. @type {{ path: string, body: any }[]} */
  asked = [];
  /** Answers nothing until this resolves, and not at all while `away`. @type {Promise<void> | null} */
  held = null;
  away = false;
  /** The next request is refused with this: `wait`, `full`, `blocked`. @type {string | null} */
  refuses = null;

  /** An account as the seller makes one, with `password`. @returns {Promise<any>} */
  async make(name, password, more = {}) {
    const account = { id: newId(), name, key: await keyOf(name, password), pro: false, until_ms: null, limit: 3, code: false, temporary: false, devices: [], secrets: {}, ...more };
    this.accounts.push(account);
    return account;
  }

  /** Answers a request at `path`. */
  async answer(method, path, text) {
    this.asked.push({ path, body: text ? JSON.parse(text) : null });
    await this.held;
    if (this.away) return { status: 503, body: 'away' };
    if (method === 'GET' && path === '/v1/status') return { status: 200, body: JSON.stringify({ server: 'jellyfesh-pro', api: 3, accounts: { sign_up: this.signUp } }) };
    const body = JSON.parse(text);
    const now = Date.now();
    const read = { check_at_launch: true, list_ms: now };
    const known = (account) => account && account.secrets[body.device] === body.proof;
    const byId = this.accounts.find((account) => account.id === body.hash);
    if (path === '/v1/check' || path === '/v1/leave') {
      const mine = known(byId);
      if (mine && path === '/v1/leave') this.signOut(byId, body.device);
      const verdict = path === '/v1/leave' ? 'left' : !mine ? 'signed_out' : byId.pro ? 'active' : 'no_pro';
      const { nonce, hash, device } = body;
      const limits = { devices: byId?.devices.length ?? 0, limit: byId?.limit ?? null, expires_ms: byId?.until_ms ?? null };
      return { status: 200, body: await signed('jellyfesh pro server v1', { nonce, hash, device, at_ms: now, verdict, ...limits, ...read }) };
    }
    const said = await this.act(path.replace('/v1/account/', ''), body, known(byId) ? byId : null);
    const { nonce, device } = body;
    return { status: 200, body: await signed('jellyfesh pro account v1', { nonce, device, at_ms: now, result: said.result, account: said.account ?? null, list: said.list ?? null, wait_ms: said.wait_ms ?? null, ...read }) };
  }

  async act(what, body, mine) {
    if (this.refuses) {
      const result = this.refuses;
      this.refuses = null;
      return { result, wait_ms: result === 'wait' ? 14 * 60_000 + 1 : null };
    }
    const show = ({ id, name, pro, until_ms, limit, devices, code, temporary }) => ({ id, name, pro, until_ms, limit, devices: devices.length, code, temporary });
    const list = (account) => [...account.devices].sort((a, b) => b.last_ms - a.last_ms);
    const named = this.accounts.find((account) => body.name && foldName(account.name) === foldName(body.name));
    if (what === 'sign-in' || what === 'make') {
      let account = named;
      if (what === 'make') {
        if (this.signUp === 'off') return { result: 'closed' };
        if (named) return { result: 'taken' };
        if (this.signUp === 'code' && !body.code) return { result: 'code_needed' };
        account = { id: newId(), name: body.name, key: body.key, pro: Boolean(body.code), until_ms: null, limit: 3, code: Boolean(body.code), temporary: false, devices: [], secrets: {} };
        this.accounts.push(account);
      } else if (!account || account.key !== body.key) return { result: 'wrong' };
      if (body.instead_of) this.signOut(account, body.instead_of);
      if (body.code && !account.pro) Object.assign(account, { pro: true, code: true });
      if (account.limit !== null && account.devices.length >= account.limit) return { result: 'limit', account: show(account), list: list(account) };
      const { device, platform, os, model, app } = body;
      account.devices.push({ device, platform, os, model, app, first_ms: Date.now(), last_ms: Date.now() });
      account.secrets[device] = body.proof;
      return { result: 'ok', account: show(account) };
    }
    if (!mine) return { result: 'signed_out' };
    if (what === 'devices') return { result: 'ok', account: show(mine), list: list(mine) };
    if (what === 'sign-out') {
      for (const { device } of [...mine.devices]) if (body.others ? device !== body.device : device === body.other) this.signOut(mine, device);
      return { result: 'ok', account: show(mine), list: list(mine) };
    }
    if (what === 'code') {
      Object.assign(mine, { pro: true, code: true });
      return { result: 'ok', account: show(mine) };
    }
    if (mine.key !== body.key) return { result: 'wrong' };
    if (what === 'password') {
      Object.assign(mine, { key: body.new_key, temporary: false });
      return { result: 'ok', account: show(mine) };
    }
    this.accounts = this.accounts.filter((account) => account !== mine);
    return { result: 'ok' };
  }

  /** `device` is not signed in to `account` any more. */
  signOut(account, device) {
    account.devices = account.devices.filter((other) => other.device !== device);
    delete account.secrets[device];
  }
}
