//! Stylesheets and the run-time theme.
//!
//! * The static stylesheets are generated at build time from the design
//!   tokens (`build.rs`); control style D lives in its own sheet so another
//!   control style can replace it.
//! * Theme colours come from the core's theme slice (Misty at the artwork
//!   hue, or a fixed hue from Appearance), in the light or dark variant that
//!   `AdwStyleManager` reports, with the glass grades' alpha set for the
//!   Transparency setting (`Theme::with_transparency`), and are installed as
//!   GTK named colours. A hue change crossfades on `dur-4` with the Fluid
//!   curve.
//! * Live glass (`backdrop-filter`) needs GTK 4.22; older GTK, high contrast
//!   and reduced effects get solid Cloud surfaces (ADR-0006, Misty MAT-08),
//!   and "Reduce motion and transparency" makes every glass grade opaque.
//! * What the stylesheets move (a button held down, a cover pointed at, what the
//!   toolkit opens) is in a sheet of its own over the others, made by
//!   `logic::motion` for the level that Settings › Appearance › Animations and the
//!   system come to ([`movement`]).
//! * Menus and popovers open on the Panel Material (docs/ui.md, v0.0.10;
//!   the core's `Settings::panel_material`): solid Cloud, or Frosted, a
//!   90 % Cloud fill over Veil's blur, so only with live glass (Solid stays
//!   where the glass has no live blur). The window carries `frosted-panels`
//!   while it is in use.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use jf_core::AppearancePref;

use jf_core::PanelMaterial;

use crate::logic::appearance::{glass_transparency, panel_material_in_use, panel_named, panels_solid_only};
use crate::logic::easing::CubicBezier;
use crate::logic::motion::{self, Movement, Step};
use crate::logic::theme::{self, Colors, Glass};
use crate::ui::state::{App, try_app};

const STYLE_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/css/style.css"));
const CONTROLS_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/css/controls-d.css"));
const GLASS_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/css/glass-live.css"));
/// The templates and tokens the build expanded, expanded again with a
/// customized look (`logic::look::stylesheet`).
const STYLE_TEMPLATE: &str = include_str!("../../data/css/style.css");
const CONTROLS_TEMPLATE: &str = include_str!("../../data/css/controls-d.css");
const GLASS_TEMPLATE: &str = include_str!("../../data/css/glass-live.css");
const TOKENS_JSON: &str = include_str!("../../../../design/tokens.json");

/// Misty's Fluid curve, for animations driven in code (CSS transitions use
/// the token curves directly).
pub const FLUID: CubicBezier = motion::FLUID;

/// Colour crossfade steps: the theme stylesheet is rebuilt this many times
/// during a hue change, not every frame.
const CROSSFADE_STEPS: f64 = 12.0;

pub struct Style {
    /// style.css and controls-d.css: the build's, or expanded with the look.
    sheets: Vec<(gtk::CssProvider, &'static str, &'static str)>,
    /// The text they give no size, at the look's (`logic::look::text_css`).
    texts: gtk::CssProvider,
    /// The look the sheets were last made for.
    look_key: RefCell<String>,
    /// The lyrics' own font, weight and colour (`logic::look::lyrics_css`).
    lyrics: gtk::CssProvider,
    lyrics_css: RefCell<String>,
    tokens: RefCell<Option<serde_json::Value>>,
    theme: gtk::CssProvider,
    /// What the stylesheets move, over all the others, and the level it is for.
    movement: gtk::CssProvider,
    moves_as: Cell<Option<Movement>>,
    system: System,
    glass: gtk::CssProvider,
    glass_on: Cell<bool>,
    /// Where short messages stand, which the player on screen says.
    messages: gtk::CssProvider,
    messages_bottom: Cell<i32>,
    /// The renderer in use would draw tinted shadows as glows.
    black_shadows: Cell<bool>,
    shown: RefCell<Colors>,
    from: RefCell<Colors>,
    target: RefCell<Colors>,
    step: Cell<i32>,
    animation: RefCell<Option<adw::TimedAnimation>>,
}

