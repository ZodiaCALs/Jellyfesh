<script lang="ts">
  // The capsule on phones and narrow windows (under 900 px; docs/ui.md calls it the capsule, the
  // look the mini-player style): a floating Veil capsule with the artwork, the title (and the
  // artist under it), play and next (docs/ui.md, "The player bar and the mini player"), never
  // accent-filled (COL-04). Its progress is a straight 2 px line along the capsule's bottom edge,
  // inset by the capsule's radius so it lies on the straight part (v0.0.4; it replaces the ring).
  // The line redraws only when it moves by a device pixel, never per frame, never while paused or
  // inactive. The rows' heart sits between the title and play (v0.0.10), for any song but a
  // dropped file.
  import { untrack } from 'svelte';
  import { anew } from '../lib/anew.svelte';
  import { useApp } from '../lib/app';
  import { turns } from '../lib/motion';
  import { nextDrawUs } from '../lib/drawing/steps';
  import { Ticker } from '../lib/drawing/ticker';
  import { t } from '../lib/i18n/index.svelte';
  import { playingHeart } from '../lib/items';
  import { toast } from '../lib/state/toast.svelte';
  import HeartGlyph from './HeartGlyph.svelte';
  import Icon from './Icon.svelte';
  import PlayGlyph from './PlayGlyph.svelte';

  // Floating (the look's mini-player style, ADR-0020): a smaller capsule at the end corner.
  let { active = true, floating = false }: { active?: boolean; floating?: boolean } = $props();
  const app = useApp();
  const { player, nav, theme } = app;
  const row = $derived(player.current);
  const heart = $derived(row ? (void app.collections.hearts, playingHeart(app, row, toast)) : null);
  let fraction = $state(0);
  let line: HTMLSpanElement | undefined = $state();
  let width = $state(0);

  const ticker = new Ticker((us) => {
    const duration = player.durationMs;
    if (!duration) {
      fraction = 0;
      return null;
    }
    const durationUs = BigInt(Math.round(duration * 1000));
    fraction = Math.min(1, Number(us) / Number(durationUs));
    return nextDrawUs(us, durationUs, width, devicePixelRatio, false);
  });
  $effect(() => {
    const anchor = player.anchor;
    untrack(() => ticker.set(anchor));
  });
  $effect(() => {
    void player.durationMs;
    void width;
    untrack(() => ticker.tick());
  });
  $effect(() => {
    const shown = active;
    untrack(() => ticker.setActive(shown));
  });
  $effect(() => () => ticker.destroy());

  $effect(() => {
    const element = line;
    if (!element) return;
    const observer = new ResizeObserver((entries) => {
      width = entries[entries.length - 1].contentRect.width;
    });
    observer.observe(element);
    return () => observer.disconnect();
  });

  // The next song's cover and names come from the side it is on (src/lib/motion.ts).
  const song = anew(() => row?.uid);
  const cover = anew(() => theme.artwork);
  const way = () => player.way;
  const art = turns((p) => p.song.cover, way);
  const words = turns((p) => p.song.names, way);

  const status = $derived(
    player.waitingForPlay
      ? t('Press play to resume')
      : player.playing
        ? (row?.artist ?? t('Unknown Artist'))
        : t('Pause, {percent} % played', { percent: Math.round(fraction * 100) }),
  );
</script>

{#if row}
  <div class="mini glass-veil" class:floating role="region" aria-label={t('Now Playing')}>
    <button class="open" onclick={() => nav.openNowPlaying()} aria-label={t('Open Now Playing')}>
      <span class="art">
        {#each cover.shown.is ? [cover.shown] : [] as picture (picture)}
          <img src={picture.is} alt="" decoding="sync" referrerpolicy="no-referrer" use:art.enters out:art.goes />
        {/each}
      </span>
      <span class="words">
        {#key song.shown}
          <span class="text" use:words.enters out:words.goes>
            <span class="title">{row.title}</span>
            <span class="second">{player.playing ? (row.artist ?? t('Unknown Artist')) : status}</span>
          </span>
        {/key}
      </span>
    </button>
    {#if heart}
      <button class="icon-button in-row heart" class:on={heart.on} aria-label={heart.label} title={heart.hint} onclick={heart.toggle}>
        <HeartGlyph on={heart.on} />
      </button>
    {/if}
    <button
      class="icon-button in-bar play"
      aria-label={player.playing ? t('Pause') : t('Play')}
      title={t('Play or pause')}
      onclick={() => player.toggle()}
    >
      <PlayGlyph playing={player.playing} />
    </button>
    <button class="icon-button in-bar next" aria-label={t('Next')} title={t('Next')} onclick={() => player.next()}>
      <Icon name="next" />
    </button>
    <span class="progress" bind:this={line} aria-hidden="true">
      <span class="played" style:translate="{(fraction - 1) * 100}% 0"></span>
    </span>
  </div>
{/if}

<style>
  .mini.floating {
    align-self: flex-end;
    width: min(360px, 100%);
    box-shadow: var(--jf-elevation-shadow-3);
  }
  .mini {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    height: var(--jf-player-mini-height);
    width: min(560px, 100%);
    padding: 0 10px 0 var(--jf-space-s2);
    overflow: hidden;
    border-radius: var(--jf-radius-r-full);
    pointer-events: auto;
  }
  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--jf-space-s3);
    height: 52px;
    padding: 0 var(--jf-space-s2) 0 4px;
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: pointer;
  }
  .art {
    flex: none;
    width: var(--jf-artwork-size-mini);
    height: var(--jf-artwork-size-mini);
    border-radius: var(--jf-radius-r-full);
    overflow: hidden;
    background: linear-gradient(135deg, var(--jf-aurora-1), var(--jf-aurora-2));
  }
  .art {
    position: relative;
  }
  /* Two lie here while a new song's comes and the last one goes. */
  .art img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .words {
    display: grid;
    min-width: 0;
  }
  .text {
    grid-area: 1 / 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .title,
  .second {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title {
    font-size: calc(14px * var(--jf-text-scale, 1));
    font-weight: 600;
    color: var(--jf-ink-90);
  }
  .second {
    font-size: calc(12px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .play,
  .next {
    color: var(--jf-ink-90);
  }
  .open:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  /* Along the bottom edge, between the ends' curves (the capsule's radius is half its height). */
  .progress {
    position: absolute;
    bottom: 0;
    inset-inline: calc(var(--jf-player-mini-height) / 2);
    height: var(--jf-player-mini-progress);
    overflow: hidden;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-ink-10);
  }
  .played {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--jf-ink-70);
  }
</style>
