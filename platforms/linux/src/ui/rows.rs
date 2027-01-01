//! Rows and cards for list and grid views, bound to [`Item`]s.
//!
//! A row is 52 px (token `player.row-height`): leading art, number or
//! avatar, two lines of type (`type-roles.list-title`, `list-secondary`),
//! and trailing detail and buttons. Rows are recycled by the views; binding
//! connects to the item so a placeholder fills in when its page arrives.
//!
//! After Apple Music and Media Player (design-controls.md, "Library"): the
//! row of the song that is playing is tinted (`accent-soft`, accent text)
//! and shows a level glyph that moves only while playing; an album card
//! lifts on hover.
//!
//! v0.0.9 (docs/ui.md, "Rows and cards"): while the pointer is over a song
//! row or it has keyboard focus, a play button shows over its artwork (or
//! its number) and More at its end; the play button plays from that row, as
//! activating it does. Album and playlist cards show a glass play button on
//! the cover and More. Right-click (or a finger's long press on a row) opens
//! the same menu as More, on every row and card. The phone layout, which has
//! no hover, shows More on every row and card.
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

use crate::logic::format;
use crate::logic::links::{self, MainAction};
use crate::logic::rows::{
    HEART_WIDTH, LENGTH_WIDTH, Name, TRAILING_GAP, card_plays, names_markup, row_plays,
};
use crate::ui::actions;
use crate::ui::i18n::{tr, trf};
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
use crate::ui::widgets::rowtext::RowText;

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

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ListRow {
        pub art: RefCell<Option<Art>>,
        pub number: RefCell<Option<gtk::Label>>,
        /// Over the number or the artwork: the level glyph on the playing
        /// row.
        pub level: RefCell<Option<Level>>,
        /// Over the number or the artwork, on hover or keyboard focus: plays
        /// from this row (not on the playing row, which shows its level).
        pub play: RefCell<Option<gtk::Button>>,
        /// The song plays here: the play button is offered.
        pub plays: Cell<bool>,
        /// What the row shows of the playing: that it is its song, that the
        /// music moves, and the play button; `None` until it was told.
        pub marks: Cell<Option<(bool, bool, bool)>>,
        pub avatar: RefCell<Option<gtk::Label>>,
        /// The title over the line under it, and a song's album column.
        pub text: RowText,
        pub detail: gtk::Label,
        /// A song row's length, in its fixed column.
        pub length: RefCell<Option<gtk::Label>>,
        /// The row's parts (song rows, the album).
        pub style: Cell<Option<RowStyle>>,
        /// Shown on rows that open in their service (they cannot play
        /// here, but have a link).
        pub link: RefCell<Option<Glyph>>,
        /// The Downloaded mark (ADR-0025).
        pub downloaded: RefCell<Option<Glyph>>,
        pub heart: RefCell<Option<gtk::Button>>,
        /// The heart's column, kept on a song row that has no heart.
        pub heart_slot: RefCell<Option<gtk::Box>>,
        pub more: RefCell<Option<gtk::Button>>,
        pub remove: RefCell<Option<gtk::Button>>,
        pub item: RefCell<Option<(Item, glib::SignalHandlerId)>>,
        pub on_remove: RefCell<Option<Handler>>,
        /// What the play button does outside a list (a compact row).
        pub on_play: RefCell<Option<Handler>>,
        /// In a list view: the list item it shows, whose position the play
        /// button activates.
        pub list_item: RefCell<Option<glib::WeakRef<gtk::ListItem>>>,
        /// Where it is on its way to its place (`ui::rowmoves`).
        pub mover: Mover,
        /// It has shown something before.
        pub filled: Cell<bool>,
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
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for ListRow {}

    impl WidgetImpl for ListRow {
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
    }

    impl BoxImpl for ListRow {}

    #[derive(Default)]
    pub struct Card {
        pub art: RefCell<Option<Art>>,
        pub play: RefCell<Option<gtk::Button>>,
        pub more: RefCell<Option<gtk::Button>>,
        pub title: gtk::Label,
        pub subtitle: gtk::Label,
        pub item: RefCell<Option<(Item, glib::SignalHandlerId)>>,
        /// Where it is on its way to its place (`ui::rowmoves`).
        pub mover: Mover,
    }

    impl std::fmt::Debug for Card {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Card").finish_non_exhaustive()
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Card {
        const NAME: &'static str = "JfCard";
        type Type = super::Card;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for Card {}

    impl WidgetImpl for Card {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.mover.draw(&*self.obj(), snapshot, |snapshot| {
                self.parent_snapshot(snapshot);
            });
        }
    }

    impl BoxImpl for Card {}
}

/// The tint of the row of the song that plays, with the corners of its row
/// (`radius.r-md`). The row draws it, not the stylesheet: it goes where the row
/// goes.
fn tint(row: &ListRow, snapshot: &gtk::Snapshot) {
    let whole = gtk::graphene::Rect::new(0.0, 0.0, row.width() as f32, row.height() as f32);
    let radius = style::corner(jf_tokens::radius::R_MD).min(whole.height() / 2.0);
    snapshot.push_rounded_clip(&gtk::gsk::RoundedRect::from_rect(whole, radius));
    snapshot.append_color(&style::style().rgba("accent.accent-soft"), &whole);
    snapshot.pop();
}

glib::wrapper! {
    /// A list row: art or number, title and subtitle, detail and buttons.
    pub struct ListRow(ObjectSubclass<imp::ListRow>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl ListRow {
    pub fn new(style: RowStyle) -> ListRow {
        let row: ListRow = glib::Object::builder()
            .property("orientation", gtk::Orientation::Horizontal)
            .property("spacing", 12)
            .build();
        row.add_css_class("list-row");
        let imp = row.imp();
        if style.drag {
            let handle = Glyph::new("drag", 16);
            handle.add_css_class("drag-handle");
            row.append(&handle);
        }
        let level = Level::new(14);
        level.add_css_class("row-level");
        level.set_visible(false);
        // The play button over the artwork or the number, shown on hover or
        // keyboard focus (CSS): plays from this row, as activating it does.
        // Return on the row does the same, so it takes no keyboard stop.
        let play = gtk::Button::builder()
            .focusable(false)
            .focus_on_click(false)
            .visible(false)
            .build();
        buttons::tip(&play, || tr("Play"));
        play.add_css_class("row-play-button");
        play.connect_clicked(glib::clone!(
            #[weak]
            row,
            move |_| row.activate_row()
        ));
        match style.leading {
            Leading::Art => {
                let side = if style.compact { 44 } else { 40 };
                let art = Art::new(side, jf_tokens::artwork::RADIUS_LIST);
                art.set_size_request(side, side);
                art.set_valign(gtk::Align::Center);
                art.set_hexpand(false);
                // The playing row's level glyph and the play button sit on a
                // scrim over the art.
                level.add_css_class("over-art");
                play.set_child(Some(&Glyph::new("play", 18)));
                play.add_css_class("over-art");
                let stack = gtk::Overlay::new();
                stack.set_child(Some(&art));
                stack.add_overlay(&level);
                stack.add_overlay(&play);
                stack.set_valign(gtk::Align::Center);
                row.append(&stack);
                *imp.art.borrow_mut() = Some(art);
            }
            Leading::Number => {
                let n = gtk::Label::builder().width_chars(3).xalign(1.0).build();
                n.add_css_class("row-number");
                n.add_css_class("numeric");
                // Hovered or focused, the number gives way to the play
                // button.
                play.set_child(Some(&Glyph::new("play", Circle::Small.glyph())));
                play.set_halign(gtk::Align::End);
                play.set_valign(gtk::Align::Center);
                level.set_halign(gtk::Align::End);
                level.set_margin_end(4);
                let stack = gtk::Overlay::new();
                stack.set_child(Some(&n));
                stack.add_overlay(&play);
                stack.add_overlay(&level);
                stack.add_css_class("row-lead");
                row.append(&stack);
                *imp.number.borrow_mut() = Some(n);
            }
            Leading::Avatar => {
                let a = gtk::Label::new(None);
                a.add_css_class("avatar");
                a.set_size_request(40, 40);
                a.set_valign(gtk::Align::Center);
                row.append(&a);
                *imp.avatar.borrow_mut() = Some(a);
            }
        }
        if style.leading != Leading::Avatar {
            *imp.level.borrow_mut() = Some(level);
            *imp.play.borrow_mut() = Some(play);
        }
        imp.style.set(Some(style));
        register(&row);
        imp.text.set_hexpand(true);
        row.append(&imp.text);
        // The artist and the album open their pages, as Go to Artist and Go
        // to Album do.
        for label in imp.text.link_labels() {
            connect_name_links(
                &label,
                glib::clone!(
                    #[weak]
                    row,
                    move |key| row.open_name(key)
                ),
            );
        }
        let downloaded = Glyph::new("download", 16);
        downloaded.add_css_class("downloaded-mark");
        downloaded.set_valign(gtk::Align::Center);
        buttons::tip(&downloaded, || tr("Downloaded"));
        downloaded.update_property(&[gtk::accessible::Property::Label(&tr("Downloaded"))]);
        downloaded.set_visible(false);
        row.append(&downloaded);
        *imp.downloaded.borrow_mut() = Some(downloaded);
        imp.detail.add_css_class("row-detail");
        imp.detail.add_css_class("numeric");
        imp.detail.set_valign(gtk::Align::Center);
        imp.detail.set_ellipsize(gtk::pango::EllipsizeMode::End);
        imp.detail.set_max_width_chars(28);
        row.append(&imp.detail);
        let link = Glyph::new("link", 16);
        link.add_css_class("row-link");
        link.set_valign(gtk::Align::Center);
        link.set_visible(false);
        row.append(&link);
        *imp.link.borrow_mut() = Some(link);
        // A song row's heart, length and More keep fixed columns 4 px apart,
        // so they line up down the list.
        let trailing = gtk::Box::new(gtk::Orientation::Horizontal, TRAILING_GAP);
        trailing.set_valign(gtk::Align::Center);
        if style.heart {
            let shown = row.downgrade();
            let heart = buttons::row_icon(Circle::Heart, "heart", move || {
                let data = shown.upgrade().and_then(|row| row.data());
                heart_hint(data.is_some_and(|d| d.favorite))
            });
            heart.add_css_class("row-button");
            heart.add_css_class("row-heart");
            heart.connect_clicked(glib::clone!(
                #[weak]
                row,
                move |_| {
                    if let Some(data) = row.data() {
                        actions::toggle_favorite(&row, &data);
                    }
                }
            ));
            let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            slot.set_size_request(HEART_WIDTH, -1);
            slot.append(&heart);
            trailing.append(&slot);
            let length = gtk::Label::builder()
                .xalign(1.0)
                .width_request(LENGTH_WIDTH)
                .valign(gtk::Align::Center)
                .build();
            length.add_css_class("row-detail");
            length.add_css_class("row-length");
            length.add_css_class("numeric");
            trailing.append(&length);
            *imp.heart.borrow_mut() = Some(heart);
            *imp.heart_slot.borrow_mut() = Some(slot);
            *imp.length.borrow_mut() = Some(length);
        }
        if style.more {
            // More at the row's end, shown on hover or keyboard focus (CSS):
            // the same menu as a right click.
            let more = buttons::row_icon(Circle::Small, "more", || tr("More"));
            more.add_css_class("row-button");
            more.add_css_class("row-more");
            more.connect_clicked(glib::clone!(
                #[weak]
                row,
                move |b| {
                    if let Some(data) = row.data() {
                        actions::popup_menu(b, &data);
                    }
                }
            ));
            trailing.append(&more);
            *imp.more.borrow_mut() = Some(more);
        }
        row.append(&trailing);
        let remove_label = match style.remove {
            Removal::None => None,
            Removal::Queue => Some(tr("Remove from Queue")),
            Removal::Playlist => Some(tr("Remove from Playlist")),
        };
        if let Some(label) = remove_label {
            let words = label.clone();
            let remove = buttons::row_icon(Circle::Small, "close", move || words.clone());
            remove.update_property(&[gtk::accessible::Property::Label(&label)]);
            remove.add_css_class("row-button");
            remove.connect_clicked(glib::clone!(
                #[weak]
                row,
                move |_| {
                    let handler = row.imp().on_remove.borrow().clone();
                    if let (Some(h), Some(data)) = (handler, row.data()) {
                        h(&data);
                    }
                }
            ));
            row.append(&remove);
            *imp.remove.borrow_mut() = Some(remove);
        }
        // Right click, or a finger's long press: the item's menu. A mouse
        // has the right click; a long press of its button would open the
        // menu while the button is down (see `add_menu_click`).
        add_menu_click(&row, ListRow::data);
        let press = gtk::GestureLongPress::builder().touch_only(true).build();
        press.connect_pressed(glib::clone!(
            #[weak]
            row,
            move |_, x, y| {
                if let Some(data) = row.data() {
                    actions::popup_menu_at(&row, &data, x, y);
                }
            }
        ));
        row.add_controller(press);
        row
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
        let item = self.imp().list_item.borrow().as_ref().and_then(|w| w.upgrade());
        if let Some(position) = item
            .map(|i| i.position())
            .filter(|p| *p != gtk::INVALID_LIST_POSITION)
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
            move |_| row.update()
        ));
        *self.imp().item.borrow_mut() = Some((item.clone(), id));
        self.update();
        rowhearts::ask(item);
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

    fn update(&self) {
        let imp = self.imp();
        let data = self.data();
        let d = data.as_ref();
        if d.is_none() && imp.filled.get() {
            // Its words come in a moment (the list scrolls on): only they go, and the
            // rest stays as the last one had it, which the next one has too.
            imp.text.blank();
            for label in [Some(imp.detail.clone()), imp.length.borrow().clone()] {
                label.iter().for_each(|label| label.set_label(""));
            }
            if let Some(art) = imp.art.borrow().as_ref() {
                art.set_art(None);
            }
            return;
        }
        imp.filled.set(d.is_some());
        let style = imp.style.get().unwrap_or(RowStyle::TRACK);
        // A song row keeps its heart's and its length's columns.
        let song = style.heart && d.is_some_and(is_song);
        imp.text.set_title(d.map_or("", |d| d.title.as_str()));
        match d.and_then(|d| Some((d, d.names.as_ref()?))) {
            Some((d, names)) if style.heart => self.show_names(d, names, style.album),
            Some((_, names)) if style.compact => imp.text.set_plain_line(&names.artist),
            _ => imp.text.set_plain_line(d.map_or("", |d| d.subtitle.as_str())),
        }
        let detail = d.map_or("", |d| d.detail.as_str());
        imp.detail.set_label(if song { "" } else { detail });
        imp.detail.set_visible(!song && !detail.is_empty());
        if let Some(length) = imp.length.borrow().as_ref() {
            length.set_label(if song { detail } else { "" });
            // Phones leave out the length.
            length.set_visible(song && !crate::ui::window::is_phone());
        }
        if let Some(slot) = imp.heart_slot.borrow().as_ref() {
            slot.set_visible(song);
        }
        if let Some(art) = imp.art.borrow().as_ref() {
            art.set_art(d.and_then(|d| d.art.clone()));
            art.set_round(d.is_some_and(|d| d.kind == Kind::Artist));
        }
        if let Some(n) = imp.number.borrow().as_ref() {
            n.set_label(
                &d.and_then(|d| d.number)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            );
        }
        if let Some(a) = imp.avatar.borrow().as_ref() {
            a.set_label(&d.map(|d| format::initials(&d.title)).unwrap_or_default());
        }
        if let Some(h) = imp.heart.borrow().as_ref() {
            // An outline until the song is a favourite; its label names the
            // song.
            let fav = d.is_some_and(|d| d.favorite);
            let track = d.and_then(|d| d.track.as_ref());
            paint_heart(h, fav, d.map_or("", |d| d.title.as_str()), track);
            h.set_visible(
                d.is_some_and(|d| matches!(d.track, Some(TrackRef::Library(_) | TrackRef::Source(_)))),
            );
        }
        // Items that cannot play here but have a link open in their service
        // (docs/ui.md, "Links and remote playback"); others are unavailable.
        let opens_link = d.is_some_and(|d| {
            d.source
                .as_deref()
                .is_some_and(|s| links::main_action(s) == MainAction::OpenLink)
        });
        let playable = d.is_none_or(|d| d.playable);
        self.set_sensitive(playable || opens_link);
        if playable {
            self.remove_css_class("unplayable");
        } else {
            self.add_css_class("unplayable");
        }
        let service = opens_link
            .then(|| d.and_then(actions::link_of).map(|(_, service)| service))
            .flatten();
        if let Some(l) = imp.link.borrow().as_ref() {
            l.set_visible(service.is_some());
        }
        if let Some(m) = imp.downloaded.borrow().as_ref() {
            m.set_visible(d.is_some_and(|d| d.downloaded));
        }
        imp.plays.set(d.is_some_and(|d| {
            row_plays(d.track.is_some(), d.playable, d.source.as_deref())
                || (style.compact
                    && card_plays(item_kind(d), d.playable)
                    && actions::collection_of(d).is_some())
        }));
        let title = d.map_or("", |d| d.title.as_str());
        if let Some(play) = imp.play.borrow().as_ref() {
            let label = trf("Play {title}", &[("title", title)]);
            play.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
        if let Some(more) = imp.more.borrow().as_ref() {
            let label = trf("More for {title}", &[("title", title)]);
            more.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
        let opens = service.map(|s| actions::open_in_label(&s));
        if self.tooltip_text().as_deref() != opens.as_deref() {
            self.set_tooltip_text(opens.as_deref());
        }
        // One accessible name for the row: title and subtitle (and why it
        // cannot play).
        if let Some(d) = d {
            let reason = d.reason.as_deref().filter(|_| !playable);
            let name = format::dot_join([Some(d.title.as_str()), Some(d.subtitle.as_str()), reason]);
            self.update_property(&[gtk::accessible::Property::Label(&name)]);
        }
        self.mark_playing(&Playing::now());
        if d.is_some() {
            rowmoves::filled();
        }
    }

    /// A song's names under its title, and its album in its column: links to
    /// their pages where they have one, except on phones.
    fn show_names(&self, d: &ItemData, names: &SongNames, album: bool) {
        let links = !crate::ui::window::is_phone();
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
        self.imp().text.set_song_lines(
            &names_markup(&narrow, after),
            &names_markup(&[artist], after),
            album.map(|a| names_markup(&[a], None)).as_deref(),
        );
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
        if current {
            self.add_css_class("playing");
        } else {
            self.remove_css_class("playing");
        }
        if let Some(level) = imp.level.borrow().as_ref() {
            level.set_visible(current);
            level.set_playing(moves);
        }
        if let Some(play) = imp.play.borrow().as_ref() {
            play.set_visible(offers_play);
        }
        if offers_play {
            self.add_css_class("plays");
        } else {
            self.remove_css_class("plays");
        }
    }
}

/// Right click: the item's menu at the pointer, once the button is up (as
/// GTK's menu buttons open theirs). The press is claimed so the widget's
/// other gestures leave it. A menu shown while the button is down takes
/// over the press's grab, and GTK 4.14 then warns "Broken accounting of
/// active state" for the menu when the button comes up.
fn add_menu_click<W: IsA<gtk::Widget>>(widget: &W, data: fn(&W) -> Option<ItemData>) {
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
                let rows: Vec<ListRow> =
                    ROWS.with(|r| r.borrow().iter().filter_map(|w| w.upgrade()).collect());
                let playing = Playing::now();
                for row in rows {
                    // Phones leave out the length and the links.
                    if layout {
                        row.update();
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

glib::wrapper! {
    /// A grid card: artwork, title and subtitle.
    pub struct Card(ObjectSubclass<imp::Card>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl Card {
    pub fn new(size: i32) -> Card {
        let card: Card = glib::Object::builder()
            .property("orientation", gtk::Orientation::Vertical)
            .property("spacing", 6)
            .build();
        card.add_css_class("card-tile");
        let imp = card.imp();
        let art = Art::new(size, jf_tokens::artwork::RADIUS_GRID);
        // Grid views size columns by the narrowest child: never so wide
        // that two columns miss a 360 px window.
        art.set_min_size((size * 7 / 8).min(crate::logic::layout::GRID_COVER_MIN));
        art.add_css_class("grid-art");
        // Hovering or focusing lifts the cover and shows a glass play button
        // in its bottom start corner that plays the album or playlist, and
        // More in its top end corner.
        let shown = card.downgrade();
        let play = buttons::row_icon(Circle::Bar, "play", move || {
            let data = shown.upgrade().and_then(|card| card.data());
            play_label(data.as_ref())
        });
        play.set_halign(gtk::Align::Start);
        play.set_valign(gtk::Align::End);
        play.add_css_class("prominent");
        play.add_css_class("card-play");
        play.add_css_class("veil");
        play.connect_clicked(glib::clone!(
            #[weak]
            card,
            move |_| {
                if let Some(c) = card.data().as_ref().and_then(actions::collection_of) {
                    actions::play(c, 0, false);
                }
            }
        ));
        let more = buttons::row_icon(Circle::Small, "more", || tr("More"));
        more.set_halign(gtk::Align::End);
        more.set_valign(gtk::Align::Start);
        more.add_css_class("prominent");
        more.add_css_class("card-more");
        more.add_css_class("veil");
        more.connect_clicked(glib::clone!(
            #[weak]
            card,
            move |b| {
                if let Some(data) = card.data() {
                    actions::popup_menu(b, &data);
                }
            }
        ));
        let cover = gtk::Overlay::new();
        cover.add_css_class("card-cover");
        cover.set_child(Some(&art));
        cover.add_overlay(&play);
        cover.add_overlay(&more);
        card.append(&cover);
        *imp.art.borrow_mut() = Some(art);
        *imp.play.borrow_mut() = Some(play);
        *imp.more.borrow_mut() = Some(more);
        for (label, class) in [(&imp.title, "card-title"), (&imp.subtitle, "card-subtitle")] {
            label.set_xalign(0.0);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_single_line_mode(true);
            label.add_css_class(class);
            from_the_start(label);
            card.append(label);
        }
        add_menu_click(&card, Card::data);
        card
    }

    pub fn data(&self) -> Option<ItemData> {
        self.imp().item.borrow().as_ref().and_then(|(i, _)| i.data())
    }

    /// What it shows, whichever card shows it (`ItemData::key`).
    pub fn key(&self) -> Option<String> {
        self.imp().item.borrow().as_ref()?.0.with(|d| d?.key())
    }

    pub fn mover(&self) -> Mover {
        self.imp().mover.clone()
    }

    /// Its cover.
    pub fn art(&self) -> Option<Art> {
        self.imp().art.borrow().clone()
    }

    /// Makes a card outside a grid view open its item when clicked or when
    /// Enter or Space is pressed on it (it takes the keyboard focus). Its
    /// play button keeps its own click.
    pub fn set_open(&self, open: impl Fn(&ItemData) + 'static) {
        self.set_focusable(true);
        self.add_css_class("card-button");
        self.set_cursor_from_name(Some("pointer"));
        let open = Rc::new(open);
        let click = gtk::GestureClick::builder().button(1).build();
        let o = open.clone();
        click.connect_released(glib::clone!(
            #[weak(rename_to = card)]
            self,
            move |g, _, x, y| {
                if card.contains(x, y)
                    && let Some(d) = card.data()
                {
                    g.set_state(gtk::EventSequenceState::Claimed);
                    // Going back focuses the card that opened the page
                    // (PRI-06).
                    card.grab_focus();
                    o(&d);
                }
            }
        ));
        self.add_controller(click);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(
            #[weak(rename_to = card)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| match key {
                gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter | gtk::gdk::Key::space => {
                    if let Some(d) = card.data() {
                        open(&d);
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        ));
        self.add_controller(keys);
    }

    pub fn bind(&self, item: &Item) {
        self.unbind();
        let id = item.connect_changed(glib::clone!(
            #[weak(rename_to = card)]
            self,
            move |_| card.update()
        ));
        *self.imp().item.borrow_mut() = Some((item.clone(), id));
        self.update();
    }

    pub fn unbind(&self) {
        if let Some((item, id)) = self.imp().item.borrow_mut().take() {
            item.disconnect(id);
        }
    }

    fn update(&self) {
        let imp = self.imp();
        let data = self.data();
        let d = data.as_ref();
        imp.title.set_label(d.map_or("", |d| d.title.as_str()));
        imp.subtitle.set_label(d.map_or("", |d| d.subtitle.as_str()));
        if let Some(art) = imp.art.borrow().as_ref() {
            art.set_art(d.and_then(|d| d.art.clone()));
        }
        if let Some(play) = imp.play.borrow().as_ref() {
            let playable = d
                .is_some_and(|d| card_plays(item_kind(d), d.playable) && actions::collection_of(d).is_some());
            play.set_visible(playable);
            play.update_property(&[gtk::accessible::Property::Label(&play_label(d))]);
        }
        if let Some(more) = imp.more.borrow().as_ref() {
            let label = trf(
                "More for {title}",
                &[("title", d.map_or("", |d| d.title.as_str()))],
            );
            more.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
        if let Some(d) = d {
            let name = format::dot_join([Some(d.title.as_str()), Some(d.subtitle.as_str())]);
            self.update_property(&[gtk::accessible::Property::Label(&name)]);
            rowmoves::filled();
        }
    }
}

/// "Play {title}", for a cover's play button.
fn play_label(data: Option<&ItemData>) -> String {
    trf(
        "Play {title}",
        &[("title", data.map_or("", |d| d.title.as_str()))],
    )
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

/// A factory of grid cards with artwork of natural `size`.
pub fn card_factory(size: i32) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, obj| {
        let Some(li) = obj.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        li.set_child(Some(&Card::new(size)));
    });
    factory.connect_bind(|_, obj| {
        let Some(li) = obj.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let (Some(card), Some(item)) = (
            li.child().and_downcast::<Card>(),
            li.item().and_downcast::<Item>(),
        ) {
            card.bind(&item);
        }
    });
    factory.connect_unbind(|_, obj| {
        let Some(li) = obj.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let Some(card) = li.child().and_downcast::<Card>() {
            card.unbind();
        }
    });
    factory
}
