//! The settings schema profile: the subset of JSON Schema (draft 2020-12)
//! that the UI renders natively.
//!
//! A schema is one flat object of scalar properties:
//!
//! ```json
//! {
//!   "$schema": "https://json-schema.org/draft/2020-12/schema",
//!   "type": "object",
//!   "properties": {
//!     "server_url": { "type": "string", "format": "uri", "title": "Server address" },
//!     "max_bitrate": { "type": "integer", "minimum": 0, "maximum": 320, "default": 0 },
//!     "transcode": { "type": "boolean", "default": false },
//!     "quality": { "type": "string", "enum": ["low", "high"], "default": "high" }
//!   },
//!   "required": ["server_url"],
//!   "additionalProperties": false
//! }
//! ```
//!
//! * Top level: `$schema`, `$id`, `title`, `description`, `type` (must be
//!   `"object"`), `properties`, `required`, `additionalProperties` (must be
//!   `false`; it is implied).
//! * Properties (names: lowercase letters, digits and `_`, at most 32 of them,
//!   64 from profile 1.7):
//!   `type` (`string`, `integer`, `number`, `boolean`), `title`,
//!   `description`, `default`, `enum` (strings), `format` (`uri`: an absolute
//!   http or https URL, which the host completes when a person leaves the
//!   scheme out, [`tidy_address`]; `email`), `minLength`, `maxLength`,
//!   `minimum`, `maximum`.
//! * Any other keyword is an error, so a plugin cannot rely on validation the
//!   host does not do. Secrets do not belong in settings: they are stored in
//!   plain JSON; logins go through `auth` flows.
//!
//! # Profile 1.2
//!
//! Packages with `api_version = "1.2"` or later ([`Profile::V1_2`], ADR-0020)
//! may also use:
//!
//! * `"format": "color"`: a string `#RRGGBB`, shown as a colour well;
//! * `multipleOf` on a `number` or `integer` with both `minimum` and
//!   `maximum` (a slider; `multipleOf` is its step; any number with both
//!   bounds is a slider);
//! * `"type": "array"` with `"items": { "type": "string", "enum": [...] }`
//!   (or `oneOf`) and `"uniqueItems": true`: an ordered checklist whose value
//!   lists the shown items in order;
//! * `"oneOf": [{ "const": "stage", "title": "Stage" }, ...]` on a string (or
//!   in `items`): choices with titles, instead of `enum`;
//! * `"x-jf-group": "Lyrics"` on a property: consecutive properties with the
//!   same group are shown together under that heading.
//!
//! Older packages that use them are refused. Translations of the titles live
//! in the package (`crate::l10n`).
//!
//! # Profile 1.6
//!
//! Packages with `api_version = "1.6"` or later ([`Profile::V1_6`], ADR-0039)
//! may also use `"format": "font"` on a string: the interface font, shown as a
//! searchable picker of the property's choices (`oneOf` or `enum`, such as
//! System, Rounded, Serif and Monospaced) followed by the fonts installed on the
//! device. Its value is one of the choices or a font's family name (1–128
//! characters). An appearance plugin's font setting is read by the host itself
//! ([`SettingsSchema::font_family`]): a family name becomes the look's font.
//!
//! # Profile 1.7
//!
//! Packages with `api_version = "1.7"` or later ([`Profile::V1_7`], ADR-0052)
//! may also use `"format": "shortcut"` on a string: the shortcut key of one of
//! the app's commands, shown as key caps the person records a key in.
//! `"x-jf-command": "play_pause"` beside it says which
//! ([`crate::shortcuts::ShortcutCommand::id`]); a schema has each command at
//! most once. The value is empty for the platform's own key, `none` for no key,
//! or a key such as `Ctrl+Shift+K`, and is stored in that spelling. An
//! appearance plugin's shortcut settings are read by the host itself
//! ([`SettingsSchema::shortcuts`]). A schema may have 64 properties.
//!
//! # Profile 1.8
//!
//! Packages with `api_version = "1.8"` or later ([`Profile::V1_8`]) may also
//! use `"format": "speech-model"` or `"format": "text-model"` on a string with
//! a `default`: the on-device model the plugin works with, by its id (`base`,
//! `granite-107m-multilingual`). A schema has each at most once, and the
//! manifest declares the permission that goes with it (`speech`, `text`). No
//! settings form shows such a setting ([`SettingsSchema::form_text`]): the
//! app's list of on-device models is the choice, and the app stores it here.
//! Its value may be any id, as the models are the app's and change with it.

use serde_json::{Map, Value};

use crate::shortcuts::{Chosen, ChosenShortcuts, ShortcutCommand};

/// Longest string value unless `maxLength` says less.
const MAX_STRING: u64 = 2048;
/// Longest font family name a `format: font` setting takes.
pub const MAX_FONT_NAME: usize = 128;
/// Most properties in a schema, before profile 1.7 and from it on (Customize has a setting for
/// every command with a shortcut key).
const MAX_PROPERTIES: usize = 32;
const MAX_PROPERTIES_1_7: usize = 64;
/// Largest settings object, serialised.
const MAX_SETTINGS_BYTES: usize = 64 * 1024;

/// The keywords a package may use: the profile of its `api_version`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Profile {
    /// API 1.0 and 1.1: flat scalars, `enum`, `uri` and `email`.
    V1_1,
    /// API 1.2: also colours, slider steps, ordered checklists, `oneOf`
    /// choices with titles and groups (ADR-0020).
    V1_2,
    /// API 1.6: also `"format": "font"` (ADR-0039).
    V1_6,
    /// API 1.7: also `"format": "shortcut"` with `x-jf-command`, and more properties (ADR-0052).
    V1_7,
    /// API 1.8: also `"format": "speech-model"` and `"text-model"`, the on-device models.
    V1_8,
}

impl Profile {
    /// Everything the host knows: for reading the schema of an installed plugin again, which was
    /// checked against its own `api_version` when it was installed.
    pub const LATEST: Profile = Profile::V1_8;

    /// The profile of a package's `api_version`.
    pub fn for_api(api: crate::manifest::ApiVersion) -> Profile {
        if api.major > 1 || api.minor >= 8 {
            Profile::V1_8
        } else if api.minor >= 7 {
            Profile::V1_7
        } else if api.minor >= 6 {
            Profile::V1_6
        } else if api.minor >= 2 {
            Profile::V1_2
        } else {
            Profile::V1_1
        }
    }
}

/// A parsed, validated settings schema.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsSchema {
    raw: Value,
    /// The file as the package wrote it: `raw` with the properties in their order.
    text: String,
    /// What settings forms get, when it is not `text`: without the model settings.
    form: Option<String>,
    properties: Vec<Property>,
    required: Vec<String>,
}

/// A choice with its title (`oneOf` in profile 1.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The value stored.
    pub value: String,
    /// What the person sees; the value itself for `enum` choices.
    pub title: Option<String>,
}

/// One setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    /// Key in the settings object.
    pub name: String,
    /// Value type.
    pub kind: PropertyKind,
    /// String format, if any.
    pub format: Option<Format>,
    /// Allowed values (strings, and the items of an array).
    pub choices: Option<Vec<String>>,
    /// The titles of the choices, when the schema gives them (`oneOf`).
    pub choice_titles: Vec<Choice>,
    /// Value used when the person has not set one.
    pub default: Option<Value>,
    /// The heading it is shown under (`x-jf-group`, profile 1.2).
    pub group: Option<String>,
    /// A slider's step (`multipleOf`, profile 1.2).
    pub step: Option<f64>,
    /// The command whose key it is (`x-jf-command`, profile 1.7), for `"format": "shortcut"`.
    pub command: Option<ShortcutCommand>,
    min_length: Option<u64>,
    max_length: Option<u64>,
    minimum: Option<f64>,
    maximum: Option<f64>,
}

