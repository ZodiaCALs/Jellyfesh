<script lang="ts">
  // A page's Refresh (ADR-0044; docs/ui.md, "Refresh"): reads the page again from the library and
  // its sources (`onrefresh`, which ends once every part has answered), past what the page keeps:
  // a spinner turns meanwhile, and a part that failed says why, while the page keeps what it
  // showed. Shift+R presses the Refresh of the page on screen (Ctrl+R is Repeat in Jellyfesh Web,
  // and the browser keeps its own reload).
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import Icon from './Icon.svelte';

  let { onrefresh }: { onrefresh: () => Promise<unknown> } = $props();
  const app = useApp();
  let busy = $state(false);

  async function refresh() {
    if (busy) return;
    busy = true;
    try {
      await onrefresh();
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error));
    } finally {
      busy = false;
    }
  }

  $effect(() => app.nav.setRefresh(() => void refresh()));
</script>

<button class="refresh" type="button" onclick={refresh} aria-label={t('Refresh')} title={t('Refresh')} aria-busy={busy}>
  {#if busy}<span class="spin" aria-hidden="true"></span>{:else}<Icon name="refresh" size={18} />{/if}
</button>

<style>
  .refresh {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: transparent;
    color: var(--jf-ink-70);
    cursor: pointer;
  }
  .refresh:hover {
    background: var(--jf-line-fill-hover);
    color: var(--jf-ink-90);
  }
  .refresh:focus-visible {
    outline: 2px solid var(--jf-accent-text);
    outline-offset: 2px;
  }
  .spin {
    width: 16px;
    height: 16px;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: 50%;
    animation: turn 0.8s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation-duration: 2.4s;
    }
  }
</style>
