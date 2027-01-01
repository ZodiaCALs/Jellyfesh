// Accounts in the owner's control panel (website/admin/accounts.js, letter.js and server.js, ADR-0057):
// names, passwords' keys, the sealed note and the signed requests match the golden vectors the Rust side
// and the server check too (tests/contract/pro-accounts.json, made with the TEST keys, never release
// keys); a made password is easy to read out; and the words to send call everything as the apps do.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import * as accounts from '../../../../website/admin/accounts.js';
import * as codes from '../../../../website/admin/codes.js';
import { LANGUAGES, letter } from '../../../../website/admin/letter.js';
import { ProServer, ServerError } from '../../../../website/admin/server.js';

const read = (path: string) => readFileSync(fileURLToPath(new URL(`../../../../${path}`, import.meta.url)), 'utf8');
const golden = JSON.parse(read('tests/contract/pro-accounts.json'));

describe('names', () => {
  it('are kept in NFKC, and are the same when their folded forms are', async () => {
    for (const { name, kept, folded, salt } of golden.names) {
      expect(accounts.readName(name), name).toBe(kept);
      expect(accounts.foldName(name), name).toBe(folded);
      expect(codes.hex(await accounts.saltOf(name)), name).toBe(salt);
    }
  });

  it('can’t be too short or long, have spaces or other signs, or what nobody can see', () => {
    for (const { name, why } of golden.bad_names) expect(accounts.readName(name), why).toBeNull();
  });
});

describe('a password', () => {
  it('makes the key the apps make, with as many rounds', async () => {
    expect(accounts.ROUNDS).toBe(golden.rounds);
    for (const { name, password, key } of golden.keys) expect(await accounts.keyOf(name, password), name).toBe(key);
    for (const { password, salt, rounds, key } of golden.quick_keys) expect(await accounts.stretch(password, codes.unhex(salt)!, rounds), password).toBe(key);
  });

  it('that the panel makes is four groups of letters and digits that look like no others', () => {
    const made = Array.from({ length: 200 }, () => accounts.makePassword());
    for (const password of made) expect(password).toMatch(/^[2-9cdfhjkmprtwxy]{4}(-[2-9cdfhjkmprtwxy]{4}){3}$/);
    expect(new Set(made).size).toBe(made.length);
    // Every letter comes as often: 21 of them, and 256 isn't a multiple of it, so 252 and up are left out.
    expect(accounts.makePassword((bytes: Uint8Array) => bytes.map((_, i) => 252 + (i % 4)).fill(0, 16))).toBe('2222-2222-2222-2222');
    expect(accounts.makePassword((bytes: Uint8Array) => bytes.fill(251))).toBe('yyyy-yyyy-yyyy-yyyy');
  });

  it('is long enough for the apps, whatever it is made of', () => {
    const bits = 16 * Math.log2(accounts.PASSWORD_LETTERS.length);
    expect(bits).toBeGreaterThan(70);
    expect(accounts.newId()).toMatch(/^[0-9a-f]{64}$/);
    expect(accounts.newId()).not.toBe(accounts.newId());
  });
});

