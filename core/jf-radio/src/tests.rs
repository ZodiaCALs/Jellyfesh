use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use jf_plugin_model::{Capability, ContentPolicy, PlaybackMode};
use jf_session::{SourceTrack, TrackRef};

use super::*;

const JELLYFIN: &str = "org.jellyfesh.jellyfin";
const NAVIDROME: &str = "org.jellyfesh.subsonic";

fn library(id: i64, artist: &str) -> Song {
    Song {
        track: TrackRef::Library(id),
        title: format!("Library Song {id}"),
        artist: Some(artist.into()),
        local: true,
    }
}

fn source(plugin: &str, id: &str) -> Song {
    Song {
        track: TrackRef::Source(SourceTrack {
            plugin: plugin.into(),
            id: id.into(),
            title: format!("Song {id}"),
            artist: Some(format!("Artist {id}")),
            album: None,
            duration_ms: Some(200_000),
            artwork_url: None,
            isrc: None,
            artist_id: None,
            album_id: None,
        }),
        title: format!("Song {id}"),
        artist: Some(format!("Artist {id}")),
        local: false,
    }
}

fn ctx() -> Context {
    Context {
        now_ms: 1_000_000,
        online: true,
        suggest: vec![JELLYFIN.into(), NAVIDROME.into()],
        browse: vec![JELLYFIN.into(), NAVIDROME.into()],
        explore: Explore::Balanced,
    }
}

/// Answers every ask: a library seed with library songs, a source seed with
/// that source's songs, `per` of each, named after the seed.
fn answer_all(plan: &Plan, per: usize) -> Vec<Answer> {
    plan.asks
        .iter()
        .map(|ask| {
            let seed = &ask.seed;
            let songs = (0..per)
                .map(|n| match seed.source() {
                    Some(plugin) => source(plugin, &format!("{}-like-{n}", seed.id())),
                    None => library(10_000 + n as i64 + 100 * seed.id().len() as i64, "Someone"),
                })
                .collect();
            Answer {
                seed: seed.id(),
                want: ask.want,
                result: Ok(songs),
            }
        })
        .collect()
}

fn ids(songs: &[Song]) -> Vec<String> {
    songs.iter().map(Song::id).collect()
}

/// The songs of a refill's picks.
fn songs(picks: Vec<Pick>) -> Vec<Song> {
    picks.into_iter().map(|p| p.song).collect()
}

/// Answers each ask with `songs(ask)`.
fn answer_with(plan: &Plan, songs: impl Fn(&Ask) -> Vec<Song>) -> Vec<Answer> {
    plan.asks
        .iter()
        .map(|ask| Answer {
            seed: ask.seed.id(),
            want: ask.want,
            result: Ok(songs(ask)),
        })
        .collect()
}

#[test]
fn songs_have_an_identity_and_a_merge_key() {
    let a = source(JELLYFIN, "1");
    assert_eq!(a.id(), "source:org.jellyfesh.jellyfin:1");
    assert_eq!(a.source(), Some(JELLYFIN));
    assert_eq!(library(7, "x").id(), "library:7");
    assert_eq!(library(7, "x").source(), None);
    let file = Song {
        track: TrackRef::File(PathBuf::from("/music/a.flac")),
        title: "A".into(),
        artist: None,
        local: true,
    };
    assert_eq!(file.id(), "file:/music/a.flac");
    // The same song from two places shares its key, as search merges them.
    let mut live = source(NAVIDROME, "9");
    live.title = "Song 1 (Live)".into();
    live.artist = Some("ARTIST 1 feat. Someone".into());
    assert_eq!(live.key(), a.key());
    assert_ne!(live.id(), a.id());
}

#[test]
fn sources_that_forbid_mixing_or_cannot_play_never_join() {
    let stream = [Capability::Search, Capability::ResolveStream, Capability::Library];
    let open = ContentPolicy::default();
    assert!(source_mixes(&open, PlaybackMode::Stream, &stream));
    // Spotify: its terms keep its songs out of mixed queues, and it plays remotely.
    let spotify = ContentPolicy {
        mixed_queue: false,
        unified_search: false,
        ..ContentPolicy::default()
    };
    assert!(!source_mixes(
        &spotify,
        PlaybackMode::Remote,
        &[Capability::Library]
    ));
    assert!(
        !source_mixes(&spotify, PlaybackMode::Stream, &stream),
        "the policy alone"
    );
    assert!(
        !source_mixes(&open, PlaybackMode::Remote, &stream),
        "remote playback alone"
    );
    // QQ Music's official plugin: links only, no streams.
    assert!(!source_mixes(
        &open,
        PlaybackMode::Stream,
        &[Capability::Search, Capability::Browse]
    ));
    assert!(source_suggests(&[Capability::Similar]));
    assert!(!source_suggests(&stream));
    // An album's songs only from a source that suggests and browses: the unofficial plugins
    // declare no `similar`, so only their liked songs play.
    assert!(source_browses(&[Capability::Similar, Capability::Browse]));
    assert!(!source_browses(&[Capability::Browse, Capability::ResolveStream]));
    assert!(!source_browses(&[Capability::Similar]));
}

#[test]
fn seeds_are_the_favourites_then_each_sources_likes_each_once() {
    let seeds = seeds(
        vec![library(1, "a"), source(JELLYFIN, "x"), library(2, "b")],
        vec![
            vec![source(JELLYFIN, "x"), source(JELLYFIN, "y")],
            vec![source(NAVIDROME, "x")],
        ],
    );
    assert_eq!(
        ids(&seeds),
        [
            "library:1",
            "source:org.jellyfesh.jellyfin:x",
            "library:2",
            "source:org.jellyfesh.jellyfin:y",
            "source:org.jellyfesh.subsonic:x",
        ]
    );
    let many: Vec<Song> = (0..5000).map(|n| library(n, "a")).collect();
    assert_eq!(super::seeds(many, Vec::new()).len(), MAX_SEEDS);
}

