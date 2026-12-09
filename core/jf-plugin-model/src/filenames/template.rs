//! A File Names template as parts (ADR-0034 §1): the fields, folder breaks
//! and separators the name picker shows as chips, so a template can be read
//! into parts, changed part by part and written back.
//!
//! * [`parse`] reads a template into [`Part`]s: fields (`{title}`), folder
//!   breaks (`/`, or `\` as [`super::render`] reads it), the picker's
//!   separators (a space, `" - "` and `.`), and any other text as it was
//!   typed. Unknown fields and a `{` without its `}` stay text, as they do in
//!   the names.
//! * [`build`] writes parts back: `build(&parse(t)) == t` for every template
//!   without `\`, which becomes `/`.
//! * [`check`] says what is wrong with a template ([`Issue`]): errors, which
//!   the apps do not save, and one warning.
//! * [`edit`] adds, removes or moves one part ([`Edit`]): what the picker's
//!   buttons do.
//! * [`album_folder`] says whether the template gives each album a folder
//!   of its own (where Save Cover Image puts `cover.jpg`).

use serde::{Deserialize, Serialize};

use super::DEFAULT_TEMPLATE;

/// A field a template fills in, written `{name}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Artist,
    AlbumArtist,
    Album,
    Title,
    Track,
    Disc,
    Year,
    Source,
}

impl Field {
    /// Every field, in the order Settings offers them ([`super::FIELDS`]).
    pub const ALL: [Field; 8] = [
        Field::Artist,
        Field::AlbumArtist,
        Field::Album,
        Field::Title,
        Field::Track,
        Field::Disc,
        Field::Year,
        Field::Source,
    ];

    /// Its name in a template: `album_artist` for `{album_artist}`.
    pub fn name(self) -> &'static str {
        match self {
            Field::Artist => "artist",
            Field::AlbumArtist => "album_artist",
            Field::Album => "album",
            Field::Title => "title",
            Field::Track => "track",
            Field::Disc => "disc",
            Field::Year => "year",
            Field::Source => "source",
        }
    }

    /// The field written `{name}`, if there is one (names are lowercase).
    pub fn from_name(name: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|field| field.name() == name)
    }
}

/// What the picker puts between parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Separator {
    /// A space.
    Space,
    /// `" - "`.
    Dash,
    /// `.`.
    Dot,
}

impl Separator {
    /// Every separator, in the order the picker offers them.
    pub const ALL: [Separator; 3] = [Separator::Space, Separator::Dash, Separator::Dot];

    /// What it writes.
    pub fn text(self) -> &'static str {
        match self {
            Separator::Space => " ",
            Separator::Dash => " - ",
            Separator::Dot => ".",
        }
    }
}

/// One part of a template.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Part {
    Field {
        field: Field,
    },
    /// `/`: what follows is inside a folder named by what comes before.
    Folder,
    Separator {
        separator: Separator,
    },
    /// Any other text, as it was typed: the picker shows it, moves and
    /// removes it, but only the text field adds it.
    Text {
        text: String,
    },
}

impl Part {
    /// A field's part.
    pub fn field(field: Field) -> Part {
        Part::Field { field }
    }

    /// A separator's part.
    pub fn separator(separator: Separator) -> Part {
        Part::Separator { separator }
    }

    /// Whether it names something (a field or text), as separators and
    /// folder breaks alone do not.
    fn names(&self) -> bool {
        matches!(self, Part::Field { .. } | Part::Text { .. })
    }
}

/// What is wrong with a template. All but [`Issue::NoTitle`] are errors:
/// the apps keep such a template as a draft and do not save it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Issue {
    /// Nothing names the file: no field and no text.
    Empty,
    /// `{name}` is not one of the fields (it would stay in the names as it
    /// was typed).
    UnknownField { name: String },
    /// A `{` without its `}`.
    Unclosed,
    /// A folder with no name: the template starts with `/`, or has `//`.
    EmptyFolder,
    /// Nothing after the last `/`, so a folder's name would name the file.
    EndsWithFolder,
    /// A warning: the file's name has no `{title}`, so songs may get the
    /// same name (and " (2)").
    NoTitle,
}

