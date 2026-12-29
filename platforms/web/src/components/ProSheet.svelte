<script lang="ts">
  // The Pro sheet (docs/ui.md "AI Lyrics, Customize and Pro"): opens from any Pro action while
  // Pro is inactive. Jellyfesh Web is sold in no store, so it offers Enter Code… and Not Now, then
  // the Licence Agreement and the Privacy Policy where the build knows the website.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import Sheet from './Sheet.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const app = useApp();
  const site = app.jf.website();
</script>

<Sheet title={t('Jellyfesh Pro')} {onclose}>
  <p class="lede">{t('AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.')}</p>
  <div class="sheet-actions">
    <button class="pill quiet" onclick={onclose}>{t('Not Now')}</button>
    <button
      class="pill primary"
      onclick={() => {
        app.pro.sheet = false;
        app.pro.codeSheet = true;
      }}>{t('Enter Code…')}</button
    >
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
