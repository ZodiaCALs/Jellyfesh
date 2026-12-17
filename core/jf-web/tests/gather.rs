//! Jellyfesh Web gathers a source's whole list for a Shuffle by the core's rules (ADR-0044): the
//! `Gather` the page drives is `jf_plugin_model::gather`'s, with the core's limit and page size.

use jf_web::Gather;
use serde_json::json;

/// A page of `len` songs from `start`, `size` of them, as a plugin answers.
fn page(start: usize, size: usize, len: usize) -> String {
    let end = (start + size).min(len);
    let items: Vec<serde_json::Value> = (start..end)
        .map(|n| {
            json!({
                "id": format!("s{n}"), "kind": "Track", "title": format!("Song {n}"), "artist": null,
                "album": null, "album_id": null, "artist_id": null, "duration_ms": null,
                "track_number": null, "disc_number": null, "year": null, "child_count": null,
                "isrc": null, "artwork": null, "explicit": false, "playable": true, "unplayable": null
            })
        })
        .collect();
    json!({ "items": items, "next": (end < len).then(|| end.to_string()), "total": len }).to_string()
}

fn gather(len: usize) -> (Gather, usize) {
    let mut gather = Gather::new();
    let mut cursor: Option<String> = None;
    let mut asked = 0;
    loop {
        gather.asking(cursor.clone());
        let start = cursor.as_deref().map_or(0, |c| c.parse().unwrap());
        asked += 1;
        cursor = gather
            .add(&page(start, Gather::page_size() as usize, len))
            .unwrap();
        if cursor.is_none() {
            return (gather, asked);
        }
    }
}

#[test]
fn the_core_and_the_web_gather_alike() {
    assert_eq!(Gather::limit() as usize, jf_core_limits::SONGS);
    assert_eq!(Gather::page_size(), jf_core_limits::PAGE);
    let (whole, asked) = gather(450);
    assert_eq!(
        (whole.songs(), whole.total(), whole.capped(), asked),
        (450, Some(450), false, 3)
    );
    let items: Vec<serde_json::Value> = serde_json::from_str(&whole.items()).unwrap();
    assert_eq!(items.len(), 450);
    assert_eq!(items[449]["id"], "s449");
    let (long, asked) = gather(12_000);
    assert_eq!((long.songs(), long.capped(), asked), (5_000, true, 25));
    assert!(long.full());
}

/// The limits the core gathers with, as the plugin host gives them to it.
mod jf_core_limits {
    pub use jf_plugin_host::gather::{PAGE, SONGS};
}
