//! Update checks for direct downloads (ADR-0021 §5, amended for v0.1.0).
//!
//! Only builds with `Distribution::Direct` check: at most once a day while
//! `Settings::check_for_updates` is on, and on `Command::CheckForUpdates`.
//! The check reads GitHub's list of releases (`Config::update_url`) and
//! offers the newest release newer than this build that this build may be
//! offered:
//!
//! * a full release (0.1.0 or later, with no pre-release part, such as
//!   0.1.0 itself) is offered only newer full releases: it skips releases
//!   GitHub marks as pre-releases and versions with a pre-release part
//!   (`0.1.1-beta.1`);
//! * a pre-release (a version with a pre-release part, or any 0.0.x of the
//!   public beta, which were all GitHub pre-releases) is offered
//!   pre-releases and full releases alike, as before 0.1.0.
//!
//! Drafts and tags that are not versions never count. Nothing is downloaded
//! or installed. The request carries no identifier beyond what any HTTPS
//! request does.
//!
//! A thread of its own does the waiting and the asking, and publishes the
//! `Update` slice itself. When the last check was is kept in
//! `<data>/update.json`, so a restart does not check again within the day.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::{Deserialize, Serialize};

use crate::actor::Shared;
use crate::types::{Event, UpdateInfo, UpdateSnapshot};

/// The shortest time between automatic checks.
pub(crate) const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// The most of the releases list read.
const MAX_BODY: u64 = 4 * 1024 * 1024;

/// What the actor tells the update thread.
#[derive(Debug)]
pub(crate) enum UpdateMsg {
    /// Check now (`Command::CheckForUpdates`).
    CheckNow,
    /// The setting changed.
    Auto(bool),
}

/// What is kept between runs.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    last_checked_ms: Option<i64>,
    available: Option<(String, String)>,
}

/// One GitHub release, as the list gives it.
#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    /// Marked as a pre-release on GitHub (every release before 0.1.0 was).
    #[serde(default)]
    prerelease: bool,
}

/// Whether `version` is a full release: 0.1.0 or later, with no pre-release
/// part. The versions before 0.1.0 were the public beta, published as
/// GitHub pre-releases, as release.yml still publishes every other tag.
pub(crate) fn is_full_release(version: &semver::Version) -> bool {
    version.pre.is_empty() && (version.major, version.minor, version.patch) >= (0, 1, 0)
}

/// The newest release in `body` (GitHub's JSON list) that is newer than
/// `current` and may be offered to it. A full release (`is_full_release`)
/// is offered only full releases: GitHub pre-releases and versions with a
/// pre-release part are skipped. A pre-release is offered pre-releases too.
/// Tags may start with `v`; releases whose tag is not a version, and drafts,
/// are skipped.
pub(crate) fn newest(body: &[u8], current: &semver::Version) -> Result<Option<UpdateInfo>, String> {
    let releases: Vec<Release> =
        serde_json::from_slice(body).map_err(|e| format!("the release list could not be read: {e}"))?;
    let full_releases_only = is_full_release(current);
    let best = releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let version = semver::Version::parse(r.tag_name.trim().trim_start_matches(['v', 'V'])).ok()?;
            Some((version, r))
        })
        .filter(|(version, release)| !full_releases_only || (!release.prerelease && version.pre.is_empty()))
        .filter(|(version, _)| version > current)
        .max_by(|a, b| a.0.cmp(&b.0));
    Ok(best.map(|(version, release)| UpdateInfo {
        version: version.to_string(),
        url: release.html_url.clone(),
    }))
}

/// This build's version.
pub(crate) fn current_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| semver::Version::new(0, 0, 0))
}

/// Asks `url` for the releases.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let mut response = url::Url::parse(url)
        .map_err(|e| e.to_string())
        .and_then(|url| crate::sources::http_get(&url, &[("accept", "application/vnd.github+json")]))
        .map_err(|e| format!("could not reach the release list: {e}"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("the release list answered {status}"));
    }
    response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| format!("reading the release list: {e}"))
}

/// The update thread's state.
struct Checker {
    shared: Arc<Shared>,
    url: String,
    file: PathBuf,
    supported: bool,
    auto: bool,
    saved: Saved,
    version: u64,
    error: Option<String>,
}

impl Checker {
    fn snapshot(&self, checking: bool) -> UpdateSnapshot {
        UpdateSnapshot {
            version: self.version,
            supported: self.supported,
            checking,
            available: self.saved.available.as_ref().map(|(version, url)| UpdateInfo {
                version: version.clone(),
                url: url.clone(),
            }),
            last_checked_ms: self.saved.last_checked_ms,
            auto: self.supported && self.auto,
            error: self.error.clone(),
        }
    }

    fn publish(&mut self, checking: bool) {
        self.version += 1;
        let snapshot = Arc::new(self.snapshot(checking));
        self.shared.update(|s| s.update = snapshot.clone());
        self.shared.emit(Event::Update(snapshot));
    }

