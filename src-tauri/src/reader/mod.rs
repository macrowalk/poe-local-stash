//! Reads the counts of a stash page's fixed slots from one picture of the game window.
//!
//! A slot's place names its item, and the places of a page's slots tell which page it is (`pages.rs`). The game draws a count's digits the same way to the pixel, so a count is taken only
//! when every digit matches its pattern closely; anything else is reported as unsure, with no guess at the number.
//! A count the game shortened is taken as it stands: "34K" is 34,000, though the stack may hold 34,090.
//! Free slots, general and large centre ones, hold anything; their items are told by their art (`art.rs`).
//! Not read here: fixed slots whose item poe.ninja does not price.

mod art;
mod pages;

use std::sync::OnceLock;

pub use art::Found;
use art::Size;
use pages::Slot;
pub use pages::{Page, PAGES};

/// The digit patterns and the slot map were measured at this height only.
pub const HEIGHT: usize = 1440;

/// One picture of the game's client area, 8-bit red, green, blue, without the mouse pointer: a pointer
/// that hides a last digit could leave a shorter count with nothing to notice.
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    pub rgb: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Empty,
    Exact(u32),
    Unsure(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// The slot's frame is not all there, so something is in front of it.
    Covered,
    /// The game shortened the count, as in "34K". Only in stashes saved by builds before 1.0.1.
    Shortened,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub name: &'static str,
    pub count: Count,
}

/// What a free slot holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub found: Found,
    pub count: Count,
}

/// One stash page as read. Fixed slots are in the order of the slot map.
pub struct Reads {
    pub page: &'static str,
    pub fixed: Vec<Reading>,
    pub free: Vec<Held>,
}

/// From a slot's corner to the top left of its count's text line, give or take `TEXT_SLACK`.
const TEXT: (usize, usize) = (10, 7);
const TEXT_SLACK: usize = 1;
const TEXT_ROWS: usize = 20;

/// A frame's bright line is at least this much lighter than the dark one inside it.
const FRAME_STEP: i32 = 20;

/// The part of every side of a frame that shows when nothing is in front of it; less with a group icon on its corner
/// (measured on Ritual: 0.84 or more).
const SHOWN: f32 = 0.9;
const SHOWN_ICON: f32 = 0.8;
/// A group icon stays within this many pixels of its slot's corner.
const ICON: usize = 26;

/// The part of a pattern's pixels that may differ. Neighboring digits overlap by a pixel or two.
const MAX_MISS: f32 = 0.06;
/// After the last digit, anything this close to a digit makes the count unsure. Measured on the Currency page: 0.76 or
/// more where a count ends.
const MAYBE_MISS: f32 = 0.70;
/// After the last digit, this many pixels that look like text make the count unsure, whatever the symbol. Measured on
/// the Currency page: at most 6 where a count ends, at least 26 where a digit follows.
const MAX_INK: usize = 12;
/// The background columns between two digits, at most. Measured on all test pictures.
const MAX_GAP: usize = 1;
/// A decimal point: the first row it can be in, the white pixels it has at least, and how much further on the next
/// digit stands. Set wide
/// around the one real point seen: rows 14 and 15, four white pixels, the next digit 4 further on.
const POINT_TOP: usize = 10;
const MIN_POINT: usize = 2;
const POINT_WIDTH: usize = 6;
/// How far a color may be from the pattern's gray, out of 255.
const TOLERANCE: u8 = 24;

/// Blue minus red at a slot's inner edge: at least this with an item in it, at most `PLAIN` when empty.
/// Measured on the Currency page: 10 or more, and 0 or less.
const NAVY: i32 = 7;
const PLAIN: i32 = 2;

/// A page is taken for the one in the picture when this part of its slots is in place.
const MIN_SHARE: f32 = 0.5;

/// From a slot's corner to its picture's.
const ART: usize = 3;
/// From the corner of a centre slot's picture to the top left of its count.
const CENTRE_TEXT: (usize, usize) = (7, 37);

