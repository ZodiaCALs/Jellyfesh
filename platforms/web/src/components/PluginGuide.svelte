<script lang="ts">
  // Managing Plugins (ADR-0048; docs/ui.md, "Plugin Guide"): five short pages, each one thing in a sentence
  // or two with the thing itself under it, which is the control of Settings › Sources and Settings ›
  // Extensions and does the same. At the foot Skip, a dot for each page, Back and Continue (Done on the
  // last page); ← and → turn the pages. A sign-in or a warning opened here lies over the guide and comes
  // back to it. It opens once at the page's start, and with Plugin Guide… in Settings.
  import { tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { emphasised, GUIDE_PAGES, type GuidePage, guidePlugins, guideTitle, turned } from '../lib/pluginGuide';
  import { openSheets } from '../lib/state/openSheets.svelte';
  import AddSource from './AddSource.svelte';
  import AllowUnofficial from './AllowUnofficial.svelte';
  import Icon from './Icon.svelte';
  import InstallButton from './InstallButton.svelte';
  import Sheet from './Sheet.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const app = useApp();
  let at = $state(0);
  const page = $derived(GUIDE_PAGES[at]);
  const last = $derived(at === GUIDE_PAGES.length - 1);
  const place = $derived(t('Page {n} of {total}', { n: at + 1, total: GUIDE_PAGES.length }));
  const plugins = $derived(guidePlugins(app.sources.list));
  const ICONS: Record<GuidePage, string> = { what: 'puzzle', add: 'sources', unofficial: 'shield', manage: 'settings', file: 'install' };
  /** A sheet too narrow for the foot in one row has Skip, smaller, with the dots over Back and Continue. */
  const narrow = new MediaQuery('max-width: 520px');
  let onwards: HTMLButtonElement | undefined = $state();

  // Which plugins are official comes from their packages: read them (without running the plugins).
  $effect(() => {
    void app.sources.verifyAll();
  });

  async function turn(by: number) {
    at = turned(at, by);
    await tick();
    // The first page has no Back, the last no Skip, and a page takes its controls with it: a focus that
    // went with one of them goes on from Continue.
    if (!document.activeElement || document.activeElement === document.body) onwards?.focus();
  }

  function keys(event: KeyboardEvent) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    // A sign-in or a warning over the guide has its own keys.
    if (openSheets.count > 1) return;
    if (event.key === 'ArrowRight') void turn(1);
    else if (event.key === 'ArrowLeft') void turn(-1);
    else return;
    event.preventDefault();
  }

  async function setEnabled(id: string, on: boolean) {
    await app.sources.get(id)?.setEnabled(on);
  }
</script>

