//! Rows for list views, bound to [`Item`]s (`ui::cards` has the covers of grids).
//!
//! A row is 52 px (token `player.row-height`): leading art, number or
//! avatar, two lines of type (`type-roles.list-title`, `list-secondary`),
//! and trailing detail and buttons. Rows are recycled by the views; binding
//! connects to the item so a placeholder fills in when its page arrives.
//!
//! v0.2.0: what a row costs decides how a list of thousands scrolls. It makes
//! and fills itself when it is seen (`ui::later`), places its few parts by
//! itself (`logic::rows::place_row`) and draws its words itself
//! (`widgets::textcell`), so that what it shows never has the window laid out
//! again; what only the row under the pointer has is made when it is.
//!
//! After Apple Music and Media Player (design-controls.md, "Library"): the
//! row of the song that is playing is tinted (`accent-soft`, accent text)
//! and shows a level glyph that moves only while playing.
//!
//! v0.0.9 (docs/ui.md, "Rows and cards"): while the pointer is over a song
//! row or it has keyboard focus, a play button shows over its artwork (or
//! its number) and More at its end; the play button plays from that row, as
//! activating it does. Right-click (or a finger's long press) opens the same
//! menu as More, on every row. The phone layout, which has no hover, shows
//! More on every row.
//!
//! v0.0.10 (docs/ui.md, "Rows, glass and Misty 1.2"): a song row's columns
//! are the artwork (or the number), the title over the artist, the album
//! (a column of its own from 720 px of row width, else after the artist),
//! the heart, the length and More, the last three in fixed widths so they
//! line up down a list. The heart shows all the time, the playing row
//! included. The artist and the album are links to their pages, as Go to
//! Artist and Go to Album open them, with no Tab stop; phones leave them as
//! text and leave out the length. An album's own page leaves the album out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use jf_core::TrackRef;
use jf_tokens::type_roles::{LIST_SECONDARY, LIST_TITLE};

use crate::logic::format;
use crate::logic::links::{self, MainAction};
use crate::logic::rows::{
    Beside, HEART_WIDTH, LENGTH_WIDTH, Name, ROW_GAP, Span, Words, album_column, card_plays, least_width,
    lines_height, place_lines, place_row, row_plays, song_columns,
};
use crate::ui::actions;
use crate::ui::i18n::{tr, trf};
use crate::ui::later::{self, Filling};
use crate::ui::models::{Item, ItemData, Kind, SongNames};
use crate::ui::rowhearts;
use crate::ui::rowmoves;
use crate::ui::state::{Change, app, try_app};
use crate::ui::style;
use crate::ui::widgets::art::Art;
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::glyph::{self, Glyph};
use crate::ui::widgets::level::Level;
use crate::ui::widgets::motion::Mover;
use crate::ui::widgets::textcell::{Place, TextCell};

/// What a row shows before its two lines of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leading {
    Art,
    Number,
    Avatar,
}

/// What a row's remove button takes the row out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    None,
    /// Up Next: "Remove from Queue".
    Queue,
    /// A playlist's page: "Remove from Playlist".
    Playlist,
}

/// Which parts a row has.
#[derive(Debug, Clone, Copy)]
pub struct RowStyle {
    pub leading: Leading,
    /// A song row (v0.0.10): the heart, the length and More in their fixed
    /// columns, and the artist and the album as links.
    pub heart: bool,
    /// A song shows its album (not on its album's own page).
    pub album: bool,
    pub more: bool,
    pub remove: Removal,
    pub drag: bool,
    /// A row of Home's Compact layout (ADR-0050): a larger cover, the artist
    /// alone under the title, and Play on an album's cover too.
    pub compact: bool,
}

impl RowStyle {
    pub const TRACK: RowStyle = RowStyle {
        leading: Leading::Art,
        heart: true,
        album: true,
        more: true,
        remove: Removal::None,
        drag: false,
        compact: false,
    };
    /// An album's own page: numbered, without the album.
    pub const ALBUM_TRACK: RowStyle = RowStyle {
        leading: Leading::Number,
        heart: true,
        album: false,
        more: true,
        remove: Removal::None,
        drag: false,
        compact: false,
    };
    /// A numbered list of songs from many albums (a chart).
    pub const CHART: RowStyle = RowStyle {
        album: true,
        ..RowStyle::ALBUM_TRACK
    };
    pub const ARTIST: RowStyle = RowStyle {
        leading: Leading::Avatar,
        heart: false,
        album: false,
        more: true,
        remove: Removal::None,
        drag: false,
        compact: false,
    };
    pub const PLAYLIST: RowStyle = RowStyle {
        leading: Leading::Art,
        heart: false,
        album: false,
        more: true,
        remove: Removal::None,
        drag: false,
        compact: false,
    };
    pub const QUEUE: RowStyle = RowStyle {
        leading: Leading::Art,
        heart: false,
        album: false,
        more: true,
        remove: Removal::Queue,
        drag: true,
        compact: false,
    };
    pub const COMPACT: RowStyle = RowStyle {
        more: false,
        compact: true,
        ..RowStyle::PLAYLIST
    };
    pub const PLAYLIST_ENTRY: RowStyle = RowStyle {
        leading: Leading::Art,
        heart: true,
        album: true,
        more: true,
        remove: Removal::Playlist,
        drag: true,
        compact: false,
    };
}

pub type Handler = Rc<dyn Fn(&ItemData)>;

/// The side of a list's artwork and avatars, and of a compact row's.
const ART: i32 = 40;
const COMPACT_ART: i32 = 44;
/// The number's column: three figures, or the play button in their place.
const NUMBER_WIDTH: i32 = 28;
/// More, Play and Remove (`Circle::Small`).
const BUTTON: i32 = 28;
/// The marks at a row's end, and what it is dragged by.
const MARK: i32 = 16;
/// A detail's words are cut at this.
const DETAIL_WIDTH: i32 = 190;
/// The words of a row that is not too narrow for them.
const WORDS_WIDTH: i32 = 200;
/// Where large text makes the rows higher, they are no closer than this: a title
/// belongs to the line under it, not to the one over it.
const BETWEEN_ROWS: i32 = 6;
const LEVEL: i32 = 14;

/// What stands at a row's start.
#[derive(Debug)]
enum Lead {
    Art(Art),
    Number(TextCell),
    Avatar(TextCell),
}

