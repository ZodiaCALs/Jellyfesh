// Jellyfesh Pro codes and the signed code list (ADR-0032), for the owner's controller: the same
// rules as core/jf-licence (codes.rs, list.rs), checked against the same golden vectors
// (tests/contract/pro-codes.json). Plain WebCrypto, no library: Ed25519 signatures, SHA-256 hashes,
// and HKDF-SHA256 with AES-256-GCM for the owner's notes and for the GitHub token the page remembers.
// Runs in the browser and in Node 22.

/** Crockford base32, without I, L, O and U. */
export const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
/** Characters in a code, and in each of its four groups. */
export const CODE_LENGTH = 20;
export const GROUP_LENGTH = 5;
/** The domain of a code's hash: SHA-256(HASH_CONTEXT ‖ the 20 characters). */
export const HASH_CONTEXT = 'jellyfesh pro code v1\0';
/** The domain of a list's signature: Ed25519 over LIST_CONTEXT ‖ the payload's bytes. */
export const LIST_CONTEXT = 'jellyfesh pro codes v1\0';
/** HKDF's info for the notes' key. */
export const NOTE_KEY_INFO = 'jellyfesh pro code notes v1';
/** HKDF's info for the key of the GitHub token the controller remembers on the owner's device. */
export const TOKEN_KEY_INFO = 'jellyfesh controller token v1';
/** The file format apps read. */
export const LIST_FORMAT = 1;
/** The most of a list the apps read. */
export const MAX_LIST_BYTES = 4 * 1024 * 1024;

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

const DASHES = new Set(['-', '‐', '‑', '‒', '–', '—', '―', '−', '﹘', '﹣', 'ー', 'ｰ']);
const INVISIBLE = new Set(['­', '​', '‌', '‍', '⁠', '﻿']);

/** A code as typed, as the apps read it (jf_licence::codes::Code::parse), or null. */
export function normalise(text) {
  let out = '';
  for (let c of text) {
    const point = c.codePointAt(0);
    if (point >= 0xff01 && point <= 0xff5e) c = String.fromCodePoint(point - 0xfee0);
    else if (point === 0x3000) c = ' ';
    if (/\s/u.test(c) || DASHES.has(c) || INVISIBLE.has(c)) continue;
    if (c.codePointAt(0) > 0x7f) return null;
    let upper = c.toUpperCase();
    if (upper === 'O') upper = '0';
    else if (upper === 'I' || upper === 'L') upper = '1';
    if (!ALPHABET.includes(upper)) return null;
    if (out.length === CODE_LENGTH) return null;
    out += upper;
  }
  return out.length === CODE_LENGTH ? out : null;
}

/** XXXXX-XXXXX-XXXXX-XXXXX. */
export function display(code) {
  return code.match(/.{1,5}/g).join('-');
}

/** A new code: 20 characters from 20 random bytes' low five bits (256 is a multiple of 32). */
export function generateCode(random = (bytes) => crypto.getRandomValues(bytes)) {
  const bytes = random(new Uint8Array(CODE_LENGTH));
  let out = '';
  for (const byte of bytes) out += ALPHABET[byte & 31];
  return out;
}

export function hex(bytes) {
  return Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('');
}

