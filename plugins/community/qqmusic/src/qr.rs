//! The text in a picture of a QR code.
//!
//! QQ's web sign-in hands its code out only as a picture, and Jellyfesh draws codes itself, from
//! their text: at the right size, in the right colours, with a frame a phone can find. So the plugin
//! reads the text back.
//!
//! This is no scanner. The picture is as the server drew it, upright and sharp with every module the
//! same number of pixels, so the modules are read where they are and nothing is mended: the code's own
//! check words say whether the reading is right, and otherwise there is none. Written from ISO/IEC
//! 18004 for versions 1 to 10 (21 to 57 modules a side), far more than a sign-in link needs.

use std::io::Cursor;

/// The most pixels a side the picture may have, and the most memory reading it may take.
const MAX_SIDE: u32 = 1024;
const MAX_MEMORY: usize = 8 * 1024 * 1024;
/// The highest version read.
const MAX_VERSION: usize = 10;

/// Where the alignment patterns of each version have their centres, across and down.
const ALIGNMENT: [&[usize]; MAX_VERSION + 1] = [
    &[],
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
];

/// Check words in each block, and how many blocks there are, for versions 1 to 10. In the order of the
/// two bits that name the level: M, L, H, Q.
const BLOCKS: [[(usize, usize); MAX_VERSION]; 4] = [
    [
        (10, 1),
        (16, 1),
        (26, 1),
        (18, 2),
        (24, 2),
        (16, 4),
        (18, 4),
        (22, 4),
        (22, 5),
        (26, 5),
    ],
    [
        (7, 1),
        (10, 1),
        (15, 1),
        (20, 1),
        (26, 1),
        (18, 2),
        (20, 2),
        (24, 2),
        (30, 2),
        (18, 4),
    ],
    [
        (17, 1),
        (28, 1),
        (22, 2),
        (16, 4),
        (22, 4),
        (28, 4),
        (26, 5),
        (26, 6),
        (24, 8),
        (28, 8),
    ],
    [
        (13, 1),
        (22, 1),
        (18, 2),
        (26, 2),
        (18, 4),
        (24, 4),
        (18, 6),
        (22, 6),
        (20, 8),
        (24, 8),
    ],
];

/// The text of the QR code that `picture`, a PNG, shows. `None`: it shows none this can read.
pub fn text_of(picture: &[u8]) -> Option<String> {
    let symbol = Symbol::of(&Picture::read(picture)?)?;
    let (level, mask) = symbol.format()?;
    let words = symbol.data(level, mask)?;
    text(&words, symbol.version())
}

/// A picture in black and white.
struct Picture {
    width: usize,
    dark: Vec<bool>,
}

impl Picture {
    fn read(png: &[u8]) -> Option<Picture> {
        let limits = png::Limits { bytes: MAX_MEMORY };
        let mut decoder = png::Decoder::new_with_limits(Cursor::new(png), limits);
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        if reader.info().width > MAX_SIDE || reader.info().height > MAX_SIDE {
            return None;
        }
        let mut pixels = vec![0; reader.output_buffer_size()?];
        let shape = reader.next_frame(&mut pixels).ok()?;
        pixels.truncate(shape.buffer_size());
        let samples = shape.color_type.samples();
        let dark = pixels
            .chunks_exact(samples)
            .map(|pixel| {
                let (colour, alpha) = match samples {
                    2 | 4 => (&pixel[..samples - 1], u32::from(pixel[samples - 1])),
                    _ => (pixel, 255),
                };
                // On white, as a page shows it.
                let light = colour.iter().map(|c| u32::from(*c)).sum::<u32>() / colour.len() as u32;
                light * alpha / 255 + (255 - alpha) < 128
            })
            .collect();
        Some(Picture {
            width: shape.width as usize,
            dark,
        })
    }
}

/// The modules of a code: a square of dark and light ones.
struct Symbol {
    size: usize,
    dark: Vec<bool>,
}

