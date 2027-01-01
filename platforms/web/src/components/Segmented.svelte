<script lang="ts" generics="V extends string">
  // A choice of a few, side by side (controls.css .segmented): native radios, so the arrow keys
  // move, each invisible over its whole option, so a click anywhere on it lands on the radio.
  import { chosenInView, glides } from '../lib/tracks';

  let {
    name,
    labelledby,
    options,
    value,
    onchange,
    onagain,
    disabled = false,
  }: {
    /** The radios' name: one of its own on the page. */
    name: string;
    /** The id of the text that says what is chosen here. */
    labelledby: string;
    options: readonly (readonly [V, string])[];
    value: V | null;
    onchange: (value: V) => void;
    /** The chosen option, clicked once more. */
    onagain?: (value: V) => void;
    disabled?: boolean;
  } = $props();
</script>

<div class="segmented" role="radiogroup" aria-labelledby={labelledby} use:chosenInView={value} use:glides={value}>
  {#each options as [id, text] (id)}
    <label class:on={value === id}>
      <input
        type="radio"
        {name}
        value={id}
        checked={value === id}
        {disabled}
        onchange={() => onchange(id)}
        onclick={() => value === id && onagain?.(id)}
      />
      <span>{text}</span>
    </label>
  {/each}
</div>
