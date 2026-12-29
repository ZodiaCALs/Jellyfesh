<script lang="ts">
  // File Names' name picker (ADR-0034 §1; docs/ui.md, Settings › Downloads): the template's parts as
  // chips, each with a menu (Move Left, Move Right, Remove); buttons that add a field, a folder break
  // or a separator at the end; the live preview and the template's first issue; Edit as Text for what
  // the picker cannot add; and Use Default. The parts, issues, edits and preview are the core's
  // (jf-web). A change is saved when the core says the template is valid; one that is not stays here
  // as a draft, with its issue, and the saved one is kept.
  import { untrack } from 'svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import { useApp } from '../lib/app';
  import type { DownloadTemplate, TemplateEdit } from '../lib/core/types';
  import { chip, FIELDS, issueWords, MARKS, moves } from '../lib/downloads/names';
  import { t } from '../lib/i18n/index.svelte';

  let { template, onsave, note = null }: { template: string; onsave: (template: string) => void; note?: string | null } =
    $props();

  const app = useApp();
  const DEFAULT = app.jf.download_default_template();
  // The template as first shown; the effect below follows the saved one from then on.
  let draft = $state(untrack(() => template));
  let saved = untrack(() => template);
  let asText = $state(false);
  let menus: (Menu | undefined)[] = $state([]);
  let chips: (HTMLButtonElement | undefined)[] = $state([]);

  // The saved template coming back (or changed elsewhere) replaces the draft.
  $effect(() => {
    if (template !== saved) {
      saved = template;
      draft = template;
    }
  });

  const shown = $derived(JSON.parse(app.jf.download_template(draft)) as DownloadTemplate);
  const issue = $derived(shown.issues.length > 0 ? issueWords(shown.issues[0]) : null);

  /** Shows `next`, and saves it when it is valid. */
  function change(next: string) {
    draft = next;
    const checked = JSON.parse(app.jf.download_template(next)) as DownloadTemplate;
    if (checked.valid && next !== saved) {
      saved = next;
      onsave(next);
    }
  }

  function edit(change_: TemplateEdit) {
    change(app.jf.edit_download_template(draft, JSON.stringify(change_)));
  }

  function items(index: number): MenuItem[] {
    const can = moves(index, shown.parts.length);
    return [
      { label: t('Move Left'), action: () => edit({ kind: 'move', from: index, to: index - 1 }), disabled: !can.left },
      { label: t('Move Right'), action: () => edit({ kind: 'move', from: index, to: index + 1 }), disabled: !can.right },
      { label: t('Remove'), action: () => edit({ kind: 'remove', index }) },
    ];
  }

  function open(index: number) {
    const button = chips[index];
    if (button) void menus[index]?.openAt({ element: button }, button);
  }
</script>

<div class="picker">
  <ul class="chips" aria-label={t('Name Parts')}>
    {#each shown.parts as part, index (index)}
      {@const c = chip(part)}
      <li>
        <button
          class="chip {c.kind}"
          bind:this={chips[index]}
          aria-haspopup="menu"
          aria-label={c.name ? t(c.name) : c.shown}
          title={c.name ? t(c.name) : undefined}
          onclick={() => open(index)}>{c.translate ? t(c.shown) : c.shown}</button
        >
        <Menu bind:this={menus[index]} trigger={false} items={() => items(index)} />
      </li>
    {/each}
  </ul>
  <div class="add" role="group" aria-labelledby="add-parts">
    <span class="add-label" id="add-parts">{t('Add')}</span>
    {#each FIELDS as [field, name] (field)}
      <button class="chip" onclick={() => edit({ kind: 'add', part: { kind: 'field', field } })}>{t(name)}</button>
    {/each}
    {#each MARKS as mark (mark.name)}
      <button class="chip" onclick={() => edit({ kind: 'add', part: mark.part })}
        ><span class="symbol" aria-hidden="true">{mark.symbol}</span>{t(mark.name)}</button
      >
    {/each}
  </div>
  <p class="preview" aria-live="polite">{shown.preview ? t('Preview: {path}', { path: shown.preview }) : ''}</p>
  {#if note}<p class="help">{note}</p>{/if}
  {#if issue}
    <p class="issue" class:error={issue.error}>{t(issue.text, issue.values)}</p>
  {/if}
  <div class="actions">
    <button class="pill quiet" aria-expanded={asText} onclick={() => (asText = !asText)}>{t('Edit as Text')}</button>
    {#if draft !== DEFAULT}
      <button class="pill quiet" onclick={() => change(DEFAULT)}>{t('Use Default')}</button>
    {/if}
  </div>
  {#if asText}
    <label class="field">
      <span class="sr-only">{t('File Names')}</span>
      <input
        class="text-field"
        type="text"
        value={draft}
        placeholder={DEFAULT}
        spellcheck="false"
        autocomplete="off"
        oninput={(event) => (draft = event.currentTarget.value)}
        onchange={(event) => change(event.currentTarget.value)}
      />
    </label>
  {/if}
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s3);
    min-width: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    min-height: 44px;
    margin: 0;
    padding: 6px;
    list-style: none;
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-fill);
    box-shadow: inset 0 0 0 1px var(--jf-line-soft);
  }
  .chips li {
    display: contents;
  }
  /* The parts lie on the field: raised on Cloud, the ones that stand for a tag in the accent. */
  .chips .chip {
    background: var(--jf-cloud);
    box-shadow: var(--jf-elevation-shadow-1);
  }
  .chips .chip.field {
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
    box-shadow: none;
  }
  .chips .chip:focus-visible {
    box-shadow: var(--jf-elevation-focus);
  }
  .chips .mark {
    min-width: var(--control);
    font-family: var(--jf-font-mono);
  }
  .chips .text {
    font-weight: 400;
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .add-label {
    margin-inline-end: var(--jf-space-s1);
    font-size: calc(13px * var(--jf-text-scale, 1));
    font-weight: 600;
    color: var(--jf-ink-70);
  }
  .symbol {
    font-family: var(--jf-font-mono);
    color: var(--jf-ink-70);
  }
  .preview {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .help,
  .issue {
    margin: 0;
    font-size: calc(13px * var(--jf-text-scale, 1));
    line-height: 1.45;
    color: var(--jf-ink-70);
  }
  .issue.error {
    color: var(--jf-danger, var(--jf-ink-90));
    font-weight: 600;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s2);
  }
  .field input {
    width: 100%;
    font-family: var(--jf-font-mono);
  }
</style>
