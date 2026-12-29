<script lang="ts">
  // Install from File…: picks a .jfpkg file and installs its plugin. In the headings of Settings › Sources
  // and Settings › Extensions (`small`) what came of it is a message; in the plugin guide, whose sheet
  // lies over the messages, it stands under the button.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { explain } from '../lib/state/sources.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import Icon from './Icon.svelte';

  let { small = false }: { small?: boolean } = $props();
  const app = useApp();
  let installing = $state(false);
  let outcome = $state<string | null>(null);
  let input: HTMLInputElement | undefined = $state();

  async function install(file: File) {
    installing = true;
    outcome = null;
    try {
      const plugin = await app.sources.install(file);
      outcome = t('Installed {name}', { name: plugin.name });
    } catch (error) {
      outcome = t('Could not install {file}: {reason}', { file: file.name, reason: await explain(error) });
    } finally {
      installing = false;
    }
    if (small && outcome) toast(outcome);
  }
</script>

<button class="pill" class:small class:quiet={!small} disabled={installing} onclick={() => input?.click()}>
  <Icon name="install" size={16} />{installing ? t('Installing…') : t('Install from File…')}
</button>
{#if !small}<p aria-live="polite">{outcome ?? ''}</p>{/if}
<input
  bind:this={input}
  type="file"
  accept=".jfpkg"
  aria-hidden="true"
  tabindex="-1"
  onchange={(event) => {
    const chosen = event.currentTarget;
    const file = chosen.files?.[0];
    chosen.value = '';
    if (file) void install(file);
  }}
/>

<style>
  input {
    display: none;
  }
  p {
    margin: 0;
    min-height: 1.45em;
    line-height: 1.45;
    color: var(--jf-ink-70);
  }
</style>
