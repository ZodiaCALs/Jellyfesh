// The owner's controller for Jellyfesh Pro codes (ADR-0032 §4, ADR-0043). Signs in with a
// fine-grained GitHub token and the signing key; shows the controller's switch and the codes with
// their status, expiry and devices; adds codes with a device limit and an expiry; and for each code a
// details view: its status, dates, limit and note (each can be changed), the code itself on request
// (kept sealed in the list), the devices the Pro server signed in with it (everything it recorded,
// with Sign Out), and its history. Each change to a code is published as a new signed list on the
// list's branch; the Pro server is asked with requests signed by the same key.
//
// The key and the token stay in this tab's memory. With "Remember the token on this device", the
// token is kept in localStorage only sealed with a key made from the signing key (codes.js
// sealToken), so other pages of the site's address can't read it, and the next visit opens it once
// the signing key is entered. Nothing goes anywhere but api.github.com and the Pro server.

import {
  dayOfExpiry,
  display,
  entryStatus,
  expiryOfDay,
  generateCode,
  hashCode,
  hex,
  LIST_FORMAT,
  lockOf,
  MAX_DEVICES,
  nextPayload,
  normalise,
  openCode,
  openNote,
  openToken,
  parsePublicKeys,
  sealCode,
  sealNote,
  sealToken,
  signingKey,
  signListV2,
  utcDay,
  verifyList,
} from './codes.js';
import { GitHubError, Repository } from './github.js';
import { ProServer } from './server.js';

/** Where the remembered token is kept, sealed. */
const SEALED_TOKEN = 'jellyfesh-pro-codes-token-sealed';
/** Where an earlier build of this page kept the token as text: forgotten at every visit. */
const OLD_TOKEN = 'jellyfesh-pro-codes-token';
const $ = (id) => document.getElementById(id);

/** This page's state while signed in. */
const state = {
  config: { branch: 'pro-codes', path: 'pro-codes.json', public_keys: '', server_url: '' },
  keys: [],
  repo: null,
  server: null,
  key: null,
  sha: null,
  list: null,
  notes: new Map(),
  /** The Pro server's counts per code: hash → {active, signed_out, last_ms}. */
  summary: new Map(),
  summaryError: '',
  /** The code whose details are open. */
  open: null,
  busy: false,
};

function say(text, ok = false) {
  const message = $('message');
  message.textContent = text;
  message.hidden = !text;
  message.classList.toggle('ok', ok);
  message.setAttribute('role', ok ? 'status' : 'alert');
}

function busy(on) {
  state.busy = on;
  for (const control of document.querySelectorAll('#codes button, #codes input, #details button, #details input, #open, #forget')) control.disabled = on;
}

/** The sealed token this device remembers, or null. */
function rememberedToken() {
  try {
    return localStorage.getItem(SEALED_TOKEN);
  } catch {
    return null;
  }
}

/** Keeps `sealed` as the remembered token, or forgets it (null). */
function rememberToken(sealed) {
  try {
    if (sealed == null) localStorage.removeItem(SEALED_TOKEN);
    else localStorage.setItem(SEALED_TOKEN, sealed);
  } catch {
    // Storage blocked: the token stays in this tab's memory only.
  }
}

/** Shows whether a token is remembered: the sign-in form then needs only the signing key. */
function showRemembered() {
  const remembered = rememberedToken() != null;
  $('remembered').hidden = !remembered;
  $('token').required = !remembered;
  $('remember').checked = remembered;
  $('forget-token').hidden = !remembered;
}

/** The repository from the site's address: https://<owner>.github.io/<name>/admin/. */
function repositoryFromLocation() {
  const owner = /^([^.]+)\.github\.io$/i.exec(location.hostname)?.[1];
  const name = location.pathname.split('/').filter(Boolean)[0];
  return owner && name && name !== 'admin' ? `${owner}/${name}` : '';
}

