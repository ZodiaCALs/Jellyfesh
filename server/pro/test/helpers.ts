// What the tests need around the Worker: the golden vectors, the owner's side (lists and admin
// requests signed with the TEST seed [7; 32] as key 3, never a release key), the apps' side
// (requests, and answers checked with the server's TEST public key) and a stubbed GitHub.

import { env } from 'cloudflare:workers';
import { vi } from 'vitest';
import golden from '../../../tests/contract/pro-server.json';
import worker, { forgetCaches } from '../src/index';
import { ACCOUNT_CONTEXT, type AccountAnswer, ADMIN_CONTEXT, ANSWER_CONTEXT, hex, LIST_CONTEXTS, unhex } from '../src/protocol';
import type { AccountPath } from '../src/requests';

export { golden };

const encoder = new TextEncoder();
const PKCS8_PREFIX = [0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];

function concat(...parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

async function sign(seedHex: string, context: string, payload: string): Promise<string> {
  const key = await crypto.subtle.importKey('pkcs8', concat(Uint8Array.from(PKCS8_PREFIX), unhex(seedHex)!), { name: 'Ed25519' }, false, ['sign']);
  return hex(await crypto.subtle.sign({ name: 'Ed25519' }, key, concat(encoder.encode(context), encoder.encode(payload))));
}

export async function sha256(text: string | Uint8Array): Promise<string> {
  return hex(await crypto.subtle.digest('SHA-256', typeof text === 'string' ? encoder.encode(text) : text));
}

/** A code's hash, proof and lock, as the apps and the controller make them. */
export async function codeOf(code: string) {
  const hash = await sha256(`jellyfesh pro code v1\0${code}`);
  const proof = await sha256(`jellyfesh pro code proof v1\0${code}`);
  const lock = await sha256(concat(encoder.encode('jellyfesh pro code lock v1\0'), unhex(proof)!));
  return { hash, proof, lock };
}

export interface TestEntry {
  hash: string;
  lock?: string;
  added?: string;
  expires_ms?: number;
  devices?: number;
  removed?: string;
}

/** A format 2 list signed by the owner's TEST key. */
export async function listFile(entries: TestEntry[], { updated_ms = Date.now() - 1000, check_at_launch = true, version = 1, format = 2 } = {}): Promise<string> {
  const codes = entries.map((e) => ({ added: '2026-12-07', ...e }));
  const payload = JSON.stringify({ version, updated_ms, check_at_launch, codes });
  const signature = await sign(golden.test_seed, LIST_CONTEXTS[format], payload);
  return JSON.stringify({ format, key_id: 3, payload, signature }, null, 2);
}

/** GitHub as the Worker reads it: the list in `served`, or a failure. */
export const github: { status: number; text: string | null; reads: number } = { status: 200, text: null, reads: 0 };

export function stubGitHub() {
  github.status = 200;
  github.text = null;
  github.reads = 0;
  vi.spyOn(globalThis, 'fetch').mockImplementation(async (input: RequestInfo | URL) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
    if (url !== env.LIST_URL) throw new Error(`the Worker fetched ${url}`);
    github.reads++;
    if (github.status === 0) throw new TypeError('network down');
    return new Response(github.text ?? '404: Not Found', { status: github.text === null ? 404 : github.status });
  });
}

/** A fresh start: no cached list, empty tables, GitHub serving `entries`. */
export async function fresh(entries: TestEntry[] = [], options = {}) {
  forgetCaches();
  await env.DB.batch(['devices', 'events', 'daily', 'nonces', 'meta', 'accounts', 'tries'].map((table) => env.DB.prepare(`DELETE FROM ${table}`)));
  stubGitHub();
  github.text = await listFile(entries, options);
}

/** The Worker's answer to `request` (as Cloudflare hands it over: with `cf` for an incoming
 * request, which the tests set themselves). */
export async function call(request: Request): Promise<Response> {
  return worker.fetch(request as Request<unknown, IncomingRequestCfProperties>, env);
}

export interface Device {
  id: string;
  platform?: string;
  os?: string;
  model?: string;
  app?: string;
}

