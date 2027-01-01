//! Online sources in the browser: settings, the checks every plugin answer
//! passes, unified search sections and sign-in flows. The plugins run in Web
//! Workers (platforms/web), each of which reads and verifies its own package
//! first (`jf-web-sandbox`); what decides anything is here, shared with the
//! apps through `jf-plugin-model`.

use std::collections::BTreeMap;

use jf_plugin_model::allow::Allowlist;
use jf_plugin_model::auth::{AuthHost, Machine, Next, Request};
use jf_plugin_model::l10n::Translation;
use jf_plugin_model::links::Links;
use jf_plugin_model::manifest::AllowRule;
use jf_plugin_model::manifest::ApiVersion;
use jf_plugin_model::merge::{self, MergedItem};
use jf_plugin_model::messages::Voice;
use jf_plugin_model::sanitize::{self, Checker};
use jf_plugin_model::schema::{Profile, SettingsSchema};
use jf_plugin_model::{
    AuthKind, AuthStep, CallError, CommentPage, ContentPolicy, DownloadInfo, FieldValue, Flow, FlowStep,
    ImageRef, Item, ItemDetails, ItemKind, ItemPage, LyricPayload, Made, MakerPlan, PlaylistPage, Shelf,
    StreamInfo,
};
use serde::Serialize;
use serde_json::Value;
use url::Url;
use zeroize::Zeroizing;

use crate::lyrics::{self, Lyrics};

/// The schema profile of a package's `api_version` ("1.2" allows colours, sliders, ordered
/// checklists, titled choices and groups; older packages flat scalars).
pub fn profile(api_version: Option<&str>) -> Profile {
    let parsed = api_version.and_then(|text| {
        let (major, minor) = text.split_once('.')?;
        Some(ApiVersion {
            major: major.parse().ok()?,
            minor: minor.parse().ok()?,
        })
    });
    parsed.map_or(Profile::V1_1, Profile::for_api)
}

/// The settings to use: `stored` made to fit the schema (values that no
/// longer validate fall back to their defaults), or the defaults.
pub fn effective_settings(schema: &Value, stored: Option<&Value>, profile: Profile) -> Result<Value, String> {
    let schema = parse_schema(schema, profile)?;
    Ok(match stored {
        Some(value) => schema.fit(value),
        None => schema.defaults(),
    })
}

/// Validates new settings against the schema, as the core does for
/// `SetPluginSettings`; returns them with defaults filled in.
pub fn validate_settings(schema: &Value, values: &Value, profile: Profile) -> Result<Value, String> {
    parse_schema(schema, profile)?.validate(values)
}

fn parse_schema(schema: &Value, profile: Profile) -> Result<SettingsSchema, String> {
    if schema.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(SettingsSchema::empty());
    }
    SettingsSchema::parse_with(&schema.to_string(), profile)
}

/// How a package and the host speak to the person in the app's language, a BCP 47 tag (plugin API 1.8):
/// `messages` are the package's translations by their language, as its reader gives them
/// (`jf_web_sandbox::PackageInfo::messages`), none for the host's own words. What neither has words for
/// stays English.
pub fn voice(messages: &BTreeMap<String, BTreeMap<String, String>>, language: &str) -> Voice {
    let schema = SettingsSchema::empty();
    // (The reader checked them: one that cannot be read is another version's, and stays English too.)
    let translations: Vec<Translation> = messages
        .iter()
        .filter_map(|(language, words)| {
            let text = serde_json::to_string(words).ok()?;
            Translation::parse_with(language, &text, &schema, true).ok()
        })
        .collect();
    Voice::new(&translations, language)
}

/// One installed source as the browser's host uses it: its id, name,
/// effective allowlist, content policy, link templates and voice.
#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub allowlist: Allowlist,
    pub content_policy: ContentPolicy,
    /// The manifest's `[links]` (API 1.1); empty for 1.0 plugins.
    pub links: Links,
    /// What it and the host say, in the person's language ([`voice`]); English until it is given one.
    pub voice: Voice,
}

impl Source {
    /// The source for these rules and settings.
    pub fn new(
        id: &str,
        name: &str,
        rules: &[AllowRule],
        settings: &Value,
        content_policy: ContentPolicy,
    ) -> Source {
        Source {
            id: id.to_owned(),
            name: name.to_owned(),
            allowlist: Allowlist::new(rules, settings),
            content_policy,
            links: Links::default(),
            voice: Voice::default(),
        }
    }

