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
import * as model from '../../../../website/admin/model.js';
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

// ---- what the pages show of accounts ----------------------------------------------------------------

const DAY = 86_400_000;
const NOW = Date.UTC(2027, 0, 1, 12, 0, 0);
const id = (n: number) => n.toString(16).padStart(2, '0').repeat(32);
const device = (n: number) => n.toString(16).padStart(2, '0').repeat(16);
const CODE = 'c'.repeat(64);
const account = (over: Record<string, unknown> = {}): any => ({
  id: id(1),
  name: 'mio',
  made_by: 'person',
  pro: false,
  pro_until_ms: null,
  devices: 3,
  code: null,
  temporary: false,
  blocked: false,
  note: null,
  made_ms: NOW - 40 * DAY,
  last_ms: NOW - DAY,
  active: 1,
  signed_out: 0,
  ...over,
});
const coded = (over: Record<string, unknown> = {}): any => ({ hash: CODE, lock: '1'.repeat(64), added: '2026-12-01', devices: 2, ...over });

describe('what an account may do', () => {
  it('is what the owner gave it, or what its code gives', () => {
    expect(model.rightOf(account(), null, NOW)).toEqual({ pro: false, until_ms: null, limit: 3, from: null, codeWorks: false });
    expect(model.rightOf(account({ pro: true }), null, NOW)).toMatchObject({ pro: true, until_ms: null, limit: 3, from: 'owner' });
    expect(model.rightOf(account({ pro: true, pro_until_ms: NOW + DAY }), null, NOW)).toMatchObject({ pro: true, until_ms: NOW + DAY, from: 'owner' });
    // Over: when it ended, and nobody's any more.
    expect(model.rightOf(account({ pro: true, pro_until_ms: NOW }), null, NOW)).toMatchObject({ pro: false, until_ms: NOW, from: null });
    expect(model.rightOf(account({ code: CODE }), coded({ expires_ms: NOW + 9 * DAY }), NOW)).toEqual({ pro: true, until_ms: NOW + 9 * DAY, limit: 2, from: 'code', codeWorks: true });
    expect(model.rightOf(account({ code: CODE }), coded({ removed: '2026-12-20' }), NOW)).toMatchObject({ pro: false, until_ms: null, limit: 3, codeWorks: false });
    expect(model.rightOf(account({ code: CODE }), coded({ expires_ms: NOW - 1 }), NOW)).toMatchObject({ pro: false, until_ms: NOW - 1, codeWorks: false });
  });

  it('with both, is the better of each: the later end and the larger limit', () => {
    const both = model.rightOf(account({ code: CODE, pro: true, pro_until_ms: NOW + DAY, devices: 5 }), coded(), NOW);
    expect(both).toEqual({ pro: true, until_ms: null, limit: 5, from: 'owner', codeWorks: true });
    // What ended counts no more.
    expect(model.rightOf(account({ code: CODE, pro: true, pro_until_ms: NOW - DAY, devices: 5 }), coded(), NOW)).toMatchObject({ pro: true, until_ms: null, limit: 2, from: 'code' });
    expect(model.rightOf(account({ code: CODE, pro: true, devices: null }), coded(), NOW).limit).toBeNull();
  });
});

