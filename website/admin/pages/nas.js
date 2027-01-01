// The Pro server on a NAS (ADR-0058): the steps that set it up, for the Server page, with each of the three
// ways the apps can reach it. What is done on the NAS can't be seen from here, so these steps say what to
// do in short, in the guide's words, and where the guide has every step (docs/pro-server.md); the page
// itself reads whether the image is there, gives the compose text, looks at the address the owner enters
// and names the server in the signed list.

import { app, loadCompose, loadImage, makeImage } from '../app.js';
import { springUp } from '../motion.js';
import { WAYS, addressOf, nasLinks } from '../nas.js';
import { act, button, choices, copyText, draw, field, h, icon, linkButton, notice, outsideLink, timeAgo, waiting } from '../ui.js';
import { byHand, checks, host, lookAt, useServer } from './setup.js';

const strong = (text) => h('strong', {}, text);
const code = (text) => h('code', {}, text);
const links = () => nasLinks(app.repo.repository, app.repo.defaultBranch);

/** What each way in is, costs and needs, and what to look at when nothing answers. */
const WORDS = {
  tailscale: {
    title: 'Free Tunnel',
    text: 'Tailscale gives your NAS an address that ends in .ts.net, and only the NAS can read what passes. It needs a Tailscale account; the free plan is for non-commercial use, so who sells codes needs a paid one.',
    icon: 'link',
    address: 'https://jellyfesh-pro.tail1a2b3.ts.net',
    where: 'It is https://jellyfesh-pro. and your tailnet name, which Tailscale’s page DNS shows.',
    hint: 'Look at the log of the container tunnel on the NAS: it says when the key was used already, or when HTTPS or Funnel isn’t turned on. It can take a few minutes until a new name is known everywhere.',
    behind: 'The tunnel works, so look at the log of the container server on the NAS.',
  },
  cloudflare: {
    title: 'Cloudflare Tunnel',
    text: 'A name of your own domain, such as pro.example.com. It needs a Cloudflare account, whose free plan is enough, and a domain on it, around 10 US dollars a year.',
    icon: 'cloud',
    address: 'https://pro.example.com',
    where: 'It is the hostname you gave the tunnel’s published application.',
    hint: 'The tunnel’s page on Cloudflare must say Healthy, and have a route with this hostname. Bot Fight Mode must be off for the domain: it turns the apps and this page away.',
    behind: 'The name works. The route’s service URL must be http://server:8787, and Bot Fight Mode must be off for the domain; then look at the log of the container server.',
  },
  proxy: {
    title: 'My Own Address',
    text: 'For a NAS that answers from outside already, under a name with a certificate. It needs a port open on your router and the NAS’s reverse proxy.',
    icon: 'server',
    address: 'https://nas.example.com',
    where: 'With its port when that isn’t 443, such as https://nas.example.com:8443.',
    hint: 'Open the address on a phone with its Wi-Fi off: the port must be open on your router, and the certificate one that every device knows, such as Let’s Encrypt’s.',
    behind: 'The name works, so look at where the reverse proxy sends it (http, localhost, port 8787) and at the log of the container server.',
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
      options: Object.entries(WORDS).map(([value, { title, text, icon: sign }]) => ({ value, title, text, icon: sign })),
      value: chosen.way,
      onchange: (way) => {
        Object.assign(chosen, { way, found: null });
        void loadCompose(way);
        app.changed();
      },
    }),
  );
}

/** The place of the way chosen among them. */
export const wayAt = () => Object.keys(WORDS).indexOf(chosen.way);

/** Asks for the compose text of the way chosen, once, and whether the image is there. */
export function loadWay() {
  const answer = app.compose[chosen.way];
  if (!answer.data && answer.stale) void loadCompose(chosen.way);
  if (app.image.stale) void loadImage();
}

// ---- 1: the image --------------------------------------------------------------------------------

/** Why the image could not be made from here. */
let startError = '';

async function make() {
  await act(
    async () => {
      const said = await makeImage();
      startError = '';
      return said;
    },
    {
      failed: (text) => {
        startError = text;
      },
    },
  );
}

