<script lang="ts">
  // Download's sheet, "Download “{title}”" (docs/ui.md, "Download"; ADR-0041 §4), before a song is
  // saved: the Folder (the chosen one or the browser's downloads, with Change… and Use Browser
  // Downloads where the browser can save into a folder), What to Include (Add Missing Tags and the
  // tags it adds, greyed while it is off, then Save .lrc Files and Save Cover Image), the File Names
  // preview, Use These Settings Next Time and Don't Ask Again, then Cancel and Download. It starts
  // from Settings › Downloads; the choices go with this song only unless the person keeps them. The
  // rules are lib/downloads/sheet.ts's. Download asks for the folder's permission first, in its own
  // click, as Download did before the sheet (ADR-0034 §4).
  import { useApp } from '../lib/app';
  import { downloadSong } from '../lib/download';
  import type { Folder } from '../lib/downloads/folder.svelte';
  import { TAGS } from '../lib/downloads/names';
  import {
    type DownloadChoices,
    type FolderChoice,
    folderName,
    keptFolder,
    keptSettings,
    settingsFor,
    tagsApply,
    useNextTime,
  } from '../lib/downloads/sheet';
  import { t } from '../lib/i18n/index.svelte';
  import type { Downloading } from '../lib/state/sheets.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import Sheet from './Sheet.svelte';

  let { asking, onclose }: { asking: Downloading; onclose: () => void } = $props();
  const app = useApp();
  const folders = app.downloads;
  // The sheet is made for one song (App.svelte keys it on the request). The folder is a handle, kept
  // as it is; the rest is plain data.
  // svelte-ignore state_referenced_locally
  const { folder: firstFolder, ...first } = asking.choices;
  let folder = $state.raw<FolderChoice>(firstFolder);
  let rest = $state({ ...first, tags: { ...first.tags } });
  const choices = $derived<DownloadChoices>({ ...rest, folder });
  const shown = $derived(folderName(choices, folders.name));
  const next = $derived(useNextTime(choices));
  const preview = $derived.by(() => {
    try {
      return (JSON.parse(app.jf.download_template(app.settings.value.downloads.name_template)) as { preview: string }).preview;
    } catch {
      return '';
    }
  });
  // The kept folder still needs the browser's permission, asked when Download is clicked.
  const asksAgain = $derived(folder.kind === 'settings' && folders.name !== null && folders.permission !== 'granted');

  function checked(event: Event): boolean {
    return (event.currentTarget as HTMLInputElement).checked;
  }

  /** Change… and Choose Folder…: a folder for this download (kept only with the choices). */
  async function change() {
    try {
      const picked: Folder | null = await folders.pick();
      if (picked) folder = { kind: 'chosen', folder: picked };
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error));
    }
  }

  async function download() {
    // Read before the sheet closes: once `sheets.downloading` is null, so is `asking`.
    const { plugin, item } = asking;
    const chosen: DownloadChoices = { ...($state.snapshot(rest) as typeof rest), folder };
    // The folder first, while this click still lets the page ask for its permission.
    const target =
      folder.kind === 'browser' ? null : folder.kind === 'chosen' ? await folders.readyFor(folder.folder) : await folders.ready();
    const settings = app.settings.value.downloads;
    const used = settingsFor(chosen, settings);
    const kept = keptSettings(chosen, settings);
    if (kept) {
      app.settings.update((draft) => (draft.downloads = kept));
      const keptAs = keptFolder(chosen);
      if (keptAs !== undefined) await folders.use(keptAs);
    }
    onclose();
    await downloadSong(app, plugin, item, toast, { settings: used, folder: target });
  }
</script>

