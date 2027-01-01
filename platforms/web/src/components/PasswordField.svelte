<script lang="ts">
  // A password under its name, hidden until the eye shows it (docs/ui.md, "Accounts"). It is in this field and in
  // what its form sends, and nowhere else. `autocomplete` tells the browser's password manager what it is.
  import { t } from '../lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let {
    id,
    label,
    value = $bindable(),
    autocomplete,
    help = null,
    wrong = false,
    describedby,
    oninput,
  }: {
    id: string;
    label: string;
    value: string;
    autocomplete: 'current-password' | 'new-password';
    /** What makes a password, when one is made. */
    help?: string | null;
    wrong?: boolean;
    /** The id of what says why it was refused. */
    describedby?: string;
    oninput?: () => void;
  } = $props();
  let shown = $state(false);
</script>

<div class="labelled">
  <label for={id}>{label}</label>
  <span class="password">
    <input
      {id}
      name={id}
      class="text-field"
      type={shown ? 'text' : 'password'}
      bind:value
      {oninput}
      {autocomplete}
      autocapitalize="off"
      spellcheck="false"
      aria-invalid={wrong || undefined}
      aria-describedby={[help && `${id}-help`, describedby].filter(Boolean).join(' ') || undefined}
    />
    <button
      type="button"
      class="icon-button in-row"
      aria-label={shown ? t('Hide Password') : t('Show Password')}
      title={shown ? t('Hide Password') : t('Show Password')}
      aria-controls={id}
      onclick={() => (shown = !shown)}><Icon name={shown ? 'eye-off' : 'eye'} /></button
    >
  </span>
  {#if help}<p class="help" id="{id}-help">{help}</p>{/if}
</div>

<style>
  .password {
    position: relative;
    display: grid;
  }
  .text-field {
    width: 100%;
    min-width: 0;
    /* The eye's place. */
    padding-inline-end: 48px;
  }
  /* The browser's own eye would stand beside this one. */
  .text-field::-ms-reveal {
    display: none;
  }
  .password > button {
    position: absolute;
    inset-inline-end: calc((44px - var(--size)) / 2);
    top: 50%;
    translate: 0 -50%;
  }
</style>
