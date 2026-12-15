<script lang="ts">
  // The Fluid backdrop (ADR-0039, Jellyfesh Pro): the artwork's first colour, then four soft glows
  // in its colours (--jf-fluid-0 … 3, set by the theme, which crossfades them between songs), each
  // a radial gradient painted once on a layer of its own. Each glow goes round the core's path
  // (jf_palette::FluidGlow: across once and up and down twice per period, growing and shrinking a
  // little) by three CSS animations of `translate` and `scale` with sine easing, so the compositor
  // moves the painted layers and nothing runs per frame on the page. Still under reduced motion;
  // paused while the page is hidden (the browser also stops drawing a hidden tab).
  import { onMount } from 'svelte';
  import type { FluidGlow, FluidSpec } from '../lib/core/types';
  import { fluidTiming } from '../lib/fluid';

  let { spec }: { spec: FluidSpec } = $props();
  let hidden = $state(false);

  onMount(() => {
    const update = () => (hidden = document.visibilityState === 'hidden');
    update();
    document.addEventListener('visibilitychange', update);
    return () => document.removeEventListener('visibilitychange', update);
  });

  function style(glow: FluidGlow): string {
    const t = fluidTiming(glow);
    return [
      `--x:${glow.x}`,
      `--y:${glow.y}`,
      `--r:${glow.radius}`,
      `--c:var(--jf-fluid-${glow.color})`,
      `--tx:${glow.travel_x}`,
      `--ty:${glow.travel_y}`,
      `--pulse:${glow.pulse}`,
      `--half:${t.half}ms`,
      `--quarter:${t.quarter}ms`,
      `--delay-x:${t.delayX}ms`,
      `--delay-y:${t.delayY}ms`,
      `--delay-s:${t.delayScale}ms`,
    ].join(';');
  }
</script>

<div class="fluid" class:paused={hidden} aria-hidden="true">
  {#each spec.glows as glow, i (i)}
    <div class="glow" style={style(glow)}>
      <div class="across"><div class="up"><div class="paint"></div></div></div>
    </div>
  {/each}
</div>

<style>
  .fluid {
    position: absolute;
    inset: 0;
    overflow: hidden;
    container-type: size;
    background: var(--jf-fluid-0, var(--jf-sky));
  }
  .glow {
    position: absolute;
    left: calc(var(--x) * 100%);
    top: calc(var(--y) * 100%);
  }
  .across {
    animation: jf-fluid-across var(--half) cubic-bezier(0.37, 0, 0.63, 1) var(--delay-x) infinite alternate;
  }
  .up {
    animation: jf-fluid-up var(--quarter) cubic-bezier(0.37, 0, 0.63, 1) var(--delay-y) infinite alternate;
  }
  .paint {
    position: absolute;
    left: calc(var(--r) * -100cqmax);
    top: calc(var(--r) * -100cqmax);
    width: calc(var(--r) * 200cqmax);
    height: calc(var(--r) * 200cqmax);
    border-radius: 50%;
    /* The core's stops (jf_palette::FLUID_STOPS): soft enough that no blur is needed. */
    background: radial-gradient(
      closest-side,
      var(--c) 0%,
      color-mix(in srgb, var(--c) 78%, transparent) 35%,
      color-mix(in srgb, var(--c) 26%, transparent) 70%,
      transparent 100%
    );
    will-change: scale;
    animation: jf-fluid-pulse var(--half) cubic-bezier(0.37, 0, 0.63, 1) var(--delay-s) infinite alternate;
  }
  .paused :is(.across, .up, .paint) {
    animation-play-state: paused;
  }
  :global(:root[data-motion='reduced']) .fluid :is(.across, .up, .paint),
  :global(:root[data-ambient='still']) .fluid :is(.across, .up, .paint) {
    animation: none;
  }
  @keyframes jf-fluid-across {
    from {
      translate: calc(var(--tx) * 100cqmax) 0;
    }
    to {
      translate: calc(var(--tx) * -100cqmax) 0;
    }
  }
  @keyframes jf-fluid-up {
    from {
      translate: 0 calc(var(--ty) * 100cqmax);
    }
    to {
      translate: 0 calc(var(--ty) * -100cqmax);
    }
  }
  @keyframes jf-fluid-pulse {
    from {
      scale: calc(1 + var(--pulse));
    }
    to {
      scale: calc(1 - var(--pulse));
    }
  }
</style>