const IMAGE = {
  published: ({ image, at }) => [h('p', {}, 'Your NAS fetches the server as an image, which GitHub made ', timeAgo(at, app.now()), ': ', code(image), '.')],
  private: ({ settings }) => [
    notice('warn', h('p', {}, 'The image is there, but GitHub keeps a new package private, so your NAS can’t fetch it yet. In its settings, under Danger Zone, choose ', strong('Change visibility'), ', then ', strong('Public'), '. Once is enough, and nothing in the image is secret.')),
    h('div', { class: 'actions' }, linkButton('Open the Package’s Settings', settings ?? links().package, { outside: true, kind: 'primary', id: 'open-package-settings' })),
    h('p', { class: 'hint' }, 'To see whether it worked, open ', outsideLink('the package', links().package), ' in a private window: if you see a page, go on. This page learns it with the next image.'),
  ],
  missing: () => [
    notice('warn', h('p', {}, 'GitHub left the image out: the repository variable ', code('JF_LICENCE_PUBLIC_KEYS'), ' isn’t set, and the server checks your list and this page’s requests with it. Set it to your public key, then make the image.')),
    h('p', {}, 'Your public key: ', code(app.key.publicText)),
    h('div', { class: 'actions' }, linkButton('Open the Variables', links().variables, { outside: true, id: 'open-variables' }), makeButton()),
  ],
  none: () => [h('p', {}, 'Your NAS fetches the server as an image, which GitHub makes from this repository. It hasn’t made one yet; it takes a few minutes, once.'), h('div', { class: 'actions' }, makeButton('primary'), openWorkflow())],
  running: ({ at }) => [h('div', { class: 'live' }, h('p', { role: 'status' }, 'GitHub makes the image since ', timeAgo(at, app.now()), '. It takes a few minutes; this page looks every 15 seconds. You can go on with the next step meanwhile.'))],
  failed: ({ problems, url }) => [
    notice('bad', strong('The image could not be made.'), ...(problems.length ? problems.map((problem) => h('p', {}, problem.title && code(problem.title), problem.title && ': ', problem.message)) : [h('p', {}, 'Its log on GitHub says why.')])),
    h('div', { class: 'actions' }, makeButton(), linkButton('Open the Run on GitHub', url, { outside: true, id: 'open-image-run' })),
  ],
};

const makeButton = (kind = '') => button('Make the Image', { kind, id: 'make-image', onclick: () => void make() });
const openWorkflow = () => linkButton('Open the Workflow on GitHub', `https://github.com/${app.repo.repository}/actions/workflows/pro-server.yml`, { outside: true, id: 'open-image-workflow' });

function image(state) {
  const { data, error, at } = app.image;
  if (error) return [notice('bad', h('p', {}, error), h('div', { class: 'actions' }, button('Try Again', { icon: 'refresh', id: 'image-again', onclick: () => void loadImage() })))];
  if (!at && !data) return [waiting(2)];
  const parts = data ? IMAGE[data.state](data) : [h('p', {}, 'This page can’t read the repository’s workflow runs. Open ', outsideLink('the package', links().package), ' in a private window: if you see a page, your NAS can fetch the image, so go on.')];
  return [
    ...parts,
    startError && notice('warn', h('p', {}, startError), h('p', {}, 'Make it on GitHub instead: open the workflow, choose ', strong('Run workflow'), ', then the green ', strong('Run workflow'), ' button. ', openWorkflow())),
    data && data.state !== 'running' && state !== 'done' && h('div', { class: 'actions' }, button('Check Again', { icon: 'refresh', kind: 'ghost', id: 'check-image', onclick: () => void loadImage() })),
  ];
}

// ---- 2: the tunnel's key, the tunnel, or the name ------------------------------------------------

const never = (what) => notice('info', h('p', {}, `Never paste the ${what} into this page: it goes straight into the text on your NAS, in step 3.`));

