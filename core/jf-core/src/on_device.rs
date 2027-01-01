//! On-device models: AI Lyrics' speech models (ADR-0019 §5) and AI Sorting's
//! text models (ADR-0030 §5) alike. Which of them this device is offered,
//! their downloads, and which one is used.
//!
//! The plugin's settings name the model it works with (a setting with
//! `"format": "speech-model"` or `"text-model"`, plugin API 1.8). No settings
//! form shows it: the apps' list On-Device Models is the choice
//! ([`OnDevice::choose`]). A model that is not here is downloaded first, and
//! the one in use goes on working meanwhile; what was chosen is `next` until
//! then, over a restart too. So the setting names a model that is here
//! whenever there is one, and the plugin needs to know nothing of this.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jf_models::{Device, ModelError, ModelStore, Offer};
use jf_plugin_host::{PluginHost, PluginInfo};

/// Download progress is reported in steps of this fraction.
const PROGRESS_STEP: f32 = 0.01;
/// The file in the store's folder that names the model used once it is here.
const NEXT_FILE: &str = "next";

/// Where a model is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Status {
    NotDownloaded,
    Downloading { fraction: f32 },
    Ready,
    Failed { message: String },
}

/// What the helpers' threads tell.
#[derive(Debug)]
pub(crate) enum ModelMsg {
    /// The models that are downloaded and verified (looked up at the start).
    Found(Vec<&'static str>),
    /// A download moved on or ended.
    Download { id: &'static str, status: Status },
}

/// Has the settings of `plugin` name the model `id`, in the setting for it
/// that `setting` finds; the others stay as they are.
pub(crate) fn name_model(
    host: &PluginHost,
    plugin: &str,
    setting: impl Fn(&PluginInfo) -> Option<&str>,
    id: &str,
) -> Result<(), String> {
    let info = host
        .plugin(plugin)
        .ok_or_else(|| format!("{plugin} is not installed"))?;
    let name = setting(&info)
        .ok_or("the plugin chooses its model itself")?
        .to_owned();
    let mut settings = info.settings;
    settings[name] = id.into();
    host.set_settings(plugin, &settings.to_string())
        .map_err(|e| e.to_string())
}

/// A model as the apps list it.
#[derive(Debug)]
pub(crate) struct Listed<M: 'static> {
    pub model: &'static M,
    pub status: Status,
    /// What an interrupted download left.
    pub kept_bytes: u64,
    pub recommended: bool,
    pub in_use: bool,
    pub next: bool,
}

struct Entry<M: 'static> {
    model: &'static M,
    status: Status,
    kept_bytes: u64,
}

/// The on-device models of one kind.
pub(crate) struct OnDevice<M: 'static> {
    store: ModelStore<M>,
    device: Device,
    /// Every model this build can run, in the catalogue's order.
    entries: Vec<Entry<M>>,
    recommended: Option<&'static str>,
    downloads: HashMap<&'static str, Arc<AtomicBool>>,
    /// The model the plugin's settings name; `None` without such a setting.
    chosen: Option<String>,
    /// Chosen while it was not here: used once it is downloaded.
    next: Option<&'static str>,
    /// Whether the look at the start came back: until then nothing is known
    /// to be here, or not to be.
    looked: bool,
    tell: Arc<dyn Fn(ModelMsg) + Send + Sync>,
}

impl<M: 'static> std::fmt::Debug for OnDevice<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnDevice")
            .field("chosen", &self.chosen)
            .field("next", &self.next)
            .field("downloads", &self.downloads.len())
            .finish_non_exhaustive()
    }
}

