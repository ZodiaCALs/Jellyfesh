// Sample content for the promo. Every artist, album, song, lyric line, comment and account
// here is invented for this video; the covers are abstract gradients made by
// tools/make_assets.py. Nothing is taken from real releases, services or people.

window.CONTENT = {
  albums: {
    'low-tide': { title: 'Low Tide Lanterns', artist: 'Juniper Atlas', year: 2026 },
    glasshouse: { title: 'Glasshouse Summer', artist: 'Marlowe Quay', year: 2026 },
    'night-ferry': { title: 'Night Ferry Postcards', artist: 'Elm & Ember', year: 2025 },
    'northern-arcade': { title: 'Northern Arcade', artist: 'Northbound Echo', year: 2026 },
    saltglass: { title: 'Saltglass', artist: 'Violet Harbour', year: 2024 },
    afterglow: { title: 'Afterglow Avenue', artist: 'The Lumen Choir', year: 2026 },
    weightless: { title: 'Weightless Rooms', artist: 'Arlo Meridian', year: 2025 },
    copper: { title: 'Copper Coastlines', artist: 'Odessa Bloom', year: 2026 },
    greenhouse: { title: 'Midnight Greenhouse', artist: 'Saltwater Static', year: 2025 },
    'signal-fires': { title: 'Signal Fires', artist: 'Fern & Forsythe', year: 2026 },
    'moth-light': { title: 'Moth Light', artist: 'Ivory Tides', year: 2024 },
    velvet: { title: 'Velvet Static', artist: 'Cassia Drift', year: 2026 },
  },

  // AI Lyrics: a song with no lyrics, for which AI Lyrics makes word-timed ones.
  aiSong: {
    title: 'Tidewater Hours',
    album: 'low-tide',
    lines: [
      'Salt on the window, gold on the floor',
      'You left the morning by the door',
      'I hum the tide back, line by line',
      'Until your voice catches up with mine',
    ],
    engine: 'Whisper Base on this device',
  },

  // The lyrics bar and Desktop Lyrics.
  barSong: {
    title: 'Hold the Light',
    album: 'night-ferry',
    line: 'Hold the light a little longer',
    desktop: ['Let the quiet city hum along', 'Every window keeps a little song'],
  },

  // Customize: Now Playing while the look changes.
  lookSong: {
    title: 'Colour Runs',
    album: 'velvet',
    lines: [
      'We were glass in the August heat',
      'Every colour running down the street',
      'Turn it up and let it shine',
      'On the summer we left behind',
    ],
  },

  // Discover on an invented source.
  source: { name: 'Sample Source', account: 'Sam' },
  forYou: ['northern-arcade', 'saltglass', 'copper', 'weightless', 'greenhouse', 'velvet', 'moth-light'],
  charts: [
    ['Colour Runs', 'Cassia Drift', 'velvet', '3:31'],
    ['Slow Satellites', 'Northbound Echo', 'northern-arcade', '4:12'],
    ['Tidewater Hours', 'Juniper Atlas', 'low-tide', '3:48'],
    ['Lilac Wire', 'Violet Harbour', 'saltglass', '3:05'],
    ['Ember Avenue', 'The Lumen Choir', 'afterglow', '3:57'],
  ],
  recentlyAdded: ['afterglow', 'signal-fires', 'night-ferry', 'low-tide', 'glasshouse', 'copper', 'saltglass'],

  // Get Info for a source's song.
  info: {
    about: [
      ['Title', 'Slow Satellites'],
      ['Artist', 'Northbound Echo'],
      ['Album', 'Northern Arcade'],
      ['Year', '2026'],
      ['Genre', 'Dream Pop'],
      ['Composer', 'R. Calloway'],
      ['Length', '4:12'],
    ],
    audio: [
      ['Quality', 'Hi-Res Lossless'],
      ['Format', 'FLAC · 24-bit · 96 kHz · Stereo'],
      ['Bitrate', '2,904 kbit/s'],
      ['Size', '91.5 MB'],
      ['Source', 'Sample Source'],
    ],
  },

  // Comments on a source's song (read-only in the app).
  comments: [
    ['Mira L.', 'Nov 12, 2026', '2,184', 'The bridge at 2:40 gets me every single time.'],
    ['tidepool', 'Nov 9, 2026', '1,032', 'Played this on the night bus home. Perfect.'],
    ['Jonas', 'Nov 2, 2026', '846', 'That bass line under the second chorus!'],
    ['ferrylights', 'Oct 28, 2026', '512', 'Saving this one for long drives.'],
  ],
};

// ---------- The v0.1.0 "Overture" film (scene-v0.1.0/) ----------
// More invented albums (abstract covers from tools/make_assets.py), and the film's songs, lyric
// lines, playlists, accounts and servers, all made up. The servers' addresses are in
// 192.0.2.0/24, a block kept for documentation (RFC 5737) that no real server uses, so the QR
// code on screen leads nowhere.
Object.assign(window.CONTENT.albums, {
  'tin-roof': { title: 'Tin Roof Weather', artist: 'The Gable Hours', year: 2026 },
  'paper-moons': { title: 'Paper Moons', artist: 'Odile & the Orchard', year: 2026 },
  'citrus-hour': { title: 'Citrus Hour', artist: 'Marigold Static', year: 2025 },
  'slow-orbit': { title: 'Slow Orbit', artist: 'Kestrel Bay', year: 2026 },
  fernlight: { title: 'Fernlight', artist: 'Aster Holm', year: 2026 },
  'glass-kites': { title: 'Glass Kites', artist: 'Miro Hale', year: 2025 },
});

