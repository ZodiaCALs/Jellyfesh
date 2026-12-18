<script lang="ts">
  // The volume folded into its button (docs/ui.md, "Room for the title"; v0.0.10): in a player bar
  // narrower than 1,100 px, the button opens the volume (mute, the line, the loud glyph) in a
  // popover on the Panel Material, above the bar. Scrolling over the button changes the volume by
  // the keys' step (Ctrl+↑/↓ still work everywhere). Esc or a click elsewhere closes the popover,
  // and the focus goes back to the button.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { wheelSteps } from '../lib/volume';
  import Icon from './Icon.svelte';
  import Volume from './Volume.svelte';

  const { player } = useApp();
  let button: HTMLButtonElement | undefined = $state();
  let panel: HTMLDivElement | undefined = $state();
  let open = $state(false);
  const icon = $derived(player.muted || player.volume === 0 ? 'mute' : player.volume < 0.5 ? 'volume-low' : 'volume-high');

  // A non-passive listener, so the page doesn't scroll while the wheel turns the volume.
  $effect(() => {
    const element = button;
    if (!element) return;
    let carry = 0;
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const turned = wheelSteps(carry, event.deltaY, event.deltaMode);
      carry = turned.carry;
      if (turned.steps !== 0) player.stepVolume(turned.steps);
    };
    element.addEventListener('wheel', wheel, { passive: false });
    return () => element.removeEventListener('wheel', wheel);
  });

  /** Above the button, centred on it, inside the window. */
  function place() {
    if (!button || !panel) return;
    const box = button.getBoundingClientRect();
    const width = panel.offsetWidth;
    const height = panel.offsetHeight;
    const left = Math.min(innerWidth - width - 8, Math.max(8, box.left + box.width / 2 - width / 2));
    panel.style.left = `${left}px`;
    panel.style.top = `${Math.max(8, box.top - height - 8)}px`;
    // It grows out of the button.
    panel.style.transformOrigin = `${box.left + box.width / 2 - left}px ${height}px`;
  }

  function toggle() {
    if (!panel) return;
    if (open) {
      panel.hidePopover();
      return;
    }
    panel.showPopover();
    place();
    panel.querySelector<HTMLElement>('input')?.focus();
  }

  function toggled(event: ToggleEvent) {
    open = event.newState === 'open';
    // Closed from inside (Esc): the focus goes back to the button.
    if (!open && panel?.contains(document.activeElement)) button?.focus();
  }
</script>

<button
  class="tool"
  bind:this={button}
  aria-label={t('Volume')}
  title={t('Volume')}
  aria-haspopup="dialog"
  aria-expanded={open}
  onclick={toggle}
>
  <Icon name={icon} />
</button>
<div
  class="panel panel-surface"
  role="dialog"
  aria-label={t('Volume')}
  popover="auto"
  bind:this={panel}
  ontoggle={(event) => toggled(event as ToggleEvent)}
>
  <Volume />
</div>

<style>
  .tool {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: transparent;
    color: var(--jf-ink-70);
    cursor: pointer;
  }
  .tool:hover,
  .tool[aria-expanded='true'] {
    background: var(--jf-fill-hover);
    color: var(--jf-ink-90);
  }
  .tool:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  /* The Panel Material (app.css .panel-surface) draws its fill, edge and shadow. */
  .panel {
    position: fixed;
    inset: auto;
    width: 240px;
    margin: 0;
    padding: 4px var(--jf-space-s3) 4px 4px;
    border: 0;
    border-radius: var(--jf-radius-r-lg);
    color: var(--jf-ink-90);
  }
  .panel:popover-open {
    animation: jf-pop-in var(--jf-switching-popup) var(--jf-motion-ease-fluid);
  }
  :global(:root[data-motion='reduced']) .panel:popover-open {
    animation: jf-fade-in var(--jf-motion-dur-1) linear;
  }
</style>
