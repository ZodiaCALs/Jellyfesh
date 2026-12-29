// Jellyfesh Pro codes and the signed code list (ADR-0032, ADR-0043, ADR-0054), for the owner's
// control panel: the same rules as core/jf-licence (codes.rs, list.rs, server.rs), checked against
// the same golden vectors (tests/contract/pro-codes.json, pro-server.json). Plain WebCrypto, no
// library: Ed25519 signatures (lists and the Pro server's admin requests), SHA-256 hashes, and
// HKDF-SHA256 with AES-256-GCM for the owner's notes, the codes kept in the list, and the GitHub
// token the page remembers. Runs in the browser and in Node 22.

/** Crockford base32, without I, L, O and U. */
export const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
/** Characters in a code, and in each of its four groups. */
export const CODE_LENGTH = 20;
export const GROUP_LENGTH = 5;
/** The domain of a code's hash: SHA-256(HASH_CONTEXT ‖ the 20 characters). */
export const HASH_CONTEXT = 'jellyfesh pro code v1\0';
/** The domain of a format 1 list's signature: Ed25519 over LIST_CONTEXT ‖ the payload's bytes. */
export const LIST_CONTEXT = 'jellyfesh pro codes v1\0';
/** The domain of a format 2 list's signature (ADR-0043). */
export const LIST_CONTEXT_V2 = 'jellyfesh pro codes v2\0';
/** The domain of a code's proof, which the apps send the Pro server: SHA-256(PROOF_CONTEXT ‖ code). */
export const PROOF_CONTEXT = 'jellyfesh pro code proof v1\0';
/** The domain of a proof's lock, which the list publishes: SHA-256(LOCK_CONTEXT ‖ the proof's bytes). */
export const LOCK_CONTEXT = 'jellyfesh pro code lock v1\0';
/** The domain of the controller's requests to the Pro server. */
export const ADMIN_CONTEXT = 'jellyfesh pro admin v1\0';
/** HKDF's info for the notes' key. */
export const NOTE_KEY_INFO = 'jellyfesh pro code notes v1';
/** HKDF's info for the key that seals the codes kept in the list, so they can be shown again. */
export const CODE_KEY_INFO = 'jellyfesh pro code text v1';
/** HKDF's info for the key of the GitHub token the controller remembers on the owner's device. */
export const TOKEN_KEY_INFO = 'jellyfesh controller token v1';
/** The first file format (v0.1.0's apps read only this one). */
export const LIST_FORMAT = 1;
/** The file format the controller writes since v0.1.1: expiry, device limits, removals, locks and
 * the codes themselves, sealed (ADR-0043). */
export const LIST_FORMAT_V2 = 2;
/** The most devices a code's limit may name. */
export const MAX_DEVICES = 1000;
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

/** A normalised code's proof, as the apps send it to the Pro server: 64 hex digits. */
export async function proofOf(code) {
  return hex(await crypto.subtle.digest('SHA-256', concat(encoder.encode(PROOF_CONTEXT), encoder.encode(code))));
}

/** The lock the list publishes for a normalised code: the hash of its proof's bytes. */
export async function lockOf(code) {
  const proof = unhex(await proofOf(code));
  return hex(await crypto.subtle.digest('SHA-256', concat(encoder.encode(LOCK_CONTEXT), proof)));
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
  const codeKey = await aesKey(CODE_KEY_INFO);
  const tokenKey = await aesKey(TOKEN_KEY_INFO);
  seed.fill(0);
  pkcs8.fill(0);
  return { keyId, publicKey, publicText: `${keyId}:${hex(publicKey)}`, privateKey, noteKey, codeKey, tokenKey };
}

/** A format 1 payload's text, its fields in the order the apps' Rust writes them. */
export function payloadText({ version, updated_ms, check_at_launch, codes }) {
  return JSON.stringify({
    version,
    updated_ms,
    check_at_launch,
    codes: codes.map((c) => (c.note == null ? { hash: c.hash, added: c.added } : { hash: c.hash, added: c.added, note: c.note })),
  });
}

/** An entry's fields in format 2, in the order the Rust side writes them (jf_licence::list::EntryV2),
 * leaving out what is not set. */