export function unhex(text) {
  if (typeof text !== 'string' || text.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(text)) return null;
  const out = new Uint8Array(text.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(text.slice(2 * i, 2 * i + 2), 16);
  return out;
}

export function base64(bytes) {
  let text = '';
  for (const byte of new Uint8Array(bytes)) text += String.fromCharCode(byte);
  return btoa(text);
}

export function unbase64(text) {
  const raw = atob(text);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

function concat(...parts) {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

/** The hash the list holds for a normalised code: 64 lower-case hex digits. */
export async function hashCode(code) {
  return hex(await crypto.subtle.digest('SHA-256', concat(encoder.encode(HASH_CONTEXT), encoder.encode(code))));
}

/** Public keys as JF_LICENCE_PUBLIC_KEYS writes them (`id:hex,id:hex`), or null when malformed. */
export function parsePublicKeys(text) {
  const keys = [];
  for (const entry of text.trim() ? text.trim().split(',') : []) {
    const match = /^(\d{1,3}):([0-9a-fA-F]{64})$/.exec(entry);
    if (!match || Number(match[1]) > 255) return null;
    const id = Number(match[1]);
    if (keys.some((k) => k.id === id)) return null;
    keys.push({ id, bytes: unhex(match[2]) });
  }
  return keys;
}

/** PKCS #8 for an Ed25519 seed: a fixed prefix (RFC 8410), then the 32 bytes. */
const PKCS8_PREFIX = [0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];

/**
 * The owner's signing key from the secret `jf-licence keygen` writes (64 hex digits) and its key
 * id: what signs lists, seals notes and seals the remembered token. The seed stays inside
 * non-extractable CryptoKeys.
 */
export async function signingKey(secretHex, keyId) {
  const seed = unhex(secretHex.trim());
  if (!seed || seed.length !== 32) throw new Error('The signing key is 64 hex digits, as jf-licence keygen writes it.');
  if (!Number.isInteger(keyId) || keyId < 0 || keyId > 255) throw new Error('The key id is a number from 0 to 255.');
  const pkcs8 = concat(Uint8Array.from(PKCS8_PREFIX), seed);
  // Extractable once, only to learn the public key (a private JWK carries it as `x`).
  const probe = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, true, ['sign']);
  const jwk = await crypto.subtle.exportKey('jwk', probe);
  const publicKey = unbase64(jwk.x.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - (jwk.x.length % 4)) % 4));
  const privateKey = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, false, ['sign']);
  const material = await crypto.subtle.importKey('raw', seed, 'HKDF', false, ['deriveKey']);
  const aesKey = (info) =>
    crypto.subtle.deriveKey(
      { name: 'HKDF', hash: 'SHA-256', salt: new Uint8Array(0), info: encoder.encode(info) },
      material,
      { name: 'AES-GCM', length: 256 },
      false,
      ['encrypt', 'decrypt'],
    );
  const noteKey = await aesKey(NOTE_KEY_INFO);
  const tokenKey = await aesKey(TOKEN_KEY_INFO);
  seed.fill(0);
  pkcs8.fill(0);
  return { keyId, publicKey, publicText: `${keyId}:${hex(publicKey)}`, privateKey, noteKey, tokenKey };
}

/** The payload's text, its fields in the order the apps' Rust writes them. */
export function payloadText({ version, updated_ms, check_at_launch, codes }) {
  return JSON.stringify({
    version,
    updated_ms,
    check_at_launch,
    codes: codes.map((c) => (c.note == null ? { hash: c.hash, added: c.added } : { hash: c.hash, added: c.added, note: c.note })),
  });
}

/** The list file: the payload signed with `key`, as two-space JSON with a final newline. */
export async function signList(payload, key) {
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, key.privateKey, concat(encoder.encode(LIST_CONTEXT), encoder.encode(payload)));
  return `${JSON.stringify({ format: LIST_FORMAT, key_id: key.keyId, payload, signature: hex(signature) }, null, 2)}\n`;
}

/**
 * Reads and checks a list file against `publicKeys` ([{id, bytes}]): `{list}` with its payload's
 * fields, or `{error}` ('malformed', 'unknown-key', 'bad-signature').
 */