/// JSON type of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyKind {
    /// A string.
    String,
    /// A whole number.
    Integer,
    /// Any number.
    Number,
    /// `true` or `false`.
    Boolean,
    /// An ordered list of distinct choices (profile 1.2).
    Array,
}

/// String formats the host checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// An absolute `http` or `https` URL with a host.
    Uri,
    /// Something with an `@` between two non-empty parts.
    Email,
    /// `#RRGGBB` (profile 1.2).
    Color,
    /// The interface font: one of the choices, or a font's family name (profile 1.6).
    Font,
    /// A command's shortcut key: empty, `none` or a key (profile 1.7).
    Shortcut,
    /// The on-device speech model the plugin works with, by its id (profile 1.8).
    SpeechModel,
    /// The on-device text model the plugin works with, by its id (profile 1.8).
    TextModel,
}

impl Format {
    /// Chosen in the app's list of on-device models, never in a settings form.
    fn is_model(self) -> bool {
        matches!(self, Format::SpeechModel | Format::TextModel)
    }
}

impl SettingsSchema {
    /// The schema of a plugin without settings.
    pub fn empty() -> SettingsSchema {
        SettingsSchema {
            raw: Value::Object(Map::new()),
            text: "{}".to_owned(),
            form: None,
            properties: Vec::new(),
            required: Vec::new(),
        }
    }

    /// Parses a schema file in profile 1.1 (packages for API 1.0 and 1.1).
    pub fn parse(text: &str) -> Result<SettingsSchema, String> {
        SettingsSchema::parse_with(text, Profile::V1_1)
    }

    /// Parses a schema file in `profile`.
    pub fn parse_with(text: &str, profile: Profile) -> Result<SettingsSchema, String> {
        let raw: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
        let top = raw.as_object().ok_or("the schema must be a JSON object")?;
        for key in top.keys() {
            if !matches!(
                key.as_str(),
                "$schema"
                    | "$id"
                    | "title"
                    | "description"
                    | "type"
                    | "properties"
                    | "required"
                    | "additionalProperties"
            ) {
                return Err(format!("unsupported keyword {key:?} at the top level"));
            }
        }
        if top.get("type").and_then(Value::as_str) != Some("object") {
            return Err("the top-level type must be \"object\"".into());
        }
        if let Some(extra) = top.get("additionalProperties")
            && extra != &Value::Bool(false)
        {
            return Err("additionalProperties may only be false".into());
        }
        for key in ["title", "description", "$schema", "$id"] {
            if let Some(value) = top.get(key)
                && !value.is_string()
            {
                return Err(format!("{key} must be a string"));
            }
        }

        let mut properties = Vec::new();
        if let Some(props) = top.get("properties") {
            let props = props.as_object().ok_or("properties must be an object")?;
            let most = if profile >= Profile::V1_7 {
                MAX_PROPERTIES_1_7
            } else {
                MAX_PROPERTIES
            };
            if props.len() > most {
                return Err(format!("at most {most} properties"));
            }
            for (name, schema) in props {
                let property = parse_property(name, schema, profile)?;
                if let Some(format) = property.format.filter(|f| f.is_model())
                    && let Some(first) = properties.iter().find(|p: &&Property| p.format == Some(format))
                {
                    return Err(format!("{name} and {} choose the same kind of model", first.name));
                }
                if let Some(command) = property.command
                    && let Some(first) = properties.iter().find(|p: &&Property| p.command == Some(command))
                {
                    return Err(format!(
                        "{name} and {} set the same command {:?}",
                        first.name,
                        command.id()
                    ));
                }
                properties.push(property);
            }
        }

        let mut required = Vec::new();
        if let Some(list) = top.get("required") {
            let list = list.as_array().ok_or("required must be an array")?;
            for entry in list {
                let name = entry.as_str().ok_or("required must list property names")?;
                if !properties.iter().any(|p| p.name == name) {
                    return Err(format!("required names unknown property {name:?}"));
                }
                if !required.iter().any(|r| r == name) {
                    required.push(name.to_string());
                }
            }
        }

        let models: Vec<&str> = properties
            .iter()
            .filter(|p| p.format.is_some_and(Format::is_model))
            .map(|p| p.name.as_str())
            .collect();
        let form = (!models.is_empty()).then(|| crate::l10n::without_settings(text, &models));
        Ok(SettingsSchema {
            raw,
            text: text.to_owned(),
            form,
            properties,
            required,
        })
    }

    /// The schema as JSON. Its maps are sorted by key; settings forms use [`Self::text`].
    pub fn json(&self) -> &Value {
        &self.raw
    }

    /// The schema as the package wrote it (checked by [`Self::parse`]): the same JSON as
    /// [`Self::json`], with the properties in the order the plugin lists them.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The schema for settings forms: [`Self::text`] without the settings that choose an
    /// on-device model (profile 1.8), which the app's list of models shows instead.
    pub fn form_text(&self) -> &str {
        self.form.as_deref().unwrap_or(&self.text)
    }

    /// The setting that chooses the on-device model of this kind ([`Format::SpeechModel`] or
    /// [`Format::TextModel`]), if the plugin has one.
    pub fn model_setting(&self, kind: Format) -> Option<&Property> {
        self.properties.iter().find(|p| p.format == Some(kind))
    }

    /// The properties.
    pub fn properties(&self) -> &[Property] {
        &self.properties
    }

    /// A property by name.
    pub fn property(&self, name: &str) -> Option<&Property> {
        self.properties.iter().find(|p| p.name == name)
    }

    /// An object with every default filled in.
    pub fn defaults(&self) -> Value {
        let mut out = Map::new();
        for p in &self.properties {
            if let Some(default) = &p.default {
                out.insert(p.name.clone(), default.clone());
            }
        }
        Value::Object(out)
    }

    /// The font family the first `"format": "font"` setting names in `settings`: its value when
    /// that is not one of the property's choices (a preset such as `system` or `serif`, which
    /// the plugin's look gives as its typeface) but a font's name, trimmed, 1–128 characters
    /// without control characters. `None` without such a setting or value.
    pub fn font_family(&self, settings: &Value) -> Option<String> {
        let property = self.properties.iter().find(|p| p.format == Some(Format::Font))?;
        let value = settings
            .get(&property.name)
            .or(property.default.as_ref())?
            .as_str()?;
        if property
            .choices
            .as_ref()
            .is_some_and(|c| c.iter().any(|c| c == value))
        {
            return None;
        }
        font_name(value).map(str::to_owned)
    }

    /// The settings with `"format": "shortcut"` and the commands they set.
    pub fn shortcut_settings(&self) -> impl Iterator<Item = (&str, ShortcutCommand)> {
        self.properties
            .iter()
            .filter_map(|p| Some((p.name.as_str(), p.command?)))
    }

    /// The shortcut keys chosen in `settings`: what each `"format": "shortcut"` setting holds, or
    /// its default. A value that is no key counts as none chosen.
    pub fn shortcuts(&self, settings: &Value) -> ChosenShortcuts {
        let mut chosen = ChosenShortcuts::default();
        for property in &self.properties {
            let (Some(command), Some(value)) = (
                property.command,
                settings.get(&property.name).or(property.default.as_ref()),
            ) else {
                continue;
            };
            let choice = value.as_str().and_then(|text| text.parse().ok());
            chosen.set(command, choice.unwrap_or_default());
        }
        chosen
    }