    fn check(&mut self) {
        self.publish(true);
        let result = fetch(&self.url).and_then(|body| newest(&body, &current_version()));
        let now = crate::actor::unix_ms();
        match result {
            Ok(available) => {
                self.saved.available = available.map(|u| (u.version, u.url));
                self.saved.last_checked_ms = Some(now);
                self.error = None;
            }
            Err(error) => {
                tracing::info!(%error, "the update check failed");
                self.error = Some(error);
                // A failed check counts too, so a server that is down is not asked every minute.
                self.saved.last_checked_ms = Some(now);
            }
        }
        if let Ok(json) = serde_json::to_vec(&self.saved)
            && let Err(e) = crate::sources::write_atomic(&self.file, &json)
        {
            tracing::warn!("could not save the update check: {e}");
        }
        self.publish(false);
    }

    /// How long until the next automatic check is due.
    fn due_in(&self) -> Option<Duration> {
        if !(self.supported && self.auto) {
            return None;
        }
        let last = self.saved.last_checked_ms?;
        let next = last.saturating_add(INTERVAL.as_millis() as i64);
        let left = next.saturating_sub(crate::actor::unix_ms()).max(0);
        Some(Duration::from_millis(left as u64))
    }

    fn run(mut self, rx: &Receiver<UpdateMsg>) {
        self.publish(false);
        loop {
            let wait = match (self.supported && self.auto, self.saved.last_checked_ms) {
                (false, _) => None,
                (true, None) => Some(Duration::ZERO),
                (true, Some(_)) => self.due_in(),
            };
            let message = match wait {
                Some(wait) => match rx.recv_timeout(wait) {
                    Ok(message) => Some(message),
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => None,
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return,
                },
                None => match rx.recv() {
                    Ok(message) => Some(message),
                    Err(_) => return,
                },
            };
            match message {
                None => self.check(),
                Some(UpdateMsg::CheckNow) => {
                    if self.supported {
                        self.check();
                    }
                }
                Some(UpdateMsg::Auto(on)) => {
                    if on != self.auto {
                        self.auto = on;
                        self.publish(false);
                    }
                }
            }
        }
    }
}