#[test]
fn refills_keep_five_ahead_and_never_overlap_or_spin() {
    assert_eq!(refill(0, false, false), AHEAD);
    assert_eq!(refill(2, false, false), 3);
    assert_eq!(refill(REFILL_BELOW, false, false), 0);
    assert_eq!(refill(10, false, false), 0);
    assert_eq!(refill(0, true, false), 0, "one refill at a time");
    assert_eq!(
        refill(0, false, true),
        0,
        "quiet after a refill that found nothing"
    );
}

#[test]
fn seed_choice_spans_every_source_and_the_library() {
    let seeds = seeds(
        vec![library(1, "a"), library(2, "b")],
        vec![
            (0..4).map(|n| source(JELLYFIN, &n.to_string())).collect(),
            (0..4).map(|n| source(NAVIDROME, &n.to_string())).collect(),
        ],
    );
    let mut station = Station::new(7);
    let mut asked: HashMap<String, usize> = HashMap::new();
    for _ in 0..200 {
        let plan = station.plan(&seeds, AHEAD, &ctx());
        let sources = plan.asks.iter().filter(|a| a.seed.source().is_some()).count();
        assert!(sources <= CALLS, "{sources} calls in one refill");
        for ask in &plan.asks {
            *asked
                .entry(ask.seed.source().unwrap_or("library").to_owned())
                .or_default() += 1;
        }
        // Answers are not kept here, so every refill asks again.
        station.answers.clear();
    }
    for origin in ["library", JELLYFIN, NAVIDROME] {
        assert!(
            asked.get(origin).copied().unwrap_or(0) > 20,
            "{origin}: {asked:?}"
        );
    }
}

#[test]
fn liked_songs_are_mixed_in_now_and_then() {
    let liked: Vec<Song> = (0..30).map(|n| source(JELLYFIN, &format!("liked{n}"))).collect();
    let mut station = Station::new(11);
    let (mut from_likes, mut total) = (0, 0);
    for _ in 0..120 {
        let plan = station.plan(&liked, AHEAD, &ctx());
        let answers = answer_all(&plan, ASK as usize);
        for song in songs(station.pick(plan, answers, &liked, &ctx())) {
            total += 1;
            if liked.iter().any(|l| l.id() == song.id()) {
                from_likes += 1;
            }
        }
        station.answers.clear();
    }
    let share = f64::from(from_likes) / f64::from(total);
    assert!(total >= 500, "{total}");
    assert!(
        (0.15..0.35).contains(&share),
        "liked songs are {share:.2} of the picks"
    );
}

#[test]
fn nothing_repeats_within_the_window() {
    let liked: Vec<Song> = (0..40).map(|n| source(JELLYFIN, &format!("l{n}"))).collect();
    let mut station = Station::new(3);
    // Each song with the window it was picked under.
    let mut played: Vec<(String, usize)> = Vec::new();
    for round in 0..60 {
        let plan = station.plan(&liked, AHEAD, &ctx());
        // The source knows only a few songs like each seed, often the same ones.
        let answers = answer_with(&plan, |_| {
            (0..6)
                .map(|n| source(JELLYFIN, &format!("s{}", (3 * round + n) % 70)))
                .collect()
        });
        // The window holds at most all but one of the songs that may play now.
        let pool: BTreeSet<String> = liked
            .iter()
            .chain(answers.iter().flat_map(|a| a.result.as_ref().unwrap()))
            .map(Song::key)
            .collect();
        let picked = songs(station.pick(plan, answers, &liked, &ctx()));
        let window = station.window().min(pool.len() - 1);
        played.extend(picked.iter().map(|song| (song.key(), window)));
        station.answers.clear();
    }
    assert!(played.len() > 250, "{}", played.len());
    assert_eq!(station.window(), RECENT, "a hundred songs seen: the whole window");
    assert!(
        played.iter().all(|(_, w)| *w >= 40),
        "the window stays wide with many songs to play"
    );
    for (i, (key, window)) in played.iter().enumerate() {
        let before = &played[i.saturating_sub(*window)..i];
        assert!(
            !before.iter().any(|(k, _)| k == key),
            "{key} again within {window} songs"
        );
    }
}

#[test]
fn a_few_liked_songs_take_turns_and_never_follow_themselves() {
    let liked = vec![library(1, "a"), library(2, "b"), library(3, "c")];
    let mut station = Station::new(5);
    let first = station.start(&liked, &ctx()).unwrap();
    let mut played = vec![first.id()];
    for _ in 0..30 {
        let plan = station.plan(&liked, 1, &ctx());
        // The library knows nothing like them.
        let answers = answer_with(&plan, |_| Vec::new());
        let picked = songs(station.pick(plan, answers, &liked, &ctx()));
        assert_eq!(picked.len(), 1, "a liked song takes the place of a similar one");
        played.push(picked[0].id());
    }
    for pair in played.windows(2) {
        assert_ne!(pair[0], pair[1]);
    }
    for song in &liked {
        assert!(played.contains(&song.id()), "{} took its turn", song.id());
    }
}

#[test]
fn with_two_liked_songs_refills_stay_full_from_the_answers() {
    let liked = vec![source(JELLYFIN, "a"), source(JELLYFIN, "b")];
    for seed in 0..40 {
        let mut station = Station::new(seed);
        let first = station.start(&liked, &ctx()).unwrap();
        station.played(&first);
        let plan = station.plan(&liked, AHEAD, &ctx());
        let answers = answer_all(&plan, ASK as usize);
        let picked = songs(station.pick(plan, answers, &liked, &ctx()));
        assert_eq!(
            picked.len(),
            AHEAD,
            "station {seed}: a liked slot with no liked song left takes an answer's song"
        );
        assert!(!ids(&picked).contains(&first.id()), "station {seed}");
    }
}

