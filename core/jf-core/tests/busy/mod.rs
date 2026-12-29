//! A source that is busy or out of reach (ADR-0053), on a clock that the tests move: lists wait
//! and go on behind the music, and what the person hears is information, never a playback error.
//! The service is the paged one of these tests; what it answers is invented.

use jf_core::{ListNotice, Status, Waits};

use super::*;

const NAME: &str = "Paged Service";

fn play(collection: Collection) -> Command {
    Command::PlayCollection {
        collection,
        start: 0,
        shuffle: false,
    }
}

fn busy() -> ListNotice {
    ListNotice::Busy { service: NAME.into() }
}

/// A core on a manual clock with the paged service installed.
fn waiting_env(knobs: &Arc<Knobs>) -> (Env, TestServer, Waits) {
    let server = paged_server(knobs.clone());
    let waits = Waits::manual();
    let env = Env::with(|c| {
        c.output = OutputKind::Null { realtime: true };
        c.sources.waits = waits.clone();
    });
    env.plugin("catalog", &paged_manifest(20), CATALOG, &server.url());
    (env, server, waits)
}

/// Waits until the core waits for one thing, checks for how long, and lets that time pass.
fn pass(waits: &Waits, seconds: u64) {
    assert!(until(Duration::from_secs(30), || !waits.waiting().is_empty()));
    let waiting = waits.waiting();
    assert_eq!(waiting, [Duration::from_secs(seconds)]);
    waits.advance(waiting[0]);
    assert!(until(Duration::from_secs(30), || waits.waiting() != [Duration::ZERO]));
}

/// The events until the list that `request` loads says something that `is` looks for.
fn until_said(
    env: &Env,
    request: CommandId,
    is: impl Fn(&CollectionLoadingUpdate) -> bool,
) -> (Vec<Event>, Arc<CollectionLoadingUpdate>) {
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::CollectionLoading(l) if l.request == request && is(l)),
    );
    let said = loading(&events, request).pop().unwrap();
    (events, said)
}

/// Plays a list whose service fails after the first page, and lets no song start (each one that does
/// asks for the rest). The list's request, the events until it ends early, and what it said there.
fn end_early(env: &Env, knobs: &Knobs) -> (CommandId, Vec<Event>, Arc<CollectionLoadingUpdate>) {
    knobs.hold_audio.store(true, Ordering::SeqCst);
    let id = env.core.send(play(playlist()));
    let (events, said) = until_said(env, id, |l| l.done);
    assert!(until(Duration::from_secs(10), || queue_len(env) == 200));
    (id, events, said)
}

/// What Load the Rest sends.
fn load_the_rest(env: &Env) -> CommandId {
    env.core.send(Command::Refresh {
        page: RefreshPage::Songs,
    })
}

/// Nothing is an error while a list waits: no alert, no failed command.
fn assert_calm(events: &[Event]) {
    let loud = |e: &&Event| matches!(e, Event::Error { .. } | Event::CommandFailed { .. });
    assert_eq!(events.iter().find(loud).map(short), None);
}

fn queue_len(env: &Env) -> usize {
    env.core.snapshot().queue.len
}

/// The owner's list: it plays from its first page, the service is busy for a while, and the rest
/// follows behind the music.
#[test]
fn a_list_goes_on_loading_while_it_plays() {
    let knobs = knobs(600);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::Busy(None), Trouble::Busy(None)]);
    let id = env.core.send(play(playlist()));
    let (events, said) = until_said(&env, id, |l| l.notice.is_some());
    assert_calm(&events);
    assert_eq!((said.loaded, said.total, said.done), (200, Some(600), false));
    assert_eq!(said.notice, Some(busy()));
    assert_eq!(queue_len(&env), 200, "the first page plays");
    let playing = env.core.snapshot().queue.current.clone().unwrap().uid;
    pass(&waits, 2);
    until_said(&env, id, |l| l.notice.is_some());
    pass(&waits, 5);
    // The service answers again: the notice goes, the count goes on, one page a second.
    let (events, said) = until_said(&env, id, |l| l.notice.is_none());
    assert_calm(&events);
    assert_eq!((said.loaded, said.done), (400, false));
    pass(&waits, 1);
    let (_, said) = until_said(&env, id, |l| l.done);
    assert_eq!((said.loaded, said.notice.clone()), (600, None));
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 600));
    assert_eq!(queued_ids(&env), sorted_ids(600), "each song once");
    let snapshot = env.core.snapshot();
    assert_eq!(snapshot.playback.status, Status::Playing);
    assert_eq!(
        snapshot.queue.current.clone().unwrap().uid,
        playing,
        "the music went on"
    );
    assert_eq!(server.count("/browse"), 5, "three pages, and two asked again");
    assert!(waits.waiting().is_empty());
}

