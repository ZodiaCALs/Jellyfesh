// Jellyfesh v0.1.1 "Refrain" promo, part 7: Jellyfesh Pro (bars 62–70). AI Lyrics makes synced
// lyrics for a song that has none; AI Sorting puts a playlist's songs into groups, one a ribbon;
// and a code unlocks both, with Customize.
(() => {
  'use strict';
  const { E, seg, lerp, clamp, el, $, show, setStyle, setText, esc } = K;
  const O = K.O;
  const at = K.at;

  // ---------- AI Lyrics ----------
  K.define('aiLyrics', (node, S, End) => {
    const song = O.aiSong;
    const lines = [...song.lines, 'Leave a little light on in the snow'];
    const pane = `<div class="no-lyrics"><p class="title-2">No Lyrics</p><p>Jellyfesh shows lyrics from a .lrc, .ttml or .vtt file next to the song, or from its tags.</p><div class="make">
        <span class="btn-primary create">Create Synced Lyrics</span>
        <div class="job"><p class="stage-text">Reading Audio…</p><div class="job-bar"><span></span></div><span class="btn-secondary">Cancel</span></div></div></div>
      <div class="lyrics-mask">${K.crispLines(lines.map((l) => [l]))}<p class="made-by">Made by AI Lyrics · ${esc(song.engine)}</p></div>`;
    const win = K.playing({ id: song.album, title: song.title, pane, translate: false });
    const W = K.frame(node, win);
    const none = $(win, '.no-lyrics');
    const create = $(win, '.create');
    const job = $(win, '.job');
    const stage = $(win, '.stage-text');
    const fill = $(win, '.job-bar span');
    const lyrics = $(win, '.crisp');
    const made = $(win, '.made-by');
    const h = K.type(node, ['{pro}', 'No lyrics?', 'Make some.'], { size: 100, x: 112, y: 284, w: 700, align: 'left', lh: 1.14 });
    const s = K.type(node, ['Timed word by word, on your device', 'or online with your own key.'], { size: 36, weight: 400, x: 116, y: 650, w: 640, align: 'left', cls: 'sub', lh: 1.35 });
    const pointer = K.pointer(node);
    const PRESS = at(62, 1.7);
    const DONE = at(63, 2.1);
    const starts = [DONE + 0.1, at(64, 1.7), Infinity, Infinity, Infinity];
    const times = lines.map((l, i) => K.wordTimes(l, starts[i], 0.22, 0.45));
    // Below the window's top bar.
    const NEAR = [536, 70, 1176, 450];
    const PANE = [530, 92, 1570, 776];
    const way = K.path([
      [S, { x: 356, y: 6, z: 0, s: 1.5, ry: -8 }],
      [DONE - 0.25, { x: 356, y: 6, z: 30, s: 1.54, ry: -6 }],
      [DONE + 0.6, { x: 372, y: 14, z: 0, s: 1.02, ry: -7 }],
      [End, { x: 372, y: 14, z: 30, s: 1.03, ry: -5 }],
    ]);
    return {
      lead: 0.15,
      tail: 0.1,
      render(t) {
        const sw = K.sway(t, 1.1, 0.6);
        const v = way(t);
        const c = K.mixBox(NEAR, PANE, E.glide(seg(t, DONE - 0.25, DONE + 0.6)));
        const a = K.arrive(t, S - 0.1, { ...v, rx: sw.rx, ry: v.ry + sw.ry * 0.5 }, { d: 1.15, dy: 200, dz: -520, rx: 20, ry: -10 });
        K.place(W, K.depart(a, t, End));
        W.crop(c, 30);
        // Create Synced Lyrics, then the job's own stages.
        const running = K.sight(t, PRESS + 0.1, 0.24);
        show(create, running < 1);
        setStyle(create, 'opacity', (1 - running).toFixed(3));
        setStyle(create, 'transform', `scale(${K.dip(t, PRESS, 0.07).toFixed(4)})`);
        setStyle(job, 'opacity', running.toFixed(3));
        const R = PRESS + 0.62;
        const T = DONE - 0.45;
        let text = 'Reading Audio…';
        let left = 0;
        let w = 36;
        if (t < R) left = -36 + (((t - PRESS) / 0.62) % 1) * 136;
        else if (t < T) {
          w = 100 * E.drift(seg(t, R, T));
          text = `Recognising… ${Math.round(w)}%`;
        } else {
          text = 'Timing Words…';
          left = -36 + (((t - T) / 0.62) % 1) * 136;
        }
        setText(stage, text);
        setStyle(fill, 'left', `${left.toFixed(1)}%`);
        setStyle(fill, 'width', `${w.toFixed(1)}%`);
        const gone = K.sight(t, DONE - 0.2, 0.25);
        show(none, gone < 1);
        setStyle(none, 'opacity', (1 - gone).toFixed(3));
        show(lyrics, t > DONE - 0.05);
        if (t > DONE - 0.05) K.layCrisp(lyrics, t, { starts, times, entry: DONE - 0.02 });
        setStyle(made, 'opacity', K.sight(t, DONE + 0.5, 0.4).toFixed(3));
        K.say(h, t, S + 0.12, End, { step: 0.08 });
        K.say(s, t, at(63, 0.2), End, { step: 0.035 });
        // The button, in the frame: the crop's middle is the card's.
        const X = 960 + v.x + (703 - (NEAR[0] + NEAR[2]) / 2) * v.s;
        const Y = 540 + v.y + (262 - (NEAR[1] + NEAR[3]) / 2) * v.s;
        K.point(pointer, t, [[S + 0.3, X + 260, Y + 250], [PRESS - 0.1, X, Y]], [PRESS], S + 0.3, PRESS + 0.5);
      },
    };
  });

  // ---------- AI Sorting ----------
  K.define('sorting', (node, S, End) => {
    const P = O.playlist;
    // The same 28 songs, by language and by mood; five groups each, the first on the top ribbon.
    const LANG = [['English', 12], ['Japanese', 6], ['Chinese', 4], ['Korean', 4], ['Unknown Language', 2]];
    const MOOD = O.moodGroups;
    const IDS = Object.keys(K.C.albums);
    const SIZE = 90;
    const STEP = 102;
    const X0 = 592;
    const songs = Array.from({ length: P.songs }, (_, i) => ({ id: IDS[(i * 5) % IDS.length] }));
    // Which lane and which place in it a song has, for a grouping; `order` shuffles who goes where.
    const slots = (groups) => groups.flatMap(([, n], lane) => Array.from({ length: n }, (_, k) => [lane, k]));
    const byLang = slots(LANG);
    const byMood = slots(MOOD);
    const covers = songs.map(({ id }, i) => {
      const n = el(`<div class="sort-cover" style="width:${SIZE}px;height:${SIZE}px"><img src="${K.cover(id)}" alt=""></div>`);
      node.appendChild(n);
      return { n, lang: byLang[(i * 11 + 3) % P.songs], mood: byMood[(i * 17 + 5) % P.songs], first: [i % 14, i < 14 ? 0 : 1] };
    });
    const labels = MOOD.map(([mood, n], lane) => {
      const q = K.box(node, `<div class="lane-tag"><span class="lt a"><b>${esc(LANG[lane][0])}</b><i>${LANG[lane][1]} songs</i></span><span class="lt b"><b>${esc(mood)}</b><i>${n} songs</i></span><span class="lt c"><i>${esc(P.name)} –</i><b>${esc(mood)}</b></span></div>`, 448, 84);
      return { q, a: $(q, '.a'), b: $(q, '.b'), c: $(q, '.c') };
    });
    const h = K.type(node, '{pro} A playlist that sorts itself.', { size: 76, y: 62 });
    const bar = K.box(node, K.segs(['Language', 'Singer', 'Style', 'Mood'], { w: 168, h: 56 }), 684, 68);
    const segs = $(bar, '.slide-seg');
    const s1 = K.type(node, 'Then make a playlist for each group.', { size: 38, weight: 400, y: 184, cls: 'sub' });
    const LANGS = at(65, 1.3);
    const MOODS = at(66, 0.6);
    const MADE = at(67, 0.2);
    const y = (lane, x, t) => 540 - K.laneY(4 - lane, (x - 960) / 100, t) * 97;
    return {
      lead: 0.05,
      tail: 0.1,
      render(t) {
        const out = K.sight(t, End - 0.4, 0.4);
        K.say(h, t, S + 0.05, End);
        const b = K.arrive(t, S + 0.25, { x: 0, y: -330, z: 0 }, { d: 0.8, dy: 40, dz: 0, rx: 0 });
        K.place(bar, K.depart(b, t, MADE + 0.25, { d: 0.35, dy: -16, dz: 0 }));
        K.slideSeg(segs, t, [[0, 0], [MOODS - 0.3, 3]], 168);
        K.say(s1, t, MADE + 0.2, End, { step: 0.04 });
        covers.forEach(({ n, lang, mood, first }, i) => {
          const a0 = S + 0.1 + i * 0.018;
          const p0 = E.arrive(seg(t, a0, a0 + 0.7));
          const p1 = E.drift(seg(t, LANGS - 0.3 + (i % 9) * 0.022, LANGS + 0.75 + (i % 9) * 0.022));
          const p2 = E.drift(seg(t, MOODS - 0.2 + (i % 9) * 0.022, MOODS + 0.9 + (i % 9) * 0.022));
          const p3 = E.drift(seg(t, MADE + mood[1] * 0.02, MADE + 0.8 + mood[1] * 0.02));
          // Before: two rows in the playlist's own order.
          let x = 960 + (first[0] - 6.5) * (STEP + 18);
          let yy = 610 + (first[1] - 0.5) * 122;
          const to = ([lane, k]) => {
            const tx = X0 + SIZE / 2 + k * STEP;
            return [tx, y(lane, tx, t)];
          };
          const [lx, ly] = to(lang);
          x = lerp(x, lx, p1);
          yy = lerp(yy, ly, p1);
          const [mx, my] = to(mood);
          x = lerp(x, mx, p2);
          yy = lerp(yy, my, p2);
          // A playlist for each group: its covers gather into a pile.
          const px = X0 + SIZE / 2 + Math.min(mood[1], 4) * 20;
          x = lerp(x, px, p3);
          yy = lerp(yy, y(mood[0], px, t), p3);
          const lift = Math.sin(Math.PI * p1) * (p1 < 1 ? 1 : 0) + Math.sin(Math.PI * p2) * (p2 < 1 ? 1 : 0);
          const o = K.sight(t, a0, 0.35) * (1 - out) * (mood[1] > 4 ? 1 - seg(p3, 0.7, 1) : 1);
          show(n, o > 0.002);
          setStyle(n, 'opacity', o.toFixed(3));
          setStyle(n, 'zIndex', String(lift > 0.02 ? 40 + i : 20 - mood[1]));
          setStyle(n, 'transform', `translate3d(${(x - SIZE / 2).toFixed(2)}px, ${(yy - SIZE / 2 + (1 - p0) * 60).toFixed(2)}px, 0) scale(${(lerp(0.7, 1, p0) * (1 + 0.1 * lift)).toFixed(4)})`);
        });
        labels.forEach(({ q, a, b: bb, c }, lane) => {
          const v = K.arrive(t, LANGS + 0.1 + lane * 0.06, { x: 336 - 960, y: y(lane, 336, t) - 540, z: 0 }, { d: 0.7, dy: 0, dz: 0, rx: 0 });
          K.place(q, { ...v, x: v.x - 60 * (1 - v.o), o: v.o * (1 - out) });
          const m = E.glide(seg(t, MOODS + 0.05 + lane * 0.05, MOODS + 0.5 + lane * 0.05));
          const g = E.glide(seg(t, MADE + 0.2 + lane * 0.04, MADE + 0.6 + lane * 0.04));
          const slide = (e, o, d) => {
            setStyle(e, 'opacity', clamp(o).toFixed(3));
            setStyle(e, 'transform', `translate3d(0, ${d.toFixed(1)}px, 0)`);
          };
          slide(a, 1 - m * 2, -26 * m);
          slide(bb, Math.min(m * 2 - 1, 1 - g * 2), 26 * (1 - m) - 26 * g);
          slide(c, g * 2 - 1, 26 * (1 - g));
        });
      },
    };
  });

  // ---------- One code ----------
  K.define('code', (node, S, End) => {
    const code = O.proCode;
    const card = K.box(node, `<div class="slab code-card" style="${K.themeVars('weightless', 'light')}"><p class="cc-h">Enter Code</p><div class="cc-in"><span></span><i></i></div><div class="cc-foot"><span class="btn">Cancel</span><span class="btn primary">Activate</span></div>
      <div class="cc-on"><u>${K.icon('check', 40)}</u><b>Jellyfesh Pro is on.</b><i>code …-${code.slice(-5)} · checked today</i></div></div>`, 880, 330);
    const typed = $(card, '.cc-in span');
    const caret = $(card, '.cc-in i');
    const go = $(card, '.btn.primary');
    const form = [$(card, '.cc-h'), $(card, '.cc-in'), $(card, '.cc-foot')];
    const on = $(card, '.cc-on');
    const tick = $(on, 'u');
    const h = K.type(node, 'One code unlocks {pro}', { size: 96, y: 92, cls: 'code-title' });
    const three = [['lyrics', 'AI Lyrics'], ['sort', 'AI Sorting'], ['sliders', 'Customize']].map(([g, n]) => K.box(node, `<div class="slab three">${K.glyph(g, 32)}<b>${n}</b></div>`, 300, 92));
    const s = K.type(node, 'Everything else is free.', { size: 44, weight: 600, y: 884 });
    const GO = at(68, 2.5);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        const sw = K.sway(t, 0.2, 0.9);
        const v = K.arrive(t, S - 0.05, { x: 0, y: -48, z: 60, rx: 2 + sw.rx, ry: sw.ry }, { d: 1.0, dy: 170, dz: -420, rx: 20 });
        K.place(card, K.depart(v, t, End));
        const k = Math.floor(code.length * clamp(seg(t, at(68, 0.6), at(68, 2.1))));
        setText(typed, code.slice(0, k));
        setStyle(caret, 'opacity', k < code.length || Math.floor(t * 2.2) % 2 === 0 ? '1' : '0');
        setStyle(go, 'transform', `scale(${K.dip(t, GO, 0.08).toFixed(4)})`);
        setText(go, t > GO + 0.06 ? 'Checking…' : 'Activate');
        const q = E.glide(seg(t, GO + 0.3, GO + 0.7));
        form.forEach((n) => setStyle(n, 'opacity', (1 - clamp(q * 2)).toFixed(3)));
        setStyle(on, 'opacity', clamp(q * 2 - 1).toFixed(3));
        setStyle(tick, 'transform', `scale(${lerp(0.5, 1, E.spring(seg(t, GO + 0.45, GO + 1))).toFixed(4)})`);
        three.forEach((n, i) => {
          const c = K.arrive(t, GO + 0.55 + i * 0.12, { x: (i - 1) * 330, y: 236, z: 40, ry: (1 - i) * 3 + sw.ry * 0.5 }, { d: 0.8, dy: 70, dz: -160, rx: 10 });
          K.place(n, K.depart(c, t, End - 0.02 * i));
        });
        K.say(h, t, S + 0.05, End);
        K.say(s, t, at(69, 1), End, { step: 0.05 });
      },
    };
  });
})();