struct Glyph {
    symbol: char,
    width: usize,
    /// Across, down, gray level.
    pixels: Vec<(usize, usize, u8)>,
}

fn glyphs() -> &'static [Glyph] {
    static GLYPHS: OnceLock<Vec<Glyph>> = OnceLock::new();
    GLYPHS.get_or_init(|| {
        let mut all: Vec<Glyph> = Vec::new();
        let mut row = 0;
        for line in include_str!("glyphs.txt").lines() {
            let mut chars = line.chars();
            match (chars.next(), chars.next()) {
                (Some('#'), _) | (None, _) => {}
                (Some(symbol), None) => {
                    row = 0;
                    all.push(Glyph {
                        symbol,
                        width: 0,
                        pixels: Vec::new(),
                    });
                }
                _ => {
                    let glyph = all.last_mut().expect("a symbol comes before its rows");
                    for (x, cell) in line.split(' ').enumerate() {
                        glyph.width = glyph.width.max(x + 1);
                        if let Ok(gray) = u8::from_str_radix(cell, 16) {
                            glyph.pixels.push((x, row, gray));
                        }
                    }
                    row += 1;
                }
            }
        }
        all
    })
}

impl Frame<'_> {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    fn light(&self, x: usize, y: usize) -> i32 {
        self.at(x, y).iter().map(|&c| i32::from(c)).sum::<i32>() / 3
    }

    /// The part of the glyph's pixels that do not match when its left edge is at `x`.
    fn miss(&self, glyph: &Glyph, x: usize, y: usize) -> f32 {
        let missed = glyph
            .pixels
            .iter()
            .filter(|(dx, dy, gray)| {
                self.at(x + dx, y + dy)
                    .iter()
                    .any(|c| c.abs_diff(*gray) > TOLERANCE)
            })
            .count();
        missed as f32 / glyph.pixels.len() as f32
    }

    /// The best glyph whose left edge is in `from..=to`, as (miss, glyph, x).
    fn best(&self, from: usize, to: usize, y: usize) -> (f32, &'static Glyph, usize) {
        glyphs()
            .iter()
            .flat_map(|g| (from..=to).map(move |x| (self.miss(g, x, y), g, x)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there are glyphs")
    }

    /// How many pixels of the next symbol's place look like text: near white and gray, touching the black outline.
    fn ink(&self, left: usize, y: usize) -> usize {
        let white = |x, y| {
            let [r, g, b] = self.at(x, y);
            let low = r.min(g).min(b);
            low >= 0xd0 && r.max(g).max(b) - low <= 10
        };
        let black = |x, y| self.at(x, y).iter().all(|&c| c <= 8);
        (y..y + TEXT_ROWS)
            .flat_map(|y| (left..left + 10).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                white(x, y) && (y - 1..=y + 1).any(|b| (x - 1..=x + 1).any(|a| black(a, b)))
            })
            .count()
    }

    /// How much of its frame each side of the slot shows at least: a bright line with a dark one just inside it.
    fn shown(&self, s: &Slot) -> f32 {
        let (x, y, w, h) = (s.x, s.y, s.w, s.h);
        let side = |length: usize, pair: &dyn Fn(usize) -> [(usize, usize); 2]| {
            let shows = |&k: &usize| {
                let [bright, dark] = pair(k);
                self.light(bright.0, bright.1) - self.light(dark.0, dark.1) >= FRAME_STEP
            };
            (6..length - 6).filter(shows).count() as f32 / (length - 12) as f32
        };
        side(h, &|k| [(x, y + k), (x + 2, y + k)])
            .min(side(h, &|k| [(x + w, y + k), (x + w - 2, y + k)]))
            .min(side(w, &|k| [(x + k, y), (x + k, y + 2)]))
            .min(side(w, &|k| [(x + k, y + h), (x + k, y + h - 2)]))
    }

    /// The part of the page's slots whose frames are where the page has them.
    fn share(&self, page: &Page) -> f32 {
        page.slots.iter().filter(|s| self.uncovered(s)).count() as f32 / page.slots.len() as f32
    }

    fn uncovered(&self, slot: &Slot) -> bool {
        self.shown(slot) >= if slot.icon { SHOWN_ICON } else { SHOWN }
    }

    /// How much bluer than red the slot's inner edge is: a held item sits on navy, an empty slot is plain dark.
    fn blueness(&self, slot: &Slot) -> i32 {
        let across = (6..slot.w - 6).flat_map(|k| [(k, 5), (k, slot.h - 5)]);
        let down = (6..slot.h - 6).flat_map(|k| [(5, k), (slot.w - 5, k)]);
        let mut blue: Vec<i32> = across
            .chain(down)
            .map(|(dx, dy)| self.at(slot.x + dx, slot.y + dy))
            .map(|[r, _, b]| i32::from(b) - i32::from(r))
            .collect();
        blue.sort_unstable();
        blue[blue.len() / 2]
    }

    fn brightest(&self, slot: &Slot) -> u8 {
        (5..slot.h - 5)
            .flat_map(|dy| (5..slot.w - 5).map(move |dx| (dx, dy)))
            .filter(|&(dx, dy)| !slot.icon || dx >= ICON || dy >= ICON)
            .flat_map(|(dx, dy)| self.at(slot.x + dx, slot.y + dy))
            .max()
            .unwrap_or(0)
    }

    fn count(&self, slot: &Slot) -> Count {
        if !self.uncovered(slot) {
            return Count::Unsure(Why::Covered);
        }
        match self.blueness(slot) {
            NAVY.. => {}
            ..=PLAIN if self.brightest(slot) < 110 => return Count::Empty,
            _ => return Count::Unsure(Why::Unreadable),
        }
        self.digits(slot.x + TEXT.0, slot.y + TEXT.1, slot.x + slot.w - 5)
    }

    /// What a free slot holds; `None` when it is empty.
    fn free(&self, slot: &Slot, centre: bool) -> Option<Held> {
        let held = |found, count| Some(Held { found, count });
        if !self.uncovered(slot) {
            return held(Found::Unknown, Count::Unsure(Why::Covered));
        }
        if self.blueness(slot) <= PLAIN && self.brightest(slot) < 110 {
            return None;
        }
        if !centre {
            let size = if slot.w < 70 {
                Size::Small
            } else {
                Size::Normal
            };
            let found = art::find(self, slot.x + ART, slot.y + ART, size);
            return held(found, self.count(slot));
        }
        let (x, y) = (slot.x + (slot.w - 54) / 2, slot.y + (slot.h - 54) / 2);
        let found = art::find(self, x, y, Size::Centre);
        let (left, top) = (x + CENTRE_TEXT.0, y + CENTRE_TEXT.1);
        // An item that does not stack has no number here. Other numbers are drawn unlike the ones in `glyphs.txt`.
        let count = if self.ink(left, top) < MAX_INK {
            Count::Exact(1)
        } else {
            Count::Unsure(Why::Unreadable)
        };
        held(found, count)
    }

    /// Whether only a decimal point stands in these columns: white at the foot of the line and nowhere above it.
    fn point(&self, columns: std::ops::Range<usize>, y: usize) -> bool {
        let white = |rows: std::ops::Range<usize>| {
            rows.flat_map(|dy| columns.clone().map(move |x| (x, y + dy)))
                .filter(|&(x, y)| self.at(x, y).iter().all(|&c| c >= 0xd0))
                .count()
        };
        white(0..POINT_TOP) == 0 && white(POINT_TOP..TEXT_ROWS) >= MIN_POINT
    }

    fn digits(&self, left: usize, y: usize, right: usize) -> Count {
        let mut value: Option<u32> = None;
        // How many digits stand after the decimal point, once there is one.
        let mut decimals: Option<u32> = None;
        let (mut from, mut to) = (left - TEXT_SLACK, left + TEXT_SLACK);
        // The whole count stands on the first digit's line.
        let y = (y - TEXT_SLACK..=y + TEXT_SLACK)
            .min_by(|&a, &b| {
                self.best(from, to, a)
                    .0
                    .total_cmp(&self.best(from, to, b).0)
            })
            .expect("there are lines");
        loop {
            let (mut miss, mut glyph, mut x) = self.best(from, to, y);
            if value.is_some() && miss > MAX_MISS {
                // The nearest match, not the best: a K further on may fit better than a thin 1 before it.
                let next = (to + 1..=to + POINT_WIDTH)
                    .map(|x| self.best(x, x, y))
                    .find(|n| n.0 <= MAX_MISS && self.point(from + 1..n.2, y));
                if let Some(next) = next {
                    (miss, glyph, x) = next;
                }
            }
            // A wider gap than digits have must be a point. The next digit can match beside a narrow one.
            if value.is_some() && miss <= MAX_MISS && x > from + 2 + MAX_GAP {
                if decimals.is_some() || !self.point(from + 1..x, y) {
                    return Count::Unsure(Why::Unreadable);
                }
                decimals = Some(0);
            }
            if miss > MAX_MISS {
                return match value {
                    Some(v)
                        if decimals.is_none()
                            && miss > MAYBE_MISS
                            && self.ink(from + 1, y) < MAX_INK =>
                    {
                        Count::Exact(v)
                    }
                    _ => Count::Unsure(Why::Unreadable),
                };
            }
            let Some(digit) = glyph.symbol.to_digit(10) else {
                // Thousands. Three digits after the mark would make it one between thousands, not a point.
                let unit = match decimals {
                    None => 1000,
                    Some(1) => 100,
                    Some(2) => 10,
                    _ => return Count::Unsure(Why::Unreadable),
                };
                let ends = self.ink(x + glyph.width - 1, y) < MAX_INK;
                return match value.and_then(|v| v.checked_mul(unit)) {
                    Some(v) if ends => Count::Exact(v),
                    _ => Count::Unsure(Why::Unreadable),
                };
            };
            decimals = decimals.map(|d| d + 1);
            value = match value.unwrap_or(0).checked_mul(10) {
                Some(v) => Some(v + digit),
                None => return Count::Unsure(Why::Unreadable),
            };
            (from, to) = (x + glyph.width - 2, x + glyph.width + 2);
            if to + 13 > right {
                return Count::Unsure(Why::Unreadable);
            }
        }
    }
}

