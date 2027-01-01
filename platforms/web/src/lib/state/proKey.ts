// The key of an account's password (ADR-0057 §2): PBKDF2 with HMAC-SHA-256 over the password, with a salt
// made from the account's name. What is sent is the key, never the password. WebCrypto makes it off the
// page's thread; a page served over plain http has none, and there jf-web does (the page waits a second
// or so).

import type { Jf } from '../core/wasm';

/** The key (64 hex digits), or undefined when this can't be an account's name or password: jf-web then
 * says which. */
export async function accountKey(jf: Jf, name: string, password: string): Promise<string | undefined> {
  const salt = jf.Pro.account_salt(name);
  const text = jf.Pro.account_password(password);
  if (salt === undefined || text === undefined) return undefined;
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) return jf.Pro.account_key(text, salt);
  const material = await subtle.importKey('raw', new TextEncoder().encode(text), 'PBKDF2', false, ['deriveBits']);
  const bytes = Uint8Array.from(salt.match(/../g) ?? [], (pair) => parseInt(pair, 16));
  const key = await subtle.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt: bytes, iterations: jf.Pro.account_rounds() }, material, 256);
  return Array.from(new Uint8Array(key), (byte) => byte.toString(16).padStart(2, '0')).join('');
}
