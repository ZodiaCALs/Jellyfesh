<script lang="ts" module>
  // The picture each item was last drawn with: the page an album opens, and a page shown again, have theirs in
  // their first frame, and a larger one takes its place when it has loaded.
  const last = new Map<string, string>();
  const KEPT = 600;
  function remember(key: string, url: string) {
    last.delete(key);
    last.set(key, url);
    if (last.size > KEPT) last.delete(last.keys().next().value!);
  }

  // One observer for every thumbnail: artwork is asked for only once a row is near the screen.
  const waiting = new Map<Element, () => void>();
  let observer: IntersectionObserver | null = null;
  function observe(element: Element, visible: () => void): () => void {
    observer ??= new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          waiting.get(entry.target)?.();
          waiting.delete(entry.target);
          observer?.unobserve(entry.target);
        }
      },
      { rootMargin: '200px' },
    );
    waiting.set(element, visible);
    observer.observe(element);
    return () => {
      waiting.delete(element);
      observer?.unobserve(element);
    };
  }
</script>

<script lang="ts">
  import { useApp } from '../lib/app';
  import type { Item, ItemKind } from '../lib/core/types';
  import { scrolling } from '../lib/near.svelte';
  import { LIBRARY } from '../lib/state/library.svelte';
  import Icon from './Icon.svelte';

  let {
    plugin = null,
    item = null,
    src = null,
    size = 48,
    kind = 'Track',
    radius = 'list',
    alt = '',
  }: {
    plugin?: string | null;
    item?: Item | null;
    src?: string | null;
    size?: number;
    kind?: ItemKind;
    radius?: 'list' | 'grid' | 'hero';
    alt?: string;
  } = $props();

  const { sources, artworks, library } = useApp();
  let element: HTMLElement | undefined = $state();
  let resolved = $state<string | null>(null);
  let failed = $state(false);
  const shown = $derived(src ?? resolved);
  const key = $derived(item && plugin ? `${plugin}\u001f${item.kind}\u001f${item.id}` : null);
  /** The picture is there from the first frame; loaded since, it fades in over its placeholder. */
  let known = $state(false);
  let loaded = $state(false);
  let over = $state(false);
  /** It came while its list scrolls: at once. */
  let still = $state(false);

  $effect(() => {
    const target = element;
    const current = item;
    const from = plugin;
    const before = (key && last.get(key)) || null;
    resolved = before;
    known = before !== null;
    loaded = over = still = failed = false;
    if (!target || !current || src) return;
    let live = true;
    const stop = observe(target, () => {
      if (from === LIBRARY) {
        // The library's covers come from its own store.
        const url = current.artwork?.url;
        if (!url) return;
        void library.coverUrl(url).then((found) => {
          if (live) resolved = found;
        });
        return;
      }
      const owner = from ? sources.get(from) : undefined;
      void artworks
        .ref(owner, current, Math.min(1024, Math.round(size * devicePixelRatio)), () => live)
        .then((image) => (image ? artworks.url(image, owner?.relay ?? null) : null))
        .then((url) => {
          if (live) resolved = url;
        });
    });
    return () => {
      live = false;
      stop();
    };
  });

  function there() {
    loaded = true;
    if (!known && scrolling()) still = over = true;
    if (key && resolved) remember(key, resolved);
  }

  /** One kept from before may be gone: then it is asked for as any other. */
  function gone() {
    if (key && last.get(key) === shown) last.delete(key);
    if (known && !loaded) known = false;
    else failed = true;
  }

  const glyph = $derived(
    { Track: 'note', Album: 'album', Artist: 'artist', Playlist: 'playlist', Folder: 'folder' }[item?.kind ?? kind] ?? 'note',
  );
</script>

<span class="art {radius}" class:round={(item?.kind ?? kind) === 'Artist'} style:--size="{size}px" bind:this={element}>
  {#if !known && !over}
    <span class="placeholder" aria-hidden="true"><Icon name={glyph} size={Math.max(16, Math.round(size * 0.42))} /></span>
  {/if}
  {#if shown && !failed}
    <img
      class:coming={!known && !loaded}
      class:still
      src={shown}
      {alt}
      decoding={known ? 'sync' : 'async'}
      draggable="false"
      referrerpolicy="no-referrer"
      onload={there}
      ontransitionend={() => (over = true)}
      onerror={gone}
    />
  {/if}
</span>

<style>
  .art {
    position: relative;
    display: block;
    flex: none;
    width: var(--size);
    height: var(--size);
    overflow: hidden;
    background: var(--jf-fill);
    box-shadow: inset 0 0 0 1px var(--jf-line-soft);
  }
  .art.list {
    border-radius: var(--jf-artwork-radius-list);
  }
  .art.grid {
    border-radius: var(--jf-artwork-radius-grid);
  }
  .art.hero {
    border-radius: var(--jf-artwork-radius-hero);
  }
  .art.round {
    border-radius: var(--jf-radius-r-full);
  }
  img {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: opacity var(--mv-loaded);
  }
  img.coming {
    opacity: 0;
  }
  img.still {
    transition: none;
  }
  .placeholder {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--jf-ink-30);
    background: linear-gradient(135deg, var(--jf-aurora-1), var(--jf-aurora-2));
    opacity: 0.55;
  }
</style>
