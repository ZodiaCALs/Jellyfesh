// Jellyfesh v0.1.1 "Refrain" promo, part 5: downloads (bars 46–54). The sheet that asks at every
// download, what lands on disk, and the Downloads page with everything playing offline.
(() => {
  'use strict';
  const { E, seg, lerp, $, $$, setStyle, setText, toggle, esc } = K;
  const at = K.at;
  const ID = 'low-tide';
  const TAGS = ['Title', 'Artist', 'Album', 'Album Artist', 'Track Number', 'Disc Number', 'Year', 'Genre', 'Cover', 'Lyrics'];

  K.define('downloads', (node, S, End) => {
    const vars = K.themeVars('citrus-hour', 'light');
    // ----- The Download sheet (DownloadSheet): the folder, the quality, what to include -----
    const seg4 = K.segs(['Original', 'High', 'Normal', 'Low'], { w: 134, h: 44 });
    const sheetHtml = `<div class="dl-body">
      <p class="dl-h">Folder</p>
      <div class="dl-folder"><span>${K.glyph('folder', 24)}<b class="dl-path">Music › Jellyfesh</b></span><span class="btn quiet" data-btn="change">Change…</span></div>
      <p class="dl-h">Quality</p>${seg4}
      <p class="dl-h">What to Include</p>
      <div class="dl-row"><div><b>Add Missing Tags</b><i>Original files are kept as they are unless this is on.</i></div>${K.sw(false, 'tags')}</div>
      <div class="dl-tags">${TAGS.map((n) => K.cb(true, n, n)).join('')}</div>
      <div class="dl-row"><div><b>Save .lrc Files</b><i>Synced lyrics in an .lrc file beside each song.</i></div>${K.sw(false, 'lrc')}</div>
      <div class="dl-row"><div><b>Save Cover Image</b><i>A cover image in each album’s folder.</i></div>${K.sw(false, 'cover')}</div>
      <div class="dl-foot">${K.cb(false, 'Use These Settings Next Time', 'next')}<span class="btn">Cancel</span><span class="btn primary" data-btn="go">Download</span></div></div>`;
    const sheet = K.box(node, `<div style="${vars}">${K.sheet('Download “Low Tide Lanterns”', sheetHtml, { width: 640 })}</div>`, 640, 748, 'sheet-box dl-sheet');
    const segs = $(sheet, '.slide-seg');
    const path = $(sheet, '.dl-path');
    const change = $(sheet, '[data-btn="change"]');
    const go = $(sheet, '[data-btn="go"]');
    const tags = $(sheet, '.dl-tags');
    const h = K.type(node, ['You decide,', 'at every', 'download.'], { size: 100, x: 112, y: 268, w: 700, align: 'left', lh: 1.1 });
    const s = K.type(node, ['The folder, the quality', 'and what comes along.'], { size: 38, weight: 400, x: 116, y: 632, w: 640, align: 'left', cls: 'sub', lh: 1.35 });
    const pointer = K.pointer(node);
    const FOLDER = at(47, 0.5);
    const QUALITY = at(47, 2);
    const ON = [at(48, 0.6), at(48, 1.7), at(48, 2.4)];
    const GO = at(49, 1.6);

    // ----- What lands on disk -----
    const h2 = K.type(node, 'Tags, lyrics and the cover come along.', { size: 78, y: 74 });
    const s2 = K.type(node, 'With file names built the way you like.', { size: 38, weight: 400, y: 182, cls: 'sub' });
    const FILES = [
      ['01 Lantern Season', '3:41'],
      ['02 Harbour Lights Out', '4:16'],
      ['03 Tidewater Hours', '3:48'],
    ];
    const frow = (g, name, cls = '') => `<div class="ff ${cls}"><span>${g}</span>${esc(name)}</div>`;
    const folder = K.box(node, `<div class="slab folder"><p>${K.glyph('folder', 26)}Juniper Atlas<u>›</u>Low Tide Lanterns</p>${frow(`<img src="${K.cover(ID)}" alt="">`, 'cover.jpg')}${FILES.map(([n]) => frow(K.icon('note', 24), `${n}.flac`) + frow(K.icon('lyrics', 24), `${n}.lrc`, 'lrc')).join('')}</div>`, 640, 566);
    const frows = $$(folder, '.ff');
    const CHIPS = [['f', 'Album Artist'], ['m', '/'], ['f', 'Album'], ['m', '/'], ['f', 'Track Number'], ['m', '␣'], ['f', 'Title']];
    const names = K.box(node, `<div class="slab names"><b>File Names</b><div class="nm">${CHIPS.map(([k, c]) => `<span class="${k}">${esc(c)}</span>`).join('')}</div><p>Preview: <span>Juniper Atlas/Low Tide Lanterns/03 Tidewater Hours.flac</span></p></div>`, 700, 210);
    const chips = $$(names, '.nm span');
    const tagCard = K.box(node, `<div class="slab tagset"><span class="tg-art"><img src="${K.cover(ID)}" alt=""></span><dl><dt>Title</dt><dd>Tidewater Hours</dd><dt>Album</dt><dd>Low Tide Lanterns</dd><dt>Artist</dt><dd>Juniper Atlas</dd><dt>Track · Year</dt><dd>3 · 2026</dd></dl></div>`, 700, 226);

    // ----- The Downloads page -----
    const D = [
      ['Second Orbit', 'slow-orbit', 0.0],
      ['Kites Over Water', 'glass-kites', 0.25],
      ['Rain on Tin', 'tin-roof', 0.5],
    ];
    const prog = (title, id) => `<div class="dp-row"><span class="dp-art"><img src="${K.cover(id)}" alt=""></span><div><b>${esc(title)}</b><i>${esc(K.album(id).artist)}</i><span class="dp-bar"><u></u></span></div><span class="dp-pct"></span></div>`;
    const page = `<h1 class="page-title">Downloads</h1><h2 class="section">In Progress</h2><div class="dp surface-mist">${D.map(([a, b]) => prog(a, b)).join('')}</div><h2 class="section" style="margin-top:26px">Downloaded</h2><div class="row-shelf">${['low-tide', 'paper-moons', 'velvet', 'fernlight', 'saltglass', 'copper'].map((id) => `<div class="flip"><div class="fc">${K.card(id)}<span class="mark">${K.icon('check', 18)}</span></div></div>`).join('')}</div>`;
    const win = K.libraryWindow({ theme: 'citrus-hour', active: 'downloads', page, bar: { id: ID, title: 'Tidewater Hours', liked: true } });
    const W = K.frame(node, win);
    const bars = $$(win, '.dp-row');
    const marks = $$(win, '.mark');
    const h3 = K.type(node, ['And play', 'them offline.'], { size: 86, x: 112, y: 334, w: 640, align: 'left' });
    const s3 = K.type(node, ['Downloads resume, retry', 'and wait for a connection.'], { size: 36, weight: 400, x: 116, y: 552, w: 640, align: 'left', cls: 'sub', lh: 1.35 });
    const M1 = at(50);
    const M2 = at(52);
    return {
      lead: 0.1,
      tail: 0.1,
      render(t) {
        // 46–50: the sheet.
        const sw = K.sway(t, 0.6, 0.7);
        const v = K.arrive(t, S - 0.05, { x: 372, y: 4, z: 40, s: 1.16, ry: -8 + 3 * seg(t, S, M1) + sw.ry * 0.4, rx: 2 + sw.rx }, { d: 1.2, dy: 240, dz: -500, rx: 24, ry: -10 });
        K.place(sheet, K.depart(v, t, M1 + 0.1, { d: 0.5, dy: -80, dz: 200 }));
        setText(path, t >= FOLDER + 0.12 ? 'Music › Road Trip' : 'Music › Jellyfesh');
        setStyle(path, 'opacity', (1 - 0.8 * Math.max(0, 1 - Math.abs(t - FOLDER - 0.12) / 0.14)).toFixed(3));
        setStyle(change, 'transform', `scale(${K.dip(t, FOLDER, 0.08).toFixed(4)})`);
        K.slideSeg(segs, t, [[0, 1], [QUALITY, 0]], 134);
        ['tags', 'lrc', 'cover'].forEach((k, i) => K.setSwitch(sheet, k, t >= ON[i]));
        toggle(tags, 'off', t < ON[0]);
        K.setCheck(sheet, 'Genre', t < at(48, 1.15));
        K.setCheck(sheet, 'next', t >= at(49, 0.6));
        setStyle(go, 'transform', `scale(${K.dip(t, GO, 0.08).toFixed(4)})`);
        K.say(h, t, S + 0.15, M1 - 0.05, { step: 0.08 });
        K.say(s, t, at(47, 0), M1 - 0.1, { step: 0.035 });
        const X = (x) => 960 + 372 + (x - 320) * 1.18 + 14;
        const Y = (y) => 544 + (y - 374) * 1.18 + 14;
        K.point(
          pointer,
          t,
          [
            [at(46, 2), X(520), Y(560)],
            [FOLDER - 0.1, X(556), Y(118)],
            [FOLDER + 0.2, X(556), Y(118)],
            [QUALITY - 0.1, X(110), Y(218)],
            [QUALITY + 0.15, X(110), Y(218)],
            [ON[0] - 0.08, X(596), Y(312)],
            [ON[0] + 0.1, X(596), Y(312)],
            [ON[1] - 0.08, X(596), Y(530)],
            [ON[1] + 0.05, X(596), Y(530)],
            [ON[2] - 0.05, X(596), Y(604)],
            [ON[2] + 0.3, X(596), Y(604)],
            [at(49, 0.6) - 0.08, X(48), Y(690)],
            [at(49, 0.6) + 0.12, X(48), Y(690)],
            [GO - 0.1, X(566), Y(690)],
          ],
          [FOLDER, QUALITY, ...ON, at(49, 0.6), GO],
          at(46, 2),
          GO + 0.5,
        );

        // 50–52: the files.
        const f = K.arrive(t, M1 - 0.02, { x: -400, y: 126, z: 0, ry: 9 + sw.ry * 0.5 }, { d: 1.0, dy: 170, dz: -300, rx: 14 });
        K.place(folder, K.depart(f, t, M2 + 0.05));
        frows.forEach((r, i) => {
          const a = M1 + 0.3 + i * 0.13;
          const p = E.arrive(seg(t, a, a + 0.55));
          setStyle(r, 'opacity', K.sight(t, a, 0.32).toFixed(3));
          setStyle(r, 'transform', `translate3d(${((1 - p) * -26).toFixed(1)}px, 0, 0)`);
        });
        const n = K.arrive(t, M1 + 0.18, { x: 372, y: -18, z: 60, ry: -8 + sw.ry * 0.5 }, { d: 1.0, dy: 170, dz: -300, rx: 14 });
        K.place(names, K.depart(n, t, M2 + 0.02));
        chips.forEach((c, i) => {
          const a = at(50, 1) + i * 0.09;
          const p = E.arrive(seg(t, a, a + 0.5));
          setStyle(c, 'opacity', K.sight(t, a, 0.28).toFixed(3));
          setStyle(c, 'transform', `scale(${lerp(0.7, 1, p).toFixed(3)})`);
        });
        const g = K.arrive(t, M1 + 0.36, { x: 372, y: 244, z: 20, ry: -8 + sw.ry * 0.5 }, { d: 1.0, dy: 170, dz: -300, rx: 14 });
        K.place(tagCard, K.depart(g, t, M2));
        K.say(h2, t, M1 + 0.05, M2 - 0.05, { step: 0.05 });
        K.say(s2, t, at(50, 1.5), M2 - 0.05, { step: 0.03 });

        // 52–54: the page.
        const w = K.arrive(t, M2 - 0.05, { x: 386, y: 26, z: 0, s: 0.82, ry: -11 + 3 * seg(t, M2, End), rx: 1.5 + sw.rx }, { d: 1.1, dy: 130, dz: -560, rx: 10, ry: -14 });
        K.place(W, K.depart(w, t, End));
        bars.forEach((r, i) => {
          const p = Math.min(1, 0.3 - D[i][2] * 0.4 + 0.9 * seg(t, M2 - 0.4, M2 + 3.4));
          const q = Math.max(0, p);
          setStyle($(r, 'u'), 'width', `${(q * 100).toFixed(1)}%`);
          setText($(r, '.dp-pct'), q >= 1 ? 'Done' : `${Math.round(q * 100)}%`);
        });
        marks.forEach((m, i) => {
          const a = at(52, 1.2) + i * 0.12;
          const p = E.spring(seg(t, a, a + 0.45));
          setStyle(m, 'opacity', Math.min(1, seg(t, a, a + 0.15)).toFixed(3));
          setStyle(m, 'transform', `scale(${lerp(0.4, 1, p).toFixed(3)})`);
        });
        K.say(h3, t, M2 + 0.1, End, { step: 0.08 });
        K.say(s3, t, at(52, 2), End, { step: 0.03 });
      },
    };
  });
})();
