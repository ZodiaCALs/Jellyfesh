use jf_library::{TrackQuery, TrackSort};

use crate::fixtures::{Fixture, standard};

fn titles(fx: &Fixture, q: &TrackQuery) -> Vec<String> {
    fx.lib.tracks(q).unwrap().into_iter().map(|t| t.title).collect()
}

#[test]
fn tracks_page_and_sort() {
    let fx = Fixture::new();
    standard::build(&fx);
    fx.scan();

    let by_title = TrackQuery {
        sort: TrackSort::Title,
        ..TrackQuery::default()
    };
    // Normalised titles in code-point order: Latin, then Arabic, then CJK.
    let all = [
        "Blue Moon Café",
        "Gain Check",
        "Moonlight Sonata",
        "plain_song",
        "سلام عليكم",
        "晴天",
    ];
    assert_eq!(titles(&fx, &by_title), all);
    assert_eq!(
        titles(
            &fx,
            &TrackQuery {
                offset: 2,
                limit: 2,
                ..by_title.clone()
            }
        ),
        all[2..4]
    );
    assert!(
        titles(
            &fx,
            &TrackQuery {
                offset: 10,
                ..by_title.clone()
            }
        )
        .is_empty()
    );
    assert!(
        titles(
            &fx,
            &TrackQuery {
                limit: 0,
                ..by_title.clone()
            }
        )
        .is_empty()
    );

    let mut reversed = all.to_vec();
    reversed.reverse();
    assert_eq!(
        titles(
            &fx,
            &TrackQuery {
                descending: true,
                ..by_title
            }
        ),
        reversed
    );

    // Artist order puts the untagged track (unknown artist) last.
    let by_artist = titles(&fx, &TrackQuery::default());
    assert_eq!(by_artist.first().map(String::as_str), Some("Gain Check"));
    assert_eq!(by_artist.last().map(String::as_str), Some("plain_song"));
    let by_artist_desc = titles(
        &fx,
        &TrackQuery {
            descending: true,
            ..TrackQuery::default()
        },
    );
    assert_eq!(
        by_artist_desc.last().map(String::as_str),
        Some("plain_song"),
        "unknown stays last"
    );
}

#[test]
fn tracks_filter_by_album_and_artist() {
    let fx = Fixture::new();
    standard::build(&fx);
    fx.scan();

    let album_id = fx.track_at(standard::COVER_B).album_id.unwrap();
    let q = TrackQuery {
        album_id: Some(album_id),
        sort: TrackSort::Album,
        ..TrackQuery::default()
    };
    assert_eq!(
        titles(&fx, &q),
        ["Moonlight Sonata", "Blue Moon Café"],
        "disc and track order"
    );

    let beta = fx
        .lib
        .artists(0, 100)
        .unwrap()
        .into_iter()
        .find(|a| a.name == "Beta")
        .unwrap();
    let q = TrackQuery {
        artist_id: Some(beta.id),
        ..TrackQuery::default()
    };
    assert_eq!(titles(&fx, &q), ["Gain Check"]);
}

#[test]
fn albums_and_artists_are_listed_and_paged() {
    let fx = Fixture::new();
    standard::build(&fx);
    fx.scan();

    let albums = fx.lib.albums(0, 100).unwrap();
    let names: Vec<&str> = albums.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(names, ["Album One", "Loud Album", "ألبوم", "叶惠美"]);
    let one = &albums[0];
    assert_eq!(
        (one.track_count, one.year, one.album_artist.as_deref()),
        (2, Some(2001), Some("Ludwig"))
    );
    assert_eq!(fx.lib.album(one.id).unwrap().as_ref(), Some(one));
    // Without an album artist tag the album is credited to the primary track artist.
    assert_eq!(albums[1].album_artist.as_deref(), Some("Alpha"));
    assert_eq!(fx.lib.albums(1, 2).unwrap(), albums[1..3]);

    let artists = fx.lib.artists(0, 100).unwrap();
    let names: Vec<&str> = artists.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "Beta", "Ludwig", "فيروز", "周杰伦"]);
    assert_eq!(artists[2].track_count, 2);
    assert_eq!(fx.lib.artists(1, 2).unwrap(), artists[1..3]);
    assert_eq!(fx.lib.artist(artists[0].id).unwrap().as_ref(), Some(&artists[0]));

    let track = fx.track_at(standard::CJK);
    assert_eq!(fx.lib.track(track.id).unwrap(), Some(track));
    assert_eq!(fx.lib.track(-1).unwrap(), None);
}