async function loadConfig() {
  try {
    const response = await fetch('config.json', { cache: 'no-store' });
    if (response.ok) Object.assign(state.config, await response.json());
  } catch {
    // Opened without the site's build: the owner types the repository.
  }
  state.keys = parsePublicKeys(state.config.public_keys ?? '') ?? [];
  $('repository').value = state.config.repository || repositoryFromLocation();
  for (const name of ['localStorage', 'sessionStorage']) {
    try {
      globalThis[name].removeItem(OLD_TOKEN);
    } catch {
      // Storage blocked: nothing kept there.
    }
  }
  showRemembered();
}

async function secretText() {
  const file = $('secret-file').files?.[0];
  if (file) return (await file.text()).trim();
  return $('secret').value.trim();
}

/** The signing key, with its id from the field or found among the site's public keys. */
async function key() {
  const secret = await secretText();
  if (!/^[0-9a-fA-F]{64}$/.test(secret)) throw new Error('The signing key is 64 hex digits, as jf-licence keygen writes it.');
  const typed = $('key-id').value.trim();
  let id = typed === '' ? null : Number(typed);
  const probe = await signingKey(secret, id ?? 0);
  const known = state.keys.find((k) => hex(k.bytes) === hex(probe.publicKey));
  if (id === null) {
    if (!known) {
      throw new Error(
        state.keys.length
          ? 'This signing key is not one of the public keys this site was built with (JF_LICENCE_PUBLIC_KEYS): apps would not accept lists it signs.'
          : 'Type the key id: this site was built without JF_LICENCE_PUBLIC_KEYS to find it in.',
      );
    }
    id = known.id;
  } else if (state.keys.length && (!known || known.id !== id)) {
    throw new Error(`This signing key is not key ${id} of JF_LICENCE_PUBLIC_KEYS: apps would not accept lists it signs.`);
  }
  return id === 0 ? probe : signingKey(secret, id);
}

/** Reads the list from GitHub, checks it, and opens its notes. */
async function load() {
  const { sha, text } = await state.repo.read();
  state.sha = sha;
  state.list = null;
  state.notes = new Map();
  if (text != null) {
    const keys = [...state.keys.filter((k) => k.id !== state.key.keyId), { id: state.key.keyId, bytes: state.key.publicKey }];
    const checked = await verifyList(text, keys);
    if (!checked.list) {
      const why = { 'unknown-key': 'is signed by a key this page doesn’t know', 'bad-signature': 'has a signature that doesn’t match', malformed: 'can’t be read' }[checked.error];
      throw new GitHubError(
        'list',
        `The list on ${state.config.branch} ${why}, so it can’t be changed from here. Apps refuse it too. To start a new list, delete the branch ${state.config.branch} on GitHub, then reload.`,
      );
    }
    state.list = checked.list;
    for (const entry of state.list.codes) {
      state.notes.set(entry.hash, entry.note == null ? '' : await openNote(state.key.noteKey, entry.hash, entry.note));
    }
  }
  await loadSummary();
}

/** The Pro server's device counts, when there is a server (a failure only says so). */
async function loadSummary() {
  state.summary = new Map();
  state.summaryError = '';
  if (!state.server) return;
  try {
    for (const row of await state.server.summary()) state.summary.set(row.hash, row);
  } catch (error) {
    state.summaryError = error instanceof Error ? error.message : String(error);
  }
}

function formatDay(day) {
  const [y, m, d] = day.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(undefined, { dateStyle: 'medium', timeZone: 'UTC' });
}

/** The last day an expiry's code works, as the owner picked it (UTC). */
function formatExpiry(ms) {
  return formatDay(dayOfExpiry(ms));
}

