// Server: where the Pro server runs, on Cloudflare or on the owner's NAS, and the steps that set it up
// there (cloudflare.js, nas.js), with how it is once it runs. What the page can find out or do itself it
// does, and else it links to the place where the owner does it. No key or token of another service is
// ever entered here.

import { app, loadAccounts, loadOverview, loadSetup, nameServer, testServer } from '../app.js';
import { onWorkers, setupSteps, tokenLink } from '../deploy.js';
import { count, number } from '../format.js';
import { nasLinks, nasSteps } from '../nas.js';
import { act, badge, button, card, choices, columnsOf, copyable, h, icon, linkButton, notice, outsideLink, pageHead, section, sure, waiting } from '../ui.js';
import { CLOUDFLARE_TITLES, cloudflareSteps, start } from './cloudflare.js';
import { loadWay, nasContents, nasTitles, wayAt, wayIn } from './nas.js';
import { byHand, checks, findings, host, steps, testStep } from './setup.js';

/** Where the owner wants it to run, once they chose: until then where it does, or Cloudflare. */
let home = null;

const homeNow = () => home ?? (app.list?.server && !onWorkers(app.list.server.url) ? 'nas' : 'cloudflare');

const HOMES = [
  { value: 'cloudflare', title: 'On Cloudflare', mark: 'Recommended', icon: 'cloud', text: 'On your own free account. The page sets it up with you, and it goes on when your NAS or your internet connection is off.' },
  { value: 'nas', title: 'On My NAS', icon: 'nas', text: 'With the records at home, on a NAS or another computer that is always on. While it is off nobody can sign in; who is signed in keeps Pro for 14 days.' },
];

function where() {
  return h(
    'div',
    { class: 'where' },
    choices({
      id: 'home',
      label: 'Where Should It Run?',
      options: HOMES,
      value: homeNow(),
      onchange: (value) => {
        home = value;
        loadHome();
        app.changed();
      },
    }),
    !app.server && h('p', { class: 'hint' }, 'Choose first, then invite people: a new server starts empty, so accounts would have to be made again on it. Codes and your list are not touched. ', outsideLink('Compare Them in the Guide', nasLinks(app.repo.repository, app.repo.defaultBranch).guide('choose-where-it-runs'))),
  );
}

/** What the steps of the home chosen ask for when they open. */
function loadHome() {
  if (homeNow() === 'nas') loadWay();
  else if (app.setup.stale) void loadSetup();
}

// ---- the server in use ---------------------------------------------------------------------------

function inUse() {
  const { status } = app;
  const named = app.list?.server ?? null;
  const url = app.server.url;
  const active = app.overview.data?.used?.active ?? null;
  const [text, tone] = status.loading ? ['Checking…', 'quiet'] : status.error ? ['Not Answering', 'bad'] : status.data ? (findings().some((found) => found.ok === false) ? ['Answering, with a Problem', 'warn'] : ['Answering', 'good']) : ['Not checked yet', 'quiet'];
  return card(
    'Your Pro Server',
    { id: 'server-in-use', side: badge(text, tone) },
    h(
      'dl',
      { class: 'facts' },
      h('div', { class: 'fact whole' }, h('dt', {}, 'Address'), h('dd', {}, copyable(url, { id: 'server-address', label: 'Copy the Address' }))),
      named && h('div', { class: 'fact whole' }, h('dt', {}, 'Public Key'), h('dd', {}, copyable(named.keys, { id: 'server-key', label: 'Copy the Public Key', className: 'hash' }))),
      h('div', { class: 'fact whole' }, h('dt', {}, 'Known To'), h('dd', {}, named ? 'Every app from v0.1.2 on, through the signed list' : 'Only apps built with its address: the list doesn’t name it yet (step 4)')),
      active !== null && h('div', { class: 'fact' }, h('dt', {}, 'Signed In'), h('dd', {}, count(active, 'device'))),
    ),
    checks(findings()),
    !app.list?.check_at_launch && app.list && notice('warn', h('p', {}, 'Codes aren’t checked at launch, so no app asks the server and no device signs in. ', h('a', { href: '#/settings' }, 'Open Settings'))),
    h(
      'div',
      { class: 'actions' },
      button('Test Again', { icon: 'refresh', id: 'test-again', onclick: () => void testServer() }),
      onWorkers(url) ? button('Deploy Again', { id: 'deploy-again', onclick: () => void deployAgain() }) : linkButton('How to Update It', nasLinks(app.repo.repository, app.repo.defaultBranch).guide('copies-and-updates'), { outside: true, id: 'update-nas' }),
      named && button('Stop Using This Server…', { kind: 'danger', id: 'stop-server', onclick: () => void stop() }),
    ),
  );
}

async function deployAgain() {
  home = 'cloudflare';
  byHand.set('deploy', true);
  await start();
  document.getElementById('step-deploy')?.scrollIntoView({ block: 'nearest' });
}

async function stop() {
  const yes = await sure({
    title: 'Stop Using This Server?',
    text: 'The list then names no server: new devices aren’t signed in, and device limits don’t apply to them. Devices that are signed in go on asking this server while it answers, and nobody can sign in with an account. The server and its records stay where they are until you delete them there.',
    action: 'Stop Using It',
  });
  if (yes) await act(() => nameServer(null));
}

