// Accounts (ADR-0057): a name and a password as the second way to hold Pro. What the apps ask at
// /v1/account/…, and what /v1/check and /v1/leave say of an account's id. index.ts has checked the
// request's shape and the list before anything here runs, and signs what comes out.
//
// The password never gets here: an app makes a key from it, and the server keeps only a hash of that
// key (protocol.ts verifierOf). A device signs in once with the key and a secret of its own, and
// shows only the secret from then on.

import {
  type AccountDevice,
  type AccountFields,
  type AccountResult,
  foldName,
  hex,
  type List,
  type Listed,
  lockOf,
  readName,
  same,
  tryName,
  type Verdict,
  verifierOf,
} from './protocol';
import {
  activeCount,
  activeDevices,
  type DeviceRequest,
  eventStatement,
  forgetStatements,
  network,
  type Origin,
  type Places,
  record,
  signInStatement,
  signOutStatements,
  touch,
  useStatement,
} from './records';
import type { AccountRequest, CodeRequest, ShownCode } from './requests';
import { DAY_MS, utcDay } from './days';

/** The devices an account allows that a person made, until the owner says otherwise. */
export const DEVICES = 3;
/** The wrong passwords that are let through in a while: for a name from one address, from one
 * address, and for a name from anywhere. */
const TRIES_MS = 15 * 60 * 1000;
const TRIES_HERE = 10;
const TRIES_ADDRESS = 30;
const TRIES_NAME = 50;
/** The accounts one address makes in a day. */
const NEW_A_DAY = 5;
/** The accounts that may wait for Pro: with neither Pro nor a code anyone can make one. */
const MOST_WAITING = 1000;
/** The most devices an answer lists, which keeps it well within what an app reads. */
const MOST_LISTED = 100;
/** The same event of one device is recorded at most once an hour. */
const SAME_EVENT_MS = 60 * 60 * 1000;
/** Stands for an account where there is none, so that a wrong name takes the work of a wrong
 * password. Nothing hashes to it. */
const NOBODY = '0'.repeat(64);

/** Who may make accounts: who has a code, anyone, or only the owner. */
export type SignUp = 'code' | 'open' | 'off';
export const SIGN_UP: readonly SignUp[] = ['code', 'open', 'off'];

/** An account as the database has it. */
export interface Account {
  id: string;
  name: string;
  folded: string;
  verifier: string;
  made_by: 'owner' | 'person';
  pro: number;
  pro_until_ms: number | null;
  devices: number | null;
  code: string | null;
  temporary: number;
  blocked: number;
  note: string | null;
  made_ms: number;
  last_ms: number | null;
}

/** What came of a request; what isn't there is null in the answer. */
export interface Outcome {
  result: AccountResult;
  account?: AccountFields;
  list?: AccountDevice[];
  wait_ms?: number;
}

export async function signUp(db: D1Database): Promise<SignUp> {
  const row = await db.prepare("SELECT value FROM meta WHERE key = 'sign_up'").first<{ value: SignUp }>();
  return row?.value ?? 'code';
}

// ---- what an account may do ---------------------------------------------------------------------

export interface Right {
  /** Whether Pro works now. */
  pro: boolean;
  /** When it ends, or when it ended; null when it has no end, or there never was one. */
  until_ms: number | null;
  limit: number | null;
  /** Whether it comes from the code joined to the account. */
  code: boolean;
  places: Places;
}

/** What the owner gave an account and what its code gives, as the list has it now. With both it has
 * the better of each: the later end, the larger limit. */
export function rightOf(account: Pick<Account, 'id' | 'pro' | 'pro_until_ms' | 'devices' | 'code'>, list: List | null, now: number): Right {
  const entry = account.code === null ? undefined : list?.entries.get(account.code);
  const given = account.pro ? [{ until: account.pro_until_ms, limit: account.devices, code: false }] : [];
  const coded = entry && !entry.removed ? [{ until: entry.expires_ms, limit: entry.devices, code: true }] : [];
  const works = ({ until }: { until: number | null }) => until === null || now < until;
  const working = [...given, ...coded].filter(works);
  const all = working.length > 0 ? working : [...given, ...coded];
  const best = (values: (number | null)[]) => (values.includes(null) ? null : Math.max(...(values as number[])));
  return {
    pro: working.length > 0,
    until_ms: all.length > 0 ? best(all.map((right) => right.until)) : null,
    limit: all.length > 0 ? best(all.map((right) => right.limit)) : account.devices,
    code: all.length > 0 && all.every((right) => right.code),
    // A code that no longer works has no devices that count.
    places: { account: account.id, code: coded.some(works) ? account.code : null, lock: entry?.lock ?? null },
  };
}

