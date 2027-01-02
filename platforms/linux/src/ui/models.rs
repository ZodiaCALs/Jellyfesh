//! List items and the lazily paged list model.
//!
//! One item type serves every list (albums, artists, songs, playlists, queue
//! entries, search and browse results): it carries what a row shows and what
//! a click plays. A [`PagedModel`] knows only its length; when a view binds
//! an item whose page is missing, the model asks its loader (a query on the
//! query thread) and fills the placeholder items when the page arrives, so
//! bound rows update in place.
//!
//! When the data changes only the pages that a view shows are read again, and the
//! rows stay as they are until all of them are there: then every row goes to its
//! new place in one change ([`PagedModel::reload`]), which the list lets its rows
//! glide through (`ui::rowmoves`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::OnceLock;

use gtk::gio;
use gtk::glib::{self, subclass::Signal};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use jf_core::{SourceItem, TrackRef};

use crate::logic::paging::{PAGE_SIZE, Pages, page_range};
use crate::ui::thumbs::ArtKey;

/// What an item stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Track,
    Album,
    Artist,
    Playlist,
    /// A queue entry (`uid` set).
    QueueEntry,
    /// A playlist entry (`id` is the entry id).
    PlaylistEntry,
    /// An item from a source plugin (search or browse).
    Source,
}

/// What a row shows and acts on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemData {
    pub kind: Kind,
    /// Library id of the album, artist, track or playlist; entry id for
    /// playlist entries.
    pub id: i64,
    pub title: String,
    pub subtitle: String,
    /// Right-hand detail: a duration, a year, a count.
    pub detail: String,
    /// Track number or list position.
    pub number: Option<u32>,
    pub art: Option<ArtKey>,
    pub track: Option<TrackRef>,
    pub album_id: Option<i64>,
    pub artist_id: Option<i64>,
    /// A library song's artist as tagged, for Go to Artist (the core gives
    /// songs an artist name, not an id).
    pub artist: Option<String>,
    pub uid: u64,
    pub favorite: bool,
    /// Its list does not say whether the song is a favourite: its row asks
    /// the core (`rowhearts.rs`).
    pub asks_heart: bool,
    /// False for missing files and items a source will not play here.
    pub playable: bool,
    pub source: Option<Box<SourceItem>>,
    /// A source's song with a finished download (it plays the file): the
    /// Downloaded mark (ADR-0025).
    pub downloaded: bool,
    /// A song's names under its title and in its row's album column
    /// (docs/ui.md, v0.0.10).
    pub names: Option<SongNames>,
    /// Why it cannot play here, in its source's words.
    pub reason: Option<String>,
}

/// What a song row shows under its title (docs/ui.md, v0.0.10): the artist
/// and the album, which link to their pages, and the words after them
/// ("Also in …", why it cannot play here). From 720 px of row width the
/// album has a column of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SongNames {
    pub artist: String,
    pub album: Option<String>,
    pub after: Option<String>,
}

impl ItemData {
    /// What it stands for, the same in every list and after every reading: what
    /// says which row went where. `None` for one that says nothing of itself.
    pub fn key(&self) -> Option<String> {
        let of = |kind: &str, id: i64| Some(format!("{kind} {id}"));
        match self.kind {
            Kind::QueueEntry => Some(format!("queue {}", self.uid)),
            Kind::PlaylistEntry => of("entry", self.id),
            Kind::Album => of("album", self.id),
            Kind::Artist => of("artist", self.id),
            Kind::Playlist => of("playlist", self.id),
            Kind::Track | Kind::Source => match (&self.source, &self.track) {
                (Some(s), _) => Some(format!("{} {:?} {}", s.source, s.kind, s.id)),
                (None, Some(track)) => Some(format!("{track:?}")),
                (None, None) if self.id != 0 => of("track", self.id),
                (None, None) => None,
            },
        }
    }
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Item {
        pub data: RefCell<Option<ItemData>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Item {
        const NAME: &'static str = "JfItem";
        type Type = super::Item;
    }

    impl ObjectImpl for Item {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![Signal::builder("changed").build()])
        }
    }
}

