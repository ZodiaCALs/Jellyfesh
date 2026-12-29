// The owner's controller (website/admin, ADR-0032 §4, ADR-0043): its codes, hashes, signatures,
// notes, format 2 lists, sealed codes, locks and admin requests match the Rust side's golden vectors
// (tests/contract/pro-codes.json and pro-server.json, made with the TEST SEEDS [7; 32] and [5; 32],
// never release keys); its GitHub client against a fake GitHub (reading, writing, making the branch
// the first time, and each failure in the owner's words); and its Pro server client against a fake
// server.

import { createCipheriv, hkdfSync } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import * as codes from '../../../../website/admin/codes.js';
import { GitHubError, Repository } from '../../../../website/admin/github.js';
import { ProServer, ServerError } from '../../../../website/admin/server.js';

const golden = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/contract/pro-codes.json', import.meta.url)), 'utf8'));
const server = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/contract/pro-server.json', import.meta.url)), 'utf8'));

describe('the controller and the Rust side agree', () => {
  it('reads every typed code as the apps do and hashes it alike', async () => {
    for (const entry of golden.codes) {
      const code = codes.normalise(entry.typed);
      expect(code, entry.typed).not.toBeNull();
      expect(codes.display(code!)).toBe(entry.code);
      expect(await codes.hashCode(code!)).toBe(entry.hash);
    }
    for (const text of golden.malformed) expect(codes.normalise(text), text).toBeNull();
  });

  it('verifies the Rust-signed list and signs the same payload to the same file', async () => {
    const keys = codes.parsePublicKeys(golden.public_key)!;
    const checked = await codes.verifyList(golden.list, keys);
    expect(checked.list?.payload).toBe(golden.payload);
    expect(checked.list?.codes).toHaveLength(3);
    const key = await codes.signingKey(golden.test_seed, 3);
    expect(key.publicText).toBe(golden.public_key);
    expect(codes.payloadText(JSON.parse(golden.payload))).toBe(golden.payload);
    // Ed25519 is deterministic: the same bytes, the same signature, the same file.
    expect(await codes.signList(golden.payload, key)).toBe(golden.list);
  });

  it('seals the notes to the same bytes and opens them', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    for (const note of golden.notes) {
      expect(await codes.sealNote(key.noteKey, note.hash, note.note, codes.unhex(note.nonce)!)).toBe(note.sealed);
      expect(await codes.openNote(key.noteKey, note.hash, note.sealed)).toBe(note.note);
      // Another entry's hash, or another key: it stays sealed.
      expect(await codes.openNote(key.noteKey, '0'.repeat(64), note.sealed)).toBeNull();
      const other = await codes.signingKey('09'.repeat(32), 3);
      expect(await codes.openNote(other.noteKey, note.hash, note.sealed)).toBeNull();
    }
  });

  it('refuses lists that are not the owner’s', async () => {
    const keys = codes.parsePublicKeys(golden.public_key)!;
    const file = JSON.parse(golden.list);
    const tampered = JSON.stringify({ ...file, payload: file.payload.replace('"check_at_launch":true', '"check_at_launch":false') });
    expect((await codes.verifyList(tampered, keys)).error).toBe('bad-signature');
    expect((await codes.verifyList(golden.list, [])).error).toBe('unknown-key');
    expect((await codes.verifyList('{}', keys)).error).toBe('malformed');
    // Relabelled as format 2, it is checked in format 2's domain and fails there; format 3 isn't one.
    expect((await codes.verifyList(JSON.stringify({ ...file, format: 2 }), keys)).error).toBe('bad-signature');
    expect((await codes.verifyList(JSON.stringify({ ...file, format: 3 }), keys)).error).toBe('malformed');
    const other = await codes.signingKey('09'.repeat(32), 3);
    expect((await codes.verifyList(await codes.signList(golden.payload, other), keys)).error).toBe('bad-signature');
  });

  it('makes codes of 20 Crockford characters from random bytes', () => {
    const code = codes.generateCode();
    expect(code).toMatch(/^[0-9A-HJKMNP-TV-Z]{20}$/);
    expect(codes.normalise(code)).toBe(code);
    expect(codes.generateCode((bytes) => bytes.fill(255))).toBe('Z'.repeat(20));
    expect(codes.generateCode((bytes) => bytes.fill(32))).toBe('0'.repeat(20));
  });

  it('never publishes a list older than the one it replaces', () => {
    const previous = { version: 7, updated_ms: 2_000_000_000_000 };
    const next = JSON.parse(codes.nextPayload(previous, [], false, 1_000));
    expect(next).toEqual({ version: 8, updated_ms: 2_000_000_000_001, check_at_launch: false, codes: [] });
    expect(JSON.parse(codes.nextPayload(null, [], true, 5)).version).toBe(1);
  });
});