async function describe(db: D1Database, account: Account, list: List, now: number): Promise<AccountFields> {
  const right = rightOf(account, list, now);
  return {
    id: account.id,
    name: account.name,
    pro: right.pro,
    until_ms: right.until_ms,
    limit: right.limit,
    devices: await activeCount(db, right.places),
    code: right.code,
    temporary: account.temporary === 1,
  };
}

/** The devices the account is signed in on, and those its code is: both hold a place. */
async function listed(db: D1Database, account: Account, list: List, now: number): Promise<AccountDevice[]> {
  return (await activeDevices(db, rightOf(account, list, now).places)).slice(0, MOST_LISTED);
}

// ---- codes --------------------------------------------------------------------------------------

/** The list's entry of a code that can be joined to an account: it works, and what was shown opens
 * its lock. Without a lock anyone who read the list could claim it. */
async function joinable(list: List, shown: ShownCode, now: number): Promise<Listed | null> {
  const entry = list.entries.get(shown.hash);
  if (!entry || entry.removed || entry.lock === null || (entry.expires_ms !== null && now >= entry.expires_ms)) return null;
  return same(entry.lock, (await lockOf(shown.proof)) ?? '') ? entry : null;
}

/** Joins a code to the account, in place of the one it had: false when another account has it. */
async function join(db: D1Database, account: Account, code: string, input: AccountRequest, from: Origin, now: number): Promise<boolean> {
  const joined = await db
    .prepare('UPDATE accounts SET code = ?2 WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM accounts WHERE code = ?2 AND id != ?1)')
    .bind(account.id, code)
    .run();
  if ((joined.meta.changes ?? 0) === 0) return false;
  if (account.code !== code) await eventStatement(db, { hash: account.id, at: now, kind: 'code_joined', device: input.device, detail: { code }, ...from }).run();
  return true;
}

// ---- passwords ----------------------------------------------------------------------------------

/** Takes one of the tries a name and an address have, before the password is looked at: so many at
 * once are no more than one after another. Its row, or how long to wait. */
async function takeTry(db: D1Database, name: string, address: string, now: number): Promise<{ id: number } | { wait_ms: number }> {
  const since = now - TRIES_MS;
  const taken = await db
    .prepare(
      `INSERT INTO tries (at_ms, kind, name, address) SELECT ?1, 'password', ?2, ?3
       WHERE (SELECT COUNT(*) FROM tries WHERE address = ?3 AND kind = 'password' AND at_ms > ?4 AND name = ?2) < ${TRIES_HERE}
         AND (SELECT COUNT(*) FROM tries WHERE address = ?3 AND kind = 'password' AND at_ms > ?4) < ${TRIES_ADDRESS}
         AND (SELECT COUNT(*) FROM tries WHERE name = ?2 AND kind = 'password' AND at_ms > ?4) < ${TRIES_NAME}`,
    )
    .bind(now, name, address, since)
    .run();
  if ((taken.meta.changes ?? 0) > 0) return { id: taken.meta.last_row_id };
  // There is room again once the oldest of as many as are allowed has passed.
  const oldest = await db.batch<{ at_ms: number }>([
    db
      .prepare(`SELECT at_ms FROM tries WHERE name = ?1 AND address = ?2 AND kind = 'password' AND at_ms > ?3 ORDER BY at_ms DESC LIMIT 1 OFFSET ${TRIES_HERE - 1}`)
      .bind(name, address, since),
    db.prepare(`SELECT at_ms FROM tries WHERE address = ?1 AND kind = 'password' AND at_ms > ?2 ORDER BY at_ms DESC LIMIT 1 OFFSET ${TRIES_ADDRESS - 1}`).bind(address, since),
    db.prepare(`SELECT at_ms FROM tries WHERE name = ?1 AND kind = 'password' AND at_ms > ?2 ORDER BY at_ms DESC LIMIT 1 OFFSET ${TRIES_NAME - 1}`).bind(name, since),
  ]);
  return { wait_ms: Math.max(1000, ...oldest.flatMap(({ results }) => results.map((row) => row.at_ms + TRIES_MS - now))) };
}

/** The account of a name whose password made `key`, or why not. A wrong name and a wrong password do
 * the same work and get the same answer. */
