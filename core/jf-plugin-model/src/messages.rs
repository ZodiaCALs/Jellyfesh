//! What plugins and the host tell people, in their language (API 1.8).
//!
//! A plugin writes its messages in English, and so does everything else here: "The QR code expired. Start
//! again for a new one." The translations lie beside the code, by the English text: a plugin's in its
//! `l10n/<language>.json` ([`crate::l10n`]), under `messages.<the English text>`; those of the host, of
//! what it says about the network and of the sentences the core puts around both, here
//! ([`Messages::builtin`]). So a plugin needs to know neither the language nor that there is one, and a
//! message without a translation stays English.
//!
//! What changes in a text stands in braces in both languages, by the same name, in any order:
//!
//! ```json
//! { "messages.Scanned by {name}. Confirm the sign-in on your phone.": "{name} がスキャンしました。…" }
//! ```
//!
//! A gap may hold a message itself ("Cannot reach {service}: {why}", where the host said why), which is
//! translated the same way. So is a text put together from several messages, one sentence after the
//! other, when every one of them is known: half a text in another language helps nobody.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::l10n::{Translation, best_language};
use crate::types::{AuthStep, FieldSpec, UnplayableReason};

/// How deep messages lie in messages; more is no message.
const MAX_DEPTH: usize = 4;
/// The longest text that is looked up, and about the longest that comes of it. A package brings both
/// the texts and their translations, so neither may fill the host's memory or keep it busy.
const MAX_LENGTH: usize = 8 * 1024;
/// How many texts may be looked up for one: its sentences, what stands in its gaps, and so on.
const MAX_TRIES: usize = 500;
/// The least an English text says outside its gaps, so that no translation takes over any text at all.
const MIN_SAID: usize = 4;

/// One language's messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Messages {
    /// The ones that say most first, so "Cannot reach QQ: {why}" wins over "Cannot reach {service}: {why}".
    entries: Vec<(Template, String)>,
}

/// An English text with gaps: what is said between them, and their names.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Template {
    said: Vec<String>,
    gaps: Vec<String>,
}

impl Template {
    fn parse(text: &str) -> Result<Template, String> {
        let mut said = vec![String::new()];
        let mut gaps = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(['{', '}']) {
            let (before, gap) = rest.split_at(at);
            let end = gap
                .strip_prefix('{')
                .and_then(|gap| gap.find('}'))
                .ok_or("a brace without its other half")?;
            let name = &gap[1..=end];
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                return Err(format!("{{{name}}}: gaps are named with a-z and _"));
            }
            said.last_mut().expect("never empty").push_str(before);
            if said.len() > 1 && said.last().is_some_and(String::is_empty) {
                return Err(format!(
                    "{{{name}}} follows another gap with nothing between them"
                ));
            }
            gaps.push(name.to_string());
            said.push(String::new());
            rest = &gap[end + 2..];
        }
        said.last_mut().expect("never empty").push_str(rest);
        Ok(Template { said, gaps })
    }

    fn weight(&self) -> usize {
        self.said.iter().map(String::len).sum()
    }

    /// What stands in the gaps of `text`, if it is this one.
    fn read<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        let (first, rest) = self.said.split_first()?;
        let mut left = text.strip_prefix(first.as_str())?;
        let Some((last, between)) = rest.split_last() else {
            return left.is_empty().then(Vec::new);
        };
        left = left.strip_suffix(last.as_str())?;
        let mut found = Vec::with_capacity(self.gaps.len());
        for said in between {
            // A gap is never empty, so what is said next starts after its first character.
            let after = left.chars().next()?.len_utf8();
            let at = left[after..].find(said.as_str())? + after;
            found.push(&left[..at]);
            left = &left[at + said.len()..];
        }
        if left.is_empty() {
            return None;
        }
        found.push(left);
        // One name, one thing: "Port {port} … :{port}/callback" is only the text with the same port twice.
        let same = self.gaps.iter().zip(&found).all(|(name, value)| {
            let first = self.gaps.iter().position(|n| n == name);
            first.is_none_or(|first| found[first] == *value)
        });
        same.then_some(found)
    }
}