impl Lead {
    fn width(&self, style: RowStyle) -> i32 {
        match self {
            Lead::Art(_) | Lead::Avatar(_) => art_side(style),
            Lead::Number(number) => number.natural().max(NUMBER_WIDTH),
        }
    }
}

fn art_side(style: RowStyle) -> i32 {
    if style.compact { COMPACT_ART } else { ART }
}

/// What every row of its kind is made of, from the first time it shows something.
#[derive(Debug)]
struct Parts {
    handle: Option<Glyph>,
    lead: Lead,
    title: TextCell,
    /// "Artist · Album", "Artist" while the album has its column, or a plain line.
    line: TextCell,
    album: Option<TextCell>,
    heart: Option<gtk::Button>,
    length: Option<TextCell>,
    remove: Option<gtk::Button>,
}

/// What few rows have, or only the one the pointer or the keyboard is on: each is made
/// when a row shows it first.
#[derive(Debug, Default)]
struct Extras {
    /// Over the number or the artwork: the level glyph on the playing row.
    level: RefCell<Option<Level>>,
    /// Over the number or the artwork: plays from this row (not on the playing row,
    /// which shows its level).
    play: RefCell<Option<gtk::Button>>,
    more: RefCell<Option<gtk::Button>>,
    /// The Downloaded mark (ADR-0025).
    downloaded: RefCell<Option<Glyph>>,
    /// On rows that open in their service (they cannot play here, but have a link).
    link: RefCell<Option<Glyph>>,
    detail: RefCell<Option<TextCell>>,
}

/// The one of the extras in `slot`, made when it is not there yet.
fn made<W: IsA<gtk::Widget> + Clone>(
    slot: &RefCell<Option<W>>,
    row: &ListRow,
    make: impl FnOnce() -> W,
) -> W {
    if let Some(there) = slot.borrow().as_ref() {
        return there.clone();
    }
    let new = make();
    new.set_parent(row);
    *slot.borrow_mut() = Some(new.clone());
    new
}

/// Which of its parts a row shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Shows {
    /// A line under the title.
    line: bool,
    /// A song, which keeps its heart's and its length's columns.
    song: bool,
    heart: bool,
    length: bool,
    downloaded: bool,
    link: bool,
    detail: bool,
}

/// What the line under a song's title says, and the album's column beside it.
#[derive(Debug, Default)]
struct Names {
    /// "Artist · Album".
    narrow: Words,
    /// "Artist", while the album has its column.
    wide: Words,
    album: Option<Words>,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ListRow {
        pub style: Cell<Option<RowStyle>>,
        pub(super) parts: RefCell<Option<Rc<Parts>>>,
        pub(super) extras: Extras,
        pub(super) shows: Cell<Shows>,
        /// The item it shows them of, by its address.
        pub shown: Cell<usize>,
        /// How high its words were when it was asked for its size.
        pub asked: Cell<i32>,
        pub(super) names: RefCell<Names>,
        /// The song plays here: the play button is offered.
        pub plays: Cell<bool>,
        /// What the row shows of the playing: that it is its song, that the
        /// music moves, and the play button; `None` until it was told.
        pub marks: Cell<Option<(bool, bool, bool)>>,
        /// The pointer or the keyboard is on it.
        pub pointed: Cell<bool>,
        pub item: RefCell<Option<(Item, glib::SignalHandlerId)>>,
        pub on_remove: RefCell<Option<Handler>>,
        /// What the play button does outside a list (a compact row).
        pub on_play: RefCell<Option<Handler>>,
        /// In a list view: the list item it shows, whose position the play
        /// button activates.
        pub list_item: RefCell<Option<glib::WeakRef<gtk::ListItem>>>,
        /// What the row stands in (a list's row, a button), whose keyboard focus is
        /// the row's.
        pub around: RefCell<Option<(glib::WeakRef<gtk::Widget>, glib::SignalHandlerId)>>,
        /// Where it is on its way to its place (`ui::rowmoves`).
        pub mover: Mover,
        pub filling: Filling,
    }

    impl std::fmt::Debug for ListRow {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("ListRow").finish_non_exhaustive()
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ListRow {
        const NAME: &'static str = "JfListRow";
        type Type = super::ListRow;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            // A name of its own: libadwaita's sheet has rules for every `box`, some of
            // which look at the pointer, and GTK would work out the styles of all rows
            // again whenever it goes from one thing to the next.
            klass.set_css_name("listrow");
            klass.set_accessible_role(gtk::AccessibleRole::Generic);
        }
    }

    impl ObjectImpl for ListRow {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for ListRow {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let style = self.style.get().unwrap_or(RowStyle::TRACK);
            if orientation == gtk::Orientation::Horizontal {
                let least = least_width(&super::beside(style, art_side(style)));
                return (least, least + WORDS_WIDTH, -1, -1);
            }
            // As high as those that were seen: this one may have no words yet.
            let words = match self.parts.borrow().as_ref() {
                Some(parts) => super::words_height(parts),
                None => WORDS_HEIGHT.with(Cell::get),
            };
            WORDS_HEIGHT.with(|height| height.set(words));
            self.asked.set(words);
            let height = (words + BETWEEN_ROWS).max(art_side(style));
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            self.obj().lay_out(width, height);
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let row = self.obj();
            let plays = self.marks.get().is_some_and(|(current, ..)| current);
            self.mover.draw(&*row, snapshot, |snapshot| {
                if plays {
                    super::tint(&row, snapshot);
                }
                self.parent_snapshot(snapshot);
            });
        }

        fn map(&self) {
            // Somebody sees it now.
            self.obj().catch_up();
            self.parent_map();
        }

        fn root(&self) {
            self.parent_root();
            let row = self.obj();
            // The first of all says how high the words are.
            if WORDS_HEIGHT.with(Cell::get) == 0 {
                row.parts();
            }
            let Some(around) = row.parent() else { return };
            let id = around.connect_state_flags_changed(glib::clone!(
                #[weak]
                row,
                move |_, _| row.point()
            ));
            *self.around.borrow_mut() = Some((around.downgrade(), id));
        }

        fn unroot(&self) {
            if let Some((around, id)) = self.around.take()
                && let Some(around) = around.upgrade()
            {
                around.disconnect(id);
            }
            self.parent_unroot();
        }

        fn state_flags_changed(&self, before: &gtk::StateFlags) {
            self.parent_state_flags_changed(before);
            self.obj().point();
        }
    }
}

thread_local! {
    /// How high the words of a row are, as the last one that was asked had them.
    static WORDS_HEIGHT: Cell<i32> = const { Cell::new(0) };
}