async function unlock(db: D1Database, folded: string, key: string, ip: string, now: number): Promise<Account | Outcome> {
  const tried = await takeTry(db, await tryName(folded), network(ip), now);
  if ('wait_ms' in tried) return { result: 'wait', wait_ms: tried.wait_ms };
  const account = await db.prepare('SELECT * FROM accounts WHERE folded = ?1').bind(folded).first<Account>();
  const right = same(await verifierOf(account?.id ?? NOBODY, key), account?.verifier ?? NOBODY);
  if (!account || !right) return { result: 'wrong' };
  await db.prepare('DELETE FROM tries WHERE id = ?1').bind(tried.id).run();
  return account;
}

// ---- signing in ---------------------------------------------------------------------------------

function deviceOf(account: Account, input: AccountRequest): DeviceRequest {
  return { hash: account.id, device: input.device, platform: input.platform, os: input.os, model: input.model, app: input.app };
}

/** That an account was used: noted at a sign-in and at a device's first check of a day, which is
 * enough to know which accounts nobody uses. Its devices know each check. */
function usedStatement(db: D1Database, id: string, now: number): D1PreparedStatement {
  return db.prepare('UPDATE accounts SET last_ms = ?2 WHERE id = ?1').bind(id, now);
}

/** Notes how signing a device in went, and says it: signed in, or too many are. */
async function signedIn(
  db: D1Database,
  account: Account,
  list: List,
  input: AccountRequest,
  from: Origin,
  now: number,
  went: boolean,
  known: { state: string; last_ms: number } | null,
): Promise<Outcome> {
  const { platform, os, model, app } = input;
  const event = { hash: account.id, at: now, kind: went ? 'sign_in' : 'limit', device: input.device, detail: { platform, os, model, app }, ...from };
  if (!went) {
    await record(db, event, SAME_EVENT_MS);
    return { result: 'limit', account: await describe(db, account, list, now), list: await listed(db, account, list, now) };
  }
  const first = !known || utcDay(known.last_ms) !== utcDay(now);
  await db.batch([useStatement(db, deviceOf(account, input), now, first), usedStatement(db, account.id, now)]);
  // Signing in once more on a device that is signed in is one event an hour.
  if (known?.state === 'active') await record(db, event, SAME_EVENT_MS);
  else await eventStatement(db, event).run();
  return { result: 'ok', account: await describe(db, account, list, now) };
}

async function make(db: D1Database, list: List, input: AccountRequest & { path: 'make' }, from: Origin, now: number): Promise<Outcome> {
  const allowed = await signUp(db);
  if (allowed === 'off') return { result: 'closed' };
  const name = readName(input.name);
  if (name === null) return { result: 'name' };
  if (allowed === 'code' && !input.code) return { result: 'code_needed' };
  const entry = input.code ? await joinable(list, input.code, now) : null;
  if (input.code && !entry) return { result: 'code_invalid' };
  const id = hex(crypto.getRandomValues(new Uint8Array(32)));
  const account: Account = {
    id,
    name,
    folded: foldName(name),
    verifier: await verifierOf(id, input.key),
    made_by: 'person',
    pro: 0,
    pro_until_ms: null,
    devices: DEVICES,
    code: input.code?.hash ?? null,
    temporary: 0,
    blocked: 0,
    note: null,
    made_ms: now,
    last_ms: now,
  };
  const address = network(from.ip);
  const right = rightOf(account, list, now);
  const made = { hash: id, at: now, device: input.device, ...from };
  const ifMade = (kind: string, detail: object) =>
    db
      .prepare(
        `INSERT INTO events (hash, at_ms, kind, device, detail, ip, country, city)
         SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8 FROM accounts WHERE id = ?1`,
      )
      .bind(made.hash, made.at, kind, made.device, JSON.stringify(detail), from.ip || null, from.country, from.city);
  // All or nothing, and nobody in between: the name and the code are free, the address made few
  // enough today, and there is room for one more that waits for Pro.
  const results = await db.batch([
    db
      .prepare(
        `INSERT INTO accounts (id, name, folded, verifier, made_by, devices, code, made_ms, last_ms)
         SELECT ?1, ?2, ?3, ?4, 'person', ?5, ?6, ?7, ?7
         WHERE (SELECT COUNT(*) FROM tries WHERE address = ?8 AND kind = 'account' AND at_ms > ?9) < ${NEW_A_DAY}
           AND (?6 IS NOT NULL OR (SELECT COUNT(*) FROM accounts WHERE pro = 0 AND code IS NULL) < ${MOST_WAITING})
         ON CONFLICT DO NOTHING`,
      )
      .bind(id, name, account.folded, account.verifier, account.devices, account.code, now, address, now - DAY_MS),
    db.prepare("INSERT INTO tries (at_ms, kind, name, address) SELECT ?2, 'account', '', ?3 FROM accounts WHERE id = ?1").bind(id, now, address),
    ifMade('account_made', { name }),
    ...(account.code ? [ifMade('code_joined', { code: account.code })] : []),
    signInStatement(db, deviceOf(account, input), right.places, right.limit, await lockOf(input.proof), from, now),
  ]);
  if ((results[0].meta.changes ?? 0) === 0) return notMade(db, account, address, now);
  return signedIn(db, account, list, input, from, now, (results.at(-1)!.meta.changes ?? 0) > 0, null);
}

