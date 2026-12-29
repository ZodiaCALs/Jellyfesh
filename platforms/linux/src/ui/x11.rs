//! What X11 lets an app do with its windows and Wayland does not: know where
//! they are, put them somewhere, keep them above the others and out of the
//! window list, and cut them to an outline where nothing composites the
//! screen. Desktop Lyrics and the mini player ask here; on Wayland every
//! answer is no.
//!
//! Places are in GTK's pixels; X11's are the screen's own, `scale` times as
//! many.

use std::cell::RefCell;

use gdk4_x11::{X11Monitor, X11Surface};
use gtk::{cairo, gdk, prelude::*};
use jf_core::{WindowRect, WindowScreen};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    ClientMessageEvent, ClipOrdering, ConfigureWindowAux, ConnectionExt, EventMask, KeyButMask, Rectangle,
    Window,
};
use x11rb::rust_connection::RustConnection;

type Error = Box<dyn std::error::Error>;

thread_local! {
    /// The connection to the display GTK uses, once something was asked.
    static CONNECTION: RefCell<Option<(String, RustConnection, usize)>> = const { RefCell::new(None) };
}

/// Runs `ask` with a connection to the window's display and the root window;
/// `None` when the window is not on X11 or the server says no.
fn ask<T>(
    window: &impl IsA<gtk::Widget>,
    what: &str,
    ask: impl FnOnce(&RustConnection, Window, &X11Surface) -> Result<T, Error>,
) -> Option<T> {
    let surface = window
        .as_ref()
        .native()
        .and_then(|n| n.surface())
        .and_downcast::<X11Surface>()?;
    let display = window.as_ref().display().name().to_string();
    CONNECTION.with(|held| {
        let mut held = held.borrow_mut();
        if held.as_ref().is_none_or(|(name, ..)| *name != display) {
            match x11rb::connect(Some(&display)) {
                Ok((connection, screen)) => *held = Some((display, connection, screen)),
                Err(e) => {
                    tracing::warn!("cannot ask the X server: {e}");
                    return None;
                }
            }
        }
        let (_, connection, screen) = held.as_ref()?;
        let root = connection.setup().roots.get(*screen)?.root;
        match ask(connection, root, &surface) {
            Ok(answer) => Some(answer),
            Err(e) => {
                tracing::warn!("{what}: {e}");
                None
            }
        }
    })
}

/// Whether the app can place this window.
pub fn places_windows(widget: &impl IsA<gtk::Widget>) -> bool {
    widget.as_ref().display().is::<gdk4_x11::X11Display>()
}

/// Where the window is on the screen.
pub fn place(window: &impl IsA<gtk::Widget>) -> Option<WindowRect> {
    ask(window, "cannot tell where a window is", |x, root, surface| {
        let at = x
            .translate_coordinates(surface.xid() as u32, root, 0, 0)?
            .reply()?;
        let scale = surface.scale_factor().max(1) as f32;
        Ok(WindowRect::new(
            f32::from(at.dst_x) / scale,
            f32::from(at.dst_y) / scale,
            surface.width() as f32,
            surface.height() as f32,
        ))
    })
}

/// Puts the window at `rect`, with its size when `sized`; false on Wayland.
pub fn put(window: &impl IsA<gtk::Widget>, rect: &WindowRect, sized: bool) -> bool {
    ask(window, "cannot place a window", |x, _, surface| {
        let scale = surface.scale_factor().max(1) as f32;
        let px = |v: f32| (v * scale).round() as i32;
        let mut to = ConfigureWindowAux::new().x(px(rect.x)).y(px(rect.y));
        if sized {
            to = to
                .width(px(rect.width).max(1) as u32)
                .height(px(rect.height).max(1) as u32);
        }
        x.configure_window(surface.xid() as u32, &to)?;
        x.flush()?;
        Ok(())
    })
    .is_some()
}

/// Where the pointer is on the screen, and whether its first button is down.
pub fn pointer(window: &impl IsA<gtk::Widget>) -> Option<(f32, f32, bool)> {
    ask(window, "cannot tell where the pointer is", |x, root, surface| {
        let at = x.query_pointer(root)?.reply()?;
        let scale = surface.scale_factor().max(1) as f32;
        Ok((
            f32::from(at.root_x) / scale,
            f32::from(at.root_y) / scale,
            at.mask.contains(KeyButMask::BUTTON1),
        ))
    })
}

