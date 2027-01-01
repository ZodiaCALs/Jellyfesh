//! The player bar, for windows 900 px wide and wider (design-controls.md,
//! "Mini-player and the desktop player bar"), after Media Player and Apple
//! Music: a floating Veil bar 80 px high with `r-xl` corners. On the start
//! side the artwork and two lines of type open Now Playing; in the middle
//! the transport capsule (shuffle, previous, play, next, repeat; play is
//! the only accent fill) sits above the seek bar and its times; on the end
//! side the quality badge (ADR-0026 §3), Lyrics, Queue, the volume, the mini
//! player button and More (Now Playing's menu). With Show Lyrics Bar on, the line
//! being sung fills word by word under the title (ADR-0022 §6). This bends CMP-02 (one control) on
//! purpose, for desktop use; narrow windows keep the mini-player.
//!
//! While a remote session runs (ADR-0018) the bar shows its track with
//! "Playing on {Device}" under the title (its error in a quieter line), the
//! volume sets the device's volume, and the device button opens Devices.
//!
//! v0.0.10 (docs/ui.md, "The player bar"): the heart follows the two lines,
//! in 32 px of its own; the second line's artist and album are links to
//! their pages, which open with Now Playing left closed (the rest of the
//! artwork and lines still opens it). Short of room, the tools fold: the
//! volume slider into its button under 1,100 px, then the mini player
//! button into More, then Lyrics and Queue where v0.0.9 folded them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use jf_core::TrackRef;

use crate::logic::layout;
use crate::logic::motion;
use crate::logic::rows::{Name, TRAILING_GAP, names_markup};
use crate::logic::seek::Times;
use crate::ui::actions;
use crate::ui::convert;
use crate::ui::i18n::{tr, trf};
use crate::ui::lyricsbar::{LyricsBarView, Mode};
use crate::ui::models::{ItemData, Kind};
use crate::ui::outputs::DeviceButton;
use crate::ui::quality::QualityButton;
use crate::ui::rows::{connect_name_links, from_the_start, links_first, without_tab_stop};
use crate::ui::songheart;
use crate::ui::state::{Change, app, spawn};
use crate::ui::transport::{self, Volume};
use crate::ui::widgets::art::Art;
use crate::ui::widgets::barcolumns::BarColumns;
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::motion::MotionBin;
use crate::ui::widgets::seekbar::SeekBar;
use crate::ui::window;

/// Between the columns (the web's `space-s4`), and `space-s2` on narrow
/// bars (under 760 px), so their columns fit down to the 900 px window's.
const COLUMN_GAP: i32 = 16;
const COLUMN_GAP_NARROW: i32 = 8;
/// The volume line's natural width in the bar: with the mute button and
/// the row's 8 px, the web's 132 px volume.
const VOLUME_WIDTH: i32 = 80;
/// Between the transport's buttons: four 40 px circles and play's 44, 6 px
/// apart in the capsule's 2 px of padding, make the transport's least width,
/// 232 px (docs/ui.md, v0.0.9; controls-d.css).
const TRANSPORT_SPACING: i32 = 6;

/// The bar's volume: the slider's row, and the slider its folded button
/// opens.
struct Volumes {
    line: Volume,
    popped: Volume,
    /// The folded button's speaker.
    glyph: Glyph,
}

impl Volumes {
    fn update(&self) {
        self.line.update();
        self.popped.update();
        let muted = app().muted.get() && !app().is_remote();
        self.glyph
            .turn_to(if muted { "volume-muted" } else { "volume-low" });
    }
}

/// The song playing as a row's item, for its names' pages: they open as the
/// bar's More › Go to Album and Go to Artist do (a library song's album
/// once its id is known; a source's song in its source).
fn song_item(np: &jf_core::NowPlaying, album_id: Option<i64>) -> ItemData {
    let library = matches!(np.track, TrackRef::Library(_));
    ItemData {
        kind: Kind::Track,
        title: np.title.clone(),
        track: Some(np.track.clone()),
        album_id: album_id.filter(|_| library),
        artist: np.artist.clone().filter(|_| library),
        source: match &np.track {
            TrackRef::Source(s) => Some(Box::new(crate::logic::rows::source_song(s, None))),
            _ => None,
        },
        playable: true,
        ..ItemData::default()
    }
}