glib::wrapper! {
    /// A list item; empty (a placeholder) until its page is loaded.
    pub struct Item(ObjectSubclass<imp::Item>);
}

impl Item {
    pub fn new(data: Option<ItemData>) -> Item {
        let item: Item = glib::Object::new();
        *item.imp().data.borrow_mut() = data;
        item
    }

    pub fn data(&self) -> Option<ItemData> {
        self.imp().data.borrow().clone()
    }

    /// Reads the data without cloning it.
    pub fn with<R>(&self, f: impl FnOnce(Option<&ItemData>) -> R) -> R {
        f(self.imp().data.borrow().as_ref())
    }

    /// Shows `data`. The same again (a page read after a change elsewhere) tells
    /// nothing, so its row is not drawn again.
    pub fn set_data(&self, data: Option<ItemData>) {
        if self.with(|shown| shown == data.as_ref()) {
            return;
        }
        *self.imp().data.borrow_mut() = data;
        self.emit_by_name::<()>("changed", &[]);
    }

    /// Whether the item's song is a favourite, once known. Without a change
    /// nothing is told, so its row is not drawn again.
    pub fn set_favorite(&self, track: &TrackRef, favorite: bool) {
        let changed = match self.imp().data.borrow_mut().as_mut() {
            Some(d) if d.track.as_ref() == Some(track) => {
                std::mem::replace(&mut d.favorite, favorite) != favorite
            }
            _ => false,
        };
        if changed {
            self.emit_by_name::<()>("changed", &[]);
        }
    }

    /// Calls `f` whenever the data changes.
    pub fn connect_changed<F: Fn(&Item) + 'static>(&self, f: F) -> glib::SignalHandlerId {
        self.connect_local("changed", false, move |values| {
            if let Ok(item) = values[0].get::<Item>() {
                f(&item);
            }
            None
        })
    }
}

/// Loads `limit` items from `offset`, then calls `PagedModel::deliver`.
pub type Loader = Rc<dyn Fn(&PagedModel, u32, u32, u64)>;

/// Runs a change of a model's rows, around which the list that shows them lets them
/// glide.
pub type Arranger = Box<dyn Fn(&dyn Fn())>;

/// The pages that are read again after a change, and what has come of them.
#[derive(Debug)]
pub struct Arriving {
    len: u32,
    pages: BTreeMap<u32, Option<Vec<ItemData>>>,
    /// Whether each row keeps its item (and the view its place by it), or all are
    /// made anew (another order).
    keeps: bool,
}

mod paged {
    use super::*;

    #[derive(Default)]
    pub struct PagedModel {
        pub items: RefCell<Vec<Option<Item>>>,
        pub pages: RefCell<Pages>,
        pub loader: RefCell<Option<Loader>>,
        pub page_size: Cell<u32>,
        pub arriving: RefCell<Option<Arriving>>,
        pub arranger: RefCell<Option<Arranger>>,
    }

    impl std::fmt::Debug for PagedModel {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("PagedModel")
                .field("len", &self.items.borrow().len())
                .finish_non_exhaustive()
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PagedModel {
        const NAME: &'static str = "JfPagedModel";
        type Type = super::PagedModel;
        type Interfaces = (gio::ListModel,);
    }

    impl ObjectImpl for PagedModel {}

    impl ListModelImpl for PagedModel {
        fn item_type(&self) -> glib::Type {
            Item::static_type()
        }

        fn n_items(&self) -> u32 {
            u32::try_from(self.items.borrow().len()).unwrap_or(u32::MAX)
        }