    /// Stored settings made to fit this schema (after a plugin update):
    /// values that still validate are kept, others fall back to their
    /// defaults, unknown keys are dropped; `required` is not enforced.
    pub fn fit(&self, stored: &Value) -> Value {
        let mut out = Map::new();
        for p in &self.properties {
            match stored.get(&p.name) {
                Some(value) if p.check(value).is_ok() => {
                    out.insert(p.name.clone(), p.stored(value));
                }
                _ => {
                    if let Some(default) = &p.default {
                        out.insert(p.name.clone(), default.clone());
                    }
                }
            }
        }
        Value::Object(out)
    }

    /// Checks settings the person entered and returns them with defaults
    /// filled in for missing properties.
    pub fn validate(&self, values: &Value) -> Result<Value, String> {
        let object = values.as_object().ok_or("settings must be a JSON object")?;
        let size = serde_json::to_vec(values).map(|v| v.len()).unwrap_or(usize::MAX);
        if size > MAX_SETTINGS_BYTES {
            return Err("settings are larger than 64 KiB".into());
        }
        for key in object.keys() {
            if self.property(key).is_none() {
                return Err(format!("unknown setting {key:?}"));
            }
        }
        let mut out = Map::new();
        for p in &self.properties {
            match object.get(&p.name) {
                Some(value) => {
                    p.check(value)?;
                    out.insert(p.name.clone(), p.stored(value));
                }
                None => {
                    if self.required.contains(&p.name) {
                        return Err(format!("{} is required", p.name));
                    }
                    if let Some(default) = &p.default {
                        out.insert(p.name.clone(), default.clone());
                    }
                }
            }
        }
        Ok(Value::Object(out))
    }
}

impl Property {
    /// `value`, already checked, as it is stored: an address as it is meant ([`tidy_address`]), a
    /// shortcut key in the one spelling it has.
    fn stored(&self, value: &Value) -> Value {
        match (self.format, value.as_str()) {
            (Some(Format::Uri), Some(text)) => Value::String(tidy_address(text)),
            (Some(Format::Shortcut), Some(text)) => match text.parse::<Chosen>() {
                Ok(chosen) => Value::String(chosen.to_string()),
                Err(_) => value.clone(),
            },
            _ => value.clone(),
        }
    }

