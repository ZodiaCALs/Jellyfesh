// Jellyfesh v0.1.1 "Refrain" promo, part 3: make it yours (bars 18–30). Any font on the device
// for the whole app; six kinds of glass; the Fluid backdrop; and trying a look before keeping it.
(() => {
  'use strict';
  const { E, seg, lerp, clamp, el, $, $$, show, setStyle, setText, toggle } = K;
  const at = K.at;

  // ---------- Any font (Customize › Typeface) ----------
  const FACES = [
    ['Open Sans', 1, 600],
    ['Fraunces', 1.02, 600],
    ['Caveat', 1.36, 700],
    ['JetBrains Mono', 0.8, 700],
    ['Nunito', 1.04, 800],
    ['Source Serif 4', 1.04, 600],
  ];
  const HOME = ['paper-moons', 'slow-orbit', 'citrus-hour', 'glass-kites', 'fernlight', 'low-tide', 'copper', 'saltglass', 'velvet', 'northern-arcade'];
  const homePage = `<h1 class="page-title">Home</h1><h2 class="section">Recently Added</h2><div class="grid">${HOME.map((id) => K.card(id)).join('')}</div>`;

  K.define('fonts', (node, S, End) => {
    const big = el(`<div class="big-word">${FACES.map(([f, k, w]) => `<span style="font-family:'${f}';font-size:${(212 * k).toFixed(0)}px;font-weight:${w}">Make it yours.</span>`).join('')}</div>`);
    node.appendChild(big);
    const words = $$(big, 'span');
    const FACE_AT = [S - 1, at(18, 1.5), at(18, 2.25), at(19, 0)];

    // Now Playing, since the font is the lyrics' too.
    const LINES = ['Paper wings above the harbour wall', 'Hold the string and never let them fall', 'Every gust a letter from the sea', 'Every knot a promise you gave me', 'Kites over water, higher than the bay', 'Carry the evening a little way'];
    const win = K.playing({ id: 'glass-kites', title: 'Kites Over Water', pane: `<div class="lyrics-mask">${K.crispLines(LINES.map((l) => [l]))}</div>` });
    const lyr = $(win, '.crisp');
    const starts = [-Infinity, at(19, 0.5), at(20, 0.5), at(21, 0.5), Infinity, Infinity];
    const times = LINES.map((l, i) => K.wordTimes(l, starts[i], 0.22, 0.4));
    const W = K.frame(node, win);
    const LIST = ['Caveat', 'Fraunces', 'JetBrains Mono', 'Nunito', 'Open Sans', 'Source Serif 4'];
    const listCard = K.box(node, `<div class="slab type-list" style="${K.themeVars('glass-kites', 'light')}"><b class="tl-title">Typeface</b><span class="tl-search">${K.glyph('search', 18)}Search Fonts</span><p>Fonts on This Device</p><i class="tl-chosen"></i>${LIST.map((f) => `<span class="tl-font" style="font-family:'${f}'">${f}</span>`).join('')}</div>`, 420, 540);
    const chosen = $(listCard, '.tl-chosen');
    const rows = $$(listCard, '.tl-font');
    // The font chosen, by its place in the list.
    const PICKS = [[S, 4], [at(19, 2.2), 1], [at(20, 0.7), 0], [at(20, 2), 3]];
    const h = K.type(node, '{pro} Any font on your device.', { size: 84, y: 60 });
    const s = K.type(node, 'For the whole app, lyrics included.', { size: 38, weight: 400, y: 172, cls: 'sub' });
    const pointer = K.pointer(node);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        // The words change their typeface on the beat.
        const out = K.sight(t, at(19, 0.45), 0.4);
        show(big, out < 1);
        setStyle(big, 'opacity', (1 - out).toFixed(3));
        setStyle(big, 'transform', `translate3d(0, ${(-60 * out).toFixed(1)}px, 0) scale(${(1 + 0.05 * E.drift(seg(t, S, at(19, 1))) + 0.06 * out).toFixed(4)})`);
        words.forEach((w, i) => {
          const a = FACE_AT[i] ?? Infinity;
          const b = FACE_AT[i + 1] ?? Infinity;
          const on = t >= a && t < b;
          show(w, on);
          if (!on) return;
          const p = i === 0 ? E.arrive(seg(t, S + 0.15, S + 1.05)) : E.arrive(seg(t, a, a + 0.35));
          setStyle(w, 'opacity', i === 0 ? K.sight(t, S + 0.15, 0.45).toFixed(3) : '1');
          setStyle(w, 'transform', `translate3d(-50%, ${((1 - p) * (i === 0 ? 70 : 10)).toFixed(2)}px, 0) scale(${lerp(i === 0 ? 1 : 0.97, 1, p).toFixed(4)})`);
          setStyle(w, 'filter', p < 0.98 && i === 0 ? `blur(${((1 - p) * 14).toFixed(1)}px)` : 'none');
        });

        // The whole app takes the font.
        let pick = 0;
        PICKS.forEach(([a], i) => {
          if (t >= a) pick = i;
        });
        const face = LIST[PICKS[pick][1]];
        win.style.setProperty('--face', `'${face}', sans-serif`);
        K.layCrisp(lyr, t, { starts, times });
        const sw = K.sway(t, 1.1, 0.7);
        const v = K.arrive(t, at(19, 0.9), { x: 232, y: 96, z: 0, s: 0.78, ry: -9 + 2 * seg(t, at(19), End), rx: sw.rx }, { d: 1.1, dy: 160, dz: -500, rx: 14, ry: -10 });
        K.place(W, K.depart(v, t, End + 0.05));
        const c = K.arrive(t, at(19, 1.4), { x: -560, y: 104, z: 150, ry: 9 + sw.ry * 0.6, s: 0.96 }, { d: 0.9, dy: 90, dz: -200, rx: 8, ry: 14 });
        K.place(listCard, K.depart(c, t, End + 0.02));
        let y = PICKS[0][1];
        PICKS.forEach(([a, k], i) => {
          if (i) y = lerp(y, k, E.glide(seg(t, a - 0.05, a + 0.35)));
        });
        setStyle(chosen, 'transform', `translate3d(0, ${(y * 58).toFixed(2)}px, 0)`);
        rows.forEach((r, i) => toggle(r, 'on', LIST[i] === face));
        K.say(h, t, at(19, 1.2), End);
        K.say(s, t, at(19, 2), End, { step: 0.03 });
        const py = (k) => 540 + 104 + (-270 + 193 + 58 * k + 26) * 1.04;
        K.point(pointer, t, [[at(19, 1.6), 490, 900], [PICKS[1][0] - 0.1, 500, py(1)], [PICKS[1][0] + 0.3, 500, py(1)], [PICKS[2][0] - 0.1, 500, py(0)], [PICKS[2][0] + 0.2, 500, py(0)], [PICKS[3][0] - 0.1, 500, py(3)]], PICKS.slice(1).map((q) => q[0]), at(19, 1.6), End - 0.1);
      },
    };
  });

  // ---------- Six kinds of glass (Settings › Appearance › Transparency) ----------
  // The Mist grade in each style: tint, alpha, blur (px), saturation.
  const GLASS = [
    ['Standard', [249, 251, 254], 0.42, 26, 1.75, 'low-tide', 'Tidewater Hours'],
    ['Clear', [249, 251, 254], 0.23, 13, 1.5, 'velvet', 'Colour Runs'],
    ['Frosted', [249, 251, 254], 0.48, 41.6, 1.2, 'paper-moons', 'Le refrain'],
    ['Smoked', [143, 147, 151], 0.46, 30, 0.8, 'copper', 'Copper Morning'],
    ['Milky', [246, 251, 255], 0.61, 32.5, 1.1, 'glass-kites', 'Kites Over Water'],
    ['Deep', [226, 246, 255], 0.4, 46.8, 2.3, 'slow-orbit', 'Second Orbit'],
  ];
  K.define('glass', (node, S, End) => {
    const h = K.type(node, '{pro} Six kinds of glass.', { size: 92, y: 70 });
    const PW = 500;
    const PH = 268;
    const GX = 44;
    const GY = 44;
    const panes = GLASS.map(([name, c, a, blur, sat, id, title], i) => {
      const n = K.box(node, `<b>${name}</b><div class="gp-song">${K.chipSong(id, title, K.album(id).artist, 72)}</div><div class="gp-tr">${K.icon('previous', 24)}<span>${K.icon('pause', 26)}</span>${K.icon('next', 24)}<i><u style="width:${[38, 62, 45, 27, 71, 54][i]}%"></u></i></div>`, PW, PH, 'glass-pane');
      n.style.background = `rgba(${c.join(',')},${a})`;
      return K.glass(n, { blur, saturate: sat, radius: 30 });
    });
    return {
      tail: 0.1,
      render(t) {
        K.say(h, t, S - 0.05, End, { d: 0.8 });
        panes.forEach((n, i) => {
          const col = i % 3;
          const row = Math.floor(i / 3);
          const a = S + 0.1 + (col + row * 1.5) * 0.17;
          const x = (col - 1) * (PW + GX);
          const y = 72 + (row - 0.5) * (PH + GY);
          const v = K.arrive(t, a, { x, y: y + Math.sin(t * 0.9 + i * 1.3) * 7, z: 30 * Math.sin(t * 0.5 + i) }, { d: 1.2, dy: 190, dz: -420, rx: 24 });
          K.place(n, K.depart(v, t, End - 0.25 + 0.04 * i, { d: 0.4, dy: -70, dz: 120 }));
        });
      },
    };
  });

  // ---------- Fluid (Settings › Appearance › Now Playing Backdrop) ----------
  const SONGS = [
    ['velvet', 'Colour Runs', ['We were glass in the August heat', 'Every colour running down the street', 'Turn it up and let it shine', 'On the summer we left behind']],
    ['glass-kites', 'Kites Over Water', ['Paper wings above the harbour wall', 'Hold the string and never let them fall', 'Every gust a letter from the sea', 'Every knot a promise you gave me']],
    ['copper', 'Copper Morning', ['Copper morning on the windowsill', 'Half the street is only dreaming still', 'Put the kettle and the record on', 'Let the slow light carry us along']],
  ];
  K.define('fluid', (node, S, End) => {
    const [a0] = SONGS;
    const win = K.playing({ id: a0[0], appearance: 'dark', title: a0[1], backdrop: 'fluid', translate: false, pane: SONGS.map((q, i) => `<div class="lyrics-mask fl-song" data-k="${i}">${K.crispLines(q[2].map((l) => [l]))}</div>`).join('') });
    const W = K.frame(node, win, { dark: true });
    const back = $(win, '.fluid');
    const art = $(win, '.np-art');
    art.innerHTML = SONGS.map((q) => `<img class="cover-img stack" src="${K.cover(q[0])}" alt="">`).join('');
    const covers = $$(art, 'img');
    const lyr = $$(win, '.fl-song');
    const title = $(win, '.np-title');
    const [la, lb] = $$(win, '.np-link');
    const h = K.type(node, ['Colour that', 'drifts with', 'the song.'], { size: 88, x: 112, y: 300, w: 640, align: 'left' });
    const pro = K.proTag(node, 116, 236);
    const card = K.box(node, `<div class="slab motion-card" style="${K.themeVars('glass-kites', 'light')}"><b>Fluid Motion</b>${K.segs(['Calm', 'Flowing', 'Lively'], { w: 138 })}</div>`, 474, 148);
    const segs = $(card, '.slide-seg');
    const pointer = K.pointer(node);
    const SWAP = [S - 5, at(25, 0), at(26, 0)];
    const LIVELY = at(25, 1.5);
    const travel = (t) => lerp(0.11, 0.16, E.glide(seg(t, LIVELY, LIVELY + 0.8)));
    // Turns gone: Flowing takes 28 s for one, Lively 13.
    const turns = (t) => 0.3 + (Math.min(t, LIVELY) - S) / 28 + Math.max(0, t - LIVELY) / 13;
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        let k = 0;
        SWAP.forEach((q, i) => {
          if (t >= q) k = i;
        });
        const p = E.drift(seg(t, SWAP[k], SWAP[k] + 0.7));
        const from = SONGS[Math.max(0, k - 1)][0];
        const to = SONGS[k][0];
        K.dress(win, K.blendVars(from, to, p, 'dark'));
        K.fluid(back, { a: from, b: to, p, look: 'dark', turn: turns(t), travel: travel(t) });
        covers.forEach((c, i) => {
          show(c, i === k || i === k - 1);
          setStyle(c, 'opacity', i === k ? (k === 0 ? 1 : p).toFixed(3) : '1');
        });
        const mid = p > 0.4 || k === 0 ? k : k - 1;
        setText(title, SONGS[mid][1]);
        setText(la, K.album(SONGS[mid][0]).artist);
        setText(lb, K.album(SONGS[mid][0]).title);
        lyr.forEach((l, i) => {
          show(l, i === mid);
          if (i !== mid) return;
          const s0 = SWAP[i] < S ? S - 1.2 : SWAP[i] + 0.2;
          const starts = [s0, s0 + 2.1, s0 + 4.2, Infinity];
          K.layCrisp($(l, '.crisp'), t, { starts, times: SONGS[i][2].map((x, j) => K.wordTimes(x, starts[j], 0.25, 0.4)) });
          setStyle(l, 'opacity', (k === 0 ? 1 : i === k ? seg(p, 0.4, 0.9) : 1 - seg(p, 0, 0.4)).toFixed(3));
        });
        const sw = K.sway(t, 2, 0.8);
        const v = K.arrive(t, S - 0.05, { x: 292, y: 6, z: 0, s: 0.75, ry: -8 + 3 * seg(t, S, End) + sw.ry * 0.4, rx: sw.rx }, { d: 1.2, dy: 120, dz: -600, rx: 10, ry: -16 });
        K.place(W, K.depart(v, t, End + 0.02));
        const c = K.arrive(t, at(24, 1.4), { x: -470, y: 330, z: 130, ry: 5 }, { d: 0.9, dy: 90, dz: -200, rx: 8, ry: 10 });
        K.place(card, K.depart(c, t, End));
        K.slideSeg(segs, t, [[0, 1], [LIVELY, 2]], 138);
        K.say(h, t, S + 0.2, End, { step: 0.08 });
        K.popIn(pro, t, S + 0.6, End);
        K.point(pointer, t, [[at(25, 0.2), 560, 1030], [LIVELY - 0.1, 684, 934]], [LIVELY], at(25, 0.2), at(26, 0.4));
      },
    };
  });

  // ---------- Try a look on the whole app, then keep it or undo ----------
  K.define('tryIt', (node, S, End) => {
    const LOOKS = ['slow-orbit', 'citrus-hour', 'fernlight', 'velvet'];
    const win = K.libraryWindow({ theme: LOOKS[0], active: 'home', page: homePage, bar: { id: 'paper-moons', title: 'Le refrain', liked: true } });
    const W = K.frame(node, win);
    const HUES = ['#3f7fe8', '#e08a1e', '#2f9d5c', '#c13d8d'];
    const card = K.box(node, `<div class="slab look-card"><b>Accent Colour</b><div class="swatches">${HUES.map((c) => `<i style="--c:${c}"></i>`).join('')}</div><b>Corners</b><div class="knob"><i><u></u></i><s></s></div><b>Typeface</b><div class="lk-face"><span>Rounded</span>${K.glyph('down', 18)}</div></div>`, 380, 372);
    const swatches = $$(card, '.swatches i');
    const fill = $(card, '.knob u');
    const thumb = $(card, '.knob s');
    const faceName = $(card, '.lk-face span');
    const bar = K.box(node, `<div class="trial"><div><b>Trying a new look.</b><span>Keep it, or Undo to go back.</span></div>${K.btn('Undo', { id: 'undo' })}${K.btn('Keep', { kind: 'primary', id: 'keep' })}</div>`, 760, 92);
    const trial = $(bar, '.trial');
    const keep = $(bar, '[data-btn="keep"]');
    const h = K.type(node, 'Try a look on the whole app.', { size: 84, y: 58 });
    const s = K.type(node, 'Keep it, or undo. Pro looks are free to try, too.', { size: 38, weight: 400, y: 170, cls: 'sub' });
    const pointer = K.pointer(node);
    const STEP = [at(27, 1.2), at(27, 2.2), at(28, 0.2)];
    const ROUND = [at(28, 1.1), at(28, 2.4)];
    const FACE = at(29, 0);
    const KEEP = at(29, 1);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        let k = 0;
        STEP.forEach((q, i) => {
          if (t >= q) k = i + 1;
        });
        const p = k ? E.drift(seg(t, STEP[k - 1], STEP[k - 1] + 0.45)) : 1;
        const vars = K.blendVars(LOOKS[Math.max(0, k - 1)], LOOKS[k], k ? p : 0, 'light');
        const cs = lerp(1, 0.3, E.glide(seg(t, ROUND[0], ROUND[0] + 0.55))) + lerp(0, 0.95, E.glide(seg(t, ROUND[1] - 0.5, ROUND[1])));
        const face = t >= FACE ? 'Nunito' : 'Inter';
        K.dress(win, `${vars}--cs:${cs.toFixed(3)};--face:'${face}',sans-serif;`);
        K.dress(trial, vars);
        setText(faceName, t >= FACE ? 'Rounded' : 'System');
        setStyle(card.firstElementChild, '--ac', HUES[k]);
        card.firstElementChild.style.setProperty('--ac', HUES[k]);
        swatches.forEach((n, i) => toggle(n, 'on', i === k));
        const f = clamp((cs - 0.3) / 1.4);
        setStyle(fill, 'width', `${(f * 100).toFixed(1)}%`);
        setStyle(thumb, 'left', `${(f * 100).toFixed(1)}%`);
        const sw = K.sway(t, 0.2, 0.7);
        const v = K.arrive(t, S - 0.05, { x: 180, y: 92, z: 0, s: 0.79, ry: -5 + sw.ry * 0.5, rx: sw.rx }, { d: 1.1, dy: 140, dz: -500, rx: 14 });
        K.place(W, K.depart(v, t, End));
        const c = K.arrive(t, S + 0.35, { x: -640, y: 40, z: 130, ry: 8 }, { d: 0.9, dy: 90, dz: -200, rx: 8, ry: 12 });
        K.place(card, K.depart(c, t, End - 0.05));
        const b = K.arrive(t, STEP[0] + 0.12, { x: 60, y: 424, z: 200, s: 0.94 }, { d: 0.75, dy: 110, dz: 0, rx: 0 });
        K.place(bar, K.depart(b, t, KEEP + 0.65, { d: 0.4, dy: 50, dz: 0 }));
        setStyle(keep, 'transform', `scale(${K.dip(t, KEEP, 0.08).toFixed(4)})`);
        K.say(h, t, S + 0.1, End);
        K.say(s, t, S + 0.5, End, { step: 0.03 });
        const sx = (i) => 960 - 640 + (-190 + 34 + 20 + i * 62) * 1.07 + 10;
        const cx = (f) => 960 - 640 + (-190 + 34 + f * 312) * 1.07 + 10;
        const f0 = 0.5;
        K.point(
          pointer,
          t,
          [
            [at(27, 0.5), sx(0) + 40, 760],
            [STEP[0] - 0.12, sx(1), 494],
            [STEP[0] + 0.12, sx(1), 494],
            [STEP[1] - 0.12, sx(2), 494],
            [STEP[1] + 0.12, sx(2), 494],
            [STEP[2] - 0.12, sx(3), 494],
            [STEP[2] + 0.05, sx(3), 494],
            [ROUND[0] - 0.08, cx(f0), 590],
            [ROUND[0] + 0.5, cx(0), 590],
            [ROUND[1] - 0.45, cx(0), 590],
            [ROUND[1], cx(0.68), 590],
            [FACE - 0.05, 370, 690],
            [KEEP - 0.1, 1378, 963],
          ],
          [...STEP, FACE, KEEP],
          at(27, 0.5),
          KEEP + 0.7,
        );
      },
    };
  });
})();
