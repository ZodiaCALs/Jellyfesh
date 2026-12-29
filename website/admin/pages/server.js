// Server: sets the Pro server up with the owner, step by step, and shows how it is once it runs. The
// Cloudflare token goes from Cloudflare to GitHub by the owner's hand and never through this page;
// what the page can do itself (see whether the secrets are there, start the deploy, follow it, name
// the server in the signed list, test it) it does, as far as the GitHub token may, and else it links
// to the place where the owner does it.

import { app, loadOverview, loadSetup, nameServer, startDeploy, testServer, words } from '../app.js';
import { LIST_FORMAT, namedServer } from '../codes.js';
import { SECRETS, isReachable, links, names, setupSteps, tokenLink } from '../deploy.js';
import { count, formatTime, number } from '../format.js';
import { SERVER_API, serverStatus } from '../server.js';
import { act, badge, button, card, columnsOf, copyable, dialog, field, h, icon, linkButton, notice, outsideLink, pageHead, sure, timeAgo, waiting } from '../ui.js';

const STEPS = ['token', 'secrets', 'deploy', 'use', 'test'];

/** Steps the owner opened or closed by hand. */
const byHand = new Map();
/** Why the deploy could not be started from here. */
let startError = '';

const host = (url) => url.replace(/^https?:\/\//, '');

// ---- the steps -----------------------------------------------------------------------------------

function tokenStep(to) {
  return [
    h('p', {}, 'The deploy needs a token to put the server on your Cloudflare account. Cloudflare’s free plan is enough.'),
    h(
      'ol',
      { class: 'how' },
      h('li', {}, h('p', {}, 'Open Cloudflare’s token form, and sign in or sign up. The name and the two permissions it needs, Workers Scripts and D1, both to edit, are filled in.'), linkButton('Open the Token Form', to.token, { outside: true, id: 'open-token' })),
      h('li', {}, h('p', {}, 'Choose ', h('strong', {}, 'Continue to summary'), ', then ', h('strong', {}, 'Create token'), ', and copy the token. Cloudflare shows it only once, so leave that tab open until step 2 is done.')),
      h('li', {}, h('p', {}, 'Open Workers & Pages and copy the ', h('strong', {}, 'Account ID'), ' under Account Details.'), linkButton('Open Workers & Pages', to.account, { outside: true, id: 'open-account' })),
    ),
    notice('info', h('p', {}, 'Never paste the Cloudflare token into this page: it goes straight to GitHub, in step 2. It may expire: a running server goes on without it, and only a new deploy needs a new one.')),
    h('p', { class: 'hint' }, 'If the form opens empty: Create token, Start from scratch, an Account policy with Workers Scripts and D1, each with Edit.'),
  ];
}

function secretsStep(to, state) {
  const listed = app.setup.data?.secrets ?? null;
  const missing = app.setup.data?.run?.missing ?? null;
  const values = { CLOUDFLARE_API_TOKEN: 'The token from step 1', CLOUDFLARE_ACCOUNT_ID: 'The account ID from step 1' };
  const mark = (name) => {
    if (listed) return listed[name] ? badge(`Set ${formatTime(Date.parse(listed[name]))}`, 'good') : badge('Not Set', 'warn');
    if (missing) return missing.includes(name) ? badge('Not set at the last run', 'warn') : badge('Set at the last run', 'good');
    return null;
  };
  return [
    h('p', {}, 'A secret is a value GitHub keeps for its workflows: nobody can read it again, not even you. Make one for each of these two names: paste the name, paste its value, then choose ', h('strong', {}, 'Add secret'), '.'),
    h('ul', { class: 'secrets' }, ...SECRETS.map((name) => h('li', {}, h('div', {}, copyable(name, { id: `name-${name}`, label: `Copy the Name ${name}` }), h('small', {}, values[name])), h('div', { class: 'end' }, mark(name), linkButton('New Secret', to.newSecret, { outside: true, kind: 'small', id: `new-${name}` }))))),
    app.setup.data && !listed && h('p', { class: 'hint' }, 'This GitHub token can’t list the secrets (it lacks Secrets: Read-only), so this page can’t tell whether they are there. ', outsideLink('See them on GitHub', to.secrets), ', or go on: the deploy says it when one is missing.'),
    h('div', { class: 'actions' }, button('Check Again', { icon: 'refresh', id: 'check-secrets', onclick: () => void loadSetup() }), state === 'todo' && listed && h('span', { class: 'hint' }, 'After both are added.')),
  ];
}

const STEP_STATES = { waiting: 'Waiting', running: 'Running', done: 'Done', failed: 'Failed', skipped: 'Skipped' };

function runSteps(run) {
  return h(
    'ul',
    { class: 'run', 'aria-label': 'The deploy’s steps' },
    ...run.steps.map((step) => h('li', { class: step.state }, h('span', { class: 'run-mark' }, step.state === 'done' ? icon('check', 'small') : step.state === 'failed' ? icon('close', 'small') : null), step.name, h('span', { class: 'only-heard' }, `: ${STEP_STATES[step.state]}`))),
  );
}

async function start() {
  const work = async () => {
    const said = await startDeploy();
    startError = '';
    byHand.delete('deploy');
    return said;
  };
  // Its step says why it could not start, with the way to start it on GitHub.
  await act(work, {
    failed: (text) => {
      startError = text;
      byHand.set('deploy', true);
    },
  });
}

function deployStep(to, state) {
  const { data } = app.setup;
  const run = data?.run ?? null;
  const again = run && !run.running && !run.missing;
  const parts = [h('p', {}, 'GitHub tests the server, then puts it on your Cloudflare account, with its database and its own signing key, which stays there. It takes a few minutes.')];
  if (startError) {
    parts.push(
      notice(
        'warn',
        h('p', {}, startError),
        h('p', {}, 'Start it on GitHub instead: open the workflow, choose ', h('strong', {}, 'Run workflow'), ', then the green ', h('strong', {}, 'Run workflow'), ' button. Then come back and choose Check Again.'),
      ),
    );
  }
  if (run?.running) {
    parts.push(h('div', { class: 'live' }, h('p', { role: 'status' }, 'Running since ', timeAgo(run.at, app.now()), '. This page looks every 15 seconds.'), runSteps(run)));
  } else if (run?.missing && state !== 'done') {
    parts.push(notice('warn', h('p', {}, `The last run (${formatTime(run.at)}) deployed nothing: ${run.missing.join(' and ')} ${run.missing.length > 1 ? 'were' : 'was'} not set.`)));
  } else if (state === 'failed') {
    parts.push(
      notice(
        'bad',
        h('strong', {}, `The last deploy failed (${formatTime(run.at)}).`),
        ...(run.problems.length ? run.problems.map((problem) => h('p', {}, problem.title && h('code', {}, problem.title), problem.title && ': ', problem.message)) : [h('p', {}, run.read ? 'Its log on GitHub says why.' : 'GitHub didn’t show its messages here: its log says why.')]),
      ),
      runSteps(run),
    );
  } else if (state === 'unknown') {
    parts.push(notice('info', h('p', {}, 'The last run finished, but its messages can’t be read here. Open it on GitHub: its notice “Pro server deployed” says the address and the public key. Enter them in step 4.')));
  } else if (state === 'done' && run) {
    parts.push(h('p', { class: 'hint' }, data.deployed ? `Deployed ${formatTime(run.at)} to ${host(data.deployed.url)}.` : `The newest run finished ${formatTime(run.at)}.`));
  } else if (data && !data.runs) {
    parts.push(h('p', { class: 'hint' }, 'This page can’t read the workflow’s runs, so it can’t follow the deploy: see it on GitHub.'));
  }
  parts.push(
    h(
      'div',
      { class: 'actions' },
      !run?.running && button(again ? 'Deploy Again' : 'Start the Deploy', { kind: state === 'done' || startError ? '' : 'primary', id: 'start-deploy', onclick: () => void start(), disabled: state === 'later' }),
      linkButton(run && (run.running || again) ? 'Open the Run on GitHub' : 'Open the Workflow on GitHub', run && (run.running || again) ? run.url : to.workflow, { outside: true, id: 'open-workflow' }),
      button('Check Again', { icon: 'refresh', kind: 'ghost', id: 'check-deploy', onclick: () => void loadSetup() }),
    ),
    state === 'later' && h('p', { class: 'hint' }, 'After the two secrets are there.'),
  );
  return parts;
}

/** Names a server in the list once it answers with the key it should have: a wrong address or key
 * would keep every device from signing in. */
async function use(url, keys) {
  let status;
  try {
    status = await serverStatus(url);
  } catch (error) {
    throw new Error(`Nothing was published. ${words(error)} A new address can take a few minutes to work.`);
  }
  if (!status.keys) throw new Error('Nothing was published: the server answers, but has no signing key. Deploy it again.');
  if (!names({ url, keys }, { url, keys: status.keys })) throw new Error(`Nothing was published: the server at ${host(url)} has another public key (${status.keys.slice(0, 14)}…) than this one.`);
  return nameServer({ url, keys });
}

function enterByHand() {
  return dialog({
    title: 'Enter the Server',
    body: [
      h('p', { class: 'hint' }, 'The deploy’s notice “Pro server deployed” on GitHub says both.'),
      field('Address', h('input', { id: 'server-url', type: 'url', autocomplete: 'off', spellcheck: 'false', placeholder: 'https://jellyfesh-pro.your-name.workers.dev', value: app.list?.server?.url ?? app.setup.data?.deployed?.url ?? '' })),
      field('Public Key', h('input', { id: 'server-keys', type: 'text', autocomplete: 'off', spellcheck: 'false', placeholder: '1: and 64 hex digits', value: app.list?.server?.keys ?? app.setup.data?.deployed?.keys ?? '' }), 'The server’s public key: a number, a colon and 64 hex digits.'),
    ],
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Use This Server', { kind: 'primary', type: 'submit', id: 'save-server' })],
    work: (form) => {
      const server = namedServer(form.querySelector('#server-url').value.trim(), form.querySelector('#server-keys').value.trim());
      if (!server) throw new Error('The address is https:// and a host, without a path; the public key is a number, a colon and 64 hex digits.');
      if (!isReachable(server.url, app.config.server_url)) throw new Error('This page may only reach servers at workers.dev. For another address, build the website with the variable JF_PRO_SERVER_URL set to it (docs/github.md).');
      return use(server.url, server.keys);
    },
  });
}

function useStep(state) {
  const deployed = app.setup.data?.deployed ?? null;
  const named = app.list?.server ?? null;
  const parts = [h('p', {}, 'The apps learn the server from your signed list: this publishes its address and public key there. Apps take it up at their next launch, without an update.')];
  if (deployed && state === 'todo') {
    if (named) parts.push(notice('warn', h('p', {}, `The list names ${host(named.url)}; the newest deploy says this one. ${named.url === deployed.url ? 'Its key is new: apps can’t check its answers until the list has it.' : ''}`)));
    parts.push(
      h('dl', { class: 'facts' }, h('div', { class: 'fact whole' }, h('dt', {}, 'Address'), h('dd', {}, h('code', {}, deployed.url))), h('div', { class: 'fact whole' }, h('dt', {}, 'Public Key'), h('dd', {}, h('code', { class: 'hash' }, deployed.keys)))),
      app.list?.format === LIST_FORMAT && notice('warn', h('p', {}, 'The list is still in v0.1.0’s format. This publishes it in format 2, which apps of v0.1.0 can’t read: they ask their users to update.')),
      h('div', { class: 'actions' }, button('Use This Server', { kind: 'primary', id: 'use-server', onclick: () => void act(() => use(deployed.url, deployed.keys)) }), button('Enter Them by Hand…', { kind: 'ghost', id: 'server-by-hand', onclick: () => void enterByHand() })),
    );
    return parts;
  }
  if (state === 'done') parts.push(h('p', { class: 'hint' }, `The list names ${host(named.url)}.`));
  parts.push(h('div', { class: 'actions' }, button('Enter Them by Hand…', { kind: state === 'todo' ? 'primary' : '', id: 'server-by-hand', onclick: () => void enterByHand() })));
  if (state === 'later') parts.push(h('p', { class: 'hint' }, 'After the deploy, the address and the key stand here.'));
  return parts;
}

/** What the test found: `[{ok (true, false or null while it is asked), text}]`. */
function findings() {
  const { status } = app;
  const url = app.server?.url;
  if (!url) return [];
  if (!isReachable(url, app.config.server_url)) return [{ ok: false, text: `This page may only reach servers at workers.dev, so it can’t ask ${host(url)}. Build the website with the variable JF_PRO_SERVER_URL set to that address (docs/github.md). The apps can use the server all the same.` }];
  if (status.loading && !status.data) return [{ ok: null, text: `Asking ${host(url)}…` }];
  if (status.error) return [{ ok: false, text: status.error }];
  if (!status.data) return [];
  const { keys, admin, list, api } = status.data;
  const named = app.list?.server ?? null;
  const newest = app.list?.version ?? 0;
  const found = [{ ok: true, text: `It answers at ${host(url)}.` }];
  if (named) {
    const right = !!keys && names(named, { url: named.url, keys });
    found.push({ ok: right, text: right ? 'Its public key is the one in the list, so the apps trust its answers.' : `Its public key (${keys ? `${keys.slice(0, 14)}…` : 'none'}) is not the one in the list: the apps don’t trust its answers. Name it again in step 4.` });
  }
  found.push({ ok: admin, text: admin ? 'It takes requests from this page.' : 'It doesn’t take requests from this page: deploy it again with the variable JF_PRO_ADMIN_ORIGIN set to this page’s address.' });
  if (app.trusted !== null) found.push({ ok: app.trusted === true, text: app.trusted === true ? 'It accepts your signing key.' : app.trusted });
  if (!list) found.push({ ok: newest === 0 ? null : false, text: newest === 0 ? 'There is no list for it to read yet.' : 'It could not read the list: deploy it again, or try in a minute.' });
  else found.push({ ok: list.version >= newest ? true : null, text: list.version >= newest ? `It reads the newest list (version ${list.version}).` : `It read list version ${list.version}; version ${newest} is newer. GitHub hands out a new list within about 5 minutes.` });
  if (api < SERVER_API) found.push({ ok: false, text: 'It is from an earlier version and can’t show everything here: choose Deploy Again.' });
  return found;
}

function test() {
  const found = findings();
  return h(
    'ul',
    { class: 'run checks', 'aria-label': 'What the test found' },
    ...found.map(({ ok, text }) => h('li', { class: ok === true ? 'done' : ok === false ? 'failed' : 'running' }, h('span', { class: 'run-mark' }, ok === true ? icon('check', 'small') : ok === false ? icon('close', 'small') : null), h('span', {}, text))),
  );
}

function testStep(state) {
  const parts = [h('p', {}, 'Whether the server answers, has the key the list says, takes this page’s requests, and reads the newest list.')];
  if (state === 'later') return [...parts, h('p', { class: 'hint' }, 'After the list names the server.')];
  return [...parts, test(), h('div', { class: 'actions' }, button(app.status.at ? 'Test Again' : 'Test the Connection', { icon: 'refresh', kind: state === 'todo' && !app.status.at ? 'primary' : '', id: 'test-server', onclick: () => void testServer() }))];
}

const TITLES = { token: 'Make a Cloudflare Token', secrets: 'Add Two Secrets on GitHub', deploy: 'Deploy the Server', use: 'Use This Server', test: 'Test the Connection' };
const SAID = { done: 'Done', todo: 'To do', running: 'Running', failed: 'Failed', unknown: 'Can’t be seen from here', later: 'Later' };

function steps(states) {
  const to = links(app.repo.repository);
  const contents = { token: () => tokenStep(to), secrets: () => secretsStep(to, states.secrets), deploy: () => deployStep(to, states.deploy), use: () => useStep(states.use), test: () => testStep(states.test) };
  // Open: what is to do now, and, while nobody can see whether the secrets are there, the steps on
  // both sides of them. What is done or comes later opens by hand.
  const first = STEPS.find((name) => !['done', 'unknown', 'later'].includes(states[name]));
  return h(
    'ol',
    { class: 'steps' },
    ...STEPS.map((name, i) => {
      const state = states[name];
      const auto = name === first || state === 'running' || state === 'failed' || state === 'unknown' || (states.secrets === 'unknown' && ['token', 'deploy'].includes(name) && state === 'todo') || (name === 'secrets' && first === 'token');
      const open = byHand.get(name) ?? auto;
      const details = h(
        'details',
        { class: `step ${state}`, id: `step-${name}`, open },
        h(
          'summary',
          { id: `step-${name}-title` },
          h('span', { class: 'step-mark', 'aria-hidden': 'true' }, state === 'done' ? icon('check') : state === 'failed' ? icon('alert') : String(i + 1)),
          h('span', { class: 'step-title' }, h('span', { class: 'only-heard' }, `Step ${i + 1}: `), TITLES[name]),
          h('span', { class: 'step-state' }, SAID[state]),
          icon('right', 'small turn'),
        ),
        h('div', { class: 'step-body' }, ...contents[name]()),
      );
      details.addEventListener('toggle', () => {
        if (details.isConnected && details.open !== open) byHand.set(name, details.open);
      });
      return h('li', {}, details);
    }),
  );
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
    test(),
    !app.list?.check_at_launch && app.list && notice('warn', h('p', {}, 'Codes aren’t checked at launch, so no app asks the server and no device signs in. ', h('a', { href: '#/settings' }, 'Open Settings'))),
    h(
      'div',
      { class: 'actions' },
      button('Test Again', { icon: 'refresh', id: 'test-again', onclick: () => void testServer() }),
      button('Deploy Again', { id: 'deploy-again', onclick: () => void deployAgain() }),
      named && button('Stop Using This Server…', { kind: 'danger', id: 'stop-server', onclick: () => void stop() }),
    ),
  );
}

