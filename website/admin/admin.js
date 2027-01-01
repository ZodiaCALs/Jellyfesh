// The owner's control panel for Jellyfesh Pro (ADR-0032 §4, ADR-0043, ADR-0054, ADR-0057): signing in,
// the way between its pages, and drawing them. What it knows and can do is in app.js, what it looks
// like in pages/ and ui.js.
//
// The key and the token stay in this tab's memory. With "Remember the Token on This Device", the
// token is kept in localStorage only sealed with a key made from the signing key (codes.js
// sealToken), so other pages of the site's address can't read it, and the next visit opens it once
// the signing key is entered. Nothing goes anywhere but api.github.com and the Pro server.

import { app, followDeploy, forgetEverything, loadList, loadSetup, openOne, refresh } from './app.js';
import { hex, openToken, parsePublicKeys, sealToken, signingKey } from './codes.js';
import { tokenLink } from './deploy.js';
import { GitHubError, Repository } from './github.js';
import { moving, startMoving, turnPage } from './motion.js';
import { account } from './pages/account.js';
import { accounts } from './pages/accounts.js';
import { activity } from './pages/activity.js';
import { code } from './pages/code.js';
import { codes } from './pages/codes.js';
import { overview } from './pages/overview.js';
import { server } from './pages/server.js';
import { sessions } from './pages/sessions.js';
import { settings } from './pages/settings.js';
import { act, button, draw, h, icon, iconButton, pill, say, tickTimes } from './ui.js';

/** Where the remembered token is kept, sealed. */
const SEALED_TOKEN = 'jellyfesh-pro-codes-token-sealed';
/** Where an earlier build of this page kept the token as text: forgotten at every visit. */
const OLD_TOKEN = 'jellyfesh-pro-codes-token';
const PAGES = { overview, codes, accounts, sessions, activity, server, settings };
/** The pages of one code and one account, by the page that lists them. */
const ONE = { codes: code, accounts: account };
const $ = (id) => document.getElementById(id);

// ---- the remembered token ------------------------------------------------------------------------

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
}

function forgetToken() {
  rememberToken(null);
  showRemembered();
  app.changed();
  say('The token is no longer remembered on this device.', true);
}

// ---- signing in ----------------------------------------------------------------------------------

/** The repository from the site's address: https://<owner>.github.io/<name>/admin/. */
function repositoryFromLocation() {
  const owner = /^([^.]+)\.github\.io$/i.exec(location.hostname)?.[1];
  const name = location.pathname.split('/').filter(Boolean)[0];
  return owner && name && name !== 'admin' ? `${owner}/${name}` : '';
}

/** Where GitHub's form for a token opens, filled in for the repository typed. */
function linkToken() {
  const repository = $('repository').value.trim();
  if (/^[^/\s]+\/[^/\s]+$/.test(repository)) $('make-token').href = tokenLink(repository);
}

async function loadConfig() {
  try {
    const response = await fetch('config.json', { cache: 'no-store' });
    if (response.ok) Object.assign(app.config, await response.json());
  } catch {
    // Opened without the site's build: the owner types the repository.
  }
  app.keys = parsePublicKeys(app.config.public_keys ?? '') ?? [];
  $('repository').value = app.config.repository || repositoryFromLocation();
  // Without the site's public keys the key id must be typed.
  $('key-id-details').open = app.keys.length === 0;
  linkToken();
  for (const name of ['localStorage', 'sessionStorage']) {
    try {
      globalThis[name].removeItem(OLD_TOKEN);
    } catch {
      // Storage blocked: nothing kept there.
    }
  }
  showRemembered();
}

/** The site's settings, being read from the start: signing in waits for them. */
const configured = loadConfig();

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
  const known = app.keys.find((k) => hex(k.bytes) === hex(probe.publicKey));
  if (id === null) {
    if (!known) {
      throw new Error(
        app.keys.length
          ? 'This signing key is not one of the public keys this site was built with (JF_LICENCE_PUBLIC_KEYS): apps would not accept lists it signs.'
          : 'Type the key id: this site was built without JF_LICENCE_PUBLIC_KEYS to find it in.',
      );
    }
    id = known.id;
  } else if (app.keys.length && (!known || known.id !== id)) {
    throw new Error(`This signing key is not key ${id} of JF_LICENCE_PUBLIC_KEYS: apps would not accept lists it signs.`);
  }
  return id === 0 ? probe : signingKey(secret, id);
}

