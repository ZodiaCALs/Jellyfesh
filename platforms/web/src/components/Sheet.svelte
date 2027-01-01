<script lang="ts">
  // A modal sheet on <dialog>: the browser keeps focus inside, makes the page behind inert, and
  // closes it with Esc. It grows into its place while the window under it dims, and shrinks as it goes
  // (src/lib/motion.ts); on a phone it lies at the lower edge, comes up from there, and follows the finger
  // that pulls it down by its heading. `wide` makes it 600 px instead of 520 px, for a sheet whose footer
  // needs the room (AI Sorting's three buttons, the plugin guide's with its dots between them).
  import { type Snippet, untrack } from 'svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { letsGo, plan } from '../lib/motion';
  import { openSheets } from '../lib/state/openSheets.svelte';
  import Icon from './Icon.svelte';

  let {
    title,
    onclose,
    children,
    wide = false,
  }: { title: string; onclose: () => void; children: Snippet; wide?: boolean } = $props();
  let dialog: HTMLDialogElement | undefined = $state();
  const id = `sheet-${Math.random().toString(36).slice(2, 9)}`;

  // A sheet that goes away closes its dialog, and the browser reports that close a moment later:
  // by then another sheet may be open (two asked one after the other), so it is not reported.
  let leaving = false;
  function leave() {
    if (leaving) return;
    leaving = true;
    openSheets.count -= 1;
    dialog?.close();
  }

  $effect(() => {
    dialog?.showModal();
    untrack(() => (openSheets.count += 1));
    return leave;
  });

  /** It goes: the page under it is the person's again at once, and the sheet only still drawn (the styles
   *  below), for as long as this keeps it in the page. */
  function goes(_: Element) {
    leave();
    const { goes: away, low: edge } = plan().sheet;
    return { duration: (low() && edge ? edge.goes : away?.fade)?.ms ?? 0 };
  }

  /** At the lower edge, as the styles have it on a phone. */
  function low(): boolean {
    return matchMedia('(max-width: 760px)').matches;
  }

  // A finger on the heading pulls it down; let go far enough down, or while it goes there quickly, it
  // closes, and else it comes back up.
  let pulled = $state<number | null>(null);
  let pull: { from: number; at: number; then: number; speed: number } | null = null;

  function grab(event: PointerEvent) {
    if (event.pointerType === 'mouse' || !event.isPrimary || !low() || (event.target as Element).closest('button')) return;
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
    pull = { from: event.clientY, at: event.clientY, then: event.timeStamp, speed: 0 };
    pulled = 0;
  }
  function follow(event: PointerEvent) {
    if (!pull) return;
    const passed = event.timeStamp - pull.then;
    if (passed > 0) pull = { ...pull, at: event.clientY, then: event.timeStamp, speed: (event.clientY - pull.at) / passed };
    pulled = Math.max(0, event.clientY - pull.from);
  }
  function release(event: PointerEvent) {
    if (!pull || !dialog) return;
    const goesOn = event.type === 'pointerup' && letsGo(pulled ?? 0, dialog.offsetHeight, pull.speed, event.timeStamp - pull.then);
    pull = null;
    pulled = null;
    if (goesOn) dialog.close();
  }

  // The keys a phone draws over the page would cover a sheet at the lower edge: it stands on them.
  $effect(() => {
    const view = window.visualViewport;
    const element = dialog;
    if (!view || !element) return;
    const stand = () => {
      // Zoomed in, the page is only looked at closer.
      const keys = view.scale === 1 ? Math.max(0, Math.round(innerHeight - view.height - view.offsetTop)) : 0;
      element.style.setProperty('--keys', `${keys}px`);
    };
    stand();
    view.addEventListener('resize', stand);
    view.addEventListener('scroll', stand);
    return () => {
      view.removeEventListener('resize', stand);
      view.removeEventListener('scroll', stand);
    };
  });
</script>

<dialog
  bind:this={dialog}
  class:wide
  class:pulled={pulled !== null}
  style:--pulled="{pulled ?? 0}px"
  aria-labelledby={id}
  onclose={() => {
    if (!leaving) onclose();
  }}
  onclick={(event) => event.target === dialog && dialog?.close()}
  out:goes|global
