<script lang="ts">
  // How the lyrics look and light (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"), row by row:
  // in Now Playing's menu (`menu`), where every change is kept as it is made and a weight or a colour asks for
  // Jellyfesh Pro, and in Settings › Appearance › Lyrics, where they are looks to try (`change` says which).
  import { useApp } from '../lib/app';
  import type { LyricsColour, LyricsWeightChoice, WebSettings } from '../lib/core/types';
  import { pt, t } from '../lib/i18n/index.svelte';
  import FontPicker from './FontPicker.svelte';
  import Icon from './Icon.svelte';
  import LineSlider from './LineSlider.svelte';
  import Segmented from './Segmented.svelte';
  import Select from './Select.svelte';

  let { change, menu = false }: { change: (change: (draft: WebSettings) => void) => void; menu?: boolean } = $props();

  const app = useApp();
  const s = $derived(app.settings.value);
  const pro = $derived(app.pro.active);
  /** Ids of its own in each place: both can be in the page. */
  const own = $derived(menu ? 'look' : 'lyrics');

  const percent = $derived(Math.round(s.lyrics_scale * 100));
  const fonts = $derived([
    { value: '', title: t('Same as the App'), stack: 'var(--jf-font-sans)' },
    { value: 'system', title: t('System') },
    { value: 'rounded', title: t('Rounded') },
    { value: 'serif', title: t('Serif') },
    { value: 'mono', title: t('Monospaced') },
  ]);
  const weights = $derived<[LyricsWeightChoice, string][]>([
    ['regular', t('Regular')],
    ['medium', pt('weight', 'Medium')],
    ['semibold', t('Semibold')],
    ['bold', t('Bold')],
    ['heavy', t('Heavy')],
  ]);
  /** The one drawn, also where the person chose none (an appearance plugin's, or Bold). */
  const weight = $derived(app.look.value.lyrics_weight.toLowerCase() as LyricsWeightChoice);

  const COLOURS = [0xffffff, 0xff5a5f, 0xff9f0a, 0xffd60a, 0x30d158, 0x64d2ff, 0x5e9eff, 0xbf5af2];
  const names = $derived([t('White'), t('Coral'), t('Orange'), t('Yellow'), t('Green'), t('Sky Blue'), t('Blue'), t('Purple')]);
  const css = (rgb: number) => `#${rgb.toString(16).padStart(6, '0')}`;
  const colour = $derived.by((): LyricsColour => {
    const drawn = app.look.value.lyrics_highlight;
    return drawn === 'Artwork' ? { kind: 'artwork' } : drawn === 'Accent' ? { kind: 'accent' } : { kind: 'custom', rgb: drawn.Custom };
  });
  const same = (a: LyricsColour, b: LyricsColour) => a.kind === b.kind && (a.kind !== 'custom' || b.kind !== 'custom' || a.rgb === b.rgb);
  const swatches = $derived<{ colour: LyricsColour; name: string; fill: string }[]>([
    { colour: { kind: 'artwork' }, name: t('Artwork'), fill: 'linear-gradient(135deg, var(--jf-aurora-1), var(--jf-aurora-2))' },
    { colour: { kind: 'accent' }, name: t('Accent Colour'), fill: 'var(--jf-accent)' },
    ...COLOURS.map((rgb, index) => ({ colour: { kind: 'custom', rgb } as LyricsColour, name: names[index], fill: css(rgb) })),
  ]);
  /** A colour that is none of them. */
  const other = $derived(colour.kind === 'custom' && !COLOURS.includes(colour.rgb) ? colour.rgb : null);

  /** Counts the choices that were asked for and not made: their controls show again what is drawn. */
  let refused = $state(0);
  /** A weight or a colour: Jellyfesh Pro's. In the menu, where nothing is tried, it is asked for first. */
  function proLook(make: (draft: WebSettings) => void) {
    if (!menu || pro) {
      change(make);
      return;
    }
    app.pro.sheet = true;
    refused += 1;
  }

  /** The lyrics of the song playing have times for their lines only. */
  const linesOnly = $derived(app.player.lyrics.status === 'ready' && app.player.lyrics.timing === 'line');

  const checked = (event: Event) => (event.currentTarget as HTMLInputElement).checked;
</script>