/** Why an account could not be made. Whether a name is taken comes late, so that nobody learns it
 * more often than they may make accounts. */
async function notMade(db: D1Database, { code, folded }: Account, address: string, now: number): Promise<Outcome> {
  const [joined, made, named] = await db.batch<any>([
    db.prepare('SELECT 1 FROM accounts WHERE code = ?1').bind(code),
    db.prepare(`SELECT at_ms FROM tries WHERE address = ?1 AND kind = 'account' AND at_ms > ?2 ORDER BY at_ms DESC LIMIT 1 OFFSET ${NEW_A_DAY - 1}`).bind(address, now - DAY_MS),
    db.prepare('SELECT 1 FROM accounts WHERE folded = ?1').bind(folded),
  ]);
  if (joined.results.length > 0) return { result: 'code_taken' };
  if (made.results.length > 0) return { result: 'wait', wait_ms: Math.max(1000, made.results[0].at_ms + DAY_MS - now) };
  // Only an account without a code can be one too many.
  return { result: named.results.length > 0 || code !== null ? 'taken' : 'full' };
}

async function signIn(db: D1Database, list: List, input: AccountRequest & { path: 'sign-in' }, from: Origin, now: number): Promise<Outcome> {
  const opened = await unlock(db, foldName(input.name), input.key, from.ip, now);
  if ('result' in opened) return opened;
  let account = opened;
  if (account.blocked) return { result: 'blocked' };
  // A code that can't be joined keeps nobody from signing in: the answer says where Pro comes from.
  if (input.code && !rightOf(account, list, now).pro && (await joinable(list, input.code, now)) && (await join(db, account, input.code.hash, input, from, now))) {
    account = { ...account, code: input.code.hash };
  }
  const { limit, places } = rightOf(account, list, now);
  const known = await db
    .prepare('SELECT state, last_ms FROM devices WHERE hash = ?1 AND device = ?2')
    .bind(account.id, input.device)
    .first<{ state: string; last_ms: number }>();
  const instead = input.instead_of !== null && input.instead_of !== input.device ? input.instead_of : null;
  const results = await db.batch([
    ...(instead ? signOutStatements(db, [account.id, places.code], now, 'AND device = ?4', [instead], 'person') : []),
    signInStatement(db, deviceOf(account, input), places, limit, await lockOf(input.proof), from, now),
  ]);
  return signedIn(db, account, list, input, from, now, (results.at(-1)!.meta.changes ?? 0) > 0, known);
}

// ---- what a device that is signed in may ask ------------------------------------------------------

/** An account and its record of a device, by the account's id. */
async function find(db: D1Database, id: string, device: string): Promise<[Account | null, { state: string; last_ms: number; lock: string | null } | null]> {
  const [accounts, devices] = await db.batch<any>([
    db.prepare('SELECT * FROM accounts WHERE id = ?1').bind(id),
    db.prepare('SELECT state, last_ms, lock FROM devices WHERE hash = ?1 AND device = ?2').bind(id, device),
  ]);
  return [accounts.results[0] ?? null, devices.results[0] ?? null];
}

async function password(db: D1Database, list: List, account: Account, input: AccountRequest & { path: 'password' }, from: Origin, now: number): Promise<Outcome> {
  const opened = await unlock(db, account.folded, input.key, from.ip, now);
  if ('result' in opened) return opened;
  await db.batch([
    db.prepare('UPDATE accounts SET verifier = ?2, temporary = 0 WHERE id = ?1').bind(account.id, await verifierOf(account.id, input.new_key)),
    eventStatement(db, { hash: account.id, at: now, kind: 'password', device: input.device, detail: { by: 'person' }, ...from }),
  ]);
  return { result: 'ok', account: await describe(db, { ...account, temporary: 0 }, list, now) };
}