/// A list that is never kept waiting says nothing, as before.
#[test]
fn a_list_that_comes_at_once_says_nothing() {
    let knobs = knobs(600);
    let (env, _server, waits) = waiting_env(&knobs);
    let id = env.core.send(play(playlist()));
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Queue(q) if q.len == 600),
    );
    assert!(loading(&events, id).is_empty());
    assert!(waits.waiting().is_empty());
}

/// Shuffle has the whole list first, and a short wait does not change that. When the service
/// stays busy, the songs that came play, shuffled, and the others join them.
#[test]
fn a_shuffle_plays_what_it_has_rather_than_wait() {
    let knobs = knobs(600);
    let (env, _server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::Busy(None)]);
    let id = env.core.send(shuffle(playlist()));
    until_said(&env, id, |l| l.notice.is_some());
    assert_eq!(queue_len(&env), 0, "two seconds are no reason to shuffle a part");
    pass(&waits, 2);
    until_said(&env, id, |l| l.notice.is_none());
    pass(&waits, 1);
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Queue(q) if q.len > 0),
    );
    assert_eq!(queue_lengths(&events), [600]);

    knobs.answer_later([Trouble::Busy(None), Trouble::Busy(None)]);
    let id = env.core.send(shuffle(playlist()));
    until_said(&env, id, |l| l.notice.is_some());
    pass(&waits, 2);
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Queue(q) if q.len == 200 && q.shuffle),
    );
    assert_calm(&events);
    pass(&waits, 5);
    let (events, said) = until_said(&env, id, |l| l.loaded == 400);
    assert_calm(&events);
    assert!(!said.done);
    pass(&waits, 1);
    let (_, said) = until_said(&env, id, |l| l.done);
    assert_eq!(
        (said.loaded, said.notice.clone(), said.capped),
        (600, None, false)
    );
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 600));
    assert!(env.core.snapshot().queue.shuffle);
    assert_eq!(queued_ids(&env), sorted_ids(600));
}

/// The service's own `Retry-After` counts when it is longer than the wait would be.
#[test]
fn a_list_waits_as_long_as_the_service_asks() {
    let knobs = knobs(300);
    let (env, _server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::Busy(Some(40))]);
    let id = env.core.send(play(playlist()));
    until_said(&env, id, |l| l.notice == Some(busy()));
    assert!(until(Duration::from_secs(10), || !waits.waiting().is_empty()));
    let wait = waits.waiting()[0];
    // The service's time runs since its answer.
    assert!(
        wait > Duration::from_secs(30) && wait <= Duration::from_secs(40),
        "{wait:?}"
    );
    waits.advance(wait);
    until_said(&env, id, |l| l.done && l.notice.is_none());
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 300));
}

