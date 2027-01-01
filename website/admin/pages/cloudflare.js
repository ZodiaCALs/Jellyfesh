// The Pro server on Cloudflare (ADR-0054 §6): the steps that set it up, for the Server page. The
// Cloudflare token goes from Cloudflare to GitHub by the owner's hand and never through this page; what
// the page can do itself (see whether the secrets are there, start the deploy, follow it, name the server
// in the signed list, test it) it does, as far as the GitHub token may, and else it links to the place
// where the owner does it.

import { app, loadSetup, startDeploy } from '../app.js';
import { LIST_FORMAT, namedServer } from '../codes.js';
import { SECRETS, links } from '../deploy.js';
import { formatTime } from '../format.js';
import { act, badge, button, copyable, dialog, field, h, icon, linkButton, notice, outsideLink, timeAgo } from '../ui.js';
import { byHand, host, useServer } from './setup.js';

/** Why the deploy could not be started from here. */
let startError = '';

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
    ...run.steps.map((step) => h('li', { class: step.state }, h('span', { class: 'run-mark', 'data-move': `pop:run/${step.name}`, 'data-is': step.state }, step.state === 'done' ? icon('check', 'small') : step.state === 'failed' ? icon('close', 'small') : null), step.name, h('span', { class: 'only-heard' }, `: ${STEP_STATES[step.state]}`))),
  );
}

/** Starts the deploy and follows it; its step says why it could not. */
export async function start() {
  const work = async () => {
    const said = await startDeploy();
    startError = '';
    byHand.delete('deploy');
    return said;
  };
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
      return useServer(server.url, server.keys);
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
      h('div', { class: 'actions' }, button('Use This Server', { kind: 'primary', id: 'use-server', onclick: () => void act(() => useServer(deployed.url, deployed.keys)) }), button('Enter Them by Hand…', { kind: 'ghost', id: 'server-by-hand', onclick: () => void enterByHand() })),
    );
    return parts;
  }
  if (state === 'done') parts.push(h('p', { class: 'hint' }, `The list names ${host(named.url)}.`));
  parts.push(h('div', { class: 'actions' }, button('Enter Them by Hand…', { kind: state === 'todo' ? 'primary' : '', id: 'server-by-hand', onclick: () => void enterByHand() })));
  if (state === 'later') parts.push(h('p', { class: 'hint' }, 'After the deploy, the address and the key stand here.'));
  return parts;
}

/** What each step says, by its name; the test is the same everywhere (setup.js). */
export const cloudflareSteps = (states) => {
  const to = links(app.repo.repository);
  return { token: () => tokenStep(to), secrets: () => secretsStep(to, states.secrets), deploy: () => deployStep(to, states.deploy), use: () => useStep(states.use) };
};

export const CLOUDFLARE_TITLES = { token: 'Make a Cloudflare Token', secrets: 'Add Two Secrets on GitHub', deploy: 'Deploy the Server', use: 'Use This Server' };
