// Jellyfesh v0.1.0 "Overture" promo, part 4: "And so much more." (a wall of every feature the
// film has no scene for, in six rows sliding past) and the end card.
(() => {
  'use strict';
  const { E, seg, lerp, el, $, $$, show, setStyle, esc, icon, fadeIn, appear } = K;

  // Every user-facing feature without a scene of its own (docs/releases, README, website, docs/ui.md).
  const ROWS = [
    [
      ['wave', 'Gapless playback', 'Albums play as one piece'],
      ['refresh', 'Crossfade', 'With Album Continuity'],
      ['volume-high', 'ReplayGain', 'Volume Levelling, by track or album'],
      ['sliders', '10-band equalizer', 'Presets, a preamp and a limiter'],
      ['devices', 'Output devices', 'Switch while playing'],
      ['note', 'Opus and AAC', 'Gapless at every join'],
      ['play', 'Resume Playback', 'Start where you left off'],
      ['mini-player', 'Mini player', 'Above your other windows; picture-in-picture on Android and in the browser'],
      ['keyboard', 'Keyboard shortcuts', 'The same keys on desktops and the web'],
      ['play', 'Media keys', 'And the system’s media controls'],
    ],
    [
      ['folder', 'Your own folders', 'Albums, artists, songs and playlists'],
      ['refresh', 'Watch Folders', 'The library updates itself'],
      ['search', 'Fast search', 'Even short Chinese and Japanese queries'],
      ['playlist', 'Recently Played', 'And Most Played'],
      ['heart', 'The heart on every row', 'And in the player bar'],
      ['more', 'Right-click menus', 'Play Next, Play Last, Add to Playlist…'],
      ['album', 'Go to Album', 'And Go to Artist, from any song'],
      ['file', 'CSV and M3U8', 'Import and export playlists, other services’ exports included'],
      ['file', 'Open Files…', 'Play files without adding them'],
      ['phone', 'Phone layout', 'Tabs on narrow screens'],
    ],
    [
      ['lyrics', 'LRC, TTML, WebVTT', 'Word-timed lyrics from your files and sources'],
      ['type', 'Translations', 'And romanization'],
      ['lyrics', 'Tap a line', 'And the song goes there'],
      ['type', 'Lyrics size', 'And alignment'],
      ['spark', 'Create Automatically', 'AI Lyrics for songs that start without them, with Pro'],
      ['image', 'Three backdrops', 'Artwork, Blurred Cover and Misty'],
      ['contrast', 'Colour from the cover', 'An aurora at the artwork’s hue'],
      ['sun', 'Light and dark', 'Or the same as your system'],
      ['spark', 'Accent colour', 'Follow the artwork, or pick a hue'],
      ['windows', 'Panel Material', 'Solid or Frosted'],
    ],
    [
      ['eye', 'Reduce Motion', 'And Transparency'],
      ['image', 'App icons', 'Pick yours on macOS, Windows and Android'],
      ['contrast', 'Misty 1.2', 'One edge, one shadow'],
      ['globe', 'Four languages', 'English, Simplified and Traditional Chinese, Japanese'],
      ['phone', 'Linux at phone size', 'Fits a 360 px window'],
      ['gauge', 'Light and quick', 'Nothing is drawn while nothing moves'],
      ['globe', 'Jellyfesh Web', 'Your folders, in the browser'],
      ['globe', 'A relay of your own', 'For services browsers can’t reach'],
      ['refresh', 'Check for Updates', 'Full releases only, from now on'],
      ['phone', 'Local Network', 'Android 17 asks before home servers'],
    ],
    [
      ['devices', 'Spotify', 'Jellyfesh as the remote, with Premium · beta'],
      ['sources', 'QQ Music', 'Charts and daily picks; songs open in QQ Music · beta'],
      ['sources', 'NetEase Cloud Music', 'Your playlists, streamed · beta'],
      ['comments', 'Comments', 'Where a source has them'],
      ['artist', 'Artist and album pages', 'For a source’s songs too'],
      ['heart', 'Your sources’ likes', 'Beside your own, offline too'],
      ['playlist', 'Save as Playlist…', 'Keep a copy of a source’s playlist'],
      ['external', 'Open in the service', 'Songs, albums, artists and playlists'],
      ['info', 'What each source gives', 'Listed on its page'],
      ['install', 'Install from File…', 'Add a plugin yourself'],
    ],
    [
      ['install', 'Downloads page', 'In progress, then by album'],
      ['refresh', 'Downloads keep going', 'They resume, retry and wait for a connection'],
      ['gauge', 'Download quality', 'Original, High, Normal or Low'],
      ['install', 'From unofficial plugins', 'Songs your account can already play'],
      ['play', 'Play offline', 'With the Downloaded mark'],
      ['refresh', 'Community plugin updates', 'A notice when a newer one ships'],
      ['shield', 'Sandboxed plugins', 'Each reaches only its own servers'],
      ['lock', 'Sign-ins in your keychain', 'Passwords are never stored'],
      ['eye', 'No account. No tracking.', 'And no analytics'],
      ['shield', 'Not Sorted', 'Songs a service keeps out of AI'],
      ['shield', 'Kept as terms allow', 'Nothing stored where a service asks'],
    ],
  ];
  K.WALL = ROWS;

  // ===== 18. And so much more (bars 54–59) =====
  K.define('wall', (node, S, End, at) => {
    const hl = K.headline(node, { text: 'And so much more.', dark: false, size: 196, y: 410 });
    const TW = 440;
    const TH = 136;
    const GAP = 18;
    const TOP = 112;
    const wall = el('<div class="abs wall" style="inset:0"></div>');
    node.appendChild(wall);
    // A soft light behind the headline while the rows start to move; the rows' ends stay clear.
    const haze = el('<div class="abs wall-haze" style="inset:0"></div>');
    node.appendChild(haze);
    node.appendChild(hl);
    const rows = ROWS.map((tiles, r) => {
      const rowNode = el(`<div class="wall-row" style="top:${TOP + r * (TH + GAP)}px"></div>`);
      rowNode.innerHTML = tiles.map(([g, t1, t2]) => `<div class="tile" style="width:${TW}px;height:${TH}px"><div class="th"><span class="tg tg${r}">${icon(g, 22)}</span><span class="tt">${esc(t1)}</span></div><p class="ts">${esc(t2)}</p></div>`).join('');
      wall.appendChild(rowNode);
      const width = tiles.length * (TW + GAP) - GAP;
      return { node: rowNode, width, dir: r % 2 === 0 ? -1 : 1, tiles: $$(rowNode, '.tile') };
    });
    // The rows slide from under the headline to the end, each shown end to end: left-moving rows
    // from their first tile at the left edge to their last at the right, right-moving rows the
    // other way. The motion eases in and out, so the tiles at both ends rest a moment.
    const W0 = at(1.2);
    const W1 = End - 0.7;
    const RAMP = 0.12;
    const ramp = (x) => {
      x = K.clamp(x);
      const k = 1 / (2 * RAMP * (1 - RAMP));
      if (x < RAMP) return k * x * x;
      if (x > 1 - RAMP) return 1 - k * (1 - x) * (1 - x);
      return (x - RAMP / 2) / (1 - RAMP);
    };
    return (t) => {
      K.title(hl, t, at(0) + 0.05);
      const hOut = E.inout(seg(t, at(3.3), at(4.2)));
      setStyle(hl, 'opacity', (1 - hOut).toFixed(3));
      setStyle(hl, 'transform', `scale(${(1 + 0.3 * E.in(seg(t, at(3.3), at(4.2)))).toFixed(4)})`);
      show(hl, hOut < 1);
      const hz = E.fluid(seg(t, at(0.5), at(1.3))) * (1 - hOut);
      show(haze, hz > 0.001);
      setStyle(haze, 'opacity', hz.toFixed(3));
      const wIn = E.fluid(seg(t, at(0.8), at(1.8)));
      show(wall, wIn > 0.001);
      setStyle(wall, 'opacity', wIn.toFixed(3));
      setStyle(wall, 'transform', `scale(${lerp(1.06, 1, E.expo(seg(t, at(0.8), at(3)))).toFixed(4)})`);
      const u = ramp((t - W0) / (W1 - W0));
      rows.forEach((row, r) => {
        const travel = row.width - 1920 + 240;
        const p = row.dir < 0 ? u : 1 - u;
        const x = 120 - travel * p;
        setStyle(row.node, 'transform', `translate3d(${x.toFixed(1)}px, 0, 0)`);
        row.tiles.forEach((tile, i) => {
          const a = at(0.8) + r * 0.08 + (i % 5) * 0.04;
          setStyle(tile, 'opacity', E.fluid(seg(t, a, a + 0.6)).toFixed(3));
        });
      });
    };
  });

  // ===== 19. End card (bars 59–62) =====
  K.define('end', (node, S, End, at) => {
    const glow = el('<div class="abs" style="inset:0;background:radial-gradient(38% 42% at 50% 38%, rgba(141,183,255,0.22) 0%, transparent 70%)"></div>');
    node.appendChild(glow);
    const iconBox = el('<div class="abs end-icon"><img src="/website/assets/icon-ice.svg" alt=""></div>');
    node.appendChild(iconBox);
    const name = el(`<div class="hl-box on-dark" style="top:432px;left:0;width:1920px"><div class="hl" style="font-size:104px">${K.words('Jellyfesh')}</div></div>`);
    node.appendChild(name);
    const version = el(`<div class="hl-box on-dark" style="top:566px;left:0;width:1920px"><div class="hl-eyebrow" style="font-size:42px;gap:20px"><span class="reveal"><span class="grad-dark">v0.1.0</span></span><span class="reveal"><span style="color:rgba(247,248,252,0.92)">Overture</span></span></div></div>`);
    node.appendChild(version);
    const free = el(`<div class="hl-box on-dark" style="top:650px;left:0;width:1920px"><div class="hl-sub" style="font-size:38px">${K.words('Free for macOS, Windows, Linux and Android, and in your browser.')}</div></div>`);
    node.appendChild(free);
    const url = el('<div class="end-url">zodiacals.github.io/Jellyfesh</div>');
    node.appendChild(url);
    const legal = el(`<div class="end-legal"><p>Screens are simulated with sample songs and artwork. Features as of v0.1.0; some vary by platform and device.</p><p>AI Lyrics, AI Sorting and Customize need Jellyfesh Pro. Service plugins are in beta and need your own accounts.</p><p>The platforms and services named belong to their owners; Jellyfesh isn’t affiliated with them.</p></div>`);
    node.appendChild(legal);
    const black = el('<div class="abs" style="inset:0;background:#000"></div>');
    node.appendChild(black);
    return (t) => {
      const i = E.spring(seg(t, at(0.3), at(1.5)));
      setStyle(iconBox, 'opacity', E.fluid(seg(t, at(0.3), at(1))).toFixed(3));
      setStyle(iconBox, 'transform', `scale(${(0.84 + 0.16 * i).toFixed(4)})`);
      setStyle(glow, 'opacity', fadeIn(t, at(0.3), 1.2, E.soft).toFixed(3));
      K.riseWords(name, t, at(1), 0.06, 0.8);
      K.title(version, t, at(1.6));
      K.title(free, t, at(2.2), { stagger: 0.03 });
      appear(url, E.fluid(seg(t, at(3), at(3.8))), { dy: 14, s0: 1 });
      appear(legal, E.fluid(seg(t, at(3.6), at(4.6))), { dy: 0, s0: 1 });
      const b = E.inout(seg(t, End - 1.3, End - 0.1));
      setStyle(black, 'opacity', b.toFixed(3));
    };
  });
})();
