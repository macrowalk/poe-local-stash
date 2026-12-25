//! Reads a stack's count off the game's picture, at any size of the game window.
//!
//! The game writes counts in the font Fontin, 22 pixels high in a window of 1440, in white with a black outline of one
//! pixel. `digits.bin` holds the characters drawn that way at every size from 10 to 44 in eighths of a pixel. At 22 they
//! are the game's own, as measured on 14 frames (`glyphs.txt`).

use std::sync::OnceLock;

use super::{Count, Frame, Why, HEIGHT};

const SYMBOLS: &str = "0123456789K.";
/// The sizes in `digits.bin`, in eighths of a pixel.
const SMALLEST: usize = 80;
const LARGEST: usize = 352;
/// The font's size in a window `HEIGHT` high, in eighths of a pixel.
const SIZE: f32 = 176.0;
/// How far from the expected size the game's may be, in eighths: it may round to whole pixels.
const SIZE_SLACK: usize = 6;

/// The part of a pattern's pixels that may differ. Neighboring digits overlap by a pixel or two.
const MAX_MISS: f32 = 0.06;
/// The same away from `HEIGHT`, where the outlines of neighbors take a larger part of a smaller digit. Measured on
/// written counts at 900 to 2160 high: the right digit is at most 0.10 off, any other at least 0.29.
const MAX_MISS_ELSEWHERE: f32 = 0.12;
/// After the last digit, anything this close to a digit makes the count unsure.
const MAYBE_MISS: f32 = 0.60;
/// After the last digit, this many pixels that look like text make the count unsure, whatever the symbol. Measured on
/// the Currency page: at most 6 where a count ends, at least 26 where a digit follows.
const MAX_INK: f32 = 12.0;
/// The same for the point, which has so few pixels that one neighbor's edge spoils a tenth of them.
const MAX_MISS_POINT: f32 = 0.25;
const MAYBE_MISS_POINT: f32 = 0.40;
/// How far a color may be from the pattern's gray, out of 255.
pub(super) const TOLERANCE: u8 = 24;
/// How far a character may stand from where the one before it says.
const STEP_SLACK: usize = 1;

pub(super) struct Glyph {
    pub symbol: char,
    /// From this character's place to the next one's.
    pub advance: f32,
    /// Right of the character's place, down from the foot of the line, gray level.
    pub pixels: Vec<(i32, i32, u8)>,
}

/// The characters at every size, smallest first.
fn sizes() -> &'static [Vec<Glyph>] {
    static SIZES: OnceLock<Vec<Vec<Glyph>>> = OnceLock::new();
    SIZES.get_or_init(|| {
        let mut rest: &[u8] = include_bytes!("digits.bin");
        let mut glyph = |symbol| {
            let (head, body) = rest.split_at(6);
            let (left, top) = (i32::from(head[2] as i8), i32::from(head[3] as i8));
            let (width, area) = (head[4] as usize, head[4] as usize * head[5] as usize);
            let pixels = (0..area).filter_map(|i| {
                let sixteenths = match body[i / 2] >> (i % 2 * 4) & 15 {
                    0 => return None,
                    1 => 0.0,
                    15 => 15.6,
                    n => f32::from(n),
                };
                let (x, y) = ((i % width) as i32, (i / width) as i32);
                Some((left + x, top + y, srgb(sixteenths / 16.0)))
            });
            let glyph = Glyph {
                symbol,
                advance: f32::from(u16::from_le_bytes([head[0], head[1]])) / 8.0,
                pixels: pixels.collect(),
            };
            rest = &body[area.div_ceil(2)..];
            glyph
        };
        (SMALLEST..=LARGEST)
            .map(|_| SYMBOLS.chars().map(&mut glyph).collect())
            .collect()
    })
}

/// The characters as a window this high should have them.
#[cfg(test)]
pub(super) fn drawn(height: usize) -> &'static [Glyph] {
    &sizes()[(SIZE * height as f32 / HEIGHT as f32).round() as usize - SMALLEST]
}

fn srgb(linear: f32) -> u8 {
    let v = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round() as u8
}

/// The text of one picture. Places are the picture's own pixels.
#[derive(Clone, Copy)]
pub(super) struct Text<'a> {
    frame: &'a Frame<'a>,
    glyphs: &'static [Glyph],
    /// The window's height as a part of `HEIGHT`.
    scale: f32,
}

impl<'a> Text<'a> {
    /// At the size that fits best the counts that start at these places.
    pub fn new(frame: &'a Frame<'a>, starts: &[(usize, usize)]) -> Self {
        let scale = frame.height as f32 / HEIGHT as f32;
        let expected = (SIZE * scale).round() as usize;
        let at = |size: usize| Text {
            frame,
            glyphs: &sizes()[size.clamp(SMALLEST, LARGEST) - SMALLEST],
            scale,
        };
        (0..=SIZE_SLACK)
            .flat_map(|d| [at(expected - d), at(expected + d)])
            .map(|text| (starts.iter().map(|&s| text.start(s).0).sum::<f32>(), text))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there are sizes")
            .1
    }

    /// How far off a count's first digit may stand. Slots stand on whole pixels only at `HEIGHT`.
    fn slack(&self) -> usize {
        if self.frame.height == HEIGHT {
            1
        } else {
            1 + self.scale.ceil() as usize
        }
    }

