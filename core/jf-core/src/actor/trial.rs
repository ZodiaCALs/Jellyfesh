//! Trying looks (ADR-0046) in the actor: `TrySettings`, `TryPluginSettings`,
//! `KeepTrial` and `UndoTrial`, the slices that follow a trial, and Keep once
//! Pro is active. The overlay's rules are `crate::trial`'s.
//!
//! The appearance plugin's look for tried settings comes from
//! `PluginHost::appearance_look_for`, which tells the running plugin the
//! settings, asks for its look and tells it its stored settings again in one
//! job: nothing is written. One call runs at a time; settings tried meanwhile
//! (a slider being dragged) are asked for when it answers.

use std::borrow::Cow;
use std::sync::Arc;

use crossbeam_channel::{Receiver, RecvError};
use jf_plugin_host::{CallError, Capability, Look};

use super::Actor;
use crate::CoreError;
use crate::trial::{Trial, TriedPlugin};
use crate::types::{Event, LookSnapshot, Settings, TrialSnapshot};

/// The appearance plugin's look for the tried settings, while it is asked.
#[derive(Default)]
pub(super) struct TrialLook {
    /// The call in flight.
    reply: Option<Receiver<Result<Look, CallError>>>,
    /// Bumped when the tried plugin settings end: an older answer is dropped.
    epoch: u64,
    /// The epoch of the call in flight.
    asked: u64,
    /// Settings were tried while it ran: ask again when it answers.
    stale: bool,
}

impl TrialLook {
    /// The call in flight, for the actor's loop.
    pub(super) fn reply(&self) -> Option<Receiver<Result<Look, CallError>>> {
        self.reply.clone()
    }
}

