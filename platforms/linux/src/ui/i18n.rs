//! Translations through gettext (`po/*.po`, compiled by build.rs), in the
//! language chosen in Settings › Appearance › Language or the system's
//! (ADR-0055; `logic::language`).
//!
//! The catalogue folder is, in order: `$JELLYFESH_LOCALEDIR`, the installed
//! `share/locale` next to the binary (`/app/share/locale` in the Flatpak,
//! `<prefix>/share/locale` for the tarball), or the build folder for
//! development runs.
//!
//! The language is read once, as the process starts: GLib decides then whether
//! GTK's own words are translated, and Pango for which language it picks the
//! shapes of Chinese and Japanese letters. So a new choice shows once the app
//! has started again, which [`restart`] does in place: the same process runs
//! the same executable anew, in the Flatpak's sandbox too.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gettextrs::{LocaleCategory, bind_textdomain_codeset, bindtextdomain, setlocale, textdomain};
use gtk::glib;
use gtk::prelude::*;

use crate::logic::comments::Ago;
use crate::logic::language::{self, Choice, Environment, Language, Plan, Reopen};

pub const DOMAIN: &str = "jellyfesh";
/// Hands the new process where the old one was.
const REOPEN: &str = "JELLYFESH_REOPEN";

/// How the process started.
#[derive(Debug)]
struct Started {
    choice: Choice,
    language: Language,
    /// Whether the C library writes dates in the language.
    dates: bool,
    /// What `LANGUAGE` was before the app changed it, for what it starts.
    languages: Option<OsString>,
    reopen: Option<Reopen>,
}

static STARTED: OnceLock<Started> = OnceLock::new();

thread_local! {
    /// Where the next process is to open, once this one has ended.
    static RESTART: RefCell<Option<Reopen>> = const { RefCell::new(None) };
    /// The choice kept in the file, read once.
    static CHOICE: Cell<Option<Choice>> = const { Cell::new(None) };
}

/// Sets the language and binds the catalogue. The first thing `main` does.
pub fn init() {
    let choice = choice();
    let plan = language::plan(choice, &environment());
    let languages = std::env::var_os("LANGUAGE");
    let dates = tell_the_c_library(&plan);
    // GTK would take the environment's locale again.
    gtk::disable_setlocale();
    let _ = STARTED.set(Started {
        choice,
        language: plan.language,
        dates,
        languages,
        reopen: std::env::var(REOPEN).ok().and_then(|t| Reopen::parse(&t)),
    });
    if let Some(dir) = locale_dir() {
        let _ = bindtextdomain(DOMAIN, dir);
    }
    let _ = bind_textdomain_codeset(DOMAIN, "UTF-8");
    let _ = textdomain(DOMAIN);
}

/// Has gettext and the C library use the plan's language; true when dates are
/// written its way. Where the computer has no locale of the language, its dates
/// are [`date`]'s to write, and its letters' shapes come from `LANGUAGE`: for
/// that the locale must be one without Chinese characters of its own.
#[allow(unsafe_code)]
fn tell_the_c_library(plan: &Plan) -> bool {
    // SAFETY: both change what the whole process reads without a lock. This runs
    // first in `main`, before GTK and the core start: there is no other thread yet.
    let set = |category: LocaleCategory, name: &str| unsafe { setlocale(category, name) };
    if let Some(languages) = &plan.languages {
        // SAFETY: as above.
        unsafe { std::env::set_var("LANGUAGE", languages) };
    }
    let system = set(LocaleCategory::LcAll, "");
    if plan.locales.is_empty() {
        return true;
    }
    let first = |category, names: &[&str]| names.iter().any(|name| set(category, name).is_some());
    let dates = first(LocaleCategory::LcTime, plan.locales);
    first(LocaleCategory::LcNumeric, plan.locales);
    first(LocaleCategory::LcCollate, plan.locales);
    if !first(LocaleCategory::LcCType, plan.locales) {
        first(LocaleCategory::LcCType, &["en_US.UTF-8"]);
    }
    let plain = system.is_none() || environment().is_plain();
    if !first(LocaleCategory::LcMessages, plan.locales) && plain {
        first(LocaleCategory::LcMessages, &language::translating());
    }
    dates
}

fn environment() -> Environment {
    let value = |key: &str| std::env::var(key).unwrap_or_default();
    Environment {
        languages: value("LANGUAGE"),
        locale: ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .map(|key| value(key))
            .find(|v| !v.trim().is_empty())
            .unwrap_or_default(),
    }
}

fn locale_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("JELLYFESH_LOCALEDIR").filter(|d| !d.is_empty()) {
        return Some(dir.into());
    }
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|p| p.join("share/locale")))
        .filter(|dir| dir.join("ja/LC_MESSAGES").join(format!("{DOMAIN}.mo")).is_file());
    installed.or_else(|| {
        let dev = PathBuf::from(concat!(env!("OUT_DIR"), "/locale"));
        dev.is_dir().then_some(dev)
    })
}