async function deployAgain() {
  byHand.set('deploy', true);
  await start();
  document.getElementById('step-deploy')?.scrollIntoView({ block: 'nearest' });
}

async function stop() {
  const yes = await sure({
    title: 'Stop Using This Server?',
    text: 'The list then names no server: new devices aren’t signed in, and device limits don’t apply to them. Devices that are signed in go on asking this server while it answers. The server and its records stay on Cloudflare until you delete them there.',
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
      point('codes', 'A code entered from now on', 'The device signs in as the code is entered. Enter Code says beforehand what is kept.'),
      point('sessions', 'A device that has a code already', 'Jellyfesh v0.1.2 and later ask once, after a launch, and say what is kept. The person has 14 days; then Pro waits until they sign in. Their music goes on either way.'),
      point('clock', 'Jellyfesh v0.1.1 and earlier', 'They don’t know this server and go on checking the public list. They don’t show in Sessions.'),
    ),
  );
}

function permissions() {
  const listed = app.setup.data ? app.setup.data.secrets !== null : null;
  const row = (what, permission, may) => h('li', {}, h('span', { class: 'two' }, h('span', { class: 'one' }, what), h('small', {}, permission)), may === null ? badge('Not Tried Yet', 'quiet') : may ? badge('Allowed', 'good') : badge('Not Allowed', 'quiet'));
  return card(
    'What Your GitHub Token May Do',
    { id: 'permissions', hint: 'Only the first is needed. Without the others, the steps link to GitHub instead.' },
    h('ul', { class: 'rows' }, row('Publish the list: codes, the switch, the server', 'Contents: Read and write', app.may.publish), row('See whether the two secrets are set', 'Secrets: Read-only', listed), row('Start the deploy from this page', 'Actions: Read and write', app.may.start)),
    h('div', { class: 'actions' }, linkButton('Make a Token with All Three', tokenLink(app.repo.repository), { outside: true, id: 'full-token' })),
    h('p', { class: 'hint' }, 'GitHub opens its form with them filled in: choose this repository under Repository access. Then sign out here and sign in with the new token.'),
  );
}

