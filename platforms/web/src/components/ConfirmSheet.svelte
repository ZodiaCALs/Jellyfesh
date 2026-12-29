<script lang="ts">
  // "Remove Folder…", "Uninstall…" and the like ask first (docs/ui.md, "Steps that ask first"):
  // what happens, then Cancel and the action.
  import { t } from '../lib/i18n/index.svelte';
  import Sheet from './Sheet.svelte';

  let {
    title,
    message,
    action,
    destructive = true,
    other = null,
    onconfirm,
    oncancel,
  }: {
    title: string;
    message: string;
    action: string;
    destructive?: boolean;
    /** A second action, before the main one (Export Playlist…'s M3U8 beside CSV). */
    other?: { label: string; run: () => void } | null;
    onconfirm: () => void;
    oncancel: () => void;
  } = $props();
</script>

<Sheet {title} onclose={oncancel}>
  <p class="message">{message}</p>
  <div class="sheet-actions">
    <button class="pill quiet" onclick={oncancel}>{t('Cancel')}</button>
    {#if other}<button class="pill quiet" onclick={other.run}>{other.label}</button>{/if}
    <button class="pill {destructive ? 'quiet danger' : 'primary'}" onclick={onconfirm}>{action}</button>
  </div>
</Sheet>

<style>
  .message {
    margin: 0;
    color: var(--jf-ink-70);
    line-height: 1.5;
  }
</style>
