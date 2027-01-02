//! Now Playing as a stage (Luminous, docs/ui.md): the backdrop behind
//! everything, the artwork (380 px, `shadow-3`) and titles on the left,
//! lyrics, the queue or track info on the right (one column when the window
//! is narrow), and every control in one floating Veil dock: shuffle,
//! previous, play, next, repeat, the seek bar with its times, the volume,
//! the device button and More (a rounded card in narrow windows). Short of
//! room, the dock keeps the quality badge whole and lets the volume line go
//! (the mute button stays), as Jellyfesh Web's does. The
//! backdrop is the core's baked artwork backdrop, crossfaded on track change
//! (style Artwork), or the Misty field at the artwork hue (style Misty).
//!
//! Movement (ADR-0056, `logic::motion`): as the view opens its names, its controls
//! and its pane rise one after another ([`NowPlaying::rise`]), under the artwork
//! that grows out of the player (`ui::window`). The next song's artwork and names
//! come from the side the song is on. The artwork rests at 0.88 while paused; play
//! and pause change into each other, and the panes come from the side of their tab.
//!
//! ADR-0038: the artists and the album under the title (and in the Lyrics
//! layout's corner) are links to their pages, the library's or the song's
//! source's as the core says, closing Now Playing; the top bar's end holds
//! Show Translations (while the lyrics have a translation; Ctrl+T) and
//! Vinyl, which turns the artwork into a record turning while music plays
//! (Pro; the Pro sheet without it), drawn by `Art` and turned on the frame
//! clock with nothing laid out again.
//!
//! While a remote session runs (ADR-0018) the stage shows its track with
//! "Playing on {Device}" (and its error in a quieter line); the dock's
//! controls send the usual commands, the device button opens Devices, More
//! holds Open in {Service} and Stop Controlling, and the Lyrics and Queue
//! panes say that the service has them.

mod comments;
pub(crate) mod fluid;
mod info;
mod lyrics;
mod making;
mod queue;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use jf_core::{ArtistLink, BackdropStyle, Command, ItemRef, NowPlayingBackground, ThemeSnapshot};

use crate::logic::layout;
use crate::logic::lyrics as lyrics_logic;
use crate::logic::motion::{self, Change as Switch, Look, Side};
use crate::logic::nowplaying::{self as names, NamePage};
use crate::logic::remote::{self, RemoteView};
use crate::logic::seek::Times;
use crate::logic::vinyl::{self, Spin};
use crate::ui::actions;
use crate::ui::convert;
use crate::ui::i18n::{tr, trf};
use crate::ui::lyricsbar::LyricsBarView;
use crate::ui::lyricslook::LookButton;
use crate::ui::outputs::DeviceButton;
use crate::ui::quality::QualityButton;
use crate::ui::state::{Change, app, spawn, try_app};
use crate::ui::style::{self, FLUID};
use crate::ui::thumbs::ArtKey;
use crate::ui::transport::{self, Volume, set_on};
use crate::ui::widgets::art::Art;
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::fade::FadeBin;
use crate::ui::widgets::fold::Fold;
use crate::ui::widgets::glyph::{self, Glyph};
use crate::ui::widgets::markbox::{MarkBox, follow_segments};
use crate::ui::widgets::motion::MotionBin;
use crate::ui::widgets::playpause::PlayPause;
use crate::ui::widgets::seekbar::SeekBar;
use crate::ui::window;

/// The right-hand panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Lyrics,
    Queue,
    Info,
    /// For a song whose source shows comments.
    Comments,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Lyrics => "lyrics",
            Tab::Queue => "queue",
            Tab::Info => "info",
            Tab::Comments => "comments",
        }
    }
}

/// The queue entry (uid) whose album More knows, and that album.
type AlbumOf = Option<(u64, Option<i64>)>;

/// The names under the title and the pages they open (ADR-0038 §3).
#[derive(Default)]
struct Names {
    artists: Vec<ArtistLink>,
    album: Option<String>,
    album_page: Option<ItemRef>,
}

struct Inner {
    root: adw::BreakpointBin,
    backdrop: Backdrop,
    art: Art,
    /// The artwork's frame (Misty's glass), round with the record.
    art_frame: gtk::Box,
    /// The artwork and its frame, smaller while paused, and in it the same as the
    /// songs change.
    art_bin: MotionBin,
    song_bin: MotionBin,
    /// The title and the names as the songs change, and the corner's.
    titles_bin: MotionBin,
    corner_bin: MotionBin,
    /// The song the view shows (`App::song_shown`).
    song: RefCell<String>,
    /// The names with the heart, the dock and the pane as the view opens; the pane
    /// as another one is chosen; and the stage, where a narrow window has the
    /// player or a pane.
    names_bin: MotionBin,
    dock_bin: MotionBin,
    pane_bin: MotionBin,
    stage_bin: MotionBin,
    title: gtk::Label,
    /// The artists and the album, each a link to its page.
    subtitle: gtk::Label,
    names: RefCell<Names>,
    /// Lyrics Look, while the lyrics show.
    look: LookButton,
    /// Show Translations, while the lyrics have a translation.
    translation: gtk::Button,
    /// Vinyl: the artwork as a turning record (Pro).
    vinyl: gtk::Button,
    /// Where the record is, and the frame clock's callback while it turns.
    spin: Cell<Spin>,
    spin_tick: RefCell<Option<gtk::TickCallbackId>>,
    /// "Playing on {Device}" while a remote session runs, with the
    /// device's glyph.
    device_line: gtk::Box,
    device_glyph: Glyph,
    device_label: gtk::Label,
    /// The remote session's last error, in a quieter line.
    error_line: gtk::Label,
    heart: gtk::Button,
    favorite: Cell<bool>,
    seek: SeekBar,
    play: gtk::Button,
    play_glyph: PlayPause,
    shuffle: gtk::Button,
    repeat: gtk::Button,
    volume: Volume,
    /// The dock and its parts, laid out in a row (wide) or a card (narrow).
    dock: gtk::Box,
    dock_transport: gtk::Box,
    dock_extras: gtk::Box,
    /// Kept for as long as the view, for its listener.
    _devices: Rc<DeviceButton>,
    _quality: Rc<QualityButton>,
    more: gtk::MenuButton,
    /// What More's menu was built for, so an open menu is not replaced by
    /// an identical one (the remote session reports every second).
    more_key: RefCell<Option<String>>,
    /// The album of the library song playing, for Go to Album in More.
    album_of: Rc<Cell<AlbumOf>>,
    tabs: Vec<(Tab, gtk::ToggleButton)>,
    tab_guard: Cell<bool>,
    panel: gtk::Stack,
    player: gtk::Box,
    narrow: Cell<bool>,
    /// The view's size, for fitting the artwork.
    view_size: Cell<(i32, i32)>,
    tab: Cell<Tab>,
    show_panel_narrow: Cell<bool>,
    lyrics: Rc<lyrics::Lyrics>,
    queue: Rc<queue::Queue>,
    info: info::Info,
    comments: comments::CommentsPane,
    /// The look's arrangement (Stage, Cover or the pane across the view).
    arrangement: Cell<layout::Arrangement>,
    /// The line being sung under the cover (the Artwork layout).
    sung_box: gtk::Box,
    _sung: Rc<LyricsBarView>,
    /// The small cover, title and artist in the corner (the Lyrics layout).
    corner_art: Art,
    corner_title: gtk::Label,
    corner_artist: gtk::Label,
}

/// The Now Playing view.
#[derive(Clone)]
pub struct NowPlaying(Rc<Inner>);

impl std::fmt::Debug for NowPlaying {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NowPlaying").finish_non_exhaustive()
    }
}

