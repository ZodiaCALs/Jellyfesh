<script lang="ts">
  // The devices an account is signed in on (docs/ui.md, "Accounts"): what each is, its Jellyfesh and when it was
  // used last, and what can be done with it. This browser comes first.
  import type { Snippet } from 'svelte';
  import { language, t } from '../lib/i18n/index.svelte';
  import { deviceIcon, deviceName, deviceUse, ownFirst } from '../lib/proAccount';
  import type { AccountDevice } from '../lib/state/pro.svelte';
  import Icon from './Icon.svelte';

  let { devices, label, action }: { devices: readonly AccountDevice[]; label: string; action: Snippet<[AccountDevice]> } = $props();
</script>

<ul class="devices" aria-label={label}>
  {#each ownFirst(devices) as device (device.id)}
    <li>
      <Icon name={deviceIcon(device.platform)} size={22} />
      <span class="about">
        <span class="name">{deviceName(device)}</span>
        {#if device.this_device}<span class="this">{t('This Device')}</span>{:else}<span class="use">{deviceUse(device, t, language())}</span>{/if}
      </span>
      {@render action(device)}
    </li>
  {/each}
</ul>

<style>
  .devices {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0 var(--jf-space-s4);
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-fill);
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--jf-space-s2) var(--jf-space-s3);
    min-height: 60px;
    padding: var(--jf-space-s2) 0;
  }
  li + li {
    border-top: 1px solid var(--jf-line-soft);
  }
  li > :global(svg) {
    flex: none;
    color: var(--jf-ink-70);
  }
  .about {
    display: flex;
    flex: 1 1 180px;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .use,
  .this {
    color: var(--jf-ink-70);
    font-size: calc(13px * var(--jf-text-scale, 1));
  }
  .this {
    color: var(--jf-accent-text);
    font-weight: 600;
  }
</style>