    fn check(&self, value: &Value) -> Result<(), String> {
        let name = &self.name;
        match self.kind {
            PropertyKind::Boolean => {
                value.as_bool().ok_or(format!("{name} must be true or false"))?;
            }
            PropertyKind::Integer => {
                let n = value.as_i64().ok_or(format!("{name} must be a whole number"))? as f64;
                self.check_range(n)?;
            }
            PropertyKind::Number => {
                let n = value.as_f64().ok_or(format!("{name} must be a number"))?;
                self.check_range(n)?;
            }
            PropertyKind::Array => {
                let list = value.as_array().ok_or(format!("{name} must be a list"))?;
                let choices = self.choices.as_deref().unwrap_or_default();
                let mut seen: Vec<&str> = Vec::new();
                for entry in list {
                    let entry = entry.as_str().ok_or(format!("{name} must list text"))?;
                    if !choices.iter().any(|c| c == entry) {
                        return Err(format!("{name} cannot list {entry:?}"));
                    }
                    if seen.contains(&entry) {
                        return Err(format!("{name} lists {entry:?} twice"));
                    }
                    seen.push(entry);
                }
            }
            PropertyKind::String => {
                let s = value.as_str().ok_or(format!("{name} must be text"))?;
                let len = s.chars().count() as u64;
                if len > self.max_length.unwrap_or(MAX_STRING) {
                    return Err(format!("{name} is too long"));
                }
                if len < self.min_length.unwrap_or(0) {
                    return Err(format!("{name} is too short"));
                }
                if s.chars().any(char::is_control) {
                    return Err(format!("{name} contains control characters"));
                }
                if self.format == Some(Format::Font) {
                    let chosen = self.choices.as_ref().is_some_and(|c| c.iter().any(|c| c == s));
                    if !chosen && font_name(s).is_none() {
                        return Err(format!(
                            "{name} must be one of its choices or a font's name (1–{MAX_FONT_NAME} characters)"
                        ));
                    }
                } else if let Some(choices) = &self.choices
                    && !choices.iter().any(|c| c == s)
                {
                    return Err(format!("{name} must be one of {}", choices.join(", ")));
                }
                match self.format {
                    Some(Format::Uri) if !tidy_address(s).is_empty() => {
                        check_uri(&tidy_address(s)).map_err(|e| format!("{name}: {e}"))?;
                    }
                    Some(Format::Email) if !s.is_empty() => {
                        let ok = s
                            .split_once('@')
                            .is_some_and(|(user, domain)| !user.is_empty() && domain.contains('.'));
                        if !ok {
                            return Err(format!("{name} must be an e-mail address"));
                        }
                    }
                    Some(Format::Color) if !is_color(s) => {
                        return Err(format!("{name} must be a colour like #RRGGBB"));
                    }
                    Some(Format::Shortcut) => {
                        s.parse::<Chosen>().map_err(|e| {
                            format!("{name} must be a key like Ctrl+Shift+K, none or nothing: {e}")
                        })?;
                    }
                    Some(Format::SpeechModel | Format::TextModel) if !is_model_id(s) => {
                        return Err(format!("{name} must be a model's id, like base"));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn check_range(&self, n: f64) -> Result<(), String> {
        if !n.is_finite() {
            return Err(format!("{} must be finite", self.name));
        }
        if let Some(min) = self.minimum
            && n < min
        {
            return Err(format!("{} must be at least {min}", self.name));
        }
        if let Some(max) = self.maximum
            && n > max
        {
            return Err(format!("{} must be at most {max}", self.name));
        }
        if let Some(step) = self.step {
            let steps = n / step;
            if (steps - steps.round()).abs() > 1e-9 * steps.abs().max(1.0) {
                return Err(format!("{} must be a multiple of {step}", self.name));
            }
        }
        Ok(())
    }

    /// The smallest value, for numbers.
    pub fn minimum(&self) -> Option<f64> {
        self.minimum
    }

    /// The largest value, for numbers.
    pub fn maximum(&self) -> Option<f64> {
        self.maximum
    }

    /// Whether the apps show it as a slider (a number with both bounds).
    pub fn is_slider(&self) -> bool {
        self.minimum.is_some() && self.maximum.is_some()
    }
}

/// A font's family name as a `format: font` setting may hold it: trimmed, 1–128 characters,
/// no control characters.
pub fn font_name(text: &str) -> Option<&str> {
    let name = text.trim();
    let count = name.chars().count();
    ((1..=MAX_FONT_NAME).contains(&count) && !name.chars().any(char::is_control)).then_some(name)
}

/// `#RRGGBB`.
pub fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// An on-device model's id as a setting may hold it: 1–64 lowercase letters, digits, `.`, `_` and
/// `-`.
pub fn is_model_id(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

/// An address as people type it, as it is meant: full-width characters, as a Chinese or Japanese
/// keyboard writes them, and no `http://` or `https://` in front. Without one it is http on this device
/// and the local network, where servers seldom have a certificate, and https elsewhere: a password
/// never goes over the internet in the open because a few letters were left out.
pub fn tidy_address(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| match c {
            '\u{3000}' => ' ',
            '。' | '｡' => '.',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
            other => other,
        })
        .collect();
    let text = text.trim();
    if text.is_empty() || text.contains("://") || text.starts_with('/') {
        return text.to_owned();
    }
    let at_home = url::Url::parse(&format!("http://{text}")).is_ok_and(|url| is_at_home(&url));
    format!("{}://{text}", if at_home { "http" } else { "https" })
}

/// Whether `url` names this device or, by its address or its name alone, one on the local network.
fn is_at_home(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        Some(url::Host::Ipv6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.');
            let zone = name.rsplit('.').next().unwrap_or_default();
            // `nas`, `nas.local`, `nas.lan`, `nas.home.arpa`.
            !name.contains('.')
                || matches!(zone, "local" | "lan" | "home" | "internal" | "localhost")
                || name.ends_with(".home.arpa")
        }
        None => false,
    }
}

/// A `format: uri` value: an absolute http(s) URL with a host and no user
/// information.
pub(crate) fn check_uri(text: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(text).map_err(|e| format!("not a URL ({e})"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https URLs are allowed".into());
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err("the URL has no host".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the URL must not contain a user name or password".into());
    }
    Ok(url)
}

fn parse_property(name: &str, schema: &Value, profile: Profile) -> Result<Property, String> {
    if !crate::manifest::valid_setting_key(name) {
        return Err(format!(
            "property name {name:?} must be lowercase letters, digits and '_', starting with a letter"
        ));
    }
    let object = schema
        .as_object()
        .ok_or(format!("property {name:?} must be an object"))?;
    let v12 = profile >= Profile::V1_2;
    let v17 = profile >= Profile::V1_7;
    let v18 = profile >= Profile::V1_8;
    for key in object.keys() {
        let known = matches!(
            key.as_str(),
            "type"
                | "title"
                | "description"
                | "default"
                | "enum"
                | "format"
                | "minLength"
                | "maxLength"
                | "minimum"
                | "maximum"
        ) || (v12
            && matches!(
                key.as_str(),
                "multipleOf" | "items" | "uniqueItems" | "oneOf" | "x-jf-group"
            ))
            || (v17 && key == "x-jf-command");
        if !known {
            let later = match key.as_str() {
                "multipleOf" | "items" | "uniqueItems" | "oneOf" | "x-jf-group" => Some("1.2"),
                "x-jf-command" => Some("1.7"),
                _ => None,
            };
            return Err(match later {
                Some(api) => {
                    format!(
                        "{key:?} in property {name:?} needs api_version {api} (settings schema profile {api})"
                    )
                }
                None => format!("unsupported keyword {key:?} in property {name:?}"),
            });
        }
    }
    for key in ["title", "description", "x-jf-group"] {
        if let Some(v) = object.get(key)
            && !v.is_string()
        {
            return Err(format!("{name}.{key} must be a string"));
        }
    }
    let group = match object.get("x-jf-group").and_then(Value::as_str) {
        Some(g) if g.trim().is_empty() || g.len() > 64 || g.chars().any(char::is_control) => {
            return Err(format!("{name}.x-jf-group must be 1–64 bytes of text"));
        }
        Some(g) => Some(g.to_owned()),
        None => None,
    };
    let kind = match object.get("type").and_then(Value::as_str) {
        Some("string") => PropertyKind::String,
        Some("integer") => PropertyKind::Integer,
        Some("number") => PropertyKind::Number,
        Some("boolean") => PropertyKind::Boolean,
        Some("array") if v12 => PropertyKind::Array,
        Some("array") => {
            return Err(format!(
                "property {name:?}: lists need api_version 1.2 (settings schema profile 1.2)"
            ));
        }
        _ => {
            return Err(format!(
                "property {name:?} needs a type: string, integer, number or boolean"
            ));
        }
    };
    let is_string = kind == PropertyKind::String;
    let is_number = matches!(kind, PropertyKind::Integer | PropertyKind::Number);
    let uint = |key: &str| -> Result<Option<u64>, String> {
        match object.get(key) {
            None => Ok(None),
            Some(_) if !is_string => Err(format!("{name}.{key} only applies to strings")),
            Some(v) => v
                .as_u64()
                .map(Some)
                .ok_or(format!("{name}.{key} must be a whole number")),
        }
    };
    let bound = |key: &str| -> Result<Option<f64>, String> {
        match object.get(key) {
            None => Ok(None),
            Some(_) if !is_number => Err(format!("{name}.{key} only applies to numbers")),
            Some(v) => v
                .as_f64()
                .filter(|n| n.is_finite())
                .map(Some)
                .ok_or(format!("{name}.{key} must be a number")),
        }
    };
    let format = match object.get("format") {
        None => None,
        Some(_) if !is_string => return Err(format!("{name}.format only applies to strings")),
        Some(Value::String(f)) if f == "uri" => Some(Format::Uri),
        Some(Value::String(f)) if f == "email" => Some(Format::Email),
        Some(Value::String(f)) if f == "color" && v12 => Some(Format::Color),
        Some(Value::String(f)) if f == "color" => {
            return Err(format!(
                "{name}.format color needs api_version 1.2 (settings schema profile 1.2)"
            ));
        }
        Some(Value::String(f)) if f == "font" && profile >= Profile::V1_6 => Some(Format::Font),
        Some(Value::String(f)) if f == "font" => {
            return Err(format!(
                "{name}.format font needs api_version 1.6 (settings schema profile 1.6)"
            ));
        }
        Some(Value::String(f)) if f == "shortcut" && v17 => Some(Format::Shortcut),
        Some(Value::String(f)) if f == "shortcut" => {
            return Err(format!(
                "{name}.format shortcut needs api_version 1.7 (settings schema profile 1.7)"
            ));
        }
        Some(Value::String(f)) if f == "speech-model" && v18 => Some(Format::SpeechModel),
        Some(Value::String(f)) if f == "text-model" && v18 => Some(Format::TextModel),
        Some(Value::String(f)) if f == "speech-model" || f == "text-model" => {
            return Err(format!(
                "{name}.format {f} needs api_version 1.8 (settings schema profile 1.8)"
            ));
        }
        Some(other) => return Err(format!("{name}.format {other} is not supported (uri, email)")),
    };
    if format.is_some_and(Format::is_model) {
        if let Some(key) = ["enum", "oneOf", "minLength", "maxLength"]
            .into_iter()
            .find(|key| object.contains_key(*key))
        {
            return Err(format!("{name}: {key} does not apply to a model"));
        }
        if !object.contains_key("default") {
            return Err(format!("{name}: a model needs a default, a model's id"));
        }
    }
    let command = match (format == Some(Format::Shortcut), object.get("x-jf-command")) {
        (false, None) => None,
        (false, Some(_)) => {
            return Err(format!(
                "{name}.x-jf-command only applies to \"format\": \"shortcut\""
            ));
        }
        (true, id) => {
            if let Some(key) = ["enum", "oneOf", "minLength", "maxLength"]
                .into_iter()
                .find(|key| object.contains_key(*key))
            {
                return Err(format!("{name}: {key} does not apply to a shortcut"));
            }
            let id = id.and_then(Value::as_str).ok_or(format!(
                "{name}: a shortcut needs x-jf-command, the command it sets"
            ))?;
            Some(ShortcutCommand::from_id(id).ok_or(format!(
                "{name}.x-jf-command {id:?} is not a command with a shortcut key"
            ))?)
        }
    };
    let (choices, choice_titles) = match kind {
        PropertyKind::Array => {
            if object.get("uniqueItems") != Some(&Value::Bool(true)) {
                return Err(format!("{name}: a list needs \"uniqueItems\": true"));
            }
            let items = object
                .get("items")
                .and_then(Value::as_object)
                .ok_or(format!("{name}.items must be an object"))?;
            for key in items.keys() {
                if !matches!(key.as_str(), "type" | "enum" | "oneOf") {
                    return Err(format!("unsupported keyword {key:?} in {name}.items"));
                }
            }
            if items.get("type").and_then(Value::as_str) != Some("string") {
                return Err(format!("{name}.items must be strings"));
            }
            let (choices, titles) = choices_of(name, items.get("enum"), items.get("oneOf"))?;
            (
                Some(choices.ok_or(format!("{name}.items needs enum or oneOf"))?),
                titles,
            )
        }
        _ => {
            if object.contains_key("items") || object.contains_key("uniqueItems") {
                return Err(format!("{name}: items and uniqueItems only apply to lists"));
            }
            if !is_string && (object.contains_key("enum") || object.contains_key("oneOf")) {
                return Err(format!("{name}: enum and oneOf only apply to strings"));
            }
            choices_of(name, object.get("enum"), object.get("oneOf"))?
        }
    };
    let step = match object.get("multipleOf") {
        None => None,
        Some(_) if !is_number => return Err(format!("{name}.multipleOf only applies to numbers")),
        Some(v) => Some(
            v.as_f64()
                .filter(|n| n.is_finite() && *n > 0.0)
                .ok_or(format!("{name}.multipleOf must be a positive number"))?,
        ),
    };
    let property = Property {
        name: name.to_string(),
        kind,
        format,
        choices,
        choice_titles,
        default: object.get("default").cloned(),
        group,
        step,
        command,
        min_length: uint("minLength")?,
        max_length: uint("maxLength")?,
        minimum: bound("minimum")?,
        maximum: bound("maximum")?,
    };
    if property.step.is_some() && !property.is_slider() {
        return Err(format!("{name}.multipleOf needs both minimum and maximum"));
    }
    if let (Some(min), Some(max)) = (property.minimum, property.maximum)
        && min > max
    {
        return Err(format!("{name}.minimum is larger than its maximum"));
    }
    if let Some(default) = &property.default {
        property
            .check(default)
            .map_err(|e| format!("default of {name}: {e}"))?;
    }
    Ok(property)
}

/// The choices of `enum` or `oneOf` (`[{ "const": …, "title": … }]`), and
/// their titles.
fn choices_of(
    name: &str,
    enumeration: Option<&Value>,
    one_of: Option<&Value>,
) -> Result<(Option<Vec<String>>, Vec<Choice>), String> {
    match (enumeration, one_of) {
        (None, None) => Ok((None, Vec::new())),
        (Some(_), Some(_)) => Err(format!("{name}: use enum or oneOf, not both")),
        (Some(Value::Array(values)), None) if !values.is_empty() => {
            let choices = values
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .ok_or(format!("{name}.enum must list strings"))?;
            check_distinct(name, &choices)?;
            Ok((Some(choices), Vec::new()))
        }
        (Some(_), None) => Err(format!("{name}.enum must be a non-empty array")),
        (None, Some(Value::Array(entries))) if !entries.is_empty() && entries.len() <= 64 => {
            let mut titles = Vec::new();
            for entry in entries {
                let object = entry
                    .as_object()
                    .ok_or(format!("{name}.oneOf must list objects"))?;
                if object.keys().any(|k| !matches!(k.as_str(), "const" | "title")) {
                    return Err(format!("{name}.oneOf entries hold only const and title"));
                }
                let value = object
                    .get("const")
                    .and_then(Value::as_str)
                    .ok_or(format!("{name}.oneOf entries need a string const"))?;
                let title = object
                    .get("title")
                    .and_then(Value::as_str)
                    .ok_or(format!("{name}.oneOf entries need a title"))?;
                titles.push(Choice {
                    value: value.to_owned(),
                    title: Some(title.to_owned()),
                });
            }
            let choices: Vec<String> = titles.iter().map(|c| c.value.clone()).collect();
            check_distinct(name, &choices)?;
            Ok((Some(choices), titles))
        }
        (None, Some(_)) => Err(format!("{name}.oneOf must list 1–64 choices")),
    }
}

fn check_distinct(name: &str, choices: &[String]) -> Result<(), String> {
    for (i, choice) in choices.iter().enumerate() {
        if choices[..i].contains(choice) {
            return Err(format!("{name} lists the choice {choice:?} twice"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCHEMA: &str = r#"{
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "title": "Server",
        "properties": {
            "server_url": { "type": "string", "format": "uri", "title": "Server address" },
            "max_bitrate": { "type": "integer", "minimum": 0, "maximum": 320, "default": 0 },
            "transcode": { "type": "boolean", "default": false },
            "quality": { "type": "string", "enum": ["low", "high"], "default": "high" },
            "volume": { "type": "number", "minimum": 0.0, "maximum": 1.0 }
        },
        "required": ["server_url"],
        "additionalProperties": false
    }"#;

    /// A Customize-like typeface: four presets, or any installed font (profile 1.6, ADR-0039).
    const FONT: &str = r#"{
        "type": "object",
        "properties": {
            "typeface": {
                "type": "string",
                "format": "font",
                "oneOf": [
                    { "const": "system", "title": "System" },
                    { "const": "rounded", "title": "Rounded" },
                    { "const": "serif", "title": "Serif" },
                    { "const": "mono", "title": "Monospaced" }
                ],
                "default": "system"
            }
        }
    }"#;

    #[test]
    fn a_font_setting_takes_a_preset_or_a_family() {
        let schema = SettingsSchema::parse_with(FONT, Profile::V1_6).unwrap();
        let typeface = schema.property("typeface").unwrap();
        assert_eq!(typeface.format, Some(Format::Font));
        assert_eq!(typeface.choice_titles.len(), 4);
        for value in [
            "serif",
            "Inter",
            "Noto Sans CJK JP",
            "  Avenir Next  ",
            "源ノ角ゴシック",
        ] {
            assert!(schema.validate(&json!({ "typeface": value })).is_ok(), "{value}");
        }
        for value in [
            json!(""),
            json!("   "),
            json!("a\u{7}b"),
            json!("x".repeat(129)),
            json!(3),
        ] {
            assert!(schema.validate(&json!({ "typeface": value })).is_err(), "{value}");
        }
        // A preset is the plugin's typeface; only a family name is the host's to read.
        assert_eq!(schema.font_family(&json!({ "typeface": "rounded" })), None);
        assert_eq!(schema.font_family(&json!({})), None, "the default is a preset");
        assert_eq!(
            schema
                .font_family(&json!({ "typeface": "  Avenir Next " }))
                .as_deref(),
            Some("Avenir Next")
        );
        assert_eq!(schema.font_family(&json!({ "typeface": 7 })), None);
        // Stored settings keep a family across an update, and lose a broken one.
        assert_eq!(schema.fit(&json!({ "typeface": "Inter" }))["typeface"], "Inter");
        assert_eq!(schema.fit(&json!({ "typeface": "" }))["typeface"], "system");
        // Without a font setting there is no family.
        let plain = SettingsSchema::parse(SCHEMA).unwrap();
        assert_eq!(plain.font_family(&json!({ "quality": "Inter" })), None);
    }

    #[test]
    fn the_font_format_needs_api_1_6() {
        let err = SettingsSchema::parse_with(FONT, Profile::V1_2).unwrap_err();
        assert!(err.contains("format font needs api_version 1.6"), "{err}");
        let api = |minor| crate::manifest::ApiVersion { major: 1, minor };
        assert_eq!(Profile::for_api(api(5)), Profile::V1_2);
        assert_eq!(Profile::for_api(api(6)), Profile::V1_6);
        assert_eq!(Profile::for_api(api(1)), Profile::V1_1);
        // Everything profile 1.2 allows is still allowed.
        let groups = FONT.replace(
            "\"default\": \"system\"",
            "\"default\": \"system\", \"x-jf-group\": \"Look\"",
        );
        assert!(SettingsSchema::parse_with(&groups, Profile::V1_6).is_ok());
        assert!(font_name(&"字".repeat(128)).is_some());
        assert!(font_name(&"字".repeat(129)).is_none());
    }

    /// Two shortcut keys, as Customize has one for every command (profile 1.7, ADR-0052).
    const SHORTCUTS: &str = r#"{
        "type": "object",
        "properties": {
            "corners": { "type": "integer", "default": 1 },
            "shuffle_key": {
                "type": "string",
                "format": "shortcut",
                "x-jf-command": "shuffle",
                "title": "Shuffle",
                "default": "",
                "x-jf-group": "Shortcut Keys"
            },
            "back_key": { "type": "string", "format": "shortcut", "x-jf-command": "back", "default": "alt+left" }
        }
    }"#;

    #[test]
    fn a_shortcut_setting_takes_a_key_none_or_nothing() {
        let schema = SettingsSchema::parse_with(SHORTCUTS, Profile::V1_7).unwrap();
        let shuffle = schema.property("shuffle_key").unwrap();
        assert_eq!(shuffle.format, Some(Format::Shortcut));
        assert_eq!(shuffle.command, Some(ShortcutCommand::Shuffle));
        assert_eq!(schema.property("corners").unwrap().command, None);
        let settings: Vec<_> = schema.shortcut_settings().collect();
        assert_eq!(
            settings,
            [
                ("back_key", ShortcutCommand::Back),
                ("shuffle_key", ShortcutCommand::Shuffle)
            ]
        );
        // Whatever way it is written, one spelling is stored.
        for (value, stored) in [
            ("", ""),
            ("  ", ""),
            ("None", "none"),
            ("shift+ctrl+k", "Ctrl+Shift+K"),
            ("⌘+option+m", "Cmd+Alt+M"),
            ("Ctrl+W", "Ctrl+W"),
        ] {
            let values = json!({ "shuffle_key": value });
            assert_eq!(
                schema.validate(&values).unwrap()["shuffle_key"],
                stored,
                "{value}"
            );
            assert_eq!(schema.fit(&values)["shuffle_key"], stored, "{value}");
        }
        for value in [
            json!("Ctrl"),
            json!("Ctrl+Ctrl+K"),
            json!("Hold K"),
            json!("x".repeat(65)),
            json!(3),
            json!(null),
        ] {
            let err = schema.validate(&json!({ "shuffle_key": value })).unwrap_err();
            assert!(err.starts_with("shuffle_key must be"), "{err}");
            // A broken one falls back to the default after an update.
            assert_eq!(schema.fit(&json!({ "shuffle_key": value }))["shuffle_key"], "");
        }
    }

    #[test]
    fn the_host_reads_the_chosen_shortcuts() {
        let schema = SettingsSchema::parse_with(SHORTCUTS, Profile::V1_7).unwrap();
        let read = |settings: Value| {
            let chosen = schema.shortcuts(&settings);
            [
                ShortcutCommand::Shuffle,
                ShortcutCommand::Back,
                ShortcutCommand::Next,
            ]
            .map(|command| chosen.get(command).to_string())
        };
        // The schema's default counts while nothing is stored.
        assert_eq!(read(json!({})), ["", "Alt+Left", ""]);
        assert_eq!(
            read(json!({ "shuffle_key": "ctrl+k", "back_key": "" })),
            ["Ctrl+K", "", ""]
        );
        assert_eq!(
            read(json!({ "shuffle_key": "none", "back_key": "broken+" })),
            ["none", "", ""]
        );
        assert_eq!(read(json!({ "shuffle_key": 7 })), ["", "Alt+Left", ""]);
        assert!(schema.shortcuts(&json!({ "back_key": "" })).is_empty());
        // Without shortcut settings there are none.
        let plain = SettingsSchema::parse(SCHEMA).unwrap();
        assert!(plain.shortcuts(&json!({ "quality": "Ctrl+K" })).is_empty());
        assert_eq!(plain.shortcut_settings().count(), 0);
    }

    #[test]
    fn the_shortcut_format_needs_api_1_7() {
        let err = SettingsSchema::parse_with(SHORTCUTS, Profile::V1_6).unwrap_err();
        assert!(err.contains("needs api_version 1.7"), "{err}");
        let err = SettingsSchema::parse_with(
            r#"{"type": "object", "properties": {"a": {"type": "string", "format": "shortcut"}}}"#,
            Profile::V1_6,
        )
        .unwrap_err();
        assert!(err.contains("format shortcut needs api_version 1.7"), "{err}");
        let api = |minor| crate::manifest::ApiVersion { major: 1, minor };
        assert_eq!(Profile::for_api(api(6)), Profile::V1_6);
        assert_eq!(Profile::for_api(api(7)), Profile::V1_7);
        assert_eq!(
            Profile::for_api(api(crate::API_MINOR)),
            Profile::LATEST,
            "a new profile is the host's too"
        );
        // Everything profile 1.6 allows is still allowed.
        assert!(SettingsSchema::parse_with(FONT, Profile::V1_7).is_ok());
    }

    #[test]
    fn a_shortcut_setting_names_one_command_of_its_own() {
        for (property, reason) in [
            (
                r#"{"type": "string", "format": "shortcut"}"#,
                "needs x-jf-command",
            ),
            (
                r#"{"type": "string", "format": "shortcut", "x-jf-command": 3}"#,
                "needs x-jf-command",
            ),
            (
                r#"{"type": "string", "format": "shortcut", "x-jf-command": "quit"}"#,
                "is not a command",
            ),
            (r#"{"type": "string", "x-jf-command": "stop"}"#, "only applies to"),
            (
                r#"{"type": "boolean", "format": "shortcut", "x-jf-command": "stop"}"#,
                "only applies to strings",
            ),
            (
                r#"{"type": "string", "format": "shortcut", "x-jf-command": "stop", "enum": ["Space"]}"#,
                "enum does not apply",
            ),
            (
                r#"{"type": "string", "format": "shortcut", "x-jf-command": "stop", "maxLength": 9}"#,
                "maxLength does not apply",
            ),
            (
                r#"{"type": "string", "format": "shortcut", "x-jf-command": "stop", "default": "S+S"}"#,
                "default of a",
            ),
            (
                r#"{"type": "string", "format": "shortcut", "x-jf-command": "next"}"#,
                "same command \"next\"",
            ),
        ] {
            let text = format!(
                r#"{{"type": "object", "properties": {{
                    "first": {{"type": "string", "format": "shortcut", "x-jf-command": "next"}},
                    "a": {property}}}}}"#
            );
            let err = SettingsSchema::parse_with(&text, Profile::V1_7).unwrap_err();
            assert!(err.contains(reason), "{property}: {err}");
        }
    }

    #[test]
    fn a_schema_has_room_for_every_command_from_1_7() {
        let schema = |count: usize| {
            let properties: Vec<String> = (0..count)
                .map(|i| format!(r#""p{i}": {{"type": "boolean"}}"#))
                .collect();
            format!(
                r#"{{"type": "object", "properties": {{{}}}}}"#,
                properties.join(", ")
            )
        };
        assert!(SettingsSchema::parse_with(&schema(32), Profile::V1_6).is_ok());
        let err = SettingsSchema::parse_with(&schema(33), Profile::V1_6).unwrap_err();
        assert_eq!(err, "at most 32 properties");
        assert!(SettingsSchema::parse_with(&schema(64), Profile::V1_7).is_ok());
        let err = SettingsSchema::parse_with(&schema(65), Profile::V1_7).unwrap_err();
        assert_eq!(err, "at most 64 properties");
    }

    /// An extension that works with a speech model and a text model of the app's (profile 1.8).
    const MODELS: &str = r#"{
        "type": "object",
        "properties": {
            "mode": { "type": "string", "enum": ["on-device", "online"], "default": "on-device" },
            "model": {
                "type": "string",
                "format": "speech-model",
                "title": "Model",
                "default": "base",
                "x-jf-group": "On This Device"
            },
            "reader": { "type": "string", "format": "text-model", "default": "granite-107m-multilingual" },
            "automatic": { "type": "boolean", "default": false }
        },
        "required": ["model", "mode"]
    }"#;

    #[test]
    fn a_model_setting_is_the_apps_to_choose() {
        let schema = SettingsSchema::parse_with(MODELS, Profile::V1_8).unwrap();
        let name = |kind| schema.model_setting(kind).map(|p| p.name.as_str());
        assert_eq!(name(Format::SpeechModel), Some("model"));
        assert_eq!(name(Format::TextModel), Some("reader"));
        assert_eq!(
            schema.defaults(),
            json!({ "mode": "on-device", "model": "base", "reader": "granite-107m-multilingual", "automatic": false })
        );
        // Any id of a model, as the models are the app's: one that it offers no more, or later.
        for id in [
            "tiny",
            "large-v3-turbo-q5_0",
            "base.en",
            "a-model-of-a-later-version",
        ] {
            let settings = schema
                .validate(&json!({ "mode": "online", "model": id }))
                .unwrap();
            assert_eq!(settings["model"], id);
            assert_eq!(schema.fit(&json!({ "model": id }))["model"], id);
        }
        for bad in ["", "Base", "../base", "base model", "ベース", &"x".repeat(65)] {
            let err = schema
                .validate(&json!({ "mode": "online", "model": bad }))
                .unwrap_err();
            assert!(err.contains("must be a model's id"), "{bad}: {err}");
            assert_eq!(schema.fit(&json!({ "model": bad }))["model"], "base", "{bad}");
        }

        // Settings forms show every other setting, in the plugin's order.
        let form: Value = serde_json::from_str(schema.form_text()).unwrap();
        assert_eq!(form["required"], json!(["mode"]));
        let form = SettingsSchema::parse_with(schema.form_text(), Profile::V1_8).unwrap();
        let names: Vec<&str> = form.properties().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"mode") && names.contains(&"automatic"));
        let at = |name: &str| form.text().find(&format!("\"{name}\"")).unwrap();
        assert!(at("mode") < at("automatic"));
        // A plugin without such a setting: its schema as it wrote it.
        let plain = SettingsSchema::parse(SCHEMA).unwrap();
        assert_eq!(plain.form_text(), SCHEMA);
        assert_eq!(plain.model_setting(Format::SpeechModel), None);
    }

    #[test]
    fn model_settings_need_api_1_8_and_a_default() {
        let err = SettingsSchema::parse_with(MODELS, Profile::V1_7).unwrap_err();
        assert!(err.contains("format speech-model needs api_version 1.8"), "{err}");
        let api = |minor| crate::manifest::ApiVersion { major: 1, minor };
        assert_eq!(Profile::for_api(api(8)), Profile::V1_8);
        // Everything profile 1.7 allows is still allowed.
        assert!(SettingsSchema::parse_with(SHORTCUTS, Profile::V1_8).is_ok());
        for (property, reason) in [
            (r#"{"type": "string", "format": "text-model"}"#, "needs a default"),
            (
                r#"{"type": "string", "format": "text-model", "default": "Granite"}"#,
                "default of a",
            ),
            (
                r#"{"type": "string", "format": "text-model", "default": "a", "enum": ["a"]}"#,
                "enum does not apply",
            ),
            (
                r#"{"type": "boolean", "format": "text-model", "default": "a"}"#,
                "only applies to strings",
            ),
            (
                r#"{"type": "string", "format": "speech-model", "default": "tiny"}"#,
                "the same kind of model",
            ),
        ] {
            let text = format!(
                r#"{{"type": "object", "properties": {{
                    "first": {{"type": "string", "format": "speech-model", "default": "base"}},
                    "a": {property}}}}}"#
            );
            let err = SettingsSchema::parse_with(&text, Profile::V1_8).unwrap_err();
            assert!(err.contains(reason), "{property}: {err}");
        }
    }