    /// The same source with the link templates of its manifest.
    pub fn with_links(self, links: Links) -> Source {
        Source { links, ..self }
    }

    /// The link that opens the item `id` of `kind` in the service, filled in
    /// from the manifest's templates as the core fills in `SourceItem::link`
    /// (`jf_plugin_model::links`), or `None` when the plugin has none for
    /// that kind. Only `https` links come out: the templates reach the page
    /// as JSON, so what they make is checked again before a browser opens it.
    pub fn link(&self, kind: ItemKind, id: &str) -> Option<String> {
        self.links
            .url_for(kind, id)
            .filter(|link| Url::parse(link).is_ok_and(|url| url.scheme() == "https"))
    }

    /// Whether the allowlist covers `url`.
    pub fn allows(&self, url: &str) -> bool {
        Url::parse(url).is_ok_and(|u| self.allowlist.check(&u).is_ok())
    }

    fn with_checker<T>(&self, f: impl FnOnce(&Checker<'_>) -> T) -> T {
        let allows = |url: &Url| self.allowlist.check(url).is_ok();
        f(&Checker::new(&self.id, &allows).with_voice(self.voice.clone()))
    }

    /// A page from the plugin, checked: at most `limit` items, invalid ones
    /// dropped, images only from the allowlist.
    pub fn check_page(&self, page: ItemPage, limit: u32) -> ItemPage {
        self.with_checker(|c| sanitize::page(page, limit, c))
    }

    /// A stream the player may fetch.
    pub fn check_stream(&self, info: StreamInfo) -> Result<StreamInfo, CallError> {
        self.with_checker(|c| sanitize::stream(info, c))
    }

    /// An artwork answer the page may fetch.
    pub fn check_artwork(&self, image: ImageRef) -> Result<ImageRef, CallError> {
        self.with_checker(|c| sanitize::artwork(image, c))
    }

    /// A Discover page from the plugin (API 1.2), checked: at most 12
    /// shelves of 50 valid items, pictures only from the allowlist.
    pub fn check_shelves(&self, shelves: Vec<Shelf>) -> Vec<Shelf> {
        self.with_checker(|c| sanitize::shelves(shelves, c))
    }

    /// An item's details (API 1.2), checked.
    pub fn check_details(&self, details: ItemDetails) -> ItemDetails {
        self.with_checker(|c| sanitize::details(details, c))
    }

    /// A page of comments (API 1.2), checked.
    pub fn check_comments(&self, page: CommentPage) -> CommentPage {
        self.with_checker(|c| sanitize::comments(page, c))
    }

    /// What making lyrics would do (API 1.2): the origin audio goes to must
    /// be on the allowlist.
    pub fn check_plan(&self, plan: MakerPlan) -> Result<MakerPlan, CallError> {
        self.with_checker(|c| sanitize::plan(plan, c))
    }

    /// Lyrics the plugin made, checked.
    pub fn check_made(&self, made: Made) -> Result<Made, CallError> {
        sanitize::made(made)
    }

    /// A page of the person's likes of `kind` (API 1.3), checked: at most
    /// `limit` valid items of that kind.
    pub fn check_likes(&self, page: ItemPage, kind: ItemKind, limit: u32) -> ItemPage {
        self.with_checker(|c| sanitize::likes(page, kind, limit, c))
    }

    /// Songs like `seed` (API 1.5 `similar`), checked as the core checks
    /// them: playable tracks other than the seed, each once, at most `count`.
    pub fn check_similar(&self, items: Vec<Item>, seed: &str, count: u32) -> Vec<Item> {
        self.with_checker(|c| sanitize::similar(items, seed, count, c))
    }

    /// A page of the person's playlists (API 1.3), checked.
    pub fn check_playlists(&self, page: PlaylistPage, limit: u32) -> PlaylistPage {
        self.with_checker(|c| sanitize::playlists(page, limit, c))
    }

    /// Where to fetch a download (API 1.3): only from the allowlist.
    pub fn check_download(&self, info: DownloadInfo) -> Result<DownloadInfo, CallError> {
        self.with_checker(|c| sanitize::download(info, c))
    }

    /// The plugin's lyrics, checked and parsed (unsynced when the content
    /// policy says so).
    pub fn lyrics(&self, payload: LyricPayload) -> Result<Lyrics, String> {
        let payload = sanitize::lyrics(payload).map_err(|e| e.to_string())?;
        lyrics::from_payload(payload, &self.name, self.content_policy.lyrics_sync)
    }
}

/// One row of a search section: the item as its source lists it, gaps
/// filled from the other copies, and the other sources that have it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SectionRow {
    pub item: Item,
    pub also_in: Vec<String>,
}

