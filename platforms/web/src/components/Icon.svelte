<script lang="ts" module>
  // Misty glyphs (ICO-01, ICO-03): 24-unit grid, 1.75-unit round strokes, outlined at rest; the
  // few filled ones (play, pause) are media states. More's three dots are as wide as the strokes of
  // the others look. Decorative: the button around carries the label.
  const STROKE: Record<string, string> = {
    home: 'M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5h-5v5H5a1 1 0 0 1-1-1z',
    // For You: a four-point spark.
    spark: 'M12 3.5c.6 4.4 2.1 5.9 6.5 6.5-4.4.6-5.9 2.1-6.5 6.5-.6-4.4-2.1-5.9-6.5-6.5 4.4-.6 5.9-2.1 6.5-6.5zM18.5 15.5c.3 1.7.8 2.2 2.5 2.5-1.7.3-2.2.8-2.5 2.5-.3-1.7-.8-2.2-2.5-2.5 1.7-.3 2.2-.8 2.5-2.5z',
    search: 'M10.5 4a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM15.5 15.5 20 20',
    sources: 'M5 6.5h14v4H5zM5 13.5h14v4H5zM8 8.5h.01M8 15.5h.01',
    settings: 'M5 7h9M18 7h1M5 17h3M12 17h7M14 5v4M8 15v4M5 12h5M14 12h5M10 10v4',
    previous: 'M6 5v14M19 6l-10 6 10 6z',
    next: 'M18 5v14M5 6l10 6-10 6z',
    shuffle:
      'M3 7h3c1.7 0 3.2.9 4 2.3l3.9 5.4c.8 1.4 2.3 2.3 4 2.3H21M18 14l3 3-3 3M3 17h3c1 0 1.9-.3 2.7-.8M15.3 7.8c.8-.5 1.7-.8 2.7-.8H21M18 4l3 3-3 3',
    repeat: 'M4 12V9a3 3 0 0 1 3-3h12M16 3l3 3-3 3M20 12v3a3 3 0 0 1-3 3H5M8 21l-3-3 3-3',
    // Refresh (ADR-0044): an arc closing on its arrow.
    refresh: 'M19 12a7 7 0 1 1-2.05-4.95M19 4v4h-4',
    'repeat-one': 'M4 12V9a3 3 0 0 1 3-3h12M16 3l3 3-3 3M20 12v3a3 3 0 0 1-3 3H5M8 21l-3-3 3-3M11.5 10.5l1.5-1v5',
    'volume-low': 'M11 5 6 9H3v6h3l5 4zM16 9.5a3.5 3.5 0 0 1 0 5',
    'volume-high': 'M11 5 6 9H3v6h3l5 4zM16 9a4 4 0 0 1 0 6M19 6a8 8 0 0 1 0 12',
    mute: 'M11 5 6 9H3v6h3l5 4zM16 9.5l5 5M21 9.5l-5 5',
    lyrics: 'M5 5h14v10H10l-5 4zM9 9h6',
    queue: 'M4 6h16M4 12h16M4 18h10',
    info: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 11v5M12 8h.01',
    comments: 'M4 6.5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-4.5 3.5V16.5H6a2 2 0 0 1-2-2zM8 9h8M8 12.5h5',
    heart: 'M12 19.5s-7.5-4.6-7.5-9.7A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 7.5 2.8c0 5.1-7.5 9.7-7.5 9.7z',
    back: 'M15 5l-7 7 7 7',
    forward: 'M9 5l7 7-7 7',
    down: 'M5 9l7 7 7-7',
    more: 'M5.5 12h.01M12 12h.01M18.5 12h.01',
    close: 'M6 6l12 12M18 6 6 18',
    plus: 'M12 5v14M5 12h14',
    file: 'M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10A.5.5 0 0 1 6 20V4a.5.5 0 0 1 .5-.5zM14 3.5V8h4M9.5 13.5v3.5M9.5 17a1.5 1.5 0 1 1-1.5-1.5h1.5M9.5 13.5l4-1',
    album: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 10a2 2 0 1 1 0 4 2 2 0 0 1 0-4z',
    artist: 'M12 4a4 4 0 1 1 0 8 4 4 0 0 1 0-8zM4.5 20a7.5 7.5 0 0 1 15 0',
    playlist: 'M4 6h12M4 11h12M4 16h7M17 13v6.5M17 19.5a2 2 0 1 1-2-2h2M17 13l3.5-1',
    folder: 'M3.5 6.5a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1z',
    note: 'M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-2.5-2.5H9M19 16a2.5 2.5 0 1 1-2.5-2.5H19',
    check: 'M5 12.5l4.5 4.5L19 7.5',
    alert: 'M12 4 21 19.5H3zM12 10v4.5M12 17h.01',
    signout: 'M14 5h4a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-4M10 8l-4 4 4 4M6 12h9',
    install: 'M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14',
    qr: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2v2h-2zM18 18h2v2h-2zM14 18h2M18 14h2',
    globe: 'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM3.5 12h17M12 3.5c2.5 2.3 3.5 5.3 3.5 8.5s-1 6.2-3.5 8.5c-2.5-2.3-3.5-5.3-3.5-8.5s1-6.2 3.5-8.5z',
    key: 'M8 11a3.5 3.5 0 1 1 0 .01zM11.5 11H20M17 11v3M20 11v2.5',
    sort: 'M8 5v14M5 16l3 3 3-3M16 19V5M13 8l3-3 3 3',
    library: 'M5 4.5v15M9.5 4.5v15M14 5.5l4.5 13.5',
    'folder-plus': 'M3.5 6.5a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1zM12 10.5v5M9.5 13h5',
    // A plugin: a piece that fits beside others.
    puzzle:
      'M5 8a1 1 0 0 1 1-1h3.25v-.75a2.25 2.25 0 1 1 4.5 0V7H17a1 1 0 0 1 1 1v3.25h.5a2.25 2.25 0 1 1 0 4.5H18V19a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1z',
    // Unofficial plugins: a shield that asks for care.
    shield: 'M12 3.5l7 2.5v5.25c0 4.2-2.8 7.6-7 9.25-4.2-1.65-7-5.05-7-9.25V6zM12 8.5v4M12 15.75h.01',
    // The mini player: a small window in a corner of the screen.
    'mini-player': 'M3.5 5.5h17v13h-17zM12 11.5h6v4.5h-6z',
    // The device a remote source plays on: a screen and a speaker.
    devices: 'M3.5 5.5h11v8.5h-11zM6.5 18h5M9 14v4M16.5 8h4v10.5h-4zM18.5 15.5h.01',
    // The devices of an account: a laptop, a screen on its foot, a phone.
    laptop: 'M5.5 5.5h13v9.5h-13zM3.5 18.5h17',
    desktop: 'M4 4.5h16V16H4zM12 16v3.5M8.5 19.5h7',
    phone: 'M8 3.5h8a1 1 0 0 1 1 1v15a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1zM11 17.5h2',
    // Show Password, and Hide Password.
    eye: 'M3.5 12s3.2-6 8.5-6 8.5 6 8.5 6-3.2 6-8.5 6-8.5-6-8.5-6zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z',
    'eye-off': 'M3.5 12s3.2-6 8.5-6 8.5 6 8.5 6-3.2 6-8.5 6-8.5-6-8.5-6zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zM5 19 19 5',
    // Open in {Service}: out of the box, to another place.
    external: 'M13.5 4.5h6v6M19.5 4.5 11 13M17.5 13.5v5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1h5',
    // Radio: a point sending waves both ways.
    radio: 'M12 10.75a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5zM8.75 8.5a5 5 0 0 0 0 7M15.25 8.5a5 5 0 0 1 0 7M5.75 5.75a9 9 0 0 0 0 12.5M18.25 5.75a9 9 0 0 1 0 12.5',
    // Now Playing's vinyl record (ADR-0038): a disc, a groove on each side, and its label.
    vinyl:
      'M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zM16.2 7.8a6 6 0 0 1 1.8 4.2M7.8 16.2A6 6 0 0 1 6 12',
    // Show Translations: a character beside an A.
    translate: 'M4 5.5h7.5M7.75 4v1.5M5.5 5.5c.9 2.9 2.8 5 5.5 6M10 5.5c-.9 2.9-2.8 5-5.5 6M12.5 20l3.75-9 3.75 9M13.9 16.8h4.7',
  };
  const FILLED: Record<string, string> = {
    // A favourite (the heart, filled): a state, as play and pause are.
    'heart-filled': 'M12 19.5s-7.5-4.6-7.5-9.7A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 7.5 2.8c0 5.1-7.5 9.7-7.5 9.7z',
    play: 'M8 5.6v12.8a.9.9 0 0 0 1.4.8l10-6.4a.9.9 0 0 0 0-1.6l-10-6.4A.9.9 0 0 0 8 5.6z',
    pause: 'M7.7 5h2.4c.66 0 1.2.54 1.2 1.2v11.6c0 .66-.54 1.2-1.2 1.2H7.7c-.66 0-1.2-.54-1.2-1.2V6.2c0-.66.54-1.2 1.2-1.2zM14.1 5h2.4c.66 0 1.2.54 1.2 1.2v11.6c0 .66-.54 1.2-1.2 1.2h-2.4c-.66 0-1.2-.54-1.2-1.2V6.2c0-.66.54-1.2 1.2-1.2z',
  };
</script>

<script lang="ts">
  let { name, size = 20 }: { name: string; size?: number } = $props();
  const filled = $derived(name in FILLED);
</script>

<svg
  aria-hidden="true"
  focusable="false"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? 'currentColor' : 'none'}
  stroke={filled ? 'none' : 'currentColor'}
  stroke-width={name === 'more' ? 2.75 : 1.75}
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={filled ? FILLED[name] : (STROKE[name] ?? '')} />
</svg>