/// The bar's second line: the artist and the album, each a link to its page
/// where it has one.
fn show_names(line: &gtk::Label, np: &jf_core::NowPlaying, data: &ItemData) {
    let artist = np.artist.clone().unwrap_or_else(convert::unknown_artist);
    let artist = Name {
        text: &artist,
        link: actions::artist_page(data).is_some().then_some("artist"),
    };
    let album = np.album.as_deref().map(|text| Name {
        text,
        link: actions::album_page(data).is_some().then_some("album"),
    });
    let names: Vec<Name<'_>> = std::iter::once(artist).chain(album).collect();
    line.set_markup(&names_markup(&names, None));
    without_tab_stop(line);
}

/// Now Playing's More with Open Mini Player after it, while the mini player
/// button is folded into More.
fn with_mini_player(menu: Option<&gtk::gio::MenuModel>) -> gtk::gio::Menu {
    let out = gtk::gio::Menu::new();
    if let Some(menu) = menu {
        for i in 0..menu.n_items() {
            out.append_item(&gtk::gio::MenuItem::from_model(menu, i));
        }
    }
    let mini = gtk::gio::Menu::new();
    let item = gtk::gio::MenuItem::new(Some(&tr("Open Mini Player")), Some("app.mini-player"));
    let key = crate::ui::shortcuts::accelerator(jf_core::ShortcutCommand::MiniPlayer);
    item.set_attribute_value("accel", key.map(|k| k.to_variant()).as_ref());
    mini.append_item(&item);
    out.append_section(None, &mini);
    out
}

/// The bar, and its artwork, out of which Now Playing grows.
pub struct PlayerBar {
    pub root: gtk::Widget,
    pub art: Art,
}

impl std::fmt::Debug for PlayerBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayerBar").finish_non_exhaustive()
    }
}

