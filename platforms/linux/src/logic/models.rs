//! On-Device Models (docs/models.md): what a row of AI Lyrics' speech models and of AI
//! Sorting's text models shows, and what choosing one asks. The list is also where a model
//! is chosen. Which there are, which suits this computer, which is in use and what its
//! download does is the core's to say, the same way for both kinds.

use jf_core::{Command, ModelNote, SpeechModelState, SpeechModelStatus, TextModelState, TextModelStatus};

/// A speech model (AI Lyrics) or a text model (AI Sorting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Speech,
    Text,
}

impl Kind {
    pub fn choose(self, id: String) -> Command {
        match self {
            Kind::Speech => Command::ChooseSpeechModel { id },
            Kind::Text => Command::ChooseTextModel { id },
        }
    }

    pub fn download(self, id: String) -> Command {
        match self {
            Kind::Speech => Command::DownloadSpeechModel { id },
            Kind::Text => Command::DownloadTextModel { id },
        }
    }

    pub fn cancel(self, id: String) -> Command {
        match self {
            Kind::Speech => Command::CancelSpeechModelDownload { id },
            Kind::Text => Command::CancelTextModelDownload { id },
        }
    }

    pub fn delete(self, id: String) -> Command {
        match self {
            Kind::Speech => Command::DeleteSpeechModel { id },
            Kind::Text => Command::DeleteTextModel { id },
        }
    }
}

/// Where a model is.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    NotDownloaded,
    Downloading { fraction: f32 },
    Ready,
    Failed { message: String },
}

/// A model of either kind, as the core says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub state: State,
    pub kept_bytes: u64,
    pub note: Option<ModelNote>,
    pub memory_bytes: u64,
    pub languages: u32,
    pub language: Option<String>,
    pub recommended: bool,
    pub in_use: bool,
    pub next: bool,
}

impl From<&SpeechModelState> for Model {
    fn from(m: &SpeechModelState) -> Model {
        Model {
            id: m.id.clone(),
            name: m.name.clone(),
            bytes: m.bytes,
            state: match &m.state {
                SpeechModelStatus::NotDownloaded => State::NotDownloaded,
                SpeechModelStatus::Downloading { fraction } => State::Downloading { fraction: *fraction },
                SpeechModelStatus::Ready => State::Ready,
                SpeechModelStatus::Failed { message } => State::Failed {
                    message: message.clone(),
                },
            },
            kept_bytes: m.kept_bytes,
            note: m.note,
            memory_bytes: m.memory_bytes,
            languages: m.languages,
            language: m.language.clone(),
            recommended: m.recommended,
            in_use: m.in_use,
            next: m.next,
        }
    }
}

impl From<&TextModelState> for Model {
    fn from(m: &TextModelState) -> Model {
        Model {
            id: m.id.clone(),
            name: m.name.clone(),
            bytes: m.bytes,
            state: match &m.state {
                TextModelStatus::NotDownloaded => State::NotDownloaded,
                TextModelStatus::Downloading { fraction } => State::Downloading { fraction: *fraction },
                TextModelStatus::Ready => State::Ready,
                TextModelStatus::Failed { message } => State::Failed {
                    message: message.clone(),
                },
            },
            kept_bytes: m.kept_bytes,
            note: m.note,
            memory_bytes: m.memory_bytes,
            languages: m.languages,
            language: m.language.clone(),
            recommended: m.recommended,
            in_use: m.in_use,
            next: m.next,
        }
    }
}

/// What a row says at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Nothing,
    /// "Downloading… {percent}%"
    Downloading(u32),
    /// "Ready"
    Ready,
    /// Why the download failed, in the core's words.
    Failed(String),
    /// "Stopped at {percent}%": an interrupted download left that much.
    Stopped(u32),
}

/// A row's end: what it says and its buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    pub said: Said,
    /// "Used when it is ready", beside that.
    pub used_next: bool,
    pub download: bool,
    pub cancel: bool,
    /// Delete…: what is there, or what a download left.
    pub delete: bool,
}

/// How many hundredths `part` is of `whole`.
fn percent(part: f64, whole: f64) -> u32 {
    if whole <= 0.0 {
        return 0;
    }
    (part / whole * 100.0).round().clamp(0.0, 100.0) as u32
}

impl Model {
    pub fn end(&self) -> End {
        let left = self.kept_bytes > 0;
        let (said, download, cancel, delete) = match &self.state {
            State::NotDownloaded if left => {
                let at = percent(self.kept_bytes as f64, self.bytes as f64);
                (Said::Stopped(at), true, false, true)
            }
            State::NotDownloaded => (Said::Nothing, true, false, false),
            State::Downloading { fraction } => {
                let at = percent(f64::from(*fraction), 1.0);
                (Said::Downloading(at), false, true, false)
            }
            State::Ready => (Said::Ready, false, false, true),
            State::Failed { message } => (Said::Failed(message.clone()), true, false, left),
        };
        End {
            said,
            used_next: self.next,
            download,
            cancel,
            delete,
        }
    }
}

