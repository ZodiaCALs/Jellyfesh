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
    }
}

/// Answers every ask: a library seed with library songs, a source seed with
/// that source's songs, `per` of each, named after the seed.
fn answer_all(plan: &Plan, per: usize) -> Vec<Answer> {
    plan.asks
        .iter()
        .map(|seed| {
            let songs = (0..per)
                .map(|n| match seed.source() {
                    Some(plugin) => source(plugin, &format!("{}-like-{n}", seed.id())),
                    None => library(10_000 + n as i64 + 100 * seed.id().len() as i64, "Someone"),
                })
                .collect();
            Answer {
                seed: seed.id(),
                result: Ok(songs),
            }
        })
        .collect()
}

fn ids(songs: &[Song]) -> Vec<String> {
    songs.iter().map(Song::id).collect()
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
        let sources = plan.asks.iter().filter(|a| a.source().is_some()).count();
        assert!(sources <= CALLS, "{sources} calls in one refill");
        for ask in &plan.asks {
            *asked
                .entry(ask.source().unwrap_or("library").to_owned())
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
        for song in station.pick(plan, answers, &liked, &ctx()) {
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
        let answers: Vec<Answer> = plan
            .asks
            .iter()
            .map(|seed| Answer {
                seed: seed.id(),
                result: Ok((0..6)
                    .map(|n| source(JELLYFIN, &format!("s{}", (3 * round + n) % 70)))
                    .collect()),
            })
            .collect();
        // The window holds at most all but one of the songs that may play now.
        let pool: BTreeSet<String> = liked
            .iter()
            .chain(answers.iter().flat_map(|a| a.result.as_ref().unwrap()))
            .map(Song::key)
            .collect();
        let picked = station.pick(plan, answers, &liked, &ctx());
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
        let answers = plan
            .asks
            .iter()
            .map(|seed| Answer {
                seed: seed.id(),
                result: Ok(Vec::new()),
            })
            .collect();
        let picked = station.pick(plan, answers, &liked, &ctx());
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
        let picked = station.pick(plan, answers, &liked, &ctx());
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
                seeds: vec![song.id()],
            })
            .collect(),
        asks: liked.clone(),
        rng: 1,
    };
    let answers = answer_all(&plan, ASK as usize);
    played.extend(station.pick(plan, answers, &liked, &ctx()));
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
    let picked = station.pick(plan, Vec::new(), &liked, &ctx());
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
    };
    for seed in 0..200 {
        let mut station = Station::new(seed);
        let first = station.start(&liked, &ctx).unwrap();
        let mut queue = vec![first.clone()];
        // Starting fills the queue; the first song starts meanwhile.
        let plan = station.plan(&liked, refill(0, false, false), &ctx);
        let answers = answer_all(&plan, ASK as usize);
        station.played(&first);
        queue.extend(station.pick(plan, answers, &liked, &ctx));
        assert_eq!(queue.len(), 1 + AHEAD, "station {seed}");
        for position in 1..=12 {
            station.played(&queue[position]);
            let need = refill(queue.len() - position - 1, false, false);
            if need > 0 {
                let plan = station.plan(&liked, need, &ctx);
                let answers = answer_all(&plan, ASK as usize);
                let picked = station.pick(plan, answers, &liked, &ctx);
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
        let picked = station.pick(plan, answers, &liked, &ctx());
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
            plan.asks.iter().all(|s| s.source().is_none()),
            "no source is asked offline"
        );
        let answers = answer_all(&plan, 0);
        let picked = station.pick(plan, answers, &seeds, &offline);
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
            plan.asks.iter().all(|a| a.source().is_none()),
            "only the library is asked offline"
        );
        let answers = plan
            .asks
            .iter()
            .map(|seed| Answer {
                seed: seed.id(),
                result: Ok(vec![library(50, "a"), library(51, "a")]),
            })
            .collect();
        for song in station.pick(plan, answers, &liked, &offline) {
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
    while !plan.asks.iter().any(|a| a.source() == Some(JELLYFIN)) {
        plan = station.plan(&liked, AHEAD, &now);
    }
    let answers = plan
        .asks
        .iter()
        .map(|seed| Answer {
            seed: seed.id(),
            result: match seed.source() {
                Some(_) => Err(Failure::Failed("the server is down".into())),
                None => Ok(vec![library(2, "a"), library(3, "a")]),
            },
        })
        .collect();
    let picked = station.pick(plan, answers, &liked, &now);
    assert!(station.resting(JELLYFIN, now.now_ms));
    assert!(
        picked.iter().all(|s| s.source().is_none()),
        "neither its similar songs nor its liked songs while it rests: {:?}",
        ids(&picked)
    );
    for _ in 0..20 {
        let plan = station.plan(&liked, AHEAD, &now);
        assert!(
            plan.asks.iter().all(|a| a.source().is_none()),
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
        .map(|seed| Answer {
            seed: seed.id(),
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
    for _ in 0..10 {
        assert!(
            station.plan(&liked, AHEAD, &ctx()).asks.is_empty(),
            "the kept answer"
        );
    }
    let later = Context {
        now_ms: ctx().now_ms + ANSWER_KEPT_MS,
        ..ctx()
    };
    let mut asked = false;
    for _ in 0..10 {
        asked |= !station.plan(&liked, AHEAD, &later).asks.is_empty();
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
            all.extend(ids(&station.pick(plan, answers, &liked, &ctx())));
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
    let answers = plan
        .asks
        .iter()
        .map(|seed| Answer {
            seed: seed.id(),
            result: Ok(vec![queued_by_hand.clone()]),
        })
        .collect();
    let picked = station.pick(plan, answers, &liked, &ctx());
    assert!(!ids(&picked).contains(&queued_by_hand.id()), "it just played");
}