{#snippet words(text: string)}{#each emphasised(text) as piece, index (index)}{#if piece.strong}<strong>{piece.text}</strong>{:else}{piece.text}{/if}{/each}{/snippet}

<svelte:window onkeydown={keys} />

<Sheet title={t('Managing Plugins')} wide {onclose}>
  <div class="guide">
    {#key page}
      <div class="page">
        <header>
          <span class="picture" aria-hidden="true"><Icon name={ICONS[page]} size={28} /></span>
          <h3>{guideTitle(page)}</h3>
        </header>
        {#if page === 'what'}
          <p>{t('Jellyfesh plays the music in your folders. Plugins add the rest.')}</p>
          <ul class="kinds">
            <li>
              <Icon name="sources" size={22} />
              <span>{@render words(t('**Sources** play music from your own server or a service.'))}</span>
            </li>
            <li>
              <Icon name="puzzle" size={22} />
              <span>{@render words(t('**Extensions** add features, such as AI Lyrics and Customize.'))}</span>
            </li>
          </ul>
          <p>{t('A plugin can reach only the addresses it lists, and never your files.')}</p>
        {:else if page === 'add'}
          <p>{t('Choose a service, then sign in. You can add more later in Sources.')}</p>
          <AddSource bare />
        {:else if page === 'unofficial'}
          <p>
            {t('Some services have no official way in. Unofficial plugins connect without their permission, so they are off until you allow them.')}
          </p>
          <div class="control"><AllowUnofficial /></div>
        {:else if page === 'manage'}
          <p>{t('Turn a plugin off and its sign-in and settings stay. The plugins that come with Jellyfesh update with it.')}</p>
          <ul class="installed">
            {#each plugins as plugin (plugin.id)}
              <li>
                <Icon name={plugin.extension ? 'puzzle' : 'sources'} size={22} />
                <span class="name" id="guide-{plugin.id}">
                  {plugin.name}
                  <span class="badge" class:official={plugin.official}>{plugin.official ? t('Official') : t('Community · unofficial')}</span>
                </span>
                <input
                  class="switch"
                  type="checkbox"
                  role="switch"
                  checked={plugin.enabled && !plugin.communityOff}
                  disabled={plugin.communityOff}
                  aria-label={t('Enabled')}
                  aria-describedby="guide-{plugin.id}"
                  onchange={(event) => void setEnabled(plugin.id, event.currentTarget.checked)}
                />
              </li>
            {/each}
          </ul>
          <p>{t('To remove one, choose Uninstall… under it in Settings.')}</p>
        {:else}
          <p>{t('A plugin is one .jfpkg file. Install only plugins whose maker you trust: Jellyfesh doesn’t check unofficial ones.')}</p>
          <div><InstallButton /></div>
          <p>{t('You find all of this in Settings › Sources and Settings › Extensions.')}</p>
        {/if}
      </div>
    {/key}
    <footer>
      {#if !last}<button class="pill quiet skip" class:small={narrow.current} onclick={onclose}>{t('Skip')}</button>{/if}
      <span class="dots" role="img" aria-label={place}>
        {#each GUIDE_PAGES as name, index (name)}<span class="dot" class:on={index === at}></span>{/each}
      </span>
      <span class="sr-only" aria-live="polite">{place}. {guideTitle(page)}</span>
      <span class="turn">
        {#if at > 0}<button class="pill quiet" onclick={() => void turn(-1)}>{t('Back')}</button>{/if}
        <button class="pill primary" bind:this={onwards} onclick={() => (last ? onclose() : void turn(1))}>{last ? t('Done') : t('Continue')}</button>
      </span>
    </footer>
  </div>
</Sheet>

<style>
  .guide {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s5);
  }
  /* The same height on every page, so the buttons under it stay where they are; a page with more scrolls,
     and fades out above them. */
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s4);
    height: min(400px, calc(100dvh - 240px));
    margin: 0 calc(-1 * var(--jf-space-s2)) calc(-1 * var(--jf-space-s2));
    padding: 0 var(--jf-space-s2) var(--jf-space-s4);
    overflow-y: auto;
    mask-image: linear-gradient(to top, transparent, black var(--jf-space-s4));
    animation: jf-page-in var(--jf-switching-page-in) var(--jf-motion-ease-fluid);
  }
  :global(:root[data-motion='reduced']) .page {
    animation: jf-fade-in var(--jf-motion-dur-1) linear;
  }
  header {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--jf-space-s3);
    padding-top: var(--jf-space-s2);
    text-align: center;
  }
  .picture {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
  }
  h3 {
    margin: 0;
    font-size: calc(20px * var(--jf-text-scale, 1));
    font-weight: 700;
    text-wrap: balance;
    word-break: auto-phrase;
  }
  p {
    margin: 0;
    line-height: 1.5;
    color: var(--jf-ink-90);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .kinds {
    display: grid;
    gap: var(--jf-space-s3);
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s3);
  }
  li > :global(svg) {
    flex: none;
    color: var(--jf-accent-text);
  }
  .kinds li {
    line-height: 1.45;
  }
  .control {
    padding: var(--jf-space-s3) var(--jf-space-s4);
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-fill);
  }
  .installed li {
    min-height: 52px;
    padding: 6px 0;
  }
  .installed li + li {
    border-top: 1px solid var(--jf-line-soft);
  }
  .name {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px var(--jf-space-s2);
    min-width: 0;
    font-weight: 600;
  }
  .badge {
    padding: 2px 8px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill-press);
    color: var(--jf-ink-70);
    font-size: calc(12px * var(--jf-text-scale, 1));
    white-space: nowrap;
  }
  .badge.official {
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
  }
  /* Skip at the start, the dots in the middle, Back and Continue at the end. */
  footer {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: var(--jf-space-s3);
  }
  .skip {
    justify-self: start;
    white-space: nowrap;
  }
  .skip.small {
    min-width: 64px;
  }
  .dots {
    grid-column: 2;
    display: flex;
    gap: 6px;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-ink-30);
    transition: background-color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .dot.on {
    background: var(--jf-accent);
  }
  .turn {
    grid-column: 3;
    justify-self: end;
    display: flex;
    gap: var(--jf-space-s2);
  }
  @media (max-width: 520px) {
    .page {
      height: min(400px, calc(100dvh - 280px));
    }
    /* The last page has no Skip, and its foot is as high. */
    footer {
      grid-template-rows: minmax(var(--control-small), auto) auto;
    }
    .turn {
      grid-column: 1 / -1;
      justify-self: stretch;
    }
    .turn .pill {
      flex: 1;
    }
  }
</style>
