// Jellyfesh v0.1.1 "Refrain" promo, part 8: five apps and settling in (bars 70–74); every feature
// without a scene of its own, as notes on a staff of five ribbons (74–80); and the end (80–87),
// where the ribbons become the five tentacles of the app's icon.
(() => {
  'use strict';
  const { E, seg, lerp, el, $, $$, show, setStyle, esc } = K;
  const O = K.O;
  const at = K.at;

  /** The mark of the app's icon (website/assets/icon-ice.svg, 1024 wide), as strokes to draw. */
  K.mark = (id, cls = '') => `<svg class="mark-svg ${cls}" viewBox="0 0 1024 1024"><defs><linearGradient id="${id}" x1="0" y1="200" x2="0" y2="820" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#0058a3"/><stop offset="1" stop-color="#032e84"/></linearGradient></defs>
    <g fill="none" stroke="url(#${id})" stroke-width="36" stroke-linecap="round"><path class="bell" pathLength="1" d="M266 478A246 246 0 0 1 758 478"/><path class="bell" pathLength="1" d="M344 478A168 168 0 0 1 680 478"/></g>
    <path class="heart" fill="url(#${id})" d="M420 478A92 92 0 0 1 604 478Z"/></svg>`;

  // ---------- Five apps, and making yourself at home ----------
  K.define('everywhere', (node, S, End) => {
    const album = K.album;
    const shelf = (ids) => ids.map((id) => K.card(id)).join('');
    const phone = (() => {
      const id = 'citrus-hour';
      return el(`<div class="phone11" style="${K.themeVars(id, 'dark')}"><img class="ph-back" src="../assets/backdrops/${id}-dark.png" alt=""><img class="ph-art" src="${K.cover(id)}" alt=""><b>Citrus Hour</b><i>${esc(album(id).artist)}</i><p>${['Peel the morning, slow and bright', 'Keep a little gold for the night'].map(esc).join('</p><p class="q">')}</p><div class="ph-dock"><u><s></s></u><div>${K.icon('previous', 30)}<span>${K.icon('pause', 32)}</span>${K.icon('next', 30)}</div></div></div>`);
    })();
    const LYR = ['We go round and round the quiet sun', 'Count the satellites before we sleep', 'Every one a promise that we keep', 'Second orbit, second time around'];
    const np = K.playing({ id: 'slow-orbit', appearance: 'dark', title: 'Second Orbit', translate: false, pane: `<div class="lyrics-mask">${K.crispLines(LYR.map((l) => [l]))}</div>` });
    K.layCrisp($(np, '.crisp'), 0, { starts: [-Infinity, -Infinity, 9, 9] });
    const lib = (theme, active, page, title, web = false) => K.libraryWindow({ theme, active, web, page, bar: { id: theme, title, liked: true } });
    // In the frame from left to right; they arrive from the middle outwards, one a beat.
    const APPS = [
      ['Web', lib('glass-kites', 'sources', `<h1 class="page-title">Navidrome</h1><h2 class="section">Recently Added</h2><div class="row-shelf">${shelf(O.discover.recentlyAdded)}</div><h2 class="section" style="margin-top:12px">Random</h2><div class="row-shelf">${shelf(O.discover.random)}</div>`, 'Kites Over Water', true), { x: -678, y: 10, z: -130, ry: 18, s: 0.345 }, 3, 1],
      ['Windows', np, { x: -384, y: -6, z: 10, ry: 11, s: 0.385 }, 1, 2],
      ['macOS', lib('paper-moons', 'home', `<h1 class="page-title">Home</h1><p class="summary">1,204 songs · 96 albums · 41 artists</p><h2 class="section">Recently Added</h2><div class="grid">${shelf(['paper-moons', 'velvet', 'copper', 'weightless', 'moth-light'])}</div>`, 'Paper Moons'), { x: 0, y: 20, z: 150, s: 0.42 }, 0, 5],
      ['Linux', lib('fernlight', 'albums', `<h1 class="page-title">Albums</h1><div class="grid">${shelf(['fernlight', 'low-tide', 'northern-arcade', 'signal-fires', 'night-ferry', 'glasshouse', 'afterglow', 'velvet', 'copper', 'saltglass'])}</div>`, 'Fernlight'), { x: 384, y: -6, z: 10, ry: -11, s: 0.385 }, 2, 2],
      ['Android', phone, { x: 716, y: 16, z: 60, ry: -14, s: 0.84 }, 4, 6],
    ];
    const apps = APPS.map(([name, w, to, order, depth]) => {
      const W = name === 'Android' ? K.box(node, w, 300, 620) : K.frame(node, w, { dark: name === 'Windows' });
      W.style.zIndex = String(depth);
      const label = K.type(node, name, { size: 34, weight: 600, y: 868, w: 300, x: 960 + (name === 'Web' ? -724 : name === 'Android' ? 732 : to.x) - 150 });
      return { W, to, label, a: S + 0.1 + order * K.BEAT * 0.5 };
    });
    const h = K.type(node, 'One Jellyfesh. Five apps.', { size: 96, y: 70 });
    const s = K.type(node, 'The same places, words and layout on every one.', { size: 38, weight: 400, y: 194, cls: 'sub' });

    // Settling in: where it's installed, the welcome guide, the languages.
    const M = at(72);
    const guide = K.box(node, `<div class="slab guide11"><header><img src="/website/assets/icon-ice.svg" alt=""><div><h2>Welcome to Jellyfesh</h2><p>An elegant, lightweight music player.</p></div></header>
      <section><h3>What’s Free</h3><p>Everything but Jellyfesh Pro: your library and sources, lyrics, Radio, downloads, the equalizer and every setting.</p></section>
      <section><h3>Jellyfesh Pro</h3><p>AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours.</p></section>
      <section class="priv"><h3>Privacy</h3><p>No account, no analytics, no tracking: your library, settings and sign-ins stay on this device.</p></section>
      <span class="btn primary">Continue</span></div>`, 780, 656);
    const parts = $$(guide, 'section, .btn');
    const where = K.box(node, `<div class="slab where11"><b>Installed where you choose</b><div><i>macOS</i><span>~/Applications or /Applications</span></div><div><i>Windows</i><span>Any folder, for you or everyone</span></div><div><i>Linux</i><span>~/.local, /usr/local or any folder</span></div></div>`, 620, 254);
    const h2 = K.type(node, ['Make yourself', 'at home.'], { size: 96, x: 112, y: 176, w: 760, align: 'left' });
    const langs = [['English', 'en'], ['简体中文', 'sc'], ['繁體中文', 'tc'], ['日本語', 'jp']].map(([n, c], i) => {
      const q = el(`<div class="lang11 ${c}" style="left:${112 + (i % 4) * 178}px;top:876px">${n}</div>`);
      node.appendChild(q);
      return q;
    });
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        const sw = K.sway(t, 0.7, 0.5);
        apps.forEach(({ W, to, label, a }, i) => {
          const v = K.arrive(t, a, { ...to, y: to.y + Math.sin(t * 0.8 + i * 1.3) * 5, rx: sw.rx, ry: (to.ry || 0) + sw.ry * 0.5 }, { d: 1.2, dy: 190, dz: -620, rx: 16 });
          K.place(W, K.depart(v, t, M + 0.1 - Math.abs(i - 2) * 0.06, { d: 0.5, dz: 260 }));
          K.say(label, t, a + 0.35, M, { dy: 14 });
        });
        K.say(h, t, S + 0.05, M);
        K.say(s, t, at(71, 0), M, { step: 0.04 });

        const g = K.arrive(t, M + 0.02, { x: 452, y: 22, z: 0, ry: -9 + 3 * seg(t, M, End) + sw.ry * 0.5, rx: 1 + sw.rx }, { d: 1.1, dy: 200, dz: -460, rx: 18 });
        K.place(guide, K.depart(g, t, End));
        parts.forEach((p, i) => {
          const a = M + 0.35 + i * 0.16;
          const q = E.arrive(seg(t, a, a + 0.6));
          setStyle(p, 'opacity', K.sight(t, a, 0.35).toFixed(3));
          setStyle(p, 'transform', `translate3d(0, ${((1 - q) * 18).toFixed(1)}px, 0)`);
        });
        const w = K.arrive(t, at(72, 1.4), { x: -240, y: 78, z: 150, ry: 7 + sw.ry * 0.5, rx: sw.rx }, { d: 1.0, dy: 120, dz: -260, rx: 12 });
        K.place(where, K.depart(w, t, End - 0.03));
        K.say(h2, t, M + 0.1, End, { step: 0.08 });
        langs.forEach((q, i) => K.popIn(q, t, at(73, 0) + i * K.BEAT * 0.25, End - 0.02, { dy: 26 }));
      },
    };
  });

  // ---------- And so much more ----------
  // [glyph, words]; `!` before the words: Pro. In the order they are played.
  const SCORE = [
    ['play', 'Resume where you left off'],
    ['keyboard', 'Keyboard shortcuts'],
    ['heart', 'A heart on every row'],
    ['folder', 'Watch Folders'],
    ['search', 'Fast search'],
    ['bolt', 'Pages in 180 ms'],
    ['next', 'Play Next, Play Last'],
    ['lyrics', 'LRC, TTML and WebVTT'],
    ['comments', 'Comments'],
    ['play', 'Media keys'],
    ['refresh', 'Recently and Most Played'],
    ['sun', 'Light and dark'],
    ['type', 'Romanization'],
    ['shuffle', 'Play and Shuffle for a source’s likes'],
    ['file', 'Import and export playlists'],
    ['menu', 'Right-click menus'],
    ['note', 'Opus and AAC'],
    ['image', 'Colour from the cover'],
    ['lyrics', 'Tap a line to go there'],
    ['shield', 'Sandboxed plugins'],
    ['windows', 'A quicker start on Windows'],
    ['info', 'Get Info'],
    ['playlist', 'Playlists in your own order'],
    ['contrast', 'Accent colour'],
    ['playlist', 'Save as Playlist…'],
    ['spark', '!AI Lyrics as songs start'],
    ['file', 'Open Files…'],
    ['type', 'Lyrics size and alignment'],
    ['lock', 'Sign-ins in your keychain'],
    ['external', 'Open in the service'],
    ['eye', 'Reduce Motion and Transparency'],
    ['image', 'Blurred Cover and Misty'],
    ['phone', 'Phone-size layouts'],
    ['move', '!Corners, aurora and density'],
    ['gauge', 'Light on your computer'],
    ['refresh', 'Check for Updates'],
    ['heart', 'Your sources’ likes'],
    ['note', 'Master and Hi-Res where offered'],
    ['windows', 'Solid or Frosted panels'],
    ['globe', 'A web relay of your own'],
    ['install', 'Plugins from a file'],
    ['spark', '!Timing for plain lyrics'],
    ['mini-player', '!Player bar styles'],
    ['image', 'App icons'],
    ['shield', 'Songs kept out of AI'],
    ['type', '!Lyrics weight and highlight'],
    ['lyrics', '!Now Playing layouts'],
    ['gauge', 'Streaming quality, Auto to Low'],
    ['refresh', 'Community plugin updates'],
    ['calendar', 'Expiry dates for codes'],
    ['devices', 'Device limits, with the Pro server'],
    ['info', 'What each source gives'],
    ['shield', 'Security updates'],
    ['install', 'An installation guide'],
    ['phone', 'Local Network on Android 17'],
    ['lock', 'Kept as each service allows'],
    ['file', 'The same details in every app'],
  ];
  K.SCORE = SCORE;

  K.define('score', (node, S, End) => {
    const strip = el('<div class="strip"></div>');
    node.appendChild(strip);
    const h = K.type(node, 'And so much more.', { size: 104, y: 74 });
    const clef = el(`<div class="clef">${K.mark('mk')}<svg class="mark-svg legs" viewBox="0 0 1024 1024"><g fill="none" stroke="url(#mk)" stroke-width="36" stroke-linecap="round"><path d="M352 524V634"/><path d="M432 524V720"/><path d="M512 524V786"/><path d="M592 524V700"/><path d="M672 524V628"/></g></svg></div>`);
    strip.appendChild(clef);
    const notes = SCORE.map(([g, words]) => {
      const pro = words[0] === '!';
      const n = el(`<div class="note11"><u>${K.glyph(g, 27)}</u><b>${esc(pro ? words.slice(1) : words)}</b>${pro ? '<em>Pro</em>' : ''}</div>`);
      strip.appendChild(n);
      return { n, x: 0, w: 0, row: 0 };
    });
    // Nine places: the five lines and the spaces between, from the top. The order in which the
    // notes take them goes up and down like a tune; a note waits until its place is free.
    const TUNE = [4, 2, 6, 0, 5, 3, 8, 1, 7];
    const FIRST = 440;
    const GAP = 46;
    const T0 = at(74, 0.9);
    const T1 = End - 0.35;
    let speed = 0;
    let laid = false;
    function lay() {
      const free = new Array(9).fill(-1e9);
      const width = notes.map(({ n }) => n.offsetWidth);
      const total = width.reduce((a, b) => a + b + GAP, 0);
      // Notes begin evenly spaced; `onset` is as small as the nine places allow, with some air.
      const onset = Math.max(70, ((total / 9) * 1.5) / notes.length);
      let x = FIRST;
      notes.forEach((q, i) => {
        const wish = TUNE[i % 9];
        let row = wish;
        let best = Infinity;
        for (let r = 0; r < 9; r++) {
          const late = Math.max(0, free[r] - x);
          const cost = late * 3 + Math.abs(r - wish) * 22;
          if (cost < best) {
            best = cost;
            row = r;
          }
        }
        q.x = Math.max(x, free[row]);
        q.w = width[i];
        q.row = row;
        free[row] = q.x + q.w + GAP;
        x += onset;
      });
      // The last note is in the frame, whole, for 1.8 s.
      const end = Math.max(...notes.map((q) => q.x + q.w));
      speed = (end - 1850) / (T1 - 1.8 - T0);
      K.scoreTiming = { speed, notes: notes.map((q, i) => [SCORE[i][1], q.x, q.w, q.row]), T0, T1 };
      laid = true;
    }
    const COLOURS = ['#ff8a6a', '#e071c8', '#8b6cf4', '#2f9df2', '#3f6cf2'];
    return {
      lead: 0.05,
      tail: 0.1,
      render(t) {
        if (!laid) lay();
        const gone = speed * Math.max(0, t - T0);
        const out = K.sight(t, End - 0.45, 0.45);
        K.say(h, t, S + 0.15, End);
        const yOf = (row, x) => {
          const u = (x - 960) / 100;
          const a = 4 - Math.floor(row / 2);
          const y = row % 2 === 0 ? K.laneY(a, u, t) : (K.laneY(a, u, t) + K.laneY(a - 1, u, t)) / 2;
          return 540 - 100 * y;
        };
        notes.forEach((q) => {
          const x = q.x - gone;
          const on = x < 1960 && x + q.w > -40;
          show(q.n, on);
          if (!on) return;
          const a = T0 + 0.05 + Math.max(0, (q.x - FIRST) / 1500) * 1.15;
          const p = q.x < 1960 ? E.arrive(seg(t, a, a + 0.6)) : 1;
          setStyle(q.n, 'opacity', ((q.x < 1960 ? K.sight(t, a, 0.32) : 1) * (1 - out)).toFixed(3));
          setStyle(q.n, 'transform', `translate3d(${x.toFixed(2)}px, ${(yOf(q.row, x + q.w / 2) - 29 + (1 - p) * -34 - 26 * out).toFixed(2)}px, 0) scale(${lerp(0.9, 1, p).toFixed(4)})`);
          if (!q.n.style.getPropertyValue('--c')) q.n.style.setProperty('--c', COLOURS[Math.min(4, Math.round(q.row / 2))]);
        });
        const c = E.arrive(seg(t, S + 0.3, S + 1.2));
        show(clef, gone < 520);
        setStyle(clef, 'opacity', K.sight(t, S + 0.3, 0.5).toFixed(3));
        setStyle(clef, 'transform', `translate3d(${(70 - gone).toFixed(2)}px, ${(540 - 100 * K.laneY(2, -7, t) - 190).toFixed(2)}px, 0) scale(${lerp(0.9, 1, c).toFixed(4)})`);
      },
    };
  });

  // ---------- The end ----------
  K.define('end', (node, S, End) => {
    const line = K.type(node, 'Come back to your music.', { size: 116, y: 250 });
    const { size, x: IX, y: IY } = K.ICON;
    // The bell, drawn over the ribbons' tentacles; then the icon itself, which goes up.
    const bell = el(`<div class="end-bell" style="left:${IX - size / 2}px;top:${IY - size / 2}px;width:${size}px;height:${size}px">${K.mark('mk-end')}</div>`);
    node.appendChild(bell);
    const arcs = $$(bell, '.bell');
    const heart = $(bell, '.heart');
    const icon = el(`<div class="end-icon11" style="left:${IX - size / 2}px;top:${IY - size / 2}px;width:${size}px;height:${size}px"><img src="/website/assets/icon-ice.svg" alt=""></div>`);
    node.appendChild(icon);
    const name = K.type(node, 'Jellyfesh', { size: 132, y: 372 });
    const release = K.type(node, 'Refrain · Version 0.1.1', { size: 42, weight: 400, y: 536, cls: 'sub' });
    const free = K.type(node, 'Free for macOS, Windows, Linux and Android, and in your browser.', { size: 40, weight: 600, y: 634 });
    const url = K.box(node, '<div class="end-url11">zodiacals.github.io/Jellyfesh</div>', 640, 84);
    const legal = el('<div class="end-legal11"><p>Screens are simulated with sample songs and artwork. Features as of v0.1.1; some vary by platform and device.</p><p>AI Lyrics, AI Sorting and Customize need Jellyfesh Pro. Service plugins are in beta and need your own accounts.</p><p>The platforms and services named belong to their owners; Jellyfesh isn’t affiliated with them.</p></div>');
    node.appendChild(legal);
    const white = el('<div class="end-white"></div>');
    node.appendChild(white);
    const UP = at(85, 0);
    return {
      lead: 0,
      tail: 2,
      render(t) {
        K.say(line, t, at(80, 0.5), at(81, 1.3), { step: 0.1, d: 1.1, out: 0.7 });
        // The bell, over the ribbons' tentacles as the view draws back: an arc on each of the
        // next two notes, and its middle on the third.
        const { z, y } = K.iconView(t);
        const draw = [[at(84, 0) - 0.12, 1.0], [at(84, 1) - 0.12, 0.8]];
        show(bell, t > at(84) - 0.2 && t < UP + 0.2);
        setStyle(bell, 'transform', `translate3d(0, ${(y - IY).toFixed(3)}px, 0) scale(${z.toFixed(5)})`);
        arcs.forEach((a, i) => {
          const p = E.glide(seg(t, draw[i][0], draw[i][0] + draw[i][1]));
          a.style.strokeDasharray = `${(p * 1.0005).toFixed(4)} 2`;
          setStyle(a, 'opacity', K.sight(t, draw[i][0], 0.16).toFixed(3));
        });
        const M = at(84, 2) - 0.06;
        setStyle(heart, 'opacity', seg(t, M, M + 0.15).toFixed(3));
        setStyle(heart, 'transform', `scale(${lerp(0.4, 1, E.spring(seg(t, M, M + 0.6))).toFixed(4)})`);
        // The icon itself on the last chord, then its place over the name.
        const show1 = E.drift(seg(t, UP - 0.35, UP + 0.1));
        const up = E.glide(seg(t, UP, UP + 1.0));
        show(icon, show1 > 0.002);
        setStyle(icon, 'opacity', show1.toFixed(3));
        setStyle(icon, 'transform', `translate3d(0, ${(-170 * up).toFixed(2)}px, 0) scale(${lerp(1, 0.41, up).toFixed(4)})`);
        K.say(name, t, UP + 0.4, null, { d: 1.0 });
        K.say(release, t, UP + 0.65, null, { step: 0.07 });
        K.say(free, t, UP + 0.9, null, { step: 0.03 });
        K.place(url, K.arrive(t, UP + 1.25, { x: 0, y: 232, z: 0 }, { d: 0.9, dy: 40, dz: -60, rx: 0 }));
        const l = K.sight(t, UP + 1.5, 0.7);
        show(legal, l > 0.002);
        setStyle(legal, 'opacity', l.toFixed(3));
        const w = E.drift(seg(t, K.DURATION - 0.9, K.DURATION - 0.05));
        show(white, w > 0.002);
        setStyle(white, 'opacity', w.toFixed(3));
      },
    };
  });
})();
