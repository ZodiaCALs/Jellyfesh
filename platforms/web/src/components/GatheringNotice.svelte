<script lang="ts">
  // The notice of a source's list being gathered (docs/busy-sources.md; ADR-0044, ADR-0053), among the
  // messages at the window's top: how many songs came, with Cancel, and under it what the list waits for.
  // A list that ended early says how many of its songs are in the queue and why, with a small Close, and goes
  // by itself after ten seconds, though not while the pointer or the focus is on it. It takes no focus;
  // screen readers hear its words as they change, not every count. What it says is
  // lib/state/gathering.svelte.ts's.
  import { Tween } from 'svelte/motion';
  import { t } from '../lib/i18n/index.svelte';
  import { comes, leaving, plan } from '../lib/motion';
  import { gathering, noticeLines } from '../lib/state/gathering.svelte';
  import Icon from './Icon.svelte';

  const GOES_MS = 10_000;
  const notice = $derived(gathering.notice);
  /** The count runs to its new value. */
  const loaded = Tween.of(() => notice?.loaded ?? 0, {
    duration: () => plan().value?.ms ?? 0,
    easing: (share) => plan().value?.at(share) ?? share,
  });
  const lines = $derived(notice ? noticeLines({ ...notice, loaded: notice.loaded && Math.max(1, Math.round(loaded.current)) }) : null);
  const ended = $derived(notice !== null && notice.ended !== null);
  let pointed = $state(false);
  let focused = $state(false);

  $effect(() => {
    if (!ended || pointed || focused) return;
    const timer = setTimeout(() => gathering.close(), GOES_MS);
    return () => clearTimeout(timer);
  });
  $effect(() => {
    if (!notice) pointed = focused = false;
  });
</script>

<p class="sr-only" aria-live="polite">{gathering.said}</p>
{#if lines}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="toast glass-veil gathering"
    class:two={lines.first !== null && lines.second !== null}
    aria-live="off"
    use:comes={plan().notice.comes}
    out:leaving={plan().notice.goes}
    onpointerenter={() => (pointed = true)}
    onpointerleave={() => (pointed = false)}
    onfocusin={() => (focused = true)}
    onfocusout={() => (focused = false)}
  >
    <div class="words">
      {#if lines.first}<p class="first">{lines.first}</p>{/if}
      {#if lines.second}<p class={lines.first ? 'second' : 'first'}>{lines.second}</p>{/if}
    </div>
    {#if ended}
      <button type="button" class="icon-button in-row" aria-label={t('Close')} title={t('Close')} onclick={() => gathering.close()}><Icon name="close" /></button>
    {:else}
      <button type="button" class="pill small quiet" onclick={() => gathering.stop()}>{t('Cancel')}</button>
    {/if}
  </div>
{/if}

<style>
  /* One of the page's messages (App.svelte, .toast), with something to press. */
  .gathering {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s3);
    pointer-events: auto;
  }
  /* The button is as far from the notice's end as from its top and bottom; two lines are higher, and stand
     clear of the round end. */
  button {
    margin-inline-end: calc(var(--jf-space-s2) - var(--jf-space-s4));
  }
  .two button {
    margin-inline-end: calc(var(--jf-space-s3) - var(--jf-space-s4));
  }
  .two .words {
    margin-inline-start: calc(var(--jf-space-s5) - var(--jf-space-s4));
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .first {
    font-variant-numeric: tabular-nums;
  }
  .second {
    margin-top: 2px;
    color: var(--jf-ink-70);
    font-size: calc(12px * var(--jf-text-scale, 1));
    font-weight: 400;
  }
</style>