const PREPARE = {
  tailscale: () => {
    const to = links().tailscale;
    return [
      h('p', {}, 'Tailscale carries the requests to your NAS, without a port opened on your router. Nothing needs to be installed for it.'),
      h(
        'ol',
        { class: 'how' },
        h('li', {}, h('p', {}, 'Make an account, with a sign-in you have already.'), linkButton('Open Tailscale', to.start, { outside: true, id: 'open-tailscale' })),
        h('li', {}, h('p', {}, 'On the page DNS, ', strong('MagicDNS'), ' must be on, and under HTTPS Certificates ', strong('Enable HTTPS…'), ' turns them on. The page shows your tailnet name too, which you need in step 5.'), linkButton('Open DNS', to.dns, { outside: true, id: 'open-dns' })),
        h('li', {}, h('p', {}, 'On the page Access controls, open Funnel and choose ', strong('Add Funnel to policy'), '. It lets one address of yours be reached from outside.'), linkButton('Open Access Controls', to.policy, { outside: true, id: 'open-policy' })),
        h('li', {}, h('p', {}, 'Under Settings › Keys, choose ', strong('Generate auth key…'), ', leave Reusable and Ephemeral off, and copy the key. Tailscale shows it once.'), linkButton('Open Keys', to.keys, { outside: true, id: 'open-keys' })),
      ),
      never('key'),
    ];
  },
  cloudflare: () => [
    h('p', {}, 'Cloudflare carries the requests to your NAS, without a port opened on your router.'),
    h(
      'ol',
      { class: 'how' },
      h('li', {}, h('p', {}, 'Have a domain on Cloudflare: buy one there, or choose ', strong('Onboard a domain'), ' for one that you have. The Free plan is enough.')),
      h('li', {}, h('p', {}, 'Under Networking › Tunnels, choose ', strong('Create Tunnel'), ', call it jellyfesh-pro, then ', strong('Create Tunnel'), '. Of what the page shows next you need only the token, the long text that begins with eyJ. The tunnel’s tab Overview shows it again.'), linkButton('Open Tunnels', links().tunnels, { outside: true, id: 'open-tunnels' })),
    ),
    never('token'),
  ],
  proxy: () => [
    h('p', {}, 'The apps talk to a server over https only, and trust a certificate that every device knows, such as Let’s Encrypt’s. One you made yourself won’t do.'),
    h(
      'ol',
      { class: 'how' },
      h('li', {}, h('p', {}, 'Have a name that leads to your home, such as the one the address service of your NAS’s maker gives it, with a certificate on the NAS.')),
      h('li', {}, h('p', {}, 'Let your router send port 443 to the NAS.')),
    ),
  ],
};

// ---- 3 and 4: the compose text, and starting it ------------------------------------------------------

/** The compose text, with what the owner has to replace marked: the one after the setting's name, not
 * the one the comment at the top speaks of. */
function marked(text, secret) {
  const at = secret ? text.lastIndexOf(secret) : -1;
  return at < 0 ? [text] : [text.slice(0, at), h('mark', {}, secret), text.slice(at + secret.length)];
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
  const box = h('pre', { class: 'compose', id: 'compose-text', tabindex: '0', role: 'group', 'aria-label': 'The text for your NAS' }, marked(text, secret));
  const said = h('p', { class: 'only-heard', role: 'status' });
  const copy = button('Copy the Text', {
    icon: 'copy',
    kind: 'primary',
    id: 'copy-compose',
    onclick: async () => {
      const done = await copyText(text);
      if (!done) getSelection()?.selectAllChildren(box);
      said.textContent = done ? 'Copied' : 'Press Ctrl+C or ⌘C to copy it';
      copy.replaceChildren(icon(done ? 'check' : 'copy'), h('span', {}, said.textContent));
      if (done) springUp(copy.firstChild);
      setTimeout(() => {
        said.textContent = '';
        copy.replaceChildren(icon('copy'), h('span', {}, 'Copy the Text'));
      }, 2500);
    },
  });
  return [
    h('p', {}, 'It tells the NAS’s Docker what to run: the server', way === 'proxy' ? '' : ', the tunnel beside it', ', and the folder ', code('data'), ' for its records.'),
    secret && h('p', {}, 'On the NAS, put your ', way === 'tailscale' ? 'key' : 'token', ' in place of ', h('mark', {}, secret), '.'),
    box,
    h('div', { class: 'actions' }, copy, button('Download It', { icon: 'download', id: 'download-compose', onclick: () => download(text) }), h('span', { class: 'hint' }, outsideLink(`See ${file} on GitHub`, links().file(way)))),
    said,
  ];
}