    #[test]
    fn forms_get_the_text_with_the_plugins_order() {
        let schema = SettingsSchema::parse(SCHEMA).unwrap();
        assert_eq!((schema.text(), schema.form_text()), (SCHEMA, SCHEMA));
        let at = |name: &str| schema.text().find(&format!("\"{name}\"")).unwrap();
        assert!(at("server_url") < at("max_bitrate") && at("max_bitrate") < at("transcode"));
        assert_eq!(SettingsSchema::empty().text(), "{}");
    }

    #[test]
    fn validates_and_fills_defaults() {
        let schema = SettingsSchema::parse(SCHEMA).unwrap();
        assert_eq!(schema.properties().len(), 5);
        let out = schema
            .validate(&json!({ "server_url": "http://192.168.1.2:4533" }))
            .unwrap();
        assert_eq!(
            out,
            json!({ "server_url": "http://192.168.1.2:4533", "max_bitrate": 0, "transcode": false, "quality": "high" })
        );
        assert_eq!(schema.defaults()["quality"], "high");
    }

    #[test]
    fn addresses_are_taken_as_they_are_meant() {
        let schema = SettingsSchema::parse(SCHEMA).unwrap();
        let stored = |typed: &str| {
            let value = schema.validate(&json!({ "server_url": typed }))?;
            Ok::<_, String>(value["server_url"].as_str().unwrap_or_default().to_owned())
        };
        for (typed, meant) in [
            (
                "https://music.example.com/navidrome",
                "https://music.example.com/navidrome",
            ),
            (" http://192.168.1.20:4533 ", "http://192.168.1.20:4533"),
            // Without a scheme: http at home, https elsewhere.
            ("192.168.1.20:8096", "http://192.168.1.20:8096"),
            ("10.0.0.5/jellyfin", "http://10.0.0.5/jellyfin"),
            ("nas:8096", "http://nas:8096"),
            ("nas.local", "http://nas.local"),
            ("server.home.arpa", "http://server.home.arpa"),
            ("[fd00::20]:8096", "http://[fd00::20]:8096"),
            ("localhost:4533", "http://localhost:4533"),
            ("music.example.com:4533", "https://music.example.com:4533"),
            ("203.0.113.9", "https://203.0.113.9"),
            ("音楽.example.com", "https://音楽.example.com"),
            // As a Chinese or Japanese keyboard writes them.
            (
                "ｈｔｔｐ：／／１９２．１６８．１．２０：８０９６",
                "http://192.168.1.20:8096",
            ),
            ("192。168。1。20：8096", "http://192.168.1.20:8096"),
            ("\u{3000}music.example.com", "https://music.example.com"),
            ("", ""),
        ] {
            assert_eq!(stored(typed).as_deref(), Ok(meant), "{typed:?}");
        }
        for bad in [
            "ftp://nas",
            "javascript:alert(1)",
            "two words",
            "ada:word@nas",
            "https://",
            "/music",
        ] {
            assert!(stored(bad).is_err(), "accepted {bad:?}: {:?}", stored(bad));
        }
    }