/// The language the app is in.
pub fn language() -> Language {
    STARTED.get().map_or(Language::English, |s| s.language)
}

// ---- The choice --------------------------------------------------------------------------

/// Where the app keeps the choice: a file of its own, because the core, which
/// has the settings, starts later (ADR-0055).
fn choice_file() -> Option<PathBuf> {
    jf_core::paths::default_data_dir().map(|dir| dir.join("language"))
}

/// The language chosen in Settings.
pub fn choice() -> Choice {
    CHOICE.with(|c| {
        c.get().unwrap_or_else(|| {
            let kept = choice_file()
                .and_then(|file| std::fs::read_to_string(file).ok())
                .map_or(Choice::System, |word| Choice::from_word(&word));
            c.set(Some(kept));
            kept
        })
    })
}

/// Keeps the language chosen in Settings, for the next start.
pub fn choose(choice: Choice) -> std::io::Result<()> {
    CHOICE.with(|c| c.set(Some(choice)));
    let Some(file) = choice_file() else {
        return Ok(());
    };
    if choice == Choice::System {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&file, choice.word())
}

/// Whether the choice is another than the one the app started with.
pub fn restart_due() -> bool {
    STARTED.get().is_some_and(|s| s.choice != choice())
}

// ---- Starting again ----------------------------------------------------------------------

/// Ends the app and starts it again where it was.
pub fn restart(place: Reopen) {
    RESTART.with(|r| *r.borrow_mut() = Some(place));
    if let Some(app) = gtk::gio::Application::default() {
        app.quit();
    }
}

/// Runs the app anew in this process, if [`restart`] asked for it: called once
/// the core has saved everything and the app has let go of its name. Returns
/// only when it was not asked, or cannot.
pub fn run_again() {
    use std::os::unix::process::CommandExt;
    let Some(place) = RESTART.with(|r| r.borrow_mut().take()) else {
        return;
    };
    // The file it started from, or after an update its old one, which Linux keeps
    // for as long as it runs.
    let own = std::env::current_exe().ok().filter(|exe| exe.is_file());
    let mut command = std::process::Command::new(own.as_deref().unwrap_or(Path::new("/proc/self/exe")));
    command.env(REOPEN, place.to_text());
    match STARTED.get().and_then(|s| s.languages.as_ref()) {
        Some(languages) => command.env("LANGUAGE", languages),
        None => command.env_remove("LANGUAGE"),
    };
    let error = command.exec();
    eprintln!("cannot start Jellyfesh again: {error}");
}

/// Where the app was before it started again, when it did.
pub fn reopened() -> Option<&'static Reopen> {
    STARTED.get()?.reopen.as_ref()
}

/// Gives a program the app opens (a browser) the languages of the system
/// instead of the app's own.
pub fn for_others(context: &impl IsA<gtk::gio::AppLaunchContext>) {
    match STARTED.get().and_then(|s| s.languages.as_ref()) {
        Some(languages) => context.setenv("LANGUAGE", languages),
        None => context.unsetenv("LANGUAGE"),
    }
    context.unsetenv(REOPEN);
}

// ---- Words -------------------------------------------------------------------------------

/// A day, as the language writes it.
pub fn date(day: &glib::DateTime) -> String {
    match STARTED.get() {
        Some(started) if !started.dates => started.language.date(day.year(), day.month(), day.day_of_month()),
        _ => day.format("%x").map(|s| s.to_string()).unwrap_or_default(),
    }
}

/// How long ago `time_ms` (ms since the epoch) was: "5 minutes ago", "3 hours ago",
/// "2 days ago"; the date after a month.
pub fn ago(ago: Ago, time_ms: i64) -> String {
    match ago {
        Ago::JustNow => tr("Just now"),
        Ago::Minutes(n) => trn("{n} minute ago", "{n} minutes ago", n),
        Ago::Hours(n) => trn("{n} hour ago", "{n} hours ago", n),
        Ago::Days(n) => trn("{n} day ago", "{n} days ago", n),
        Ago::Long => glib::DateTime::from_unix_local(time_ms.div_euclid(1_000))
            .map(|day| date(&day))
            .unwrap_or_default(),
    }
}

/// A translated message.
pub fn tr(msgid: &str) -> String {
    gettextrs::gettext(msgid)
}

/// A translated message with a context, for short words that translate
/// differently by use.
pub fn trc(context: &str, msgid: &str) -> String {
    gettextrs::pgettext(context, msgid)
}

/// A translated message for a count; `{n}` in it becomes the count, with
/// its thousands grouped ("1,204 songs").
pub fn trn(singular: &str, plural: &str, n: u64) -> String {
    let n32 = u32::try_from(n).unwrap_or(u32::MAX);
    gettextrs::ngettext(singular, plural, n32).replace("{n}", &crate::logic::format::count(n))
}

/// `tr` with `{name}` placeholders filled in.
pub fn trf(msgid: &str, args: &[(&str, &str)]) -> String {
    let mut s = tr(msgid);
    for (key, value) in args {
        s = s.replace(&format!("{{{key}}}"), value);
    }
    s
}