>
  <div class="sheet">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header onpointerdown={grab} onpointermove={follow} onpointerup={release} onpointercancel={release}>
      <h2 {id}>{title}</h2>
      <button class="icon-button in-page" aria-label={t('Close')} title={t('Close')} onclick={() => dialog?.close()}><Icon name="close" /></button>
    </header>
    <div class="body">
      {@render children()}
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: min(520px, calc(100vw - 32px));
    max-height: calc(100dvh - 32px);
    padding: 0;
    border: 0;
    border-radius: var(--jf-radius-r-2xl);
    background: var(--jf-cloud);
    color: var(--jf-ink-90);
    box-shadow:
      inset 0 0 0 1px var(--jf-line-soft),
      var(--jf-elevation-shadow-3);
  }
  dialog.wide {
    width: min(600px, calc(100vw - 32px));
  }
  dialog::backdrop {
    background: var(--jf-scrim);
  }
  /* How it comes and goes. Where the browser cannot draw what is closed, it goes at once. */
  dialog {
    --from: var(--mv-sheet-from);
    --rise: var(--mv-sheet-rise);
    --to: var(--mv-sheet-to);
    --sink: 0px;
    --clear: 0;
    --out: var(--mv-sheet-out);
    position: fixed;
    inset: 0;
    z-index: 30;
    margin: auto;
    opacity: var(--clear);
    scale: var(--to);
    translate: 0 var(--sink);
    pointer-events: none;
    transition:
      opacity var(--out),
      scale var(--out),
      translate var(--out);
  }
  dialog::backdrop {
    opacity: 0;
    transition: opacity var(--out);
  }
  @supports (transition-behavior: allow-discrete) {
    dialog {
      transition:
        opacity var(--out),
        scale var(--out),
        translate var(--out),
        overlay var(--out) allow-discrete,
        display var(--out) allow-discrete;
    }
    dialog::backdrop {
      transition:
        opacity var(--out),
        overlay var(--out) allow-discrete,
        display var(--out) allow-discrete;
    }
  }
  dialog[open] {
    opacity: 1;
    scale: 1;
    translate: 0 0;
    pointer-events: auto;
    transition:
      opacity var(--mv-sheet-fade),
      scale var(--mv-sheet-in),
      translate var(--mv-sheet-in);
  }
  dialog[open]::backdrop {
    opacity: 1;
    transition: opacity var(--mv-sheet-dim);
  }
  @starting-style {
    dialog[open] {
      opacity: var(--clear);
      scale: var(--from);
      translate: 0 var(--rise);
    }
    dialog[open]::backdrop {
      opacity: 0;
    }
  }
  dialog[open].pulled {
    translate: 0 var(--pulled);
    transition: none;
  }
  .sheet {
    display: flex;
    flex-direction: column;
    max-height: calc(100dvh - 32px);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    padding: var(--jf-space-s4) var(--jf-space-s4) 0 var(--jf-space-s6);
  }
  h2 {
    margin: 0;
    font-size: calc(var(--jf-type-roles-section-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-section-line-height);
    text-wrap: balance;
    word-break: auto-phrase;
  }
  /* What is placed out of the flow in it (words for screen readers) scrolls with it, not with the sheet. */
  .body {
    position: relative;
    overflow: hidden auto;
    padding: var(--jf-space-s4) var(--jf-space-s6) var(--jf-space-s6);
  }
  /* What gets the focus scrolls clear of the bar at the foot. */
  .body:has(:global(.trial-bar)) {
    scroll-padding-bottom: 96px;
  }
  /* On a phone it lies at the lower edge, as wide as the window, and reaches a little below it: a spring
     that carries it past its place shows nothing under it. */
  @media (max-width: 760px) {
    dialog,
    dialog.wide {
      --below: 24px;
      --from: var(--mv-low-from);
      --rise: var(--mv-low-rise);
      --to: var(--mv-low-to);
      --sink: var(--mv-low-rise);
      --clear: var(--mv-low-clear);
      --out: var(--mv-low-out);
      inset: auto 0 calc(var(--keys, 0px) - var(--below));
      width: 100%;
      max-width: 600px;
      max-height: calc(100dvh - var(--keys, 0px) - max(24px, env(safe-area-inset-top)) + var(--below));
      border-radius: var(--jf-radius-r-2xl) var(--jf-radius-r-2xl) 0 0;
    }
    .sheet {
      max-height: inherit;
      padding-bottom: calc(var(--below) + env(safe-area-inset-bottom));
    }
    /* What says that it can be pulled. */
    header {
      position: relative;
      padding-top: var(--jf-space-s5);
      touch-action: none;
    }
    header::before {
      content: '';
      position: absolute;
      top: 8px;
      left: calc(50% - 18px);
      width: 36px;
      height: 5px;
      border-radius: var(--jf-radius-r-full);
      background: var(--jf-ink-30);
    }
  }
</style>