fn words_height(parts: &Parts) -> i32 {
    let high = |cell: &TextCell| cell.measure(gtk::Orientation::Vertical, -1).1;
    lines_height(high(&parts.title), Some(high(&parts.line)))
}

/// How wide a row's parts are before it is known what it shows.
fn beside(style: RowStyle, lead: i32) -> Beside {
    Beside {
        handle: style.drag.then_some(MARK),
        lead: Some(lead),
        heart: style.heart.then_some(HEART_WIDTH),
        more: style.more.then_some(BUTTON),
        remove: (style.remove != Removal::None).then_some(BUTTON),
        ..Beside::default()
    }
}

/// The tint of the row of the song that plays, with the corners of its row
/// (`radius.r-md`). The row draws it, not the stylesheet: it goes where the row
/// goes.
fn tint(row: &ListRow, snapshot: &gtk::Snapshot) {
    // With the room around its parts (its padding).
    let Some(whole) = row.compute_bounds(row) else {
        return;
    };
    let radius = style::corner(jf_tokens::radius::R_MD).min(whole.height() / 2.0);
    snapshot.push_rounded_clip(&gtk::gsk::RoundedRect::from_rect(whole, radius));
    snapshot.append_color(&style::style().rgba("accent.accent-soft"), &whole);
    snapshot.pop();
}

