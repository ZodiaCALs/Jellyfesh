//! Recording a key: the shortcut settings of a plugin as the rows of its form, and what comes of
//! what the person does in one ([`crate::schema`]'s `"format": "shortcut"`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::chord::{Chord, Key, Modifiers};
use super::platform::Platform;
use super::{
    Chosen, ChosenShortcuts, Pressed, PressedKey, Shortcut, ShortcutChord, ShortcutCommand, ShortcutRefusal,
    held, resolve,
};
use crate::schema::SettingsSchema;

/// What the person does with a command's key in the settings form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShortcutChoice {
    /// They pressed a key while its recorder listens. Every press goes here, Esc and Backspace too.
    Press { key: PressedKey },
    /// No key.
    NoKey,
    /// The platform's keys again.
    Reset,
}

/// A setting to change: its name in the plugin's schema and its new value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutChange {
    pub setting: String,
    pub value: String,
}

/// What comes of a [`ShortcutChoice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShortcutAnswer {
    /// Only modifier keys are down: go on listening.
    Waiting,
    /// Esc: stop listening and change nothing.
    Cancelled,
    /// Fine: stop listening and make these changes (none when it was so already).
    Done { changes: Vec<ShortcutChange> },
    /// Another command has the key: stop listening and offer Replace, which makes these changes.
    /// They give the key to this command and take it from the other.
    InUse {
        chord: ShortcutChord,
        by: ShortcutCommand,
        changes: Vec<ShortcutChange>,
    },
    /// The command cannot have the key: say why and go on listening. No chord for an unknown key.
    Refused {
        chord: Option<ShortcutChord>,
        reason: ShortcutRefusal,
    },
}

/// A shortcut setting's row in the settings form: the setting, and its command with the keys it has
/// with those settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutRow {
    /// The setting's name in the plugin's schema.
    pub setting: String,
    pub shortcut: Shortcut,
}

/// The shortcut settings of `schema` with the keys `settings` give them, in the commands' order.
/// Settings for a command `platform` does not have are left out: their form shows no row for them.
pub fn rows(schema: &SettingsSchema, settings: &Value, platform: Platform) -> Vec<ShortcutRow> {
    resolve(platform, &schema.shortcuts(settings))
        .into_iter()
        .filter_map(|shortcut| {
            let (setting, _) = schema
                .shortcut_settings()
                .find(|(_, command)| *command == shortcut.command)?;
            Some(ShortcutRow {
                setting: setting.to_owned(),
                shortcut,
            })
        })
        .collect()
}

/// What comes of `choice` for `command`, whose settings in `schema` are `settings`. Nothing is
/// stored here: the app makes the changes the answer has.
pub fn choose(
    schema: &SettingsSchema,
    settings: &Value,
    platform: Platform,
    command: ShortcutCommand,
    choice: &ShortcutChoice,
) -> ShortcutAnswer {
    let chosen = schema.shortcuts(settings);
    let edit = Edit {
        schema,
        chosen: &chosen,
        platform,
        command,
    };
    let chord = match choice {
        ShortcutChoice::Reset => return edit.back_to_default(),
        ShortcutChoice::NoKey => return edit.no_key(),
        ShortcutChoice::Press { key } => match key.read() {
            Pressed::Modifiers => return ShortcutAnswer::Waiting,
            Pressed::Unknown => {
                return ShortcutAnswer::Refused {
                    chord: None,
                    reason: ShortcutRefusal::UnknownKey,
                };
            }
            Pressed::Chord(chord) => chord,
        },
    };
    if chord.modifiers() == Modifiers::default() {
        match chord.key() {
            Key::Esc => return ShortcutAnswer::Cancelled,
            Key::Backspace | Key::Delete => return edit.no_key(),
            _ => {}
        }
    }
    if let Some(reason) = platform.refusal(chord, command) {
        return ShortcutAnswer::Refused {
            chord: Some(ShortcutChord::new(chord, platform)),
            reason,
        };
    }
    // Its only default key again is no choice of its own: it follows the default from here on.
    let choice = if platform.defaults(command) == [chord] {
        Chosen::Default
    } else {
        Chosen::Chord(chord)
    };
    edit.give(choice, chord)
}

/// A choice being made for one command.
struct Edit<'a> {
    schema: &'a SettingsSchema,
    chosen: &'a ChosenShortcuts,
    platform: Platform,
    command: ShortcutCommand,
}