const ENTRY_FIELDS = ['hash', 'lock', 'added', 'expires_ms', 'devices', 'removed', 'note', 'code'];

/**
 * A format 2 payload's text (ADR-0043), with the Pro server it names when there is one (ADR-0054).
 * @param {{version: number, updated_ms: number, check_at_launch: boolean, server?: {url: string, keys: string} | null, codes: any[]}} payload
 */
export function payloadTextV2({ version, updated_ms, check_at_launch, server = null, codes }) {
  return JSON.stringify({
    version,
    updated_ms,
    check_at_launch,
    ...(server ? { server: { url: server.url, keys: server.keys } } : {}),
    codes: codes.map((c) => Object.fromEntries(ENTRY_FIELDS.filter((f) => c[f] != null).map((f) => [f, c[f]]))),
  });
}

async function signFile(format, context, payload, key) {
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, key.privateKey, concat(encoder.encode(context), encoder.encode(payload)));
  return `${JSON.stringify({ format, key_id: key.keyId, payload, signature: hex(signature) }, null, 2)}\n`;
}

/** A format 1 list file: the payload signed with `key`, as two-space JSON with a final newline. */
export function signList(payload, key) {
  return signFile(LIST_FORMAT, LIST_CONTEXT, payload, key);
}

/** A format 2 list file, as the controller publishes since v0.1.1. */
export function signListV2(payload, key) {
  return signFile(LIST_FORMAT_V2, LIST_CONTEXT_V2, payload, key);
}

const optional = (value, check) => value === undefined || value === null || check(value);

/** What a server's address may be: https, a host, a port when it has one, and nothing after it. */
const SERVER_URL = /^https:\/\/[A-Za-z0-9.-]{1,253}(:\d{1,5})?$/;

/**
 * A Pro server as the list names it, `{url, keys}`, or null when it is not one the apps would use
 * (jf_licence::server::Server::named): the address as SERVER_URL has it, and at least one public key
 * written as JF_PRO_SERVER_KEYS (`id:hex,id:hex`).
 */
export function namedServer(url, keys) {
  if (typeof url !== 'string' || typeof keys !== 'string') return null;
  const address = url.replace(/\/$/, '');
  const port = /:(\d{1,5})$/.exec(address)?.[1];
  if (!SERVER_URL.test(address) || (port !== undefined && (Number(port) < 1 || Number(port) > 65535))) return null;
  return parsePublicKeys(keys)?.length ? { url: address, keys } : null;
}

/** Whether a format 2 entry is one the apps read (as jf_licence::list::verify checks it). */
function entryV2Valid(entry) {
  return (
    optional(entry.lock, (v) => typeof v === 'string' && /^[0-9a-fA-F]{64}$/.test(v)) &&
    optional(entry.expires_ms, (v) => Number.isSafeInteger(v)) &&
    optional(entry.devices, (v) => Number.isInteger(v) && v >= 1 && v <= MAX_DEVICES) &&
    optional(entry.removed, (v) => typeof v === 'string') &&
    optional(entry.note, (v) => typeof v === 'string') &&
    optional(entry.code, (v) => typeof v === 'string')
  );
}

/**
 * Reads and checks a list file (format 1 or 2) against `publicKeys` ([{id, bytes}]): `{list}` with
 * its format and its payload's fields, or `{error}` ('malformed', 'unknown-key', 'bad-signature').
 */