/// What the system says about movement, and what the app says to GTK, which moves
/// some things by itself.
#[derive(Debug, Default)]
struct System {
    /// Its animations are off.
    none: Cell<bool>,
    /// It asks for less movement.
    less: Cell<bool>,
    /// The app keeps GTK's own animations off, since nothing is to move.
    kept_off: Cell<bool>,
    /// The app is changing GTK's setting itself.
    changing: Cell<bool>,
    /// GTK's own animations are off for a moment ([`at_once_for_now`]).
    for_now: Cell<bool>,
}

impl std::fmt::Debug for Style {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Style").finish_non_exhaustive()
    }
}

thread_local! {
    static STYLE: RefCell<Option<Rc<Style>>> = const { RefCell::new(None) };
}

/// The Panel Material chosen in Settings › Appearance › Transparency.
pub fn panel_material() -> PanelMaterial {
    try_app().map_or(PanelMaterial::Solid, |a| a.settings.borrow().panel_material)
}

/// Chooses the Panel Material (the core keeps it; it applies when the
/// settings come back).
pub fn set_panel_material(material: PanelMaterial) {
    if let Some(a) = try_app() {
        a.update_settings(|s| s.panel_material = material);
    }
}

/// Moves the Panel Material this device kept before the core's settings
/// had it (`<data dir>/panel-material`) into the core, once.
pub fn move_kept_panel_material() {
    let Some(file) = jf_core::paths::default_data_dir().map(|d| d.join("panel-material")) else {
        return;
    };
    let Ok(kept) = std::fs::read_to_string(&file) else {
        return;
    };
    if panel_named(&kept) == PanelMaterial::Frosted {
        set_panel_material(PanelMaterial::Frosted);
    }
    if let Err(e) = std::fs::remove_file(&file) {
        tracing::warn!("cannot remove the kept panel material: {e}");
    }
}

/// Whether menus and popovers stay solid now, whatever is chosen: Frosted
/// needs the glass's live blur (GTK 4.22).
pub fn panels_solid() -> bool {
    let high_contrast = adw::StyleManager::default().is_high_contrast();
    panels_solid_only(
        reduce_effects(),
        high_contrast,
        gdk::Display::default().is_some_and(|d| d.is_composited()),
        glass_mode() == Glass::Live,
    )
}

/// The glass the GTK version and the accessibility settings allow.
fn glass_mode() -> Glass {
    theme::glass(
        gtk::minor_version(),
        adw::StyleManager::default().is_high_contrast(),
        reduce_effects(),
        !style().system.none.get(),
    )
}

/// Frosts the menus and popovers of the main window while Frosted is in use.
pub fn apply_panels() {
    let Some(window) = try_app().and_then(|a| a.window.borrow().upgrade()) else {
        return;
    };
    // Without compositing a popover's shadow would draw black around it.
    if gdk::Display::default().is_some_and(|d| d.is_composited()) {
        window.remove_css_class("no-compositing");
    } else {
        window.add_css_class("no-compositing");
    }
    if panel_material_in_use(panel_material(), panels_solid()) == PanelMaterial::Frosted {
        window.add_css_class("frosted-panels");
    } else {
        window.remove_css_class("frosted-panels");
    }
}

pub fn style() -> Rc<Style> {
    STYLE
        .with(|s| s.borrow().clone())
        .expect("styles are loaded at startup")
}