impl Symbol {
    /// Finds the code in a picture that has nothing else. Its corner patterns reach three of its
    /// corners, so what is dark is as wide and as high as the code; the seven dark modules at its top
    /// left say how large a module is.
    fn of(picture: &Picture) -> Option<Symbol> {
        let width = picture.width;
        let places = || {
            let dark = picture.dark.iter().enumerate().filter(|(_, dark)| **dark);
            dark.map(move |(at, _)| (at % width, at / width))
        };
        let (left, right) = (places().map(|(x, _)| x).min()?, places().map(|(x, _)| x).max()?);
        let (top, bottom) = (places().map(|(_, y)| y).min()?, places().map(|(_, y)| y).max()?);
        let side = right - left + 1;
        let run = (left..=right)
            .take_while(|x| picture.dark[top * width + x])
            .count();
        let module = run / 7;
        if bottom - top + 1 != side || module == 0 || run % 7 != 0 || side % module != 0 {
            return None;
        }
        let size = side / module;
        if !(21..=17 + 4 * MAX_VERSION).contains(&size) || (size - 17) % 4 != 0 {
            return None;
        }
        let middle = |n: usize| n * module + module / 2;
        let dark = (0..size * size)
            .map(|at| picture.dark[(top + middle(at / size)) * width + left + middle(at % size)])
            .collect();
        Some(Symbol { size, dark })
    }

    fn version(&self) -> usize {
        (self.size - 17) / 4
    }

    fn at(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }

    /// The level (as [`BLOCKS`] counts them) and the mask, from the fifteen modules around the top left
    /// corner. They are taken only as one of the 32 words the standard has.
    fn format(&self) -> Option<(usize, usize)> {
        let down = [0, 1, 2, 3, 4, 5, 7, 8].map(|y| (8, y));
        let across = [7, 5, 4, 3, 2, 1, 0].map(|x| (x, 8));
        let read = down
            .iter()
            .chain(&across)
            .enumerate()
            .fold(0, |word, (bit, (x, y))| {
                word | (u32::from(self.at(*x, *y)) << bit)
            });
        let known = (0..32u32).find(|data| {
            let mut rest = data << 10;
            for bit in (10..15).rev() {
                if rest >> bit & 1 == 1 {
                    rest ^= 0b101_0011_0111 << (bit - 10);
                }
            }
            ((data << 10) | rest) ^ 0b101_0100_0001_0010 == read
        })? as usize;
        Some((known >> 3, known & 7))
    }

    /// Whether the module belongs to what every code of this size has, not to its words.
    fn is_fixed(&self, x: usize, y: usize) -> bool {
        let (size, version) = (self.size, self.version());
        let corner = (x < 9 && (y < 9 || y >= size - 8)) || (y < 9 && x >= size - 8);
        let timing = x == 6 || y == 6;
        let named_version = version >= 7 && ((x < 6 && y >= size - 11) || (y < 6 && x >= size - 11));
        let centres = ALIGNMENT[version];
        let aligned = centres.iter().any(|cy| {
            centres.iter().any(|cx| {
                // Three of the places are the corners'.
                let taken = (*cx == 6 && (*cy == 6 || *cy == size - 7)) || (*cy == 6 && *cx == size - 7);
                !taken && x.abs_diff(*cx) <= 2 && y.abs_diff(*cy) <= 2
            })
        });
        corner || timing || named_version || aligned
    }

    /// The data words, once every block's check words agree with them.
    fn data(&self, level: usize, mask: usize) -> Option<Vec<u8>> {
        let size = self.size;
        let mut bits = Vec::with_capacity(size * size);
        // Two columns at a time from the right, up and down by turns; the timing column does not count.
        let mut columns = (0..size).rev().filter(|x| *x != 6);
        let mut up = true;
        while let (Some(right), Some(left)) = (columns.next(), columns.next()) {
            for step in 0..size {
                let y = if up { size - 1 - step } else { step };
                for x in [right, left] {
                    if !self.is_fixed(x, y) {
                        bits.push(self.at(x, y) != is_masked(mask, x, y));
                    }
                }
            }
            up = !up;
        }
        let words: Vec<u8> = bits
            .chunks_exact(8)
            .map(|bits| bits.iter().fold(0, |word, bit| word << 1 | u8::from(*bit)))
            .collect();

        // The words of the blocks come by turns: first the data, of which the later blocks may have one
        // word more, then the check words.
        let (check, blocks) = BLOCKS[level][self.version() - 1];
        let short = (words.len() / blocks).checked_sub(check)?;
        let longer = words.len() % blocks;
        let mut found = vec![Vec::new(); blocks];
        let mut words = words.into_iter();
        for turn in 0..=short {
            for (n, block) in found.iter_mut().enumerate() {
                if turn < short || n >= blocks - longer {
                    block.push(words.next()?);
                }
            }
        }
        let data: Vec<usize> = found.iter().map(Vec::len).collect();
        for _ in 0..check {
            for block in &mut found {
                block.push(words.next()?);
            }
        }
        found.iter().all(|block| is_whole(block, check)).then(|| {
            found
                .iter()
                .zip(data)
                .flat_map(|(block, data)| &block[..data])
                .copied()
                .collect()
        })
    }
}

