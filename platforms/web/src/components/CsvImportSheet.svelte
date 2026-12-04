<script lang="ts">
  // The CSV import's sheet (docs/ui.md, "CSV playlists"): "Finding Songs… {done} of {total}" with
  // Cancel while the sources are searched (Cancel keeps what was found), then "{found} of {total}
  // songs found", the songs not found by title and artist, and Done, which opens the playlist when
  // one was made.
  import { useApp } from '../lib/app';
  import { csvImports, type CsvImportView } from '../lib/csv.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import Sheet from './Sheet.svelte';

  let { view }: { view: CsvImportView } = $props();
  const app = useApp();

  function done() {
    const id = view.playlist;
    csvImports.close();
    if (id !== null) app.nav.open({ view: 'playlist', id });
  }

  // The dialog closed. After Done the import is already closed (this sheet is going, and its dialog
  // reports closing as it goes), so there is nothing left to do. Closed any other way (Esc, the
  // close button, a click outside), it is Done once the result shows, and Cancel before: the
  // search stops, and the result, which keeps the songs found so far, opens in a new sheet. The
  // import's view goes either way, so no import is left behind a closed dialog.
  function closed() {
    const current = csvImports.view;
    if (current === null) return;
    if (current.finished) {
      done();
    } else {
      csvImports.cancel();
      csvImports.close();
    }
  }
</script>

<Sheet title={t('Import “{name}”', { name: view.name })} onclose={closed}>
  {#if !view.finished}
    <p class="line" aria-live="polite">{t('Finding Songs… {done} of {total}', { done: view.done, total: view.total })}</p>
    <progress max={Math.max(1, view.total)} value={view.done}></progress>
    <div class="actions">
      <button class="secondary" onclick={() => csvImports.cancel()}>{t('Cancel')}</button>
    </div>
  {:else}
    <p class="line">{t('{found} of {total} songs found', { found: view.found, total: view.total })}</p>
    {#if view.missing.length > 0}
      <h3 class="missing-title">{t('Not Found')}</h3>
      <ul class="missing">
        {#each view.missing as song, index (index)}
          <li><span class="title">{song.title}</span>{#if song.artist}<span class="artist">{song.artist}</span>{/if}</li>
        {/each}
      </ul>
    {/if}
    <div class="actions">
      <button class="primary" onclick={done}>{t('Done')}</button>
    </div>
  {/if}
</Sheet>

<style>
  .line {
    margin: 0 0 var(--jf-space-s4);
    color: var(--jf-ink-90);
  }
  progress {
    width: 100%;
    height: 4px;
    margin-bottom: var(--jf-space-s5);
    accent-color: var(--jf-accent);
  }
  .missing-title {
    margin: 0 0 var(--jf-space-s2);
    font-size: calc(14px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .missing {
    max-height: 40vh;
    margin: 0 0 var(--jf-space-s5);
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .missing li {
    display: flex;
    flex-direction: column;
    padding: var(--jf-space-s2) 0;
    border-bottom: 1px solid var(--jf-line-soft);
  }
  .artist {
    font-size: calc(13px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
  }
  button {
    min-height: 44px;
    padding: 0 var(--jf-space-s5);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  button:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .secondary {
    background: var(--jf-fill);
    color: var(--jf-ink-90);
  }
  .primary {
    background: var(--jf-accent);
    color: var(--jf-on-accent);
  }
</style>