describe('the list of accounts', () => {
  const given = [
    account({ id: id(1), name: 'mio', pro: true, made_by: 'owner', made_ms: NOW - 3 * DAY, last_ms: null, active: 0 }),
    account({ id: id(2), name: 'Émile', made_ms: NOW - 50 * DAY, last_ms: NOW - 31 * DAY }),
    account({ id: id(3), name: '山田太郎', code: CODE, made_ms: NOW - 20 * DAY, last_ms: NOW - 60_000, active: 2 }),
    account({ id: id(4), name: 'zoe', pro: true, pro_until_ms: NOW + 5 * DAY, blocked: true, active: 0, last_ms: NOW - 2 * DAY }),
    account({ id: id(5), name: 'Adam', pro: true, pro_until_ms: NOW + 9 * DAY, devices: 1, active: 2, last_ms: NOW - 3 * DAY }),
  ];
  const notes = new Map<string, string | null>([
    [id(1), 'Met at the concert'],
    [id(2), null],
  ]);
  const rows = model.accountRows(given, { codeOf: (hash: string) => (hash === CODE ? coded() : null), notes, codes: new Map([[CODE, { active: 1 }]]) } as any, NOW) as any[];
  const names = (found: any[]) => found.map((row) => row.name);

  it('counts the devices of a code with those of its account', () => {
    expect(rows[2]).toMatchObject({ pro: true, from: 'code', limit: 2, own: 2, active: 3, over: true, waiting: false });
    expect(rows[0]).toMatchObject({ pro: true, note: 'Met at the concert', sealed: false, given: { pro: true, until_ms: null, limit: 3 } });
    expect(rows[1]).toMatchObject({ pro: false, sealed: true, waiting: true });
    expect(model.countAccounts(rows)).toEqual({ total: 5, pro: 3, waiting: 1, blocked: 1 });
    // The code's page says the same of it, and that one of them is the account's.
    const list = { codes: [coded()] };
    expect(model.codeRows(list, new Map(), new Map([[CODE, { active: 1, last_ms: 5 }]]), NOW, model.accountIndex(rows))[0]).toMatchObject({ active: 3, over: true, account: { name: '山田太郎' } });
  });

  it('is found by name, whatever its case and width, by note, and by its code’s note', () => {
    const found = (text: string, show = '') => names(model.filterAccounts(rows, { text, show } as any, NOW, () => 'Sato the seller'));
    expect(found('MIO')).toEqual(['mio']);
    expect(found('ａｄａｍ')).toEqual(['Adam']);
    expect(found('concert')).toEqual(['mio']);
    expect(found('sato')).toEqual(['山田太郎']);
    expect(found(id(4))).toEqual(['zoe']);
    expect(found('nobody')).toEqual([]);
  });

  it('is filtered by what the owner asks of it', () => {
    const shown = (show: string) => names(model.filterAccounts(rows, { text: '', show } as any, NOW));
    expect(Object.keys(model.ACCOUNT_FILTERS)).toEqual(['', 'pro', 'waiting', 'unused', 'blocked']);
    expect(shown('')).toHaveLength(5);
    expect(shown('pro')).toEqual(['mio', '山田太郎', 'Adam']);
    expect(shown('waiting')).toEqual(['Émile']);
    // Never used, but made three days ago: it has its time.
    expect(shown('unused')).toEqual(['Émile']);
    expect(shown('blocked')).toEqual(['zoe']);
  });

  it('is sorted each way it offers, a thousand of them without a wait', () => {
    const sorted = (by: string) => names(model.sortAccounts(rows, by as any));
    expect(sorted('made')).toEqual(['mio', '山田太郎', 'Adam', 'zoe', 'Émile']);
    expect(sorted('name')).toEqual(['Adam', 'Émile', 'mio', 'zoe', '山田太郎']);
    expect(sorted('last')).toEqual(['山田太郎', 'zoe', 'Adam', 'Émile', 'mio']);
    expect(sorted('devices')[0]).toBe('山田太郎');
    expect(sorted('pro')).toEqual(['Émile', 'zoe', 'Adam', 'mio', '山田太郎']);
    for (const by of Object.keys(model.ACCOUNT_SORTS)) expect(sorted(by)).toHaveLength(5);
    const many = model.accountRows(
      Array.from({ length: 1000 }, (_, i) => account({ id: i.toString(16).padStart(64, '0'), name: `person-${(i * 7919) % 1000}`, made_ms: NOW - i })),
      {},
      NOW,
    ) as any[];
    const started = performance.now();
    for (let i = 0; i < 10; i++) model.sortAccounts(model.filterAccounts(many, { text: 'person-1', show: '' }, NOW), 'name');
    expect((performance.now() - started) / 10).toBeLessThan(50);
  });

  it('says what is worth a look', () => {
    expect(model.attention({ check_at_launch: true }, [], NOW, rows).map((item: any) => [item.kind, item.account?.name ?? names(item.accounts)])).toEqual([
      ['over', '山田太郎'],
      ['over', 'Adam'],
      ['waiting', ['Émile']],
      ['soon', 'Adam'],
    ]);
    // A code that is over its limit with its account is said once.
    const index = model.accountIndex(rows);
    const code = model.codeRows({ codes: [coded()] }, new Map(), new Map([[CODE, { active: 1 }]]), NOW, index);
    expect(model.attention(null, code, NOW, rows).filter((item: any) => item.code)).toEqual([]);
    expect(model.attention(null, code, NOW).map((item: any) => item.kind)).toEqual([]);
  });
});