function formatTime(ms) {
  return ms == null ? '—' : new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

const STATUS_WORDS = { active: 'Active', expired: 'Expired', removed: 'Removed' };

function statusBadge(status) {
  const badge = document.createElement('span');
  badge.className = `status ${status}`;
  badge.textContent = STATUS_WORDS[status];
  return badge;
}

function entryOf(hash) {
  return state.list?.codes.find((c) => c.hash === hash) ?? null;
}

/** "2 of 3", "2", "— of 3" (no server), or "—". */
function devicesText(entry) {
  const counts = state.summary.get(entry.hash);
  const used = state.server ? String(counts?.active ?? 0) : '—';
  return entry.devices != null ? `${used} of ${entry.devices}` : state.server ? used : '—';
}

function render() {
  const codes = state.list?.codes ?? [];
  const listed = codes.filter((c) => c.removed == null).length;
  $('summary').textContent = state.list
    ? `${listed} ${listed === 1 ? 'code' : 'codes'}${codes.length > listed ? ` and ${codes.length - listed} removed` : ''} · list version ${state.list.version}, published ${formatTime(state.list.updated_ms)}`
    : 'No list yet: adding the first code makes it.';
  $('key-line').textContent = `${state.repo.repository}, branch ${state.config.branch}, file ${state.config.path}. Signing as key ${state.key.publicText.slice(0, 12)}…`;
  $('server-line').textContent = state.server
    ? `Pro server: ${state.server.url}.${state.summaryError ? ` It didn’t answer: ${state.summaryError}` : ''}`
    : 'No Pro server: this site was built without JF_PRO_SERVER_URL, so apps don’t sign devices in, device limits don’t apply, and there are no devices to show (docs/github.md, “The Pro server on Cloudflare”).';
  $('format-note').hidden = state.list?.format !== LIST_FORMAT;
  $('check-at-launch').checked = state.list?.check_at_launch ?? true;
  const body = $('table').querySelector('tbody');
  body.replaceChildren();
  const order = { active: 0, expired: 1, removed: 2 };
  const sorted = [...codes].sort((a, b) => order[entryStatus(a)] - order[entryStatus(b)] || (b.added ?? '').localeCompare(a.added ?? ''));
  for (const entry of sorted) {
    const row = document.createElement('tr');
    const cell = (content, className) => {
      const td = document.createElement('td');
      if (content instanceof Node) td.append(content);
      else td.textContent = content;
      if (className) td.className = className;
      return td;
    };
    const opened = state.notes.get(entry.hash);
    const note = opened === null ? cell('Sealed with another key', 'sealed') : cell(opened || '—');
    const details = document.createElement('button');
    details.type = 'button';
    details.textContent = 'Details';
    details.setAttribute('aria-label', `Details of the code added ${entry.added ? formatDay(entry.added) : ''}${opened ? ` for ${opened}` : ''}`);
    details.addEventListener('click', () => void openDetails(entry.hash));
    row.append(
      cell(entry.added ? formatDay(entry.added) : '—'),
      note,
      cell(statusBadge(entryStatus(entry))),
      cell(entry.expires_ms != null ? formatExpiry(entry.expires_ms) : 'Never'),
      cell(devicesText(entry)),
      cell(details),
    );
    body.append(row);
  }
  $('table').hidden = codes.length === 0;
  $('empty').hidden = codes.length > 0;
  if (state.open) renderDetails();
}

/** Publishes `codes` with the switch as given: a new signed list in format 2, one version on. */
async function publish(codes, checkAtLaunch, message) {
  const payload = nextPayload(state.list, codes, checkAtLaunch);
  const text = await signListV2(payload, state.key);
  state.sha = state.sha ? await state.repo.write(text, state.sha, message) : await state.repo.create(text, message);
  state.list = (await verifyList(text, [{ id: state.key.keyId, bytes: state.key.publicKey }])).list;
}

/** Publishes the list with the entry `hash` changed by `change` (returning null removes it). */
async function publishEntry(hash, change, message) {
  const codes = [];
  for (const entry of state.list.codes) {
    if (entry.hash !== hash) codes.push(entry);
    else {
      const changed = change({ ...entry });
      if (changed) codes.push(changed);
    }
  }
  await publish(codes, state.list.check_at_launch, message);
}

/** Puts the owner's change into the code's history on the Pro server; the list is already
 * published, so a failure only says so. Returns a sentence to add to the page's message. */
async function logChange(hash, kind, from = null, to = null) {
  if (!state.server) return '';
  try {
    await state.server.log(hash, kind, from, to);
    return '';
  } catch (error) {
    return ` The Pro server didn’t record it in the history: ${error instanceof Error ? error.message : error}`;
  }
}

async function act(work) {
  if (state.busy) return;
  busy(true);
  say('');
  try {
    await work();
  } catch (error) {
    say(error instanceof Error ? error.message : String(error));
  } finally {
    busy(false);
    if (state.repo) render();
  }
}

async function signIn(event) {
  event.preventDefault();
  await act(async () => {
    const repository = $('repository').value.trim();
    const typed = $('token').value.trim();
    const sealed = rememberedToken();
    if (!/^[^/\s]+\/[^/\s]+$/.test(repository)) throw new Error('The repository is owner/name.');
    if (!typed && sealed == null) throw new Error('Paste the GitHub token.');
    state.key = await key();
    // A token typed in wins; else the remembered one, which only this signing key opens.
    let token = typed;
    if (!token) {
      token = await openToken(state.key.tokenKey, sealed);
      if (token == null) {
        rememberToken(null);
        showRemembered();
        throw new Error('The remembered token didn’t open with this signing key (or it was changed), so it was forgotten. Paste the token.');
      }
    }
    state.repo = new Repository({ repository, branch: state.config.branch, path: state.config.path, token });
    state.server = state.config.server_url ? new ProServer({ url: state.config.server_url, key: state.key }) : null;
    try {
      await state.repo.check();
    } catch (error) {
      if (!typed && error instanceof GitHubError && error.kind === 'token') {
        rememberToken(null);
        showRemembered();
        throw new GitHubError('token', `${error.message} The remembered token was forgotten: paste a new one.`, error.status);
      }
      throw error;
    }
    if (!$('remember').checked) rememberToken(null);
    else if (typed || sealed == null) rememberToken(await sealToken(state.key.tokenKey, token));
    await load();
    $('token').value = '';
    $('secret').value = '';
    $('secret-file').value = '';
    $('signin').hidden = true;
    $('codes').hidden = false;
    showRemembered();
  }).catch(() => {});
  if ($('codes').hidden) state.repo = null;
}

function forgetToken() {
  rememberToken(null);
  showRemembered();
  say('The token is no longer remembered on this device.', true);
}

/** The limit field's value: a number from 1 to 1000, null for none, or an error. */
function limitOf(text) {
  const trimmed = text.trim();
  if (trimmed === '') return null;
  const n = Number(trimmed);
  if (!Number.isInteger(n) || n < 1 || n > MAX_DEVICES) throw new Error(`A device limit is a whole number from 1 to ${MAX_DEVICES}, or empty for none.`);
  return n;
}

/** The expiry field's value: the moment after its day (UTC), null for none, or an error. */
function expiryOf(text, { allowPast = false } = {}) {
  if (!text) return null;
  const ms = expiryOfDay(text);
  if (ms == null) throw new Error('The expiry is a date.');
  if (!allowPast && ms <= Date.now()) throw new Error('That day is over: a new code needs an expiry from today on.');
  return ms;
}

async function addCode(event) {
  event.preventDefault();
  await act(async () => {
    const devices = limitOf($('limit').value);
    const expires_ms = expiryOf($('expires').value);
    const codes = state.list?.codes ?? [];
    let code = generateCode();
    let hash = await hashCode(code);
    while (codes.some((c) => c.hash === hash)) {
      code = generateCode();
      hash = await hashCode(code);
    }
    const note = $('note').value.trim();
    const entry = {
      hash,
      lock: await lockOf(code),
      added: utcDay(Date.now()),
      expires_ms,
      devices,
      note: note ? await sealNote(state.key.noteKey, hash, note) : null,
      code: await sealCode(state.key.codeKey, hash, code),
    };
    await publish([...codes, entry], state.list?.check_at_launch ?? true, 'Pro codes: one added');
    state.notes.set(hash, note);
    $('note').value = '';
    $('expires').value = '';
    $('new-code-text').textContent = display(code);
    $('new-code').hidden = false;
    const unlogged = await logChange(hash, 'added');
    await loadSummary();
    say(`Published: the new code is listed. Apps see it within about 5 minutes.${unlogged}`, true);
  });
}

async function setSwitch() {
  const on = $('check-at-launch').checked;
  await act(async () => {
    await publish(state.list?.codes ?? [], on, `Pro codes: checking at launch ${on ? 'on' : 'off'}`);
    say(on ? 'Published: apps check codes at every launch.' : 'Published: apps stop checking codes and keep their last answer.', true);
  });
}

async function checkCode(event) {
  event.preventDefault();
  const result = $('check-result');
  const code = normalise($('check-code').value);
  if (!code) {
    result.textContent = 'That doesn’t look like a Jellyfesh code.';
    return;
  }
  const hash = await hashCode(code);
  const entry = entryOf(hash);
  if (!entry) {
    result.textContent = `${display(code)} is not listed.`;
    return;
  }
  const note = state.notes.get(hash);
  const added = entry.added ? formatDay(entry.added) : 'on an unknown day';
  const is = {
    active: 'is listed',
    expired: `is listed but expired after ${entry.expires_ms != null ? formatExpiry(entry.expires_ms) : 'its last day'}`,
    removed: `was removed on ${entry.removed}`,
  }[entryStatus(entry)];
  result.textContent = `${display(code)} ${is}: added ${added}${note ? `, for ${note}` : ''}.`;
}

async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    say('Copied.', true);
  } catch {
    say('The browser didn’t allow copying: select the code and copy it.');
  }
}