describe('the requests about accounts', () => {
  const answering = (status: number, json: unknown) => {
    const asked: { body: string; payload: any }[] = [];
    const fetch = async (_url: string, init: RequestInit) => {
      const body = String(init.body);
      asked.push({ body, payload: JSON.parse(JSON.parse(body).payload) });
      return new Response(JSON.stringify(json), { status });
    };
    return { asked, fetch: fetch as any };
  };
  const at_ms = JSON.parse(golden.admin_payload).at_ms;
  const wanted = golden.admin_payloads.map((payload: string) => JSON.parse(payload));
  const without = ({ at_ms: _at, nonce: _nonce, ...rest }: any) => rest;

  it('are the ones the server’s tests take', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const { asked, fetch } = answering(200, { ok: true });
    const server = new ProServer({ url: 'https://pro.example.org', key, fetch, now: () => at_ms });
    const [add, , set, block, password, forget, signUp] = wanted;
    const { op: _op, ...given } = without(add);
    await server.addAccount(given);
    await server.accounts();
    await server.setAccount(set.id, { pro: set.pro, pro_until_ms: set.pro_until_ms, devices: set.devices, note: set.note });
    await server.setAccount(block.id, { blocked: true });
    await server.setPassword(password.id, password.key, true);
    await server.forgetAccount(forget.id);
    await server.setSignUp(signUp.value);
    expect(asked.map(({ payload }) => without(payload))).toEqual(wanted.map(without));
    // Field for field in the same order, and signed the same: the whole request is the golden one.
    expect(asked.map(({ payload }) => Object.keys(payload))).toEqual(wanted.map((payload: any) => Object.keys(payload)));
    expect(codes.adminPayload('account_add', given, at_ms, wanted[0].nonce)).toBe(golden.admin_payload);
    expect(await codes.signAdmin(golden.admin_payload, key)).toBe(golden.admin);
  });

  it('seal a note for the account’s id, so that only the owner reads it', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const { id, note, nonce, sealed } = golden.note;
    expect(await codes.sealNote(key.noteKey, id, note, codes.unhex(nonce)!)).toBe(sealed);
    expect(await codes.openNote(key.noteKey, id, sealed)).toBe(note);
    expect(await codes.openNote(key.noteKey, '0'.repeat(64), sealed)).toBeNull();
  });

  it('read every account and who may make one, and how many devices were signed out', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const server = (json: unknown, status = 200) => new ProServer({ url: 'https://pro.example.org', key, fetch: answering(status, json).fetch });
    expect(await server(golden.panel.accounts).accounts()).toEqual(golden.panel.accounts);
    expect(await server({ ok: true, devices: 2 }).setAccount('a', { blocked: true })).toBe(2);
    expect(await server({ ok: true }).setAccount('a', { pro: true })).toBe(0);
    expect(await server({ ok: true, devices: 1 }).setPassword('a', 'k', true)).toBe(1);
  });

  it('say what went wrong in the owner’s words', async () => {
    const key = await codes.signingKey(golden.test_seed, 3);
    const failing = (status: number, error: string, url = 'https://pro.example.org') =>
      new ProServer({ url, key, fetch: answering(status, { error }).fetch }).accounts().catch((e: ServerError) => [e.kind, e.message]);
    expect(await failing(409, 'taken')).toEqual(['taken', expect.stringContaining('There is an account with this name already')]);
    expect(await failing(400, 'name')).toEqual(['name', expect.stringContaining('3 to 64 letters, numbers')]);
    expect(await failing(404, 'unknown-account')).toEqual(['gone', expect.stringContaining('deleted')]);
    // An older server: deployed again on Cloudflare, updated anywhere else.
    expect(await failing(400, 'unknown-op')).toEqual(['old', expect.stringContaining('Update it (the Server page)')]);
    expect(await failing(400, 'unknown-op', 'https://jellyfesh-pro.example.workers.dev')).toEqual(['old', expect.stringContaining('Deploy it again (the Server page)')]);
  });
});

describe('the words to send', () => {
  const who = { name: 'mio@example.com', password: '7k3w-c9pt-hm4x-2dyf', site: 'https://owner.github.io/jellyfesh/' };
  const languages = Object.keys(LANGUAGES) as (keyof typeof LANGUAGES)[];
  /** The glossary's rows, by the English. */
  const glossary = new Map(
    read('docs/translations.md')
      .split('\n')
      .filter((line) => line.startsWith('| '))
      .map((line) => line.split('|').map((cell) => cell.trim()))
      .map(([, en, ...rest]) => [en, { en, ja: rest[0], 'zh-Hans': rest[1], 'zh-Hant': rest[2] } as Record<string, string>]),
  );

  it('have the name and the password on lines of their own, and where to get Jellyfesh', () => {
    for (const language of languages) {
      const text = letter(language, who);
      const lines = text.split('\n');
      expect(lines.filter((line) => line.endsWith(who.name)), language).toHaveLength(1);
      expect(lines.filter((line) => line.endsWith(who.password)), language).toHaveLength(1);
      expect(text).toContain('https://owner.github.io/jellyfesh/download.html\n');
      expect(text).toContain('https://owner.github.io/jellyfesh/app/\n');
      expect(text).toContain('0.2.0');
      // For a new password there is nothing to install.
      const again = letter(language, { ...who, again: true });
      expect(again).toContain(who.password);
      expect(again).not.toContain('download.html');
    }
  });

  it('call places, buttons and fields as the apps do in that language', () => {
    for (const language of languages) {
      const word = (en: string) => {
        const found = glossary.get(en)?.[language];
        expect(found, `${en} in the glossary`).toBeTruthy();
        return found!;
      };
      for (const text of [letter(language, who), letter(language, { ...who, again: true })]) {
        expect(text).toContain(`${word('Settings')} › ${word('Extensions')} › Jellyfesh Pro`);
        expect(text).toContain(word('Sign In…'));
        expect(text).toMatch(new RegExp(`^${word('Account Name')}(: |：)mio`, 'm'));
        expect(text).toMatch(new RegExp(`^${word('Password')}(: |：)7k3w`, 'm'));
        expect(text).not.toMatch(/[{}]|undefined/);
      }
    }
  });
});
