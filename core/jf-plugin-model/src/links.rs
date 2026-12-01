//! Links that open an item in its service (API 1.1, ADR-0018): `https` URL
//! templates per item kind in the manifest's `[links]` table, filled in with
//! the item's id by the host. The person's browser opens them; the plugin
//! never fetches them, so they need not be in the network allowlist.
//!
//! ```toml
//! [links]
//! track = "https://music.example.com/song/{id}"
//! album = "https://music.example.com/album/{id}"
//! artist = "https://music.example.com/artist/{id}"
//! playlist = "https://music.example.com/playlist?id={id}"
//! ```

use serde::{Deserialize, Serialize};

use crate::{HostError, ItemKind};

/// The placeholder a template holds once.
const PLACEHOLDER: &str = "{id}";
/// The longest template accepted.
const MAX_TEMPLATE: usize = 512;

/// The link templates of a plugin, by item kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Links {
    pub track: Option<String>,
    pub album: Option<String>,
    pub artist: Option<String>,
    pub playlist: Option<String>,
}

impl Links {
    /// Whether the plugin declares no links.
    pub fn is_empty(&self) -> bool {
        self.track.is_none() && self.album.is_none() && self.artist.is_none() && self.playlist.is_none()
    }

    fn template(&self, kind: ItemKind) -> Option<&str> {
        match kind {
            ItemKind::Track => self.track.as_deref(),
            ItemKind::Album => self.album.as_deref(),
            ItemKind::Artist => self.artist.as_deref(),
            ItemKind::Playlist => self.playlist.as_deref(),
            ItemKind::Folder => None,
        }
    }

    /// The link that opens the item `id` of `kind` in the service, if the
    /// plugin has a template for that kind and `id` is not empty.
    pub fn url_for(&self, kind: ItemKind, id: &str) -> Option<String> {
        let template = self.template(kind)?;
        if id.is_empty() {
            return None;
        }
        Some(template.replacen(PLACEHOLDER, &encode(id), 1))
    }

    /// The id of the item of `kind` that `url` opens, when `url` fits the
    /// plugin's template for that kind: what [`Links::url_for`] filled in,
    /// for CSV playlists' links (ADR-0031 §1).
    ///
    /// The scheme and host compare without case, and `http` stands for
    /// `https`. [`Links::url_for`] encodes every character of an id but
    /// letters, digits and `-._~`, so the id ends at the first other one
    /// (a share link's `?si=…`, say), or where the template's text after
    /// `{id}` starts.
    pub fn id_for(&self, kind: ItemKind, url: &str) -> Option<String> {
        let template = self.template(kind)?;
        let (prefix, suffix) = template.split_once(PLACEHOLDER)?;
        let url = url.trim();
        let url = match (url.get(..7), prefix.get(..8)) {
            (Some(http), Some(https)) if http.eq_ignore_ascii_case("http://") && https == "https://" => {
                format!("https://{}", &url[7..])
            }
            _ => url.to_owned(),
        };
        // Scheme and host without case; the rest of the prefix exactly.
        let host_end = prefix
            .find("://")
            .and_then(|at| prefix[at + 3..].find('/').map(|slash| at + 3 + slash))
            .unwrap_or(prefix.len());
        let head = url.get(..prefix.len())?;
        if !head[..host_end].eq_ignore_ascii_case(&prefix[..host_end])
            || head[host_end..] != prefix[host_end..]
        {
            return None;
        }
        let rest = &url[prefix.len()..];
        let encoded = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~' | '%');
        let raw = if suffix.is_empty() {
            rest.find(|c: char| !encoded(c)).map_or(rest, |end| &rest[..end])
        } else {
            let end = rest.find(suffix)?;
            &rest[..end]
        };
        if raw.is_empty() || !raw.chars().all(encoded) {
            return None;
        }
        decode(raw).filter(|id| !id.is_empty())
    }
}