#[test]
fn a_refill_plans_no_more_liked_songs_than_may_play() {
    let liked = vec![
        source(JELLYFIN, "a"),
        source(JELLYFIN, "b"),
        source(JELLYFIN, "c"),
    ];
    for seed in 0..300 {
        let mut station = Station::new(seed);
        station.start(&liked, &ctx()).unwrap();
        // The first song is among the latest: two liked songs may be picked.
        let plan = station.plan(&liked, AHEAD, &ctx());
        let liked_slots = plan.slots.iter().filter(|slot| **slot == Slot::Liked).count();
        assert!(liked_slots <= 2, "station {seed}: {:?}", plan.slots);
        assert!(
            !plan.asks.is_empty(),
            "station {seed}: the other slots ask for similar songs"
        );
    }
}

#[test]
fn liked_slots_take_answers_kept_from_earlier_refills_rather_than_repeat() {
    let liked = vec![
        source(JELLYFIN, "a"),
        source(JELLYFIN, "b"),
        source(JELLYFIN, "c"),
    ];
    let mut station = Station::new(1);
    let mut played = vec![station.start(&liked, &ctx()).unwrap()];
    // A refill asks about every liked song; their answers are kept.
    let plan = Plan {
        slots: liked
            .iter()
            .map(|song| Slot::Similar {
                reach: Reach::Like,
                seeds: vec![song.id()],
            })
            .collect(),
        asks: liked
            .iter()
            .map(|seed| Ask {
                seed: seed.clone(),
                want: Want::Like,
            })
            .collect(),
        rng: 1,
    };
    let answers = answer_all(&plan, ASK as usize);
    played.extend(songs(station.pick(plan, answers, &liked, &ctx())));
    // Then the other liked songs play: all three are among the latest.
    for song in &liked {
        if !played.iter().any(|p| p.id() == song.id()) {
            station.played(song);
            played.push(song.clone());
        }
    }
    assert_eq!(played.len(), 6);
    // A refill that draws only liked slots asks nothing: the kept answers fill
    // it. (The window was all but one of the three liked songs, so they came
    // back while sixty songs like them had not played.)
    let plan = Plan {
        slots: vec![Slot::Liked; 3],
        asks: Vec::new(),
        rng: 2,
    };
    let picked = songs(station.pick(plan, Vec::new(), &liked, &ctx()));
    assert_eq!(picked.len(), 3, "kept answers fill the liked slots");
    for song in &picked {
        assert!(
            !played.iter().any(|p| p.id() == song.id()),
            "{} came back",
            song.id()
        );
    }
}

/// Jellyfesh Web's Radio unit test, for many stations: three liked songs of
/// one source that answers twenty songs like each; the first song and five
/// after it, then twelve songs played, the queue refilled as each starts.
/// Sixty-three songs to play: none comes back, and every refill is full.
#[test]
fn three_liked_songs_and_their_answers_play_eighteen_songs_without_a_repeat() {
    const MUSIC: &str = "org.example.music";
    let liked = vec![source(MUSIC, "a"), source(MUSIC, "b"), source(MUSIC, "c")];
    let ctx = Context {
        now_ms: 1_000_000,
        online: true,
        suggest: vec![MUSIC.into()],
        browse: vec![MUSIC.into()],
        explore: Explore::Balanced,
    };
    for seed in 0..200 {
        let mut station = Station::new(seed);
        let first = station.start(&liked, &ctx).unwrap();
        let mut queue = vec![first.clone()];
        // Starting fills the queue; the first song starts meanwhile.
        let plan = station.plan(&liked, refill(0, false, false), &ctx);
        let answers = answer_all(&plan, ASK as usize);
        station.played(&first);
        queue.extend(songs(station.pick(plan, answers, &liked, &ctx)));
        assert_eq!(queue.len(), 1 + AHEAD, "station {seed}");
        for position in 1..=12 {
            station.played(&queue[position]);
            let need = refill(queue.len() - position - 1, false, false);
            if need > 0 {
                let plan = station.plan(&liked, need, &ctx);
                let answers = answer_all(&plan, ASK as usize);
                let picked = songs(station.pick(plan, answers, &liked, &ctx));
                assert_eq!(picked.len(), need, "station {seed}: a full refill");
                queue.extend(picked);
            }
        }
        assert_eq!(queue.len(), 18, "station {seed}");
        let distinct: BTreeSet<String> = queue.iter().map(Song::id).collect();
        assert_eq!(distinct.len(), queue.len(), "station {seed}: {:?}", ids(&queue));
    }
}

#[test]
fn a_few_songs_each_come_back_only_after_all_the_others() {
    let liked = vec![library(1, "a"), library(2, "b"), library(3, "c"), library(4, "d")];
    let mut station = Station::new(11);
    let mut played = vec![station.start(&liked, &ctx()).unwrap().id()];
    for _ in 0..20 {
        let plan = station.plan(&liked, 1, &ctx());
        let answers = answer_all(&plan, 0);
        let picked = songs(station.pick(plan, answers, &liked, &ctx()));
        assert_eq!(
            picked.len(),
            1,
            "a song every time: the window never holds them all"
        );
        played.push(picked[0].id());
    }
    for turn in played.windows(4) {
        let distinct: BTreeSet<&String> = turn.iter().collect();
        assert_eq!(distinct.len(), 4, "each song once in every four: {turn:?}");
    }
}