impl NowPlaying {
    pub fn new() -> NowPlaying {
        let backdrop = Backdrop::new();

        // Top: back to the Library and the panel switcher, each a glass
        // capsule floating on the stage.
        let back = gtk::Button::builder().build();
        let back_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        // The glyph alone (phone widths) sits in the middle of the button.
        back_box.set_halign(gtk::Align::Center);
        back_box.append(&Glyph::new("back", 20));
        let back_label = gtk::Label::new(Some(&tr("Library")));
        back_box.append(&back_label);
        back.set_child(Some(&back_box));
        back.add_css_class("np-back");
        back.add_css_class("np-capsule");
        back.set_valign(gtk::Align::Center);
        back.set_tooltip_text(Some(&tr("Back to Library")));
        back.update_property(&[gtk::accessible::Property::Label(&tr("Back to Library"))]);
        back.connect_clicked(|_| window::close_now_playing());
        let segmented = MarkBox::new(gtk::Orientation::Horizontal, 0);
        segmented.add_css_class("segmented");
        segmented.update_property(&[gtk::accessible::Property::Label(&tr("Now Playing views"))]);
        let mut tabs = Vec::new();
        for (tab, label) in [
            (Tab::Lyrics, tr("Lyrics")),
            (Tab::Queue, tr("Queue")),
            (Tab::Info, tr("Info")),
            (Tab::Comments, tr("Comments")),
        ] {
            let b = gtk::ToggleButton::with_label(&label);
            b.add_css_class("segment");
            b.set_visible(tab != Tab::Comments);
            segmented.append(&b);
            tabs.push((tab, b));
        }
        follow_segments(
            &segmented,
            &tabs.iter().map(|(_, b)| b.clone()).collect::<Vec<_>>(),
        );
        // Narrow windows leave it less room than its words need: it scrolls, 8 px from the
        // buttons beside it.
        let switcher = crate::ui::pages::tabs_track(&segmented, &tabs, false);
        switcher.add_css_class("np-capsule");
        switcher.set_valign(gtk::Align::Center);
        switcher.set_margin_start(8);
        switcher.set_margin_end(8);
        // The end: Lyrics Look (ADR-0059), Show Translations and Vinyl (ADR-0038).
        let look = LookButton::new();
        let translation = buttons::icon(Circle::Bar, "translate", &tr("Show Translations"));
        let vinyl_button = buttons::icon(Circle::Bar, "vinyl", &tr("Vinyl"));
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        tools.add_css_class("np-tools");
        tools.append(&look.root);
        for b in [&translation, &vinyl_button] {
            b.add_css_class("np-capsule");
            b.add_css_class("prominent");
            tools.append(b);
        }
        translation.set_visible(false);
        translation.connect_clicked(|_| {
            toggle_translations();
        });
        vinyl_button.connect_clicked(|_| toggle_vinyl());
        let topbar = gtk::CenterBox::new();
        topbar.add_css_class("np-topbar");
        topbar.set_start_widget(Some(&back));
        topbar.set_center_widget(Some(&switcher));
        topbar.set_end_widget(Some(&tools));

        // The player column: the artwork, then the titles.
        let art = Art::new(ART_MAX, jf_tokens::artwork::RADIUS_HERO);
        art.add_css_class("np-art");
        art.set_halign(gtk::Align::Center);
        art.set_fixed(true);
        let art_frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        art_frame.add_css_class("np-art-frame");
        // The Misty glass frame hugs the artwork.
        art_frame.set_halign(gtk::Align::Center);
        art_frame.set_valign(gtk::Align::Center);
        art_frame.append(&art);
        // Paused, the artwork (with its frame) rests at 0.88 of its size.
        let song_bin = MotionBin::new(&art_frame);
        let art_bin = MotionBin::new(&song_bin);
        art_bin.add_css_class("np-art-bin");
        let title = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .accessible_role(gtk::AccessibleRole::Heading)
            .build();
        title.add_css_class("np-title");
        let subtitle = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .use_markup(true)
            .build();
        subtitle.add_css_class("np-subtitle");
        crate::ui::rows::from_the_start(&title);
        crate::ui::rows::from_the_start(&subtitle);
        // The names are links, reached with Tab too (ADR-0038 §3).
        subtitle.set_focusable(true);
        crate::ui::rows::underline_hovered(&subtitle);
        let device_glyph = Glyph::new("speaker", 16);
        let device_label = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let device_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        device_line.add_css_class("np-device-line");
        device_line.append(&device_glyph);
        device_line.append(&device_label);
        device_line.set_visible(false);
        let error_line = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .visible(false)
            .build();
        error_line.add_css_class("np-error-line");
        let titles = gtk::Box::new(gtk::Orientation::Vertical, 4);
        titles.set_hexpand(true);
        titles.append(&title);
        titles.append(&subtitle);
        titles.append(&device_line);
        titles.append(&error_line);
        let heart = buttons::icon(Circle::Stage, "heart", &tr("Add to Favourites"));
        heart.set_valign(gtk::Align::Start);
        let titles_bin = MotionBin::new(&titles);
        let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        title_row.add_css_class("np-titles");
        title_row.append(&titles_bin);
        title_row.append(&heart);
        let names_bin = MotionBin::new(&title_row);

        let player = gtk::Box::new(gtk::Orientation::Vertical, 28);
        player.add_css_class("np-player");
        player.set_valign(gtk::Align::Center);
        player.append(&art_bin);
        player.append(&names_bin);
        // The Artwork layout: the line being sung under the cover.
        let sung = LyricsBarView::new(crate::ui::lyricsbar::Mode::Cover);
        let sung_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        sung_box.add_css_class("np-sung");
        sung_box.append(&sung.root);
        sung_box.set_visible(false);
        player.append(&sung_box);
        let player_clamp = adw::Clamp::builder().child(&player).maximum_size(ART_MAX).build();
        player_clamp.set_hexpand(false);

        // The dock: every control in one floating Veil capsule (Luminous).
        let shuffle = transport::shuffle_button();
        let previous = transport::skip_button(false, Circle::Stage);
        let (play, play_glyph) = transport::play_button(26);
        play.add_css_class("np-play");
        let next = transport::skip_button(true, Circle::Stage);
        let repeat = transport::repeat_button();
        let dock_transport = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        dock_transport.add_css_class("np-dock-transport");
        for b in [&shuffle, &previous, &play, &next, &repeat] {
            dock_transport.append(b);
        }
        let seek = SeekBar::new(Times::Beside);
        seek.add_css_class("np-seek");
        seek.set_valign(gtk::Align::Center);
        seek.update_property(&[gtk::accessible::Property::Label(&tr("Position"))]);
        seek.connect_seek(|ms| {
            app().send(Command::Seek { position_ms: ms });
        });
        let volume = Volume::new(true);
        volume.row.add_css_class("np-volume");
        volume.row.set_valign(gtk::Align::Center);
        volume.bar.set_natural_width(VOLUME_WIDTH);
        volume.bar.set_hexpand(false);
        let devices = DeviceButton::new();
        // The quality badge (ADR-0026 §3), as in the player bar.
        let quality = QualityButton::new();
        quality.button.add_css_class("np-badge");
        quality.button.set_direction(gtk::ArrowType::Up);
        let more = buttons::icon_menu(Circle::Bar, "more", &tr("More"));
        // The dock is at the view's foot: its menus open upwards.
        more.set_direction(gtk::ArrowType::Up);
        let dock_extras = gtk::Box::new(gtk::Orientation::Horizontal, EXTRAS_GAP);
        dock_extras.add_css_class("np-dock-extras");
        dock_extras.append(&quality.button);
        dock_extras.append(&volume.row);
        dock_extras.append(&devices.button);
        dock_extras.append(&more);
        // Short of room the badge stays whole and the volume line goes, as
        // on the web (whose narrower dock drops the line and keeps the mute
        // button; Ctrl+Up and Ctrl+Down still change the volume).
        let dock_fold = Fold::new(&dock_extras, &volume.line);
        let dock = gtk::Box::new(gtk::Orientation::Horizontal, 20);
        dock.add_css_class("np-dock");
        dock.add_css_class("veil");
        dock.update_property(&[gtk::accessible::Property::Label(&tr("Player"))]);
        dock.append(&dock_transport);
        dock.append(&seek);
        dock.append(&dock_fold);
        let dock_bin = MotionBin::new(&dock);
        let dock_clamp = adw::Clamp::builder()
            .child(&dock_bin)
            .maximum_size(DOCK_MAX)
            .tightening_threshold(DOCK_MAX)
            .build();
        dock_clamp.add_css_class("np-dock-holder");

        // The panels, fading out at their ends.
        let lyrics = lyrics::Lyrics::new();
        let queue_panel = queue::Queue::new();
        let info = info::Info::new();
        let comments_pane = comments::CommentsPane::new();
        let panel = gtk::Stack::builder().vexpand(true).build();
        // The lyrics fade out towards both ends, as far as on the Mac; the
        // queue and info, whose headings stay at the top, at the bottom only.
        panel.add_named(&lyrics.faded, Some(Tab::Lyrics.name()));
        for (pane, tab) in [
            (queue_panel.root.clone().upcast::<gtk::Widget>(), Tab::Queue),
            (info.root.clone().upcast(), Tab::Info),
            (comments_pane.root.clone().upcast(), Tab::Comments),
        ] {
            let faded = FadeBin::new(&pane);
            faded.set_fades(0.0, PANEL_FADE_BOTTOM);
            panel.add_named(&faded, Some(tab.name()));
        }
        panel.add_css_class("np-panel");
        let pane_bin = MotionBin::new(&panel);
        let panel_clamp = adw::Clamp::builder()
            .child(&pane_bin)
            .maximum_size(lyrics_logic::FULL_SIZE_WIDTH as i32)
            .build();
        panel_clamp.set_hexpand(true);

        // The Lyrics layout: a small cover, the title and the artist in the
        // corner, beside the pane across the view.
        let corner_art = Art::new(96, jf_tokens::artwork::RADIUS_GRID);
        corner_art.set_halign(gtk::Align::Start);
        corner_art.set_size_request(96, 96);
        corner_art.set_fixed(true);
        corner_art.add_css_class("np-corner-art");
        let corner_title = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(18)
            .build();
        corner_title.add_css_class("np-corner-title");
        let corner_artist = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(18)
            .use_markup(true)
            .build();
        corner_artist.add_css_class("np-corner-artist");
        crate::ui::rows::from_the_start(&corner_title);
        crate::ui::rows::from_the_start(&corner_artist);
        corner_artist.set_focusable(true);
        crate::ui::rows::underline_hovered(&corner_artist);
        let corner = gtk::Box::new(gtk::Orientation::Vertical, 8);
        corner.add_css_class("np-corner");
        corner.set_valign(gtk::Align::Start);
        corner.append(&corner_art);
        corner.append(&corner_title);
        corner.append(&corner_artist);
        let corner_bin = MotionBin::new(&corner);
        corner_bin.set_visible(false);

        let main = gtk::Box::new(gtk::Orientation::Horizontal, 64);
        main.add_css_class("np-main");
        main.set_vexpand(true);
        main.append(&corner_bin);
        main.append(&player_clamp);
        main.append(&panel_clamp);
        let stage_bin = MotionBin::new(&main);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&topbar);
        column.append(&stage_bin);
        column.append(&dock_clamp);
        // An empty drawing area reports the view's size, so the artwork can
        // shrink to keep the whole player visible in short windows.
        let sizer = gtk::DrawingArea::new();
        sizer.set_can_target(false);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&backdrop.root));
        overlay.add_overlay(&column);
        overlay.add_overlay(&sizer);
        let root = adw::BreakpointBin::builder()
            .child(&overlay)
            .width_request(360)
            .height_request(400)
            .build();
        root.add_css_class("now-playing");
        let narrow =
            adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 880sp").expect("condition"));
        root.add_breakpoint(narrow);
        // Phone widths (also narrow): the back button keeps its glyph and
        // drops the word, which the tooltip and accessible name still say.
        let compact =
            adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 540sp").expect("condition"));
        compact.add_setters(&[(&back_label, "visible", false)]);
        root.add_breakpoint(compact);

        let inner = Rc::new(Inner {
            root,
            backdrop,
            art,
            art_frame,
            art_bin,
            song_bin,
            titles_bin,
            corner_bin,
            song: RefCell::new(String::new()),
            names_bin,
            dock_bin,
            pane_bin,
            stage_bin,
            title,
            subtitle,
            names: RefCell::new(Names::default()),
            look,
            translation,
            vinyl: vinyl_button,
            spin: Cell::new(Spin::default()),
            spin_tick: RefCell::new(None),
            device_line,
            device_glyph,
            device_label,
            error_line,
            heart,
            favorite: Cell::new(false),
            seek,
            play,
            play_glyph,
            shuffle,
            repeat,
            volume,
            dock,
            dock_transport,
            dock_extras,
            _devices: devices,
            _quality: quality,
            more,
            more_key: RefCell::new(None),
            album_of: Rc::new(Cell::new(None)),
            tabs,
            tab_guard: Cell::new(false),
            panel,
            player: player.clone(),
            narrow: Cell::new(false),
            view_size: Cell::new((0, 0)),
            tab: Cell::new(Tab::Lyrics),
            show_panel_narrow: Cell::new(false),
            lyrics,
            queue: queue_panel,
            info,
            comments: comments_pane,
            arrangement: Cell::new(layout::Arrangement::Stage),
            sung_box,
            _sung: sung,
            corner_art,
            corner_title,
            corner_artist,
        });
        let weak = Rc::downgrade(&inner);
        // The size arrives during layout; the artwork is fitted right after
        // it, so a frame never lays itself out again and again.
        sizer.connect_resize(move |_, w, h| {
            let Some(inner) = weak.upgrade() else { return };
            if inner.view_size.replace((w, h)) == (w, h) {
                return;
            }
            let weak = Rc::downgrade(&inner);
            crate::ui::state::soon(move || {
                if let Some(inner) = weak.upgrade() {
                    fit_art(&inner);
                    update_look(&inner);
                }
            });
        });
        let weak = Rc::downgrade(&inner);
        inner.look.stand_by(move || {
            let inner = weak.upgrade();
            let of = |widget: &dyn Fn(&Inner) -> gtk::Widget| inner.as_deref().map(widget);
            (
                of(&|inner| inner.panel.clone().upcast()),
                of(&|inner| inner.art_frame.clone().upcast()),
            )
        });
        let np = NowPlaying(inner);
        np.wire(&player_clamp, &panel_clamp);
        np
    }

    /// More's menu for what plays; the player bar's More shows it too.
    pub fn more_menu(&self) -> Option<gtk::gio::MenuModel> {
        self.0.more.menu_model()
    }

    pub fn widget(&self) -> gtk::Widget {
        self.0.root.clone().upcast()
    }

    fn wire(&self, player_clamp: &adw::Clamp, panel_clamp: &adw::Clamp) {
        let inner = &self.0;
        // The names open their pages, closing Now Playing.
        for label in [&inner.subtitle, &inner.corner_artist] {
            let weak = Rc::downgrade(&self.0);
            crate::ui::rows::connect_name_links(label, move |key| {
                if let Some(inner) = weak.upgrade() {
                    open_name(&inner, key);
                }
            });
        }
        // The favourite heart sends the opposite of what the core said.
        let weak = Rc::downgrade(&self.0);
        inner.heart.connect_clicked(move |_| {
            let Some(inner) = weak.upgrade() else { return };
            let a = app();
            let track = a.now.borrow().as_ref().map(|n| n.track.clone());
            if let Some(track) = track {
                a.send(Command::SetFavorite {
                    track,
                    favorite: !inner.favorite.get(),
                });
            }
        });
        // Panel switching.
        for (tab, button) in &inner.tabs {
            let weak = Rc::downgrade(&self.0);
            let tab = *tab;
            button.connect_toggled(move |b| {
                let Some(inner) = weak.upgrade() else { return };
                if inner.tab_guard.get() {
                    return;
                }
                let np = NowPlaying(inner);
                if b.is_active() {
                    np.select(Some(tab));
                } else if np.0.narrow.get() {
                    np.select(None);
                } else {
                    np.select(Some(tab));
                }
            });
        }
        // Narrow windows show the player or one panel, and the dock as a
        // card.
        let weak = Rc::downgrade(&self.0);
        let (pc, nc) = (player_clamp.clone(), panel_clamp.clone());
        inner.root.connect_current_breakpoint_notify(move |bin| {
            // Breakpoints change during allocation: re-lay out after it.
            let narrow = bin.current_breakpoint().is_some();
            let (weak, pc, nc) = (weak.clone(), pc.clone(), nc.clone());
            crate::ui::state::soon(move || {
                if let Some(inner) = weak.upgrade() {
                    inner.narrow.set(narrow);
                    if narrow {
                        inner.root.add_css_class("narrow");
                    } else {
                        inner.root.remove_css_class("narrow");
                    }
                    lay_out_dock(&inner, narrow);
                    fit_art(&inner);
                    refit_after_layout(&inner);
                    NowPlaying(inner).layout(&pc, &nc);
                }
            });
        });
        let weak = Rc::downgrade(&self.0);
        let (pc, nc) = (player_clamp.clone(), panel_clamp.clone());
        inner.panel.connect_visible_child_notify(move |_| {
            if let Some(inner) = weak.upgrade() {
                NowPlaying(inner).layout(&pc, &nc);
            }
        });
        // The backdrop's light or dark bake follows the colour scheme, which
        // changes after the settings slice is announced (the window applies
        // it), or with the system's.
        let weak = Rc::downgrade(&self.0);
        let manager = adw::StyleManager::default();
        let id = manager.connect_dark_notify(move |_| {
            if let Some(inner) = weak.upgrade() {
                update_backdrop(&inner);
            }
        });
        let manager = manager.downgrade();
        let id = RefCell::new(Some(id));
        inner.root.connect_destroy(move |_| {
            if let (Some(m), Some(id)) = (manager.upgrade(), id.borrow_mut().take()) {
                m.disconnect(id);
            }
        });

        // Time-driven parts: the seek bar and its times, and the lyrics
        // (which a remote session does not show).
        let a = app();
        a.scheduler.add(
            &inner.seek,
            |bar, pos, running| bar.set_position(pos, app().duration_us(), running),
            |bar, pos| bar.next_change(pos),
        );
        let lyrics = Rc::downgrade(&inner.lyrics);
        let lyrics_next = lyrics.clone();
        a.scheduler.add(
            &inner.lyrics.root,
            move |_, pos, running| {
                if let Some(l) = lyrics.upgrade()
                    && !app().is_remote()
                {
                    l.update(pos, running);
                }
            },
            move |_, pos| {
                if app().is_remote() {
                    return None;
                }
                lyrics_next.upgrade().and_then(|l| l.next_change(pos))
            },
        );
        // Follow the core.
        let weak = Rc::downgrade(&self.0);
        a.listen_for(&inner.root, move |change| {
            let Some(inner) = weak.upgrade() else { return };
            match change {
                Change::NowPlaying => update_track(&inner),
                Change::Remote => {
                    update_track(&inner);
                    update_transport(&inner);
                    transport::update_toggles(&inner.shuffle, &inner.repeat);
                }
                Change::Library(parts) if parts.favorites || parts.songs => update_favorite(&inner),
                Change::Playback | Change::Muted => {
                    update_transport(&inner);
                    update_spin(&inner);
                }
                Change::Queue => transport::update_toggles(&inner.shuffle, &inner.repeat),
                Change::Lyrics => {
                    inner.lyrics.set_lyrics(app().song_lyrics());
                    inner.lyrics.update_making();
                    update_look(&inner);
                    update_translation(&inner);
                    update_more(&inner);
                    if !app().is_remote() {
                        inner
                            .info
                            .update(app().now.borrow().as_ref(), app().song_lyrics().as_ref());
                    }
                }
                Change::Details(page) => inner.info.details_arrived(page),
                Change::Comments(page) => inner.comments.page(page),
                Change::AiLyrics | Change::Pro => inner.lyrics.update_making(),
                Change::Look => {
                    inner.lyrics.apply_look();
                    update_vinyl(&inner);
                    relayout(&inner);
                    refit_after_layout(&inner);
                    // The look says the backdrop to draw (Fluid needs Pro, ADR-0039).
                    update_backdrop(&inner);
                }
                Change::Failed(id, message) => inner.comments.failed(*id, message),
                Change::Sources => {
                    update_more(&inner);
                    update_comments_tab(&inner);
                }
                Change::Radio => update_more(&inner),
                Change::Theme | Change::Settings => {
                    update_backdrop(&inner);
                    if matches!(change, Change::Settings) {
                        update_more(&inner);
                        update_translation(&inner);
                        // Reduce Motion and Transparency may stop the record.
                        update_spin(&inner);
                        // The Misty frame takes room from the artwork.
                        fit_art(&inner);
                        refit_after_layout(&inner);
                        inner.lyrics.apply_settings();
                        update_art_scale(&inner);
                    }
                }
                _ => {}
            }
        });
        update_track(&self.0);
        update_transport(&self.0);
        update_vinyl(&self.0);
        transport::update_toggles(&inner.shuffle, &inner.repeat);
        update_backdrop(&self.0);
        inner.lyrics.set_lyrics(a.song_lyrics());
        lay_out_dock(&self.0, false);
        self.select(Some(Tab::Lyrics));
    }

    /// Wide windows show the player and the panel; narrow ones the player
    /// or the panel. The highlighted tab is the panel on screen, if any.
    fn layout(&self, player: &adw::Clamp, panel: &adw::Clamp) {
        let inner = &self.0;
        let narrow = inner.narrow.get();
        let show_panel = !narrow || inner.show_panel_narrow.get();
        // The look's arrangement (ADR-0020): the stage, the cover with the
        // line being sung in place of the Lyrics pane, or the pane across
        // the view with a small cover in the corner.
        let arrangement = arrangement_of(inner);
        inner.arrangement.set(arrangement);
        let (player_shown, panel_shown) = match arrangement {
            layout::Arrangement::Stage => (!(narrow && show_panel), show_panel),
            layout::Arrangement::Cover => (true, false),
            layout::Arrangement::WidePane => (false, true),
        };
        player.set_visible(player_shown);
        // Alone in a narrow view, the player takes the width and centres
        // itself; so does the cover.
        player.set_hexpand(narrow || arrangement == layout::Arrangement::Cover);
        panel.set_visible(panel_shown);
        panel.set_maximum_size(if arrangement == layout::Arrangement::WidePane {
            WIDE_PANE
        } else {
            lyrics_logic::FULL_SIZE_WIDTH as i32
        });
        inner
            .corner_bin
            .set_visible(arrangement == layout::Arrangement::WidePane);
        inner
            .sung_box
            .set_visible(arrangement == layout::Arrangement::Cover);
        fit_art(inner);
        inner.tab_guard.set(true);
        let tab = inner.tab.get();
        for (t, b) in &inner.tabs {
            b.set_active(show_panel && *t == tab);
        }
        inner.tab_guard.set(false);
        update_look(inner);
    }

    /// Shows a panel (`None`: the player alone, in narrow windows): it comes from
    /// the side of its tab. In a narrow window the player is before them all.
    pub fn select(&self, tab: Option<Tab>) {
        let inner = &self.0;
        let before = self.current_tab();
        let narrow = inner.narrow.get();
        let change = || {
            if let Some(t) = tab {
                inner.tab.set(t);
                if inner.panel.visible_child_name().as_deref() != Some(t.name()) {
                    crate::ui::frametimes::mark(&format!("pane {}", t.name()));
                }
                inner.panel.set_visible_child_name(t.name());
            }
            inner.show_panel_narrow.set(tab.is_some());
            if let (Some(pc), Some(nc)) = (
                inner.player.parent().and_downcast::<adw::Clamp>(),
                panel_clamp_of(&inner.panel),
            ) {
                self.layout(&pc, &nc);
            }
        };
        let after = tab.or_else(|| (!narrow).then(|| inner.tab.get()));
        if before == after {
            change();
            return;
        }
        let name = |tab: Option<Tab>| tab.map_or("player", Tab::name);
        let at = |tab: Option<Tab>| {
            let place = inner.tabs.iter().position(|(t, _)| Some(*t) == tab);
            place.map_or(0, |i| i + 1)
        };
        let section = motion::section(style::movement(), Side::of(at(before), at(after)));
        // The stage itself changes where the look puts the lyrics across it, or where
        // a narrow window has room for one thing.
        let whole = narrow || arrangement_for(inner, tab) != inner.arrangement.get();
        let bin = if whole { &inner.stage_bin } else { &inner.pane_bin };
        bin.switch(name(before), name(after), section, change);
    }

    /// Lets the view's parts rise one after another as it opens: the names, the
    /// controls, the pane.
    pub fn rise(&self) {
        let inner = &self.0;
        let parts = [&inner.names_bin, &inner.dock_bin, &inner.pane_bin];
        for (index, bin) in parts.into_iter().filter(|bin| bin.is_mapped()).enumerate() {
            bin.come(motion::part(index));
        }
    }

    /// The artwork that shows now, if any: the large one, or the corner's.
    pub fn artwork(&self) -> Option<Art> {
        let inner = &self.0;
        [&inner.art, &inner.corner_art]
            .into_iter()
            .find(|art| art.is_mapped())
            .cloned()
    }

    /// Prepares the view for opening on `tab`. Without one, narrow windows
    /// open on the player and wide ones on the last panel.
    pub fn prepare(&self, tab: Option<Tab>) {
        let inner = &self.0;
        match tab {
            Some(t) => self.select(Some(t)),
            None if inner.narrow.get() => self.select(None),
            None => {
                self.select(Some(inner.tab.get()));
                // Should the view turn out narrow once laid out (it is not
                // measured while hidden), it opens on the player.
                inner.show_panel_narrow.set(false);
            }
        }
        if let Some(a) = try_app() {
            a.scheduler.refresh();
        }
    }

    /// The panel on screen (`None`: the player alone, in narrow windows).
    pub fn current_tab(&self) -> Option<Tab> {
        let inner = &self.0;
        (!inner.narrow.get() || inner.show_panel_narrow.get()).then(|| inner.tab.get())
    }

    /// Puts the keyboard focus on the play button, as Now Playing opens.
    pub fn focus_default(&self) {
        self.0.play.grab_focus();
    }
}