        fn item(&self, position: u32) -> Option<glib::Object> {
            let index = position as usize;
            let (item, total) = {
                let mut items = self.items.borrow_mut();
                let total = items.len();
                let slot = items.get_mut(index)?;
                (slot.get_or_insert_with(|| Item::new(None)).clone(), total)
            };
            let page_size = self.page_size.get().max(1);
            let wanted =
                self.pages
                    .borrow_mut()
                    .wanted(position, page_size, u32::try_from(total).unwrap_or(u32::MAX));
            if !wanted.is_empty() {
                self.pages.borrow_mut().wait_for(wanted);
                let obj = self.obj().clone();
                // Load outside the view's call into the model.
                crate::ui::state::soon(move || obj.load_next());
            }
            Some(item.upcast())
        }
    }
}

glib::wrapper! {
    /// A list model that loads its items page by page.
    pub struct PagedModel(ObjectSubclass<paged::PagedModel>) @implements gio::ListModel;
}

impl PagedModel {
    pub fn new(loader: impl Fn(&PagedModel, u32, u32, u64) + 'static) -> PagedModel {
        let m: PagedModel = glib::Object::new();
        m.imp().page_size.set(PAGE_SIZE);
        *m.imp().loader.borrow_mut() = Some(Rc::new(loader));
        m
    }

    pub fn len(&self) -> u32 {
        self.n_items()
    }

    pub fn is_empty(&self) -> bool {
        self.n_items() == 0
    }

    /// Has changes of the rows run through `arranger`.
    pub fn set_arranger(&self, arranger: impl Fn(&dyn Fn()) + 'static) {
        *self.imp().arranger.borrow_mut() = Some(Box::new(arranger));
    }

    /// Sets the item count and forgets every page (the data changed).
    pub fn reset(&self, len: u32) {
        let old = self.n_items();
        self.imp().arriving.take();
        self.imp().pages.borrow_mut().reset();
        *self.imp().items.borrow_mut() = vec![None; len as usize];
        self.items_changed(0, old, len);
    }

    /// The data changed: what it says now is read again for the pages a view shows,
    /// and then shown in one change, `len` rows in all. A row that is still there
    /// keeps its item and is filled in place.
    pub fn reload(&self, len: u32) {
        self.read_again(len, true);
    }

    /// The same rows in another order.
    pub fn reorder(&self) {
        self.read_again(self.n_items(), false);
    }