#[test]
fn offline_radio_never_runs_dry_on_a_few_local_songs() {
    let local = vec![library(1, "a"), library(2, "b"), library(3, "c")];
    let mut station = Station::new(12);
    // Online, the source answered with many songs: the station has seen them.
    let remote: Vec<Song> = (0..60).map(|n| source(JELLYFIN, &format!("r{n}"))).collect();
    station.played(&local[0]);
    let mut seeds = local.clone();
    seeds.push(source(JELLYFIN, "liked"));
    station.see(&remote);
    let offline = Context {
        online: false,
        ..ctx()
    };
    for round in 0..12 {
        let plan = station.plan(&seeds, 2, &offline);
        assert!(
            plan.asks.iter().all(|s| s.seed.source().is_none()),
            "no source is asked offline"
        );
        let answers = answer_all(&plan, 0);
        let picked = songs(station.pick(plan, answers, &seeds, &offline));
        assert!(!picked.is_empty(), "round {round}: local songs keep playing");
        assert!(picked.iter().all(|s| s.local));
        for song in &picked {
            station.played(song);
        }
    }
}

#[test]
fn one_liked_song_and_nothing_like_it_plays_once() {
    let liked = vec![library(1, "a")];
    let mut station = Station::new(5);
    assert!(station.start(&liked, &ctx()).is_some());
    let plan = station.plan(&liked, AHEAD, &ctx());
    let answers = answer_all(&plan, 0);
    assert!(
        station.pick(plan, answers, &liked, &ctx()).is_empty(),
        "nothing new: the refill adds nothing rather than repeat it"
    );
}

#[test]
fn offline_only_local_songs_play_and_no_source_is_asked() {
    let mut downloaded = source(JELLYFIN, "kept");
    downloaded.local = true;
    let liked = vec![
        library(1, "a"),
        source(JELLYFIN, "x"),
        source(NAVIDROME, "y"),
        downloaded.clone(),
    ];
    let offline = Context {
        online: false,
        ..ctx()
    };
    let mut station = Station::new(9);
    for _ in 0..40 {
        let plan = station.plan(&liked, AHEAD, &offline);
        assert!(
            plan.asks.iter().all(|a| a.seed.source().is_none()),
            "only the library is asked offline"
        );
        let answers = answer_with(&plan, |_| vec![library(50, "a"), library(51, "a")]);
        for song in songs(station.pick(plan, answers, &liked, &offline)) {
            assert!(song.local, "{} plays offline", song.id());
        }
    }
    // A station with only sources' songs has nothing to start offline.
    let mut empty = Station::new(1);
    assert_eq!(empty.start(&[source(JELLYFIN, "x")], &offline), None);
    assert_eq!(empty.start(&[downloaded.clone()], &offline), Some(downloaded));
}

#[test]
fn a_failing_source_rests_and_comes_back() {
    let liked = vec![source(JELLYFIN, "j1"), source(JELLYFIN, "j2"), library(1, "a")];
    let mut station = Station::new(21);
    let now = ctx();
    // Plan until Jellyfin is asked, then fail it.
    let mut plan = station.plan(&liked, AHEAD, &now);
    while !plan.asks.iter().any(|a| a.seed.source() == Some(JELLYFIN)) {
        plan = station.plan(&liked, AHEAD, &now);
    }
    let answers = plan
        .asks
        .iter()
        .map(|ask| Answer {
            seed: ask.seed.id(),
            want: ask.want,
            result: match ask.seed.source() {
                Some(_) => Err(Failure::Failed("the server is down".into())),
                None => Ok(vec![library(2, "a"), library(3, "a")]),
            },
        })
        .collect();
    let picked = songs(station.pick(plan, answers, &liked, &now));
    assert!(station.resting(JELLYFIN, now.now_ms));
    assert!(
        picked.iter().all(|s| s.source().is_none()),
        "neither its similar songs nor its liked songs while it rests: {:?}",
        ids(&picked)
    );
    for _ in 0..20 {
        let plan = station.plan(&liked, AHEAD, &now);
        assert!(
            plan.asks.iter().all(|a| a.seed.source().is_none()),
            "not asked while it rests"
        );
    }
    // Two minutes later it is asked again; failing again doubles the rest.
    let later = Context {
        now_ms: now.now_ms + REST_FIRST_MS,
        ..ctx()
    };
    assert!(!station.resting(JELLYFIN, later.now_ms));
    station.failed(JELLYFIN, later.now_ms);
    assert!(station.resting(JELLYFIN, later.now_ms + REST_FIRST_MS));
    assert!(!station.resting(JELLYFIN, later.now_ms + 2 * REST_FIRST_MS));
    for _ in 0..10 {
        station.failed(JELLYFIN, later.now_ms);
    }
    assert!(station.resting(JELLYFIN, later.now_ms + REST_MAX_MS - 1));
    assert!(
        !station.resting(JELLYFIN, later.now_ms + REST_MAX_MS),
        "at most half an hour"
    );
    station.succeeded(JELLYFIN);
    assert!(!station.resting(JELLYFIN, later.now_ms));
}

#[test]
fn a_source_without_similar_songs_is_not_asked_again() {
    let liked: Vec<Song> = (0..6).map(|n| source(NAVIDROME, &n.to_string())).collect();
    let mut station = Station::new(2);
    let mut plan = station.plan(&liked, AHEAD, &ctx());
    while plan.asks.is_empty() {
        plan = station.plan(&liked, AHEAD, &ctx());
    }
    let answers = plan
        .asks
        .iter()
        .map(|ask| Answer {
            seed: ask.seed.id(),
            want: ask.want,
            result: Err(Failure::Unsupported),
        })
        .collect();
    let picked = station.pick(plan, answers, &liked, &ctx());
    assert!(!picked.is_empty(), "its liked songs still play");
    assert!(station.silent(NAVIDROME) && !station.resting(NAVIDROME, ctx().now_ms));
    for _ in 0..20 {
        let plan = station.plan(&liked, AHEAD, &ctx());
        assert!(plan.asks.is_empty());
        assert!(plan.slots.iter().all(|s| *s == Slot::Liked));
    }
    // Nor is a source that does not declare `similar`.
    let mut other = Station::new(2);
    let quiet = Context {
        suggest: Vec::new(),
        ..ctx()
    };
    assert!(other.plan(&liked, AHEAD, &quiet).asks.is_empty());
}

