// Writes tests/contract/pro-accounts.json: the golden vectors of accounts (ADR-0057), which the
// Rust side (core/jf-licence), the control panel (website/admin) and this server check alike. Made
// with Node's own `crypto` and nothing of the server's, so that the server's tests check its code
// against something else. Everything in it is invented, the keys are the TEST seeds of
// pro-server.json, never release keys, and the same run always gives the same file.
//
//   node test/golden-accounts.mjs            writes the file
//   node test/golden-accounts.mjs --check    says whether the file is what this script writes

import { createCipheriv, createHash, createPrivateKey, createPublicKey, hkdfSync, pbkdf2Sync, sign } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { argv, exit } from 'node:process';

const FILE = new URL('../../../tests/contract/pro-accounts.json', import.meta.url);
const server = JSON.parse(readFileSync(new URL('../../../tests/contract/pro-server.json', import.meta.url), 'utf8'));

const SALT = 'jellyfesh pro account salt v1\0';
const VERIFIER = 'jellyfesh pro account verifier v1\0';
const ANSWER = 'jellyfesh pro account v1\0';
const CHECK = 'jellyfesh pro server v1\0';
const ADMIN = 'jellyfesh pro admin v1\0';
const LOCK = 'jellyfesh pro code lock v1\0';
const NOTE = 'jellyfesh pro code notes v1';
const ROUNDS = 600_000;

const sha256 = (...parts) => parts.reduce((hash, part) => hash.update(part), createHash('sha256')).digest('hex');
const bytes = (hex) => Buffer.from(hex, 'hex');
const fold = (name) => name.normalize('NFKC').toLowerCase();
const saltOf = (name) => sha256(SALT, fold(name));
const keyOf = (password, saltHex, rounds) => pbkdf2Sync(password.normalize('NFKC'), bytes(saltHex), rounds, 32, 'sha256').toString('hex');
const verifierOf = (id, key) => sha256(VERIFIER, bytes(id), bytes(key));
const lockOf = (proof) => sha256(LOCK, bytes(proof));

/** An Ed25519 key from its seed: PKCS #8 is a fixed prefix (RFC 8410), then the 32 bytes. */
const signingKey = (seed) => createPrivateKey({ key: Buffer.concat([bytes('302e020100300506032b657004220420'), bytes(seed)]), format: 'der', type: 'pkcs8' });
const publicText = (id, key) => `${id}:${createPublicKey(key).export({ format: 'der', type: 'spki' }).subarray(-32).toString('hex')}`;
const signed = (key, context, payload) => sign(null, Buffer.concat([Buffer.from(context), Buffer.from(payload)]), key).toString('hex');

const listKey = signingKey(server.test_seed);
const serverKey = signingKey(server.server_seed);
if (publicText(3, listKey) !== server.public_key || publicText(1, serverKey) !== server.server_key) throw new Error('not the TEST keys of pro-server.json');

// ---- who and what the vectors are about ---------------------------------------------------------

const [code] = server.codes;
const nonce = server.nonce;
const device = server.device;
const now = 1_796_688_001_234; // 2026-12-08, as in pro-server.json
const listed = 1_796_688_000_000;
const codeEnds = 1_799_280_000_000;
const DAY = 86_400_000;

const TARO = '101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f';
const MIO = 'a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf';
const PROOF = '5e'.repeat(32);
const PHONE = 'fedcba9876543210fedcba9876543210';
const BROWSER = 'aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb';

// ---- names and passwords ------------------------------------------------------------------------

/** The rule for names, as `rules.name` below says it. */
function usable(name) {
  const text = name.normalize('NFKC');
  return /^[\p{Alphabetic}\p{Mark}\p{Number}._@+-]{3,64}$/u.test(text) && !/[\u034F\u115F\u1160\u17B4\u17B5\u180B-\u180F\uFE00-\uFE0F\u{E0100}-\u{E01EF}]/u.test(text);
}

