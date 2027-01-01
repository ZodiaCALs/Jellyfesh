//! Whether everything a plugin tells people is in every language (plugin API 1.8).
//!
//! A message is translated by its English text, so a changed word in the source would quietly bring
//! English back. [`check_words`] reads the plugin's sources for what they say, says each of it in every
//! language as the host would, and complains about what comes back unchanged, and about translations
//! of texts the sources no longer have.

use std::collections::BTreeSet;
use std::path::Path;

use jf_plugin_host::l10n::{Translation, entry_language};
use jf_plugin_host::messages::{BUILTIN, Voice};
use jf_plugin_host::schema::{Profile, SettingsSchema};

use crate::PluginFiles;

/// Checks the plugin crate in `dir`: every sentence its sources say to people, every label and hint of
/// its forms, and the settings' titles and descriptions have their words in every language.
///
/// `names` are texts that stay as they are in every language (a product's name as a label).
///
/// # Panics
///
/// When a word is missing, or a translation is for nothing.
pub fn check_words(dir: &Path, names: &[&str]) {
    let files = PluginFiles::read(dir);
    let schema = files
        .schema
        .as_ref()
        .map_or_else(SettingsSchema::empty, |(name, text)| {
            SettingsSchema::parse_with(text, Profile::LATEST).unwrap_or_else(|e| panic!("{name}: {e}"))
        });
    let translations: Vec<Translation> = files
        .translations
        .iter()
        .map(|(name, text)| {
            let language = entry_language(name).expect("a language");
            Translation::parse_with(language, text, &schema, true).unwrap_or_else(|e| panic!("{name}: {e}"))
        })
        .collect();
    let languages: Vec<&str> = translations.iter().map(|t| t.language.as_str()).collect();
    assert_eq!(languages, BUILTIN, "the languages the apps have");

    let mut said = Vec::new();
    let mut every = BTreeSet::new();
    let root = std::fs::read_to_string(dir.join("src/lib.rs")).expect("src/lib.rs");
    for path in sources(&dir.join("src")) {
        let module = path.file_stem().unwrap_or_default().to_string_lossy();
        if root.contains(&format!("#[cfg(test)]\nmod {module};")) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file");
        let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for literal in literals(text) {
            every.insert(shape(&literal.text));
            if is_for_people(&literal) && !names.contains(&literal.text.as_str()) {
                said.push((format!("{file}:{}", literal.line), literal.text));
            }
        }
    }
    let mut problems = Vec::new();
    for translation in &translations {
        let language = &translation.language;
        let voice = Voice::new(&translations, language);
        for (place, text) in &said {
            let example = filled(text);
            if voice.say(&example) == example {
                problems.push(format!("{language}: {place} says {text:?}"));
            }
        }
        for english in translation.messages().english() {
            if !every.contains(&shape(&english)) {
                problems.push(format!("{language}: nothing says {english:?}"));
            }
        }
        for key in settings(&schema) {
            if translation.get(&key).is_none() {
                problems.push(format!("{language}: no words for {key}"));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} words are missing or left over:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// The keys of what the settings form shows.
fn settings(schema: &SettingsSchema) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(schema.text()).unwrap_or_default();
    let mut keys = Vec::new();
    let empty = serde_json::Map::new();
    for (name, property) in value["properties"].as_object().unwrap_or(&empty) {
        for field in ["title", "description", "x-jf-group"] {
            if property[field].is_string() {
                keys.push(format!("properties.{name}.{field}"));
            }
        }
        for choice in property["oneOf"].as_array().into_iter().flatten() {
            keys.push(format!(
                "choices.{}",
                choice["const"].as_str().unwrap_or_default()
            ));
        }
    }
    keys
}

fn sources(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut found: Vec<_> = std::fs::read_dir(dir)
        .expect("the crate's src folder")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    found.sort();
    let (folders, files): (Vec<_>, Vec<_>) = found.into_iter().partition(|path| path.is_dir());
    files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .chain(folders.iter().flat_map(|folder| sources(folder)))
        .collect()
}

/// A string in a source file, with the code before it: on its line, or on the line above when the
/// string starts its own.
struct Literal {
    text: String,
    line: usize,
    before: String,
}

/// Whether the plugin says it to people: a whole sentence, a sentence that goes on with a reason, or a
/// text in a place of a form or of an item that the app shows. What goes to the log is not.
fn is_for_people(literal: &Literal) -> bool {
    let logs = [
        "debug!(", "info!(", "warn!(", "error!(", "expect(", "panic!(", "assert",
    ];
    // A line that ends as a protocol's does is for a server.
    if logs.iter().any(|log| literal.before.contains(log)) || literal.text.contains('\r') {
        return false;
    }
    let text = literal.text.trim();
    let starts = text.starts_with(|c: char| c.is_ascii_uppercase() || c == '{');
    let sentence = starts && text.contains(' ') && text.ends_with(['.', '?', '!']);
    let reason = starts && text.contains(": {") && text.split(' ').count() > 3;
    let place = [
        "message: Some(",
        "hint: Some(",
        "placeholder: Some(",
        "help: Some(",
        "Step::Waiting(",
    ]
    .iter()
    .any(|place| literal.before.trim_end().ends_with(place));
    // `FieldSpec::text("username", "User Name")`: the second one.
    let label = ["FieldSpec::text(\"", "FieldSpec::secret(\""]
        .iter()
        .any(|field| {
            literal
                .before
                .rfind(field)
                .is_some_and(|at| literal.before[at..].ends_with(", "))
        });
    sentence || reason || place || label
}

/// A text as people may see it, with something in its gaps.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, gap)) = rest.split_once('{') {
        let Some((_, after)) = gap.split_once('}') else {
            break;
        };
        out += before;
        out += "Example";
        rest = after;
    }
    out + rest
}