#[test]
fn answers_are_kept_for_half_an_hour() {
    let liked = vec![source(JELLYFIN, "only")];
    let mut station = Station::new(4);
    let mut plan = station.plan(&liked, AHEAD, &ctx());
    while plan.asks.is_empty() {
        plan = station.plan(&liked, AHEAD, &ctx());
    }
    let answers = answer_all(&plan, 10);
    assert!(!station.pick(plan, answers, &liked, &ctx()).is_empty());
    // A second hop may ask about the songs found; the liked song's answer is kept.
    let asks_it = |plan: &Plan| plan.asks.iter().any(|a| a.seed.id() == liked[0].id());
    for _ in 0..10 {
        assert!(!asks_it(&station.plan(&liked, AHEAD, &ctx())), "the kept answer");
    }
    let later = Context {
        now_ms: ctx().now_ms + ANSWER_KEPT_MS,
        ..ctx()
    };
    let mut asked = false;
    for _ in 0..10 {
        asked |= asks_it(&station.plan(&liked, AHEAD, &later));
    }
    assert!(asked, "asked again after half an hour");
}

#[test]
fn the_same_state_and_answers_make_the_same_picks() {
    let liked: Vec<Song> = (0..12)
        .map(|n| match n % 3 {
            0 => library(n, "a"),
            1 => source(JELLYFIN, &n.to_string()),
            _ => source(NAVIDROME, &n.to_string()),
        })
        .collect();
    let run = |station: &mut Station| {
        let mut all = Vec::new();
        let first = station.start(&liked, &ctx()).unwrap();
        all.push(first.id());
        for _ in 0..8 {
            let plan = station.plan(&liked, AHEAD, &ctx());
            let answers = answer_all(&plan, 6);
            all.extend(ids(&songs(station.pick(plan, answers, &liked, &ctx()))));
        }
        all
    };
    let mut a = Station::new(42);
    let mut b = Station::new(42);
    assert_eq!(run(&mut a), run(&mut b));
    assert_ne!(run(&mut Station::new(42)), run(&mut Station::new(43)));

    // A station kept as JSON goes on where it was (without the kept answers).
    let json = serde_json::to_string(&a).unwrap();
    let mut restored: Station = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, a);
    a.answers.clear();
    let plan_a = a.plan(&liked, AHEAD, &ctx());
    let plan_b = restored.plan(&liked, AHEAD, &ctx());
    assert_eq!(plan_a, plan_b);
}

#[test]
fn played_songs_join_the_window() {
    let liked = vec![library(1, "a"), library(2, "b")];
    let mut station = Station::new(8);
    let queued_by_hand = library(99, "z");
    station.played(&queued_by_hand);
    assert!(station.recent(&queued_by_hand));
    let plan = station.plan(&liked, 1, &ctx());
    let answers = answer_with(&plan, |_| vec![queued_by_hand.clone()]);
    let picked = songs(station.pick(plan, answers, &liked, &ctx()));
    assert!(!ids(&picked).contains(&queued_by_hand.id()), "it just played");
}

// ---- Radio's range (ADR-0040) ------------------------------------------------------------------

#[test]
fn explore_steps_widen_from_familiar_to_adventurous() {
    let [familiar, balanced, adventurous] = Explore::ALL.map(Explore::range);
    assert_eq!(Explore::default(), Explore::Balanced, "wider by default");
    assert_eq!(balanced.liked_one_in, LIKED_ONE_IN);
    // Fewer liked songs, more second hops, the same artist later, from Familiar to Adventurous.
    assert!(
        familiar.liked_one_in < balanced.liked_one_in && balanced.liked_one_in < adventurous.liked_one_in
    );
    let hop = |r: Range| f64::from(r.hop.0) / f64::from(r.hop.1);
    assert!(hop(familiar) == 0.0 && hop(balanced) > 0.0 && hop(adventurous) > hop(balanced));
    assert!(familiar.artist_gap < balanced.artist_gap && balanced.artist_gap < adventurous.artist_gap);
    // An artist's other songs stay close to the liked songs: Familiar takes the most of them.
    assert!(familiar.artist_one_in < balanced.artist_one_in && adventurous.artist_one_in == 0);
    assert_eq!(
        [familiar.lean, balanced.lean, adventurous.lean],
        [Lean::Known, Lean::Neither, Lean::New]
    );
    // The settings keep the steps by these names.
    let names: Vec<String> = Explore::ALL
        .iter()
        .map(|e| serde_json::to_value(e).unwrap().as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["familiar", "balanced", "adventurous"]);
    let ctx: Context = serde_json::from_str(r#"{"now_ms": 1, "online": true, "suggest": []}"#).unwrap();
    assert_eq!(
        (ctx.explore, ctx.browse.len()),
        (Explore::Balanced, 0),
        "a context without them"
    );
}

/// The reach tests' catalogue: artists on a line, each with thirty songs on three albums, and one
/// in a hundred liked. A song like another is by an artist up to six places from its artist (the
/// same one now and then), so a song like a song found that way lands further from the liked
/// artists: what a second hop does on a real service.
const WORLD: &str = "org.example.world";

fn world_song(position: i64, n: u64) -> Song {
    let id = format!("{position}-{n}");
    Song {
        track: TrackRef::Source(SourceTrack {
            plugin: WORLD.into(),
            id: id.clone(),
            title: format!("Song {id}"),
            artist: Some(format!("Artist {position}")),
            album: Some(format!("Album {position}-{}", n / 10)),
            duration_ms: Some(200_000),
            artwork_url: None,
            isrc: None,
            artist_id: Some(format!("ar-{position}")),
            album_id: Some(format!("al-{position}-{}", n / 10)),
        }),
        title: format!("Song {id}"),
        artist: Some(format!("Artist {position}")),
        local: false,
    }
}

/// Eight liked artists a hundred places apart, four liked songs each.
fn world_liked() -> Vec<Song> {
    (0..8)
        .flat_map(|a| (0..4).map(move |n| world_song(100 * a, n)))
        .collect()
}

fn world_position(song: &Song) -> i64 {
    song.artist.as_deref().unwrap()["Artist ".len()..]
        .parse()
        .unwrap()
}

/// How far a song's artist is from the nearest liked artist.
fn world_distance(song: &Song) -> i64 {
    let p = world_position(song).rem_euclid(100);
    p.min(100 - p)
}

/// The world's answer to an ask: twenty songs near the seed's artist for songs like it, the
/// seed's album for an artist's songs.
fn world_answer(ask: &Ask) -> Vec<Song> {
    let position = world_position(&ask.seed);
    match ask.want {
        Want::Artist => {
            let album: u64 = ask.album().unwrap().rsplit('-').next().unwrap().parse().unwrap();
            (0..10).map(|n| world_song(position, 10 * album + n)).collect()
        }
        Want::Like => {
            let h = ask.seed.id().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            });
            (0..u64::from(ASK))
                .map(|i| {
                    let r = mix(h, i);
                    let offset = (r % 13) as i64 - 6;
                    world_song(position + offset, (r >> 8) % 30)
                })
                .collect()
        }
    }
}