function whatNext() {
  const point = (mark, title, text) => h('li', {}, h('span', { class: 'event-mark' }, icon(mark)), h('span', { class: 'two' }, h('span', { class: 'one' }, title), h('small', {}, text)));
  return card(
    'What the Apps Do',
    { id: 'what-next' },
    h(
      'ul',
      { class: 'events wide-text' },
      point('person', 'Somebody with an account', 'They sign in with its name and password, in Jellyfesh v0.2.0 and later: Settings › Extensions › Jellyfesh Pro › Sign In…'),
      point('codes', 'A code entered from now on', 'The device signs in as the code is entered. Enter Code says beforehand what is kept.'),
      point('sessions', 'A device that has a code already', 'Jellyfesh v0.1.2 and later ask once, after a launch, and say what is kept. The person has 14 days; then Pro waits until they sign in. Their music goes on either way.'),
      point('clock', 'Jellyfesh v0.1.1 and earlier', 'They don’t know this server and go on checking the public list. They don’t show in Sessions.'),
    ),
  );
}

function permissions() {
  const cloud = homeNow() === 'cloudflare';
  const listed = app.setup.data ? app.setup.data.secrets !== null : null;
  const row = (what, permission, may) => h('li', {}, h('span', { class: 'two' }, h('span', { class: 'one' }, what), h('small', {}, permission)), may === null ? badge('Not Tried Yet', 'quiet') : may ? badge('Allowed', 'good') : badge('Not Allowed', 'quiet'));
  return card(
    'What Your GitHub Token May Do',
    { id: 'permissions', hint: cloud ? 'Only the first is needed. Without the others, the steps link to GitHub instead.' : 'This is all it needs: the server on a NAS has nothing to do with GitHub but the list.' },
    h(
      'ul',
      { class: 'rows' },
      row('Publish the list: codes, the switch, the server', 'Contents: Read and write', app.may.publish),
      cloud && row('See whether the two secrets are set', 'Secrets: Read-only', listed),
      cloud && row('Start the deploy from this page', 'Actions: Read and write', app.may.start),
    ),
    cloud && h('div', { class: 'actions' }, linkButton('Make a Token with All Three', tokenLink(app.repo.repository), { outside: true, id: 'full-token' })),
    cloud && h('p', { class: 'hint' }, 'GitHub opens its form with them filled in: choose this repository under Repository access. Then sign out here and sign in with the new token.'),
  );
}

/** The steps of the home chosen: their states, and the list of them. */
function setUp() {
  // What a server said before it stopped answering proves nothing now.
  const known = { named: app.list?.server ?? null, status: app.status.error ? null : app.status.data, trusted: app.trusted };
  const test = (states) => ({ test: () => testStep(states.test) });
  if (homeNow() === 'nas') {
    const states = nasSteps({ ...known, image: app.image.at ? app.image.data : undefined });
    return { states, known: true, view: () => [wayIn(), section('way', wayAt(), steps(states, { ...nasTitles(), test: 'Test the Connection' }, { ...nasContents(states), ...test(states) }))] };
  }
  const states = setupSteps({ setup: app.setup.data, ...known, named: known.named && onWorkers(known.named.url) ? known.named : null });
  return {
    states,
    // Until GitHub has answered nobody knows where the steps stand.
    known: !!app.setup.data || !!app.setup.error,
    view: () => [
      app.setup.error && notice('bad', h('p', {}, app.setup.error), h('div', { class: 'actions' }, button('Try Again', { icon: 'refresh', id: 'setup-again', onclick: () => void loadSetup() }))),
      app.setup.data || app.setup.error ? steps(states, { ...CLOUDFLARE_TITLES, test: 'Test the Connection' }, { ...cloudflareSteps(states), ...test(states) }) : waiting(5),
    ],
  };
}

export const server = {
  title: 'Server',
  load() {
    loadHome();
    if (app.server && app.status.stale) void testServer();
    if (app.server && app.overview.stale) void loadOverview();
    if (app.server && app.accounts.stale) void loadAccounts();
  },
  view() {
    const { states, known, view } = setUp();
    const all = Object.keys(states).length;
    const left = Object.values(states).filter((state) => state !== 'done').length;
    return [
      pageHead('Server', { line: !known && app.setup.loading ? 'Asking GitHub…' : left === 0 ? 'Set up and working' : `Set-up: ${number(all - left)} of ${all} steps done` }),
      columnsOf(
        [
          app.server && inUse(),
          card(
            left ? 'Where Should It Run?' : 'Its Set-Up',
            {
              id: 'set-up',
              hint: left ? 'You set it up once. The Pro server keeps the accounts, records where each code and account is used, makes device limits work, and signs devices out. It has no password: your signing key signs every request from this page.' : 'Open a step to do it again.',
              side: homeNow() === 'cloudflare' && app.setup.loading && app.setup.data && h('span', { class: 'hint', role: 'status' }, 'Asking GitHub…'),
            },
            where(),
            section('home', HOMES.findIndex(({ value }) => value === homeNow()), ...view()),
          ),
        ],
        [app.list?.server && whatNext(), permissions()],
      ),
    ];
  },
};
