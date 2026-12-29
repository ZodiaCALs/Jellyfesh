<script lang="ts">
  // A shortcut key as its key caps, one after the other (docs/shortcut-keys.md, "Where a key shows"):
  // Settings › About's list and the rows of Customize's Shortcut Keys. The caps are the core's; only Space
  // is a word.
  import type { ShortcutChord } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';

  let { chord }: { chord: ShortcutChord } = $props();
</script>

<span class="caps">{#each chord.caps as cap, index (index)}<kbd>{cap === 'Space' ? t('Space') : cap}</kbd>{/each}</span>

<style>
  .caps {
    display: inline-flex;
    gap: 3px;
  }
  kbd {
    display: inline-block;
    box-sizing: border-box;
    min-width: 22px;
    padding: 2px 6px;
    border-radius: var(--jf-radius-r-sm);
    background: var(--jf-fill);
    color: var(--jf-ink-90);
    box-shadow: inset 0 0 0 1px var(--jf-line);
    font-family: var(--jf-font-mono);
    font-size: calc(12px * var(--jf-text-scale, 1));
    font-weight: 400;
    line-height: 1.4;
    text-align: center;
    white-space: nowrap;
  }
</style>