impl Messages {
    /// Checks and keeps translations by their English texts.
    pub fn new<'a>(words: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Messages, String> {
        let mut entries = Vec::new();
        for (english, translation) in words {
            let bad = |why: String| format!("{english:?}: {why}");
            let template = Template::parse(english).map_err(bad)?;
            if template.weight() < MIN_SAID {
                return Err(bad(format!(
                    "a message says at least {MIN_SAID} characters outside its gaps"
                )));
            }
            let mut gaps = Template::parse(translation).map_err(bad)?.gaps;
            let mut wanted = template.gaps.clone();
            for names in [&mut gaps, &mut wanted] {
                names.sort();
                names.dedup();
            }
            if gaps != wanted {
                return Err(bad(format!(
                    "the translation has the gaps {gaps:?}, the English text {wanted:?}"
                )));
            }
            entries.push((template, translation.to_string()));
        }
        entries.sort_by_key(|(template, _)| std::cmp::Reverse(template.weight()));
        Ok(Messages { entries })
    }

    /// The host's own messages in `language`, one of `ja`, `zh-Hans` and `zh-Hant`; none in others.
    pub fn builtin(language: &str) -> &'static Messages {
        static ALL: OnceLock<[(&str, Messages); 3]> = OnceLock::new();
        static NONE: Messages = Messages { entries: Vec::new() };
        let all = ALL.get_or_init(|| {
            [
                ("ja", include_str!("../l10n/ja.json")),
                ("zh-Hans", include_str!("../l10n/zh-Hans.json")),
                ("zh-Hant", include_str!("../l10n/zh-Hant.json")),
            ]
            .map(|(tag, text)| (tag, read_builtin(tag, text)))
        });
        all.iter()
            .find(|(tag, _)| *tag == language)
            .map_or(&NONE, |(_, messages)| messages)
    }

    /// How many messages there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The English texts, as they are written in translation files.
    pub fn english(&self) -> impl Iterator<Item = String> + '_ {
        self.entries.iter().map(|(template, _)| {
            let gaps = template.gaps.iter().map(|gap| format!("{{{gap}}}"));
            let mut text = template.said[0].clone();
            for (gap, said) in gaps.zip(&template.said[1..]) {
                text += &gap;
                text += said;
            }
            text
        })
    }
}

/// The languages [`Messages::builtin`] has.
pub const BUILTIN: [&str; 3] = ["ja", "zh-Hans", "zh-Hant"];

fn read_builtin(tag: &str, text: &str) -> Messages {
    let words: BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
    // Checked by a test; whatever else happens, people get English.
    Messages::new(words.iter().map(|(k, v)| (k.as_str(), v.as_str()))).unwrap_or_else(|error| {
        tracing::error!(language = tag, %error, "the host's translations cannot be read");
        Messages::default()
    })
}

/// `text` in the language of `catalogues` (a plugin's, then the host's), or as it is when none knows it.
pub fn say(catalogues: &[&Messages], text: &str) -> String {
    let search = Search {
        catalogues,
        tries: Cell::new(MAX_TRIES),
    };
    search.translate(text, 0).unwrap_or_else(|| text.to_string())
}

/// Looking one text up.
struct Search<'a> {
    catalogues: &'a [&'a Messages],
    /// How many lookups are left.
    tries: Cell<usize>,
}

impl Search<'_> {
    fn translate(&self, text: &str, depth: usize) -> Option<String> {
        if depth == MAX_DEPTH || text.len() > MAX_LENGTH {
            return None;
        }
        self.whole(text, depth).or_else(|| self.in_sentences(text, depth))
    }

    /// Several messages one after the other, the longest that is one first.
    fn in_sentences(&self, text: &str, depth: usize) -> Option<String> {
        text.rmatch_indices(". ").find_map(|(at, _)| {
            let (first, rest) = text.split_at(at + 1);
            let mut said = self.whole(first, depth)?;
            let rest = self.translate(rest.trim_start(), depth)?;
            // A full-width stop brings its own space.
            if said.ends_with(|c: char| c.is_ascii()) {
                said.push(' ');
            }
            Some(said + &rest)
        })
    }

    /// One message, with its gaps filled.
    fn whole(&self, text: &str, depth: usize) -> Option<String> {
        self.tries.set(self.tries.get().checked_sub(1)?);
        let (template, words, found) = self.catalogues.iter().find_map(|messages| {
            let entries = messages.entries.iter();
            entries
                .filter_map(|(template, words)| Some((template, words, template.read(text)?)))
                .next()
        })?;
        let mut out = String::with_capacity(words.len() + text.len());
        let mut rest = words.as_str();
        while let Some((before, gap)) = rest.split_once('{') {
            let (name, after) = gap.split_once('}')?;
            let value = found[template.gaps.iter().position(|gap| gap == name)?];
            out += before;
            out += &self
                .translate(value, depth + 1)
                .unwrap_or_else(|| value.to_string());
            if out.len() > MAX_LENGTH {
                return None;
            }
            rest = after;
        }
        out += rest;
        Some(out)
    }
}

