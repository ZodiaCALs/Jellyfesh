// The Pro server on a NAS of the owner's (ADR-0058), for the Server page: the three ways the apps can
// reach it, the compose text for each (server/pro/nas/, which the site's build puts beside this page,
// with this repository's names in it), the address the owner types, and where the set-up stands. The page
// takes no key and no token: they go from the page that made them to the NAS by the owner's hand.

import { names, onWorkers } from './deploy.js';

/** The ways in, each with its file in server/pro/nas/ and the text in it that the owner replaces. */
export const WAYS = {
  tailscale: { file: 'tailscale.yaml', secret: 'tskey-auth-...' },
  cloudflare: { file: 'cloudflare.yaml', secret: 'eyJ...' },
  proxy: { file: 'plain.yaml', secret: null },
};

/** Where the owner does each step, outside this page. */
export function nasLinks(repository, branch = 'main') {
  return {
    guide: `https://github.com/${repository}/blob/${branch}/docs/pro-server.md`,
    file: (way) => `https://github.com/${repository}/blob/${branch}/server/pro/nas/${WAYS[way].file}`,
    tailscale: { keys: 'https://login.tailscale.com/admin/settings/keys', dns: 'https://login.tailscale.com/admin/dns', policy: 'https://login.tailscale.com/admin/acls' },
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
 * Where the set-up on a NAS stands. What is done on the NAS itself can't be seen from here: those steps
 * are done once the list names a server that isn't on Cloudflare.
 */
export function nasSteps({ named, status = null, trusted = null }) {
  const there = !!named && !onWorkers(named.url);
  const done = there ? 'done' : 'todo';
  const works = there && !!status?.keys && status.admin && trusted === true && names(named, status);
  return { prepare: done, compose: done, start: done, use: done, test: there ? (works ? 'done' : 'todo') : 'later' };
}