/// A station played for `length` songs, as the apps play it: the first song, a refill at once,
/// then each song in turn (four minutes each), refilling as fewer than three stay queued.
struct Session {
    picks: Vec<Pick>,
    /// The source calls of each refill.
    calls: Vec<usize>,
    /// Each song's window when it was picked.
    windows: Vec<usize>,
}

fn session(explore: Explore, seed: u64, length: usize) -> Session {
    let liked = world_liked();
    let mut ctx = Context {
        now_ms: 1_000_000,
        online: true,
        suggest: vec![WORLD.into()],
        browse: vec![WORLD.into()],
        explore,
    };
    let mut station = Station::new(seed);
    let first = station.start(&liked, &ctx).unwrap();
    let mut session = Session {
        picks: vec![Pick {
            song: first,
            reach: Reach::Liked,
        }],
        calls: Vec::new(),
        windows: vec![0],
    };
    let mut position = 0;
    let mut need = refill(0, false, false);
    while session.picks.len() < length {
        if need > 0 {
            let plan = station.plan(&liked, need, &ctx);
            session
                .calls
                .push(plan.asks.iter().filter(|a| a.seed.source().is_some()).count());
            let answers = answer_with(&plan, world_answer);
            if position == 0 && session.picks.len() == 1 {
                // The first song starts while the first refill is on its way.
                station.played(&session.picks[0].song);
            }
            let picked = station.pick(plan, answers, &liked, &ctx);
            assert!(!picked.is_empty(), "station {seed}: the world never runs dry");
            session
                .windows
                .extend(std::iter::repeat_n(station.window(), picked.len()));
            session.picks.extend(picked);
        }
        position += 1;
        assert!(
            position < session.picks.len(),
            "station {seed}: the queue ran out"
        );
        station.played(&session.picks[position].song);
        ctx.now_ms += 4 * 60 * 1000;
        need = refill(session.picks.len() - position - 1, false, false);
    }
    session.picks.truncate(length);
    session
}

/// What a step's sessions reached, over many stations.
#[derive(Debug, Default)]
struct Reached {
    songs: usize,
    liked: usize,
    artist: usize,
    hop: usize,
    /// Songs by artists none of the liked songs is by.
    new: usize,
    /// Distinct artists, summed over the sessions.
    artists: usize,
    /// The artists' distance from the liked artists, summed.
    distance: i64,
    /// Songs by artists more than six places from every liked artist: no single hop reaches
    /// them.
    beyond: usize,
}

impl Reached {
    fn share(&self, n: usize) -> f64 {
        n as f64 / self.songs as f64
    }
}

const STATIONS: u64 = 12;
const LENGTH: usize = 150;

fn reached(explore: Explore) -> Reached {
    let mut r = Reached::default();
    for seed in 0..STATIONS {
        let s = session(explore, seed, LENGTH);
        let gap = explore.range().artist_gap;
        // Budgets: never more than three source calls in a refill.
        assert!(
            s.calls.iter().all(|c| *c <= CALLS),
            "{explore:?} {seed}: {:?}",
            s.calls
        );
        for (i, pick) in s.picks.iter().enumerate() {
            // No repeats inside the window, the one each song was picked under.
            let window = s.windows[i].min(i);
            let before = &s.picks[i - window..i];
            assert!(
                !before.iter().any(|p| p.song.key() == pick.song.key()),
                "{explore:?} {seed}: {} again within {window} songs",
                pick.song.id()
            );
            // The same artist waits its turn: the world always has others.
            let near = &s.picks[i.saturating_sub(gap)..i];
            assert!(
                !near
                    .iter()
                    .any(|p| p.song.main_artist() == pick.song.main_artist()),
                "{explore:?} {seed}: {} within {gap} songs of its artist",
                pick.song.id()
            );
        }
        let artists: BTreeSet<String> = s.picks.iter().map(|p| p.song.main_artist()).collect();
        r.artists += artists.len();
        for pick in &s.picks {
            r.songs += 1;
            match pick.reach {
                Reach::Liked => r.liked += 1,
                Reach::Artist => r.artist += 1,
                Reach::Hop => r.hop += 1,
                Reach::Like => {}
            }
            let distance = world_distance(&pick.song);
            r.distance += distance;
            if distance != 0 {
                r.new += 1;
            }
            if distance > 6 {
                assert_eq!(pick.reach, Reach::Hop, "{explore:?} {seed}: {pick:?}");
                r.beyond += 1;
            }
        }
    }
    r
}

