<script lang="ts" generics="S extends string">
  // A list's sort order and direction (docs/ui.md: the Albums and Songs sort menus).
  import { t } from '../lib/i18n/index.svelte';
  import Icon from './Icon.svelte';
  import Select from './Select.svelte';

  let {
    options,
    sort = $bindable(),
    descending = $bindable(),
  }: { options: [S, string][]; sort: S; descending: boolean } = $props();
  const id = `sort-${Math.random().toString(36).slice(2, 8)}`;
</script>

<div class="sort">
  <label for={id}>{t('Sort')}</label>
  <Select {id} bind:value={sort}>
    {#each options as [value, label] (value)}
      <option {value}>{label}</option>
    {/each}
  </Select>
  <button class="chip" aria-pressed={descending} title={t('Descending')} onclick={() => (descending = !descending)}>
    <Icon name="sort" />{t('Descending')}
  </button>
</div>

<style>
  .sort {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s2);
    font-size: calc(14px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
</style>
