// Jellyfesh v0.1.1 "Refrain" promo: the stage. Loaded after the v0.1.0 film's kit
// (../scene-v0.1.0/kit.js: the app's components, the easing curves, the DOM helpers), whose
// timeline it replaces, and before the scenes. A deterministic timeline again: render.mjs calls
// window.renderAt(t) for each frame; nothing reads a clock.
//
// The music (music/make_music_v0.1.1.py) is a waltz at 90 BPM: a beat is 2/3 s and a bar 2 s,
// after half a second of silence. Scenes start on bars and what happens in them lands on beats.
//
// One space holds everything. The eye is 2000 px in front of the frame's centre; the screens are
// CSS boxes in that perspective and the ribbons (flow.js) are drawn with the same one, 100 px to
// a unit, so a ribbon can pass behind one screen and in front of the next.
(() => {
  'use strict';
  const K = window.K;
  const { E, clamp, lerp, seg, bezier, el, $, $$, show, setStyle, esc } = K;

  K.BEAT = 2 / 3;
  K.BAR = 2;
  K.LEAD = 0.5;
  /** The time of a beat of a bar. */
  K.at = (bar, beat = 0) => K.LEAD + bar * K.BAR + beat * K.BEAT;

  // [first bar, bars]. The order of the film; the sections of the music start at 0, 6, 18, 30,
  // 46, 54, 62, 74 and 80.
  K.SCENES = {
    open: [0, 6],
    listen: [6, 12],
    fonts: [18, 3],
    glass: [21, 3],
    fluid: [24, 3],
    tryIt: [27, 3],
    radio: [30, 5],
    fresh: [35, 3],
    shuffle: [38, 2],
    sources: [40, 3],
    signIn: [43, 3],
    downloads: [46, 8],
    sound: [54, 4],
    follow: [58, 4],
    aiLyrics: [62, 3],
    sorting: [65, 3],
    code: [68, 2],
    everywhere: [70, 4],
    score: [74, 6],
    end: [80, 7],
  };
  K.DURATION = K.LEAD + 87 * K.BAR + 1.5;

  // ---------- Motion ----------
  // Things arrive quickly and settle slowly, leave the other way round, and move between two
  // places along one curve.
  Object.assign(E, {
    arrive: bezier(0.1, 0.9, 0.2, 1),
    leave: bezier(0.7, 0, 1, 0.5),
    glide: bezier(0.6, 0, 0.1, 1),
    drift: bezier(0.4, 0, 0.6, 1),
  });
  /** 0 → 1 over d seconds from a. */
  K.rise = (t, a, d = 0.7, e = E.arrive) => e(seg(t, a, a + d));
  /** How far something has come into sight, over d seconds from a: gently at both ends. The curves
   *  above begin or end nearly upright, so a fade on them would happen in a single frame. */
  K.sight = (t, a, d = 0.4) => {
    const p = seg(t, a, a + d);
    return p * p * (3 - 2 * p);
  };
  /** 1 while on: coming into sight over `din` from a, out of it over `dout` up to b. */
  K.span = (t, a, b, din = 0.45, dout = 0.4) => K.sight(t, a, din) * (1 - K.sight(t, b - dout, dout));

  /** A box of w × h in the space, centred on the frame's centre until place() moves it. */
  K.box = (parent, html, w, h, cls = '') => {
    const n = el(`<div class="solid ${cls}" style="width:${w}px;height:${h}px;left:${960 - w / 2}px;top:${540 - h / 2}px"></div>`);
    if (html instanceof Node) n.appendChild(html);
    else n.innerHTML = html;
    parent.appendChild(n);
    return n;
  };
  /** Puts a box where it belongs: x, y, z in px from the frame's centre, turns in degrees. */
  K.place = (node, { x = 0, y = 0, z = 0, rx = 0, ry = 0, rz = 0, s = 1, o = 1, blur = 0 }) => {
    show(node, o > 0.002);
    if (node.glass) show(node.glass.layer, o > 0.002);
    if (o <= 0.002) return;
    setStyle(node, 'opacity', o >= 0.999 ? '1' : o.toFixed(3));
    const turn = `${rx ? ` rotateX(${rx.toFixed(3)}deg)` : ''}${ry ? ` rotateY(${ry.toFixed(3)}deg)` : ''}${rz ? ` rotateZ(${rz.toFixed(3)}deg)` : ''}`;
    const transform = `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, ${z.toFixed(2)}px)${turn} scale(${s.toFixed(4)})`;
    setStyle(node, 'transform', transform);
    setStyle(node, 'filter', blur > 0.05 ? `blur(${blur.toFixed(2)}px)` : 'none');
    if (node.glass) cutGlass(node.glass, transform, o);
  };
  /** Glass under a box: what is behind the box, blurred, on a flat layer of its own that is cut to
   *  the box's outline as the eye sees it. A backdrop-filter on the box itself loses its glass
   *  along one edge once the box is turned: the browser measures it without the perspective. */
  K.glass = (node, { blur, saturate = 1, radius }) => {
    const layer = el('<div class="under-glass"></div>');
    layer.style.backdropFilter = `blur(${blur}px) saturate(${saturate})`;
    node.before(layer);
    node.glass = { layer, radius, w: parseFloat(node.style.width), h: parseFloat(node.style.height) };
    return node;
  };
  const EYE = 2000;
  function cutGlass({ layer, radius: r, w, h }, transform, o) {
    const m = new DOMMatrix(transform);
    const points = [];
    // Round each corner, clockwise from the bottom right.
    [[1, 1], [-1, 1], [-1, -1], [1, -1]].forEach(([sx, sy], k) => {
      for (let i = 0; i <= 10; i++) {
        const a = ((k + i / 10) * Math.PI) / 2;
        const q = m.transformPoint(new DOMPoint(sx * (w / 2 - r) + r * Math.cos(a), sy * (h / 2 - r) + r * Math.sin(a)));
        const near = EYE / (EYE - q.z);
        points.push([960 + q.x * near, 540 + q.y * near]);
      }
    });
    const left = Math.floor(Math.min(...points.map((q) => q[0])));
    const top = Math.floor(Math.min(...points.map((q) => q[1])));
    setStyle(layer, 'left', `${left}px`);
    setStyle(layer, 'top', `${top}px`);
    setStyle(layer, 'width', `${Math.ceil(Math.max(...points.map((q) => q[0]))) - left}px`);
    setStyle(layer, 'height', `${Math.ceil(Math.max(...points.map((q) => q[1]))) - top}px`);
    setStyle(layer, 'clipPath', `polygon(${points.map(([x, y]) => `${(x - left).toFixed(2)}px ${(y - top).toFixed(2)}px`).join(',')})`);
    setStyle(layer, 'opacity', o >= 0.999 ? '1' : o.toFixed(3));
  }
  /** Where a box is between two placings. */
  K.between = (a, b, p) => {
    const out = {};
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const d = k === 's' || k === 'o' ? 1 : 0;
      out[k] = lerp(a[k] ?? d, b[k] ?? d, p);
    }
    return out;
  };
  /** A box's way through [time, placing, ease to the next] keys. */
  K.path = (keys) => (t) => {
    if (t <= keys[0][0]) return keys[0][1];
    for (let i = 0; i < keys.length - 1; i++) {
      const [t0, v0, e0] = keys[i];
      const [t1, v1] = keys[i + 1];
      if (t < t1) return K.between(v0, v1, (e0 || E.glide)((t - t0) / (t1 - t0)));
    }
    return keys[keys.length - 1][1];
  };
  /** The arrival every screen shares: up from below and behind, tipped back, then flat. */
  K.arrive = (t, a, to = {}, { d = 1.1, dy = 150, dz = -420, rx = 16, ry = 0 } = {}) => {
    const p = E.arrive(seg(t, a, a + d));
    const o = K.sight(t, a - 0.04, d * 0.4);
    return { ...to, y: (to.y || 0) + (1 - p) * dy, z: (to.z || 0) + (1 - p) * dz, rx: (to.rx || 0) + (1 - p) * rx, ry: (to.ry || 0) + (1 - p) * ry, o: (to.o ?? 1) * o };
  };
  /** The departure: a little towards the eye, and gone. */
  K.depart = (v, t, b, { d = 0.45, dy = -40, dz = 160 } = {}) => {
    const p = E.leave(seg(t, b - d, b));
    return p <= 0 ? v : { ...v, y: (v.y || 0) + dy * p, z: (v.z || 0) + dz * p, o: (v.o ?? 1) * (1 - K.sight(t, b - d, d)) };
  };
  /** A slow sway, so nothing in the space is ever quite still. */
  K.sway = (t, phase = 0, deg = 1) => ({ rx: Math.sin(t * 0.55 + phase) * 0.7 * deg, ry: Math.cos(t * 0.42 + phase * 1.7) * 1.1 * deg });

  // ---------- Type ----------
  /** A line of type in words, each rising a little out of a soft blur. `{pro}` is the Pro mark. */
  K.type = (parent, text, { size = 84, weight = 600, x = null, y = 0, w = 1700, align = 'center', cls = '', tint = '', lh = 1.12 } = {}) => {
    const left = x === null ? 960 - w / 2 : x;
    const lines = (Array.isArray(text) ? text : [text]).map((l) => `<span class="line">${l.split(' ').map((q) => `<span class="w">${q === '{pro}' ? '<span class="pro-tag">Pro</span>' : q.replace(/^\*(.*)\*$/, '<b>$1</b>').replace(/_/g, '\u00a0')}</span>`).join(' ')}</span>`);
    const n = el(`<div class="type ${cls}" style="left:${left}px;top:${y}px;width:${w}px;text-align:${align};font-size:${size}px;font-weight:${weight};line-height:${lh}${tint ? `;color:${tint}` : ''}">${lines.join('')}</div>`);
    n.words = $$(n, '.w');
    parent.appendChild(n);
    show(n, false);
    return n;
  };
  /** Shows a line from a to b (b = null: for good), its words one after another. */
  K.say = (n, t, a, b = null, { step = 0.055, d = 0.75, dy = 26, out = 0.4, soft = 10 } = {}) => {
    const on = t >= a && (b === null || t < b);
    show(n, on);
    if (!on) return;
    n.words.forEach((q, i) => {
      const p = E.arrive(seg(t, a + i * step, a + i * step + d));
      setStyle(q, 'opacity', K.sight(t, a + i * step - 0.03, d * 0.5).toFixed(3));
      setStyle(q, 'transform', p < 1 ? `translate3d(0, ${((1 - p) * dy).toFixed(2)}px, 0)` : 'none');
      setStyle(q, 'filter', p < 0.985 ? `blur(${((1 - p) * soft).toFixed(2)}px)` : 'none');
    });
    const q = b === null ? 0 : E.leave(seg(t, b - out, b));
    setStyle(n, 'opacity', (b === null ? 1 : 1 - K.sight(t, b - out, out)).toFixed(3));
    setStyle(n, 'transform', q > 0 ? `translate3d(0, ${(-18 * q).toFixed(2)}px, 0)` : 'none');
  };
  // ---------- The pointer ----------
  /** A round, soft pointer: no system's arrow. It glides between [time, x, y] keys (frame px)
   *  and presses at the times given. */
  K.pointer = (parent) => {
    const n = el('<div class="pointer"><i></i><b></b></div>');
    parent.appendChild(n);
    return n;
  };
  K.point = (n, t, keys, presses, a, b) => {
    const o = K.span(t, a, b, 0.35, 0.3);
    show(n, o > 0.002);
    if (o <= 0.002) return;
    const [x, y] = K.track(keys.map(([q, x, y]) => [q, [x, y], E.glide]))(t);
    let dip = 0;
    let ring = 0;
    for (const p of presses) {
      const q = seg(t, p - 0.12, p + 0.22);
      if (q > 0 && q < 1) dip = Math.sin(Math.PI * q);
      const r = seg(t, p, p + 0.6);
      if (r > 0 && r < 1) ring = r;
    }
    setStyle(n, 'opacity', o.toFixed(3));
    setStyle(n, 'transform', `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, 0)`);
    setStyle(n.firstElementChild, 'transform', `scale(${(1 - 0.28 * dip).toFixed(4)})`);
    setStyle(n.lastElementChild, 'opacity', (ring > 0 ? (1 - ring) * 0.55 : 0).toFixed(3));
    setStyle(n.lastElementChild, 'transform', `scale(${(0.6 + 1.9 * E.arrive(ring)).toFixed(4)})`);
  };
  /** How far a press has gone at time t: 1 → a dip → 1. */
  K.dip = (t, at, depth = 0.06) => 1 - depth * Math.sin(Math.PI * seg(t, at - 0.1, at + 0.22));

  // ---------- Lyrics, as v0.1.1 shows them ----------
  // No blur, no glow and no scaling (LyricsPane.svelte): a sung line at 38 %, a coming one at 67 %.
  /** Lines of lyrics, each with an optional translation under it. */
  K.crispLines = (lines, { size = 40, pitch = 80, top = 0 } = {}) =>
    `<div class="crisp" style="--size:${size}px">${lines.map(([l, tr], i) => `<div class="cl" data-i="${i}" style="top:${top + i * pitch}px"><span class="text">${K.lyricWords(l)}</span>${tr ? `<span class="tr">${esc(tr)}</span>` : ''}</div>`).join('')}</div>`;

  // ---------- Scenes ----------
  K.builders = {};
  K.prepare = [];
  K.define = (name, build) => {
    K.builders[name] = build;
  };
  Object.assign(K, { clampTo: clamp });
})();