/// Merges the answers so far (`(source, items)` in the order they came) and
/// sorts the entries into one section per answer, as the core does: an
/// entry shows in the section of its first playable copy (else its first
/// copy), at that copy's place, listing the other sources in `also_in`.
pub fn sections(answers: &[(String, Vec<Item>)]) -> Vec<Vec<SectionRow>> {
    let lists: Vec<(&str, &[Item])> = answers
        .iter()
        .map(|(source, items)| (source.as_str(), items.as_slice()))
        .collect();
    let mut used: Vec<Vec<bool>> = answers
        .iter()
        .map(|(_, items)| vec![false; items.len()])
        .collect();
    let mut sections: Vec<Vec<(usize, SectionRow)>> = vec![Vec::new(); answers.len()];
    for merged in merge::merge(&lists) {
        if let Some((answer, index, row)) = entry(answers, &mut used, &merged) {
            sections[answer].push((index, row));
        }
    }
    sections
        .into_iter()
        .map(|mut section| {
            section.sort_by_key(|(index, _)| *index);
            section.into_iter().map(|(_, row)| row).collect()
        })
        .collect()
}

fn entry(
    answers: &[(String, Vec<Item>)],
    used: &mut [Vec<bool>],
    merged: &MergedItem,
) -> Option<(usize, usize, SectionRow)> {
    let mut copies: Vec<(usize, usize, bool)> = Vec::new();
    for copy in &merged.sources {
        let Some(answer) = answers.iter().position(|(source, _)| *source == copy.source) else {
            continue;
        };
        let found =
            answers[answer].1.iter().enumerate().position(|(i, item)| {
                !used[answer][i] && item.id == copy.id && item.kind == merged.item.kind
            });
        if let Some(index) = found {
            used[answer][index] = true;
            copies.push((answer, index, copy.playable));
        }
    }
    copies.sort_by_key(|(answer, _, _)| *answer);
    let &(answer, index, _) = copies.iter().find(|c| c.2).or_else(|| copies.first())?;
    let mut item = answers[answer].1.get(index)?.clone();
    let mut also_in = Vec::new();
    for &(other, _, _) in &copies {
        let source = &answers[other].0;
        if other != answer && !also_in.contains(source) {
            also_in.push(source.clone());
        }
    }
    if item.album.is_none() {
        item.album.clone_from(&merged.item.album);
    }
    if item.duration_ms.is_none() {
        item.duration_ms = merged.item.duration_ms;
    }
    if item.artwork.is_none() {
        item.artwork.clone_from(&merged.item.artwork);
    }
    Some((answer, index, SectionRow { item, also_in }))
}

/// What a sign-in flow needs from the page: the source's allowlist (pages
/// a flow opens) and the time. Cookie import needs a cookie jar the browser
/// does not give pages, so it is refused.
struct BrowserAuthHost<'a> {
    allowlist: &'a Allowlist,
    now_ms: u64,
}

impl AuthHost for BrowserAuthHost<'_> {
    fn allows(&self, url: &Url) -> bool {
        self.allowlist.check(url).is_ok()
    }

    fn import_cookies(&self, _header: &str) -> Result<Vec<String>, String> {
        Err("Signing in with cookies is not available in the browser.".into())
    }

    fn now_ms(&self) -> u64 {
        self.now_ms
    }
}

