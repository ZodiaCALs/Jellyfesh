<script lang="ts">
  // The switch Allow Unofficial Plugins (ADR-0033), whose one warning comes first while it is due; off is
  // at once. In Settings › Sources and in the plugin guide.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import UnofficialWarning from './UnofficialWarning.svelte';

  const app = useApp();
  let warning = $state(false);

  async function change(input: HTMLInputElement) {
    const on = input.checked;
    if (on && app.sources.communityWarning) {
      input.checked = false;
      warning = true;
      return;
    }
    await app.sources.host.setCommunitySwitch(on ? 'on' : 'off');
  }
</script>

<label>
  <span>{t('Allow Unofficial Plugins')}</span>
  <input
    class="switch"
    type="checkbox"
    role="switch"
    checked={app.sources.allowCommunity}
    onchange={(event) => void change(event.currentTarget)}
  />
</label>

{#if warning}<UnofficialWarning onclose={() => (warning = false)} />{/if}

<style>
  label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    font-weight: 600;
  }
</style>