/// The displays, and the part of each that windows may use.
pub fn screens(widget: &impl IsA<gtk::Widget>) -> Vec<WindowScreen> {
    let rect =
        |r: gdk::Rectangle| WindowRect::new(r.x() as f32, r.y() as f32, r.width() as f32, r.height() as f32);
    let monitors = widget.as_ref().display().monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i).and_downcast::<gdk::Monitor>())
        .map(|monitor| {
            let bounds = rect(monitor.geometry());
            let work = monitor
                .downcast_ref::<X11Monitor>()
                .map_or(bounds, |m| rect(m.workarea()));
            WindowScreen { bounds, work }
        })
        .collect()
}

/// Asks the window manager to keep the window above the others, or to stop
/// (`_NET_WM_STATE_ABOVE`, EWMH). False where no window can place itself so
/// (Wayland), so the mini player can offer the desktop's menu.
pub fn keep_above(window: &impl IsA<gtk::Widget>, above: bool) -> bool {
    let on_x11 = places_windows(window);
    ask(
        window,
        "a window cannot stay above other windows",
        |x, root, surface| {
            let state = x.intern_atom(false, b"_NET_WM_STATE")?.reply()?.atom;
            let property = x.intern_atom(false, b"_NET_WM_STATE_ABOVE")?.reply()?.atom;
            // _NET_WM_STATE_ADD or _REMOVE, the property, none, a normal
            // application.
            let action = u32::from(above);
            let message =
                ClientMessageEvent::new(32, surface.xid() as u32, state, [action, property, 0, 1, 0]);
            x.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )?;
            x.flush()?;
            Ok(())
        },
    );
    on_x11
}

/// Keeps the window out of the taskbar and the window switcher.
pub fn leave_out_of_lists(window: &impl IsA<gtk::Native>) {
    if let Some(surface) = window.surface().and_downcast::<X11Surface>() {
        surface.set_skip_taskbar_hint(true);
        surface.set_skip_pager_hint(true);
    }
}

/// Lets the window show without the window manager giving it the keyboard
/// (`_NET_WM_USER_TIME` 0, EWMH). Asked before it shows.
pub fn map_without_focus(window: &impl IsA<gtk::Native>) {
    if let Some(surface) = window.surface().and_downcast::<X11Surface>() {
        surface.set_user_time(0);
    }
}

/// Gives the window the outline whose rows are `inset(row)` px from its
/// sides: what is beyond takes no clicks and, where nothing composites the
/// screen, is no part of the window, which would be black there.
pub fn cut(window: &gtk::Window, width: i32, height: i32, inset: impl Fn(i32) -> i32) {
    // One rectangle for every run of rows as wide as each other.
    let mut rows: Vec<cairo::RectangleInt> = Vec::new();
    for y in 0..height {
        let x = inset(y).clamp(0, width / 2);
        match rows.last_mut() {
            Some(last) if last.x() == x => last.set_height(last.height() + 1),
            _ => rows.push(cairo::RectangleInt::new(x, y, width - 2 * x, 1)),
        }
    }
    let Some(surface) = window.surface() else { return };
    surface.set_input_region(Some(&cairo::Region::create_rectangles(&rows)));
    let composited = WidgetExt::display(window).is_composited();
    ask(window, "cannot cut a window to its outline", |x, _, surface| {
        let xid = surface.xid() as u32;
        if composited {
            x.shape_mask(SO::SET, SK::BOUNDING, xid, 0, 0, x11rb::NONE)?;
        } else {
            let scale = surface.scale_factor().max(1);
            let rows: Vec<Rectangle> = rows
                .iter()
                .map(|r| Rectangle {
                    x: (r.x() * scale) as i16,
                    y: (r.y() * scale) as i16,
                    width: (r.width() * scale) as u16,
                    height: (r.height() * scale) as u16,
                })
                .collect();
            x.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED, xid, 0, 0, &rows)?;
        }
        x.flush()?;
        Ok(())
    });
}
