<script lang="ts">
  // The bar a page shows while new looks are tried (ADR-0046): "Trying a new look." with Undo and
  // Keep. Keep saves the trial, or opens the Pro sheet when it tries a Pro look while Pro is off (the
  // trial is kept once a code turns Pro on). Settings › Appearance keeps it at the top of the page
  // while it scrolls; Customize's sheet at its foot, in place of Save, so that the setting being changed
  // stays under the pointer as the bar comes.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { barNote } from '../lib/state/trial.svelte';

  let { onkept, onundone, inSheet = false }: { onkept?: () => void; onundone?: () => void; inSheet?: boolean } = $props();
  const app = useApp();
  const note = $derived(barNote(app.trial.snapshot));

  async function keep() {
    const outcome = await app.trial.keep();
    if (outcome.kind === 'save') onkept?.();
  }

  function undo() {
    app.trial.undo();
    onundone?.();
  }
</script>

{#if note}
  <div class="trial-bar" class:in-sheet={inSheet} role="region" aria-label={t('Trying a new look.')} data-role="trial-bar">
    <p class="words" aria-live="polite">
      <strong>{t('Trying a new look.')}</strong>
      <span class="note">{note === 'needs-pro' ? t('Keeping it needs Jellyfesh Pro.') : t('Keep it, or Undo to go back.')}</span>
    </p>
    <div class="actions">
      <button type="button" class="pill quiet" onclick={undo}>{t('Undo')}</button>
      <button type="button" class="pill primary" onclick={() => void keep()}>{t('Keep')}</button>
    </div>
  </div>
{/if}

<style>
  .trial-bar {
    position: sticky;
    /* Clear of the top bar, where the places are in it. */
    top: calc(var(--roof, 0px) + var(--jf-space-s2));
    z-index: 5;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    margin-bottom: var(--jf-space-s4);
    padding: var(--jf-space-s3) var(--jf-space-s4);
    border-radius: var(--jf-radius-r-xl);
    background: var(--jf-accent-soft);
    color: var(--jf-ink-90);
    box-shadow:
      inset 0 0 0 1px var(--jf-glass-edge),
      var(--jf-elevation-shadow-1);
  }
  .trial-bar.in-sheet {
    top: auto;
    bottom: 0;
    margin: var(--jf-space-s4) 0 0;
    background: linear-gradient(var(--jf-accent-soft), var(--jf-accent-soft)) var(--jf-cloud);
  }
  /* Nothing scrolls by between it and the sheet's edge. */
  .trial-bar.in-sheet::after {
    content: '';
    position: absolute;
    inset: 100% 0 calc(-1 * var(--jf-space-s6));
    background: var(--jf-cloud);
  }
  .words {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    min-width: 0;
  }
  .note {
    color: var(--jf-ink-70);
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .actions {
    display: flex;
    gap: var(--jf-space-s2);
    margin-left: auto;
  }
</style>