/// The patience ends after about nine minutes. The songs that came stay and play, the notice says
/// so, and the next song asks for the rest again: once and quietly while that does not help.
#[test]
fn what_is_left_of_a_list_is_asked_for_with_the_next_song() {
    let knobs = knobs(600);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::Busy(None); 9]);
    let id = env.core.send(play(playlist()));
    for wait in [2, 5, 15, 30, 60, 120, 300] {
        pass(&waits, wait);
    }
    let (events, said) = until_said(&env, id, |l| l.done);
    assert_calm(&events);
    assert_eq!((said.loaded, said.total), (200, Some(600)));
    assert_eq!(said.notice, Some(busy()), "why it is not whole");
    let asked = server.count("/browse");
    assert_eq!((queue_len(&env), asked), (200, 9));
    // The next song: still busy, and nobody is told again.
    let events = env.run(
        Command::Next,
        |e| matches!(e, Event::NowPlaying(Some(now)) if now.title == "Song 1"),
    );
    assert!(until(Duration::from_secs(10), || server.count("/browse") == asked + 1));
    assert!(loading(&events, id).is_empty());
    std::thread::sleep(Duration::from_millis(200));
    assert!(waits.waiting().is_empty());
    // The one after it: the service answers, and the list goes on to its end.
    let events = env.run(Command::Next, |e| matches!(e, Event::Queue(q) if q.len == 600));
    assert_calm(&events);
    assert!(loading(&events, id).is_empty(), "nothing holds it up any more");
    assert_eq!(queued_ids(&env), sorted_ids(600), "each song once");
    // Whole now: later songs ask for nothing.
    let asked = server.count("/browse");
    env.run(
        Command::Next,
        |e| matches!(e, Event::NowPlaying(Some(now)) if now.title == "Song 3"),
    );
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(server.count("/browse"), asked);
}

/// Load the Rest in the notice (a Refresh of any page): the person sees at once that the list loads,
/// and what it waits for if its source is still busy.
#[test]
fn the_rest_of_a_list_can_be_asked_for() {
    let knobs = knobs(300);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::Status(500), Trouble::Busy(None)]);
    let (id, events, said) = end_early(&env, &knobs);
    assert_calm(&events);
    assert_eq!(
        said.notice,
        Some(ListNotice::Failed {
            service: NAME.into(),
            error: "the service answered HTTP 500".into()
        }),
        "waiting does not mend this"
    );
    load_the_rest(&env);
    let (_, said) = until_said(&env, id, |_| true);
    assert_eq!((said.loaded, said.total, said.done), (200, Some(300), false));
    assert_eq!(said.notice, None, "at once");
    let (_, said) = until_said(&env, id, |l| l.notice.is_some());
    assert_eq!((said.done, said.notice.clone()), (false, Some(busy())));
    pass(&waits, 2);
    let (events, _) = until_said(&env, id, |l| l.done && l.notice.is_none());
    assert_calm(&events);
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 300));
    // Nothing is left: a Refresh asks for nothing more of it.
    let asked = server.count("/browse");
    let check = load_the_rest(&env);
    let events = wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == check),
    );
    assert!(loading(&events, id).is_empty());
    assert_eq!(server.count("/browse"), asked);
    knobs.hold_audio.store(false, Ordering::SeqCst);
}

/// Load the Rest while the core asks by itself, quietly, because a song starts: when that does not
/// help, the list goes on for the person at once.
#[test]
fn the_rest_can_be_asked_for_while_the_core_asks() {
    let knobs = knobs(300);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::Status(500), Trouble::Status(500)]);
    let (id, ..) = end_early(&env, &knobs);
    let asked = server.count("/browse");
    knobs.hold_later.store(true, Ordering::SeqCst);
    knobs.hold_audio.store(false, Ordering::SeqCst);
    while !until(Duration::from_secs(2), || server.count("/browse") > asked) {
        env.core.send(Command::Next);
    }
    let refresh = load_the_rest(&env);
    let events = wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == refresh),
    );
    assert!(loading(&events, id).is_empty(), "the service has not answered");
    knobs.hold_later.store(false, Ordering::SeqCst);
    let (events, said) = until_said(&env, id, |_| true);
    assert_calm(&events);
    assert_eq!(
        (said.loaded, said.total, said.done, said.notice.clone()),
        (200, Some(300), false, None)
    );
    until_said(&env, id, |l| l.done && l.notice.is_none());
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 300));
    assert_eq!(
        server.count("/browse"),
        asked + 2,
        "once quietly, once for the person"
    );
    assert!(waits.waiting().is_empty());
}