/// The page in the picture and what its slots hold. An error means the
/// picture as a whole cannot be read.
pub fn read(frame: &Frame) -> Result<Reads, String> {
    if frame.rgb.len() != frame.width * frame.height * 3 {
        return Err("the picture's size and data do not match".into());
    }
    if frame.height != HEIGHT || frame.width < 1280 {
        return Err(format!(
            "The game window is {} by {}; only a height of {HEIGHT} can be read so far",
            frame.width, frame.height
        ));
    }
    // Above this shape the game adds side bars and the stash moves.
    if frame.width * 10 > frame.height * 24 {
        return Err("The game window is too wide to be read so far".into());
    }
    let (share, page) = PAGES
        .iter()
        .map(|page| (frame.share(page), page))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("there are pages");
    if share < MIN_SHARE {
        return Err("This stash tab cannot be read. Open another and press the key again.".into());
    }
    let fixed = page.slots.iter().map(|slot| Reading {
        name: slot.name,
        count: frame.count(slot),
    });
    let centre = page.centre.iter().filter_map(|s| frame.free(s, true));
    let free = page.free.iter().filter_map(|s| frame.free(s, false));
    Ok(Reads {
        page: page.name,
        fixed: fixed.collect(),
        free: centre.chain(free).collect(),
    })
}

#[cfg(test)]
mod tests;
