// The shape of every control on a page (docs/ui.md, "Buttons (v0.1.2)"; docs/web.md, "The
// controls"), read from what the browser has laid out: `audit` returns one line for each control
// that is not as its kind should be. controls.spec.ts walks the pages with it.

import type { Page } from '@playwright/test';

/** What a kind of button measures, in px: with a mouse; under a finger every height is 44. */
interface Kind {
  /** The height. */
  height: number;
  /** The space at the sides of the words. */
  side?: [number, number];
  /** At least this wide. */
  wide?: number;
  /** The words' size, all semibold. */
  words?: number;
  /** The icon's box: on a 24-unit grid the drawing takes three quarters of it. */
  icon?: number;
  /** Under a finger, when it is not the mouse's. */
  touchIcon?: number;
  /** Its words are semibold only while it is the one chosen. */
  light?: boolean;
}

/** The kinds, by the classes of src/controls.css. The first that matches is a button's kind. */
const KINDS: [selector: string, kind: Kind][] = [
  ['.pill.small', { height: 28, side: [12, 12], words: 12, icon: 16 }],
  ['.pill.on-stage', { height: 40, side: [18, 18], wide: 96, words: 13, icon: 18 }],
  ['.pill', { height: 36, side: [18, 18], wide: 96, words: 13, icon: 18 }],
  ['.chip.small', { height: 28, side: [12, 12], words: 12, icon: 16 }],
  ['.chip', { height: 36, side: [14, 14], words: 13, icon: 18 }],
  // A place in the top bar.
  ['.place-button', { height: 36, side: [12, 12], words: 13, icon: 18, light: true }],
  ['.select > button', { height: 36, side: [14, 34], words: 13 }],
  ['.back-button.on-stage', { height: 40, side: [8, 14], words: 13, icon: 20 }],
  ['.back-button', { height: 40, side: [6, 12], words: 15, icon: 20 }],
  // The capsule of the phones: the artwork and the two lines open Now Playing.
  ['.mini > .open', { height: 52 }],
  ['.icon-button.in-row.heart', { height: 32, icon: 18, touchIcon: 20 }],
  ['.icon-button.in-row', { height: 28, icon: 18, touchIcon: 20 }],
  // As large as the mini player's window gives it.
  ['.icon-button.in-mini', { height: 0 }],
  ['.icon-button.in-page', { height: 36, icon: 20 }],
  ['.icon-button.in-bar', { height: 40, icon: 22 }],
  ['.icon-button', { height: 44, icon: 24 }],
  // As large as its place gives it.
  ['.play-button', { height: 0 }],
];

/**
 * What is a button to the browser but a row, a tile or a link to the eye: its corners are its
 * surface's own (0: text without a surface, or corners that follow the card around them).
 */
const ROWS: [selector: string, radius: number][] = [
  // Home's compact rows, and Play over a row's cover.
  ['.compact .main, .compact .cover-play', 0],
  // The mini player's cover, which opens Jellyfesh.
  ['.mini button.cover', 0],
  ['.nav-item, nav.tabs > button', 12],
  ['.row .main, .entry .main', 8],
  ['.card > .open', 16],
  ['.bar .open', 16],
  ['.folder', 16],
  ['[role="menu"] > button', 8],
  ['.preset, .rows > li > .row', 12],
  ['.account', 8],
  ['dialog .list > li > button', 8],
  ['.lyrics .hit', 12],
  ['.link', 4],
  ['button.artist', 6],
];

export interface Audit {
  /** How many controls were measured. */
  controls: number;
  problems: string[];
}

