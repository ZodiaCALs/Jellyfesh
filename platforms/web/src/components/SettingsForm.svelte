<script lang="ts">
  // A plugin's settings, built from its JSON Schema (as the apps do): the required ones first,
  // the others behind "More Settings". Schema profile 1.2 (docs/plugins/authoring.md) adds choices
  // with titles (`oneOf`), colours (`format: color`, a colour well), sliders (`minimum` and
  // `maximum`, `multipleOf` the step), ordered checklists (an array of known items: the value lists
  // the shown items in order) and group headings (`x-jf-group`). Profile 1.6 adds fonts
  // (`format: font`, a searchable font picker: the choices, common font stacks and the fonts on
  // this device; ADR-0039), and profile 1.7 shortcut keys (`format: shortcut`, ShortcutFields.svelte;
  // ADR-0052). The core checks the values (validate_settings). With `ontry` (an
  // appearance plugin's settings, ADR-0046) every change is tried on the whole page as it is made,
  // a slider's values while it moves, and there is no Save: the trial bar keeps them.
  import type { SettingSpec, SettingsSchema, ShortcutChange } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import FontPicker from './FontPicker.svelte';
  import Icon from './Icon.svelte';
  import LineSlider from './LineSlider.svelte';
  import Select from './Select.svelte';
  import ShortcutFields from './ShortcutFields.svelte';

  let {
    schema,
    values,
    submitLabel,
    busy = false,
    error = null,
    placeholders = {},
    onsubmit,
    ontry,
  }: {
    schema: SettingsSchema;
    values: Record<string, unknown>;
    submitLabel: string;
    busy?: boolean;
    error?: string | null;
    /** Examples to show in empty text fields, by setting name (a service's example address). */
    placeholders?: Record<string, string>;
    onsubmit: (values: Record<string, unknown>) => void;
    /** Tries the values as they change, instead of a Save button. */
    ontry?: (values: Record<string, unknown>) => void;
  } = $props();
  let form: HTMLFormElement | undefined = $state();

  const all = $derived(Object.entries(schema.properties ?? {}));
  /** Shortcut settings are one list of rows, in the first one's place. */
  const keys = $derived(all.filter(([, spec]) => spec.format === 'shortcut').map(([name]) => name));
  const properties = $derived(all.filter(([name, spec]) => spec.format !== 'shortcut' || name === keys[0]));
  const required = $derived(new Set(schema.required ?? []));
  const grouped = $derived(properties.some(([, spec]) => spec['x-jf-group']));
  // With groups (profile 1.2), every setting shows under its heading; else the optional ones wait
  // behind More Settings.
  const main = $derived(grouped ? properties : properties.filter(([name]) => required.has(name)));
  const extra = $derived(grouped ? [] : properties.filter(([name]) => !required.has(name)));
  const prefix = `f-${Math.random().toString(36).slice(2, 8)}`;

  /** Ordered checklists' values as they are being edited: the checked items, in the shown order. */
  let lists = $state<Record<string, { order: string[]; on: Set<string> }>>({});
  $effect.pre(() => {
    const next: Record<string, { order: string[]; on: Set<string> }> = {};
    for (const [name, spec] of properties) {
      if (spec.type !== 'array') continue;
      const known = choicesOf(spec.items ?? {}).map(([value]) => String(value));
      const current = (values[name] ?? spec.default ?? []) as string[];
      const order = [...current.filter((v) => known.includes(v)), ...known.filter((v) => !current.includes(v))];
      next[name] = { order, on: new Set(current) };
    }
    lists = next;
  });

  /** The shortcut settings' values as they are being edited ('': the page's own key). */
  let shortcuts = $state<Record<string, string>>({});
  $effect.pre(() => {
    shortcuts = Object.fromEntries(keys.map((name) => [name, String(values[name] ?? schema.properties?.[name]?.default ?? '')]));
  });

  function changeKeys(changes: ShortcutChange[]) {
    for (const { setting, value } of changes) shortcuts[setting] = value;
    changed();
  }

  function choicesOf(spec: { enum?: string[]; oneOf?: { const: string | number; title?: string }[] }): [string | number, string][] {
    if (spec.oneOf) return spec.oneOf.map((c) => [c.const, c.title ?? String(c.const)]);
    return (spec.enum ?? []).map((v) => [v, v]);
  }

  function slider(spec: SettingSpec): boolean {
    return (spec.type === 'number' || spec.type === 'integer') && spec.minimum !== undefined && spec.maximum !== undefined;
  }

  function move(name: string, index: number, by: number) {
    const list = lists[name];
    const to = index + by;
    if (!list || to < 0 || to >= list.order.length) return;
    const order = [...list.order];
    [order[index], order[to]] = [order[to], order[index]];
    lists[name] = { ...list, order };
    changed();
  }

  function toggle(name: string, value: string, on: boolean) {
    const list = lists[name];
    if (!list) return;
    const set = new Set(list.on);
    if (on) set.add(value);
    else set.delete(value);
    lists[name] = { ...list, on: set };
    changed();
  }

  /** Sliders' values as they are being moved, before the owner has taken them. */
  let sliders = $state<Record<string, number>>({});
  $effect.pre(() => {
    void values;
    sliders = {};
  });

  /** A change to try: once per frame, after the page has shown it (a font picked, a list moved). */
  let pending = 0;
  function changed() {
    if (!ontry || pending) return;
    pending = requestAnimationFrame(() => {
      pending = 0;
      if (form) ontry?.(collect(form));
    });
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (ontry) {
      changed();
      return;
    }
    onsubmit(collect(event.currentTarget as HTMLFormElement));
  }

  /** The form's values, as the schema types them. */
  function collect(element: HTMLFormElement): Record<string, unknown> {
    const form = new FormData(element);
    const out: Record<string, unknown> = {};
    for (const [name, spec] of all) {
      if (spec.format === 'shortcut') {
        out[name] = shortcuts[name] ?? '';
        continue;
      }
      if (spec.type === 'boolean') {
        out[name] = form.get(name) === 'on';
        continue;
      }
      if (spec.type === 'array') {
        const list = lists[name];
        if (list) out[name] = list.order.filter((v) => list.on.has(v));
        continue;
      }
      const raw = form.get(name);
      if (raw === null || raw === '') continue;
      const text = String(raw).trim();
      if (spec.format === 'color') {
        // The browser's field writes a colour in small letters: the same colour is no change.
        const before = String(values[name] ?? spec.default ?? '');
        out[name] = before.toLowerCase() === text.toLowerCase() ? before : text.toUpperCase();
        continue;
      }
      const numeric = spec.type === 'integer' ? Number.parseInt(text, 10) : spec.type === 'number' ? Number(text) : null;
      out[name] = numeric ?? (spec.oneOf && typeof spec.oneOf[0]?.const === 'number' ? Number(text) : text);
    }
    return out;
  }
