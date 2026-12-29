// The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"): its pages, and the plugins its fourth lists.
// Whether it has been seen is a setting kept with the others (`plugin_guide_seen`, as in the core). Pure,
// so it is unit tested; the sheet is components/PluginGuide.svelte.

import { t } from './i18n/index.svelte';

export type GuidePage = 'what' | 'add' | 'unofficial' | 'manage' | 'file';

/** The pages, in their order. */
export const GUIDE_PAGES: GuidePage[] = ['what', 'add', 'unofficial', 'manage', 'file'];

export function guideTitle(page: GuidePage): string {
  switch (page) {
    case 'what':
      return t('What Plugins Are');
    case 'add':
      return t('Add a Source');
    case 'unofficial':
      return t('Unofficial Plugins');
    case 'manage':
      return t('Turn On, Update and Uninstall');
    case 'file':
      return t('Install from a File');
  }
}

/** The page `by` pages on from `at`, never past either end. */
export function turned(at: number, by: number): number {
  return Math.min(GUIDE_PAGES.length - 1, Math.max(0, at + by));
}

/** The installed plugins, sources first, each kind in the order Settings lists it. */
export function guidePlugins<T extends { extension: boolean }>(installed: readonly T[]): T[] {
  return [...installed.filter((plugin) => !plugin.extension), ...installed.filter((plugin) => plugin.extension)];
}

/** A sentence in pieces, the words between two pairs of asterisks strong. */
export function emphasised(text: string): { text: string; strong: boolean }[] {
  return text
    .split('**')
    .map((piece, index) => ({ text: piece, strong: index % 2 === 1 }))
    .filter((piece) => piece.text !== '');
}