/// Undoes `%XX` escapes; `None` for a broken escape or bytes that are not UTF-8.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text.get(index + 1..index + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Percent-encodes everything but the unreserved characters, so an id is
/// safe in a path segment and in a query value alike.
fn encode(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Checks one template from the manifest (`key` names it in errors).
pub(crate) fn check_template(key: &str, template: &str) -> Result<String, HostError> {
    let bad = |why: &str| HostError::Manifest(format!("links.{key} {template:?}: {why}"));
    if template.len() > MAX_TEMPLATE {
        return Err(bad("is longer than 512 bytes"));
    }
    if template.matches(PLACEHOLDER).count() != 1 {
        return Err(bad("must hold {id} exactly once"));
    }
    let probe = template.replacen(PLACEHOLDER, "id", 1);
    let url = url::Url::parse(&probe).map_err(|e| bad(&e.to_string()))?;
    if url.scheme() != "https" {
        return Err(bad("must be an https URL"));
    }
    if url.host_str().is_none_or(str::is_empty) || !url.username().is_empty() || url.password().is_some() {
        return Err(bad("must name a host and no user"));
    }
    // {id} must sit in the path, query or fragment, never in the host.
    let after_host = template
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|at| &rest[at..]))
        .unwrap_or("");
    if !after_host.contains(PLACEHOLDER) {
        return Err(bad("must hold {id} after the host"));
    }
    Ok(template.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links() -> Links {
        Links {
            track: Some("https://music.example.com/song/{id}".into()),
            album: None,
            artist: Some("https://music.example.com/a?id={id}&from=jf".into()),
            playlist: None,
        }
    }

    #[test]
    fn fills_in_the_id_percent_encoded() {
        let l = links();
        assert_eq!(
            l.url_for(ItemKind::Track, "003aBc").as_deref(),
            Some("https://music.example.com/song/003aBc")
        );
        assert_eq!(
            l.url_for(ItemKind::Artist, "a/b c&d").as_deref(),
            Some("https://music.example.com/a?id=a%2Fb%20c%26d&from=jf")
        );
        assert_eq!(l.url_for(ItemKind::Album, "1"), None);
        assert_eq!(l.url_for(ItemKind::Folder, "1"), None);
        assert_eq!(l.url_for(ItemKind::Track, ""), None);
        assert!(!l.is_empty());
        assert!(Links::default().is_empty());
    }

    #[test]
    fn links_give_back_their_ids() {
        let l = links();
        for id in ["003aBc", "a/b c&d", "晴天", "x.y_z~-"] {
            let url = l.url_for(ItemKind::Track, id).unwrap();
            assert_eq!(l.id_for(ItemKind::Track, &url).as_deref(), Some(id), "{url}");
            let url = l.url_for(ItemKind::Artist, id).unwrap();
            assert_eq!(l.id_for(ItemKind::Artist, &url).as_deref(), Some(id), "{url}");
        }
        let track = |url: &str| l.id_for(ItemKind::Track, url);
        assert_eq!(
            track("https://music.example.com/song/42?si=abc").as_deref(),
            Some("42")
        );
        assert_eq!(track("HTTP://Music.Example.com/song/42").as_deref(), Some("42"));
        assert_eq!(track("https://music.example.com/song/42/").as_deref(), Some("42"));
        assert_eq!(
            track("https://music.example.com/SONG/42"),
            None,
            "the path keeps its case"
        );
        assert_eq!(track("https://music.example.com/song/"), None);
        assert_eq!(track("https://elsewhere.example/song/42"), None);
        assert_eq!(track("https://music.example.com/song/%zz"), None);
        assert_eq!(
            l.id_for(ItemKind::Album, "https://music.example.com/song/42"),
            None
        );
        let artist = |url: &str| l.id_for(ItemKind::Artist, url);
        assert_eq!(
            artist("https://music.example.com/a?id=7&from=jf").as_deref(),
            Some("7")
        );
        assert_eq!(artist("https://music.example.com/a?id=7&from=elsewhere"), None);
    }

    #[test]
    fn refuses_templates_that_could_go_anywhere() {
        for template in [
            "http://music.example.com/song/{id}",
            "https://music.example.com/song",
            "https://music.example.com/{id}/{id}",
            "https://{id}.example.com/song",
            "https://user@music.example.com/song/{id}",
            "javascript:alert({id})",
            "music.example.com/song/{id}",
        ] {
            assert!(check_template("track", template).is_err(), "{template}");
        }
        assert!(check_template("track", "https://music.example.com/song/{id}").is_ok());
        assert!(check_template("track", "https://music.example.com/#/song?id={id}").is_ok());
        assert!(check_template("track", &format!("https://e.com/{}{{id}}", "a".repeat(600))).is_err());
    }
}
