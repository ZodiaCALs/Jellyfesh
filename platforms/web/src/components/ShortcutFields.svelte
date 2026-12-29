<script lang="ts" module>
  /** What the core's answer has the line under a row say, and what Replace would change. */
  interface Said {
    command: ShortcutCommand;
    text: string;
    replace?: ShortcutChange[];
  }
</script>

<script lang="ts">
  // The rows of a plugin's shortcut settings (`format: shortcut`, docs/shortcut-keys.md; ADR-0052): each
  // command's title and description, and at the end its keys on a button, or No Key, with Use Default
  // while they are not the page's own. A click on the button starts recording: it says "Press the keys…",
  // and until it stops every key goes to the row and nowhere else, neither to the page's shortcuts nor to
  // the browser. The core says what comes of each press: it is taken, refused with a reason, or in use by
  // another command (Replace or Cancel). A click elsewhere or another window stops it with nothing changed.
  //
  // The rows are the core's for the settings as the form has them (`values`), so a key taken from one
  // command changes another's row. A command the page does not have has no row.
  import { useApp } from '../lib/app';
  import type { SettingSpec, SettingsSchema, ShortcutAnswer, ShortcutChange, ShortcutCommand, ShortcutRefusal, ShortcutRow } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import { keysText, MAC, pressedKey } from '../lib/keys';
  import KeyCaps from './KeyCaps.svelte';

  let {
    schema,
    values,
    onchange,
  }: {
    schema: SettingsSchema;
    /** The shortcut settings as the form has them, by name. */
    values: Record<string, string>;
    /** Puts new values into the form. */
    onchange: (changes: ShortcutChange[]) => void;
  } = $props();
  const { jf } = useApp();

  const source = $derived(JSON.stringify(schema));
  const settings = $derived(JSON.stringify(values));
  const rows = $derived(JSON.parse(jf.plugin_shortcuts(source, settings, MAC)) as ShortcutRow[]);
  const BACKSPACE = MAC ? '⌫' : 'Backspace';
  const prefix = `k-${Math.random().toString(36).slice(2, 8)}`;

  /** The command being recorded, and what its row says under it. */
  let listening = $state<ShortcutCommand | null>(null);
  let said = $state<Said | null>(null);
  let list: HTMLDivElement | undefined = $state();

  function spec(row: ShortcutRow): SettingSpec | undefined {
    return schema.properties?.[row.setting];
  }

  /** The name of the command that has a key, as its own row calls it. */
  function nameOf(command: ShortcutCommand): string {
    const row = rows.find((row) => row.shortcut.command === command);
    return (row && spec(row)?.title) ?? command;
  }

  function refusal(reason: ShortcutRefusal, keys: string): string {
    switch (reason) {
      case 'unknown_key':
        return t('Jellyfesh can’t use this key.');
      case 'text_editing':
        return t('{keys} is for editing text.', { keys });
      case 'navigation':
        return t('{keys} is for moving around in Jellyfesh.', { keys });
      case 'system':
        return t('Your system uses {keys}.', { keys });
      case 'browser':
        return t('Your browser uses {keys}.', { keys });
      case 'app':
        return t('Jellyfesh uses {keys} for something else.', { keys });
    }
  }

  function listen(command: ShortcutCommand) {
    said = null;
    listening = listening === command ? null : command;
  }

  function stop() {
    listening = null;
    said = null;
  }

  /** Makes of the core's `answer` what the row shows and the form changes. */
  function take(command: ShortcutCommand, answer: ShortcutAnswer) {
    const keys = 'chord' in answer && answer.chord ? keysText(answer.chord, t('Space')) : '';
    switch (answer.type) {
      case 'waiting':
        return;
      case 'refused':
        said = { command, text: refusal(answer.reason, keys) };
        return;
      case 'cancelled':
        stop();
        return;
      case 'done':
        stop();
        if (answer.changes.length > 0) onchange(answer.changes);
        return;
      case 'in_use':
        listening = null;
        said = { command, text: t('{keys} is used for {command}.', { keys, command: nameOf(answer.by) }), replace: answer.changes };
    }
  }

  function choose(command: ShortcutCommand, choice: object) {
    take(command, JSON.parse(jf.choose_shortcut(source, settings, MAC, command, JSON.stringify(choice))) as ShortcutAnswer);
  }

  /** Use Default, Replace and Cancel go away as they are pressed: the row's key has the focus then. */
  function back(command: ShortcutCommand) {
    list?.querySelector<HTMLElement>(`[data-command="${command}"] .key`)?.focus();
  }

  function useDefault(command: ShortcutCommand) {
    choose(command, { type: 'reset' });
    back(command);
  }

  function replace(command: ShortcutCommand, changes: ShortcutChange[]) {
    stop();
    onchange(changes);
    back(command);
  }

  function cancel(command: ShortcutCommand) {
    stop();
    back(command);
  }

  // While a row listens, every key is its own: caught before anything else on the page sees it.
  $effect(() => {
    const command = listening;
    if (!command) return;
    /** The key that was taken last: letting it go presses nothing either. */
    let held = '';
    const down = (event: KeyboardEvent) => {
      if (event.isComposing) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      held = event.code;
      if (event.repeat) return;
      choose(command, { type: 'press', key: JSON.parse(pressedKey(jf, event)) });
    };
    const up = (event: KeyboardEvent) => {
      if (event.code !== held) return;
      held = '';
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    const away = (event: Event) => {
      const row = list?.querySelector(`[data-command="${command}"]`);
      if (!(event.target instanceof Node) || !row?.contains(event.target)) stop();
    };
    addEventListener('keydown', down, true);
    addEventListener('keyup', up, true);
    addEventListener('pointerdown', away, true);
    addEventListener('blur', stop);
    return () => {
      removeEventListener('keydown', down, true);
      removeEventListener('pointerdown', away, true);
      removeEventListener('blur', stop);
      // The key that ended it is still down.
      setTimeout(() => removeEventListener('keyup', up, true), 1000);
    };
  });
</script>

<div class="rows" bind:this={list}>
  <span class="sr-only" id="{prefix}-hint">{t('Changes the shortcut key.')}</span>
  {#each rows as row (row.setting)}
    {@const { command, chords, changed } = row.shortcut}
    {@const title = spec(row)?.title ?? row.setting}
    {@const description = spec(row)?.description}
    {@const here = listening === command}
    {@const shown = MAC ? chords.slice(0, 1) : chords}
    <div class="row" data-command={command}>
      <div class="text">
        <span class="title" id="{prefix}-{command}">{title}</span>
        {#if description}<span class="help">{description}</span>{/if}
      </div>
      <div class="keys">
        {#if changed && !here}
          <button type="button" class="pill small quiet" aria-describedby="{prefix}-{command}" onclick={() => useDefault(command)}
            >{t('Use Default')}</button
          >
        {/if}
        <button
          type="button"
          class="chip key"
          class:here
          aria-labelledby="{prefix}-{command} {prefix}-{command}-keys"
          aria-describedby="{prefix}-hint"
          onclick={() => listen(command)}
        >
          <span id="{prefix}-{command}-keys" class="shown">
            {#if here}{t('Press the keys…')}{:else}
              {#each shown as chord (chord.text)}<KeyCaps {chord} />{:else}<span class="none">{t('No Key')}</span>{/each}
            {/if}
          </span>
        </button>
      </div>
      <!-- Always there, so that what it says is read out as it comes. -->
      <div class="said" class:empty={!here && said?.command !== command} aria-live="polite">
        {#if said?.command === command}
          <span>{said.text}</span>
          {#if said.replace}
            <span class="answers">
              <button type="button" class="pill small quiet" onclick={() => replace(command, said?.replace ?? [])}>{t('Replace')}</button>
              <button type="button" class="pill small quiet" onclick={() => cancel(command)}>{t('Cancel')}</button>
            </span>
          {/if}
        {:else if here}
          {t('Esc cancels, {backspace} removes the key.', { backspace: BACKSPACE })}
        {/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .rows {
    display: flex;
    flex-direction: column;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 0 var(--jf-space-s3);
    padding: var(--jf-space-s2) 0;
  }
  .row + .row {
    border-top: 1px solid var(--jf-line-soft);
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .title {
    font-weight: 600;
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .help,
  .said {
    font-size: calc(12px * var(--jf-text-scale, 1));
    line-height: 1.45;
    color: var(--jf-ink-70);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--jf-space-s2);
  }
  .shown {
    display: inline-flex;
    align-items: center;
    gap: var(--jf-space-s2);
  }
  .none {
    color: var(--jf-ink-50);
  }
  .key.here {
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
  }
  .said {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--jf-space-s1) var(--jf-space-s3);
    padding-top: 6px;
    text-align: end;
  }
  .said.empty {
    padding: 0;
  }
  .answers {
    display: inline-flex;
    gap: var(--jf-space-s2);
  }
  /* A narrow sheet has the keys under the words. */
  @media (max-width: 480px) {
    .row {
      grid-template-columns: minmax(0, 1fr);
      gap: 6px 0;
    }
    .keys,
    .said {
      justify-content: flex-start;
      text-align: start;
    }
    .keys {
      flex-direction: row-reverse;
      justify-content: flex-end;
    }
  }
</style>
