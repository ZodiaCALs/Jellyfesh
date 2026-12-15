//! The welcome guide's setting (ADR-0042): off in a new data folder and in settings saved before it
//! existed, on once an app reports the guide closed, kept across restarts, and never turned off
//! again by a copy of the settings made before.

use std::path::Path;
use std::time::{Duration, Instant};

use jf_core::{Command, Config, Core, Event, OutputKind, Settings};

fn config(dir: &Path) -> Config {
    let mut c = Config::new(dir.join("data"), dir.join("cache"));
    c.output = OutputKind::Null { realtime: false };
    c.persist_session = true;
    c.restore_session = true;
    c.watch_folders = false;
    c
}

/// The settings of the next `Settings` event that `done` accepts.
fn settings_event(rx: &crossbeam_channel::Receiver<Event>, done: impl Fn(&Settings) -> bool) -> Settings {
    let end = Instant::now() + Duration::from_secs(10);
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(Event::Settings(settings)) if done(&settings) => return (*settings).clone(),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    panic!("no Settings event as expected");
}

#[test]
fn the_welcome_guide_is_seen_once_and_stays_seen() {
    let dir = tempfile::tempdir().unwrap();
    {
        let core = Core::start(config(dir.path())).unwrap();
        let rx = core.subscribe();
        let before = (*core.snapshot().settings).clone();
        assert!(!before.welcome_seen, "a new data folder has not seen the guide");

        // The app closes the guide.
        core.send(Command::SetSettings {
            settings: Settings {
                welcome_seen: true,
                ..before.clone()
            },
        });
        assert!(settings_event(&rx, |s| s.welcome_seen).welcome_seen);

        // A copy made before the guide was closed changes another setting, and the guide stays seen.
        core.send(Command::SetSettings {
            settings: Settings {
                show_translation: !before.show_translation,
                ..before.clone()
            },
        });
        let after = settings_event(&rx, |s| s.show_translation != before.show_translation);
        assert!(after.welcome_seen, "an older copy does not bring the guide back");
        core.shutdown();
    }
    let core = Core::start(config(dir.path())).unwrap();
    assert!(core.snapshot().settings.welcome_seen, "kept across a restart");
    core.shutdown();
}

#[test]
fn settings_saved_before_the_guide_have_not_seen_it() {
    let saved: Settings =
        serde_json::from_str(r#"{"appearance": "dark", "show_lyrics_bar": false}"#).unwrap();
    assert!(!saved.welcome_seen);
    assert!(!saved.show_lyrics_bar, "the saved fields keep their values");
    assert!(!Settings::default().welcome_seen);
    let json = serde_json::to_value(Settings {
        welcome_seen: true,
        ..Settings::default()
    })
    .unwrap();
    assert_eq!(json["welcome_seen"], true);
}