/** Gives the text as a file, called as Docker and the NASes' pages look for it. */
function download(text) {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/yaml' }));
  h('a', { href: url, download: 'docker-compose.yml' }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

/** What is left to do once it runs. */
const AFTER = {
  tailscale: () => h('p', {}, 'Then, on Tailscale’s page Machines, open the menu of jellyfesh-pro and choose ', strong('Disable key expiry'), ': without this, the tunnel stops after half a year. ', outsideLink('Open Machines', links().tailscale.machines)),
  cloudflare: () => [
    h('p', {}, 'The tunnel’s page then says Healthy. Give it its address there: under Routes, ', strong('Add route'), ' › ', strong('Published application'), ', a name such as pro and your domain, and the service URL ', code('http://server:8787'), ', exactly so.'),
    h('p', {}, 'For the domain, ', strong('Bot Fight Mode'), ' must be off (Security › Settings › Bot traffic): it turns the apps away.'),
  ],
  proxy: () => h('p', {}, 'Then let the reverse proxy send https, your name and port 443 to http, localhost, port 8787. On Synology: Control Panel › Login Portal › Advanced › Reverse Proxy › Create.'),
};

const start = () => [
  h(
    'ul',
    { class: 'nas-kinds' },
    h('li', {}, strong('Synology'), h('p', {}, 'In File Station, make the folder docker/jellyfesh-pro and in it one named data. Then Container Manager › Project › Create: the name jellyfesh-pro, that folder, and the source Create docker-compose.yml, where you paste the text. Next until the end.')),
    h('li', {}, strong('QNAP'), h('p', {}, 'Make a folder for it, and in it one named data. In the text, write its whole path in place of ./data. Then Container Station › Applications › Create: the name jellyfesh-pro, paste the text, Validate, Create.')),
    h('li', {}, strong('Any Machine With Docker'), h('p', {}, 'Save the text as docker-compose.yml in a folder of its own, and run ', code('docker compose up -d'), ' there.')),
  ),
  AFTER[chosen.way](),
  h('p', { class: 'hint' }, 'The guide has every step: ', outsideLink('before you start', links().guide('before-you-start')), ', ', outsideLink('this way in', links().guide(WAYS[chosen.way].part)), ', ', outsideLink('starting it', links().guide('starting-it')), ', and ', outsideLink('what to do when it doesn’t work', links().guide('when-it-doesnt-work')), '.'),
];

// ---- 5: its address ------------------------------------------------------------------------------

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
  const LABEL = 'What is at this address';
  const found = h('div', { id: 'nas-found', role: 'status' }, chosen.found && checks(chosen.found, LABEL));
  const tell = (what) => {
    chosen.found = what;
    draw(document.getElementById('nas-found') ?? found, what && checks(what, LABEL));
  };
  const failed = (text) => tell([{ ok: false, text }]);
  /** Looks at the address and says what is there; the address when all is well, else null. */
  const look = async () => {
    let good = null;
    await act(
      async () => {
        const url = addressOf(input.value);
        tell([{ ok: null, text: `Asking ${host(url)}…` }]);
        const looked = await lookAt(url, words);
        tell(looked);
        if (looked.every((item) => item.ok !== false)) good = url;
      },
      { failed },
    );
    return good;
  };
  const take = async () => {
    // What is wrong with it is said here, and nothing is published.
    const url = await look();
    if (!url) return;
    await act(
      async () => {
        const said = await useServer(url);
        if (said === false) return 'Nothing was published: your list names the server it named before.';
        chosen.found = null;
        for (const name of ['image', 'prepare', 'compose', 'start', 'use']) byHand.delete(name);
        return said;
      },
      { failed },
    );
  };
  return [
    h('p', {}, 'The apps learn the server from your signed list: the page asks the server for its public key and publishes both there. Apps take it up at their next launch, without an update.'),
    named && state !== 'done' && notice('warn', h('p', {}, `The list names ${host(named.url)} now. The new server starts with records of its own, and every device signs in again; codes and the list stay as they are.`)),
    field('Address', input, words.where),
    found,
    h('div', { class: 'actions' }, button('Use This Server', { kind: state === 'done' ? '' : 'primary', id: 'use-nas', onclick: () => void take() }), button('Check the Address', { kind: 'ghost', icon: 'verify', id: 'check-nas', onclick: () => void look() })),
  ];
}

/** What each step says, by its name; the test is the same everywhere (setup.js). */
export const nasContents = (states) => ({ image: () => image(states.image), prepare: () => PREPARE[chosen.way](), compose, start, use: () => use(states.use) });

export const nasTitles = () => ({
  image: 'The Server’s Image',
  prepare: { tailscale: 'Get Tailscale Ready', cloudflare: 'Make the Tunnel', proxy: 'Get Your Address Ready' }[chosen.way],
  compose: 'Take the Text for Your NAS',
  start: 'Start It on the NAS',
  use: 'Use This Server',
});
