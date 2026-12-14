// Jellyfesh v0.1.0 "Overture" promo, part 3: the look and Pro. Customize, the same rounded
// corners in every app, the Mac's Now Playing back in its window, five apps, AI Sorting, and
// Jellyfesh Pro unlocked with a code.
(() => {
  'use strict';
  const { E, seg, clamp, lerp, el, $, $$, show, setStyle, setText, toggle, esc, icon, track, fadeIn, fadeOut, during, appear } = K;
  const C = K.C;
  const O = K.O;
  const album = K.album;

  function setSlider(root, id, value, min, max, text) {
    const s = $(root, `.slider[data-id="${id}"]`);
    if (!s) return;
    const f = (value - min) / (max - min);
    setStyle($(s, '.fill'), 'width', `${(f * 100).toFixed(2)}%`);
    setStyle($(s, '.thumb'), 'left', `${(f * 100).toFixed(2)}%`);
    const out = $(root, `[data-out="${id}"]`);
    if (out) setText(out, text);
  }
  function setSeg(root, id, value) {
    $$(root, `.seg[data-id="${id}"] span`).forEach((s) => toggle(s, 'on', s.dataset.v === value));
  }

  // ===== 12. Customize (bars 39–42) =====
  K.define('customize', (node, S, End, at) => {
    const hl = K.headline(node, { pro: true, text: 'Customize.', sub: 'Make Jellyfesh yours.', dark: true, size: 210, subSize: 60, y: 300, grad: true });
    const cam = el('<div class="cam"></div>');
    node.appendChild(cam);
    const song = O.lookSong;
    const THEME = song.album;
    const gridIds = ['citrus-hour', 'velvet', 'paper-moons', 'glasshouse', 'fernlight', 'slow-orbit', 'afterglow', 'glass-kites', 'tin-roof', 'saltglass'];
    const lib = K.libraryWindow({ theme: THEME, appearance: 'dark', active: 'albums', page: `<h1 class="page-title">Albums</h1><div class="grid">${gridIds.map((id) => K.card(id)).join('')}</div>`, bar: { id: song.album, title: song.title, liked: true } });
    const np = K.nowPlayingWindow({ theme: THEME, appearance: 'dark', id: song.album, title: song.title, pane: K.lyricLines(song.lines), backdrop: 'misty', heart: true });
    for (const w of [lib, np]) {
      w.style.left = '0px';
      w.style.top = '0px';
      cam.appendChild(w);
    }
    const npPane = $(np, '.np-pane');
    const sung = el(`<p class="abs sung-line" style="margin:0;left:0;width:1600px;text-align:center;font-size:24px;font-weight:var(--lw);letter-spacing:-0.01em">${K.lyricWords(song.lines[1])}</p>`);
    $(np, '.np').appendChild(sung);
    // The Customize extension's settings (plugins/customize/settings.schema.json).
    const fieldRow = (id, label, control) =>
      `<div class="set-field"><div class="field-head"><span>${esc(label)}</span>${control === 'slider' ? `<span class="slider-out" data-out="${id}"></span>` : ''}</div>${
        control === 'slider'
          ? `<div class="slider wide" data-id="${id}"><span class="rest"><span class="fill"></span></span><span class="thumb"></span></div>`
          : `<div class="seg wide" data-id="${id}">${control.map((o) => `<span data-v="${esc(o)}">${esc(o)}</span>`).join('')}</div>`
      }</div>`;
    const panel = el(`<div class="abs look-panel" style="left:0;top:0;width:430px;${K.themeVars(THEME, 'dark')}"></div>`);
    panel.innerHTML = `<p class="crumbs">Settings › Extensions › <b>Customize</b></p>
      <section class="group look-card"><h2 class="gtitle">Customize</h2>
        <div class="look-group"><p class="gh">Look</p>${fieldRow('corners', 'Corners', 'slider')}${fieldRow('glass', 'Glass', 'slider')}${fieldRow('aurora', 'Aurora', 'slider')}${fieldRow('typeface', 'Typeface', ['System', 'Rounded', 'Serif', 'Monospaced'])}${fieldRow('density', 'Density', ['Compact', 'Standard', 'Roomy'])}</div>
        <div class="lyrics-group"><p class="gh">Lyrics</p>${fieldRow('glow', 'Glow', 'slider')}${fieldRow('highlight', 'Highlight', ['Artwork', 'Accent Colour', 'Custom Colour'])}<p class="gh" style="margin-top:18px">Layout</p>${fieldRow('layout', 'Now Playing', ['Stage', 'Artwork', 'Lyrics'])}${fieldRow('mini', 'Mini-Player', ['Bar', 'Compact', 'Floating'])}</div>
      </section>`;
    node.appendChild(panel);
    const lookGroup = $(panel, '.look-group');
    const lyricsGroup = $(panel, '.lyrics-group');
    const wordsLine = el(`<div class="look-words">${['Corners', 'Glass', 'Aurora', 'Type', 'Lyrics', 'Layout'].map((w) => `<span>${w}</span>`).join('<i>·</i>')}</div>`);
    node.appendChild(wordsLine);
    const wordNodes = $$(wordsLine, 'span');
    const WORD_AT = [at(4), at(5.2), at(6), at(6.8), at(8.4), at(10)];

    const FACES = { System: "'Inter', sans-serif", Rounded: "'Nunito', sans-serif", Serif: "'Source Serif 4', serif", Monospaced: "'JetBrains Mono', monospace" };
    const corners = track([[at(4), 1], [at(4.5), 0], [at(4.6), 0], [at(5.0), 2], [at(5.05), 2], [at(5.3), 1.25]]);
    const glass = track([[at(5.2), 1], [at(5.6), 0], [at(5.65), 0], [at(6.0), 1]]);
    const aurora = track([[at(6.0), 0.75], [at(6.25), 1], [at(6.3), 1], [at(6.6), 0], [at(6.65), 0], [at(6.9), 0.75]]);
    const faceAt = (t) => (t < at(6.8) ? 'System' : t < at(7.1) ? 'Rounded' : t < at(7.4) ? 'Serif' : t < at(7.7) ? 'Monospaced' : 'System');
    const glow = track([[at(8.4), 0], [at(9), 1]]);
    const highlightAt = (t) => (t < at(9) ? 'Artwork' : t < at(9.5) ? 'Accent Colour' : 'Custom Colour');
    const layoutAt = (t) => (t < at(10) ? 'Stage' : t < at(10.8) ? 'Artwork' : t < at(11.5) ? 'Lyrics' : 'Stage');
    const lineTimes = song.lines.map((l, i) => K.wordTimes(l, at(8) + i * 1.2, 0.15, 0.3));
    const active = (t) => (t < at(10) ? 0 : t < at(12) ? 1 : 2);
    const moves = [[at(9.9), 0, 1]];
    const LAYOUT = {
      Stage: { art: [140, 100, 380], titles: [140, 512, 0], pane: [584, 1], sung: 0 },
      Artwork: { art: [560, 96, 480], titles: [800, 600, 1], pane: [584, 0], sung: 1 },
      Lyrics: { art: [140, 96, 72], titles: [228, 105, 0], pane: [140, 1], sung: 0 },
    };
    function layoutValues(t) {
      const keys = [[at(10), 'Stage', 'Artwork'], [at(10.8), 'Artwork', 'Lyrics'], [at(11.5), 'Lyrics', 'Stage']];
      let from = 'Stage';
      let to = 'Stage';
      let p = 0;
      for (const [time, a, b] of keys) {
        if (t >= time) {
          from = a;
          to = b;
          p = E.fluid(seg(t, time, time + 0.45));
        }
      }
      const A = LAYOUT[from];
      const B = LAYOUT[to];
      return { art: K.mix(A.art, B.art, p), titles: K.mix(A.titles, B.titles, p), pane: K.mix(A.pane, B.pane, p), sung: lerp(A.sung, B.sung, p), from, to, p };
    }
    const camTrack = track([
      [at(2.6), [1140, 490, 0.76]],
      [at(3.6), [1140, 450, 0.8], E.inout],
      [at(7.6), [1130, 450, 0.815], E.inout],
      [at(8.2), [1140, 450, 0.8], E.inout],
      [at(12), [1132, 450, 0.818]],
    ]);
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const hOut = E.inout(seg(t, at(2.4), at(3.0)));
      setStyle(hl, 'opacity', (1 - hOut).toFixed(3));
      setStyle(hl, 'transform', `translate3d(0, ${(-60 * hOut).toFixed(1)}px, 0)`);
      show(hl, hOut < 1);
      const inP = E.fluid(seg(t, at(2.6), at(3.5)));
      show(cam, t > at(2.55));
      setStyle(cam, 'opacity', inP.toFixed(3));
      K.camera(cam, camTrack(t));
      setStyle(lib, 'transform', `translate3d(0, ${((1 - inP) * 70).toFixed(1)}px, 0)`);
      const cs = corners(t);
      const gl = glass(t);
      const au = aurora(t);
      const face = faceAt(t);
      for (const w of [lib, np]) {
        w.style.setProperty('--cs', cs.toFixed(3));
        w.style.setProperty('--gl', gl.toFixed(3));
        w.style.setProperty('--glow', au.toFixed(3));
        w.style.setProperty('--face', FACES[face]);
      }
      setSlider(panel, 'corners', cs, 0, 2, cs.toFixed(2));
      setSlider(panel, 'glass', gl, 0, 1, gl.toFixed(2));
      setSlider(panel, 'aurora', au, 0, 1, au.toFixed(2));
      setSeg(panel, 'typeface', face);
      setSeg(panel, 'density', 'Standard');
      const toNp = E.inout(seg(t, at(7.8), at(8.2)));
      show(lib, toNp < 1);
      show(np, toNp > 0);
      setStyle(np, 'opacity', toNp.toFixed(3));
      const pIn = E.fluid(seg(t, at(2.9), at(3.7)));
      show(panel, pIn > 0.001);
      setStyle(panel, 'opacity', pIn.toFixed(3));
      setStyle(panel, 'transform', `translate3d(${(1410 + (1 - pIn) * 40).toFixed(1)}px, 150px, 0) scale(1.1)`);
      show(lookGroup, toNp < 0.5);
      show(lyricsGroup, toNp >= 0.5);
      const gOp = toNp < 0.5 ? 1 - toNp * 2 : (toNp - 0.5) * 2;
      setStyle(lookGroup, 'opacity', gOp.toFixed(3));
      setStyle(lyricsGroup, 'opacity', gOp.toFixed(3));
      const gw = glow(t);
      const hlName = highlightAt(t);
      const lay = layoutAt(t);
      setSlider(panel, 'glow', gw, 0, 1, gw.toFixed(2));
      setSeg(panel, 'highlight', hlName);
      setSeg(panel, 'layout', lay);
      setSeg(panel, 'mini', 'Bar');
      const custom = '#ffe08a';
      const hlColour = hlName === 'Artwork' ? 'var(--jf-ink-90)' : hlName === 'Accent Colour' ? 'var(--jf-accent-text)' : custom;
      np.style.setProperty('--hl', hlColour);
      np.style.setProperty('--lglow', gw.toFixed(3));
      if (toNp > 0) {
        const L = layoutValues(t);
        const art = $(np, '.np-art');
        setStyle(art, 'left', `${L.art[0].toFixed(1)}px`);
        setStyle(art, 'top', `${L.art[1].toFixed(1)}px`);
        setStyle(art, 'width', `${L.art[2].toFixed(1)}px`);
        setStyle(art, 'height', `${L.art[2].toFixed(1)}px`);
        const titles = $(np, '.np-titles');
        const centred = L.titles[2];
        setStyle(titles, 'left', `${L.titles[0].toFixed(1)}px`);
        setStyle(titles, 'top', `${L.titles[1].toFixed(1)}px`);
        setStyle(titles, 'transform', `translateX(${(-50 * centred).toFixed(2)}%)`);
        setStyle(titles, 'alignItems', centred > 0.5 ? 'center' : 'flex-start');
        setStyle(titles, 'textAlign', centred > 0.5 ? 'center' : 'start');
        setStyle(npPane, 'left', `${L.pane[0].toFixed(1)}px`);
        setStyle(npPane, 'width', `${(1460 - L.pane[0]).toFixed(1)}px`);
        setStyle(npPane, 'opacity', L.pane[1].toFixed(3));
        const wide = L.to === 'Lyrics' ? L.p : L.from === 'Lyrics' ? 1 - L.p : 0;
        setStyle(npPane, 'top', `${(78 + 110 * wide).toFixed(1)}px`);
        setStyle(npPane, 'height', `${(694 - 110 * wide).toFixed(1)}px`);
        setStyle(sung, 'opacity', L.sung.toFixed(3));
        setStyle(sung, 'top', `${(L.titles[1] + 92).toFixed(1)}px`);
        show(sung, L.sung > 0.01);
        K.layLines(npPane, t, { active, moves });
        $$(npPane, '.lyric-line').forEach((l, i) => K.sweep(l, lineTimes[i], t));
        const k = active(t);
        if (sung.dataset.k !== String(k)) {
          sung.innerHTML = K.lyricWords(song.lines[k]);
          sung.dataset.k = String(k);
        }
        K.sweep(sung, lineTimes[k], t);
        setStyle(sung, 'textShadow', `0 0 ${(18 * gw).toFixed(1)}px color-mix(in srgb, ${hlColour} ${(gw * 60).toFixed(0)}%, transparent)`);
      }
      // The words under the screens, each lit while it changes.
      const wl = fadeIn(t, at(3.6), 0.5);
      setStyle(wordsLine, 'opacity', wl.toFixed(3));
      show(wordsLine, wl > 0.001);
      let cur = -1;
      WORD_AT.forEach((a, i) => {
        if (t >= a) cur = i;
      });
      wordNodes.forEach((w, i) => toggle(w, 'on', i === cur));
    };
  });

  // ===== 13. Rounded corners (bars 42–44) =====
  K.define('corners', (node, S, End, at) => {
    const hl = K.headline(node, { eyebrow: 'New', text: 'Rounder, everywhere.', dark: false, size: 120, y: 56 });
    const caps = K.captions(node, [[at(0.7), End - 0.1, 'The same corners in every app.']], { dark: false, y: 276, size: 44 });
    const theme = 'paper-moons';
    const a = album('glass-kites');
    // Each demo: the part, before (squarer) and after (v0.1.0's radii), and where it changed.
    const DEMOS = [
      ['Segmented controls', 'Every app', `<div class="d-seg"><span class="on">Lyrics</span><span>Queue</span><span>Info</span></div>`],
      ['Capsule player', 'macOS', `<div class="d-capsule"><span class="d-cover"><img src="${K.cover('glass-kites')}" alt=""></span><span class="d-lines"><b>Kites Over Water</b><i>${esc(a.artist)}</i></span><span class="d-play">${icon('pause', 18)}</span><span class="d-next">${icon('next', 18)}</span></div>`],
      ['Player bar', 'Linux', `<div class="d-bar"><span class="d-open"><span class="d-cover"><img src="${K.cover('fernlight')}" alt=""></span><span class="d-lines"><b>Fernlight</b><i>Aster Holm</i></span></span></div>`],
      ['Dock card', 'Linux, phone size', `<div class="d-dock"><span class="d-line"><span></span></span><span class="d-tr">${icon('previous', 18)}<span class="d-play">${icon('pause', 18)}</span>${icon('next', 18)}</span></div>`],
      ['Source cards', 'Windows', `<div class="d-card"><b>Navidrome</b><i>Signed in as ${esc(O.navidrome.account)}</i></div><div class="d-row">${icon('plus', 18)}Add a Source</div>`],
      ['Notices', 'Android', `<div class="d-notice">${icon('check', 18)}Signed in as ${esc(O.jellyfin.account)}.</div>`],
    ];
    const grid = el(`<div class="demos" style="${K.themeVars(theme, 'light')}">${DEMOS.map(([t1, t2, html]) => `<div class="demo"><div class="demo-stage">${html}</div><p class="d-t">${t1}</p><p class="d-p">${t2}</p></div>`).join('')}</div>`);
    node.appendChild(grid);
    const demos = $$(grid, '.demo');
    // Before → after, in px (999 is a capsule).
    const R = [
      [['.d-seg', 8, 999], ['.d-seg span', 5, 999]],
      [['.d-capsule', 12, 999], ['.d-capsule .d-cover', 6, 999]],
      [['.d-bar .d-cover', 4, 12], ['.d-open', 6, 16]],
      [['.d-dock', 24, 32]],
      [['.d-card', 10, 16], ['.d-row', 10, 8]],
      [['.d-notice', 8, 999]],
    ];
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      caps(t);
      demos.forEach((d, i) => {
        const a0 = at(0.6) + i * 0.12;
        appear(d, E.expo(seg(t, a0, a0 + 0.8)), { dy: 40, s0: 0.96 });
        const m = E.spring(seg(t, at(2.2) + i * 0.5, at(2.2) + i * 0.5 + 0.5));
        for (const [sel, r0, r1] of R[i]) {
          for (const n of $$(d, sel)) {
            const h = n.offsetHeight / 2;
            const from = Math.min(r0, h);
            const to = Math.min(r1, h);
            setStyle(n, 'borderRadius', `${Math.max(0, lerp(from, to, m)).toFixed(2)}px`);
          }
        }
        toggle(d, 'done', m > 0.5);
      });
    };
  });

  // ===== 14. The Mac's Now Playing, back in its window (bars 44–46) =====
  K.define('mac', (node, S, End, at) => {
    const song = O.macSong;
    const hl = K.headline(node, { eyebrow: 'New', text: 'Now Playing on the Mac.', dark: true, size: 116, y: 52 });
    const caps = K.captions(node, [[at(0.7), End - 0.1, 'Every button back in its window.']], { dark: true, y: 268, size: 44 });
    const info = `<div class="info-pane" style="display:none"><h2 class="section">About This Song</h2><dl>${[['Title', song.title], ['Artist', album(song.album).artist], ['Album', album(song.album).title], ['Year', '2025'], ['Length', '3:27'], ['Format', 'ALAC · 16-bit · 44.1 kHz']]
      .map(([k, v]) => `<dt>${esc(k)}</dt><dd>${esc(v)}</dd>`)
      .join('')}</dl>${K.btn('Get Info', { glyph: 'info', id: 'getinfo' })}</div>`;
    const win = K.nowPlayingWindow({ theme: song.album, appearance: 'dark', id: song.album, title: song.title, pane: `<div class="mac-lyrics">${K.lyricLines(song.lines)}</div>${info}`, heart: false, mini: true });
    win.classList.add('mac-win');
    const box = el('<div class="abs" style="left:0;top:0;transform-origin:0 0"></div>');
    box.appendChild(win);
    const label = el('<div class="win-label on-dark">macOS</div>');
    box.appendChild(label);
    node.appendChild(box);
    const segs = $$(win, '.segmented span');
    const lyr = $(win, '.mac-lyrics');
    const infoPane = $(win, '.info-pane');
    const heart = $(win, '.np-heart');
    const mini = $(win, '.np-mini');
    const getInfo = $(win, '[data-btn="getinfo"]');
    const dock = $(win, '.dock');
    const pane = $(win, '.np-pane');
    // Callouts: what came back or came new.
    const callouts = [
      ['The mini player button', () => [mini, 'below']],
      ['The heart, for every song', () => [heart, 'right']],
      ['New in Info', () => [getInfo, 'right']],
    ].map(([text, where]) => {
      const n = el(`<div class="callout">${esc(text)}</div>`);
      node.appendChild(n);
      return { n, where };
    });
    K.layLines(pane, S, { active: () => 0, moves: [] });
    const SC = 0.66;
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      caps(t);
      // The window narrows: its parts stay inside, the mini player button at its top right.
      const r = E.inout(seg(t, at(2.6), at(3.8)));
      const W = lerp(1600, 1240, r);
      setStyle(win, 'width', `${W.toFixed(1)}px`);
      setStyle(dock, 'width', `${(W - 280).toFixed(1)}px`);
      setStyle(pane, 'width', `${(W - 724).toFixed(1)}px`);
      const p = E.expo(seg(t, at(0.3), at(1.5)));
      const x = 960 - (W / 2) * SC;
      const y = 352 + (1 - p) * 120;
      show(box, t > at(0.25));
      setStyle(box, 'opacity', E.fluid(seg(t, at(0.3), at(1))).toFixed(3));
      setStyle(box, 'transform', `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) perspective(2400px) rotateX(${((1 - p) * 12).toFixed(2)}deg) scale(${SC})`);
      setStyle(label, 'left', '0px');
      setStyle(label, 'width', `${W.toFixed(1)}px`);
      // Lyrics, then Info with Get Info.
      const toInfo = t >= at(2.2);
      segs.forEach((s) => toggle(s, 'on', s.dataset.pane === (toInfo ? 'Info' : 'Lyrics')));
      const ip = E.inout(seg(t, at(2.2), at(2.6)));
      setStyle(lyr, 'opacity', (1 - ip).toFixed(3));
      setStyle(infoPane, 'opacity', ip.toFixed(3));
      show(infoPane, ip > 0);
      // The heart beside the title.
      K.press(heart, t, at(4.2), 0.2);
      const liked = t >= at(4.3);
      toggle(heart, 'on', liked);
      if (heart.dataset.liked !== String(liked)) {
        heart.innerHTML = icon(liked ? 'heart-filled' : 'heart', 24);
        heart.dataset.liked = String(liked);
      }
      callouts.forEach(({ n, where }, i) => {
        const [target, side] = where();
        const a = at(4.6) + i * 0.3;
        const cp = E.fluid(seg(t, a, a + 0.45));
        show(n, cp > 0.001);
        if (cp <= 0.001) return;
        const rect = target.getBoundingClientRect();
        const cx = side === 'below' ? rect.left + rect.width / 2 : rect.right + 16;
        const cy = side === 'below' ? rect.bottom + 16 : rect.top + rect.height / 2;
        setStyle(n, 'opacity', cp.toFixed(3));
        setStyle(n, 'transform', side === 'below' ? `translate3d(${(cx - n.offsetWidth / 2).toFixed(1)}px, ${(cy + (1 - cp) * 8).toFixed(1)}px, 0)` : `translate3d(${(cx + (1 - cp) * 8).toFixed(1)}px, ${(cy - n.offsetHeight / 2).toFixed(1)}px, 0)`);
      });
    };
  });

  /** A phone's Now Playing (Android: the dock card, one view at a time). */
  function phoneScreen(theme, title) {
    const a = album(theme);
    return el(`<div class="abs" style="inset:0;${K.themeVars(theme, 'dark')};background:var(--jf-sky);overflow:hidden">
      <img class="backdrop" src="../assets/backdrops/${theme}-dark.png" alt="" style="position:absolute;inset:0;width:100%;height:100%;object-fit:cover">
      <div class="abs" style="left:10px;right:10px;top:22px;aspect-ratio:1;border-radius:10px;overflow:hidden;box-shadow:0 10px 24px rgba(0,0,0,0.45)"><img class="cover-img" src="${K.cover(theme)}" alt=""></div>
      <div class="abs" style="left:11px;top:140px;color:var(--jf-ink-90);font-size:10px;font-weight:700;white-space:nowrap">${esc(title)}</div>
      <div class="abs" style="left:11px;top:154px;color:var(--jf-ink-70);font-size:7px;font-weight:500;white-space:nowrap">${esc(a.artist)}</div>
      <div class="abs" style="left:8px;right:8px;bottom:12px;height:72px;border-radius:16px;background:var(--jf-tint-veil);box-shadow:inset 0 0 0 1px var(--jf-glass-edge-soft)">
        <div class="abs" style="left:12px;right:12px;top:14px;height:3px;border-radius:2px;background:var(--jf-ink-30)"><div style="width:38%;height:100%;border-radius:2px;background:var(--jf-ink-90)"></div></div>
        <div class="abs" style="left:0;right:0;top:30px;display:flex;justify-content:center;align-items:center;gap:14px;color:var(--jf-ink-90)">${icon('previous', 14)}<span style="width:30px;height:30px;border-radius:50%;background:var(--jf-accent);color:var(--jf-on-accent);display:grid;place-items:center">${icon('pause', 15)}</span>${icon('next', 14)}</div>
      </div>
    </div>`);
  }

  // ===== 15. One Jellyfesh, five apps (bars 46–48) =====
  K.define('platforms', (node, S, End, at) => {
    const hl = K.headline(node, { text: 'One Jellyfesh. Five apps.', dark: false, size: 128, y: 120 });
    const caps = K.captions(node, [[at(5.4), End - 0.1, 'The same places, words and layout, over one Rust core.']], { dark: false, y: 870, size: 42 });
    const tiles = [
      { name: 'macOS', kit: 'SwiftUI', w: 352, h: 198, kind: 'library', theme: 'paper-moons', appearance: 'light' },
      { name: 'Windows', kit: 'WinUI 3', w: 352, h: 198, kind: 'np', theme: 'slow-orbit', appearance: 'dark' },
      { name: 'Linux', kit: 'GTK 4', w: 352, h: 198, kind: 'albums', theme: 'fernlight', appearance: 'light' },
      { name: 'Android', kit: 'Jetpack Compose', w: 138, h: 284, kind: 'phone', theme: 'citrus-hour', appearance: 'dark' },
      { name: 'Web', kit: 'Svelte · WebAssembly', w: 352, h: 198, kind: 'discover', theme: 'glass-kites', appearance: 'light' },
    ];
    const gap = 40;
    const total = tiles.reduce((s, x) => s + x.w, 0) + gap * (tiles.length - 1);
    let x = (1920 - total) / 2;
    const built = tiles.map((tile, i) => {
      const box = el(`<div class="abs" style="left:${x}px;top:${560 - tile.h / 2}px;width:${tile.w}px;height:${tile.h}px"></div>`);
      const frame = el(`<div class="device" style="inset:0;border-radius:${tile.kind === 'phone' ? 22 : 12}px;box-shadow:0 0 0 1px rgba(20,30,60,0.10),0 26px 60px -22px rgba(30,40,90,0.45),0 8px 20px rgba(30,40,90,0.12)"></div>`);
      box.appendChild(frame);
      let inner;
      if (tile.kind === 'phone') inner = phoneScreen(tile.theme, 'Citrus Hour');
      else if (tile.kind === 'np') inner = K.nowPlayingWindow({ theme: tile.theme, id: tile.theme, title: 'Second Orbit', pane: K.lyricLines(['We go round and round the quiet sun', 'Count the satellites before we sleep', 'Every one a promise that we keep']), heart: true });
      else if (tile.kind === 'library')
        inner = K.libraryWindow({ theme: tile.theme, active: 'home', page: `<h1 class="page-title">Home</h1><p class="summary">1,204 songs · 96 albums · 41 artists</p><h2 class="section">Recently Added</h2><div class="grid">${['paper-moons', 'velvet', 'copper', 'weightless', 'moth-light'].map((id) => K.card(id)).join('')}</div>`, bar: { id: 'paper-moons', title: 'Paper Moons', liked: true } });
      else if (tile.kind === 'albums')
        inner = K.libraryWindow({ theme: tile.theme, active: 'albums', page: `<h1 class="page-title">Albums</h1><div class="grid">${['fernlight', 'low-tide', 'northern-arcade', 'signal-fires', 'night-ferry', 'glasshouse', 'afterglow', 'velvet', 'copper', 'saltglass'].map((id) => K.card(id)).join('')}</div>`, bar: { id: 'fernlight', title: 'Fernlight' } });
      else
        inner = K.libraryWindow({ theme: tile.theme, active: 'sources', web: true, page: `<h1 class="page-title">Navidrome</h1><h2 class="section">Recently Added</h2><div class="row-shelf">${O.discover.recentlyAdded.map((id) => K.card(id)).join('')}</div><h2 class="section" style="margin-top:12px">Random</h2><div class="row-shelf">${O.discover.random.map((id) => K.card(id)).join('')}</div>`, bar: { id: 'glass-kites', title: 'Kites Over Water' } });
      if (tile.kind !== 'phone') {
        inner.style.transformOrigin = '0 0';
        inner.style.transform = `scale(${tile.w / 1600})`;
        inner.style.borderRadius = '0';
        inner.style.boxShadow = 'none';
      }
      frame.appendChild(inner);
      const label = el(`<div class="device-label" style="left:${x - 50}px;width:${tile.w + 100}px;top:${560 + 284 / 2 + 26}px">${tile.name}<small>${tile.kit}</small></div>`);
      node.appendChild(box);
      node.appendChild(label);
      x += tile.w + gap;
      return { box, label, start: at(1 + i * 0.75) };
    });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      caps(t);
      for (const b of built) {
        const p = E.spring(seg(t, b.start, b.start + 0.55));
        const o = E.fluid(seg(t, b.start, b.start + 0.35));
        setStyle(b.box, 'opacity', o.toFixed(3));
        setStyle(b.box, 'transform', `translate3d(0, ${((1 - p) * 40).toFixed(1)}px, 0) scale(${(0.9 + 0.1 * p).toFixed(4)})`);
        const l = E.fluid(seg(t, b.start + 0.1, b.start + 0.5));
        setStyle(b.label, 'opacity', l.toFixed(3));
        setStyle(b.label, 'transform', `translate3d(0, ${((1 - l) * 12).toFixed(1)}px, 0)`);
      }
      const push = E.inout(seg(t, at(4), End));
      setStyle(node, 'transform', `scale(${(1 + 0.03 * push).toFixed(4)})`);
    };
  });

  // ===== 16. AI Sorting (bars 48–51) =====
  K.define('sorting', (node, S, End, at) => {
    const theme = 'citrus-hour';
    const P = O.playlist;
    const hl = K.headline(node, { pro: true, text: 'AI Sorting.', sub: 'Group a playlist by language, singer, style or mood.', dark: false, size: 180, subSize: 52, y: 300 });
    const caps = K.captions(
      node,
      [
        [at(4.1), at(8.2), 'All on your device.'],
        [at(8.2), End - 0.1, 'Then sort it, or make a playlist for each group.'],
      ],
      { dark: false, y: 212, size: 46 },
    );
    const groupsHtml = (groups, cls) => `<ul class="groups ${cls}">${groups.map(([n, c]) => `<li><span class="name">${esc(n)}</span><span class="count">${c} songs</span></li>`).join('')}</ul>`;
    const body = `<div class="sort2"><div class="by"><span class="slabel">Group By</span><div class="seg">${['Language', 'Singer', 'Style', 'Mood'].map((f) => `<span data-v="${f}">${f}</span>`).join('')}</div></div>
      <div class="sorting-step"><p class="line"></p><div class="progress"><span></span></div></div>
      ${groupsHtml(O.languageGroups, 'lang')}${groupsHtml(O.moodGroups, 'mood')}
      <div class="sheet-actions">${K.btn('Done')}${K.btn('Make a Playlist for Each Group', { id: 'make' })}${K.btn('Sort Playlist', { kind: 'primary' })}</div></div>`;
    const sheetBox = el(`<div class="abs sheet-float" style="left:560px;top:330px;${K.themeVars(theme, 'light')}">${K.sheet(`Sort “${P.name}”`, body, { width: 680 })}</div>`);
    node.appendChild(sheetBox);
    const segs = $$(sheetBox, '.seg span');
    const line = $(sheetBox, '.line');
    const bar = $(sheetBox, '.progress span');
    const stepBox = $(sheetBox, '.sorting-step');
    const lang = $(sheetBox, '.groups.lang');
    const mood = $(sheetBox, '.groups.mood');
    const make = $(sheetBox, '[data-btn="make"]');
    // The playlists made, one for each group: "{name} – {group}".
    const made = O.moodGroups.slice(0, 4).map(([g], i) => {
      const ids = [['paper-moons', 'glass-kites'], ['velvet', 'citrus-hour'], ['afterglow', 'signal-fires'], ['tin-roof', 'low-tide']][i];
      const n = el(`<div class="made-card" style="${K.themeVars(theme, 'light')}"><span class="mosaic"><img src="${K.cover(ids[0])}" alt=""><img src="${K.cover(ids[1])}" alt=""></span><span class="mt">${esc(P.name)} – ${esc(g)}</span><span class="ms">${O.moodGroups[i][1]} songs</span></div>`);
      node.appendChild(n);
      return n;
    });
    const fine = K.footnote(node, 'Grouping by mood downloads a text model once and needs the apps; Jellyfesh Web groups by language, singer and tagged style.', { dark: false });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const lp = K.lift(hl, t, at(3.0), at(3.9), -250, 0.5);
      $$(hl, '.hl-sub, .hl-eyebrow').forEach((n) => setStyle(n, 'opacity', (1 - clamp(lp * 2.2)).toFixed(3)));
      caps(t);
      const slide = E.inout(seg(t, at(9.0), at(9.8)));
      K.float(sheetBox, t, at(3.4), { dy: 100, tilt: 14, scale: 1.3, x: -330 * slide, drift: 5 });
      // Language first, then Mood.
      const byMood = t >= at(7);
      segs.forEach((s) => toggle(s, 'on', s.dataset.v === (byMood ? 'Mood' : 'Language')));
      const runs = [[at(4.4), at(5.8), 0, 100], [at(7.1), at(7.9), 0, 100]];
      let running = null;
      for (const [a, b, p0, p1] of runs) if (t >= a && t < b) running = lerp(p0, p1, E.inout(seg(t, a, b)));
      show(stepBox, running !== null);
      if (running !== null) {
        setText(line, `Sorting… ${Math.round(running)}%`);
        setStyle(bar, 'width', `${running.toFixed(1)}%`);
      }
      show(lang, t >= at(5.8) && t < at(7.1));
      show(mood, t >= at(7.9));
      $$(lang, 'li').forEach((li, i) => appear(li, E.fluid(seg(t, at(5.8) + i * 0.07, at(6.2) + i * 0.07)), { dy: 10, s0: 1 }));
      $$(mood, 'li').forEach((li, i) => appear(li, E.fluid(seg(t, at(7.9) + i * 0.07, at(8.3) + i * 0.07)), { dy: 10, s0: 1 }));
      K.press(make, t, at(8.8));
      made.forEach((m, i) => {
        const a = at(9.3) + i * 0.25;
        const p = E.expo(seg(t, a, a + 0.8));
        show(m, p > 0.001);
        setStyle(m, 'opacity', E.fluid(seg(t, a, a + 0.4)).toFixed(3));
        setStyle(m, 'transform', `translate3d(${(1290 + (1 - p) * -260).toFixed(1)}px, ${(352 + i * 150).toFixed(1)}px, 0) scale(${lerp(0.8, 1, p).toFixed(4)})`);
      });
      fine(t, at(4.4), End);
    };
  });

  // ===== 17. Jellyfesh Pro, unlocked with a code (bars 51–54) =====
  K.define('pro', (node, S, End, at) => {
    const theme = 'weightless';
    const glowLayer = el('<div class="abs pro-glow" style="inset:0"></div>');
    node.appendChild(glowLayer);
    const hl = K.headline(node, { text: 'Jellyfesh Pro.', dark: true, size: 190, y: 300, grad: true });
    const three = el(`<div class="hl-box on-dark" style="top:540px;left:110px;width:1700px"><div class="hl-sub" style="font-size:66px;color:rgba(247,248,252,0.92);font-weight:650">${K.words('AI Lyrics. AI Sorting. Customize.')}</div></div>`);
    node.appendChild(three);
    const caps = K.captions(
      node,
      [
        [at(4.1), at(8.2), 'Unlocked with a code.'],
        [at(8.2), End - 0.1, 'Everything else is free. Radio, downloads and QR sign-in included.'],
      ],
      { dark: true, y: 228, size: 46 },
    );
    const code = O.proCode;
    const panel = el(`<div class="panel dark" style="left:510px;top:372px;width:900px;height:300px;${K.themeVars(theme, 'dark')}"><div class="field"></div><div class="panel-page">
      <p class="crumbs2">Settings › Extensions</p>
      ${K.group('Jellyfesh Pro', `<p class="pro-status">AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.</p><div class="pills pro-actions">${K.btn('Enter Code…', { kind: 'primary', id: 'enter' })}</div><p class="links"><span>Licence Agreement</span><span>Privacy Policy</span><span>Terms of Sale</span></p>`)}
    </div></div>`);
    node.appendChild(panel);
    const enter = $(panel, '[data-btn="enter"]');
    const status = $(panel, '.pro-status');
    const actions = $(panel, '.pro-actions');
    // Enter Code (CodeSheet.svelte).
    const codeSheet = el(`<div class="abs" style="inset:0;${K.themeVars(theme, 'dark')}"><div class="scrim2"></div><div class="abs sheet-float" style="left:700px;top:380px">${K.sheet(
      'Enter Code',
      `<div class="code-form"><label>Code</label><span class="input mono"><span class="typed"></span><span class="ph">XXXXX-XXXXX-XXXXX-XXXXX</span><i class="caret"></i></span><div class="sheet-actions">${K.btn('Cancel')}${K.btn('Activate', { kind: 'primary', id: 'activate' })}</div></div>`,
      { width: 520 },
    )}</div></div>`);
    node.appendChild(codeSheet);
    const codeFloat = $(codeSheet, '.sheet-float');
    const codeScrim = $(codeSheet, '.scrim2');
    const typed = $(codeSheet, '.typed');
    const ph = $(codeSheet, '.ph');
    const caret = $(codeSheet, '.caret');
    const activate = $(codeSheet, '[data-btn="activate"]');
    const toast = el(`<div class="toast2" style="${K.themeVars(theme, 'dark')}">${icon('check', 20)}Jellyfesh Pro is on.</div>`);
    node.appendChild(toast);
    const fine = K.footnote(node, 'Enter a code in Settings › Extensions › Jellyfesh Pro. The apps take codes; they don’t sell them.', { dark: true });
    return (t) => {
      const g = fadeIn(t, S, 1.2, E.soft);
      setStyle(glowLayer, 'opacity', (g * (0.85 + 0.15 * Math.sin(t * 1.3))).toFixed(3));
      K.title(hl, t, at(0) + 0.05);
      K.riseWords(three, t, at(1.5), 0.25, 0.7);
      const lp = K.lift(hl, t, at(3.3), at(4.1), -215, 0.6);
      setStyle(three, 'opacity', (1 - clamp(lp * 2)).toFixed(3));
      show(three, lp < 0.5);
      caps(t);
      K.float(panel, t, at(4.0), { dy: 100, tilt: 14, scale: 1.16, drift: 5 });
      K.press(enter, t, at(5));
      // The sheet, the code typed in, Activate, Checking…
      const sp = E.fluid(seg(t, at(5.2), at(5.6))) * (1 - E.inout(seg(t, at(8.1), at(8.4))));
      show(codeSheet, sp > 0.001);
      setStyle(codeScrim, 'opacity', sp.toFixed(3));
      setStyle(codeFloat, 'opacity', sp.toFixed(3));
      setStyle(codeFloat, 'transform', `scale(${(1.3 * lerp(0.96, 1, sp)).toFixed(4)})`);
      const n = Math.floor(code.length * clamp(seg(t, at(5.6), at(6.9))));
      setText(typed, code.slice(0, n));
      show(ph, n === 0);
      setStyle(caret, 'opacity', Math.floor((t - S) * 2.5) % 2 === 0 || n < code.length ? '1' : '0');
      K.press(activate, t, at(7.1));
      const checking = t >= at(7.2) && t < at(8.1);
      setText($(activate, '.btn-label'), checking ? 'Checking…' : 'Activate');
      // On: the toast, and the status line with Remove Code….
      const on = t >= at(8.2);
      setText(status, on ? `Pro is on · code …-${code.slice(-5)} · checked today` : 'AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.');
      toggle(status, 'on', on);
      if (actions.dataset.on !== String(on)) {
        actions.innerHTML = on ? K.btn('Remove Code…', { kind: 'secondary danger' }) : K.btn('Enter Code…', { kind: 'primary', id: 'enter' });
        actions.dataset.on = String(on);
      }
      const tp = during(t, at(8.3), at(11.4), 0.4, 0.4);
      show(toast, tp > 0.001);
      setStyle(toast, 'opacity', tp.toFixed(3));
      setStyle(toast, 'transform', `translate3d(-50%, ${((1 - tp) * 20).toFixed(1)}px, 0)`);
      fine(t, at(8.6), End);
    };
  });
})();
