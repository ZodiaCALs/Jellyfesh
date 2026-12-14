// Jellyfesh v0.1.0 "Overture" promo, part 2: sources. Add a Source, search by source and
// accounts; Sign In with QR Code beside Jellyfin's Quick Connect code; API keys for Navidrome;
// the unofficial plugins behind Allow Unofficial Plugins; downloads your way, in Jellyfesh Web
// too; and faster pages, covers, search and sources.
(() => {
  'use strict';
  const { E, seg, clamp, lerp, el, $, $$, show, setStyle, setText, toggle, esc, icon, track, fadeIn, fadeOut, during, appear } = K;
  const O = K.O;
  const album = K.album;

  // ===== 6. Sources (bars 20–23): Add a Source, search by source, accounts =====
  K.define('sources', (node, S, End, at) => {
    const theme = 'northern-arcade';
    const hl = K.headline(node, { text: 'All your sources. One place.', dark: false, size: 128, y: 96 });
    const caps = K.captions(
      node,
      [
        [at(0.7), at(4), 'Your servers, your services and your own folders.'],
        [at(4), at(8), 'One search, with a tab for each source.'],
        [at(8), End - 0.1, 'Several accounts on each source.'],
      ],
      { dark: false, y: 250, size: 44 },
    );
    // Add a Source (Sources page): each service in words, under a plain glyph (no logos).
    const presets = [
      ['Jellyfin', 'Your Jellyfin server'],
      ['Navidrome', 'Your Navidrome server'],
      ['Subsonic', 'Airsonic, Gonic and other Subsonic servers'],
      ['QQ Music', 'Your QQ Music account'],
      ['NetEase Cloud Music', 'Your NetEase Cloud Music account'],
      ['Spotify', 'Your Spotify devices'],
    ];
    const add = el(`<div class="panel light" style="left:560px;top:378px;width:800px;height:552px;${K.themeVars(theme, 'light')}"><div class="field"></div><div class="panel-page">
      <h2 class="section" style="font-size:24px;margin:0 0 14px">Add a Source</h2>
      <div class="presets">${presets.map(([n, d]) => `<div class="preset"><span class="pglyph">${icon('sources', 22)}</span><span class="ptext"><span class="pname">${esc(n)}</span><span class="pdesc">${esc(d)}</span></span><span class="pgo">${icon('forward', 18)}</span></div>`).join('')}</div>
    </div></div>`);
    node.appendChild(add);
    const presetRows = $$(add, '.preset');
    // Search (SearchView.svelte): All, Library and a tab for each source.
    const Q = O.search;
    const tabs = ['All', 'Library', 'Navidrome', 'Jellyfin'];
    const search = el(`<div class="panel light" style="left:340px;top:330px;width:1240px;height:660px;${K.themeVars(theme, 'light')}"><div class="field"></div><div class="panel-page">
      <div class="search-field">${icon('search', 22)}<span>${esc(Q.query)}</span></div>
      <div class="ptabs">${tabs.map((n) => `<span data-tab="${n}">${n}</span>`).join('')}<i class="ptab-chip"></i></div>
      <div class="kind-head"><h2 class="section">Songs</h2><span class="see-all">Show More</span></div>
      <div class="rows surface-mist">${Q.songs.map(([title, id, len], i) => K.songRow({ id, title, len, liked: i === 0 })).join('')}</div>
      <div class="kind-head" style="margin-top:22px"><h2 class="section">Albums</h2><span class="see-all">Show More</span></div>
      <div class="grid6">${[...Q.albums, 'citrus-hour', 'fernlight'].map((id) => K.card(id)).join('')}</div>
    </div></div>`);
    node.appendChild(search);
    const tabNodes = $$(search, '[data-tab]');
    const chip = $(search, '.ptab-chip');
    const results = $$(search, '.item-row, .card');
    // A source's page with Accounts open (SourcePage.svelte, ADR-0029).
    const acc = el(`<div class="panel light" style="left:470px;top:372px;width:980px;height:470px;${K.themeVars('slow-orbit', 'light')}"><div class="field"></div><div class="panel-page">
      <header class="src-head"><div><h1 class="page-title" style="margin:0">Navidrome</h1><p class="src-sub">Signed in as ${esc(O.navidrome.account)}</p></div><div class="pills">${K.btn('Accounts', { glyph: 'artist', id: 'acc' })}${K.btn('Browse', { glyph: 'folder' })}</div></header>
      <section class="shelf"><div class="shelf-head"><h2 class="section">Recently Added</h2></div><div class="row-shelf">${O.discover.recentlyAdded.slice(0, 5).map((id) => K.card(id)).join('')}</div></section>
      <div class="menu3"><div class="mi on"><span class="tick">${icon('check', 16)}</span>${esc(O.navidrome.account)}</div><div class="mi"><span class="tick"></span>${esc(O.navidrome.other)}</div><div class="sep"></div><div class="mi"><span class="tick"></span>Add Account…</div><div class="mi"><span class="tick">${icon('signout', 16)}</span>Sign Out</div></div>
    </div></div>`);
    node.appendChild(acc);
    const accBtn = $(acc, '[data-btn="acc"]');
    const menu = $(acc, '.menu3');
    const fine = K.footnote(node, 'Service plugins for QQ Music, Spotify and NetEase Cloud Music are in beta and need your own account; some need your own key.', { dark: false });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      caps(t);
      // Add a Source.
      const aOut = E.inout(seg(t, at(3.6), at(4.05)));
      K.float(add, t, at(0.5), { dy: 90, tilt: 14, scale: 1.12, drift: 6 });
      if (aOut > 0) setStyle(add, 'opacity', (1 - aOut).toFixed(3));
      show(add, t > at(0.45) && aOut < 1);
      presetRows.forEach((r, i) => appear(r, E.fluid(seg(t, at(0.9) + i * 0.08, at(1.4) + i * 0.08)), { dy: 12, s0: 1 }));
      // Search: the All tab, then a source's tab.
      const sOut = E.inout(seg(t, at(7.6), at(8.05)));
      K.float(search, t, at(4), { dy: 70, tilt: 10, drift: 6 });
      if (sOut > 0) setStyle(search, 'opacity', (1 - sOut).toFixed(3));
      show(search, t > at(3.95) && sOut < 1);
      const tabP = E.inout(seg(t, at(5.6), at(6.0)));
      const pos = (n) => [tabNodes[n].offsetLeft, tabNodes[n].offsetWidth];
      const [x0, w0] = pos(0);
      const [x1, w1] = pos(2);
      setStyle(chip, 'left', `${lerp(x0, x1, tabP).toFixed(1)}px`);
      setStyle(chip, 'width', `${lerp(w0, w1, tabP).toFixed(1)}px`);
      tabNodes.forEach((n, i) => toggle(n, 'on', i === (tabP < 0.5 ? 0 : 2)));
      results.forEach((r, i) => appear(r, E.fluid(seg(t, at(4.5) + i * 0.05, at(5) + i * 0.05)) * (1 - 0.6 * during(t, at(5.6), at(6.3), 0.15, 0.3)), { dy: 10, s0: 1 }));
      // Accounts.
      K.float(acc, t, at(8), { dy: 70, tilt: 10, scale: 1.14, drift: 6 });
      K.press(accBtn, t, at(9));
      toggle(accBtn, 'lit', t >= at(9.1));
      const mp = E.fluid(seg(t, at(9.2), at(9.7)));
      show(menu, mp > 0.001);
      setStyle(menu, 'opacity', mp.toFixed(3));
      setStyle(menu, 'transform', `translate3d(0, ${((1 - mp) * -10).toFixed(1)}px, 0) scale(${lerp(0.96, 1, mp).toFixed(4)})`);
      fine(t, at(1), End);
    };
  });

  // ===== 7. Sign In with QR Code (bars 23–26) =====
  K.define('qr', (node, S, End, at) => {
    const theme = 'northern-arcade';
    const hl = K.headline(node, { eyebrow: 'New', text: 'Sign in from your phone.', sub: 'A QR code beside Jellyfin’s Quick Connect code.', dark: false, size: 150, subSize: 52, y: 300 });
    // Sign In to Jellyfin (SignInSheet.svelte), the ShowCode step with its page as a QR code.
    const J = O.jellyfin;
    const body = `<div class="signin">
      <div class="step code-step"><p class="code">${esc(J.code)}</p><p class="hint">In Jellyfin, open your profile, choose Quick Connect and enter this code.</p>
      <svg class="qr" viewBox="0 0 1 1"></svg><div class="scan"></div>
      <p class="hint">Scan with your phone, sign in to Jellyfin there, then approve.</p>
      <p class="hint">Your phone must reach Jellyfin at the same address as this device.</p>
      <p class="muted waiting"><span class="ring"></span>Waiting for approval…</p></div>
      <div class="step done-step" style="display:none"><p class="done">${icon('check', 28)}Signed in as ${esc(J.account)}.</p>${K.btn('Done', { kind: 'primary' })}</div></div>`;
    const sheetBox = el(`<div class="abs sheet-float" style="left:1020px;top:236px;${K.themeVars(theme, 'light')}">${K.sheet('Sign In to Jellyfin', body, { width: 460 })}</div>`);
    node.appendChild(sheetBox);
    const qr = $(sheetBox, '.qr');
    const scan = $(sheetBox, '.scan');
    const codeStep = $(sheetBox, '.code-step');
    const doneStep = $(sheetBox, '.done-step');
    const ring = $(sheetBox, '.ring');
    K.prepare.push(async () => {
      const q = await (await fetch('../assets/qr/quick-connect.json')).json();
      qr.setAttribute('viewBox', `-4 -4 ${q.size + 8} ${q.size + 8}`);
      qr.innerHTML = `<rect x="-4" y="-4" width="${q.size + 8}" height="${q.size + 8}" fill="#fff"/><path d="${q.path}" fill="#000"/>`;
    });
    const steps = el(`<div class="hl-box on-light big-steps" style="top:300px;left:150px;width:800px;text-align:left">
      <div class="hl-eyebrow" style="justify-content:flex-start;margin-bottom:30px"><span class="reveal"><span class="grad-light">Sign In with QR Code</span></span></div>
      <div class="hl" style="font-size:150px">${K.words('Scan.')}</div><div class="hl" style="font-size:150px">${K.words('Sign in.')}</div><div class="hl" style="font-size:150px">${K.words('Approve.', 'grad-light')}</div></div>`);
    node.appendChild(steps);
    const stepLines = $$(steps, '.hl');
    const stepEyebrow = $(steps, '.hl-eyebrow');
    const fine = K.footnote(node, 'Your phone must reach the server at the same address as this device. The code still works in any Jellyfin app.', { dark: false });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const hOut = E.inout(seg(t, at(3.0), at(3.6)));
      setStyle(hl, 'opacity', (1 - hOut).toFixed(3));
      setStyle(hl, 'transform', `translate3d(0, ${(-50 * hOut).toFixed(1)}px, 0) scale(${(1 - 0.04 * hOut).toFixed(4)})`);
      show(hl, hOut < 1);
      K.float(sheetBox, t, at(3.4), { dy: 100, tilt: 14, scale: 1.22, rotY: -10, drift: 5 });
      K.riseWords(stepEyebrow, t, at(3.8), 0.05, 0.7);
      // The scan: a band of light down the code.
      const sp = seg(t, at(4.4), at(6));
      show(scan, sp > 0 && sp < 1);
      setStyle(scan, 'transform', `translate3d(0, ${(E.inout(sp) * 196).toFixed(1)}px, 0)`);
      setStyle(scan, 'opacity', Math.sin(Math.PI * sp).toFixed(3));
      setStyle(ring, 'transform', `rotate(${((t - S) * 300) % 360}deg)`);
      stepLines.forEach((l, i) => K.riseWords(l, t, at(5 + i), 0.05, 0.7));
      show(steps, t > at(3.75));
      // Approved: the sheet's last step.
      const done = E.inout(seg(t, at(8), at(8.4)));
      // The code step keeps its place, so the sheet keeps its size under the approved state.
      setStyle(codeStep, 'opacity', (1 - done).toFixed(3));
      setStyle(doneStep, 'opacity', done.toFixed(3));
      show(doneStep, done > 0);
      fine(t, at(4.4), End);
    };
  });

  // ===== 8. API keys for Navidrome (bars 26–28) =====
  K.define('apiKeys', (node, S, End, at) => {
    const theme = 'glass-kites';
    const hl = K.headline(node, { text: 'API keys for Navidrome.', dark: false, size: 128, y: 96 });
    const caps = K.captions(
      node,
      [
        [at(0.7), at(4), 'Sign in without your password.'],
        [at(4), End - 0.1, 'And if a key is refused, it says why.'],
      ],
      { dark: false, y: 250, size: 44 },
    );
    const N = O.navidrome;
    const body = `<div class="signin">
      <div class="step choose-step"><p class="server">${icon('globe', 18)}<span>${esc(N.server)}</span><span class="link-btn">Change</span></p>
        <div class="kinds"><span class="kind" data-kind="key">${icon('key')}Enter API Key</span><span class="kind">${icon('artist')}Sign In</span></div></div>
      <div class="step field-step" style="display:none"><div class="sfield"><label>API Key</label><span class="input">${'•'.repeat(24)}</span><p class="help">In Navidrome, open Players &amp; API keys, choose or create a player and generate an API key for it.</p></div>
        <p class="error">The server did not accept this API key. Check that you copied all of it and that it was not revoked; you can make a new one in the server’s settings.</p>
        ${K.btn('Sign In', { kind: 'primary', id: 'signin' })}</div></div>`;
    const sheetBox = el(`<div class="abs sheet-float top" style="left:700px;top:350px;${K.themeVars(theme, 'light')}">${K.sheet('Sign In to Navidrome', body, { width: 520 })}</div>`);
    node.appendChild(sheetBox);
    const choose = $(sheetBox, '.choose-step');
    const fields = $(sheetBox, '.field-step');
    const keyKind = $(sheetBox, '[data-kind="key"]');
    const signBtn = $(sheetBox, '[data-btn="signin"]');
    const error = $(sheetBox, '.error');
    const dots = $(sheetBox, '.input');
    const fine = K.footnote(node, 'For Navidrome and other servers that offer OpenSubsonic API keys; Sign In with a password stays beside it.', { dark: false });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      caps(t);
      K.float(sheetBox, t, at(0.4), { dy: 90, tilt: 12, scale: 1.3, drift: 5 });
      K.press(keyKind, t, at(1.9));
      const f = E.inout(seg(t, at(2.15), at(2.5)));
      setStyle(choose, 'opacity', (1 - f).toFixed(3));
      show(choose, f < 1);
      setStyle(fields, 'opacity', f.toFixed(3));
      show(fields, f > 0);
      // The key arrives as dots, pasted.
      const n = Math.round(24 * E.out(seg(t, at(2.6), at(3.1))));
      setText(dots, '•'.repeat(n));
      K.press(signBtn, t, at(3.6));
      const er = E.fluid(seg(t, at(4), at(4.45)));
      show(error, er > 0.001);
      setStyle(error, 'opacity', er.toFixed(3));
      setStyle(error, 'transform', `translate3d(${(Math.sin(seg(t, at(4), at(4.5)) * Math.PI * 4) * 5 * (1 - seg(t, at(4), at(4.5)))).toFixed(1)}px, 0, 0)`);
      fine(t, at(1), End);
    };
  });

  // ===== 9. Unofficial plugins (bars 28–31): one switch, one warning =====
  K.define('unofficial', (node, S, End, at) => {
    const theme = 'night-ferry';
    const hl = K.headline(node, { text: 'Unofficial plugins.', sub: 'One switch. One warning.', dark: true, size: 160, subSize: 60, y: 300 });
    const caps = K.captions(
      node,
      [
        [at(3.5), at(8), 'One switch. One warning.'],
        [at(8.1), End - 0.1, 'NetEase Cloud Music and QQ Music, off until you allow them.'],
      ],
      { dark: true, y: 236, size: 46 },
    );
    const plugin = (name, maker) => `<div class="src-card"><div class="top"><div class="name"><h2>${esc(name)}</h2><span class="ubadge">Community · unofficial</span></div>${K.sw(false)}</div>
      <p class="desc">Unofficial community plugin, not made or endorsed by ${esc(maker)} or Jellyfesh. Plays only what your account may play. Not yet tested against the live service.</p>
      <p class="facts">Version 0.1.4</p><p class="status off-note">Unofficial plugins are turned off.</p><p class="status on-note">Not signed in</p>
      <div class="actions">${K.btn('Sign In', { kind: 'primary' })}${K.btn('Settings', { glyph: 'settings' })}</div></div>`;
    const panel = el(`<div class="panel dark" style="left:370px;top:362px;width:1180px;height:540px;${K.themeVars(theme, 'dark')}"><div class="field"></div><div class="panel-page">
      <p class="crumbs2">Settings › Sources</p>
      <section class="sgroup community2"><h2 class="sgtitle">Unofficial Plugins</h2><p class="snote">Official sources are signed by Jellyfesh. Unofficial plugins use services without their permission and are off unless you allow them.</p>
        ${K.row('Allow Unofficial Plugins', null, K.sw(false, 'allow'), { cls: 'strong' })}</section>
      <div class="src-cards">${plugin('NetEase Cloud Music (Unofficial)', 'NetEase')}${plugin('QQ Music (Unofficial)', 'Tencent')}</div>
    </div></div>`);
    node.appendChild(panel);
    const allow = $(panel, '[data-sw="allow"]');
    const cards = $$(panel, '.src-card');
    // Allow Unofficial Plugins? (SourcesSettings.svelte): the one warning, in the apps' words.
    const warn = el(`<div class="abs" style="inset:0;${K.themeVars(theme, 'dark')}"><div class="scrim2"></div><div class="abs sheet-float" style="left:270px;top:22px">${K.sheet(
      'Allow Unofficial Plugins?',
      `<p class="lead">This turns on every unofficial plugin, those that come with Jellyfesh and any you install from a file.</p>
      <ul class="disclosure"><li>They may break the terms of the service they connect to.</li><li>They may stop working at any time.</li><li>Use them for personal use only.</li><li>Downloading from them breaks the service’s terms. Download only songs your account can already play, and keep them for yourself.</li><li>Plugins you install from files are not made or checked by Jellyfesh.</li></ul>
      <div class="sheet-actions">${K.btn('Cancel')}${K.btn('I Understand, Allow', { kind: 'primary', id: 'ok' })}</div>`,
      { width: 640 },
    )}</div></div>`);
    panel.appendChild(warn);
    const warnSheet = $(warn, '.sheet-float');
    const scrim = $(warn, '.scrim2');
    const ok = $(warn, '[data-btn="ok"]');
    const bullets = $$(warn, '.disclosure li');
    const fine = K.footnote(node, 'In the direct downloads, not the app-store versions. They use the services’ private web interfaces and may break their terms.', { dark: true });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const lp = K.lift(hl, t, at(2.6), at(3.5), -215, 0.6);
      setStyle($(hl, '.hl-sub'), 'opacity', (1 - clamp(lp * 2.5)).toFixed(3));
      caps(t);
      K.float(panel, t, at(3.3), { dy: 110, tilt: 14, scale: 1.12, drift: 5 });
      K.press(allow, t, at(4.6), 0.08);
      // The warning, then the switch on.
      const w = E.fluid(seg(t, at(4.9), at(5.4))) * (1 - E.inout(seg(t, at(7.6), at(7.95))));
      show(warn, w > 0.001);
      setStyle(scrim, 'opacity', w.toFixed(3));
      setStyle(warnSheet, 'opacity', w.toFixed(3));
      setStyle(warnSheet, 'transform', `scale(${lerp(0.96, 1, w).toFixed(4)})`);
      bullets.forEach((b, i) => setStyle(b, 'opacity', E.fluid(seg(t, at(5.2) + i * 0.1, at(5.6) + i * 0.1)).toFixed(3)));
      K.press(ok, t, at(7.3));
      const on = t >= at(7.9);
      toggle(allow, 'on', on);
      cards.forEach((c, i) => {
        const cOn = t >= at(8.2) + i * 0.15;
        toggle(c, 'on', cOn);
        toggle($(c, '.sw'), 'on', cOn);
      });
      fine(t, at(8.4), End);
    };
  });

  // ===== 10. Downloads your way (bars 31–36): File Names, Tags, Lyrics and Cover Files, the web =====
  K.define('downloads', (node, S, End, at) => {
    const theme = 'low-tide';
    const D = O.download;
    const A = album(D.album);
    const hl = K.headline(node, { eyebrow: 'New', text: 'Downloads, your way.', sub: 'Named, tagged and filed as you like.', dark: false, size: 160, subSize: 54, y: 300 });
    const caps = K.captions(
      node,
      [
        [at(4.1), at(8), 'File names, part by part.'],
        [at(8), at(12), 'Choose the tags written.'],
        [at(12), at(16), 'Synced lyrics and the cover, beside each song.'],
        [at(16), End - 0.1, 'And now in Jellyfesh Web.'],
      ],
      { dark: false, y: 212, size: 46 },
    );
    // Settings › Downloads (Settings.svelte and NamePicker.svelte), as one page the camera scrolls.
    const FIELDS = ['Artist', 'Album Artist', 'Album', 'Title', 'Track Number', 'Disc Number', 'Year', 'Source'];
    const MARKS = [['/', 'Folder'], ['␣', 'Space'], ['-', 'Dash'], ['.', 'Dot']];
    const TAGS = ['Title', 'Artist', 'Album', 'Album Artist', 'Track Number', 'Disc Number', 'Year', 'Genre', 'Cover', 'Lyrics'];
    // The default template, a chip at a time: {album_artist}/{album}/{track} {title}.
    const CHIPS = [['field', 'Album Artist'], ['mark', '/'], ['field', 'Album'], ['mark', '/'], ['field', 'Track Number'], ['mark', '␣'], ['field', 'Title']];
    const PREVIEWS = [
      `${A.artist}.${D.format}`,
      `${A.artist}/${A.title}.${D.format}`,
      `${A.artist}/${A.title}/${D.track}.${D.format}`,
      `${A.artist}/${A.title}/${D.track} ${D.title}.${D.format}`,
    ];
    const page = el(`<div class="settings-page" style="${K.themeVars(theme, 'light')}">
      ${K.group('File Names', `<div class="picker"><div class="chips">${CHIPS.map(([k, s]) => `<span class="chip c${k}">${esc(s)}</span>`).join('')}<div class="chip-menu"><div class="mi">Move Left</div><div class="mi">Move Right</div><div class="mi">Remove</div></div></div>
        <div class="add"><span class="add-label">Add</span>${FIELDS.map((f) => `<span class="add-part" data-add="${esc(f)}">${esc(f)}</span>`).join('')}${MARKS.map(([s, n]) => `<span class="add-part amark" data-add="${esc(s)}"><span class="symbol">${esc(s)}</span>${n}</span>`).join('')}</div>
        <p class="preview"></p><p class="issue">Without the title, songs may get the same name.</p>
        <div class="pills">${K.btn('Edit as Text')}</div></div>`, { note: 'The parts of each file’s name, in order. A / starts a folder.', id: 'names' })}
      ${K.group('Tags', `${K.row('Add Missing Tags', 'Original files are kept as they are unless this is on.', K.sw(false, 'missing'))}<div class="tags2"><p class="shelp">Converted files get the checked tags. Original files get the ones they lack when Add Missing Tags is on.</p><div class="checks">${TAGS.map((n) => K.cb(true, n, n)).join('')}</div></div>`, { id: 'tags' })}
      ${K.group('Lyrics and Cover Files', `${K.row('Save .lrc Files', 'Synced lyrics in an .lrc file beside each song.', K.sw(false, 'lrc'))}${K.row('Save Cover Image', 'A cover image in each album’s folder, or one named after the song when albums share a folder.', K.sw(false, 'coverimg'))}`, { id: 'files' })}
    </div>`);
    const pageBox = el('<div class="abs" style="left:0;top:0;transform-origin:0 0"></div>');
    pageBox.appendChild(page);
    // The page scrolls under the headline: a mask clears the top of the frame.
    const pageMask = el('<div class="abs page-mask" style="inset:0"></div>');
    pageMask.appendChild(pageBox);
    node.appendChild(pageMask);
    const chips = $$(page, '.chip');
    const chipMenu = $(page, '.chip-menu');
    const preview = $(page, '.preview');
    const issue = $(page, '.issue');
    const addBtn = (s) => $(page, `[data-add="${s}"]`);
    const checks = $$(page, '.cb');
    const tagsBox = $(page, '.tags2');
    const groups = $$(page, '.sgroup');
    // What lands on disk: the folders the name makes, the song, its lyrics and the cover.
    const files = el(`<div class="files-card" style="left:1190px;top:400px">
      <p class="crumb">${icon('folder', 20)}<span>${esc(A.artist)}</span>${icon('forward', 16)}<span>${esc(A.title)}</span></p>
      <div class="frow"><span class="fthumb"><img src="${K.cover(D.album)}" alt=""></span><span>cover.jpg</span></div>
      <div class="frow"><span class="fglyph">${icon('note', 22)}</span><span>${D.track} ${esc(D.title)}.${D.format}</span></div>
      <div class="frow"><span class="fglyph">${icon('lyrics', 22)}</span><span>${D.track} ${esc(D.title)}.lrc</span></div>
      <div class="frow dim"><span class="fglyph">${icon('note', 22)}</span><span>04 Undertow Letters.${D.format}</span></div>
      <div class="frow dim"><span class="fglyph">${icon('lyrics', 22)}</span><span>04 Undertow Letters.lrc</span></div></div>`);
    node.appendChild(files);
    const frows = $$(files, '.frow, .crumb');
    // Jellyfesh Web: Settings › Downloads › Folder, with Choose Folder… (Chrome and Edge on a computer).
    const webPage = `<h1 class="page-title">Settings</h1>${K.settingsTabs('Downloads')}${K.group(
      'Folder',
      `<div class="srow"><span class="stext"><span class="slabel folder-name">Your browser’s downloads</span><span class="shelp folder-help">Songs are saved in your browser’s downloads, without folders. Choose a folder to keep them in the folders their names make.</span></span><span class="pills folder-btns">${K.btn('Choose Folder…', { kind: 'quiet', id: 'choose' })}</span></div>`,
    )}${K.group('File Names', `<div class="chips small">${CHIPS.map(([k, s]) => `<span class="chip c${k}">${esc(s)}</span>`).join('')}</div><p class="preview">Preview: ${esc(PREVIEWS[3])}</p>`, { note: 'The parts of each file’s name, in order. A / starts a folder.' })}${K.group(
      'Tags',
      `${K.row('Add Missing Tags', 'Original files are kept as they are unless this is on.', K.sw(true))}<div class="tags2"><p class="shelp">Jellyfesh Web saves original files: they get the checked tags they lack when Add Missing Tags is on.</p><div class="checks">${TAGS.map((n) => K.cb(n !== 'Genre', n)).join('')}</div></div>`,
    )}${K.group('Lyrics and Cover Files', `${K.row('Save .lrc Files', 'Synced lyrics in an .lrc file beside each song.', K.sw(true))}${K.row('Save Cover Image', 'A cover image in each album’s folder, or one named after the song when albums share a folder.', K.sw(true))}`)}`;
    const web = K.libraryWindow({ theme: 'glass-kites', active: 'settings', page: webPage, web: true, cls: 'settings-win' });
    const webBox = el('<div class="abs" style="left:0;top:0"></div>');
    webBox.appendChild(web);
    const webLabel = el('<div class="win-label on-light">Jellyfesh Web</div>');
    webBox.appendChild(webLabel);
    node.appendChild(webBox);
    const choose = $(web, '[data-btn="choose"]');
    const folderName = $(web, '.folder-name');
    const folderHelp = $(web, '.folder-help');
    const folderBtns = $(web, '.folder-btns');
    const fine = K.footnote(node, 'Downloads come from sources that allow them. In Jellyfesh Web, Choose Folder… needs Chrome or Edge on a computer.', { dark: false });
    // The camera over the page: each group in turn, at 1.45 times.
    const SC = 1.45;
    // [shift left, group, scale]
    const camTrack = track([
      [at(3.4), [0, 0, SC]],
      [at(7.7), [0, 0, SC], E.inout],
      [at(8.3), [0, 1, SC], E.inout],
      [at(11.7), [0, 1, SC], E.inout],
      [at(12.4), [-1, 2, 1.12], E.inout],
      [at(20), [-1, 2, 1.12]],
    ]);
    let tops = null;
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const lp = K.lift(hl, t, at(3.0), at(3.9), -248, 0.55);
      $$(hl, '.hl-sub, .hl-eyebrow').forEach((n) => setStyle(n, 'opacity', (1 - clamp(lp * 2.2)).toFixed(3)));
      caps(t);
      if (!tops) tops = groups.map((g) => [g.offsetTop, g.offsetHeight]);
      // The page: in from below, then scrolled group by group; left for the files at bar 4.
      const inP = E.expo(seg(t, at(3.4), at(4.6)));
      const [shift, gi, sc] = camTrack(t);
      const gFloat = clamp(gi, 0, 2);
      const i0 = Math.floor(gFloat);
      const i1 = Math.min(2, i0 + 1);
      const f = gFloat - i0;
      const centre = lerp(tops[i0][0] + tops[i0][1] / 2, tops[i1][0] + tops[i1][1] / 2, f);
      const pw = 880;
      const px = 960 - (pw / 2) * sc + shift * 420;
      const py = 640 - centre * sc + (1 - inP) * 160;
      const webIn = E.inout(seg(t, at(15.6), at(16.1)));
      show(pageBox, t > at(3.35) && webIn < 1);
      setStyle(pageBox, 'opacity', (E.fluid(seg(t, at(3.4), at(4.1))) * (1 - webIn)).toFixed(3));
      setStyle(pageBox, 'transform', `translate3d(${px.toFixed(1)}px, ${py.toFixed(1)}px, 0) perspective(2400px) rotateX(${((1 - inP) * 12).toFixed(2)}deg) scale(${sc.toFixed(4)})`);
      groups.forEach((g, i) => setStyle(g, 'opacity', (0.35 + 0.65 * clamp(1 - Math.abs(gFloat - i) * 1.6)).toFixed(3)));
      // File Names: the parts, two by two, and the preview with them.
      const steps = [at(4.5), at(5.3), at(6.1), at(6.9)];
      const shown = [1, 3, 5, 7];
      let k = -1;
      steps.forEach((s, i) => {
        if (t >= s) k = i;
      });
      chips.forEach((c, i) => {
        const step = shown.findIndex((n) => i < n);
        const p = E.spring(seg(t, steps[step] + (i % 2) * 0.12, steps[step] + (i % 2) * 0.12 + 0.4));
        appear(c, p, { dy: 0, s0: 0.6 });
      });
      setText(preview, k >= 0 ? `Preview: ${PREVIEWS[k]}` : '');
      setStyle(issue, 'opacity', k >= 0 && k < 3 ? '1' : '0');
      // Each part's button flashes as it adds the part.
      for (const [s, name] of [[0, 'Album Artist'], [1, '/'], [1, 'Album'], [2, '/'], [2, 'Track Number'], [3, '␣'], [3, 'Title']]) K.press(addBtn(name), t, steps[s], 0.08);
      const cm = during(t, at(7.4), at(8.4), 0.25, 0.3);
      show(chipMenu, cm > 0.001);
      setStyle(chipMenu, 'opacity', cm.toFixed(3));
      toggle(chips[4], 'menu-open', cm > 0.3);
      // Tags: Add Missing Tags on, the boxes wake, Genre unchecked.
      const missing = t >= at(9.0);
      K.setSwitch(page, 'missing', missing);
      toggle(tagsBox, 'off', !missing);
      checks.forEach((c, i) => {
        const p = E.fluid(seg(t, at(9.2) + i * 0.05, at(9.6) + i * 0.05));
        setStyle(c, 'opacity', lerp(0.45, 1, p).toFixed(3));
      });
      K.press($(page, '[data-cb="Genre"]'), t, at(10.6), 0.1);
      K.setCheck(page, 'Genre', t < at(10.7));
      // Lyrics and Cover Files, then what they save.
      K.setSwitch(page, 'lrc', t >= at(12.8));
      K.setSwitch(page, 'coverimg', t >= at(13.4));
      const fp = K.float(files, t, at(13.8), { dy: 60, tilt: 0, rotY: -18, scale: 1.12, drift: 6 });
      setStyle(files, 'opacity', (E.fluid(seg(t, at(13.8), at(14.3))) * (1 - webIn)).toFixed(3));
      show(files, t > at(13.75) && webIn < 1);
      frows.forEach((r, i) => setStyle(r, 'opacity', E.fluid(seg(t, at(14.1) + i * 0.1, at(14.5) + i * 0.1)).toFixed(3)));
      void fp;
      // Jellyfesh Web.
      const wp = E.expo(seg(t, at(15.9), at(17.1)));
      show(webBox, t > at(15.85));
      setStyle(webBox, 'opacity', E.fluid(seg(t, at(15.9), at(16.5))).toFixed(3));
      setStyle(webBox, 'transform', `translate3d(${960 - 800 * 0.66}px, ${(300 + (1 - wp) * 120).toFixed(1)}px, 0) perspective(2400px) rotateX(${((1 - wp) * 12).toFixed(2)}deg) scale(0.66)`);
      K.press(choose, t, at(17.6));
      const chosen = t >= at(17.85);
      setText(folderName, chosen ? 'Music' : 'Your browser’s downloads');
      setText(folderHelp, chosen ? 'Songs are saved in this folder, in the folders their names make.' : 'Songs are saved in your browser’s downloads, without folders. Choose a folder to keep them in the folders their names make.');
      if (chosen !== (folderBtns.dataset.chosen === '1')) {
        folderBtns.innerHTML = chosen ? `${K.btn('Change…', { kind: 'quiet' })}${K.btn('Use Browser Downloads')}` : K.btn('Choose Folder…', { kind: 'quiet', id: 'choose' });
        folderBtns.dataset.chosen = chosen ? '1' : '0';
      }
      fine(t, at(16.3), End);
    };
  });

  // ===== 11. Faster (bars 36–39) =====
  K.define('faster', (node, S, End, at) => {
    const hl = K.headline(node, { text: 'Faster.', sub: 'Pages, covers, search and sources.', dark: true, size: 270, subSize: 58, y: 300, grad: true });
    const STATS = [
      ['0.15–3 ms', 'A page of Songs, read from an index', 'was 6–140 ms'],
      ['1–4 ms', 'A source’s first call after a launch', 'was 0.13–0.6 s'],
      ['255 ms', 'To a search’s first songs', 'was 717 ms'],
      ['0.9 ms', 'A Discover page visited again', 'was 1.07 s'],
    ];
    const grid = el(`<div class="stats">${STATS.map(([n, what, was]) => `<div class="stat"><div class="num grad-dark">${esc(n)}</div><div class="what">${esc(what)}</div><div class="was">${esc(was)}</div></div>`).join('')}</div>`);
    node.appendChild(grid);
    const stats = $$(grid, '.stat');
    const covers = el(`<div class="hl-box on-dark" style="top:880px;left:110px;width:1700px"><div class="hl" style="font-size:52px;letter-spacing:-0.025em">${K.words('And covers never hold up a page.')}</div></div>`);
    node.appendChild(covers);
    const fine = K.footnote(node, 'Measured in Jellyfesh’s tests on a synthetic library of 50,000 tracks and local mock servers in a cloud container, not on real libraries or services.', { dark: true });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const lp = K.lift(hl, t, at(3.1), at(4.0), -238, 0.42);
      setStyle($(hl, '.hl-sub'), 'opacity', (1 - clamp(lp * 2.4)).toFixed(3));
      stats.forEach((s, i) => {
        const a = at(4 + i);
        const p = E.expo(seg(t, a, a + 0.9));
        show(s, t > a - 0.02);
        setStyle(s, 'opacity', E.fluid(seg(t, a, a + 0.5)).toFixed(3));
        setStyle(s, 'transform', `translate3d(0, ${((1 - p) * 40).toFixed(1)}px, 0) scale(${lerp(0.94, 1, p).toFixed(4)})`);
        setStyle(s, 'filter', `blur(${((1 - E.fluid(seg(t, a, a + 0.45))) * 10).toFixed(2)}px)`);
      });
      K.riseWords(covers, t, at(8.6), 0.05, 0.7);
      show(covers, t > at(8.5));
      fine(t, at(4.6), End);
    };
  });
})();
