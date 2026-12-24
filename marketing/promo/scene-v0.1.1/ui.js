// Jellyfesh v0.1.1 "Refrain" promo: the app's screens as v0.1.1 draws them, over the v0.1.0
// film's components (../scene-v0.1.0/kit.js). Now Playing with its new top bar, crisp lyrics with
// translations, Vinyl, the Fluid backdrop, cards that a window narrows to, and themes that blend
// into one another. Values follow platforms/web/src (NowPlaying, LyricsPane, VinylDisc, fluid.ts)
// and design/tokens.json.
(() => {
  'use strict';
  const K = window.K;
  const { E, clamp, lerp, seg, el, $, $$, show, setStyle, toggle, esc } = K;

  // ---------- Glyphs v0.1.1 added, and a few of this film's own ----------
  const EXTRA = {
    translate: 'M4 5.5h7.5M7.75 4v1.5M5.5 5.5c.9 2.9 2.8 5 5.5 6M10 5.5c-.9 2.9-2.8 5-5.5 6M12.5 20l3.75-9 3.75 9M13.9 16.8h4.7',
    vinyl: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zM16.2 7.8a6 6 0 0 1 1.8 4.2M7.8 16.2A6 6 0 0 1 6 12',
    reload: 'M19 12a7 7 0 1 1-2.05-4.95M19 4v4h-4',
    calendar: 'M5 6h14v13.5H5zM5 10h14M9 4v3.5M15 4v3.5',
    menu: 'M5 7h14M5 12h14M5 17h9',
    bolt: 'M13 3.5 6 13.5h5l-1 7 7-10h-5z',
  };
  const glyph = (name, size = 20) =>
    EXTRA[name]
      ? `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="${EXTRA[name]}"/></svg>`
      : K.icon(name, size);
  K.glyph = glyph;

  // ---------- Themes that blend ----------
  const rgba = (h) => {
    const n = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
    n.push(h.length === 9 ? parseInt(h.slice(7, 9), 16) / 255 : 1);
    return n;
  };
  /** A theme's custom properties, p of the way from one cover's to another's. */
  K.blendVars = (a, b, p, appearance = 'light', appearanceB = appearance) => {
    if (p <= 0) return K.themeVars(a, appearance);
    if (p >= 1) return K.themeVars(b, appearanceB);
    const base = K.themeVars(a, appearance);
    const from = K.THEMES[a][appearance].colors;
    const to = K.THEMES[b][appearanceB].colors;
    let css = base;
    for (const k in from) {
      const [x, y] = [rgba(from[k]), rgba(to[k])];
      const m = x.map((v, i) => lerp(v, y[i], p));
      css += `--jf-${k.slice(k.indexOf('.') + 1).replaceAll('.', '-')}:rgba(${m[0].toFixed(1)},${m[1].toFixed(1)},${m[2].toFixed(1)},${m[3].toFixed(3)});`;
    }
    return css;
  };
  /** Sets a window's theme and look variables, only when they change. */
  K.dress = (node, vars) => {
    if (node.dataset.vars === vars) return;
    node.dataset.vars = vars;
    node.setAttribute('style', vars);
  };

  // ---------- A window, and what it narrows to ----------
  /** Holds a 1600 × 900 window (or w × h) and shows a region of it as a card with its own
   *  corners and shadow: crop([x0, y0, x1, y1], radius). */
  K.frame = (parent, win, { w = 1600, h = 900, dark = false, cls = '' } = {}) => {
    const n = el(`<div class="solid frame ${dark ? 'dark' : 'light'} ${cls}"><div class="frame-clip"></div></div>`);
    const clip = n.firstElementChild;
    clip.appendChild(win);
    parent.appendChild(n);
    n.crop = ([x0, y0, x1, y1] = [0, 0, w, h], r = 22) => {
      const [cw, ch] = [x1 - x0, y1 - y0];
      setStyle(n, 'width', `${cw.toFixed(2)}px`);
      setStyle(n, 'height', `${ch.toFixed(2)}px`);
      setStyle(n, 'left', `${(960 - cw / 2).toFixed(2)}px`);
      setStyle(n, 'top', `${(540 - ch / 2).toFixed(2)}px`);
      setStyle(n, 'borderRadius', `${r.toFixed(1)}px`);
      setStyle(win, 'translate', `${(-x0).toFixed(2)}px ${(-y0).toFixed(2)}px`);
    };
    n.crop();
    return n;
  };
  K.mixBox = (a, b, p) => a.map((v, i) => lerp(v, b[i], p));

  // ---------- Now Playing ----------
  const PANES = ['Lyrics', 'Queue', 'Info'];
  /** Now Playing in a 1600 × 900 window (NowPlaying.svelte at that size), as v0.1.1 has it: the
   *  segmented switcher on its track, Show Translations and Vinyl, and links under the title. */
  K.playing = ({ id, theme = id, appearance = 'light', title, artist = null, pane = '', on = 'Lyrics', backdrop = 'artwork', translate = true, time = ['1:24', '−2:12', 0.39], panes = PANES }) => {
    const a = K.album(id);
    const back = backdrop === 'fluid' ? '<div class="fluid"></div>' : `<img class="backdrop" src="../assets/backdrops/${id}-${appearance}.png" alt="">`;
    const segs = panes.map((p) => `<span class="${p === on ? 'on' : ''}">${p}</span>`).join('');
    return el(`<div class="win ${appearance}" style="${K.themeVars(theme, appearance)}"><div class="np np11">${back}
      <div class="np-top"><span class="np-back glass-veil-flat">${glyph('back', 18)}Library</span><div class="seg11 glass-veil-flat"><i></i>${segs}</div>
        <div class="np-tools">${translate ? `<span class="np-tool" data-tool="translate">${glyph('translate', 22)}</span>` : ''}<span class="np-tool" data-tool="vinyl">${glyph('vinyl', 22)}</span></div></div>
      <div class="np-art"><img class="cover-img" src="${K.cover(id)}" alt=""></div>
      <div class="np-titles"><h1 class="np-title">${esc(title)}</h1><p class="np-artist"><span class="np-link" data-link="artist">${esc(artist ?? a.artist)}</span> · <span class="np-link" data-link="album">${esc(a.title)}</span></p></div>
      <div class="np-pane">${pane}</div>
      <div class="dock glass-veil">${K.transport(true)}${K.seekBar(...time)}<div class="volume"><span class="tool">${K.icon('volume-low')}</span><span class="vline"><span></span></span><span>${K.icon('volume-high')}</span></div><span class="tool">${K.icon('more')}</span></div>
    </div></div>`);
  };

  // ---------- Lyrics: no blur, no glow, no scaling ----------
  const LINE = 47.2; // 40 px at 1.18
  const GAP = 20;
  const TR = 30; // the translation under a line, with its gap
  /** Lays crisp lyrics out at time t. `starts[i]` is when line i begins (−Infinity: already
   *  sung); `tr` is how far the translations are open; the active line's middle stands at 38 % of
   *  the pane, and a move reaches the lines 40 ms one after another. */
  K.layCrisp = (box, t, { starts, times, tr = 0, h = 694, entry = null }) => {
    const pitch = LINE + GAP + TR * tr;
    let active = -1;
    starts.forEach((s, i) => {
      if (t >= s) active = i;
    });
    $$(box, '.cl').forEach((n, i) => {
      let a = Math.max(0, starts.filter((s) => s === -Infinity).length - 1);
      starts.forEach((s, k) => {
        if (s === -Infinity || k <= a) return;
        const lag = clamp(i - k + 1, 0, 8) * 0.04;
        a += E.fluid(seg(t, s - 0.1 + lag, s - 0.1 + lag + 0.38));
      });
      const y = 0.38 * h - LINE / 2 + (i - a) * pitch;
      const on = i === active;
      const lit = clamp((t - starts[i] + 0.1) / 0.2);
      const past = i < active ? clamp((t - (starts[i + 1] ?? Infinity) + 0.1) / 0.3) : 0;
      let o = starts[i] === -Infinity ? 1 : lerp(0.67, 1, lit);
      o = lerp(o, 0.38, past);
      const p = entry === null ? 1 : E.arrive(seg(t, entry + i * 0.05, entry + i * 0.05 + 0.6));
      setStyle(n, 'transform', `translate3d(0, ${(y + (1 - p) * 30).toFixed(2)}px, 0)`);
      setStyle(n, 'opacity', (entry === null ? o : o * K.sight(t, entry + i * 0.05, 0.35)).toFixed(3));
      toggle(n, 'on', on);
      const w = times?.[i];
      if (w) K.sweep(n, w, on || t < starts[i] ? t : Infinity);
      const q = n.lastElementChild;
      if (q.classList.contains('tr')) {
        const e = clamp(tr * 1.6 - i * 0.08);
        setStyle(q, 'opacity', e.toFixed(3));
        setStyle(q, 'transform', `translate3d(0, ${((1 - e) * -8).toFixed(2)}px, 0)`);
      }
    });
  };

  // ---------- Vinyl ----------
  /** The artwork as a record: fine grooves, the cover as its label, the hole. */
  K.disc = (id, cls = '') => `<div class="disc ${cls}"><img src="${K.cover(id)}" alt=""><i></i></div>`;
  /** One turn every ten seconds. */
  K.spin = (node, t, from = 0) => setStyle(node, 'transform', `rotate(${(((t - from) * 36) % 360).toFixed(3)}deg)`);

  // ---------- The Fluid backdrop ----------
  // [colour, x, y, radius, period ×, phase x, phase y], in shares of the longer side.
  const GLOWS = [
    [1, 0.2, 0.22, 0.62, 1.0, 0, 0.6],
    [2, 0.84, 0.28, 0.56, 1.23, 2.1, 1.9],
    [3, 0.26, 0.86, 0.58, 0.87, 4.0, 3.3],
    [0, 0.7, 0.66, 0.44, 1.11, 1.3, 5.1],
  ];
  K.FLUID_MOTION = { Calm: [56, 0.06], Flowing: [28, 0.11], Lively: [13, 0.16] };
  let fluidColours = {};
  K.prepare.push(async () => {
    fluidColours = (await (await fetch('assets/fluid.json')).json()).colours;
  });
  /** Fluid's colours at time t: from one song's to the next, p of the way. `turn` is how far
   *  the glows have gone, in turns of the first (so a change of motion never jumps). */
  K.fluid = (node, { a, b = a, p = 0, look = 'dark', lookB = look, turn, travel, w = 1600, h = 900 }) => {
    const ca = fluidColours[a][look].map(rgba);
    const cb = fluidColours[b][lookB].map(rgba);
    const c = ca.map((q, i) => q.map((v, k) => lerp(v, cb[i][k], p)));
    const side = Math.max(w, h);
    const f = (k, o) => `rgba(${c[k][0].toFixed(1)},${c[k][1].toFixed(1)},${c[k][2].toFixed(1)},${o})`;
    const layers = GLOWS.map(([k, x, y, r, per, px, py]) => {
      const u = (turn / per) * Math.PI * 2;
      const cx = x * w + travel * side * Math.cos(u + px);
      const cy = y * h + 0.75 * travel * side * Math.sin(2 * u + py);
      const R = r * side * (1 + 0.06 * Math.sin(u + py));
      return `radial-gradient(circle ${R.toFixed(1)}px at ${cx.toFixed(1)}px ${cy.toFixed(1)}px, ${f(k, 1)} 0%, ${f(k, 0.78)} 35%, ${f(k, 0.26)} 70%, ${f(k, 0)} 100%)`;
    });
    setStyle(node, 'background', `${layers.reverse().join(',')}, ${f(0, 1)}`);
  };

  // ---------- Small pieces ----------
  /** The Pro mark beside a headline. */
  K.proTag = (parent, x, y, align = 'left') => {
    const n = el(`<div class="pro-tag" style="${align === 'left' ? `left:${x}px` : `left:${x - 60}px`};top:${y}px">Pro</div>`);
    parent.appendChild(n);
    return n;
  };
  K.popIn = (n, t, a, b = null, { d = 0.6, dy = 18, s0 = 0.94, out = 0.35 } = {}) => {
    const p = E.arrive(seg(t, a, a + d));
    const q = b === null ? 0 : E.leave(seg(t, b - out, b));
    const o = K.sight(t, a, d * 0.5) * (b === null ? 1 : 1 - K.sight(t, b - out, out));
    show(n, o > 0.002);
    if (o <= 0.002) return;
    setStyle(n, 'opacity', o.toFixed(3));
    setStyle(n, 'transform', `translate3d(0, ${((1 - p) * dy - 10 * q).toFixed(2)}px, 0) scale(${lerp(s0, 1, p).toFixed(4)})`);
  };
  /** A capsule with choices and one lit, its chip sliding: K.slideSeg(node, t, [[time, index]…]). */
  K.segs = (items, { w = 150, h = 52, cls = '' } = {}) =>
    `<div class="slide-seg ${cls}" style="--w:${w}px;--h:${h}px;width:${items.length * w + 12}px"><i></i>${items.map((s) => `<span>${esc(s)}</span>`).join('')}</div>`;
  K.slideSeg = (node, t, keys, w = 150) => {
    let x = keys[0][1];
    keys.forEach(([a, k], i) => {
      if (i > 0) x = lerp(x, k, E.glide(seg(t, a, a + 0.45)));
    });
    setStyle(node.firstElementChild, 'transform', `translate3d(${(x * w).toFixed(2)}px, 0, 0)`);
    $$(node, 'span').forEach((s, i) => toggle(s, 'on', Math.round(x) === i));
    return x;
  };
  /** A song's title over its artist beside the artwork, for floating cards. */
  K.chipSong = (id, title, sub, size = 56) =>
    `<span class="cs-art" style="width:${size}px;height:${size}px"><img src="${K.cover(id)}" alt=""></span><span class="cs-text"><b>${esc(title)}</b><i>${esc(sub)}</i></span>`;
})();