describe('format 2 lists and the Pro server agree with the Rust side (ADR-0043)', () => {
  it('signs the Rust format 2 payload to the same file, and verifies it', async () => {
    const keys = codes.parsePublicKeys(server.public_key)!;
    const checked = await codes.verifyList(server.list, keys);
    expect(checked.list?.format).toBe(2);
    expect(checked.list?.payload).toBe(server.payload);
    const key = await codes.signingKey(server.test_seed, 3);
    expect(codes.payloadTextV2(JSON.parse(server.payload))).toBe(server.payload);
    expect(await codes.signListV2(server.payload, key)).toBe(server.list);
    // What each entry says, at the vectors' time.
    const entries = checked.list!.codes;
    expect(entries.map((e: any) => codes.entryStatus(e, server.now_ms))).toEqual(['active', 'active', 'removed']);
    expect(codes.entryStatus(entries[0], entries[0].expires_ms)).toBe('expired');
    // A format 2 payload signed in format 1's domain, or relabelled, doesn't verify.
    const file = JSON.parse(server.list);
    expect((await codes.verifyList(JSON.stringify({ ...file, format: 1 }), keys)).error).toBe('bad-signature');
    const twice = JSON.stringify({ ...JSON.parse(server.payload), codes: [entries[0], entries[0]] });
    expect((await codes.verifyList(await codes.signListV2(twice, key), keys)).error).toBe('malformed');
    const zero = JSON.stringify({ ...JSON.parse(server.payload), codes: [{ ...entries[0], devices: 0 }] });
    expect((await codes.verifyList(await codes.signListV2(zero, key), keys)).error).toBe('malformed');
    // A format 1 list's next change is format 2, its entries as they were.
    const v1 = (await codes.verifyList(golden.list, codes.parsePublicKeys(golden.public_key)!)).list!;
    expect(v1.format).toBe(1);
    const next = JSON.parse(codes.nextPayload(v1, v1.codes, true, 1));
    expect(next.codes[0]).toEqual({ hash: v1.codes[0].hash, added: v1.codes[0].added, note: v1.codes[0].note });
  });

  it('names the Pro server as the Rust side does, keeps it named through every other change, and reads one the apps can’t use as none (ADR-0054)', async () => {
    const keys = codes.parsePublicKeys(server.public_key)!;
    const key = await codes.signingKey(server.test_seed, 3);
    expect(codes.payloadTextV2(JSON.parse(server.payload_with_server))).toBe(server.payload_with_server);
    expect(await codes.signListV2(server.payload_with_server, key)).toBe(server.list_with_server);
    const { list } = await codes.verifyList(server.list_with_server, keys);
    expect(list?.server).toEqual(server.server);
    expect((await codes.verifyList(server.list, keys)).list?.server).toBeNull();
    // A code added, the switch turned: the server stays. Another one, or none, only when asked.
    const next = (...change: any[]) => JSON.parse(codes.nextPayload(list, list!.codes, false, list!.updated_ms + 1, ...change));
    expect(next().server).toEqual(server.server);
    expect(next({ url: 'https://other.example', keys: server.server.keys }).server.url).toBe('https://other.example');
    expect(next(null)).not.toHaveProperty('server');
    expect(JSON.parse(codes.nextPayload(null, [], true))).not.toHaveProperty('server');
    // Only https, a host and a port, and at least one key: anything else is no server.
    const read = async (named: unknown) => (await codes.verifyList(await codes.signListV2(JSON.stringify({ version: 1, updated_ms: 1, check_at_launch: true, server: named, codes: [] }), key), keys)).list;
    expect((await read({ url: 'https://pro.example:8443/', keys: server.server.keys }))?.server?.url).toBe('https://pro.example:8443');
    for (const bad of [{ url: 'http://pro.example' }, { url: 'https://pro.example/v1' }, { url: 'https://me@pro.example' }, { url: 'https://pro.example:0' }, { url: 7 }, { keys: '' }, { keys: 'nonsense' }]) {
      const unusable = await read({ ...server.server, ...bad });
      expect(unusable, JSON.stringify(bad)).toBeTruthy();
      expect(unusable!.server, JSON.stringify(bad)).toBeNull();
    }
    expect((await read('https://pro.example'))?.server).toBeNull();
  });

  it('makes the same proofs and locks, and seals codes to the same bytes', async () => {
    for (const code of server.codes) {
      const plain = codes.normalise(code.code)!;
      expect(await codes.hashCode(plain)).toBe(code.hash);
      expect(await codes.proofOf(plain)).toBe(code.proof);
      expect(await codes.lockOf(plain)).toBe(code.lock);
    }
    const key = await codes.signingKey(server.test_seed, 3);
    for (const sealed of server.sealed_codes) {
      expect(await codes.sealCode(key.codeKey, sealed.hash, sealed.code, codes.unhex(sealed.nonce)!)).toBe(sealed.sealed);
      expect(await codes.openCode(key.codeKey, sealed.hash, sealed.sealed)).toBe(sealed.code);
      // Not with the notes' key, not for another entry, not with another signing key.
      expect(await codes.openNote(key.noteKey, sealed.hash, sealed.sealed)).toBeNull();
      expect(await codes.openCode(key.codeKey, '0'.repeat(64), sealed.sealed)).toBeNull();
      expect(await codes.openCode((await codes.signingKey('09'.repeat(32), 3)).codeKey, sealed.hash, sealed.sealed)).toBeNull();
    }
    expect(codes.CODE_KEY_INFO).not.toBe(codes.NOTE_KEY_INFO);
  });

  it('signs admin requests as the Rust side does', async () => {
    const key = await codes.signingKey(server.test_seed, 3);
    const payload = codes.adminPayload('devices', { hash: JSON.parse(server.admin_payload).hash }, JSON.parse(server.admin_payload).at_ms, server.nonce);
    expect(payload).toBe(server.admin_payload);
    expect(await codes.signAdmin(payload, key)).toBe(server.admin);
  });

  it('turns the expiry day into the moment after it, in UTC, and back', () => {
    const ms = codes.expiryOfDay('2027-01-15');
    expect(ms).toBe(Date.UTC(2027, 0, 16));
    expect(codes.dayOfExpiry(ms!)).toBe('2027-01-15');
    expect(codes.expiryOfDay('')).toBeNull();
    expect(codes.expiryOfDay('15/01/2027')).toBeNull();
  });
});

