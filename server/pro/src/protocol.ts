// The Jellyfesh Pro protocol on the server's side (ADR-0032, ADR-0043): the same rules as
// core/jf-licence (codes.rs, list.rs, server.rs) and the controller (website/admin/codes.js),
// checked against the same golden vectors (tests/contract/pro-codes.json, pro-server.json). Plain
// WebCrypto: Ed25519 and SHA-256.

const encoder = new TextEncoder();

/** The domain of a list's signature, by format. */
export const LIST_CONTEXTS: Record<number, string> = {
  1: 'jellyfesh pro codes v1\0',
  2: 'jellyfesh pro codes v2\0',
};
/** The domain of the server's answers. */
export const ANSWER_CONTEXT = 'jellyfesh pro server v1\0';
/** The domain of the controller's admin requests. */
export const ADMIN_CONTEXT = 'jellyfesh pro admin v1\0';
/** The domain of a proof's lock: SHA-256(LOCK_CONTEXT ‖ the proof's 32 bytes). */
export const LOCK_CONTEXT = 'jellyfesh pro code lock v1\0';
/** The most of a list the server reads, as the apps do. */
export const MAX_LIST_BYTES = 4 * 1024 * 1024;
/** The most devices a code's limit may name. */
export const MAX_DEVICES = 1000;

export function hex(bytes: ArrayBuffer | Uint8Array): string {
  return Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('');
}

/** Bytes from hex digits (either case), or null. */
export function unhex(text: string): Uint8Array | null {
  if (text.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(text)) return null;
  const out = new Uint8Array(text.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(text.slice(2 * i, 2 * i + 2), 16);
  return out;
}

/** `bytes` hex digits, lower case: a hash, proof, device id or nonce as requests carry them. */
export function isHex(text: unknown, bytes: number): text is string {
  return typeof text === 'string' && text.length === 2 * bytes && /^[0-9a-f]*$/.test(text);
}

function concat(...parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

/** The lock the list publishes for a proof (64 hex digits). */
export async function lockOf(proofHex: string): Promise<string | null> {
  const proof = unhex(proofHex);
  if (!proof || proof.length !== 32) return null;
  return hex(await crypto.subtle.digest('SHA-256', concat(encoder.encode(LOCK_CONTEXT), proof)));
}

// ---- keys ---------------------------------------------------------------------------------------

export interface PublicKey {
  id: number;
  bytes: Uint8Array;
}

/** Public keys written as JF_LICENCE_PUBLIC_KEYS (`id:hex,id:hex`), or null when malformed. */
export function parsePublicKeys(text: string): PublicKey[] | null {
  const keys: PublicKey[] = [];
  const trimmed = (text ?? '').trim();
  for (const entry of trimmed ? trimmed.split(',') : []) {
    const match = /^(\d{1,3}):([0-9a-fA-F]{64})$/.exec(entry);
    if (!match || Number(match[1]) > 255) return null;
    const id = Number(match[1]);
    if (keys.some((k) => k.id === id)) return null;
    keys.push({ id, bytes: unhex(match[2])! });
  }
  return keys;
}

async function verify(key: PublicKey, context: string, payload: string, signatureHex: string): Promise<boolean> {
  const signature = unhex(signatureHex);
  if (!signature || signature.length !== 64) return false;
  try {
    const verifying = await crypto.subtle.importKey('raw', key.bytes, { name: 'Ed25519' }, false, ['verify']);
    return await crypto.subtle.verify({ name: 'Ed25519' }, verifying, signature, concat(encoder.encode(context), encoder.encode(payload)));
  } catch {
    return false;
  }
}

/** PKCS #8 for an Ed25519 seed: a fixed prefix (RFC 8410), then the 32 bytes. */
const PKCS8_PREFIX = [0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];

export interface SigningKey {
  id: number;
  /** `id:hex` of the public key, as JF_PRO_SERVER_KEYS takes it. */
  publicText: string;
  privateKey: CryptoKey;
}

/** The server's signing key from its secret, `id:64 hex digits` (the seed), or null. */
export async function signingKey(secret: string | undefined): Promise<SigningKey | null> {
  const match = /^(\d{1,3}):([0-9a-fA-F]{64})$/.exec((secret ?? '').trim());
  if (!match || Number(match[1]) > 255) return null;
  const id = Number(match[1]);
  const pkcs8 = concat(Uint8Array.from(PKCS8_PREFIX), unhex(match[2])!);
  // Extractable once, only to learn the public key (a private JWK carries it as `x`).
  const probe = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, true, ['sign']);
  const jwk = (await crypto.subtle.exportKey('jwk', probe)) as JsonWebKey;
  const x = jwk.x!.replace(/-/g, '+').replace(/_/g, '/');
  const raw = Uint8Array.from(atob(x + '='.repeat((4 - (x.length % 4)) % 4)), (c) => c.charCodeAt(0));
  const privateKey = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, false, ['sign']);
  pkcs8.fill(0);
  return { id, publicText: `${id}:${hex(raw)}`, privateKey };
}

// ---- the list -----------------------------------------------------------------------------------

/** What the list says about one code. */
export interface Listed {
  lock: string | null;
  expires_ms: number | null;
  devices: number | null;
  removed: boolean;
}