/// The clamp around the panels.
fn panel_clamp_of(panel: &gtk::Stack) -> Option<adw::Clamp> {
    panel
        .ancestor(adw::Clamp::static_type())
        .and_downcast::<adw::Clamp>()
}

/// The pane across the view (the Lyrics layout), at most this wide.
const WIDE_PANE: i32 = 1100;

/// The look's arrangement for the pane shown now.
fn arrangement_of(inner: &Inner) -> layout::Arrangement {
    arrangement_for(inner, Some(inner.tab.get()))
}

/// The look's arrangement for the pane `tab`.
fn arrangement_for(inner: &Inner, tab: Option<Tab>) -> layout::Arrangement {
    let layout = try_app().map_or(jf_core::NowPlayingLayout::Stage, |a| {
        crate::logic::look::now_playing(&a.look.borrow())
    });
    let tab = tab.unwrap_or(inner.tab.get());
    layout::arrangement(layout, tab == Tab::Lyrics, inner.narrow.get())
}

/// Lays the view out again (the look changed).
fn relayout(inner: &Rc<Inner>) {
    if let (Some(pc), Some(nc)) = (
        inner.player.parent().and_downcast::<adw::Clamp>(),
        panel_clamp_of(&inner.panel),
    ) {
        NowPlaying(inner.clone()).layout(&pc, &nc);
    }
}