describe('the controller’s Pro server client', () => {
  function fakeServer(answer: (op: any) => [number, unknown]) {
    const calls: { url: string; body: any; payload: any; type: string | null }[] = [];
    const fetch = async (url: string, init: RequestInit) => {
      const body = JSON.parse(String(init.body));
      const payload = JSON.parse(body.payload);
      calls.push({ url, body, payload, type: new Headers(init.headers).get('content-type') });
      const [status, json] = answer(payload);
      return new Response(JSON.stringify(json), { status, headers: { 'content-type': 'application/json' } });
    };
    return { fetch, calls };
  }

  it('signs each request with the owner’s key, a fresh nonce and the time', async () => {
    const key = await codes.signingKey(server.test_seed, 3);
    const fake = fakeServer((op) => (op.op === 'devices' ? [200, { devices: [{ device: server.device, state: 'active' }] }] : [200, { ok: true, signed_out: true, events: [], codes: [] }]));
    const client = new ProServer({ url: 'https://pro.example.workers.dev/', key, fetch: fake.fetch, now: () => 1_800_000_000_000 });
    const hash = server.codes[0].hash;
    // With the server's time and the devices the limit kept out (ADR-0054).
    expect(await client.devices(hash)).toEqual({ now_ms: 1_800_000_000_000, devices: [{ device: server.device, state: 'active' }], refused: [] });
    expect(await client.signOut(hash, server.device)).toBe(true);
    await client.log(hash, 'expiry', null, 1_900_000_000_000);
    await client.forget(hash);
    expect(fake.calls.map((c) => c.payload.op)).toEqual(['devices', 'sign_out', 'log', 'forget']);
    expect(fake.calls.every((c) => c.url === 'https://pro.example.workers.dev/v1/admin' && c.type === 'text/plain;charset=UTF-8')).toBe(true);
    expect(fake.calls[1].payload).toMatchObject({ op: 'sign_out', at_ms: 1_800_000_000_000, hash, device: server.device });
    expect(fake.calls[2].payload).toMatchObject({ kind: 'expiry', from: null, to: 1_900_000_000_000 });
    expect(new Set(fake.calls.map((c) => c.payload.nonce)).size).toBe(4);
    // Each signature checks out with the owner's public key, in the admin domain.
    const [, publicHex] = server.public_key.split(':');
    const verifying = await crypto.subtle.importKey('raw', codes.unhex(publicHex)!, { name: 'Ed25519' }, false, ['verify']);
    for (const call of fake.calls) {
      const message = new TextEncoder().encode(`jellyfesh pro admin v1\0${call.body.payload}`);
      expect(await crypto.subtle.verify({ name: 'Ed25519' }, verifying, codes.unhex(call.body.signature)!, message)).toBe(true);
      expect(call.body.key_id).toBe(3);
    }
  });

  it('says what went wrong in the owner’s words', async () => {
    const key = await codes.signingKey(server.test_seed, 3);
    const failing = (status: number, json: unknown) => new ProServer({ url: 'https://p.example', key, fetch: async () => new Response(JSON.stringify(json), { status }) });
    const kind = async (promise: Promise<unknown>) => {
      try {
        await promise;
      } catch (error) {
        expect(error).toBeInstanceOf(ServerError);
        return [(error as ServerError).kind, (error as ServerError).message];
      }
      return null;
    };
    expect((await kind(failing(401, { error: 'clock' }).summary()))![1]).toContain('clock');
    expect((await kind(failing(401, { error: 'bad-signature' }).summary()))![1]).toContain('JF_LICENCE_PUBLIC_KEYS');
    expect((await kind(failing(403, { error: 'origin' }).summary()))![1]).toContain('JF_PRO_ADMIN_ORIGIN');
    expect((await kind(failing(429, { error: 'rate-limited' }).summary()))![0]).toBe('rate');
    expect((await kind(failing(503, { error: 'no-keys' }).summary()))![1]).toContain('503');
    const offline = new ProServer({ url: 'https://p.example', key, fetch: async () => Promise.reject(new TypeError('offline')) });
    expect((await kind(offline.summary()))![0]).toBe('network');
  });
});

