//! Settings › Downloads › File Names (ADR-0034 §1): the name picker's words
//! for each part, tag and issue, and its draft. The parts, issues, edits and
//! preview are the core's (`jf_core::download_template`,
//! `edit_download_template`); a draft is saved only when the core says it is
//! valid, and one that is not stays on the page with its issue.

use jf_core::{
    DownloadTemplate, TemplateEdit, TemplateField, TemplateIssue, TemplatePart, TemplateSeparator,
};

/// The fields, in the order Settings offers them, with their names.
pub const FIELDS: [(TemplateField, &str); 8] = [
    (TemplateField::Artist, "Artist"),
    (TemplateField::AlbumArtist, "Album Artist"),
    (TemplateField::Album, "Album"),
    (TemplateField::Title, "Title"),
    (TemplateField::Track, "Track Number"),
    (TemplateField::Disc, "Disc Number"),
    (TemplateField::Year, "Year"),
    (TemplateField::Source, "Source"),
];

/// The folder break and the separators: their parts, the symbols on their
/// chips, and their names.
pub fn marks() -> [(TemplatePart, &'static str, &'static str); 4] {
    [
        (TemplatePart::Folder, "/", "Folder"),
        (TemplatePart::separator(TemplateSeparator::Space), "␣", "Space"),
        (TemplatePart::separator(TemplateSeparator::Dash), "-", "Dash"),
        (TemplatePart::separator(TemplateSeparator::Dot), ".", "Dot"),
    ]
}

/// The tags, in the order Settings lists them, with their names.
pub const TAGS: [&str; 10] = [
    "Title",
    "Artist",
    "Album",
    "Album Artist",
    "Track Number",
    "Disc Number",
    "Year",
    "Genre",
    "Cover",
    "Lyrics",
];

/// The tags' switches in [`TAGS`] order.
pub fn tag_values(tags: &jf_core::DownloadTags) -> [bool; 10] {
    [
        tags.title,
        tags.artist,
        tags.album,
        tags.album_artist,
        tags.track,
        tags.disc,
        tags.year,
        tags.genre,
        tags.cover,
        tags.lyrics,
    ]
}

/// Whether the tags' checkboxes change anything (ADR-0034 §3): converted
/// files always take the checked tags, original files only with Add Missing
/// Tags on. At Original quality with Add Missing Tags off no file gets a
/// tag, so Settings greys the checkboxes, as Jellyfesh Web does.
pub fn tags_apply(downloads: &jf_core::DownloadSettings) -> bool {
    downloads.quality != jf_core::DownloadQuality::Original || downloads.add_missing_tags
}

/// The tags with the one at `index` ([`TAGS`] order) set to `on`.
pub fn with_tag(mut tags: jf_core::DownloadTags, index: usize, on: bool) -> jf_core::DownloadTags {
    let slot = match index {
        0 => &mut tags.title,
        1 => &mut tags.artist,
        2 => &mut tags.album,
        3 => &mut tags.album_artist,
        4 => &mut tags.track,
        5 => &mut tags.disc,
        6 => &mut tags.year,
        7 => &mut tags.genre,
        8 => &mut tags.cover,
        _ => &mut tags.lyrics,
    };
    *slot = on;
    tags
}

/// How a part shows on its chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chip {
    /// A field: its name, to translate.
    Field(&'static str),
    /// A folder break or separator: its symbol, and its name for screen
    /// readers (to translate).
    Mark(&'static str, &'static str),
    /// Typed text, in quotes, as it is.
    Text(String),
}

pub fn chip(part: &TemplatePart) -> Chip {
    match part {
        TemplatePart::Field { field } => Chip::Field(
            FIELDS
                .iter()
                .find(|(f, _)| f == field)
                .map_or("", |(_, name)| name),
        ),
        TemplatePart::Text { text } => Chip::Text(format!("“{text}”")),
        mark => marks()
            .into_iter()
            .find(|(part, _, _)| part == mark)
            .map_or(Chip::Mark("?", ""), |(_, symbol, name)| Chip::Mark(symbol, name)),
    }
}

/// An issue's words (a message id, with the value of its `{field}`), and
/// whether it keeps the template from being saved.
pub fn issue_words(issue: &TemplateIssue) -> (&'static str, Option<String>, bool) {
    match issue {
        TemplateIssue::Empty => ("Add at least one part.", None, true),
        TemplateIssue::UnknownField { name } => (
            "Jellyfesh doesn’t know {field}.",
            Some(format!("{{{name}}}")),
            true,
        ),
        TemplateIssue::Unclosed => ("A { has no closing }.", None, true),
        TemplateIssue::EmptyFolder => ("A folder has no name: remove the extra /.", None, true),
        TemplateIssue::EndsWithFolder => (
            "The name ends with a folder: add a part after the last /.",
            None,
            true,
        ),
        TemplateIssue::NoTitle => ("Without the title, songs may get the same name.", None, false),
    }
}

/// The moves a chip's menu offers at `index` of `count` parts: Move Left,
/// Move Right.
pub fn moves(index: usize, count: usize) -> (bool, bool) {
    (index > 0, index + 1 < count)
}

/// The picker's draft: the template it shows, and the one last saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    text: String,
    saved: String,
}

impl Draft {
    pub fn new(saved: &str) -> Draft {
        Draft {
            text: saved.to_owned(),
            saved: saved.to_owned(),
        }
    }

    /// The template shown.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The template as the picker shows it.
    pub fn shown(&self) -> DownloadTemplate {
        jf_core::download_template(&self.text)
    }