/// What an item's reason not to play means, in English, for a plugin that says no more.
pub fn not_playable(reason: UnplayableReason) -> &'static str {
    match reason {
        UnplayableReason::Paywall => "Needs a subscription or a purchase",
        UnplayableReason::Region => "Not available in your region",
        UnplayableReason::Unavailable => "Not available",
        UnplayableReason::Other => "Not playable here",
    }
}

/// How a plugin and the host speak to the person: in their language, where there are words for it.
#[derive(Debug, Clone, Default)]
pub struct Voice {
    own: Option<Arc<Messages>>,
    host: Option<&'static Messages>,
}

impl Voice {
    /// The voice of a package with these translations (none for the host's own) in the app language
    /// `language`, a BCP 47 tag; English for a language neither has.
    pub fn new(translations: &[Translation], language: &str) -> Voice {
        let languages: Vec<String> = translations.iter().map(|t| t.language.clone()).collect();
        let own = best_language(&languages, language)
            .and_then(|tag| translations.iter().find(|t| t.language == tag))
            .map(|translation| translation.messages().clone());
        let host = best_language(&BUILTIN.map(str::to_owned), language).map(Messages::builtin);
        Voice { own, host }
    }

    /// `text` in the person's language, or as it is.
    pub fn say(&self, text: &str) -> String {
        let own = self.own.as_deref();
        let known: Vec<&Messages> = own.into_iter().chain(self.host).collect();
        say(&known, text)
    }

    /// Why an item does not play, in the person's language: what the plugin said, or, where it said
    /// nothing and there are words for it, what its `reason` means. `None`: the caller has its own.
    pub fn why_not(&self, reason: UnplayableReason, said: Option<String>) -> Option<String> {
        match said {
            Some(text) => Some(self.say(&text)),
            None => Some(self.say(not_playable(reason))).filter(|text| text != not_playable(reason)),
        }
    }

