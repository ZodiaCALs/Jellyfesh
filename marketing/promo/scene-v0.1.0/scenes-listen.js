// Jellyfesh v0.1.0 "Overture" promo, part 1: listening. The cold open, Radio, For You and
// Discover, AI Lyrics, the lyrics bar and Desktop Lyrics, and sound quality. Times are each
// scene's first second S plus beats (at(n) = S + n × 0.6 s); bars are 4 beats.
(() => {
  'use strict';
  const { E, seg, clamp, lerp, el, $, $$, show, setStyle, setText, toggle, esc, icon, track, fadeIn, fadeOut, during, appear } = K;
  const C = K.C;
  const O = K.O;
  const album = K.album;
  K.prepare = K.prepare || [];

  // ===== 0. Cold open (bars 0–3): three lines, the lettering drawing itself, the release =====
  K.define('open', (node, S, End, at) => {
    const lines = el(`<div class="hl-box on-dark open-lines" style="top:300px;left:110px;width:1700px">
      <div class="hl" style="font-size:132px">${K.words('Your library.')}</div>
      <div class="hl" style="font-size:132px">${K.words('Your servers.')}</div>
      <div class="hl" style="font-size:132px">${K.words('Your services.', 'grad-dark')}</div></div>`);
    node.appendChild(lines);
    const markBox = el('<div class="abs" style="left:440px;top:300px;width:1040px;height:339px"></div>');
    node.appendChild(markBox);
    const release = el(`<div class="hl-box on-dark" style="top:690px;left:0;width:1920px">
      <div class="hl-eyebrow" style="font-size:40px;gap:22px"><span class="reveal"><span class="grad-dark">v0.1.0</span></span><span class="reveal"><span style="color:rgba(247,248,252,0.92)">Overture</span></span></div>
      <div class="hl-sub" style="font-size:46px;margin-top:18px">${K.words('The first full release.')}</div></div>`);
    node.appendChild(release);

    // The website's lettering (website/assets/lettering.svg), drawn stroke by stroke.
    let strokes = [];
    K.prepare.push(async () => {
      const text = await (await fetch('/website/assets/lettering.svg')).text();
      const d = text.match(/<path d="([^"]+)" fill="none" stroke="#fff" stroke-width="18"/)[1];
      const parts = d.split(/(?=M)/).map((p) => p.trim());
      const dot = text.match(/<path d="([^"]+)" fill="#fff"\/>/)[1];
      const paths = (stroke, width) =>
        parts.map((p, i) => `<path data-s="${i}" d="${p}" pathLength="1" fill="none" stroke="${stroke}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="1 1" stroke-dashoffset="1"/>`).join('');
      markBox.innerHTML = `<svg viewBox="-40 -200 890 290" width="1040" height="339" style="overflow:visible">
        <defs>
          <linearGradient id="ov-paint" x1="0" y1="-160" x2="0" y2="60" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#f2f6ff"/><stop offset="1" stop-color="#93bbff"/></linearGradient>
          <mask id="ov-tube" maskUnits="userSpaceOnUse" x="-40" y="-200" width="890" height="290">${paths('#fff', 18)}${paths('#666', 10)}<path class="ov-dot" d="${dot}" fill="#fff" opacity="0"/></mask>
          <filter id="ov-glow" x="-10%" y="-40%" width="120%" height="180%"><feGaussianBlur stdDeviation="14"/></filter>
        </defs>
        <g class="ov-glow" filter="url(#ov-glow)" opacity="0">${paths('#5b8cff', 24)}</g>
        <rect x="-40" y="-200" width="890" height="290" fill="url(#ov-paint)" mask="url(#ov-tube)"/>
      </svg>`;
      strokes = parts.map((_, i) => $$(markBox, `path[data-s="${i}"]`));
    });
    function draw(t) {
      if (!strokes.length) return;
      const n = strokes.length;
      strokes.forEach((group, i) => {
        const a = at(4) + (i / n) * 1.25;
        const p = E.soft(seg(t, a, a + 0.42));
        const off = (1 - p).toFixed(4);
        const vis = p > 0.002 ? 'visible' : 'hidden';
        for (const path of group) {
          if (path.getAttribute('stroke-dashoffset') !== off) path.setAttribute('stroke-dashoffset', off);
          if (path.getAttribute('visibility') !== vis) path.setAttribute('visibility', vis);
        }
      });
      $(markBox, '.ov-dot').setAttribute('opacity', E.out(seg(t, at(6.1), at(6.7))).toFixed(3));
      $(markBox, '.ov-glow').setAttribute('opacity', (0.55 * E.soft(seg(t, at(4.4), at(7)))).toFixed(3));
    }
    const lineNodes = $$(lines, '.hl');
    return (t) => {
      // A line on each of the first three beats.
      lineNodes.forEach((l, i) => K.riseWords(l, t, at(1 + i), 0.07, 0.85));
      const out = E.inout(seg(t, at(3.6), at(4.3)));
      appear(lines, 1 - out, { dy: -40, s0: 0.97 });
      draw(t);
      const exit = E.in(seg(t, at(11), at(12)));
      setStyle(markBox, 'opacity', (1 - exit).toFixed(3));
      setStyle(markBox, 'transform', `scale(${(1 + 0.05 * exit).toFixed(4)})`);
      K.title(release, t, at(7));
      setStyle(release, 'opacity', (1 - exit).toFixed(3));
    };
  });

  // ===== 1. Radio (bars 3–8): Favourites › Radio, the queue filling a few at a time, For You's card =====
  K.define('radio', (node, S, End, at) => {
    const hl = K.headline(node, { eyebrow: 'New', text: 'Radio.', sub: 'Songs like the ones you love.', dark: false, size: 230, subSize: 60, y: 250 });
    // Favourites (Favourites.svelte): Play, Shuffle and Radio over the liked songs.
    const favPanel = el(`<div class="panel light" style="left:180px;top:385px;width:640px;height:480px;${K.themeVars('low-tide', 'light')}"><div class="field"></div><div class="panel-page">
      <h1 class="page-title" style="margin-bottom:18px">Favourites</h1>
      <div class="pills">${K.btn('Play', { kind: 'primary', glyph: 'play' })}${K.btn('Shuffle', { glyph: 'shuffle' })}${K.btn('Radio', { glyph: 'radio', id: 'radio' })}</div>
      <div class="rows surface-mist" style="margin-top:22px">${O.favourites.map(([title, id, len]) => K.songRow({ id, title, len, liked: true })).join('')}</div>
    </div></div>`);
    node.appendChild(favPanel);
    const radioBtn = $(favPanel, '[data-btn="radio"]');
    // Now Playing's queue (QueuePane.svelte): Up Next, then "Playing from Radio" and Stop Radio.
    const queuePanel = el(`<div class="panel light" style="left:1030px;top:342px;width:600px;height:612px;${K.themeVars('low-tide', 'light')}"><div class="field"></div><div class="panel-page queue2">
      <header><h2 class="section">Up Next</h2><span class="link-btn">Clear Queue</span></header>
      <div class="radio-status">${icon('radio', 18)}<span>Playing from Radio</span><span class="link-btn">Stop Radio</span></div>
      <div class="qlist">${O.radio.map(([title, id, len]) => `<div class="qrow"><span class="art"><img class="cover-img" src="${K.cover(id)}" alt=""></span><span class="text"><span class="t1">${esc(title)}</span><span class="t2">${esc(album(id).artist)}</span></span><span class="len">${len}</span><span class="more">${icon('more', 20)}</span></div>`).join('')}</div>
    </div></div>`);
    node.appendChild(queuePanel);
    const qrows = $$(queuePanel, '.qrow');
    const likedRow = qrows[3];
    // For You's Radio card (RadioCard.svelte).
    const forYou = el(`<div class="panel light" style="left:180px;top:500px;width:640px;height:236px;${K.themeVars('low-tide', 'light')}"><div class="field"></div><div class="panel-page">
      <h1 class="page-title" style="margin-bottom:22px">For You</h1>
      <section class="radio-card"><span class="glyph">${icon('radio', 24)}</span><div class="text"><h2 class="section">Radio</h2><p class="rc-line">Songs like your favourites, from your library and your sources.</p></div><span class="rc-btn">${K.btn('Start Radio', { kind: 'primary', id: 'start' })}</span></section>
    </div></div>`);
    node.appendChild(forYou);
    const rcLine = $(forYou, '.rc-line');
    const rcBtn = $(forYou, '.rc-btn');
    const startBtn = () => $(forYou, '[data-btn="start"]');
    const caps = K.captions(
      node,
      [
        [at(4.25), at(7), 'It starts from a song you’ve liked.'],
        [at(7), at(9.75), 'Songs like it follow, a few at a time.'],
        [at(9.75), at(12.25), 'From your library and your sources.'],
        [at(12.25), at(14.25), 'A liked song now and then. Never one you just heard.'],
        [at(14.25), at(16), 'Start it from Favourites or For You.'],
      ],
      { dark: false, y: 196, size: 46 },
    );
    const free = el(`<div class="hl-box on-light" style="top:380px;left:110px;width:1700px"><div class="hl" style="font-size:150px">${K.words('Free. In all five apps.')}</div></div>`);
    node.appendChild(free);
    const fine = K.footnote(node, 'Radio uses your library and the sources whose songs can play in Jellyfesh’s queue.', { dark: false });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const sub = $$(hl, '.hl-eyebrow, .hl-sub');
      const lp = K.lift(hl, t, at(3.1), at(4.1), -195, 0.42);
      sub.forEach((n) => setStyle(n, 'opacity', (1 - clamp(lp * 2.2)).toFixed(3)));
      show(hl, t < at(16.2));
      setStyle(hl, 'opacity', fadeOut(t, at(15.7), 0.4).toFixed(3));
      caps(t);
      // The screens leave for the last bar.
      const away = E.inout(seg(t, at(15.6), at(16.1)));
      const fp = K.float(favPanel, t, at(3.7), { dy: 100, tilt: 12, scale: 1.2, drift: 6 });
      const favOut = E.inout(seg(t, at(13.6), at(14.2)));
      setStyle(favPanel, 'opacity', (Math.min(fp, 1) * (1 - favOut)).toFixed(3));
      if (favOut > 0) setStyle(favPanel, 'transform', `translate3d(${(-60 * favOut).toFixed(1)}px, 0, 0) scale(${(1.2 - 0.04 * favOut).toFixed(4)})`);
      show(favPanel, t > at(3.65) && favOut < 1);
      K.press(radioBtn, t, at(6));
      toggle(radioBtn, 'lit', t >= at(6.1));
      K.float(queuePanel, t, at(6.5), { dy: 40, tilt: 0, x: 0, rotY: -14, scale: 1.16, drift: 4 });
      // For You's card: Start Radio, pressed, then "Playing from Radio" and Stop Radio.
      const qOut = E.inout(seg(t, at(15), at(15.4)));
      setStyle(queuePanel, 'opacity', (fadeIn(t, at(6.5), 0.45) * (1 - Math.max(away, qOut * 0.75))).toFixed(3));
      // A few at a time: three songs on each of three bars' beats.
      qrows.forEach((r, i) => {
        const g = Math.floor(i / 3);
        const a = at(7) + g * 2 + (i % 3) * 0.14;
        appear(r, E.fluid(seg(t, a, a + 0.5)), { dy: 16, s0: 0.98 });
      });
      // The liked song among them.
      const glow = during(t, at(12.4), at(15.5), 0.3, 0.4);
      toggle(likedRow, 'glow', glow > 0.01);
      setStyle(likedRow, '--g', glow.toFixed(3));
      K.float(forYou, t, at(14.1), { dy: 70, tilt: 10, scale: 1.2, drift: 6 });
      K.press(startBtn(), t, at(15.1));
      const playing = t >= at(15.3);
      setText(rcLine, playing ? 'Playing from Radio' : 'Songs like your favourites, from your library and your sources.');
      if (rcBtn.dataset.on !== String(playing)) {
        rcBtn.innerHTML = playing ? K.btn('Stop Radio') : K.btn('Start Radio', { kind: 'primary', id: 'start' });
        rcBtn.dataset.on = String(playing);
      }
      setStyle(forYou, 'opacity', (fadeIn(t, at(14.1), 0.4) * (1 - away)).toFixed(3));
      show(forYou, t > at(14.05) && away < 1);
      show(queuePanel, t > at(6.45) && away < 1);
      K.riseWords(free, t, at(16.1), 0.07, 0.8);
      show(free, t > at(16));
      fine(t, at(16.6), End);
    };
  });

  // ===== 2. For You and Discover (bars 8–11) =====
  K.define('forYou', (node, S, End, at) => {
    const hl = K.headline(node, { text: 'For You.', sub: 'Your sources’ picks, then Because You Played.', dark: false, size: 190, subSize: 54, y: 300 });
    const hl2 = K.headline(node, { text: 'Discover.', dark: false, size: 190, y: 300 });
    const shelf = (artist, ids) =>
      `<section class="shelf"><h2 class="section" style="margin-bottom:12px">Because You Played ${esc(artist)}</h2><div class="row-shelf">${ids.map((id) => K.card(id)).join('')}</div></section>`;
    const fyPage = `<h1 class="page-title">For You</h1><section class="radio-card" style="margin-bottom:26px"><span class="glyph">${icon('radio', 24)}</span><div class="text"><h2 class="section">Radio</h2><p>Songs like your favourites, from your library and your sources.</p></div>${K.btn('Start Radio', { kind: 'primary' })}</section>${O.becauseYouPlayed.map(([a, ids]) => shelf(a, ids)).join('')}`;
    const fy = K.libraryWindow({ theme: 'paper-moons', active: 'foryou', page: fyPage, bar: { id: 'paper-moons', title: 'Paper Moons', liked: true } });
    const D = O.discover;
    const seeAll = `<span class="see-all">See All${icon('forward', 16)}</span>`;
    const dPage = `<header class="src-head"><div><h1 class="page-title" style="margin:0">Navidrome</h1><p class="src-sub">Signed in as ${esc(O.navidrome.account)}</p></div><div class="pills">${K.btn('Accounts', { glyph: 'artist' })}${K.btn('Browse', { glyph: 'folder' })}</div></header>
      <section class="shelf"><div class="shelf-head"><h2 class="section">Recently Added</h2>${seeAll}</div><div class="row-shelf">${D.recentlyAdded.map((id) => K.card(id)).join('')}</div></section>
      <section class="shelf" style="margin-top:14px"><div class="shelf-head"><h2 class="section">Most Played</h2>${seeAll}</div><div class="rows surface-mist">${D.mostPlayed.map(([title, id, len], i) => K.songRow({ n: i + 1, id, title, len, playing: i === 0 })).join('')}</div></section>
      <section class="shelf" style="margin-top:26px"><div class="shelf-head"><h2 class="section">Random</h2>${seeAll}</div><div class="row-shelf">${D.random.map((id) => K.card(id)).join('')}</div></section>`;
    const dv = K.libraryWindow({ theme: 'slow-orbit', active: 'sources', page: dPage, bar: { id: 'slow-orbit', title: 'Second Orbit' } });
    const cam = el('<div class="cam"></div>');
    node.appendChild(cam);
    for (const w of [fy, dv]) {
      w.style.left = '160px';
      w.style.top = '90px';
      cam.appendChild(w);
    }
    const caps = K.captions(node, [[at(4.15), End - 0.1, 'Every source opens on its own Discover page.']], { dark: false, y: 178, size: 44 });
    const scroll = $(dv, '.scroll');
    const cards = $$(dv, '.row-shelf .card');
    const rows = $$(dv, '.rows .item-row');
    const fyCards = $$(fy, '.card, .radio-card');
    const camTrack = track([
      [at(1.4), [800, 330, 0.7]],
      [at(4), [800, 300, 0.74], E.inout],
      [at(4.4), [800, 300, 0.74], E.inout],
      [at(7.5), [800, 330, 0.8], E.inout],
      [at(12), [800, 340, 0.82]],
    ]);
    const scrollTrack = track([[at(7.2), 0], [at(9.2), -260], [at(12), -270]]);
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const lp = K.lift(hl, t, at(1.3), at(2.2), -230, 0.45);
      setStyle($(hl, '.hl-sub'), 'opacity', (1 - clamp(lp * 2.2)).toFixed(3));
      setStyle(hl, 'opacity', fadeOut(t, at(3.6), 0.35).toFixed(3));
      show(hl, t < at(4));
      // Discover takes the headline's place, already small.
      show(hl2, t >= at(3.9));
      K.title(hl2, t, at(4));
      setStyle(hl2, 'transform', 'translate3d(0, -230px, 0) scale(0.45)');
      caps(t);
      const inP = E.expo(seg(t, at(1.4), at(2.6)));
      show(cam, t > at(1.35));
      setStyle(cam, 'opacity', E.fluid(seg(t, at(1.4), at(2.2))).toFixed(3));
      K.camera(cam, camTrack(t), 160, 90);
      // The window rises tilted back, as a screen does in a keynote.
      setStyle(fy, 'transform', `translate3d(0, ${((1 - inP) * 140).toFixed(1)}px, 0) perspective(2400px) rotateX(${((1 - inP) * 16).toFixed(2)}deg)`);
      fyCards.forEach((c, i) => appear(c, E.fluid(seg(t, at(1.9) + i * 0.04, at(2.6) + i * 0.04)), { dy: 14, s0: 1 }));
      const swap = E.inout(seg(t, at(3.7), at(4.2)));
      show(fy, swap < 1);
      show(dv, swap > 0);
      setStyle(dv, 'opacity', swap.toFixed(3));
      cards.forEach((c, i) => {
        const shelfI = i < 7 ? 0 : 1;
        const a = at(4.1) + (i % 7) * 0.05 + shelfI * 1.6;
        appear(c, E.fluid(seg(t, a, a + 0.5)), { dy: 14, s0: 1 });
      });
      rows.forEach((r, i) => appear(r, E.fluid(seg(t, at(4.6) + i * 0.06, at(5.1) + i * 0.06)), { dy: 12, s0: 1 }));
      setStyle(scroll, 'transform', `translate3d(0, ${scrollTrack(t).toFixed(1)}px, 0)`);
    };
  });

  // ===== 3. AI Lyrics (bars 11–15) =====
  K.define('aiLyrics', (node, S, End, at) => {
    const hl = K.headline(node, { pro: true, text: 'AI Lyrics.', sub: 'Synced lyrics for songs that have none.', dark: true, size: 210, subSize: 56, y: 280, grad: true });
    const cam = el('<div class="cam"></div>');
    node.appendChild(cam);
    const song = O.aiSong;
    const lines = song.lines;
    const pane = `<div class="no-lyrics"><p class="title-2">No Lyrics</p><p>Jellyfesh shows lyrics from a .lrc, .ttml or .vtt file next to the song, or from its tags.</p><div class="make">
        <span class="btn-primary create">Create Synced Lyrics</span>
        <div class="job" style="display:none;flex-direction:column;align-items:flex-start;gap:12px"><p class="stage-text">Reading Audio…</p><div class="job-bar"><span></span></div><span class="btn-secondary">Cancel</span></div>
      </div></div>${K.lyricLines(lines, { credit: `Made by AI Lyrics · ${song.engine}` })}`;
    const win = K.nowPlayingWindow({ theme: song.album, id: song.album, title: song.title, pane, heart: false });
    win.style.left = '160px';
    win.style.top = '90px';
    cam.appendChild(win);
    const paneNode = $(win, '.np-pane');
    const noLyrics = $(win, '.no-lyrics');
    const create = $(win, '.create');
    const job = $(win, '.job');
    const stageText = $(win, '.stage-text');
    const barFill = $(win, '.job-bar span');
    const box = $(win, '.lyric-box');
    const scrim = el('<div class="abs" style="inset:0;background:linear-gradient(to top, rgba(3,5,10,0.94) 0%, rgba(3,5,10,0.8) 34%, rgba(3,5,10,0.35) 58%, rgba(3,5,10,0) 76%)"></div>');
    node.appendChild(scrim);
    const modes = el(`<div class="hl-box on-dark" style="top:780px;left:110px;width:1700px"><div class="hl" style="font-size:72px;letter-spacing:-0.035em">${K.words('On your device, or online with your own key.')}</div><div class="hl-sub" style="font-size:40px;margin-top:16px">${K.words('And timing for lyrics you already have.')}</div></div>`);
    node.appendChild(modes);
    const fine = K.footnote(node, 'On-device AI Lyrics isn’t in Jellyfesh Web or on Windows on Arm. Online, a song is sent only after you agree.', { dark: true });
    const t1 = K.wordTimes(lines[0], at(8), 0.25, 0.5);
    const t2 = K.wordTimes(lines[1], at(12), 0.25, 0.5);
    const active = (t) => (t < at(7.9) ? null : t < at(11.8) ? 0 : 1);
    const moves = [[at(11.8), 0, 1]];
    const camTrack = track([
      [at(3.6), [800, 470, 0.93]],
      [at(4.3), [800, 450, 1.0], E.inout],
      [at(4.8), [800, 450, 1.0], E.inout],
      [at(5.9), [975, 300, 1.78]],
      [at(7.3), [978, 304, 1.84], E.inout],
      [at(8), [800, 450, 1.1]],
      [at(9.6), [800, 452, 1.13], E.inout],
      [at(10.6), [975, 500, 1.9]],
      [at(11.6), [978, 503, 1.94], E.inout],
      [at(12.4), [800, 450, 1.04]],
      [at(16), [800, 450, 1.07]],
    ]);
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      show(hl, t < at(4.2));
      const hOut = E.inout(seg(t, at(3.4), at(4)));
      setStyle(hl, 'opacity', (1 - hOut).toFixed(3));
      setStyle(hl, 'transform', `translate3d(0, ${(-50 * hOut).toFixed(1)}px, 0) scale(${(1 - 0.04 * hOut).toFixed(4)})`);
      const inP = E.expo(seg(t, at(3.5), at(4.7)));
      show(cam, t > at(3.45));
      setStyle(cam, 'opacity', E.fluid(seg(t, at(3.5), at(4.2))).toFixed(3));
      K.camera(cam, camTrack(t), 160, 90);
      setStyle(win, 'transform', `translate3d(0, ${((1 - inP) * 120).toFixed(1)}px, 0) perspective(2400px) rotateX(${((1 - inP) * 14).toFixed(2)}deg)`);
      // Create Synced Lyrics, then the job's stages.
      K.press(create, t, at(5));
      const running = t >= at(5.3) && t < at(7.95);
      show(create, t < at(5.3));
      setStyle(job, 'display', running ? 'flex' : 'none');
      let text = 'Reading Audio…';
      let fill = 40;
      let left = 0;
      if (t < at(5.8)) left = -40 + (((t - at(5.3)) / 0.8) % 1) * 140;
      else if (t < at(7.3)) {
        const pct = t < at(6.5) ? 42 * E.out(seg(t, at(5.8), at(6.5))) : t < at(6.8) ? 42 : 42 + 58 * E.inout(seg(t, at(6.8), at(7.3)));
        text = `Recognising… ${Math.round(pct)}%`;
        fill = pct;
      } else {
        text = 'Timing Words…';
        left = -40 + (((t - at(7.3)) / 0.8) % 1) * 140;
      }
      setText(stageText, text);
      setStyle(barFill, 'left', `${left.toFixed(2)}%`);
      setStyle(barFill, 'width', `${fill.toFixed(2)}%`);
      const noOp = 1 - E.inout(seg(t, at(7.8), at(8.1)));
      setStyle(noLyrics, 'opacity', noOp.toFixed(3));
      show(noLyrics, noOp > 0.001);
      show(box.parentElement, t > at(7.8));
      if (t > at(7.8)) {
        K.layLines(paneNode, t, { active, moves, entry: at(7.85) });
        const ls = $$(box, '.lyric-line');
        K.sweep(ls[0], t1, t);
        K.sweep(ls[1], t2, t);
      }
      const m = fadeIn(t, at(12.6), 0.5);
      setStyle(scrim, 'opacity', (m * 0.95).toFixed(3));
      show(scrim, m > 0.001);
      show(modes, m > 0.001);
      setStyle(modes, 'opacity', m.toFixed(3));
      K.title(modes, t, at(12.6));
      fine(t, at(13.2), End);
    };
  });

  // ===== 4. The lyrics bar and Desktop Lyrics (bars 15–18) =====
  K.define('lyricsBar', (node, S, End, at) => {
    const s = O.barSong;
    const hl = K.headline(node, { text: 'Every word, on time.', sub: 'In Now Playing, in the player bar, and on your desktop.', dark: false, size: 150, subSize: 50, y: 300 });
    // The player bar, large, with the line being sung in place of the artist.
    const barBox = el(`<div class="abs bar-stage" style="left:0;top:0;width:1360px;height:120px;${K.themeVars(s.album, 'light')}">${K.playerBar({ id: s.album, title: s.title, lyric: s.line, liked: true, badge: 'Lossless' })}</div>`);
    node.appendChild(barBox);
    const barLine = $(barBox, '.pb-lyric');
    const barTimes = K.wordTimes(s.line, at(2), 0.25, 0.5);
    // The desktop: a wallpaper of soft dusk light (no system's own), the window, Desktop Lyrics.
    const desk = el(`<div class="abs desk-dusk" style="inset:0"></div>`);
    node.appendChild(desk);
    const recent = ['slow-orbit', 'glass-kites', 'paper-moons', 'citrus-hour', 'fernlight'];
    const page = `<h1 class="page-title">Home</h1><p class="summary">1,204 songs · 96 albums · 41 artists</p><h2 class="section">Recently Added</h2><div class="grid">${recent.map((id) => K.card(id)).join('')}</div>`;
    const win = K.libraryWindow({ theme: s.album, active: 'home', page, bar: { id: s.album, title: s.title, lyric: s.line, liked: true } });
    win.style.left = '0px';
    win.style.top = '0px';
    win.style.transformOrigin = '0 0';
    desk.appendChild(win);
    const winLine = $(win, '.pb-lyric');
    const dl = el(`<div class="desk-lyrics" style="left:0;top:0"><div class="desk-bg abs" style="inset:0;border-radius:20px;background:rgba(10,12,22,0.55);box-shadow:inset 0 0 0 1px rgba(255,255,255,0.1)"></div><div class="now" style="position:relative;--hl:rgba(247,248,252,0.96);--jf-ink-70:rgba(247,248,252,0.55)">${K.lyricWords(s.desktop[0])}</div><div class="next" style="position:relative">${esc(s.desktop[1])}</div><div class="desk-controls"><span>${icon('lock', 20)}</span><span>${icon('close', 20)}</span></div></div>`);
    desk.appendChild(dl);
    const dlNow = $(dl, '.now');
    const dlTimes = K.wordTimes(s.desktop[0], at(5.4), 0.3, 0.6);
    const dlBg = $(dl, '.desk-bg');
    const dlCtl = $(dl, '.desk-controls');
    const hl2 = K.headline(node, { text: 'Desktop Lyrics.', dark: true, size: 128, y: 92 });
    const caps = K.captions(
      node,
      [
        [at(4.3), at(8), 'The line being sung, above your other windows.'],
        [at(8), End - 0.1, 'Lock it, and clicks pass through.'],
      ],
      { dark: true, y: 250, size: 44 },
    );
    const fine = K.footnote(node, 'Desktop Lyrics: macOS, Windows, Linux (X11) and Chromium browsers. The lyrics bar is in every app.', { dark: true });
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const lp = K.lift(hl, t, at(1.3), at(2.1), -170, 0.62);
      setStyle($(hl, '.hl-sub'), 'opacity', (1 - clamp(lp * 2.2)).toFixed(3));
      const hOut = E.inout(seg(t, at(3.6), at(4)));
      setStyle(hl, 'opacity', (1 - hOut).toFixed(3));
      show(hl, t < at(4.05));
      // The bar rises to the middle of the frame, large; the camera leans in on the line.
      const bp = E.expo(seg(t, at(1.4), at(2.4)));
      const lean = E.inout(seg(t, at(2.6), at(3.6)));
      const sc = lerp(1.3, 2.05, lean);
      const x = 960 - lerp(680, 300, lean) * sc;
      const y = lerp(640, 640, lean) - 60 * sc + (1 - bp) * 120;
      show(barBox, t > at(1.35) && hOut < 1);
      setStyle(barBox, 'opacity', (E.fluid(seg(t, at(1.4), at(2))) * (1 - hOut)).toFixed(3));
      setStyle(barBox, 'transform', `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) scale(${sc.toFixed(4)})`);
      K.sweep(barLine, barTimes, t);
      // The desktop around the window.
      const d = E.inout(seg(t, at(3.7), at(4.2)));
      show(desk, d > 0.001);
      setStyle(desk, 'opacity', d.toFixed(3));
      const settle = E.inout(seg(t, at(3.7), at(4.6)));
      setStyle(win, 'transform', `translate3d(${lerp(160, 150, settle).toFixed(1)}px, ${lerp(90, 334, settle).toFixed(1)}px, 0) scale(${lerp(1, 0.46, settle).toFixed(4)})`);
      K.sweep(winLine, barTimes, t);
      const dIn = E.fluid(seg(t, at(4.6), at(5.4)));
      show(dl, dIn > 0.001);
      setStyle(dl, 'opacity', dIn.toFixed(3));
      setStyle(dl, 'transform', `translate3d(${(1390 - dl.offsetWidth / 2).toFixed(1)}px, ${(560 - dl.offsetHeight / 2 + (1 - dIn) * 24).toFixed(1)}px, 0)`);
      K.sweep(dlNow, dlTimes, t);
      const hover = fadeIn(t, at(8.1), 0.3);
      setStyle(dlBg, 'opacity', hover.toFixed(3));
      setStyle(dlCtl, 'opacity', hover.toFixed(3));
      show(hl2, t >= at(4));
      K.title(hl2, t, at(4.05));
      caps(t);
      fine(t, at(8.5), End);
    };
  });

  // ===== 5. Sound quality (bars 18–20) =====
  K.define('sound', (node, S, End, at) => {
    const theme = 'slow-orbit';
    const hl = K.headline(node, { text: 'See the quality. Choose it.', dark: true, size: 128, y: 96 });
    const caps = K.captions(
      node,
      [
        [at(0.6), at(4), 'Up to Master and Hi-Res, where a source offers them.'],
        [at(4), End - 0.1, 'Get Info shows the sound’s real quality.'],
      ],
      { dark: true, y: 254, size: 44 },
    );
    const barBox = el(`<div class="abs bar-stage" style="left:0;top:0;width:1360px;height:120px;${K.themeVars(theme, 'dark')}">${K.playerBar({ id: theme, title: 'Second Orbit', liked: true, badge: 'Hi-Res Lossless', time: ['2:03', '−1:56', 0.51] })}</div>`);
    node.appendChild(barBox);
    const badge = $(barBox, '.badge');
    // The quality menu (QualityMenu.svelte) on the Panel Material, above the badge.
    const levels = ['Auto', 'Lossless', 'High', 'Normal', 'Low'];
    const menu = el(`<div class="menu2" style="${K.themeVars(theme, 'dark')}"><p class="fmt">FLAC · 24-bit · 96 kHz</p>${levels.map((l, i) => `<div class="mi${i === 0 ? ' on' : ''}"><span class="tick">${i === 0 ? icon('check', 16) : ''}</span>${l}</div>`).join('')}</div>`);
    node.appendChild(menu);
    const items = $$(menu, '.mi, .fmt');
    // Get Info (GetInfoSheet.svelte): About This Song, then Audio.
    const dl = (pairs) => `<dl>${pairs.map(([k, v]) => `<dt>${esc(k)}</dt><dd>${esc(v)}</dd>`).join('')}</dl>`;
    const info = el(`<div class="abs sheet-float" style="left:680px;top:402px;${K.themeVars(theme, 'dark')}">${K.sheet('About This Song', `${dl([['Title', 'Second Orbit'], ['Artist', 'Kestrel Bay'], ['Album', 'Slow Orbit'], ['Year', '2026'], ['Genre', 'Dream Pop']])}<h3>Audio</h3>${dl([['Quality', 'Hi-Res Lossless'], ['Format', 'FLAC · 24-bit · 96 kHz · Stereo'], ['Bitrate', '2,904 kbit/s'], ['Size', '86.9 MB'], ['ReplayGain', '−7.1 dB'], ['Source', 'Navidrome']])}`, { width: 560 })}</div>`);
    node.appendChild(info);
    const audioRows = $$(info, 'dl:last-of-type dt, dl:last-of-type dd');
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      caps(t);
      const bp = E.expo(seg(t, at(0.5), at(1.6)));
      const away = E.inout(seg(t, at(3.6), at(4.2)));
      const sc = 1.24;
      show(barBox, t > at(0.45) && away < 1);
      setStyle(barBox, 'opacity', (E.fluid(seg(t, at(0.5), at(1.1))) * (1 - away)).toFixed(3));
      setStyle(barBox, 'transform', `translate3d(${(960 - 680 * sc).toFixed(1)}px, ${(800 + (1 - bp) * 120 + away * 60).toFixed(1)}px, 0) scale(${sc})`);
      K.press(badge, t, at(1.8));
      toggle(badge, 'lit', t >= at(1.9) && t < at(3.8));
      // The menu grows from the badge.
      const mp = E.fluid(seg(t, at(1.95), at(2.45))) * (1 - E.inout(seg(t, at(3.5), at(3.9))));
      show(menu, mp > 0.001);
      setStyle(menu, 'opacity', mp.toFixed(3));
      setStyle(menu, 'transform', `translate3d(1166px, ${(800 - 14 - menu.offsetHeight * 1.24 + (1 - mp) * 18).toFixed(1)}px, 0) scale(${(1.24 * lerp(0.94, 1, mp)).toFixed(4)})`);
      items.forEach((it, i) => setStyle(it, 'opacity', E.fluid(seg(t, at(2.05) + i * 0.05, at(2.45) + i * 0.05)).toFixed(3)));
      const ip = K.float(info, t, at(4), { dy: 80, tilt: 12, scale: 1.28, drift: 6 });
      audioRows.forEach((r, i) => setStyle(r, 'opacity', E.fluid(seg(t, at(4.4) + Math.floor(i / 2) * 0.07, at(4.8) + Math.floor(i / 2) * 0.07)).toFixed(3)));
      void ip;
    };
  });
})();