/// What choosing a model does first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choosing {
    /// It is in use, or chosen and on its way.
    Nothing,
    /// It is here, or a download brings it: it is chosen at once.
    AtOnce,
    /// "Download the {model} Model?": it has to be downloaded first. `meanwhile` is the
    /// model that is used until then, if it is here.
    Ask { meanwhile: Option<String> },
}

/// What choosing the `index`th of `models` does first.
pub fn choosing(models: &[Model], index: usize) -> Choosing {
    let Some(model) = models.get(index) else {
        return Choosing::Nothing;
    };
    match model.state {
        // One in use that is not here is brought by Download.
        _ if model.in_use || model.next => Choosing::Nothing,
        State::Ready | State::Downloading { .. } => Choosing::AtOnce,
        State::NotDownloaded | State::Failed { .. } => Choosing::Ask {
            meanwhile: models
                .iter()
                .find(|m| m.in_use && m.state == State::Ready)
                .map(|m| m.name.clone()),
        },
    }
}

/// Whether the rows have marks: none has when a plugin of someone else's chooses its
/// model itself.
pub fn marked(models: &[Model]) -> bool {
    models.iter().any(|m| m.in_use)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, state: SpeechModelStatus) -> Model {
        Model::from(&SpeechModelState {
            languages: 99,
            memory_bytes: 650_000_000,
            ..SpeechModelState::new(id, id, 1_000, state)
        })
    }

    #[test]
    fn both_kinds_are_the_same_rows() {
        let speech = SpeechModelState {
            kept_bytes: 7,
            note: Some(ModelNote::Light),
            language: Some("en".into()),
            in_use: true,
            ..SpeechModelState::new(
                "small",
                "Small",
                10,
                SpeechModelStatus::Downloading { fraction: 0.5 },
            )
        };
        let text = TextModelState {
            kept_bytes: 7,
            note: Some(ModelNote::Light),
            language: Some("en".into()),
            in_use: true,
            ..TextModelState::new(
                "small",
                "Small",
                10,
                TextModelStatus::Downloading { fraction: 0.5 },
            )
        };
        assert_eq!(Model::from(&speech), Model::from(&text));
        assert_eq!(
            Kind::Text.choose("a".into()),
            Command::ChooseTextModel { id: "a".into() }
        );
        assert_eq!(
            Kind::Speech.delete("a".into()),
            Command::DeleteSpeechModel { id: "a".into() }
        );
    }

    #[test]
    fn a_rows_end_follows_the_download() {
        let end = |m: &Model| {
            let e = m.end();
            (e.said, e.download, e.cancel, e.delete)
        };
        let none = model("a", SpeechModelStatus::NotDownloaded);
        assert_eq!(end(&none), (Said::Nothing, true, false, false));
        let stopped = Model {
            kept_bytes: 400,
            ..none
        };
        assert_eq!(end(&stopped), (Said::Stopped(40), true, false, true));
        let loading = model("a", SpeechModelStatus::Downloading { fraction: 0.354 });
        assert_eq!(end(&loading), (Said::Downloading(35), false, true, false));
        assert!(!loading.end().used_next);
        assert!(
            Model {
                next: true,
                ..loading
            }
            .end()
            .used_next
        );
        assert_eq!(
            end(&model("a", SpeechModelStatus::Ready)),
            (Said::Ready, false, false, true)
        );
        let message = || "No room".to_owned();
        let failed = model("a", SpeechModelStatus::Failed { message: message() });
        assert_eq!(end(&failed), (Said::Failed(message()), true, false, false));
        let kept = Model {
            kept_bytes: 1,
            ..failed
        };
        assert!(kept.end().delete, "what it left can go");
    }

    #[test]
    fn choosing_one_that_is_not_here_asks_first() {
        let used = Model {
            in_use: true,
            ..model("Base", SpeechModelStatus::Ready)
        };
        let list = [
            used.clone(),
            model("Small", SpeechModelStatus::NotDownloaded),
            model("Medium", SpeechModelStatus::Ready),
            model("Large", SpeechModelStatus::Downloading { fraction: 0.1 }),
        ];
        assert!(marked(&list));
        assert_eq!(choosing(&list, 0), Choosing::Nothing);
        assert_eq!(
            choosing(&list, 1),
            Choosing::Ask {
                meanwhile: Some("Base".into())
            }
        );
        assert_eq!(choosing(&list, 2), Choosing::AtOnce);
        assert_eq!(choosing(&list, 3), Choosing::AtOnce);
        assert_eq!(choosing(&list, 9), Choosing::Nothing);
        // Nothing is used meanwhile while the one in use is not here either.
        let nothing_here = [
            Model {
                in_use: true,
                ..model("Base", SpeechModelStatus::NotDownloaded)
            },
            model("Small", SpeechModelStatus::NotDownloaded),
        ];
        assert_eq!(choosing(&nothing_here, 1), Choosing::Ask { meanwhile: None });
        // Another's plugin chooses for itself.
        assert!(!marked(&nothing_here[1..]));
    }
}