impl Issue {
    /// Whether the template must not be saved with it.
    pub fn is_error(&self) -> bool {
        !matches!(self, Issue::NoTitle)
    }
}

/// One change the picker makes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Edit {
    /// Adds a part at the end.
    Add { part: Part },
    /// Removes the part at `index` (nothing when there is none).
    Remove { index: usize },
    /// Moves the part at `from` so that it ends up at `to` (nothing when
    /// either is past the end).
    Move { from: usize, to: usize },
}

/// A template as the name picker shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub parts: Vec<Part>,
    /// Errors first, then the warning.
    pub issues: Vec<Issue>,
    /// It can be saved: no issue but the warning.
    pub valid: bool,
    /// One song's path with it ([`super::preview`]); empty while it has no
    /// part.
    pub preview: String,
}

/// `template` as the name picker shows it: its parts, its issues, whether
/// it can be saved and the live preview.
pub fn show(template: &str) -> Shown {
    let issues = check(template);
    Shown {
        parts: parse(template),
        valid: issues.iter().all(|issue| !issue.is_error()),
        preview: if issues.contains(&Issue::Empty) {
            String::new()
        } else {
            super::preview(template)
        },
        issues,
    }
}

/// The parts of `template`, with the issues found while reading it.
fn scan(template: &str) -> (Vec<Part>, Vec<Issue>) {
    fn flush(text: &mut String, parts: &mut Vec<Part>) {
        if !text.is_empty() {
            parts.push(Part::Text {
                text: std::mem::take(text),
            });
        }
    }
    let mut parts = Vec::new();
    let mut issues = Vec::new();
    let mut text = String::new();
    let mut rest = template;
    while let Some(c) = rest.chars().next() {
        let part = if c == '/' || c == '\\' {
            Some((Part::Folder, 1))
        } else if rest.starts_with(Separator::Dash.text()) {
            Some((Part::separator(Separator::Dash), Separator::Dash.text().len()))
        } else if c == ' ' {
            Some((Part::separator(Separator::Space), 1))
        } else if c == '.' {
            Some((Part::separator(Separator::Dot), 1))
        } else if c == '{' {
            match rest[1..].find('}') {
                Some(close) => {
                    let name = &rest[1..1 + close];
                    match Field::from_name(name) {
                        Some(field) => Some((Part::field(field), close + 2)),
                        None => {
                            issues.push(Issue::UnknownField {
                                name: name.to_owned(),
                            });
                            text.push_str(&rest[..close + 2]);
                            rest = &rest[close + 2..];
                            continue;
                        }
                    }
                }
                None => {
                    issues.push(Issue::Unclosed);
                    text.push_str(rest);
                    rest = "";
                    continue;
                }
            }
        } else {
            None
        };
        match part {
            Some((part, len)) => {
                flush(&mut text, &mut parts);
                parts.push(part);
                rest = &rest[len..];
            }
            None => {
                text.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    flush(&mut text, &mut parts);
    (parts, issues)
}

/// The parts of `template`, in order. Unknown fields and an unclosed `{`
/// are text, as the names keep them.
pub fn parse(template: &str) -> Vec<Part> {
    scan(template).0
}

/// The template the parts make.
pub fn build(parts: &[Part]) -> String {
    let mut out = String::new();
    for part in parts {
        match part {
            Part::Field { field } => {
                out.push('{');
                out.push_str(field.name());
                out.push('}');
            }
            Part::Folder => out.push('/'),
            Part::Separator { separator } => out.push_str(separator.text()),
            Part::Text { text } => out.push_str(text),
        }
    }
    out
}

/// The parts between folder breaks: the folders, then the file's name.
fn segments(parts: &[Part]) -> Vec<&[Part]> {
    parts.split(|part| *part == Part::Folder).collect()
}

/// What is wrong with `template`, errors before the warning; nothing when it
/// can be saved as it is.
pub fn check(template: &str) -> Vec<Issue> {
    let (parts, found) = scan(template);
    if !parts.iter().any(Part::names) {
        let mut issues = vec![Issue::Empty];
        issues.extend(found);
        return dedup(issues);
    }
    let mut issues = found;
    let segments = segments(&parts);
    let (file, folders) = segments.split_last().expect("split gives at least one part");
    if folders.iter().any(|folder| !folder.iter().any(Part::names)) {
        issues.push(Issue::EmptyFolder);
    }
    if !file.iter().any(Part::names) {
        issues.push(Issue::EndsWithFolder);
    } else if !file.contains(&Part::field(Field::Title)) {
        issues.push(Issue::NoTitle);
    }
    dedup(issues)
}

/// Each issue once, in the order found.
fn dedup(issues: Vec<Issue>) -> Vec<Issue> {
    let mut seen: Vec<Issue> = Vec::with_capacity(issues.len());
    for issue in issues {
        if !seen.contains(&issue) {
            seen.push(issue);
        }
    }
    seen
}

/// `template` with one part added, removed or moved.
pub fn edit(template: &str, edit: &Edit) -> String {
    let mut parts = parse(template);
    match edit {
        Edit::Add { part } => parts.push(part.clone()),
        Edit::Remove { index } => {
            if *index < parts.len() {
                parts.remove(*index);
            }
        }
        Edit::Move { from, to } => {
            if *from < parts.len() && *to < parts.len() {
                let part = parts.remove(*from);
                parts.insert(*to, part);
            }
        }
    }
    build(&parts)
}

/// Whether each album gets a folder of its own: a folder of the template
/// (not the file's name) uses `{album}`. Folders that would have no name are
/// left out, as [`super::render`] leaves them out; an empty template is the
/// default one.
pub fn album_folder(template: &str) -> bool {
    let template = if template.trim().is_empty() {
        DEFAULT_TEMPLATE
    } else {
        template
    };
    let parts = parse(template);
    let named: Vec<&[Part]> = segments(&parts)
        .into_iter()
        .filter(|segment| segment.iter().any(Part::names))
        .collect();
    let Some((_, folders)) = named.split_last() else {
        return false;
    };
    folders
        .iter()
        .any(|folder| folder.contains(&Part::field(Field::Album)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(field: Field) -> Part {
        Part::field(field)
    }

    fn s(separator: Separator) -> Part {
        Part::separator(separator)
    }

    fn text(text: &str) -> Part {
        Part::Text { text: text.into() }
    }

    #[test]
    fn the_field_names_are_the_templates() {
        let names: Vec<&str> = Field::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(names, super::super::FIELDS);
        for field in Field::ALL {
            assert_eq!(Field::from_name(field.name()), Some(field));
        }
        assert_eq!(Field::from_name("Title"), None, "names are lowercase");
        assert_eq!(Field::from_name(""), None);
    }

    #[test]
    fn templates_parse_into_parts() {
        use Field::*;
        use Separator::*;
        let table: &[(&str, Vec<Part>)] = &[
            (
                DEFAULT_TEMPLATE,
                vec![
                    f(AlbumArtist),
                    Part::Folder,
                    f(Album),
                    Part::Folder,
                    f(Track),
                    s(Space),
                    f(Title),
                ],
            ),
            ("{artist} - {title}", vec![f(Artist), s(Dash), f(Title)]),
            ("{track}.{title}", vec![f(Track), s(Dot), f(Title)]),
            (
                "{disc}-{track} {title}",
                vec![f(Disc), text("-"), f(Track), s(Space), f(Title)],
            ),
            (
                "Disc {disc}/{title}",
                vec![text("Disc"), s(Space), f(Disc), Part::Folder, f(Title)],
            ),
            (
                "({year}) {album}",
                vec![text("("), f(Year), text(")"), s(Space), f(Album)],
            ),
            ("a\\b", vec![text("a"), Part::Folder, text("b")]),
            ("  - ", vec![s(Space), s(Dash)]),
            ("{source}…", vec![f(Source), text("…")]),
            ("東京/{title}", vec![text("東京"), Part::Folder, f(Title)]),
            ("", vec![]),
        ];
        for (template, parts) in table {
            assert_eq!(&parse(template), parts, "{template:?}");
        }
    }

    #[test]
    fn unknown_fields_and_unclosed_braces_stay_text() {
        assert_eq!(
            parse("{album}/{nope} {title}"),
            [
                f(Field::Album),
                Part::Folder,
                text("{nope}"),
                s(Separator::Space),
                f(Field::Title)
            ]
        );
        assert_eq!(parse("{Title}"), [text("{Title}")], "names are lowercase");
        assert_eq!(parse("{title"), [text("{title")]);
        assert_eq!(parse("x{}y"), [text("x{}y")]);
        assert_eq!(
            parse("{tr{title}}"),
            [text("{tr{title}}")],
            "the first }} closes, as the names read it"
        );
    }

    #[test]
    fn building_writes_the_parts_back() {
        use Field::*;
        use Separator::*;
        assert_eq!(
            build(&[
                f(AlbumArtist),
                Part::Folder,
                f(Album),
                Part::Folder,
                f(Track),
                s(Space),
                f(Title)
            ]),
            DEFAULT_TEMPLATE
        );
        assert_eq!(build(&[f(Artist), s(Dash), f(Title)]), "{artist} - {title}");
        assert_eq!(build(&[f(Track), s(Dot), f(Title)]), "{track}.{title}");
        assert_eq!(build(&[text("Disc"), s(Space), f(Disc)]), "Disc {disc}");
        assert_eq!(build(&[]), "");
    }

    #[test]
    fn templates_and_parts_round_trip() {
        for template in [
            DEFAULT_TEMPLATE,
            "{artist} - {title}",
            "{source}/{year}/{disc}-{track} {title}",
            "{album}/{nope} {title}",
            "{title",
            "Disc {disc}/{track}. {title}",
            "  {title}  ",
            "a//b/",
            "東京 {title}…",
            "",
        ] {
            assert_eq!(build(&parse(template)), template, "{template:?}");
            let parts = parse(template);
            assert_eq!(parse(&build(&parts)), parts, "{template:?}");
        }
        assert_eq!(build(&parse("a\\b\\{title}")), "a/b/{title}", "\\ becomes /");
        // Every sequence of the picker's own parts survives the trip.
        let picker: Vec<Part> = Field::ALL
            .into_iter()
            .map(f)
            .chain(Separator::ALL.into_iter().map(s))
            .chain([Part::Folder])
            .collect();
        for a in &picker {
            for b in &picker {
                for c in &picker {
                    let parts = vec![a.clone(), b.clone(), c.clone()];
                    assert_eq!(parse(&build(&parts)), parts, "{parts:?}");
                }
            }
        }
    }

    #[test]
    fn checks_find_what_is_wrong() {
        use Issue::*;
        let table: &[(&str, &[Issue])] = &[
            (DEFAULT_TEMPLATE, &[]),
            ("{artist} - {title}", &[]),
            ("Music/{artist}/{title}", &[]),
            ("", &[Empty]),
            ("   ", &[Empty]),
            (" - /.", &[Empty]),
            ("{nope}", &[UnknownField { name: "nope".into() }, NoTitle]),
            (
                "{album}/{nope} {title} {nope}",
                &[UnknownField { name: "nope".into() }],
            ),
            ("{artist}/{title", &[Unclosed, NoTitle]),
            ("/{title}", &[EmptyFolder]),
            ("{artist}//{title}", &[EmptyFolder]),
            ("{artist}/ - /{title}", &[EmptyFolder]),
            ("{artist}/", &[EndsWithFolder]),
            ("{artist}/{album}/ ", &[EndsWithFolder]),
            ("{album}/{track}", &[NoTitle]),
            ("{title}/{album}", &[NoTitle]),
        ];
        for (template, issues) in table {
            assert_eq!(&check(template), issues, "{template:?}");
        }
        assert!(Empty.is_error() && Unclosed.is_error() && EndsWithFolder.is_error());
        assert!(!NoTitle.is_error(), "a warning: it can be saved");
    }

    #[test]
    fn edits_add_remove_and_move_parts() {
        let add = |template: &str, part: Part| edit(template, &Edit::Add { part });
        // Building the default template from nothing, as the picker does.
        let mut template = String::new();
        for part in [
            f(Field::AlbumArtist),
            Part::Folder,
            f(Field::Album),
            Part::Folder,
            f(Field::Track),
            s(Separator::Space),
            f(Field::Title),
        ] {
            template = add(&template, part);
        }
        assert_eq!(template, DEFAULT_TEMPLATE);
        // A folder break added at the end is kept until the next part comes.
        assert_eq!(add("{artist}", Part::Folder), "{artist}/");
        assert_eq!(add("{artist}/", f(Field::Title)), "{artist}/{title}");

        assert_eq!(
            edit(DEFAULT_TEMPLATE, &Edit::Remove { index: 4 }),
            "{album_artist}/{album}/ {title}"
        );
        assert_eq!(edit("{title}", &Edit::Remove { index: 0 }), "");
        assert_eq!(
            edit("{title}", &Edit::Remove { index: 5 }),
            "{title}",
            "nothing there"
        );
        // Move Left and Move Right.
        assert_eq!(
            edit("{artist} - {title}", &Edit::Move { from: 2, to: 0 }),
            "{title}{artist} - "
        );
        assert_eq!(
            edit("{track} {title}", &Edit::Move { from: 0, to: 1 }),
            " {track}{title}"
        );
        assert_eq!(
            edit("{track} {title}", &Edit::Move { from: 0, to: 2 }),
            " {title}{track}"
        );
        assert_eq!(
            edit("{title}", &Edit::Move { from: 0, to: 3 }),
            "{title}",
            "past the end"
        );
        // Text typed in the field moves and goes like any part; \ becomes /.
        assert_eq!(
            edit("Disc {disc}\\{title}", &Edit::Remove { index: 0 }),
            " {disc}/{title}"
        );
    }

    #[test]
    fn albums_have_folders_when_a_folder_uses_the_album() {
        for (template, album) in [
            (DEFAULT_TEMPLATE, true),
            ("", true),
            ("{album}/{title}", true),
            ("{album_artist}/{album} ({year})/{disc}/{track} {title}", true),
            ("{album}/{artist}/{title}", true),
            ("{artist}/{title}", false),
            ("{artist}/{album} - {title}", false),
            ("{album} - {title}", false),
            ("{artist}/{album}/", false),
            ("{year}/{title}", false),
        ] {
            assert_eq!(album_folder(template), album, "{template:?}");
        }
    }

    #[test]
    fn the_picker_shows_parts_issues_and_the_preview() {
        let shown = show(DEFAULT_TEMPLATE);
        assert_eq!(shown.parts, parse(DEFAULT_TEMPLATE));
        assert!(shown.valid && shown.issues.is_empty());
        assert_eq!(shown.preview, "Album Artist/Album/01 Title.flac");
        let warned = show("{album}/{track}");
        assert_eq!((warned.valid, warned.issues), (true, vec![Issue::NoTitle]));
        let wrong = show("{artist}/");
        assert_eq!((wrong.valid, wrong.preview.as_str()), (false, "Artist.flac"));
        let empty = show("");
        assert_eq!((empty.valid, empty.preview.as_str()), (false, ""));
        assert_eq!(
            serde_json::to_string(&show("{title}")).unwrap(),
            r#"{"parts":[{"kind":"field","field":"title"}],"issues":[],"valid":true,"preview":"Title.flac"}"#
        );
    }

    #[test]
    fn parts_and_issues_have_json_shapes_for_the_web() {
        assert_eq!(
            serde_json::to_string(&parse("{album_artist}/ - .x")).unwrap(),
            r#"[{"kind":"field","field":"album_artist"},{"kind":"folder"},{"kind":"separator","separator":"dash"},{"kind":"separator","separator":"dot"},{"kind":"text","text":"x"}]"#
        );
        assert_eq!(
            serde_json::to_string(&check("{nope}/")).unwrap(),
            r#"[{"kind":"unknown_field","name":"nope"},{"kind":"ends_with_folder"}]"#
        );
        let edit: Edit = serde_json::from_str(r#"{"kind":"move","from":2,"to":0}"#).unwrap();
        assert_eq!(edit, Edit::Move { from: 2, to: 0 });
        let add: Edit =
            serde_json::from_str(r#"{"kind":"add","part":{"kind":"field","field":"title"}}"#).unwrap();
        assert_eq!(
            add,
            Edit::Add {
                part: f(Field::Title)
            }
        );
    }
}