    #[test]
    fn rejects_bad_values() {
        let schema = SettingsSchema::parse(SCHEMA).unwrap();
        for values in [
            json!([]),
            json!({}),
            json!({ "server_url": "ftp://x.example" }),
            json!({ "server_url": "not a url" }),
            json!({ "server_url": "https://user:pw@x.example" }),
            json!({ "server_url": "https://x.example", "max_bitrate": 400 }),
            json!({ "server_url": "https://x.example", "max_bitrate": 1.5 }),
            json!({ "server_url": "https://x.example", "transcode": "yes" }),
            json!({ "server_url": "https://x.example", "quality": "medium" }),
            json!({ "server_url": "https://x.example", "unknown": 1 }),
            json!({ "server_url": "https://x.example", "volume": 2.0 }),
        ] {
            assert!(schema.validate(&values).is_err(), "accepted {values}");
        }
    }

    const SCHEMA_1_2: &str = r##"{
        "type": "object",
        "properties": {
            "corners": { "type": "number", "minimum": 0, "maximum": 2, "multipleOf": 0.25, "default": 1, "x-jf-group": "Look", "title": "Corners" },
            "size": { "type": "integer", "minimum": 0, "maximum": 10, "multipleOf": 2, "default": 4, "x-jf-group": "Look" },
            "highlight": { "type": "string", "format": "color", "default": "#FF8800", "x-jf-group": "Lyrics" },
            "layout": { "type": "string", "oneOf": [{ "const": "stage", "title": "Stage" }, { "const": "lyrics", "title": "Lyrics" }], "default": "stage" },
            "sidebar": { "type": "array", "items": { "type": "string", "enum": ["home", "albums", "songs"] }, "uniqueItems": true, "default": ["home", "albums"] },
            "home": { "type": "array", "items": { "type": "string", "oneOf": [{ "const": "summary", "title": "Summary" }, { "const": "recent", "title": "Recently Added" }] }, "uniqueItems": true }
        }
    }"##;

    #[test]
    fn profile_1_2_parses_validates_and_fills_defaults() {
        let schema = SettingsSchema::parse_with(SCHEMA_1_2, Profile::V1_2).unwrap();
        let corners = schema.property("corners").unwrap();
        assert_eq!(corners.step, Some(0.25));
        assert!(corners.is_slider());
        assert_eq!(corners.group.as_deref(), Some("Look"));
        assert_eq!(schema.property("highlight").unwrap().format, Some(Format::Color));
        let layout = schema.property("layout").unwrap();
        assert_eq!(
            layout.choices.as_deref(),
            Some(&["stage".to_string(), "lyrics".to_string()][..])
        );
        assert_eq!(layout.choice_titles[1].title.as_deref(), Some("Lyrics"));
        let sidebar = schema.property("sidebar").unwrap();
        assert_eq!(sidebar.kind, PropertyKind::Array);
        assert_eq!(
            schema.defaults(),
            json!({ "corners": 1, "size": 4, "highlight": "#FF8800", "layout": "stage", "sidebar": ["home", "albums"] })
        );
        let ok = schema
            .validate(&json!({ "corners": 1.75, "size": 10, "highlight": "#00aaFF", "layout": "lyrics", "sidebar": ["songs", "home"], "home": [] }))
            .unwrap();
        assert_eq!(
            ok["sidebar"],
            json!(["songs", "home"]),
            "the order is the person's"
        );
        for bad in [
            json!({ "corners": 1.3 }),
            json!({ "corners": 2.25 }),
            json!({ "size": 3 }),
            json!({ "highlight": "orange" }),
            json!({ "highlight": "#FF880" }),
            json!({ "layout": "Stage" }),
            json!({ "sidebar": ["home", "home"] }),
            json!({ "sidebar": ["search"] }),
            json!({ "sidebar": "home" }),
            json!({ "home": [1] }),
        ] {
            assert!(schema.validate(&bad).is_err(), "accepted {bad}");
        }
        // Stored values that no longer fit fall back to the defaults.
        let fitted = schema.fit(&json!({ "sidebar": ["home", "gone"], "corners": 0.5 }));
        assert_eq!(fitted["sidebar"], json!(["home", "albums"]));
        assert_eq!(fitted["corners"], json!(0.5));
    }

    #[test]
    fn profile_1_2_keywords_are_refused_in_older_packages() {
        let err = SettingsSchema::parse(SCHEMA_1_2).unwrap_err();
        assert!(err.contains("needs api_version 1.2"), "{err}");
        for property in [
            r#"{"type": "string", "format": "color"}"#,
            r#"{"type": "number", "minimum": 0, "maximum": 1, "multipleOf": 0.1}"#,
            r#"{"type": "array", "items": {"type": "string", "enum": ["a"]}, "uniqueItems": true}"#,
            r#"{"type": "string", "oneOf": [{"const": "a", "title": "A"}]}"#,
            r#"{"type": "string", "x-jf-group": "Look"}"#,
        ] {
            let text = format!(r#"{{"type": "object", "properties": {{"a": {property}}}}}"#);
            let err = SettingsSchema::parse(&text).unwrap_err();
            assert!(err.contains("api_version 1.2"), "{property}: {err}");
            assert!(
                SettingsSchema::parse_with(&text, Profile::V1_2).is_ok(),
                "{property}"
            );
        }
    }

    #[test]
    fn profile_1_2_rejects_bad_keywords() {
        for property in [
            r#"{"type": "number", "multipleOf": 0.1}"#,
            r#"{"type": "number", "minimum": 0, "maximum": 1, "multipleOf": 0}"#,
            r#"{"type": "number", "minimum": 2, "maximum": 1}"#,
            r#"{"type": "string", "multipleOf": 1}"#,
            r#"{"type": "array", "items": {"type": "string", "enum": ["a"]}}"#,
            r#"{"type": "array", "items": {"type": "integer", "enum": [1]}, "uniqueItems": true}"#,
            r#"{"type": "array", "items": {"type": "string"}, "uniqueItems": true}"#,
            r#"{"type": "string", "oneOf": [{"const": "a"}]}"#,
            r#"{"type": "string", "oneOf": [{"const": "a", "title": "A", "extra": 1}]}"#,
            r#"{"type": "string", "oneOf": [{"const": "a", "title": "A"}, {"const": "a", "title": "B"}]}"#,
            r#"{"type": "string", "enum": ["a"], "oneOf": [{"const": "a", "title": "A"}]}"#,
            r#"{"type": "string", "x-jf-group": ""}"#,
            r#"{"type": "string", "format": "color", "default": "red"}"#,
            r#"{"type": "boolean", "uniqueItems": true}"#,
        ] {
            let text = format!(r#"{{"type": "object", "properties": {{"a": {property}}}}}"#);
            assert!(
                SettingsSchema::parse_with(&text, Profile::V1_2).is_err(),
                "accepted {property}"
            );
        }
    }

    #[test]
    fn rejects_unsupported_schemas() {
        for schema in [
            r#"{"type": "array"}"#,
            r#"{"type": "object", "additionalProperties": true}"#,
            r#"{"type": "object", "patternProperties": {}}"#,
            r#"{"type": "object", "properties": {"a": {"type": "object"}}}"#,
            r#"{"type": "object", "properties": {"a": {"type": "string", "pattern": "x"}}}"#,
            r#"{"type": "object", "properties": {"a": {"type": "string", "format": "date"}}}"#,
            r#"{"type": "object", "properties": {"a": {"type": "integer", "default": "x"}}}"#,
            r#"{"type": "object", "properties": {"A": {"type": "string"}}}"#,
            r#"{"type": "object", "properties": {"a": {"type": "boolean", "minLength": 1}}}"#,
            r#"{"type": "object", "required": ["missing"]}"#,
        ] {
            assert!(SettingsSchema::parse(schema).is_err(), "accepted {schema}");
        }
    }
}