</script>

{#snippet field(name: string, spec: SettingSpec)}
  {@const id = `${prefix}-${name}`}
  {@const value = values[name] ?? spec.default}
  <div class="field" class:check={spec.type === 'boolean'}>
    {#if spec.type === 'boolean'}
      <input {id} {name} class="checkbox" type="checkbox" checked={value === true} />
      <label for={id}>{spec.title ?? name}</label>
    {:else if spec.type === 'array'}
      <span class="label" id="{id}-label">{spec.title ?? name}</span>
      <ul class="checklist" aria-labelledby="{id}-label">
        {#each lists[name]?.order ?? [] as item, index (item)}
          {@const title = choicesOf(spec.items ?? {}).find(([v]) => String(v) === item)?.[1] ?? item}
          <li>
            <label class="item">
              <input class="checkbox" type="checkbox" checked={lists[name]?.on.has(item)} onchange={(e) => toggle(name, item, (e.currentTarget as HTMLInputElement).checked)} />
              {title}
            </label>
            <button type="button" class="icon-button in-row up" aria-label={t('Move {item} Up', { item: title })} disabled={index === 0} onclick={() => move(name, index, -1)}>
              <Icon name="back" size={14} />
            </button>
            <button
              type="button"
              class="icon-button in-row down"
              aria-label={t('Move {item} Down', { item: title })}
              disabled={index === (lists[name]?.order.length ?? 0) - 1}
              onclick={() => move(name, index, 1)}
            >
              <Icon name="back" size={14} />
            </button>
          </li>
        {/each}
      </ul>
    {:else if spec.format === 'font'}
      <label for={id}>{spec.title ?? name}</label>
      <FontPicker
        {id}
        {name}
        label={spec.title ?? name}
        value={String(value ?? '')}
        presets={choicesOf(spec).map(([v, title]) => ({ value: String(v), title }))}
        describedby={spec.description ? `${id}-help` : undefined}
      />
    {:else}
      <label for={id}>{spec.title ?? name}</label>
      {#if spec.enum || spec.oneOf}
        <Select {id} {name} value={String(value ?? '')}>
          {#each choicesOf(spec) as [option, title] (option)}
            <option value={String(option)}>{title}</option>
          {/each}
        </Select>
      {:else if spec.format === 'color'}
        <input {id} {name} type="color" class="colour" value={typeof value === 'string' ? value : '#000000'} />
      {:else if slider(spec)}
        <div class="slider">
          <LineSlider
            {id}
            {name}
            min={spec.minimum}
            max={spec.maximum}
            step={spec.multipleOf ?? (spec.type === 'integer' ? 1 : 0.01)}
            value={sliders[name] ?? Number(value ?? spec.minimum)}
            plain
            oninput={(at) => (sliders[name] = at)}
          />
          <output for={id}>{String(sliders[name] ?? value ?? spec.minimum)}</output>
        </div>
      {:else}
        <input
          {id}
          {name}
          class="text-field"
          type={spec.format === 'uri' ? 'url' : spec.type === 'string' ? 'text' : 'number'}
          inputmode={spec.format === 'uri' ? 'url' : undefined}
          value={value === undefined || value === null ? '' : String(value)}
          required={required.has(name)}
          minlength={spec.minLength}
          maxlength={spec.maxLength}
          min={spec.minimum}
          max={spec.maximum}
          placeholder={placeholders[name] ?? (spec.format === 'uri' ? 'https://' : undefined)}
          autocomplete={spec.format === 'uri' ? 'url' : 'off'}
          autocapitalize="off"
          spellcheck="false"
          aria-describedby={spec.description ? `${id}-help` : undefined}
        />
      {/if}
    {/if}
    {#if spec.description}<p class="help" id="{id}-help">{spec.description}</p>{/if}
  </div>
{/snippet}

<form bind:this={form} onsubmit={submit} oninput={changed} onchange={changed} novalidate={false}>
  {#each main as [name, spec], index (name)}
    {#if spec['x-jf-group'] && spec['x-jf-group'] !== main[index - 1]?.[1]['x-jf-group']}
      <h3 class="group">{spec['x-jf-group']}</h3>
    {/if}
    {#if spec.format === 'shortcut'}
      <ShortcutFields {schema} values={shortcuts} onchange={changeKeys} />
    {:else}
      {@render field(name, spec)}
    {/if}
  {/each}
  {#if extra.length}
    <details>
      <summary class="chip"><Icon name="forward" />{t('More Settings')}</summary>
      {#each extra as [name, spec] (name)}
        {#if spec.format === 'shortcut'}
          <ShortcutFields {schema} values={shortcuts} onchange={changeKeys} />
        {:else}
          {@render field(name, spec)}
        {/if}
      {/each}
    </details>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if !ontry}
    <button type="submit" class="pill primary" disabled={busy}>{busy ? t('Checking…') : submitLabel}</button>
  {/if}
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s4);
  }
  .group {
    margin: var(--jf-space-s2) 0 0;
    font-size: calc(13px * var(--jf-text-scale, 1));
    font-weight: 700;
    color: var(--jf-ink-70);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .field.check {
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
  }
  label,
  .label {
    font-weight: 600;
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  /* A colour: a capsule of it, which opens the browser's colour picker. */
  .colour {
    width: 64px;
    height: var(--control);
    padding: 0;
    appearance: none;
    overflow: hidden;
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: none;
    cursor: pointer;
  }
  .colour::-webkit-color-swatch-wrapper {
    padding: 0;
  }
  .colour::-webkit-color-swatch {
    border: 1px solid var(--jf-line);
    border-radius: var(--jf-radius-r-full);
  }
  .colour::-moz-color-swatch {
    border: 1px solid var(--jf-line);
    border-radius: var(--jf-radius-r-full);
  }
  .colour:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .slider {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s3);
  }
  .slider output {
    min-width: 3em;
    font-variant-numeric: tabular-nums;
    color: var(--jf-ink-70);
  }
  .checklist {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .checklist li {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s2);
  }
  .checklist .item {
    flex: 1;
    display: flex;
    align-items: center;
    gap: var(--jf-space-s2);
    font-weight: 500;
  }
  .up :global(svg) {
    rotate: 90deg;
  }
  .down :global(svg) {
    rotate: -90deg;
  }
  .help {
    flex-basis: 100%;
    margin: 0;
    font-size: calc(12px * var(--jf-text-scale, 1));
    line-height: 1.45;
    color: var(--jf-ink-70);
  }
  details {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s4);
  }
  details[open] summary {
    margin-bottom: var(--jf-space-s4);
  }
  /* As wide as its words; the chevron turns down while the settings under it show. */
  summary {
    width: fit-content;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary > :global(svg) {
    transition: rotate var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  details[open] summary > :global(svg) {
    rotate: 90deg;
  }
  .error {
    margin: 0;
    padding: var(--jf-space-s3);
    border-radius: var(--jf-radius-r-md);
    background: var(--jf-fill);
    color: var(--jf-danger);
    line-height: 1.45;
  }
  .pill {
    align-self: flex-end;
  }
</style>
