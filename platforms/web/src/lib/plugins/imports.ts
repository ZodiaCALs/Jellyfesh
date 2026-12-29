// The WIT host imports (plugins/wit/imports.wit) for a plugin running in a Web Worker, as jco's
// generated code calls them: synchronously. Everything the browser provides is injected (the
// network request, the clock, storage hand-off, the Rust sandbox rules), so the rules here are
// unit-tested without a browser (tests/unit/imports.test.ts).
//
// What matches the native host (core/jf-plugin-host), and where a browser differs, is in
// docs/web.md ("How plugins run"):
//
// * http: the request rules and the allowlist are jf_plugin_model's (through jf-web-sandbox), the
//   URL a redirect ended at is checked again, max_rps is the same token bucket, responses are
//   limited to 16 MiB and 64 MiB per call. The browser sends the request itself (a synchronous
//   XMLHttpRequest in the worker): it follows redirects itself, keeps no per-plugin cookie jar,
//   refuses headers it forbids to pages, resolves names itself, and needs CORS from the server.
// * http through a relay (./relay.ts, docs/web-relay.md), for sources whose services refuse
//   browsers once one is set up: the request is wrapped, so every header the plugin set reaches
//   the service (Cookie, Referer, User-Agent, Origin too); redirects come back to the worker, which
//   follows them as the native host does (jf_web_sandbox::redirect: each hop checked against the
//   allowlist, credentials kept to their origin); and the plugin has a cookie jar, kept from the
//   services' Set-Cookie headers (jf_web_sandbox::CookieJar, as the native jar).
// * kv: plain values (keys of 1-128 printable ASCII bytes, 1 MiB per plugin) and secrets (names of
//   a-z 0-9 . _ -), handed to the page to persist; a value containing a password typed for the
//   login in progress is refused, as natively.
// * crypto: jf_plugin_model::crypto in Rust (jf-web-sandbox); random bytes from getRandomValues.
//   RSA signing with a key from the keystore (API 1.1, rsa-sign-pkcs1-sha256) is native only: here
//   it answers invalid-input, "not supported in the browser".
// * clock, log: Date.now and performance.now; log lines rate-limited (bursts of 100, then 20 a
//   second), cut at 2 KiB, control characters escaped, typed passwords masked.

import { type RelayConfig, RelayError, type RelayErrorCode, unwrap, wrap } from './relay';

/**
 * The song of the `maker.make` call in progress (API 1.2, the `audio` import): the page decoded
 * it before the call, with the browser's decoders, to 16 kHz mono 16-bit PCM, once the person
 * allowed sending it where the plugin's plan says (`consented`).
 */
export interface MakeAudio {
  /** The call's track handle. */
  track: bigint;
  durationMs: number;
  /** 16 kHz mono 16-bit little-endian samples. */
  pcm: Int16Array;
  /** The origins the person allowed audio to go to for this plugin. */
  consented: string[];
}

/** The most audio one `audio.wav` call returns (WIT: 8 minutes). */
export const MAX_WAV_MS = 480_000;
export const SPEECH_RATE = 16_000;

