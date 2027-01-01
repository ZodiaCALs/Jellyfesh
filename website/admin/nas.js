// The Pro server on a NAS of the owner's (ADR-0058), for the Server page: the three ways the apps can
// reach it, the compose text for each (server/pro/nas/, which the site's build puts beside this page,
// with this repository's names in it), the address the owner types, and where the set-up stands. The page
// takes no key and no token: they go from the page that made them to the NAS by the owner's hand. The
// guide that says every step is docs/pro-server.md; the words here are its words.

import { names, onWorkers } from './deploy.js';

/** The ways in, each with its file in server/pro/nas/, the text in it that the owner replaces, and its
 * part of the guide. */
export const WAYS = {
  tailscale: { file: 'tailscale.yaml', secret: 'tskey-auth-...', part: 'the-free-tunnel-tailscale' },
  cloudflare: { file: 'cloudflare.yaml', secret: 'eyJ...', part: 'a-cloudflare-tunnel' },
  proxy: { file: 'plain.yaml', secret: null, part: 'an-address-of-your-own' },
};

/** Where the owner does each step, outside this page. `guide`: docs/pro-server.md, at one of its parts. */
export function nasLinks(repository, branch = 'main') {
  return {
    guide: (part = '') => `https://github.com/${repository}/blob/${branch}/docs/pro-server.md${part && `#${part}`}`,
    file: (way) => `https://github.com/${repository}/blob/${branch}/server/pro/nas/${WAYS[way].file}`,
    package: `https://github.com/${repository}/pkgs/container/jellyfesh-pro-server`,
    variables: `https://github.com/${repository}/settings/variables/actions`,
    tailscale: { start: 'https://login.tailscale.com/start', dns: 'https://login.tailscale.com/admin/dns', policy: 'https://login.tailscale.com/admin/acls', keys: 'https://login.tailscale.com/admin/settings/keys', machines: 'https://login.tailscale.com/admin/machines' },
    tunnels: 'https://dash.cloudflare.com/?to=/:account/tunnels',
  };
}

/** A compose file with the names of this repository: the image its workflow publishes, and its guide. */
export function composeText(text, repository, branch = 'main') {
  return text.replaceAll('ghcr.io/zodiacals/', `ghcr.io/${repository.split('/')[0].toLowerCase()}/`).replaceAll(/https:\/\/github\.com\/ZodiaCALs\/jellyfesh\/blob\/main\//gi, `https://github.com/${repository}/blob/${branch}/`);
}

/** What the owner typed as the server's address, as the list names it (https, a host, and a port when it
 * has one), or an error that says what it has to be. */
export function addressOf(text) {
  const typed = text.trim();
  if (!typed) throw new Error('Enter the server’s address first.');
  if (/^http:\/\//i.test(typed)) throw new Error('The address must start with https://: the apps send nothing over http.');
  let url;
  try {
    url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(typed) ? typed : `https://${typed}`);
  } catch {
    throw new Error('That is no address: it looks like https://pro.example.org.');
  }
  if (url.protocol !== 'https:') throw new Error('The address must start with https://: the apps send nothing over anything else.');
  if (url.username || url.password) throw new Error('The address is https:// and a host, without a name or a password in it.');
  if (!url.hostname.includes('.') || /^\d+(\.\d+){3}$/.test(url.hostname) || url.hostname.startsWith('[')) {
    throw new Error('The address needs a name that is known everywhere, such as pro.example.org: a number or a name of your own network has no certificate the apps would trust.');
  }
  // Whatever page of it was open, the server is the host.
  return url.origin;
}

/**
 * Where the set-up on a NAS stands. `image` is what readImage found (undefined before it answered, null
 * when it can't be read). What is done on the NAS itself can't be seen from here: those steps are done
 * once the list names a server that isn't on Cloudflare.
 */
export function nasSteps({ image, named, status = null, trusted = null }) {
  const there = !!named && !onWorkers(named.url);
  const done = there ? 'done' : 'todo';
  const works = there && !!status?.keys && status.admin && trusted === true && names(named, status);
  const made = { published: 'done', running: 'running', failed: 'failed' }[image?.state] ?? (image ? 'todo' : 'unknown');
  return { image: there ? 'done' : made, prepare: done, compose: done, start: done, use: done, test: there ? (works ? 'done' : 'todo') : 'later' };
}