/// Gives More the menu `build` makes, unless it shows the menu for `key`
/// already (replacing the model would close it while open).
fn set_more(inner: &Inner, key: String, build: impl FnOnce() -> Option<gtk::gio::Menu>) {
    if inner.more_key.borrow().as_deref() == Some(key.as_str()) {
        return;
    }
    let menu = build();
    inner.more.set_sensitive(menu.is_some());
    inner.more.set_menu_model(menu.as_ref());
    if let Some(p) = inner.more.popover() {
        crate::ui::popups::grows(&p);
    }
    *inner.more_key.borrow_mut() = Some(key);
}

/// The dock in a row (wide windows: transport, seek bar with its times
/// beside it, then volume, device and More, at the end) or as a card
/// (narrow: the seek bar with its times under it, the transport, then the
/// rest, centred and as close as the web's badge and More, so a 360 px
/// window still has the whole badge, the mute button, device and More).
fn lay_out_dock(inner: &Inner, narrow: bool) {
    let dock = &inner.dock;
    if narrow {
        dock.set_orientation(gtk::Orientation::Vertical);
        dock.set_spacing(10);
        dock.reorder_child_after(&inner.seek, None::<&gtk::Widget>);
        dock.reorder_child_after(&inner.dock_transport, Some(&inner.seek));
        inner.seek.set_times(Times::Below);
        inner.dock_transport.set_halign(gtk::Align::Center);
        inner.dock_extras.set_halign(gtk::Align::Center);
        inner.dock_extras.set_spacing(EXTRAS_GAP_NARROW);
        inner.volume.bar.set_hexpand(true);
        dock.add_css_class("dock-card");
    } else {
        dock.set_orientation(gtk::Orientation::Horizontal);
        dock.set_spacing(20);
        dock.reorder_child_after(&inner.dock_transport, None::<&gtk::Widget>);
        dock.reorder_child_after(&inner.seek, Some(&inner.dock_transport));
        inner.seek.set_times(Times::Beside);
        inner.dock_transport.set_halign(gtk::Align::Fill);
        inner.dock_extras.set_halign(gtk::Align::End);
        inner.dock_extras.set_spacing(EXTRAS_GAP);
        inner.volume.bar.set_hexpand(false);
        dock.remove_css_class("dock-card");
    }
}