/** Deletes an account with its devices, its history, its counts and the wrong passwords for it. */
export async function deleteAccount(db: D1Database, account: Pick<Account, 'id' | 'folded'>): Promise<void> {
  await db.batch([
    ...forgetStatements(db, account.id),
    db.prepare("DELETE FROM tries WHERE name = ?1 AND kind = 'password'").bind(await tryName(account.folded)),
    db.prepare('DELETE FROM accounts WHERE id = ?1').bind(account.id),
  ]);
}

/** Answers `/v1/account/…`. */
export async function account(db: D1Database, list: List, input: AccountRequest, from: Origin, now: number): Promise<Outcome> {
  if (input.path === 'make') return make(db, list, input, from, now);
  if (input.path === 'sign-in') return signIn(db, list, input, from, now);
  const [own, known] = await find(db, input.hash, input.device);
  const shown = (await lockOf(input.proof)) ?? '';
  if (!own || own.blocked || known?.state !== 'active' || !same(known.lock ?? '', shown)) return { result: 'signed_out' };
  switch (input.path) {
    case 'code': {
      if (!(await joinable(list, input.code, now))) return { result: 'code_invalid' };
      if (!(await join(db, own, input.code.hash, input, from, now))) return { result: 'code_taken' };
      return { result: 'ok', account: await describe(db, { ...own, code: input.code.hash }, list, now) };
    }
    case 'sign-out': {
      const which = input.other ? 'AND device = ?4' : 'AND device != ?4';
      await db.batch(signOutStatements(db, [own.id, rightOf(own, list, now).places.code], now, which, [input.other ?? input.device], 'person'));
      return { result: 'ok', account: await describe(db, own, list, now), list: await listed(db, own, list, now) };
    }
    case 'devices':
      return { result: 'ok', account: await describe(db, own, list, now), list: await listed(db, own, list, now) };
    case 'password':
      return password(db, list, own, input, from, now);
    case 'delete': {
      const opened = await unlock(db, own.folded, input.key, from.ip, now);
      if ('result' in opened) return opened;
      await deleteAccount(db, own);
      return { result: 'ok' };
    }
  }
}

/** What `/v1/check` and `/v1/leave` say. */
export interface Checked {
  verdict: Verdict;
  devices: number;
  limit: number | null;
  expires_ms: number | null;
}

/** The launch check or the sign-out of a device of an account (`hash`: its id, `proof`: the device's
 * secret); null when there is no such account. Who isn't signed in to it learns nothing about it. */
export async function checkAccount(db: D1Database, list: List, kind: 'check' | 'leave', input: CodeRequest, from: Origin, now: number): Promise<Checked | null> {
  const [own, known] = await find(db, input.hash, input.device);
  if (!own) return null;
  const nothing = { devices: 0, limit: null, expires_ms: null };
  const lock = (await lockOf(input.proof)) ?? '';
  const mine = known !== null && same(known.lock ?? '', lock);
  const active = mine && known.state === 'active' && !own.blocked;
  if (kind === 'leave') {
    // Another device's place is not this one's to give up.
    if (known && !mine) return { verdict: 'not_listed', ...nothing };
    if (!active) return { verdict: 'left', ...nothing };
    const { platform, os, model, app } = input;
    await db.batch([
      db.prepare("UPDATE devices SET state = 'signed_out', signed_out_ms = ?3 WHERE hash = ?1 AND device = ?2 AND state = 'active'").bind(own.id, input.device, now),
      eventStatement(db, { hash: own.id, at: now, kind: 'left', device: input.device, detail: { platform, os, model, app }, ...from }),
    ]);
  } else if (!active) {
    return { verdict: mine ? 'signed_out' : 'unknown', ...nothing };
  } else {
    const first = utcDay(known.last_ms) !== utcDay(now);
    await db.batch([...touch(db, input, lock, from, now, first), ...(first ? [usedStatement(db, own.id, now)] : [])]);
  }
  const right = rightOf(own, list, now);
  const verdict = kind === 'leave' ? 'left' : right.pro ? 'active' : right.until_ms !== null ? 'expired' : 'no_pro';
  return { verdict, devices: await activeCount(db, right.places), limit: right.limit, expires_ms: right.until_ms };
}