#[test]
fn adventurous_reaches_further_than_balanced_and_familiar_stays_close() {
    let [familiar, balanced, adventurous] = Explore::ALL.map(reached);
    for (step, r) in [
        ("Familiar", &familiar),
        ("Balanced", &balanced),
        ("Adventurous", &adventurous),
    ] {
        println!(
            "{step}: {} songs; liked {:.2}, artist {:.2}, second hop {:.2}, other artists {:.2}; \
             {:.1} artists a session; distance {:.2}",
            r.songs,
            r.share(r.liked),
            r.share(r.artist),
            r.share(r.hop),
            r.share(r.new),
            r.artists as f64 / STATIONS as f64,
            r.distance as f64 / r.songs as f64,
        );
    }
    // Familiar takes no second hop; Adventurous takes the most.
    assert_eq!(familiar.hop, 0);
    assert!(balanced.share(balanced.hop) > 0.08, "{balanced:?}");
    assert!(adventurous.share(adventurous.hop) > 2.0 * balanced.share(balanced.hop));
    // More distinct artists, more of them not among the liked songs', further away.
    assert!(adventurous.artists > balanced.artists && balanced.artists > familiar.artists);
    assert!(adventurous.new > balanced.new && balanced.new > familiar.new);
    assert!(adventurous.distance > balanced.distance && balanced.distance > familiar.distance);
    // Familiar stays close: most of its songs are liked songs or by the liked songs' artists.
    assert!(familiar.share(familiar.liked) > balanced.share(balanced.liked));
    assert!(balanced.share(balanced.liked) > adventurous.share(adventurous.liked));
    assert!(
        familiar.share(familiar.songs - familiar.new) > 0.65,
        "{familiar:?}"
    );
    assert!(familiar.share(familiar.artist) > balanced.share(balanced.artist));
    assert_eq!(adventurous.artist, 0, "no artist's songs at Adventurous");
}

#[test]
fn balanced_reaches_further_than_radio_did() {
    // v0.1.0's Radio: a liked song one time in four, otherwise a song like a liked song: one hop,
    // so never an artist more than six places from a liked one here. Balanced keeps the liked
    // songs' share, and also plays the liked artists' album songs and songs a second hop finds,
    // some of them by artists no single hop reaches.
    let balanced = reached(Explore::Balanced);
    assert!(
        (0.18..0.32).contains(&balanced.share(balanced.liked)),
        "{balanced:?}"
    );
    assert!(balanced.share(balanced.hop) > 0.12, "{balanced:?}");
    assert!(balanced.share(balanced.artist) > 0.04, "{balanced:?}");
    let beyond = balanced.beyond;
    // One hop alone, as v0.1.0 asked: answers only for the liked songs, no album.
    let mut one_hop = 0;
    for seed in 0..STATIONS {
        let liked = world_liked();
        let mut station = Station::new(seed);
        let ctx = Context {
            now_ms: 1_000_000,
            online: true,
            suggest: vec![WORLD.into()],
            browse: Vec::new(),
            explore: Explore::Balanced,
        };
        for _ in 0..LENGTH / AHEAD {
            let plan = station.plan(&liked, AHEAD, &ctx);
            let answers = answer_with(&plan, world_answer);
            for song in songs(station.pick(plan, answers, &liked, &ctx)) {
                one_hop = one_hop.max(world_distance(&song));
            }
            station.found.clear();
        }
    }
    println!(
        "Balanced: {beyond} songs beyond one hop in {} songs; one hop reaches {one_hop} places",
        balanced.songs
    );
    assert!(one_hop <= 6 && beyond > 20, "{beyond} beyond, one hop {one_hop}");
}

#[test]
fn every_step_keeps_the_budget_and_asks_only_sources_that_suggest() {
    const UNOFFICIAL: &str = "org.example.unofficial";
    let mut liked = world_liked();
    // An unofficial plugin's liked songs: no `similar`, so they only play as liked songs.
    let unofficial: Vec<Song> = (0..6)
        .map(|n| {
            let mut song = world_song(5_000 + n, 0);
            if let TrackRef::Source(t) = &mut song.track {
                t.plugin = UNOFFICIAL.into();
            }
            song
        })
        .collect();
    liked.extend(unofficial.iter().cloned());
    for explore in Explore::ALL {
        let mut station = Station::new(31);
        let mut ctx = Context {
            now_ms: 1_000_000,
            online: true,
            suggest: vec![WORLD.into()],
            // Even listed here, a source that does not suggest is never asked.
            browse: vec![WORLD.into(), UNOFFICIAL.into()],
            explore,
        };
        for round in 0..80 {
            let plan = station.plan(&liked, AHEAD, &ctx);
            let calls = plan.asks.iter().filter(|a| a.seed.source().is_some()).count();
            assert!(calls <= CALLS, "{explore:?} round {round}: {calls} calls");
            for ask in &plan.asks {
                assert_eq!(ask.seed.source(), Some(WORLD), "{explore:?}: {ask:?}");
                if ask.want == Want::Artist {
                    assert!(ask.album().is_some(), "an album to list");
                }
            }
            let answers = answer_with(&plan, world_answer);
            for pick in station.pick(plan, answers, &liked, &ctx) {
                if pick.song.source() == Some(UNOFFICIAL) {
                    assert_eq!(pick.reach, Reach::Liked, "{explore:?}: {pick:?}");
                }
                station.played(&pick.song);
            }
            assert!(station.found().all(|s| s.source() == Some(WORLD)));
            ctx.now_ms += 10 * 60 * 1000;
        }
        // Offline, resting or silent: nothing is asked at any step.
        let offline = Context {
            online: false,
            ..ctx.clone()
        };
        assert!(station.plan(&liked, AHEAD, &offline).asks.is_empty());
        station.failed(WORLD, ctx.now_ms);
        assert!(
            station.plan(&liked, AHEAD, &ctx).asks.is_empty(),
            "{explore:?}: resting"
        );
        station.succeeded(WORLD);
        station.silent.insert(WORLD.into());
        assert!(
            station
                .plan(&liked, AHEAD, &ctx)
                .asks
                .iter()
                .all(|a| a.want == Want::Artist),
            "{explore:?}: silent, only albums"
        );
    }
}