export const server = {
  title: 'Server',
  load() {
    if (app.setup.stale) void loadSetup();
    if (app.server && app.status.stale) void testServer();
    if (app.server && app.overview.stale) void loadOverview();
  },
  view() {
    // What a server said before it stopped answering proves nothing now.
    const states = setupSteps({ setup: app.setup.data, named: app.list?.server ?? null, status: app.status.error ? null : app.status.data, trusted: app.trusted });
    const left = STEPS.filter((name) => states[name] !== 'done').length;
    const done = STEPS.length - left;
    return [
      pageHead('Server', { line: !app.setup.data && app.setup.loading ? 'Asking GitHub…' : left === 0 ? 'Set up and working' : `Set-up: ${number(done)} of ${STEPS.length} steps done` }),
      columnsOf(
        [
          app.server && inUse(),
          card(
            left ? 'Set It Up' : 'Its Set-Up',
            {
              id: 'set-up',
              hint: left ? 'You do this once. The Pro server records each code’s sessions, makes device limits work, and signs devices out. It runs on your own free Cloudflare account; there is no password: your signing key signs every request from this page.' : 'Open a step to do it again: a new token, a new deploy.',
              side: app.setup.loading && app.setup.data && h('span', { class: 'hint', role: 'status' }, 'Asking GitHub…'),
            },
            app.setup.error && notice('bad', h('p', {}, app.setup.error), h('div', { class: 'actions' }, button('Try Again', { icon: 'refresh', id: 'setup-again', onclick: () => void loadSetup() }))),
            // Until GitHub has answered nobody knows where the steps stand.
            app.setup.data || app.setup.error ? steps(states) : waiting(5),
          ),
        ],
        [app.list?.server && whatNext(), permissions()],
      ),
    ];
  },
};
