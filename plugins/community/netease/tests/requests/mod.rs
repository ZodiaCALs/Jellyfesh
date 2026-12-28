//! How many requests everyday use makes of NetEase, by endpoint, with a playlist and liked songs of
//! a thousand songs. A change that raises one of these numbers should say why (ADR-0053, which also
//! has the numbers from before).

use std::collections::BTreeMap;

use jf_community_testsupport::{Env, item, kinds, next_page, page, recv};
use jf_plugin_host::{Item, ItemKind, Quality};

use super::mock::{Mock, State, long};
use super::{ID, env_for, sign_in, track};

/// Someone signed in, with a playlist and liked songs of a thousand songs.
struct Listener {
    mock: Mock,
    env: Env,
}

impl Listener {
    fn new() -> Listener {
        Listener::with(|_| {})
    }

    /// Someone signed in to a mock set up by `setup` besides.
    fn with(setup: impl FnOnce(&mut State)) -> Listener {
        let listener = Listener::signed_out(vec![803], setup);
        sign_in(&listener.env);
        listener.requests();
        listener
    }

    fn signed_out(qr_script: Vec<i64>, setup: impl FnOnce(&mut State)) -> Listener {
        let mock = Mock::with(|state| {
            state.qr_script = qr_script;
            state.long = 1000;
            setup(state);
        });
        let env = env_for(&mock);
        Listener { mock, env }
    }

    /// The requests since the last call, as "how many, endpoint" in the endpoints' order.
    fn requests(&self) -> Vec<String> {
        let mut by_endpoint: BTreeMap<String, usize> = BTreeMap::new();
        for request in self.mock.decoded() {
            *by_endpoint.entry(request.endpoint).or_default() += 1;
        }
        self.mock.clear();
        by_endpoint
            .into_iter()
            .map(|(endpoint, count)| format!("{count} {endpoint}"))
            .collect()
    }

    /// Every item of a list, asked for `size` at a time.
    fn read(&self, node: &Item, size: u32) -> Vec<Item> {
        self.whole(|cursor| {
            recv(
                self.env
                    .host
                    .browse(ID, Some(node.clone()), next_page(cursor, size)),
            )
            .unwrap()
        })
    }

    fn liked(&self, size: u32) -> Vec<Item> {
        self.whole(|cursor| {
            recv(
                self.env
                    .host
                    .library_likes(ID, ItemKind::Track, next_page(cursor, size)),
            )
            .unwrap()
        })
    }

