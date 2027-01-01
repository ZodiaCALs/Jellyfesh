// The Pro server on a NAS (ADR-0058): the steps that set it up, for the Server page, with each of the three
// ways the apps can reach it. What is done on the NAS can't be seen from here, so these steps say what to
// do in short and where the guide has every step; the page gives the compose text, looks at the address
// the owner enters and names the server in the signed list.

import { app, loadCompose } from '../app.js';
import { WAYS, addressOf, nasLinks } from '../nas.js';
import { act, button, choices, copyText, draw, field, h, icon, linkButton, notice, outsideLink, waiting } from '../ui.js';
import { byHand, checks, host, lookAt, useServer } from './setup.js';

const strong = (text) => h('strong', {}, text);
const code = (text) => h('code', {}, text);
const links = () => nasLinks(app.repo.repository, app.repo.defaultBranch);

/** What each way in is, costs and needs, and what to look at when nothing answers. */
const WORDS = {
  tailscale: {
    title: 'Free Tunnel',
    text: 'Tailscale Funnel gives the NAS an address ending in .ts.net. It costs nothing, and needs a Tailscale account and one key.',
    mark: 'Free',
    icon: 'link',
    address: 'https://jellyfesh-pro.your-tailnet.ts.net',
    where: 'Tailscale shows it on its page Machines, under jellyfesh-pro.',
    hint: 'Look at the log of the container tunnel on the NAS: it says when Funnel or HTTPS is not turned on for your tailnet. A new name can take ten minutes until it is known everywhere.',
    behind: 'The tunnel works, so look at the log of the container server on the NAS.',
  },
  cloudflare: {
    title: 'Cloudflare Tunnel',
    text: 'A name of your own, such as pro.example.org. It needs a domain that is on Cloudflare, whose free plan does, and the tunnel’s token.',
    icon: 'cloud',
    address: 'https://pro.example.org',
    where: 'It is the hostname of the tunnel’s published application.',
    hint: 'On Cloudflare the tunnel must say Healthy, and its published application must have this hostname. A new name can take a few minutes.',
    behind: 'The name works, so look at what the published application leads to (http://server:8787) and at the log of the container server.',
  },
  proxy: {
    title: 'My Own Address',
    text: 'The NAS’s own https: its reverse proxy with a certificate, a name that leads to your home, and a port that can be reached from outside.',
    icon: 'server',
    address: 'https://pro.example.org',
    where: 'With its port when that isn’t 443, such as https://pro.example.org:8443.',
    hint: 'The port must be open on your router, and the name must have a valid certificate. Try the address on a phone without your Wi-Fi.',
    behind: 'The name works, so look at where the reverse proxy sends it (http://localhost:8787) and at the log of the container server.',
  },
};

/** The way in, and the address, as the owner left them. */
const chosen = { way: 'tailscale', address: '', found: null };

/** The choice over the steps. */
export function wayIn() {
  return h(
    'div',
    { class: 'field way-in' },
    h('span', { class: 'label' }, 'How Do the Apps Reach It?'),
    choices({
      id: 'way',
      label: 'How Do the Apps Reach It?',
      options: Object.entries(WORDS).map(([value, { title, text, mark, icon: sign }]) => ({ value, title, text, mark, icon: sign })),
      value: chosen.way,
      onchange: (way) => {
        Object.assign(chosen, { way, found: null });
        void loadCompose(way);
        app.changed();
      },
    }),
  );
}

/** Asks for the compose text of the way chosen, once. */
export function loadWay() {
  if (app.compose[chosen.way].stale && !app.compose[chosen.way].data) void loadCompose(chosen.way);
}

// ---- 1: the tunnel's key, the tunnel, or the name ------------------------------------------------

