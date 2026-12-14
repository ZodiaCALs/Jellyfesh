# ADR-0039: Customize looks: the interface font, glass styles and the Fluid backdrop

* Status: **Accepted**
* Date: 2026-12-15
* Amends: ADR-0020 (Customize's Typeface, the Look slice), ADR-0029 §6 (the
  Now Playing Backdrop), ADR-0007 and ADR-0013 (glass), the plugin API
  (settings schema profile 1.6)

## Context

For v0.1.1 the owner asked for "UI fonts customization", "more blur effects
presets" and "fluid background options". All three are part of Customize, so
they need Jellyfesh Pro (ADR-0021, ADR-0032): with Pro off they behave like
the other Customize options (the Pro sheet opens), and Pro Preview builds
unlock them as they unlock every Pro feature.

The rules the brief set, which this ADR keeps: no bundled fonts (ADR-0020);
the new blur presets are built from the existing design tokens and mapped
onto each platform's own materials; the fluid backdrop is drawn from the
artwork's colours, is still under Reduce Motion, pauses while it cannot be
seen, and animates on the GPU or the compositor, with no per-frame work in the
app where the platform allows it.

## Decisions

### 1. Pro, and who decides

The core resolves all three into the **Look** slice, like the rest of
Customize:

* `font_family`: the family Customize's Typeface names (§2), read from the
  appearance plugin's settings while its look applies (Pro active), else
  none;
* `glass_style` and `glass_recipe`: `Settings.glass_style` while Pro is
  active, else Standard (§3);
* `backdrop` and `fluid`: `Settings.now_playing_background`, with Fluid read
  as Artwork while Pro is off; with Fluid, `fluid` is how its glows move (§4).

The apps draw what the Look slice says. Choosing a glass style other than
Standard, or Fluid, without Pro opens the Pro sheet and the choice in use
stays; both carry the Pro badge while Pro is off. The settings themselves are
kept as chosen (a lapsed code keeps them, and they come back with Pro).

### 2. The interface font

**Customize 0.0.8's Typeface is a font setting.** Settings schema profile
1.6 adds `"format": "font"` to strings: the value is one of the property's
`oneOf` presets (Customize: System, Rounded, Serif, Monospaced) or the family
name of an installed font, at most 128 characters
(`jf_plugin_model::MAX_FONT_NAME`). A plugin declares `api_version = "1.6"`
to use it. **Plugin API 1.6 is the schema profile only**: the WIT package
stays 1.5.0, because a WIT record or enum cannot grow without breaking every
1.5 plugin, and the family needs no new call: the host reads it from the
plugin's settings (`SettingsSchema::font_family`) into
`LookSnapshot.font_family`, and the plugin's look keeps `typeface` at the
preset (System for a family).

**Where the families come from**, and how a missing one falls back:

| App | Installed families | The picker | A missing family |
|---|---|---|---|
| macOS | CoreText (`CTFontManagerCopyAvailableFontFamilyNames`) | a popover with a search field: the presets, then "Fonts on This Device" | the face is matched with the family mandatory and the nearest weight (`CTFontDescriptorCreateMatchingFontDescriptor`); none found draws the system font in the typeface's design |
| Windows | DirectWrite's system font collection, each family by its English name (source-generated COM) | a searchable box (AutoSuggestBox): the presets, then the families | the family goes first in the XAML font list, the typeface's faces after it, so XAML falls back per glyph |
| Android | the system's font files (`SystemFonts.getAvailableFonts`, Android 10+; `/system/fonts` before), each file's OpenType `name` table read once for its family (collections left out: Compose loads only a file's first face) | a searchable list in the plugin form | the system font |
| Linux | Pango's font map (`list_families`) | a searchable list dialog | the CSS font list ends with the system's font |
| Web | the presets, 20 common font stacks (each named after its first family), and, where the browser has the Local Font Access API (Chrome and Edge on a computer, after the person allows it), `queryLocalFonts()` | a searchable list with **Show Fonts on This Device…** | every stack ends with the tokens' system stack; a canvas measure says "{font} isn't on this device, so Jellyfesh uses the system font." |

**Lyrics follow the interface font.** Customize has no lyrics typeface (it
sets the lyrics' weight and highlight; its glow went with ADR-0038), so Now
Playing's lyrics and the
lyrics bar draw in the interface font, as they already drew in the
typeface's face. A separate lyrics font would be a later decision.

### 3. Glass styles

Settings › Appearance › Transparency › **Glass Style**: Standard (the
default, Misty's grades as they are), **Clear**, **Frosted**, **Smoked**,
**Milky** and **Deep**. Each is a recipe over Misty's three grades, from new
tokens (`glass-styles.*`), which `jf_palette::glass_recipe` returns and the
Look slice carries:

| Style | Tint alpha × | Blur × | Saturation | Tint | Thickness |
|---|---|---|---|---|---|
| Standard | 1 | 1 | 1.75 (`glass.glass-sat`) | the grade's | 0 |
| Clear | 0.55 | 0.5 | 1.5 | the grade's | −1 |
| Frosted | 1.15 | 1.6 | 1.2 | the grade's | +1 |
| Smoked | 1.1 | 1.15 | 0.8 | `glass-styles.smoke` | 0 |
| Milky | 1.45 | 1.25 | 1.1 | `glass-styles.milk` | +2 |
| Deep | 0.95 | 1.8 | 2.3 | `glass-styles.deep` | +1 |

The three tints are theme colours resolved at the hue in each appearance
(smoke: L 0.66, C 0.008 light, L 0.13, C 0.012 dark; milk: L 0.985 / 0.34;
deep: L 0.965, C 0.035 / L 0.25, C 0.065): only their colour is used, the
alpha stays the grade's, scaled. Smoked's light tint stays light enough that
ink-90 keeps 4.5:1 over it on any backdrop (a `jf-palette` test). The style
applies first; the Transparency setting and Customize's Glass still scale
the result, and Reduce Motion and Transparency, the system's reduced
transparency and a Transparency of 0 % still make glass solid Cloud.

**How each app draws a recipe:**

* **Web:** exactly: each grade's tint colour and alpha, `blur()` × the
  recipe's blur and `saturate()` the recipe's saturation.
* **Linux:** the same where live glass runs (GTK 4.22+, `backdrop-filter`):
  tint and alpha in the run-time theme, the blur tokens × the blur and
  `glass-sat` the saturation; without live glass, the tints alone.
* **Android:** tint and alpha, and the blur radius × the blur; the blur has
  no saturation step, so the styles differ by tint and blur.
* **macOS:** system materials have their own blur and saturation, so the
  recipe's thickness moves each grade's material thicker or thinner (with the
  Transparency setting's step) and the tint takes the style's colour and
  alpha; Liquid Glass (macOS 26) takes the clear variant for Clear and the
  style's tint for Smoked, Milky and Deep.
* **Windows:** in-app acrylic has a fixed blur and saturation: the tint
  colour and opacity take the recipe (the luminosity opacity too).

### 4. The Fluid backdrop

**Now Playing Backdrop** gains **Fluid**: Artwork, Blurred Cover, Misty,
Fluid. The artwork's first colour fills the window and four soft glows in its
other colours drift over it. **Fluid Motion** (shown while Fluid is chosen):
**Calm**, **Flowing** (the default) or **Lively**, tokens
`fluid-backdrop.*`:

| Motion | One round of a glow's path | Travel (share of the longer side) |
|---|---|---|
| Calm | 56 s | 0.06 |
| Flowing | 28 s | 0.11 |
| Lively | 13 s | 0.16 |

**The colours** (`jf_palette::fluid_palette`, in the media job beside the
theme): the artwork's pixels in six k-means clusters (the same clusters the
hue comes from), the most distinct four by OKLab distance (neighbours in hue
fill in when the cover has fewer; a grey cover takes the hue at chroma 0.03),
put into the backdrop's lightness bands (light 0.86–0.95, dark 0.16–0.34),
chroma × 1.2 capped at 0.09 light and 0.13 dark, kept in gamut, and pushed
away from the ink until ink-90 reads 4.5:1 over each colour and over every
mixture of two. Without artwork they are the field's sky and aurora at the
hue. They come in the Theme slice (`fluid_light`, `fluid_dark`, 0xRRGGBBAA)
and crossfade between songs like the theme.

**The motion** (`jf_palette::fluid_spec`, in the Look slice): glow *i* rests
at (x, y) with a radius (a share of the longer side), and at t ms moves by
`dx = travel_x · cos(2π·t/P + φx)`, `dy = travel_y · sin(4π·t/P + φy)`
(`travel_y` is ¾ of `travel_x`) and scales by `1 + 0.06 · sin(2π·t/P + φy)`.
The four glows rest at (0.20, 0.22), (0.84, 0.28), (0.26, 0.86) and
(0.70, 0.66) with radii 0.62, 0.56, 0.58 and 0.44, their periods × 1, 1.23,
0.87 and 1.11 of the motion's, so they never line up. Each gradient's stops
(1, 0.78 at 35 %, 0.26 at 70 %, 0 at the edge) are soft enough that nothing
is blurred. `path` samples the curve at eight times, for apps that use
keyframes, and the tests of every app check their animation against it.

**Still and paused.** Under the system's Reduce Motion or the app's Reduce
Motion and Transparency the glows rest where they are placed. While Now
Playing cannot be seen (closed, the window minimised or hidden, the app in
the background, the tab hidden) the animations stop and start again when it
can.

**Now Playing only.** Fluid is a Now Playing backdrop, not a field for every
screen: the library's live glass (the sidebar, the player bar) would have to
re-render its blur on every frame of a moving background, which costs
battery on every platform and breaks the glass budget; Android's
capture-based blur cannot follow a moving source at all; and the library's
text sits over the field, where moving colours would make contrast vary
under it. On Now Playing the dock is the one live blur layer.

### 5. What it costs

| App | What moves the glows | Per frame in the app |
|---|---|---|
| Web | three CSS animations per glow (`translate` across, `translate` up and down, `scale`) that reverse with sine easing; negative delays set the phases | nothing: each gradient is painted once on its layer and the compositor moves the layers |
| macOS | three Core Animation animations per glow on nested layers, the same way, at most 30 fps (`preferredFrameRateRange`) | nothing: the render server runs them |
| Windows | expression animations of the formula over a linear clock per glow (a composition property set) | nothing: the compositor evaluates them |
| Android | an infinite transition per glow (a 0–1 clock), read in `graphicsLayer { }` | the clock's tick and a layer property change: no recomposition, no redraw of the gradients |
| Linux | the widget's frame clock, at most every 33 ms | four GSK gradient nodes and a colour, which the GL or Vulkan renderer paints |

The GPU composites four large translucent layers or gradients over one
colour: at 1920 × 1080 the largest glow is about 2,400 px across, so the
layers cover the window a few times over. That is the same order as the
blurred backdrops the apps already draw, and far cheaper than a live blur of
a moving picture. The core's part is per song, not per frame: four of the six
clusters the hue already needed, and a few contrast steps.

### 6. Allowed differences

* **Windows:** acrylic keeps the system's blur and saturation, so the glass
  styles differ by tint and opacity; Fluid runs at the display's rate in the
  compositor (no frame-rate cap there).
* **macOS:** the glass styles' blur and saturation are the system materials'
  own, stepped by thickness.
* **Android:** no saturation step in the glass styles; Fluid's clocks tick on
  the main thread (no recomposition).
* **Linux:** Fluid redraws from the frame clock, at most about 30 times a
  second; the glass styles' blur and saturation need live glass (GTK 4.22+).
* **Web:** fonts installed on the device only where the browser has the
  Local Font Access API; elsewhere the presets and the common stacks.

### 7. Facts checked

* **Local Font Access** (2026-12-14, from search results, as
  developer.chrome.com and MDN were not reachable from the build container):
  `window.queryLocalFonts()` returns `FontData` with `family`, `fullName`,
  `postscriptName` and `style`; Chrome and Edge 103 and later on desktop;
  not in Firefox or Safari; it asks the person first (permission and
  Permissions-Policy feature `local-fonts`) and needs a user gesture; feature
  detection is `'queryLocalFonts' in window`.
* **Apple** (developer.apple.com, 2026-12-15): `CAAnimation`'s
  `preferredFrameRateRange` and `CAFrameRateRange(minimum:maximum:preferred:)`
  from macOS 12; `CTFontDescriptorCreateMatchingFontDescriptor` matches the
  mandatory attributes identically and returns nil when nothing matches;
  SwiftUI's `Glass.clear` and `Glass.tint(_:)` from macOS 26.
* **Windows composition** (2026-12-15, from search results, as
  learn.microsoft.com was not reachable): the expression language has `Sin`,
  `Cos` and `Vector3`, reference parameters read a property set's values,
  and scalar parameters are copied when the animation starts.