impl Edit<'_> {
    /// `choice` for the command, which gives it `chord`: at once when the key is free, else as a
    /// question about the command that has it.
    fn give(&self, choice: Chosen, chord: Chord) -> ShortcutAnswer {
        let holder = held(self.platform, self.chosen)
            .into_iter()
            .find(|(other, chords)| *other != self.command && chords.contains(&chord))
            .map(|(other, _)| other);
        let Some(by) = holder else {
            return ShortcutAnswer::Done {
                changes: self.changes(&[(self.command, choice)]),
            };
        };
        // A default gives way by itself, and comes back when the key is free again. A choice is
        // taken back: from the command that has the key, and from one that chose it in vain.
        let mut choices = vec![(self.command, choice)];
        for other in self.platform.commands().filter(|other| *other != self.command) {
            if self.chosen.get(other) == Chosen::Chord(chord) {
                let left = if other == by {
                    self.none(other)
                } else {
                    Chosen::Default
                };
                choices.push((other, left));
            }
        }
        ShortcutAnswer::InUse {
            chord: ShortcutChord::new(chord, self.platform),
            by,
            changes: self.changes(&choices),
        }
    }

    fn no_key(&self) -> ShortcutAnswer {
        ShortcutAnswer::Done {
            changes: self.changes(&[(self.command, self.none(self.command))]),
        }
    }

    /// No key for `command`: its default, when that is none already.
    fn none(&self, command: ShortcutCommand) -> Chosen {
        if self.platform.defaults(command).is_empty() {
            Chosen::Default
        } else {
            Chosen::NoKey
        }
    }

    /// The platform's keys again; if another command has the first of them, that is a question too.
    fn back_to_default(&self) -> ShortcutAnswer {
        match self.platform.defaults(self.command).first() {
            Some(first) => self.give(Chosen::Default, *first),
            None => ShortcutAnswer::Done {
                changes: self.changes(&[(self.command, Chosen::Default)]),
            },
        }
    }

    /// The settings that change with these choices.
    fn changes(&self, choices: &[(ShortcutCommand, Chosen)]) -> Vec<ShortcutChange> {
        choices
            .iter()
            .filter(|(command, choice)| self.chosen.get(*command) != *choice)
            .filter_map(|(command, choice)| {
                let (setting, _) = self.schema.shortcut_settings().find(|(_, of)| of == command)?;
                Some(ShortcutChange {
                    setting: setting.to_owned(),
                    value: choice.to_string(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::ShortcutCommand::*;
    use super::*;
    use crate::schema::Profile;

    /// A schema with a setting for every command, like Customize's, after one of another kind.
    fn schema() -> SettingsSchema {
        let properties: Vec<String> = ShortcutCommand::ALL
            .into_iter()
            .map(|command| {
                let id = command.id();
                format!(
                    r#""shortcut_{id}": {{ "type": "string", "format": "shortcut", "x-jf-command": "{id}", "default": "" }}"#
                )
            })
            .collect();
        let text = format!(
            r#"{{ "type": "object", "properties": {{ "glass": {{ "type": "boolean", "default": true }}, {} }} }}"#,
            properties.join(", ")
        );
        SettingsSchema::parse_with(&text, Profile::V1_7).unwrap()
    }

    fn press(text: &str) -> ShortcutChoice {
        let chord: Chord = text.parse().unwrap();
        let held = chord.modifiers();
        let key = ShortcutChord::new(chord, Platform::Linux).key;
        ShortcutChoice::Press {
            key: PressedKey {
                ctrl: held.ctrl,
                cmd: held.cmd,
                alt: held.alt,
                shift: held.shift,
                key,
                ..PressedKey::default()
            },
        }
    }

    fn done(changes: &[(&str, &str)]) -> ShortcutAnswer {
        ShortcutAnswer::Done {
            changes: made(changes),
        }
    }

    fn made(changes: &[(&str, &str)]) -> Vec<ShortcutChange> {
        changes
            .iter()
            .map(|(setting, value)| ShortcutChange {
                setting: (*setting).to_owned(),
                value: (*value).to_owned(),
            })
            .collect()
    }

    /// `settings` with an answer's changes, as the form makes them.
    fn with(settings: &Value, changes: &[ShortcutChange]) -> Value {
        let mut settings = settings.clone();
        for change in changes {
            settings[change.setting.as_str()] = json!(change.value);
        }
        settings
    }

    #[test]
    fn a_free_key_is_taken_at_once() {
        let schema = schema();
        let settings = json!({ "glass": false });
        let answer =
            |command, choice: &ShortcutChoice| choose(&schema, &settings, Platform::Linux, command, choice);
        assert_eq!(
            answer(Like, &press("Ctrl+K")),
            done(&[("shortcut_like", "Ctrl+K")])
        );
        assert_eq!(answer(Like, &press("K")), done(&[("shortcut_like", "K")]));
        // The key it has already, and the default it has already: nothing changes.
        assert_eq!(answer(Shuffle, &press("Ctrl+S")), done(&[]));
        assert_eq!(answer(Shuffle, &ShortcutChoice::Reset), done(&[]));
        assert_eq!(answer(Like, &ShortcutChoice::Reset), done(&[]));
        assert_eq!(answer(Like, &ShortcutChoice::NoKey), done(&[]));
    }

    #[test]
    fn esc_cancels_and_backspace_clears() {
        let schema = schema();
        let settings = json!({ "shortcut_like": "Ctrl+K" });
        let answer =
            |command, choice: &ShortcutChoice| choose(&schema, &settings, Platform::Linux, command, choice);
        assert_eq!(answer(Shuffle, &press("Esc")), ShortcutAnswer::Cancelled);
        assert_eq!(answer(Back, &press("Esc")), ShortcutAnswer::Cancelled);
        for clears in [press("Backspace"), press("Delete"), ShortcutChoice::NoKey] {
            assert_eq!(answer(Shuffle, &clears), done(&[("shortcut_shuffle", "none")]));
            // Without a key by default, it has its default again.
            assert_eq!(answer(Like, &clears), done(&[("shortcut_like", "")]));
        }
        let shift = ShortcutChoice::Press {
            key: PressedKey {
                shift: true,
                key: "Shift".to_owned(),
                ..PressedKey::default()
            },
        };
        assert_eq!(answer(Shuffle, &shift), ShortcutAnswer::Waiting);
    }

    #[test]
    fn a_key_it_cannot_have_is_refused_with_the_reason() {
        let schema = schema();
        let answer = |platform, choice: &ShortcutChoice| choose(&schema, &json!({}), platform, Like, choice);
        let ShortcutAnswer::Refused {
            chord: Some(chord),
            reason: ShortcutRefusal::System,
        } = answer(Platform::Windows, &press("Alt+F4"))
        else {
            panic!("Alt+F4 closes the window");
        };
        assert_eq!(chord.caps, ["Alt", "F4"]);
        assert!(matches!(
            answer(Platform::Web, &press("Ctrl+W")),
            ShortcutAnswer::Refused {
                reason: ShortcutRefusal::Browser,
                ..
            }
        ));
        let dead = ShortcutChoice::Press {
            key: PressedKey {
                key: "Dead".to_owned(),
                ..PressedKey::default()
            },
        };
        assert_eq!(
            answer(Platform::Web, &dead),
            ShortcutAnswer::Refused {
                chord: None,
                reason: ShortcutRefusal::UnknownKey,
            }
        );
    }

    #[test]
    fn replace_takes_a_default_key_and_reset_gives_it_back() {
        let schema = schema();
        let choose = |settings: &Value, command, choice: &ShortcutChoice| {
            choose(&schema, settings, Platform::Linux, command, choice)
        };
        let settings = json!({});
        let ShortcutAnswer::InUse { chord, by, changes } = choose(&settings, Shuffle, &press("Ctrl+Right"))
        else {
            panic!("Next has it");
        };
        assert_eq!((chord.text.as_str(), by), ("Ctrl+Right", Next));
        // Next is at its default, which gives way without a setting of its own.
        assert_eq!(changes, made(&[("shortcut_shuffle", "Ctrl+Right")]));
        let settings = with(&settings, &changes);
        let rows = rows(&schema, &settings, Platform::Linux);
        let next = rows.iter().find(|r| r.shortcut.command == Next).unwrap();
        assert!(next.shortcut.chords.is_empty() && next.shortcut.changed);

        // Next's Reset asks too, and Replace takes the key from Shuffle.
        let ShortcutAnswer::InUse { by, changes, .. } = choose(&settings, Next, &ShortcutChoice::Reset)
        else {
            panic!("Shuffle has it");
        };
        assert_eq!(by, Shuffle);
        assert_eq!(changes, made(&[("shortcut_shuffle", "none")]));

        // Shuffle's own Reset frees it without a question.
        assert_eq!(
            choose(&settings, Shuffle, &ShortcutChoice::Reset),
            done(&[("shortcut_shuffle", "")])
        );
    }

    #[test]
    fn replace_takes_a_chosen_key_and_leaves_none() {
        let schema = schema();
        // Repeat chose the key as well, in vain: Shuffle comes first.
        let settings =
            json!({ "shortcut_shuffle": "Ctrl+K", "shortcut_repeat": "Ctrl+K", "shortcut_stop": "F4" });
        let answer = choose(&schema, &settings, Platform::Linux, Mute, &press("Ctrl+K"));
        let ShortcutAnswer::InUse { by, changes, .. } = answer else {
            panic!("Shuffle has it");
        };
        assert_eq!(by, Shuffle);
        assert_eq!(
            changes,
            made(&[
                ("shortcut_mute", "Ctrl+K"),
                ("shortcut_shuffle", "none"),
                ("shortcut_repeat", ""),
            ])
        );
        // A command without a default key has its default again, which is none.
        let answer = choose(&schema, &settings, Platform::Linux, Mute, &press("F4"));
        assert!(matches!(
            answer,
            ShortcutAnswer::InUse { by: Stop, changes, .. }
                if changes == made(&[("shortcut_mute", "F4"), ("shortcut_stop", "")])
        ));
    }

    #[test]
    fn rows_are_the_shortcut_settings_the_platform_has() {
        let schema = schema();
        let settings =
            json!({ "shortcut_like": "ctrl+k", "shortcut_search": "none", "shortcut_mute": "nonsense" });
        let linux = rows(&schema, &settings, Platform::Linux);
        assert_eq!(linux.len(), 31);
        assert_eq!(linux[0].setting, "shortcut_play_pause");
        let row = |command| linux.iter().find(|r| r.shortcut.command == command).unwrap();
        assert_eq!(row(Like).shortcut.chords[0].text, "Ctrl+K");
        assert!(row(Search).shortcut.chords.is_empty() && row(Search).shortcut.changed);
        assert!(!row(Mute).shortcut.changed, "a text that is no key is no choice");
        let web = rows(&schema, &settings, Platform::Web);
        assert_eq!(web.len(), 30);
        assert!(web.iter().all(|r| r.shortcut.command != Downloads));
        assert!(rows(&SettingsSchema::empty(), &json!({}), Platform::Linux).is_empty());
    }

    proptest! {
        /// Whatever was chosen before: what an answer changes is what the command then has.
        #[test]
        fn an_answer_does_what_it_says(
            mac in any::<bool>(),
            stored in prop::collection::vec(
                (0..31_usize, prop::sample::select(vec!["none", "Ctrl+K", "K", "Ctrl+Right", "Cmd+Right", "F5", "Ctrl+S", "Cmd+W"])),
                0..12,
            ),
            command in prop::sample::select(ShortcutCommand::ALL.to_vec()),
            text in prop::sample::select(vec!["Ctrl+K", "K", "Ctrl+Right", "Cmd+Right", "F5", "Ctrl+S", "Cmd+1", "Space", "F19"]),
        ) {
            let schema = schema();
            let platform = if mac { Platform::MacOs } else { Platform::Windows };
            let mut settings = json!({ "glass": false });
            for (index, text) in stored {
                settings[format!("shortcut_{}", ShortcutCommand::ALL[index].id())] = json!(text);
            }
            let (changes, asked) = match choose(&schema, &settings, platform, command, &press(text)) {
                ShortcutAnswer::Done { changes } => (changes, None),
                ShortcutAnswer::InUse { by, changes, .. } => (changes, Some(by)),
                ShortcutAnswer::Refused { reason, .. } => {
                    prop_assert_eq!(platform.refusal(text.parse().unwrap(), command), Some(reason));
                    return Ok(());
                }
                other => return Err(TestCaseError::fail(format!("{other:?}"))),
            };
            let after = with(&settings, &changes);
            prop_assert!(schema.validate(&after).is_ok());
            let has = |settings: &Value, command: ShortcutCommand| {
                rows(&schema, settings, platform)
                    .into_iter()
                    .any(|r| r.shortcut.command == command && r.shortcut.chords.iter().any(|c| c.text == text))
            };
            prop_assert!(has(&after, command));
            for other in ShortcutCommand::ALL.into_iter().filter(|c| *c != command) {
                prop_assert!(!has(&after, other));
                prop_assert_eq!(has(&settings, other), asked == Some(other));
            }
        }
    }
}