describe('the remembered token', () => {
  const TOKEN = 'github_pat_11ABCDEFG0123456789_invented';

  it('seals the token so that only the same signing key opens it', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const sealed = await codes.sealToken(key.tokenKey, TOKEN);
    expect(sealed).not.toContain(TOKEN);
    expect(atob(sealed)).not.toContain(TOKEN);
    expect(await codes.openToken(key.tokenKey, sealed)).toBe(TOKEN);
    // The key comes from the seed alone: the same seed under another key id opens it too.
    expect(await codes.openToken((await codes.signingKey(golden.test_seed, 7)).tokenKey, sealed)).toBe(TOKEN);
    // A random nonce each time.
    expect(await codes.sealToken(key.tokenKey, TOKEN)).not.toBe(sealed);
  });

  it('opens nothing with another key, the notes’ key, or after a change', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const other = await codes.signingKey('09'.repeat(32), 3);
    const sealed = await codes.sealToken(key.tokenKey, TOKEN);
    expect(await codes.openToken(other.tokenKey, sealed)).toBeNull();
    expect(await codes.openToken(key.noteKey, sealed)).toBeNull();
    const note = golden.notes[0];
    expect(await codes.openNote(key.tokenKey, note.hash, note.sealed)).toBeNull();
    const bytes = codes.unbase64(sealed);
    for (const at of [0, 12, bytes.length - 1]) {
      const changed = bytes.slice();
      changed[at] ^= 1;
      expect(await codes.openToken(key.tokenKey, codes.base64(changed)), `byte ${at}`).toBeNull();
    }
    expect(await codes.openToken(key.tokenKey, codes.base64(bytes.slice(0, 27)))).toBeNull();
    expect(await codes.openToken(key.tokenKey, 'not base64 at all!')).toBeNull();
  });

  it('is AES-256-GCM under HKDF-SHA256 of the seed with its own info, as Node’s own crypto makes it', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const nonce = Uint8Array.from({ length: 12 }, (_, i) => i + 1);
    const raw = Buffer.from(hkdfSync('sha256', Buffer.from(golden.test_seed, 'hex'), Buffer.alloc(0), 'jellyfesh controller token v1', 32));
    const cipher = createCipheriv('aes-256-gcm', raw, nonce);
    const expected = Buffer.concat([Buffer.from(nonce), cipher.update(TOKEN, 'utf8'), cipher.final(), cipher.getAuthTag()]).toString('base64');
    expect(await codes.sealToken(key.tokenKey, TOKEN, nonce)).toBe(expected);
    expect(codes.TOKEN_KEY_INFO).not.toBe(codes.NOTE_KEY_INFO);
  });
});