export interface List {
  format: number;
  key_id: number;
  version: number;
  updated_ms: number;
  check_at_launch: boolean;
  entries: Map<string, Listed>;
}

const optional = (value: unknown, check: (v: unknown) => boolean) => value === undefined || value === null || check(value);

/** Reads and checks a list file (format 1 or 2) against `keys`: the list, or why not. */
export async function verifyList(text: string, keys: PublicKey[]): Promise<{ list: List } | { error: string }> {
  if (encoder.encode(text).length > MAX_LIST_BYTES) return { error: 'too-large' };
  let file: any;
  try {
    file = JSON.parse(text);
  } catch {
    return { error: 'malformed' };
  }
  const context = LIST_CONTEXTS[file?.format];
  if (!context || typeof file.payload !== 'string' || typeof file.signature !== 'string') return { error: 'malformed' };
  if (!Number.isInteger(file.key_id) || file.key_id < 0 || file.key_id > 255) return { error: 'malformed' };
  const key = keys.find((k) => k.id === file.key_id);
  if (!key) return { error: 'unknown-key' };
  if (!(await verify(key, context, file.payload, file.signature))) return { error: 'bad-signature' };
  let payload: any;
  try {
    payload = JSON.parse(file.payload);
  } catch {
    return { error: 'malformed' };
  }
  const { version, updated_ms, check_at_launch, codes } = payload ?? {};
  if (!Number.isInteger(version) || !Number.isInteger(updated_ms) || typeof check_at_launch !== 'boolean' || !Array.isArray(codes)) {
    return { error: 'malformed' };
  }
  const entries = new Map<string, Listed>();
  for (const entry of codes) {
    if (typeof entry?.hash !== 'string' || !/^[0-9a-fA-F]{64}$/.test(entry.hash)) return { error: 'malformed' };
    const hash = entry.hash.toLowerCase();
    let listed: Listed = { lock: null, expires_ms: null, devices: null, removed: false };
    if (file.format === 2) {
      if (!optional(entry.lock, (v) => typeof v === 'string' && /^[0-9a-fA-F]{64}$/.test(v))) return { error: 'malformed' };
      if (!optional(entry.expires_ms, (v) => Number.isSafeInteger(v))) return { error: 'malformed' };
      if (!optional(entry.devices, (v) => Number.isInteger(v) && (v as number) >= 1 && (v as number) <= MAX_DEVICES)) return { error: 'malformed' };
      if (!optional(entry.removed, (v) => typeof v === 'string')) return { error: 'malformed' };
      listed = {
        lock: entry.lock ? entry.lock.toLowerCase() : null,
        expires_ms: entry.expires_ms ?? null,
        devices: entry.devices ?? null,
        removed: typeof entry.removed === 'string',
      };
      if (entries.has(hash)) return { error: 'malformed' };
    }
    entries.set(hash, listed);
  }
  return { list: { format: file.format, key_id: file.key_id, version, updated_ms, check_at_launch, entries } };
}

// ---- answers ------------------------------------------------------------------------------------

export type Verdict = 'active' | 'limit' | 'signed_out' | 'expired' | 'not_listed' | 'unknown' | 'left';

export interface AnswerFields {
  nonce: string;
  hash: string;
  device: string;
  at_ms: number;
  verdict: Verdict;
  devices: number;
  limit: number | null;
  expires_ms: number | null;
  check_at_launch: boolean;
  list_ms: number;
}

/** An answer signed with the server's key: compact JSON, its payload's fields in the order the
 * Rust side writes them (jf_licence::server::AnswerOut). */
export async function signAnswer(fields: AnswerFields, key: SigningKey): Promise<string> {
  const payload = JSON.stringify({
    nonce: fields.nonce,
    hash: fields.hash,
    device: fields.device,
    at_ms: fields.at_ms,
    verdict: fields.verdict,
    devices: fields.devices,
    limit: fields.limit,
    expires_ms: fields.expires_ms,
    check_at_launch: fields.check_at_launch,
    list_ms: fields.list_ms,
  });
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, key.privateKey, concat(encoder.encode(ANSWER_CONTEXT), encoder.encode(payload)));
  return JSON.stringify({ format: 1, key_id: key.id, payload, signature: hex(signature) });
}

// ---- admin requests -----------------------------------------------------------------------------

/** How far an admin request's time may be from the server's. */
export const ADMIN_SKEW_MS = 5 * 60 * 1000;

/** An admin request's body checked against the owner's keys: its payload, parsed, or why not. The
 * caller checks the time and the nonce. */
export async function verifyAdmin(text: string, keys: PublicKey[]): Promise<{ payload: any } | { error: string }> {
  let body: any;
  try {
    body = JSON.parse(text);
  } catch {
    return { error: 'malformed' };
  }
  if (!Number.isInteger(body?.key_id) || typeof body.payload !== 'string' || typeof body.signature !== 'string') return { error: 'malformed' };
  const key = keys.find((k) => k.id === body.key_id);
  if (!key) return { error: 'unknown-key' };
  if (!(await verify(key, ADMIN_CONTEXT, body.payload, body.signature))) return { error: 'bad-signature' };
  let payload: any;
  try {
    payload = JSON.parse(body.payload);
  } catch {
    return { error: 'malformed' };
  }
  if (!payload || typeof payload !== 'object' || Array.isArray(payload)) return { error: 'malformed' };
  return { payload };
}
