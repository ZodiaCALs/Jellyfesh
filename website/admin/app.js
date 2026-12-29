// The control panel while the owner is signed in: what it knows (the list, the notes, what the Pro
// server and GitHub answered) and what the owner can do. The pages (pages/) draw it and call it; it
// draws nothing itself, but says `changed` whenever a page should.
//
// Every change to a code is published as a new signed list on the list's branch; the Pro server, when
// there is one, is then told of it for the code's history. The list is what counts: what the server
// fails to do is only said beside it.

import {
  display,
  entryStatus,
  expiryOfDay,
  generateCode,
  hashCode,
  lockOf,
  MAX_DEVICES,
  nextPayload,
  normalise,
  openCode,
  openNote,
  sealCode,
  sealNote,
  signListV2,
  utcDay,
  verifyList,
} from './codes.js';
import { followRun, readSetup, WORKFLOW } from './deploy.js';
import { formatDay, formatExpiry } from './format.js';
import { GitHubError } from './github.js';
import { ALL_SESSIONS, codeRows, sessionRows } from './model.js';
import { ProServer, serverStatus } from './server.js';

/** How old an answer may be before a page that opens asks again. */
const FRESH_MS = 60_000;

/** An answer the pages show: the newest one, when it came, and why the last try failed. A newer
 * question makes an older one's answer worthless. */
class Answer {
  /** Whether the Pro server gives it (GitHub gives the set-up). */
  #server;
  data = null;
  error = '';
  at = 0;
  loading = false;
  #turn = 0;

  constructor(server = true) {
    this.#server = server;
  }