glib::wrapper! {
    /// A list row: art or number, title and subtitle, detail and buttons. It makes
    /// itself when it is seen first, or when there is time (`ui::later`), and nothing
    /// it shows makes it ask for other room: only its own parts are placed again.
    pub struct ListRow(ObjectSubclass<imp::ListRow>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ListRow {
    pub fn new(style: RowStyle) -> ListRow {
        let row: ListRow = glib::Object::new();
        row.add_css_class("list-row");
        row.imp().style.set(Some(style));
        register(&row);
        row
    }

    fn style(&self) -> RowStyle {
        self.imp().style.get().unwrap_or(RowStyle::TRACK)
    }

    /// Its parts, made the first time.
    fn parts(&self) -> Rc<Parts> {
        if let Some(parts) = self.imp().parts.borrow().as_ref() {
            return parts.clone();
        }
        let style = self.style();
        let add = |child: &gtk::Widget| child.set_parent(self);
        let handle = style.drag.then(|| {
            let handle = Glyph::new("drag", MARK);
            handle.add_css_class("drag-handle");
            add(handle.upcast_ref());
            handle
        });
        let lead = match style.leading {
            Leading::Art => {
                let art = Art::new(art_side(style), jf_tokens::artwork::RADIUS_LIST);
                add(art.upcast_ref());
                Lead::Art(art)
            }
            Leading::Number => {
                let number = TextCell::new("row-number", LIST_SECONDARY.line_height)
                    .placed(Place::End)
                    .with_figures();
                add(number.upcast_ref());
                Lead::Number(number)
            }
            Leading::Avatar => {
                let avatar = TextCell::new("avatar", 1.0).placed(Place::Middle);
                add(avatar.upcast_ref());
                Lead::Avatar(avatar)
            }
        };
        let title = TextCell::new("row-title", LIST_TITLE.line_height);
        let line = TextCell::new("row-subtitle", LIST_SECONDARY.line_height);
        add(title.upcast_ref());
        add(line.upcast_ref());
        let album = (style.heart && style.album).then(|| {
            let album = TextCell::new("row-subtitle", LIST_SECONDARY.line_height);
            add(album.upcast_ref());
            album
        });
        let (mut heart, mut length) = (None, None);
        if style.heart {
            let button = self.heart_button();
            add(button.upcast_ref());
            heart = Some(button);
            let cell = TextCell::new("row-length", LIST_SECONDARY.line_height)
                .placed(Place::End)
                .with_figures();
            add(cell.upcast_ref());
            length = Some(cell);
        }
        let remove = self.remove_button(style.remove);
        if let Some(remove) = &remove {
            add(remove.upcast_ref());
        }
        self.add_menus();
        let parts = Rc::new(Parts {
            handle,
            lead,
            title,
            line,
            album,
            heart,
            length,
            remove,
        });
        *self.imp().parts.borrow_mut() = Some(parts.clone());
        parts
    }

    fn heart_button(&self) -> gtk::Button {
        let shown = self.downgrade();
        let heart = buttons::row_icon(Circle::Heart, "heart", move || {
            let data = shown.upgrade().and_then(|row| row.data());
            heart_hint(data.is_some_and(|d| d.favorite))
        });
        heart.add_css_class("row-button");
        heart.add_css_class("row-heart");
        heart.connect_clicked(glib::clone!(
            #[weak(rename_to = row)]
            self,
            move |_| {
                if let Some(data) = row.data() {
                    actions::toggle_favorite(&row, &data);
                }
            }
        ));
        heart
    }

    fn remove_button(&self, removal: Removal) -> Option<gtk::Button> {
        let label = match removal {
            Removal::None => return None,
            Removal::Queue => tr("Remove from Queue"),
            Removal::Playlist => tr("Remove from Playlist"),
        };
        let words = label.clone();
        let remove = buttons::row_icon(Circle::Small, "close", move || words.clone());
        remove.update_property(&[gtk::accessible::Property::Label(&label)]);
        remove.add_css_class("row-button");
        remove.connect_clicked(glib::clone!(
            #[weak(rename_to = row)]
            self,
            move |_| {
                let handler = row.imp().on_remove.borrow().clone();
                if let (Some(h), Some(data)) = (handler, row.data()) {
                    h(&data);
                }
            }
        ));
        Some(remove)
    }

    /// Right click, or a finger's long press: the item's menu. A mouse has the right
    /// click; a long press of its button would open the menu while the button is down
    /// (see `add_menu_click`).
    fn add_menus(&self) {
        add_menu_click(self, ListRow::data);
        let press = gtk::GestureLongPress::builder().touch_only(true).build();
        press.connect_pressed(glib::clone!(
            #[weak(rename_to = row)]
            self,
            move |_, x, y| {
                if let Some(data) = row.data() {
                    actions::popup_menu_at(&row, &data, x, y);
                }
            }
        ));
        self.add_controller(press);
    }

    /// The play button over the artwork or the number: plays from this row, as
    /// activating it does. Return on the row does the same, so it takes no keyboard
    /// stop.
    fn play_button(&self, lead: &Lead) -> gtk::Button {
        let over_art = matches!(lead, Lead::Art(_));
        let size = if over_art { 18 } else { Circle::Small.glyph() };
        let play = gtk::Button::builder()
            .focusable(false)
            .focus_on_click(false)
            .child(&Glyph::new("play", size))
            .build();
        buttons::tip(&play, || tr("Play"));
        play.add_css_class("row-play-button");
        if over_art {
            play.add_css_class("over-art");
        } else {
            play.set_valign(gtk::Align::Center);
        }
        play.connect_clicked(glib::clone!(
            #[weak(rename_to = row)]
            self,
            move |_| row.activate_row()
        ));
        play
    }

    /// More at the row's end: the same menu as a right click.
    fn more_button(&self) -> gtk::Button {
        let more = buttons::row_icon(Circle::Small, "more", || tr("More"));
        more.add_css_class("row-button");
        more.add_css_class("row-more");
        more.connect_clicked(glib::clone!(
            #[weak(rename_to = row)]
            self,
            move |b| {
                if let Some(data) = row.data() {
                    actions::popup_menu(b, &data);
                }
            }
        ));
        more
    }

    /// What the remove button does (queue: remove the entry; playlist:
    /// remove from the playlist).
    pub fn set_on_remove(&self, handler: Handler) {
        *self.imp().on_remove.borrow_mut() = Some(handler);
    }

    /// What the play button does in a row outside a list.
    pub fn set_on_play(&self, handler: Handler) {
        *self.imp().on_play.borrow_mut() = Some(handler);
    }

    /// The list item a list view shows the row in (its play button then
    /// activates that position).
    pub fn set_list_item(&self, item: &gtk::ListItem) {
        *self.imp().list_item.borrow_mut() = Some(item.downgrade());
    }

    /// Does what activating the row does (a double-click, Return, a tap):
    /// plays from it, opens it, or jumps to it in the queue. Its list
    /// decides, as for any activation.
    fn activate_row(&self) {
        let play = self.imp().on_play.borrow().clone();
        if let (Some(play), Some(data)) = (play, self.data()) {
            play(&data);
            return;
        }
        if let Some(row) = self.parent().and_downcast::<gtk::ListBoxRow>() {
            row.activate();
            return;
        }
        if let Some(position) = self.position()
            && let Err(e) = self.activate_action("list.activate-item", Some(&position.to_variant()))
        {
            tracing::warn!("cannot activate the row: {e}");
        }
    }

    pub fn data(&self) -> Option<ItemData> {
        self.imp().item.borrow().as_ref().and_then(|(i, _)| i.data())
    }

    pub fn item(&self) -> Option<Item> {
        self.imp().item.borrow().as_ref().map(|(i, _)| i.clone())
    }

    /// What it shows, whichever row shows it (`ItemData::key`).
    pub fn key(&self) -> Option<String> {
        self.imp().item.borrow().as_ref()?.0.with(|d| d?.key())
    }

    pub fn mover(&self) -> Mover {
        self.imp().mover.clone()
    }

    pub fn filling(&self) -> &Filling {
        &self.imp().filling
    }

    /// Its place in a list view.
    pub fn position(&self) -> Option<u32> {
        let item = self.imp().list_item.borrow().as_ref()?.upgrade()?;
        Some(item.position()).filter(|p| *p != gtk::INVALID_LIST_POSITION)
    }

    pub fn bind(&self, item: &Item) {
        self.unbind();
        let id = item.connect_changed(glib::clone!(
            #[weak(rename_to = row)]
            self,
            move |_| row.outdate()
        ));
        *self.imp().item.borrow_mut() = Some((item.clone(), id));
        self.outdate();
    }

    /// Shows `data` in a row outside a list view; nothing is drawn again when it
    /// does already.
    pub fn show(&self, data: &ItemData) {
        let same = self
            .item()
            .is_some_and(|item| item.with(|shown| shown == Some(data)));
        if !same {
            self.bind(&Item::new(Some(data.clone())));
        }
    }

    pub fn unbind(&self) {
        if let Some((item, id)) = self.imp().item.borrow_mut().take() {
            item.disconnect(id);
        }
    }

    /// Its item says something else: shown at once where somebody sees it.
    fn outdate(&self) {
        let filling = self.filling();
        filling.outdate();
        if self.is_mapped() {
            self.catch_up();
            return;
        }
        if let Some(parts) = self.imp().parts.borrow().as_ref()
            && let Lead::Art(art) = &parts.lead
        {
            art.stop_waiting();
        }
        later::when_there_is_time(self, filling);
    }

    /// Shows what its item says, if it does not yet.
    pub fn catch_up(&self) {
        if !self.filling().take() {
            return;
        }
        let Some(item) = self.item() else { return };
        let parts = self.parts();
        item.with(|data| match data {
            Some(data) => self.fill(&parts, data),
            None => self.blank(&parts),
        });
        if item.with(|data| data.is_some()) {
            rowhearts::ask(&item);
            rowmoves::filled();
        }
    }

    /// Its words come in a moment: until then only they go, and the rest stays as the
    /// last one had it, which the next one has too.
    fn blank(&self, parts: &Parts) {
        for cell in [Some(&parts.title), Some(&parts.line), parts.album.as_ref()] {
            cell.iter().for_each(|cell| cell.set_text(""));
        }
        *self.imp().names.borrow_mut() = Names::default();
        for cell in [parts.length.as_ref(), self.imp().extras.detail.borrow().as_ref()] {
            cell.iter().for_each(|cell| cell.set_text(""));
        }
        match &parts.lead {
            Lead::Art(art) => art.set_art(None),
            Lead::Number(cell) | Lead::Avatar(cell) => cell.set_text(""),
        }
    }

    fn fill(&self, parts: &Parts, d: &ItemData) {
        let imp = self.imp();
        let style = self.style();
        let phone = crate::ui::window::is_phone();
        let song = style.heart && is_song(d);
        parts.title.set_text(&d.title);
        let names = match &d.names {
            Some(names) if style.heart => song_names(d, names, style.album, !phone),
            Some(names) if style.compact => Names::plain(&names.artist),
            _ => Names::plain(&d.subtitle),
        };
        match &parts.lead {
            Lead::Art(art) => {
                art.set_art(d.art.clone());
                art.set_round(d.kind == Kind::Artist);
            }
            Lead::Number(number) => {
                number.set_text(&d.number.map(|n| n.to_string()).unwrap_or_default());
            }
            Lead::Avatar(avatar) => avatar.set_text(&format::initials(&d.title)),
        }
        if let Some(length) = parts.length.as_ref().filter(|_| song) {
            length.set_text(&d.detail);
        }
        if let Some(heart) = &parts.heart {
            // An outline until the song is a favourite; its label names the song.
            paint_heart(heart, d.favorite, &d.title, d.track.as_ref());
        }
        let opens = opens_link(d);
        let usable = d.playable || opens;
        if self.is_sensitive() != usable {
            self.set_sensitive(usable);
        }
        set_class(self, "unplayable", !d.playable);
        let service = opens
            .then(|| actions::link_of(d).map(|(_, service)| service))
            .flatten();
        let shows = Shows {
            line: !names.narrow.text.is_empty(),
            song,
            heart: song && matches!(d.track, Some(TrackRef::Library(_) | TrackRef::Source(_))),
            // Phones leave out the length.
            length: song && !phone,
            downloaded: d.downloaded,
            link: service.is_some(),
            detail: !song && !d.detail.is_empty(),
        };
        if shows.detail {
            let detail = made(&imp.extras.detail, self, || {
                TextCell::new("row-detail", LIST_SECONDARY.line_height).with_figures()
            });
            detail.set_text(&d.detail);
        }
        let of = imp
            .item
            .borrow()
            .as_ref()
            .map_or(0, |(item, _)| item.as_ptr() as usize);
        let same = imp.shown.replace(of) == of;
        if shows.downloaded {
            let mark = made(&imp.extras.downloaded, self, || {
                let mark = Glyph::new("download", MARK);
                mark.add_css_class("downloaded-mark");
                buttons::tip(&mark, || tr("Downloaded"));
                mark.update_property(&[gtk::accessible::Property::Label(&tr("Downloaded"))]);
                mark
            });
            if same && !imp.shows.get().downloaded && self.is_mapped() {
                // Downloaded just now, under one's eyes: it springs up.
                mark.set_child_visible(true);
                mark.set_name_glyph("");
                mark.pop_to("download", true);
            }
        }
        if shows.link {
            made(&imp.extras.link, self, || {
                let link = Glyph::new("link", MARK);
                link.add_css_class("row-link");
                link
            });
        }
        *imp.names.borrow_mut() = names;
        imp.shows.set(shows);
        imp.plays.set(
            row_plays(d.track.is_some(), d.playable, d.source.as_deref())
                || (style.compact
                    && card_plays(item_kind(d), d.playable)
                    && actions::collection_of(d).is_some()),
        );
        let opens = service.map(|s| actions::open_in_label(&s));
        if self.tooltip_text().as_deref() != opens.as_deref() {
            self.set_tooltip_text(opens.as_deref());
        }
        self.say_names(d);
        self.mark_playing(&Playing::now());
        self.point();
        // The phone layout, which has no hover, shows More on every row.
        if phone && style.more {
            self.show_more();
        }
        if words_height(parts) == imp.asked.get() {
            self.queue_allocate();
        } else {
            // Its text has another size than when it was asked without it.
            self.queue_resize();
        }
    }

    /// One accessible name for the row: title and subtitle (and why it cannot play).
    /// The list's row around it, which takes the keyboard, has it too.
    fn say_names(&self, d: &ItemData) {
        let reason = d.reason.as_deref().filter(|_| !d.playable);
        let name = format::dot_join([Some(d.title.as_str()), Some(d.subtitle.as_str()), reason]);
        let name = [gtk::accessible::Property::Label(&name)];
        self.update_property(&name);
        if let Some(around) = self.parent().filter(|p| p.css_name() == "row") {
            around.update_property(&name);
        }
    }

    fn lay_out(&self, width: i32, height: i32) {
        let imp = self.imp();
        let Some(parts) = imp.parts.borrow().clone() else {
            return;
        };
        let style = self.style();
        let shows = imp.shows.get();
        let extras = &imp.extras;
        let detail = extras.detail.borrow().clone().filter(|_| shows.detail);
        let all = Beside {
            downloaded: shows.downloaded.then_some(MARK),
            detail: detail.as_ref().map(|d| d.natural().min(DETAIL_WIDTH)),
            link: shows.link.then_some(MARK),
            heart: shows.song.then_some(HEART_WIDTH),
            length: shows.length.then_some(LENGTH_WIDTH),
            ..beside(style, parts.lead.width(style))
        };
        // A compact row has no buttons at its end, and keeps clear of it.
        let places = place_row(width - if style.compact { ROW_GAP } else { 0 }, &all);
        let rtl = self.direction() == gtk::TextDirection::Rtl;
        let put = |child: &gtk::Widget, (x, wide): Span, y: i32, high: i32| {
            let x = if rtl { width - x - wide } else { x };
            let _ = child.measure(gtk::Orientation::Horizontal, -1);
            child.set_child_visible(true);
            child.size_allocate(&gtk::Allocation::new(x, y, wide, high), -1);
        };
        // All of the row's height: each stands in the middle of it by itself.
        let across = |child: Option<&gtk::Widget>, span: Option<Span>| match (child, span) {
            (Some(child), Some(span)) => put(child, span, 0, height),
            (Some(child), None) => child.set_child_visible(false),
            _ => {}
        };
        across(parts.handle.as_ref().map(Cast::upcast_ref), places.handle);
        across(
            parts.heart.as_ref().map(Cast::upcast_ref),
            places.heart.filter(|_| shows.heart),
        );
        across(parts.length.as_ref().map(Cast::upcast_ref), places.length);
        across(parts.remove.as_ref().map(Cast::upcast_ref), places.remove);
        across(detail.as_ref().map(Cast::upcast_ref), places.detail);
        across(
            extras.downloaded.borrow().as_ref().map(Cast::upcast_ref),
            places.downloaded,
        );
        across(extras.link.borrow().as_ref().map(Cast::upcast_ref), places.link);
        across(extras.more.borrow().as_ref().map(Cast::upcast_ref), places.more);
        if !shows.detail
            && let Some(detail) = extras.detail.borrow().as_ref()
        {
            detail.set_child_visible(false);
        }

        // What is over the artwork or the number.
        let lead = places.lead.unwrap_or_default();
        let (_, _, offers_play) = imp.marks.get().unwrap_or_default();
        let current = imp.marks.get().is_some_and(|(current, ..)| current);
        let (play, level) = (extras.play.borrow().clone(), extras.level.borrow().clone());
        let (play, level) = (
            play.as_ref().map(Cast::upcast_ref::<gtk::Widget>),
            level.as_ref().map(Cast::upcast_ref::<gtk::Widget>),
        );
        let over = |child: Option<&gtk::Widget>, shown: bool, (x, wide): Span, y: i32, high: i32| match child
        {
            Some(child) if shown => put(child, (x, wide), y, high),
            Some(child) => child.set_child_visible(false),
            None => {}
        };
        match &parts.lead {
            Lead::Art(art) => {
                let side = lead.1;
                let top = (height - side) / 2;
                put(art.upcast_ref(), lead, top, side);
                over(play, offers_play, lead, top, side);
                over(level, current, lead, top, side);
            }
            Lead::Avatar(avatar) => put(avatar.upcast_ref(), lead, (height - lead.1) / 2, lead.1),
            Lead::Number(number) => {
                put(number.upcast_ref(), lead, 0, height);
                let end = lead.0 + lead.1;
                over(play, offers_play, (end - BUTTON, BUTTON), 0, height);
                over(level, current, (end - 4 - LEVEL, LEVEL), 0, height);
            }
        }

        self.lay_words_out(&parts, places.words, width, height, &put);
    }

    /// The title over the line under it and, on a song row from 720 px of row width, the
    /// album in a column of its own.
    fn lay_words_out(
        &self,
        parts: &Parts,
        (start, room): Span,
        width: i32,
        height: i32,
        put: &dyn Fn(&gtk::Widget, Span, i32, i32),
    ) {
        let names = self.imp().names.borrow();
        // The row's own width: its content and its padding (`space.s3` each side,
        // style.css).
        let wide = album_column(width + 2 * jf_tokens::space::S3 as i32);
        let album = names.album.as_ref().filter(|_| wide);
        let (words, column) = match album {
            Some(_) => song_columns(room),
            None => (room, 0),
        };
        parts.line.set_words(match album {
            Some(_) => names.wide.clone(),
            None => names.narrow.clone(),
        });
        let high = |cell: &TextCell| cell.measure(gtk::Orientation::Vertical, -1).1;
        let title = high(&parts.title);
        let line = self.imp().shows.get().line.then(|| high(&parts.line));
        let (top, under) = place_lines(height, title, line);
        put(parts.title.upcast_ref(), (start, words), top, title);
        match line {
            Some(line) => put(parts.line.upcast_ref(), (start, words), under, line),
            None => parts.line.set_child_visible(false),
        }
        if let Some(cell) = &parts.album {
            match album {
                Some(album) => {
                    cell.set_words(album.clone());
                    put(cell.upcast_ref(), (start + words + ROW_GAP, column), 0, height);
                }
                None => cell.set_child_visible(false),
            }
        }
    }

    /// Opens the page of a name under the title, as Go to Artist and Go to
    /// Album do.
    fn open_name(&self, key: &str) {
        let Some(d) = self.data() else { return };
        let page = match key {
            ARTIST => actions::artist_page(&d),
            ALBUM => actions::album_page(&d),
            _ => None,
        };
        if let Some(page) = page {
            page.open(self);
        }
    }

    /// Shows what only the row has that the pointer or the keyboard is on: the play
    /// button and More, and names that open their pages.
    fn point(&self) {
        use gtk::StateFlags as State;
        let imp = self.imp();
        let Some(parts) = imp.parts.borrow().clone() else {
            return;
        };
        let around = imp
            .around
            .borrow()
            .as_ref()
            .and_then(|(around, _)| around.upgrade());
        let on = self
            .state_flags()
            .intersects(State::PRELIGHT | State::FOCUS_WITHIN)
            || around.is_some_and(|around| around.state_flags().contains(State::FOCUS_VISIBLE));
        if !on && !imp.pointed.get() {
            return;
        }
        imp.pointed.set(on);
        let (current, _, offers_play) = imp.marks.get().unwrap_or_default();
        if on {
            if offers_play && imp.extras.play.borrow().is_none() {
                let play = made(&imp.extras.play, self, || self.play_button(&parts.lead));
                // It fades in: from what it is without the class.
                let _ = play.color();
                self.queue_allocate();
            }
            if self.style().more {
                self.show_more();
            }
            for cell in [Some(&parts.line), parts.album.as_ref()].into_iter().flatten() {
                cell.open_names(glib::clone!(
                    #[weak(rename_to = row)]
                    self,
                    move |key| row.open_name(key)
                ));
            }
        }
        if let Some(play) = imp.extras.play.borrow().as_ref() {
            set_class(play, POINTED, on);
        }
        if let Some(more) = imp.extras.more.borrow().as_ref() {
            set_class(more, POINTED, on);
        }
        if let Lead::Number(number) = &parts.lead {
            // It gives way to the play button, or to the level.
            set_class(number, POINTED, on && (offers_play || current));
        }
        if let Some(d) = self.data().filter(|_| on) {
            self.name_buttons(&d.title);
        }
    }

    fn show_more(&self) {
        let more = &self.imp().extras.more;
        if more.borrow().is_none() {
            let button = made(more, self, || self.more_button());
            let _ = button.color();
            self.queue_allocate();
            if let Some(d) = self.data() {
                self.name_buttons(&d.title);
            }
        }
    }

    /// What the buttons that come with the pointer are called, naming the song.
    fn name_buttons(&self, title: &str) {
        let extras = &self.imp().extras;
        let title = [("title", title)];
        if let Some(play) = extras.play.borrow().as_ref() {
            let label = trf("Play {title}", &title);
            play.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
        if let Some(more) = extras.more.borrow().as_ref() {
            let label = trf("More for {title}", &title);
            more.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
    }

    /// Marks the row of the song that is playing (tint and level glyph).
    fn mark_playing(&self, playing: &Playing) {
        let imp = self.imp();
        let current = imp.item.borrow().as_ref().is_some_and(|(item, _)| {
            item.with(|d| is_current(d.and_then(|d| d.track.as_ref()), playing.track.as_ref()))
        });
        let moves = current && playing.moves;
        // The playing row shows its level glyph instead of the play button.
        let offers_play = imp.plays.get() && !current;
        // Every row hears of every change of what plays: most show it already.
        let marks = Some((current, moves, offers_play));
        if imp.marks.replace(marks) == marks {
            return;
        }
        set_class(self, "playing", current);
        let lead = imp.parts.borrow().clone();
        let lead = lead.as_ref().map(|parts| &parts.lead);
        if let Some(lead) = lead.filter(|lead| current && !matches!(lead, Lead::Avatar(_))) {
            made(&imp.extras.level, self, || {
                let level = Level::new(LEVEL);
                level.add_css_class("row-level");
                if matches!(lead, Lead::Art(_)) {
                    level.add_css_class("over-art");
                }
                level
            });
        }
        if let Some(level) = imp.extras.level.borrow().as_ref() {
            level.set_playing(moves);
        }
        self.queue_allocate();
        self.queue_draw();
        if imp.pointed.get() {
            self.point();
        }
    }
}

/// On what shows while the pointer or the keyboard is on its row or its card.
pub const POINTED: &str = "pointed";

/// Gives `widget` a class, or takes it away.
pub fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

impl Names {
    fn plain(line: &str) -> Names {
        Names {
            narrow: Words::plain(line),
            ..Names::default()
        }
    }
}

/// A song's names under its title, and its album in its column: links to their pages
/// where they have one and `links` are wanted.
fn song_names(d: &ItemData, names: &SongNames, album: bool, links: bool) -> Names {
    let artist = Name {
        text: &names.artist,
        link: (links && actions::artist_page(d).is_some()).then_some(ARTIST),
    };
    let album = names.album.as_deref().filter(|_| album).map(|text| Name {
        text,
        link: (links && actions::album_page(d).is_some()).then_some(ALBUM),
    });
    let after = names.after.as_deref();
    let narrow: Vec<Name<'_>> = std::iter::once(artist).chain(album).collect();
    Names {
        narrow: Words::of_names(&narrow, after),
        wide: Words::of_names(&[artist], after),
        album: album
            .map(|album| Words::of_names(&[album], None))
            .filter(|album| !album.text.is_empty()),
    }
}

/// Whether an item that cannot play here opens in its service (docs/ui.md, "Links and
/// remote playback").
fn opens_link(d: &ItemData) -> bool {
    d.source
        .as_deref()
        .is_some_and(|s| links::main_action(s) == MainAction::OpenLink)
}

/// Whether anything comes of a click on an item's row; others are unavailable.
pub fn is_usable(d: &ItemData) -> bool {
    d.playable || opens_link(d)
}

/// Right click: the item's menu at the pointer, once the button is up (as
/// GTK's menu buttons open theirs). The press is claimed so the widget's
/// other gestures leave it. A menu shown while the button is down takes
/// over the press's grab, and GTK 4.14 then warns "Broken accounting of
/// active state" for the menu when the button comes up.
pub fn add_menu_click<W: IsA<gtk::Widget>>(widget: &W, data: fn(&W) -> Option<ItemData>) {
    // Before the row's children see it: a name's link would open a menu of
    // its own.
    let click = gtk::GestureClick::builder()
        .button(gtk::gdk::BUTTON_SECONDARY)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let pressed = widget.downgrade();
    click.connect_pressed(move |g, _, _, _| {
        if pressed.upgrade().is_some_and(|w| data(&w).is_some()) {
            g.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    let released = widget.downgrade();
    click.connect_released(move |_, _, x, y| {
        if let Some(w) = released.upgrade()
            && let Some(item) = data(&w)
        {
            actions::popup_menu_at(&w, &item, x, y);
        }
    });
    widget.add_controller(click);
}

/// What plays, for the rows to mark theirs.
struct Playing {
    track: Option<TrackRef>,
    /// The music is not paused.
    moves: bool,
}

impl Playing {
    fn now() -> Playing {
        let app = try_app();
        Playing {
            track: app.as_ref().and_then(|a| a.shown_track()),
            moves: app.is_some_and(|a| a.is_playing()),
        }
    }
}

/// Whether a row's track is the one playing.
fn is_current(track: Option<&TrackRef>, now: Option<&TrackRef>) -> bool {
    matches!((track, now), (Some(a), Some(b)) if a == b)
}

/// The keys of the links under a song's title.
const ARTIST: &str = "artist";
const ALBUM: &str = "album";

/// Whether an item is a song (a song row keeps its heart's and its length's
/// columns): one that plays, or a source's song that cannot.
fn is_song(d: &ItemData) -> bool {
    d.track.is_some()
        || d.names.is_some()
        || d.source
            .as_ref()
            .is_some_and(|s| s.kind == jf_core::ItemKind::Track)
}

/// A heart for a song: filled in the accent while it is a favourite, an
/// outline until then; it says what it does, naming the song.
pub fn show_heart(heart: &gtk::Button, favorite: bool, title: &str, track: Option<&TrackRef>) {
    heart.set_tooltip_text(Some(&heart_hint(favorite)));
    paint_heart(heart, favorite, title, track);
}

/// What a click on a heart does.
fn heart_hint(favorite: bool) -> String {
    if favorite {
        tr("Remove from Favourites")
    } else {
        tr("Add to Favourites")
    }
}

/// [`show_heart`] without the tooltip, which a row's heart has for itself.
fn paint_heart(heart: &gtk::Button, favorite: bool, title: &str, track: Option<&TrackRef>) {
    if let Some(g) = glyph::of(heart) {
        change_heart(&g, favorite, track);
    }
    let label = if favorite {
        trf("Remove {title} from Favourites", &[("title", title)])
    } else {
        trf("Add {title} to Favourites", &[("title", title)])
    };
    heart.update_property(&[gtk::accessible::Property::Label(&label)]);
    if favorite {
        heart.add_css_class("on");
    } else {
        heart.remove_css_class("on");
    }
}

/// Gives a heart its shape: the one clicked just now springs into it.
pub fn change_heart(glyph: &Glyph, favorite: bool, track: Option<&TrackRef>) {
    let name = if favorite { "heart-filled" } else { "heart" };
    if rowhearts::just_clicked(track) {
        glyph.pop_to(name, favorite);
    } else {
        glyph.set_name_glyph(name);
    }
}

/// Underlines the link under the pointer in `label` (CSS: `link:hover`).
/// GTK takes a link's underline from CSS only when it lays the text out, so
/// the label lays it out again once it has marked the link it is over.
pub fn underline_hovered(label: &gtk::Label) {
    let hovered: Rc<RefCell<Option<String>>> = Rc::default();
    let weak = label.downgrade();
    let show: Rc<dyn Fn(bool)> = Rc::new(move |inside| {
        let Some(label) = weak.upgrade() else { return };
        let uri = inside
            .then(|| label.current_uri().map(|u| u.to_string()))
            .flatten();
        if *hovered.borrow() == uri {
            return;
        }
        *hovered.borrow_mut() = uri;
        // A fresh (empty) list: GTK lays the text out again only when the
        // attributes change.
        label.set_attributes(Some(&gtk::pango::AttrList::new()));
    });
    let motion = gtk::EventControllerMotion::new();
    let moved = show.clone();
    motion.connect_motion(move |_, _, _| {
        let moved = moved.clone();
        crate::ui::state::soon(move || moved(true));
    });
    motion.connect_leave(move |_| {
        let show = show.clone();
        crate::ui::state::soon(move || show(false));
    });
    label.add_controller(motion);
}

/// Has a name start where its line does, whatever script it is in: in a label
/// wider than its words GTK sets words written from right to left at the far
/// end, so the label gets no wider than its words.
pub fn from_the_start(label: &gtk::Label) {
    label.set_halign(gtk::Align::Start);
}

/// Leaves a label with links out of the keyboard's stops: the song menu has Go
/// to Album and Go to Artist instead. `focusable` alone will not do: GTK then
/// asks the label all the same, and takes its links' "the focus moved" for an
/// answer, so Tab went no further than such a label.
pub fn without_tab_stop(label: &gtk::Label) {
    label.set_focusable(false);
    label.set_can_focus(false);
}

/// Makes the links in `label` (a song's artist and album) open their pages
/// through `open`, given the key in the link's `href`. A click on a link is
/// the link's alone: the row or button around it doesn't take it too. A
/// touch is left to the row, so a tap plays it (touch screens don't make
/// the names links).
pub fn connect_name_links(label: &gtk::Label, open: impl Fn(&str) + 'static) {
    label.connect_activate_link(move |label, key| {
        let mut touch = false;
        let controllers = label.observe_controllers();
        for i in 0..controllers.n_items() {
            let Some(click) = controllers.item(i).and_downcast::<gtk::GestureClick>() else {
                continue;
            };
            if click
                .current_event_device()
                .is_some_and(|d| d.source() == gtk::gdk::InputSource::Touchscreen)
            {
                touch = true;
            } else {
                click.set_state(gtk::EventSequenceState::Claimed);
            }
        }
        if !touch {
            open(key);
        }
        glib::Propagation::Stop
    });
}

/// Lets the links of a `label` inside a button have their clicks: a button
/// takes a press ahead of what is in it, so `around`, which holds the button,
/// takes the one on a link first.
pub fn links_first(around: &impl IsA<gtk::Widget>, label: &gtk::Label) {
    let link = |label: &glib::WeakRef<gtk::Label>| {
        let label = label.upgrade().filter(|l| l.is_mapped())?;
        Some((label.current_uri()?, label))
    };
    let click = gtk::GestureClick::builder()
        .button(gtk::gdk::BUTTON_PRIMARY)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let (weak, pressed) = (label.downgrade(), Rc::new(RefCell::new(None)));
    let taken = pressed.clone();
    click.connect_pressed(move |g, _, _, _| {
        // A finger's tap is the button's.
        let touch = g
            .current_event_device()
            .is_some_and(|d| d.source() == gtk::gdk::InputSource::Touchscreen);
        let uri = link(&weak).filter(|_| !touch).map(|(uri, _)| uri);
        if uri.is_some() {
            g.set_state(gtk::EventSequenceState::Claimed);
        }
        *taken.borrow_mut() = uri;
    });
    let weak = label.downgrade();
    click.connect_released(move |_, _, _, _| {
        let pressed = pressed.borrow_mut().take();
        if let Some((uri, label)) = link(&weak).filter(|(uri, _)| Some(uri) == pressed.as_ref()) {
            label.emit_by_name::<bool>("activate-link", &[&uri]);
        }
    });
    around.add_controller(click);
}

/// What an item is, as the core names kinds: a source's item says itself.
pub fn item_kind(data: &ItemData) -> jf_core::ItemKind {
    use jf_core::ItemKind;
    match (data.kind, data.source.as_deref()) {
        (Kind::Album, _) => ItemKind::Album,
        (Kind::Artist, _) => ItemKind::Artist,
        (Kind::Playlist, _) => ItemKind::Playlist,
        (Kind::Source, Some(s)) => s.kind,
        _ => ItemKind::Track,
    }
}

thread_local! {
    /// Every list row, to mark the playing one when playback changes and to
    /// ask for the hearts again when the library does.
    static ROWS: RefCell<Vec<glib::WeakRef<ListRow>>> = const { RefCell::new(Vec::new()) };
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// Keeps `row` in the list of rows that follow playback and favourites.
fn register(row: &ListRow) {
    ROWS.with(|rows| {
        let mut rows = rows.borrow_mut();
        // Forget rows that are gone now and then.
        if rows.len() % 64 == 63 {
            rows.retain(|w| w.upgrade().is_some());
        }
        rows.push(row.downgrade());
    });
    if !LISTENING.with(|l| l.replace(true)) {
        app().listen(|change| {
            let layout = matches!(change, Change::Layout);
            let hearts = matches!(change, Change::Library(parts) if parts.favorites || parts.songs);
            if layout || hearts || matches!(change, Change::NowPlaying | Change::Playback | Change::Remote) {
                let playing = Playing::now();
                // One that nobody has seen yet finds it out by itself.
                for row in all_rows().iter().filter(|row| row.imp().parts.borrow().is_some()) {
                    // Phones leave out the length and the links.
                    if layout {
                        row.outdate();
                    } else if hearts {
                        if let Some(item) = row.item() {
                            rowhearts::ask(&item);
                        }
                    } else {
                        row.mark_playing(&playing);
                    }
                }
            }
        });
    }
}

fn all_rows() -> Vec<ListRow> {
    ROWS.with(|rows| rows.borrow().iter().filter_map(|row| row.upgrade()).collect())
}

/// A factory of list rows in `style`.
pub fn row_factory(style: RowStyle, on_remove: Option<Handler>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, obj| {
        let Some(li) = obj.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row = ListRow::new(style);
        if let Some(h) = &on_remove {
            row.set_on_remove(h.clone());
        }
        row.set_list_item(li);
        li.set_child(Some(&row));
    });
    factory.connect_bind(|_, obj| {
        let Some(li) = obj.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let (Some(row), Some(item)) = (
            li.child().and_downcast::<ListRow>(),
            li.item().and_downcast::<Item>(),
        ) {
            row.bind(&item);
        }
    });
    factory.connect_unbind(|_, obj| {
        let Some(li) = obj.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let Some(row) = li.child().and_downcast::<ListRow>() {
            row.unbind();
        }
    });
    factory
}