export async function verifyList(text, publicKeys) {
  if (encoder.encode(text).length > MAX_LIST_BYTES) return { error: 'malformed' };
  let file;
  try {
    file = JSON.parse(text);
  } catch {
    return { error: 'malformed' };
  }
  const context = { [LIST_FORMAT]: LIST_CONTEXT, [LIST_FORMAT_V2]: LIST_CONTEXT_V2 }[file?.format];
  if (!context || typeof file.payload !== 'string' || typeof file.signature !== 'string') return { error: 'malformed' };
  if (!Number.isInteger(file.key_id) || file.key_id < 0 || file.key_id > 255) return { error: 'malformed' };
  const key = publicKeys.find((k) => k.id === file.key_id);
  if (!key) return { error: 'unknown-key' };
  const signature = unhex(file.signature);
  if (!signature || signature.length !== 64) return { error: 'malformed' };
  const verifying = await crypto.subtle.importKey('raw', key.bytes, { name: 'Ed25519' }, false, ['verify']);
  const valid = await crypto.subtle.verify({ name: 'Ed25519' }, verifying, signature, concat(encoder.encode(context), encoder.encode(file.payload)));
  if (!valid) return { error: 'bad-signature' };
  let payload;
  try {
    payload = JSON.parse(file.payload);
  } catch {
    return { error: 'malformed' };
  }
  const { version, updated_ms, check_at_launch, server, codes } = payload ?? {};
  if (!Number.isInteger(version) || !Number.isInteger(updated_ms) || typeof check_at_launch !== 'boolean' || !Array.isArray(codes)) {
    return { error: 'malformed' };
  }
  const seen = new Set();
  for (const entry of codes) {
    if (typeof entry?.hash !== 'string' || !/^[0-9a-fA-F]{64}$/.test(entry.hash)) return { error: 'malformed' };
    if (file.format === LIST_FORMAT_V2) {
      if (!entryV2Valid(entry) || seen.has(entry.hash.toLowerCase())) return { error: 'malformed' };
      seen.add(entry.hash.toLowerCase());
    }
  }
  // Only a format 2 list names a server, and one the apps can't use counts as none, as they read it.
  const named = file.format === LIST_FORMAT_V2 ? namedServer(server?.url, server?.keys) : null;
  return { list: { format: file.format, key_id: file.key_id, version, updated_ms, check_at_launch, server: named, codes, payload: file.payload } };
}

/** What the list says about an entry at `now`: 'removed', 'expired' or 'active'. */
export function entryStatus(entry, now = Date.now()) {
  if (entry.removed != null) return 'removed';
  if (entry.expires_ms != null && now >= entry.expires_ms) return 'expired';
  return 'active';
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

/** A code (its 20 characters) sealed for its own entry, so the controller can show it again. */
export function sealCode(codeKey, hash, code, nonce = crypto.getRandomValues(new Uint8Array(12))) {
  return seal(codeKey, code, nonce, hash);
}

/** A code sealCode sealed for `hash`, or null. */
export function openCode(codeKey, hash, sealed) {
  return open(codeKey, sealed, hash);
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
 * version on, published now but never before the list it replaces (apps ignore older lists). Always
 * format 2 (signListV2): a format 1 list becomes format 2 at its next change, its entries as they
 * were (no lock, no code kept). The Pro server it names stays named unless `server` says another
 * ({url, keys}) or none (null).
 * @param {any} previous
 * @param {any[]} codes
 * @param {boolean} checkAtLaunch
 * @param {number} [now]
 * @param {{url: string, keys: string} | null} [server]
 */
export function nextPayload(previous, codes, checkAtLaunch, now = Date.now(), server = previous?.server ?? null) {
  return payloadTextV2({
    version: (previous?.version ?? 0) + 1,
    updated_ms: Math.max(now, (previous?.updated_ms ?? 0) + 1),
    check_at_launch: checkAtLaunch,
    server,
    codes,
  });
}

/** A request to the Pro server's admin endpoint: `payload` (the operation, with the time and a
 * nonce) signed with the owner's list key in the admin domain: `{key_id, payload, signature}`. */
export async function signAdmin(payload, key) {
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, key.privateKey, concat(encoder.encode(ADMIN_CONTEXT), encoder.encode(payload)));
  return JSON.stringify({ key_id: key.keyId, payload, signature: hex(signature) });
}

/** An admin payload: the operation first, then its time and a random nonce, then its fields. */
export function adminPayload(op, fields = {}, now = Date.now(), nonce = hex(crypto.getRandomValues(new Uint8Array(16)))) {
  return JSON.stringify({ op, at_ms: now, nonce, ...fields });
}

/** The end of a day the owner picks (`YYYY-MM-DD`, UTC): a code with that expiry works through the
 * whole day and stops at the next midnight, UTC. */
export function expiryOfDay(day) {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day ?? '');
  if (!match) return null;
  const ms = Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3]) + 1);
  return Number.isFinite(ms) ? ms : null;
}

/** The day an expiry's code last works (`YYYY-MM-DD`, UTC), for the date field. */
export function dayOfExpiry(ms) {
  return new Date(ms - 1).toISOString().slice(0, 10);
}
