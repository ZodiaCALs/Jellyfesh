// The mini player's choices on the web (docs/ui.md, "The mini player"; ADR-0049), the same in Settings ›
// Appearance › Mini Player and in the window's own menu. The window is the browser's, so Shape, Keep on
// Top and Hide at the Screen's Edge are not among them.

import type { MiniPlayerLayout, MiniPlayerSize } from './core/types';
import { t } from './i18n/index.svelte';

export function miniLayouts(): [MiniPlayerLayout, string][] {
  return [
    ['card', t('Card')],
    ['cover', t('Cover')],
    ['bar', t('Bar')],
  ];
}

/** The sizes, with Custom while the window has a size the person dragged it to. */
export function miniSizes(current: MiniPlayerSize): [MiniPlayerSize, string][] {
  const sizes: [MiniPlayerSize, string][] = [
    ['small', t('Small')],
    ['medium', t('Medium')],
    ['large', t('Large')],
  ];
  if (current === 'custom') sizes.push(['custom', t('Custom')]);
  return sizes;
}