/** Measures every control the page draws (and the small windows it has open). */
export async function audit(page: Page, { corners = 1 }: { corners?: number } = {}): Promise<Audit> {
  // Presses, pages and sheets at rest, no cover that is pointed at larger and no Play on one waiting smaller to
  // be: a scale changes what is measured.
  await page.evaluate(async () => {
    const still = document.createElement('style');
    still.id = 'measured';
    still.textContent = '.card :is(.cover, .overlay, .play) { translate: none !important; scale: none !important; transition: none !important }';
    document.head.append(still);
    const pages = [document, (globalThis as any).documentPictureInPicture?.window?.document].filter(Boolean) as Document[];
    const ending = pages.flatMap((d) => d.getAnimations()).filter((a) => a.effect?.getComputedTiming().iterations !== Infinity);
    await Promise.race([Promise.allSettled(ending.map((a) => a.finished)), new Promise((done) => setTimeout(done, 2000))]);
  });
  return page.evaluate(
    ({ KINDS, ROWS, corners }) => {
      const problems = new Set<string>();
      let controls = 0;
      const near = (a: number, b: number, by = 0.75) => Math.abs(a - b) <= by;
      const px = (value: string) => Number.parseFloat(value) || 0;

      const measure = (root: Document) => {
        const view = root.defaultView!;
        const css = (element: Element, pseudo?: string) => view.getComputedStyle(element, pseudo);
        const finger = view.matchMedia('(pointer: coarse)').matches;
        /** The look's text size: a control's words grow with it. */
        const text = px(css(root.documentElement).getPropertyValue('--jf-text-scale')) || 1;

        /** Laid out and drawn, or drawn once it is pointed at (a row's More). */
        const drawn = (element: Element) => {
          const box = element.getBoundingClientRect();
          return box.width > 1 && box.height > 1 && element.checkVisibility({ visibilityProperty: true });
        };
        /** The words a person sees on it. */
        const wordsOf = (element: Element) => {
          const walker = root.createTreeWalker(element, NodeFilter.SHOW_TEXT);
          let words = '';
          while (walker.nextNode()) {
            const text = walker.currentNode as Text;
            const holder = text.parentElement!;
            if (!text.data.trim() || holder.closest('.sr-only, svg') || !holder.checkVisibility({ visibilityProperty: true })) continue;
            const range = root.createRange();
            range.selectNodeContents(text);
            if (range.getBoundingClientRect().width > 1) words += `${text.data.trim()} `;
          }
          return words.trim();
        };
        /** How many lines its words take. */
        const linesOf = (element: Element) => {
          const walker = root.createTreeWalker(element, NodeFilter.SHOW_TEXT);
          const tops = new Set<number>();
          while (walker.nextNode()) {
            if (walker.currentNode.parentElement!.closest('.sr-only, svg')) continue;
            const range = root.createRange();
            range.selectNodeContents(walker.currentNode);
            for (const box of range.getClientRects()) if (box.width > 1) tops.add(Math.round(box.top));
          }
          return tops.size;
        };
        /** Every corner as it is drawn: the lengths, scaled down together until they fit. */
        const cornersOf = (element: Element) => {
          const { width, height } = element.getBoundingClientRect();
          const style = css(element);
          const all = (['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'] as const).map((corner) => {
            const [x, y = x] = style[`border${corner}Radius`].split(' ');
            const of = (value: string, side: number) => (value.endsWith('%') ? (px(value) / 100) * side : px(value));
            return [of(x, width), of(y, height)];
          });
          const [tl, tr, br, bl] = all;
          const fit = Math.min(
            1,
            width / Math.max(tl[0] + tr[0], bl[0] + br[0], 0.001),
            height / Math.max(tl[1] + bl[1], tr[1] + br[1], 0.001),
          );
          return all.map(([x, y]) => [x * fit, y * fit]);
        };
        /** Round ends (a circle, where the sides are equal): each corner an arc of half the shorter side. */
        const round = (element: Element) => {
          const { width, height } = element.getBoundingClientRect();
          return cornersOf(element).every(([x, y]) => near(x, Math.min(width, height) / 2) && near(y, Math.min(width, height) / 2));
        };
        const shape = (element: Element) => {
          const { width, height } = element.getBoundingClientRect();
          const [x, y] = cornersOf(element)[0];
          return `${width.toFixed(1)} × ${height.toFixed(1)}, corners ${x.toFixed(1)}${near(x, y) ? '' : ` / ${y.toFixed(1)}`}`;
        };
        const name = (element: Element) =>
          `“${(element.getAttribute('aria-label') ?? (wordsOf(element) || element.tagName)).slice(0, 48)}” (.${[...element.classList].filter((c) => !c.startsWith('svelte-')).join('.') || element.tagName.toLowerCase()})`;
        const wrong = (element: Element, problem: string) => problems.add(`${name(element)}: ${problem}`);

        for (const button of root.querySelectorAll('button, summary, a.pill')) {
          if (!drawn(button)) continue;
          controls += 1;
          const style = css(button);
          if (px(style.borderTopWidth) > 0) wrong(button, `the browser’s own border (${style.borderTopWidth} ${style.borderTopStyle})`);
          const row = ROWS.find(([selector]) => button.matches(selector));
          if (row) {
            const [, radius] = row;
            if (radius > 6 && corners === 1 && !cornersOf(button).every(([x, y]) => near(x, radius) && near(y, radius)))
              wrong(button, `a row’s corners are ${radius} px, not ${shape(button)}`);
            continue;
          }
          // An option of a track is measured with its track, below.
          if (button.parentElement?.matches('.segmented, .pill-tabs')) continue;
          const words = wordsOf(button);
          const { width, height } = button.getBoundingClientRect();
          if (words && !round(button)) wrong(button, `a button with words is a capsule, not ${shape(button)}`);
          if (!words && !(near(width, height) && round(button))) wrong(button, `a button with only an icon is a circle, not ${shape(button)}`);

          const kind = KINDS.find(([selector]) => button.matches(selector))?.[1];
          if (!kind) {
            wrong(button, 'not one of the kinds of src/controls.css');
            continue;
          }
          if (finger && (height < 43.5 || width < 43.5)) wrong(button, `44 px under a finger, not ${shape(button)}`);
          if (kind.height === 0) continue;
          const wanted = finger ? Math.max(kind.height, 44) : kind.height;
          // Words that need two lines (large text in a narrow window) make it higher.
          if (!near(height, wanted) && !(height > wanted && kind.words && linesOf(button) > 1)) wrong(button, `${wanted} px high, not ${height.toFixed(1)}`);
          if (!words) {
            const icon = button.querySelector(':scope > svg')?.getBoundingClientRect();
            const size = (finger && kind.touchIcon) || kind.icon;
            if (icon && size && !near(icon.width, size)) wrong(button, `its icon ${size} px, not ${icon.width.toFixed(1)}`);
            continue;
          }
          if (kind.words && !near(px(style.fontSize), kind.words * text, 0.1)) wrong(button, `its words ${kind.words * text} px, not ${style.fontSize}`);
          const light = kind.light && !button.hasAttribute('aria-current');
          if (kind.words && style.fontWeight !== '600' && !light && !button.closest('.chips')) wrong(button, `its words semibold, not ${style.fontWeight}`);
          if (kind.side && !(near(px(style.paddingLeft), kind.side[0]) && near(px(style.paddingRight), kind.side[1])))
            wrong(button, `${kind.side.join(' and ')} px at its sides, not ${style.paddingLeft} and ${style.paddingRight}`);
          if (kind.wide && width < kind.wide - 0.75) wrong(button, `at least ${kind.wide} px wide, not ${width.toFixed(1)}`);
          const icon = button.querySelector(':scope > svg')?.getBoundingClientRect();
          if (icon && kind.icon && !near(icon.width, kind.icon)) wrong(button, `its icon ${kind.icon} px, not ${icon.width.toFixed(1)}`);
        }

        // Choices side by side: a capsule in a capsule, as far from its edge on every side.
        for (const track of root.querySelectorAll<HTMLElement>('.segmented, .pill-tabs')) {
          if (!drawn(track)) continue;
          if (!round(track)) wrong(track, `a track is a capsule, not ${shape(track)}`);
          const options = ([...track.children] as HTMLElement[]).filter(drawn);
          const [first, last] = [options[0], options[options.length - 1]];
          const height = track.getBoundingClientRect().height;
          const wanted = track.matches('.pill-tabs') || finger ? 44 : track.matches('.on-stage') ? 40 : 36;
          if (!near(height, wanted)) wrong(track, `${wanted} px high, not ${height.toFixed(1)}`);
          for (const option of options) {
            controls += 1;
            if (!round(option)) wrong(option, `an option of a track is a capsule, not ${shape(option)}`);
            const insets = [
              option.offsetTop,
              track.clientHeight - option.offsetTop - option.offsetHeight,
              ...(option === first ? [option.offsetLeft] : []),
              ...(option === last ? [track.scrollWidth - option.offsetLeft - option.offsetWidth] : []),
            ];
            if (Math.max(...insets) - Math.min(...insets) > 1) wrong(option, `the same room on every side, not ${insets.join(', ')} px`);
            // All of the track's height can be hit.
            const box = option.getBoundingClientRect();
            const middle = box.left + box.width / 2;
            const edge = track.getBoundingClientRect();
            for (const y of [edge.top + 1.5, edge.bottom - 1.5]) {
              const hit = root.elementFromPoint(middle, y);
              if (hit && track.contains(hit) && !option.contains(hit)) wrong(option, 'cannot be hit over all of its track’s height');
            }
          }
        }
        // …and every group of choices is one of the app’s: a track, or one of these.
        for (const group of root.querySelectorAll('[role="radiogroup"], [role="tablist"], [role="toolbar"]')) {
          if (!drawn(group) || group.matches('.segmented, .pill-tabs, .tiles, .swatches, .list, .choices')) continue;
          wrong(group, `a group of choices of its own (role ${group.getAttribute('role')})`);
        }

        // Fields, switches, lists and progress: none in the browser’s own look.
        for (const field of root.querySelectorAll('input, select, textarea, progress, meter')) {
          if (field.matches('[type="hidden"], [type="file"]') || !drawn(field) || css(field).opacity === '0') continue;
          controls += 1;
          const { appearance } = css(field);
          if (appearance !== 'none' && appearance !== 'base-select') wrong(field, `the browser’s own look (appearance ${appearance})`);
          if (field.matches('select') && !round(field)) wrong(field, `a choice from a list is a capsule, not ${shape(field)}`);
          if (field.matches('select') && !field.matches('.select > select')) wrong(field, 'not components/Select.svelte');
          if (appearance === 'base-select' && css(field).alignItems !== 'center') wrong(field, 'its words are not in its middle');
        }
        for (const list of root.querySelectorAll('.select')) {
          const chevron = list.querySelector(':scope > svg')?.getBoundingClientRect();
          const box = list.querySelector(':scope > :is(select, button)')!.getBoundingClientRect();
          if (drawn(list) && !(chevron && chevron.left > box.left && near(box.right - chevron.right, 12)))
            wrong(list.firstElementChild!, 'its chevron is not 12 px from its end');
        }
      };

      measure(document);
      const small = (globalThis as any).documentPictureInPicture?.window?.document as Document | undefined;
      if (small) measure(small);
      document.getElementById('measured')?.remove();
      return { controls, problems: [...problems] };
    },
    { KINDS, ROWS, corners },
  );
}