/// Loads the stylesheets for the default display.
pub fn load() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
    let texts = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&display, &texts, priority - 1);
    let mut sheets = Vec::new();
    for (name, css, template) in [
        ("style.css", STYLE_CSS, STYLE_TEMPLATE),
        ("controls-d.css", CONTROLS_CSS, CONTROLS_TEMPLATE),
    ] {
        let provider = gtk::CssProvider::new();
        provider.connect_parsing_error(move |_, section, error| {
            tracing::warn!("{name}: {} at {}", error, section.to_str());
        });
        provider.load_from_string(css);
        gtk::style_context_add_provider_for_display(&display, &provider, priority);
        sheets.push((provider, css, template));
    }
    let theme_provider = gtk::CssProvider::new();
    // The theme's colours must win over libadwaita's own definitions.
    gtk::style_context_add_provider_for_display(&display, &theme_provider, priority + 1);
    let glass = gtk::CssProvider::new();
    glass.connect_parsing_error(|_, section, error| {
        tracing::warn!("glass-live.css: {} at {}", error, section.to_str());
    });
    let messages = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&display, &messages, priority);
    let movement = gtk::CssProvider::new();
    movement.connect_parsing_error(|_, section, error| {
        tracing::warn!("the movement sheet: {} at {}", error, section.to_str());
    });
    gtk::style_context_add_provider_for_display(&display, &movement, priority + 2);
    let lyrics = gtk::CssProvider::new();
    lyrics.connect_parsing_error(|_, section, error| {
        tracing::warn!("the lyrics' sheet: {} at {}", error, section.to_str());
    });
    gtk::style_context_add_provider_for_display(&display, &lyrics, priority + 1);
    let s = Rc::new(Style {
        sheets,
        texts,
        look_key: RefCell::new(String::new()),
        lyrics,
        lyrics_css: RefCell::new(String::new()),
        tokens: RefCell::new(None),
        theme: theme_provider,
        movement,
        moves_as: Cell::new(None),
        system: System::default(),
        glass,
        glass_on: Cell::new(false),
        messages,
        messages_bottom: Cell::new(0),
        black_shadows: Cell::new(false),
        shown: RefCell::new(Colors::new()),
        from: RefCell::new(Colors::new()),
        target: RefCell::new(Colors::new()),
        step: Cell::new(-1),
        animation: RefCell::new(None),
    });
    STYLE.with(|st| *st.borrow_mut() = Some(s.clone()));
    // The first frame uses the fallback hue until a theme arrives.
    s.set_colors(fallback_theme(false).colors, false);

    let manager = adw::StyleManager::default();
    manager.connect_dark_notify(|_| {
        crossfade();
        apply_theme(false);
    });
    manager.connect_high_contrast_notify(|_| {
        apply_glass();
        apply_theme(false);
    });
    if let Some(settings) = gtk::Settings::default() {
        for what in [ANIMATIONS, REDUCED] {
            if settings.find_property(what).is_some() {
                settings.connect_notify_local(Some(what), |_, _| {
                    if !style().system.changing.get() {
                        ask_the_system();
                    }
                });
            }
        }
        know_text_size(&settings);
    }
    ask_the_system();
}

/// GTK's settings: whether anything is to move, and from GTK 4.22 whether the
/// person asks for less movement.
const ANIMATIONS: &str = "gtk-enable-animations";
const REDUCED: &str = "gtk-interface-reduced-motion";

/// Reads again what the system says about movement. GTK does not tell of a change
/// while the app has set the same property, so the window asks too as it is
/// turned to (`ui::window`).
pub fn ask_the_system() {
    let (Some(settings), style) = (gtk::Settings::default(), style()) else {
        return;
    };
    let system = &style.system;
    if !system.for_now.get() {
        system.changing.set(true);
        if system.kept_off.get() {
            settings.reset_property(ANIMATIONS);
        }
        system.none.set(!settings.is_gtk_enable_animations());
        if system.kept_off.get() {
            settings.set_gtk_enable_animations(false);
        }
        system.changing.set(false);
    }
    let less = settings.find_property(REDUCED).is_some_and(|_| {
        let value = settings.property_value(REDUCED);
        glib::EnumValue::from_value(&value).is_some_and(|(_, value)| value.nick() == "reduce")
    });
    system.less.set(less);
    let before = style.moves_as.get();
    apply_movement();
    apply_glass();
    // What moves by itself, and Settings, hear of it as of the app's own setting.
    if before.is_some()
        && before != style.moves_as.get()
        && let Some(app) = try_app()
    {
        app.announce(&crate::ui::state::Change::Settings);
    }
}