/// What the page does next in a sign-in flow, as data for JavaScript.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "next", rename_all = "snake_case")]
pub enum FlowAction {
    /// Call the plugin's `auth.begin`, `auth.poll` or `auth.submit` with
    /// `flow` (and `fields`); then `reply`. For a submit, `protect` lists
    /// the values the worker must refuse to store and mask in logs, and
    /// `restart` asks to restart the worker afterwards.
    Call {
        call: &'static str,
        flow: Flow,
        fields: Vec<FieldValue>,
        protect: Vec<String>,
        keystore: bool,
        restart: bool,
    },
    /// Call the plugin's `code-link.link` with `code` and `state` (API 1.5,
    /// ADR-0036); then `linked` with its answer.
    Link { code: String, state: String },
    /// Show `step`, wait `after_ms`, then `wake`.
    Poll { step: AuthStep, after_ms: u64 },
    /// Show the form and `submit` what the person types.
    Form { step: AuthStep },
    /// Open the page; the browser cannot catch a loopback redirect, so the
    /// flow cannot go on.
    Redirect { step: AuthStep },
    /// The flow is over.
    Finish { step: AuthStep },
}

/// A sign-in flow driven from JavaScript.
#[derive(Debug)]
pub struct SignIn {
    machine: Machine,
    allowlist: Allowlist,
    voice: Voice,
}

impl SignIn {
    /// A flow of `kind` with the page's flow id. OAuth needs a loopback
    /// listener the browser does not have, so its pages open without
    /// redirect capture. `code_links`: the manifest's `[qr] code_link`.
    pub fn new(kind: AuthKind, flow_id: String, allowlist: Allowlist, code_links: bool) -> SignIn {
        SignIn {
            machine: Machine::new(kind, flow_id, None).with_code_links(code_links),
            allowlist,
            voice: Voice::default(),
        }
    }

    /// The same flow, whose steps come in `voice` (API 1.8).
    pub fn with_voice(self, voice: Voice) -> SignIn {
        SignIn { voice, ..self }
    }

    fn action(&self, next: Next) -> FlowAction {
        match next {
            Next::Call(Request::Link { code, state }) => FlowAction::Link { code, state },
            Next::Call(request) => {
                let flow = self.machine.flow().clone();
                match request {
                    Request::Begin => FlowAction::Call {
                        call: "begin",
                        flow,
                        fields: Vec::new(),
                        protect: Vec::new(),
                        keystore: false,
                        restart: false,
                    },
                    Request::Poll => FlowAction::Call {
                        call: "poll",
                        flow,
                        fields: Vec::new(),
                        protect: Vec::new(),
                        keystore: false,
                        restart: false,
                    },
                    Request::Submit {
                        fields,
                        protect,
                        keystore,
                        restart,
                    } => FlowAction::Call {
                        call: "submit",
                        flow,
                        fields,
                        protect: protect.iter().map(|p| p.to_string()).collect(),
                        keystore,
                        restart,
                    },
                    Request::Link { .. } => unreachable!("handled above"),
                }
            }
            Next::Poll { step, after } => FlowAction::Poll {
                step: self.voice.step(step),
                after_ms: after.as_millis() as u64,
            },
            Next::Form(step) => FlowAction::Form {
                step: self.voice.step(step),
            },
            Next::Redirect(step) => FlowAction::Redirect {
                step: self.voice.step(step),
            },
            Next::Finish(step) => FlowAction::Finish {
                step: self.voice.step(step),
            },
        }
    }

    pub fn start(&mut self) -> FlowAction {
        let next = self.machine.start();
        self.action(next)
    }

    /// The plugin's answer, or the reason there is none.
    pub fn reply(&mut self, answer: Result<FlowStep, String>, now_ms: u64) -> FlowAction {
        let host = BrowserAuthHost {
            allowlist: &self.allowlist,
            now_ms,
        };
        let next = self.machine.reply(answer, &host);
        self.action(next)
    }

    /// The plugin's answer to [`FlowAction::Link`]: the page, none, or why
    /// there is none.
    pub fn linked(&mut self, answer: Result<Option<String>, String>, now_ms: u64) -> FlowAction {
        let host = BrowserAuthHost {
            allowlist: &self.allowlist,
            now_ms,
        };
        let next = self.machine.linked(answer, &host);
        self.action(next)
    }

    pub fn wake(&mut self, now_ms: u64) -> FlowAction {
        let host = BrowserAuthHost {
            allowlist: &self.allowlist,
            now_ms,
        };
        let next = self.machine.wake(&host);
        self.action(next)
    }