describe('the sessions of accounts', () => {
  const index = model.accountIndex(
    model.accountRows([account({ id: id(1), name: 'mio', code: CODE, active: 2 }), account({ id: id(2), name: 'ana', pro: true, devices: 1, active: 2 })], { codeOf: () => coded({ devices: 2 }), notes: new Map([[id(2), 'Ana Lima']]) } as any, NOW),
  );
  const session = (hash: string, n: number, over: Record<string, unknown> = {}) => ({ hash, device: device(n), state: 'active', platform: 'macos', os: 'macOS 26.1', model: 'Mac16,10', app: '0.2.0', ip: null, country: null, city: null, first_ms: NOW - n * DAY, last_ms: NOW - n, signed_out_ms: null, lock: null, ...over });
  const rowsOf = (sessions: any[], refused: any[] = []) => model.sessionRows({ sessions, refused } as any, (hash: string) => (hash === CODE ? coded() : null), () => 'The code’s note', index as any) as any[];

  it('have the account’s name and note, and share its limit with its code', () => {
    const rows = rowsOf([session(id(1), 1), session(id(1), 2), session(CODE, 3), session(id(2), 4)]);
    expect(rows.map((row) => [row.account?.name ?? row.note, row.state])).toEqual([
      // The two that signed in first have the two places: the code's own device, then one of the account's.
      ['mio', 'over'],
      ['mio', 'active'],
      ['The code’s note', 'active'],
      ['ana', 'active'],
    ]);
    expect(rows[3]).toMatchObject({ entry: null, note: 'Ana Lima' });
    expect(rows[2]).toMatchObject({ account: null, entry: { hash: CODE } });
  });

  it('count a device once that is signed in both ways', () => {
    const rows = rowsOf([session(id(1), 1), session(CODE, 1, { first_ms: NOW - 9 * DAY }), session(id(1), 2)]);
    expect(rows.every((row) => row.state === 'active')).toBe(true);
  });

  it('are filtered by kind, and found by the account’s name', () => {
    const rows = rowsOf([session(id(1), 1), session(CODE, 3), session(id(2), 4)], [{ hash: id(2), device: device(9), at_ms: NOW, detail: { platform: 'web', os: '', model: 'Firefox 146', app: '0.2.0' }, ip: null, country: null, city: null }]);
    const found = (filter: any) => model.filterSessions(rows, { ...model.ALL_SESSIONS, ...filter }, NOW).map((row: any) => row.device);
    expect(found({ code: 'accounts' })).toEqual([device(9), device(1), device(4)]);
    expect(found({ code: 'codes' })).toEqual([device(3)]);
    expect(found({ code: id(1) })).toEqual([device(1)]);
    expect(found({ text: 'ana lima' })).toEqual([device(9), device(4)]);
    expect(rows[0]).toMatchObject({ state: 'refused', account: { name: 'ana' } });
  });
});

describe('the history of accounts', () => {
  it('has words for everything the server writes', () => {
    const adr = read('docs/adr/0057-accounts.md');
    const named = /The history has the accounts' events: ([^.]+), beside/.exec(adr.replace(/\n/g, ' '))![1];
    const kinds = [...named.matchAll(/`(\w+)`/g)].map((m) => m[1]);
    expect(kinds).toHaveLength(8);
    for (const kind of [...kinds, 'sign_in', 'limit', 'left', 'sign_out', 'limit_changed', 'expiry', 'note']) expect(model.eventText({ kind, detail: {} }, () => 'a day', true), kind).not.toBe(kind);
    const says = (kind: string, detail: object = {}) => model.eventText({ kind, detail }, () => '31 Mar 2027', true);
    expect(says('pro_on', { to: null })).toBe('Pro turned on');
    expect(says('pro_on', { to: 5 })).toBe('Pro turned on until 31 Mar 2027');
    expect(says('password', { by: 'person' })).toBe('Password changed by the person');
    expect(says('password', { by: 'owner' })).toBe('New password made by you');
    expect(says('sign_out', { by: 'person' })).toBe('Signed out from another device');
    expect(says('sign_out')).toBe('Signed out by you');
    expect(says('limit')).toBe('Refused: the account was at its device limit');
    expect(says('expiry', { from: null, to: 5 })).toBe('Pro’s end changed: none → 31 Mar 2027');
  });
});
