// The Vite plugin that puts the opening animation into index.html (ADR-0047; src/opening): its style at
// the end of the head, its drawing and its clock at the top of the body, and the clock's hash into the
// page's Content-Security-Policy, which allows no other script written in the page. They are made from the
// design tokens (generated/tokens.css), the wordmark's artwork and the page's own field, the colour of its
// theme-color metas.

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { openingParts, openingScript } from '../src/opening/page.ts';

/** index.html with the cover in it; `read` reads a file beside it. */
export function withOpening(html, read) {
  const field = (appearance) => {
    const found = html.match(new RegExp(`<meta name="theme-color" content="(#[0-9a-f]{6})" media="\\(prefers-color-scheme: ${appearance}\\)"`))?.[1];
    if (!found) throw new Error(`opening: index.html has no theme-color for ${appearance}`);
    return found;
  };
  const artwork = (appearance) => read(`../../design/brand/wordmark/type-${appearance}.svg`);
  const { style, template, times } = openingParts(
    read('generated/tokens.css'),
    { light: artwork('light'), dark: artwork('dark') },
    { light: field('light'), dark: field('dark') },
  );
  const script = openingScript(read('src/opening/start.js'), times);
  const hash = createHash('sha256').update(script).digest('base64');
  const put = (page, mark, text) => {
    if (page.split(mark).length !== 2) throw new Error(`opening: index.html has no place for it (${mark})`);
    return page.replace(mark, () => text);
  };
  let page = put(html, "script-src 'self'", `script-src 'self' 'sha256-${hash}'`);
  page = put(page, '</head>', `  <style>${style}</style>\n  </head>`);
  return put(page, '<!--opening-->', `${template}\n    <script>${script}</script>`);
}

export function opening() {
  let root = '';
  return {
    name: 'jellyfesh-opening',
    configResolved(config) {
      root = config.root;
    },
    transformIndexHtml: { order: 'post', handler: (html) => withOpening(html, (path) => readFileSync(join(root, path), 'utf8')) },
  };
}