/// Between the badge, the volume, the device button and More: 12 px in the
/// row, the web's `space.s2` in the card.
const EXTRAS_GAP: i32 = 12;
const EXTRAS_GAP_NARROW: i32 = 8;

/// The widest the dock gets (the stage's width less its side margins).
const DOCK_MAX: i32 = 1088;
/// The volume line's natural width in the dock.
const VOLUME_WIDTH: i32 = 112;
/// The queue, info and comments fade out over this band at their bottom.
const PANEL_FADE_BOTTOM: f64 = 56.0;

/// What the stage needs besides the artwork: the top bar, the titles, the
/// dock and the gaps between them (the approved mock-up: 380 px artwork in
/// an 800 px view).
const PLAYER_CHROME: i32 = 420;
/// The same in narrow windows, where the dock is a taller card.
const PLAYER_CHROME_NARROW: i32 = 440;
/// The player's side gutters in narrow windows (`space.s4` each, in CSS).
const NARROW_GUTTERS: i32 = 2 * 16;
/// The Misty glass frame around the artwork (12 px each side, in CSS).
const MISTY_FRAME: i32 = 2 * 12;
const ART_MIN: i32 = 160;
/// Luminous: the artwork at 380 px.
const ART_MAX: i32 = 380;

/// The artwork's side in a view of `width` × `height`: as large as the
/// rest of the stage leaves room for, between 160 and 380 px with its
/// frame, and never wider than a narrow window's gutters allow.
fn art_side(width: i32, height: i32, narrow: bool, misty: bool) -> i32 {
    let frame = if misty { MISTY_FRAME } else { 0 };
    let chrome = if narrow {
        PLAYER_CHROME_NARROW
    } else {
        PLAYER_CHROME
    };
    let by_height = height - chrome - frame;
    let by_width = if narrow { width - NARROW_GUTTERS } else { ART_MAX };
    by_height.min(by_width - frame).clamp(ART_MIN, ART_MAX)
}

