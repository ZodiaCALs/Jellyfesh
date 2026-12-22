//! Plugin API 1.5 (ADR-0035): the `similar` export (songs like a song, for
//! Radio), only for plugins that declare it, with its count and answer
//! limits; `content_policy.ai_processing`; and 1.4 plugins, built against a
//! frozen copy of WIT 1.4, loading unchanged in a 1.5 host. The sandbox
//! limits of `similar` (CPU, wall-clock time, memory) are in `hostile.rs`.

mod common;

use common::*;
use jf_plugin_host::sanitize::MAX_SIMILAR;
use jf_plugin_host::{CallError, Capability, HostError, Item, ItemKind, Limits, PluginError};
use serde_json::json;
use std::time::Duration;

const LIBRARY: &str = "org.jellyfesh.test.library";
const COMPAT: &str = "org.jellyfesh.test.compat14";

const LIBRARY_SCHEMA: &str = r#"{
    "type": "object",
    "properties": {
        "server_url": { "type": "string", "format": "uri" },
        "hostile": { "type": "boolean", "default": false },
        "refuse": { "type": "boolean", "default": false }
    }
}"#;

fn library_manifest(capabilities: &str, api: &str, policy: &str) -> String {
    format!(
        "id = {LIBRARY:?}\nname = \"Test Library\"\nversion = \"1.0.0\"\napi_version = {api:?}\n\
         author = \"Jellyfesh tests\"\ncapabilities = [{capabilities}]\nplayback_mode = \"stream\"\n\
         \n[network]\nallow = [\"${{settings.server_url}}\"]\n\
         \n[settings]\nschema = \"settings.schema.json\"\n\
         \n[content_policy]\n{policy}"
    )
}

fn library_env(capabilities: &str, hostile: bool) -> Env {
    // The hostile answer is ten thousand songs. Building them in a debug build on a busy
    // machine can take longer than the production CPU limit (200 ms, counted as the call's
    // time less the host's), which hostile.rs tests for `similar`; here the answer's checks
    // are under test, so the call gets time to spare.
    let env = if hostile {
        Env::with_limits(Limits {
            cpu: Duration::from_secs(5),
            wall: Duration::from_secs(10),
            ..test_limits()
        })
    } else {
        Env::new()
    };
    env.install_with(
        "library",
        &library_manifest(capabilities, "1.5", ""),
        LIBRARY,
        LIBRARY_SCHEMA,
        &[],
    );
    env.host
        .set_settings(
            LIBRARY,
            &json!({ "server_url": "https://library.example.com", "hostile": hostile }).to_string(),
        )
        .unwrap();
    env
}

fn ids(items: &[Item]) -> Vec<&str> {
    items.iter().map(|i| i.id.as_str()).collect()
}

#[test]
fn similar_songs_come_for_plugins_that_declare_them() {
    let env = library_env("\"browse\", \"library\", \"similar\"", false);
    let host = &env.host;
    assert_eq!(
        recv(host.capabilities(LIBRARY)).unwrap(),
        vec![Capability::Browse, Capability::Library, Capability::Similar],
        "a manifest-only capability, listed whenever it is declared"
    );
    let songs = recv(host.similar(LIBRARY, track("tr:1", "Invented Song 1"), 3)).unwrap();
    assert_eq!(ids(&songs), ["sim:tr:1:1", "sim:tr:1:2", "sim:tr:1:3"]);
    assert_eq!(songs[0].title, "Like Invented Song 1 1");
    assert!(songs.iter().all(|s| s.kind == ItemKind::Track && s.playable));

    // The count asked of the plugin is 1–50, however many the caller wants.
    assert_eq!(
        recv(host.similar(LIBRARY, track("tr:2", "Two"), 500))
            .unwrap()
            .len(),
        MAX_SIMILAR as usize
    );
    assert_eq!(
        recv(host.similar(LIBRARY, track("tr:2", "Two"), 0))
            .unwrap()
            .len(),
        1
    );

    // What the service says passes through: none, unsupported, its failure.
    assert!(
        recv(host.similar(LIBRARY, track("tr:none", "None"), 10))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        recv(host.similar(LIBRARY, track("tr:unsupported", "No"), 10)),
        Err(CallError::Plugin(PluginError::Unsupported))
    );
    assert!(matches!(
        recv(host.similar(LIBRARY, track("tr:broken", "Down"), 10)),
        Err(CallError::Plugin(PluginError::Service(message))) if message.contains("down")
    ));
}