/// A core that ends stops its downloads; what came is there for the next one.
impl<M: 'static> Drop for OnDevice<M> {
    fn drop(&mut self) {
        for cancel in self.downloads.values() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl<M: Offer> OnDevice<M> {
    /// The models of `store` on `device`, of which `recommended` suits it
    /// best; none when this build cannot run them (`runs`). `tell` gets what
    /// the threads that look and download have to say.
    pub(crate) fn new(
        store: ModelStore<M>,
        device: Device,
        recommended: Option<&'static str>,
        runs: bool,
        tell: impl Fn(ModelMsg) + Send + Sync + 'static,
    ) -> OnDevice<M> {
        let models = if runs { store.models() } else { &[] };
        let next = fs::read_to_string(store.dir().join(NEXT_FILE))
            .ok()
            .and_then(|id| models.iter().find(|m| m.id() == id.trim()).map(M::id));
        let on_device = OnDevice {
            entries: models
                .iter()
                .map(|model| Entry {
                    model,
                    status: Status::NotDownloaded,
                    kept_bytes: store.kept_bytes(model.id()),
                })
                .collect(),
            store,
            device,
            recommended,
            downloads: HashMap::new(),
            chosen: None,
            next,
            looked: false,
            tell: Arc::new(tell),
        };
        on_device.look();
        on_device
    }

    /// Looks up which models are here, on a thread of its own: the first look
    /// at a model hashes it.
    fn look(&self) {
        let models: Vec<&'static str> = self.entries.iter().map(|e| e.model.id()).collect();
        let (store, tell) = (self.store.clone(), self.tell.clone());
        let spawned = std::thread::Builder::new()
            .name("jf-models".into())
            .spawn(move || {
                let found = models.into_iter().filter(|id| store.path(id).is_some()).collect();
                tell(ModelMsg::Found(found));
            });
        if let Err(e) = spawned {
            tracing::warn!("could not look for the on-device models: {e}");
        }
    }

    /// The models the apps list, in the catalogue's order: those this device
    /// runs, and any that is here, chosen or on its way all the same, which
    /// can be deleted.
    pub(crate) fn list(&self) -> Vec<Listed<M>> {
        let listed: Vec<&Entry<M>> = self
            .entries
            .iter()
            .filter(|e| {
                self.device.runs(e.model.memory_bytes())
                    || e.status != Status::NotDownloaded
                    || e.kept_bytes > 0
                    || self.chosen.as_deref() == Some(e.model.id())
                    || self.next == Some(e.model.id())
            })
            .collect();
        // One model alone needs no advice.
        let recommended = self.recommended.filter(|_| listed.len() > 1);
        listed
            .into_iter()
            .map(|e| Listed {
                model: e.model,
                status: e.status.clone(),
                kept_bytes: e.kept_bytes,
                recommended: recommended == Some(e.model.id()),
                in_use: self.chosen.as_deref() == Some(e.model.id()),
                next: self.next == Some(e.model.id()),
            })
            .collect()
    }

    /// The id of the model the plugin's settings name, here or not.
    pub(crate) fn named(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    /// The model with this id, and whether it is here.
    pub(crate) fn get(&self, id: &str) -> Option<(&'static M, bool)> {
        let entry = self.entries.iter().find(|e| e.model.id() == id)?;
        Some((entry.model, entry.status == Status::Ready))
    }

    /// The plugin's settings name `chosen` now (`None`: it has no setting for
    /// its model). Whether that is news, and the model the setting must name
    /// instead, if it must.
    pub(crate) fn set_chosen(&mut self, chosen: Option<String>) -> (bool, Option<&'static str>) {
        let news = chosen != self.chosen;
        self.chosen = chosen;
        let take = self.settle(None, true);
        (news || take.is_some(), take)
    }

    /// The person chose `id`: it is used from now on, or, when it is not here
    /// and another one is, once its download is done. Answers the model the
    /// plugin's setting must name now, when it changes.
    pub(crate) fn choose(&mut self, id: &str) -> Result<Option<&'static str>, String> {
        let id = self.known(id)?;
        if self.chosen.is_none() {
            return Err("the plugin chooses its model itself".into());
        }
        if self.ready(id) {
            self.set_next(None);
            return Ok(self.take(id));
        }
        self.download(id)?;
        if self.named().is_some_and(|chosen| self.ready(chosen)) {
            self.set_next(Some(id));
            return Ok(None);
        }
        // Nothing to go on with: what was chosen is what is needed.
        self.set_next(None);
        Ok(self.take(id))
    }

    /// Downloads a model on a thread of its own.
    pub(crate) fn download(&mut self, id: &str) -> Result<(), String> {
        let id = self.known(id)?;
        if self.downloads.contains_key(id) || self.ready(id) {
            return Ok(());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (store, tell, stop) = (self.store.clone(), self.tell.clone(), cancel.clone());
        std::thread::Builder::new()
            .name("jf-model-download".into())
            .spawn(move || {
                let mut last = -1.0_f32;
                let mut progress = |done: u64, total: u64| {
                    let fraction = if total == 0 {
                        0.0
                    } else {
                        (done as f64 / total as f64).min(1.0) as f32
                    };
                    if fraction - last >= PROGRESS_STEP {
                        last = fraction;
                        let status = Status::Downloading { fraction };
                        tell(ModelMsg::Download { id, status });
                    }
                };
                let status = match store.download(id, &mut progress, &stop) {
                    Ok(_) => Status::Ready,
                    Err(ModelError::Cancelled) => Status::NotDownloaded,
                    Err(ModelError::Download(message)) => Status::Failed { message },
                };
                tell(ModelMsg::Download { id, status });
            })
            .map_err(|e| format!("could not start the download: {e}"))?;
        self.downloads.insert(id, cancel);
        self.set(id, Status::Downloading { fraction: 0.0 });
        Ok(())
    }

    /// Stops a model's download; what came so far is kept.
    pub(crate) fn cancel(&mut self, id: &str) -> Result<(), String> {
        let id = self.known(id)?;
        let Some(cancel) = self.downloads.get(id) else {
            return Err(format!("the model {id} is not downloading"));
        };
        cancel.store(true, Ordering::Relaxed);
        if self.next == Some(id) {
            self.set_next(None);
        }
        Ok(())
    }

    /// Deletes a model, or what an interrupted download left of it. When it
    /// was the one in use and another is here, that one is used: answers what
    /// the plugin's setting must name then.
    pub(crate) fn delete(&mut self, id: &str) -> Result<Option<&'static str>, String> {
        let id = self.known(id)?;
        if self.downloads.contains_key(id) {
            return Err("the model is downloading; cancel the download first".into());
        }
        self.store
            .delete(id)
            .map_err(|e| format!("could not delete the model: {e}"))?;
        self.set(id, Status::NotDownloaded);
        if self.next == Some(id) {
            self.set_next(None);
        }
        Ok(self.settle(None, false))
    }

    /// Handles what a thread told: whether models came or went, and the model
    /// the plugin's setting must name now, when it changes.
    pub(crate) fn on_message(&mut self, msg: ModelMsg) -> (bool, Option<&'static str>) {
        match msg {
            ModelMsg::Found(found) => {
                self.looked = true;
                for id in found {
                    if !self.downloads.contains_key(id) {
                        self.set(id, Status::Ready);
                    }
                }
                (true, self.settle(None, true))
            }
            ModelMsg::Download { id, status } => {
                if matches!(status, Status::Downloading { .. }) {
                    // Progress told before the download ended, read after it.
                    if self.downloads.contains_key(id) {
                        self.set(id, status);
                    }
                    return (false, None);
                }
                self.downloads.remove(id);
                let arrived = (status == Status::Ready).then_some(id);
                self.set(id, status);
                (true, self.settle(arrived, false))
            }
        }
    }

    /// The model the plugin's setting must name now, when it is another one
    /// than it does: what was chosen and is here at last; or, while the one it
    /// names is not here, one that is (`arrived` just now, or the nearest).
    /// The one it named stays wished for while it downloads, and with `wished`:
    /// at the start, or when the person set it.
    fn settle(&mut self, arrived: Option<&'static str>, wished: bool) -> Option<&'static str> {
        if !self.looked {
            return None;
        }
        let chosen = self.chosen.clone()?;
        if let Some(next) = self.next.filter(|id| self.ready(id)) {
            self.set_next(None);
            return self.take(next);
        }
        if self.ready(&chosen) {
            return None;
        }
        let Some(here) = arrived.or_else(|| self.nearest(&chosen)) else {
            // None is here: what was wished for is what is needed.
            let next = self.next?;
            self.set_next(None);
            return self.take(next);
        };
        if self.next.is_none()
            && let Ok(id) = self.known(&chosen)
            && (wished || self.downloads.contains_key(id))
        {
            self.set_next(Some(id));
        }
        self.take(here)
    }

    /// Notes that the setting names `id` from now on; `None` when it did.
    fn take(&mut self, id: &'static str) -> Option<&'static str> {
        if self.chosen.as_deref() == Some(id) {
            return None;
        }
        self.chosen = Some(id.to_owned());
        Some(id)
    }

    /// Of the models that are here, the one nearest to `id`: first those that
    /// ask less of the device, then those that ask more.
    fn nearest(&self, id: &str) -> Option<&'static str> {
        let here = |e: &&Entry<M>| e.status == Status::Ready;
        let Some(at) = self.entries.iter().position(|e| e.model.id() == id) else {
            // A model of another version of the app.
            let recommended = self.recommended.filter(|id| self.ready(id));
            return recommended.or_else(|| self.entries.iter().find(here).map(|e| e.model.id()));
        };
        let (before, after) = self.entries.split_at(at);
        before
            .iter()
            .rev()
            .find(here)
            .or_else(|| after.iter().find(here))
            .map(|e| e.model.id())
    }

    /// The model with this id, as the catalogue spells it.
    fn known(&self, id: &str) -> Result<&'static str, String> {
        self.entries
            .iter()
            .map(|e| e.model.id())
            .find(|known| *known == id)
            .ok_or_else(|| format!("there is no model {id:?}"))
    }

    fn ready(&self, id: &str) -> bool {
        self.entries
            .iter()
            .any(|e| e.model.id() == id && e.status == Status::Ready)
    }

    fn set(&mut self, id: &str, status: Status) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.model.id() == id) {
            entry.kept_bytes = match status {
                Status::NotDownloaded | Status::Failed { .. } => self.store.kept_bytes(id),
                Status::Downloading { .. } | Status::Ready => 0,
            };
            entry.status = status;
        }
    }

    /// Remembers what is used once it is here, over a restart too.
    fn set_next(&mut self, next: Option<&'static str>) {
        if self.next == next {
            return;
        }
        self.next = next;
        let file = self.store.dir().join(NEXT_FILE);
        let kept = match next {
            Some(id) => fs::create_dir_all(self.store.dir()).and_then(|()| fs::write(&file, id)),
            None => match fs::remove_file(&file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        };
        if let Err(e) = kept {
            tracing::warn!("could not remember the model chosen: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use jf_models::{Model, Note};

    use super::*;

    /// A model of the tests' catalogue: its id, and the memory it takes.
    struct Invented(&'static str, u64);

    impl Model for Invented {
        fn id(&self) -> &'static str {
            self.0
        }
        fn file(&self) -> &'static str {
            self.0
        }
        fn url(&self) -> &'static str {
            ""
        }
        fn approx_bytes(&self) -> u64 {
            10
        }
        fn sha1(&self) -> Option<&'static str> {
            None
        }
        fn sha256(&self) -> Option<&'static str> {
            None
        }
    }

    impl Offer for Invented {
        fn name(&self) -> &'static str {
            self.0
        }
        fn note(&self) -> Note {
            Note::Quick
        }
        fn memory_bytes(&self) -> u64 {
            self.1
        }
        fn languages(&self) -> u32 {
            99
        }
    }

    const GB: u64 = 1_000_000_000;
    static MODELS: [Invented; 4] = [
        Invented("tiny", GB / 4),
        Invented("base", GB / 2),
        Invented("small", GB),
        Invented("large", 4 * GB),
    ];

    struct Kit {
        models: OnDevice<Invented>,
        told: Receiver<ModelMsg>,
        _dir: tempfile::TempDir,
    }

    /// The models on a computer with `memory` gigabytes, before the look at the start came back.
    /// Nothing answers at the address they would be downloaded from.
    fn models_in(dir: &Path, memory: u64, runs: bool) -> (OnDevice<Invented>, Receiver<ModelMsg>) {
        let (tx, told) = channel();
        let device = Device {
            memory_bytes: Some(memory * GB),
            cores: 8,
            phone: false,
        };
        let store = ModelStore::with_base_url(dir.join("models"), "http://127.0.0.1:9", &MODELS);
        let tell = move |msg| {
            let _ = tx.send(msg);
        };
        (OnDevice::new(store, device, Some("small"), runs, tell), told)
    }

    /// The models once `here` were found, with `chosen` in the plugin's settings.
    fn kit(here: &[&'static str], chosen: &str) -> Kit {
        let dir = tempfile::tempdir().unwrap();
        let (mut models, told) = models_in(dir.path(), 16, true);
        // The look itself finds nothing: the files are not there.
        let found = told.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(&found, ModelMsg::Found(found) if found.is_empty()));
        assert_eq!(models.set_chosen(Some(chosen.into())), (true, None));
        models.on_message(ModelMsg::Found(here.to_vec()));
        Kit {
            models,
            told,
            _dir: dir,
        }
    }

    impl Kit {
        /// The one in use and the one wished for.
        fn marks(&self) -> (Option<&'static str>, Option<&'static str>) {
            let list = self.models.list();
            let marked = |mark: fn(&Listed<Invented>) -> bool| {
                let marked: Vec<&'static str> = list.iter().filter(|l| mark(l)).map(|l| l.model.0).collect();
                assert!(marked.len() <= 1, "{marked:?}");
                marked.first().copied()
            };
            (marked(|l| l.in_use), marked(|l| l.next))
        }

        /// The model in use, when it is here.
        fn works(&self) -> Option<&'static str> {
            let (model, here) = self.models.get(self.models.named()?)?;
            here.then_some(model.0)
        }

        fn status(&self, id: &str) -> Status {
            let list = self.models.list();
            list.iter().find(|l| l.model.0 == id).unwrap().status.clone()
        }

        /// The download of `id` ends with `status`.
        fn ends(&mut self, id: &'static str, status: Status) -> Option<&'static str> {
            let (news, take) = self.models.on_message(ModelMsg::Download { id, status });
            assert!(news);
            take
        }
    }

    #[test]
    fn a_model_that_is_here_is_used_at_once() {
        let mut kit = kit(&["base", "small"], "base");
        assert_eq!(kit.works(), Some("base"));
        assert_eq!(kit.models.choose("small"), Ok(Some("small")));
        assert_eq!(kit.marks(), (Some("small"), None));
        // Chosen again: nothing changes.
        assert_eq!(kit.models.choose("small"), Ok(None));
        assert!(kit.models.choose("huge").unwrap_err().contains("no model"));
    }

    #[test]
    fn the_old_model_is_used_until_the_new_one_is_here() {
        let mut kit = kit(&["base"], "base");
        assert_eq!(kit.models.choose("small"), Ok(None));
        assert_eq!(kit.marks(), (Some("base"), Some("small")));
        assert_eq!(kit.status("small"), Status::Downloading { fraction: 0.0 });
        let (news, take) = kit.models.on_message(ModelMsg::Download {
            id: "small",
            status: Status::Downloading { fraction: 0.5 },
        });
        assert_eq!((news, take), (false, None));
        assert_eq!(kit.ends("small", Status::Ready), Some("small"));
        assert_eq!(kit.marks(), (Some("small"), None));
        // Progress read after the end changes nothing.
        kit.models.on_message(ModelMsg::Download {
            id: "small",
            status: Status::Downloading { fraction: 0.9 },
        });
        assert_eq!(kit.status("small"), Status::Ready);
    }

    #[test]
    fn without_any_model_the_chosen_one_is_what_is_needed() {
        let mut kit = kit(&[], "base");
        assert_eq!(kit.marks(), (Some("base"), None));
        assert_eq!((kit.works(), kit.models.named()), (None, Some("base")));
        assert_eq!(kit.models.choose("small"), Ok(Some("small")));
        assert_eq!(kit.marks(), (Some("small"), None));
        assert_eq!(kit.ends("small", Status::Ready), None);
        assert_eq!(kit.works(), Some("small"));
    }

    #[test]
    fn a_model_downloaded_while_none_is_here_is_used() {
        // Downloaded from its row, not chosen: with nothing else here it works.
        let mut kit = kit(&[], "base");
        kit.models.download("tiny").unwrap();
        assert_eq!(kit.ends("tiny", Status::Ready), Some("tiny"));
        assert_eq!(kit.marks(), (Some("tiny"), None));
        // The one chosen still on its way stays wished for.
        let mut kit = self::kit(&[], "base");
        assert_eq!(kit.models.choose("large"), Ok(Some("large")));
        kit.models.download("tiny").unwrap();
        assert_eq!(kit.ends("tiny", Status::Ready), Some("tiny"));
        assert_eq!(kit.marks(), (Some("tiny"), Some("large")));
        assert_eq!(kit.ends("large", Status::Ready), Some("large"));
        assert_eq!(kit.marks(), (Some("large"), None));
        // Beside one that is in use, a download changes nothing.
        kit.models.download("base").unwrap();
        assert_eq!(kit.ends("base", Status::Ready), None);
        assert_eq!(kit.marks(), (Some("large"), None));
    }

    #[test]
    fn cancelling_takes_the_choice_back_and_a_failure_keeps_it() {
        let mut kit = kit(&["base"], "base");
        kit.models.choose("small").unwrap();
        kit.models.cancel("small").unwrap();
        assert_eq!(kit.ends("small", Status::NotDownloaded), None);
        assert_eq!(kit.marks(), (Some("base"), None));
        assert!(
            kit.models
                .cancel("small")
                .unwrap_err()
                .contains("not downloading")
        );

        kit.models.choose("small").unwrap();
        let failed = Status::Failed {
            message: "the connection broke".into(),
        };
        assert_eq!(kit.ends("small", failed.clone()), None);
        assert_eq!(kit.marks(), (Some("base"), Some("small")));
        assert_eq!(kit.status("small"), failed);
        kit.models.download("small").unwrap();
        assert_eq!(kit.ends("small", Status::Ready), Some("small"));
    }

    #[test]
    fn deleting_the_model_in_use_goes_on_with_the_nearest() {
        let mut kit = kit(&["tiny", "base", "large"], "base");
        // The nearest that asks less of the device, then the nearest that asks more.
        assert_eq!(kit.models.delete("base"), Ok(Some("tiny")));
        assert_eq!(kit.marks(), (Some("tiny"), None), "nobody wishes for it");
        assert_eq!(kit.models.delete("tiny"), Ok(Some("large")));
        // The last one: the setting stays, and it is what is needed again.
        assert_eq!(kit.models.delete("large"), Ok(None));
        assert_eq!((kit.marks(), kit.works()), ((Some("large"), None), None));
        // Not while it downloads; and with it the wish goes.
        let mut kit = self::kit(&["base"], "base");
        kit.models.choose("small").unwrap();
        assert!(
            kit.models
                .delete("small")
                .unwrap_err()
                .contains("cancel the download")
        );
        // Nothing answers there, so the download ends by itself.
        let failed = loop {
            let msg = kit.told.recv_timeout(Duration::from_secs(20)).unwrap();
            let ended = matches!(
                &msg,
                ModelMsg::Download {
                    status: Status::Failed { .. },
                    ..
                }
            );
            kit.models.on_message(msg);
            if ended {
                break kit.status("small");
            }
        };
        assert!(matches!(failed, Status::Failed { .. }), "{failed:?}");
        assert_eq!(kit.marks(), (Some("base"), Some("small")));
        assert_eq!(kit.models.delete("small"), Ok(None));
        assert_eq!(kit.marks(), (Some("base"), None));
    }

    #[test]
    fn settings_from_before_name_a_model_that_is_not_here() {
        // Large was chosen and never downloaded, Base is here: Base works, Large stays wished for.
        let mut kit = kit(&["base"], "base");
        assert_eq!(kit.models.set_chosen(Some("large".into())), (true, Some("base")));
        assert_eq!(kit.marks(), (Some("base"), Some("large")));
        // The setting is read again, as the core set it: no news.
        assert_eq!(kit.models.set_chosen(Some("base".into())), (false, None));
        // A model this version does not have: the recommended one when it is here, else any.
        let mut kit = self::kit(&["base", "small"], "base");
        assert_eq!(
            kit.models.set_chosen(Some("from-later".into())),
            (true, Some("small"))
        );
        assert_eq!(kit.marks(), (Some("small"), None));
        let mut kit = self::kit(&["base"], "from-later");
        assert_eq!(
            kit.models.on_message(ModelMsg::Found(vec!["base"])),
            (true, None),
            "settled when it was found"
        );
        assert_eq!(kit.marks(), (Some("base"), None));
    }

    #[test]
    fn the_choice_waits_for_the_look_at_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let (mut models, told) = models_in(dir.path(), 16, true);
        // Nothing is known to be here yet, so the setting stays as it is.
        assert_eq!(models.set_chosen(Some("large".into())), (true, None));
        assert!(told.recv_timeout(Duration::from_secs(10)).is_ok());
        assert_eq!(
            models.on_message(ModelMsg::Found(vec!["tiny"])),
            (true, Some("tiny"))
        );
        let next = || std::fs::read_to_string(dir.path().join("models").join(NEXT_FILE)).ok();
        assert_eq!(next().as_deref(), Some("large"));
        drop(models);

        // The next start knows what was wished for.
        let (mut models, _told) = models_in(dir.path(), 16, true);
        models.set_chosen(Some("tiny".into()));
        assert_eq!(models.on_message(ModelMsg::Found(vec!["tiny"])), (true, None));
        let wished = |models: &OnDevice<Invented>| {
            models
                .list()
                .into_iter()
                .filter(|l| l.next)
                .map(|l| l.model.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(wished(&models), ["large"]);
        models.download("large").unwrap();
        let (_, take) = models.on_message(ModelMsg::Download {
            id: "large",
            status: Status::Ready,
        });
        assert_eq!(take, Some("large"));
        assert_eq!(next(), None, "and forgets it once it is used");
    }

    #[test]
    fn a_device_is_offered_what_it_runs_and_what_is_there_all_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let (mut models, _told) = models_in(dir.path(), 4, true);
        models.set_chosen(Some("base".into()));
        let ids = |models: &OnDevice<Invented>| models.list().iter().map(|l| l.model.0).collect::<Vec<_>>();
        assert_eq!(ids(&models), ["tiny", "base", "small"]);
        let recommended: Vec<_> = models
            .list()
            .iter()
            .filter(|l| l.recommended)
            .map(|l| l.model.0)
            .collect();
        assert_eq!(recommended, ["small"]);
        // Downloaded on a version that offered it: it can be used and deleted.
        models.on_message(ModelMsg::Found(vec!["large"]));
        assert_eq!(ids(&models), ["tiny", "base", "small", "large"]);
        // Deleted, it is gone, and the one the person had chosen is what is needed.
        assert_eq!(models.delete("large"), Ok(Some("base")));
        assert_eq!(ids(&models), ["tiny", "base", "small"]);
        // A build that cannot run them lists none.
        let (mut none, _told) = models_in(dir.path(), 16, false);
        none.set_chosen(Some("base".into()));
        assert!(none.list().is_empty() && none.get("base").is_none());
        assert!(none.choose("base").is_err());
    }

    #[test]
    fn one_model_alone_is_not_recommended() {
        static ONE: [Invented; 1] = [Invented("only", GB)];
        let dir = tempfile::tempdir().unwrap();
        let store = ModelStore::with_base_url(dir.path(), "http://127.0.0.1:9", &ONE);
        let models = OnDevice::new(store, Device::this(), Some("only"), true, |_| {});
        assert_eq!(models.list().len(), 1);
        assert!(!models.list()[0].recommended);
    }

    #[test]
    fn a_plugin_without_such_a_setting_only_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let (mut models, _told) = models_in(dir.path(), 16, true);
        models.on_message(ModelMsg::Found(vec!["base"]));
        assert_eq!(models.set_chosen(None), (false, None));
        assert!(models.choose("base").unwrap_err().contains("itself"));
        assert!(models.list().iter().all(|l| !l.in_use && !l.next));
        models.download("tiny").unwrap();
        assert_eq!(
            models.on_message(ModelMsg::Download {
                id: "tiny",
                status: Status::Ready
            }),
            (true, None)
        );
    }

    #[test]
    fn a_download_that_cannot_begin_is_told() {
        let mut kit = kit(&["base"], "base");
        kit.models.choose("small").unwrap();
        // Nothing answers at the address: the thread tells why.
        let failed = loop {
            match kit.told.recv_timeout(Duration::from_secs(60)).unwrap() {
                ModelMsg::Download {
                    id,
                    status: Status::Failed { message },
                } => break (id, message),
                ModelMsg::Download { .. } | ModelMsg::Found(_) => {}
            }
        };
        assert_eq!(failed.0, "small");
        assert!(!failed.1.is_empty());
    }
}
