//! The core's log, when asked for, for the app on the C ABI (Windows).
//!
//! The Windows app keeps its own log (`app.log` in `%LOCALAPPDATA%\Jellyfesh\logs`,
//! `JF_LOG_DIR` moves it). The core's `tracing` lines, the plugins' among
//! them (target `jf_plugin`), go nowhere unless the person asks: with
//! `JF_LOG` set to a filter (`tracing-subscriber`'s `EnvFilter` syntax, such
//! as `info,jf_plugin=debug`), they go to `core.log` beside `app.log`. A log
//! over 5 MB starts again. Plugins never log secrets, and the host masks the
//! password fields of a login while it runs.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

/// The log's file name.
const FILE: &str = "core.log";
/// A log longer than this starts again.
const MAX_BYTES: u64 = 5 * 1024 * 1024;

/// Where the log goes and what it keeps, from `JF_LOG`, `JF_LOG_DIR` and
/// `LOCALAPPDATA`; `None` without a filter.
pub(crate) fn wanted(
    log: Option<&str>,
    dir: Option<&Path>,
    local_app_data: Option<&Path>,
) -> Option<(PathBuf, String)> {
    let filter = log.map(str::trim).filter(|f| !f.is_empty())?;
    let dir = match dir.filter(|d| !d.as_os_str().is_empty()) {
        Some(dir) => dir.to_path_buf(),
        None => local_app_data?.join("Jellyfesh").join("logs"),
    };
    Some((dir.join(FILE), filter.to_owned()))
}

/// Starts the log if `JF_LOG` asks for it; once per process. A log that
/// cannot be written is left out (the app runs as before).
pub(crate) fn start_from_env() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let log = var("JF_LOG").map(|v| v.to_string_lossy().into_owned());
        let dir = var("JF_LOG_DIR").map(PathBuf::from);
        let local = var("LOCALAPPDATA").map(PathBuf::from);
        let Some((path, filter)) = wanted(log.as_deref(), dir.as_deref(), local.as_deref()) else {
            return;
        };
        if let Ok(file) = open(&path)
            && tracing::subscriber::set_global_default(subscriber(&filter, file)).is_ok()
        {
            tracing::info!(version = env!("CARGO_PKG_VERSION"), filter = %filter, "the core's log starts");
        }
    });
}

/// The log file, appended to, or started again once it is over 5 MB.
fn open(path: &Path) -> std::io::Result<File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let full = std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES);
    if full {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
    } else {
        OpenOptions::new().create(true).append(true).open(path)
    }
}

/// Lines that pass `filter` (an invalid one keeps `info`), as text.
fn subscriber(filter: &str, file: File) -> impl tracing::Subscriber + Send + Sync + 'static {
    let filter = tracing_subscriber::EnvFilter::try_new(filter)
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_filter_starts_the_log_beside_the_apps() {
        let local = Path::new("/users/ann/AppData/Local");
        assert_eq!(wanted(None, None, Some(local)), None);
        assert_eq!(wanted(Some("  "), None, Some(local)), None);
        assert_eq!(
            wanted(Some("info,jf_plugin=debug"), None, Some(local)),
            Some((
                local.join("Jellyfesh").join("logs").join("core.log"),
                "info,jf_plugin=debug".to_owned()
            ))
        );
        // JF_LOG_DIR moves it, as it moves app.log.
        let moved = Path::new("/tmp/jf-logs");
        assert_eq!(
            wanted(Some("debug"), Some(moved), Some(local)),
            Some((moved.join("core.log"), "debug".to_owned()))
        );
        assert_eq!(wanted(Some("debug"), None, None), None, "nowhere to write");
    }

    #[test]
    fn plugin_lines_reach_the_file_as_the_filter_says() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logs").join(FILE);
        let file = open(&path).unwrap();
        tracing::subscriber::with_default(subscriber("warn,jf_plugin=debug", file), || {
            tracing::debug!(target: "jf_plugin", plugin = "org.example.music", "QR sign-in poll: status 801");
            tracing::debug!(target: "jf_core", "left out");
            tracing::warn!(target: "jf_core", "a warning");
        });
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("QR sign-in poll: status 801"), "{text}");
        assert!(text.contains("org.example.music"), "{text}");
        assert!(text.contains("a warning"), "{text}");
        assert!(!text.contains("left out"), "{text}");
        assert!(!text.contains('\u{1b}'), "no colours in a file: {text}");
        // Appended to; once over 5 MB it starts again.
        let before = text.len() as u64;
        drop(open(&path).unwrap());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), before);
        std::fs::write(&path, vec![b'x'; (MAX_BYTES + 1) as usize]).unwrap();
        drop(open(&path).unwrap());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    }
}
