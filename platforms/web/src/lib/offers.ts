// "What {Service} Gives Jellyfesh" at the end of a source's page (docs/ui.md; ADR-0029 §4): the
// core's offers (jf-web's source_offers: the manifest's capabilities and levels, less the lists
// the source answered `unsupported` for, for the active account), one line each in the spec's
// words; and the update notice of a community plugin older than this release's copy (§5).

import type { App } from './app';
import type { Quality, StreamingQuality } from './core/types';
import { levelName } from './details';
import { t } from './i18n/index.svelte';
import type { Plugin } from './plugins/host';

type Offer =
  | 'Search'
  | 'LikedSongs'
  | 'LikedAlbums'
  | 'LikedArtists'
  | 'Playlists'
  | 'Recommendations'
  | 'Discover'
  | 'Lyrics'
  | 'Comments'
  | 'Details'
  | 'Downloads'
  | 'QualityLevels'
  | 'RemotePlayback';

const LEVELS: Record<Quality, StreamingQuality> = {
  Master: 'master',
  HiRes: 'hi_res',
  Lossless: 'lossless',
  High: 'high',
  Normal: 'normal',
  Low: 'low',
};

/** One offer in words. */
export function offerLine(offer: Offer, service: string, best: Quality | null): string {
  switch (offer) {
    case 'Search':
      return t('Songs, albums, artists and playlists in Search');
    case 'LikedSongs':
      return t('Your liked songs');
    case 'LikedAlbums':
      return t('Your liked albums');
    case 'LikedArtists':
      return t('Your followed artists');
    case 'Playlists':
      return t('Your playlists');
    case 'Recommendations':
      return t('Recommendations in For You');
    case 'Discover':
      return t('Its own Discover page');
    case 'Lyrics':
      return t('Lyrics');
    case 'Comments':
      return t('Comments');
    case 'Details':
      return t('Details about songs, albums and artists');
    case 'Downloads':
      return t('Downloads');
    case 'QualityLevels':
      return t('Streaming up to {level}', { level: levelName(LEVELS[best ?? 'Lossless']) });
    case 'RemotePlayback':
      return t('Plays on {service}’s own apps and devices', { service });
  }
}

/** The lines of "What {Service} Gives Jellyfesh", in the core's order (none until its package is read). */
export function offerLines(app: App, plugin: Plugin): string[] {
  const info = plugin.info;
  if (!info) return [];
  const unsupported = app.sourceLibraries.all.find((source) => source.plugin === plugin.id)?.unsupported ?? [];
  const answer = JSON.parse(
    app.jf.source_offers(
      JSON.stringify(info.capabilities),
      JSON.stringify(info.content_policy.qualities ?? []),
      info.playback_mode === 'Remote',
      JSON.stringify(unsupported),
    ),
  ) as { offers: Offer[]; best: Quality | null };
  return answer.offers.map((offer) => offerLine(offer, plugin.name, answer.best));
}

/** "A newer version ({update}) is in Jellyfesh's Community Plugins.", for an older community plugin. */
export function updateNotice(app: App, plugin: Plugin): string | null {
  if (plugin.official) return null;
  const version = plugin.info?.version ?? plugin.entry.version;
  const update = version ? app.jf.community_update(plugin.id, version) : undefined;
  return update ? t('A newer version ({update}) is in Jellyfesh’s Community Plugins.', { update }) : null;
}