    fn max_miss(&self) -> f32 {
        if self.frame.height == HEIGHT {
            MAX_MISS
        } else {
            MAX_MISS_ELSEWHERE
        }
    }

    /// The part of the glyph's pixels that do not match when its place is `x`, `y`.
    fn miss(&self, glyph: &Glyph, x: usize, y: usize) -> f32 {
        let missed = glyph.pixels.iter().filter(|&&(dx, dy, gray)| {
            let x = x.saturating_add_signed(dx as isize);
            let y = y.saturating_add_signed(dy as isize);
            x >= self.frame.width
                || y >= self.frame.height
                || self
                    .frame
                    .at(x, y)
                    .iter()
                    .any(|c| c.abs_diff(gray) > TOLERANCE)
        });
        missed.count() as f32 / glyph.pixels.len() as f32
    }

    /// The best digit or K whose place is in `from..=to`, as (miss, glyph, x).
    fn best(&self, from: usize, to: usize, y: usize) -> (f32, &'static Glyph, usize) {
        self.glyphs
            .iter()
            .filter(|g| g.symbol != '.')
            .flat_map(|g| (from..=to).map(move |x| (self.miss(g, x, y), g, x)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there are glyphs")
    }

    /// The count's first digit near this place, as (miss, glyph, x, y).
    fn start(&self, (left, foot): (usize, usize)) -> (f32, &'static Glyph, usize, usize) {
        let slack = self.slack();
        (foot - slack..=foot + slack)
            .map(|y| (self.best(left.saturating_sub(slack), left + slack, y), y))
            .map(|((miss, glyph, x), y)| (miss, glyph, x, y))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there are lines")
    }

    /// Whether the next symbol's place looks like text: near white and gray, touching the black outline.
    pub fn ink(&self, left: usize, foot: usize) -> bool {
        let (width, height) = (self.frame.width, self.frame.height);
        let white = |x, y| {
            let [r, g, b] = self.frame.at(x, y);
            let low = r.min(g).min(b);
            low >= 0xd0 && r.max(g).max(b) - low <= 10
        };
        let black = |x, y| self.frame.at(x, y).iter().all(|&c| c <= 8);
        let long = |pixels: f32| (pixels * self.scale).round() as usize;
        let columns = left.max(1)..(left + long(10.0)).min(width - 1);
        let rows = (foot - long(16.0)).max(1)..(foot + long(4.0)).min(height - 1);
        let found = rows
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| {
                white(x, y) && (y - 1..=y + 1).any(|b| (x - 1..=x + 1).any(|a| black(a, b)))
            })
            .count();
        // Text is an outline and grows with the size, what is behind it grows with the size squared.
        found as f32 >= MAX_INK * self.scale.powf(1.5)
    }

    /// The count that starts near this place; its last character ends before `right`.
    pub fn count(&self, start: (usize, usize), right: usize) -> Count {
        const UNREADABLE: Count = Count::Unsure(Why::Unreadable);
        let max_miss = self.max_miss();
        // The whole count stands on the first digit's line.
        let (mut miss, mut glyph, mut x, y) = self.start(start);
        if miss > max_miss {
            return UNREADABLE;
        }
        let point = self.glyphs.iter().find(|g| g.symbol == '.').expect("a '.'");
        let mut value: u32 = 0;
        // How many digits stand after the decimal point, once there is one.
        let mut decimals: Option<u32> = None;
        loop {
            let next = x as f32 + glyph.advance;
            let Some(digit) = glyph.symbol.to_digit(10) else {
                // Thousands. Three digits after the mark would make it one between thousands, not a point.
                let unit = match decimals {
                    None => 1000,
                    Some(1) => 100,
                    Some(2) => 10,
                    _ => return UNREADABLE,
                };
                return match value.checked_mul(unit) {
                    Some(v) if !self.ink(next as usize, y) => Count::Exact(v),
                    _ => UNREADABLE,
                };
            };
            decimals = decimals.map(|d| d + 1);
            value = match value.checked_mul(10) {
                Some(v) => v + digit,
                None => return UNREADABLE,
            };
            let near = |next: f32| {
                let next = next.round() as usize;
                (next - STEP_SLACK, next + STEP_SLACK)
            };
            let (from, to) = near(next);
            if to > right {
                return UNREADABLE;
            }
            (miss, glyph, x) = self.best(from, to, y);
            if miss <= max_miss {
                continue;
            }
            let dot = (from..=to).find(|&x| self.miss(point, x, y) <= MAX_MISS_POINT);
            if let Some(dot) = dot {
                let (from, to) = near(dot as f32 + point.advance);
                (miss, glyph, x) = self.best(from, to, y);
                if miss > max_miss || decimals.is_some() {
                    return UNREADABLE;
                }
                decimals = Some(0);
                continue;
            }
            let maybe_dot = (from..=to).any(|x| self.miss(point, x, y) <= MAYBE_MISS_POINT);
            return if decimals.is_none() && miss > MAYBE_MISS && !maybe_dot && !self.ink(from, y) {
                Count::Exact(value)
            } else {
                UNREADABLE
            };
        }
    }
}