/// A service that named its time is left alone until then, also when the person asks.
#[test]
fn the_rest_waits_for_the_services_time() {
    let knobs = knobs(300);
    let (env, server, waits) = waiting_env(&knobs);
    // Longer than any patience: the list ends early at once.
    knobs.answer_later([Trouble::Busy(Some(3_600))]);
    let id = env.core.send(play(playlist()));
    let (_, said) = until_said(&env, id, |l| l.done);
    assert_eq!(said.notice, Some(busy()));
    let asked = server.count("/browse");
    env.run(Command::Next, |e| plays(e, "Song 1"));
    load_the_rest(&env);
    let (events, said) = until_said(&env, id, |l| l.done);
    assert_calm(&events);
    assert_eq!((said.loaded, said.notice.clone()), (200, Some(busy())));
    assert!(waits.waiting().is_empty());
    assert_eq!(server.count("/browse"), asked, "not asked before its time");
}

/// A service that cannot be reached is waited for like a busy one.
#[test]
fn a_list_waits_for_the_network_too() {
    let knobs = knobs(300);
    let (env, _server, waits) = waiting_env(&knobs);
    knobs.answer_later([Trouble::HangUp]);
    let id = env.core.send(play(playlist()));
    let (_, said) = until_said(&env, id, |l| l.notice.is_some());
    assert_eq!(
        said.notice,
        Some(ListNotice::Unreachable { service: NAME.into() })
    );
    pass(&waits, 2);
    until_said(&env, id, |l| l.done && l.notice.is_none());
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 300));
}

/// Nothing came: someone waits for the first song, so the list is given up after a minute, in
/// plain words. Until then the notice says what it waits for.
#[test]
fn a_list_that_never_comes_fails_in_plain_words() {
    let knobs = knobs(300);
    let (env, _server, waits) = waiting_env(&knobs);
    for command in [play(playlist()), shuffle(playlist())] {
        knobs.answer_all([Trouble::Busy(None); 5]);
        let id = env.core.send(command);
        let (_, said) = until_said(&env, id, |l| l.notice.is_some());
        assert_eq!(
            (said.loaded, said.total, said.notice.clone()),
            (0, None, Some(busy()))
        );
        for wait in [2, 5, 15, 30] {
            pass(&waits, wait);
        }
        let events = wait_for(
            &env.events,
            Duration::from_secs(30),
            |e| matches!(e, Event::CommandFailed { id: failed, .. } if *failed == id),
        );
        assert!(
            loading(&events, id)
                .last()
                .is_some_and(|l| l.done && l.notice.is_none())
        );
        let Some(Event::CommandFailed { error, .. }) = events.last() else {
            unreachable!()
        };
        assert_eq!(error, "Paged Service is busy. Try again in a minute.");
    }
    assert_eq!(queue_len(&env), 0);
}

/// Cancel in the notice, and anything that replaces the queue, ends the waiting at once: no page
/// is asked for after it.
#[test]
fn a_waiting_list_can_be_cancelled_or_replaced() {
    let knobs = knobs(600);
    let (env, server, waits) = waiting_env(&knobs);
    let wait_for_the_rest = |id| {
        until_said(&env, id, |l| l.notice.is_some());
        assert!(until(Duration::from_secs(10), || !waits.waiting().is_empty()));
    };
    let ends = |id, asked| {
        let (events, said) = until_said(&env, id, |l| l.done);
        assert_calm(&events);
        assert_eq!(said.notice, None);
        assert!(until(Duration::from_secs(10), || waits.waiting().is_empty()));
        assert_eq!(server.count("/browse"), asked);
    };
    // Cancelled: what came stays and plays.
    knobs.answer_later([Trouble::Busy(None)]);
    let id = env.core.send(play(playlist()));
    wait_for_the_rest(id);
    env.core.send(Command::CancelCollectionLoading { request: id });
    ends(id, 2);
    assert_eq!(queue_len(&env), 200);
    // Another list plays.
    knobs.answer_later([Trouble::Busy(None)]);
    let id = env.core.send(play(playlist()));
    wait_for_the_rest(id);
    env.core.send(play(Collection::LikedSongs {
        plugin: CATALOG.into(),
    }));
    ends(id, 4);
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 600));
    // The first page of a list is waited for, and something else plays meanwhile.
    knobs.answer_all([Trouble::Busy(None)]);
    let id = env.core.send(play(playlist()));
    wait_for_the_rest(id);
    env.core.send(Command::ClearQueue);
    ends(id, 5);
    assert_eq!(queue_len(&env), 0);
}

