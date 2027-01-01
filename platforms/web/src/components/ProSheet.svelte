<script lang="ts">
  // The Pro sheet (docs/ui.md "AI Lyrics, Customize and Pro"): opens from any Pro action while
  // Pro is inactive. Jellyfesh Web is sold in no store, so it offers Sign In… (ADR-0057), Enter Code…
  // and Not Now, then the Licence Agreement and the Privacy Policy where the build knows the website.
  // While Pro is paused until this browser signs in with its code (ADR-0054), it says so first and offers
  // that; so it says how the Pro of an account stands.
  import { useApp } from '../lib/app';
  import { language, t } from '../lib/i18n/index.svelte';
  import { canSignIn } from '../lib/proAccount';
  import { codeText, statusText } from '../lib/state/pro.svelte';
  import Sheet from './Sheet.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const app = useApp();
  const site = app.jf.website();
  const medium = (ms: number) => new Intl.DateTimeFormat(language(), { dateStyle: 'medium' }).format(new Date(ms));
  const paused = $derived(app.pro.snapshot.sign_in?.needed ? codeText(app.pro.snapshot, t, medium) : null);
  const signsIn = $derived(canSignIn(app.pro.snapshot));
</script>

<Sheet title={t('Jellyfesh Pro')} {onclose}>
  <p class="lede">{t('AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.')}</p>
  {#if paused}
    <div class="paused">
      <p>{paused}</p>
      <button
        class="pill primary"
        onclick={() => {
          app.pro.sheet = false;
          app.pro.openSignIn();
        }}>{t('Sign In This Device…')}</button
      >
    </div>
  {/if}
  {#if app.pro.snapshot.account}<p class="standing">{statusText(app.pro.snapshot, t, medium)}</p>{/if}
  <div class="sheet-actions">
    <button class="pill quiet" onclick={onclose}>{t('Not Now')}</button>
    <button
      class="pill {paused || signsIn ? 'quiet' : 'primary'}"
      onclick={() => {
        app.pro.sheet = false;
        app.pro.codeSheet = true;
      }}>{t('Enter Code…')}</button
    >
    {#if signsIn}
      <button
        class="pill {paused ? 'quiet' : 'primary'}"
        onclick={() => {
          app.pro.sheet = false;
          app.pro.accountSheet = true;
        }}>{t('Sign In…')}</button
      >
    {/if}
  </div>
  {#if site}
    <p class="links">
      <a href="{site}legal/eula.html" target="_blank" rel="noopener">{t('Licence Agreement')}</a>
      <a href="{site}legal/privacy.html" target="_blank" rel="noopener">{t('Privacy Policy')}</a>
    </p>
  {/if}
</Sheet>

<style>
  .lede {
    margin: 0;
    color: var(--jf-ink-90);
  }
  .paused {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--jf-space-s3);
    margin-top: var(--jf-space-s4);
    padding: var(--jf-space-s4);
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-fill);
  }
  .paused p,
  .standing {
    margin: 0;
    line-height: 1.5;
  }
  .standing {
    margin-top: var(--jf-space-s4);
  }
  .links {
    display: flex;
    gap: var(--jf-space-s4);
    margin: var(--jf-space-s5) 0 0;
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .links a {
    color: var(--jf-accent-text);
  }
</style>
