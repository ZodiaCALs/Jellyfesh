<script lang="ts">
  // A choice from a list: a capsule as the buttons beside it, with a chevron (controls.css .select).
  // It is a native select, so the keyboard, typing to find and screen readers work as everywhere;
  // where the browser lets a page draw the list, it opens on the Panel Material as menus do.
  import type { Snippet } from 'svelte';
  import type { HTMLSelectAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';

  let { value = $bindable(), children, ...rest }: HTMLSelectAttributes & { children: Snippet } = $props();
</script>

<span class="select">
  <select {...rest} bind:value>{@render children()}</select>
  <Icon name="down" size={14} />
</span>