export async function verifyList(text, publicKeys) {
  if (encoder.encode(text).length > MAX_LIST_BYTES) return { error: 'malformed' };
  let file;
  try {
    file = JSON.parse(text);
  } catch {
    return { error: 'malformed' };
  }
  if (!file || file.format !== LIST_FORMAT || typeof file.payload !== 'string' || typeof file.signature !== 'string') return { error: 'malformed' };
  if (!Number.isInteger(file.key_id) || file.key_id < 0 || file.key_id > 255) return { error: 'malformed' };
  const key = publicKeys.find((k) => k.id === file.key_id);
  if (!key) return { error: 'unknown-key' };
  const signature = unhex(file.signature);
  if (!signature || signature.length !== 64) return { error: 'malformed' };
  const verifying = await crypto.subtle.importKey('raw', key.bytes, { name: 'Ed25519' }, false, ['verify']);
  const valid = await crypto.subtle.verify({ name: 'Ed25519' }, verifying, signature, concat(encoder.encode(LIST_CONTEXT), encoder.encode(file.payload)));
  if (!valid) return { error: 'bad-signature' };
  let payload;
  try {
    payload = JSON.parse(file.payload);
  } catch {
    return { error: 'malformed' };
  }
  const { version, updated_ms, check_at_launch, codes } = payload ?? {};
  if (!Number.isInteger(version) || !Number.isInteger(updated_ms) || typeof check_at_launch !== 'boolean' || !Array.isArray(codes)) {
    return { error: 'malformed' };
  }
  for (const entry of codes) {
    if (typeof entry?.hash !== 'string' || !/^[0-9a-fA-F]{64}$/.test(entry.hash)) return { error: 'malformed' };
  }
  return { list: { key_id: file.key_id, version, updated_ms, check_at_launch, codes, payload: file.payload } };
}

/** AES-GCM's parameters: the nonce, and the additional data when there is some. */
function gcm(nonce, additional) {
  return additional == null ? { name: 'AES-GCM', iv: nonce } : { name: 'AES-GCM', iv: nonce, additionalData: encoder.encode(additional) };
}

/** `text` sealed with `key`: base64 of the 12-byte nonce, the ciphertext and its 16-byte tag. */
async function seal(key, text, nonce, additional) {
  const sealed = await crypto.subtle.encrypt(gcm(nonce, additional), key, encoder.encode(text));
  return base64(concat(nonce, new Uint8Array(sealed)));
}

/** What seal made, or null when another key sealed it, with other additional data, or it changed. */
async function open(key, sealed, additional) {
  try {
    const bytes = unbase64(sealed);
    if (bytes.length < 28) return null;
    return decoder.decode(await crypto.subtle.decrypt(gcm(bytes.slice(0, 12), additional), key, bytes.slice(12)));
  } catch {
    return null;
  }
}

/** A note sealed for the entry `hash`: base64 of the 12-byte nonce, the ciphertext and its tag. */
export function sealNote(noteKey, hash, note, nonce = crypto.getRandomValues(new Uint8Array(12))) {
  return seal(noteKey, note, nonce, hash);
}

/** A note sealNote made for `hash`, or null when another key sealed it, for another entry, or it changed. */
export function openNote(noteKey, hash, sealed) {
  return open(noteKey, sealed, hash);
}

/**
 * The GitHub token sealed with the signing key's token key, for "Remember the token on this
 * device": base64 of a random 12-byte nonce, the ciphertext and its tag. Only this is stored.
 */
export function sealToken(tokenKey, token, nonce = crypto.getRandomValues(new Uint8Array(12))) {
  return seal(tokenKey, token, nonce, null);
}

/** The token sealToken sealed, or null when another signing key sealed it or it changed. */
export function openToken(tokenKey, sealed) {
  return open(tokenKey, sealed, null);
}

/** Today in UTC as YYYY-MM-DD: an entry's `added`. */
export function utcDay(ms) {
  return new Date(ms).toISOString().slice(0, 10);
}

/**
 * The next list: `previous` (verified, or null for the first) with `codes` and the switch, one
 * version on, published now but never before the list it replaces (apps ignore older lists).
 */
export function nextPayload(previous, codes, checkAtLaunch, now = Date.now()) {
  return payloadText({
    version: (previous?.version ?? 0) + 1,
    updated_ms: Math.max(now, (previous?.updated_ms ?? 0) + 1),
    check_at_launch: checkAtLaunch,
    codes,
  });
}