/// A text with its gaps unnamed: `{code}`, `{}` and `{error:?}` are the same to it.
fn shape(text: &str) -> String {
    filled(text)
}

/// The strings in Rust source: escapes read, lines that go on joined, comments left out.
fn literals(source: &str) -> Vec<Literal> {
    let chars: Vec<char> = source.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match (at(i), at(i + 1)) {
            ('/', '/') => {
                while i < chars.len() && at(i) != '\n' {
                    i += 1;
                }
            }
            // A character, not a lifetime.
            ('\'', '\\') => {
                i += 3;
                while i < chars.len() && at(i) != '\'' {
                    i += 1;
                }
                i += 1;
            }
            ('\'', _) if at(i + 2) == '\'' => i += 3,
            ('r', '#' | '"') if !at(i.wrapping_sub(1)).is_alphanumeric() => {
                let hashes = (i + 1..chars.len()).take_while(|j| at(*j) == '#').count();
                i += 1 + hashes;
                if at(i) != '"' {
                    continue;
                }
                i += 1;
                while i < chars.len() && !(at(i) == '"' && (1..=hashes).all(|n| at(i + n) == '#')) {
                    i += 1;
                }
                i += 1 + hashes;
            }
            ('"', _) => {
                let start = i;
                let mut text = String::new();
                i += 1;
                while i < chars.len() && at(i) != '"' {
                    if at(i) != '\\' {
                        text.push(at(i));
                        i += 1;
                        continue;
                    }
                    i += 2;
                    match at(i - 1) {
                        '\n' => {
                            while at(i).is_whitespace() {
                                i += 1;
                            }
                        }
                        'n' => text.push('\n'),
                        'r' => text.push('\r'),
                        't' => text.push('\t'),
                        'u' => {
                            let digits: String = chars[i + 1..].iter().take_while(|c| **c != '}').collect();
                            i += digits.len() + 2;
                            text.extend(u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32));
                        }
                        other => text.push(other),
                    }
                }
                i += 1;
                let before: String = chars[..start].iter().collect();
                let mut lines = before.rsplit('\n');
                let own = lines.next().unwrap_or_default().trim_start();
                let above = match own.is_empty() {
                    true => lines.next().unwrap_or_default().trim(),
                    false => "",
                };
                found.push(Literal {
                    text,
                    line: before.matches('\n').count() + 1,
                    before: format!("{above}{own}"),
                });
            }
            _ => i += 1,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_source_says() {
        let source = r##"
            // "A comment."
            let quote = '"'; let escaped = '\''; let life: &'static str = "x";
            jf_plugin_sdk::debug!("Not for people.");
            FlowStep::failed("The code \"A\" \
                expired.")
            let user = FieldSpec::text("username", "User Name");
            let raw = r#"{"a": "B c."}"#;
            format!("Cannot reach {service}: {}", why);
            QrCode {
                hint: Some(
                    "Scan it \u{201c}now\u{201d}".into(),
                ),
            }
            kv::get("a key");
            format!("Content-Type: {content_type}\r\n");
        "##;
        let said: Vec<String> = literals(source)
            .into_iter()
            .filter(is_for_people)
            .map(|l| l.text)
            .collect();
        assert_eq!(
            said,
            [
                "The code \"A\" expired.",
                "User Name",
                "Cannot reach {service}: {}",
                "Scan it \u{201c}now\u{201d}"
            ]
        );
        assert_eq!(
            filled("Cannot reach {service}: {}"),
            "Cannot reach Example: Example"
        );
    }
}
