// Jellyfesh v0.1.1 "Refrain" promo: how the five ribbons move through the film. One sheet of
// satin, cut into five, follows one curve; each scene has a pose for it (where it runs, how it
// turns, how far the five stand apart) and between scenes one pose becomes the next, so the
// ribbons never leave. Some poses are shapes of their own: Radio's five orbits, the equalizer's
// curve, AI Sorting's five lanes, the five lines of a staff, and at the end the five tentacles of
// the app's icon.
(() => {
  'use strict';
  const K = window.K;
  const { E, clamp, lerp, seg } = K;
  const at = K.at;
  const N = 160;
  const TAU = Math.PI * 2;
  const deg = Math.PI / 180;

  // The moments the ribbons are drawn anew, just as a scene or a section starts.
  K.CUT = { record: at(14, 2.5), yours: at(18) - 0.05, radio: at(30) - 0.05, sound: at(54) - 0.1, sorting: at(65) - 0.05, code: at(68) - 0.05 };

  // A pose. Lengths are in units (100 px at the frame's plane), angles in degrees; x runs along
  // the ribbons. The master curve is two waves in y, one in z, and a twist; p1, p2, pz and pt are
  // where those waves stand in the middle of the pose's time, and s1…st how fast they move on.
  // arc, eq, lane and icon are how much of each shape there is (0…1).
  const REST = {
    cx: 0, cy: 0, cz: 0, roll: 0, yaw: 0, pitch: 14,
    len: 36, w: 1.1, across: 1.3, above: 0.42, lag: 0.35,
    a1: 2.0, k1: 0.2, s1: 0.12, p1: 0, a2: 0.25, k2: 0.41, s2: -0.1, p2: 1.1, az: 1.2, kz: 0.15, sz: 0.09, pz: 0.7,
    face: 34, turn: 36, kt: 0.17, st: 0.1, pt: 0,
    loose: 0.18,
    arc: 0, ax: 0, ay: -5.2, adz: 0, ar: 4.6, ad: 1.9, aw: 0.44, tilt: 49, bank: 0, a0: 0, a1r: 180, afan: 0, aspin: 0, atip: 0,
    eq: 0,
    lane: 0, ly: 0, lz: 0, ld: 1.5, lw: 0.6, lt: 0, lr: 0, lwave: 0.12,
    icon: 0,
  };
  // [time it is fully reached, seconds it takes to get there, pose]
  const POSES = [
    // The five notes: a rising staff under the first line.
    [0, 0, { cx: 2.2, cy: -4.1, roll: 9, a1: 1.45, p1: -0.35, face: 38, turn: 26, pt: 0.6 }],
    // The title: the ribbons lift and open behind it.
    [at(4, 2), 2.8, { cy: -1.0, cz: -5, roll: 7, a1: 2.6, w: 1.6, across: 1.95, p1: 0.9, face: 32 }],
    // Now Playing: a wide bow behind the window.
    [at(6, 2), 2.4, { cy: -1.4, cz: -7, roll: 16, a1: 2.6, w: 1.9, across: 2.3, p1: 0.2, face: 40, turn: 30 }],
    [at(9, 2), 3.0, { cx: -1, cy: -0.4, cz: -6, roll: -14, a1: 2.6, w: 1.8, across: 2.2, p1: 1.6, face: 36, turn: 34 }],
    [at(12, 1), 2.4, { cy: 0.6, cz: -6, roll: 20, a1: 2.2, w: 1.7, across: 2.1, p1: 2.4, face: 36, turn: 34 }],
    // Around the record: five arcs, turning with it.
    [K.CUT.record, 0, { arc: 1, ax: 4.35, ay: -0.15, adz: -0.6, ar: 4.05, ad: 0.7, aw: 0.28, tilt: 24, bank: 10, a0: -70, a1r: 150, afan: 47, aspin: -9, atip: 1 }],
    // "Make it yours": big folds near the eye.
    [K.CUT.yours, 0, { cy: 0.1, cz: 0.5, roll: -16, a1: 2.6, k1: 0.2, a2: 0.12, p1: 2.0, w: 1.9, across: 2.0, above: 0.55, face: 42, turn: 40, az: 2.0, pt: 1.0 }],
    [at(19, 1), 1.8, { cy: 0.2, cz: -6, roll: -20, a1: 3.0, p1: 2.0, w: 2.0, across: 2.3, face: 40, turn: 34 }],
    // Behind the six panes of glass: straight across, sharp.
    [at(21, 1), 2.0, { cy: -2.0, cz: -2.2, roll: 5, a1: 1.6, k1: 0.27, p1: 0.4, w: 1.2, across: 1.5, face: 44, turn: 34, pt: 0.4 }],
    [at(24, 1), 1.8, { cy: -0.2, cz: -6, roll: 22, a1: 2.6, p1: 1.0, w: 1.9, across: 2.3, face: 38, turn: 32 }],
    [at(27, 1), 1.8, { cy: 0.4, cz: -6, roll: -16, a1: 2.6, p1: 2.8, w: 1.9, across: 2.3, face: 38, turn: 32 }],
    // Radio: five orbits, from the songs you love outwards.
    [K.CUT.radio, 0, { arc: 1, ax: 0, ay: -5.3, ar: 4.9, ad: 1.95, aw: 0.5, tilt: 50, bank: 8, a0: -12, a1r: 192 }],
    [at(35, 1.8), 1.35, { cy: -0.6, cz: -6, roll: 12, a1: 2.6, p1: 0.7, w: 1.9, across: 2.3, face: 38, turn: 32 }],
    [at(38, 1), 1.8, { cy: 0.4, cz: -5, roll: -24, a1: 2.6, p1: 2.2, w: 1.7, across: 2.0, face: 38, turn: 36 }],
    [at(40, 1), 1.8, { cy: -1.6, cz: -6, roll: 10, a1: 2.4, p1: 0.2, w: 1.9, across: 2.2, face: 40, turn: 30 }],
    [at(43, 1), 1.8, { cy: -0.6, cz: -6, roll: -12, a1: 2.6, p1: 1.8, w: 1.9, across: 2.2, face: 38, turn: 32 }],
    // Downloads: falling, top left to bottom right.
    [at(46, 1), 2.4, { cx: -2.2, cy: 0.4, cz: -4.5, roll: -42, a1: 2.2, p1: 1.2, w: 1.7, across: 2.0, face: 40, turn: 34 }],
    [at(50, 1), 2.0, { cx: 1.4, cy: -0.4, cz: -5, roll: -28, a1: 2.6, p1: 2.4, w: 1.8, across: 2.1, face: 38, turn: 32 }],
    [at(52, 1), 1.8, { cy: 0.2, cz: -6, roll: 14, a1: 2.6, p1: 0.4, w: 1.9, across: 2.2, face: 38, turn: 32 }],
    // Night: the ribbons take the equalizer's curve.
    [K.CUT.sound, 0, { eq: 1, cz: 0 }],
    [at(56, 1.9), 1.25, { cy: -3.2, cz: -2, roll: 3, a1: 0.9, k1: 0.3, p1: 0.4, w: 0.9, across: 1.1, face: 40, turn: 30 }],
    [at(58, 1), 2.0, { cy: -0.4, cz: -8, roll: -12, a1: 2.8, p1: 1.8, w: 2.2, across: 2.6, face: 38, turn: 32 }],
    // Dusk: AI Lyrics.
    [at(62, 1), 2.4, { cy: -0.4, cz: -5, roll: 18, a1: 2.8, p1: 0.4, w: 1.8, across: 2.1, face: 40, turn: 36 }],
    // AI Sorting: five lanes, one for each group.
    [K.CUT.sorting, 0, { lane: 1, ly: -1.05, lz: -0.6, ld: 1.42, lw: 0.6, lt: -8, lr: 0, lwave: 0.1 }],
    [K.CUT.code, 0, { cy: -0.4, cz: -3, roll: -15, a1: 2.2, k1: 0.23, p1: 2.1, w: 1.2, across: 0.9, above: 0.6, face: 44, turn: 60 }],
    [at(70, 1), 2.0, { cy: -0.8, cz: -6, roll: 11, a1: 2.6, p1: 0.4, w: 1.9, across: 2.2, face: 40, turn: 32 }],
    // The staff.
    [at(74, 1), 2.6, { lane: 1, ly: -0.55, lz: 0, ld: 1.32, lw: 0.055, lt: 0, lr: 0, lwave: 0.16 }],
    // "Come back to your music."
    [at(81, 0.2), 2.4, { cx: 0.6, cy: -3.3, cz: -3, roll: 8, a1: 1.7, p1: 0.1, w: 1.25, across: 1.45, face: 38, turn: 30 }],
    [at(81, 0.5), 0.1, 'same'],
    // The five stand up side by side, the top one on the left, where the icon's tentacles will be.
    [at(82, 0.1), 1.75, { lane: 1, ly: 0, lz: 0, ld: 2.0625, lw: 0.464, lt: 0, lr: 90, lwave: 0.05 }],
  ];
  K.POSES = POSES;
  const WAVES = [['p1', 's1'], ['p2', 's2'], ['pz', 'sz'], ['pt', 'st']];
  let ready = null;
  /** The poses with their waves' phases at t = 0, each the nearest turn to the one before. */
  function poses() {
    if (ready) return ready;
    ready = POSES.map(([reach, d, own], i) => {
      if (own === 'same') return [reach, d, own];
      const until = i + 1 < POSES.length ? POSES[i + 1][0] - POSES[i + 1][1] : reach + 6;
      const q = { ...REST, ...own };
      const mid = (reach + Math.max(reach, until)) / 2;
      for (const [ph, sp] of WAVES) q[ph] -= q[sp] * mid;
      return [reach, d, q];
    });
    for (let i = 1; i < ready.length; i++) {
      const before = ready[i - 1][2];
      // The same pose again, so the next shape's numbers don't reach back into the one before.
      if (ready[i][2] === 'same') {
        ready[i][2] = { ...before };
        continue;
      }
      const [reach, d, q] = ready[i];
      const when = reach - d / 2;
      // A shape's own numbers hold while it comes and goes, so only its share moves.
      for (const [share, own] of [['arc', ['ax', 'ay', 'adz', 'ar', 'ad', 'aw', 'tilt', 'bank', 'a0', 'a1r', 'afan', 'aspin', 'atip']], ['lane', ['ly', 'lz', 'ld', 'lw', 'lt', 'lr', 'lwave']]]) {
        if (q[share] === 0 && before[share] > 0) for (const k of own) q[k] = before[k];
        if (q[share] > 0 && before[share] === 0) for (const k of own) before[k] = q[k];
      }
      // Compare where the waves stand while one pose becomes the next.
      for (const [ph, sp] of WAVES) {
        const gap = q[ph] + q[sp] * when - (before[ph] + before[sp] * when);
        q[ph] -= Math.round(gap / TAU) * TAU;
      }
    }
    return ready;
  }

  function poseAt(t) {
    const list = poses();
    let i = 0;
    while (i < list.length - 1 && t >= list[i + 1][0] - list[i + 1][1]) i++;
    return poseUpTo(list, i, t);
  }
  /** The pose at t, blending into the i-th (from a blend of those before when they follow closely). */
  function poseUpTo(list, i, t) {
    const [reach, d, to] = list[i];
    if (i === 0 || t >= reach) return to;
    const p = E.drift(seg(t, reach - d, reach));
    const from = poseUpTo(list, i - 1, t);
    const out = {};
    for (const k in to) out[k] = lerp(from[k], to[k], p);
    return out;
  }

  /** The master curve at x: position, and the twist. */
  function curve(q, x, t) {
    return [
      x,
      q.a1 * Math.sin(q.k1 * x + q.s1 * t + q.p1) + q.a2 * Math.sin(q.k2 * x + q.s2 * t + q.p2),
      q.az * Math.sin(q.kz * x + q.sz * t + q.pz),
      (q.face + q.turn * Math.sin(q.kt * x + q.st * t + q.pt)) * deg,
    ];
  }

  // ---------- The shapes ----------
  /** Radio's orbits: a point at angle `th` (degrees, 180 at the left, 0 at the right) of the
   *  i-th, and the direction across. */
  function orbit(q, i, th) {
    const r = q.ar + q.ad * i;
    const c = Math.cos(th * deg);
    const s = Math.sin(th * deg);
    const cf = Math.cos(q.tilt * deg);
    const sf = Math.sin(q.tilt * deg);
    const cb = Math.cos(q.bank * deg);
    const sb = Math.sin(q.bank * deg);
    const out = [c, s * cf, -s * sf];
    return {
      p: [q.ax + r * out[0], q.ay + r * out[1], q.adz + r * out[2]],
      a: [cb * out[0], cb * out[1] + sb * sf, cb * out[2] + sb * cf],
      w: q.aw,
    };
  }

  // The equalizer: ten bands (31 Hz to 16 kHz) and what they are set to, in dB, over time. The
  // presets are the core's own (core/jf-engine/src/dsp/eq.rs).
  const BANDS = 10;
  const EQ_X = (k) => -7.2 + 1.6 * k;
  const PRESETS = {
    flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    bass_boost: [6, 5, 4, 2, 0.5, 0, 0, 0, 0, 0],
    vocal: [-2, -2, -1, 0, 1.5, 3, 3, 2, 0, -1],
    treble: [0, 0, 0, 0, 0, 0, 1.5, 3, 4.5, 6],
  };
  const OWN = [4.5, 3.5, 1, -2, -3, -1, 2, 4, 5, 3];
  // [time, the preset it goes to]; `own` is a curve set by hand.
  const EQ_KEYS = [[at(54, 1), 'flat'], [at(54, 2), 'bass_boost'], [at(55, 0.5), 'vocal'], [at(55, 2), 'own']];
  const gainsOf = (name) => (name === 'own' ? OWN : PRESETS[name]);
  function gain(k, t) {
    let v = 0;
    EQ_KEYS.forEach(([a, name]) => {
      v = lerp(v, gainsOf(name)[k], E.glide(seg(t, a + k * 0.03, a + k * 0.03 + 0.8)));
    });
    return v;
  }
  const DB = 0.36; // units a dB
  function eqCurve(x, t) {
    // Catmull-Rom through the ten knobs, level beyond them.
    const u = (x + 7.2) / 1.6;
    const g = (k) => gain(clamp(k, 0, BANDS - 1), t) * DB;
    if (u <= 0) return g(0);
    if (u >= BANDS - 1) return g(BANDS - 1);
    const k = Math.floor(u);
    const f = u - k;
    const [a, b, c, d] = [g(k - 1), g(k), g(k + 1), g(k + 2)];
    return b + 0.5 * f * (c - a + f * (2 * a - 5 * b + 4 * c - d + f * (3 * (b - c) + d - a)));
  }
  const EQ_Y = -0.75;
  K.eq = { BANDS, x: EQ_X, y: (k, t) => EQ_Y + gain(k, t) * DB, gain, KEYS: EQ_KEYS };
  function eqShape(i, s, t, len) {
    const x = (s - 0.5) * len;
    // The last ribbon is the curve itself, in front; the others echo it, each further back,
    // flatter and lower.
    const m = 4 - i;
    const y = eqCurve(x, t) * (1 - 0.16 * m) + EQ_Y - 0.62 * m - 0.2 * m * Math.sin(0.42 * x + 0.5 * t + 1.1 * i) * 0.6;
    return { p: [x, y, -0.5 * m], a: [0, Math.cos(0.5), Math.sin(0.5)], w: 0.3 + 0.03 * m };
  }

  /** Lanes: five level bands, the first at the bottom, in the order the waves have. */
  function lane(q, i, s, t, len) {
    const x = (s - 0.5) * len;
    const y = q.ly + (i - 2) * q.ld + q.lwave * Math.sin(0.32 * x + 0.55 * t + 0.5 * i);
    const c = Math.cos(q.lr * deg);
    const n = Math.sin(q.lr * deg);
    const l = q.lt * deg;
    return { p: [c * x - n * y, n * x + c * y, q.lz + 0.25 * Math.sin(0.25 * x + 0.4 * t + i)], a: [-n * Math.cos(l), c * Math.cos(l), -Math.sin(l)], w: q.lw };
  }
  K.laneY = (i, x, t) => {
    const q = poseAt(t);
    return q.ly + (i - 2) * q.ld + q.lwave * Math.sin(0.32 * x + 0.55 * t + 0.5 * i);
  };

  // The icon at the end: its box, and its tentacles (website/assets/icon-ice.svg, 1024 wide). The
  // view is six times nearer at first, so the tentacles are five tall bands across the frame;
  // then it draws back until the whole icon is there.
  const ICON = { size: 440, x: 960, y: 400 };
  const TENTACLES = [[352, 634], [432, 720], [512, 786], [592, 700], [672, 628]];
  const BACK = [at(83, 2.2), at(84, 2.3)];
  K.ICON = ICON;
  const NEAR = 6;
  K.iconView = (t) => {
    const z = NEAR ** (1 - E.glide(seg(t, BACK[0], BACK[1])));
    return { z, y: 445.8 - (445.8 - ICON.y) * z };
  };
  /** The time each ribbon takes its tentacle's length: the last five notes, from left to right. */
  const SETTLE = [at(83, 2), at(83, 0), at(82, 2), at(82, 1), at(82, 0)];
  K.SETTLE = SETTLE;
  function tentacle(i, s, t) {
    const { z, y } = K.iconView(t);
    const k = (ICON.size / 1024) * z;
    const [x, end] = TENTACLES[4 - i];
    const y0 = y + (524 - 18 - 512) * k;
    const y1 = y + (end + 18 - 512) * k;
    // Plucked by its note: a string's swing that dies away.
    const dt = Math.max(0, t - SETTLE[i]);
    const swing = 7 * Math.exp(-3.6 * dt) * Math.sin(2 * Math.PI * 5.5 * dt) * Math.sin(Math.PI * s);
    const px = ICON.x + (x - 512) * k + swing;
    return { p: [(px - 960) / 100, (540 - lerp(y1, y0, s)) / 100, 0], a: [-1, 0, 0], w: (18 * k) / 100, len: (y1 - y0) / 100 };
  }
  const settled = (i, t) => E.glide(seg(t, SETTLE[i] - 0.68, SETTLE[i] + 0.22));
  K.settled = settled;
  /** How far the ribbons have taken the icon's blue. */
  const iced = (t) => E.drift(seg(t, BACK[0], BACK[1] - 0.2));

  // Where the ribbons start anew: they fade away just before (main.js, LENS) and are drawn from
  // their beginning again, one after another. [when each begins (s), seconds it takes]
  const ENTER = [at(0, 0), at(0, 1), at(0, 2), at(1, 0), at(1, 2)];
  const CUTS = [
    [0, (i) => ENTER[i] - 0.12, 2.42],
    [K.CUT.record, (i) => K.CUT.record + 0.1 * i, 1.5],
    [K.CUT.yours, (i) => K.CUT.yours + 0.05 * i, 1.3],
    [K.CUT.radio, (i) => K.CUT.radio + 0.09 * i, 1.4],
    [K.CUT.sound, (i) => K.CUT.sound + 0.07 * i, 1.5],
    [K.CUT.sorting, (i) => K.CUT.sorting + 0.1 * (4 - i), 1.3],
    [K.CUT.code, (i) => K.CUT.code + 0.06 * i, 1.4],
  ];
  /** How far each ribbon has come into the frame (0…1 along its length). */
  function head(i, t) {
    let c = CUTS[0];
    for (const k of CUTS) if (t >= k[0]) c = k;
    const a = c[1](i);
    return E.arrive(seg(t, a, a + c[2])) * 1.04;
  }

  const unit = (v) => {
    const l = Math.hypot(v[0], v[1], v[2]) || 1;
    return [v[0] / l, v[1] / l, v[2] / l];
  };
  const mixv = (a, b, p) => [lerp(a[0], b[0], p), lerp(a[1], b[1], p), lerp(a[2], b[2], p)];

  /** Writes the five ribbons at time t into P (centre line, half width) and A (across, half
   *  thickness), n points each. */
  function geometry(t, P, A, n = N) {
    const q = poseAt(t);
    const cr = Math.cos(q.roll * deg);
    const sr = Math.sin(q.roll * deg);
    const cy = Math.cos(q.yaw * deg);
    const sy = Math.sin(q.yaw * deg);
    const cp = Math.cos(q.pitch * deg);
    const sp = Math.sin(q.pitch * deg);
    const turn = (v) => {
      // Pitch, then yaw, then roll.
      const y1 = cp * v[1] - sp * v[2];
      const z1 = sp * v[1] + cp * v[2];
      const x2 = cy * v[0] + sy * z1;
      const z2 = -sy * v[0] + cy * z1;
      return [cr * x2 - sr * y1, sr * x2 + cr * y1, z2];
    };
    for (let i = 0; i < 5; i++) {
      const m = i - 2;
      const h = Math.min(head(i, t), lerp(1.04, 1, Math.max(q.arc * q.atip, settled(i, t))));
      const home = settled(i, t);
      for (let k = 0; k < n; k++) {
        const o = (i * n + k) * 4;
        const u = k / (n - 1);
        const s = lerp(u, 0.5 - 0.5 * Math.cos(Math.PI * u), 0.72) * h;
        const x = (s - 0.5) * q.len;
        const xi = x + q.lag * m;
        const [, y, z, tw] = curve(q, xi, t);
        const e = 0.05;
        const c2 = curve(q, xi + e, t);
        const tl = Math.hypot(e, c2[1] - y, c2[2] - z);
        const T = [e / tl, (c2[1] - y) / tl, (c2[2] - z) / tl];
        // Across: flat (away from the eye) at 0°, upright at 90°.
        const a0 = [0, Math.sin(tw), -Math.cos(tw)];
        const d = a0[0] * T[0] + a0[1] * T[1] + a0[2] * T[2];
        const a = unit([a0[0] - d * T[0], a0[1] - d * T[1], a0[2] - d * T[2]]);
        const b = [T[1] * a[2] - T[2] * a[1], T[2] * a[0] - T[0] * a[2], T[0] * a[1] - T[1] * a[0]];
        const own = q.loose * Math.sin(0.33 * x + 1.9 * i + 0.3 * t);
        const acr = m * q.across + own;
        const abv = m * q.above;
        let p = turn([x + a[0] * acr + b[0] * abv, y + a[1] * acr + b[1] * abv, z + a[2] * acr + b[2] * abv]);
        let w = turn(a);
        let half = q.w;
        p = [p[0] + q.cx, p[1] + q.cy, p[2] + q.cz];
        const join = (shape, share) => {
          p = mixv(p, shape.p, share);
          w = mixv(w, unit(shape.a), share);
          half = lerp(half, shape.w, share);
        };
        if (q.arc > 0) join(orbit(q, i, lerp(q.a1r, q.a0, s) + q.afan * i + q.aspin * t), q.arc);
        if (q.eq > 0) join(eqShape(i, s, t, q.len), q.eq);
        if (q.lane > 0) join(lane(q, i, s, t, q.len), q.lane);
        if (home > 0) join(tentacle(i, s, t), home);
        w = unit(w);
        P[o] = p[0];
        P[o + 1] = p[1];
        P[o + 2] = p[2];
        // Round tips, seen while a ribbon comes in and when it is a tentacle.
        const own2 = q.arc * q.atip;
        const span = lerp(lerp(q.len, (q.ar + q.ad * i) * Math.abs(q.a1r - q.a0) * deg, own2), home > 0 ? tentacle(i, 0, t).len : 1, home);
        const reach = half * lerp(1.6, 1, Math.max(home, own2));
        const tip = Math.min(1, ((h - s) * span) / reach, home > 0.5 || own2 > 0.5 ? (s * span) / reach : 1);
        P[o + 3] = half * Math.sqrt(Math.max(0, 1 - (1 - tip) * (1 - tip))) + 0.0001;
        A[o] = w[0];
        A[o + 1] = w[1];
        A[o + 2] = w[2];
        A[o + 3] = 0.03;
      }
    }
  }

  // ---------- Light and colour ----------
  const lin = (h) => [1, 3, 5].map((i) => {
    const v = parseInt(h.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  // Each ribbon: from one colour to another, and the colour of its shade.
  const PALETTES = {
    dawn: [['#2f66f0', '#66b0ff', '#1b35c8'], ['#2aa0f4', '#7ce2fb', '#1668de'], ['#7a6cf6', '#bfa4ff', '#4b34cc'], ['#cc68ea', '#ffa6da', '#8f30c8'], ['#ff7c90', '#ffcb94', '#e2487f']],
    sea: [['#2c74f0', '#62b6ff', '#1a3fc4'], ['#20a8ee', '#74e2f4', '#1270cc'], ['#2ccdd2', '#92f0dc', '#1390b4'], ['#66d9b4', '#c4f4b8', '#22a592'], ['#ffd27a', '#fff0b0', '#f2a24e']],
    bloom: [['#4a63f2', '#7fa8ff', '#2c33c2'], ['#8a62f4', '#c3a2ff', '#5531c4'], ['#d768e2', '#ffa2d6', '#9a30bc'], ['#ff7ca6', '#ffb9a8', '#dc3f86'], ['#ffab74', '#ffdf9c', '#f0725e']],
    peach: [['#8f7af4', '#c9b2ff', '#5c44cc'], ['#f089c4', '#ffc0dc', '#c0489c'], ['#ff8f7c', '#ffc3a0', '#e05470'], ['#ffb066', '#ffdc9a', '#ee7a50'], ['#ffd77a', '#fff0bc', '#f4a650']],
    night: [['#2f58f0', '#5aa0ff', '#1a2cb0'], ['#1f9cf0', '#5fe0f6', '#1460c4'], ['#6f5cf4', '#b08eff', '#3c28b8'], ['#c050e6', '#ff94dc', '#7424b0'], ['#ff5f92', '#ffb48c', '#b8306e']],
    dusk: [['#5468f4', '#86b0ff', '#2f36c4'], ['#8a6af6', '#c6aaff', '#5636c6'], ['#cf74ee', '#f8aee6', '#9238c2'], ['#ff84b2', '#ffc0b8', '#dc458c'], ['#ffb67a', '#ffe2a8', '#f07a62']],
    ice: [['#0a5cae', '#2f8fdc', '#04358c'], ['#0a57a8', '#2a86d6', '#043186'], ['#0a52a2', '#257cce', '#042e82'], ['#0a57a8', '#2a86d6', '#043186'], ['#0a5cae', '#2f8fdc', '#04358c']],
  };
  const LIGHTS = {
    day: { key: [1.16, 1.1, 1.04], top: [0.62, 0.7, 0.92], low: [0.5, 0.46, 0.6], fill: [0.7, 0.85, 1.1], ex: 1.02, sat: 1.08 },
    night: { key: [0.86, 0.84, 0.98], top: [0.36, 0.44, 0.74], low: [0.24, 0.2, 0.42], fill: [0.8, 0.7, 1.2], ex: 0.92, sat: 1.12 },
  };
  // [time it is reached, palette, light, background: base, then the glows at the four corners
  // (top left, top right, bottom right, bottom left), seconds it takes]
  const MOODS = [
    [0, 'dawn', 'day', ['#f2f7ff', '#d5e7ff', '#efe7ff', '#fff2ea', '#e7f0ff']],
    [at(6, 1), 'dawn', 'day', ['#eef1ff', '#d7e2ff', '#f1e2ff', '#ffe9ee', '#dfeaff'], 2.4],
    [at(14, 2), 'dawn', 'day', ['#f1eefc', '#dcdcff', '#ffe4ee', '#ffeede', '#dfe6ff'], 2.4],
    [at(18, 1), 'bloom', 'day', ['#f6efff', '#e0dcff', '#ffe0f0', '#ffeadb', '#ece0ff'], 2.0],
    [at(30, 1), 'sea', 'day', ['#eefaff', '#d2ecff', '#d9f8ee', '#fff6dc', '#d4f0ff'], 2.4],
    [at(40, 1), 'sea', 'day', ['#eef7ff', '#d4e6ff', '#dcf3ff', '#eafbe9', '#d8efff'], 2.4],
    [at(46, 1), 'peach', 'day', ['#fff6ee', '#ffe6da', '#fbe2f2', '#fff0cc', '#f2e6ff'], 2.4],
    // The sun goes down, and it's night.
    [at(53, 2.3), 'bloom', 'day', ['#c3aef0', '#9b9af6', '#f3a4cf', '#ffba98', '#b19cf4'], 1.3],
    [at(54, 0.9), 'night', 'night', ['#0b1030', '#16245c', '#2a1a56', '#1a1038', '#0b2446'], 1.0],
    // And up again.
    [at(61, 2.6), 'dusk', 'night', ['#3d2f7c', '#3b48a8', '#8a4496', '#c0647e', '#3a3f9c'], 0.9],
    [at(62, 0.7), 'dusk', 'day', ['#f3edff', '#dcd6ff', '#ffdcee', '#ffe6d4', '#e4dcff'], 0.9],
    [at(70, 1), 'dawn', 'day', ['#eff5ff', '#cfe3ff', '#e9e2ff', '#ffeef0', '#d8ecff'], 2.2],
    [at(74, 1), 'dawn', 'day', ['#f8faff', '#e4eeff', '#f3ecff', '#fff4ee', '#eaf2ff'], 2.2],
    [at(82), 'dawn', 'day', ['#f6fbff', '#dff3fb', '#e8f4ff', '#eefbff', '#e2f2fb'], 3.4],
  ];
  Object.assign(K, { PALETTES, LIGHTS, MOODS });

  function moodAt(t) {
    let i = 0;
    while (i < MOODS.length - 1 && t >= MOODS[i + 1][0]) i++;
    const m = MOODS[i];
    const next = MOODS[i + 1];
    const d = next ? next[4] ?? 1.6 : 0;
    const p = next ? E.drift(seg(t, next[0] - d, next[0])) : 0;
    return { a: m, b: next && p > 0 ? next : m, p };
  }
  const mix3 = (a, b, p) => a.map((v, i) => lerp(v, b[i], p));
  const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));

  const colA = new Float32Array(36);
  const colB = new Float32Array(36);
  const colC = new Float32Array(36);
  const mat = new Float32Array(48);
  for (let i = 0; i < 12; i++) mat.set([1, 0.75, 1, 0], i * 4);

  /** How dark the frame is behind the type (0 day … 1 night). */
  K.darkness = (t) => {
    const { a, b, p } = moodAt(t);
    return lerp(a[2] === 'night' ? 1 : 0, b[2] === 'night' ? 1 : 0, p);
  };

  K.flow = {
    geometry,
    poseAt,
    orbit: (i, th, t) => orbit(poseAt(t), i, th),
    /** The background's colours at time t, as a CSS background. */
    sky(t) {
      const { a, b, p } = moodAt(t);
      const c = a[3].map((h, i) => mix3(hex(h), hex(b[3][i]), p).map((v) => v.toFixed(1)).join(','));
      const dx = Math.sin(t * 0.11) * 5;
      const dy = Math.cos(t * 0.09) * 5;
      const g = (x, y, w, h, k, o = 1) => `radial-gradient(${w}% ${h}% at ${(x + dx).toFixed(2)}% ${(y + dy).toFixed(2)}%, rgba(${c[k]},${o}) 0%, rgba(${c[k]},0) 100%)`;
      return `${g(4, 6, 74, 88, 1)}, ${g(98, 0, 70, 84, 2)}, ${g(96, 104, 72, 82, 3)}, ${g(0, 100, 66, 78, 4)}, rgb(${c[0]})`;
    },
    /** What ribbons.js draws at time t. opts: passes, aperture, focus (px of depth), near/far. */
    spec(t, opts = {}) {
      const { a, b, p } = moodAt(t);
      const ca = PALETTES[a[1]].map((c) => c.map(lin));
      const cb = PALETTES[b[1]].map((c) => c.map(lin));
      const ice = PALETTES.ice.map((c) => c.map(lin));
      const la = LIGHTS[a[2]];
      const lb = LIGHTS[b[2]];
      for (let i = 0; i < 5; i++) {
        const home = iced(t);
        colA.set(mix3(mix3(ca[i][0], cb[i][0], p), ice[i][0], home), i * 3);
        colB.set(mix3(mix3(ca[i][1], cb[i][1], p), ice[i][1], home), i * 3);
        colC.set(mix3(mix3(ca[i][2], cb[i][2], p), ice[i][2], home), i * 3);
      }
      return {
        passes: opts.passes ?? 4,
        count: 5,
        geometry: (shift, P, A) => geometry(t + shift, P, A),
        view: () => ({ matrix: new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, -20, 1]), eye: [0, 0, 20] }),
        proj: { x: 2000 / (960 + (opts.margin ?? 0)), y: 2000 / (540 + (opts.margin ?? 0)), near: opts.near ?? 2, far: opts.far ?? 80 },
        centre: [0, 0, -1],
        radius: 15.5,
        aperture: opts.aperture ?? 0.05,
        focus: 20 - (opts.focus ?? 0) / 100,
        shutter: opts.shutter ?? 0,
        light: {
          key: { dir: [-0.42, 0.78, 0.5], color: mix3(la.key, lb.key, p), spread: 0.45 },
          fill: { dir: [0.85, 0.3, 0.4], color: mix3(la.fill, lb.fill, p) },
          top: mix3(la.top, lb.top, p),
          low: mix3(la.low, lb.low, p),
        },
        colA,
        colB,
        colC,
        mat,
        exposure: lerp(la.ex, lb.ex, p),
        saturation: lerp(la.sat, lb.sat, p),
        keepLight: opts.keepLight,
      };
    },
  };
})();
