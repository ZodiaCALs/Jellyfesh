//! Theme colours and Now Playing backdrops from artwork.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jf_palette::image::DynamicImage;
use jf_palette::{Appearance, FluidPalette, HuePick, PaletteError, Theme};

use crate::CoreError;

/// Bumped whenever the bake changes, so stale cached backdrops are not reused.
const BACKDROP_VERSION: u32 = 1;
/// The same for the Blurred Cover (ADR-0029 §6).
const BLURRED_VERSION: u32 = 1;
/// The baked backdrops go, least recently used first, down to three quarters
/// of this when the folder grows past it. A light and dark pair takes about
/// 33 KB, so over a thousand covers stay baked.
const BACKDROP_CACHE_BYTES: u64 = 48 * 1024 * 1024;
/// New bakes between checks of the folder's size (the first bake in a run
/// checks too).
const TRIM_EVERY: u32 = 32;

/// Backdrops baked in this process, for [`TRIM_EVERY`].
static BAKED: AtomicU32 = AtomicU32::new(0);

/// Misty theme for one hue in both appearances, and the Fluid backdrop's
/// colours (ADR-0039).
#[derive(Debug, Clone, PartialEq)]
pub struct ArtworkTheme {
    pub pick: HuePick,
    pub light: Theme,
    pub dark: Theme,
    pub fluid: FluidPalette,
}

/// What a cover gives a theme: worked out from its pixels, the rest follows
/// from the hue.
#[derive(Debug, Clone, Copy)]
struct Colours {
    pick: HuePick,
    fluid: FluidPalette,
}

impl Colours {
    /// Without artwork: the default hue.
    fn plain() -> Colours {
        let hue = jf_tokens::DEFAULT_HUE;
        Colours {
            pick: HuePick {
                hue,
                chroma: 0.0,
                from_artwork: false,
            },
            fluid: jf_palette::fluid_palette_for_hue(hue),
        }
    }

    fn of(img: &DynamicImage) -> Colours {
        Colours {
            pick: jf_palette::extract_hue(
                img,
                jf_tokens::brand::HUE_MIN_CHROMA,
                jf_tokens::brand::HUE_FALLBACK,
            ),
            fluid: jf_palette::fluid_palette(img, jf_tokens::brand::HUE_FALLBACK),
        }
    }

    fn theme(self) -> ArtworkTheme {
        ArtworkTheme {
            light: jf_palette::resolve_theme(self.pick.hue, Appearance::Light),
            dark: jf_palette::resolve_theme(self.pick.hue, Appearance::Dark),
            pick: self.pick,
            fluid: self.fluid,
        }
    }
}

/// The theme for artwork bytes, or for the fallback hue when there is no
/// artwork or it cannot be decoded.
pub fn theme_for_artwork(bytes: Option<&[u8]>) -> ArtworkTheme {
    bytes
        .and_then(|b| jf_palette::rgba8(b).ok())
        .map_or_else(Colours::plain, |img| Colours::of(&img))
        .theme()
}

/// The covers whose colours [`Covers`] keeps, a few hundred bytes each.
const KEPT_COLOURS: usize = 1_000;

/// The colours and backdrops of the songs that play. A cover is decoded at
/// most once (often thousands of pixels: most of the work), and not at all
/// while its colours are known and its backdrops are baked: the next song of
/// an album has them at once.
#[derive(Debug)]
pub(crate) struct Covers {
    cache_dir: PathBuf,
    /// By the cover's content.
    colours: HashMap<String, Colours>,
}

/// What [`Covers::of`] gives: the theme, and the light and dark files.
pub(crate) struct Dressed {
    pub theme: ArtworkTheme,
    pub backdrops: Option<(PathBuf, PathBuf)>,
    pub blurred_covers: Option<(PathBuf, PathBuf)>,
}

impl Covers {
    pub(crate) fn new(cache_dir: PathBuf) -> Covers {
        Covers {
            cache_dir,
            colours: HashMap::new(),
        }
    }