/** A fake GitHub: answers by method and path, and records what it was asked. */
function fakeGitHub(routes: Record<string, (body: any) => [number, unknown]>) {
  const calls: { method: string; path: string; body: any; auth: string | null }[] = [];
  const fetch = async (url: string, init: RequestInit) => {
    const path = url.replace('https://api.github.com', '');
    const body = init.body ? JSON.parse(String(init.body)) : null;
    calls.push({ method: init.method ?? 'GET', path, body, auth: new Headers(init.headers).get('authorization') });
    const route = routes[`${init.method ?? 'GET'} ${path.split('?')[0]}`];
    const [status, json] = route ? route(body) : [404, { message: 'Not Found' }];
    return new Response(json === undefined ? null : JSON.stringify(json), { status, headers: { 'content-type': 'application/json' } });
  };
  return { fetch, calls };
}

const repo = (fetch: any) => new Repository({ repository: 'owner/jellyfesh', branch: 'pro-codes', path: 'pro-codes.json', token: 'github_pat_test', fetch });

describe('the controller’s GitHub client', () => {
  it('reads the list, writes it with its sha, and sends the token only to GitHub', async () => {
    const text = golden.list;
    const github = fakeGitHub({
      'GET /repos/owner/jellyfesh': () => [200, { full_name: 'owner/jellyfesh' }],
      'GET /repos/owner/jellyfesh/contents/pro-codes.json': () => [200, { type: 'file', encoding: 'base64', sha: 'abc', content: `${codes.base64(new TextEncoder().encode(text)).replace(/(.{60})/g, '$1\n')}\n` }],
      'PUT /repos/owner/jellyfesh/contents/pro-codes.json': () => [200, { content: { sha: 'def' } }],
    });
    const r = repo(github.fetch);
    expect(await r.check()).toEqual({ name: 'owner/jellyfesh' });
    expect(await r.read()).toEqual({ sha: 'abc', text });
    expect(github.calls[1].path).toBe('/repos/owner/jellyfesh/contents/pro-codes.json?ref=pro-codes');
    expect(await r.write('new list', 'abc', 'Pro codes: one added')).toBe('def');
    const put = github.calls[2].body;
    expect(put).toEqual({ message: 'Pro codes: one added', content: codes.base64(new TextEncoder().encode('new list')), sha: 'abc', branch: 'pro-codes' });
    expect(github.calls.every((c) => c.auth === 'Bearer github_pat_test')).toBe(true);
  });

  it('makes the branch with the list as its only file the first time', async () => {
    const github = fakeGitHub({
      'POST /repos/owner/jellyfesh/git/blobs': () => [201, { sha: 'blob1' }],
      'POST /repos/owner/jellyfesh/git/trees': () => [201, { sha: 'tree1' }],
      'POST /repos/owner/jellyfesh/git/commits': () => [201, { sha: 'commit1' }],
      'POST /repos/owner/jellyfesh/git/refs': () => [201, { ref: 'refs/heads/pro-codes' }],
    });
    const r = repo(github.fetch);
    expect(await r.read()).toEqual({ sha: null, text: null });
    expect(await r.create('first list', 'Pro codes: one added')).toBe('blob1');
    expect(github.calls[1]).toMatchObject({ method: 'GET', path: '/repos/owner/jellyfesh/git/ref/heads/pro-codes' });
    const [, tree, commit, ref] = github.calls.slice(2).map((c) => c.body);
    expect(tree).toEqual({ tree: [{ path: 'pro-codes.json', mode: '100644', type: 'blob', sha: 'blob1' }] });
    expect(commit).toEqual({ message: 'Pro codes: one added', tree: 'tree1', parents: [] });
    expect(ref).toEqual({ ref: 'refs/heads/pro-codes', sha: 'commit1' });
  });

  it('adds the list to a branch that is there without it', async () => {
    const github = fakeGitHub({
      'GET /repos/owner/jellyfesh/git/ref/heads/pro-codes': () => [200, { ref: 'refs/heads/pro-codes', object: { sha: 'c0' } }],
      'PUT /repos/owner/jellyfesh/contents/pro-codes.json': () => [201, { content: { sha: 'blob9' } }],
    });
    expect(await repo(github.fetch).create('first list', 'Pro codes: one added')).toBe('blob9');
    expect(github.calls.map((c) => `${c.method} ${c.path}`)).toEqual([
      'GET /repos/owner/jellyfesh/git/ref/heads/pro-codes',
      'PUT /repos/owner/jellyfesh/contents/pro-codes.json',
    ]);
    // No sha: the file is new on that branch.
    expect(github.calls[1].body).toEqual({ message: 'Pro codes: one added', content: codes.base64(new TextEncoder().encode('first list')), branch: 'pro-codes' });
  });

  it('says what went wrong: a bad token, no permission, a conflict', async () => {
    const failing = (status: number, message: string, extra: Record<string, string> = {}) =>
      new Repository({
        repository: 'owner/jellyfesh',
        branch: 'pro-codes',
        path: 'pro-codes.json',
        token: 't',
        fetch: async () => new Response(JSON.stringify({ message }), { status, headers: extra }),
      });
    const kind = async (promise: Promise<unknown>) => {
      try {
        await promise;
      } catch (error) {
        expect(error).toBeInstanceOf(GitHubError);
        return [(error as GitHubError).kind, (error as GitHubError).message];
      }
      return null;
    };
    const [badToken, badTokenText] = (await kind(failing(401, 'Bad credentials').check()))!;
    expect(badToken).toBe('token');
    expect(badTokenText).toContain('didn’t accept this token');
    expect((await kind(failing(404, 'Not Found').check()))![0]).toBe('access');
    expect((await kind(failing(403, 'Resource not accessible by personal access token').write('x', 'abc', 'm')))![0]).toBe('access');
    expect((await kind(failing(409, 'pro-codes.json does not match abc').write('x', 'abc', 'm')))![0]).toBe('conflict');
    expect((await kind(failing(422, '"sha" wasn\'t supplied.').write('x', null as any, 'm')))![0]).toBe('conflict');
    expect((await kind(failing(403, 'API rate limit exceeded', { 'x-ratelimit-remaining': '0' }).check()))![0]).toBe('rate');
    const offline = new Repository({ repository: 'o/r', branch: 'b', path: 'p', token: 't', fetch: async () => Promise.reject(new TypeError('offline')) });
    expect((await kind(offline.check()))![0]).toBe('network');
  });
});
