// Jellyfesh v0.1.1 "Refrain" promo: the frame. For a time t: the light behind everything, the
// ribbons, the scenes on at that time, the ribbons that pass in front, and the "Simulated
// screens · Sample content" label while screens show.
(() => {
  'use strict';
  const { E, seg, show, setStyle, el } = K;
  const at = K.at;
  const stage = K.stage;
  const params = new URLSearchParams(location.search);

  const sky = el('<div class="sky"></div>');
  // A still, faint grain, so the soft light doesn't band once it's encoded.
  const grain = el('<canvas class="sky-grain" width="240" height="240"></canvas>');
  {
    const g = grain.getContext('2d');
    const d = g.createImageData(240, 240);
    let s = 7;
    for (let i = 0; i < d.data.length; i += 4) {
      s = (s * 1103515245 + 12345) & 0x7fffffff;
      const v = (s >> 16) & 255;
      d.data.set([v, v, v, 255], i);
    }
    g.putImageData(d, 0, 0);
    sky.style.setProperty('--grain', `url(${grain.toDataURL()})`);
  }
  const back = el('<canvas class="ribbons" width="1920" height="1080"></canvas>');
  const front = el('<canvas class="ribbons front" width="1920" height="1080"></canvas>');
  const deck = el('<div class="deck"></div>');
  const label = el('<div id="label"><span class="dot"></span>Simulated screens · Sample content</div>');
  stage.append(sky, back, deck, front, label);
  const back2d = back.getContext('2d');
  let ribbons = null;

  const scenes = [];
  function buildScenes() {
    const only = params.get('only');
    for (const [name, [first, bars]] of Object.entries(K.SCENES)) {
      if (!K.builders[name] || (only && !only.split(',').includes(name))) continue;
      const S = K.at(first);
      const End = K.at(first + bars);
      const node = el(`<div class="scene space" data-scene="${name}"></div>`);
      deck.appendChild(node);
      const beat = (b) => S + b * K.BEAT;
      const { render, tail = 0, lead = 0 } = K.builders[name](node, S, End, beat);
      scenes.push({ name, S, End, node, render, tail, lead });
    }
  }

  // How the ribbons are drawn: [time, blur in px, opacity, what is in front]. Blur and opacity move
  // from key to key; the last is null, or the depth (px) from which a ribbon passes in front of
  // the screens. Behind a blur of 4 px or more they are drawn at half size, which can't be seen.
  // A blurred picture fades out at its own edges, so it is drawn larger than the frame.
  const C = K.CUT;
  const gone = (cut, blur, from) => [[cut - 0.55, blur, from, null], [cut - 0.02, blur + 6, 0, null]];
  K.LENS = [
    [0, 0, 1, null],
    [at(4, 0.4), 0, 1, null],
    [at(4, 2.4), 30, 0.62, null],
    [at(6, 0.5), 30, 0.62, null],
    [at(7), 16, 0.9, null],
    ...gone(C.record, 16, 0.9),
    [C.record, 4.5, 1, null],
    ...gone(C.yours, 4.5, 1),
    [C.yours, 0, 1, null],
    [at(19), 0, 1, null],
    [at(19, 2), 18, 0.9, null],
    [at(20, 2.4), 18, 0.9, null],
    [at(21, 1), 0, 1, null],
    [at(23, 2.5), 0, 1, null],
    [at(24, 1), 20, 0.9, null],
    ...gone(C.radio, 20, 0.9),
    [C.radio, 0, 1, null],
    [at(34, 2.4), 0, 1, null],
    [at(35, 1), 18, 0.9, null],
    [at(45, 2), 18, 0.9, null],
    [at(46, 1), 14, 0.95, null],
    ...gone(C.sound, 16, 0.95),
    [C.sound, 0, 1, null],
    [at(57, 2.4), 0, 1, null],
    [at(58, 1), 22, 0.9, null],
    [at(61, 2.4), 22, 0.9, null],
    [at(62, 1), 14, 0.95, null],
    ...gone(C.sorting, 14, 0.95),
    [C.sorting, 0, 1, null],
    ...gone(C.code, 0, 1),
    [C.code, 6, 1, null],
    [at(68, 1), 10, 0.95, null],
    [at(69, 2.4), 12, 0.95, null],
    [at(70, 1), 18, 0.9, null],
    [at(73, 2), 18, 0.9, null],
    [at(74, 1), 0, 1, null],
    [at(85, 0.16), 0, 1, null],
    [at(85, 0.22), 0, 0, null],
    [K.DURATION, 0, 0, null],
  ];
  function lensAt(t) {
    let i = 0;
    while (i < K.LENS.length - 1 && t >= K.LENS[i + 1][0]) i++;
    const a = K.LENS[i];
    const b = K.LENS[Math.min(i + 1, K.LENS.length - 1)];
    const p = E.drift(seg(t, a[0], b[0]));
    return { blur: K.lerp(a[1], b[1], p), opacity: K.lerp(a[2], b[2], p), split: a[3] };
  }
  const FAST = Number(params.get('fast') || 1);

  function paintRibbons(t) {
    const { blur, opacity, split } = lensAt(t);
    const near = blur < 4;
    const margin = blur <= 0.05 ? 0 : near ? 16 : 96;
    const w = Math.round((1920 + 2 * margin) * (near ? 1 : 0.5) * FAST);
    const h = Math.round((1080 + 2 * margin) * (near ? 1 : 0.5) * FAST);
    const passes = Number(params.get('passes')) || (near ? 2 : 1);
    ribbons.resize(w, h);
    if (back.width !== w) {
      back.width = w;
      back.height = h;
    }
    show(back, opacity > 0.002);
    show(front, split !== null && opacity > 0.002);
    if (opacity <= 0.002) return;
    ribbons.render(K.flow.spec(t, { passes, margin }));
    back2d.clearRect(0, 0, w, h);
    back2d.drawImage(front, 0, 0);
    if (split !== null) ribbons.render(K.flow.spec(t, { passes, margin, far: 20 - split / 100, keepLight: true }));
    for (const c of [back, front]) {
      setStyle(c, 'left', `${-margin}px`);
      setStyle(c, 'top', `${-margin}px`);
      setStyle(c, 'width', `${1920 + 2 * margin}px`);
      setStyle(c, 'height', `${1080 + 2 * margin}px`);
    }
    setStyle(back, 'opacity', opacity.toFixed(3));
    setStyle(back, 'filter', blur > 0.05 ? `blur(${blur.toFixed(2)}px)` : 'none');
  }

  // The label shows with the first screen and leaves at the end card, which has the disclaimer.
  const LABEL_FROM = K.at(6) - 0.1;
  const LABEL_TO = K.at(80);

  window.renderAt = (t) => {
    t = K.clamp(t, 0, K.DURATION);
    setStyle(sky, 'background', K.flow.sky(t));
    paintRibbons(t);
    for (const s of scenes) {
      const on = t >= s.S - s.lead && t < s.End + s.tail;
      show(s.node, on);
      if (on) s.render(t);
    }
    const l = K.span(t, LABEL_FROM, LABEL_TO, 0.5, 0.5);
    setStyle(label, 'display', l > 0.001 ? 'flex' : 'none');
    setStyle(label, 'opacity', l.toFixed(3));
    label.style.setProperty('--night', K.darkness(t).toFixed(3));
  };

  window.sceneReady = (async () => {
    await Promise.all(
      Object.keys(K.C.albums).map(async (id) => {
        K.THEMES[id] = await (await fetch(`../assets/themes/${id}.json`)).json();
      }),
    );
    return true;
  })();
  window.buildAll = async () => {
    await window.sceneReady;
    ribbons = new window.Ribbons(front, { samples: 160, rows: 8 });
    buildScenes();
    for (const p of K.prepare) await p();
    await Promise.all(['600 80px "Open Sans"', '400 40px "Open Sans"', '700 40px Inter', '600 20px Nunito', '600 20px "Source Serif 4"', '600 20px "JetBrains Mono"', '600 40px Fraunces', '600 40px Caveat', '500 30px "Noto Sans SC"', '500 30px "Noto Sans TC"', '500 30px "Noto Sans JP"'].map((f) => document.fonts.load(f)));
    await document.fonts.ready;
    await Promise.all([...document.images].map((img) => (img.complete ? Promise.resolve() : img.decode().catch(() => {}))));
    window.renderAt(0);
    return true;
  };
})();