async function signIn(event) {
  event.preventDefault();
  const signedIn = await act(async () => {
    // Pressed as soon as the page is there: the repository and the public keys may still be on their way.
    await configured;
    const repository = $('repository').value.trim();
    const typed = $('token').value.trim();
    const sealed = rememberedToken();
    if (!/^[^/\s]+\/[^/\s]+$/.test(repository)) throw new Error('The repository is owner/name.');
    if (!typed && sealed == null) throw new Error('Paste the GitHub token.');
    app.key = await key();
    // A token typed in wins; else the remembered one, which only this signing key opens.
    let token = typed;
    if (!token) {
      token = await openToken(app.key.tokenKey, sealed);
      if (token == null) {
        rememberToken(null);
        showRemembered();
        throw new Error('The remembered token didn’t open with this signing key (or it was changed), so it was forgotten. Paste the token.');
      }
    }
    app.repo = new Repository({ repository, branch: app.config.branch, path: app.config.path, token });
    try {
      await app.repo.check();
    } catch (error) {
      if (!typed && error instanceof GitHubError && error.kind === 'token') {
        rememberToken(null);
        showRemembered();
        throw new GitHubError('token', `${error.message} The remembered token was forgotten: paste a new one.`, error.status);
      }
      throw error;
    }
    if (!$('remember').checked) rememberToken(null);
    else if (typed || sealed == null) rememberToken(await sealToken(app.key.tokenKey, token));
    await loadList();
    for (const id of ['token', 'secret', 'secret-file']) $(id).value = '';
    showRemembered();
  });
  if (!signedIn) {
    forgetEverything();
    return;
  }
  $('signin').hidden = true;
  $('app').hidden = false;
  $('skip').hidden = false;
  drawNav();
  open();
}

/** Ends the session: the key and the token leave memory; a remembered token stays sealed. */
function signOut() {
  forgetEverything();
  location.reload();
}

// ---- the pages -----------------------------------------------------------------------------------

/** The page the address names (#/codes/<hash>, #/accounts/<id>), and the hash or id it is about. */
function route() {
  const [, name, hash = null] = /^#\/([a-z]+)(?:\/([0-9a-f]{64}))?$/.exec(location.hash) ?? [];
  if (hash && Object.hasOwn(ONE, name)) return { page: ONE[name], nav: name, hash };
  return Object.hasOwn(PAGES, name) ? { page: PAGES[name], nav: name, hash: null } : { page: overview, nav: 'overview', hash: null };
}

let current = null;
/** A page opened by something that has just said how it went: its message stays. */
let keepMessage = false;
/** How far down each list was when one of its codes or accounts was opened: going back leads there. */
const places = new Map();

/** Whether `next` is the list that `from`, a code or an account, was opened from. */
const isBack = (from, next) => !!from?.hash && !next.hash && from.nav === next.nav;

/** From where a page comes (motion.js): from below when its place is further down the navigation, or it
 * was opened from the page before; from above when it is further up, or gone back to. */
function wayTo(from, next) {
  if (!from) return 1;
  if (isBack(from, next)) return -1;
  const at = (page) => Object.keys(PAGES).indexOf(page.nav);
  return at(next) === at(from) ? 1 : Math.sign(at(next) - at(from));
}

/** Opens the page the address names: at its top, with the focus on its title; a list that is gone back to
 * where it was, with the focus on the row that was opened. */