    fn whole(&self, page: impl Fn(Option<String>) -> jf_plugin_host::ItemPage) -> Vec<Item> {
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
}

fn long_list() -> Item {
    item(
        ItemKind::Playlist,
        &format!("ncm:pl:{}", long::LIST),
        "Mock Long List",
    )
}

/// Nothing was asked for.
const NOTHING: [&str; 0] = [];

#[test]
fn signing_in() {
    // Waiting, scanned, confirmed.
    let someone = Listener::signed_out(vec![801, 802, 803], |_| {});
    let flow = jf_community_testsupport::login(&someone.env.host, ID, jf_plugin_host::AuthKind::Qr);
    jf_community_testsupport::final_step(&flow);
    assert_eq!(someone.mock.state().pages, 1, "the web player's page");
    assert_eq!(
        someone.requests(),
        [
            "3 /login/qrcode/client/login",
            "1 /login/qrcode/unikey",
            "1 /nuser/account/get"
        ]
    );
}

#[test]
fn a_playlist_of_a_thousand_songs() {
    let someone = Listener::new();
    let list = long_list();
    // Opening it: its first page and its details.
    recv(someone.env.host.browse(ID, Some(list.clone()), page(100))).unwrap();
    recv(someone.env.host.details(ID, list.clone())).unwrap();
    assert_eq!(someone.requests(), ["1 /v6/playlist/detail"]);
    // Scrolling to its end, then playing it, then opening it again.
    assert_eq!(someone.read(&list, 100).len(), 1000);
    assert_eq!(someone.read(&list, 200).len(), 1000);
    assert_eq!(someone.requests(), NOTHING);
}

#[test]
fn a_playlist_played_or_shuffled_at_once() {
    let someone = Listener::new();
    assert_eq!(someone.read(&long_list(), 200).len(), 1000);
    assert_eq!(someone.requests(), ["1 /v6/playlist/detail"]);
}

/// Where NetEase sends only the first ten songs of a list with its details, the others come a
/// thousand at a time.
#[test]
fn a_playlist_that_comes_with_ten_songs() {
    let someone = Listener::with(|state| {
        state.long = 2500;
        state.ten_songs_only = true;
    });
    let list = long_list();
    recv(someone.env.host.browse(ID, Some(list.clone()), page(100))).unwrap();
    assert_eq!(someone.requests(), ["1 /v3/song/detail", "1 /v6/playlist/detail"]);
    let songs = someone.read(&list, 200);
    let ids: Vec<String> = long::ids(2500).iter().map(|id| track(*id).id).collect();
    assert!(songs.iter().map(|s| &s.id).eq(&ids), "in the playlist's order");
    assert!(
        !songs[49].playable && songs[50].playable,
        "a VIP song stays unplayable"
    );
    assert_eq!(someone.requests(), ["2 /v3/song/detail"]);
}

/// Where NetEase refuses many songs at once, a page asks for its own.
#[test]
fn a_playlist_whose_songs_come_a_few_at_a_time() {
    let someone = Listener::with(|state| {
        state.ten_songs_only = true;
        state.most_details = Some(200);
    });
    let list = long_list();
    recv(someone.env.host.browse(ID, Some(list.clone()), page(100))).unwrap();
    assert_eq!(
        someone.requests(),
        ["2 /v3/song/detail", "1 /v6/playlist/detail"],
        "many, then this page's"
    );
    assert_eq!(someone.read(&list, 100).len(), 1000);
    assert_eq!(someone.requests(), ["9 /v3/song/detail"]);
}

#[test]
fn a_thousand_liked_songs() {
    let someone = Listener::new();
    assert_eq!(someone.liked(100).len(), 1000);
    assert_eq!(someone.requests(), ["1 /user/playlist", "1 /v6/playlist/detail"]);
    // Played from the list just read.
    assert_eq!(someone.liked(200).len(), 1000);
    assert_eq!(someone.requests(), NOTHING);
}

#[test]
fn favourites_and_playlists() {
    let someone = Listener::new();
    let host = &someone.env.host;
    let read = || {
        for kind in [ItemKind::Track, ItemKind::Album, ItemKind::Artist] {
            recv(host.library_likes(ID, kind, page(100))).unwrap();
        }
        recv(host.library_playlists(ID, page(100))).unwrap();
    };
    read();
    assert_eq!(
        someone.requests(),
        [
            "1 /album/sublist",
            "1 /artist/sublist",
            "1 /user/playlist",
            "1 /v6/playlist/detail"
        ]
    );
    // The app asks for them again when the other page opens.
    read();
    assert_eq!(someone.requests(), NOTHING);
}

#[test]
fn discover_and_for_you() {
    let read = |someone: &Listener| {
        recv(someone.env.host.discover(ID)).unwrap();
        recv(someone.env.host.recommendations_for_user(ID, page(20))).unwrap();
        someone.requests()
    };
    let someone = Listener::new();
    let lists = [
        "1 /personalized/newsong",
        "1 /toplist",
        "1 /v1/discovery/recommend/resource",
        "1 /v3/discovery/recommend/songs",
    ];
    assert_eq!(read(&someone), lists);
    // Opened again.
    assert_eq!(read(&someone), NOTHING);
    // Two more where the songs come without what the account may do with them.
    let someone = Listener::with(|state| state.bare_songs = true);
    assert_eq!(read(&someone), [&lists[..], &["2 /v3/song/detail"]].concat());
}

#[test]
fn a_search() {
    let someone = Listener::new();
    for kind in [
        ItemKind::Track,
        ItemKind::Album,
        ItemKind::Artist,
        ItemKind::Playlist,
    ] {
        recv(someone.env.host.search(ID, "mock", kinds(&[kind]), page(20))).unwrap();
    }
    assert_eq!(someone.requests(), ["4 /cloudsearch/get/web"]);
}

#[test]
fn an_album_and_an_artist() {
    let someone = Listener::new();
    let album = item(ItemKind::Album, "ncm:al:701", "an album");
    someone.read(&album, 100);
    recv(someone.env.host.details(ID, album.clone())).unwrap();
    assert_eq!(someone.requests(), ["1 /v1/album/701"]);
    someone.read(&album, 200);
    assert_eq!(someone.requests(), NOTHING, "played");

    let artist = item(ItemKind::Artist, "ncm:ar:501", "an artist");
    someone.read(&artist, 100);
    recv(someone.env.host.details(ID, artist.clone())).unwrap();
    assert_eq!(someone.requests(), ["1 /artist/albums/501", "1 /v1/artist/501"]);
    // Played: album after album, the one that was open among them.
    for album in someone.read(&artist, 200) {
        someone.read(&album, 200);
    }
    assert_eq!(someone.requests(), ["1 /v1/album/702"]);
}

/// A song, another, and the first again, from a list: each its stream, its lyrics and its picture.
/// (The app itself keeps a stream's address while it works.)
#[test]
fn three_songs_in_a_row() {
    let someone = Listener::new();
    let host = &someone.env.host;
    let list = recv(host.search(ID, "mock", kinds(&[ItemKind::Track]), page(20))).unwrap();
    someone.requests();
    for id in [1001, 1007, 1001] {
        let song = list.items.iter().find(|i| i.id == track(id).id).unwrap();
        recv(host.resolve_stream(ID, song.clone(), Quality::High)).unwrap();
        recv(host.lyrics(ID, song.clone())).unwrap();
        recv(host.artwork(ID, song.clone(), 600)).unwrap();
    }
    assert_eq!(
        someone.requests(),
        ["3 /song/enhance/player/url/v1", "2 /song/lyric/v1"]
    );
}

/// Songs of another source (a server without lyrics or covers) that NetEase knows: one search finds
/// both, and playing them again asks for nothing.
#[test]
fn a_song_from_elsewhere() {
    let someone = Listener::new();
    let host = &someone.env.host;
    let mut song = item(ItemKind::Track, "tr:local-77", "Mock Song One");
    song.artist = Some("Mock Artist".into());
    song.duration_ms = Some(200_900);
    for _ in 0..2 {
        assert!(recv(host.lyrics(ID, song.clone())).unwrap().is_some());
        assert!(recv(host.artwork(ID, song.clone(), 600)).unwrap().is_some());
    }
    assert_eq!(someone.requests(), ["1 /cloudsearch/get/web", "1 /song/lyric/v1"]);
}

/// Signing out and in again: nothing of what was kept for the account before.
#[test]
fn another_account_starts_anew() {
    let someone = Listener::new();
    assert_eq!(someone.liked(200).len(), 1000);
    recv(someone.env.host.logout(ID)).unwrap();
    sign_in(&someone.env);
    someone.requests();
    assert_eq!(someone.liked(200).len(), 1000);
    assert_eq!(someone.requests(), ["1 /user/playlist", "1 /v6/playlist/detail"]);
}
