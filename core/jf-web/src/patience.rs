//! Waiting for a busy source in the browser, by the core's rules
//! (`jf_plugin_model::patience`, ADR-0053). The page has the timers: it asks
//! [`hold_of`] whether an error passes by itself and [`Patience::next`] how
//! long to wait before it asks again.

use std::time::Duration;

use jf_plugin_model::patience::{self, Hold};
use jf_plugin_model::{CallError, PluginError};
use wasm_bindgen::prelude::*;

/// Why a source cannot answer just now, from its plugin's error (`PluginError`): `Busy` or
/// `Unreachable`; nothing for an error that asking again does not mend.
#[wasm_bindgen]
pub fn hold_of(error: &str) -> Option<String> {
    let error: PluginError = serde_json::from_str(error).ok()?;
    let hold = match Hold::of(&CallError::Plugin(error))? {
        Hold::Busy => "Busy",
        Hold::Unreachable => "Unreachable",
    };
    Some(hold.into())
}

/// How long to go on asking a source that cannot answer.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Patience {
    inner: patience::Patience,
}

#[wasm_bindgen]
impl Patience {
    /// For a list someone waits for: about a minute.
    pub fn brief() -> Patience {
        Patience {
            inner: patience::Patience::brief(),
        }
    }

    /// The songs that came play now: the rest may take its time.
    pub fn lengthen(&mut self) {
        self.inner.lengthen();
    }

    /// The source answered: the next trouble starts with a short wait again.
    pub fn answered(&mut self) {
        self.inner.answered();
    }

    /// How long to wait before asking again, in ms, or nothing to give up. `asked_ms` is how long
    /// the service wants to be left alone, if it said; `random` is a number from 0 to 1.
    pub fn next(&mut self, asked_ms: Option<f64>, random: f64) -> Option<f64> {
        let asked = asked_ms.and_then(|ms| Duration::try_from_secs_f64(ms / 1000.0).ok());
        let wait = self.inner.next(asked, random)?;
        Some(wait.as_secs_f64() * 1000.0)
    }

    /// The pause between the pages of a list once its source was busy, in ms.
    pub fn ease() -> f64 {
        patience::EASE.as_secs_f64() * 1000.0
    }

    /// A Shuffle plays the songs it has rather than wait longer than this for the others, in ms.
    pub fn shuffle_waits() -> f64 {
        patience::SHUFFLE_WAITS.as_secs_f64() * 1000.0
    }
}
