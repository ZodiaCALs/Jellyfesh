<script lang="ts">
  // Where one searches (controls.css .search-field): a capsule with a magnifying glass, the words, and
  // Clear while there are any. The page around it says what Enter does.
  import type { HTMLInputAttributes } from 'svelte/elements';
  import { t } from '../lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let {
    value,
    label,
    large = false,
    input = $bindable(),
    oninput,
    ...rest
  }: Omit<HTMLInputAttributes, 'oninput'> & {
    value: string;
    label: string;
    /** 48 px high, as the Search page's own. */
    large?: boolean;
    /** The field itself, to focus. */
    input?: HTMLInputElement;
    oninput: (text: string) => void;
  } = $props();

  function clear() {
    oninput('');
    input?.focus();
  }
</script>

<div class="search-field" class:large>
  <Icon name="search" size={large ? 20 : 18} />
  <input
    {...rest}
    bind:this={input}
    type="search"
    {value}
    aria-label={label}
    autocomplete="off"
    spellcheck="false"
    enterkeyhint="search"
    oninput={(event) => oninput(event.currentTarget.value)}
  />
  {#if value}
    <button type="button" class="icon-button in-row" aria-label={t('Clear')} title={t('Clear')} onclick={clear}><Icon name="close" /></button>
  {/if}
</div>