<Sheet title={t('Download “{name}”', { name: asking.item.title })} {onclose}>
  <section class="group" aria-labelledby="dl-folder">
    <h3 id="dl-folder">{t('Folder')}</h3>
    {#if folders.supported}
      <div class="row">
        <span class="text">
          <span class="label">{shown ?? t('Your browser’s downloads')}</span>
          {#if asksAgain && shown !== null}
            <span class="help">{t('Jellyfesh asks again for permission to save in “{folder}” when you download.', { folder: shown })}</span>
          {/if}
        </span>
        <span class="buttons">
          <button class="button" onclick={change}>{shown === null ? t('Choose Folder…') : t('Change…')}</button>
          {#if shown !== null}
            <button class="button quiet" onclick={() => (folder = { kind: 'browser' })}>{t('Use Browser Downloads')}</button>
          {/if}
        </span>
      </div>
    {:else}
      <p class="help">
        {t('This browser saves each file in its own downloads folder, without folders. Chrome and Edge on a computer can save into a folder you choose.')}
      </p>
    {/if}
  </section>

  <section class="group" aria-labelledby="dl-include">
    <h3 id="dl-include">{t('What to Include')}</h3>
    <label class="row">
      <span class="text">
        <span class="label">{t('Add Missing Tags')}</span>
        <span class="help">{t('Original files are kept as they are unless this is on.')}</span>
      </span>
      <span class="switch">
        <input type="checkbox" role="switch" checked={choices.add_missing_tags} onchange={(event) => (rest.add_missing_tags = checked(event))} />
        <span aria-hidden="true"></span>
      </span>
    </label>
    <div class="tags" class:off={!tagsApply(choices)}>
      <p class="help" id="dl-tags-help">
        {t('Jellyfesh Web saves original files: they get the checked tags they lack when Add Missing Tags is on.')}
      </p>
      <div class="checks" role="group" aria-label={t('Tags')} aria-describedby="dl-tags-help">
        {#each TAGS as [key, name] (key)}
          <label class="check">
            <input
              type="checkbox"
              checked={choices.tags[key]}
              disabled={!tagsApply(choices)}
              onchange={(event) => (rest.tags[key] = checked(event))}
            />
            <span>{t(name)}</span>
          </label>
        {/each}
      </div>
    </div>
    <label class="row">
      <span class="text">
        <span class="label">{t('Save .lrc Files')}</span>
        <span class="help">{t('Synced lyrics in an .lrc file beside each song.')}</span>
      </span>
      <span class="switch">
        <input type="checkbox" role="switch" checked={choices.save_lrc_files} onchange={(event) => (rest.save_lrc_files = checked(event))} />
        <span aria-hidden="true"></span>
      </span>
    </label>
    <label class="row">
      <span class="text">
        <span class="label">{t('Save Cover Image')}</span>
        <span class="help">{t('A cover image in each album’s folder, or one named after the song when albums share a folder.')}</span>
      </span>
      <span class="switch">
        <input type="checkbox" role="switch" checked={choices.save_cover_image} onchange={(event) => (rest.save_cover_image = checked(event))} />
        <span aria-hidden="true"></span>
      </span>
    </label>
  </section>

  {#if preview}
    <section class="group" aria-labelledby="dl-names">
      <h3 id="dl-names">{t('File Names')}</h3>
      <p class="preview">{t('Preview: {path}', { path: preview })}</p>
      {#if shown === null}
        <p class="help">{t('Without a folder, only the part after the last / names the file.')}</p>
      {/if}
    </section>
  {/if}

  <div class="keep">
    <label class="check">
      <input
        type="checkbox"
        checked={next.ticked}
        disabled={!next.free}
        onchange={(event) => (rest.use_next_time = checked(event))}
      />
      <span>{t('Use These Settings Next Time')}</span>
    </label>
    <label class="check">
      <input type="checkbox" checked={choices.dont_ask_again} onchange={(event) => (rest.dont_ask_again = checked(event))} />
      <span>{t('Don’t Ask Again')}</span>
    </label>
    {#if choices.dont_ask_again}
      <p class="help">{t('Later downloads start at once with these settings. You can turn Ask Each Time back on in Settings › Downloads.')}</p>
    {/if}
  </div>

  <div class="actions">
    <button class="cancel" onclick={onclose}>{t('Cancel')}</button>
    <button class="confirm" onclick={download}>{t('Download')}</button>
  </div>
</Sheet>

<style>
  .group {
    margin: 0 0 var(--jf-space-s4);
  }
  h3 {
    margin: 0 0 var(--jf-space-s1);
    font-size: calc(13px * var(--jf-text-scale, 1));
    font-weight: 600;
    color: var(--jf-ink-70);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--jf-space-s3);
    min-height: 52px;
    padding: var(--jf-space-s2) 0;
  }
  .row + .row,
  .tags + .row,
  .row + .tags {
    border-top: 1px solid var(--jf-line-soft);
  }
  .text {
    flex: 1 1 200px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .label {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .help,
  .preview {
    margin: 0;
    font-size: calc(13px * var(--jf-text-scale, 1));
    line-height: 1.45;
    color: var(--jf-ink-70);
  }
  .preview {
    color: var(--jf-ink-90);
    overflow-wrap: anywhere;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s2);
  }
  .button {
    display: inline-flex;
    align-items: center;
    min-height: 40px;
    padding: 0 var(--jf-space-s4);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .button.quiet {
    background: var(--jf-fill);
    color: var(--jf-ink-90);
  }
  .switch {
    position: relative;
    display: inline-block;
    flex: none;
    width: 52px;
    height: 32px;
  }
  .switch input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  .switch span {
    position: absolute;
    inset: 0;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill-press);
    box-shadow: inset 0 0 0 1px var(--jf-line);
    pointer-events: none;
    transition: background-color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .switch span::after {
    content: '';
    position: absolute;
    top: 4px;
    left: 4px;
    width: 24px;
    height: 24px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-cloud);
    box-shadow: var(--jf-elevation-shadow-1);
    transition: translate var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .switch input:checked + span {
    background: var(--jf-accent);
  }
  .switch input:checked + span::after {
    translate: 20px 0;
  }
  .switch input:focus-visible + span {
    box-shadow: var(--jf-elevation-focus);
  }
  .tags {
    padding: var(--jf-space-s2) 0 var(--jf-space-s3);
  }
  .tags .help {
    margin: 0 0 var(--jf-space-s2);
  }
  .checks {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: var(--jf-space-s1) var(--jf-space-s4);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s2);
    min-height: 32px;
    cursor: pointer;
  }
  .check input {
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--jf-accent);
  }
  .tags.off .check,
  .check:has(input:disabled) {
    opacity: 0.45;
    cursor: default;
  }
  .keep {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s1);
    margin: 0 0 var(--jf-space-s5);
    padding-top: var(--jf-space-s3);
    border-top: 1px solid var(--jf-line-soft);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--jf-space-s2);
  }
  .actions button {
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
  .cancel {
    background: var(--jf-fill);
    color: var(--jf-ink-90);
  }
  .confirm {
    background: var(--jf-accent);
    color: var(--jf-on-accent);
  }
</style>
