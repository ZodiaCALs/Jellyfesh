//! Navigation (docs/ui.md, "Navigation"; ADR-0023): Jellyfesh Web's
//! layout. From 761 px wide, the floating sidebar panel lists the library's
//! places, a separator, Search and Sources, with Open Files… and Settings at
//! its foot; up to 760 px, the phone tabs Home · Library · Search · Sources ·
//! Settings, where Library switches between the library's places.
//!
//! The order of the places is the look's (ADR-0020), from the core; this
//! module only says which section each tab and row stands for. For You
//! (v0.0.10), which the look does not place, follows Home in the sidebar;
//! on phones it is a section of Home.
//!
//! From v0.1.2 (ADR-0050) the wide layout has the same places in one of
//! three views: the sidebar panel, a bar along the top with the search
//! field, or a rail of icons.

use jf_core::Place;

use crate::logic::motion::Side;

/// The widest window (px) with the phone layout; from one pixel more the
/// sidebar panel shows (the web's `max-width: 760px`).
pub const PHONE_MAX_WIDTH: u32 = 760;

/// The breakpoint condition for the phone layout (libadwaita syntax).
pub fn phone_condition() -> String {
    format!("max-width: {PHONE_MAX_WIDTH}px")
}

/// A place the window shows: the sidebar's rows, the foot's Settings, and
/// the pages the phone tabs open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Home,
    ForYou,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Downloads,
    Search,
    Sources,
    Settings,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::Home,
        Section::ForYou,
        Section::Albums,
        Section::Artists,
        Section::Songs,
        Section::Playlists,
        Section::Favourites,
        Section::Downloads,
        Section::Search,
        Section::Sources,
        Section::Settings,
    ];

    /// Its name in scripted entry points and widget names.
    pub fn tag(self) -> &'static str {
        match self {
            Section::Home => "home",
            Section::ForYou => "foryou",
            Section::Albums => "albums",
            Section::Artists => "artists",
            Section::Songs => "songs",
            Section::Playlists => "playlists",
            Section::Favourites => "favourites",
            Section::Downloads => "downloads",
            Section::Search => "search",
            Section::Sources => "sources",
            Section::Settings => "settings",
        }
    }

    pub fn from_tag(tag: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.tag() == tag)
    }

    /// Its glyph (`ui::widgets::glyph`), as the web's icons.
    pub fn glyph(self) -> &'static str {
        match self {
            Section::Home => "home",
            Section::ForYou => "spark",
            Section::Albums => "album",
            Section::Artists => "artist",
            Section::Songs => "song",
            Section::Playlists => "playlist",
            Section::Favourites => "heart",
            Section::Downloads => "download",
            Section::Search => "search",
            Section::Sources => "sources",
            Section::Settings => "settings",
        }
    }

    /// The library's places, before the separator.
    pub fn is_library(self) -> bool {
        !matches!(self, Section::Search | Section::Sources | Section::Settings)
    }

    /// The places the phone layout's Library tab switches between.
    pub fn in_library_tab(self) -> bool {
        LIBRARY_SWITCHER.contains(&self)
    }

    /// The section for one of the look's places.
    pub fn of(place: Place) -> Section {
        match place {
            Place::Home => Section::Home,
            Place::Albums => Section::Albums,
            Place::Artists => Section::Artists,
            Place::Songs => Section::Songs,
            Place::Playlists => Section::Playlists,
            Place::Favourites => Section::Favourites,
            Place::Search => Section::Search,
            Place::Sources => Section::Sources,
        }
    }
}

/// What the Library tab switches between, in order (docs/ui.md).
pub const LIBRARY_SWITCHER: [Section; 6] = [
    Section::Albums,
    Section::Artists,
    Section::Songs,
    Section::Playlists,
    Section::Favourites,
    Section::Downloads,
];

/// The sidebar's rows above its foot, in order: the look's places (each
/// once), with For You after Home (first without it) and Downloads after
/// the last of the library's (the look has no place for either), and a
/// separator before Search or Sources where one follows a library place
/// (`true` at that index).
pub fn sidebar(places: &[Place]) -> Vec<(Section, bool)> {
    let mut sections: Vec<Section> = Vec::new();
    for p in places {
        let s = Section::of(*p);
        if !sections.contains(&s) {
            sections.push(s);
        }
    }
    let home = sections.iter().position(|s| *s == Section::Home);
    sections.insert(home.map_or(0, |i| i + 1), Section::ForYou);
    let last_library = sections.iter().rposition(|s| s.is_library());
    match last_library {
        Some(i) => sections.insert(i + 1, Section::Downloads),
        None => sections.insert(0, Section::Downloads),
    }
    let mut rows: Vec<(Section, bool)> = Vec::with_capacity(sections.len());
    for (i, s) in sections.iter().enumerate() {
        let separated = !s.is_library() && i > 0 && sections[i - 1].is_library();
        rows.push((*s, separated));
    }
    rows
}

