//! What a source gives Jellyfesh, and the downloads and updates of community
//! plugins (ADR-0029 §3–§5), as the core decides them, for Jellyfesh Web.
//!
//! * [`offers`]: the lines of "What {Service} Gives Jellyfesh", in the
//!   core's order: the manifest's capabilities and levels, less the lists
//!   of likes and playlists the source answered `unsupported` for.
//! * [`plain_audio`] and [`is_preview`]: a community download must be a
//!   plain audio file Jellyfesh plays (never a protected one) and the whole
//!   song (never a preview shorter than half its listed length).
//! * [`newer`]: this build's version of a community plugin, when an
//!   installed copy is older.

use jf_plugin_model::{Capability, Quality};
use serde::Serialize;

use crate::source_library::Part;

/// One line of "What {Service} Gives Jellyfesh" (the core's `SourceOffer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Offer {
    Search,
    LikedSongs,
    LikedAlbums,
    LikedArtists,
    Playlists,
    Recommendations,
    Discover,
    Lyrics,
    Comments,
    Details,
    Downloads,
    QualityLevels,
    RemotePlayback,
}

/// What a source gives Jellyfesh, in the core's order.
pub fn offers(
    capabilities: &[Capability],
    qualities: &[Quality],
    remote: bool,
    unsupported: &[Part],
) -> Vec<Offer> {
    let has = |c: Capability| capabilities.contains(&c);
    let library = has(Capability::Library);
    let list = |part: Part| library && !unsupported.contains(&part);
    [
        (Offer::Search, has(Capability::Search)),
        (Offer::LikedSongs, list(Part::LikedSongs)),
        (Offer::LikedAlbums, list(Part::LikedAlbums)),
        (Offer::LikedArtists, list(Part::LikedArtists)),
        (Offer::Playlists, list(Part::Playlists)),
        (Offer::Recommendations, has(Capability::Recommendations)),
        (Offer::Discover, has(Capability::Discover)),
        (Offer::Lyrics, has(Capability::Lyrics)),
        (Offer::Comments, has(Capability::Comments)),
        (Offer::Details, has(Capability::Details)),
        (Offer::Downloads, has(Capability::Download)),
        (Offer::QualityLevels, !qualities.is_empty()),
        (Offer::RemotePlayback, remote),
    ]
    .into_iter()
    .filter_map(|(offer, given)| given.then_some(offer))
    .collect()
}

/// Whether a file starts like the plain audio Jellyfesh plays: FLAC, MP3 (an
/// ID3 tag or a frame), ADTS AAC, Ogg, WAV, AIFF, CAF, Matroska or MP4.
pub fn plain_audio(head: &[u8]) -> bool {
    let at = |offset: usize, magic: &[u8]| head.get(offset..offset + magic.len()) == Some(magic);
    at(0, b"fLaC")
        || at(0, b"ID3")
        || at(0, b"OggS")
        || at(0, b"caff")
        || at(0, &[0x1A, 0x45, 0xDF, 0xA3])
        || (at(0, b"RIFF") && at(8, b"WAVE"))
        || (at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")))
        || at(4, b"ftyp")
        || (head.len() >= 2 && head[0] == 0xFF && head[1] & 0xE0 == 0xE0)
}

/// Whether a downloaded song that plays `found_ms` is a preview of one
/// listed at `listed_ms`: shorter than half of it, for songs listed at a
/// minute or more. Unknown lengths are not previews.
pub fn is_preview(listed_ms: Option<u64>, found_ms: Option<u64>) -> bool {
    matches!((listed_ms, found_ms), (Some(listed), Some(found)) if listed >= 60_000 && found.saturating_mul(2) < listed)
}

/// This build's version of community plugin `id`, when it is newer than
/// `installed` (the update notice).
pub fn newer(id: &str, installed: &str) -> Option<&'static str> {
    jf_plugin_model::community::newer(id, installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_follow_the_manifest_less_what_the_source_does_not_keep() {
        use Capability::*;
        let qq = [Search, Library, Lyrics, Comments, Details, Download, Discover];
        assert_eq!(
            offers(
                &qq,
                &[Quality::Master, Quality::Lossless],
                false,
                &[Part::LikedArtists]
            ),
            vec![
                Offer::Search,
                Offer::LikedSongs,
                Offer::LikedAlbums,
                Offer::Playlists,
                Offer::Discover,
                Offer::Lyrics,
                Offer::Comments,
                Offer::Details,
                Offer::Downloads,
                Offer::QualityLevels,
            ]
        );
        assert_eq!(
            offers(&[Search, Remote], &[], true, &[]),
            vec![Offer::Search, Offer::RemotePlayback]
        );
        assert!(offers(&[], &[], false, &[]).is_empty());
    }

    #[test]
    fn only_plain_audio_counts_as_a_song() {
        assert!(plain_audio(b"fLaC\0\0\0\x22"));
        assert!(plain_audio(b"ID3\x04\0\0"));
        assert!(plain_audio(b"RIFF\0\0\0\0WAVEfmt "));
        assert!(plain_audio(b"\0\0\0\x20ftypM4A "));
        assert!(plain_audio(&[0xFF, 0xFB, 0x90, 0x00]));
        // An encrypted service file, a web page, nothing.
        assert!(!plain_audio(b"\x01\x02\x03\x04\x05\x06\x07\x08"));
        assert!(!plain_audio(b"<!doctype html>"));
        assert!(!plain_audio(b""));
    }

    #[test]
    fn a_preview_is_shorter_than_half_the_song() {
        assert!(is_preview(Some(240_000), Some(30_000)));
        assert!(!is_preview(Some(240_000), Some(200_000)));
        assert!(
            !is_preview(Some(45_000), Some(10_000)),
            "short songs are not judged"
        );
        assert!(!is_preview(None, Some(30_000)));
        assert!(!is_preview(Some(240_000), None));
    }

    #[test]
    fn a_newer_community_plugin_is_named_by_its_version() {
        let id = "community.unofficial.qqmusic";
        assert!(newer(id, "0.0.1").is_some());
        assert_eq!(newer(id, "999.0.0"), None);
        assert_eq!(newer("org.example.unknown", "0.0.1"), None);
    }
}