    /// The saved template from the core's settings: it replaces the draft
    /// when it changed. True when the draft changed.
    pub fn follow(&mut self, saved: &str) -> bool {
        if saved == self.saved {
            return false;
        }
        self.saved = saved.to_owned();
        let changed = self.text != saved;
        self.text = saved.to_owned();
        changed
    }

    /// Shows text as it is typed, without saving it (Apply saves it).
    pub fn type_text(&mut self, text: String) {
        self.text = text;
    }

    /// Shows `next`; gives it to save when the core says it is valid and it
    /// is not the saved one already.
    pub fn change(&mut self, next: String) -> Option<String> {
        self.text = next;
        let valid = jf_core::download_template(&self.text).valid;
        (valid && self.text != self.saved).then(|| {
            self.saved = self.text.clone();
            self.text.clone()
        })
    }

    /// One edit of the picker (a button, or a chip's menu).
    pub fn edit(&mut self, edit: &TemplateEdit) -> Option<String> {
        let next = jf_core::edit_download_template(&self.text, edit);
        self.change(next)
    }

    /// Use Default, offered while the draft is not the default.
    pub fn is_default(&self) -> bool {
        self.text == default_template()
    }
}

/// The template when the person has not chosen one (Use Default).
pub fn default_template() -> String {
    jf_core::DownloadSettings::default().name_template
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: &str = "{album_artist}/{album}/{track} {title}";

    #[test]
    fn chips_name_each_part() {
        let shown: Vec<Chip> = jf_core::download_template(DEFAULT)
            .parts
            .iter()
            .map(chip)
            .collect();
        assert_eq!(
            shown,
            [
                Chip::Field("Album Artist"),
                Chip::Mark("/", "Folder"),
                Chip::Field("Album"),
                Chip::Mark("/", "Folder"),
                Chip::Field("Track Number"),
                Chip::Mark("␣", "Space"),
                Chip::Field("Title"),
            ]
        );
        assert_eq!(
            chip(&TemplatePart::Text { text: "Disc".into() }),
            Chip::Text("“Disc”".into())
        );
        assert_eq!(moves(0, 3), (false, true));
        assert_eq!(moves(2, 3), (true, false));
    }

    #[test]
    fn only_valid_drafts_are_saved() {
        let mut draft = Draft::new(DEFAULT);
        assert!(draft.is_default());
        // A folder break at the end: shown, not saved, until the next part comes.
        assert_eq!(
            draft.edit(&TemplateEdit::Add {
                part: TemplatePart::Folder
            }),
            None
        );
        assert_eq!(draft.text(), "{album_artist}/{album}/{track} {title}/");
        assert_eq!(draft.shown().issues, [TemplateIssue::EndsWithFolder]);
        assert_eq!(
            draft.edit(&TemplateEdit::Add {
                part: TemplatePart::field(TemplateField::Year)
            }),
            Some("{album_artist}/{album}/{track} {title}/{year}".into())
        );
        // Saved with a warning; and the settings coming back change nothing.
        assert_eq!(draft.shown().issues, [TemplateIssue::NoTitle]);
        assert!(!draft.follow("{album_artist}/{album}/{track} {title}/{year}"));
        // Typing shows its issue at once and saves nothing; Apply with an unknown field keeps it a draft.
        draft.type_text("{nope}/{title}".into());
        assert_eq!(
            draft.shown().issues[0],
            TemplateIssue::UnknownField { name: "nope".into() }
        );
        assert_eq!(draft.change("{nope}/{title}".into()), None);
        let (words, field, error) = issue_words(&draft.shown().issues[0]);
        assert_eq!(
            (words, field.as_deref(), error),
            ("Jellyfesh doesn’t know {field}.", Some("{nope}"), true)
        );
        // Settings changed elsewhere replace the draft.
        assert!(draft.follow(DEFAULT));
        assert_eq!(draft.text(), DEFAULT);
        assert_eq!(draft.change(DEFAULT.into()), None, "already saved");
    }

    #[test]
    fn the_tags_switch_one_at_a_time() {
        let all = jf_core::DownloadTags::default();
        assert_eq!(tag_values(&all), [true; 10]);
        let no_genre = with_tag(all, 7, false);
        assert!(!no_genre.genre && no_genre.title && no_genre.lyrics);
        assert!(!tag_values(&no_genre)[7]);
        assert_eq!(TAGS[7], "Genre");
        for (index, name) in TAGS.iter().enumerate() {
            let off = with_tag(all, index, false);
            assert_eq!(tag_values(&off).iter().filter(|on| !**on).count(), 1, "{name}");
        }
    }

    #[test]
    fn the_tags_apply_unless_original_files_are_kept_as_they_are() {
        use jf_core::DownloadQuality;
        let mut downloads = jf_core::DownloadSettings::default();
        assert_eq!(downloads.quality, DownloadQuality::Original);
        assert!(!downloads.add_missing_tags);
        assert!(!tags_apply(&downloads), "originals stay byte for byte: greyed");
        downloads.add_missing_tags = true;
        assert!(
            tags_apply(&downloads),
            "originals gain the checked tags they lack"
        );
        for quality in [
            DownloadQuality::High,
            DownloadQuality::Normal,
            DownloadQuality::Low,
        ] {
            downloads.quality = quality;
            downloads.add_missing_tags = false;
            assert!(
                tags_apply(&downloads),
                "{quality:?}: converted files take the checked tags"
            );
            downloads.add_missing_tags = true;
            assert!(tags_apply(&downloads), "{quality:?}");
        }
    }
}
