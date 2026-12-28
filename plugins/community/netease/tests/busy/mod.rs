//! NetEase answering "too frequent": every call says so in the one way the app waits on (it asks
//! again, ADR-0053), and what was already read is not asked for again.

use jf_community_testsupport::{final_step, item, kinds, login, next_page, next_step, page, recv};
use jf_plugin_host::{AuthKind, AuthStep, DownloadQuality, ItemKind, PluginError, Quality};

use super::mock::{Busy, Mock, long};
use super::{ID, env_for, plugin_error, quick_mock, sign_in, stored_session, track};

const TOO_FREQUENT: [Busy; 6] = [
    Busy::Code(405),
    Busy::Code(406),
    Busy::Code(-447),
    Busy::Http(429, Some(7)),
    Busy::Http(429, None),
    Busy::Http(503, None),
];

#[test]
fn every_way_of_saying_later_is_the_same_error() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    for busy in TOO_FREQUENT {
        mock.state().busy = vec![("", busy)];
        assert_eq!(
            plugin_error(recv(env.host.search(ID, "mock", kinds(&[]), page(10)))),
            PluginError::RateLimited,
            "{busy:?}"
        );
        // It is over: the same question gets its answer.
        assert!(
            !recv(env.host.search(ID, "mock", kinds(&[]), page(10)))
                .unwrap()
                .items
                .is_empty()
        );
    }
}

/// No call hides that NetEase is busy behind another error, or answers with less than there is.
#[test]
fn every_call_says_when_netease_is_busy() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    let host = &env.host;
    let folder = |name: &str| item(ItemKind::Folder, &format!("ncm:f:{name}"), "a folder");
    type Call<'a> = Box<dyn Fn() -> Option<PluginError> + 'a>;
    let mut answers: Vec<(&str, Call)> = Vec::new();
    macro_rules! call {
        ($name:literal, $call:expr) => {
            answers.push((
                $name,
                Box::new(|| {
                    recv($call)
                        .map(|_| ())
                        .err()
                        .map(|e| plugin_error(Err::<(), _>(e)))
                }),
            ));
        };
    }
    // In this order: what one call was told, the next need not ask.
    call!("playlists", host.library_playlists(ID, page(10)));
    call!("liked", host.library_likes(ID, ItemKind::Track, page(10)));
    call!("albums", host.library_likes(ID, ItemKind::Album, page(10)));
    call!("artists", host.library_likes(ID, ItemKind::Artist, page(10)));
    call!(
        "a playlist",
        host.browse(ID, Some(item(ItemKind::Playlist, "ncm:pl:3002", "x")), page(10))
    );
    call!(
        "an album",
        host.browse(ID, Some(item(ItemKind::Album, "ncm:al:701", "x")), page(10))
    );
    call!(
        "an artist",
        host.browse(ID, Some(item(ItemKind::Artist, "ncm:ar:501", "x")), page(10))
    );
    call!("charts", host.browse(ID, Some(folder("charts")), page(10)));
    call!("for you", host.recommendations_for_user(ID, page(10)));
    call!("discover", host.discover(ID));
    call!(
        "details",
        host.details(ID, item(ItemKind::Artist, "ncm:ar:501", "x"))
    );
    call!("comments", host.comments(ID, track(1001), page(10)));
    call!("a stream", host.resolve_stream(ID, track(1007), Quality::High));
    call!(
        "a download",
        host.download(ID, track(1007), DownloadQuality::High)
    );
    call!("lyrics", host.lyrics(ID, track(1003)));
    call!(
        "a cover",
        host.artwork(ID, item(ItemKind::Playlist, "ncm:pl:3003", "x"), 300)
    );
    for (name, call) in &answers {
        mock.state().busy = vec![("", Busy::Code(405))];
        assert_eq!(call(), Some(PluginError::RateLimited), "{name}");
        mock.state().busy.clear();
        assert_eq!(call(), None, "{name}: asked again");
    }
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// A long list that NetEase interrupts goes on from the same cursor, and nothing read before is
/// asked for again.
#[test]
fn a_long_list_goes_on_where_it_stopped() {
    let mock = Mock::with(|state| {
        state.qr_script = vec![803];
        state.long = 2500;
    });
    let env = env_for(&mock);
    sign_in(&env);
    mock.clear();
    let list = item(ItemKind::Playlist, &format!("ncm:pl:{}", long::LIST), "x");
    let ask = |cursor| recv(env.host.browse(ID, Some(list.clone()), next_page(cursor, 200)));
    let (mut cursor, mut songs, mut times_busy) = (None, 0, 0);
    // The list itself, then the second thousand twice.
    mock.state().busy = vec![
        ("/v6/playlist/detail", Busy::Code(406)),
        ("/v3/song/detail", Busy::Http(429, Some(1))),
        ("/v3/song/detail", Busy::Code(405)),
    ];
    loop {
        match ask(cursor.clone()) {
            Ok(page) => {
                songs += page.items.len();
                cursor = page.next;
                if cursor.is_none() {
                    break;
                }
            }
            Err(error) => {
                assert_eq!(plugin_error(Err::<(), _>(error)), PluginError::RateLimited);
                times_busy += 1;
            }
        }
    }
    assert_eq!((songs, times_busy), (2500, 3));
    assert_eq!(mock.calls("/v6/playlist/detail"), 2, "busy, then the list");
    assert_eq!(
        mock.calls("/v3/song/detail"),
        4,
        "busy twice, then the second and third thousand"
    );
}