const PREPARE = {
  tailscale: () => {
    const to = links().tailscale;
    return [
      h('p', {}, 'Tailscale carries the apps’ requests to your NAS, without a port opened on your router.'),
      h(
        'ol',
        { class: 'how' },
        h('li', {}, h('p', {}, 'On Tailscale’s page DNS, turn on ', strong('HTTPS Certificates'), ' (and ', strong('MagicDNS'), ', if it is off). Sign up first if you have no account: the free plan is enough.'), linkButton('Open DNS', to.dns, { outside: true, id: 'open-dns' })),
        h('li', {}, h('p', {}, 'On its page Access controls, under Funnel, choose ', strong('Add Funnel to policy'), '. That lets a machine of yours be reached from outside.'), linkButton('Open Access Controls', to.policy, { outside: true, id: 'open-policy' })),
        h('li', {}, h('p', {}, 'On its page Keys, choose ', strong('Generate auth key'), ' and copy it. It is good for one start: afterwards the tunnel knows itself.'), linkButton('Open Keys', to.keys, { outside: true, id: 'open-keys' })),
      ),
      notice('info', h('p', {}, 'Never paste the key into this page: it goes straight into the compose text on your NAS, in step 2.')),
    ];
  },
  cloudflare: () => [
    h('p', {}, 'Cloudflare carries the apps’ requests to your NAS, without a port opened on your router.'),
    h(
      'ol',
      { class: 'how' },
      h('li', {}, h('p', {}, 'On Cloudflare, under Networking › Tunnels, choose ', strong('Create Tunnel'), ' and give it a name. You don’t run the command it shows: open the tunnel again and copy its ', strong('Tunnel token'), ' from the tab Overview.'), linkButton('Open Tunnels', links().tunnels, { outside: true, id: 'open-tunnels' })),
      h('li', {}, h('p', {}, 'In the tunnel, under Routes, choose ', strong('Add route'), ', then ', strong('Published application'), ': the hostname you want, and the service URL ', code('http://server:8787'), '.')),
    ),
    notice('info', h('p', {}, 'Never paste the token into this page: it goes straight into the compose text on your NAS, in step 2.')),
  ],
  proxy: () => [
    h('p', {}, 'The apps only talk to a server over https with a certificate that everyone trusts.'),
    h(
      'ol',
      { class: 'how' },
      h('li', {}, h('p', {}, 'Have a name that leads to your home, such as the one your NAS’s DDNS gives it, and let your router send a port to the NAS.')),
      h('li', {}, h('p', {}, 'In the NAS’s reverse proxy, let https and that name lead to ', code('http://localhost:8787'), ', with a certificate for the name (Let’s Encrypt is free).')),
    ),
  ],
};

// ---- 2 and 3: the compose text, and starting it ------------------------------------------------------

/** The compose text with what the owner has to replace marked in it. */
function marked(text, secret) {
  if (!secret) return [text];
  return text.split(secret).flatMap((part, i) => [i > 0 && h('mark', {}, secret), part]);
}

function compose() {
  const { way } = chosen;
  const answer = app.compose[way];
  const { secret, file } = WAYS[way];
  if (!answer.data) {
    if (!answer.error) return [waiting(2)];
    return [notice('bad', h('p', {}, answer.error), h('div', { class: 'actions' }, button('Try Again', { icon: 'refresh', id: 'compose-again', onclick: () => void loadCompose(way) }), linkButton('Open It on GitHub', links().file(way), { outside: true })))];
  }
  const text = answer.data;
  const box = h('pre', { class: 'compose', id: 'compose-text', tabindex: '0', role: 'group', 'aria-label': 'The compose text' }, marked(text, secret));
  const said = h('p', { class: 'only-heard', role: 'status' });
  const copy = button('Copy the Compose Text', {
    icon: 'copy',
    kind: 'primary',
    id: 'copy-compose',
    onclick: async () => {
      const done = await copyText(text);
      if (!done) getSelection()?.selectAllChildren(box);
      said.textContent = done ? 'Copied' : 'Press Ctrl+C or ⌘C to copy it';
      copy.replaceChildren(icon(done ? 'check' : 'copy'), h('span', {}, said.textContent));
      setTimeout(() => {
        said.textContent = '';
        copy.replaceChildren(icon('copy'), h('span', {}, 'Copy the Compose Text'));
      }, 2500);
    },
  });
  return [
    h('p', {}, 'It tells the NAS’s Docker what to run: the server', way === 'proxy' ? '' : ' and the tunnel beside it', ', with its records in the folder ', code('data'), '. Nothing in it is secret until you put your own in.'),
    secret && h('p', {}, 'On the NAS, put the ', way === 'tailscale' ? 'key' : 'token', ' from step 1 in place of ', h('mark', {}, secret), '.'),
    box,
    h('div', { class: 'actions' }, copy, button('Download It', { icon: 'download', id: 'download-compose', onclick: () => download(text) }), outsideLink(`See ${file} on GitHub`, links().file(way))),
    said,
  ];
}