/// Play Last and the like want the whole list: they wait, say so, and can be cancelled.
#[test]
fn lists_for_something_else_wait_too() {
    let knobs = knobs(300);
    let (env, _server, waits) = waiting_env(&knobs);
    let play_last = || Command::EnqueueCollection {
        collection: playlist(),
        play_next: false,
    };
    knobs.answer_later([Trouble::Busy(None)]);
    let id = env.core.send(play_last());
    let (_, said) = until_said(&env, id, |l| l.notice.is_some());
    assert_eq!(
        (said.loaded, queue_len(&env)),
        (200, 0),
        "no part of it is queued"
    );
    pass(&waits, 2);
    until_said(&env, id, |l| l.done);
    assert!(until(Duration::from_secs(10), || queue_len(&env) == 300));
    // Given up: nothing of it is queued.
    knobs.answer_later([Trouble::Busy(None); 5]);
    let id = env.core.send(play_last());
    for wait in [2, 5, 15, 30] {
        pass(&waits, wait);
    }
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::CommandFailed { id: failed, .. } if *failed == id),
    );
    assert_eq!(queue_len(&env), 300);
    // Cancelled.
    knobs.answer_later([Trouble::Busy(None)]);
    let id = env.core.send(play_last());
    until_said(&env, id, |l| l.notice.is_some());
    env.core.send(Command::CancelCollectionLoading { request: id });
    let (events, _) = until_said(&env, id, |l| l.done);
    assert_calm(&events);
    assert!(until(Duration::from_secs(10), || waits.waiting().is_empty()));
    assert_eq!(queue_len(&env), 300);
}

fn source_song(n: usize) -> TrackRef {
    TrackRef::Source(jf_core::SourceTrack {
        plugin: CATALOG.into(),
        id: format!("s{n}"),
        title: format!("Song {n}"),
        artist: Some("Invented Band".into()),
        album: None,
        duration_ms: Some(5_000),
        artwork_url: None,
        isrc: None,
        artist_id: None,
        album_id: None,
    })
}

fn play_songs(tracks: Vec<TrackRef>) -> Command {
    Command::PlayTracks { tracks, start: 0 }
}

fn plays(event: &Event, title: &str) -> bool {
    matches!(event, Event::NowPlaying(Some(now)) if now.title == title)
}

/// The songs whose streams were asked for, in order.
fn asked_for(server: &TestServer) -> Vec<String> {
    let requests = server.with_path("/resolve");
    requests.iter().map(|r| r.query("id").unwrap()).collect()
}

/// A song whose service is busy starts when it answers; it is not skipped, and nothing is said:
/// the player shows that it is loading.
#[test]
fn a_song_waits_for_its_busy_source() {
    let knobs = knobs(0);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_other("/resolve", "s0", Trouble::Busy(None), 1);
    knobs.answer_other("/resolve", "s0", Trouble::Busy(Some(3)), 1);
    env.core.send(play_songs(vec![source_song(0), source_song(1)]));
    let mut events = wait_for(&env.events, Duration::from_secs(30), |e| {
        matches!(e, Event::Buffering { buffering: true, .. })
    });
    pass(&waits, 2);
    pass(&waits, 5);
    events.extend(wait_for(&env.events, Duration::from_secs(30), |e| {
        plays(e, "Song 0")
    }));
    assert_calm(&events);
    assert_eq!(env.core.snapshot().playback.status, Status::Playing);
    let asked = asked_for(&server);
    assert_eq!(asked.iter().filter(|id| *id == "s0").count(), 3);
    assert!(until(Duration::from_secs(10), || {
        asked_for(&server).iter().filter(|id| *id == "s1").count() == 1
    }));
}