async function reload() {
  await act(async () => {
    await load();
    $('new-code').hidden = true;
    say('Reloaded from GitHub.', true);
  });
}

/** Ends the session: the key and the token leave memory; a remembered token stays sealed. */
function signOut() {
  state.key = null;
  state.repo = null;
  state.server = null;
  location.reload();
}

// ---- the details of a code ----------------------------------------------------------------------

const PLATFORMS = { macos: 'macOS', windows: 'Windows', linux: 'Linux', android: 'Android', web: 'Jellyfesh Web' };

function shortId(id) {
  return id ? `${id.slice(0, 4)}…${id.slice(-4)}` : '—';
}

function regionName(code) {
  try {
    return new Intl.DisplayNames(undefined, { type: 'region' }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** "203.0.113.7 · Wellington, New Zealand", or "—" once the address is gone (after 30 days). */
function placeText({ ip, country, city }) {
  const where = [city, country ? regionName(country) : null].filter(Boolean).join(', ');
  return [ip, where].filter(Boolean).join(' · ') || '—';
}

/** A device: its model (or platform), then its system and a short form of its id. */
function deviceCell(row) {
  const td = document.createElement('td');
  td.append(row.model || PLATFORMS[row.platform] || row.platform || 'A device');
  const small = document.createElement('small');
  small.textContent = [row.os || PLATFORMS[row.platform], shortId(row.device)].filter(Boolean).join(' · ');
  small.title = row.device ?? '';
  td.append(small);
  return td;
}

function textCell(text) {
  const td = document.createElement('td');
  td.textContent = text;
  return td;
}

/** What a history event says. */
function eventText(event) {
  const day = (ms) => (ms == null ? 'none' : formatExpiry(ms));
  const limit = (n) => (n == null ? 'no limit' : String(n));
  switch (event.kind) {
    case 'sign_in':
      return 'Signed in';
    case 'limit':
      return 'Refused: the code was at its device limit';
    case 'expired':
      return 'Refused: the code had expired';
    case 'left':
      return 'Signed out on the device (Remove Code)';
    case 'sign_out':
      return 'Signed out by you';
    case 'added':
      return 'Code added';
    case 'expiry':
      return `Expiry changed: ${day(event.detail?.from)} → ${day(event.detail?.to)}`;
    case 'limit_changed':
      return `Device limit changed: ${limit(event.detail?.from)} → ${limit(event.detail?.to)}`;
    case 'removed':
      return 'Code removed';
    case 'restored':
      return 'Code restored';
    case 'note':
      return 'Note changed';
    default:
      return event.kind;
  }
}

function renderDetails() {
  const entry = entryOf(state.open);
  if (!entry) {
    closeDetails();
    return;
  }
  const status = entryStatus(entry);
  const note = state.notes.get(entry.hash);
  $('details-title').textContent = note ? `Code for ${note}` : 'Code';
  const facts = $('facts');
  facts.replaceChildren();
  const fact = (term, value, className) => {
    const dt = document.createElement('dt');
    dt.textContent = term;
    const dd = document.createElement('dd');
    if (value instanceof Node) dd.append(value);
    else dd.textContent = value;
    if (className) dd.className = className;
    facts.append(dt, dd);
  };
  const statusLine = document.createElement('span');
  statusLine.append(statusBadge(status));
  if (status === 'removed') statusLine.append(` on ${entry.removed}`);
  fact('Status', statusLine);
  fact('Added', entry.added ? formatDay(entry.added) : '—');
  fact('Expires', entry.expires_ms != null ? `After ${formatExpiry(entry.expires_ms)} (UTC)` : 'Never');
  fact('Device limit', entry.devices != null ? String(entry.devices) : 'No limit');
  fact('Signed in on', state.server ? devicesText(entry) : 'No Pro server');
  fact('Note', note === null ? 'Sealed with another key' : note || '—');
  fact('Hash', entry.hash, 'hash');
  $('show-code').hidden = entry.code == null;
  $('code-hint').hidden = entry.code != null;
  $('expiry-day').value = entry.expires_ms != null ? dayOfExpiry(entry.expires_ms) : '';
  $('limit-count').value = entry.devices != null ? String(entry.devices) : '';
  const lockless = entry.lock == null;
  $('limit-count').disabled = state.busy || lockless;
  $('save-limit').disabled = state.busy || lockless;
  $('limit-count-hint').textContent = lockless
    ? 'This code was added before v0.1.1 and has no lock, so the Pro server can’t tell its holder from someone who only read the public list: a limit can’t apply to it. Give out a new code to have one.'
    : 'Empty: no limit. Lowering it signs no device out: sign out the ones it no longer has room for below.';
  $('note-text').value = note ?? '';
  $('note-text').disabled = state.busy || note === null;
  $('remove-code').hidden = status === 'removed';
  $('restore-code').hidden = status !== 'removed';
  $('delete-code').hidden = status !== 'removed';
}

/** The code's devices and history from the Pro server. */
async function renderServerRecords(hash) {
  const devicesBody = $('devices-table').querySelector('tbody');
  const historyBody = $('history-table').querySelector('tbody');
  devicesBody.replaceChildren();
  historyBody.replaceChildren();
  $('devices-table').hidden = true;
  $('history-table').hidden = true;
  if (!state.server) {
    $('devices-line').textContent = 'No Pro server: devices aren’t signed in, so there are none to show.';
    $('history-line').textContent = '';
    return;
  }
  $('devices-line').textContent = 'Asking the Pro server…';
  $('history-line').textContent = '';
  let devices;
  let events;
  try {
    [devices, events] = await Promise.all([state.server.devices(hash), state.server.history(hash)]);
  } catch (error) {
    $('devices-line').textContent = error instanceof Error ? error.message : String(error);
    return;
  }
  if (state.open !== hash) return;
  const active = devices.filter((d) => d.state === 'active').length;
  $('devices-line').textContent = devices.length
    ? `${active} signed in${devices.length > active ? `, ${devices.length - active} signed out` : ''}.`
    : 'No device has signed in with this code.';
  for (const row of devices) {
    const tr = document.createElement('tr');
    if (row.state !== 'active') tr.className = 'signed-out';
    const action = document.createElement('td');
    if (row.state === 'active') {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'danger';
      button.textContent = 'Sign Out';
      button.setAttribute('aria-label', `Sign out ${row.model || PLATFORMS[row.platform] || 'the device'} ${shortId(row.device)}`);
      button.addEventListener('click', () => void signOutDevice(hash, row));
      action.append(button);
    } else {
      action.textContent = `Signed out ${formatTime(row.signed_out_ms)}`;
    }
    const app = textCell(row.app || '—');
    const small = document.createElement('small');
    small.textContent = PLATFORMS[row.platform] ?? row.platform;
    app.append(small);
    tr.append(deviceCell(row), app, textCell(placeText(row)), textCell(formatTime(row.first_ms)), textCell(formatTime(row.last_ms)), action);
    devicesBody.append(tr);
  }
  $('devices-table').hidden = devices.length === 0;
  $('history-line').textContent = events.length ? '' : 'Nothing has happened to this code yet.';
  for (const event of events) {
    const tr = document.createElement('tr');
    const device = event.device ? deviceCell({ ...event.detail, device: event.device }) : textCell('—');
    tr.append(textCell(formatTime(event.at_ms)), textCell(eventText(event)), device, textCell(placeText(event)));
    historyBody.append(tr);
  }
  $('history-table').hidden = events.length === 0;
}

async function openDetails(hash) {
  state.open = hash;
  $('shown-code').hidden = true;
  $('shown-code').textContent = '';
  $('copy-code').hidden = true;
  $('codes').hidden = true;
  $('details').hidden = false;
  say('');
  renderDetails();
  await renderServerRecords(hash);
}

function closeDetails() {
  state.open = null;
  $('details').hidden = true;
  $('codes').hidden = false;
  $('shown-code').textContent = '';
}

async function showCode() {
  const entry = entryOf(state.open);
  if (!entry?.code) return;
  const code = await openCode(state.key.codeKey, entry.hash, entry.code);
  if (code == null) {
    say('This code was sealed with another signing key, so it can’t be shown.');
    return;
  }
  $('shown-code').textContent = display(code);
  $('shown-code').hidden = false;
  $('copy-code').hidden = false;
}

async function saveExpiry(event) {
  event.preventDefault();
  const hash = state.open;
  await act(async () => {
    const entry = entryOf(hash);
    const expires_ms = expiryOf($('expiry-day').value, { allowPast: true });
    if ((entry.expires_ms ?? null) === expires_ms) {
      say('The expiry is as it was.', true);
      return;
    }
    await publishEntry(hash, (e) => ({ ...e, expires_ms }), 'Pro codes: an expiry changed');
    const unlogged = await logChange(hash, 'expiry', entry.expires_ms ?? null, expires_ms);
    say(`Published: ${expires_ms == null ? 'the code no longer expires' : `the code works through ${formatExpiry(expires_ms)}`}. Apps learn it at their next check.${unlogged}`, true);
  });
  await renderServerRecords(hash);
}

async function saveLimit(event) {
  event.preventDefault();
  const hash = state.open;
  await act(async () => {
    const entry = entryOf(hash);
    const devices = limitOf($('limit-count').value);
    if ((entry.devices ?? null) === devices) {
      say('The limit is as it was.', true);
      return;
    }
    await publishEntry(hash, (e) => ({ ...e, devices }), 'Pro codes: a device limit changed');
    const unlogged = await logChange(hash, 'limit_changed', entry.devices ?? null, devices);
    say(`Published: ${devices == null ? 'the code has no device limit' : `the code may be signed in on ${devices} ${devices === 1 ? 'device' : 'devices'}`}.${unlogged}`, true);
  });
  await renderServerRecords(hash);
}

async function saveNote(event) {
  event.preventDefault();
  const hash = state.open;
  await act(async () => {
    const note = $('note-text').value.trim();
    if ((state.notes.get(hash) ?? '') === note) {
      say('The note is as it was.', true);
      return;
    }
    const sealed = note ? await sealNote(state.key.noteKey, hash, note) : null;
    await publishEntry(hash, (e) => ({ ...e, note: sealed }), 'Pro codes: a note changed');
    state.notes.set(hash, note);
    const unlogged = await logChange(hash, 'note');
    say(`Published: the note is saved, encrypted.${unlogged}`, true);
  });
  await renderServerRecords(hash);
}

async function removeCode() {
  const hash = state.open;
  const note = state.notes.get(hash);
  if (!confirm(`Remove this code${note ? ` for ${note}` : ''}? Apps that check at launch turn Pro off for it. It stays in the list as removed, so you can restore it.`)) return;
  await act(async () => {
    await publishEntry(hash, (e) => ({ ...e, removed: utcDay(Date.now()) }), 'Pro codes: one removed');
    const unlogged = await logChange(hash, 'removed');
    say(`Published: the code is removed. Apps see it within about 5 minutes.${unlogged}`, true);
  });
  await renderServerRecords(hash);
}

async function restoreCode() {
  const hash = state.open;
  await act(async () => {
    await publishEntry(
      hash,
      (e) => {
        delete e.removed;
        return e;
      },
      'Pro codes: one restored',
    );
    const unlogged = await logChange(hash, 'restored');
    say(`Published: the code is listed again.${unlogged}`, true);
  });
  await renderServerRecords(hash);
}

async function deleteCode() {
  const hash = state.open;
  if (!confirm('Delete this code for good? It leaves the list with its note and the copy of the code, and the Pro server forgets its devices and history. This can’t be undone.')) return;
  await act(async () => {
    await publishEntry(hash, () => null, 'Pro codes: one deleted');
    state.notes.delete(hash);
    let unforgotten = '';
    if (state.server) {
      try {
        await state.server.forget(hash);
      } catch (error) {
        unforgotten = ` The Pro server didn’t forget its records: ${error instanceof Error ? error.message : error} Its retention deletes them within 90 days.`;
      }
    }
    closeDetails();
    await loadSummary();
    say(`Published: the code is deleted.${unforgotten}`, true);
  });
}

async function signOutDevice(hash, row) {
  const name = row.model || PLATFORMS[row.platform] || 'this device';
  if (!confirm(`Sign out ${name} (${shortId(row.device)})? It loses Pro at its next check; entering the code there again signs it back in while there is room.`)) return;
  await act(async () => {
    const done = await state.server.signOut(hash, row.device);
    await loadSummary();
    say(done ? `Signed out: ${name} loses Pro at its next check.` : `${name} was already signed out.`, true);
  });
  await renderServerRecords(hash);
}

$('signin-form').addEventListener('submit', signIn);
$('add-form').addEventListener('submit', addCode);
$('check-form').addEventListener('submit', checkCode);
$('check-at-launch').addEventListener('change', setSwitch);
$('copy').addEventListener('click', () => void copyText($('new-code-text').textContent));
$('reload').addEventListener('click', () => void reload());
$('sign-out').addEventListener('click', signOut);
$('forget').addEventListener('click', forgetToken);
$('forget-token').addEventListener('click', forgetToken);
$('show-code').addEventListener('click', () => void showCode());
$('copy-code').addEventListener('click', () => void copyText($('shown-code').textContent));
$('expiry-form').addEventListener('submit', saveExpiry);
$('limit-form').addEventListener('submit', saveLimit);
$('note-form').addEventListener('submit', saveNote);
$('remove-code').addEventListener('click', () => void removeCode());
$('restore-code').addEventListener('click', () => void restoreCode());
$('delete-code').addEventListener('click', () => void deleteCode());
$('back').addEventListener('click', closeDetails);
if (!globalThis.crypto?.subtle) {
  say('This page needs a secure connection (https) and a browser with WebCrypto.');
}
await loadConfig();