    /// The theme and the baked files of a cover; those of the fallback hue
    /// without one.
    pub(crate) fn of(&mut self, bytes: Option<&[u8]>) -> Dressed {
        let Some(bytes) = bytes.filter(|b| !b.is_empty()) else {
            return Dressed {
                theme: Colours::plain().theme(),
                backdrops: None,
                blurred_covers: None,
            };
        };
        let key = artwork_key(bytes);
        let picture = OnceCell::new();
        let decoded = || picture.get_or_init(|| jf_palette::rgba8(bytes)).as_ref();
        let colours = match self.colours.get(&key) {
            Some(colours) => *colours,
            None => {
                let colours = decoded().map_or_else(|_| Colours::plain(), Colours::of);
                if self.colours.len() >= KEPT_COLOURS {
                    self.colours.clear();
                }
                self.colours.insert(key.clone(), colours);
                colours
            }
        };
        let unreadable = |e: &PaletteError| CoreError::Other(e.to_string());
        let backdrops = baked_pair(&backdrop_name(&key), &self.cache_dir, |a| {
            Ok(jf_palette::backdrop_png(decoded().map_err(unreadable)?, a)?)
        });
        let blurred = baked_pair(&blurred_name(&key), &self.cache_dir, |a| {
            Ok(jf_palette::blurred_cover_png(
                decoded().map_err(unreadable)?,
                a,
                colours.pick.hue,
            )?)
        });
        Dressed {
            theme: colours.theme(),
            backdrops: backdrops
                .map_err(|e| tracing::warn!("could not bake a backdrop: {e}"))
                .ok(),
            blurred_covers: blurred
                .map_err(|e| tracing::warn!("could not bake the blurred cover: {e}"))
                .ok(),
        }
    }
}

fn backdrop_name(key: &str) -> String {
    format!("{key}-v{BACKDROP_VERSION}")
}

fn blurred_name(key: &str) -> String {
    format!("{key}-blur-v{BLURRED_VERSION}")
}

/// Bakes the light and dark backdrops for artwork whose content hash is
/// `key`, reusing cached files. Returns `(light, dark)` paths. The folder is
/// kept to [`BACKDROP_CACHE_BYTES`]: a backdrop gone is baked again when its
/// cover plays.
pub fn backdrops(bytes: &[u8], key: &str, cache_dir: &Path) -> Result<(PathBuf, PathBuf), CoreError> {
    baked_pair(&backdrop_name(key), cache_dir, |a| {
        Ok(jf_palette::bake_backdrop_png(bytes, a)?)
    })
}

/// Bakes the light and dark Blurred Covers (ADR-0029 §6) for artwork whose
/// content hash is `key`, kept beside the backdrops and trimmed with them.
/// Returns `(light, dark)` paths.
pub fn blurred_covers(bytes: &[u8], key: &str, cache_dir: &Path) -> Result<(PathBuf, PathBuf), CoreError> {
    baked_pair(&blurred_name(key), cache_dir, |a| {
        Ok(jf_palette::bake_blurred_cover_png(bytes, a)?)
    })
}

/// A light and dark bake of artwork, as `<cache>/backdrop/<name>-{light,dark}.png`,
/// reusing files baked before.
fn baked_pair(
    name: &str,
    cache_dir: &Path,
    bake: impl Fn(Appearance) -> Result<Vec<u8>, CoreError>,
) -> Result<(PathBuf, PathBuf), CoreError> {
    let dir = cache_dir.join("backdrop");
    std::fs::create_dir_all(&dir)?;
    let mut paths = Vec::with_capacity(2);
    let mut baked = false;
    for (appearance, suffix) in [(Appearance::Light, "light"), (Appearance::Dark, "dark")] {
        let path = dir.join(format!("{name}-{suffix}.png"));
        if path.is_file() {
            crate::artwork::touch(&path);
        } else {
            let png = bake(appearance)?;
            write_atomically(&path, &png)?;
            baked = true;
        }
        paths.push(path);
    }
    if baked && BAKED.fetch_add(1, Ordering::Relaxed).is_multiple_of(TRIM_EVERY) {
        trim(&dir, BACKDROP_CACHE_BYTES, &paths);
    }
    let dark = paths.pop().unwrap_or_default();
    let light = paths.pop().unwrap_or_default();
    Ok((light, dark))
}

