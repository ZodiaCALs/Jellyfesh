// The opening animation's parts (ADR-0047): made from the design tokens and the wordmark's artwork, and put
// into index.html with the script's hash, which is what lets the page's Content-Security-Policy run it.
// How it plays is in tests/e2e/opening.spec.ts.

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { withOpening } from '../../scripts/opening.mjs';
import { openingParts } from '../../src/opening/page';

const root = new URL('../../', import.meta.url);
const read = (path: string) => readFileSync(new URL(path, root), 'utf8');
const tokens = read('generated/tokens.css');
const name = {
  light: read('../../design/brand/wordmark/type-light.svg'),
  dark: read('../../design/brand/wordmark/type-dark.svg'),
};
const field = { light: '#eef3f9', dark: '#0a1016' };

describe('the opening animation', () => {
  it('takes its times from the tokens', () => {
    const { times } = openingParts(tokens, name, field);
    expect(times).toEqual({ skip: 140, leave: 1240, total: 1500, still: 800, stillEnd: 960 });
  });

  it('draws the icon with the tokens’ geometry, in Ice and in Steel', () => {
    const { style, template } = openingParts(tokens, name, field);
    expect(`${style}${template}`).not.toMatch(/NaN|undefined/);
    // The outer arc from its top down both sides, and the middle tentacle.
    expect(template).toContain('d="M512,232A246,246 0 0 0 266,478"');
    expect(template).toContain('d="M512,232A246,246 0 0 1 758,478"');
    expect(template).toContain('d="M512,524V786"');
    expect(template.match(/class="draw tentacle/g)).toHaveLength(5);
    expect(style).toContain('--tile-top:#e7f9fd');
    expect(style).toMatch(/\.opening\.dark\{background:#0a1016;--tile-top:#7299ab/);
    // The middle tentacle first, then each pair further out, 50 ms later.
    expect(style).toContain('.opening .tentacle.p0{animation-delay:460ms}');
    expect(style).toContain('.opening .tentacle.p2{animation-delay:560ms}');
    // Screen readers have none of it, and its ids are its own in the page.
    expect(template).toContain('aria-hidden="true"');
    for (const [, id] of template.matchAll(/ id="([^"]+)"/g)) expect(id).toMatch(/^opening/);
  });

  it('has the name’s artwork once, in the paint of either appearance', () => {
    const { style, template } = openingParts(tokens, name, field);
    expect(template.match(/<mask/g)).toHaveLength(1);
    expect(style).toContain('--name-1:#007bc4;--name-2:#0a2a81');
    expect(style).toContain('--name-1:#d1f7fb;--name-2:#13c0d4');
    expect(() => openingParts(tokens, { light: name.light, dark: name.dark.replace('V0H', 'V9H') }, field)).toThrow(/one drawing/);
  });

  it('says so when a token is missing', () => {
    expect(() => openingParts(tokens.replace('--jf-opening-swim:', '--jf-opening-other:'), name, field)).toThrow('opening: no token opening-swim');
  });

  it('goes into the page before the app, with its script allowed by its hash and no other', () => {
    const page = withOpening(read('index.html'), read);
    const script = /<script>([^]*?)<\/script>/.exec(page)![1];
    const hash = createHash('sha256').update(script).digest('base64');
    expect(page).toContain(`script-src 'self' 'sha256-${hash}' 'wasm-unsafe-eval'`);
    expect(page.match(/<script>/g)).toHaveLength(1);
    expect(page.indexOf('<template id="opening">')).toBeLessThan(page.indexOf('<script>'));
    expect(page.indexOf('<script>')).toBeLessThan(page.indexOf('<div id="app">'));
    // Small: the page's first answer has all of it.
    expect(page.length).toBeLessThan(12_000);
    expect(() => withOpening(read('index.html').replace('<!--opening-->', ''), read)).toThrow(/no place/);
  });
});
