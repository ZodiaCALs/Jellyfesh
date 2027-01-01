// What the apps send the Jellyfesh Pro server, checked field by field (ADR-0043 §1, ADR-0057 §4).
// A request with anything off is refused as a whole: what gets past here has the right shape, and
// says nothing yet about whether it is true.

import { isHex } from './protocol';

/** The platforms apps say they are. */
const PLATFORMS = new Set(['macos', 'windows', 'linux', 'android', 'web']);
/** The longest system and model texts, as the apps cut them. */
const MAX_TEXT = 64;

/** What every request says: who asks, and on what. */
export interface Asking {
  /** What only this device (an account's) or the code's holder knows. */
  proof: string;
  /** The install's random id. */
  device: string;
  nonce: string;
  platform: string;
  os: string;
  model: string;
  app: string;
}

/** `/v1/activate`, `/v1/check` and `/v1/leave`. */
export interface CodeRequest extends Asking {
  /** A code's hash; for a check and a leave also an account's id. */
  hash: string;
}

/** A code as `/v1/activate` takes it. */
export interface ShownCode {
  hash: string;
  proof: string;
}

/** `/v1/account/…`, by its path. */
export type AccountRequest = Asking &
  (
    | { path: 'make'; name: string; key: string; code: ShownCode | null }
    | { path: 'sign-in'; name: string; key: string; code: ShownCode | null; instead_of: string | null }
    | { path: 'code'; hash: string; code: ShownCode }
    | { path: 'devices'; hash: string }
    /** `other` null: all others. */
    | { path: 'sign-out'; hash: string; other: string | null }
    | { path: 'password'; hash: string; key: string; new_key: string }
    | { path: 'delete'; hash: string; key: string }
  );
export type AccountPath = AccountRequest['path'];

/** A text field: a string of at most `max` characters, without control characters. */
function field(value: unknown, max: number): string | null {
  if (typeof value !== 'string' || [...value].length > max || /[\u0000-\u001f\u007f-\u009f]/.test(value)) return null;
  return value;
}

/** A request's JSON, when it is an object. */
function object(text: string): any {
  try {
    const input = JSON.parse(text);
    return input && typeof input === 'object' && !Array.isArray(input) ? input : null;
  } catch {
    return null;
  }
}

function asking(input: any): Asking | null {
  const { proof, device, nonce, platform } = input;
  if (!isHex(proof, 32) || !isHex(device, 16) || !isHex(nonce, 16)) return null;
  if (typeof platform !== 'string' || !PLATFORMS.has(platform)) return null;
  const os = field(input.os, MAX_TEXT);
  const model = field(input.model, MAX_TEXT);
  const app = field(input.app, 32);
  if (os === null || model === null || app === null || !/^[0-9A-Za-z.+-]*$/.test(app)) return null;
  return { proof, device, nonce, platform, os, model, app };
}

/** An app's request about a code (or a check of an account); null when anything is off. */
export function codeRequest(text: string): CodeRequest | null {
  const input = object(text);
  const who = input && asking(input);
  return who && isHex(input.hash, 32) ? { hash: input.hash, ...who } : null;
}

/** `{hash, proof}`, or null when it isn't that. */
function shownCode(value: any): ShownCode | null {
  return value && typeof value === 'object' && isHex(value.hash, 32) && isHex(value.proof, 32) ? { hash: value.hash, proof: value.proof } : null;
}

/** An app's request about an account; null when anything is off. What a path only may have counts as
 * not there when it is null. */
export function accountRequest(path: AccountPath, text: string): AccountRequest | null {
  const input = object(text);
  const who = input && asking(input);
  if (!who) return null;
  const { hash, key, new_key } = input;
  const code = shownCode(input.code);
  const instead_of = input.instead_of ?? null;
  const other = input.other ?? null;
  switch (path) {
    case 'make':
    case 'sign-in':
      if (typeof input.name !== 'string' || !isHex(key, 32) || (!code && (input.code ?? null) !== null)) return null;
      if (path === 'make') return { ...who, path, name: input.name, key, code };
      return instead_of === null || isHex(instead_of, 16) ? { ...who, path, name: input.name, key, code, instead_of } : null;
    case 'code':
      return isHex(hash, 32) && code ? { ...who, path, hash, code } : null;
    case 'devices':
      return isHex(hash, 32) ? { ...who, path, hash } : null;
    case 'sign-out': {
      // One other device or all others, never both, and never this one: that is /v1/leave.
      const one = isHex(other, 16) && other !== who.device && (input.others ?? false) === false;
      const all = other === null && input.others === true;
      return isHex(hash, 32) && (one || all) ? { ...who, path, hash, other } : null;
    }
    case 'password':
      return isHex(hash, 32) && isHex(key, 32) && isHex(new_key, 32) ? { ...who, path, hash, key, new_key } : null;
    case 'delete':
      return isHex(hash, 32) && isHex(key, 32) ? { ...who, path, hash, key } : null;
  }
}