    /// A sign-in step with its words in the person's language. What is no message stays as it is: the
    /// codes, the pages, the account's name.
    pub fn step(&self, step: AuthStep) -> AuthStep {
        let maybe = |text: Option<String>| text.map(|text| self.say(&text));
        match step {
            AuthStep::ShowQr {
                data,
                hint,
                expires_at_ms,
            } => AuthStep::ShowQr {
                data,
                hint: maybe(hint),
                expires_at_ms,
            },
            AuthStep::ShowCode {
                code,
                hint,
                expires_at_ms,
                qr,
            } => AuthStep::ShowCode {
                code,
                hint: self.say(&hint),
                expires_at_ms,
                qr,
            },
            AuthStep::AskFields { fields } => AuthStep::AskFields {
                fields: fields
                    .into_iter()
                    .map(|field| FieldSpec {
                        label: self.say(&field.label),
                        placeholder: maybe(field.placeholder),
                        help: maybe(field.help),
                        ..field
                    })
                    .collect(),
            },
            AuthStep::Waiting { message } => AuthStep::Waiting {
                message: self.say(&message),
            },
            AuthStep::Failed { message } => AuthStep::Failed {
                message: self.say(&message),
            },
            step @ (AuthStep::OpenUrl { .. } | AuthStep::Done { .. }) => step,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Profile, SettingsSchema};
    use crate::types::FieldKind;

    fn messages(words: &[(&str, &str)]) -> Messages {
        Messages::new(words.iter().copied()).unwrap()
    }

    #[test]
    fn whole_texts_and_texts_with_gaps() {
        let ja = messages(&[
            ("The QR code expired.", "QR コードの期限が切れました。"),
            (
                "Scanned by {name}. Confirm it.",
                "{name} がスキャンしました。確認してください。",
            ),
            (
                "{count} of {total} in {list}",
                "{list} の {total} 曲中 {count} 曲",
            ),
        ]);
        for (text, said) in [
            ("The QR code expired.", "QR コードの期限が切れました。"),
            // Only as a whole.
            ("The QR code expired", "The QR code expired"),
            ("Oh. The QR code expired.", "Oh. The QR code expired."),
            (
                "Scanned by Ada. Confirm it.",
                "Ada がスキャンしました。確認してください。",
            ),
            // The name may have anything, the words around it too.
            (
                "Scanned by A. {b} 二. Confirm it.",
                "A. {b} 二 がスキャンしました。確認してください。",
            ),
            ("Scanned by . Confirm it.", "Scanned by . Confirm it."),
            ("3 of 40 in Harbour", "Harbour の 40 曲中 3 曲"),
            ("", ""),
        ] {
            assert_eq!(say(&[&ja], text), said);
        }
    }

    #[test]
    fn a_message_in_a_message_is_translated_too() {
        let plugin = messages(&[
            ("Cannot reach {service}: {why}", "无法连接 {service}：{why}"),
            (
                "Cannot reach QQ: {why}. Start again.",
                "无法连接 QQ：{why}。请重新开始。",
            ),
        ]);
        let host = messages(&[(
            "the proxy {proxy} does not answer; check that it runs",
            "代理 {proxy} 没有响应，请确认它正在运行",
        )]);
        let both = [&plugin, &host];
        let why = "the proxy 127.0.0.1:7890 does not answer; check that it runs";
        assert_eq!(
            say(&both, &format!("Cannot reach NetEase: {why}")),
            "无法连接 NetEase：代理 127.0.0.1:7890 没有响应，请确认它正在运行"
        );
        // The one that says more wins.
        assert_eq!(
            say(&both, &format!("Cannot reach QQ: {why}. Start again.")),
            "无法连接 QQ：代理 127.0.0.1:7890 没有响应，请确认它正在运行。请重新开始。"
        );
        // What nobody knows stays, around and inside.
        assert_eq!(
            say(&both, "Cannot reach QQ: broken pipe"),
            "无法连接 QQ：broken pipe"
        );
        assert_eq!(say(&[&host], "Cannot reach QQ: x"), "Cannot reach QQ: x");
        // Messages in messages end somewhere.
        let deep = messages(&[("so: {why}", "也：{why}")]);
        let text = "so: ".repeat(20) + "x";
        assert_eq!(
            say(&[&deep], &text),
            "也：".repeat(MAX_DEPTH) + &"so: ".repeat(16) + "x"
        );
    }

    /// A package's own texts and translations, made to match in ever more ways or to grow with each
    /// gap they fill.
    #[test]
    fn a_hostile_package_keeps_nobody_busy() {
        let started = std::time::Instant::now();
        let split = messages(&[("aaaa{x}.", "b{x}。")]);
        let sentences = "aaaa. ".repeat(1_000) + "c";
        let text = sentences.trim_end();
        assert_eq!(say(&[&split], text), text);
        let grow = messages(&[("aaaa{x}", &"{x} ".repeat(1_000))]);
        let text = "a".repeat(MAX_LENGTH);
        assert_eq!(say(&[&grow], &text), text, "no answer that long");
        let twice = messages(&[("aaaa{x}", "{x}, {x}")]);
        assert!(say(&[&twice], &"a".repeat(40)).len() < 40 * 2_usize.pow(MAX_DEPTH as u32 + 1));
        // Too long to be a message.
        let text = format!("aaaa{}.", "b".repeat(MAX_LENGTH));
        assert_eq!(say(&[&split], &text), text);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_text_of_several_messages_is_translated_when_all_are_known() {
        let hans = messages(&[
            ("{server} supports API keys.", "{server} 支持 API 密钥。"),
            (
                "Jellyfesh keeps a token. It works like a password.",
                "Jellyfesh 保存令牌，它相当于密码。",
            ),
            ("This address uses http.", "此地址使用 http。"),
            ("More: {page}", "详情：{page}"),
        ]);
        let say = |text: &str| say(&[&hans], text);
        assert_eq!(
            say(
                "Navidrome supports API keys. Jellyfesh keeps a token. It works like a password. This address uses http."
            ),
            "Navidrome 支持 API 密钥。Jellyfesh 保存令牌，它相当于密码。此地址使用 http。"
        );
        assert_eq!(
            say("This address uses http. More: https://a.example/help"),
            "此地址使用 http。详情：https://a.example/help"
        );
        // One of them unknown, or none.
        for text in [
            "This address uses http. It rains.",
            "It rains. This address uses http.",
            "It rains. It pours.",
        ] {
            assert_eq!(say(text), text);
        }
    }

    #[test]
    fn a_name_twice_is_one_thing() {
        let ja = messages(&[(
            "Port {port} is taken; {service} wants :{port}/callback.",
            "{service}：{port}",
        )]);
        assert_eq!(
            say(&[&ja], "Port 80 is taken; Example wants :80/callback."),
            "Example：80"
        );
        let other = "Port 80 is taken; Example wants :81/callback.";
        assert_eq!(say(&[&ja], other), other);
    }

    #[test]
    fn translations_that_cannot_work_are_refused() {
        for (english, translation) in [
            ("Hello {name}", "你好"),
            ("Hello {name}", "你好 {nom}"),
            ("Hello {name}", "你好 {name} {other}"),
            ("Hello {Name}", "你好 {Name}"),
            ("Hello {}", "你好 {}"),
            ("Hello {name", "你好 {name"),
            ("Hello name}", "你好"),
            ("{a}{b} hello", "{a}{b}"),
            ("{why}", "{why}"),
            ("a {why}", "{why}"),
            ("", ""),
        ] {
            assert!(
                Messages::new([(english, translation)]).is_err(),
                "accepted {english:?}"
            );
        }
        // Gaps may trade places, and come more than once.
        assert!(Messages::new([("{a} hello {b}", "{b}，{a}，{b}")]).is_ok());
    }

    #[test]
    fn a_voice_speaks_for_the_plugin_and_the_host() {
        let schema =
            SettingsSchema::parse_with(r#"{"type":"object","properties":{}}"#, Profile::V1_7).unwrap();
        let words = r#"{"messages.Example ID":"Example 账号","messages.Password":"口令",
                        "messages.Scan with Example.":"请用 Example 扫描。",
                        "messages.Cannot reach Example: {why}":"无法连接 Example：{why}"}"#;
        let translations = [Translation::parse_with("zh-Hans", words, &schema, true).unwrap()];
        let voice = Voice::new(&translations, "zh-Hans-CN");
        let step = voice.step(AuthStep::ShowQr {
            data: "Scan with Example.".into(),
            hint: Some("Scan with Example.".into()),
            expires_at_ms: None,
        });
        // A code is no message, whatever it says.
        assert!(matches!(&step, AuthStep::ShowQr { data, hint, .. }
            if data == "Scan with Example." && hint.as_deref() == Some("请用 Example 扫描。")));
        let form = voice.step(AuthStep::AskFields {
            fields: vec![FieldSpec {
                name: "user".into(),
                label: "Example ID".into(),
                kind: FieldKind::Text,
                secret: false,
                required: true,
                placeholder: Some("ada".into()),
                help: None,
            }],
        });
        assert!(matches!(&form, AuthStep::AskFields { fields }
            if fields[0].label == "Example 账号" && fields[0].name == "user" && fields[0].placeholder.as_deref() == Some("ada")));
        let failed = |message: &str| match voice.step(AuthStep::Failed {
            message: message.into(),
        }) {
            AuthStep::Failed { message } => message,
            other => panic!("{other:?}"),
        };
        // The host's words, alone and in the plugin's, and a label in the host's.
        assert_eq!(
            failed("The code expired. Start again."),
            "代码已过期。请重新开始。"
        );
        assert_eq!(
            failed("Cannot reach Example: the name a.example cannot be found"),
            "无法连接 Example：找不到名称 a.example"
        );
        assert_eq!(failed("Example ID is required."), "请填写Example 账号。");
        // Both have this one: the plugin knows better what its service calls it.
        assert_eq!(voice.say("Password"), "口令");
        assert_eq!(Voice::new(&[], "zh-Hans").say("Password"), "密码");
        // Why a song does not play: the plugin's words, else the host's for the reason.
        assert_eq!(
            voice
                .why_not(UnplayableReason::Region, Some("Example ID".into()))
                .as_deref(),
            Some("Example 账号")
        );
        assert_eq!(
            voice.why_not(UnplayableReason::Region, None).as_deref(),
            Some("在你所在的地区不可用")
        );
        assert_eq!(Voice::default().why_not(UnplayableReason::Region, None), None);
        // A language the package does not have still has the host's words; English has none.
        let ja = Voice::new(&translations, "ja-JP");
        assert_eq!(ja.say("Example ID"), "Example ID");
        assert_ne!(
            ja.say("The code expired. Start again."),
            "The code expired. Start again."
        );
        for english in ["en-GB", "fr", ""] {
            let voice = Voice::new(&translations, english);
            assert_eq!(
                voice.say("The code expired. Start again."),
                "The code expired. Start again."
            );
        }
    }

    #[test]
    fn the_hosts_own_messages_are_the_same_in_every_language() {
        let english = |tag: &str| {
            let mut all: Vec<String> = Messages::builtin(tag).english().collect();
            all.sort();
            all
        };
        let ja = english("ja");
        assert!(ja.len() > 40, "{}", ja.len());
        for tag in BUILTIN {
            assert_eq!(english(tag), ja, "{tag}");
        }
        assert!(Messages::builtin("en").is_empty());
        assert!(Messages::builtin("fr").is_empty());
    }
}