/// Sizes the artwork for the view's last known size.
fn fit_art(inner: &Inner) {
    let (width, height) = inner.view_size.get();
    if width <= 0 || height <= 0 {
        return;
    }
    let misty = try_app().is_some_and(|a| a.settings.borrow().style == BackdropStyle::Misty);
    let side = if inner.arrangement.get() == layout::Arrangement::Cover {
        layout::cover_side(width, height)
    } else {
        art_side(width, height, inner.narrow.get(), misty)
    };
    // A narrow view's player never grows taller than the view, so the dock
    // stays where the panels leave it: a title on two lines (or larger
    // type) takes its room from the artwork.
    let side =
        player_chrome(inner, width).map_or(side, |chrome| layout::art_within(side, height, chrome, ART_MIN));
    inner.art.set_size(side);
    inner.art.set_size_request(side, side);
    // The column is as wide as the artwork, the cover's up to 520 px.
    if let Some(column) = inner.player.parent().and_downcast::<adw::Clamp>() {
        column.set_maximum_size(side.max(ART_MAX));
    }
}

/// Fits the artwork again once the view has been laid out anew: styles
/// changed a moment ago (narrow or wide, the look, the Misty frame) apply
/// only then, and `fit_art` measures the player as it is laid out.
fn refit_after_layout(inner: &Rc<Inner>) {
    let weak = Rc::downgrade(inner);
    // A frame lays the view out; the next one fits the artwork.
    let frames = Cell::new(0);
    inner.root.add_tick_callback(move |_, _| {
        frames.set(frames.get() + 1);
        if frames.get() < 2 {
            return glib::ControlFlow::Continue;
        }
        if let Some(inner) = weak.upgrade() {
            fit_art(&inner);
        }
        glib::ControlFlow::Break
    });
}

/// What a narrow view's player takes besides the artwork, as laid out now
/// (the top bar, the gaps, the titles, the dock, and the frame round the
/// artwork), while it shows alone; `None` otherwise.
fn player_chrome(inner: &Inner, width: i32) -> Option<i32> {
    if !inner.narrow.get() {
        return None;
    }
    // The player's clamp, in the stage's row, in the view's column.
    let clamp = inner.player.parent().filter(|c| c.is_visible())?;
    let view = clamp.parent()?.parent()?;
    let (all, _, _, _) = view.measure(gtk::Orientation::Vertical, width);
    let (art, _, _, _) = inner.art.measure(gtk::Orientation::Vertical, -1);
    Some(all - art)
}

/// Shows the song playing. Another one than before comes from the side it is on.
fn update_track(inner: &Inner) {
    let a = app();
    let song = a.song_shown();
    let before = inner.song.replace(song.clone());
    if before == song {
        show_track(inner);
        return;
    }
    let (m, side) = (style::movement(), a.song_side.get());
    let names: Switch = motion::song_names(m, side);
    inner.titles_bin.switch(&before, &song, names, || {
        inner.corner_bin.switch(&before, &song, names, || {
            inner
                .song_bin
                .switch(&before, &song, motion::song(m, side), || show_track(inner));
        });
    });
}

fn show_track(inner: &Inner) {
    let a = app();
    if let Some(view) = a.remote_view() {
        show_remote(inner, &view);
        // Its titles may take more lines or fewer.
        fit_art(inner);
        return;
    }
    inner.device_line.set_visible(false);
    inner.error_line.set_visible(false);
    inner.lyrics.set_remote(None);
    inner.queue.set_remote(None);
    let now = a.now.borrow().clone();
    match &now {
        Some(np) => {
            inner.title.set_label(&np.title);
            show_names(inner, &np.artists, np.album.as_deref(), np.album_page.clone());
            inner.subtitle.set_visible(true);
            let key = convert::art_of(np.artwork.as_ref());
            inner.corner_art.set_art(key.clone());
            inner.art.set_art(key);
            inner.corner_title.set_label(&np.title);
            inner.art.update_property(&[gtk::accessible::Property::Label(&trf(
                "Artwork of {title}",
                &[("title", &np.title)],
            ))]);
        }
        None => {
            inner.title.set_label(&tr("Nothing Playing"));
            *inner.names.borrow_mut() = Names::default();
            inner
                .subtitle
                .set_text(&tr("Pick a song, an album or a playlist."));
            inner.subtitle.set_visible(true);
            inner.art.set_art(None);
            inner.corner_art.set_art(None);
            inner.corner_title.set_label(&tr("Nothing Playing"));
            inner.corner_artist.set_text("");
        }
    }
    update_translation(inner);
    inner.lyrics.set_lyrics(a.song_lyrics());
    update_look(inner);
    inner.info.update(now.as_ref(), a.song_lyrics().as_ref());
    inner.comments.update(now.as_ref());
    update_comments_tab(inner);
    inner.lyrics.update_making();
    update_favorite(inner);
    update_more(inner);
    // The titles may take more lines or fewer.
    fit_art(inner);
}

/// The remote session's track on the stage, with "Playing on {Device}"
/// and its error; the panels say that the service has the lyrics and the
/// queue.
fn show_remote(inner: &Inner, view: &RemoteView) {
    let title = view.title.clone().unwrap_or_else(|| view.service.clone());
    inner.title.set_label(&title);
    // The session's track links to its pages in the source (ADR-0038 §3).
    let remote = app().remote.borrow().clone();
    show_names(
        inner,
        &remote.artists,
        view.album.as_deref(),
        remote.album_page.clone(),
    );
    inner
        .subtitle
        .set_visible(view.artist.is_some() || view.album.is_some());
    update_translation(inner);
    // Artwork URLs are not fetched by the app (networking stays in the
    // core): the placeholder shows.
    inner.art.set_art(convert::art_of(view.artwork.as_ref()));
    inner.corner_art.set_art(convert::art_of(view.artwork.as_ref()));
    inner.corner_title.set_label(&title);
    inner.art.update_property(&[gtk::accessible::Property::Label(&trf(
        "Artwork of {title}",
        &[("title", &title)],
    ))]);
    let (_, playing_on) = convert::remote_lines(view);
    inner.device_label.set_label(&playing_on);
    inner
        .device_glyph
        .set_name_glyph(view.device_kind.map_or("devices", remote::device_glyph));
    inner.device_line.set_visible(true);
    inner
        .error_line
        .set_label(view.error.as_deref().unwrap_or_default());
    inner.error_line.set_visible(view.error.is_some());
    inner.heart.set_visible(false);
    inner.info.update_remote(view);
    inner.comments.update(None);
    update_comments_tab(inner);
    inner.lyrics.set_remote(Some(&view.service));
    update_look(inner);
    inner.queue.set_remote(Some(&view.service));
    let key = format!("remote {} {:?}", view.service, view.link);
    set_more(inner, key, || Some(actions::remote_menu(view)));
}

/// The names under the title and in the corner: the artist pieces and the
/// album, each a link where the core says where it leads (ADR-0038 §3).
fn show_names(inner: &Inner, artists: &[ArtistLink], album: Option<&str>, album_page: Option<ItemRef>) {
    let unknown = convert::unknown_artist();
    inner.subtitle.set_markup(&names::names_markup(
        artists,
        &unknown,
        album,
        album_page.is_some(),
    ));
    inner
        .corner_artist
        .set_markup(&names::names_markup(artists, &unknown, None, false));
    *inner.names.borrow_mut() = Names {
        artists: artists.to_vec(),
        album: album.map(str::to_owned),
        album_page,
    };
}