function open() {
  if (!app.key) return;
  const from = current;
  current = route();
  const back = isBack(from, current);
  if (from && !from.hash) places.set(from.nav, scrollY);
  if (current.hash) current.page.open(current.hash);
  else openOne(null);
  if (!keepMessage) say('');
  keepMessage = false;
  turnPage($('page'), from?.nav === current.nav && from.hash === current.hash ? 0 : wayTo(from, current), () => {
    render();
    scrollTo(0, back ? (places.get(current.nav) ?? 0) : 0);
  });
  void current.page.load();
  const opened = back ? document.querySelector(`#page .over-row[href="#/${current.nav}/${from.hash}"]`) : null;
  (opened ?? $('page-title'))?.focus({ preventScroll: true });
}

/** Goes to another page at once, keeping what the message line says. */
app.go = (address) => {
  history.pushState(null, '', address);
  keepMessage = true;
  open();
};
app.remembered = () => rememberedToken() != null;
app.forgetToken = forgetToken;
app.signOut = signOut;

let queued = false;
/** While something is being composed (Japanese or Chinese) the page isn't drawn: it would be lost. */
let composing = false;

app.changed = () => {
  if (queued || composing || !current) return;
  queued = true;
  queueMicrotask(() => {
    queued = false;
    render();
  });
};

function render() {
  const view = document.querySelector('#page > .view');
  if (!app.key || !current || !view) return;
  draw(view, ...current.page.view());
  const title = $('page-title')?.textContent ?? current.page.title;
  document.title = `${title} · Control Panel · Jellyfesh Pro`;
  markPlace();
  drawSideEnd();
}

function drawNav() {
  $('nav').replaceChildren(...Object.entries(PAGES).map(([name, page]) => h('a', { href: `#/${name}`, 'data-page': name }, icon(name), h('span', {}, page.title))));
}

/** Marks the page that is open in the navigation: the mark glides there from the one before. */
function markPlace() {
  const nav = $('nav');
  const link = nav.querySelector(`[data-page="${current.nav}"]`);
  if (link.hasAttribute('aria-current')) return;
  moving(nav, () => {
    nav.querySelector('[aria-current]')?.removeAttribute('aria-current');
    nav.querySelector('.pill')?.remove();
    link.setAttribute('aria-current', 'page');
    link.prepend(pill('place'));
  });
}

/** How the server is, Reload and Sign Out. */
function drawSideEnd() {
  const [text, tone] = !app.server ? ['No Pro server yet', 'quiet'] : app.answering === null ? ['Pro server', 'quiet'] : app.answering ? ['Pro server: answering', 'good'] : ['Pro server: no answer', 'bad'];
  draw(
    $('side-end'),
    h('a', { class: `chip ${tone}`, href: '#/server', id: 'server-chip' }, h('span', { class: 'dot', 'aria-hidden': 'true' }), text),
    h('div', { class: 'side-buttons' }, button('Reload', { icon: 'refresh', kind: 'ghost small', id: 'reload', onclick: () => void reload() }), iconButton('out', 'Sign Out', { id: 'side-sign-out', kind: 'ghost small', onclick: signOut })),
  );
}

/** Reads the list again from GitHub, and asks the server again. */
async function reload() {
  await act(async () => {
    await loadList();
    if (app.setup.at) void loadSetup();
    await refresh();
    void current.page.load();
    return 'Reloaded from GitHub.';
  });
}

$('signin-form').addEventListener('submit', (event) => void signIn(event));
$('forget').addEventListener('click', forgetToken);
$('repository').addEventListener('input', linkToken);
$('skip').addEventListener('click', () => $('page').focus());
addEventListener('hashchange', open);
addEventListener('compositionstart', () => {
  composing = true;
});
addEventListener('compositionend', () => {
  composing = false;
  app.changed();
});
// Times say how long ago something was; a page looked at again asks again for what is old.
setInterval(() => tickTimes(app.now()), 20_000);
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible' && current) void current.page.load();
});
// Only while a deploy runs, and only while its page is looked at.
setInterval(() => {
  if (current?.nav === 'server' && document.visibilityState === 'visible') void followDeploy();
}, 15_000);

startMoving();
if (!globalThis.crypto?.subtle) {
  say('This page needs a secure connection (https) and a browser with WebCrypto.');
}
await configured;