  async ask(question) {
    const turn = ++this.#turn;
    this.loading = true;
    app.changed();
    try {
      const data = await question();
      if (turn !== this.#turn) return;
      this.data = data;
      this.error = '';
      this.at = app.now();
      if (this.#server) app.answering = true;
    } catch (error) {
      if (turn !== this.#turn) return;
      this.error = words(error);
      if (this.#server) app.answering = false;
    } finally {
      if (turn === this.#turn) {
        this.loading = false;
        app.changed();
      }
    }
  }

  /** Whether a page that opens should ask again. */
  get stale() {
    return !this.loading && (this.at === 0 || app.now() - this.at > FRESH_MS);
  }

  clear() {
    this.#turn++;
    this.data = null;
    this.error = '';
    this.at = 0;
    this.loading = false;
  }
}

/** What an error says. */
export function words(error) {
  return error instanceof Error ? error.message : String(error);
}

export const app = {
  config: { branch: 'pro-codes', path: 'pro-codes.json', public_keys: '', server_url: '' },
  /** The public keys the site was built with. */
  keys: [],
  repo: null,
  key: null,
  /** The list's blob on GitHub, the list, and each code's note (null: sealed with another key). */
  sha: null,
  list: null,
  notes: new Map(),
  server: null,
  /** Whether the server answered when it was last asked (null: not asked yet). */
  answering: null,
  /** What the Pro server answered. */
  overview: new Answer(),
  sessions: new Answer(),
  activity: new Answer(),
  history: new Answer(),
  /** The page of one code: its hash and its own answers. */
  code: { hash: null, devices: new Answer(), activity: new Answer(), history: new Answer() },
  /** The server's set-up: what GitHub shows, and what the server says of itself. */
  setup: new Answer(false),
  status: new Answer(),
  /** Whether the server took a request signed with this key: true, or why not. */
  trusted: null,
  /** What the GitHub token was seen to do or refused: publish the list, start the deploy (null: not
   * tried yet). */
  may: { publish: null, start: null },
  /** What the pages' filters say, kept while the owner looks elsewhere. */
  filters: {
    codes: { text: '', status: '', hash: null },
    sessions: { ...ALL_SESSIONS },
    activity: { days: 30, system: '', code: '' },
  },
  /** How many rows each long list shows. */
  shown: { sessions: 50, history: 30, codeHistory: 15 },
  busy: false,
  now: () => Date.now(),
  /** Draws the page again, and goes to another one (admin.js). */
  changed: () => {},
  go: () => {},
};

export function entryOf(hash) {
  return app.list?.codes.find((code) => code.hash === hash) ?? null;
}

export function noteOf(hash) {
  return app.notes.get(hash) ?? '';
}

/** What a code is called: its note, or when it was made. */
export function codeName(hash) {
  const entry = entryOf(hash);
  if (!entry) return 'A deleted code';
  if (app.notes.get(hash) === null) return 'Sealed with another key';
  return noteOf(hash) || 'No note';
}

/** The codes as the pages list them. */
export function codes() {
  const counts = new Map((app.overview.data?.codes ?? []).map((row) => [row.hash, row]));
  return codeRows(app.list, app.notes, counts, app.now());
}

/** The sessions of every code. */
export function sessions() {
  return app.sessions.data ? sessionRows(app.sessions.data, entryOf, noteOf) : [];
}

/** The sessions of the open code. */
export function codeSessions() {
  const { hash, devices } = app.code;
  if (!devices.data) return [];
  const own = (rows) => rows.map((row) => ({ ...row, hash }));
  return sessionRows({ sessions: own(devices.data.devices), refused: own(devices.data.refused) }, entryOf, noteOf);
}

// ---- reading -------------------------------------------------------------------------------------

/** Reads the list from GitHub, checks it, and opens its notes. */
export async function loadList() {
  const { sha, text } = await app.repo.read();
  let list = null;
  const notes = new Map();
  if (text != null) {
    const keys = [...app.keys.filter((k) => k.id !== app.key.keyId), { id: app.key.keyId, bytes: app.key.publicKey }];
    const checked = await verifyList(text, keys);
    if (!checked.list) {
      const why = { 'unknown-key': 'is signed by a key this page doesn’t know', 'bad-signature': 'has a signature that doesn’t match', malformed: 'can’t be read' }[checked.error];
      throw new GitHubError(
        'list',
        `The list on ${app.config.branch} ${why}, so it can’t be changed from here. Apps refuse it too. To start a new list, delete the branch ${app.config.branch} on GitHub, then reload.`,
      );
    }
    list = checked.list;
    for (const entry of list.codes) notes.set(entry.hash, entry.note == null ? '' : await openNote(app.key.noteKey, entry.hash, entry.note));
  }
  Object.assign(app, { sha, list, notes });
  chooseServer();
}

/** The server the page asks: the one the list names, else the one the site was built with. */
function chooseServer() {
  const url = app.list?.server?.url ?? app.config.server_url ?? '';
  if (!url) app.server = null;
  else if (app.server?.url === url.replace(/\/+$/, '')) return;
  else app.server = new ProServer({ url, key: app.key });
  for (const answer of [app.overview, app.sessions, app.activity, app.history, app.code.devices, app.code.activity, app.code.history, app.status]) answer.clear();
  app.trusted = null;
  app.answering = null;
}

/** Asks the server for what the Overview and the Codes page show. */
export function loadOverview() {
  return app.server ? app.overview.ask(() => app.server.overview()) : null;
}

export function loadSessions() {
  return app.server ? app.sessions.ask(() => app.server.sessions()) : null;
}

/** The uses on each day (of the code the Activity page's filter names, or of all). */
export function loadActivity() {
  const hash = app.filters.activity.code || null;
  return app.server ? app.activity.ask(() => app.server.activity({ hash, days: 90 })) : null;
}

/** The history (of the filter's code, or of all), its newest page. */
export function loadHistory() {
  const hash = app.filters.activity.code || null;
  app.shown.history = 30;
  return app.server ? app.history.ask(() => app.server.history({ hash })) : null;
}

/** The next page of `answer`'s history, after what it has. */
export function moreHistory(answer, hash) {
  const { events, next } = answer.data;
  return answer.ask(async () => {
    const page = await app.server.history({ hash, before: next });
    return { events: [...events, ...page.events], next: page.next };
  });
}

/** Everything the server knows of the open code. */
export function loadCode() {
  const { hash, devices, activity, history } = app.code;
  if (!app.server) return null;
  return Promise.all([devices.ask(() => app.server.devices(hash)), activity.ask(() => app.server.activity({ hash, days: 30 })), history.ask(() => app.server.history({ hash }))]);
}

/** Opens the code `hash`: another code's answers go. */
export function openCodePage(hash) {
  if (app.code.hash === hash) return;
  app.code.hash = hash;
  app.shown.codeHistory = 15;
  for (const answer of [app.code.devices, app.code.activity, app.code.history]) answer.clear();
}

/** Reads the server's set-up from GitHub: the secrets, the newest deploy and what it left. */
export function loadSetup() {
  return app.setup.ask(() => readSetup(app.repo));
}

/** Asks a server what it says of itself, and, when it is the one in use, whether it takes a request
 * signed with this key. */
export async function testServer(url = app.server?.url) {
  if (!url) return;
  app.trusted = null;
  await app.status.ask(async () => ({ url, ...(await serverStatus(url)) }));
  if (!app.status.data || app.status.error) return;
  try {
    await new ProServer({ url, key: app.key }).summary();
    app.trusted = true;
  } catch (error) {
    app.trusted = words(error);
  }
  app.changed();
}

/** Asks again for everything the pages show, after a change on the server. */
export function refresh() {
  if (!app.server) return Promise.resolve();
  const again = [loadOverview()];
  if (app.sessions.at) again.push(loadSessions());
  if (app.history.at) again.push(loadHistory());
  if (app.activity.at) again.push(loadActivity());
  if (app.code.hash) again.push(loadCode());
  return Promise.all(again);
}

// ---- publishing ----------------------------------------------------------------------------------

/** Does `work` on GitHub, and remembers whether the token may do `what`. */
async function allowed(what, work) {
  try {
    const done = await work();
    app.may[what] = true;
    return done;
  } catch (error) {
    if (error instanceof GitHubError && error.kind === 'access') app.may[what] = false;
    throw error;
  }
}

/** Publishes `codes`, the switch and the server as given: a new signed list in format 2, one version
 * on. */
async function publish(entries, checkAtLaunch, message, server = app.list?.server ?? null) {
  const payload = nextPayload(app.list, entries, checkAtLaunch, app.now(), server);
  const text = await signListV2(payload, app.key);
  app.sha = await allowed('publish', () => (app.sha ? app.repo.write(text, app.sha, message) : app.repo.create(text, message)));
  app.list = (await verifyList(text, [{ id: app.key.keyId, bytes: app.key.publicKey }])).list;
}

/** Publishes the list with the entry `hash` changed by `change` (returning null removes it). */
async function publishEntry(hash, change, message) {
  const entries = [];
  for (const entry of app.list.codes) {
    if (entry.hash !== hash) entries.push(entry);
    else {
      const changed = change({ ...entry });
      if (changed) entries.push(changed);
    }
  }
  await publish(entries, app.list.check_at_launch, message);
}

/** Puts the owner's change into the code's history on the Pro server; the list is already
 * published, so a failure only says so. Returns a sentence to add to the page's message. */
async function logChange(hash, kind, from = null, to = null) {
  if (!app.server) return '';
  try {
    await app.server.log(hash, kind, from, to);
    return '';
  } catch (error) {
    return ` The Pro server didn’t record it in the history: ${words(error)}`;
  }
}

/** A limit as typed: a number from 1 to 1000, null for none, or an error. */
export function limitOf(text) {
  const trimmed = text.trim();
  if (trimmed === '') return null;
  const n = Number(trimmed);
  if (!Number.isInteger(n) || n < 1 || n > MAX_DEVICES) throw new Error(`A device limit is a whole number from 1 to ${MAX_DEVICES}, or empty for none.`);
  return n;
}

/** An expiry as picked: the moment after its day (UTC), null for none, or an error. */
export function expiryOf(text, { allowPast = false } = {}) {
  if (!text) return null;
  const ms = expiryOfDay(text);
  if (ms == null) throw new Error('The expiry is a date.');
  if (!allowPast && ms <= app.now()) throw new Error('That day is over: a new code needs an expiry from today on.');
  return ms;
}

/** Makes a code and lists it; returns the code and what to say. */
export async function addCode({ note, devices, expires_ms }) {
  const listed = app.list?.codes ?? [];
  let code = generateCode();
  let hash = await hashCode(code);
  while (listed.some((c) => c.hash === hash)) {
    code = generateCode();
    hash = await hashCode(code);
  }
  const entry = {
    hash,
    lock: await lockOf(code),
    added: utcDay(app.now()),
    expires_ms,
    devices,
    note: note ? await sealNote(app.key.noteKey, hash, note) : null,
    code: await sealCode(app.key.codeKey, hash, code),
  };
  await publish([...listed, entry], app.list?.check_at_launch ?? true, 'Pro codes: one added');
  app.notes.set(hash, note);
  const unlogged = await logChange(hash, 'added');
  void refresh();
  return { code, hash, said: `Published: the new code is listed. Apps see it within about 5 minutes.${unlogged}` };
}

/** Each of these changes one code and returns what to say. */
export async function changeExpiry(hash, expires_ms) {
  const entry = entryOf(hash);
  if ((entry.expires_ms ?? null) === expires_ms) return 'The expiry is as it was.';
  await publishEntry(hash, (e) => ({ ...e, expires_ms }), 'Pro codes: an expiry changed');
  const unlogged = await logChange(hash, 'expiry', entry.expires_ms ?? null, expires_ms);
  void refresh();
  return `Published: ${expires_ms == null ? 'the code no longer expires' : `the code works through ${formatExpiry(expires_ms)}`}. Apps learn it at their next check.${unlogged}`;
}

export async function changeLimit(hash, devices) {
  const entry = entryOf(hash);
  if ((entry.devices ?? null) === devices) return 'The limit is as it was.';
  await publishEntry(hash, (e) => ({ ...e, devices }), 'Pro codes: a device limit changed');
  const unlogged = await logChange(hash, 'limit_changed', entry.devices ?? null, devices);
  void refresh();
  return `Published: ${devices == null ? 'the code has no device limit' : `the code may be signed in on ${devices} ${devices === 1 ? 'device' : 'devices'}`}.${unlogged}`;
}

export async function changeNote(hash, note) {
  if (noteOf(hash) === note) return 'The note is as it was.';
  const sealed = note ? await sealNote(app.key.noteKey, hash, note) : null;
  await publishEntry(hash, (e) => ({ ...e, note: sealed }), 'Pro codes: a note changed');
  app.notes.set(hash, note);
  const unlogged = await logChange(hash, 'note');
  void refresh();
  return `Published: the note is saved, encrypted.${unlogged}`;
}

export async function removeCode(hash) {
  await publishEntry(hash, (e) => ({ ...e, removed: utcDay(app.now()) }), 'Pro codes: one removed');
  const unlogged = await logChange(hash, 'removed');
  void refresh();
  return `Published: the code is removed. Apps see it within about 5 minutes.${unlogged}`;
}

export async function restoreCode(hash) {
  await publishEntry(
    hash,
    (e) => {
      delete e.removed;
      return e;
    },
    'Pro codes: one restored',
  );
  const unlogged = await logChange(hash, 'restored');
  void refresh();
  return `Published: the code is listed again.${unlogged}`;
}

export async function deleteCode(hash) {
  await publishEntry(hash, () => null, 'Pro codes: one deleted');
  app.notes.delete(hash);
  let unforgotten = '';
  if (app.server) {
    try {
      await app.server.forget(hash);
    } catch (error) {
      unforgotten = ` The Pro server didn’t forget its records: ${words(error)} Its retention deletes them within 90 days.`;
    }
  }
  for (const filter of [app.filters.sessions, app.filters.activity]) if (filter.code === hash) filter.code = '';
  app.go('#/codes');
  void refresh();
  return `Published: the code is deleted.${unforgotten}`;
}

/** The code itself, from the copy sealed in the list, or an error. */
export async function readCode(hash) {
  const entry = entryOf(hash);
  const code = entry?.code ? await openCode(app.key.codeKey, entry.hash, entry.code) : null;
  if (code == null) throw new Error('This code was sealed with another signing key, so it can’t be shown.');
  return code;
}

/** What the list says about a code as typed: `{text, hash}`, the hash when it is listed. */
export async function checkCode(typed) {
  const code = normalise(typed);
  if (!code) return { text: 'That doesn’t look like a Jellyfesh code.', hash: null };
  const name = display(code);
  const hash = await hashCode(code);
  const entry = entryOf(hash);
  if (!entry) return { text: `${name} is not listed.`, hash: null };
  const note = app.notes.get(hash);
  const added = entry.added ? formatDay(entry.added) : 'on an unknown day';
  const is = {
    active: 'is listed',
    expired: `is listed but expired after ${entry.expires_ms != null ? formatExpiry(entry.expires_ms) : 'its last day'}`,
    removed: `was removed on ${entry.removed}`,
  }[entryStatus(entry, app.now())];
  return { text: `${name} ${is}: added ${added}${note ? `, for ${note}` : ''}.`, hash };
}

/** The switch: whether apps check codes at every launch. */
export async function setSwitch(on) {
  await publish(app.list?.codes ?? [], on, `Pro codes: checking at launch ${on ? 'on' : 'off'}`);
  return on ? 'Published: apps check codes at every launch.' : 'Published: apps stop checking codes and keep their last answer.';
}

/**
 * Gives a code made before v0.1.1 its lock, so the server can tell its holder from someone who only
 * read the public list. With the code itself (`typed`) its sealed copy is kept as well, and the lock
 * is certain; with `lock`, it is the one the devices signed in with it showed. The devices that
 * showed something else are signed out.
 */
export async function lockCode(hash, { typed = null, lock = null }) {
  let found = lock;
  let copy = null;
  if (typed != null) {
    const code = normalise(typed);
    if (!code) throw new Error('That doesn’t look like a Jellyfesh code.');
    if ((await hashCode(code)) !== hash) throw new Error('That is another code: its fingerprint isn’t this one’s.');
    found = await lockOf(code);
    copy = await sealCode(app.key.codeKey, hash, code);
  }
  await publishEntry(hash, (e) => ({ ...e, lock: found, ...(copy ? { code: copy } : {}) }), 'Pro codes: a lock added');
  const unlogged = await logChange(hash, 'locked');
  let out = '';
  if (app.server) {
    try {
      const devices = await app.server.signOutAll(hash, found);
      if (devices) out = ` ${devices} ${devices === 1 ? 'device' : 'devices'} that showed something else ${devices === 1 ? 'is' : 'are'} signed out.`;
    } catch (error) {
      out = ` Devices that showed something else could not be signed out: ${words(error)}`;
    }
  }
  void refresh();
  return `Published: the code has its lock${copy ? ' and its copy' : ''}. A device limit applies to it now.${out}${unlogged}`;
}

// ---- the Pro server ------------------------------------------------------------------------------

/** Signs a device out of a code. */
export async function signOutDevice(hash, device, name) {
  const done = await app.server.signOut(hash, device);
  void refresh();
  return done ? `Signed out: ${name} loses Pro at its next check.` : `${name} was already signed out.`;
}

/** Signs every device out of a code. */
export async function signOutAll(hash) {
  const devices = await app.server.signOutAll(hash);
  void refresh();
  if (!devices) return 'No device was signed in.';
  return devices === 1 ? 'Signed out: the device loses Pro at its next check.' : `Signed out: ${devices} devices lose Pro at their next check.`;
}

/** Names the server in the list ({url, keys}), or no server (null): this is how the apps learn it. */
export async function nameServer(server) {
  const message = server ? 'Pro codes: the Pro server named' : 'Pro codes: no Pro server named';
  await publish(app.list?.codes ?? [], app.list?.check_at_launch ?? true, message, server);
  chooseServer();
  void refresh();
  if (!server) return 'Published: the list names no server any more.';
  void testServer();
  return 'Published: the list names the server. Apps learn it at their next launch.';
}

/** Starts the deploy on GitHub and follows it; returns what to say. */
export async function startDeploy() {
  const id = await allowed('start', () => app.repo.start(WORKFLOW));
  const at = app.now();
  if (id) {
    // The list of runs may not have it yet: this one is known by its id.
    await app.setup.ask(async () => {
      const before = app.setup.data ?? { secrets: null, deployed: null };
      const run = await followRun(app.repo, { id, at });
      return { ...before, runs: true, run, deployed: run.deployed ?? before.deployed };
    });
  } else {
    await loadSetup();
  }
  return 'The deploy started. This page follows it.';
}

/** Reads the running deploy again; once it is over, everything about the set-up. */
export async function followDeploy() {
  const run = app.setup.data?.run;
  if (!run?.running || app.setup.loading) return;
  const next = await followRun(app.repo, run).catch(() => null);
  if (!next || app.setup.data?.run?.id !== run.id) return;
  app.setup.data = { ...app.setup.data, run: next, deployed: next.deployed ?? app.setup.data.deployed };
  if (!next.running) void loadSetup();
  app.changed();
}

/** Ends the session: the key and the token leave memory. */
export function forgetEverything() {
  Object.assign(app, { key: null, repo: null, server: null, list: null, sha: null, notes: new Map(), answering: null, may: { publish: null, start: null } });
}