/// Opens the page a name's link leads to; the window closes Now Playing.
fn open_name(inner: &Inner, key: &str) {
    let page = {
        let n = inner.names.borrow();
        names::page_for_link(key, &n.artists, n.album.as_deref(), n.album_page.as_ref())
    };
    match page {
        Some(NamePage::LibraryArtist(id)) => window::show_artist(id, None),
        Some(NamePage::LibraryAlbum(id)) => window::show_album(id, None),
        Some(NamePage::Source(container)) => {
            window::show_source(&container.plugin, Some(container.item()), &container.title);
        }
        None => {}
    }
}

/// Whether the song playing has a translation to show (ADR-0038 §2).
fn translatable() -> bool {
    let a = app();
    !a.is_remote() && names::has_translation(a.song_lyrics().as_ref().and_then(|l| l.doc.as_ref()))
}

/// Lyrics Look: shown while the lyrics do, in their pane or across the view.
fn update_look(inner: &Inner) {
    let pane = panel_clamp_of(&inner.panel).is_some_and(|pane| pane.get_visible());
    let lyrics = pane && inner.tab.get() == Tab::Lyrics && inner.lyrics.shows_lines();
    inner.look.show(lyrics, inner.view_size.get().0);
    update_translation(inner);
}

/// Show Translations: shown while the lyrics have a translation, pressed
/// while they show. A phone's width has room for the tabs or for this button: it
/// goes while Lyrics Look is beside it, whose menu has the same switch.
fn update_translation(inner: &Inner) {
    let phone = crate::ui::popups::as_on_a_phone(inner.view_size.get().0);
    let shown = translatable() && !(phone && inner.look.root.is_visible());
    inner.translation.set_visible(shown);
    let on = app().settings.borrow().show_translation;
    set_on(&inner.translation, on, &tr("Show Translations"));
}

/// Show Translations (the button and its key): switches the setting, while
/// the song playing has a translation; false without one.
pub fn toggle_translations() -> bool {
    let has = translatable();
    if has {
        app().update_settings(|s| s.show_translation = !s.show_translation);
    }
    has
}

/// Vinyl: switches the record (ADR-0038 §4); without Pro, the Pro sheet.
fn toggle_vinyl() {
    let a = app();
    if !a.pro.borrow().active {
        crate::ui::pro::present_sheet();
        return;
    }
    let on = a.look.borrow().vinyl;
    a.update_settings(|s| s.vinyl = !on);
}

/// The record or the cover, as the look says, and its button.
fn update_vinyl(inner: &Rc<Inner>) {
    let on = vinyl_shown();
    inner.art.set_vinyl(on);
    if on {
        inner.art_frame.add_css_class("vinyl");
    } else {
        inner.art_frame.remove_css_class("vinyl");
    }
    set_on(&inner.vinyl, on, &tr("Vinyl"));
    update_spin(inner);
}

fn vinyl_shown() -> bool {
    crate::logic::look::vinyl(&app().look.borrow())
}

/// The frame clock's time, or the monotonic clock's off screen.
fn frame_time(widget: &impl IsA<gtk::Widget>) -> i64 {
    widget
        .frame_clock()
        .map_or_else(glib::monotonic_time, |clock| clock.frame_time())
}

/// Turns the record while music plays (and motion is allowed), on the
/// frame clock: each frame only redraws it at its new angle. Paused, it
/// stays where it is.
fn update_spin(inner: &Rc<Inner>) {
    let turning = vinyl::turns(vinyl_shown(), app().is_playing(), style::movement().travels());
    let now = frame_time(&inner.art);
    let mut spin = inner.spin.get();
    spin.set_turning(turning, now);
    inner.spin.set(spin);
    inner.art.set_angle(spin.angle(now) as f32);
    let running = inner.spin_tick.borrow().is_some();
    if spin.turning() && !running {
        let weak = Rc::downgrade(inner);
        let id = inner.art.add_tick_callback(move |art, clock| {
            let Some(inner) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            art.set_angle(inner.spin.get().angle(clock.frame_time()) as f32);
            glib::ControlFlow::Continue
        });
        *inner.spin_tick.borrow_mut() = Some(id);
    } else if !spin.turning()
        && let Some(id) = inner.spin_tick.borrow_mut().take()
    {
        id.remove();
    }
}

/// The Comments tab shows for a song whose source shows comments; when it
/// goes while showing, the lyrics take its place.
fn update_comments_tab(inner: &Inner) {
    let a = app();
    let offered = !a.is_remote() && comments::offered(a.now.borrow().as_deref());
    for (t, b) in &inner.tabs {
        if *t == Tab::Comments {
            b.set_visible(offered);
        }
    }
    if !offered && inner.tab.get() == Tab::Comments {
        inner.tab.set(Tab::Lyrics);
        inner.panel.set_visible_child_name(Tab::Lyrics.name());
        inner.tab_guard.set(true);
        for (t, b) in &inner.tabs {
            if b.is_active() || *t == Tab::Lyrics {
                b.set_active(*t == Tab::Lyrics && inner.panel.is_visible());
            }
        }
        inner.tab_guard.set(false);
    }
}

/// More for the engine's track: what the song menu offers for it, with
/// Go to Album once the core has said which album a library song is on.
fn update_more(inner: &Inner) {
    let a = app();
    // Desktop Lyrics' items follow the window: part of the key.
    let desktop = crate::ui::desktoplyrics::shown();
    if let Some(view) = a.remote_view() {
        let key = format!("remote {} {:?} {desktop}", view.service, view.link);
        set_more(inner, key, || Some(actions::remote_menu(&view)));
        return;
    }
    let now = a.now.borrow().clone();
    let Some(np) = now else {
        set_more(inner, "none".into(), || None);
        return;
    };
    let known = inner.album_of.get().filter(|(uid, _)| *uid == np.uid);
    let album = known.and_then(|(_, a)| a);
    // The sources' names can change (Change::Sources): part of the key.
    let service = match &np.track {
        jf_core::TrackRef::Source(s) => a.source_name(&s.plugin),
        _ => String::new(),
    };
    // Make Again and Delete Made Lyrics follow the lyrics: part of the key.
    let made = {
        let lyrics = a.lyrics.borrow();
        let current = lyrics.as_deref().filter(|l| l.uid == np.uid);
        crate::logic::ailyrics::made_with(current).is_some()
    };
    // Stop Radio follows Radio: part of the key.
    let radio = crate::logic::radio::playing(&a.radio.borrow());
    let key = format!(
        "local {} {album:?} {service} {:?} {desktop} {made} {radio}",
        np.uid, np.link
    );
    set_more(inner, key, || Some(actions::now_playing_menu(&np, album)));
    let jf_core::TrackRef::Library(id) = np.track else {
        return;
    };
    if known.is_some() {
        return;
    }
    let (album_of, uid) = (inner.album_of.clone(), np.uid);
    let weak = window::shell().map(|s| Rc::downgrade(&s.now_playing.0));
    spawn(async move {
        let album = app()
            .query(move |core| core.track(id).ok().flatten().and_then(|t| t.album_id))
            .await
            .flatten();
        album_of.set(Some((uid, album)));
        if let Some(inner) = weak.and_then(|w| w.upgrade())
            && app().now.borrow().as_ref().map(|n| n.uid) == Some(uid)
            && !app().is_remote()
        {
            update_more(&inner);
        }
    });
}

