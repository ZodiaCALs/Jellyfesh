// Jellyfesh v0.1.1 "Refrain" promo, part 2: listening (bars 6–18). One Now Playing window and one
// camera: crisp lyrics; the window narrows to them for Show Translations, then to the title for
// the links to the artist and the album; the artwork becomes a record and leaves the window.
(() => {
  'use strict';
  const { E, seg, lerp, el, $, $$, show, setStyle, toggle } = K;
  const at = K.at;

  // Invented for this film, like every song in it.
  const LINES = [
    ['Un souffle passe sur les volets', 'A breath of wind across the shutters'],
    ['Le soir descend sur la baie claire', 'Evening settles on the bright bay'],
    ['Nos voix se cherchent dans la lumière', 'Our voices look for each other in the light'],
    ['Reste encore un peu, le temps s’endort', 'Stay a little longer, time is falling asleep'],
    ['Chante avec moi le même accord', 'Sing the same chord with me'],
    ['Et le refrain revient encore', 'And the refrain comes back again'],
    ['Quand la nuit plie ses voiles d’or', 'When the night folds its golden sails'],
    ['La mer nous garde dans son décor', 'The sea keeps us in its scenery'],
  ];
  const ID = 'paper-moons';
  const TITLE = 'Le refrain';

  K.define('listen', (node, S, End) => {
    const win = K.playing({ id: ID, title: TITLE, pane: `<div class="lyrics-mask">${K.crispLines(LINES)}</div>` });
    const W = K.frame(node, win);
    const lyrics = $(win, '.crisp');
    const tTool = $(win, '[data-tool="translate"]');
    const vTool = $(win, '[data-tool="vinyl"]');
    const art = $(win, '.np-art');
    const small = el(K.disc(ID, 'in-art'));
    art.appendChild(small);
    const cover = $(art, '.cover-img');
    const [lArtist, lAlbum] = $$(win, '.np-link');

    // The artist's page and the album's, as the links open them.
    const rows = [['Le refrain', '3:36'], ['Paper Moons', '3:52'], ['Orchard Lights', '4:08'], ['Les volets bleus', '2:57'], ['A Letter to the Tide', '3:21']];
    const page = (html, cls) => el(`<div class="panel light page-card ${cls}" style="${K.themeVars(ID, 'light')}"><div class="field"></div><div class="panel-page">${html}</div></div>`);
    const list = (from) => `<div class="rows surface-mist">${rows.slice(from).map(([title, len], i) => K.songRow({ n: i + 1, id: ID, title, sub: 'Odile & the Orchard', len, playing: title === TITLE })).join('')}</div>`;
    const artistPage = K.box(node, page(`<h1 class="page-title">Odile &amp; the Orchard</h1><div class="pills">${K.btn('Play', { kind: 'primary', glyph: 'play' })}${K.btn('Shuffle', { glyph: 'shuffle' })}</div><h2 class="section">Songs</h2>${list(0)}`, 'artist'), 760, 560);
    const albumPage = K.box(node, page(`<div class="alb-head"><span class="alb-cover"><img src="${K.cover(ID)}" alt=""></span><div><h1 class="page-title">Paper Moons</h1><p>Odile &amp; the Orchard · 2026</p><div class="pills">${K.btn('Play', { kind: 'primary', glyph: 'play' })}${K.btn('Shuffle', { glyph: 'shuffle' })}</div></div></div>${list(0)}`, 'album'), 760, 560);

    // The record, once it has left the window.
    const record = K.box(node, `<div class="record"><div class="turn">${K.disc(ID)}</div><div class="sheen"></div></div>`, 660, 660);
    const turning = $(record, '.turn');

    const h1 = K.type(node, 'Crisp, clear lyrics.', { size: 88, y: 58 });
    const s1 = K.type(node, 'Every word lights up as it’s sung.', { size: 38, weight: 400, y: 176, cls: 'sub' });
    const h2 = K.type(node, ['Translations,', 'one tap away.'], { size: 84, x: 112, y: 392, w: 640, align: 'left' });
    const s2 = K.type(node, ['For any song whose lyrics', 'come with one.'], { size: 36, weight: 400, x: 114, y: 604, w: 620, align: 'left', cls: 'sub', lh: 1.3 });
    const h3 = K.type(node, 'Every name is a link.', { size: 88, y: 84 });
    const h4 = K.type(node, 'Let it spin.', { size: 108, x: 122, y: 418, w: 620, align: 'left' });
    const s4 = K.type(node, ['Vinyl turns the artwork', 'into a record.'], { size: 38, weight: 400, x: 126, y: 566, w: 620, align: 'left', cls: 'sub', lh: 1.3 });
    const pro = K.proTag(node, 126, 356);
    const pointer = K.pointer(node);

    // Lines on the bars; words on half beats.
    const START = [-Infinity, at(6, 1), at(8, 1.5), at(10, 1.5), at(12, 1), at(14, 0), at(16, 0), Infinity];
    const TIMES = LINES.map(([l], i) => K.wordTimes(l, START[i], 1 / 3, 0.6));

    const FULL = [0, 0, 1600, 900];
    const LYR = [560, 0, 1600, 776];
    const NAME = [104, 64, 560, 640];
    // [time, where, what of the window shows]
    const way = [
      [at(6, 0), { x: 0, y: 116, z: 0, s: 0.8, ry: 0 }, FULL],
      [at(8, 2.6), { x: 0, y: 116, z: 40, s: 0.81, ry: 0 }, FULL],
      [at(9, 1.4), { x: 318, y: 34, z: 0, s: 1.06, ry: -5 }, LYR],
      [at(11, 2.5), { x: 330, y: 34, z: 30, s: 1.06, ry: -3 }, LYR],
      [at(12, 0.9), { x: -470, y: 92, z: 0, s: 1.16, ry: 6 }, NAME],
      [at(13, 2.75), { x: -478, y: 92, z: 20, s: 1.16, ry: 4 }, NAME],
      [at(14, 0.9), { x: 0, y: 40, z: 0, s: 0.92, ry: 0 }, FULL],
      [at(15, 0), { x: 0, y: 40, z: 20, s: 0.92, ry: 0 }, FULL],
    ];
    function where(t) {
      if (t <= way[0][0]) return [way[0][1], way[0][2]];
      for (let i = 0; i < way.length - 1; i++) {
        const [t0, v0, c0] = way[i];
        const [t1, v1, c1] = way[i + 1];
        if (t < t1) {
          const p = (c0 === c1 ? E.linear : E.glide)((t - t0) / (t1 - t0));
          return [K.between(v0, v1, p), K.mixBox(c0, c1, p)];
        }
      }
      const l = way[way.length - 1];
      return [l[1], l[2]];
    }
    const TAP_T = at(9, 2);
    const HOVER_A = at(12, 1.1);
    const TAP_A = at(12, 1.8);
    const HOVER_B = at(13, 0.4);
    const TAP_B = at(13, 1);
    const TAP_V = at(14, 1);
    const LIFT = at(14, 2.4);
    /** Where a point of the window lies in the frame, for the pointer (without turns). */
    const onScreen = (px, py, v, c) => [960 + v.x + (px - (c[0] + c[2]) / 2) * v.s, 540 + v.y + (py - (c[1] + c[3]) / 2) * v.s];
    return {
      lead: 0.2,
      tail: 0.2,
      render(t) {
        const [v, c] = where(t);
        const come = K.arrive(t, S - 0.15, v, { d: 1.3, dy: 220, dz: -500, rx: 22 });
        const gone = E.leave(seg(t, LIFT + 0.1, LIFT + 0.75));
        const sway = K.sway(t, 0.4, 0.8);
        K.place(W, { ...come, rx: (come.rx || 0) + sway.rx, ry: (come.ry || 0) + sway.ry, z: (come.z || 0) - 700 * gone, y: come.y + 120 * gone, o: come.o * (1 - K.sight(t, LIFT + 0.1, 0.65)) });
        W.crop(c, lerp(22, 30, seg(c[2] - c[0], 1600, 1000)));

        // Show Translations opens them under the lines.
        const tr = E.fluid(seg(t, TAP_T, TAP_T + 0.45));
        toggle(tTool, 'on', t >= TAP_T);
        setStyle(tTool, 'transform', `scale(${K.dip(t, TAP_T, 0.12).toFixed(4)})`);
        K.layCrisp(lyrics, t, { starts: START, times: TIMES, tr });

        // The names: underlined under the pointer, then their pages.
        toggle(lArtist, 'over', t >= HOVER_A && t < HOVER_B - 0.12);
        toggle(lAlbum, 'over', t >= HOVER_B && t < at(13, 2.4));
        const pa = K.arrive(t, TAP_A + 0.04, { x: 236, y: 104, ry: -7, s: 1 }, { d: 0.8, dy: 40, dz: -260, rx: 0, ry: -10 });
        const pb = K.arrive(t, TAP_B + 0.04, { x: 396, y: 134, z: 150, ry: -7, s: 1 }, { d: 0.8, dy: 40, dz: -260, rx: 0, ry: -10 });
        const push = E.glide(seg(t, TAP_B, TAP_B + 0.7));
        K.place(artistPage, K.depart({ ...pa, x: pa.x - 40 * push, z: pa.z - 120 * push, y: pa.y - 34 * push }, t, at(14, -0.05)));
        K.place(albumPage, K.depart(pb, t, at(14, 0)));

        // Vinyl: the artwork rounds into a record.
        toggle(vTool, 'on', t >= TAP_V);
        setStyle(vTool, 'transform', `scale(${K.dip(t, TAP_V, 0.12).toFixed(4)})`);
        const q = E.glide(seg(t, TAP_V, TAP_V + 0.75));
        setStyle(art, 'borderRadius', `${lerp(24, 190, Math.min(1, q * 1.4)).toFixed(1)}px`);
        setStyle(art, 'overflow', q > 0 ? 'visible' : 'hidden');
        setStyle(cover, 'borderRadius', `${lerp(24, 190, Math.min(1, q * 1.4)).toFixed(1)}px`);
        setStyle(cover, 'transform', `scale(${lerp(1, 0.42, q).toFixed(4)})`);
        setStyle(cover, 'opacity', (1 - seg(q, 0.86, 1)).toFixed(3));
        show(small, q > 0.001);
        setStyle(small, 'opacity', Math.min(1, q * 1.6).toFixed(3));
        setStyle(small, 'transform', `scale(${lerp(0.9, 1, q).toFixed(4)}) rotate(${((t - TAP_V - 0.75) * 36 * seg(t, TAP_V + 0.5, TAP_V + 1)).toFixed(2)}deg)`);
        show(art, t < LIFT);

        // It leaves the window, grows, and lies back among the ribbons.
        show(record, t >= LIFT);
        if (t >= LIFT) {
          const [ax, ay] = onScreen(330, 290, v, c);
          const s0 = (380 * v.s) / 660;
          const p = E.glide(seg(t, LIFT, LIFT + 1.25));
          const out = E.leave(seg(t, End - 0.5, End + 0.05));
          K.place(record, {
            x: lerp(ax - 960, 435, p),
            y: lerp(ay - 540, 16, p) - Math.sin(Math.PI * p) * 50,
            z: Math.sin(Math.PI * p) * 160 - 500 * out,
            s: lerp(s0, 1, p),
            rx: 24 * p + Math.sin(t * 0.5) * 1.2 * p,
            ry: -6 * Math.sin(Math.PI * p),
            o: 1 - K.sight(t, End - 0.5, 0.55),
          });
          setStyle(turning, 'transform', `rotate(${((t - TAP_V - 0.75) * 36).toFixed(3)}deg)`);
        }

        K.say(h1, t, S + 0.35, at(9, 0.15));
        K.say(s1, t, S + 0.75, at(9, 0.1), { step: 0.03 });
        K.say(h2, t, at(9, 1), at(12, 0.05));
        K.say(s2, t, at(10, 0), at(12, 0), { step: 0.03 });
        K.say(h3, t, at(12, 0.6), at(14, 0));
        K.say(h4, t, at(15, 0.6), End - 0.05, { step: 0.09, d: 1 });
        K.say(s4, t, at(15, 1.8), End - 0.05, { step: 0.04 });
        K.popIn(pro, t, at(15, 1.2), End - 0.05);

        // The pointer.
        const p1 = onScreen(1486, 39, v, c);
        const p2 = onScreen(214, 588, v, c);
        const p3 = onScreen(392, 588, v, c);
        const p4 = onScreen(1550, 39, v, c);
        const keys = t < at(12) ? [[at(9, 0.9), p1[0] - 150, p1[1] + 190], [TAP_T - 0.12, p1[0], p1[1]]] : t < at(13, 2.6) ? [[at(12, 0.6), p2[0] - 90, p2[1] + 200], [HOVER_A, p2[0], p2[1]], [TAP_A + 0.25, p2[0], p2[1]], [HOVER_B, p3[0], p3[1]]] : [[at(14, 0.2), p4[0] - 180, p4[1] + 210], [TAP_V - 0.12, p4[0], p4[1]]];
        const [a, b] = t < at(12) ? [at(9, 0.9), at(10, 0.8)] : t < at(13, 2.6) ? [at(12, 0.6), at(13, 2.2)] : [at(14, 0.2), at(14, 1.9)];
        K.point(pointer, t, keys, [TAP_T, TAP_A, TAP_B, TAP_V], a, b);
      },
    };
  });
})();
