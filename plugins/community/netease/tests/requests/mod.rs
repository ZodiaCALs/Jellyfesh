//! How many requests everyday use makes of NetEase, by endpoint, with a playlist and liked songs of
//! a thousand songs. A change that raises one of these numbers should say why (ADR-0053).

use std::collections::BTreeMap;

use jf_community_testsupport::{Env, item, kinds, next_page, page, recv};
use jf_plugin_host::{Item, ItemKind, Quality};

use super::mock::{Mock, long};
use super::{ID, env_for, sign_in, track};

/// Someone signed in, with a playlist and liked songs of a thousand songs.
struct Listener {
    mock: Mock,
    env: Env,
}

impl Listener {
    fn new() -> Listener {
        let listener = Listener::signed_out(vec![803]);
        sign_in(&listener.env);
        listener.requests();
        listener
    }

    fn signed_out(qr_script: Vec<i64>) -> Listener {
        let mock = Mock::with(|state| {
            state.qr_script = qr_script;
            state.long = 1000;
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

#[test]
fn signing_in() {
    // Waiting, scanned, confirmed.
    let someone = Listener::signed_out(vec![801, 802, 803]);
    let flow = jf_community_testsupport::login(&someone.env.host, ID, jf_plugin_host::AuthKind::Qr);
    jf_community_testsupport::final_step(&flow);
    assert_eq!(
        someone.mock.state.lock().unwrap().pages,
        1,
        "the web player's page"
    );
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
    assert_eq!(someone.requests(), ["1 /v3/song/detail", "2 /v6/playlist/detail"]);
    // Scrolling to its end, then playing it.
    assert_eq!(someone.read(&list, 100).len(), 1000);
    assert_eq!(someone.requests(), ["10 /v3/song/detail"]);
    assert_eq!(someone.read(&list, 200).len(), 1000);
    assert_eq!(someone.requests(), ["5 /v3/song/detail"]);
}

#[test]
fn a_playlist_played_or_shuffled_at_once() {
    let someone = Listener::new();
    assert_eq!(someone.read(&long_list(), 200).len(), 1000);
    assert_eq!(someone.requests(), ["5 /v3/song/detail", "1 /v6/playlist/detail"]);
}

#[test]
fn a_thousand_liked_songs() {
    let someone = Listener::new();
    assert_eq!(someone.liked(100).len(), 1000);
    assert_eq!(someone.requests(), ["1 /song/like/get", "10 /v3/song/detail"]);
    // Played from the list just read.
    assert_eq!(someone.liked(200).len(), 1000);
    assert_eq!(someone.requests(), ["1 /song/like/get", "5 /v3/song/detail"]);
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
    let once = [
        "1 /album/sublist",
        "1 /artist/sublist",
        "1 /song/like/get",
        "1 /user/playlist",
        "1 /v3/song/detail",
    ];
    assert_eq!(someone.requests(), once);
    // The app asks for them again when the other page opens.
    read();
    assert_eq!(someone.requests(), once);
}

#[test]
fn discover_and_for_you() {
    let someone = Listener::new();
    let host = &someone.env.host;
    recv(host.discover(ID)).unwrap();
    recv(host.recommendations_for_user(ID, page(20))).unwrap();
    assert_eq!(
        someone.requests(),
        [
            "1 /personalized/newsong",
            "1 /toplist",
            "1 /v1/discovery/recommend/resource",
            "2 /v3/discovery/recommend/songs",
            "3 /v3/song/detail"
        ]
    );
    // Discover opened again.
    recv(host.discover(ID)).unwrap();
    assert_eq!(
        someone.requests(),
        [
            "1 /personalized/newsong",
            "1 /toplist",
            "1 /v1/discovery/recommend/resource",
            "1 /v3/discovery/recommend/songs",
            "2 /v3/song/detail"
        ]
    );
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
    assert_eq!(someone.requests(), ["2 /v1/album/701", "1 /v3/song/detail"]);
    someone.read(&album, 200);
    assert_eq!(someone.requests(), ["1 /v1/album/701", "1 /v3/song/detail"]);

    let artist = item(ItemKind::Artist, "ncm:ar:501", "an artist");
    someone.read(&artist, 100);
    recv(someone.env.host.details(ID, artist.clone())).unwrap();
    assert_eq!(someone.requests(), ["1 /artist/albums/501", "1 /v1/artist/501"]);
    // Played: album after album.
    for album in someone.read(&artist, 200) {
        someone.read(&album, 200);
    }
    assert_eq!(
        someone.requests(),
        [
            "1 /artist/albums/501",
            "1 /v1/album/701",
            "1 /v1/album/702",
            "2 /v3/song/detail"
        ]
    );
}

/// A song, another, and the first again, from a list: each its stream, its lyrics and its picture.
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
        ["3 /song/enhance/player/url/v1", "3 /song/lyric/v1"]
    );
}