window.CONTENT.overture = {
  // Accounts and servers.
  jellyfin: { account: 'sam', server: 'http://192.0.2.10:8096', code: '482 913' },
  navidrome: { account: 'robin', other: 'sam', server: 'http://192.0.2.24:4533' },

  // Radio: liked songs, then the songs Radio finds, a few at a time.
  favourites: [
    ['Tidewater Hours', 'low-tide', '3:48'],
    ['Lilac Wire', 'saltglass', '3:05'],
    ['Paper Moons', 'paper-moons', '3:36'],
    ['Slow Satellites', 'northern-arcade', '4:12'],
    ['Colour Runs', 'velvet', '3:31'],
  ],
  radio: [
    ['Low Light Ferry', 'night-ferry', '3:52'],
    ['Undertow Letters', 'low-tide', '4:05'],
    ['Kites Over Water', 'glass-kites', '3:27'],
    ['Lilac Wire', 'saltglass', '3:05'],
    ['Fernlight', 'fernlight', '3:44'],
    ['Copper Morning', 'copper', '3:18'],
    ['Rain on Tin', 'tin-roof', '4:21'],
    ['Second Orbit', 'slow-orbit', '3:59'],
    ['Weightless', 'weightless', '3:33'],
  ],

  // For You: Because You Played shelves.
  becauseYouPlayed: [
    ['Juniper Atlas', ['low-tide', 'paper-moons', 'glass-kites', 'saltglass', 'fernlight', 'weightless', 'night-ferry']],
    ['Cassia Drift', ['velvet', 'citrus-hour', 'afterglow', 'glasshouse', 'signal-fires', 'copper', 'moth-light']],
  ],
  // Discover on a Navidrome server.
  discover: {
    recentlyAdded: ['slow-orbit', 'tin-roof', 'citrus-hour', 'fernlight', 'glass-kites', 'paper-moons', 'northern-arcade'],
    mostPlayed: [
      ['Second Orbit', 'slow-orbit', '3:59'],
      ['Rain on Tin', 'tin-roof', '4:21'],
      ['Citrus Hour', 'citrus-hour', '3:12'],
      ['Kites Over Water', 'glass-kites', '3:27'],
    ],
    random: ['moth-light', 'greenhouse', 'afterglow', 'velvet', 'copper', 'signal-fires', 'saltglass'],
  },

  // AI Lyrics: a song without lyrics.
  aiSong: {
    title: 'Paper Moons',
    album: 'paper-moons',
    lines: [
      'Fold the night into a paper moon',
      'Hang it where the morning comes too soon',
      'Every crease a place we used to know',
      'Light it up and let the river glow',
    ],
    engine: 'Whisper Base on this device',
  },
  // The lyrics bar and Desktop Lyrics.
  barSong: {
    title: 'Second Orbit',
    album: 'slow-orbit',
    line: 'We go round and round the quiet sun',
    desktop: ['Count the satellites before we sleep', 'Every one a promise that we keep'],
  },
  // Customize.
  lookSong: {
    title: 'Citrus Hour',
    album: 'citrus-hour',
    lines: ['Pour the summer in a tall glass', 'Watch the afternoon go slowly past', 'Turn the music up to something bright', 'Hold the hour till it turns to light'],
  },
  // The Mac's Now Playing.
  macSong: { title: 'Kites Over Water', album: 'glass-kites', lines: ['Paper wings above the harbour wall', 'Hold the string and never let them fall'] },

  // Search by source.
  search: {
    query: 'orbit',
    songs: [
      ['Second Orbit', 'slow-orbit', '3:59'],
      ['Orbit Lights', 'northern-arcade', '3:41'],
      ['Low Orbit Lullaby', 'glass-kites', '2:58'],
    ],
    albums: ['slow-orbit', 'northern-arcade', 'weightless', 'night-ferry'],
  },

  // Downloads: the song a file name is made for.
  download: { album: 'low-tide', title: 'Tidewater Hours', track: '03', format: 'flac' },

  // AI Sorting: a playlist and its groups.
  playlist: { name: 'Late Night Drive', songs: 28 },
  languageGroups: [['English', 14], ['Japanese', 6], ['Korean', 3], ['Chinese', 3], ['Cantonese', 1], ['Unknown Language', 1]],
  moodGroups: [['Calm', 9], ['Romantic', 7], ['Upbeat', 6], ['Sad', 4], ['Instrumental', 2]],

  // Jellyfesh Pro: an invented code (codes are checked against the owner's list; this is not one).
  proCode: '7KQ2M-XW4RD-PN8TB-3HJ6F',
};
