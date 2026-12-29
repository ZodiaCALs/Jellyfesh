// Settings: whether apps check codes at launch, where the list is, the GitHub token, and Sign Out.

import { app, setSwitch } from '../app.js';
import { LIST_FORMAT } from '../codes.js';
import { formatTime, number } from '../format.js';
import { act, button, card, columnsOf, h, notice, outsideLink, pageHead } from '../ui.js';

const fact = (term, value, whole = '') => h('div', { class: `fact ${whole}`.trim() }, h('dt', {}, term), h('dd', {}, value));

function checking() {
  const on = app.list?.check_at_launch ?? true;
  const input = h('input', {
    type: 'checkbox',
    role: 'switch',
    id: 'check-at-launch',
    'aria-describedby': 'check-at-launch-hint',
    checked: on,
    onchange: (event) => {
      const wanted = event.target.checked;
      // Drawn again afterwards, so a change that failed goes back to what the list says.
      void act(() => setSwitch(wanted));
    },
  });
  return card(
    'Checking',
    { id: 'checking' },
    h('label', { class: 'switch' }, h('span', {}, 'Check Codes at Every Launch'), input, h('span', { class: 'track', 'aria-hidden': 'true' })),
    h(
      'div',
      { class: 'hint', id: 'check-at-launch-hint' },
      h('p', {}, h('strong', {}, 'On: '), 'every launch checks. A removed code or a signed-out device loses Pro, and apps that can’t check keep Pro for 14 days, never past a code’s expiry.'),
      h('p', {}, h('strong', {}, 'Off: '), 'apps stop checking codes at launch and keep their last answer (an expiry still ends a code). They read the list once a day only to see this switch, and send the Pro server nothing.'),
    ),
  );
}

function list() {
  const { repository } = app.repo;
  const at = `https://github.com/${repository}/blob/${app.config.branch}/${app.config.path}`;
  return card(
    'The Signed List',
    { id: 'list' },
    app.list?.format === LIST_FORMAT && notice('warn', h('p', { id: 'format-note' }, 'This list is in v0.1.0’s format. Your next change publishes it in format 2, with expiry dates and device limits; apps of v0.1.0 can’t read format 2 and ask their users to update Jellyfesh.')),
    h(
      'dl',
      { class: 'facts' },
      fact('Repository', repository),
      fact('Branch', app.config.branch),
      fact('File', app.config.path),
      fact('Version', app.list ? `${number(app.list.version)}, format ${app.list.format}` : 'No list yet: the first change makes it'),
      app.list && fact('Published', formatTime(app.list.updated_ms)),
      fact('Signing Key', h('span', {}, `Key ${app.key.keyId}, `, h('code', { class: 'hash' }, app.key.publicText.split(':')[1])), 'whole'),
    ),
    app.list && h('p', { class: 'hint' }, outsideLink('See the file on GitHub', at), '. Everyone can read it: it holds fingerprints of the codes, and your notes and the codes only sealed.'),
  );
}

function token() {
  const remembered = app.remembered();
  return card(
    'This Page',
    { id: 'this-page' },
    h('p', {}, remembered ? 'Your GitHub token is remembered on this device, encrypted with your signing key: it opens only when you enter that key.' : 'Your GitHub token stays in this tab’s memory. To keep it for the next visit, sign in again with Remember the Token on This Device.'),
    h('p', { class: 'hint' }, 'The signing key is never stored: it stays in this tab’s memory until you sign out or close it.'),
    h('div', { class: 'actions' }, remembered && button('Forget Token', { id: 'forget-token', onclick: () => app.forgetToken() }), button('Sign Out', { icon: 'out', id: 'sign-out', onclick: () => app.signOut() })),
  );
}

export const settings = {
  title: 'Settings',
  load() {},
  view() {
    return [pageHead('Settings', { line: 'How the codes are checked, and where they are kept' }), columnsOf([checking(), list()], [token()]), h('p', { class: 'hint under' }, 'The owner’s guide is in the repository: docs/github.md. ', outsideLink('Open It on GitHub', `https://github.com/${app.repo.repository}/blob/${app.repo.defaultBranch ?? 'main'}/docs/github.md`))];
  },
};

