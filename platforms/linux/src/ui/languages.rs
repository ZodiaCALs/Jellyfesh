//! Languages by the system's names: the ISO 639 names of iso-codes
//! (`<data dir>/iso-codes/json/iso_639-3.json`), in the system's language
//! through iso-codes' own catalogue (gettext domain `iso_639-3`). AI
//! Sorting's Language groups are named this way (docs/ui.md, "AI Sorting":
//! the platform's name for each language).

use std::cell::OnceCell;
use std::collections::HashMap;

use gtk::glib;

use crate::logic::aisorting::language_parts;

/// iso-codes' gettext domain for ISO 639-3 names (since iso-codes 4.0).
const DOMAIN: &str = "iso_639-3";

thread_local! {
    /// English names by two- and three-letter code, read once.
    static NAMES: OnceCell<HashMap<String, String>> = const { OnceCell::new() };
}

/// The system's name for a BCP 47 tag's language, in the system's
/// language, with the tag's script or region as written ("Chinese (Hant)");
/// `None` without iso-codes, or for a code it does not list.
pub fn name(tag: &str) -> Option<String> {
    let (code, rest) = language_parts(tag);
    let english = NAMES.with(|names| names.get_or_init(load).get(&code).cloned())?;
    let name = gettextrs::dgettext(DOMAIN, english.as_str());
    Some(match rest {
        Some(rest) => format!("{name} ({rest})"),
        None => name,
    })
}

/// The names of iso-codes' ISO 639-3 list, by `alpha_2` and `alpha_3`.
fn load() -> HashMap<String, String> {
    let _ = gettextrs::bind_textdomain_codeset(DOMAIN, "UTF-8");
    for dir in glib::system_data_dirs() {
        let Ok(bytes) = std::fs::read(dir.join("iso-codes/json/iso_639-3.json")) else {
            continue;
        };
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        let mut names = HashMap::new();
        for entry in json["639-3"].as_array().into_iter().flatten() {
            let Some(name) = entry["name"].as_str() else {
                continue;
            };
            for key in ["alpha_2", "alpha_3"] {
                if let Some(code) = entry[key].as_str() {
                    names.insert(code.to_owned(), name.to_owned());
                }
            }
        }
        return names;
    }
    HashMap::new()
}
