<script lang="ts">
  // A font setting (`"format": "font"`, plugin API 1.6; ADR-0039): Customize's Typeface. A button
  // shows the font in use, in that font; it opens a searchable list of the setting's presets, the
  // common font stacks and, where the browser can list them (Chrome and Edge on a computer, after
  // the person allows it), the fonts on this device. A font the device lacks says so: the system's
  // font stands in for it. The choice goes into the form as `name`.
  import { t } from '../lib/i18n/index.svelte';
  import {
    canListDeviceFonts,
    fontChoices,
    measureAvailable,
    queryInstalledFamilies,
    stackFor,
    titleOf,
    type FontChoice,
  } from '../lib/fonts';
  import tokens from '../../generated/tokens.css?raw';

  let {
    id,
    name,
    label,
    value,
    presets,
    describedby,
  }: {
    id: string;
    name: string;
    label: string;
    value: string;
    presets: { value: string; title: string }[];
    describedby?: string;
  } = $props();

  // The tokens' own stacks: the system's font ends every choice's list.
  const SYSTEM = /--jf-font-sans:\s*([^;]+);/.exec(tokens)?.[1]?.trim() ?? 'system-ui, sans-serif';
  const MONO = /--jf-font-mono:\s*([^;]+);/.exec(tokens)?.[1]?.trim() ?? 'ui-monospace, monospace';

  let chosen = $state('');
  $effect.pre(() => {
    chosen = value;
  });
  let open = $state(false);
  let query = $state('');
  let device = $state<string[]>([]);
  let deviceState = $state<'idle' | 'asking' | 'listed' | 'refused'>('idle');
  const canList = canListDeviceFonts();

  const choices = $derived(fontChoices(presets, device, query, SYSTEM, MONO));
  const current = $derived(
    fontChoices(presets, device, '', SYSTEM, MONO).find((c) => c.value === chosen) ?? {
      value: chosen,
      title: titleOf(chosen, presets),
      stack: stackFor(chosen, SYSTEM),
      kind: 'device' as const,
    },
  );

  // Whether a chosen family is on this device (presets always are): measured once per value.
  let canvas: CanvasRenderingContext2D | null = null;
  function available(choice: FontChoice): boolean {
    if (choice.kind === 'preset' || typeof document === 'undefined') return true;
    canvas ??= document.createElement('canvas').getContext('2d');
    if (!canvas) return true;
    const context = canvas;
    return measureAvailable(choice.value, (font) => {
      context.font = font;
      return context.measureText('Jellyfesh 0123 永').width;
    });
  }
  const missing = $derived(current.kind !== 'preset' && chosen !== '' && !available(current));

  async function listDevice() {
    deviceState = 'asking';
    try {
      device = await queryInstalledFamilies();
      deviceState = 'listed';
    } catch {
      deviceState = 'refused';
    }
  }

  function choose(choice: FontChoice) {
    chosen = choice.value;
    open = false;
    query = '';
  }

  const groups = $derived<[FontChoice['kind'], string | null][]>([
    ['preset', null],
    ['common', t('Common Fonts')],
    ['device', t('Fonts on This Device')],
  ]);
</script>

<input type="hidden" {name} value={chosen} />
<button
  {id}
  type="button"
  class="current"
  aria-expanded={open}
  aria-controls="{id}-list"
  aria-describedby={describedby}
  style="font-family: {current.stack}"
  onclick={() => (open = !open)}
>
  <span class="sr-only">{label}: </span>{current.title}
</button>
{#if missing}
  <p class="note">{t('{font} isn’t on this device, so Jellyfesh uses the system font.', { font: current.title })}</p>
{/if}
{#if open}
  <div class="picker">
    <input
      type="search"
      class="search"
      placeholder={t('Search Fonts')}
      aria-label={t('Search Fonts')}
      aria-controls="{id}-list"
      bind:value={query}
      autocomplete="off"
      spellcheck="false"
    />
    <div class="list" id="{id}-list" role="radiogroup" aria-label={label}>
      {#each groups as [kind, heading] (kind)}
        {@const shown = choices.filter((c) => c.kind === kind)}
        {#if shown.length}
          {#if heading}<p class="heading">{heading}</p>{/if}
          {#each shown as choice (choice.kind + choice.value)}
            <label class="choice" class:on={choice.value === chosen}>
              <input type="radio" name="{id}-choice" checked={choice.value === chosen} onchange={() => choose(choice)} />
              <span style="font-family: {choice.stack}">{choice.title}</span>
            </label>
          {/each}
        {/if}
      {/each}
      {#if choices.length === 0}
        <p class="empty">{t('No Fonts Found')}</p>
      {/if}
    </div>
    {#if deviceState !== 'listed'}
      {#if canList}
        <button type="button" class="device" disabled={deviceState === 'asking'} onclick={() => void listDevice()}>
          {t('Show Fonts on This Device…')}
        </button>
        {#if deviceState === 'refused'}
          <p class="note">{t('Jellyfesh Web can’t see the fonts on this device. Allow fonts in this site’s settings to list them.')}</p>
        {/if}
      {:else}
        <p class="note">{t('This browser can’t list the fonts on this device. Chrome and Edge on a computer can.')}</p>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .current {
    min-height: 44px;
    padding: 0 var(--jf-space-s3);
    border: 0;
    border-radius: var(--jf-radius-r-md);
    background: var(--jf-fill);
    color: var(--jf-ink-90);
    font-size: calc(16px * var(--jf-text-scale, 1));
    text-align: start;
    cursor: pointer;
  }
  .current:focus-visible,
  .choice:has(input:focus-visible),
  .device:focus-visible,
  .search:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s2);
    padding: var(--jf-space-s2);
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-cloud);
    box-shadow:
      inset 0 0 0 1px var(--jf-line-soft),
      var(--jf-elevation-shadow-1);
  }
  .search {
    min-height: 40px;
    padding: 0 var(--jf-space-s3);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill);
    color: var(--jf-ink-90);
    font: inherit;
  }
  .list {
    display: flex;
    flex-direction: column;
    max-height: 280px;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .heading {
    margin: var(--jf-space-s2) var(--jf-space-s2) var(--jf-space-s1);
    font-size: calc(12px * var(--jf-text-scale, 1));
    font-weight: 700;
    color: var(--jf-ink-70);
  }
  .choice {
    display: flex;
    align-items: center;
    min-height: 40px;
    padding: 0 var(--jf-space-s3);
    border-radius: var(--jf-radius-r-md);
    font-size: calc(16px * var(--jf-text-scale, 1));
    font-weight: 400;
    cursor: pointer;
  }
  .choice input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .choice:hover {
    background: var(--jf-fill);
  }
  .choice.on {
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
  }
  .device {
    align-self: flex-start;
    min-height: 36px;
    padding: 0 var(--jf-space-s4);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill);
    color: var(--jf-ink-90);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .note,
  .empty {
    margin: 0;
    font-size: calc(13px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .empty {
    padding: var(--jf-space-s3);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
