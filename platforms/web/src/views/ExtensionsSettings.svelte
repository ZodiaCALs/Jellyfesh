<script lang="ts">
  // Settings › Extensions (docs/ui.md; ADR-0019, ADR-0020, ADR-0021, ADR-0030, ADR-0032): Jellyfesh
  // Pro, then the extensions installed (AI Lyrics, AI Sorting, Customize and others), each as the
  // sources are, with Install from File… in the heading. Jellyfesh Web is sold in no store: Pro
  // comes from a code checked against the owner's list, or signed in with the Pro server when the
  // build has one (ADR-0043), or from a Pro Preview build. The group says what entering a code sends.
  import ConfirmSheet from '../components/ConfirmSheet.svelte';
  import { useApp } from '../lib/app';
  import { language, t } from '../lib/i18n/index.svelte';
  import { canCheckAgain, expiryText, sentText, statusText } from '../lib/state/pro.svelte';
  import SourcesSettings from './SourcesSettings.svelte';

  const app = useApp();
  const pro = app.pro;
  const site = app.jf.website();
  let removing = $state(false);
  const medium = (ms: number) => new Intl.DateTimeFormat(language(), { dateStyle: 'medium' }).format(new Date(ms));
  const status = $derived(statusText(pro.snapshot, t, medium));
  const expiry = $derived(expiryText(pro.snapshot, t, medium));
  const sent = $derived(sentText(pro.snapshot, t));
  const checkAgain = $derived(canCheckAgain(pro.snapshot));
  const checking = $derived(pro.snapshot.code?.state === 'Checking');
</script>

<section class="group" aria-labelledby="g-pro">
  <h2 id="g-pro" class="section">{t('Jellyfesh Pro')}</h2>
  <div class="card">
    <p class="status" aria-live="polite">{status}</p>
    {#if expiry}<p class="expiry">{expiry}</p>{/if}
    {#if !pro.snapshot.active || checkAgain || pro.snapshot.code}
      <div class="actions">
        {#if !pro.snapshot.active}
          <button class="primary" onclick={() => (pro.codeSheet = true)}>{t('Enter Code…')}</button>
        {/if}
        {#if checkAgain}
          <button class="secondary" disabled={checking} onclick={() => void pro.checkAgain()}>{checking ? t('Checking…') : t('Check Again')}</button>
        {/if}
        {#if pro.snapshot.code}
          <button class="secondary danger" onclick={() => (removing = true)}>{t('Remove Code…')}</button>
        {/if}
      </div>
    {/if}
    {#if sent}<p class="sent">{sent}</p>{/if}
    {#if site}
      <p class="links">
        <a href="{site}legal/eula.html" target="_blank" rel="noopener">{t('Licence Agreement')}</a>
        <a href="{site}legal/privacy.html" target="_blank" rel="noopener">{t('Privacy Policy')}</a>
        <a href="{site}legal/terms-of-sale.html" target="_blank" rel="noopener">{t('Terms of Sale')}</a>
      </p>
    {/if}
  </div>
</section>

<SourcesSettings extensions />

{#if app.aiLyrics.consents.length > 0}
  <section class="group" aria-labelledby="g-sending">
    <h2 id="g-sending" class="section">{t('Sending Audio')}</h2>
    <ul class="consents">
      {#each app.aiLyrics.consents as consent (consent.plugin + consent.origin)}
        <li>
          <span>{consent.origin}</span>
          <button class="secondary" onclick={() => app.aiLyrics.revoke(consent)}>{t('Stop Allowing')}</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if removing}
  <ConfirmSheet
    title={t('Remove the Code?')}
    message={t('Pro features stop until you enter a code or buy Jellyfesh Pro.')}
    action={t('Remove Code')}
    onconfirm={() => {
      void pro.removeCode();
      removing = false;
    }}
    oncancel={() => (removing = false)}
  />
{/if}

<style>
  .group {
    margin-bottom: var(--jf-space-s5);
    padding: var(--jf-space-s5) var(--jf-space-s6) var(--jf-space-s4);
    border-radius: var(--jf-radius-r-2xl);
    background: var(--jf-tint-mist);
    box-shadow:
      inset 0 0 0 1px var(--jf-glass-edge),
      var(--jf-elevation-shadow-1);
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s3);
  }
  .status,
  .expiry,
  .sent,
  .links {
    margin: 0;
  }
  .expiry,
  .sent {
    color: var(--jf-ink-70, var(--jf-ink-90));
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s2);
  }
  .primary,
  .secondary {
    min-height: 40px;
    padding: 0 var(--jf-space-s4);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .primary {
    background: var(--jf-accent);
    color: var(--jf-on-accent);
  }
  .secondary {
    background: var(--jf-fill);
    color: var(--jf-ink-90);
  }
  .secondary:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .secondary.danger {
    color: var(--jf-danger, var(--jf-ink-90));
  }
  .primary:focus-visible,
  .secondary:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s4);
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .links a {
    color: var(--jf-accent-text);
  }
  .consents {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .consents li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    overflow-wrap: anywhere;
  }
</style>
