//! NetEase Cloud Music (Unofficial): a community plugin for Jellyfesh.
//!
//! Not made, endorsed or supported by NetEase or by Jellyfesh. It speaks the
//! web player's own interface (the "weapi" endpoints of music.163.com),
//! re-implemented from the protocol, and plays only what the signed-in
//! account may play.
//!
//! * Sign-in: the web player's QR code, scanned with the NetEase Cloud Music
//!   app, or the cookie of a browser signed in at music.163.com ([`login`]).
//! * Search songs, albums, artists and playlists; the library: liked songs,
//!   own and saved playlists; a playlist's, an album's tracks, an artist's
//!   albums ([`catalog`]).
//! * Streams: only full tracks the account may play, at the level Jellyfesh
//!   asks for; never a preview in place of the song ([`stream`]).
//! * Library (API 1.3): the liked songs and the own and saved playlists for
//!   the app's Favourites and Playlists pages ([`catalog`]).
//! * Downloads (API 1.3): the same whole, plain file a stream would play,
//!   only for a song this account may play; never a preview, nothing
//!   decrypted ([`stream`]).
//! * Lyrics: word by word when NetEase has word timing (its YRC, converted
//!   to enhanced LRC in [`yrc`]), else synced lines; with NetEase's
//!   translation or romanisation they come as TTML with tracks of their own
//!   ([`ttml`], [`lyrics`]). Artwork at the size asked for.
//! * For You (`recommendations.for-user`): the account's daily picks.
//! * Discover (daily picks, recommended playlists, charts), details of
//!   songs, albums, artists and playlists, and their comments, read-only
//!   ([`discover`]).
//! * Requests: weapi encoding ([`weapi`], with the raw RSA step in
//!   [`rsa_raw`]), sent only to music.163.com; streams and pictures only from
//!   music.126.net subdomains. What was answered is kept in memory for a while
//!   ([`kept`], ADR-0053), so nothing is asked for twice.

mod api;
mod catalog;
mod credits;
mod discover;
mod items;
mod kept;
mod login;
mod lyrics;
mod model;
mod rsa_raw;
mod settings;
mod stream;
mod ttml;
mod weapi;
mod yrc;
#[cfg(test)]
mod yrc_golden;

use jf_plugin_sdk::prelude::*;
use serde_json::json;

use crate::items::Id;

struct NetEase;

/// Text for a plugin error, for people.
pub(crate) fn error_text(error: &PluginError) -> String {
    match error {
        PluginError::Unsupported => "Not supported.".into(),
        PluginError::AuthRequired => "Sign in again.".into(),
        PluginError::NotFound => "Not found.".into(),
        PluginError::InvalidInput(text)
        | PluginError::Network(text)
        | PluginError::Service(text)
        | PluginError::Internal(text) => text.clone(),
        PluginError::RateLimited => "NetEase Cloud Music is busy. Try again in a minute.".into(),
    }
}

/// The picture URL behind one of the plugin's items: the one the item came with, else its details'.
fn own_cover(id: Id<'_>, item: &Item) -> Result<Option<String>> {
    if let Some(picture) = item.artwork.as_ref().and_then(|a| api::picture_of(&a.url)) {
        return Ok(Some(picture));
    }
    Ok(match id {
        Id::Track(id) => catalog::song(id)?.picture.clone(),
        Id::Album(id) => catalog::album(id)?.facts.pic_url.clone(),
        Id::Artist(id) => {
            let artist = catalog::artist(id)?;
            artist.pic_url.clone().or_else(|| artist.img1v1_url.clone())
        }
        Id::Playlist(id) => catalog::playlist(id)?.facts.cover().map(str::to_owned),
        Id::Folder(_) => None,
    })
}

/// The picture URL for an item from another source, found by search.
fn foreign_cover(item: &Item) -> Result<Option<String>> {
    Ok(match item.kind {
        ItemKind::Track => catalog::find_song(item)?.and_then(|song| song.picture.clone()),
        ItemKind::Album => catalog::find_album(item)?.and_then(|a| a.pic_url),
        _ => None,
    })
}