#[test]
fn more_of_the_liked_songs_seed_radio_before_any_is_asked_again() {
    // Two hundred liked songs, ten minutes a refill, so answers expire after three refills: each
    // call goes to a liked song not asked before. v0.1.0 drew any liked song, so once answers
    // expired, about one call in five asked one again.
    let liked: Vec<Song> = (0..200).map(|n| source(JELLYFIN, &format!("liked{n}"))).collect();
    for explore in Explore::ALL {
        let mut station = Station::new(77);
        let mut ctx = Context { explore, ..ctx() };
        let mut asked: Vec<String> = Vec::new();
        for _ in 0..40 {
            let plan = station.plan(&liked, AHEAD, &ctx);
            asked.extend(
                plan.asks
                    .iter()
                    .filter(|a| liked.iter().any(|l| l.id() == a.seed.id()))
                    .map(|a| a.seed.id()),
            );
            let answers = answer_all(&plan, ASK as usize);
            for song in songs(station.pick(plan, answers, &liked, &ctx)) {
                station.played(&song);
            }
            ctx.now_ms += 10 * 60 * 1000;
        }
        let distinct: BTreeSet<&String> = asked.iter().collect();
        println!(
            "{explore:?}: {} liked songs asked, {} of them once",
            asked.len(),
            distinct.len()
        );
        assert!(asked.len() > 60, "{explore:?}: {}", asked.len());
        assert_eq!(
            distinct.len(),
            asked.len(),
            "{explore:?}: a liked song asked twice"
        );
    }
}

#[test]
fn second_hops_start_from_songs_found_from_the_liked_songs() {
    let liked = world_liked();
    let ctx = Context {
        now_ms: 1_000_000,
        online: true,
        suggest: vec![WORLD.into()],
        browse: vec![WORLD.into()],
        explore: Explore::Adventurous,
    };
    let mut station = Station::new(5);
    let mut hops = 0;
    for _ in 0..30 {
        let plan = station.plan(&liked, AHEAD, &ctx);
        let found: Vec<String> = station.found().map(Song::id).collect();
        for slot in &plan.slots {
            if let Slot::Similar {
                reach: Reach::Hop,
                seeds,
            } = slot
            {
                hops += 1;
                assert!(
                    seeds.iter().all(|s| found.contains(s)),
                    "a hop starts from a song found"
                );
            }
        }
        let answers = answer_with(&plan, world_answer);
        let picks = station.pick(plan, answers, &liked, &ctx);
        let found: Vec<String> = station.found().map(Song::id).collect();
        for pick in &picks {
            let kept = found.contains(&pick.song.id());
            match pick.reach {
                // What a hop found starts no third hop, and the liked songs are seeds already.
                Reach::Hop | Reach::Liked => assert!(!kept, "{pick:?}"),
                Reach::Like | Reach::Artist => assert!(kept, "{pick:?}"),
            }
            station.played(&pick.song);
        }
        assert!(station.found().count() <= FOUND);
    }
    assert!(hops > 20, "{hops} second hops");
}

#[test]
fn the_liked_songs_of_one_album_share_one_call_and_albums_never_silence_similar() {
    let mut a = world_song(0, 1);
    let mut b = world_song(0, 2);
    a.title = "First".into();
    b.title = "Second".into();
    let liked = vec![a.clone(), b.clone()];
    let ctx = Context {
        now_ms: 1_000_000,
        online: true,
        suggest: vec![WORLD.into()],
        browse: vec![WORLD.into()],
        explore: Explore::Familiar,
    };
    let mut albums = 0;
    for seed in 0..50 {
        let mut station = Station::new(seed);
        let plan = station.plan(&liked, AHEAD, &ctx);
        let listed: Vec<&Ask> = plan.asks.iter().filter(|a| a.want == Want::Artist).collect();
        assert!(
            listed.len() <= 1,
            "station {seed}: one call for the album: {listed:?}"
        );
        albums += listed.len();
        // The album cannot be listed: its source still suggests songs.
        let answers = plan
            .asks
            .iter()
            .map(|ask| Answer {
                seed: ask.seed.id(),
                want: ask.want,
                result: match ask.want {
                    Want::Artist => Err(Failure::Unsupported),
                    Want::Like => Ok(world_answer(ask)),
                },
            })
            .collect();
        station.pick(plan, answers, &liked, &ctx);
        assert!(!station.silent(WORLD), "station {seed}");
    }
    assert!(albums > 10, "{albums}");
}

#[test]
fn a_station_kept_by_radio_0_1_0_goes_on() {
    let liked = world_liked();
    let mut station = Station::new(9);
    station.start(&liked, &ctx()).unwrap();
    let mut kept = serde_json::to_value(&station).unwrap();
    for field in ["found", "asked", "artists"] {
        kept.as_object_mut().unwrap().remove(field);
    }
    let mut restored: Station = serde_json::from_value(kept).unwrap();
    assert_eq!(restored.found().count(), 0);
    let plan = restored.plan(&liked, AHEAD, &ctx());
    assert_eq!(plan.slots.len(), AHEAD);
    // Plans and answers made before v0.1.1 read too: songs like a seed.
    let answer: Answer = serde_json::from_str(r#"{"seed": "library:1", "result": {"Ok": []}}"#).unwrap();
    assert_eq!(answer.want, Want::Like);
}