/// Deletes the least recently used files in `dir` while it holds more than
/// `max_bytes`, down to three quarters of it; `keep` (the backdrops just
/// handed out) stays.
fn trim(dir: &Path, max_bytes: u64, keep: &[PathBuf]) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, PathBuf, u64)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(|m| m.is_file())?;
            Some((meta.modified().unwrap_or(UNIX_EPOCH), entry.path(), meta.len()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.2).sum();
    if total <= max_bytes {
        return;
    }
    files.sort();
    for (_, path, bytes) in files {
        if total <= max_bytes / 4 * 3 {
            break;
        }
        if !keep.contains(&path) && std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(bytes);
        }
    }
}

/// Bakes one backdrop from artwork bytes, as PNG.
pub fn backdrop_png(bytes: &[u8], appearance: Appearance) -> Result<Vec<u8>, CoreError> {
    Ok(jf_palette::bake_backdrop_png(bytes, appearance)?)
}

/// Content key for artwork bytes.
pub fn artwork_key(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// A cover image in the audio file's folder (`cover.jpg`, `folder.png`, …),
/// by the library's rules (the scanner gives the same picture to tracks
/// without one of their own).
pub fn folder_artwork(audio: &Path) -> Option<PathBuf> {
    jf_library::folder_artwork(audio)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn set_modified(path: &Path, at: SystemTime) {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }

    #[test]
    fn trimming_keeps_the_newest_backdrops_and_the_ones_handed_out() {
        let dir = tempfile::tempdir().unwrap();
        let names = ["a", "b", "c", "d"];
        for (n, name) in names.iter().enumerate() {
            let path = dir.path().join(format!("{name}.png"));
            std::fs::write(&path, vec![0u8; 1000]).unwrap();
            set_modified(
                &path,
                UNIX_EPOCH + Duration::from_secs(1_000_000 + n as u64 * 100),
            );
        }
        // 4000 bytes against a limit of 3000: the oldest go until 2250 is left,
        // except "a", the oldest, which was just handed out.
        trim(dir.path(), 3000, &[dir.path().join("a.png")]);
        let left: Vec<bool> = names
            .iter()
            .map(|n| dir.path().join(format!("{n}.png")).exists())
            .collect();
        assert_eq!(left, [true, false, false, true]);
        // Within the limit nothing goes.
        trim(dir.path(), 3000, &[]);
        assert!(dir.path().join("a.png").exists() && dir.path().join("d.png").exists());
    }

    #[test]
    fn a_backdrop_shown_again_is_reused_and_marked_as_used() {
        let cache = tempfile::tempdir().unwrap();
        let cover = cache.path().join("cover.png");
        image::RgbImage::from_pixel(64, 64, image::Rgb([30, 120, 200]))
            .save(&cover)
            .unwrap();
        let bytes = std::fs::read(&cover).unwrap();
        let (light, dark) = backdrops(&bytes, "k1", cache.path()).unwrap();
        assert!(light.is_file() && dark.is_file());
        let long_ago = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        for path in [&light, &dark] {
            set_modified(path, long_ago);
        }
        assert_eq!(
            backdrops(&bytes, "k1", cache.path()).unwrap(),
            (light.clone(), dark.clone())
        );
        for path in [&light, &dark] {
            let at = std::fs::metadata(path).unwrap().modified().unwrap();
            assert!(
                at > long_ago + Duration::from_secs(60 * 60),
                "{} was not marked as used",
                path.display()
            );
        }
    }

    #[test]
    fn no_artwork_gives_the_fallback_theme() {
        let t = theme_for_artwork(None);
        assert!(!t.pick.from_artwork);
        assert_eq!(t.pick.hue, jf_tokens::DEFAULT_HUE);
        assert!(!t.light.colors.is_empty());
        assert_eq!(
            theme_for_artwork(Some(b"not an image")).pick.hue,
            jf_tokens::DEFAULT_HUE
        );
    }

    #[test]
    fn finds_folder_art_by_preference() {
        let dir = tempfile::tempdir().unwrap();
        let audio = dir.path().join("01.flac");
        std::fs::write(&audio, b"").unwrap();
        assert_eq!(folder_artwork(&audio), None);
        std::fs::write(dir.path().join("Front.PNG"), b"").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"").unwrap();
        assert_eq!(folder_artwork(&audio), Some(dir.path().join("Front.PNG")));
        std::fs::write(dir.path().join("cover.jpg"), b"").unwrap();
        assert_eq!(folder_artwork(&audio), Some(dir.path().join("cover.jpg")));
    }

    #[test]
    fn blurred_covers_are_baked_once_beside_the_backdrops() {
        let cache = tempfile::tempdir().unwrap();
        let img = image::RgbaImage::from_fn(300, 200, |x, y| {
            image::Rgba([(x % 255) as u8, (y % 255) as u8, 90, 255])
        });
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        let (light, dark) = blurred_covers(&bytes, "k9", cache.path()).unwrap();
        assert_eq!(light.parent(), Some(cache.path().join("backdrop").as_path()));
        for path in [&light, &dark] {
            let baked = image::open(path).unwrap();
            assert_eq!((baked.width(), baked.height()), (96, 64));
        }
        let (backdrop, _) = backdrops(&bytes, "k9", cache.path()).unwrap();
        assert_ne!(backdrop, light, "a file of its own");
        assert_eq!(blurred_covers(&bytes, "k9", cache.path()).unwrap(), (light, dark));
    }

    /// A cover as an album's songs have it, larger than what is baked from it.
    fn cover(seed: u8) -> Vec<u8> {
        let img = image::RgbImage::from_fn(600, 500, |x, y| {
            image::Rgb([
                (x / 3) as u8,
                seed.wrapping_add((y / 2) as u8),
                200 - (x / 4) as u8,
            ])
        });
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
            .unwrap();
        bytes
    }

    #[test]
    fn a_songs_colours_and_backdrops_are_those_of_its_cover_each_time() {
        let cache = tempfile::tempdir().unwrap();
        let alone = tempfile::tempdir().unwrap();
        let mut covers = Covers::new(cache.path().to_path_buf());
        for seed in [10, 90, 10] {
            let bytes = cover(seed);
            let key = artwork_key(&bytes);
            let dressed = covers.of(Some(&bytes));
            assert_eq!(dressed.theme, theme_for_artwork(Some(&bytes)));
            // The same files as each made by itself, byte for byte.
            let pairs = [
                (dressed.backdrops, backdrops(&bytes, &key, alone.path()).unwrap()),
                (
                    dressed.blurred_covers,
                    blurred_covers(&bytes, &key, alone.path()).unwrap(),
                ),
            ];
            for (made, expected) in pairs {
                let made = made.unwrap();
                for (made, expected) in [(made.0, expected.0), (made.1, expected.1)] {
                    assert_eq!(made.file_name(), expected.file_name());
                    assert_eq!(std::fs::read(made).unwrap(), std::fs::read(expected).unwrap());
                }
            }
        }
        // Known colours, and baked files that went: they are baked again.
        std::fs::remove_dir_all(cache.path().join("backdrop")).unwrap();
        let again = covers.of(Some(&cover(90)));
        assert!(again.backdrops.unwrap().1.is_file() && again.blurred_covers.unwrap().0.is_file());

        for nothing in [None, Some(&b""[..]), Some(&b"not an image"[..])] {
            let plain = covers.of(nothing);
            assert_eq!(plain.theme, theme_for_artwork(None));
            assert_eq!((plain.backdrops, plain.blurred_covers), (None, None));
        }
    }

    /// Misty 1.2 PRI-05 in automatic mode: a cover without a usable hue
    /// (none, or grey) gives the default hue.
    #[test]
    fn a_cover_without_a_usable_hue_gives_the_default_one() {
        let none = theme_for_artwork(None);
        assert_eq!(
            (none.pick.hue, none.pick.from_artwork),
            (jf_tokens::DEFAULT_HUE, false)
        );
        let grey = image::RgbaImage::from_pixel(64, 64, image::Rgba([128, 128, 128, 255]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(grey)
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        let theme = theme_for_artwork(Some(&bytes));
        assert_eq!(
            (theme.pick.hue, theme.pick.from_artwork),
            (jf_tokens::DEFAULT_HUE, false)
        );
    }
}