/// The places in the Top Bar, in order: the sidebar's, but for Search, for
/// which the bar has its field.
pub fn top_bar(places: &[Place]) -> Vec<Section> {
    sidebar(places)
        .into_iter()
        .map(|(section, _)| section)
        .filter(|s| *s != Section::Search)
        .collect()
}

/// Whether the Top Bar has the search field: while the look keeps Search.
pub fn has_search_field(places: &[Place]) -> bool {
    places.contains(&Place::Search)
}

/// The Top Bar's search field at its widest, and how much of that it gives
/// up before the places' names fold away.
pub const SEARCH_FIELD_MAX: i32 = 320;
pub const SEARCH_FIELD_MIN: i32 = 200;
/// The least field, in the narrowest windows that have the bar, where even
/// the icons leave less than that.
pub const SEARCH_FIELD_LEAST: i32 = 96;

/// How the Top Bar shares the room its other parts leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopBarFit {
    /// The places show their names, all of them or none.
    pub names: bool,
    /// The search field's width (0 without one).
    pub search: i32,
}

/// The places and the field in `room` px: `named` and `folded` are the
/// places' widths with their names and as icons alone.
pub fn top_bar_fit(room: i32, named: i32, folded: i32, search: bool) -> TopBarFit {
    let least = if search { SEARCH_FIELD_MIN } else { 0 };
    let names = room - named >= least;
    let left = room - if names { named } else { folded };
    TopBarFit {
        names,
        search: if search {
            left.clamp(SEARCH_FIELD_LEAST, SEARCH_FIELD_MAX)
        } else {
            0
        },
    }
}

/// A phone tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Home,
    Library,
    Search,
    Sources,
    Settings,
}

impl Tab {
    pub fn tag(self) -> &'static str {
        match self {
            Tab::Home => "home",
            Tab::Library => "library",
            Tab::Search => "search",
            Tab::Sources => "sources",
            Tab::Settings => "settings",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Tab::Home => "home",
            Tab::Library => "library",
            Tab::Search => "search",
            Tab::Sources => "sources",
            Tab::Settings => "settings",
        }
    }
}

/// The tab a section shows under: the library's places are under Library;
/// For You is a section of Home on phones.
pub fn tab_of(section: Section) -> Tab {
    match section {
        Section::Home | Section::ForYou => Tab::Home,
        Section::Search => Tab::Search,
        Section::Sources => Tab::Sources,
        Section::Settings => Tab::Settings,
        _ => Tab::Library,
    }
}

/// The phone tabs, in order: the look's places as tabs (Library where the
/// first of the library's places is), each once, then Settings.
pub fn tabs(places: &[Place]) -> Vec<Tab> {
    let mut out: Vec<Tab> = Vec::new();
    for p in places {
        let tab = tab_of(Section::of(*p));
        if !out.contains(&tab) {
            out.push(tab);
        }
    }
    if !out.contains(&Tab::Library) {
        // Downloads is always in the library.
        out.push(Tab::Library);
    }
    out.push(Tab::Settings);
    out
}

/// How a place's page comes in the place of another's (docs/ui.md, "Movement").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// From where the place is in the list of places, or in the bar.
    Place(Side),
    /// Two of the library's places on a phone: sections of one panel, whose tabs
    /// stand side by side.
    Section(Side),
    /// The same place, whose own page was under another.
    Back,
}

/// How the page of `to` comes in the place of one of `from`.
pub fn turn(places: &[Place], phone: bool, from: Section, to: Section) -> Turn {
    if from == to {
        return Turn::Back;
    }
    if phone && from.in_library_tab() && to.in_library_tab() {
        let at = |section| LIBRARY_SWITCHER.iter().position(|s| *s == section);
        return Turn::Section(Side::of(at(from).unwrap_or(0), at(to).unwrap_or(0)));
    }
    let at = |section: Section| {
        if phone {
            let tab = tab_of(section);
            tabs(places).iter().position(|t| *t == tab)
        } else {
            sidebar(places).iter().position(|(s, _)| *s == section)
        }
        // Settings, at the foot, and a place that the look leaves out.
        .unwrap_or(usize::MAX)
    };
    Turn::Place(Side::of(at(from), at(to)))
}

