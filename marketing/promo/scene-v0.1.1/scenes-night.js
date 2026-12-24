// Jellyfesh v0.1.1 "Refrain" promo, part 6: night (bars 54–62). The top ribbon is the equalizer's
// curve, with a knob for each band; then the joins, the levels, the devices and the quality; and
// the lyrics outside Now Playing.
(() => {
  'use strict';
  const { E, seg, lerp, el, $, $$, show, setStyle, setText, toggle, esc } = K;
  const at = K.at;
  const DARK = 'on-dark';

  // ---------- Sound ----------
  K.define('sound', (node, S, End) => {
    const LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
    const eq = el('<div class="abs eq" style="inset:0"></div>');
    node.appendChild(eq);
    const bands = LABELS.map((l, k) => {
      const x = 960 + K.eq.x(k) * 100;
      const n = el(`<div class="band" style="left:${x}px"><i></i><b></b><u></u><span>${l}</span></div>`);
      eq.appendChild(n);
      return { n, knob: n.children[1], gain: n.children[2] };
    });
    const presets = K.box(node, K.segs(['Flat', 'Bass Boost', 'Vocal', 'Treble'], { w: 178, h: 58, cls: 'dark' }), 724, 70);
    const segs = $(presets, '.slide-seg');
    const h = K.type(node, 'Shape the sound.', { size: 104, y: 70, cls: DARK });
    const s = K.type(node, 'Ten bands, a preamp and a limiter.', { size: 40, weight: 400, y: 204, cls: `sub ${DARK}` });
    const h2 = K.type(node, 'Hear every song at its best.', { size: 92, y: 96, cls: DARK });
    const M = at(56);

    // Small cards, each with what it does.
    const card = (name, sub, art) => K.glass(K.box(node, `<div class="gc-art">${art}</div><b>${name}</b><i>${sub}</i>`, 326, 356, 'night-card'), { blur: 30, saturate: 1.5, radius: 30 });
    const wave = (n, seed) => Array.from({ length: n }, (_, i) => `<u style="height:${(24 + 66 * Math.abs(Math.sin(i * 1.7 + seed) * Math.cos(i * 0.61 + seed))).toFixed(0)}%"></u>`).join('');
    const cards = [
      card('Gapless', 'Albums play as one piece', `<div class="gl"><div class="wv a">${wave(17, 1)}</div><div class="wv b">${wave(17, 3)}</div><s></s></div>`),
      card('Crossfade', 'And album continuity', '<svg viewBox="0 0 270 150"><path class="xa" d="M0 26 C110 26 130 132 270 132"/><path class="xb" d="M0 132 C140 132 160 26 270 26"/><circle class="xd" r="11"/><circle class="xe" r="11"/></svg>'),
      card('Volume Levelling', 'By track or by album', `<div class="lv">${Array.from({ length: 8 }, () => '<u></u>').join('')}<s></s></div>`),
      card('Output devices', 'Switch while playing', '<div class="od"><s></s><p>Speakers</p><p>Headphones</p><p>Living Room</p></div>'),
      card('True quality', 'FLAC · 24-bit · 96 kHz', '<div class="tq"><em>Hi-Res Lossless</em></div>'),
    ];
    const gl = $(cards[0], 's');
    const wvs = $$(cards[0], '.wv u');
    const [xa, xb] = $$(cards[1], 'path');
    const [xd, xe] = $$(cards[1], 'circle');
    const lv = $$(cards[2], '.lv u');
    const [od, ...odp] = [$(cards[3], '.od s'), ...$$(cards[3], '.od p')];
    const tq = $(cards[4], '.tq em');
    const LOUD = [0.42, 0.88, 0.6, 1, 0.34, 0.74, 0.5, 0.92];
    return {
      lead: 0.15,
      tail: 0.1,
      render(t) {
        const off = K.sight(t, M - 0.45, 0.45);
        show(eq, off < 1);
        bands.forEach(({ n, knob, gain }, k) => {
          const a = at(54, 0.6) + k * 0.045;
          const p = E.arrive(seg(t, a, a + 0.7));
          const y = 540 - K.eq.y(k, t) * 100;
          setStyle(n, 'opacity', (K.sight(t, a, 0.4) * (1 - off)).toFixed(3));
          setStyle(knob, 'transform', `translate3d(0, ${y.toFixed(2)}px, 0) scale(${lerp(0.3, 1, p).toFixed(3)})`);
          setStyle(gain, 'transform', `translate3d(0, ${(y - 64).toFixed(2)}px, 0)`);
          const g = Math.round(K.eq.gain(k, t) * 2) / 2;
          setText(gain, g === 0 ? '0' : `${g > 0 ? '+' : '−'}${Math.abs(g)}`);
        });
        const v = K.arrive(t, at(54, 1), { x: 0, y: 424, z: 0 }, { d: 0.8, dy: 70, dz: 0, rx: 0 });
        K.place(presets, K.depart(v, t, M, { dy: 40, dz: 0 }));
        const own = seg(t, at(55, 2), at(55, 2.4));
        K.slideSeg(segs, t, [[0, 0], [at(54, 2), 1], [at(55, 0.5), 2]], 178);
        setStyle(segs.firstElementChild, 'opacity', (1 - own).toFixed(3));
        if (own > 0.5) $$(segs, 'span').forEach((q) => toggle(q, 'on', false));
        K.say(h, t, S + 0.25, M - 0.05);
        K.say(s, t, at(54, 1.2), M - 0.1, { step: 0.05 });

        K.say(h2, t, M + 0.05, End - 0.05);
        cards.forEach((n, i) => {
          const u = i - 2;
          const c = K.arrive(t, M + 0.1 + i * 0.13, { x: u * 356, y: 84 + Math.sin(t * 0.9 + i * 1.4) * 7, z: Math.abs(u) * 40, ry: -u * 5 }, { d: 1.1, dy: 200, dz: -400, rx: 20 });
          K.place(n, K.depart(c, t, End - 0.12 + i * 0.03));
        });
        // Gapless: the playhead goes straight through the join.
        const x = seg(t, M + 0.5, End - 0.2);
        setStyle(gl, 'transform', `translate3d(${(x * 270).toFixed(1)}px, 0, 0)`);
        wvs.forEach((u, i) => toggle(u, 'on', i / wvs.length < x));
        // Crossfade.
        const cx = E.drift(seg(t, M + 0.6, End - 0.4));
        for (const [path, dot] of [[xa, xd], [xb, xe]]) {
          const q = path.getPointAtLength(path.getTotalLength() * cx);
          dot.setAttribute('cx', q.x.toFixed(1));
          dot.setAttribute('cy', q.y.toFixed(1));
        }
        // Volume Levelling: every bar to the same line.
        const l = E.glide(seg(t, at(56, 2), at(57, 0.4)));
        lv.forEach((u, i) => {
          const live = 0.06 * Math.sin(t * 7 + i * 2.1);
          setStyle(u, 'height', `${(lerp(LOUD[i], 0.66, l) * 100 + live * 100 * (0.5 + 0.5 * l)).toFixed(1)}%`);
        });
        // Output devices.
        const d1 = E.glide(seg(t, at(56, 2.2), at(56, 2.8)));
        const d2 = E.glide(seg(t, at(57, 1), at(57, 1.6)));
        const y = d1 + d2;
        setStyle(od, 'transform', `translate3d(0, ${(y * 50).toFixed(1)}px, 0)`);
        odp.forEach((p, i) => toggle(p, 'on', Math.round(y) === i));
        const g = 0.5 + 0.5 * Math.sin((t - M) * 2.1 - 1);
        setStyle(tq, 'boxShadow', `0 0 ${(24 + 34 * g).toFixed(1)}px rgba(150, 170, 255, ${(0.25 + 0.4 * g).toFixed(3)})`);
      },
    };
  });

  // ---------- Lyrics that stay with you ----------
  K.define('follow', (node, S, End) => {
    const B = K.O.barSong;
    const vars = K.themeVars(B.album, 'dark');
    const h = K.type(node, 'Lyrics that stay with you.', { size: 96, y: 74, cls: DARK });
    const BAR = 'We go round and round the quiet sun';
    const bar = K.box(node, `<div class="bar-stage" style="position:absolute;left:0;top:0;width:1130px;height:80px;${vars}">${K.playerBar({ id: B.album, title: B.title, lyric: BAR, liked: true, badge: 'Lossless' })}</div>`, 1130, 80);
    const barLine = $(bar, '.pb-lyric');
    const desk = K.box(node, `<div class="plate"><div class="now">${K.lyricWords(B.desktop[0])}</div><div class="next">${esc(B.desktop[1])}</div><span class="lock">${K.icon('lock', 24)}</span></div>`, 1120, 230);
    const now = $(desk, '.now');
    const mini = K.box(node, `<div class="mini" style="${vars}"><span class="mn-art"><img src="${K.cover(B.album)}" alt=""></span><b>${esc(B.title)}</b><i>${esc(K.album(B.album).artist)}</i><p class="mn-line">${K.lyricWords(BAR)}</p><div class="mn-tr">${K.icon('previous', 30)}<span>${K.icon('pause', 30)}</span>${K.icon('next', 30)}</div></div>`, 390, 610);
    const miniLine = $(mini, '.mn-line');
    const caps = [
      ['In the player bar', -330, 176, 1130],
      ['On your desktop', -330, -266, 1120],
      ['In the mini player', 610, -266, 390],
    ].map(([c, x, y, w]) => K.type(node, c, { size: 32, weight: 600, y: 540 + y, x: 960 + x - w / 2 + 8, w, align: 'left', cls: DARK }));
    const A = [S + 0.15, at(59, 0.2), at(60, 0)];
    const barTimes = K.wordTimes(BAR, at(58, 1.5), 0.29, 0.7);
    const deskTimes = K.wordTimes(B.desktop[0], at(59, 1), 0.33, 0.7);
    const miniTimes = K.wordTimes(BAR, at(60, 1), 0.29, 0.7);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        const sw = K.sway(t, 0.9, 0.6);
        const pin = E.glide(seg(t, at(59, 0) - 0.5, at(59, 0) + 0.65));
        const b = K.arrive(t, A[0], { x: lerp(0, -330, pin), y: lerp(60, 268, pin), z: lerp(140, 0, pin), s: lerp(1.42, 1, pin), ry: lerp(0, 5, pin) + sw.ry * 0.5, rx: sw.rx }, { d: 1.1, dy: 200, dz: -300, rx: 18 });
        K.place(bar, K.depart(b, t, End - 0.05));
        const d = K.arrive(t, A[1], { x: -330, y: -84, z: 30, ry: 5 + sw.ry * 0.5, rx: sw.rx }, { d: 1.1, dy: 90, dz: -500, rx: 0 });
        K.place(desk, K.depart(d, t, End));
        const m = K.arrive(t, A[2], { x: 610, y: 92, z: 60, ry: -7 + sw.ry * 0.5, rx: sw.rx }, { d: 1.1, dy: 180, dz: -400, rx: 12 });
        K.place(mini, K.depart(m, t, End - 0.02));
        K.sweep(barLine, barTimes, t);
        K.sweep(now, deskTimes, t);
        K.sweep(miniLine, miniTimes, t);
        K.say(h, t, S + 0.1, End);
        K.say(caps[0], t, at(59, 0.6), End - 0.05, { step: 0.05 });
        K.say(caps[1], t, at(59, 0.6), End - 0.05, { step: 0.05 });
        K.say(caps[2], t, at(60, 0.5), End - 0.05, { step: 0.05 });
      },
    };
  });
})();
