<script lang="ts">
  // Style D's transport: shuffle and repeat as accent-soft circles when on; previous, play and
  // next grouped together, play an accent circle (the view's one accent fill, COL-04) whose play
  // and pause glyphs morph into each other (dur-2 Spring). In the player bar (`compact`) and in Now
  // Playing's dock (`dock`), on glass that is already there (MAT-06), so the group has none of its
  // own; the dock's play button is 54 px (66 px on phones).
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import Icon from './Icon.svelte';
  import PlayGlyph from './PlayGlyph.svelte';

  let { compact = false, dock = false }: { compact?: boolean; dock?: boolean } = $props();
  const { player } = useApp();
  const repeat = $derived(player.queue.repeat);
  const repeatLabel = $derived(repeat === 'one' ? t('Repeat one') : repeat === 'all' ? t('Repeat all') : t('Repeat, off'));
</script>

<div class="transport" class:compact class:dock>
  <button
    class="icon-button in-bar"
    aria-pressed={player.queue.shuffle}
    aria-label={player.queue.shuffle ? t('Shuffle, on') : t('Shuffle, off')}
    title={t('Shuffle')}
    onclick={() => player.setShuffle(!player.queue.shuffle)}
  >
    <Icon name="shuffle" />
  </button>
  <div class="capsule">
    <button class="icon-button skip" class:in-bar={compact} aria-label={t('Previous')} title={t('Previous')} onclick={() => player.previous()}>
      <Icon name="previous" />
    </button>
    <button
      class="play-button"
      class:busy={player.loading}
      aria-label={player.playing ? t('Pause') : t('Play')}
      title={t('Play or pause')}
      disabled={!player.current}
      onclick={() => player.toggle()}
    >
      <PlayGlyph playing={player.playing} size={compact ? 22 : dock ? 26 : 28} />
    </button>
    <button class="icon-button skip" class:in-bar={compact} aria-label={t('Next')} title={t('Next')} onclick={() => player.next()}>
      <Icon name="next" />
    </button>
  </div>
  <button
    class="icon-button in-bar"
    aria-pressed={repeat !== 'off'}
    aria-label={repeatLabel}
    title={t('Repeat')}
    onclick={() => player.cycleRepeat()}
  >
    <Icon name={repeat === 'one' ? 'repeat-one' : 'repeat'} />
  </button>
</div>

<style>
  .transport,
  .capsule {
    display: flex;
    align-items: center;
  }
  .compact {
    justify-content: center;
    gap: var(--jf-space-s2);
  }
  .dock {
    gap: 6px;
  }
  .capsule {
    gap: 4px;
  }
  .skip {
    color: var(--jf-ink-90);
  }
  .dock .play-button {
    --size: 54px;
  }
  .busy {
    opacity: 0.85;
  }
  /* Phones: the dock is a card; the transport spans it, play 66 px. */
  @media (max-width: 760px) {
    .dock {
      justify-content: space-between;
    }
    .dock .capsule {
      gap: var(--jf-space-s5);
    }
    .dock .play-button {
      --size: 66px;
    }
  }
</style>
