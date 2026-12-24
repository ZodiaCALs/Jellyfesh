// Jellyfesh v0.1.1 "Refrain" promo, part 4: finding music (bars 30–46). Radio on five orbits and
// how far it explores; fresh picks and Refresh; Shuffle for a whole list; every source in one
// place; and the ways to sign in.
(() => {
  'use strict';
  const { E, seg, lerp, clamp, $, $$, show, setStyle, setText, toggle, esc } = K;
  const at = K.at;
  const O = K.O;

  // ---------- Radio: from the songs you love, outwards ----------
  // [cover, a liked song, then [orbit, angle] when Balanced, when Familiar and when Adventurous].
  // The angles are chosen so that no cover hides another once they have settled.
  const RIDERS = [
    ['low-tide', true, [0, 133], [0, 137], [0, 136]],
    ['saltglass', true, [0, 95], [0, 99], [1, 108]],
    ['velvet', true, [0, 55], [0, 59], [0, 65]],
    ['paper-moons', true, [1, 155], [1, 154], [1, 154]],
    ['night-ferry', false, [1, 111], [1, 115], [2, 120]],
    ['glass-kites', false, [1, 77], [1, 81], [1, 90]],
    ['copper', false, [1, 36], [1, 37], [2, 36]],
    ['fernlight', false, [2, 135], null, [3, 131]],
    ['slow-orbit', false, [2, 93], null, [3, 100]],
    ['tin-roof', false, [2, 54], null, [2, 55]],
    ['weightless', false, [3, 116], null, [4, 116]],
    ['citrus-hour', false, [3, 74], null, [4, 74]],
    ['afterglow', false, null, null, [4, 91]],
    ['signal-fires', false, null, null, [3, 50]],
    ['greenhouse', false, null, null, [4, 137]],
    ['moth-light', false, null, null, [4, 60]],
  ];
  K.define('radio', (node, S, End) => {
    const h1 = K.type(node, ['Radio starts with', 'the songs you love.'], { size: 88, y: 50, lh: 1.1 });
    const h2 = K.type(node, 'You choose how far it goes.', { size: 88, y: 62 });
    const s2 = K.type(node, 'Free, in all five apps.', { size: 40, weight: 400, y: 180, cls: 'sub' });
    const riders = RIDERS.map(([id, liked]) => K.box(node, `<div class="rider"><img src="${K.cover(id)}" alt="">${liked ? `<i>${K.icon('heart-filled', 26)}</i>` : ''}</div>`, 168, 168));
    const button = K.box(node, `<div class="radio-go" style="${K.themeVars('low-tide', 'light')}"><span class="rg-a">${K.glyph('radio', 38)}Radio</span><span class="rg-b">${K.glyph('radio', 34)}Playing from Radio</span></div>`, 380, 92);
    const go = $(button, '.radio-go');
    const [ga, gb] = $$(button, 'span');
    const card = K.box(node, `<div class="slab explore"><b>Explore</b>${K.segs(['Familiar', 'Balanced', 'Adventurous'], { w: 200, h: 58 })}</div>`, 660, 156);
    const segs = $(card, '.slide-seg');
    const pointer = K.pointer(node);
    const PRESS = at(30, 2);
    const FAMILIAR = at(33, 0);
    const ADVENTURE = at(33, 2.5);
    const near = (t) => E.glide(seg(t, FAMILIAR + 0.05, FAMILIAR + 1.0)) * (1 - E.glide(seg(t, ADVENTURE + 0.05, ADVENTURE + 1.2)));
    const far = (t) => E.glide(seg(t, ADVENTURE + 0.05, ADVENTURE + 1.4));
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        const f = near(t);
        const w = far(t);
        riders.forEach((n, i) => {
          const [, liked, balanced, familiar, adventurous] = RIDERS[i];
          // When it joins: liked songs first, then songs like them; the last with Adventurous.
          const joins = balanced ? PRESS + 0.1 + (liked ? i * 0.13 : 0.75 + (i - 4) * 0.2) : ADVENTURE + 0.35 + (i % 4) * 0.12;
          const p = E.arrive(seg(t, joins, joins + 1.25));
          if (p <= 0) {
            show(n, false);
            return;
          }
          // Familiar keeps the near ones: the others drift in and fade.
          const base = balanced ?? adventurous;
          const close = familiar ?? [base[0] - 0.8, base[1]];
          const hide = familiar ? 0 : f;
          const o = lerp(lerp(base[0], close[0], f), adventurous[0], w);
          const th = lerp(lerp(base[1], close[1], f), adventurous[1], w) - (t - PRESS) * 1.3 + (1 - p) * 34;
          const { p: q } = K.flow.orbit(o, th, t);
          // Out of the Radio button, onto its orbit.
          const x = lerp(0, q[0] * 100, p);
          const y = lerp(420, -q[1] * 100, p);
          const z = lerp(60, q[2] * 100 + 40, p);
          const out = K.sight(t, End - 0.5 + (i % 5) * 0.02, 0.42);
          K.place(n, { x, y: y - 60 * out, z, s: lerp(0.3, 1, p) * (1 - 0.12 * hide), rz: Math.sin(t * 0.7 + i * 2.1) * 2.2, o: K.sight(t, joins, 0.35) * (1 - hide) * (1 - out) });
        });

        // The button, then what it says while it plays.
        const pressed = E.glide(seg(t, PRESS, PRESS + 0.5));
        const b0 = K.arrive(t, S + 0.35, { x: 0, y: 420, z: 60 }, { d: 0.9, dy: 80, dz: 0, rx: 0 });
        K.place(button, K.depart({ ...b0, s: K.dip(t, PRESS, 0.08) }, t, at(32, 1.4), { d: 0.35, dy: 40, dz: 0 }));
        setStyle(ga, 'opacity', (1 - seg(pressed, 0, 0.5)).toFixed(3));
        setStyle(gb, 'opacity', seg(pressed, 0.4, 1).toFixed(3));
        setStyle(go, 'width', `${lerp(238, 380, pressed).toFixed(1)}px`);
        setStyle(go, 'left', `${lerp(71, 0, pressed).toFixed(1)}px`);
        go.style.setProperty('--on', `${(K.sight(t, PRESS, 0.28) * 100).toFixed(1)}%`);

        const c = K.arrive(t, at(32, 1.3), { x: 0, y: 402, z: 60 }, { d: 0.9, dy: 110, dz: 0, rx: 0 });
        K.place(card, K.depart(c, t, End, { dy: 50, dz: 0 }));
        K.slideSeg(segs, t, [[0, 1], [FAMILIAR, 0], [ADVENTURE, 2]], 200);

        K.say(h1, t, S + 0.15, at(32, 1.4), { step: 0.08 });
        K.say(h2, t, at(32, 1.5), End);
        K.say(s2, t, at(33, 0), End, { step: 0.05 });
        const px = (k) => 960 + (-330 + 24 + 6 + 100 + 200 * k) * 1.03 + 58;
        K.point(pointer, t, t < at(32) ? [[S + 0.7, 1160, 1060], [PRESS - 0.1, 1042, 984]] : [[at(32, 2), 1120, 1050], [FAMILIAR - 0.08, px(0), 992], [FAMILIAR + 0.3, px(0), 992], [ADVENTURE - 0.08, px(2), 992]], [PRESS, FAMILIAR, ADVENTURE], t < at(32) ? S + 0.7 : at(32, 2), t < at(32) ? PRESS + 0.6 : at(34, 1));
      },
    };
  });

  // ---------- For You and Discover, and Refresh on every page ----------
  K.define('fresh', (node, S, End) => {
    const A = [
      ['low-tide', 'paper-moons', 'glass-kites', 'saltglass', 'fernlight', 'weightless'],
      ['velvet', 'citrus-hour', 'afterglow', 'glasshouse', 'signal-fires', 'copper'],
    ];
    const B = [
      ['slow-orbit', 'night-ferry', 'copper', 'moth-light', 'tin-roof', 'greenhouse'],
      ['northern-arcade', 'saltglass', 'fernlight', 'paper-moons', 'weightless', 'low-tide'],
    ];
    const flip = (a, b) => {
      const c = (id, cls) => `<div class="fc ${cls}">${K.card(id)}</div>`;
      return `<div class="flip">${c(a, 'fa')}${c(b, 'fb')}</div>`;
    };
    const shelf = (name, k) => `<h2 class="section">${esc(name)}</h2><div class="row-shelf">${A[k].map((id, i) => flip(id, B[k][i])).join('')}</div>`;
    const page = `<h1 class="page-title with-refresh">For You<span class="refresh">${K.glyph('reload', 26)}<i></i></span></h1>${shelf('Because You Played Juniper Atlas', 0)}${shelf('Because You Played Cassia Drift', 1)}<h2 class="section">Discover</h2><div class="row-shelf">${['afterglow', 'slow-orbit', 'velvet', 'glasshouse', 'moth-light', 'tin-roof'].map((id) => `<div class="flip"><div class="fc">${K.card(id)}</div></div>`).join('')}</div>`;
    const win = K.libraryWindow({ theme: 'fernlight', active: 'foryou', page, bar: { id: 'low-tide', title: 'Tidewater Hours', liked: true, radio: true } });
    const W = K.frame(node, win);
    const refresh = $(win, '.refresh');
    const flips = $$(win, '.flip').slice(0, 12);
    const h = K.type(node, ['Fresh picks.', 'A Refresh on', 'every page.'], { size: 80, x: 110, y: 312, w: 640, align: 'left' });
    const s = K.type(node, ['Your library and your sources,', 'loaded again.'], { size: 36, weight: 400, x: 112, y: 612, w: 640, align: 'left', cls: 'sub', lh: 1.3 });
    const pointer = K.pointer(node);
    const TAP = at(36, 1);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        const sw = K.sway(t, 0.8, 0.7);
        const v = K.arrive(t, S - 0.05, { x: 352, y: 30, z: 0, s: 0.88, ry: -13 + 3 * seg(t, S, End), rx: 1.5 + sw.rx }, { d: 1.2, dy: 120, dz: -600, rx: 10, ry: -14 });
        K.place(W, K.depart(v, t, End));
        const busy = t >= TAP && t < TAP + 0.95;
        toggle(refresh, 'busy', busy);
        setStyle(refresh.lastElementChild, 'transform', `rotate(${(((t - TAP) / 0.8) * 360).toFixed(1)}deg)`);
        setStyle(refresh, 'transform', `scale(${K.dip(t, TAP, 0.14).toFixed(4)})`);
        flips.forEach((n, i) => {
          const a = TAP + 0.9 + (i % 6) * 0.07 + Math.floor(i / 6) * 0.16;
          const p = E.glide(seg(t, a, a + 0.55));
          const [fa, fb] = n.children;
          setStyle(fa, 'opacity', (1 - seg(p, 0, 0.5)).toFixed(3));
          setStyle(fa, 'transform', `translate3d(0, ${(-26 * p).toFixed(1)}px, 0)`);
          setStyle(fb, 'opacity', seg(p, 0.35, 1).toFixed(3));
          setStyle(fb, 'transform', `translate3d(0, ${(30 * (1 - p)).toFixed(1)}px, 0)`);
        });
        K.say(h, t, S + 0.2, End, { step: 0.07 });
        K.say(s, t, at(36, 0), End, { step: 0.03 });
        K.point(pointer, t, [[at(35, 1.8), 1300, 420], [TAP - 0.1, 1040, 214]], [TAP], at(35, 1.8), TAP + 0.8);
      },
    };
  });

  // ---------- Shuffle: the whole list ----------
  K.define('shuffle', (node, S, End) => {
    const IDS = Object.keys(K.C.albums);
    const N = IDS.length;
    const cards = IDS.map((id) => K.box(node, `<div class="deal"><img src="${K.cover(id)}" alt=""></div>`, 210, 210));
    // The places each card goes to, in turn: a shuffled order for every deal.
    const orders = [0, 1, 2].map((r) => IDS.map((_, i) => (i * [1, 7, 11][r] + [0, 5, 13][r]) % N));
    // [when, how long, along which curve]: the fan opens, then two unhurried shuffles.
    const DEAL = [[at(38, 0.2), 0.95, E.glide], [at(38, 1.9), 1.05, E.drift], [at(39, 0.6), 1.05, E.drift]];
    const slot = (k) => {
      const u = k - (N - 1) / 2;
      return { x: u * 101, y: 70 + u * u * 1.7, z: -Math.abs(u) * 34, ry: -u * 4.2, rz: u * 0.9 };
    };
    const h = K.type(node, 'Shuffle the whole list.', { size: 92, y: 70 });
    const s = K.type(node, 'Up to 5,000 songs from an album, a playlist or your likes.', { size: 38, weight: 400, y: 190, cls: 'sub' });
    const note = K.box(node, `<div class="slab loading"><span class="spin"></span><b class="ln"></b><span class="btn">Cancel</span></div>`, 640, 92);
    const ln = $(note, '.ln');
    const spin = $(note, '.spin');
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        cards.forEach((n, i) => {
          const born = S - 0.05 + i * 0.018;
          const p0 = E.arrive(seg(t, born, born + 0.8));
          let v = { x: 0, y: 70 + (N / 2 - i) * 2.2, z: i * 3, ry: 0, rz: (i % 3) - 1 };
          DEAL.forEach(([a, d, ease], r) => {
            const lag = orders[r][i] * 0.012;
            const p = ease(seg(t, a + lag, a + lag + d));
            if (p <= 0) return;
            const w = K.between(v, slot(orders[r][i]), p);
            // Cards cross in front of and behind one another.
            const lift = Math.sin(Math.PI * p) * (r === 0 ? 60 : i % 2 ? 330 : -260);
            v = { ...w, z: w.z + lift, y: w.y - Math.sin(Math.PI * p) * (i % 2 ? 90 : -50) };
          });
          const out = K.sight(t, End - 0.5 + i * 0.005, 0.4);
          K.place(n, { ...v, y: v.y + (1 - p0) * 160 - 90 * out, o: K.sight(t, born, 0.35) * (1 - out) });
        });
        const TOTAL = 3912;
        const p = seg(t, at(38, 0.6), at(39, 1.6));
        const k = Math.round((TOTAL * (0.1 + 0.9 * (p < 0.5 ? p * 0.9 : 0.45 + (p - 0.5) * 1.1))) / 50) * 50;
        setText(ln, `Loading Songs… ${Math.min(TOTAL, p >= 1 ? TOTAL : k).toLocaleString('en-US')} of ${TOTAL.toLocaleString('en-US')}`);
        setStyle(spin, 'transform', `rotate(${((t / 0.8) * 360) % 360}deg)`);
        const c = K.arrive(t, S + 0.4, { x: 0, y: 404, z: 90 }, { d: 0.8, dy: 80, dz: 0, rx: 0 });
        K.place(note, K.depart(c, t, End - 0.1, { dy: 40, dz: 0 }));
        K.say(h, t, S + 0.05, End - 0.05);
        K.say(s, t, S + 0.5, End - 0.05, { step: 0.025 });
      },
    };
  });

  // ---------- Every source in one place, one search for all of them ----------
  K.define('sources', (node, S, End) => {
    const theme = 'northern-arcade';
    const vars = K.themeVars(theme, 'light');
    const SOURCES = [
      ['folder', 'Your folders', 'On this device'],
      ['sources', 'Jellyfin', 'Your Jellyfin server'],
      ['sources', 'Navidrome', 'Your Navidrome server'],
      ['sources', 'Subsonic', 'Airsonic, Gonic and others'],
      ['note', 'QQ Music', 'Your QQ Music account'],
      ['note', 'NetEase Cloud Music', 'Your NetEase account'],
      ['devices', 'Spotify', 'Your Spotify devices'],
    ];
    const cards = SOURCES.map(([g, n, d]) => K.box(node, `<div class="slab src-pill" style="${vars}"><span>${K.glyph(g, 30)}</span><div><b>${esc(n)}</b><i>${esc(d)}</i></div></div>`, 430, 112));
    // Where each floats before the search gathers them: x, y, z.
    const PLACE = [
      [0, -330, 40],
      [520, -322, -120],
      [170, -176, 110],
      [690, -160, -40],
      [0, -6, -90],
      [520, 20, 90],
      [200, 178, 30],
    ];
    const Q = O.search;
    const tabs = ['All', 'Library', 'Navidrome', 'Jellyfin'];
    // What the search finds: everywhere, then on Navidrome alone.
    const FOUND = [
      { songs: Q.songs, albums: [...Q.albums, 'citrus-hour'] },
      { songs: [['Orbit Lights', 'northern-arcade', '3:41'], ['Night Orbit', 'night-ferry', '4:06'], ['Orbit Garden', 'greenhouse', '3:22']], albums: ['northern-arcade', 'greenhouse', 'night-ferry', 'moth-light', 'tin-roof'] },
    ];
    const W0 = 1060;
    const H0 = 700;
    const search = K.box(node, `<div class="panel light" style="${vars}"><div class="field"></div><div class="panel-page">
      <div class="search-field">${K.icon('search', 24)}<span class="qs"></span></div>
      <div class="ptabs">${tabs.map((n) => `<span>${n}</span>`).join('')}<i class="ptab-chip"></i></div>
      <div class="kind-head"><h2 class="section">Songs</h2><span class="see-all">Show More</span></div>
      <div class="rows surface-mist">${FOUND.map((f, k) => f.songs.map(([title, id, len], i) => K.songRow({ id, title, len, liked: i === k })).join('')).join('')}</div>
      <div class="kind-head" style="margin-top:22px"><h2 class="section">Albums</h2><span class="see-all">Show More</span></div>
      <div class="grid">${FOUND.map((f) => f.albums.map((id) => K.card(id)).join('')).join('')}</div></div></div>`, W0, H0);
    const qs = $(search, '.qs');
    const tabNodes = $$(search, '.ptabs span');
    const chip = $(search, '.ptab-chip');
    const [rows, albums] = [$$(search, '.item-row'), $$(search, '.card')];
    const results = FOUND.map((_, k) => [...rows.slice(k * 3, k * 3 + 3), ...albums.slice(k * 5, k * 5 + 5)]);
    const accounts = K.box(node, `<div class="slab acc-card" style="${vars}"><p>Navidrome accounts</p><div><u>${K.icon('check', 22)}</u>robin</div><div><u></u>sam</div><div class="add"><u>${K.icon('plus', 20)}</u>Add Account…</div></div>`, 330, 246);
    const h = K.type(node, ['All your', 'music,', 'together.'], { size: 100, x: 110, y: 270, w: 560, align: 'left', lh: 1.1 });
    const s = K.type(node, ['Your folders, your servers', 'and your services.', 'One search for them all.'], { size: 36, weight: 400, x: 114, y: 632, w: 560, align: 'left', cls: 'sub', lh: 1.35 });
    const GATHER = at(41, 0.6);
    const TYPE = at(41, 1.6);
    const TAB = at(42, 0.4);
    let pos = null;
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        cards.forEach((n, i) => {
          const [x, y, z] = PLACE[i];
          const v = K.arrive(t, S + 0.05 + i * 0.11, { x, y: y + Math.sin(t * 0.9 + i * 1.7) * 9, z, ry: -6 }, { d: 1.1, dy: 160, dz: -500, rx: 14, ry: -14 });
          const p = E.glide(seg(t, GATHER + i * 0.035, GATHER + i * 0.035 + 0.75));
          const w = p > 0 ? K.between(v, { x: 330, y: -60, z: -420, ry: 0, s: 0.86, o: 0 }, p) : v;
          K.place(n, { ...w, o: Math.min(v.o, 1 - seg(p, 0.45, 0.95)) });
        });
        const sw = K.sway(t, 1.4, 0.7);
        const v = K.arrive(t, GATHER + 0.25, { x: 330, y: 0, z: 0, s: 1.08, ry: -7 + 2 * seg(t, GATHER, End) + sw.ry * 0.4, rx: sw.rx }, { d: 1.0, dy: 60, dz: -700, rx: 0, ry: -8 });
        K.place(search, K.depart(v, t, End));
        const n = Math.round(Q.query.length * seg(t, TYPE - 0.35, TYPE + 0.2));
        setText(qs, Q.query.slice(0, n));
        // The places can be measured only once the window is on.
        if (!pos && tabNodes[0].offsetWidth) pos = [0, 2].map((k) => [tabNodes[k].offsetLeft, tabNodes[k].offsetWidth]);
        if (pos) {
          const moved = E.glide(seg(t, TAB, TAB + 0.45));
          setStyle(chip, 'left', `${lerp(pos[0][0], pos[1][0], moved).toFixed(1)}px`);
          setStyle(chip, 'width', `${lerp(pos[0][1], pos[1][1], moved).toFixed(1)}px`);
        }
        const on = t < TAB + 0.2 ? 0 : 1;
        tabNodes.forEach((q, i) => toggle(q, 'on', i === on * 2));
        // One set of results fades out, then the other in.
        results.forEach((set, k) => set.forEach((r, i) => {
          show(r, k === on);
          const a = k === 0 ? TYPE + 0.12 + i * 0.045 : TAB + 0.2 + i * 0.02;
          const p = E.arrive(seg(t, a, a + 0.6));
          setStyle(r, 'opacity', (K.sight(t, a, 0.35) * (k === 0 ? 1 - K.sight(t, TAB, 0.2) : 1)).toFixed(3));
          setStyle(r, 'transform', `translate3d(0, ${((1 - p) * (k === 0 ? 22 : 10)).toFixed(1)}px, 0)`);
        }));
        const c = K.arrive(t, at(42, 0.9), { x: 668, y: -150, z: 170, ry: -8 }, { d: 0.8, dy: 50, dz: -160, rx: 0, ry: -10 });
        K.place(accounts, K.depart(c, t, End - 0.02));
        K.say(h, t, S + 0.15, End, { step: 0.09 });
        K.say(s, t, at(41, 0.3), End, { step: 0.035 });
      },
    };
  });

  // ---------- Sign in your way ----------
  K.define('signIn', (node, S, End) => {
    const J = O.jellyfin;
    const N = O.navidrome;
    const h = K.type(node, 'Sign in your way.', { size: 92, y: 62 });
    const theme = K.themeVars('northern-arcade', 'light');
    const qrSheet = K.box(node, `<div style="${theme}">${K.sheet('Sign In to Jellyfin', `<div class="signin"><div class="step code-step"><p class="code">${esc(J.code)}</p><svg class="qr" viewBox="0 0 1 1"></svg><div class="scan"></div><p class="hint">Scan with your phone, sign in to Jellyfin there, then approve.</p><p class="muted waiting"><span class="ring"></span>Waiting for approval…</p></div><div class="step done-step"><p class="done">${K.icon('check', 28)}Signed in as ${esc(J.account)}.</p></div></div>`, { width: 460 })}</div>`, 460, 520, 'sheet-box');
    const keySheet = K.box(node, `<div style="${theme}">${K.sheet('Connect to Navidrome', `<div class="signin"><div class="step"><p class="server">${K.icon('globe', 18)}<span>${esc(N.server)}</span><span class="link-btn">Change</span></p><div class="sfield"><label>API Key</label><span class="input dots"></span><p class="help">In Navidrome, open Players &amp; API keys, choose or create a player and generate an API key for it.</p></div>${K.btn('Sign In', { kind: 'primary', id: 'signin' })}<p class="or">or sign in with your password</p></div></div>`, { width: 460 })}</div>`, 460, 420, 'sheet-box');
    const plug = (name) => `<div class="un-row"><div><b>${esc(name)}</b><i>Community · unofficial</i></div>${K.sw(false)}</div>`;
    const unSheet = K.box(node, `<div style="${theme}"><div class="sheet2 un" style="width:460px"><header><h2>Unofficial Plugins</h2></header><div class="sbody"><p class="un-note">Unofficial plugins use services without their permission and are off unless you allow them.</p><div class="un-allow"><b>Allow Unofficial Plugins</b>${K.sw(false, 'allow')}</div>${plug('NetEase Cloud Music')}${plug('QQ Music')}</div></div></div>`, 460, 420, 'sheet-box');
    const qr = $(qrSheet, '.qr');
    const scan = $(qrSheet, '.scan');
    const codeStep = $(qrSheet, '.code-step');
    const doneStep = $(qrSheet, '.done-step');
    const ring = $(qrSheet, '.ring');
    const dots = $(keySheet, '.dots');
    const allow = $(unSheet, '[data-sw="allow"]');
    const plugs = $$(unSheet, '.un-row .sw');
    const signBtn = $(keySheet, '[data-btn="signin"]');
    K.prepare.push(async () => {
      const q = await (await fetch('../assets/qr/quick-connect.json')).json();
      qr.setAttribute('viewBox', `-4 -4 ${q.size + 8} ${q.size + 8}`);
      qr.innerHTML = `<rect x="-4" y="-4" width="${q.size + 8}" height="${q.size + 8}" fill="#fff"/><path d="${q.path}" fill="#000"/>`;
    });
    const caps = [['Scan a QR code', -590], ['Paste an API key', 0], ['Allow unofficial plugins', 590]].map(([c, x]) => K.type(node, c, { size: 38, y: 912, w: 560, x: 960 + x - 280 }));
    const DONE = at(44, 2);
    const PASTE = at(44, 1);
    const ALLOW = at(45, 0);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        const boxes = [
          [qrSheet, -590, 40, 8],
          [keySheet, 0, 40, 0],
          [unSheet, 590, 40, -8],
        ];
        boxes.forEach(([n, x, y, ry], i) => {
          const a = S + 0.05 + i * 0.33;
          const v = K.arrive(t, a, { x, y: y + Math.sin(t * 0.8 + i * 1.9) * 7, z: i === 1 ? 60 : 0, s: 1.12, ry }, { d: 1.15, dy: 200, dz: -500, rx: 20 });
          K.place(n, K.depart(v, t, End - 0.1 + i * 0.05));
          K.say(caps[i], t, a + 0.5, End - 0.05, { step: 0.05 });
        });
        const sp = seg(t, at(43, 2), at(44, 1.2));
        show(scan, sp > 0 && sp < 1);
        setStyle(scan, 'transform', `translate3d(0, ${(E.drift(sp) * 196).toFixed(1)}px, 0)`);
        setStyle(scan, 'opacity', Math.sin(Math.PI * sp).toFixed(3));
        setStyle(ring, 'transform', `rotate(${((t - S) * 300) % 360}deg)`);
        const done = E.drift(seg(t, DONE, DONE + 0.35));
        setStyle(codeStep, 'opacity', (1 - done).toFixed(3));
        setStyle(doneStep, 'opacity', done.toFixed(3));
        show(doneStep, done > 0);
        setText(dots, '•'.repeat(Math.round(24 * E.arrive(seg(t, PASTE, PASTE + 0.3)))));
        setStyle(signBtn, 'transform', `scale(${K.dip(t, at(44, 2.5), 0.07).toFixed(4)})`);
        toggle(allow, 'on', t >= ALLOW);
        plugs.forEach((p, i) => toggle(p, 'on', t >= ALLOW + 0.3 + i * 0.18));
        K.say(h, t, S + 0.05, End);
      },
    };
  });
})();
