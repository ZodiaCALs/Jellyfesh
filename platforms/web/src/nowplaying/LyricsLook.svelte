<script lang="ts">
  // Lyrics Look ("Aa", in Now Playing's top bar while the lyrics show; ADR-0059): a menu beside the lyrics, which
  // follow every change at once; each is kept as it is made, and nothing asks to be kept. It opens under its
  // button where the lyrics stay free there, else over the artwork beside them, and on a phone comes up from
  // the window's lower edge, as high as leaves the line being sung in sight. Esc, a click elsewhere or the
  // button again closes it.
  import { tick } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import LyricsRows from '../components/LyricsRows.svelte';
  import { useApp } from '../lib/app';
  import type { WebSettings } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import { lyricsLookChanged, resetLyricsLook } from '../lib/nowPlaying';
  import { onPhone, pulls } from '../lib/pull';

  const app = useApp();
  let button: HTMLButtonElement | undefined = $state();
  let menu: HTMLDivElement | undefined = $state();
  let open = $state(false);
  const changed = $derived(lyricsLookChanged(app.settings.defaults, app.settings.value));

  function change(make: (draft: WebSettings) => void) {
    app.settings.update(make);
  }

  /** Room between the menu and what is around it, px. */
  const GAP = 8;
  /** How much of the lyrics it leaves free at least, before it goes over the artwork beside them. */
  const FREE = 0.85;

  function place() {
    if (!button || !menu || onPhone()) {
      for (const side of ['left', 'top', 'max-height', 'transform-origin']) menu?.style.removeProperty(side);
      return;
    }
    const box = button.getBoundingClientRect();
    const width = menu.offsetWidth;
    const top = box.bottom + GAP;
    const beside = Math.max(GAP, Math.min(innerWidth - width - GAP, box.right - width));
    const pane = document.querySelector('.np .pane')?.getBoundingClientRect();
    const artwork = document.querySelector('.np .hero')?.getBoundingClientRect();
    const covers = pane && artwork && pane.left > artwork.left && beside - pane.left < pane.width * FREE;
    const left = covers ? Math.max(GAP, Math.min(artwork.left, pane.left - width - GAP)) : beside;
    menu.style.left = `${left}px`;
    menu.style.top = `${top}px`;
    menu.style.maxHeight = `${innerHeight - top - GAP}px`;
    // It grows out of its corner at the button.
    menu.style.transformOrigin = `${Math.min(width, box.left + box.width / 2 - left)}px 0`;
  }

  async function toggle() {
    if (!menu) return;
    if (open) {
      menu.hidePopover();
      return;
    }
    menu.showPopover();
    open = true;
    await tick();
    place();
    menu.querySelector<HTMLElement>('input')?.focus({ preventScroll: true });
  }

  function toggled(event: ToggleEvent) {
    open = event.newState === 'open';
    // Closed from inside (Esc): the focus goes back to the button.
    if (!open && menu?.contains(document.activeElement)) button?.focus();
  }
</script>

<svelte:window onresize={() => open && place()} />

<button
  class="icon-button in-bar on-stage"
  bind:this={button}
  aria-label={t('Lyrics Look')}
  title={t('Lyrics Look')}
  aria-haspopup="dialog"
  aria-expanded={open}
  onclick={toggle}
>
  <span class="aa" aria-hidden="true">Aa</span>
</button>
<div
  class="menu popup low glass-veil"
  role="dialog"
  aria-label={t('Lyrics Look')}
  popover="auto"
  aria-hidden={!open}
  bind:this={menu}
  ontoggle={(event) => toggled(event as ToggleEvent)}
>
  <header use:pulls={{ of: () => menu, close: () => menu?.hidePopover() }}>
    <h2>{t('Lyrics Look')}</h2>
    <button class="icon-button in-row" aria-label={t('Close')} title={t('Close')} onclick={() => menu?.hidePopover()}><Icon name="close" /></button>
  </header>
  <div class="body">
    {#if open}
      <LyricsRows {change} menu />
      {#if changed}
        <div class="reset">
          <button class="pill quiet" onclick={() => change((draft) => resetLyricsLook(app.settings.defaults, draft))}>{t('Reset to Defaults')}</button>
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .aa {
    font: 600 15px / 1 var(--jf-font-sans);
    letter-spacing: -0.01em;
  }
  .menu {
    position: fixed;
    inset: auto;
    width: 320px;
    max-width: calc(100vw - 16px);
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: var(--jf-radius-r-xl);
    color: var(--jf-ink-90);
  }
  .menu:popover-open {
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    padding: var(--jf-space-s3) var(--jf-space-s3) 0 var(--jf-space-s4);
  }
  h2 {
    margin: 0;
    font-size: calc(15px * var(--jf-text-scale, 1));
    font-weight: 700;
    line-height: 1.3;
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
    padding: 0 var(--jf-space-s4) var(--jf-space-s3);
    overflow: hidden auto;
    overscroll-behavior: contain;
  }
  .reset {
    display: flex;
    justify-content: flex-end;
    padding: var(--jf-space-s2) 0 var(--jf-space-s1);
  }
  /* On a phone it lies at the lower edge, as the sheets do (components/Sheet.svelte), and lower than they:
     the lyrics go on over it. */
  @media (max-width: 760px) {
    .menu {
      --below: 24px;
      inset: auto 0 calc(-1 * var(--below));
      width: 100%;
      max-width: 600px;
      margin: 0 auto;
      max-height: calc(54dvh + var(--below));
      padding-bottom: calc(var(--below) + env(safe-area-inset-bottom));
      border-radius: var(--jf-radius-r-2xl) var(--jf-radius-r-2xl) 0 0;
    }
    header {
      position: relative;
      padding: var(--jf-space-s5) var(--jf-space-s4) 0 var(--jf-space-s5);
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
    .body {
      padding-inline: var(--jf-space-s5);
    }
  }
</style>