/// Asks the core whether the current track is a favourite.
fn update_favorite(inner: &Inner) {
    let a = app();
    if a.is_remote() {
        inner.heart.set_visible(false);
        return;
    }
    let track = a.now.borrow().as_ref().map(|n| n.track.clone());
    inner.heart.set_visible(track.is_some());
    let Some(track) = track else { return };
    let Some(shell_np) = window::shell().map(|s| s.now_playing.clone()) else {
        show_favorite(inner, false);
        return;
    };
    let weak = Rc::downgrade(&shell_np.0);
    glib::spawn_future_local(async move {
        let wanted = track.clone();
        let favorite = app()
            .query(move |core| core.is_favorite(&wanted).unwrap_or(false))
            .await
            .unwrap_or(false);
        if let Some(inner) = weak.upgrade()
            && app().now.borrow().as_ref().map(|n| &n.track) == Some(&track)
        {
            show_favorite(&inner, favorite);
        }
    });
}

fn show_favorite(inner: &Inner, favorite: bool) {
    inner.favorite.set(favorite);
    if let Some(g) = glyph::of(&inner.heart) {
        let track = app().now.borrow().as_ref().map(|n| n.track.clone());
        crate::ui::rows::change_heart(&g, favorite, track.as_ref());
    }
    let label = if favorite {
        tr("Remove from Favourites")
    } else {
        tr("Add to Favourites")
    };
    set_on(&inner.heart, favorite, &label);
}

fn update_transport(inner: &Inner) {
    transport::update_play(&inner.play, &inner.play_glyph);
    inner.volume.update();
    update_art_scale(inner);
}

/// The artwork rests at 0.88 while paused and is whole while playing; with less
/// movement it stays at full size.
fn update_art_scale(inner: &Inner) {
    let m = style::movement();
    let look = Look {
        scale: motion::artwork_scale(app().is_playing(), m),
        ..Look::REST
    };
    inner.art_bin.send(look, motion::paused(m));
}

/// The backdrop for Now Playing Backdrop and the theme: the baked artwork
/// backdrop, the Blurred Cover (v0.0.10: the core's bake, filling the
/// window, scaled smoothly, never blurred here), or the Misty field, which
/// also shows while a picture is missing. Pictures crossfade.
fn update_backdrop(inner: &Inner) {
    let a = app();
    // The look's backdrop: the setting's, with Fluid as Artwork while Pro is off.
    let look = a.look.borrow().clone();
    let background = look.backdrop;
    let theme = a.theme.borrow().clone();
    let dark = adw::StyleManager::default().is_dark();
    // Fluid (ADR-0039): the glows in the artwork's colours, over the field.
    let fluid = &inner.backdrop.fluid;
    fluid.set_visible(background == NowPlayingBackground::Fluid);
    fluid.set_spec(look.fluid.clone());
    if let Some(t) = theme.as_deref() {
        fluid.set_palette(if dark { t.fluid.dark } else { t.fluid.light }, true);
    }
    fluid.follow_motion();
    let path = match (background, theme.as_deref()) {
        (NowPlayingBackground::Artwork, Some(t)) => backdrop_path(t, dark),
        (NowPlayingBackground::BlurredCover, Some(t)) => {
            if dark {
                t.blurred_cover_dark.clone()
            } else {
                t.blurred_cover_light.clone()
            }
        }
        _ => None,
    };
    inner.backdrop.set_image(path);
    if background == NowPlayingBackground::Misty {
        inner.root.add_css_class("style-misty");
        inner.root.remove_css_class("style-artwork");
    } else {
        inner.root.add_css_class("style-artwork");
        inner.root.remove_css_class("style-misty");
    }
}

fn backdrop_path(theme: &ThemeSnapshot, dark: bool) -> Option<PathBuf> {
    if dark {
        theme.backdrop_dark.clone()
    } else {
        theme.backdrop_light.clone()
    }
}

/// The baked artwork backdrop, crossfaded over the Misty field; the Fluid
/// backdrop between them (ADR-0039).
struct Backdrop {
    root: gtk::Overlay,
    fluid: fluid::FluidView,
    pictures: [gtk::Picture; 2],
    front: Cell<usize>,
    path: RefCell<Option<PathBuf>>,
    animation: RefCell<Option<adw::TimedAnimation>>,
}

impl Backdrop {
    fn new() -> Backdrop {
        let field = gtk::Box::new(gtk::Orientation::Vertical, 0);
        field.add_css_class("np-field");
        let root = gtk::Overlay::new();
        root.set_child(Some(&field));
        let fluid = fluid::FluidView::new();
        fluid.set_visible(false);
        root.add_overlay(&fluid);
        let pictures = [gtk::Picture::new(), gtk::Picture::new()];
        for p in &pictures {
            p.set_content_fit(gtk::ContentFit::Cover);
            p.set_can_shrink(true);
            p.set_opacity(0.0);
            p.set_can_target(false);
            p.add_css_class("np-backdrop");
            root.add_overlay(p);
        }
        root.set_can_target(false);
        Backdrop {
            root,
            fluid,
            pictures,
            front: Cell::new(0),
            path: RefCell::new(None),
            animation: RefCell::new(None),
        }
    }

    fn set_image(&self, path: Option<PathBuf>) {
        if *self.path.borrow() == path {
            return;
        }
        *self.path.borrow_mut() = path.clone();
        let Some(path) = path else {
            self.fade_to(None);
            return;
        };
        let pictures = self.pictures.clone();
        let wanted = path.clone();
        let ticket = app().thumbs.load(ArtKey::File(path), 256, move |texture| {
            let Some(shell) = window::shell() else { return };
            let backdrop = &shell.now_playing.0.backdrop;
            if backdrop.path.borrow().as_ref() != Some(&wanted) {
                return;
            }
            let _ = &pictures;
            backdrop.fade_to(texture.cloned());
        });
        if let Some(ticket) = ticket {
            ticket.keep();
        }
    }

    /// Crossfades to `texture` (or to the field) on dur-4 with Fluid.
    fn fade_to(&self, texture: Option<gtk::gdk::Texture>) {
        if let Some(a) = self.animation.borrow_mut().take() {
            a.skip();
        }
        let front = self.front.get();
        let back = 1 - front;
        let (old, new) = (self.pictures[front].clone(), self.pictures[back].clone());
        let has_new = texture.is_some();
        new.set_paintable(texture.as_ref());
        let duration = motion::colours_ms(style::movement());
        let old_start = old.opacity();
        let target = adw::CallbackAnimationTarget::new(glib::clone!(
            #[weak]
            old,
            #[weak]
            new,
            move |t| {
                let e = FLUID.ease(t);
                old.set_opacity(old_start * (1.0 - e));
                if has_new {
                    new.set_opacity(e);
                }
            }
        ));
        let anim = adw::TimedAnimation::new(&self.root, 0.0, 1.0, duration.max(1), target);
        anim.set_easing(adw::Easing::Linear);
        anim.connect_done(glib::clone!(
            #[weak]
            old,
            move |_| {
                old.set_paintable(gtk::gdk::Paintable::NONE);
            }
        ));
        self.front.set(back);
        anim.play();
        *self.animation.borrow_mut() = Some(anim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_fills_wide_views_up_to_its_limit() {
        // Luminous: 380 px artwork on the stage.
        assert_eq!(ART_MAX, 380);
        assert_eq!(art_side(1280, 800, false, false), ART_MAX);
        assert_eq!(art_side(1400, 1000, false, false), ART_MAX);
        // The Misty frame stays within the same 400 px.
        assert_eq!(art_side(1400, 1000, false, true), ART_MAX - MISTY_FRAME);
    }

    #[test]
    fn artwork_leaves_room_for_the_player_in_short_views() {
        assert_eq!(art_side(1200, 780, false, false), 780 - PLAYER_CHROME);
        assert_eq!(art_side(1200, 500, false, false), ART_MIN);
    }

    #[test]
    fn artwork_keeps_narrow_gutters() {
        // A phone: 360 × 800, the dock a card under the titles.
        assert_eq!(art_side(360, 800, true, false), 360 - NARROW_GUTTERS);
        assert_eq!(art_side(360, 640, true, false), 640 - PLAYER_CHROME_NARROW);
        assert_eq!(art_side(360, 800, true, true) + MISTY_FRAME, 360 - NARROW_GUTTERS);
    }
}
