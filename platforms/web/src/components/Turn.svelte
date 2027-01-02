<script lang="ts" generics="K extends string | number | null | undefined">
  // One thing in the place of another, as a panel's section changes (docs/ui.md, "Movement"; ADR-0056): the new
  // one is there at once, in the flow, and takes clicks and keys; it comes from the side it is on, while the one
  // before it goes the other way, out of the flow. `order` says where each stands among the others (its tab's
  // place), or `way` which side the new one comes from.
  import type { Snippet } from 'svelte';
  import { anew } from '../lib/anew.svelte';
  import { type Change, type Plan, setAside, turns } from '../lib/motion';
  import { scrollerOf } from '../lib/rows';

  let {
    at,
    order = 0,
    way,
    change = (p: Plan) => p.section,
    full = false,
    children,
  }: {
    /** What shows. */
    at: K;
    order?: number;
    way?: number;
    /** Which of the plan's movements it is. */
    change?: (plan: Plan) => Change;
    /** As high as what holds it. */
    full?: boolean;
    children: Snippet<[K]>;
  } = $props();

  let side = 1;
  // svelte-ignore state_referenced_locally
  let last = { at, order };
  // Before the page changes: which way the last one goes depends on the next.
  $effect.pre(() => {
    if (at === last.at) return;
    side = way ?? (order >= last.order ? 1 : -1);
    last = { at, order };
  });

  const now = anew(() => at);
  const turn = turns((p) => change(p), () => side);
  function goes(element: HTMLElement) {
    const transition = turn.goes(element);
    if (transition.duration) setAside(element, scrollerOf(element));
    return transition;
  }
</script>

<div class="turn" class:full>
  {#key now.shown}
    <div class="side" class:full use:turn.enters out:goes>{@render children(at)}</div>
  {/key}
</div>

<style>
  .turn {
    position: relative;
    min-width: 0;
  }
  .full {
    height: 100%;
  }
</style>