/// Goes by what may move now: the movement sheet, and whether GTK may move what it
/// moves by itself.
pub fn apply_movement() {
    let (Some(settings), style) = (gtk::Settings::default(), style()) else {
        return;
    };
    let m = movement();
    let off = m == Movement::None && !style.system.none.get();
    if style.system.kept_off.replace(off) != off && !style.system.for_now.get() {
        style.system.changing.set(true);
        if off {
            settings.set_gtk_enable_animations(false);
        } else {
            settings.reset_property(ANIMATIONS);
        }
        style.system.changing.set(false);
    }
    if style.moves_as.replace(Some(m)) != Some(m) {
        let slow = crate::ui::widgets::motion::slow();
        style.movement.load_from_string(&motion::css(m, slow));
    }
}

/// Runs `open` with the toolkit's own animations off: what it opens is there at
/// once, and moves as the app says (`ui::popups`).
pub fn at_once(open: impl FnOnce()) {
    let Some(settings) = gtk::Settings::default().filter(|s| s.is_gtk_enable_animations()) else {
        open();
        return;
    };
    let system = &style().system;
    system.changing.set(true);
    settings.set_gtk_enable_animations(false);
    open();
    settings.reset_property(ANIMATIONS);
    system.changing.set(false);
}

/// The same for what the toolkit closes once this turn of the main loop goes on.
pub fn at_once_for_now() {
    let Some(settings) = gtk::Settings::default().filter(|s| s.is_gtk_enable_animations()) else {
        return;
    };
    let style = style();
    style.system.changing.set(true);
    settings.set_gtk_enable_animations(false);
    style.system.changing.set(false);
    style.system.for_now.set(true);
    // Before the next frame.
    glib::idle_add_local_full(glib::Priority::HIGH, move || {
        let system = &style.system;
        system.for_now.set(false);
        if !system.kept_off.get() {
            system.changing.set(true);
            settings.reset_property(ANIMATIONS);
            system.changing.set(false);
        }
        glib::ControlFlow::Break
    });
}

/// On Wayland GTK takes the text size from the desktop's settings, and does
/// not know it on a desktop without them (a plain compositor, without GNOME's
/// schemas or a portal that has them). libadwaita counts columns and
/// breakpoints in it, so every column had no width there: it gets what the
/// text is drawn with then, 96 dots per inch.
fn know_text_size(settings: &gtk::Settings) {
    if settings.gtk_xft_dpi() <= 0 {
        settings.set_gtk_xft_dpi(96 * 1024);
    }
}

/// Has short messages (`layout::message_bottom`) stand this far above the
/// window's bottom edge.
pub fn place_messages(bottom: i32) {
    let s = style();
    if s.messages_bottom.replace(bottom) != bottom {
        s.messages
            .load_from_string(&format!("toast {{ margin-bottom: {bottom}px; }}"));
    }
}

/// Whether "Reduce motion and transparency" is on.
pub fn reduce_effects() -> bool {
    try_app().is_some_and(|a| a.settings.borrow().reduce_effects)
}

/// What may move now: Settings › Appearance › Animations, what the system says, and
/// "Reduce motion and transparency" (ADR-0056).
pub fn movement() -> Movement {
    let (animations, reduce) = try_app().map_or((jf_core::Animations::default(), false), |a| {
        let settings = a.settings.borrow();
        (settings.animations, settings.reduce_effects)
    });
    let system = &style().system;
    Movement::of(
        motion::level(animations),
        system.less.get(),
        system.none.get(),
        reduce,
    )
}

/// Whether the system asks for less movement, or for none, for Settings to say so.
pub fn system_asks_for_less() -> bool {
    let system = &style().system;
    system.less.get() || system.none.get()
}