/// Whether the mask turns the module over.
fn is_masked(mask: usize, x: usize, y: usize) -> bool {
    let rest = match mask {
        0 => (x + y) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (x + y) % 3,
        4 => (y / 2 + x / 3) % 2,
        5 => x * y % 2 + x * y % 3,
        6 => (x * y % 2 + x * y % 3) % 2,
        _ => ((x + y) % 2 + x * y % 3) % 2,
    };
    rest == 0
}

/// Whether a block, its check words last, is as it was written: as a polynomial it is zero at the first
/// `check` powers of 2.
fn is_whole(block: &[u8], check: usize) -> bool {
    let mut root = 1;
    (0..check).all(|_| {
        let value = block.iter().fold(0, |sum, word| times(sum, root) ^ word);
        root = times(root, 2);
        value == 0
    })
}

/// The product in the field the check words are computed in: GF(256) by x⁸ + x⁴ + x³ + x² + 1.
fn times(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0;
    while b != 0 {
        if b & 1 == 1 {
            product ^= a;
        }
        a = (a << 1) ^ if a >= 0x80 { 0x1d } else { 0 };
        b >>= 1;
    }
    product
}

/// Reads words a few bits at a time.
struct Bits<'a> {
    words: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: usize) -> Option<usize> {
        let end = self.at + count;
        if end > self.words.len() * 8 {
            return None;
        }
        let bit = |at: usize| usize::from(self.words[at / 8] >> (7 - at % 8) & 1);
        let value = (self.at..end).fold(0, |value, at| value << 1 | bit(at));
        self.at = end;
        Some(value)
    }
}

