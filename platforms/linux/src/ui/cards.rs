//! Cards for grids and shelves, bound to [`Item`]s: a cover with a title and a line
//! under it (docs/ui.md, "Rows and cards").
//!
//! While the pointer is over a card or it has keyboard focus the cover lifts and shows
//! a glass play button, which plays the album or the playlist, and More. Right-click
//! opens the same menu. The phone layout, which has no hover, shows More on every card.
//!
//! As a list's rows (`ui::rows`), a card makes and fills itself when it is seen, and
//! nothing it shows makes it ask for other room.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use jf_tokens::type_roles::{LIST_SECONDARY, LIST_TITLE};

use crate::logic::format;
use crate::logic::rows::card_plays;
use crate::ui::actions;
use crate::ui::i18n::{tr, trf};
use crate::ui::later::{self, Filling};
use crate::ui::models::{Item, ItemData};
use crate::ui::rowmoves;
use crate::ui::rows::{POINTED, add_menu_click, item_kind, set_class};
use crate::ui::widgets::art::Art;
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::motion::Mover;
use crate::ui::widgets::textcell::TextCell;

/// Between the cover, the title and the line under it.
const GAP: i32 = 6;

/// What a card is made of, from the first time it shows something.
#[derive(Debug)]
struct Parts {
    /// The cover and what is on it, which lift together.
    cover: gtk::Overlay,
    art: Art,
    title: TextCell,
    subtitle: TextCell,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Card {
        /// The cover's natural size.
        pub size: Cell<i32>,
        pub(super) parts: RefCell<Option<Rc<Parts>>>,
        /// On the cover of the one the pointer or the keyboard is on: made then.
        pub play: RefCell<Option<gtk::Button>>,
        pub more: RefCell<Option<gtk::Button>>,
        pub pointed: Cell<bool>,
        pub item: RefCell<Option<(Item, glib::SignalHandlerId)>>,
        /// The grid's cell around it, whose state is the card's.
        pub around: RefCell<Option<(glib::WeakRef<gtk::Widget>, glib::SignalHandlerId)>>,
        /// Where it is on its way to its place (`ui::rowmoves`).
        pub mover: Mover,
        pub filling: Filling,
        /// How high its words were when it was asked for its size.
        pub asked: Cell<i32>,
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
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            // No `box`, whose rules look at the pointer (`ui::rows`).
            klass.set_css_name("coverbox");
            klass.set_accessible_role(gtk::AccessibleRole::Generic);
        }
    }

    impl ObjectImpl for Card {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Card {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let size = self.size.get();
            if orientation == gtk::Orientation::Horizontal {
                // Grid views size columns by the narrowest child: never so wide that two
                // columns miss a 360 px window.
                return (super::least(size), size, -1, -1);
            }
            // The words are as high as those of the cards that were seen: this one may
            // have none yet.
            let words = match self.parts.borrow().as_ref() {
                Some(parts) => super::words_height(parts),
                None => WORDS_HEIGHT.with(Cell::get),
            };
            WORDS_HEIGHT.with(|height| height.set(words));
            self.asked.set(words);
            let side = if for_size > 0 { for_size } else { size };
            (side + words, side + words, -1, -1)
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let Some(parts) = self.parts.borrow().clone() else {
                return;
            };
            let mut y = 0;
            for (child, high) in [
                (parts.cover.upcast_ref::<gtk::Widget>(), width),
                (parts.title.upcast_ref(), super::high(&parts.title)),
                (parts.subtitle.upcast_ref(), super::high(&parts.subtitle)),
            ] {
                let _ = child.measure(gtk::Orientation::Horizontal, -1);
                child.size_allocate(&gtk::Allocation::new(0, y, width, high), -1);
                y += high + GAP;
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.mover.draw(&*self.obj(), snapshot, |snapshot| {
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
            let card = self.obj();
            // The first of all says how high the words are.
            if WORDS_HEIGHT.with(Cell::get) == 0 {
                card.parts();
            }
            let cell = card
                .parent()
                .filter(|around| matches!(around.css_name().as_str(), "child" | "flowboxchild"));
            if let Some(cell) = cell {
                let id = cell.connect_state_flags_changed(glib::clone!(
                    #[weak]
                    card,
                    move |_, _| card.point()
                ));
                *self.around.borrow_mut() = Some((cell.downgrade(), id));
            }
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
    /// How high the words under a cover are, with the gaps, as the last card that was
    /// asked had them.
    static WORDS_HEIGHT: Cell<i32> = const { Cell::new(0) };
}

fn least(size: i32) -> i32 {
    (size * 7 / 8).min(crate::logic::layout::GRID_COVER_MIN)
}

fn high(cell: &TextCell) -> i32 {
    cell.measure(gtk::Orientation::Vertical, -1).1
}

fn words_height(parts: &Parts) -> i32 {
    GAP + high(&parts.title) + GAP + high(&parts.subtitle)
}

glib::wrapper! {
    /// A grid card: artwork, title and subtitle.
    pub struct Card(ObjectSubclass<imp::Card>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Card {
    /// A card whose cover is `size` px wide where nothing says otherwise.
    pub fn new(size: i32) -> Card {
        let card: Card = glib::Object::new();
        card.imp().size.set(size);
        card.add_css_class("card-tile");
        card
    }

    /// Its parts, made the first time.
    fn parts(&self) -> Rc<Parts> {
        if let Some(parts) = self.imp().parts.borrow().as_ref() {
            return parts.clone();
        }
        let size = self.imp().size.get();
        let art = Art::new(size, jf_tokens::artwork::RADIUS_GRID);
        art.set_min_size(least(size));
        art.add_css_class("grid-art");
        let cover = gtk::Overlay::new();
        cover.add_css_class("card-cover");
        cover.set_child(Some(&art));
        let parts = Rc::new(Parts {
            cover,
            art,
            title: TextCell::new("card-title", LIST_TITLE.line_height),
            subtitle: TextCell::new("card-subtitle", LIST_SECONDARY.line_height),
        });
        for child in [
            parts.cover.upcast_ref::<gtk::Widget>(),
            parts.title.upcast_ref(),
            parts.subtitle.upcast_ref(),
        ] {
            child.set_parent(self);
        }
        add_menu_click(self, Card::data);
        *self.imp().parts.borrow_mut() = Some(parts.clone());
        parts
    }

    /// A glass play button in the cover's bottom start corner, which plays the album or
    /// the playlist.
    fn play_button(&self) -> gtk::Button {
        let shown = self.downgrade();
        let play = buttons::row_icon(Circle::Bar, "play", move || {
            let data = shown.upgrade().and_then(|card| card.data());
            play_label(data.as_ref())
        });
        play.set_halign(gtk::Align::Start);
        play.set_valign(gtk::Align::End);
        for class in ["prominent", "card-play", "veil"] {
            play.add_css_class(class);
        }
        play.connect_clicked(glib::clone!(
            #[weak(rename_to = card)]
            self,
            move |_| {
                if let Some(c) = card.data().as_ref().and_then(actions::collection_of) {
                    actions::play(c, 0, false);
                }
            }
        ));
        play
    }

    /// More in its top end corner.
    fn more_button(&self) -> gtk::Button {
        let more = buttons::row_icon(Circle::Small, "more", || tr("More"));
        more.set_halign(gtk::Align::End);
        more.set_valign(gtk::Align::Start);
        for class in ["prominent", "card-more", "veil"] {
            more.add_css_class(class);
        }
        more.connect_clicked(glib::clone!(
            #[weak(rename_to = card)]
            self,
            move |b| {
                if let Some(data) = card.data() {
                    actions::popup_menu(b, &data);
                }
            }
        ));
        more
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

    pub fn filling(&self) -> &Filling {
        &self.imp().filling
    }

    /// Its cover, once it has one.
    pub fn art(&self) -> Option<Art> {
        self.imp().parts.borrow().as_ref().map(|parts| parts.art.clone())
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
            move |_| card.outdate()
        ));
        *self.imp().item.borrow_mut() = Some((item.clone(), id));
        self.outdate();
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
        if let Some(art) = self.art() {
            art.stop_waiting();
        }
        later::when_there_is_time(self, filling);
    }

    /// Shows what its item says, if it does not yet.
    pub fn catch_up(&self) {
        if !self.filling().take() {
            return;
        }
        let parts = self.parts();
        let data = self.data();
        let d = data.as_ref();
        parts.title.set_text(d.map_or("", |d| d.title.as_str()));
        parts.subtitle.set_text(d.map_or("", |d| d.subtitle.as_str()));
        parts.art.set_art(d.and_then(|d| d.art.clone()));
        if crate::ui::window::is_phone() {
            self.show_more(&parts);
        }
        self.point();
        if words_height(&parts) != self.imp().asked.get() {
            // Its text has another size than when it was asked without it.
            self.queue_resize();
        }
        if let Some(d) = d {
            let name = format::dot_join([Some(d.title.as_str()), Some(d.subtitle.as_str())]);
            let name = [gtk::accessible::Property::Label(&name)];
            self.update_property(&name);
            if let Some((cell, _)) = self.imp().around.borrow().as_ref()
                && let Some(cell) = cell.upgrade()
            {
                cell.update_property(&name);
            }
            rowmoves::filled();
        }
    }

    /// Lifts the cover of the card that the pointer or the keyboard is on, and shows
    /// Play and More on it.
    fn point(&self) {
        use gtk::StateFlags as State;
        let imp = self.imp();
        let Some(parts) = imp.parts.borrow().clone() else {
            return;
        };
        let on = State::PRELIGHT | State::FOCUS_VISIBLE;
        let around = imp
            .around
            .borrow()
            .as_ref()
            .and_then(|(around, _)| around.upgrade());
        let on = self.state_flags().intersects(on)
            || around.is_some_and(|around| around.state_flags().intersects(on));
        if !on && !imp.pointed.get() {
            return;
        }
        imp.pointed.set(on);
        if on {
            let data = self.data();
            let plays = data
                .as_ref()
                .is_some_and(|d| card_plays(item_kind(d), d.playable) && actions::collection_of(d).is_some());
            if plays && imp.play.borrow().is_none() {
                let play = self.play_button();
                parts.cover.add_overlay(&play);
                // It fades in: from what it is without the class.
                let _ = play.color();
                *imp.play.borrow_mut() = Some(play);
            }
            if let Some(play) = imp.play.borrow().as_ref() {
                play.set_visible(plays);
                play.update_property(&[gtk::accessible::Property::Label(&play_label(data.as_ref()))]);
            }
            self.show_more(&parts);
        }
        set_class(&parts.cover, POINTED, on);
        set_class(&parts.art, POINTED, on);
        for button in [&imp.play, &imp.more] {
            if let Some(button) = button.borrow().as_ref() {
                set_class(button, POINTED, on);
            }
        }
    }

    fn show_more(&self, parts: &Parts) {
        let there = self.imp().more.borrow().clone();
        let more = there.unwrap_or_else(|| {
            let more = self.more_button();
            parts.cover.add_overlay(&more);
            let _ = more.color();
            *self.imp().more.borrow_mut() = Some(more.clone());
            more
        });
        let title = self.data().map(|d| d.title).unwrap_or_default();
        let label = trf("More for {title}", &[("title", &title)]);
        more.update_property(&[gtk::accessible::Property::Label(&label)]);
    }
}

/// "Play {title}", for a cover's play button.
fn play_label(data: Option<&ItemData>) -> String {
    trf(
        "Play {title}",
        &[("title", data.map_or("", |d| d.title.as_str()))],
    )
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
