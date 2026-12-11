<script lang="ts">
  // Radio's card at the top of For You (docs/ui.md, "Radio"; ADR-0035): on the For You page, and
  // on a phone's Home under its For You heading (`nested`). Start Radio, or Stop Radio while it
  // plays; with no liked song Radio can use, "Like a few songs, then start Radio." and no button.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let { nested = false }: { nested?: boolean } = $props();
  const app = useApp();
  const heading = $derived(nested ? 'h3' : 'h2');
  const headingClass = $derived(nested ? 'subsection' : 'section');
  const seeds = $derived.by(() => {
    void app.collections.revision;
    void app.library.revision;
    void app.sources.revision;
    void app.sourceLibraries.likes;
    return app.radio.seedCount();
  });
</script>

<section class="radio" aria-labelledby="radio-card-title">
  <span class="glyph"><Icon name="radio" size={24} /></span>
  <div class="text">
    <svelte:element this={heading} id="radio-card-title" class={headingClass}>{t('Radio')}</svelte:element>
    {#if app.radio.on}
      <p>{t('Playing from Radio')}</p>
    {:else if seeds > 0}
      <p>{t('Songs like your favourites, from your library and your sources.')}</p>
    {:else}
      <p>{t('Like a few songs, then start Radio.')}</p>
    {/if}
  </div>
  {#if app.radio.on}
    <button class="pill secondary" onclick={() => app.radio.stop()}>{t('Stop Radio')}</button>
  {:else if seeds > 0}
    <button class="pill primary" onclick={() => void app.radio.start()}>{t('Start Radio')}</button>
  {/if}
</section>

<style>
  .radio {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s4);
    margin: 0 0 var(--jf-space-s6);
    padding: var(--jf-space-s4);
    border-radius: var(--jf-radius-r-xl);
    background: var(--jf-fill);
  }
  .glyph {
    flex: none;
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill-hover);
    color: var(--jf-accent-text);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .text p {
    margin: var(--jf-space-s1) 0 0;
    color: var(--jf-ink-70);
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .section,
  .subsection {
    margin: 0;
  }
  /* As For You's other headings on a phone's Home: one step below its For You heading. */
  .subsection {
    font-size: calc(var(--jf-type-roles-now-playing-artist-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-now-playing-artist-line-height);
    font-weight: var(--jf-type-roles-now-playing-artist-weight);
    color: var(--jf-ink-90);
  }
  @media (max-width: 480px) {
    .radio {
      flex-wrap: wrap;
    }
    .radio > .pill {
      flex: 1 0 100%;
    }
  }
</style>