impl Plugin for NetEase {
    fn capabilities() -> Vec<Capability> {
        vec![
            Capability::Auth,
            Capability::Search,
            Capability::Browse,
            Capability::ResolveStream,
            Capability::Lyrics,
            Capability::Artwork,
            Capability::Recommendations,
        ]
    }

    fn settings_changed(settings: &serde_json::Value) -> Result<()> {
        api::set_settings(settings::Settings::parse(settings)?);
        Ok(())
    }

    fn auth_begin(flow: Flow) -> Result<FlowStep> {
        login::begin(flow)
    }

    fn auth_poll(flow: Flow) -> Result<FlowStep> {
        login::poll(flow)
    }

    fn auth_submit(flow: Flow, _fields: Vec<FieldValue>) -> Result<FlowStep> {
        login::submit(flow)
    }

    fn logout() -> Result<()> {
        // End the session on NetEase too; the host deletes the stored
        // session and the cookies whatever this answers.
        if api::session().ok().flatten().is_some()
            && let Err(error) = api::call::<serde_json::Value>("/logout", json!({}))
        {
            jf_plugin_sdk::info!("signing out on NetEase did not work: {}", error_text(&error));
        }
        api::forget();
        Ok(())
    }

    fn search(query: String, filters: SearchFilters, page: PageRequest) -> Result<ItemPage> {
        catalog::search(&query, &filters, &page)
    }

    fn browse(node: Option<Item>, page: PageRequest) -> Result<ItemPage> {
        catalog::browse(node.as_ref(), &page)
    }

    fn resolve_stream(item: Item, quality: Quality) -> Result<StreamInfo> {
        stream::resolve(&item, stream::level_of(quality))
    }

    fn resolve_stream_at(item: Item, level: StreamLevel) -> Result<StreamInfo> {
        stream::resolve(&item, level)
    }

    fn download(item: Item, quality: DownloadQuality) -> Result<DownloadInfo> {
        stream::download(&item, quality)
    }

    fn lyrics(item: Item) -> Result<Option<LyricPayload>> {
        let id = match Id::parse(&item.id) {
            Some(Id::Track(id)) => id,
            Some(_) => return Err(PluginError::invalid_input("lyrics are for tracks")),
            None => match catalog::find_song(&item)? {
                Some(song) => song.id,
                None => return Ok(None),
            },
        };
        lyrics::of_song(id, api::settings().translations)
    }

    fn discover() -> Result<Vec<Shelf>> {
        discover::discover()
    }

    fn recommendations_for_user(page: PageRequest) -> Result<ItemPage> {
        discover::for_user(&page)
    }

    fn details(item: Item) -> Result<ItemDetails> {
        discover::details(&item)
    }

    fn comments(item: Item, page: PageRequest) -> Result<CommentPage> {
        discover::comments(&item, &page)
    }

    fn library_likes(kind: ItemKind, page: PageRequest) -> Result<ItemPage> {
        catalog::library_likes(kind, &page)
    }

    fn library_playlists(page: PageRequest) -> Result<PlaylistPage> {
        catalog::library_playlists(&page)
    }

    fn artwork(item: Item, size: u32) -> Result<Option<ImageRef>> {
        let cover = match Id::parse(&item.id) {
            Some(id) => own_cover(id, &item)?,
            None => foreign_cover(&item)?,
        };
        Ok(cover.and_then(|url| api::image(&url, size)))
    }
}

jf_plugin_sdk::export_plugin!(NetEase);

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_version_matches_the_crate() {
        let manifest = include_str!("../manifest.toml");
        let line = format!("version = \"{}\"", env!("CARGO_PKG_VERSION"));
        assert!(
            manifest.lines().any(|l| l == line),
            "manifest.toml must say {line}"
        );
    }

    #[test]
    fn manifest_is_not_official() {
        let manifest = include_str!("../manifest.toml");
        assert!(manifest.lines().any(|l| l == "official = false"));
        assert!(!manifest.contains("org.jellyfesh."));
        assert!(manifest.contains("(Unofficial)"));
    }
}