/// The look's size for a corner of `radius` px, as the stylesheets have it.
pub fn corner(radius: f32) -> f32 {
    let scale = try_app().map_or(1.0, |a| crate::logic::look::corner_scale(&a.look.borrow()));
    (f64::from(radius) * scale) as f32
}

/// A shadow token's layers (`elevation.shadow-2`): the colour, and how far it
/// falls to the side and down, its blur and its spread.
pub fn shadow(path: &str) -> Vec<(gdk::RGBA, [f64; 4])> {
    let dark = adw::StyleManager::default().is_dark();
    crate::logic::theme::shadow(path, dark)
        .into_iter()
        .map(|(name, share, lengths)| {
            let colour = style().rgba(&name);
            (colour.with_alpha(colour.alpha() * share), lengths)
        })
        .collect()
}

/// Lets the window as it is now fade away over what it is about to be (another
/// appearance): one picture, where every colour of every widget would change step
/// by step.
fn crossfade() {
    let ms = motion::colours_ms(movement());
    let picture = try_app()
        .filter(|_| ms > 0)
        .and_then(|a| a.toasts.borrow().upgrade())
        .and_then(|content| crate::ui::widgets::motion::picture(&content));
    if let (Some(layer), Some(picture)) = (crate::ui::window::flight(), picture) {
        let fade = motion::Drive::Curve { ms, curve: FLUID };
        layer.close(picture, (0.0, 0.0), (0.5, 0.5), Step::fade(fade));
    }
}

/// The transparency glass is drawn with now.
fn transparency(app: &App) -> f32 {
    // The look's glass multiplies the setting, which still wins (ADR-0020).
    let setting = crate::logic::look::transparency(app.settings.borrow().transparency, &app.look.borrow());
    let high_contrast = adw::StyleManager::default().is_high_contrast();
    glass_transparency(setting, reduce_effects(), high_contrast)
}

fn fallback_theme(dark: bool) -> jf_core::Theme {
    let t = jf_core::theme::theme_for_artwork(None);
    if dark { t.dark } else { t.light }
}

/// The theme of an appearance as the core resolved it (the hue setting is
/// the core's), or the fallback theme before one arrives.
pub fn theme_for(app: &App, dark: bool) -> jf_core::Theme {
    match app.theme.borrow().as_ref() {
        Some(theme) => {
            if dark {
                theme.dark.clone()
            } else {
                theme.light.clone()
            }
        }
        None => fallback_theme(dark),
    }
}

/// An appearance's colours with the glass grades in the glass style and set
/// for the Transparency setting (also for previews of the other appearance
/// in Settings).
pub fn colors_for(app: &App, dark: bool) -> Colors {
    let colors = crate::logic::look::styled_theme(&theme_for(app, dark), &app.look.borrow())
        .with_transparency(transparency(app))
        .colors;
    if style().black_shadows.get() {
        theme::black_shadows(colors)
    } else {
        colors
    }
}

/// Goes by the renderer GTK chose for `window`, which has one now, for the
/// shadows' colours (`theme::shadows_glow`).
pub fn meet_renderer(window: &impl IsA<gtk::Native>) {
    let renderer = window.renderer().map(|r| r.type_().name()).unwrap_or_default();
    let gtk = (gtk::major_version(), gtk::minor_version(), gtk::micro_version());
    let black = theme::shadows_glow(gtk, renderer);
    if style().black_shadows.replace(black) != black {
        apply_theme(false);
    }
}

/// The font families Pango knows on this computer (fontconfig's), read once:
/// the font picker lists them and the look applies a family only while it
/// is one of them (ADR-0039).
pub fn installed_families() -> Vec<String> {
    thread_local! {
        static FAMILIES: std::cell::OnceCell<Vec<String>> = const { std::cell::OnceCell::new() };
    }
    FAMILIES.with(|f| {
        f.get_or_init(|| {
            let label = gtk::Label::new(None);
            label
                .pango_context()
                .list_families()
                .iter()
                .map(|family| family.name().to_string())
                .collect()
        })
        .clone()
    })
}