const names = [
  'taro',
  'Taro.Yamada',
  'TARO',
  'Ｔａｒｏ',
  'Mio+Music@Example.COM',
  'x_1',
  'José',
  'Jose\u0301',
  'JOSÉ',
  '山田太郎',
  '小明同学',
  '小明同學',
  'さくら',
  'ﾊﾞﾝﾄﾞ２号',
  '김민준',
  'İSTANBUL',
  'ISPARTA',
  'ısparta',
  'ΟΔΥΣΣΕΥΣ',
  'Οδυσσευς',
  'ΣΑΣ.ΣΑΣ',
  'Straße',
  'ﬁnn',
  '\u212Aelvin',
  '㍿',
  'Ⅷteam',
  'नमस्ते',
  'สวัสดี',
  'n'.repeat(64),
].map((name) => {
  if (!usable(name)) throw new Error(`${name} cannot be a name`);
  return { name, kept: name.normalize('NFKC'), folded: fold(name), salt: saltOf(name) };
});

const badNames = [
  ['', 'empty'],
  ['ab', 'shorter than 3'],
  ['名前', 'shorter than 3'],
  ['n'.repeat(65), 'longer than 64'],
  ['㍿'.repeat(17), 'longer than 64 once in NFKC'],
  ['two words', 'a space'],
  ['taro ', 'a space at the end'],
  ['山田\u3000太郎', 'an ideographic space'],
  ['taro\tyamada', 'a tab'],
  ['taro!', 'a mark that is not one of . _ - @ +'],
  ['山田・太郎', 'a mark that is not one of . _ - @ +'],
  ['½½½', 'a mark that is not one of . _ - @ + once in NFKC'],
  ['taro🎵', 'a symbol'],
  ['ta\u200Dro', 'a character nobody can see'],
  ['taro\uFE00', 'a character nobody can see'],
  ['\u3164\u3164\u3164', 'a character nobody can see'],
].map(([name, why]) => {
  if (usable(name)) throw new Error(`${name} could be a name`);
  return { name, why };
});

const passwords = [
  ['correct horse battery staple', true],
  ['12345678', true],
  ['1234567', false],
  ['        ', true],
  ['p\u00E4ssw\u00F6rd', true],
  ['pa\u0308sswo\u0308rd', true],
  ['ｐａｓｓｗｏｒｄ', true],
  ['パスワードです！', true],
  ['密码密码密码密码', true],
  ['🎵🎶🎵🎶🎵🎶🎵🎶', true],
  ['🎵🎶🎵🎶', false],
  ['x'.repeat(128), true],
  ['x'.repeat(129), false],
].map(([password, ok]) => {
  const nfkc = password.normalize('NFKC');
  const characters = [...nfkc].length;
  if (ok !== (characters >= 8 && characters <= 128)) throw new Error(`the password ${password} is not what it says`);
  return { password, nfkc, characters, ok };
});

// Two that are the same person, the same password: typed in other forms of the same characters.
const keys = [
  ['Taro', 'correct horse battery staple'],
  ['ＴＡＲＯ', 'ｃｏｒｒｅｃｔ horse battery staple'],
  ['Mio+Music@Example.COM', 'pa\u0308sswo\u0308rd'],
  ['山田太郎', '密码密码密码密码'],
  ['ΟΔΥΣΣΕΥΣ', '🎵🎶🎵🎶🎵🎶🎵🎶'],
].map(([name, password]) => ({ name, password, salt: saltOf(name), rounds: ROUNDS, key: keyOf(password, saltOf(name), ROUNDS) }));
if (keys[0].key !== keys[1].key) throw new Error('the same name and password give two keys');

// The same function with few rounds, for a quick test of each implementation.
const quick = [
  ['password', 1],
  ['correct horse battery staple', 2],
  ['p\u00E4ssw\u00F6rd', 1000],
  ['x'.repeat(128), 3],
].map(([password, rounds]) => ({ password, salt: saltOf('taro'), rounds, key: keyOf(password, saltOf('taro'), rounds) }));