    fn read_again(&self, len: u32, keeps: bool) {
        let imp = self.imp();
        let page_size = imp.page_size.get().max(1);
        // Those whose items somebody else has too: a list item and its row.
        let shown: BTreeSet<u32> = imp
            .items
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, item)| item.as_ref().is_some_and(|item| item.ref_count() > 1))
            .map(|(i, _)| i as u32 / page_size)
            .filter(|page| !page_range(*page, page_size, len).is_empty())
            .collect();
        if shown.is_empty() {
            self.change(&|| self.reset(len));
            return;
        }
        imp.pages.borrow_mut().reset();
        *imp.arriving.borrow_mut() = Some(Arriving {
            len,
            pages: shown.iter().map(|page| (*page, None)).collect(),
            keeps,
        });
        for page in shown {
            imp.pages.borrow_mut().request(page);
            self.load_page(page);
        }
    }

    /// Runs a change of the rows as the list wants it.
    fn change(&self, change: &dyn Fn()) {
        match self.imp().arranger.borrow().as_ref() {
            Some(arranger) => arranger(change),
            None => change(),
        }
    }

    /// Everything that was read again is there: the rows go to their new places.
    fn arrange(&self, arriving: Arriving) {
        let imp = self.imp();
        let page_size = imp.page_size.get().max(1);
        let old = imp.items.take();
        let mut by_key: HashMap<String, Item> = HashMap::new();
        if arriving.keeps {
            for item in old.iter().flatten() {
                if let Some(key) = item.with(|d| d.and_then(ItemData::key)) {
                    by_key.entry(key).or_insert_with(|| item.clone());
                }
            }
        }
        let mut new: Vec<Option<Item>> = vec![None; arriving.len as usize];
        let mut filled = Vec::new();
        for (page, rows) in arriving.pages {
            let start = (page * page_size) as usize;
            for (i, data) in rows.unwrap_or_default().into_iter().enumerate() {
                let Some(slot) = new.get_mut(start + i) else { break };
                let kept = data.key().and_then(|key| by_key.remove(&key));
                let item = slot.insert(kept.unwrap_or_else(|| Item::new(None))).clone();
                filled.push((item, data));
            }
        }
        drop(by_key);
        // What stays where it was is no change; neither is a row that nobody looked
        // at, which is read when somebody does.
        let same = |(a, b): (&Option<Item>, &Option<Item>)| match (a, b) {
            (Some(a), Some(b)) => a == b,
            (Some(a), None) => a.ref_count() == 1,
            (None, b) => b.is_none(),
        };
        let first = old.iter().zip(&new).take_while(|pair| same(*pair)).count();
        let most = old.len().min(new.len()) - first;
        let last = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(most)
            .take_while(|pair| same(*pair))
            .count();
        let (removed, added) = (old.len() - first - last, new.len() - first - last);
        *imp.items.borrow_mut() = new;
        for (item, data) in filled {
            item.set_data(Some(data));
        }
        drop(old);
        if removed + added > 0 {
            self.items_changed(first as u32, removed as u32, added as u32);
        }
    }

    /// The first `gone` items went and the others moved up. Their rows stay as
    /// they are and are read again in place.
    pub fn advance(&self, gone: u32) {
        let gone = gone.min(self.n_items());
        if gone > 0 {
            self.imp().arriving.take();
            self.change(&|| {
                self.imp().pages.borrow_mut().reset();
                self.imp().items.borrow_mut().drain(..gone as usize);
                self.items_changed(0, gone, 0);
            });
        }
        self.reload(self.n_items());
    }

    /// Asks for the pages whose turn it is and that somebody looks at.
    fn load_next(&self) {
        let imp = self.imp();
        let page_size = imp.page_size.get().max(1);
        loop {
            // A list item and its row have it too.
            let seen = |page: u32| {
                let items = imp.items.borrow();
                let range = page_range(page, page_size, self.n_items());
                items[range.start as usize..range.end as usize]
                    .iter()
                    .any(|item| item.as_ref().is_some_and(|item| item.ref_count() > 1))
            };
            let next = imp.pages.borrow_mut().next(seen);
            match next {
                Some(page) => self.load_page(page),
                None => return,
            }
        }
    }

    fn load_page(&self, page: u32) {
        let arriving = self.imp().arriving.borrow().as_ref().map(|a| a.len);
        let total = arriving.unwrap_or_else(|| self.n_items());
        let range = page_range(page, self.imp().page_size.get(), total);
        if range.is_empty() {
            return;
        }
        let generation = self.imp().pages.borrow().generation();
        let loader = self.imp().loader.borrow().clone();
        if let Some(loader) = loader {
            loader(self, range.start, range.end - range.start, generation);
        }
    }

    /// Fills items from `offset` with a loaded page; ignored when the model
    /// was reset since the request.
    pub fn deliver(&self, generation: u64, offset: u32, rows: Vec<ItemData>) {
        if !self.imp().pages.borrow().accepts(generation) {
            return;
        }
        // Read again after a change: kept until all of them are there.
        let arriving = self.imp().arriving.take();
        if let Some(mut arriving) = arriving {
            let page = offset / self.imp().page_size.get().max(1);
            arriving.pages.insert(page, Some(rows));
            if arriving.pages.values().any(Option::is_none) {
                *self.imp().arriving.borrow_mut() = Some(arriving);
                return;
            }
            let all = RefCell::new(Some(arriving));
            self.change(&|| {
                if let Some(arriving) = all.take() {
                    self.arrange(arriving);
                }
            });
            return;
        }
        let page = offset / self.imp().page_size.get().max(1);
        self.imp().pages.borrow_mut().answered(page);
        let mut filled = Vec::with_capacity(rows.len());
        {
            let mut items = self.imp().items.borrow_mut();
            for (k, data) in rows.into_iter().enumerate() {
                let index = offset as usize + k;
                let Some(slot) = items.get_mut(index) else { break };
                let item = slot.get_or_insert_with(|| Item::new(None)).clone();
                filled.push((item, data));
            }
        }
        for (item, data) in filled {
            item.set_data(Some(data));
        }
        self.load_next();
    }

    /// A page could not be loaded; it is asked for again when shown.
    pub fn failed(&self, generation: u64, offset: u32) {
        let accepted = self.imp().pages.borrow().accepts(generation);
        // Read again in vain: the rows are not what they were, whatever they are.
        let arriving = self.imp().arriving.borrow().as_ref().map(|a| a.len);
        if let Some(len) = arriving.filter(|_| accepted) {
            self.reset(len);
            return;
        }
        let page = offset / self.imp().page_size.get().max(1);
        self.imp().pages.borrow_mut().failed(page, generation);
        self.load_next();
    }

    /// The loaded data at `index`, if any.
    pub fn data_at(&self, index: u32) -> Option<ItemData> {
        self.imp()
            .items
            .borrow()
            .get(index as usize)
            .and_then(|i| i.as_ref())
            .and_then(Item::data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(uid: u64) -> ItemData {
        ItemData {
            kind: Kind::QueueEntry,
            uid,
            title: format!("song {uid}"),
            ..ItemData::default()
        }
    }

    type Asked = Rc<RefCell<Vec<(u32, u32, u64)>>>;

    /// A model of `len` entries in pages of four, whose loader only notes what it is
    /// asked for.
    fn model(len: u32) -> (PagedModel, Asked) {
        let asked: Asked = Rc::default();
        let notes = asked.clone();
        let model = PagedModel::new(move |_, offset, limit, generation| {
            notes.borrow_mut().push((offset, limit, generation));
        });
        model.imp().page_size.set(4);
        model.reset(len);
        (model, asked)
    }

    /// Answers what was asked for from `uids`.
    fn answer(model: &PagedModel, asked: &Asked, uids: &[u64]) {
        for (offset, limit, generation) in asked.take() {
            let rows = uids.iter().skip(offset as usize).take(limit as usize);
            model.deliver(generation, offset, rows.map(|uid| entry(*uid)).collect());
        }
    }

    /// The uids the model has, 0 for a row that has not been read.
    fn uids(model: &PagedModel) -> Vec<u64> {
        let items = model.imp().items.borrow();
        let uid = |item: &Option<Item>| item.as_ref().and_then(|i| i.with(|d| d.map(|d| d.uid)));
        items.iter().map(|item| uid(item).unwrap_or(0)).collect()
    }

    /// The first page's items, held as a view that shows them holds them.
    fn look(model: &PagedModel) -> Vec<Item> {
        model.imp().pages.borrow_mut().request(0);
        model.load_page(0);
        let mut items = model.imp().items.borrow_mut();
        let first = items.iter_mut().take(4);
        first
            .map(|slot| slot.get_or_insert_with(|| Item::new(None)).clone())
            .collect()
    }

    type Changes = Rc<RefCell<Vec<(u32, u32, u32)>>>;

    fn changes(model: &PagedModel) -> Changes {
        let changes: Changes = Rc::default();
        let noted = changes.clone();
        model.connect_items_changed(move |_, at, removed, added| {
            noted.borrow_mut().push((at, removed, added));
        });
        changes
    }

    #[test]
    fn rows_move_in_one_change_once_everything_is_read() {
        let (model, asked) = model(8);
        let view = look(&model);
        answer(&model, &asked, &[1, 2, 3, 4, 5, 6, 7, 8]);
        let changes = changes(&model);
        // The third goes: nothing changes before its page has been read again, and
        // the page nobody looks at is not.
        model.reload(7);
        assert_eq!(asked.borrow().len(), 1);
        assert_eq!(uids(&model)[..4], [1, 2, 3, 4]);
        assert!(changes.borrow().is_empty());
        answer(&model, &asked, &[1, 2, 4, 5, 6, 7, 8]);
        assert_eq!(uids(&model), [1, 2, 4, 5, 0, 0, 0]);
        // From the third to the fifth, which has come into the page.
        assert_eq!(*changes.borrow(), [(2, 3, 2)]);
        // The fourth kept its item.
        assert_eq!(model.item(2).and_downcast::<Item>().as_ref(), Some(&view[3]));
    }

    #[test]
    fn the_same_rows_are_only_filled_again() {
        let (model, asked) = model(6);
        let view = look(&model);
        answer(&model, &asked, &[1, 2, 3, 4, 5, 6]);
        let changes = changes(&model);
        model.reload(6);
        answer(&model, &asked, &[1, 2, 3, 4, 5, 6]);
        assert!(changes.borrow().is_empty());
        assert_eq!(model.item(1).and_downcast::<Item>().as_ref(), Some(&view[1]));
        // Another order makes every row anew: the list stays where it is.
        model.reorder();
        answer(&model, &asked, &[6, 5, 4, 3, 2, 1]);
        assert_eq!(uids(&model)[..4], [6, 5, 4, 3]);
        assert_eq!(*changes.borrow(), [(0, 4, 4)]);
        assert!(
            view.iter()
                .all(|old| model.item(3).and_downcast::<Item>().as_ref() != Some(old))
        );
    }

    #[test]
    fn a_change_during_a_change_starts_over() {
        let (model, asked) = model(4);
        let _view = look(&model);
        answer(&model, &asked, &[1, 2, 3, 4]);
        model.reload(3);
        let stale = asked.take();
        model.reload(2);
        for (offset, _, generation) in stale {
            model.deliver(generation, offset, vec![entry(9)]);
        }
        assert_eq!(model.len(), 4, "an answer to the question before");
        answer(&model, &asked, &[3, 4]);
        assert_eq!(uids(&model), [3, 4]);
    }

    #[test]
    fn what_nobody_looks_at_is_read_when_somebody_does() {
        let (model, asked) = model(4);
        drop(look(&model));
        answer(&model, &asked, &[1, 2, 3, 4]);
        model.reload(9);
        assert!(asked.borrow().is_empty());
        assert_eq!(uids(&model), [0; 9]);
        // A page that cannot be read leaves its rows to be asked for again.
        let _view = look(&model);
        answer(&model, &asked, &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        model.reload(5);
        let (offset, _, generation) = asked.borrow()[0];
        model.failed(generation, offset);
        assert_eq!(uids(&model), [0; 5]);
    }

    #[test]
    fn the_list_is_asked_to_let_its_rows_glide() {
        let (model, asked) = model(4);
        let _view = look(&model);
        answer(&model, &asked, &[1, 2, 3, 4]);
        let order = Rc::new(RefCell::new(Vec::new()));
        let (seen, weak) = (order.clone(), model.downgrade());
        model.set_arranger(move |change| {
            let len = || weak.upgrade().map_or(0, |m| m.len());
            seen.borrow_mut().push(len());
            change();
            seen.borrow_mut().push(len());
        });
        model.advance(1);
        answer(&model, &asked, &[2, 3, 4]);
        model.reload(2);
        answer(&model, &asked, &[3, 4]);
        // The first went, the others were read again; then another went.
        assert_eq!(*order.borrow(), [4, 3, 3, 3, 3, 2]);
        assert_eq!(uids(&model), [3, 4]);
    }
}