impl Actor {
    /// The settings as the app shows them: the saved ones, with the tried
    /// looks while a trial is on.
    pub(super) fn shown_settings(&self) -> Cow<'_, Settings> {
        match &self.trial {
            Some(trial) => Cow::Owned(trial.shown(&self.settings)),
            None => Cow::Borrowed(&self.settings),
        }
    }

    /// `SetSettings` while a trial is on: the app's copy shows the tried
    /// looks, so its looks join the trial and its other settings are saved
    /// with the saved looks.
    pub(super) fn settings_beside_trial(&mut self, mut settings: Settings) -> Settings {
        if let Some(trial) = &mut self.trial {
            let before = trial.clone();
            trial.take_looks(&settings);
            if *trial != before {
                trial.keeping = false;
            }
            crate::trial::copy_looks(&mut settings, &self.settings);
        }
        settings
    }

    /// After `SetSettings`: a trial back at the saved looks ends, and the
    /// `Trial` slice follows.
    pub(super) fn settings_set_beside_trial(&mut self) {
        if self.trial.is_none() {
            return;
        }
        let before = self.shown_settings().into_owned();
        self.trial_changed(&before);
    }

    /// `TrySettings`.
    pub(super) fn try_settings(&mut self, settings: &Settings) {
        let before = self.shown_settings().into_owned();
        let trial = self.trial.get_or_insert_with(|| Trial::new(&self.settings));
        let was = trial.clone();
        trial.take_looks(settings);
        if *trial != was {
            trial.keeping = false;
        }
        self.trial_changed(&before);
    }

    /// `TryPluginSettings`.
    pub(super) fn try_plugin_settings(&mut self, plugin: &str, json: &str) -> Result<(), CoreError> {
        let host = self
            .shared
            .host()
            .ok_or_else(|| CoreError::Other("online sources are turned off".into()))?;
        let info = host
            .plugin(plugin)
            .ok_or_else(|| CoreError::Other(format!("no plugin {plugin} is installed")))?;
        if !info.capabilities.contains(&Capability::Appearance) {
            return Err(CoreError::Other(format!(
                "{} does not change the look, so its settings are saved, not tried",
                info.name
            )));
        }
        let settings = host
            .check_settings(plugin, json)
            .map_err(|e| CoreError::Other(e.to_string()))?;
        let font_family = jf_plugin_host::schema::SettingsSchema::parse_with(
            &info.settings_schema_text,
            jf_plugin_host::schema::Profile::V1_6,
        )
        .ok()
        .and_then(|schema| schema.font_family(&settings));
        let before = self.shown_settings().into_owned();
        let trial = self.trial.get_or_insert_with(|| Trial::new(&self.settings));
        let was = trial.plugin.clone();
        trial.plugin = if settings == info.settings {
            // Back at its stored settings.
            None
        } else if let Some(same) = was.as_ref().filter(|p| p.id == plugin && p.settings == settings) {
            Some(same.clone())
        } else {
            Some(TriedPlugin {
                id: plugin.to_owned(),
                settings,
                // Its last tried look shows until the new one comes.
                look: was
                    .as_ref()
                    .filter(|p| p.id == plugin)
                    .and_then(|p| p.look.clone()),
                font_family,
            })
        };
        let changed = trial.plugin != was;
        let ended = trial.plugin.is_none();
        if changed {
            trial.keeping = false;
        }
        if ended && was.is_some() {
            self.trial_look.epoch += 1;
        }
        if changed && !ended {
            self.ask_trial_look();
        }
        self.trial_changed(&before);
        Ok(())
    }

    /// `KeepTrial`: saves the trial, or waits for Pro when it tries a Pro
    /// look while Pro is off (`keeping`; the app opens its Pro sheet).
    pub(super) fn keep_trial(&mut self) -> Result<(), CoreError> {
        let Some(trial) = &mut self.trial else {
            return Ok(());
        };
        if !self.pro.active() && trial.tries_pro_look(&self.settings) {
            trial.keeping = true;
            self.publish_trial();
            return Ok(());
        }
        // The plugin's settings first: if they cannot be stored, the trial stays.
        if let Some(plugin) = &trial.plugin {
            self.sources
                .set_settings(&plugin.id, &plugin.settings.to_string())?;
        }
        let trial = self.trial.take().expect("checked above");
        self.trial_look.epoch += 1;
        let kept = trial.kept(&self.settings);
        if let Some(plugin) = trial.plugin {
            // The look it gave with these settings is its look now: no flicker
            // back to the old one while it is asked again.
            if let Some(look) = plugin.look
                && self.look.plugin.as_ref().is_some_and(|(id, _)| *id == plugin.id)
            {
                self.look.last = Some((look, plugin.id.clone()));
                self.look.font_family = plugin.font_family;
            }
            self.publish_sources(true);
            self.plugin_settings_changed(&plugin.id);
        }
        self.apply_settings(kept);
        self.publish_trial();
        Ok(())
    }

    /// `UndoTrial`.
    pub(super) fn undo_trial(&mut self) {
        if self.trial.is_none() {
            return;
        }
        let before = self.shown_settings().into_owned();
        self.trial = None;
        self.trial_look.epoch += 1;
        self.publish_shown(&before);
        self.publish_trial();
    }

    /// Keep was chosen while it needed Pro, and Pro is active now.
    pub(super) fn keep_waiting_trial(&mut self) {
        if self.pro.active()
            && self.trial.as_ref().is_some_and(|t| t.keeping)
            && let Err(error) = self.keep_trial()
        {
            tracing::warn!(%error, "could not keep the looks being tried");
        }
    }

    /// The plugin's settings were saved (`SetPluginSettings`, Reset to
    /// Defaults) or it went: the saved settings win over tried ones.
    pub(super) fn plugin_settings_saved(&mut self, plugin: &str) {
        let tried = self
            .trial
            .as_ref()
            .and_then(|t| t.plugin.as_ref())
            .is_some_and(|p| p.id == plugin);
        if !tried {
            return;
        }
        let before = self.shown_settings().into_owned();
        if let Some(trial) = &mut self.trial {
            trial.plugin = None;
        }
        self.trial_look.epoch += 1;
        self.trial_changed(&before);
    }

    /// The plugins changed: tried settings of a plugin that went are dropped.
    pub(super) fn check_trial_plugin(&mut self) {
        let Some(id) = self
            .trial
            .as_ref()
            .and_then(|t| t.plugin.as_ref())
            .map(|p| p.id.clone())
        else {
            return;
        };
        if self.shared.host().and_then(|host| host.plugin(&id)).is_none() {
            self.plugin_settings_saved(&id);
        }
    }

    /// The trial changed: one back at the saved looks ends; the slices
    /// follow.
    fn trial_changed(&mut self, before: &Settings) {
        if self.trial.as_ref().is_some_and(|t| t.is_empty(&self.settings)) {
            self.trial = None;
            self.trial_look.epoch += 1;
        }
        self.publish_shown(before);
        self.publish_trial();
    }

    /// Publishes what the trial changed since `before`: the `Settings`
    /// slice, the theme for a new accent, and the look.
    fn publish_shown(&mut self, before: &Settings) {
        let shown = self.shown_settings().into_owned();
        let hue_changed = shown.hue_source != before.hue_source;
        if shown != *before {
            let snapshot = Arc::new(shown);
            self.shared.update(|s| s.settings = snapshot.clone());
            self.shared.emit(Event::Settings(snapshot));
        }
        if hue_changed {
            self.publish_theme(true);
        }
        self.refresh_shown_look();
    }

    /// Publishes the look when what it resolves to changed.
    pub(super) fn refresh_shown_look(&mut self) {
        let next = self.resolved_look(self.look.version + 1);
        let unchanged = {
            let shown = self.shared.snapshot.read().unwrap_or_else(|e| e.into_inner());
            LookSnapshot {
                version: shown.look.version,
                ..next.clone()
            } == *shown.look
        };
        if unchanged {
            return;
        }
        self.look.version += 1;
        let snapshot = Arc::new(next);
        self.shared.update(|s| s.look = snapshot.clone());
        self.shared.emit(Event::Look(snapshot));
    }

    /// The `Look` slice as it is now: the plugin's look (the tried one while
    /// its settings are tried), the shown settings, Pro, and what the trial
    /// shows without Pro.
    pub(super) fn resolved_look(&self, version: u64) -> LookSnapshot {
        let shown = self.shown_settings();
        let unlocks = self
            .trial
            .as_ref()
            .map(|t| t.unlocks(&self.settings))
            .unwrap_or_default();
        let tried = self
            .trial
            .as_ref()
            .and_then(|t| t.plugin.as_ref())
            .filter(|p| self.appearance_plugin().as_deref() == Some(p.id.as_str()))
            .and_then(|p| {
                p.look
                    .as_ref()
                    .map(|look| (look, p.id.as_str(), p.font_family.as_deref()))
            });
        let (look, plugin, font_family) = match (tried, &self.look.last) {
            (Some(tried), _) => (Some(tried.0), Some(tried.1), tried.2),
            (None, Some((look, plugin))) => (
                Some(look),
                Some(plugin.as_str()),
                self.look.font_family.as_deref(),
            ),
            (None, None) => (None, None, None),
        };
        let extras = crate::look::Extras {
            font_family,
            settings: &shown,
            pro: self.pro.active(),
            unlocks,
        };
        crate::look::resolve(look, plugin, extras, version)
    }

    /// The appearance plugin in use, Pro or not: the first enabled one.
    fn appearance_plugin(&self) -> Option<String> {
        self.shared
            .host()?
            .plugins()
            .into_iter()
            .find_map(|p| (p.enabled && p.capabilities.contains(&Capability::Appearance)).then_some(p.id))
    }

    /// Asks the plugin for its look with the tried settings, or marks them
    /// to be asked for once the call in flight answers.
    fn ask_trial_look(&mut self) {
        let Some(plugin) = self.trial.as_ref().and_then(|t| t.plugin.as_ref()) else {
            return;
        };
        if self.trial_look.reply.is_some() {
            self.trial_look.stale = true;
            return;
        }
        let Some(host) = self.shared.host() else {
            return;
        };
        self.trial_look.reply = Some(host.appearance_look_for(&plugin.id, &plugin.settings.to_string()));
        self.trial_look.asked = self.trial_look.epoch;
        self.trial_look.stale = false;
    }

    /// The plugin's look for tried settings.
    pub(super) fn on_trial_look(&mut self, reply: Result<Result<Look, CallError>, RecvError>) {
        self.trial_look.reply = None;
        let stale = std::mem::take(&mut self.trial_look.stale);
        if self.trial_look.asked == self.trial_look.epoch
            && let Some(plugin) = self.trial.as_mut().and_then(|t| t.plugin.as_mut())
        {
            match reply {
                Ok(Ok(look)) => {
                    plugin.look = Some(look);
                    self.refresh_shown_look();
                }
                Ok(Err(error)) => {
                    tracing::warn!(plugin = %plugin.id, %error, "no look for the settings being tried");
                }
                Err(_) => tracing::warn!(plugin = %plugin.id, "the plugin host stopped"),
            }
        }
        if stale {
            self.ask_trial_look();
        }
    }

    /// Publishes the `Trial` slice.
    pub(super) fn publish_trial(&mut self) {
        self.trial_version += 1;
        let snapshot = Arc::new(match &self.trial {
            Some(trial) => trial.snapshot(&self.settings, self.pro.active(), self.trial_version),
            None => TrialSnapshot {
                version: self.trial_version,
                ..TrialSnapshot::default()
            },
        });
        self.shared.update(|s| s.trial = snapshot.clone());
        self.shared.emit(Event::Trial(snapshot));
    }
}