/// Settings' sections, in every app's order (docs/ui.md, "Settings").
pub const SETTINGS_SECTIONS: [&str; 7] = [
    "appearance",
    "playback",
    "library",
    "downloads",
    "sources",
    "extensions",
    "about",
];

/// The Settings section a name opens: Lyrics is in Appearance, the keyboard
/// shortcuts are in About; `None` for a name that is no section.
pub fn settings_section(name: &str) -> Option<&'static str> {
    match name {
        "lyrics" => Some("appearance"),
        "shortcuts" | "keyboard" => Some("about"),
        other => SETTINGS_SECTIONS.iter().copied().find(|s| *s == other),
    }
}

/// What the Library tab opens: the library place shown last, or Albums.
pub fn library_tab_target(last: Option<Section>) -> Section {
    match last {
        Some(s) if s.in_library_tab() => s,
        _ => Section::Albums,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUMINOUS: [Place; 8] = [
        Place::Home,
        Place::Albums,
        Place::Artists,
        Place::Songs,
        Place::Playlists,
        Place::Favourites,
        Place::Search,
        Place::Sources,
    ];

    #[test]
    fn the_top_bar_has_the_sidebars_places_and_a_field_for_search() {
        let sections: Vec<Section> = sidebar(&LUMINOUS).into_iter().map(|(s, _)| s).collect();
        let bar = top_bar(&LUMINOUS);
        assert_eq!(bar.len(), sections.len() - 1);
        assert!(!bar.contains(&Section::Search));
        assert!(has_search_field(&LUMINOUS));
        // Without Search in the look there is no field either.
        assert!(!has_search_field(&[Place::Home, Place::Songs]));
        assert_eq!(
            top_bar(&[Place::Songs, Place::Search]),
            [Section::ForYou, Section::Songs, Section::Downloads]
        );
    }

    #[test]
    fn a_page_comes_from_where_its_place_is() {
        use Side::{After, Before};
        let wide = |from, to| turn(&LUMINOUS, false, from, to);
        assert_eq!(wide(Section::Home, Section::Songs), Turn::Place(After));
        assert_eq!(wide(Section::Songs, Section::Albums), Turn::Place(Before));
        assert_eq!(wide(Section::Home, Section::ForYou), Turn::Place(After));
        // Settings is at the foot, below all of them.
        assert_eq!(wide(Section::Sources, Section::Settings), Turn::Place(After));
        assert_eq!(wide(Section::Settings, Section::Home), Turn::Place(Before));
        assert_eq!(wide(Section::Albums, Section::Albums), Turn::Back);
        // On a phone the tabs say where; the library's places are its sections.
        let phone = |from, to| turn(&LUMINOUS, true, from, to);
        assert_eq!(phone(Section::Home, Section::Songs), Turn::Place(After));
        assert_eq!(phone(Section::Search, Section::Songs), Turn::Place(Before));
        assert_eq!(phone(Section::Albums, Section::Songs), Turn::Section(After));
        assert_eq!(phone(Section::Downloads, Section::Songs), Turn::Section(Before));
        // The look may put them in another order.
        let other = [Place::Songs, Place::Home];
        assert_eq!(
            turn(&other, false, Section::Home, Section::Songs),
            Turn::Place(Before)
        );
    }

    #[test]
    fn the_field_gives_up_width_before_the_names_fold() {
        let fit = |room| top_bar_fit(room, 900, 360, true);
        // Room to spare: the field at its widest.
        assert_eq!(
            fit(1_400),
            TopBarFit {
                names: true,
                search: 320
            }
        );
        assert_eq!(
            fit(1_150),
            TopBarFit {
                names: true,
                search: 250
            }
        );
        assert_eq!(
            fit(1_100),
            TopBarFit {
                names: true,
                search: 200
            }
        );
        // Then the names, all at once, and the field has its room again.
        assert_eq!(
            fit(1_099),
            TopBarFit {
                names: false,
                search: 320
            }
        );
        assert_eq!(
            fit(600),
            TopBarFit {
                names: false,
                search: 240
            }
        );
        // The narrowest windows leave the field less, never nothing.
        assert_eq!(
            fit(480),
            TopBarFit {
                names: false,
                search: 120
            }
        );
        assert_eq!(
            fit(300),
            TopBarFit {
                names: false,
                search: 96
            }
        );
        // Without a field the names only need their own room.
        assert_eq!(
            top_bar_fit(900, 900, 360, false),
            TopBarFit {
                names: true,
                search: 0
            }
        );
        assert_eq!(
            top_bar_fit(899, 900, 360, false),
            TopBarFit {
                names: false,
                search: 0
            }
        );
    }

    #[test]
    fn the_phone_layout_ends_at_760_px() {
        assert_eq!(PHONE_MAX_WIDTH, 760);
        assert_eq!(phone_condition(), "max-width: 760px");
    }

    #[test]
    fn the_sidebar_lists_the_webs_places_with_downloads() {
        let rows = sidebar(&LUMINOUS);
        let sections: Vec<Section> = rows.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            sections,
            vec![
                Section::Home,
                Section::ForYou,
                Section::Albums,
                Section::Artists,
                Section::Songs,
                Section::Playlists,
                Section::Favourites,
                Section::Downloads,
                Section::Search,
                Section::Sources,
            ]
        );
        // One separator, before Search.
        let separated: Vec<Section> = rows.iter().filter(|(_, sep)| *sep).map(|(s, _)| *s).collect();
        assert_eq!(separated, vec![Section::Search]);
    }

    #[test]
    fn a_customized_order_keeps_downloads_after_the_library() {
        let rows = sidebar(&[Place::Songs, Place::Search, Place::Albums, Place::Songs]);
        let sections: Vec<Section> = rows.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            sections,
            vec![
                Section::ForYou,
                Section::Songs,
                Section::Search,
                Section::Albums,
                Section::Downloads
            ]
        );
        let separated: Vec<bool> = rows.iter().map(|(_, sep)| *sep).collect();
        assert_eq!(separated, vec![false, false, true, false, false]);
        // No library place listed: For You, then Downloads.
        let rows = sidebar(&[Place::Search]);
        assert_eq!(
            rows,
            vec![
                (Section::ForYou, false),
                (Section::Downloads, false),
                (Section::Search, true)
            ]
        );
    }

    #[test]
    fn for_you_follows_home_wherever_the_look_puts_it() {
        let rows = sidebar(&[Place::Songs, Place::Home, Place::Search]);
        let sections: Vec<Section> = rows.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            sections,
            vec![
                Section::Songs,
                Section::Home,
                Section::ForYou,
                Section::Downloads,
                Section::Search
            ]
        );
        // On phones it is a section of Home, not a library place.
        assert_eq!(tab_of(Section::ForYou), Tab::Home);
        assert!(!Section::ForYou.in_library_tab());
        assert_eq!(library_tab_target(Some(Section::ForYou)), Section::Albums);
    }

    #[test]
    fn phone_tabs_put_the_library_in_one_tab_and_settings_last() {
        assert_eq!(
            tabs(&LUMINOUS),
            vec![Tab::Home, Tab::Library, Tab::Search, Tab::Sources, Tab::Settings]
        );
        assert_eq!(
            tabs(&[Place::Search, Place::Songs, Place::Home]),
            vec![Tab::Search, Tab::Library, Tab::Home, Tab::Settings]
        );
        assert_eq!(
            tabs(&[Place::Sources]),
            vec![Tab::Sources, Tab::Library, Tab::Settings]
        );
    }

    #[test]
    fn sections_show_under_their_tab() {
        for s in LIBRARY_SWITCHER {
            assert_eq!(tab_of(s), Tab::Library, "{s:?}");
            assert!(s.in_library_tab());
            assert!(s.is_library());
        }
        assert_eq!(tab_of(Section::Home), Tab::Home);
        assert!(!Section::Home.in_library_tab());
        assert_eq!(tab_of(Section::Settings), Tab::Settings);
        assert!(!Section::Settings.is_library());
        assert!(!Section::Search.is_library());
    }

    #[test]
    fn the_library_tab_returns_to_the_last_library_place() {
        assert_eq!(library_tab_target(None), Section::Albums);
        assert_eq!(library_tab_target(Some(Section::Songs)), Section::Songs);
        assert_eq!(library_tab_target(Some(Section::Downloads)), Section::Downloads);
        assert_eq!(library_tab_target(Some(Section::Search)), Section::Albums);
        assert_eq!(library_tab_target(Some(Section::Home)), Section::Albums);
    }

    #[test]
    fn settings_sections_in_every_apps_order() {
        assert_eq!(
            SETTINGS_SECTIONS,
            [
                "appearance",
                "playback",
                "library",
                "downloads",
                "sources",
                "extensions",
                "about"
            ]
        );
        assert_eq!(settings_section("lyrics"), Some("appearance"));
        assert_eq!(settings_section("shortcuts"), Some("about"));
        assert_eq!(settings_section("sources"), Some("sources"));
        assert_eq!(settings_section("preferences"), None);
    }

    #[test]
    fn tags_name_every_section_once() {
        for s in Section::ALL {
            assert_eq!(Section::from_tag(s.tag()), Some(s));
        }
        assert_eq!(Section::from_tag("preferences"), None);
    }
}