#[test]
fn revision_bumps_on_every_change() {
    let fx = Fixture::new();
    let after_add_root = fx.lib.revision().unwrap();
    assert!(after_add_root > 0);
    fx.lib.add_root(&fx.music).unwrap();
    assert_eq!(
        fx.lib.revision().unwrap(),
        after_add_root,
        "re-adding a root changes nothing"
    );

    standard::build(&fx);
    fx.scan();
    let after_scan = fx.lib.revision().unwrap();
    assert!(after_scan > after_add_root);
    fx.scan();
    assert_eq!(fx.lib.revision().unwrap(), after_scan);
}

/// What a CSV import matches against (ADR-0031 §1) and Because You Played's
/// artist lookup (ADR-0031 §2).
#[test]
fn track_names_and_artists_by_name() {
    let fx = Fixture::new();
    standard::build(&fx);
    fx.scan();

    let names = fx.lib.track_names().unwrap();
    assert_eq!(names.len(), fx.all_tracks().len());
    assert!(names.windows(2).all(|w| w[0].id < w[1].id), "in id order");
    let gain = names.iter().find(|n| n.title == "Gain Check").unwrap();
    assert_eq!(gain.artist.as_deref(), Some("Alpha feat. Beta"));
    assert_eq!(gain.album.as_deref(), Some("Loud Album"));
    assert_eq!(gain.isrc.as_deref(), Some("USRC17607839"));
    assert!(gain.duration_ms.is_some_and(|ms| (200..=300).contains(&ms)));

    let ludwig = fx.lib.artist_named("  LUDWIG ").unwrap().unwrap();
    assert_eq!(ludwig.name, "Ludwig");
    assert_eq!(ludwig.track_count, 2);
    assert_eq!(
        fx.lib.artist_named("Beta").unwrap().unwrap().name,
        "Beta",
        "a featured artist"
    );
    assert_eq!(fx.lib.artist_named("周杰伦").unwrap().unwrap().track_count, 1);
    assert!(fx.lib.artist_named("Nobody").unwrap().is_none());
    assert!(fx.lib.artist_named(" ").unwrap().is_none());
}

/// Now Playing's artist links (ADR-0038 §3): each of a track's artists with
/// its id, and the tag's text between them as written.
#[test]
fn a_tracks_artists_and_their_pieces() {
    let fx = Fixture::new();
    standard::build(&fx);
    fx.scan();

    let gain = fx
        .all_tracks()
        .into_iter()
        .find(|t| t.title == "Gain Check")
        .unwrap();
    let artists = fx.lib.track_artists(gain.id).unwrap();
    let names: Vec<&str> = artists.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "Beta"], "in the tag's order");
    let pieces = fx.lib.artist_pieces(gain.id).unwrap();
    assert_eq!(
        pieces,
        [
            jf_library::ArtistPiece {
                text: "Alpha".into(),
                artist: Some(artists[0].id),
            },
            jf_library::ArtistPiece {
                text: " feat. ".into(),
                artist: None,
            },
            jf_library::ArtistPiece {
                text: "Beta".into(),
                artist: Some(artists[1].id),
            },
        ]
    );
    assert_eq!(
        fx.lib.artist(artists[1].id).unwrap().unwrap().name,
        "Beta",
        "the id opens the artist's page"
    );

    let ludwig = fx
        .all_tracks()
        .into_iter()
        .find(|t| t.artist.as_deref() == Some("Ludwig"))
        .unwrap();
    let pieces = fx.lib.artist_pieces(ludwig.id).unwrap();
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].text, "Ludwig");
    assert!(pieces[0].artist.is_some());

    assert!(fx.lib.track_artists(i64::MAX).unwrap().is_empty());
    assert!(fx.lib.artist_pieces(i64::MAX).unwrap().is_empty());
}
