<script lang="ts">
  // A slider in the seek bar's style (v0.0.4): a straight line with round caps, ink-90 up to the
  // value and ink-30 after it (line-strong on plain surfaces), a 14 px ringed thumb while hovered,
  // focused or dragged (none on touch screens, where the line is thicker). A native range input
  // carries the value, the keyboard and what screen readers hear; it lies invisibly over the line.
  // `gradient` draws the whole track in a gradient (the hue slider) and always shows the thumb;
  // `vertical` stands it up, more at the top (the equalizer's bands).
  let {
    value,
    min = 0,
    max = 1,
    step = 0.01,
    label,
    valuetext,
    oninput,
    onchange,
    plain = false,
    gradient = null,
    thumb = null,
    vertical = false,
    disabled = false,
    id,
    name,
  }: {
    value: number;
    min?: number;
    max?: number;
    step?: number;
    label?: string;
    valuetext?: string;
    oninput?: (value: number) => void;
    onchange?: (value: number) => void;
    plain?: boolean;
    /** A CSS gradient for the whole track, instead of the played part and the rest. */
    gradient?: string | null;
    /** The thumb's colour (the gradient slider's current colour). */
    thumb?: string | null;
    vertical?: boolean;
    disabled?: boolean;
    id?: string;
    /** Its name in a form. */
    name?: string;
  } = $props();

  /** The input's own value while it is being changed, before the owner has taken it. */
  let local = $state<number | null>(null);
  const shown = $derived(local ?? value);
  const fraction = $derived(max > min ? Math.min(1, Math.max(0, (shown - min) / (max - min))) : 0);

  function read(event: Event): number {
    return Number((event.currentTarget as HTMLInputElement).value);
  }
</script>

<span
  class="slider"
  class:plain
  class:gradient={gradient !== null}
  class:vertical
  class:disabled
  style:--fraction={fraction}
  style:--track={gradient}
  style:--thumb={thumb}
>
  <span class="line"><span class="played"></span></span>
  <span class="rail"><span class="thumb"></span></span>
  <input
    type="range"
    {id}
    {name}
    {min}
    {max}
    {step}
    {value}
    {disabled}
    aria-label={label}
    aria-valuetext={valuetext}
    oninput={(event) => {
      local = read(event);
      oninput?.(local);
    }}
    onchange={(event) => {
      local = null;
      onchange?.(read(event));
    }}
  />
</span>

<style>
  .slider {
    --line: var(--jf-player-scrubber-track);
    --rest: var(--jf-ink-30);
    position: relative;
    display: flex;
    align-items: center;
    flex: 1;
    min-width: 0;
    height: 24px;
    border-radius: var(--jf-radius-r-full);
  }
  .plain {
    --rest: var(--jf-line-strong);
  }
  .line {
    position: relative;
    flex: 1;
    height: var(--fixed-line, var(--line));
    overflow: hidden;
    border-radius: var(--jf-radius-r-full);
    background: var(--rest);
    transition: height var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .played {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--jf-ink-90);
    translate: calc((var(--fraction) - 1) * 100%) 0;
  }
  /* Changed from elsewhere (a preset, the wheel, a key), the value runs to its new place; held, it is under
     the pointer. */
  .played,
  .rail {
    transition: translate var(--mv-value);
  }
  .slider:has(input:active) :is(.played, .rail) {
    transition: none;
  }
  /* A gradient track is thicker, so its colours show, and keeps its thickness. */
  .slider.gradient {
    --fixed-line: var(--jf-player-scrubber-track-drag);
  }
  .gradient .line {
    background: var(--track);
  }
  .gradient .played {
    display: none;
  }
  /* As long as the line; its end, where the thumb is, is the value. */
  .rail {
    position: absolute;
    inset: 0;
    translate: calc((var(--fraction) - 1) * 100%) 0;
    pointer-events: none;
  }
  .thumb {
    position: absolute;
    top: 50%;
    left: 100%;
    width: var(--jf-player-scrubber-thumb);
    height: var(--jf-player-scrubber-thumb);
    translate: -50% -50%;
    border-radius: var(--jf-radius-r-full);
    background: var(--thumb, var(--jf-ink-90));
    box-shadow:
      0 0 0 2px var(--jf-glass-edge),
      var(--jf-elevation-shadow-1);
    opacity: 0;
    scale: 0.5;
    pointer-events: none;
    transition:
      opacity var(--jf-motion-dur-1) var(--jf-motion-ease-fluid),
      scale var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .slider:not(.disabled):hover,
  .slider:has(input:focus-visible) {
    --line: var(--jf-player-scrubber-track-hover);
  }
  .slider:not(.disabled):hover .thumb,
  .slider:has(input:focus-visible) .thumb,
  .slider:not(.disabled):has(input:active) .thumb,
  .gradient .thumb {
    opacity: 1;
    scale: 1;
  }
  .slider:not(.disabled):has(input:active) {
    --line: var(--jf-player-scrubber-track-drag);
  }
  .slider:has(input:focus-visible) {
    box-shadow: var(--jf-elevation-focus);
  }
  .disabled {
    opacity: 0.5;
  }
  .vertical {
    flex-direction: column;
    width: 24px;
    height: auto;
  }
  .vertical .line {
    width: var(--line);
    height: auto;
    transition: width var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .vertical .played {
    translate: 0 calc((1 - var(--fraction)) * 100%);
  }
  .vertical .rail {
    translate: 0 calc(var(--fraction) * -100%);
  }
  .vertical .thumb {
    top: 100%;
    left: 50%;
  }
  .vertical input {
    writing-mode: vertical-lr;
    direction: rtl;
    touch-action: pan-x;
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
    appearance: none;
    -webkit-appearance: none;
    background: none;
    touch-action: pan-y;
  }
  input:disabled {
    cursor: default;
  }
  /* A hairline native thumb, so a press anywhere maps to the value the line shows there. */
  .vertical input::-webkit-slider-thumb {
    width: 24px;
    height: 1px;
  }
  .vertical input::-moz-range-thumb {
    width: 24px;
    height: 1px;
  }
  input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 1px;
    height: 24px;
  }
  input::-moz-range-thumb {
    width: 1px;
    height: 24px;
    border: 0;
  }
  @media (pointer: coarse) {
    .slider,
    .slider:not(.disabled):hover,
    .slider:has(input:focus-visible) {
      --line: var(--jf-player-scrubber-track-touch);
    }
    .slider:not(.disabled):has(input:active) {
      --line: var(--jf-player-scrubber-track-touch-drag);
    }
    .slider:not(.gradient) .thumb {
      display: none;
    }
  }
</style>