/** Gives the text as a file called compose.yaml, as Docker looks for it. */
function download(text) {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/yaml' }));
  h('a', { href: url, download: 'compose.yaml' }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

const start = () => [
  h(
    'ul',
    { class: 'nas-kinds' },
    h('li', {}, strong('Synology'), h('p', {}, 'Make a folder for it, and a folder ', code('data'), ' inside. Then Container Manager › Project › Create: the name jellyfesh-pro, that folder, and the source Create docker-compose.yml, where you paste the text.')),
    h('li', {}, strong('QNAP'), h('p', {}, 'Container Station › Create › Create Application: the name jellyfesh-pro, paste the text, then Create.')),
    h('li', {}, strong('Any Machine With Docker'), h('p', {}, 'Put the file into a folder of its own and run ', code('docker compose up -d'), ' there.')),
  ),
  h('p', { class: 'hint' }, 'The guide has every step for each of them, how to keep a copy, and what to do when it doesn’t work. ', outsideLink('Open the Guide', links().guide)),
];

// ---- 4: its address ----------------------------------------------------------------------------------

function use(state) {
  const words = WORDS[chosen.way];
  const named = app.list?.server ?? null;
  const input = h('input', {
    id: 'nas-address',
    type: 'url',
    autocomplete: 'off',
    autocapitalize: 'none',
    spellcheck: 'false',
    placeholder: words.address,
    value: chosen.address || (state === 'done' ? named.url : ''),
    oninput: (event) => {
      chosen.address = event.target.value;
    },
    onkeydown: (event) => {
      if (event.key !== 'Enter') return;
      event.preventDefault();
      void look();
    },
  });
  const found = h('div', { id: 'nas-found' }, chosen.found && checks(chosen.found, 'What is at this address'));
  const tell = (what) => {
    chosen.found = what;
    draw(found, what && checks(what, 'What is at this address'));
  };
  const failed = (text) => tell([{ ok: false, text }]);
  const look = () =>
    act(
      async () => {
        const url = addressOf(input.value);
        tell([{ ok: null, text: `Asking ${host(url)}…` }]);
        tell(await lookAt(url, words));
      },
      { failed },
    );
  const take = () =>
    act(
      async () => {
        const url = addressOf(input.value);
        tell([{ ok: null, text: `Asking ${host(url)}…` }]);
        const looked = await lookAt(url, words);
        // What is wrong with it is said here, and nothing is published.
        if (looked.some((item) => item.ok === false)) {
          tell(looked);
          return undefined;
        }
        const said = await useServer(url);
        tell(null);
        if (said === false) return 'Nothing was published: the list names the server it named before.';
        for (const name of ['prepare', 'compose', 'start', 'use']) byHand.delete(name);
        return said;
      },
      { failed },
    );
  return [
    h('p', {}, 'The apps learn the server from your signed list: this asks the server for its public key and publishes both there. Apps take it up at their next launch, without an update.'),
    named && state !== 'done' && notice('warn', h('p', {}, `The list names ${host(named.url)} now. The new server starts with records of its own, and every device signs in again; codes and the list stay as they are.`)),
    field('Address', input, words.where),
    found,
    h('div', { class: 'actions' }, button('Use This Server', { kind: state === 'done' ? '' : 'primary', id: 'use-nas', onclick: () => void take() }), button('Check the Address', { kind: 'ghost', icon: 'verify', id: 'check-nas', onclick: () => void look() })),
  ];
}

/** What each step says, by its name; the test is the same everywhere (setup.js). */
export const nasContents = (states) => ({ prepare: () => PREPARE[chosen.way](), compose, start, use: () => use(states.use) });

export const nasTitles = () => ({
  prepare: { tailscale: 'Get Tailscale Ready', cloudflare: 'Make the Tunnel', proxy: 'Get Your Address Ready' }[chosen.way],
  compose: 'Copy the Compose Text',
  start: 'Start It on the NAS',
  use: 'Use This Server',
});