#[test]
fn discover_asks_only_for_the_rest() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    mock.clear();
    mock.state().busy = vec![("/personalized/newsong", Busy::Code(405))];
    assert_eq!(
        plugin_error(recv(env.host.discover(ID))),
        PluginError::RateLimited
    );
    assert_eq!(recv(env.host.discover(ID)).unwrap().len(), 4);
    for (endpoint, calls) in [
        ("/v3/discovery/recommend/songs", 1),
        ("/v1/discovery/recommend/resource", 1),
        ("/personalized/newsong", 2),
        ("/toplist", 1),
    ] {
        assert_eq!(mock.calls(endpoint), calls, "{endpoint}");
    }
}

/// While NetEase is busy the code stays on screen; once it signed the person in, only who that is
/// is asked again, never the code.
#[test]
fn signing_in_waits_for_a_busy_service() {
    let mock = Mock::with(|state| {
        state.qr_script = vec![802, 803];
        state.busy = vec![
            ("/login/qrcode/client/login", Busy::Code(405)),
            ("/login/qrcode/client/login", Busy::Http(429, Some(2))),
            ("/nuser/account/get", Busy::Code(406)),
            ("/nuser/account/get", Busy::Http(503, None)),
        ];
    });
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    // The code, then twice again, then the scan.
    for _ in 0..3 {
        assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    }
    assert!(matches!(next_step(&flow), AuthStep::Waiting { message } if message.contains("Confirm")));
    for _ in 0..2 {
        assert_eq!(
            next_step(&flow),
            AuthStep::Waiting {
                message: "Signed in. Waiting for NetEase Cloud Music to say who you are.".into()
            }
        );
    }
    assert_eq!(
        next_step(&flow),
        AuthStep::Done {
            account: "Mock Listener".into()
        }
    );
    assert_eq!(mock.calls("/login/qrcode/client/login"), 4, "never after 803");
    assert_eq!(mock.calls("/nuser/account/get"), 3);
    assert!(stored_session(&env).unwrap().contains("mockcsrf0001"));
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn a_sign_in_ends_in_plain_words_when_netease_stays_busy() {
    let ends = |busy: Vec<(&'static str, Busy)>| {
        let mock = Mock::with(|state| {
            state.qr_script = vec![801];
            state.busy = busy;
        });
        let env = env_for(&mock);
        assert_eq!(
            final_step(&login(&env.host, ID, AuthKind::Qr)),
            AuthStep::Failed {
                message: "NetEase Cloud Music is busy. Start again in a minute.".into()
            }
        );
    };
    ends(vec![("/login/qrcode/unikey", Busy::Code(405))]);
    ends(vec![("/login/qrcode/client/login", Busy::Code(405)); 3]);
}