/** A 16-bit mono PCM WAV of `samples` at 16 kHz. */
export function wavOf(samples: Int16Array): Uint8Array {
  const out = new Uint8Array(44 + samples.length * 2);
  const view = new DataView(out.buffer);
  const text = (at: number, value: string) => [...value].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
  text(0, 'RIFF');
  view.setUint32(4, 36 + samples.length * 2, true);
  text(8, 'WAVE');
  text(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, SPEECH_RATE, true);
  view.setUint32(28, SPEECH_RATE * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  text(36, 'data');
  view.setUint32(40, samples.length * 2, true);
  for (let i = 0; i < samples.length; i++) view.setInt16(44 + i * 2, samples[i], true);
  return out;
}

export const KV_QUOTA = 1024 * 1024;
export const KV_MAX_KEY = 128;
export const MAX_SECRET = 64 * 1024;
export const MAX_RANDOM = 64 * 1024;
export const LOG_BURST = 100;
export const LOG_RATE = 20;
export const LOG_MAX = 2048;
/** Protected values shorter than this are not looked for inside stored values. */
const MIN_PROTECTED_MATCH = 4;

/** The Rust rules for one plugin (jf_web_sandbox.Sandbox). */
export interface SandboxRules {
  /** Returns the URL to send, or throws an Error whose message is `{"NotAllowed":…}` or `{"InvalidRequest":…}`. */
  check_request(head: string): string;
  /** `user`, `fixed` or undefined: whether the allowlist covers a URL. */
  access(url: string): string | undefined;
  /** Undefined when a request token is free at `nowMs`, else the wait in ms. */
  take_token(nowMs: number): number | undefined;
  /**
   * The next hop of a redirect (jf_web_sandbox::redirect): `{url, method, drop_body,
   * cross_origin}` as JSON, or `null`; throws `{"InvalidRequest":…}` for a bad Location.
   */
  redirect(method: string, url: string, status: number, location: string | undefined): string;
}

/** A plugin's cookies, for its requests through a relay (jf_web_sandbox.CookieJar). */
export interface CookieStore {
  header(url: string, nowMs: number): string | undefined;
  /** Keeps the Set-Cookie headers (a JSON list) of an answer from `url`; true when the jar changed. */
  store(url: string, setCookies: string, nowMs: number): boolean;
}

/** The crypto import's primitives (jf_web_sandbox's functions). */
export interface CryptoBackend {
  digest(algorithm: string, data: Uint8Array): Uint8Array;
  hmac(algorithm: string, key: Uint8Array, data: Uint8Array): Uint8Array;
  aes_encrypt(mode: string, key: Uint8Array, data: Uint8Array): Uint8Array;
  aes_decrypt(mode: string, key: Uint8Array, data: Uint8Array): Uint8Array;
  rsa_encrypt(key: string, padding: string, data: Uint8Array): Uint8Array;
}

export interface TransportRequest {
  method: string;
  url: string;
  headers: [string, string][];
  body: Uint8Array | null;
  timeoutMs: number;
}

export interface TransportResponse {
  status: number;
  headers: [string, string][];
  body: Uint8Array;
  /** The URL that answered, after redirects. */
  url: string;
}

/** Why a request got no response, as the transport saw it. */
export class TransportError extends Error {
  constructor(
    readonly kind: 'timeout' | 'network',
    message: string,
  ) {
    super(message);
  }
}

/** Sends a request synchronously (an XMLHttpRequest in the worker). */
export interface HttpTransport {
  send(request: TransportRequest): TransportResponse;
}

/** The call in progress. */
export interface CallContext {
  /** When the call must end, on the `now()` clock (ms). */
  deadline: number;
  /** Values typed into the login form being submitted: refused in storage, masked in logs. */
  protect: string[];
  /** Also refuse them as secrets (password-exchange). */
  keystore: boolean;
  /** Response bytes received in this call. */
  received: number;
}

export interface HostDeps {
  rules: SandboxRules;
  crypto: CryptoBackend;
  http: HttpTransport;
  /** Whether the page is https (so plain http is mixed content). */
  pageIsHttps: boolean;
  kv: Map<string, Uint8Array>;
  secrets: Map<string, string>;
  /** A plain value changed (null: deleted); the page persists it. */
  onKv(key: string, value: Uint8Array | null): void;
  /** A secret changed (null: deleted); the page encrypts and persists it. */
  onSecret(name: string, value: string | null): void;
  log(level: string, message: string): void;
  /**
   * A request found no server (origin and path only: queries can hold credentials), or the relay
   * refused it (`relay`, with the relay's reason).
   */
  onNetworkError(url: string, kind: 'mixed-content' | 'network' | 'relay', reason?: RelayErrorCode): void;
  /** The relay this plugin's requests go through now, or null to send them directly. */
  relay?(): RelayConfig | null;
  /** The plugin's cookie jar, used for requests through the relay. */
  cookies?: CookieStore | null;
  /** The jar changed: the worker hands it to the page to keep. */
  onCookies?(): void;
  /** The host imports the manifest declares (API 1.2: `audio`, `speech`). */
  permissions?: string[];
  /** The song of the `maker.make` call in progress, or null. */
  audio?(): MakeAudio | null;
  /** The plugin read the song's audio (the first read shows "Reading Audio"). */
  onAudioRead?(): void;
  /** Monotonic ms (performance.now()). */
  now(): number;
  /** Wall-clock ms since the epoch. */
  wallNow(): number;
  random(length: number): Uint8Array;
  /** Waits synchronously (the worker has nothing else to do during a call). */
  sleepSync(ms: number): void;
  call: CallContext;
}

/** jco turns a thrown `{ payload }` into the import's error result. */
function fail(payload: unknown): never {
  throw { payload };
}

/** `{"NotAllowed":"…"}` → `{tag: 'not-allowed', val: '…'}`. */
function variant(json: string): { tag: string; val?: string } {
  try {
    const value = JSON.parse(json);
    if (typeof value === 'string') return { tag: kebab(value) };
    const [name, val] = Object.entries(value)[0] as [string, unknown];
    return { tag: kebab(name), val: String(val) };
  } catch {
    return { tag: 'invalid-input', val: json };
  }
}

function kebab(name: string): string {
  return name.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
}

function contains(haystack: Uint8Array, needle: Uint8Array): boolean {
  if (needle.length === 0 || needle.length > haystack.length) return false;
  outer: for (let i = 0; i + needle.length <= haystack.length; i++) {
    for (let j = 0; j < needle.length; j++) {
      if (haystack[i + j] !== needle[j]) continue outer;
    }
    return true;
  }
  return false;
}

const encoder = new TextEncoder();

/** Whether `value` holds a password typed for the login in progress. */
export function containsProtected(call: CallContext, value: Uint8Array): boolean {
  return call.protect.some((secret) => {
    const needle = encoder.encode(secret);
    return needle.length >= MIN_PROTECTED_MATCH && contains(value, needle);
  });
}

export function validKvKey(key: string): boolean {
  const bytes = encoder.encode(key);
  return bytes.length > 0 && bytes.length <= KV_MAX_KEY && bytes.every((b) => b >= 0x20 && b < 0x7f);
}

export function validSecretName(name: string): boolean {
  return (
    name.length > 0 &&
    name.length <= 64 &&
    /^[a-z0-9]/.test(name) &&
    !name.includes('..') &&
    /^[a-z0-9._-]+$/.test(name)
  );
}

function kvUsed(kv: Map<string, Uint8Array>): number {
  let used = 0;
  for (const [key, value] of kv) used += encoder.encode(key).length + value.length;
  return used;
}

/** Masks protected values, escapes control characters and cuts at 2 KiB, as the native log. */
export function sanitizeLog(message: string, protect: string[]): string {
  let text = message.length > LOG_MAX * 4 ? message.slice(0, LOG_MAX * 4) : message;
  for (const secret of protect) {
    if (secret.length > 0) text = text.split(secret).join('***');
  }
  text = text.replace(/[\u0000-\u001f\u007f]/g, (c) => {
    const code = c.charCodeAt(0);
    return code === 0x0a ? '\\n' : code === 0x0d ? '\\r' : code === 0x09 ? '\\t' : `\\u{${code.toString(16)}}`;
  });
  if (encoder.encode(text).length > LOG_MAX) {
    while (encoder.encode(text).length > LOG_MAX - 3) text = text.slice(0, -1);
    text += '…';
  }
  return text;
}

/** Bursts of 100 lines, then 20 a second; reports how many were dropped. */
export class LogLimiter {
  private tokens = LOG_BURST;
  private last: number | null = null;
  private dropped = 0;

  admit(nowMs: number): number | null {
    if (this.last !== null) {
      const elapsed = Math.max(0, nowMs - this.last) / 1000;
      this.tokens = Math.min(LOG_BURST, this.tokens + elapsed * LOG_RATE);
    }
    this.last = nowMs;
    if (this.tokens >= 1) {
      this.tokens -= 1;
      const dropped = this.dropped;
      this.dropped = 0;
      return dropped;
    }
    this.dropped += 1;
    return null;
  }
}

/** Headers browsers do not let a page set (Fetch's forbidden request-headers): skipped. */
const BROWSER_SETS = new Set([
  'accept-charset',
  'accept-encoding',
  'access-control-request-headers',
  'access-control-request-method',
  'cookie',
  'cookie2',
  'date',
  'dnt',
  'origin',
  'referer',
  'user-agent',
  'via',
]);

/** Whether the browser refuses to let a page set this (lowercase) header. */
export function browserSetsHeader(lower: string): boolean {
  return BROWSER_SETS.has(lower) || lower.startsWith('sec-');
}

function isLoopback(url: URL): boolean {
  const host = url.hostname;
  return host === 'localhost' || host.endsWith('.localhost') || host === '[::1]' || /^127\./.test(host);
}

/** The import object for jco's `instantiate`. */
export function createImports(deps: HostDeps): Record<string, Record<string, unknown>> {
  const limiter = new LogLimiter();
  const limits = { maxResponse: 16 * 1024 * 1024, maxPerCall: 64 * 1024 * 1024, maxTimeout: 30_000, maxRedirects: 5 };

  type PluginRequest = {
    method: string;
    url: string;
    headers: { name: string; value: string }[];
    body: Uint8Array;
    timeoutMs?: number;
    followRedirects: boolean;
  };

  /** What the relay said, as the import's error. */
  function relayFailure(error: RelayError): never {
    deps.onNetworkError(deps.relay?.()?.address ?? '', 'relay', error.code);
    switch (error.code) {
      case 'host':
        fail({ tag: 'not-allowed', val: `the relay does not forward there: ${error.message}` });
      case 'address':
        fail({ tag: 'blocked-address', val: error.message });
      case 'dns':
        fail({ tag: 'dns', val: error.message });
      case 'timeout':
        fail({ tag: 'timeout' });
      case 'request':
        fail({ tag: 'invalid-request', val: error.message });
      case 'token':
        fail({ tag: 'connection', val: 'the relay refused the token (Settings › Sources › Relay)' });
      case 'origin':
        fail({ tag: 'connection', val: 'the relay does not accept this page (start it with --origin)' });
      default:
        fail({ tag: 'connection', val: error.message || 'the relay could not reach the service' });
    }
  }

  /**
   * The request through the relay: every header the plugin set, the jar's cookies first (as the
   * native host sends them), and redirects followed here, each hop checked like the first.
   */
  function relayed(req: PluginRequest, first: string, relay: RelayConfig) {
    const call = deps.call;
    let method = req.method.toUpperCase();
    let target = first;
    let body: Uint8Array | null = req.body.length > 0 ? req.body : null;
    let headers: [string, string][] = req.headers.map((h) => [h.name, h.value]);
    for (let hop = 0; ; hop++) {
      for (;;) {
        const wait = deps.rules.take_token(deps.now());
        if (wait === undefined) break;
        // The plugin's own pace: the service was not asked, so it is not busy (ADR-0053 §2).
        if (deps.now() + wait > call.deadline) fail({ tag: 'timeout' });
        deps.sleepSync(wait);
      }
      const left = call.deadline - deps.now();
      if (left <= 0) fail({ tag: 'timeout' });
      const timeoutMs = Math.max(1, Math.min(req.timeoutMs ?? limits.maxTimeout, limits.maxTimeout, left));
      let sent = headers;
      const jar = deps.cookies?.header(target, deps.wallNow());
      if (jar) {
        const own = headers.find(([name]) => name.toLowerCase() === 'cookie');
        sent = [...headers.filter(([name]) => name.toLowerCase() !== 'cookie'), ['cookie', own ? `${jar}; ${own[1]}` : jar]];
      }
      const wrapped = wrap(relay, method, target, sent);
      let response: TransportResponse;
      try {
        response = deps.http.send({ method: wrapped.method, url: wrapped.url, headers: wrapped.headers, body, timeoutMs });
      } catch (error) {
        if (error instanceof TransportError && error.kind === 'timeout') fail({ tag: 'timeout' });
        relayFailure(new RelayError('unreachable', `cannot reach the relay at ${relay.address}`));
      }
      const lower = new Map(response.headers.map(([name, value]) => [name.toLowerCase(), value]));
      const answer = unwrap(response.status, (name) => lower.get(name) ?? null, response.body);
      if (answer instanceof RelayError) relayFailure(answer);
      const setCookies = answer.headers.filter(([name]) => name === 'set-cookie').map(([, value]) => value);
      if (setCookies.length > 0 && deps.cookies?.store(target, JSON.stringify(setCookies), deps.wallNow())) deps.onCookies?.();
      const location = answer.headers.find(([name]) => name === 'location')?.[1];
      if (req.followRedirects && location !== undefined && [301, 302, 303, 307, 308].includes(answer.status)) {
        if (hop >= limits.maxRedirects) fail({ tag: 'too-many-redirects' });
        let next: { url: string; method: string; drop_body: boolean; cross_origin: boolean } | null;
        try {
          next = JSON.parse(deps.rules.redirect(method, target, answer.status, location));
        } catch (error) {
          fail(variant((error as Error).message));
        }
        if (next) {
          if (next.drop_body) {
            body = null;
            headers = headers.filter(([name]) => !['content-type', 'content-encoding'].includes(name.toLowerCase()));
          }
          // Credentials the plugin set for one origin never travel to another.
          if (next.cross_origin) headers = headers.filter(([name]) => !['authorization', 'cookie'].includes(name.toLowerCase()));
          method = next.method;
          try {
            target = deps.rules.check_request(
              JSON.stringify({
                method,
                url: next.url,
                headers: headers.map(([name, value]) => ({ name, value })),
                body_len: body?.length ?? 0,
              }),
            );
          } catch (error) {
            fail(variant((error as Error).message));
          }
          continue;
        }
      }
      const room = Math.min(limits.maxResponse, limits.maxPerCall - call.received);
      if (response.body.length > room) fail({ tag: 'too-large' });
      call.received += response.body.length;
      return {
        status: answer.status,
        headers: answer.headers.slice(0, 256).map(([name, value]) => ({ name, value })),
        body: response.body,
        url: target,
      };
    }
  }

  const http = {
    send(req: {
      method: string;
      url: string;
      headers: { name: string; value: string }[];
      body: Uint8Array;
      timeoutMs?: number;
      followRedirects: boolean;
    }) {
      const call = deps.call;
      const head = {
        method: req.method,
        url: req.url,
        headers: req.headers,
        body_len: req.body.length,
      };
      let url: string;
      try {
        url = deps.rules.check_request(JSON.stringify(head));
      } catch (error) {
        fail(variant((error as Error).message));
      }
      const relay = deps.relay?.() ?? null;
      if (relay) return relayed(req, url, relay);
      const parsed = new URL(url);
      if (deps.pageIsHttps && parsed.protocol === 'http:' && !isLoopback(parsed)) {
        deps.onNetworkError(`${parsed.origin}${parsed.pathname}`, 'mixed-content');
        fail({
          tag: 'connection',
          val: `mixed content: this page is https and cannot reach ${parsed.origin} over plain http`,
        });
      }
      // max_rps: wait for a token while the call has time. That is the plugin's own pace: the service was
      // not asked, so it is not busy (ADR-0053 §2).
      for (;;) {
        const wait = deps.rules.take_token(deps.now());
        if (wait === undefined) break;
        if (deps.now() + wait > call.deadline) fail({ tag: 'timeout' });
        deps.sleepSync(wait);
      }
      const left = call.deadline - deps.now();
      if (left <= 0) fail({ tag: 'timeout' });
      const timeoutMs = Math.max(1, Math.min(req.timeoutMs ?? limits.maxTimeout, limits.maxTimeout, left));
      const headers: [string, string][] = req.headers
        .filter((h) => !browserSetsHeader(h.name.toLowerCase()))
        .map((h) => [h.name, h.value]);
      let response: TransportResponse;
      try {
        response = deps.http.send({
          method: req.method.toUpperCase(),
          url,
          headers,
          body: req.body.length > 0 ? req.body : null,
          timeoutMs,
        });
      } catch (error) {
        if (error instanceof TransportError && error.kind === 'timeout') fail({ tag: 'timeout' });
        deps.onNetworkError(`${parsed.origin}${parsed.pathname}`, 'network');
        fail({ tag: 'connection', val: (error as Error).message || 'the request failed' });
      }
      if (response.url && response.url !== url && deps.rules.access(response.url) === undefined) {
        fail({ tag: 'not-allowed', val: `${new URL(response.url).origin} is not on the allowlist (after a redirect)` });
      }
      const room = Math.min(limits.maxResponse, limits.maxPerCall - call.received);
      if (response.body.length > room) fail({ tag: 'too-large' });
      call.received += response.body.length;
      return {
        status: response.status,
        headers: response.headers.slice(0, 256).map(([name, value]) => ({ name: name.toLowerCase(), value })),
        body: response.body,
        url: response.url || url,
      };
    },
  };

  const kv = {
    get(key: string) {
      if (!validKvKey(key)) fail({ tag: 'invalid-key', val: 'keys are 1–128 bytes of printable ASCII' });
      return deps.kv.get(key);
    },
    set(key: string, value: Uint8Array) {
      if (!validKvKey(key)) fail({ tag: 'invalid-key', val: 'keys are 1–128 bytes of printable ASCII' });
      if (containsProtected(deps.call, value) || containsProtected(deps.call, encoder.encode(key))) {
        fail({ tag: 'forbidden', val: 'a password typed for this login cannot be stored; exchange it for a token' });
      }
      const current = deps.kv.get(key);
      const used = kvUsed(deps.kv) - (current ? encoder.encode(key).length + current.length : 0);
      if (used + encoder.encode(key).length + value.length > KV_QUOTA) fail({ tag: 'quota-exceeded' });
      const copy = new Uint8Array(value);
      deps.kv.set(key, copy);
      deps.onKv(key, copy);
    },
    delete(key: string) {
      if (!validKvKey(key)) fail({ tag: 'invalid-key', val: 'keys are 1–128 bytes of printable ASCII' });
      if (deps.kv.delete(key)) deps.onKv(key, null);
    },
    setSecret(name: string, value: string) {
      if (!validSecretName(name)) fail({ tag: 'invalid-key', val: 'secret names are 1–64 characters of a-z 0-9 . _ -' });
      if (value.length > MAX_SECRET) fail({ tag: 'invalid-key', val: 'a secret is at most 64 KiB' });
      if (deps.call.keystore && containsProtected(deps.call, encoder.encode(value))) {
        fail({ tag: 'forbidden', val: 'a password typed for this login cannot be stored; exchange it for a token' });
      }
      deps.secrets.set(name, value);
      deps.onSecret(name, value);
    },
    getSecret(name: string) {
      if (!validSecretName(name)) fail({ tag: 'invalid-key', val: 'secret names are 1–64 characters of a-z 0-9 . _ -' });
      return deps.secrets.get(name);
    },
    deleteSecret(name: string) {
      if (!validSecretName(name)) fail({ tag: 'invalid-key', val: 'secret names are 1–64 characters of a-z 0-9 . _ -' });
      if (deps.secrets.delete(name)) deps.onSecret(name, null);
    },
  };

  const algorithm = (tag: string) => tag.charAt(0).toUpperCase() + tag.slice(1);
  const cryptoCall = (f: () => Uint8Array) => {
    try {
      return f();
    } catch (error) {
      fail(variant((error as Error).message));
    }
  };
  /** An `aes-mode` variant as jf-plugin-model's JSON. */
  const aesMode = (mode: { tag: string; val?: unknown }) => {
    switch (mode.tag) {
      case 'cbc':
        return JSON.stringify({ Cbc: Array.from(mode.val as Uint8Array) });
      case 'gcm': {
        const p = mode.val as { nonce: Uint8Array; aad: Uint8Array };
        return JSON.stringify({ Gcm: { nonce: Array.from(p.nonce), aad: Array.from(p.aad) } });
      }
      default:
        return JSON.stringify('Ecb');
    }
  };
  const rsaKey = (key: { tag: string; val: unknown }) => {
    switch (key.tag) {
      case 'pem':
        return JSON.stringify({ Pem: key.val });
      case 'der':
        return JSON.stringify({ Der: Array.from(key.val as Uint8Array) });
      default: {
        const c = key.val as { modulus: Uint8Array; exponent: Uint8Array };
        return JSON.stringify({ Components: { modulus: Array.from(c.modulus), exponent: Array.from(c.exponent) } });
      }
    }
  };
  const crypto = {
    digest: (alg: string, data: Uint8Array) => cryptoCall(() => deps.crypto.digest(algorithm(alg), data)),
    hmac: (alg: string, key: Uint8Array, data: Uint8Array) =>
      cryptoCall(() => deps.crypto.hmac(algorithm(alg), key, data)),
    aesEncrypt: (mode: { tag: string; val?: unknown }, key: Uint8Array, data: Uint8Array) =>
      cryptoCall(() => deps.crypto.aes_encrypt(aesMode(mode), key, data)),
    aesDecrypt: (mode: { tag: string; val?: unknown }, key: Uint8Array, data: Uint8Array) =>
      cryptoCall(() => deps.crypto.aes_decrypt(aesMode(mode), key, data)),
    rsaEncrypt: (key: { tag: string; val: unknown }, padding: string, data: Uint8Array) =>
      cryptoCall(() =>
        deps.crypto.rsa_encrypt(
          rsaKey(key),
          padding === 'pkcs1v15' ? 'Pkcs1v15' : padding === 'oaep-sha1' ? 'OaepSha1' : 'OaepSha256',
          data,
        ),
      ),
    randomBytes(length: number) {
      if (length > MAX_RANDOM) fail({ tag: 'too-large' });
      return deps.random(length);
    },
    // API 1.1: the native hosts sign with a private key from the system keystore; a page keeps none.
    rsaSignPkcs1Sha256(_secret: string, _data: Uint8Array): Uint8Array {
      fail({ tag: 'invalid-input', val: 'not supported in the browser' });
    },
  };

  const clock = {
    nowUtcMs: () => BigInt(Math.floor(deps.wallNow())),
    monotonicMs: () => BigInt(Math.floor(deps.now())),
  };

  const log = {
    log(level: string, message: string) {
      const text = sanitizeLog(message, deps.call.protect);
      const admitted = limiter.admit(deps.now());
      if (admitted === null) return;
      if (admitted > 0) deps.log('warn', `${admitted} log lines dropped (rate limit)`);
      deps.log(level, text);
    },
  };

  // API 1.2: the song's audio during `maker.make`, and speech recognition, which needs the app
  // (Whisper runs natively) and so is not in Jellyfesh Web.
  const declared = (name: string) => (deps.permissions ?? []).includes(name);
  const song = (track: bigint) => {
    if (!declared('audio')) fail({ tag: 'not-declared' });
    const current = deps.audio?.() ?? null;
    if (!current || current.track !== track) {
      fail({ tag: 'unavailable', val: 'this is not the song of the call in progress' });
    }
    // Audio leaves the device only where the person allowed it (the page asked first).
    if (current.consented.length === 0) fail({ tag: 'no-consent', val: [] });
    return current;
  };
  const audio = {
    info(track: bigint) {
      return { durationMs: BigInt(Math.round(song(track).durationMs)) };
    },
    wav(track: bigint, startMs: bigint, lengthMs: bigint) {
      const current = song(track);
      const start = Math.min(Number(startMs), current.durationMs);
      const length = Math.min(Number(lengthMs), MAX_WAV_MS);
      const from = Math.min(current.pcm.length, Math.floor((start * SPEECH_RATE) / 1000));
      const to = Math.min(current.pcm.length, from + Math.floor((length * SPEECH_RATE) / 1000));
      deps.onAudioRead?.();
      return wavOf(current.pcm.subarray(from, to));
    },
  };
  const speech = {
    models() {
      return [];
    },
    transcribe(_track: bigint, _options: unknown) {
      if (!declared('speech')) fail({ tag: 'not-declared' });
      fail({ tag: 'unavailable', val: 'recognition on this device is not available in Jellyfesh Web' });
    },
  };

  // Sentence vectors from an on-device model (API 1.4, for AI Sorting): Jellyfesh Web has no text
  // model, so a plugin that imports `text` still starts and hears why. AI Sorting's plan then says
  // Mood is unavailable, and Style groups by tags only (ADR-0030 §10).
  const text = {
    models() {
      return [];
    },
    embed(_model: string, _texts: string[]) {
      if (!declared('text')) fail({ tag: 'not-declared' });
      fail({ tag: 'unavailable', val: 'on-device text models are not available in Jellyfesh Web' });
    },
  };

  // jco's instantiation mode looks interfaces up without their version (`jellyfesh:plugin/http`);
  // the versioned names of API 1.0 to 1.5 are there too, for tools that use them.
  const interfaces: Record<string, Record<string, unknown>> = { http, kv, crypto, clock, log, audio, speech, text, types: {} };
  const imports: Record<string, Record<string, unknown>> = {};
  for (const [name, value] of Object.entries(interfaces)) {
    imports[`jellyfesh:plugin/${name}`] = value;
    imports[`jellyfesh:plugin/${name}@1.0.0`] = value;
    imports[`jellyfesh:plugin/${name}@1.1.0`] = value;
    imports[`jellyfesh:plugin/${name}@1.2.0`] = value;
    imports[`jellyfesh:plugin/${name}@1.3.0`] = value;
    imports[`jellyfesh:plugin/${name}@1.4.0`] = value;
    imports[`jellyfesh:plugin/${name}@1.5.0`] = value;
  }
  return imports;
}