    pub fn submit(&mut self, fields: Vec<FieldValue>, now_ms: u64) -> FlowAction {
        let host = BrowserAuthHost {
            allowlist: &self.allowlist,
            now_ms,
        };
        let next = self.machine.submit(fields, &host);
        self.action(next)
    }

    /// An authorisation code caught some other way (not used in the
    /// browser today).
    pub fn redirect(&mut self, code: String) -> FlowAction {
        let next = self.machine.redirect(Zeroizing::new(code));
        self.action(next)
    }

    /// The machine's host for tests.
    #[cfg(test)]
    fn host_at(&self, now_ms: u64) -> BrowserAuthHost<'_> {
        BrowserAuthHost {
            allowlist: &self.allowlist,
            now_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_plugin_model::{CodeDisplay, Step};
    use serde_json::json;

    const SCHEMA: &str = r#"{"type": "object", "properties": {
        "server_url": {"type": "string", "format": "uri"},
        "quality": {"type": "string", "enum": ["app", "low"], "default": "app"}},
        "required": ["server_url"]}"#;

    #[test]
    fn settings_are_checked_against_the_schema() {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let v1 = profile(Some("1.0"));
        let ok = validate_settings(&schema, &json!({"server_url": "http://192.168.1.20:4533"}), v1).unwrap();
        assert_eq!(ok["quality"], "app");
        assert!(validate_settings(&schema, &json!({"server_url": "ftp://x"}), v1).is_err());
        assert!(validate_settings(&schema, &json!({}), v1).is_err(), "required");
        let fitted = effective_settings(&schema, Some(&json!({"quality": "nope", "x": 1})), v1).unwrap();
        assert_eq!(fitted, json!({"quality": "app"}));
        assert_eq!(effective_settings(&json!({}), None, v1).unwrap(), json!({}));
    }

    #[test]
    fn api_1_2_schemas_have_colours_and_checklists() {
        let schema = json!({"type": "object", "properties": {
            "highlight": {"type": "string", "format": "color", "default": "#3366ff"},
            "places": {"type": "array", "items": {"type": "string", "enum": ["home", "albums", "songs"]},
                "uniqueItems": true, "default": ["home", "songs"]}}});
        assert_eq!(profile(Some("1.2")), Profile::V1_2);
        assert_eq!(profile(Some("1.1")), Profile::V1_1);
        assert_eq!(profile(None), Profile::V1_1);
        assert!(
            effective_settings(&schema, None, Profile::V1_1).is_err(),
            "1.1 has no colours"
        );
        let defaults = effective_settings(&schema, None, Profile::V1_2).unwrap();
        assert_eq!(
            defaults,
            json!({"highlight": "#3366ff", "places": ["home", "songs"]})
        );
        let set = validate_settings(
            &schema,
            &json!({"highlight": "#000000", "places": ["albums"]}),
            Profile::V1_2,
        )
        .unwrap();
        assert_eq!(set["places"], json!(["albums"]));
        assert!(validate_settings(&schema, &json!({"highlight": "red"}), Profile::V1_2).is_err());
    }

    fn item(id: &str, title: &str, isrc: Option<&str>) -> Item {
        Item {
            id: id.into(),
            kind: ItemKind::Track,
            title: title.into(),
            artist: Some("Artist".into()),
            album: None,
            album_id: None,
            artist_id: None,
            duration_ms: Some(200_000),
            track_number: None,
            disc_number: None,
            year: None,
            child_count: None,
            isrc: isrc.map(str::to_owned),
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        }
    }

    #[test]
    fn sections_show_each_entry_once() {
        let a = (
            "a".to_string(),
            vec![item("1", "Song", None), item("2", "Other", None)],
        );
        let mut b_song = item("x", "Song", Some("USRC17607839"));
        b_song.album = Some("Album".into());
        let b = ("b".to_string(), vec![b_song, item("y", "New", None)]);
        let sections = sections(&[a, b]);
        assert_eq!(sections[0].len(), 2);
        assert_eq!(sections[0][0].also_in, vec!["b".to_string()]);
        assert_eq!(sections[0][0].item.album.as_deref(), Some("Album"), "gaps filled");
        assert_eq!(sections[1].len(), 1);
        assert_eq!(sections[1][0].item.id, "y");
    }

    #[test]
    fn answers_are_checked_against_the_allowlist() {
        let rules = [AllowRule::Setting("server_url".into())];
        let source = Source::new(
            "org.example.music",
            "Example",
            &rules,
            &json!({"server_url": "http://192.168.1.20:4533"}),
            ContentPolicy::default(),
        );
        assert!(source.allows("http://192.168.1.20:4533/rest/ping"));
        assert!(!source.allows("http://192.168.1.21:4533/"));
        let stream = StreamInfo {
            url: "https://evil.example.org/a.mp3".into(),
            headers: Vec::new(),
            expires_at_ms: None,
            codec: None,
            bitrate_kbps: None,
            cacheable: false,
        };
        assert!(source.check_stream(stream).is_err());
        let mut art = item("1", "Song", None);
        art.artwork = Some(ImageRef {
            url: "https://evil.example.org/a.jpg".into(),
            headers: Vec::new(),
            width: None,
            height: None,
        });
        let page = source.check_page(
            ItemPage {
                items: vec![art, item("", "No id", None)],
                next: None,
                total: None,
            },
            50,
        );
        assert_eq!(page.items.len(), 1);
        assert!(page.items[0].artwork.is_none());
    }

    #[test]
    fn a_source_speaks_the_persons_language() {
        let messages: BTreeMap<String, BTreeMap<String, String>> = serde_json::from_value(json!({
            "ja": {
                "messages.Scanned by {name}. Confirm it.": "{name} が読み取りました。確認してください。",
                "messages.Part of the large plan": "大きなプランに含まれます",
            },
        }))
        .unwrap();
        let ja = voice(&messages, "ja");
        let mut source = Source::new(
            "org.example.music",
            "Example",
            &[],
            &json!({}),
            ContentPolicy::default(),
        );
        let gone = |message: Option<&str>| {
            let mut gone = item("1", "Song", None);
            gone.playable = false;
            gone.unplayable = Some(jf_plugin_model::Unplayable {
                reason: jf_plugin_model::UnplayableReason::Paywall,
                message: message.map(str::to_owned),
            });
            ItemPage {
                items: vec![gone],
                next: None,
                total: None,
            }
        };
        let why = |source: &Source, message| {
            let page = source.check_page(gone(message), 50);
            page.items[0].unplayable.clone().and_then(|why| why.message)
        };
        // English until it is given a voice: nothing is made up, the page has its own words.
        assert_eq!(
            why(&source, Some("Part of the large plan")).as_deref(),
            Some("Part of the large plan")
        );
        assert_eq!(why(&source, None), None);
        source.voice = ja.clone();
        assert_eq!(
            why(&source, Some("Part of the large plan")).as_deref(),
            Some("大きなプランに含まれます")
        );
        // The host's own words, also without a package's.
        assert!(why(&source, None).is_some_and(|text| !text.is_ascii()));
        assert_eq!(voice(&BTreeMap::new(), "zh-Hans").say("Password"), "密码");
        assert_eq!(
            voice(&messages, "en").say("Scanned by Ada. Confirm it."),
            "Scanned by Ada. Confirm it."
        );

        let mut flow =
            SignIn::new(AuthKind::Qr, "f1".into(), Allowlist::new(&[], &json!({})), false).with_voice(ja);
        let _ = flow.start();
        let waiting = FlowStep {
            step: Step::Waiting("Scanned by Ada. Confirm it.".into()),
            state: String::new(),
            poll_after_ms: Some(1000),
        };
        let FlowAction::Poll { step, .. } = flow.reply(Ok(waiting), 1_000) else {
            panic!("expected to wait");
        };
        assert_eq!(
            step,
            AuthStep::Waiting {
                message: "Ada が読み取りました。確認してください。".into()
            }
        );
    }

    #[test]
    fn links_open_items_in_their_service() {
        let source = Source::new(
            "org.example.music",
            "Example",
            &[],
            &json!({}),
            ContentPolicy::default(),
        );
        assert_eq!(
            source.link(ItemKind::Track, "1"),
            None,
            "a 1.0 plugin has no links"
        );
        let source = source.with_links(Links {
            track: Some("https://music.example.com/song/{id}".into()),
            album: Some("https://music.example.com/album?id={id}&from=jf".into()),
            artist: None,
            playlist: None,
        });
        assert_eq!(
            source.link(ItemKind::Track, "003 a/b").as_deref(),
            Some("https://music.example.com/song/003%20a%2Fb")
        );
        assert_eq!(
            source.link(ItemKind::Album, "x&y").as_deref(),
            Some("https://music.example.com/album?id=x%26y&from=jf")
        );
        assert_eq!(source.link(ItemKind::Artist, "1"), None);
        assert_eq!(source.link(ItemKind::Folder, "1"), None);
        assert_eq!(source.link(ItemKind::Track, ""), None);
        // Templates arrive from the page as JSON, unchecked: only https links come out.
        for template in [
            "javascript:alert({id})",
            "http://music.example.com/{id}",
            "music.example.com/{id}",
        ] {
            let bad = source.clone().with_links(Links {
                track: Some(template.into()),
                ..Links::default()
            });
            assert_eq!(bad.link(ItemKind::Track, "1"), None, "{template}");
        }
    }

    #[test]
    fn sign_in_flows_run_from_javascript() {
        let allowlist = Allowlist::new(
            &[AllowRule::Setting("server_url".into())],
            &json!({"server_url": "http://192.168.1.20:8096"}),
        );
        let mut flow = SignIn::new(AuthKind::Qr, "f1".into(), allowlist.clone(), false);
        assert!(matches!(flow.start(), FlowAction::Call { call: "begin", .. }));
        let code = FlowStep {
            step: Step::ShowCode(CodeDisplay {
                code: "482913".into(),
                hint: "Open Quick Connect".into(),
                expires_at_ms: Some(10_000),
            }),
            state: "secret-state".into(),
            poll_after_ms: Some(1000),
        };
        let action = flow.reply(Ok(code), 1_000);
        assert!(matches!(action, FlowAction::Poll { after_ms: 1000, .. }));
        let FlowAction::Call {
            call, flow: record, ..
        } = flow.wake(2_000)
        else {
            panic!("expected a poll call");
        };
        assert_eq!((call, record.state.as_str()), ("poll", "secret-state"));
        assert!(matches!(flow.wake(10_000), FlowAction::Finish { .. }));
        assert!(flow.host_at(0).import_cookies("a=b").is_err());

        // A plugin with `[qr] code_link` is asked for the code's page, once.
        let mut flow = SignIn::new(AuthKind::Qr, "f2".into(), allowlist, true);
        let _ = flow.start();
        let shown = |code: &str| FlowStep {
            step: Step::ShowCode(CodeDisplay {
                code: code.into(),
                hint: "Open Quick Connect".into(),
                expires_at_ms: Some(600_000),
            }),
            state: "pending".into(),
            poll_after_ms: Some(1000),
        };
        let action = flow.reply(Ok(shown("482 913")), 1_000);
        assert_eq!(
            action,
            FlowAction::Link {
                code: "482 913".into(),
                state: "pending".into()
            }
        );
        let page = "http://192.168.1.20:8096/web/#/quickconnect?code=482913";
        let FlowAction::Poll { step, .. } = flow.linked(Ok(Some(page.into())), 1_100) else {
            panic!("expected to show the code");
        };
        assert!(matches!(step, AuthStep::ShowCode { qr: Some(ref qr), .. } if qr == page));
        let _ = flow.wake(2_000);
        let FlowAction::Poll { step, .. } = flow.reply(Ok(shown("482 913")), 2_100) else {
            panic!("the same code is not asked about again");
        };
        assert!(matches!(step, AuthStep::ShowCode { qr: Some(_), .. }));
        // A page the source's allowlist does not cover is left out.
        let _ = flow.wake(3_000);
        let _ = flow.reply(Ok(shown("105 377")), 3_100);
        let FlowAction::Poll { step, .. } =
            flow.linked(Ok(Some("http://elsewhere.example.com/q".into())), 3_200)
        else {
            panic!("expected to show the code");
        };
        assert!(matches!(step, AuthStep::ShowCode { qr: None, .. }));
        let json = serde_json::to_value(FlowAction::Link {
            code: "1".into(),
            state: "s".into(),
        })
        .unwrap();
        assert_eq!(json, json!({"next": "link", "code": "1", "state": "s"}));
    }
}
