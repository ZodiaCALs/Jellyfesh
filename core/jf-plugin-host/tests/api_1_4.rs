//! Plugin API 1.4 (ADR-0029 §2): the `streaming` export asks for every
//! level, Hi-Res and Master included, while a 1.3 plugin, built against a
//! frozen copy of WIT 1.3, still loads and is asked for the nearest level
//! it knows.

mod common;

use common::*;
use jf_plugin_host::{Capability, HostError, ItemKind, Quality};

const COMPAT: &str = "org.jellyfesh.test.compat13";
const LEVELS: &str = "org.jellyfesh.test.levels";

/// A manifest listing `levels` in `content_policy.qualities`.
fn manifest(id: &str, api: &str, capabilities: &str, levels: &str) -> String {
    format!(
        "id = {id:?}\nname = \"Test {id}\"\nversion = \"1.0.0\"\napi_version = {api:?}\n\
         author = \"Jellyfesh tests\"\ncapabilities = [{capabilities}]\nplayback_mode = \"stream\"\n\
         \n[network]\nallow = [\"${{settings.server_url}}\"]\n\
         \n[settings]\nschema = \"settings.schema.json\"\n\
         \n[content_policy]\nqualities = [{levels}]\n"
    )
}

/// The echo plugin as API 1.4, listing `levels`.
fn echo_with(levels: &str) -> String {
    echo_manifest()
        .replace(ECHO, LEVELS)
        .replace("api_version = \"1.0\"", "api_version = \"1.4\"")
        + &format!("\n[content_policy]\nqualities = [{levels}]\n")
}

/// The URL the plugin answers for a track at `quality`.
fn url_at(env: &Env, id: &str, quality: Quality) -> String {
    recv(env.host.resolve_stream(id, track("t1", "Track"), quality))
        .unwrap()
        .url
}

#[test]
fn a_plugin_built_for_1_3_runs_in_a_1_4_host_at_the_levels_it_knows() {
    let env = Env::new();
    env.install(
        "compat-1-3",
        &manifest(
            COMPAT,
            "1.3",
            "\"search\", \"resolve_stream\", \"library\"",
            "\"lossless\", \"high\"",
        ),
        COMPAT,
        Some("https://compat.example.com"),
    );
    assert_eq!(titles(&env.host, COMPAT, "hello"), ["1.3 says hello"]);
    let liked = recv(env.host.library_likes(COMPAT, ItemKind::Track, page(10))).unwrap();
    assert_eq!(liked.items[0].title, "Liked in 1.3");
    // It knows four levels: Master and Hi-Res reach it as Lossless.
    for (asked, got) in [
        (Quality::Master, "lossless"),
        (Quality::HiRes, "lossless"),
        (Quality::Lossless, "lossless"),
        (Quality::High, "high"),
        (Quality::Low, "low"),
    ] {
        assert_eq!(
            url_at(&env, COMPAT, asked),
            format!("https://compat.example.com/t1/{got}.flac"),
            "{asked:?}"
        );
    }
    assert_eq!(
        recv(env.host.capabilities(COMPAT)).unwrap(),
        vec![Capability::Search, Capability::Library]
    );
}

#[test]
fn a_1_4_plugin_that_lists_hi_res_and_master_is_asked_for_them() {
    let env = Env::new();
    let server = TestServer::start(|_| Response::new(404, ""));
    env.install(
        "echo",
        &echo_with("\"master\", \"hi-res\", \"lossless\", \"low\""),
        LEVELS,
        Some(&server.url()),
    );
    let info = env.host.plugin(LEVELS).unwrap();
    assert_eq!(
        info.content_policy.qualities,
        vec![Quality::Master, Quality::HiRes, Quality::Lossless, Quality::Low],
        "best first"
    );
    for (asked, level) in [
        (Quality::Master, "master"),
        (Quality::HiRes, "hi-res"),
        (Quality::Lossless, "lossless"),
        (Quality::Low, "low"),
    ] {
        assert_eq!(
            url_at(&env, LEVELS, asked),
            format!("{}/stream/t1.flac?level={level}", server.url()),
            "{asked:?}"
        );
    }

    // The same plugin without the new levels is asked through `playback`.
    env.install("echo", &echo_with("\"lossless\""), LEVELS, Some(&server.url()));
    assert_eq!(
        url_at(&env, LEVELS, Quality::Master),
        format!("{}/stream/t1.flac", server.url())
    );
}

#[test]
fn hi_res_and_master_need_api_1_4_and_the_streaming_export() {
    let env = Env::new();
    let on_1_3 = echo_with("\"master\"").replace("api_version = \"1.4\"", "api_version = \"1.3\"");
    let path = package(&env.incoming(), "levels.jfpkg", &on_1_3, component("echo"), true);
    let error = env.host.install(&path).unwrap_err();
    assert!(error.to_string().contains("needs api_version 1.4"), "{error}");

    // A component without `streaming` (built against WIT 1.3) that lists Master.
    let lying = manifest(COMPAT, "1.4", "\"resolve_stream\"", "\"master\"");
    let path = package(
        &env.incoming(),
        "lying.jfpkg",
        &lying,
        component("compat-1-3"),
        true,
    );
    let error = env.host.install(&path).unwrap_err();
    assert!(
        matches!(&error, HostError::Incompatible(text) if text.contains("hi-res or master")),
        "{error}"
    );
}
