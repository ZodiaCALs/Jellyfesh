<script lang="ts">
  // Allow Unofficial Plugins' one warning (ADR-0033; docs/ui.md, "Steps that ask first"): what unofficial
  // plugins are, before the switch turns on for the first time. Settings › Sources and the plugin guide
  // show it.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import Sheet from './Sheet.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const app = useApp();

  async function allow() {
    await app.sources.host.setCommunitySwitch('accept');
    onclose();
  }
</script>

<Sheet title={t('Allow Unofficial Plugins?')} {onclose}>
  <p class="lead">{t('This turns on every unofficial plugin, those that come with Jellyfesh and any you install from a file.')}</p>
  <ul>
    <li>{t('They may break the terms of the service they connect to.')}</li>
    <li>{t('They may stop working at any time.')}</li>
    <li>{t('Use them for personal use only.')}</li>
    <li>{t('Downloading from them breaks the service’s terms. Download only songs your account can already play, and keep them for yourself.')}</li>
    <li>{t('Plugins you install from files are not made or checked by Jellyfesh.')}</li>
  </ul>
  <div class="sheet-actions">
    <button class="pill quiet" onclick={onclose}>{t('Cancel')}</button>
    <button class="pill primary" onclick={() => void allow()}>{t('I Understand, Allow')}</button>
  </div>
</Sheet>

<style>
  .lead {
    margin: 0 0 var(--jf-space-s3);
    line-height: 1.6;
  }
  ul {
    margin: 0 0 var(--jf-space-s4);
    padding-inline-start: 1.2em;
    line-height: 1.6;
    color: var(--jf-ink-70);
  }
</style>