/// The colours for the current settings, theme slice and appearance.
pub fn wanted_colors(app: &App) -> Colors {
    colors_for(app, adw::StyleManager::default().is_dark())
}

/// Applies the appearance setting (light, dark or system).
pub fn apply_appearance() {
    let Some(app) = try_app() else { return };
    let scheme = match app.settings.borrow().appearance {
        AppearancePref::System => adw::ColorScheme::Default,
        AppearancePref::Light => adw::ColorScheme::ForceLight,
        AppearancePref::Dark => adw::ColorScheme::ForceDark,
    };
    adw::StyleManager::default().set_color_scheme(scheme);
}

/// Installs the theme colours, crossfading from the current ones when
/// `animate` and motion is allowed.
pub fn apply_theme(animate: bool) {
    let Some(app) = try_app() else { return };
    let colors = wanted_colors(&app);
    style().set_colors(colors, animate);
}

/// Turns live glass on or off for the GTK version and the accessibility
/// settings.
pub fn apply_glass() {
    apply_panels();
    let mode = glass_mode();
    let s = style();
    let on = mode == Glass::Live;
    if on == s.glass_on.get() {
        return;
    }
    let Some(display) = gdk::Display::default() else {
        return;
    };
    if on {
        s.glass.load_from_string(&s.sheet_for(GLASS_CSS, GLASS_TEMPLATE));
        gtk::style_context_add_provider_for_display(
            &display,
            &s.glass,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    } else {
        gtk::style_context_remove_provider_for_display(&display, &s.glass);
    }
    s.glass_on.set(on);
}

/// Applies the look's shapes, glass, aurora, type and density (ADR-0020): the
/// stylesheets are expanded again from their templates and the design tokens with
/// the look, or are the build's own while it is not customized. The glass's alpha
/// follows in the theme. The lyrics' own font, weight and colour are a small sheet
/// beside them (ADR-0059).
pub fn apply_look() {
    let Some(app) = try_app() else { return };
    let look = app.look.borrow().clone();
    let s = style();
    let lyrics = crate::logic::look::lyrics_css(&look, &installed_families());
    if s.lyrics_css.replace(lyrics.clone()) != lyrics {
        s.lyrics.load_from_string(&lyrics);
    }
    let key = format!(
        "{} {} {} {} {:?} {} {:?} {:?} {:?}",
        look.customized,
        look.corner_scale,
        look.glass,
        look.aurora,
        look.typeface,
        look.text_scale,
        look.density,
        look.font_family,
        look.glass_style
    );
    if *s.look_key.borrow() == key {
        return;
    }
    *s.look_key.borrow_mut() = key;
    s.texts.load_from_string(&crate::logic::look::text_css(&look));
    for (provider, built, template) in &s.sheets {
        provider.load_from_string(&s.sheet_for(built, template));
    }
    if s.glass_on.get() {
        s.glass.load_from_string(&s.sheet_for(GLASS_CSS, GLASS_TEMPLATE));
    }
}

/// The colour of sung lyrics: the lyrics' sung ink, the accent or the
/// person's colour, as the look says (ADR-0020).
pub fn lyrics_sung() -> gdk::RGBA {
    sung_with(|name| style().rgba(name))
}

/// The colour of sung lyrics in the dark appearance, whatever the shown
/// one: Desktop Lyrics draws light ink over the desktop.
pub fn lyrics_sung_on_dark() -> gdk::RGBA {
    let colors = try_app().map(|a| colors_for(&a, true)).unwrap_or_default();
    sung_with(|name| colors.get(name).copied().map_or(gdk::RGBA::WHITE, rgba_of))
}

fn sung_with(color: impl Fn(&str) -> gdk::RGBA) -> gdk::RGBA {
    use crate::logic::look::{self, Sung};
    let sung = try_app().map_or(Sung::Ink, |a| look::sung(&a.look.borrow()));
    match sung {
        Sung::Ink => color("ink.ink-90"),
        Sung::Accent => color("accent.accent-text"),
        Sung::Rgb(rgb) => gdk::RGBA::new(
            ((rgb >> 16) & 0xFF) as f32 / 255.0,
            ((rgb >> 8) & 0xFF) as f32 / 255.0,
            (rgb & 0xFF) as f32 / 255.0,
            1.0,
        ),
    }
}

fn rgba_of([r, g, b, a]: [u8; 4]) -> gdk::RGBA {
    gdk::RGBA::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        f32::from(a) / 255.0,
    )
}