/// The service stays busy: its other songs are left alone, and a file plays instead. With nothing
/// else to play the music stops, says why, and Play asks again.
#[test]
fn a_service_that_stays_busy_does_not_cost_the_whole_queue() {
    let knobs = knobs(0);
    let (env, server, waits) = waiting_env(&knobs);
    let file = env.dir.path().join("Tone.wav");
    sine_wav(&file, 440.0, 5.0);
    let stays_busy = || knobs.answer_other("/resolve", "s0", Trouble::Busy(None), 5);
    let give_up = || {
        for wait in [2, 5, 15, 30] {
            pass(&waits, wait);
        }
        let events = wait_for(&env.events, Duration::from_secs(30), |e| {
            matches!(e, Event::Error { .. })
        });
        match events.last() {
            Some(Event::Error { message }) => message.clone(),
            _ => unreachable!(),
        }
    };
    stays_busy();
    env.core.send(play_songs(vec![
        source_song(0),
        source_song(1),
        source_song(2),
        TrackRef::File(file),
    ]));
    let message = give_up();
    assert!(
        message.starts_with("skipping") && message.ends_with("Paged Service is busy. Try again in a minute."),
        "{message}"
    );
    wait_for(&env.events, Duration::from_secs(30), |e| plays(e, "Tone"));
    assert!(
        !asked_for(&server).contains(&"s2".to_owned()),
        "the busy service is left alone"
    );

    stays_busy();
    env.core.send(play_songs(vec![source_song(0), source_song(1)]));
    let message = give_up();
    assert!(
        message.contains("did not start. Paged Service is busy."),
        "{message}"
    );
    assert!(until(Duration::from_secs(10), || {
        env.core.snapshot().playback.status == Status::Stopped
    }));
    let current = env.core.snapshot().queue.current.clone().unwrap();
    assert!(
        matches!(&current.track, TrackRef::Source(t) if t.id == "s0"),
        "{current:?}"
    );
    env.run(Command::Play, |e| plays(e, "Song 0"));
}

/// Next, Next, Next: only the song they end at, and the one after it, are asked for.
#[test]
fn songs_passed_over_are_not_asked_for() {
    let knobs = knobs(0);
    let (env, server, _waits) = waiting_env(&knobs);
    knobs.hold.store(true, Ordering::SeqCst);
    env.core.send(play_songs((0..10).map(source_song).collect()));
    assert!(until(Duration::from_secs(10), || server.count("/resolve") == 1));
    for _ in 0..5 {
        env.core.send(Command::Next);
    }
    // All of them came through before the service answers.
    let check = env.core.send(Command::Refresh {
        page: RefreshPage::Songs,
    });
    wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == check),
    );
    knobs.hold.store(false, Ordering::SeqCst);
    wait_for(&env.events, Duration::from_secs(30), |e| plays(e, "Song 5"));
    assert!(until(Duration::from_secs(10), || server.count("/resolve") == 3));
    assert_eq!(asked_for(&server), ["s0", "s5", "s6"]);
}

/// The same song again, in another list or twice in one, plays from the address it has.
#[test]
fn a_song_that_plays_again_keeps_its_address() {
    let knobs = knobs(0);
    let (env, server, _waits) = waiting_env(&knobs);
    for _ in 0..2 {
        env.run(play_songs(vec![source_song(0), source_song(0)]), |e| {
            plays(e, "Song 0")
        });
    }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(asked_for(&server), ["s0"]);
}

