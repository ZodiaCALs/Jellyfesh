//! How many requests everyday use makes of NetEase, by path, with a playlist and liked songs of a
//! thousand songs. A change that raises one of these numbers should say why (ADR-0053).

use std::collections::BTreeMap;

use jf_plugin_host::{AuthKind, AuthStep, Item, ItemKind, Quality};
use jf_plugin_testkit::*;

use super::mock::{self, Mock};
use super::{ID, install, sign_in, signed_in};

/// Someone signed in, with a playlist and liked songs of a thousand songs.
struct Listener {
    mock: Mock,
    env: Env,
}

impl Listener {
    fn new() -> Listener {
        let mock = mock::start(&[803]);
        mock.state.lock().unwrap().long = 1000;
        let env = signed_in(&mock);
        Listener { mock, env }
    }

    /// The requests since the last call, as "how many, path" in the paths' order.
    fn requests(&self) -> Vec<String> {
        requests(&self.mock)
    }

    /// Every item of a list, asked for `size` at a time.
    fn read(&self, node: &Item, size: u32) -> Vec<Item> {
        whole(|cursor| {
            recv(
                self.env
                    .host
                    .browse(ID, Some(node.clone()), next_page(cursor, size)),
            )
            .unwrap()
        })
    }

    fn liked(&self, size: u32) -> Vec<Item> {
        whole(|cursor| {
            recv(
                self.env
                    .host
                    .library_likes(ID, ItemKind::Track, next_page(cursor, size)),
            )
            .unwrap()
        })
    }
}

fn requests(mock: &Mock) -> Vec<String> {
    let mut by_path: BTreeMap<String, usize> = BTreeMap::new();
    for request in mock.server.requests() {
        let path = request.path().trim_start_matches("/openapi/music/basic");
        *by_path.entry(path.to_owned()).or_default() += 1;
    }
    mock.server.clear();
    by_path
        .into_iter()
        .map(|(path, count)| format!("{count} {path}"))
        .collect()
}

fn whole(page: impl Fn(Option<String>) -> jf_plugin_host::ItemPage) -> Vec<Item> {
    let mut items = Vec::new();
    let mut cursor = None;
    loop {
        let got = page(cursor.take());
        items.extend(got.items);
        match got.next {
            Some(next) => cursor = Some(next),
            None => return items,
        }
    }
}

#[test]
fn signing_in() {
    // Waiting, scanned, confirmed.
    let mock = mock::start(&[801, 802, 803]);
    let env = install(&mock);
    sign_in(&env, mock::APP_ID, &mock.key_base64);
    assert_eq!(
        requests(&mock),
        [
            "3 /oauth2/device/login/qrcode/get",
            "1 /user/oauth2/qrcodekey/get/v2",
            "1 /user/profile/get/v2"
        ]
    );
    // The next time asks nothing: the account is signed in.
    drop(login(&env.host, ID, AuthKind::Qr));
}

#[test]
fn a_playlist_of_a_thousand_songs() {
    let someone = Listener::new();
    let list = item(ItemKind::Playlist, mock::LONG, "Long List");
    // Opening it: its first page and its details.
    recv(someone.env.host.browse(ID, Some(list.clone()), page(100))).unwrap();
    recv(someone.env.host.details(ID, list.clone())).unwrap();
    assert_eq!(
        someone.requests(),
        ["1 /playlist/detail/get/v2", "1 /playlist/song/list/get/v3"]
    );
    // Scrolling to its end, then playing it.
    assert_eq!(someone.read(&list, 100).len(), 1000);
    assert_eq!(someone.requests(), ["9 /playlist/song/list/get/v3"]);
    assert_eq!(someone.read(&list, 200).len(), 1000);
    assert!(someone.requests().is_empty());
    // Refresh asks NetEase again.
    someone.env.host.refresh(ID);
    recv(someone.env.host.browse(ID, Some(list), page(100))).unwrap();
    assert_eq!(someone.requests(), ["1 /playlist/song/list/get/v3"]);
}