impl Style {
    /// A stylesheet for the look: the build's own while it is not
    /// customized in Standard glass, else its template expanded with the
    /// look's tokens (ADR-0020, ADR-0039).
    fn sheet_for(&self, built: &'static str, template: &str) -> std::borrow::Cow<'static, str> {
        let look = try_app().map(|a| a.look.borrow().clone());
        let Some(look) = look.filter(|l| l.customized || l.glass_style != jf_core::GlassStyle::Standard)
        else {
            return std::borrow::Cow::Borrowed(built);
        };
        let mut tokens = self.tokens.borrow_mut();
        if tokens.is_none() {
            *tokens = serde_json::from_str(TOKENS_JSON).ok();
        }
        let Some(base) = tokens.as_ref() else {
            return std::borrow::Cow::Borrowed(built);
        };
        match crate::logic::look::stylesheet(template, base, &look, &installed_families()) {
            Ok(css) => std::borrow::Cow::Owned(css),
            Err(e) => {
                tracing::warn!("the look's stylesheet: {e}");
                std::borrow::Cow::Borrowed(built)
            }
        }
    }

    /// The colour shown now for a theme colour name (`ink.ink-90`).
    pub fn rgba(&self, name: &str) -> gdk::RGBA {
        rgba_of(self.shown.borrow().get(name).copied().unwrap_or([0, 0, 0, 255]))
    }

    fn set_colors(&self, colors: Colors, animate: bool) {
        if colors == *self.target.borrow() {
            return;
        }
        if let Some(a) = self.animation.borrow_mut().take() {
            a.skip();
        }
        let window = try_app().and_then(|a| a.window.borrow().upgrade());
        let fade_ms = motion::colours_ms(movement());
        let can_animate = animate && !self.shown.borrow().is_empty() && fade_ms > 0 && window.is_some();
        *self.target.borrow_mut() = colors.clone();
        if !can_animate {
            self.show(colors);
            return;
        }
        *self.from.borrow_mut() = self.shown.borrow().clone();
        self.step.set(-1);
        let Some(window) = window else { return };
        let target = adw::CallbackAnimationTarget::new(|t| {
            let s = style();
            let eased = FLUID.ease(t);
            let step = (eased * CROSSFADE_STEPS).floor() as i32;
            if step == s.step.get() && t < 1.0 {
                return;
            }
            s.step.set(step);
            let mixed = if t >= 1.0 {
                s.target.borrow().clone()
            } else {
                theme::mix_maps(&s.from.borrow(), &s.target.borrow(), eased)
            };
            s.show(mixed);
        });
        let anim = adw::TimedAnimation::new(&window, 0.0, 1.0, fade_ms, target);
        anim.set_easing(adw::Easing::Linear);
        anim.connect_done(|_| {
            let s = style();
            let target = s.target.borrow().clone();
            s.show(target);
        });
        anim.play();
        *self.animation.borrow_mut() = Some(anim);
    }

    fn show(&self, colors: Colors) {
        if colors == *self.shown.borrow() {
            return;
        }
        self.theme.load_from_string(&theme::theme_css(&colors));
        *self.shown.borrow_mut() = colors;
    }
}
