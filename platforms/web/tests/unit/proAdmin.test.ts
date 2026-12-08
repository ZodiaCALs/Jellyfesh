// The owner's controller (website/admin, ADR-0032 §4): its codes, hashes, signatures and notes
// match the Rust side's golden vectors (tests/contract/pro-codes.json, made with the TEST SEED
// [7; 32], never a release key), and its GitHub client against a fake GitHub: reading, writing,
// making the branch the first time, and each failure in the owner's words.

import { createCipheriv, hkdfSync } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import * as codes from '../../../../website/admin/codes.js';
import { GitHubError, Repository } from '../../../../website/admin/github.js';

const golden = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/contract/pro-codes.json', import.meta.url)), 'utf8'));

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
    expect((await codes.verifyList(JSON.stringify({ ...file, format: 2 }), keys)).error).toBe('malformed');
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