export const MAC: Device = { id: '0123456789abcdef0123456789abcdef', platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1' };
export const PHONE: Device = { id: 'fedcba9876543210fedcba9876543210', platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1' };
export const LAPTOP: Device = { id: 'aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb', platform: 'windows', os: 'Windows 11 (10.0.26100)', model: 'Surface Laptop 7', app: '0.1.1' };

export function nonce(): string {
  return hex(crypto.getRandomValues(new Uint8Array(16)));
}

let addresses = 0;

/** A new address for each request unless a test names one, so the rate limit (simulated, and
 * shared by the file's tests) holds back only the test about it. */
export function nextAddress(): string {
  addresses++;
  return `198.18.${Math.floor(addresses / 250)}.${(addresses % 250) + 1}`;
}

/** An app's request, as the core sends it, from `ip` in `where`. */
export function appRequest(
  kind: 'activate' | 'check' | 'leave',
  code: { hash: string; proof: string },
  device: Device,
  { ip = nextAddress(), country = 'NZ', city = 'Wellington', n = nonce(), body }: { ip?: string; country?: string; city?: string; n?: string; body?: string } = {},
): Request {
  const json = body ?? JSON.stringify({ hash: code.hash, proof: code.proof, nonce: n, ...about(device) });
  return post(kind, json, { ip, country, city });
}

/** What a request says of its device. */
function about({ id, platform, os, model, app }: Device) {
  return { device: id, platform, os, model, app };
}

/** A request to `/v1/…` from `ip` in `where`. */
function post(path: string, body: string, { ip = nextAddress(), country = 'NZ', city = 'Wellington' }: { ip?: string; country?: string; city?: string } = {}): Request {
  return new Request(`https://pro.example.workers.dev/v1/${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'cf-connecting-ip': ip, 'user-agent': 'jellyfesh/0.1.1' },
    body,
    cf: { country, city },
  } as RequestInit);
}

/** The payload of a signed answer in the domain `context`, checked as the apps check it. */
async function payloadOf(response: Response, context: string): Promise<any> {
  if (response.status !== 200) throw new Error(`the server answered ${response.status}: ${await response.text()}`);
  const file = JSON.parse(await response.text());
  const [id, keyHex] = golden.server_key.split(':');
  if (file.format !== 1 || file.key_id !== Number(id)) throw new Error('not an answer');
  const key = await crypto.subtle.importKey('raw', unhex(keyHex)!, { name: 'Ed25519' }, false, ['verify']);
  const valid = await crypto.subtle.verify({ name: 'Ed25519' }, key, unhex(file.signature)!, concat(encoder.encode(context), encoder.encode(file.payload)));
  if (!valid) throw new Error('the answer does not verify');
  return JSON.parse(file.payload);
}

/** The server's answer, checked as the apps check it (signature, nonce, hash, device). */
export async function answerOf(response: Response, code: { hash: string }, device: Device, n?: string) {
  const payload = await payloadOf(response, ANSWER_CONTEXT);
  if (payload.hash !== code.hash || payload.device !== device.id || (n && payload.nonce !== n)) throw new Error('an answer to another request');
  return payload as { verdict: string; devices: number; limit: number | null; expires_ms: number | null; check_at_launch: boolean; list_ms: number; nonce: string };
}

/** Asks as an app and returns the checked answer. */
export async function ask(kind: 'activate' | 'check' | 'leave', code: { hash: string; proof: string }, device: Device, options = {}) {
  const n = nonce();
  return answerOf(await call(appRequest(kind, code, device, { ...options, n })), code, device, n);
}

// ---- accounts -----------------------------------------------------------------------------------

/** What an app makes of a password, as far as the server can tell: 32 bytes. The real thing takes
 * 600,000 rounds (the golden vectors have some). */
export function keyOf(password: string): Promise<string> {
  return sha256(`the key of ${password}`);
}

/** The secret a device made when it signed in. */
export function secretOf(device: Device): Promise<string> {
  return sha256(`the secret of ${device.id}`);
}

export interface From {
  ip?: string;
  country?: string;
  city?: string;
  /** Another secret than secretOf(device). */
  proof?: string;
}

/** A request to `/v1/account/…`, as the core sends it. */
export async function accountRequest(path: AccountPath, device: Device, fields: Record<string, unknown>, { proof, ...from }: From & { n?: string } = {}): Promise<Request> {
  const { n = nonce(), ...where } = from;
  return post(`account/${path}`, JSON.stringify({ ...fields, proof: proof ?? (await secretOf(device)), nonce: n, ...about(device) }), where);
}

/** Asks about an account as an app does, and returns the checked answer. */
export async function askAccount(path: AccountPath, device: Device, fields: Record<string, unknown>, from: From = {}): Promise<AccountAnswer> {
  const n = nonce();
  const payload = await payloadOf(await call(await accountRequest(path, device, fields, { ...from, n })), ACCOUNT_CONTEXT);
  if (payload.device !== device.id || payload.nonce !== n) throw new Error('an answer to another request');
  return payload;
}

/** An admin request signed with the owner's TEST key, as the controller signs it. */
export async function adminRequest(
  op: Record<string, unknown>,
  { at_ms = Date.now(), n = nonce(), origin = 'https://owner.github.io', seed = golden.test_seed, keyId = 3 } = {},
): Promise<Request> {
  const payload = JSON.stringify({ op: op.op, at_ms, nonce: n, ...op });
  const signature = await sign(seed, ADMIN_CONTEXT, payload);
  const headers: Record<string, string> = { 'content-type': 'text/plain;charset=UTF-8', 'cf-connecting-ip': nextAddress() };
  if (origin) headers.origin = origin;
  return new Request('https://pro.example.workers.dev/v1/admin', {
    method: 'POST',
    headers,
    body: JSON.stringify({ key_id: keyId, payload, signature }),
  });
}

export async function admin(op: Record<string, unknown>, options = {}) {
  const response = await call(await adminRequest(op, options));
  return { status: response.status, json: (await response.json()) as any, headers: response.headers };
}