/// The text the data words spell: parts of digits, of capitals and signs, and of bytes, which are UTF-8
/// here. Other parts (kanji, codes split over several pictures) are not read.
fn text(words: &[u8], version: usize) -> Option<String> {
    const SIGNS: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    let large = version >= 10;
    let mut bits = Bits { words, at: 0 };
    let mut out = Vec::new();
    // It ends with four zeros, or where no four bits are left.
    while let Some(kind) = bits.take(4).filter(|kind| *kind != 0) {
        match kind {
            1 => {
                let mut left = bits.take(if large { 12 } else { 10 })?;
                while left > 0 {
                    let digits = left.min(3);
                    let value = bits.take([4, 7, 10][digits - 1])?;
                    out.extend(format!("{value:0digits$}").bytes());
                    left -= digits;
                }
            }
            2 => {
                let mut left = bits.take(if large { 11 } else { 9 })?;
                while left > 1 {
                    let pair = bits.take(11)?;
                    out.extend([*SIGNS.get(pair / 45)?, SIGNS[pair % 45]]);
                    left -= 2;
                }
                if left == 1 {
                    out.push(*SIGNS.get(bits.take(6)?)?);
                }
            }
            4 => {
                for _ in 0..bits.take(if large { 16 } else { 8 })? {
                    out.push(bits.take(8)? as u8);
                }
            }
            _ => return None,
        }
    }
    String::from_utf8(out).ok().filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qrcode::{Color, EcLevel, QrCode, Version};

    /// How a test draws a code.
    #[derive(Debug, Clone, Copy)]
    struct Drawn {
        module: usize,
        frame: usize,
        colour: png::ColorType,
    }

    const AS_QQ_DOES: Drawn = Drawn {
        module: 3,
        frame: 0,
        colour: png::ColorType::Rgb,
    };

    /// A PNG of the code, drawn by an encoder and a PNG writer this module has no part in.
    fn draw(code: &QrCode, how: Drawn) -> Vec<u8> {
        let colours = code.to_colors();
        let side = code.width() * how.module + 2 * how.frame;
        let mut pixels = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let module = |at: usize| at.checked_sub(how.frame).map(|at| at / how.module);
                let dark = match (module(x), module(y)) {
                    (Some(x), Some(y)) if x < code.width() && y < code.width() => {
                        colours[y * code.width() + x] == Color::Dark
                    }
                    _ => false,
                };
                pixels.extend(match (how.colour, dark) {
                    (png::ColorType::Grayscale, true) => vec![0],
                    (png::ColorType::Grayscale, false) => vec![255],
                    (png::ColorType::Rgb, true) => vec![20, 10, 30],
                    (png::ColorType::Rgb, false) => vec![255; 3],
                    // Light is see-through: a page's white shows there.
                    (_, true) => vec![0, 0, 0, 255],
                    (_, false) => vec![0, 0, 0, 0],
                });
            }
        }
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, side as u32, side as u32);
        encoder.set_color(how.colour);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        png
    }

    #[test]
    fn every_version_and_level_reads_as_written() {
        let link = "https://txz.example.com/p?k=Ab-0123456789012345_XYZ&f=716027609";
        for version in 1..=MAX_VERSION {
            for level in [EcLevel::L, EcLevel::M, EcLevel::Q, EcLevel::H] {
                let version = Version::Normal(version as i16);
                // As much of the link, written over and over, as fits.
                let long = link.repeat(5);
                let (code, text) = (1..=long.len())
                    .rev()
                    .find_map(|n| {
                        let code = QrCode::with_version(&long[..n], version, level).ok()?;
                        Some((code, &long[..n]))
                    })
                    .unwrap();
                assert_eq!(
                    text_of(&draw(&code, AS_QQ_DOES)).as_deref(),
                    Some(text),
                    "{version:?} {level:?}"
                );
            }
        }
    }

    #[test]
    fn digits_capitals_and_other_scripts() {
        for text in [
            "0",
            "007",
            "00012345678901234567890",
            "HTTPS://EXAMPLE.COM/A-B:C 100%",
            "ODD",
            "扫码登录 QQ 音乐",
            "ログイン 0042 HELLO wörld",
        ] {
            for level in [EcLevel::L, EcLevel::H] {
                let code = QrCode::with_error_correction_level(text, level).unwrap();
                assert_eq!(text_of(&draw(&code, AS_QQ_DOES)).as_deref(), Some(text));
            }
        }
    }

    #[test]
    fn whatever_size_frame_and_colours_it_is_drawn_in() {
        let code = QrCode::new("https://txz.example.com/p?k=1").unwrap();
        for module in [1, 2, 3, 8] {
            for frame in [0, 4, 13] {
                for colour in [
                    png::ColorType::Grayscale,
                    png::ColorType::Rgb,
                    png::ColorType::Rgba,
                ] {
                    let how = Drawn {
                        module,
                        frame,
                        colour,
                    };
                    assert_eq!(
                        text_of(&draw(&code, how)).as_deref(),
                        Some("https://txz.example.com/p?k=1"),
                        "{how:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_wrong_reading_is_none() {
        let code = QrCode::new("https://txz.example.com/p?k=1").unwrap();
        let good = Symbol::of(&Picture::read(&draw(&code, AS_QQ_DOES)).unwrap()).unwrap();
        let read = |symbol: &Symbol| {
            let (level, mask) = symbol.format()?;
            text(&symbol.data(level, mask)?, symbol.version())
        };
        assert!(read(&good).is_some());
        // Any module of the words or of the format turned over is noticed.
        for at in 0..good.size * good.size {
            let (x, y) = (at % good.size, at / good.size);
            let format = (x == 8 && y < 9 && y != 6) || (y == 8 && x < 8 && x != 6);
            if good.is_fixed(x, y) && !format {
                continue;
            }
            let mut dark = good.dark.clone();
            dark[at] = !dark[at];
            let bad = Symbol {
                size: good.size,
                dark,
            };
            // The last few modules may be left over, with no word in them.
            assert!(read(&bad).is_none() || read(&bad) == read(&good), "{x},{y}");
            assert!(!format || read(&bad).is_none(), "{x},{y}");
        }
    }

    #[test]
    fn what_is_no_code_is_none() {
        assert_eq!(text_of(b""), None);
        assert_eq!(text_of(b"<html>not a picture</html>"), None);
        assert_eq!(text_of(b"\x89PNG\r\n\x1a\nnot really"), None);
        // A black square, an empty page, and a code cut in half.
        let code = QrCode::new("https://txz.example.com/p?k=1").unwrap();
        let whole = draw(&code, AS_QQ_DOES);
        assert_eq!(text_of(&whole[..whole.len() / 2]), None);
        for value in [0, 255] {
            let mut png = Vec::new();
            let mut encoder = png::Encoder::new(&mut png, 60, 60);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[value; 3600]).unwrap();
            writer.finish().unwrap();
            assert_eq!(text_of(&png), None);
        }
    }
}
