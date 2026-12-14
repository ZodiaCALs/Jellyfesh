// Jellyfesh v0.1.0 "Overture" promo: the kit every scene uses. A deterministic timeline:
// render.mjs calls window.renderAt(t) for each frame and takes a screenshot; nothing reads a
// clock, and the stylesheets turn every CSS transition and animation off.
//
// The music (music/make_music_v0.1.0.py) is 100 BPM, so a beat is 0.6 s and a bar 2.4 s; every
// scene starts on a bar (K.SCENES, in bars) and every cut lands there.
(() => {
  'use strict';
  const K = (window.K = {});
  const C = window.CONTENT;
  const O = C.overture;
  K.C = C;
  K.O = O;
  K.BEAT = 0.6;
  K.BAR = 2.4;

  // [first bar, bars, stage]. The order of the film.
  K.SCENES = {
    open: [0, 3, 'dark'],
    radio: [3, 5, 'light'],
    forYou: [8, 3, 'light'],
    aiLyrics: [11, 4, 'dark'],
    lyricsBar: [15, 3, 'light'],
    sound: [18, 2, 'dark'],
    sources: [20, 3, 'light'],
    qr: [23, 3, 'light'],
    apiKeys: [26, 2, 'light'],
    unofficial: [28, 3, 'dark'],
    downloads: [31, 5, 'light'],
    faster: [36, 3, 'dark'],
    customize: [39, 3, 'dark'],
    corners: [42, 2, 'light'],
    mac: [44, 2, 'dark'],
    platforms: [46, 2, 'light'],
    sorting: [48, 3, 'light'],
    pro: [51, 3, 'dark'],
    wall: [54, 5, 'light'],
    end: [59, 3, 'dark'],
  };
  K.DURATION = 62 * K.BAR;

  // ---------- Motion ----------
  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
  const lerp = (a, b, p) => a + (b - a) * p;
  const seg = (t, a, b) => clamp((t - a) / (b - a));
  function bezier(x1, y1, x2, y2) {
    const bx = (s) => 3 * x1 * s * (1 - s) * (1 - s) + 3 * x2 * s * s * (1 - s) + s * s * s;
    const by = (s) => 3 * y1 * s * (1 - s) * (1 - s) + 3 * y2 * s * s * (1 - s) + s * s * s;
    return (x) => {
      if (x <= 0) return 0;
      if (x >= 1) return 1;
      let lo = 0;
      let hi = 1;
      let s = x;
      for (let i = 0; i < 28; i++) {
        s = (lo + hi) / 2;
        if (bx(s) < x) lo = s;
        else hi = s;
      }
      return by(s);
    };
  }
  // The tokens' curves (motion.ease-fluid, ease-spring) and a few for the camera and the type.
  const E = {
    fluid: bezier(0.22, 1, 0.36, 1),
    spring: bezier(0.34, 1.36, 0.64, 1),
    inout: bezier(0.65, 0, 0.35, 1),
    out: bezier(0.16, 1, 0.3, 1),
    soft: bezier(0.45, 0, 0.2, 1),
    in: bezier(0.55, 0, 1, 0.45),
    expo: bezier(0.19, 1, 0.22, 1),
    linear: (x) => x,
  };
  const mix = (a, b, p) => (Array.isArray(a) ? a.map((x, i) => lerp(x, b[i], p)) : lerp(a, b, p));
  /** A value moving through [time, value, ease-to-the-next] keys. */
  function track(keys, ease = E.inout) {
    return (t) => {
      if (t <= keys[0][0]) return keys[0][1];
      for (let i = 0; i < keys.length - 1; i++) {
        const [t0, v0, e0] = keys[i];
        const [t1, v1] = keys[i + 1];
        if (t < t1) return mix(v0, v1, (e0 || ease)((t - t0) / (t1 - t0)));
      }
      return keys[keys.length - 1][1];
    };
  }
  const fadeIn = (t, a, d = 0.5, e = E.fluid) => e(seg(t, a, a + d));
  const fadeOut = (t, a, d = 0.4, e = E.inout) => 1 - e(seg(t, a, a + d));
  /** 1 while t is in [a, b], easing in over `din` after a and out over `dout` before b. */
  const window_ = (t, a, b, din = 0.45, dout = 0.35) => fadeIn(t, a, din) * fadeOut(t, b - dout, dout);
  Object.assign(K, { clamp, lerp, seg, bezier, E, mix, track, fadeIn, fadeOut, during: window_ });

  // ---------- DOM ----------
  K.stage = document.getElementById('stage');
  function el(html) {
    const t = document.createElement('template');
    t.innerHTML = html.trim();
    return t.content.firstElementChild;
  }
  const $ = (root, sel) => root.querySelector(sel);
  const $$ = (root, sel) => [...root.querySelectorAll(sel)];
  function show(node, on) {
    const v = on ? '' : 'none';
    if (node.style.display !== v) node.style.display = v;
  }
  function setStyle(node, prop, value) {
    if (node.style[prop] !== value) node.style[prop] = value;
  }
  function setText(node, text) {
    if (node.textContent !== text) node.textContent = text;
  }
  function toggle(node, cls, on) {
    if (node.classList.contains(cls) !== on) node.classList.toggle(cls, on);
  }
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const cover = (id) => `../assets/covers/${id}.jpg`;
  const album = (id) => C.albums[id];
  /** Opacity, a lift and a scale for an element, shown only while visible. */
  function appear(node, p, { dy = 24, scale = 1, s0 = 0.96 } = {}) {
    show(node, p > 0.001);
    setStyle(node, 'opacity', p.toFixed(3));
    setStyle(node, 'transform', `translate3d(0, ${((1 - p) * dy).toFixed(2)}px, 0) scale(${(scale * lerp(s0, 1, p)).toFixed(4)})`);
  }
  Object.assign(K, { el, $, $$, show, setStyle, setText, toggle, esc, cover, album, appear });

  // ---------- Icons (platforms/web/src/components/Icon.svelte; Misty glyphs) ----------
  const STROKE = {
    home: 'M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5h-5v5H5a1 1 0 0 1-1-1z',
    spark: 'M12 3.5c.6 4.4 2.1 5.9 6.5 6.5-4.4.6-5.9 2.1-6.5 6.5-.6-4.4-2.1-5.9-6.5-6.5 4.4-.6 5.9-2.1 6.5-6.5zM18.5 15.5c.3 1.7.8 2.2 2.5 2.5-1.7.3-2.2.8-2.5 2.5-.3-1.7-.8-2.2-2.5-2.5 1.7-.3 2.2-.8 2.5-2.5z',
    search: 'M10.5 4a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM15.5 15.5 20 20',
    sources: 'M5 6.5h14v4H5zM5 13.5h14v4H5zM8 8.5h.01M8 15.5h.01',
    settings: 'M5 7h9M18 7h1M5 17h3M12 17h7M14 5v4M8 15v4M5 12h5M14 12h5M10 10v4',
    previous: 'M6 5v14M19 6l-10 6 10 6z',
    next: 'M18 5v14M5 6l10 6-10 6z',
    shuffle:
      'M3 7h3c1.7 0 3.2.9 4 2.3l3.9 5.4c.8 1.4 2.3 2.3 4 2.3H21M18 14l3 3-3 3M3 17h3c1 0 1.9-.3 2.7-.8M15.3 7.8c.8-.5 1.7-.8 2.7-.8H21M18 4l3 3-3 3',
    repeat: 'M4 12V9a3 3 0 0 1 3-3h12M16 3l3 3-3 3M20 12v3a3 3 0 0 1-3 3H5M8 21l-3-3 3-3',
    'volume-low': 'M11 5 6 9H3v6h3l5 4zM16 9.5a3.5 3.5 0 0 1 0 5',
    'volume-high': 'M11 5 6 9H3v6h3l5 4zM16 9a4 4 0 0 1 0 6M19 6a8 8 0 0 1 0 12',
    lyrics: 'M5 5h14v10H10l-5 4zM9 9h6',
    queue: 'M4 6h16M4 12h16M4 18h10',
    info: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 11v5M12 8h.01',
    comments: 'M4 6.5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-4.5 3.5V16.5H6a2 2 0 0 1-2-2zM8 9h8M8 12.5h5',
    heart: 'M12 19.5s-7.5-4.6-7.5-9.7A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 7.5 2.8c0 5.1-7.5 9.7-7.5 9.7z',
    back: 'M15 5l-7 7 7 7',
    forward: 'M9 5l7 7-7 7',
    down: 'M5 9l7 7 7-7',
    more: 'M5.5 12h.01M12 12h.01M18.5 12h.01',
    close: 'M6 6l12 12M18 6 6 18',
    plus: 'M12 5v14M5 12h14',
    file: 'M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10A.5.5 0 0 1 6 20V4a.5.5 0 0 1 .5-.5zM14 3.5V8h4M9.5 13.5v3.5M9.5 17a1.5 1.5 0 1 1-1.5-1.5h1.5M9.5 13.5l4-1',
    album: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 10a2 2 0 1 1 0 4 2 2 0 0 1 0-4z',
    artist: 'M12 4a4 4 0 1 1 0 8 4 4 0 0 1 0-8zM4.5 20a7.5 7.5 0 0 1 15 0',
    playlist: 'M4 6h12M4 11h12M4 16h7M17 13v6.5M17 19.5a2 2 0 1 1-2-2h2M17 13l3.5-1',
    folder: 'M3.5 6.5a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1z',
    note: 'M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-2.5-2.5H9M19 16a2.5 2.5 0 1 1-2.5-2.5H19',
    check: 'M5 12.5l4.5 4.5L19 7.5',
    alert: 'M12 4 21 19.5H3zM12 10v4.5M12 17h.01',
    signout: 'M14 5h4a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-4M10 8l-4 4 4 4M6 12h9',
    install: 'M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14',
    qr: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2v2h-2zM18 18h2v2h-2zM14 18h2M18 14h2',
    globe: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM3.5 12h17M12 3.5c2.5 2.3 3.5 5.3 3.5 8.5s-1 6.2-3.5 8.5c-2.5-2.3-3.5-5.3-3.5-8.5s1-6.2 3.5-8.5z',
    key: 'M8 11a3.5 3.5 0 1 1 0 .01zM11.5 11H20M17 11v3M20 11v2.5',
    sort: 'M8 5v14M5 16l3 3 3-3M16 19V5M13 8l3-3 3 3',
    library: 'M5 4.5v15M9.5 4.5v15M14 5.5l4.5 13.5',
    'mini-player': 'M3.5 5.5h17v13h-17zM12 11.5h6v4.5h-6z',
    devices: 'M3.5 5.5h11v8.5h-11zM6.5 18h5M9 14v4M16.5 8h4v10.5h-4zM18.5 15.5h.01',
    external: 'M13.5 4.5h6v6M19.5 4.5 11 13M17.5 13.5v5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1h5',
    radio: 'M12 10.75a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5zM8.75 8.5a5 5 0 0 0 0 7M15.25 8.5a5 5 0 0 1 0 7M5.75 5.75a9 9 0 0 0 0 12.5M18.25 5.75a9 9 0 0 1 0 12.5',
    // Drawn for this film in the same 24-unit, round-stroke style, for glyphs the app has no
    // name for: Desktop Lyrics' Lock, a keyboard, a shield, a sun over a moon, a half-filled
    // circle, a phone-shaped outline (a glyph, not a device), stacked windows and a gauge.
    lock: 'M7 11h10a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1zM8.5 11V8a3.5 3.5 0 0 1 7 0v3',
    keyboard: 'M3.5 7h17v10h-17zM7 10.5h.01M10 10.5h.01M13 10.5h.01M16 10.5h.01M8 14h8',
    shield: 'M12 3.5 19 6v5.5c0 4.2-3 7.4-7 9-4-1.6-7-4.8-7-9V6zM9 12l2 2 4-4',
    contrast: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 3.5v17M12 7.5h4.5M12 12h6M12 16.5h4.5',
    sun: 'M12 8.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7zM12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4',
    phone: 'M8 3.5h8a1.5 1.5 0 0 1 1.5 1.5v14a1.5 1.5 0 0 1-1.5 1.5H8A1.5 1.5 0 0 1 6.5 19V5A1.5 1.5 0 0 1 8 3.5zM11 17.5h2',
    windows: 'M4 6.5h11v9H4zM9 15.5v3h11v-9h-5',
    gauge: 'M4.5 16a7.5 7.5 0 1 1 15 0M12 16l3.5-4.5M12 16h.01',
    wave: 'M3 12h2M7 8v8M11 5v14M15 9v6M19 11v2',
    sliders: 'M6 4v6M6 14v6M12 4v2M12 10v10M18 4v10M18 18v2M4 12h4M10 8h4M16 16h4',
    image: 'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15.5 8.5h.01',
    tag: 'M4 4h7l9 9-7 7-9-9zM8 8h.01',
    refresh: 'M19 12a7 7 0 1 1-2.05-4.95M19 4.5V8h-3.5',
    eye: 'M2.5 12s3.5-6 9.5-6 9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z',
    type: 'M5 7V5h14v2M12 5v14M9 19h6',
    move: 'M12 4v16M8 8l4-4 4 4M8 16l4 4 4-4',
  };
  const FILLED = {
    'heart-filled': 'M12 19.5s-7.5-4.6-7.5-9.7A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 7.5 2.8c0 5.1-7.5 9.7-7.5 9.7z',
    play: 'M8 5.6v12.8a.9.9 0 0 0 1.4.8l10-6.4a.9.9 0 0 0 0-1.6l-10-6.4A.9.9 0 0 0 8 5.6z',
    pause:
      'M7.7 5h2.4c.66 0 1.2.54 1.2 1.2v11.6c0 .66-.54 1.2-1.2 1.2H7.7c-.66 0-1.2-.54-1.2-1.2V6.2c0-.66.54-1.2 1.2-1.2zM14.1 5h2.4c.66 0 1.2.54 1.2 1.2v11.6c0 .66-.54 1.2-1.2 1.2h-2.4c-.66 0-1.2-.54-1.2-1.2V6.2c0-.66.54-1.2 1.2-1.2z',
  };
  function icon(name, size = 20) {
    const filled = name in FILLED;
    return `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="${filled ? 'currentColor' : 'none'}" stroke="${filled ? 'none' : 'currentColor'}" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="${filled ? FILLED[name] : STROKE[name]}"/></svg>`;
  }
  K.icon = icon;

  // ---------- Themes (assets/themes: the core's colours for each cover) ----------
  const THEMES = (K.THEMES = {});
  function cssName(token) {
    const dot = token.indexOf('.');
    return `--jf-${token.slice(dot + 1).replaceAll('.', '-')}`;
  }
  function alphaOf(hex) {
    return hex.length === 9 ? parseInt(hex.slice(7, 9), 16) / 255 : 1;
  }
  /** The custom properties of a cover's theme in one appearance, as theme.svelte.ts sets them. */
  function themeVars(id, appearance) {
    const theme = THEMES[id][appearance];
    let css = '';
    for (const [k, v] of Object.entries(theme.colors)) css += `${cssName(k)}:${v};`;
    const c = theme.colors;
    css += `--jf-lyrics-dim:${(alphaOf(c['ink.ink-50']) / alphaOf(c['ink.ink-90'])).toFixed(3)};`;
    if (appearance === 'dark') {
      css += '--jf-elevation-shadow-1:0 1px 2px 0 var(--jf-shadow-1-0),0 12px 30px -16px var(--jf-shadow-1-1);';
      css += '--jf-elevation-shadow-2:0 2px 6px 0 var(--jf-shadow-2-0),0 24px 52px -22px var(--jf-shadow-2-1);';
      css += '--jf-elevation-shadow-3:0 8px 24px 0 var(--jf-shadow-3-0),0 44px 84px -28px var(--jf-shadow-3-1);';
    } else {
      css += '--jf-elevation-shadow-1:0 1px 2px 0 var(--jf-shadow-1-0),0 10px 28px -18px var(--jf-shadow-1-1);';
      css += '--jf-elevation-shadow-2:0 2px 6px 0 var(--jf-shadow-2-0),0 22px 48px -24px var(--jf-shadow-2-1);';
      css += '--jf-elevation-shadow-3:0 8px 24px 0 var(--jf-shadow-3-0),0 40px 80px -30px var(--jf-shadow-3-1);';
    }
    return css;
  }
  K.themeVars = themeVars;

  // ---------- Words ----------
  /** Big type: each word in a mask it rises into. */
  function words(text, cls = '') {
    return text
      .split(' ')
      .map((w) => `<span class="reveal"><span class="${cls}">${esc(w)}</span></span>`)
      .join(' ');
  }
  function riseWords(node, t, start, stagger = 0.06, dur = 0.75) {
    $$(node, '.reveal > span').forEach((s, i) => {
      const p = E.out(seg(t, start + i * stagger, start + i * stagger + dur));
      setStyle(s, 'transform', `translate3d(0, ${((1 - p) * 108).toFixed(2)}%, 0)`);
    });
  }
  /** A lyric line's words, each a span the sweep fills. */
  function lyricWords(text) {
    return text
      .split(' ')
      .map((w) => `<span class="word">${esc(w)} </span>`)
      .join('');
  }
  /** Word timings for a line sung from `start`: one per `step`, the last held for `last`. */
  function wordTimes(text, start, step = K.BEAT / 2, last = K.BEAT) {
    const ws = text.split(' ');
    return ws.map((_, i) => [start + i * step, start + i * step + (i === ws.length - 1 ? last : step)]);
  }
  /** Fills a line's words for time t (LyricsPane: the sung layer feathered over 0.3 em). */
  function sweep(lineNode, times, t) {
    $$(lineNode, '.word').forEach((w, i) => {
      const [a, b] = times[i];
      const p = clamp((t - a) / (b - a));
      setStyle(w, 'backgroundSize', `calc(${(p * 100).toFixed(2)}% + 0.3em) 100%, 100% 100%`);
    });
  }
  Object.assign(K, { words, riseWords, lyricWords, wordTimes, sweep });

  // ---------- The app's pieces ----------
  // v0.1.0's places (docs/ui.md, Navigation); Jellyfesh Web has no Downloads place.
  const PLACES = [
    ['home', 'Home', 'home'],
    ['foryou', 'For You', 'spark'],
    ['albums', 'Albums', 'album'],
    ['artists', 'Artists', 'artist'],
    ['songs', 'Songs', 'note'],
    ['playlists', 'Playlists', 'playlist'],
    ['favourites', 'Favourites', 'heart'],
    ['downloads', 'Downloads', 'install'],
    null,
    ['search', 'Search', 'search'],
    ['sources', 'Sources', 'sources'],
  ];
  function sidebar(active, { dark = false, web = false } = {}) {
    const items = PLACES.filter((p) => !(web && p && p[0] === 'downloads'))
      .map((p) => (p ? `<div class="nav-item${p[0] === active ? ' on' : ''}">${icon(p[2])}${p[1]}</div>` : '<div class="nav-gap"></div>'))
      .join('');
    return `<nav class="sidebar glass-clear"><div class="brand"><img src="/website/assets/icon-${dark ? 'steel' : 'ice'}.svg" alt=""><span>Jellyfesh</span></div>${items}<div class="nav-end"><div class="nav-item">${icon('file')}Open Files…</div><div class="nav-item${active === 'settings' ? ' on' : ''}">${icon('settings')}Settings</div></div></nav>`;
  }
  function transport(dock = false) {
    return `<div class="transport"><span class="toggle">${icon('shuffle', dock ? 20 : 18)}</span><span class="skip">${icon('previous', dock ? 24 : 20)}</span><span class="play">${icon('pause', dock ? 26 : 22)}</span><span class="skip">${icon('next', dock ? 24 : 20)}</span><span class="toggle">${icon('repeat', dock ? 20 : 18)}</span></div>`;
  }
  function seekBar(start, end, fraction) {
    return `<div class="seek"><span class="time start">${start}</span><span class="line"><span class="played" style="transform:scaleX(${fraction})"></span></span><span class="time">${end}</span></div>`;
  }
  /** The player bar of v0.1.0 (PlayerBar.svelte): the artwork, two lines and the heart; the
   *  transport over the scrubber; Radio's glyph while it plays, the quality badge, Lyrics, Queue,
   *  the volume, the mini player button and More. */
  function playerBar({ id, title, lyric = null, liked = false, radio = false, badge = 'Lossless', time = ['1:12', '−2:36', 0.32] }) {
    const a = album(id);
    const second = lyric ? `<span class="pb-lyric">${lyricWords(lyric)}</span>` : `<span class="pb-second">${esc(a.artist)} · ${esc(a.title)}</span>`;
    return `<div class="player-bar v1 glass-veil"><div class="pb-open"><span class="pb-art"><img class="cover-img" src="${cover(id)}" alt=""></span><span class="pb-text"><span class="pb-title">${esc(title)}</span>${second}</span><span class="pb-heart${liked ? ' on' : ''}">${icon(liked ? 'heart-filled' : 'heart', 18)}</span></div><div class="pb-middle">${transport()}${seekBar(...time)}</div><div class="pb-end">${radio ? `<span class="tool radio-tool">${icon('radio')}</span>` : ''}<span class="badge">${esc(badge)}</span><span class="tool">${icon('lyrics')}</span><span class="tool">${icon('queue')}</span><span class="volume" style="width:120px"><span class="tool">${icon('volume-low')}</span><span class="vline"><span></span></span></span><span class="tool">${icon('mini-player')}</span><span class="tool">${icon('more')}</span></div></div>`;
  }
  function card(id, { sub = null } = {}) {
    const a = album(id);
    return `<div class="card"><span class="cover"><img src="${cover(id)}" alt=""></span><div class="title">${esc(a.title)}</div><div class="second">${esc(sub ?? a.artist)}</div></div>`;
  }
  /** A song row of v0.1.0 (ItemRow): the artwork or number, the title over the artist, the
   *  heart, the length and More. */
  function songRow({ n = null, id, title, sub = null, len, liked = false, playing = false }) {
    const a = album(id);
    const lead = n !== null ? `<span class="number">${n}</span>` : '';
    return `<div class="item-row v1${playing ? ' playing' : ''}">${lead}<span class="art"><img class="cover-img" src="${cover(id)}" alt=""></span><span class="text"><span class="t1">${esc(title)}</span><span class="t2">${esc(sub ?? `${a.artist} · ${a.title}`)}</span></span><span class="heart${liked ? ' on' : ''}">${icon(liked ? 'heart-filled' : 'heart', 18)}</span><span class="len">${len}</span><span class="more">${icon('more', 20)}</span></div>`;
  }
  /** A 1600 × 900 window with the library: the sidebar, a page and the player bar. */
  function libraryWindow({ theme, appearance = 'light', active, page, bar = null, web = false, cls = '' }) {
    const dark = appearance === 'dark';
    return el(`<div class="win ${dark ? 'dark' : 'light'} ${cls}" style="${themeVars(theme, appearance)}"><div class="field"></div>${sidebar(active, { dark, web })}<main class="content masked"><div class="scroll">${page}</div></main>${bar ? playerBar(bar) : ''}</div>`);
  }
  /** Now Playing in a 1600 × 900 window (NowPlaying.svelte at that size: the stage, the dock). */
  const NP = { art: [140, 100, 380], titles: [140, 512], pane: [584, 78, 876, 694] };
  function nowPlayingWindow({ theme, appearance = 'dark', id, title, panes = ['Lyrics', 'Queue', 'Info'], on = 'Lyrics', backdrop = 'artwork', pane = '', heart = null, mini = false }) {
    const a = album(id);
    const segs = panes.map((p) => `<span class="${p === on ? 'on' : ''}" data-pane="${p}">${p}</span>`).join('');
    const back = backdrop === 'artwork' ? `<img class="backdrop" src="../assets/backdrops/${id}-${appearance}.png" alt="">` : `<div class="field" style="inset:0;--glow:1.25"></div>`;
    const heartHtml = heart === null ? '' : `<span class="np-heart${heart ? ' on' : ''}">${icon(heart ? 'heart-filled' : 'heart', 24)}</span>`;
    return el(`<div class="win ${appearance}" style="${themeVars(theme, appearance)}"><div class="np">${back}
      <div class="np-top"><span class="np-back glass-veil-flat">${icon('down')}Library</span><div class="segmented glass-veil-flat">${segs}</div>${mini ? `<span class="np-mini glass-veil-flat">${icon('mini-player')}</span>` : ''}</div>
      <div class="np-art" style="left:${NP.art[0]}px;top:${NP.art[1]}px;width:${NP.art[2]}px;height:${NP.art[2]}px"><img class="cover-img" src="${cover(id)}" alt=""></div>
      <div class="np-titles" style="left:${NP.titles[0]}px;top:${NP.titles[1]}px"><div class="np-title-row"><h1 class="np-title">${esc(title)}</h1>${heartHtml}</div><p class="np-artist">${esc(a.artist)} · ${esc(a.title)}</p></div>
      <div class="np-pane" style="left:${NP.pane[0]}px;top:${NP.pane[1]}px;width:${NP.pane[2]}px;height:${NP.pane[3]}px">${pane}</div>
      <div class="dock glass-veil">${transport(true)}${seekBar('1:24', '−2:24', 0.37)}<div class="volume"><span class="tool">${icon('volume-low')}</span><span class="vline"><span></span></span><span>${icon('volume-high')}</span></div><span class="tool">${icon('more')}</span></div>
    </div></div>`);
  }
  K.NP = NP;

  /** Lyric lines placed as LyricsPane places them: 40 px bold, 75.2 px apart, the active line's
   *  middle at 38 % of the pane, the others dimmed at 92 %. */
  const LINE_PITCH = 75.2;
  function lyricLines(lines, { credit = null } = {}) {
    const html = lines.map((l, i) => `<div class="lyric-line" data-i="${i}" style="top:${208 + i * LINE_PITCH}px"><span class="text">${lyricWords(l)}</span></div>`).join('');
    const c = credit ? `<p class="credit" style="top:${208 + lines.length * LINE_PITCH - 6}px">${esc(credit)}</p>` : '';
    return `<div class="lyrics-mask"><div class="lyric-box abs" style="left:0;top:0;right:0;height:1400px">${html}${c}</div></div>`;
  }
  /** Lays the lines out for time t: the active line, and the 40 ms cascade when it moves. */
  function layLines(paneNode, t, { active, moves, entry = null }) {
    const box = $(paneNode, '.lyric-box');
    const lines = $$(box, '.lyric-line');
    const scrollFor = (k) => Math.max(0, 208 + k * LINE_PITCH + 27.6 - 0.38 * 694);
    const a = active(t);
    lines.forEach((line, i) => {
      let y = 0;
      for (const [time, from, to] of moves) {
        const k = Math.min(8, Math.max(0, i - to + 1));
        const p = E.fluid(seg(t, time + k * 0.04, time + k * 0.04 + 0.38));
        y += (scrollFor(to) - scrollFor(from)) * p;
      }
      const isActive = i === a;
      const sung = a !== null && i < a;
      let op = isActive ? 1 : sung ? 0.38 : 0.62;
      const sc = isActive ? 1 : 0.92;
      let dy = 0;
      if (entry !== null) {
        const p = E.fluid(seg(t, entry + i * 0.08, entry + i * 0.08 + 0.55));
        op *= p;
        dy = (1 - p) * 26;
      }
      toggle(line, 'active', isActive);
      setStyle(line, 'transform', `translate3d(0, ${(dy - y).toFixed(2)}px, 0) scale(${sc})`);
      setStyle(line, 'opacity', op.toFixed(3));
    });
    let total = 0;
    for (const [time, from, to] of moves) total += (scrollFor(to) - scrollFor(from)) * E.fluid(seg(t, time, time + 0.38));
    const credit = $(box, '.credit');
    if (credit) {
      const op = entry !== null ? E.fluid(seg(t, entry + 0.4, entry + 0.95)) : 1;
      setStyle(credit, 'transform', `translate3d(0, ${(-total).toFixed(2)}px, 0)`);
      setStyle(credit, 'opacity', op.toFixed(3));
    }
  }
  Object.assign(K, { sidebar, transport, seekBar, playerBar, card, songRow, libraryWindow, nowPlayingWindow, lyricLines, layLines });

  // ---------- Controls (the web app's Settings, sheets and buttons) ----------
  const sw = (on, id = '') => `<span class="sw${on ? ' on' : ''}"${id ? ` data-sw="${id}"` : ''}><span></span></span>`;
  const cb = (on, label, id = '') => `<label class="cb${on ? ' on' : ''}"${id ? ` data-cb="${id}"` : ''}><span class="box">${icon('check', 14)}</span><span>${esc(label)}</span></label>`;
  /** A capsule button: primary (the accent), secondary (the fill), or quiet (the accent's soft fill). */
  const btn = (label, { kind = 'secondary', glyph = null, id = '' } = {}) =>
    `<span class="btn ${kind}"${id ? ` data-btn="${id}"` : ''}>${glyph ? icon(glyph, 18) : ''}<span class="btn-label">${esc(label)}</span></span>`;
  /** A settings row: the label and its help, then the control. */
  const row = (label, help, control, { id = '', cls = '' } = {}) =>
    `<div class="srow ${cls}"${id ? ` data-row="${id}"` : ''}><span class="stext"><span class="slabel">${esc(label)}</span>${help ? `<span class="shelp">${esc(help)}</span>` : ''}</span>${control}</div>`;
  /** A Settings group: a Mist card with its heading inside (Settings.svelte, `.group`). */
  const group = (title, body, { note = null, id = '' } = {}) =>
    `<section class="sgroup"${id ? ` data-group="${id}"` : ''}><h2 class="sgtitle">${esc(title)}</h2>${note ? `<p class="snote">${esc(note)}</p>` : ''}${body}</section>`;
  /** A sheet (Sheet.svelte): the title and the close button, then the body. */
  const sheet = (title, body, { width = 520, id = '' } = {}) =>
    `<div class="sheet2"${id ? ` data-sheet="${id}"` : ''} style="width:${width}px"><header><h2>${esc(title)}</h2><span class="close">${icon('close')}</span></header><div class="sbody">${body}</div></div>`;
  const settingsTabs = (on, { web = false } = {}) =>
    `<div class="stabs">${['Appearance', 'Playback', 'Library', 'Downloads', 'Sources', 'Extensions', 'About'].map((s) => `<span class="${s === on ? 'on' : ''}">${s}</span>`).join('')}</div>`;
  function setSwitch(root, id, on) {
    const s = $(root, `[data-sw="${id}"]`);
    if (s) toggle(s, 'on', on);
  }
  function setCheck(root, id, on) {
    const s = $(root, `[data-cb="${id}"]`);
    if (s) toggle(s, 'on', on);
  }
  /** A press: a quick dip in scale and a brighter fill, from `at` for 0.22 s. */
  function press(node, t, at, depth = 0.05) {
    if (!node) return;
    const p = seg(t, at, at + 0.22);
    const s = 1 - depth * Math.sin(Math.PI * p);
    setStyle(node, 'transform', p > 0 && p < 1 ? `scale(${s.toFixed(4)})` : 'none');
    setStyle(node, 'filter', p > 0 && p < 1 ? 'brightness(1.1)' : 'none');
  }
  Object.assign(K, { sw, cb, btn, row, group, sheet, settingsTabs, setSwitch, setCheck, press });

  // ---------- The stage: headlines, captions, footnotes, floating screens ----------
  /** A headline block: an eyebrow ("New" or the Pro badge), the headline and its sub. Placed with
   *  its top at `y`; `K.title` animates it in and K.lift moves it up and smaller. */
  function headline(node, { eyebrow = null, pro = false, text, sub = null, dark, size = 160, subSize = 52, y = 330, grad = false, width = 1700 }) {
    const box = el(`<div class="hl-box ${dark ? 'on-dark' : 'on-light'}" style="top:${y}px;left:${(1920 - width) / 2}px;width:${width}px"></div>`);
    if (eyebrow || pro)
      box.appendChild(
        el(`<div class="hl-eyebrow">${eyebrow ? `<span class="reveal"><span class="${dark ? 'grad-dark' : 'grad-light'}">${esc(eyebrow)}</span></span>` : ''}${pro ? '<span class="reveal"><span class="pro-badge">Pro</span></span>' : ''}</div>`),
      );
    box.appendChild(el(`<div class="hl" style="font-size:${size}px">${words(text, grad ? (dark ? 'grad-dark' : 'grad-light') : '')}</div>`));
    if (sub) box.appendChild(el(`<div class="hl-sub" style="font-size:${subSize}px">${words(sub)}</div>`));
    node.appendChild(box);
    return box;
  }
  /** The headline's words rising in from `start`, part after part. */
  function title(box, t, start, { stagger = 0.05, gap = 0.14 } = {}) {
    $$(box, '.hl-eyebrow, .hl, .hl-sub').forEach((p, i) => riseWords(p, t, start + i * gap, stagger, 0.8));
  }
  /** Moves a headline box from where it was placed by `dy` and scales it, between t0 and t1. */
  function lift(box, t, t0, t1, dy, scale) {
    const p = E.inout(seg(t, t0, t1));
    setStyle(box, 'transform', `translate3d(0, ${(dy * p).toFixed(2)}px, 0) scale(${lerp(1, scale, p).toFixed(4)})`);
    return p;
  }
  /** Lines under a headline that change on the beat: [from, to, text], each rising in and out. */
  function captions(node, items, { dark, y, size = 44, weight = 600 }) {
    const box = el(`<div class="caps ${dark ? 'on-dark' : 'on-light'}" style="top:${y}px"></div>`);
    const nodes = items.map(([, , text]) => {
      const n = el(`<div class="cap" style="font-size:${size}px;font-weight:${weight}">${words(text)}</div>`);
      box.appendChild(n);
      return n;
    });
    node.appendChild(box);
    return (t) => {
      items.forEach(([a, b], i) => {
        const n = nodes[i];
        const on = t >= a - 0.05 && t < b;
        show(n, on);
        if (!on) return;
        riseWords(n, t, a, 0.035, 0.6);
        const out = E.inout(seg(t, b - 0.28, b));
        setStyle(n, 'opacity', (1 - out).toFixed(3));
        setStyle(n, 'transform', `translate3d(0, ${(-14 * out).toFixed(1)}px, 0)`);
      });
    };
  }
  /** The fine print at the foot of the frame. */
  function footnote(node, text, { dark }) {
    const n = el(`<div class="fine ${dark ? 'on-dark' : 'on-light'}">${esc(text)}</div>`);
    node.appendChild(n);
    return (t, a, b) => {
      const p = window_(t, a, b, 0.5, 0.3);
      show(n, p > 0.001);
      setStyle(n, 'opacity', p.toFixed(3));
    };
  }
  /** A screen floating in: from below, tilted back, then settled; then a slow drift. */
  function float(node, t, t0, { dur = 0.8, dy = 90, tilt = 14, x = 0, y = 0, scale = 1, drift = 0, rotY = 0 } = {}) {
    const p = E.expo(seg(t, t0, t0 + dur));
    const o = E.fluid(seg(t, t0, t0 + dur * 0.55));
    const d = drift * (t - t0);
    show(node, o > 0.001);
    setStyle(node, 'opacity', o.toFixed(3));
    setStyle(node, 'transform', `translate3d(${x.toFixed(1)}px, ${(y + (1 - p) * dy - d).toFixed(2)}px, 0) perspective(2400px) rotateX(${((1 - p) * tilt).toFixed(2)}deg) rotateY(${((1 - p) * rotY).toFixed(2)}deg) scale(${scale.toFixed(4)})`);
    return p;
  }
  /** Frames a point (cx, cy) of a container at scale s: the point goes to the frame's centre. */
  function camera(node, [cx, cy, s], ox = 0, oy = 0) {
    const x = 960 - (ox + cx) * s;
    const y = 540 - (oy + cy) * s;
    setStyle(node, 'transform', `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, 0) scale(${s.toFixed(4)})`);
  }
  Object.assign(K, { headline, title, lift, captions, footnote, float, camera });

  // ---------- Scenes ----------
  K.builders = {};
  /** Registers a scene's builder: (node, S, E, at) => render(t), where S and E are its first
   *  and last second and at(beats) is S plus that many beats. */
  K.define = (name, build) => {
    K.builders[name] = build;
  };
})();