#[test]
fn similar_answers_are_checked_and_cut_to_the_count() {
    let env = library_env("\"browse\", \"library\", \"similar\"", true);
    let seed = track("sim:7", "A Liked Song");
    let songs = recv(env.host.similar(LIBRARY, seed, 20)).unwrap();
    assert_eq!(songs.len(), 20, "ten thousand songs in, the count out");
    let mut seen = std::collections::HashSet::new();
    for song in &songs {
        assert_eq!(song.kind, ItemKind::Track, "{}", song.id);
        assert!(song.playable, "{}: no locked songs", song.id);
        assert_ne!(song.id, "sim:7", "never the song itself");
        assert!(song.id.len() <= 1024, "no overlong ids");
        assert!(song.title.len() <= 1024, "titles are cut");
        assert!(seen.insert(song.id.clone()), "{} twice", song.id);
    }
}

#[test]
fn similar_is_refused_unless_declared_and_needs_api_1_5() {
    // Declared without `similar`: the host never asks the plugin.
    let env = library_env("\"browse\", \"library\"", false);
    assert!(matches!(
        recv(env.host.similar(LIBRARY, track("tr:1", "One"), 5)),
        Err(CallError::NotDeclared(_))
    ));

    // The capability needs api_version 1.5.
    let on_1_4 = library_manifest("\"browse\", \"similar\"", "1.4", "");
    let path = package_with(
        &env.incoming(),
        "on-1-4.jfpkg",
        &on_1_4,
        component("library"),
        LIBRARY_SCHEMA,
        &[],
    );
    let error = env.host.install(&path).unwrap_err();
    assert!(error.to_string().contains("needs api_version 1.5"), "{error}");
}

#[test]
fn the_ai_policy_reaches_the_plugins_info() {
    let env = Env::new();
    env.install_with(
        "library",
        &library_manifest(
            "\"browse\"",
            "1.5",
            "ai_processing = false\nmixed_queue = false\n",
        ),
        LIBRARY,
        LIBRARY_SCHEMA,
        &[],
    );
    let policy = env.host.plugin(LIBRARY).unwrap().content_policy;
    assert!(!policy.ai_processing && !policy.mixed_queue);

    let allowed = Env::new();
    allowed.install_with(
        "library",
        &library_manifest("\"browse\"", "1.5", ""),
        LIBRARY,
        LIBRARY_SCHEMA,
        &[],
    );
    assert!(allowed.host.plugin(LIBRARY).unwrap().content_policy.ai_processing);
}

fn compat_manifest(capabilities: &str, api: &str) -> String {
    format!(
        "id = {COMPAT:?}\nname = \"Test Compat 1.4\"\nversion = \"1.0.0\"\napi_version = {api:?}\n\
         author = \"Jellyfesh tests\"\ncapabilities = [{capabilities}]\nplayback_mode = \"stream\"\n\
         \n[network]\nallow = [\"${{settings.server_url}}\"]\n\
         \n[settings]\nschema = \"settings.schema.json\"\n"
    )
}

#[test]
fn a_plugin_built_for_1_4_runs_in_a_1_5_host() {
    let env = Env::new();
    env.install(
        "compat-1-4",
        &compat_manifest("\"search\", \"resolve_stream\", \"library\"", "1.4"),
        COMPAT,
        Some("https://compat.example.com"),
    );
    assert_eq!(titles(&env.host, COMPAT, "hello"), ["1.4 says hello"]);
    let liked = recv(env.host.library_likes(COMPAT, ItemKind::Track, page(10))).unwrap();
    assert_eq!(liked.items[0].title, "Liked in 1.4");
    assert!(
        matches!(
            recv(env.host.similar(COMPAT, track("compat-14", "x"), 5)),
            Err(CallError::NotDeclared(_))
        ),
        "a 1.4 plugin is never asked for similar songs"
    );
}

#[test]
fn a_component_without_similar_cannot_declare_it() {
    let env = Env::new();
    let lying = compat_manifest("\"search\", \"similar\"", "1.5");
    let path = package(
        &env.incoming(),
        "lying.jfpkg",
        &lying,
        component("compat-1-4"),
        true,
    );
    let error = env.host.install(&path).unwrap_err();
    assert!(
        matches!(&error, HostError::Incompatible(text) if text.contains("the manifest declares similar")),
        "{error}"
    );
}
