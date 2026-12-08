// The owner's controller for Jellyfesh Pro codes (ADR-0032 §4). Signs in with a fine-grained GitHub
// token and the signing key; shows the controller's switch, the codes with their added date and
// note; adds, removes and checks codes, and publishes each change as a new signed list on the
// list's branch. The key stays in this tab's memory; the token in sessionStorage, or localStorage
// when "Remember" is ticked. Nothing goes anywhere but api.github.com.

import { display, generateCode, hashCode, hex, nextPayload, normalise, openNote, parsePublicKeys, sealNote, signingKey, signList, utcDay, verifyList } from './codes.js';
import { GitHubError, Repository } from './github.js';

const TOKEN = 'jellyfesh-pro-codes-token';
const $ = (id) => document.getElementById(id);

/** This page's state while signed in. */
const state = {
  config: { branch: 'pro-codes', path: 'pro-codes.json', public_keys: '' },
  keys: [],
  repo: null,
  key: null,
  sha: null,
  list: null,
  notes: new Map(),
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
  for (const button of document.querySelectorAll('#codes button, #codes input, #open')) button.disabled = on;
}

function storage(name) {
  try {
    return globalThis[name];
  } catch {
    return null;
  }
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
  const remembered = storage('localStorage')?.getItem(TOKEN);
  const session = storage('sessionStorage')?.getItem(TOKEN);
  $('token').value = session ?? remembered ?? '';
  $('remember').checked = remembered != null && session == null;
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

function rememberToken(token) {
  const keep = $('remember').checked;
  storage(keep ? 'localStorage' : 'sessionStorage')?.setItem(TOKEN, token);
  storage(keep ? 'sessionStorage' : 'localStorage')?.removeItem(TOKEN);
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
}

function formatDay(day) {
  const [y, m, d] = day.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(undefined, { dateStyle: 'medium', timeZone: 'UTC' });
}

function render() {
  const codes = state.list?.codes ?? [];
  $('summary').textContent = state.list
    ? `${codes.length} ${codes.length === 1 ? 'code' : 'codes'} · list version ${state.list.version}, published ${new Date(state.list.updated_ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })}`
    : 'No list yet: adding the first code makes it.';
  $('key-line').textContent = `${state.repo.repository}, branch ${state.config.branch}, file ${state.config.path}. Signing as key ${state.key.publicText.slice(0, 12)}…`;
  $('check-at-launch').checked = state.list?.check_at_launch ?? true;
  const body = $('table').querySelector('tbody');
  body.replaceChildren();
  for (const entry of [...codes].sort((a, b) => (b.added ?? '').localeCompare(a.added ?? ''))) {
    const row = document.createElement('tr');
    const added = document.createElement('td');
    added.textContent = entry.added ? formatDay(entry.added) : '—';
    const note = document.createElement('td');
    const opened = state.notes.get(entry.hash);
    if (opened === null) {
      note.textContent = 'Sealed with another key';
      note.className = 'sealed';
    } else {
      note.textContent = opened || '—';
    }
    const hash = document.createElement('td');
    hash.className = 'hash';
    hash.textContent = `${entry.hash.slice(0, 10)}…`;
    hash.title = entry.hash;
    const action = document.createElement('td');
    const remove = document.createElement('button');
    remove.type = 'button';
    remove.className = 'danger';
    remove.textContent = 'Remove';
    remove.setAttribute('aria-label', `Remove the code added ${added.textContent}${opened ? ` for ${opened}` : ''}`);
    remove.addEventListener('click', () => void removeCode(entry, added.textContent, opened));
    action.append(remove);
    row.append(added, note, hash, action);
    body.append(row);
  }
  $('table').hidden = codes.length === 0;
  $('empty').hidden = codes.length > 0;
}

/** Publishes `codes` with the switch as given: a new signed list, one version on. */
async function publish(codes, checkAtLaunch, message) {
  const payload = nextPayload(state.list, codes, checkAtLaunch);
  const text = await signList(payload, state.key);
  state.sha = state.sha ? await state.repo.write(text, state.sha, message) : await state.repo.create(text, message);
  state.list = (await verifyList(text, [{ id: state.key.keyId, bytes: state.key.publicKey }])).list;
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
    const token = $('token').value.trim();
    if (!/^[^/\s]+\/[^/\s]+$/.test(repository)) throw new Error('The repository is owner/name.');
    if (!token) throw new Error('Paste the GitHub token.');
    state.key = await key();
    state.repo = new Repository({ repository, branch: state.config.branch, path: state.config.path, token });
    await state.repo.check();
    rememberToken(token);
    await load();
    $('secret').value = '';
    $('secret-file').value = '';
    $('signin').hidden = true;
    $('codes').hidden = false;
  }).catch(() => {});
  if ($('codes').hidden) state.repo = null;
}

async function addCode(event) {
  event.preventDefault();
  await act(async () => {
    const codes = state.list?.codes ?? [];
    let code = generateCode();
    let hash = await hashCode(code);
    while (codes.some((c) => c.hash === hash)) {
      code = generateCode();
      hash = await hashCode(code);
    }
    const note = $('note').value.trim();
    const entry = { hash, added: utcDay(Date.now()), note: note ? await sealNote(state.key.noteKey, hash, note) : null };
    await publish([...codes, entry], state.list?.check_at_launch ?? true, 'Pro codes: one added');
    state.notes.set(hash, note);
    $('note').value = '';
    $('new-code-text').textContent = display(code);
    $('new-code').hidden = false;
    say('Published: the new code is listed. Apps see it within about 5 minutes.', true);
  });
}

async function removeCode(entry, added, note) {
  const who = note ? ` for ${note}` : '';
  if (!confirm(`Remove the code added ${added}${who}? Apps that check at launch turn Pro off for it.`)) return;
  await act(async () => {
    const codes = state.list.codes.filter((c) => c.hash !== entry.hash);
    await publish(codes, state.list.check_at_launch, 'Pro codes: one removed');
    state.notes.delete(entry.hash);
    $('new-code').hidden = true;
    say('Published: the code is no longer listed. Apps see it within about 5 minutes.', true);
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
  const entry = state.list?.codes.find((c) => c.hash === hash);
  if (!entry) {
    result.textContent = `${display(code)} is not listed.`;
    return;
  }
  const note = state.notes.get(hash);
  result.textContent = `${display(code)} is listed: added ${entry.added ? formatDay(entry.added) : 'on an unknown day'}${note ? `, for ${note}` : ''}.`;
}

async function copyCode() {
  const text = $('new-code-text').textContent;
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

function signOut() {
  storage('sessionStorage')?.removeItem(TOKEN);
  storage('localStorage')?.removeItem(TOKEN);
  state.key = null;
  state.repo = null;
  location.reload();
}

$('signin-form').addEventListener('submit', signIn);
$('add-form').addEventListener('submit', addCode);
$('check-form').addEventListener('submit', checkCode);
$('check-at-launch').addEventListener('change', setSwitch);
$('copy').addEventListener('click', () => void copyCode());
$('reload').addEventListener('click', () => void reload());
$('sign-out').addEventListener('click', signOut);
if (!globalThis.crypto?.subtle) {
  say('This page needs a secure connection (https) and a browser with WebCrypto.');
}
await loadConfig();
