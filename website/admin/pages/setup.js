// What setting the Pro server up has in common wherever it runs, for the Server page: the list of steps
// with where each stands, naming a server in the signed list once it answers as it should, and the test
// of the server in use.

import { accounts, app, nameServer, testServer, words } from '../app.js';
import { names, onWorkers } from '../deploy.js';
import { moving, unfold } from '../motion.js';
import { SERVER_API, answersAt, serverStatus } from '../server.js';
import { button, h, icon, sure } from '../ui.js';

/** Steps the owner opened or closed by hand. */
export const byHand = new Map();

export const host = (url) => url.replace(/^https?:\/\//, '');

// ---- naming a server -----------------------------------------------------------------------------

/**
 * Asks the server at `url` for its public key, and refuses it when that isn't the one it should have
 * (`keys`; null: whatever key it says, since the address is the owner's own): a wrong address or key in
 * the list would keep every device from signing in. Returns the keys to publish.
 */
async function keysOf(url, keys) {
  let status;
  try {
    status = await serverStatus(url);
  } catch (error) {
    throw new Error(`Nothing was published. ${words(error)} A new address can take a few minutes to work.`);
  }
  if (!status.keys) throw new Error(`Nothing was published: the server answers, but has no signing key. ${onWorkers(url) ? 'Deploy it again.' : 'Its log on the NAS says why.'}`);
  if (keys !== null && !names({ url, keys }, { url, keys: status.keys })) throw new Error(`Nothing was published: the server at ${host(url)} has another public key (${status.keys.slice(0, 14)}…) than this one.`);
  return keys ?? status.keys;
}

/**
 * Names a server in the signed list, once it answered with its key. Asks first when there are accounts
 * on another server, which stay there. Returns what to say, or false when the owner would rather not.
 */
export async function useServer(url, keys = null) {
  const found = await keysOf(url, keys);
  const before = app.list?.server ?? null;
  const left = before && !names(before, { url: before.url, keys: found.split(',')[0] }) ? accounts().length : 0;
  if (left) {
    const yes = await sure({
      title: 'Use Another Server?',
      text: `Your ${left === 1 ? 'account is' : `${left} accounts are`} on ${host(before.url)} and ${left === 1 ? 'stays' : 'stay'} there: this server has records of its own, so accounts have to be made again, and every device signs in again. Codes and your list are not touched.`,
      action: 'Use This Server',
      danger: false,
    });
    if (!yes) return false;
  }
  return nameServer({ url, keys: found });
}

/**
 * What is at an address the owner typed, in plain words, without using it: `[{ok, text}]`, with `hint` for
 * what to look at when nothing answers there, and `behind` when something else does.
 */
export async function lookAt(url, { hint, behind }) {
  try {
    const { keys, admin, list, api } = await serverStatus(url);
    const found = [{ ok: true, text: `The Pro server answers at ${host(url)}.` }];
    if (keys) found.push({ ok: true, text: `Its public key is ${keys.slice(0, 14)}…` });
    else found.push({ ok: false, text: 'It has no signing key: its log says why.' });
    found.push({ ok: admin, text: admin ? 'It takes requests from this page.' : `It doesn’t take requests from this page. Add the line ADMIN_ORIGINS: ${location.origin} under environment in its compose text, and start it again.` });
    if (!list) found.push({ ok: app.list ? false : null, text: app.list ? 'It could not read the list yet: try again in a minute.' : 'There is no list for it to read yet.' });
    if (api < SERVER_API) found.push({ ok: false, text: 'It is from an earlier version: start its project on the NAS anew, which takes the newest one.' });
    return found;
  } catch (error) {
    if (error.kind !== 'network') return [{ ok: false, text: words(error) }, { ok: null, text: behind }];
    // Told apart from nothing at all: then the way in works, and what is behind it doesn't.
    if (await answersAt(url)) return [{ ok: false, text: `Something answers at ${host(url)}, but it isn’t the Pro server.` }, { ok: null, text: behind }];
    return [{ ok: false, text: `Nothing answers at ${host(url)}.` }, { ok: null, text: hint }];
  }
}

// ---- the test ------------------------------------------------------------------------------------

/** What the test of the server in use found: `[{ok (true, false or null while it is asked), text}]`. */
export function findings() {
  const { status } = app;
  const url = app.server?.url;
  if (!url) return [];
  if (status.loading && !status.data) return [{ ok: null, text: `Asking ${host(url)}…` }];
  if (status.error) return [{ ok: false, text: status.error }];
  if (!status.data) return [];
  const { keys, admin, list, api } = status.data;
  const named = app.list?.server ?? null;
  const newest = app.list?.version ?? 0;
  const cloud = onWorkers(url);
  const found = [{ ok: true, text: `It answers at ${host(url)}.` }];
  if (named) {
    const right = !!keys && names(named, { url: named.url, keys });
    found.push({ ok: right, text: right ? 'Its public key is the one in the list, so the apps trust its answers.' : `Its public key (${keys ? `${keys.slice(0, 14)}…` : 'none'}) is not the one in the list: the apps don’t trust its answers. Name it again in step 4.` });
  }
  const origin = cloud ? 'deploy it again with the variable JF_PRO_ADMIN_ORIGIN set to this page’s address' : `add the line ADMIN_ORIGINS: ${location.origin} under environment in its compose text, and start it again`;
  found.push({ ok: admin, text: admin ? 'It takes requests from this page.' : `It doesn’t take requests from this page: ${origin}.` });
  if (app.trusted !== null) found.push({ ok: app.trusted === true, text: app.trusted === true ? 'It accepts your signing key.' : app.trusted });
  if (!list) found.push({ ok: newest === 0 ? null : false, text: newest === 0 ? 'There is no list for it to read yet.' : `It could not read the list: ${cloud ? 'deploy it again' : 'look at its log on the NAS'}, or try in a minute.` });
  else found.push({ ok: list.version >= newest ? true : null, text: list.version >= newest ? `It reads the newest list (version ${list.version}).` : `It read list version ${list.version}; version ${newest} is newer. GitHub hands out a new list within about 5 minutes.` });
  if (api < SERVER_API) found.push({ ok: false, text: `It is from an earlier version and can’t do everything here, such as accounts: ${cloud ? 'choose Deploy Again' : 'start its project on the NAS anew, which takes the newest one (How to Update It)'}.` });
  return found;
}

/** A list of what was found, each with its sign. */
export function checks(found, label = 'What the test found') {
  return h(
    'ul',
    { class: 'run checks', 'aria-label': label },
    ...found.map(({ ok, text }, i) => h('li', { class: ok === true ? 'done' : ok === false ? 'failed' : 'running' }, h('span', { class: 'run-mark', 'data-move': `pop:${label}/${i}`, 'data-is': String(ok) }, ok === true ? icon('check', 'small') : ok === false ? icon('close', 'small') : null), h('span', {}, text))),
  );
}

/** The last step everywhere: whether the server in use does what it should. */
export function testStep(state) {
  const parts = [h('p', {}, 'Whether the server answers, has the key the list says, takes this page’s requests, and reads the newest list.')];
  if (state === 'later') return [...parts, h('p', { class: 'hint' }, 'After the list names the server.')];
  return [...parts, checks(findings()), h('div', { class: 'actions' }, button(app.status.at ? 'Test Again' : 'Test the Connection', { icon: 'refresh', kind: state === 'todo' && !app.status.at ? 'primary' : '', id: 'test-server', onclick: () => void testServer() }))];
}

// ---- the steps -----------------------------------------------------------------------------------

const SAID = { done: 'Done', todo: 'To do', running: 'Running', failed: 'Failed', unknown: 'Unknown', later: 'Later' };

/** The steps in `states`, in their order: each with its `title`, where it stands and its `content()`. */
export function steps(states, titles, contents) {
  return h(
    'ol',
    { class: 'steps' },
    ...Object.entries(states).map(([name, state], i) => {
      // Open: what can be done now. What is done, or comes later, opens by hand; what the test found
      // stands in the card of the server in use.
      const open = byHand.get(name) ?? (!['done', 'later'].includes(state) && !(name === 'test' && app.server));
      const body = h('div', { class: 'step-body' }, ...contents[name]());
      const details = h(
        'details',
        { class: `step ${state}`, id: `step-${name}`, open },
        h(
          'summary',
          {
            id: `step-${name}-title`,
            // Opened and closed here, so that the steps below make room in one movement.
            onclick: (event) => {
              event.preventDefault();
              moving(details.closest('.steps') ?? details, () => {
                details.open = !details.open;
              });
              byHand.set(name, details.open);
              if (details.open) unfold(body);
            },
          },
          h('span', { class: 'step-mark', 'aria-hidden': 'true', 'data-move': `pop:step/${name}`, 'data-is': state }, state === 'done' ? icon('check') : state === 'failed' ? icon('alert') : String(i + 1)),
          h('span', { class: 'step-title' }, h('span', { class: 'only-heard' }, `Step ${i + 1}: `), titles[name]),
          h('span', { class: 'step-state' }, SAID[state]),
          icon('right', 'small turn'),
        ),
        body,
      );
      return h('li', { 'data-move': `row:steps/${name}` }, details);
    }),
  );
}