/// Starts the update thread; it publishes the `Update` slice at once.
pub(crate) fn spawn(
    shared: Arc<Shared>,
    url: String,
    data_dir: &std::path::Path,
    supported: bool,
    auto: bool,
) -> std::io::Result<Sender<UpdateMsg>> {
    let (tx, rx) = unbounded();
    let file = data_dir.join("update.json");
    let saved: Saved = std::fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let checker = Checker {
        shared,
        url,
        file,
        supported,
        auto,
        saved,
        version: 0,
        error: None,
    };
    std::thread::Builder::new()
        .name("jf-update".into())
        .spawn(move || checker.run(&rx))?;
    Ok(tx)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How a release is published on GitHub.
    #[derive(Clone, Copy)]
    enum Kind {
        /// A full release.
        Full,
        /// Marked as a pre-release.
        Pre,
        /// A draft (only people with push access see one).
        Draft,
    }
    use Kind::{Draft, Full, Pre};

    /// A releases list as GitHub's API gives it, with invented releases.
    fn list(releases: &[(&str, Kind)]) -> Vec<u8> {
        let releases: Vec<serde_json::Value> = releases
            .iter()
            .map(|(tag, kind)| {
                serde_json::json!({
                    "tag_name": tag,
                    "html_url": format!("https://github.com/ZodiaCALs/Jellyfesh/releases/tag/{tag}"),
                    "draft": matches!(kind, Draft),
                    "prerelease": matches!(kind, Pre),
                })
            })
            .collect();
        serde_json::to_vec(&releases).unwrap()
    }

    fn version(text: &str) -> semver::Version {
        semver::Version::parse(text).unwrap()
    }

    /// The version a build of `current` is offered from the list, or "nothing".
    fn offered(releases: &[(&str, Kind)], current: &str) -> String {
        newest(&list(releases), &version(current))
            .unwrap()
            .map_or_else(|| "nothing".into(), |update| update.version)
    }

    #[test]
    fn full_releases_are_0_1_0_or_later_without_a_pre_release_part() {
        for full in ["0.1.0", "0.1.1", "0.2.0", "0.10.3", "1.0.0", "0.1.0+build.5"] {
            assert!(is_full_release(&version(full)), "{full}");
        }
        for beta in [
            "0.0.0",
            "0.0.7",
            "0.0.10",
            "0.1.0-rc.1",
            "0.1.1-beta.1",
            "1.0.0-alpha",
        ] {
            assert!(!is_full_release(&version(beta)), "{beta}");
        }
    }

    #[test]
    fn a_beta_build_is_offered_the_newest_newer_release_pre_releases_included() {
        // The public beta, as before 0.1.0: every release was a pre-release.
        let body = list(&[
            ("v0.0.6", Pre),
            ("v0.0.8-beta.1", Pre),
            ("v0.0.7", Pre),
            ("nightly", Full),
        ]);
        let found = newest(&body, &version("0.0.7")).unwrap().unwrap();
        assert_eq!(found.version, "0.0.8-beta.1");
        assert!(found.url.ends_with("/v0.0.8-beta.1"));
        assert_eq!(offered(&[("v0.0.11", Pre), ("v0.0.10", Pre)], "0.0.10"), "0.0.11");
        // A release beats its own pre-releases; drafts never count.
        assert_eq!(
            offered(
                &[("v0.0.8-beta.1", Pre), ("v0.0.8", Pre), ("v0.1.0", Draft)],
                "0.0.7"
            ),
            "0.0.8"
        );
        // 0.1.0, the first full release, reaches the betas; text-models-1 is not a version.
        let after = [("text-models-1", Full), ("v0.1.0", Full), ("v0.0.10", Pre)];
        assert_eq!(offered(&after, "0.0.10"), "0.1.0");
        // A pre-release newer than that is offered to them as well.
        assert_eq!(
            offered(&[("v0.1.1-beta.1", Pre), ("v0.1.0", Full)], "0.0.10"),
            "0.1.1-beta.1"
        );
        // Nothing newer, or only older releases.
        assert_eq!(offered(&[("v0.0.7", Pre), ("0.0.5", Pre)], "0.0.7"), "nothing");
        // A pre-release of this version is older than it.
        assert_eq!(offered(&[("v0.0.7-rc.1", Pre)], "0.0.7"), "nothing");
    }

    #[test]
    fn a_pre_release_build_is_offered_pre_releases_and_its_full_release() {
        let beta = "0.1.1-beta.1";
        assert_eq!(
            offered(&[("v0.1.1-beta.2", Pre), ("v0.1.0", Full)], beta),
            "0.1.1-beta.2"
        );
        // The full release newer than the installed beta, which beats the pre-releases before it.
        assert_eq!(offered(&[("v0.1.1", Full)], beta), "0.1.1");
        assert_eq!(
            offered(
                &[("v0.1.1-beta.2", Pre), ("v0.1.1", Full), ("v0.1.1-beta.1", Pre)],
                beta
            ),
            "0.1.1"
        );
        // And a pre-release newer than that full release.
        assert_eq!(
            offered(&[("v0.1.2-beta.1", Pre), ("v0.1.1", Full)], beta),
            "0.1.2-beta.1"
        );
        // The full release before it is older.
        assert_eq!(
            offered(&[("v0.1.0", Full), ("v0.1.1-beta.1", Pre)], beta),
            "nothing"
        );
    }

    #[test]
    fn a_full_release_is_offered_only_newer_full_releases() {
        let installed = "0.1.0";
        assert_eq!(offered(&[("v0.1.1", Full), ("v0.1.0", Full)], installed), "0.1.1");
        // Pre-releases newer than it are skipped: marked so on GitHub with a pre-release part, a
        // pre-release part alone, or the mark alone.
        assert_eq!(offered(&[("v0.1.1-beta.1", Pre)], installed), "nothing");
        assert_eq!(offered(&[("v0.2.0-rc.1", Full)], installed), "nothing");
        assert_eq!(offered(&[("v0.1.2", Pre)], installed), "nothing");
        // The newest full release, even with newer pre-releases above it.
        let body = [
            ("v0.3.0-beta.1", Pre),
            ("v0.2.1", Pre),
            ("text-models-2", Full),
            ("v0.2.0", Full),
            ("v0.1.1-beta.1", Pre),
            ("v0.1.0", Full),
        ];
        let found = newest(&list(&body), &version(installed)).unwrap().unwrap();
        assert_eq!(found.version, "0.2.0");
        assert!(found.url.ends_with("/v0.2.0"));
        // Drafts, older releases and tags that are not versions never count.
        let none_newer = [
            ("v0.2.0", Draft),
            ("text-models-1", Full),
            ("v0.1.0", Full),
            ("v0.0.10", Pre),
        ];
        assert_eq!(offered(&none_newer, installed), "nothing");
        // So for every later full release.
        assert_eq!(
            offered(&[("v1.0.0-rc.1", Pre), ("v0.9.0", Full)], "0.5.3"),
            "0.9.0"
        );
        // A list without the pre-release mark still skips versions with a pre-release part.
        let unmarked =
            br#"[{"tag_name": "v0.2.0-beta.1", "html_url": "https://example.invalid/v0.2.0-beta.1"}]"#;
        assert_eq!(newest(unmarked, &version(installed)).unwrap(), None);
    }

    #[test]
    fn a_list_that_is_not_a_release_list_is_an_error() {
        let current = version("0.1.0");
        assert!(newest(b"not json", &current).is_err());
        assert!(newest(b"{}", &current).is_err());
    }
}
