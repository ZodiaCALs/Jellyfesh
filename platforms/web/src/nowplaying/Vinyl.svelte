<script lang="ts">
  // Now Playing's vinyl record (ADR-0038 §4), in place of the artwork while the look says so: a
  // #141416 disc with hairline grooves of white at vinyl.groove-alpha every vinyl.groove-step of
  // the diameter (at least 2 px apart), from the label to just inside the rim, and the cover as a round label
  // (vinyl.label of the diameter) with a spindle hole (vinyl.hole). It turns once every vinyl.turn
  // (10 s) while music plays: a CSS animation of the transform only, which the compositor runs, so
  // nothing is laid out again and no script runs per frame. Paused, animation-play-state holds it
  // where it is, and it goes on from there; with reduced motion it does not turn.
  let { url, label, playing }: { url: string | null; label: string; playing: boolean } = $props();
</script>

<div class="vinyl" role="img" aria-label={label}>
  <div class="disc" class:turning={playing}>
    <div class="label">
      {#if url}<img src={url} alt="" referrerpolicy="no-referrer" />{/if}
    </div>
    <div class="hole"></div>
  </div>
</div>

<style>
  .vinyl {
    --disc: #141416;
    border-radius: 50%;
    box-shadow: var(--jf-elevation-shadow-3);
  }
  .disc {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    background:
      /* The disc's colour over the grooves inside the label's edge and at the rim. */
      radial-gradient(
        circle closest-side,
        var(--disc) 0 calc(var(--jf-vinyl-label, 0.42) * 100% + 4%),
        transparent 0 96%,
        var(--disc) 0
      ),
      /* A hairline ring every groove-step of the diameter (twice that of the radius), at least 2 px
         apart so a small record's rings do not run together. */
      repeating-radial-gradient(
        circle closest-side,
        transparent 0 calc(max(var(--jf-vinyl-groove-step, 0.012) * 200%, 2px) - 1px),
        rgb(255 255 255 / var(--jf-vinyl-groove-alpha, 0.07)) 0 max(var(--jf-vinyl-groove-step, 0.012) * 200%, 2px)
      ),
      var(--disc);
    animation: jf-vinyl-turn var(--jf-vinyl-turn, 10000ms) linear infinite paused;
    will-change: transform;
  }
  .disc.turning {
    animation-play-state: running;
  }
  :global(:root[data-motion='reduced']) .disc {
    animation: none;
  }
  .label {
    position: absolute;
    inset: calc((1 - var(--jf-vinyl-label, 0.42)) * 50%);
    overflow: hidden;
    border-radius: 50%;
    background: var(--jf-fill);
  }
  .label img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .hole {
    position: absolute;
    inset: calc((1 - var(--jf-vinyl-hole, 0.03)) * 50%);
    border-radius: 50%;
    background: var(--disc);
  }
  @keyframes jf-vinyl-turn {
    to {
      transform: rotate(1turn);
    }
  }
</style>
