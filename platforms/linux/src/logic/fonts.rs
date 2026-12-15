//! The interface font (ADR-0039): Customize's Typeface is a font setting
//! (`"format": "font"`, plugin API 1.6) whose value is one of its presets
//! (System, Rounded, Serif, Monospaced) or the family name of a font on
//! this computer. The picker offers the presets, then every family Pango
//! knows (fontconfig's), searchable; the look applies a family only while
//! it is installed, else the system font stands in.

/// The longest family name a font setting holds (plugin API 1.6:
/// `jf_plugin_model::schema::MAX_FONT_NAME`).
pub const MAX_FONT_NAME: usize = 128;

/// One choice in the font picker: the value kept and what it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontChoice {
    /// A preset's id, or a family name.
    pub value: String,
    /// The preset's title, or the family name.
    pub title: String,
    /// A family (drawn in itself), not a preset.
    pub family: bool,
}

/// The picker's choices: the presets in the schema's order, then the
/// families (sorted without case, each once, none longer than a setting
/// may hold), filtered by `query` (any part of the title, without case).
pub fn choices(presets: &[(String, String)], families: &[String], query: &str) -> Vec<FontChoice> {
    let mut out: Vec<FontChoice> = presets
        .iter()
        .map(|(value, title)| FontChoice {
            value: value.clone(),
            title: title.clone(),
            family: false,
        })
        .collect();
    let mut names: Vec<&str> = families
        .iter()
        .map(|f| f.trim())
        .filter(|f| !f.is_empty() && f.chars().count() <= MAX_FONT_NAME)
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by_key(|n| n.to_lowercase());
    out.extend(names.into_iter().map(|name| FontChoice {
        value: name.to_owned(),
        title: name.to_owned(),
        family: true,
    }));
    let wanted = query.trim().to_lowercase();
    if wanted.is_empty() {
        return out;
    }
    out.into_iter()
        .filter(|c| c.title.to_lowercase().contains(&wanted))
        .collect()
}

/// The title of a value: its preset's, else the family name.
pub fn title(value: &str, presets: &[(String, String)]) -> String {
    presets
        .iter()
        .find(|(v, _)| v == value)
        .map_or_else(|| value.to_owned(), |(_, t)| t.clone())
}

/// Whether `family` is one of `installed` (Pango's names, compared without
/// case, as fontconfig matches them).
pub fn installed(family: &str, installed: &[String]) -> bool {
    let wanted = family.trim().to_lowercase();
    installed.iter().any(|f| f.trim().to_lowercase() == wanted)
}

/// A family name as a GTK CSS string (`"Avenir Next"`).
pub fn css_family(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presets() -> Vec<(String, String)> {
        [
            ("system", "System"),
            ("rounded", "Rounded"),
            ("serif", "Serif"),
            ("mono", "Monospaced"),
        ]
        .iter()
        .map(|(v, t)| ((*v).to_owned(), (*t).to_owned()))
        .collect()
    }

    #[test]
    fn presets_then_families_sorted_once() {
        let families = [
            "Noto Sans",
            "cantarell",
            "Cantarell",
            "  ",
            "Adwaita Mono",
            &"x".repeat(129),
        ]
        .map(str::to_owned)
        .to_vec();
        let all = choices(&presets(), &families, "");
        let values: Vec<&str> = all.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(
            values,
            [
                "system",
                "rounded",
                "serif",
                "mono",
                "Adwaita Mono",
                "cantarell",
                "Noto Sans"
            ]
        );
        assert!(!all[0].family && all[4].family);
    }

    #[test]
    fn search_finds_any_part_of_the_name() {
        let families = ["Noto Serif", "Inter"].map(str::to_owned).to_vec();
        let titles = |q: &str| -> Vec<String> {
            choices(&presets(), &families, q)
                .into_iter()
                .map(|c| c.title)
                .collect()
        };
        assert_eq!(titles("SERIF"), ["Serif", "Noto Serif"]);
        assert_eq!(titles("int"), ["Inter"]);
        assert!(titles("zzz").is_empty());
    }

    #[test]
    fn titles_installed_and_css() {
        assert_eq!(title("serif", &presets()), "Serif");
        assert_eq!(title("Inter", &presets()), "Inter");
        let have = ["Inter".to_owned()];
        assert!(installed("inter ", &have));
        assert!(!installed("Avenir Next", &have));
        assert_eq!(css_family(r#"My "Font""#), r#""My \"Font\"""#);
    }
}
