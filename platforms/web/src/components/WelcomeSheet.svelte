<script lang="ts">
  // The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): where Jellyfesh Web runs, what is
  // free, what Jellyfesh Pro adds and how it is unlocked here, privacy in short, and the Licence
  // Agreement, Privacy Policy and Terms of Sale on the website (links only: they are drafts until
  // final). It opens once when the page first opens, and from Settings › About › Welcome Guide….
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { address, codeCheck, proLines } from '../lib/welcome';
  import Sheet from './Sheet.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const app = useApp();
  const site = app.jf.website();
  const where = address(location.href);
  const lines = $derived(proLines(app.pro.snapshot));
  const check = $derived(codeCheck(app.pro.snapshot));
</script>

<Sheet title={t('Welcome to Jellyfesh')} {onclose}>
  <div class="guide">
    <p class="lede">{t('An elegant, lightweight music player.')}</p>

    <h3>Jellyfesh Web</h3>
    <p>{t('Jellyfesh Web runs in this browser: nothing is installed, and your library and settings are kept in this browser.')}</p>
    {#if where}<p class="path">{where}</p>{/if}

    <h3>{t('What’s Free')}</h3>
    <p>{t('Everything but Jellyfesh Pro: your library and sources, lyrics, Radio, downloads, the equalizer and every setting.')}</p>

    <h3>Jellyfesh Pro</h3>
    <p>{t('AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.')}</p>
    {#each lines as line (line)}
      <p>
        {#if line === 'preview'}{t('Pro features are free in this preview build.')}
        {:else if line === 'code'}{t('Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…')}
        {:else if line === 'store'}{t('Buy it in Settings › Extensions › Jellyfesh Pro.')}
        {:else}{t('App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code.')}{/if}
      </p>
    {/each}

    <h3>{t('Privacy')}</h3>
    <p>{t('No account, no analytics, no tracking: your library, settings and sign-ins stay on this device.')}</p>
    {#if check === 'server'}
      <p>{t('If you enter a Jellyfesh Pro code, this device signs in with the Jellyfesh Pro server, which keeps its details and your IP address to enforce the code’s device limit. Without a code, nothing is downloaded.')}</p>
    {:else}
      <p>{t('A Pro code is checked against a public list on GitHub. The check sends no code and nothing that identifies you; without a code, nothing is downloaded.')}</p>
    {/if}

    {#if site}
      <p class="links">
        <a href="{site}legal/eula.html" target="_blank" rel="noopener">{t('Licence Agreement')}</a>
        <a href="{site}legal/privacy.html" target="_blank" rel="noopener">{t('Privacy Policy')}</a>
        <a href="{site}legal/terms-of-sale.html" target="_blank" rel="noopener">{t('Terms of Sale')}</a>
      </p>
    {/if}
    <div class="actions">
      <button class="primary" onclick={onclose}>{t('Continue')}</button>
    </div>
  </div>
</Sheet>

<style>
  .guide p {
    margin: 0 0 var(--jf-space-s2);
    color: var(--jf-ink-90);
  }
  .guide .lede {
    margin-bottom: var(--jf-space-s4);
    color: var(--jf-ink-70);
  }
  h3 {
    margin: var(--jf-space-s4) 0 var(--jf-space-s1);
    font-size: calc(15px * var(--jf-text-scale, 1));
    font-weight: 600;
    color: var(--jf-ink-90);
  }
  .guide .path {
    font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
    font-size: calc(13px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s4);
    margin: var(--jf-space-s5) 0 0;
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .links a {
    color: var(--jf-accent-text);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--jf-space-s5);
  }
  .primary {
    min-height: 44px;
    padding: 0 var(--jf-space-s5);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-accent);
    color: var(--jf-on-accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .primary:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
</style>