/// A page someone looks at waits a few seconds, then says why it is empty.
#[test]
fn a_page_waits_a_few_seconds() {
    let knobs = knobs(300);
    let (env, server, waits) = waiting_env(&knobs);
    let browse = || {
        env.core.send(Command::Browse {
            plugin: CATALOG.into(),
            node: Some("pl".into()),
            page: 0,
        })
    };
    let page = |id| {
        let events = wait_for(
            &env.events,
            Duration::from_secs(30),
            |e| matches!(e, Event::BrowsePage(p) if p.request == id),
        );
        match events.last() {
            Some(Event::BrowsePage(page)) => page.clone(),
            _ => unreachable!(),
        }
    };
    knobs.answer_all([Trouble::Busy(None)]);
    let id = browse();
    pass(&waits, 2);
    let shown = page(id);
    assert_eq!((shown.items.len(), shown.error.clone()), (100, None));
    knobs.answer_all([Trouble::Busy(None); 3]);
    let id = browse();
    pass(&waits, 2);
    pass(&waits, 5);
    let shown = page(id);
    assert_eq!(
        shown.error.as_deref(),
        Some("Paged Service is busy. Try again in a minute.")
    );
    assert_eq!(server.count("/browse"), 5);
}

/// A source's lists are asked for one after the other with one patience: a source that stays busy
/// is not asked for each of them again and again.
#[test]
fn the_lists_of_a_source_share_their_patience() {
    let knobs = knobs(5);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_other("/likes", "", Trouble::Busy(None), 9);
    env.core.send(Command::RefreshSourceLibrary {
        plugin: Some(CATALOG.into()),
    });
    pass(&waits, 2);
    pass(&waits, 5);
    let events = wait_for(&env.events, Duration::from_secs(30), |e| {
        matches!(e, Event::SourceLibrary(s) if s.sources.iter().any(|x| x.plugin == CATALOG
            && x.lists.iter().all(|l| !l.loading) && x.lists.iter().any(|l| l.error.is_some())))
    });
    let Some(Event::SourceLibrary(lists)) = events.last() else {
        unreachable!()
    };
    let error = lists.sources[0].lists.iter().find_map(|l| l.error.clone());
    assert_eq!(
        error.as_deref(),
        Some("Paged Service is busy. Try again in a minute.")
    );
    assert_eq!(
        server.count("/likes"),
        5,
        "three times, then once for each other list"
    );
}

/// The lyrics of a busy source do not hold the picture up, and come when it answers.
#[test]
fn lyrics_come_when_the_source_answers() {
    let knobs = knobs(0);
    let (env, server, waits) = waiting_env(&knobs);
    knobs.answer_other("/lyrics", "s0", Trouble::Busy(None), 2);
    env.core.send(play_songs(vec![source_song(0)]));
    let mut events = wait_for(&env.events, Duration::from_secs(30), |e| plays(e, "Song 0"));
    let uid = env.core.snapshot().now_playing.clone().unwrap().uid;
    events.extend(wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Theme(theme) if theme.uid == Some(uid)),
    ));
    let lyrics = |events: &[Event]| {
        events
            .iter()
            .any(|e| matches!(e, Event::Lyrics(l) if l.uid == uid && l.doc.is_some()))
    };
    assert!(!lyrics(&events), "not yet");
    pass(&waits, 2);
    pass(&waits, 5);
    wait_for(&env.events, Duration::from_secs(30), |e| {
        lyrics(std::slice::from_ref(e))
    });
    assert_eq!(server.count("/lyrics"), 3);
}

/// A search stops asking a source that says it is busy, and shows why.
#[test]
fn a_search_leaves_a_busy_source_alone() {
    let knobs = knobs(0);
    let (env, server, _waits) = waiting_env(&knobs);
    knobs.answer_other("/search", "", Trouble::Busy(None), 4);
    let id = env.core.send(Command::Search {
        query: "hit".into(),
        scope: SearchScope::Plugin { id: CATALOG.into() },
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == id && u.done),
    );
    let Some(Event::SearchResults(update)) = events.last() else {
        unreachable!()
    };
    assert_eq!(
        update.error.as_deref(),
        Some("Paged Service is busy. Try again in a minute.")
    );
    assert!(
        server.count("/search") < 4,
        "{} requests",
        server.count("/search")
    );
}