#[test]
fn a_thousand_liked_songs() {
    let someone = Listener::new();
    assert_eq!(someone.liked(100).len(), 1000);
    assert_eq!(
        someone.requests(),
        ["10 /playlist/song/list/get/v3", "1 /playlist/star/get/v2"]
    );
    // Played from the list just read.
    assert_eq!(someone.liked(200).len(), 1000);
    assert!(someone.requests().is_empty());
}

#[test]
fn favourites_playlists_discover_and_for_you() {
    let someone = Listener::new();
    let host = &someone.env.host;
    recv(host.library_likes(ID, ItemKind::Track, page(100))).unwrap();
    recv(host.library_playlists(ID, page(100))).unwrap();
    let lists = [
        "1 /playlist/created/get/v2",
        "1 /playlist/song/list/get/v3",
        "1 /playlist/star/get/v2",
        "1 /playlist/subed/get/v2",
    ];
    assert_eq!(someone.requests(), lists);
    // Discover shows the first of the same lists.
    recv(host.discover(ID)).unwrap();
    assert!(someone.requests().is_empty());
    for expected in [vec!["1 /recommend/songlist/get/v2"], vec![]] {
        recv(host.recommendations_for_user(ID, page(20))).unwrap();
        assert_eq!(someone.requests(), expected);
    }
}

#[test]
fn a_search_an_album_and_an_artist() {
    let someone = Listener::new();
    for kind in [
        ItemKind::Track,
        ItemKind::Album,
        ItemKind::Artist,
        ItemKind::Playlist,
    ] {
        recv(someone.env.host.search(ID, "tide", kinds(&[kind]), page(20))).unwrap();
    }
    assert_eq!(
        someone.requests(),
        [
            "1 /search/album/get/v2",
            "1 /search/artists/get/v2",
            "1 /search/playlist/get/v2",
            "1 /search/song/get/v3"
        ]
    );
    // Opened, then played.
    let album = item(ItemKind::Album, &format!("al:{}", mock::SEARCH_ALBUM), "an album");
    let artist = item(
        ItemKind::Artist,
        &format!("ar:{}", mock::SEARCH_ARTIST),
        "an artist",
    );
    for node in [&album, &artist] {
        someone.read(node, 100);
        someone.read(node, 200);
    }
    assert_eq!(
        someone.requests(),
        ["1 /album/song/list/get/v2", "1 /artists/hotsong/list/get/v2"]
    );
}

/// A song, another, and the first again: each its stream and its lyrics.
#[test]
fn three_songs_in_a_row() {
    let someone = Listener::new();
    let host = &someone.env.host;
    for id in [mock::FULL, mock::FREE_LISTEN, mock::FULL] {
        let song = item(ItemKind::Track, id, "a song");
        recv(host.resolve_stream(ID, song.clone(), Quality::High)).unwrap();
        recv(host.lyrics(ID, song)).unwrap();
    }
    // Jellyfesh itself keeps a stream's address while that is good.
    assert_eq!(
        someone.requests(),
        ["3 /song/detail/get/v2", "2 /song/lyric/get/v2"]
    );
}

/// NetEase answering "too fast" (-447): the QR code stays on screen, and three in a row end the
/// sign-in in plain words.
#[test]
fn a_busy_service_does_not_end_the_sign_in() {
    let ends = |statuses: &[i64]| {
        let mock = mock::start(statuses);
        sign_in(&install(&mock), mock::APP_ID, &mock.key_base64)
    };
    assert!(matches!(
        ends(&[-447, -447, 801, -447, 803]),
        AuthStep::Done { .. }
    ));
    assert_eq!(
        ends(&[801, -447, -447, -447]),
        AuthStep::Failed {
            message: "NetEase Cloud Music is busy. Start again in a minute.".into()
        }
    );
}
