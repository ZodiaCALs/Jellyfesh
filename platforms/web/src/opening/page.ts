// The opening animation's cover (ADR-0047; docs/ui.md, "Opening Animation"): the app icon draws itself over
// the window while Jellyfesh loads underneath. The build makes its style, its drawing and its script and
// puts them into index.html (scripts/opening.mjs), so the cover is in the page's first paint. Every number
// and colour is a design token (`opening`, `motion`), and the name is the wordmark's artwork; nothing here
// has a number of its own for them. Jellyfesh Web has no App Icon setting, so its palettes are Automatic's:
// Ice in the light appearance, Steel in the dark one.
//
// What moves whole (the cover, the icon and its glow, the name) moves by opacity, scale and position,
// which the browser's compositor runs while the page loads; the strokes are drawn by their dash offset.

export interface OpeningParts {
  /** For the page's head. */
  style: string;
  /** For the page's body: the drawing, in a template. */
  template: string;
  /** The clock's times, for start.js. */
  times: Times;
}

/** When what happens, in ms from the start. */
export interface Times {
  /** How long the cover fades when it is skipped. */
  skip: number;
  /** The window begins to show through. */
  leave: number;
  /** The cover is gone. */
  total: number;
  /** With Reduce Motion: it begins to fade, and is gone. */
  still: number;
  stillEnd: number;
}

/** The value of a token in generated/tokens.css, without its quotes. */
function reader(css: string): (name: string) => string {
  return (name) => {
    const found = new RegExp(`--jf-${name}:\\s*([^;]+);`).exec(css)?.[1]?.trim();
    if (found === undefined) throw new Error(`opening: no token ${name}`);
    return found.replace(/^"(.*)"$/, '$1');
  };
}

/** The two colours the name's artwork runs through, from its top down. */
const PAINT = /stop-color="(#[0-9a-f]{6})"/g;

/** The name's artwork, one for both appearances: they differ in its paint alone, which the style gives. */
function wordmark(name: { light: string; dark: string }): { svg: string; light: string[]; dark: string[] } {
  const plain = (svg: string) => svg.replace(/<title>.*?<\/title>/, '').trim();
  const colours = (svg: string) => [...svg.matchAll(PAINT)].map(([, colour]) => colour);
  const [light, dark] = [plain(name.light), plain(name.dark)];
  if (light.replace(PAINT, '') !== dark.replace(PAINT, '') || colours(light).length !== 2) throw new Error('opening: the name’s artwork is not one drawing in two paints');
  let stop = 0;
  const svg = light
    .replace(/\s(width|height)="[\d.]+"(?=[^<]*><defs)/g, '')
    .replace(/\b(tmask|tpaint)\b/g, 'opening-$1')
    .replace(PAINT, () => `stop-color="var(--name-${(stop += 1)})"`)
    .replace('<svg ', '<svg class="name" ');
  return { svg, light: colours(light), dark: colours(dark) };
}