pub fn build() -> PlayerBar {
    // Start: artwork and titles, which open Now Playing.
    // r-lg, as the web's, the other apps' and the album page's 12 px inside the
    // bar's r-xl open area (4 px of padding: the corners nest).
    let art = Art::new(48, jf_tokens::radius::R_LG);
    art.set_size_request(48, 48);
    art.set_valign(gtk::Align::Center);
    let title = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    title.add_css_class("bar-title");
    let artist = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    artist.add_css_class("bar-artist");
    from_the_start(&title);
    from_the_start(&artist);
    artist.add_css_class("row-names");
    // The song playing as a row's item, for its names' pages.
    let song: Rc<RefCell<Option<ItemData>>> = Rc::new(RefCell::new(None));
    let linked = song.clone();
    crate::ui::rows::underline_hovered(&artist);
    connect_name_links(&artist, move |key| {
        let Some(data) = linked.borrow().clone() else {
            return;
        };
        let page = match key {
            "artist" => actions::artist_page(&data),
            "album" => actions::album_page(&data),
            _ => None,
        };
        if let (Some(page), Some(s)) = (page, window::shell()) {
            page.open(&s.window);
        }
    });
    let error = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .single_line_mode(true)
        .visible(false)
        .build();
    error.add_css_class("bar-error");
    // The lyrics bar: the line being sung under the title, instead of the
    // artist, while Show Lyrics Bar is on and the lyrics are timed.
    let lyrics_bar = LyricsBarView::new(Mode::Line);
    let shown_artist = artist.downgrade();
    lyrics_bar.connect_showing(move |showing| {
        if let Some(a) = shown_artist.upgrade() {
            a.set_visible(!showing);
        }
    });
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
    texts.set_valign(gtk::Align::Center);
    texts.append(&title);
    texts.append(&artist);
    texts.append(&lyrics_bar.root);
    texts.append(&error);
    // The next song's cover and words come from the side it is on.
    let (cover_bin, words_bin) = (MotionBin::new(&art), MotionBin::new(&texts));
    let open_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    open_box.append(&cover_bin);
    open_box.append(&words_bin);
    let open = gtk::Button::builder().child(&open_box).build();
    open.add_css_class("bar-open");
    open.set_valign(gtk::Align::Center);
    open.set_tooltip_text(Some(&tr("Open Now Playing")));
    open.connect_clicked(|_| window::open_now_playing(None));
    // The heart follows the lines, in 32 px of its own, at the column's end
    // whatever their length: it stays where it is from one line of the
    // lyrics to the next.
    let heart = songheart::button();

    // Middle: the transport capsule above the seek bar.
    let shuffle = transport::shuffle_button();
    let previous = transport::skip_button(false, Circle::Bar);
    let (play, glyph) = transport::play_button(22);
    play.add_css_class("bar-play");
    let next = transport::skip_button(true, Circle::Bar);
    let repeat = transport::repeat_button();
    let capsule = gtk::Box::new(gtk::Orientation::Horizontal, TRANSPORT_SPACING);
    capsule.add_css_class("bar-transport");
    capsule.set_halign(gtk::Align::Center);
    for b in [&shuffle, &previous, &play, &next, &repeat] {
        capsule.append(b);
    }
    let seek = SeekBar::new(Times::Beside);
    seek.add_css_class("bar-seek");
    seek.update_property(&[gtk::accessible::Property::Label(&tr("Position"))]);
    seek.connect_seek(|ms| {
        app().send(jf_core::Command::Seek { position_ms: ms });
    });
    let middle = gtk::Box::new(gtk::Orientation::Vertical, 0);
    middle.add_css_class("bar-middle");
    middle.set_valign(gtk::Align::Center);
    middle.append(&capsule);
    middle.append(&seek);

    // End: the quality badge; Lyrics, Queue, the device button (while a
    // remote source plays) and the volume; More.
    let quality = QualityButton::new();
    quality.button.add_css_class("bar-badge");
    // The bar is at the bottom: its menus open upwards.
    quality.button.set_direction(gtk::ArrowType::Up);
    let lyrics = buttons::icon(Circle::Bar, "lyrics", &tr("Lyrics"));
    lyrics.set_action_name(Some("app.lyrics"));
    let queue = buttons::icon(Circle::Bar, "queue", &tr("Queue"));
    queue.set_action_name(Some("app.queue"));
    let volume = Volume::new(false);
    volume.row.set_valign(gtk::Align::Center);
    volume.bar.set_natural_width(VOLUME_WIDTH);
    volume.bar.set_hexpand(false);
    // Under 1,100 px the slider folds into its button, which opens it in a
    // popover (on the Panel Material); scrolling over the button changes
    // the volume, as the volume keys do.
    let popped = Volume::new(true);
    popped.bar.set_natural_width(160);
    let volume_popover = gtk::Popover::builder().child(&popped.row).build();
    volume_popover.add_css_class("volume-popover");
    crate::ui::popups::grows(&volume_popover);
    let volume_glyph = Glyph::new("volume-low", Circle::Bar.glyph());
    let volume_button = buttons::icon_menu_with(Circle::Bar, &volume_glyph, &tr("Volume"));
    volume_button.set_popover(Some(&volume_popover));
    volume_button.set_direction(gtk::ArrowType::Up);
    volume_button.set_visible(false);
    let scroll = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
    );
    scroll.connect_scroll(|c, _, dy| {
        let action = if dy > 0.0 {
            "app.volume-down"
        } else {
            "app.volume-up"
        };
        if dy != 0.0
            && let Some(button) = c.widget()
            && let Err(e) = button.activate_action(action, None)
        {
            tracing::warn!("cannot change the volume: {e}");
        }
        glib::Propagation::Stop
    });
    volume_button.add_controller(scroll);
    // Devices, while a remote session runs.
    let devices = DeviceButton::new();
    devices.button.set_visible(false);
    let end = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    end.add_css_class("bar-end");
    end.set_halign(gtk::Align::End);
    // More: Now Playing's menu for what plays, as it stands when it opens.
    let more = buttons::icon_menu(Circle::Bar, "more", &tr("More"));
    more.set_direction(gtk::ArrowType::Up);
    // Folded, the mini player button is in More, as Open Mini Player.
    let mini_folded = Rc::new(Cell::new(false));
    let folded = mini_folded.clone();
    more.set_create_popup_func(move |b| {
        let menu = window::shell().and_then(|s| s.now_playing.more_menu());
        let menu = if folded.get() {
            Some(with_mini_player(menu.as_ref()).upcast())
        } else {
            menu
        };
        b.set_menu_model(menu.as_ref());
        if let Some(p) = b.popover() {
            crate::ui::popups::grows(&p);
        }
    });
    // The volume row hides itself for a remote device without volume; the
    // holder hides it on narrow bars.
    let volume_holder = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let slider_holder = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slider_holder.append(&volume.row);
    volume_holder.append(&slider_holder);
    volume_holder.append(&volume_button);
    // While Radio plays (ADR-0035): its glyph, "Playing from Radio",
    // opening the queue.
    let radio = crate::ui::radio::bar_button();
    end.append(&radio);
    end.append(&quality.button);
    end.append(&lyrics);
    end.append(&queue);
    end.append(&devices.button);
    // The mini player button (ADR-0026 §4), pressed while it is open.
    let mini = buttons::icon_toggle(Circle::Bar, "mini-player", &tr("Open Mini Player"));
    mini.set_action_name(Some("app.mini-player"));
    end.append(&volume_holder);
    end.append(&mini);
    end.append(&more);

    // Three columns (docs/ui.md, v0.0.9: nothing overlaps): the tools keep
    // their own width; the artwork and lines get at least 112 px and the
    // transport at least 232, then the lines grow to 280 px, the transport
    // to 340, and the lines take the rest (`layout::bar_columns`). Each
    // keeps to its own; the title, the artist and the translation end with
    // "…", the sung line fades.
    open.set_hexpand(true);
    let start = gtk::Box::new(gtk::Orientation::Horizontal, TRAILING_GAP);
    start.append(&open);
    start.append(&heart);
    links_first(&start, &artist);
    let row = BarColumns::new(&start, &middle, &end, COLUMN_GAP);
    row.add_css_class("bar-row");
    let bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    bar.add_css_class("player-bar");
    bar.add_css_class("veil");
    bar.append(&row);
    bar.update_property(&[gtk::accessible::Property::Label(&tr("Player"))]);
    // The bar narrows as the web's does, by its own width, and its tools
    // fold so the title keeps at least its v0.0.9 room with the heart
    // (`layout::bar_folds`): under 1,100 px the volume slider folds into
    // its button (Ctrl+Up and Ctrl+Down still change the volume), under 900
    // the mini player button moves into More, under 760 Lyrics and Queue go
    // (Now Playing has both, and Ctrl+L and Ctrl+U), under 640 the volume
    // button.
    let fit = adw::BreakpointBin::builder()
        .child(&bar)
        .width_request(320)
        .height_request(jf_tokens::player::BAR_HEIGHT as i32)
        .build();
    // A breakpoint bin clips what it holds to itself, and the bar fills it:
    // its shadow falls outside it, as the web's bar's does (Misty 1.2). The
    // bar never overflows the bin: it goes rather than be laid out short.
    fit.set_overflow(gtk::Overflow::Visible);
    let narrower: Vec<(adw::Breakpoint, i32)> = [
        layout::BAR_SLIDER_FOLDS_UNDER,
        layout::BAR_MINI_FOLDS_UNDER,
        layout::BAR_PANES_FOLD_UNDER,
        layout::BAR_VOLUME_FOLDS_UNDER,
    ]
    .into_iter()
    .map(|under| {
        let b = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            f64::from(under - 1),
            adw::LengthUnit::Px,
        ));
        fit.add_breakpoint(b.clone());
        (b, under - 1)
    })
    .collect();
    // Narrower than the bar ever shows (only while the window switches to
    // the capsule or the tabs), it goes rather than be laid out short.
    let gone = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        f64::from(layout::BAR_HIDES_UNDER - 1),
        adw::LengthUnit::Px,
    ));
    gone.add_setter(&bar, "visible", Some(&false.to_value()));
    fit.add_breakpoint(gone);
    let shown = (
        slider_holder.downgrade(),
        lyrics.downgrade(),
        queue.downgrade(),
        volume_holder.downgrade(),
        row.downgrade(),
        volume_button.downgrade(),
        mini.downgrade(),
    );
    fit.connect_current_breakpoint_notify(move |fit| {
        let width = fit
            .current_breakpoint()
            .and_then(|current| narrower.iter().find(|(b, _)| *b == current))
            .map_or(i32::MAX, |(_, width)| *width);
        let folds = layout::bar_folds(width);
        mini_folded.set(folds.mini);
        if let (Some(line), Some(button)) = (shown.0.upgrade(), shown.5.upgrade()) {
            line.set_visible(!folds.slider);
            button.set_visible(folds.slider);
        }
        if let Some(mini) = shown.6.upgrade() {
            mini.set_visible(!folds.mini);
        }
        for pane in [shown.1.upgrade(), shown.2.upgrade()].into_iter().flatten() {
            pane.set_visible(!folds.panes);
        }
        if let Some(volume) = shown.3.upgrade() {
            volume.set_visible(!folds.volume);
        }
        if let Some(row) = shown.4.upgrade() {
            row.set_gap(if folds.panes {
                COLUMN_GAP_NARROW
            } else {
                COLUMN_GAP
            });
        }
    });
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    holder.add_css_class("bar-holder");
    holder.set_valign(gtk::Align::End);
    holder.append(&fit);

    let weak = (
        title.downgrade(),
        artist.downgrade(),
        art.downgrade(),
        open.downgrade(),
        error.downgrade(),
        devices.button.downgrade(),
    );
    let update_track = move || {
        let (Some(title), Some(artist), Some(art), Some(open), Some(error), Some(devices)) = (
            weak.0.upgrade(),
            weak.1.upgrade(),
            weak.2.upgrade(),
            weak.3.upgrade(),
            weak.4.upgrade(),
            weak.5.upgrade(),
        ) else {
            return;
        };
        let remote = app().remote_view();
        devices.set_visible(remote.is_some());
        song.borrow_mut().take();
        if let Some(view) = remote {
            let (name, playing_on) = convert::remote_lines(&view);
            title.set_label(&name);
            artist.set_text(&playing_on);
            artist.add_css_class("playing-on");
            error.set_label(view.error.as_deref().unwrap_or_default());
            error.set_visible(view.error.is_some());
            art.set_art(convert::art_of(view.artwork.as_ref()));
            open.update_property(&[gtk::accessible::Property::Label(&trf(
                "Open Now Playing: {title}",
                &[("title", &name)],
            ))]);
            return;
        }
        artist.remove_css_class("playing-on");
        error.set_visible(false);
        let now = app().now.borrow().clone();
        match &now {
            Some(np) => {
                title.set_label(&np.title);
                // The artist and the album, links to their pages; a library
                // song's album once the core has said which it is.
                let data = song_item(np, None);
                show_names(&artist, np, &data);
                *song.borrow_mut() = Some(data);
                if let TrackRef::Library(id) = np.track {
                    let (uid, line, known) = (np.uid, artist.downgrade(), song.clone());
                    spawn(async move {
                        let album = app()
                            .query(move |core| core.track(id).ok().flatten().and_then(|t| t.album_id))
                            .await
                            .flatten();
                        let now = app().now.borrow().clone().filter(|n| n.uid == uid);
                        if let (Some(np), Some(line), Some(album)) = (now, line.upgrade(), album)
                            && !app().is_remote()
                        {
                            let data = song_item(&np, Some(album));
                            show_names(&line, &np, &data);
                            *known.borrow_mut() = Some(data);
                        }
                    });
                }
                art.set_art(convert::art_of(np.artwork.as_ref()));
                open.update_property(&[gtk::accessible::Property::Label(&trf(
                    "Open Now Playing: {title}",
                    &[("title", &np.title)],
                ))]);
            }
            None => {
                title.set_label(&tr("Ready to play"));
                artist.set_text(&tr("Press play to resume"));
                art.set_art(None);
                open.update_property(&[gtk::accessible::Property::Label(&tr("Open Now Playing"))]);
            }
        }
    };
    let update_track = {
        let show = update_track;
        let bins = (cover_bin.downgrade(), words_bin.downgrade());
        let shown = Rc::new(RefCell::new(String::new()));
        move || {
            let (Some(cover), Some(words)) = (bins.0.upgrade(), bins.1.upgrade()) else {
                return;
            };
            change_song(&shown, &cover, &words, &show);
        }
    };
    update_track();
    transport::update_play(&play, &glyph);
    transport::update_toggles(&shuffle, &repeat);
    let volume = Volumes {
        line: volume,
        popped,
        glyph: volume_glyph,
    };
    volume.update();
    let a = app();
    let (w_play, w_glyph, w_shuffle, w_repeat) = (
        play.downgrade(),
        glyph.downgrade(),
        shuffle.downgrade(),
        repeat.downgrade(),
    );
    let volume = std::rc::Rc::new(volume);
    let vol = volume.clone();
    let track = update_track.clone();
    let (r_play, r_glyph, r_shuffle, r_repeat) = (
        play.downgrade(),
        glyph.downgrade(),
        shuffle.downgrade(),
        repeat.downgrade(),
    );
    let vol_remote = volume.clone();
    a.listen_for(&holder, move |change| {
        if let Change::Remote = change {
            track();
            if let (Some(p), Some(g)) = (r_play.upgrade(), r_glyph.upgrade()) {
                transport::update_play(&p, &g);
            }
            if let (Some(s), Some(r)) = (r_shuffle.upgrade(), r_repeat.upgrade()) {
                transport::update_toggles(&s, &r);
            }
            vol_remote.update();
        }
    });
    a.listen_for(&holder, move |change| match change {
        Change::NowPlaying => update_track(),
        Change::Playback | Change::Muted => {
            if let (Some(p), Some(g)) = (w_play.upgrade(), w_glyph.upgrade()) {
                transport::update_play(&p, &g);
            }
            vol.update();
        }
        Change::Queue => {
            if let (Some(s), Some(r)) = (w_shuffle.upgrade(), w_repeat.upgrade()) {
                transport::update_toggles(&s, &r);
            }
        }
        _ => {}
    });
    crate::ui::pages::keep_alive(&holder, volume);
    crate::ui::pages::keep_alive(&holder, devices);
    crate::ui::pages::keep_alive(&holder, quality);
    crate::ui::pages::keep_alive(&holder, lyrics_bar);
    a.scheduler.add(
        &seek,
        |bar, pos, running| bar.set_position(pos, app().duration_us(), running),
        |bar, pos| bar.next_change(pos),
    );
    PlayerBar {
        root: holder.upcast(),
        art,
    }
}

/// Has a player show what plays with `show`: another song's cover and words come
/// from the side it is on (the capsule's too).
pub fn change_song(shown: &RefCell<String>, cover: &MotionBin, words: &MotionBin, show: &dyn Fn()) {
    let a = app();
    let song = a.song_shown();
    let before = shown.replace(song.clone());
    if before == song {
        show();
        return;
    }
    let (m, side) = (crate::ui::style::movement(), a.song_side.get());
    words.switch(&before, &song, motion::song_names(m, side), || {
        cover.switch(&before, &song, motion::song_in_bar(m, side), show);
    });
}