const verifiers = [
  [TARO, keys[0].key],
  [MIO, keys[0].key],
  [MIO, keys[2].key],
].map(([id, key]) => ({ id, key, verifier: verifierOf(id, key) }));

const secrets = [PROOF, '00'.repeat(32), 'f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f'].map((proof) => ({ proof, lock: lockOf(proof) }));

// ---- what the apps send -------------------------------------------------------------------------

const about = { proof: PROOF, device, nonce, platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.2.0' };
const joined = { hash: code.hash, proof: code.proof };
const [taroKey, , mioKey] = keys.map((k) => k.key);
const requests = [
  ['make', { name: 'Taro', key: taroKey, code: joined }],
  ['make', { name: 'Taro', key: taroKey }],
  ['sign-in', { name: 'Taro', key: taroKey }],
  ['sign-in', { name: 'Taro', key: taroKey, code: joined, instead_of: PHONE }],
  ['code', { hash: TARO, code: joined }],
  ['devices', { hash: TARO }],
  ['sign-out', { hash: TARO, other: PHONE }],
  ['sign-out', { hash: TARO, others: true }],
  ['password', { hash: TARO, key: taroKey, new_key: mioKey }],
  ['delete', { hash: TARO, key: taroKey }],
].map(([path, fields]) => ({ path, body: JSON.stringify({ ...fields, ...about }) }));

// ---- what the server answers --------------------------------------------------------------------

const account = (fields = {}) => ({ id: TARO, name: 'Taro', pro: true, until_ms: null, limit: 3, devices: 1, code: false, temporary: false, ...fields });
const mac = { device, platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.2.0', first_ms: now, last_ms: now };
const phone = { device: PHONE, platform: 'android', os: 'Android 15', model: 'Google Pixel 9', app: '0.2.0', first_ms: now - 20 * DAY, last_ms: now - 3_600_000 };
const browser = { device: BROWSER, platform: 'web', os: 'Windows 11', model: 'Chrome 131 · 14"', app: '0.1.2', first_ms: now - 9 * DAY, last_ms: now - 2 * DAY };
const tablet = { device: '11223344556677881122334455667788', platform: 'android', os: 'Android 14', model: '小米平板 6', app: '0.2.0', first_ms: now - 40 * DAY, last_ms: now - 30 * DAY };

/** Every `result` once at least, for a path that can say it. */
const answers = [
  ['make', { result: 'ok', account: account({ until_ms: codeEnds, code: true }) }],
  ['make', { result: 'ok', account: account({ name: '山田太郎', pro: false }) }],
  ['make', { result: 'name' }],
  ['make', { result: 'taken' }],
  ['make', { result: 'closed' }],
  ['make', { result: 'code_needed' }],
  ['make', { result: 'code_invalid' }],
  ['make', { result: 'code_taken' }],
  ['make', { result: 'full' }],
  ['sign-in', { result: 'ok', account: account({ id: MIO, name: 'Mio+Music@Example.COM', limit: null, devices: 2, temporary: true }) }],
  ['sign-in', { result: 'ok', account: account({ pro: false, until_ms: now - DAY }) }],
  ['sign-in', { result: 'wrong' }],
  ['sign-in', { result: 'blocked' }],
  ['sign-in', { result: 'wait', wait_ms: 540_000 }],
  ['sign-in', { result: 'limit', account: account({ devices: 3 }), list: [phone, browser, tablet] }],
  ['code', { result: 'ok', account: account({ until_ms: codeEnds, devices: 2, code: true }) }],
  ['devices', { result: 'ok', account: account({ devices: 2 }), list: [mac, phone] }],
  ['devices', { result: 'signed_out' }],
  ['sign-out', { result: 'ok', account: account(), list: [mac] }],
  ['password', { result: 'ok', account: account({ devices: 2 }) }],
  ['delete', { result: 'ok' }],
].map(([path, { result, account = null, list = null, wait_ms = null }]) => {
  const answer = { nonce, device, at_ms: now, result, account, list, wait_ms, check_at_launch: true, list_ms: listed };
  const payload = JSON.stringify(answer);
  return { path, answer, payload, file: JSON.stringify({ format: 1, key_id: 1, payload, signature: signed(serverKey, ANSWER, payload) }) };
});

/** `/v1/check` and `/v1/leave` for an account: the answers of a code (pro-server.json), with the
 * account's id as `hash`. */
const checks = [
  { verdict: 'active', devices: 2, limit: 3, expires_ms: null },
  { verdict: 'active', devices: 1, limit: 3, expires_ms: codeEnds },
  { verdict: 'no_pro', devices: 1, limit: 3, expires_ms: null },
  { verdict: 'expired', devices: 1, limit: 3, expires_ms: now - DAY },
  { verdict: 'signed_out', devices: 0, limit: null, expires_ms: null },
  { verdict: 'unknown', devices: 0, limit: null, expires_ms: null },
  { verdict: 'not_listed', devices: 0, limit: null, expires_ms: null },
  { verdict: 'left', devices: 1, limit: 3, expires_ms: null },
].map((says) => {
  const answer = { nonce, hash: TARO, device, at_ms: now, ...says, check_at_launch: true, list_ms: listed };
  const payload = JSON.stringify(answer);
  return { answer, payload, file: JSON.stringify({ format: 1, key_id: 1, payload, signature: signed(serverKey, CHECK, payload) }) };
});

// ---- the owner's panel --------------------------------------------------------------------------

/** A note as the panel seals it (ADR-0032 §2), with the account's id as additional data. */
function seal(text, id, iv) {
  const key = Buffer.from(hkdfSync('sha256', bytes(server.test_seed), Buffer.alloc(0), NOTE, 32));
  const cipher = createCipheriv('aes-256-gcm', key, iv);
  cipher.setAAD(Buffer.from(id));
  return Buffer.concat([iv, cipher.update(text, 'utf8'), cipher.final(), cipher.getAuthTag()]).toString('base64');
}
const note = { id: MIO, note: 'Mio, met at the concert · 音乐会', nonce: '08'.repeat(12) };
note.sealed = seal(note.note, note.id, bytes(note.nonce));

const op = (name, fields = {}) => JSON.stringify({ op: name, at_ms: now, nonce, ...fields });
const adminPayloads = [
  op('account_add', { id: MIO, name: 'Mio+Music@Example.COM', key: mioKey, pro: true, pro_until_ms: null, devices: 3, note: note.sealed }),
  op('accounts'),
  op('account_set', { id: MIO, pro: true, pro_until_ms: codeEnds, devices: null, note: null }),
  op('account_set', { id: MIO, blocked: true }),
  op('account_password', { id: MIO, key: taroKey, sign_out: true }),
  op('account_forget', { id: MIO }),
  op('sign_up', { value: 'open' }),
];
const adminPayload = adminPayloads[0];

/** What the panel gets for `accounts`: one that the owner made, one that a code came with. */
const accounts = {
  now_ms: now,
  sign_up: 'code',
  accounts: [
    {
      id: MIO, name: 'Mio+Music@Example.COM', made_by: 'owner', pro: true, pro_until_ms: null, devices: 3, code: null, temporary: true, blocked: false,
      note: note.sealed, made_ms: now - DAY, last_ms: null, active: 0, signed_out: 0,
    },
    {
      id: TARO, name: 'Taro', made_by: 'person', pro: false, pro_until_ms: null, devices: 3, code: code.hash, temporary: false, blocked: false,
      note: null, made_ms: now - 20 * DAY, last_ms: now, active: 2, signed_out: 1,
    },
  ],
};

const vectors = {
  about:
    'Golden vectors of accounts (ADR-0057) for the Rust side (core/jf-licence), the control panel (website/admin) and the Pro server (server/pro/test). Written by server/pro/test/golden-accounts.mjs with Node\'s crypto; run it again to change them. The keys are the TEST SEEDS of pro-server.json, never release keys: the list\'s [7; 32] as key 3, the server\'s [5; 32] as key 1. Names, passwords, devices and accounts are invented.',
  contexts: Object.fromEntries(Object.entries({ salt: SALT, verifier: VERIFIER, answer: ANSWER, check: CHECK, lock: LOCK, admin: ADMIN }).map(([k, v]) => [k, v.replace('\0', '\\0')])),
  rules: {
    name: 'In NFKC: 3 to 64 characters (code points), each alphabetic (Unicode Alphabetic), a mark (Mark), a number (Number) or one of . _ - @ +, and none that nobody can see: U+034F, U+115F-1160, U+17B4-17B5, U+180B-180F, U+FE00-FE0F, U+E0100-E01EF. kept: the NFKC form, which the server keeps and answers with. folded: its lower case without a language; two names are the same when theirs are.',
    password: 'In NFKC: 8 to 128 characters (code points), any at all.',
    salt: 'SHA-256(context salt, folded name)',
    key: 'PBKDF2-HMAC-SHA-256(password in NFKC, salt, 600,000 rounds, 32 bytes)',
    verifier: 'SHA-256(context verifier, the id\'s 32 bytes, the key\'s 32 bytes)',
    lock: 'SHA-256(context lock, the secret\'s 32 bytes): what the server keeps of a device\'s secret (proof)',
    account: 'In an answer account is there with ok (but after delete) and with limit, and null otherwise. pro: whether it works now. until_ms: when it ends, or, with pro false, when it ended; null when it has no end or never was. limit and devices count this account\'s devices and those signed in with its code itself.',
    list: 'After devices and sign-out, and with limit.',
    limit: 'After make too: the account was made, with its code, but this device is not signed in: sign-in with instead_of does that.',
    check: 'A device of an account is signed out when the verdict is signed_out, unknown or not_listed (the account is gone).',
  },
  rounds: ROUNDS,
  results: {
    make: ['ok', 'limit', 'name', 'closed', 'code_needed', 'code_invalid', 'code_taken', 'taken', 'full', 'wait'],
    'sign-in': ['ok', 'limit', 'wrong', 'blocked', 'wait'],
    code: ['ok', 'code_invalid', 'code_taken', 'signed_out'],
    devices: ['ok', 'signed_out'],
    'sign-out': ['ok', 'signed_out'],
    password: ['ok', 'wrong', 'wait', 'signed_out'],
    delete: ['ok', 'wrong', 'wait', 'signed_out'],
  },
  names,
  bad_names: badNames,
  passwords,
  keys,
  quick_keys: quick,
  verifiers,
  secrets,
  server_key: server.server_key,
  server_seed: server.server_seed,
  public_key: server.public_key,
  test_seed: server.test_seed,
  requests,
  answers,
  checks,
  note,
  admin_payloads: adminPayloads,
  admin_payload: adminPayload,
  admin: JSON.stringify({ key_id: 3, payload: adminPayload, signature: signed(listKey, ADMIN, adminPayload) }),
  panel: { accounts, overview_accounts: { total: 2, pro: 2, waiting: 0, blocked: 0, new: 0 } },
};

const text = `${JSON.stringify(vectors, null, 2)}\n`;
if (argv.includes('--check')) {
  const there = readFileSync(FILE, 'utf8');
  if (there !== text) {
    console.error('tests/contract/pro-accounts.json is not what test/golden-accounts.mjs writes: run it and review the change');
    exit(1);
  }
  console.log('tests/contract/pro-accounts.json is what test/golden-accounts.mjs writes');
} else {
  writeFileSync(FILE, text);
}