export function openingParts(tokens: string, name: { light: string; dark: string }, field: { light: string; dark: string }): OpeningParts {
  const token = reader(tokens);
  const opening = (key: string) => token(`opening-${key}`);
  const ms = (key: string) => {
    const value = opening(key);
    if (!/^[\d.]+ms$/.test(value)) throw new Error(`opening: ${key} is no time: ${value}`);
    return Number.parseFloat(value);
  };
  const number = (key: string) => {
    const value = Number.parseFloat(opening(key));
    if (!Number.isFinite(value)) throw new Error(`opening: ${key} is no number: ${opening(key)}`);
    return value;
  };
  const list = (key: string) => opening(key).split(/\s+/).map(Number);
  const round = (value: number) => Math.round(value * 100) / 100;

  // The icon's drawing, on its canvas.
  const side = number('canvas');
  const [cx, cy] = list('arc-center');
  const [shineX, shineY] = list('shine-center');
  const [from, to] = list('line-gradient');
  const arc = (kind: string, r: number) =>
    [-1, 1]
      .map((way) => `<path class="draw ${kind}" pathLength="1" d="M${cx},${cy - r}A${r},${r} 0 0 ${way < 0 ? 0 : 1} ${cx + way * r},${cy}"/>`)
      .join('');
  const core = number('core-radius');
  const xs = list('tentacle-x');
  const ends = list('tentacle-end');
  const top = number('tentacle-top');
  /** How far out each tentacle is from the middle one: the next pair follows the one inside it. */
  const pair = (index: number) => Math.abs(index - (xs.length - 1) / 2);
  const tentacles = xs
    .map((x, index) => `<g class="trail p${pair(index)}"><path class="draw tentacle p${pair(index)}" pathLength="1" d="M${x},${top}V${ends[index]}"/></g>`)
    .join('');
  const stop = (offset: number, name: string, opacity = '') => `<stop offset="${offset}" stop-color="var(--${name})"${opacity}/>`;
  const icon =
    `<svg class="icon" viewBox="0 0 ${side} ${side}"><defs>` +
    `<linearGradient id="opening-tile" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="${side}">${stop(0, 'tile-top')}${stop(1, 'tile-bottom')}</linearGradient>` +
    `<radialGradient id="opening-shine" gradientUnits="userSpaceOnUse" cx="${shineX}" cy="${shineY}" r="${number('shine-radius')}">` +
    `${stop(0, 'shine')}${stop(0.55, 'shine', ' stop-opacity=".42"')}${stop(1, 'shine', ' stop-opacity="0"')}</radialGradient>` +
    `<linearGradient id="opening-line" gradientUnits="userSpaceOnUse" x1="0" y1="${from}" x2="0" y2="${to}">${stop(0, 'line-top')}${stop(1, 'line-bottom')}</linearGradient>` +
    `</defs><rect width="${side}" height="${side}" rx="${round(number('corner') * side)}" fill="url(#opening-tile)"/>` +
    `<rect width="${side}" height="${side}" rx="${round(number('corner') * side)}" fill="url(#opening-shine)"/>` +
    `<g class="glyph" fill="none" stroke="url(#opening-line)" stroke-width="${number('stroke')}" stroke-linecap="round" opacity="${number('line-alpha')}">` +
    `<g class="bell">${arc('outer', number('arc-outer'))}${arc('inner', number('arc-inner'))}` +
    `<path class="core" fill="url(#opening-line)" stroke="none" d="M${cx - core},${cy}A${core},${core} 0 0 1 ${cx + core},${cy}Z"/></g>` +
    `${tentacles}</g></svg>`;

  const fluid = token('motion-ease-fluid');
  const spring = token('motion-ease-spring');
  const exit = token('motion-ease-exit');
  const fade = Number.parseFloat(token('motion-dur-1'));
  const palette = (icon: string) => {
    const [tileTop, tileBottom, lineTop, lineBottom, shine] = opening(`icon-${icon}`).split(/\s+/);
    return `--tile-top:${tileTop};--tile-bottom:${tileBottom};--line-top:${lineTop};--line-bottom:${lineBottom};--shine:${shine}`;
  };
  const pairs = [...new Set(xs.map((_, index) => pair(index)))].sort();
  const words = wordmark(name);
  const paint = (colours: string[]) => colours.map((colour, index) => `--name-${index + 1}:${colour}`).join(';');
  const style = `
.opening{position:fixed;inset:0;z-index:100;display:grid;place-items:center;background:${field.light};${palette('ice')};${paint(words.light)};animation:opening-out ${ms('leave')}ms ${exit} ${ms('leave-delay')}ms both}
.opening.dark{background:${field.dark};${palette('steel')};${paint(words.dark)}}
.opening .group{display:flex;flex-direction:column;align-items:center;gap:${opening('gap')};animation:opening-grow ${ms('leave')}ms ${exit} ${ms('leave-delay')}ms both}
.opening .picture{position:relative;width:${opening('icon')};height:${opening('icon')}}
.opening .glow{position:absolute;inset:${round((1 - number('glow')) * 50)}%;border-radius:50%;background:radial-gradient(closest-side,var(--tile-top),transparent);opacity:.4;animation:opening-glow ${2 * ms('tile')}ms ${fluid} both}
.opening .tile{position:absolute;inset:0;border-radius:${round(number('corner') * 100)}%;box-shadow:0 10px 22px rgb(16 24 32/.22);animation:opening-tile ${ms('tile')}ms ${fluid} both}
.opening .icon{display:block;width:100%;height:100%}
.opening .name{display:block;height:${opening('name-height')};animation:opening-name ${ms('name')}ms ${fluid} ${ms('name-delay')}ms both}
.opening .draw{stroke-dasharray:1 2;animation:opening-draw ${ms('inner')}ms ${fluid} ${ms('inner-delay')}ms both}
.opening .outer{animation-duration:${ms('outer')}ms;animation-delay:${ms('outer-delay')}ms}
.opening .tentacle{animation-duration:${ms('tentacle')}ms}
${pairs.map((p) => `.opening .tentacle.p${p}{animation-delay:${ms('tentacle-delay') + p * ms('tentacle-step')}ms}`).join('\n')}
.opening .core{transform-origin:${cx}px ${cy}px;animation:opening-core ${ms('core')}ms ${spring} ${ms('core-delay')}ms both}
.opening .bell{transform-origin:${cx}px ${cy}px;animation:opening-rise ${ms('swim')}ms ease-in-out ${ms('swim-delay')}ms both,opening-narrow ${ms('swim')}ms ease-in-out ${ms('swim-delay')}ms both}
.opening .trail{animation:opening-rise ${ms('swim')}ms ease-in-out both}
${pairs.map((p) => `.opening .trail.p${p}{animation-delay:${ms('swim-delay') + ms('swim-trail') + p * ms('swim-trail-step')}ms}`).join('\n')}
.opening.skip{opacity:0;transition:opacity ${ms('skip')}ms linear;animation:none}
.opening.still{animation:opening-out ${fade}ms linear ${ms('still')}ms both}
.opening.still *{animation:none}
.opening.still .group{animation:opening-in ${fade}ms linear both}
@keyframes opening-out{to{opacity:0}}
@keyframes opening-in{from{opacity:0}}
@keyframes opening-grow{to{scale:${number('leave-scale')}}}
@keyframes opening-tile{from{opacity:0;scale:${number('tile-scale')}}}
@keyframes opening-glow{from{opacity:0;scale:${number('tile-scale')}}}
@keyframes opening-name{from{opacity:0;translate:0 ${opening('name-rise')}}}
@keyframes opening-draw{from{stroke-dashoffset:1;visibility:hidden}1%{visibility:visible}to{stroke-dashoffset:0}}
@keyframes opening-core{from{scale:0}}
@keyframes opening-rise{55%{translate:0 ${round(-number('swim-rise') * side)}px}}
@keyframes opening-narrow{35%{scale:${number('swim-width')} 1}}
@media(max-width:760px){.opening .picture{width:${opening('icon-compact')};height:${opening('icon-compact')}}}
`.trim();

  return {
    style,
    template:
      `<template id="opening"><div class="opening" aria-hidden="true"><div class="group"><div class="picture"><div class="glow"></div><div class="tile">${icon}</div></div>` +
      `${words.svg}</div></div></template>`,
    times: { skip: ms('skip'), leave: ms('leave-delay'), total: ms('total'), still: ms('still'), stillEnd: ms('still') + fade },
  };
}

/** The script of start.js with its times, without its comments and its indentation. */
export function openingScript(source: string, times: Times): string {
  return source
    .replace(/^\s*\/\/.*$/gm, '')
    .replace(/\bTIMES\b/g, 'times')
    .replace('(() => {', `(() => {const times=${JSON.stringify(times)};`)
    .replace(/^\s+/gm, '')
    .trim();
}
