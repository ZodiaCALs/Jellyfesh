// Jellyfesh v0.1.0 "Overture" promo: the frame. Builds every scene of K.SCENES in order, then
// draws the frame for a time t (window.renderAt): the stage behind (dark or light, crossfading at
// each cut), the scenes on at that time, the "Simulated screens · Sample content" label while
// screens show, and a fixed grain against banding.
(() => {
  'use strict';
  const { E, seg, show, setStyle, el, lerp } = K;
  const stage = K.stage;

  // The stages: Apple-style plain fields, black or soft white, each with a faint glow.
  const bgDark = el('<div class="scene" style="display:block"><div class="stage-dark"></div></div>');
  const bgLight = el('<div class="scene"><div class="stage-light"></div></div>');
  stage.appendChild(bgDark);
  stage.appendChild(bgLight);

  const scenes = [];
  function buildScenes() {
    for (const [name, [first, bars, look]] of Object.entries(K.SCENES)) {
      const S = first * K.BAR;
      const End = (first + bars) * K.BAR;
      const node = el(`<div class="scene" data-scene="${name}"></div>`);
      stage.appendChild(node);
      const at = (beats) => S + beats * K.BEAT;
      const render = K.builders[name](node, S, End, at);
      scenes.push({ name, S, End, look, node, render });
    }
  }

  /** 1 on a light stage, 0 on a dark one, crossfading over the last 0.3 s before each cut. */
  function lightness(t) {
    for (let i = 0; i < scenes.length; i++) {
      const s = scenes[i];
      if (t < s.End || i === scenes.length - 1) {
        const here = s.look === 'light' ? 1 : 0;
        const next = scenes[i + 1];
        if (!next) return here;
        const there = next.look === 'light' ? 1 : 0;
        return lerp(here, there, E.inout(seg(t, s.End - 0.3, s.End + 0.04)));
      }
    }
    return 0;
  }

  const label = el('<div id="label"><span class="dot"></span>Simulated screens · Sample content</div>');
  const grain = el('<canvas class="grain" width="960" height="540" style="width:1920px;height:1080px"></canvas>');
  function paintGrain() {
    const ctx = grain.getContext('2d');
    const img = ctx.createImageData(960, 540);
    let s = 0x2545f491;
    for (let i = 0; i < img.data.length; i += 4) {
      s ^= s << 13;
      s ^= s >>> 17;
      s ^= s << 5;
      const v = 128 + ((s >>> 0) % 255) - 127;
      img.data[i] = v;
      img.data[i + 1] = v;
      img.data[i + 2] = v;
      img.data[i + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);
  }

  // The label shows from the first screen (Radio's second bar) to the end card, where the
  // disclaimer takes over.
  const LABEL_FROM = (K.SCENES.radio[0] + 1) * K.BAR - 0.1;
  const LABEL_TO = K.SCENES.end[0] * K.BAR;

  window.renderAt = (t) => {
    t = K.clamp(t, 0, K.DURATION);
    const light = lightness(t);
    show(bgLight, light > 0.001);
    setStyle(bgLight, 'opacity', light.toFixed(3));
    show(bgDark, light < 0.999);
    const drift = (node, amount) => {
      const a = node.firstElementChild;
      setStyle(a, 'transform', `translate3d(${(Math.sin(t * 0.19) * 30 * amount).toFixed(1)}px, ${(Math.cos(t * 0.15) * 20 * amount).toFixed(1)}px, 0)`);
    };
    drift(bgDark, 1);
    drift(bgLight, 1);
    for (const s of scenes) {
      const last = s === scenes[scenes.length - 1];
      const on = t >= s.S - 0.05 && (t < s.End || (last && t <= K.DURATION));
      show(s.node, on);
      if (!on) continue;
      setStyle(s.node, 'opacity', '1');
      setStyle(s.node, 'transform', 'none');
      setStyle(s.node, 'filter', 'none');
      s.render(t);
      // The cut: the scene leaves over its last 0.32 s, a little larger and softer.
      if (!last) {
        const out = E.inout(seg(t, s.End - 0.32, s.End));
        if (out > 0) {
          setStyle(s.node, 'opacity', (1 - out).toFixed(3));
          setStyle(s.node, 'transform', `scale(${(1 + 0.03 * out).toFixed(4)})`);
          setStyle(s.node, 'filter', `blur(${(out * 6).toFixed(2)}px)`);
        }
      }
    }
    const l = K.fadeIn(t, LABEL_FROM, 0.4) * (1 - E.inout(seg(t, LABEL_TO - 0.35, LABEL_TO)));
    label.style.display = l > 0.001 ? 'flex' : 'none';
    setStyle(label, 'opacity', l.toFixed(3));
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
    buildScenes();
    stage.appendChild(label);
    stage.appendChild(grain);
    if (K.prepare) for (const p of K.prepare) await p();
    paintGrain();
    await document.fonts.load("700 100px 'Inter'");
    await document.fonts.load("600 20px 'Nunito'");
    await document.fonts.load("600 20px 'Source Serif 4'");
    await document.fonts.load("600 20px 'JetBrains Mono'");
    await document.fonts.ready;
    await Promise.all([...document.images].map((img) => (img.complete ? Promise.resolve() : img.decode().catch(() => {}))));
    window.renderAt(0);
    return true;
  };
})();