{#snippet badge()}{#if !pro}<span class="pro-badge" aria-label="Jellyfesh Pro">Pro</span>{/if}{/snippet}

{#snippet toggle(label: string, help: string | null, on: boolean, set: (draft: WebSettings, on: boolean) => void, inner = false)}
  <label class="row" class:inner>
    <span class="text">
      <span class="label">{label}</span>
      {#if help}<span class="help">{help}</span>{/if}
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      checked={on}
      onchange={(event) => {
        const to = checked(event);
        change((draft) => set(draft, to));
      }}
    />
  </label>
{/snippet}

<div class="rows" class:menu>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="row size" ondblclick={() => change((draft) => (draft.lyrics_scale = 1))}>
    <label class="text" for="{own}-size"><span class="label">{t('Lyrics Size')}</span></label>
    <output for="{own}-size">{percent} %</output>
    <span class="slider">
      <span class="small" aria-hidden="true">A</span>
      <LineSlider
        id="{own}-size"
        value={percent}
        min={60}
        max={200}
        step={5}
        plain
        valuetext="{percent} %"
        oninput={(value) => change((draft) => (draft.lyrics_scale = value / 100))}
      />
      <span class="large" aria-hidden="true">A</span>
    </span>
  </div>

  <div class="row font brief">
    <label class="text" for="{own}-font"><span class="label">{t('Font')}</span></label>
    <FontPicker
      id="{own}-font"
      name="{own}-font"
      label={t('Font')}
      value={s.lyrics_font ?? ''}
      presets={fonts}
      onchoose={(font) => change((draft) => (draft.lyrics_font = font || null))}
    />
  </div>

  <div class="row brief">
    <label class="text" for="{own}-weight"><span class="label">{t('Weight')}{@render badge()}</span></label>
    {#key refused}
      <Select
        id="{own}-weight"
        value={weight}
        onchange={(event) => {
          const chosen = (event.currentTarget as HTMLSelectElement).value as LyricsWeightChoice;
          proLook((draft) => (draft.lyrics_weight = chosen));
        }}
      >
        {#each weights as [value, name] (value)}<option {value}>{name}</option>{/each}
      </Select>
    {/key}
  </div>

  <div class="row stacked">
    <span class="text"><span class="label" id="{own}-colour">{t('Colour')}{@render badge()}</span></span>
    {#key refused}
    <div class="swatches" role="radiogroup" aria-labelledby="{own}-colour">
      {#each swatches as swatch (swatch.name)}
        <label class="swatch" style:--fill={swatch.fill} title={swatch.name}>
          <input
            type="radio"
            name="{own}-colour"
            aria-label={swatch.name}
            checked={same(swatch.colour, colour)}
            onchange={() => proLook((draft) => (draft.lyrics_colour = swatch.colour))}
          />
          <span class="dot" aria-hidden="true"><Icon name="check" size={16} /></span>
        </label>
      {/each}
      <label class="swatch any" class:on={other !== null} style:--fill={other === null ? undefined : css(other)} title={t('Custom Colour…')}>
        <input
          type="color"
          aria-label={t('Custom Colour…')}
          value={css(colour.kind === 'custom' ? colour.rgb : 0xffffff)}
          onclick={(event) => {
            // Its own window does not open for what is not to be had.
            if (!menu || pro) return;
            event.preventDefault();
            proLook(() => undefined);
          }}
          oninput={(event) => {
            const rgb = Number.parseInt((event.currentTarget as HTMLInputElement).value.slice(1), 16);
            proLook((draft) => (draft.lyrics_colour = { kind: 'custom', rgb }));
          }}
        />
        <span class="dot" aria-hidden="true">{#if other !== null}<Icon name="check" size={16} />{:else}<Icon name="plus" size={16} />{/if}</span>
      </label>
    </div>
    {/key}
  </div>

  {@render toggle(
    t('Word by Word'),
    t('Words light as they are sung, when the lyrics have their times.'),
    s.word_by_word,
    (draft, on) => (draft.word_by_word = on),
  )}
  {#if s.word_by_word}
    {@render toggle(t('Words Rise'), null, s.word_rise, (draft, on) => (draft.word_rise = on), true)}
    {@render toggle(t('Long Notes Grow'), null, s.word_grow, (draft, on) => (draft.word_grow = on), true)}
    {#if menu && linesOnly && !s.word_estimate}
      <p class="note inner">{t('This song’s lyrics have times for lines only.')}</p>
    {/if}
    {@render toggle(
      t('Estimate the Words'),
      t('For lyrics with times for lines only. The words may not match the singing.'),
      s.word_estimate,
      (draft, on) => (draft.word_estimate = on),
      true,
    )}
  {/if}

  <div class="row brief">
    <span class="text"><span class="label" id="{own}-align">{t('Lyrics Alignment')}</span></span>
    <Segmented
      name="{own}-align"
      labelledby="{own}-align"
      options={[
        ['start', t('Start')],
        ['center', t('Centre')],
      ]}
      value={s.lyrics_align}
      onchange={(align) => change((draft) => (draft.lyrics_align = align))}
    />
  </div>
  {@render toggle(
    t('Show Translations'),
    menu ? null : t('A line in another language under each lyric line, when the lyrics have one.'),
    s.show_translation,
    (draft, on) => (draft.show_translation = on),
  )}
  {@render toggle(
    t('Show Romanization'),
    menu ? null : t('How each line reads in Latin letters, when the lyrics have it.'),
    s.show_romanization,
    (draft, on) => (draft.show_romanization = on),
  )}
  {@render toggle(
    t('Gradual Change'),
    menu ? null : t('Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom.'),
    s.lyrics_gradual,
    (draft, on) => (draft.lyrics_gradual = on),
  )}
</div>

<style>
  /* Rows as Settings' (views/Settings.svelte); in the menu they stand closer, and their words are smaller. */
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    min-height: 60px;
    padding: var(--jf-space-s3) 0;
  }
  .row + :is(.row, .note) {
    border-top: 1px solid var(--jf-line-soft);
  }
  .row.inner,
  .note.inner {
    padding-inline-start: var(--jf-space-s5);
  }
  .row + .inner {
    border-top: 0;
  }
  .row.inner {
    min-height: 44px;
    padding-block: var(--jf-space-s2);
  }
  .text {
    display: flex;
    flex: 1 1 220px;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  /* A few words and a small control: side by side on a phone, too. */
  .brief .text {
    flex-basis: 96px;
  }
  .label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--jf-space-s2);
    font-size: calc(15px * var(--jf-text-scale, 1));
    font-weight: 600;
  }
  .inner .label {
    font-weight: 500;
  }
  .help,
  .note {
    color: var(--jf-ink-70);
    font-size: calc(13px * var(--jf-text-scale, 1));
    line-height: 1.45;
  }
  .note {
    margin: 0;
    padding-block: var(--jf-space-s1);
  }
  .pro-badge {
    padding: 1px 7px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
    font-size: calc(11px * var(--jf-text-scale, 1));
    font-weight: 700;
  }
  .size .slider {
    display: flex;
    flex: 1 1 260px;
    align-items: center;
    gap: var(--jf-space-s3);
  }
  .size .text {
    flex: 1 1 160px;
  }
  .size output {
    order: 1;
    min-width: 4ch;
    color: var(--jf-ink-70);
    font-size: calc(13px * var(--jf-text-scale, 1));
    font-variant-numeric: tabular-nums;
    text-align: end;
  }
  .small,
  .large {
    color: var(--jf-ink-70);
    font-size: 13px;
    font-weight: 600;
    line-height: 1;
  }
  .large {
    font-size: 21px;
  }
  .font > :global(.picker),
  .font > :global(.note) {
    flex: 1 0 100%;
  }
  .row.stacked {
    flex-direction: column;
    align-items: stretch;
  }
  .row.stacked .text {
    flex: none;
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .swatch {
    position: relative;
    display: grid;
    width: 32px;
    height: 32px;
    border-radius: var(--jf-radius-r-full);
    cursor: pointer;
  }
  .swatch input {
    position: absolute;
    inset: 0;
    z-index: 1;
    width: 100%;
    height: 100%;
    margin: 0;
    padding: 0;
    border: 0;
    opacity: 0;
    cursor: pointer;
  }
  .dot {
    display: grid;
    place-items: center;
    border-radius: inherit;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--jf-line);
    /* Its tick, over colours of any lightness. */
    color: #fff;
    transition: scale var(--mv-hover);
  }
  .dot > :global(svg) {
    opacity: 0;
    filter: drop-shadow(0 0 1px rgb(0 0 0 / 0.8));
    transition: opacity var(--mv-swap);
  }
  .any .dot {
    background: var(--fill, conic-gradient(#ff5a5f, #ffd60a, #30d158, #64d2ff, #bf5af2, #ff5a5f));
  }
  .swatch:has(input:checked) .dot > :global(svg),
  .any .dot > :global(svg) {
    opacity: 1;
  }
  .swatch:is(:has(input:checked), .on) .dot {
    box-shadow:
      inset 0 0 0 1px var(--jf-line),
      0 0 0 2px var(--jf-cloud),
      0 0 0 4px var(--jf-accent-text);
  }
  .swatch:has(input:focus-visible) .dot {
    box-shadow: var(--jf-elevation-focus);
  }
  .swatch:active .dot {
    scale: var(--mv-press);
  }

  /* On a phone the size stands beside its name, as in the menu. */
  @media (max-width: 760px) {
    .size .text {
      flex: 1 1 0;
    }
    .size output {
      order: 0;
    }
    .size .slider {
      flex: 1 0 100%;
    }
  }

  /* In the menu, 320 px wide. */
  .menu .row {
    min-height: 44px;
    padding-block: var(--jf-space-s2);
  }
  .menu .text {
    flex: 1 1 0;
  }
  .menu .size .text {
    flex: 1 1 0;
  }
  .menu .size output {
    order: 0;
  }
  .menu .size .slider {
    flex: 1 0 100%;
  }
  .menu .label {
    font-size: calc(13px * var(--jf-text-scale, 1));
  }
  .menu :is(.help, .note) {
    font-size: calc(12px * var(--jf-text-scale, 1));
    line-height: 1.4;
  }
  .menu .inner {
    min-height: 36px;
    padding-inline-start: var(--jf-space-s4);
  }
  .menu .swatches {
    gap: 8px 10px;
  }
  .menu .swatch {
    width: 28px;
    height: 28px;
  }
  @media (pointer: coarse) {
    .swatch,
    .menu .swatch {
      width: 36px;
      height: 36px;
    }
  }
</style>
