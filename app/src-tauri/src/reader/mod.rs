//! Reads the counts of a stash page's fixed slots from one picture of the game window.
//!
//! A slot's place names its item, and the places of a page's slots tell which page it is (`pages.rs`). The game sizes the
//! stash by the window's height. Slots and art are looked at in a copy brought to the height they were measured at.
//! Counts are read from the picture itself (`digits.rs`): the game draws a digit the same way to the pixel, so a count is
//! taken only when every digit matches its pattern closely; anything else is reported as unsure, with no guess.
//! A count the game shortened is taken as it stands: "34K" is 34,000, though the stack may hold 34,090.
//! A tab in a folder has its slots a little lower; both places are looked at.
//! Free slots, general and large centre ones, hold anything; their items are told by their art (`art.rs`).
//! With HDR on, the picture comes many times as bright and cut off at white, by how much each player sets for themselves.
//! It is measured on the navy behind the held items and undone; what was cut off stays unknown (`Frame::white`).
//! Not read here: fixed slots whose item poe.ninja does not price.

mod art;
mod digits;
mod pages;

pub use art::Found;
use art::Size;
use digits::Text;
use pages::Slot;
pub use pages::{Page, Place, PAGES};

/// The slot map and the art were measured at this window height.
const HEIGHT: usize = 1440;
/// The window heights that can be read. `HEIGHT` and 1080 have been tried on the game's own pictures.
const HEIGHTS: std::ops::RangeInclusive<usize> = 900..=2880;
/// The stash is within this many pixels of the window's left edge, at `HEIGHT`.
const PANEL: usize = 880;

/// The tabs of a folder stand in a second row, which moves the slots down by this many pixels, at `HEIGHT`. Measured on
/// the owner's frame of 2026-12-28.
const FOLDER: f32 = 47.0;

/// One picture of the game's client area, 8-bit red, green, blue, without the mouse pointer: a pointer
/// that hides a last digit could leave a shorter count with nothing to notice.
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    /// Row by row. Rows missing at the end are black.
    pub rgb: &'a [u8],
    /// The lightest this picture can show. Whatever is lighter in the game looks like this.
    white: u8,
}

impl<'a> Frame<'a> {
    pub fn new(width: usize, height: usize, rgb: &'a [u8]) -> Self {
        Frame {
            width,
            height,
            rgb,
            white: 255,
        }
    }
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
    /// The centre slot, if the page has one, then the others; `None` is an empty one.
    pub free: Vec<Option<Held>>,
}

/// From a slot's corner to the foot of its count's line.
const TEXT: (usize, usize) = (10, 23);

/// A frame's bright line is at least this much lighter than the dark one inside it.
const FRAME_STEP: i32 = 20;
/// The same away from `HEIGHT`. In the owner's frames at 1080 the lines are as clear as at 1440.
const FRAME_STEP_ELSEWHERE: i32 = 10;

/// The part of every side of a frame that shows when nothing is in front of it; less with a group icon on its corner
/// (measured on Ritual: 0.84 or more).
const SHOWN: f32 = 0.9;
const SHOWN_ICON: f32 = 0.8;
/// A group icon stays within this many pixels of its slot's corner.
const ICON: usize = 26;

/// Blue minus red at a slot's inner edge: at least this with an item in it, at most `PLAIN` when empty.
/// Measured on the Currency page: 10 or more, and 0 or less.
const NAVY: i32 = 7;
const PLAIN: i32 = 2;

/// The blue of a slot's inner edge with an item in it. Measured on 13 pages: 29 to 32.
const NAVY_BLUE: f32 = 30.0;
/// A picture this little brighter or darker than normal is read as it is.
const NORMAL_LIGHT: std::ops::RangeInclusive<f32> = 0.85..=1.2;

/// An empty slot has nothing as light as this in it.
const EMPTY: u8 = 110;
/// The same on a page with no item to measure the light by: `EMPTY` in a picture four times as bright.
const EMPTY_UNMEASURED: u8 = 205;

/// A page is taken for the one in the picture when this part of its slots is in place.
const MIN_SHARE: f32 = 0.5;

/// From a slot's corner to its picture's.
const ART: usize = 3;
/// From the corner of a centre slot's picture to the foot of its count's line.
const CENTRE_TEXT: (usize, usize) = (7, 53);

impl Frame<'_> {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        self.rgb
            .get(i..i + 3)
            .map_or([0; 3], |c| [c[0], c[1], c[2]])
    }

    /// The same picture without this many of its first rows.
    fn without_rows(&self, rows: usize) -> Frame<'_> {
        Frame {
            rgb: &self.rgb[rows * self.width * 3..],
            ..*self
        }
    }

    fn light(&self, x: usize, y: usize) -> i32 {
        self.at(x, y).iter().map(|&c| i32::from(c)).sum::<i32>() / 3
    }

    /// How much of its frame each side of the slot shows at least: a bright line with a dark one just inside it.
    /// Away from `HEIGHT` the game puts each line on a whole pixel next to its place in the slot map.
    fn shown(&self, s: &Slot) -> f32 {
        let slack = usize::from(self.height != HEIGHT);
        self.sides(s, slack).into_iter().fold(1.0, f32::min)
    }

    /// How much of the left, right, top and bottom of its frame shows, at most `slack` pixels from its place.
    fn sides(&self, s: &Slot, slack: usize) -> [f32; 4] {
        let own = self.height == HEIGHT;
        let scale = self.height as f32 / HEIGHT as f32;
        let (left, top) = taken_at(scale, s.x, s.y);
        let (right, bottom) = taken_at(scale, s.x + s.w, s.y + s.h);
        let (gaps, step) = if own {
            (2..=2, FRAME_STEP)
        } else {
            (1..=scale.ceil() as usize + 1, FRAME_STEP_ELSEWHERE)
        };
        let light = |along: usize, across: usize, upright: bool| {
            let (x, y) = if upright {
                (across, along)
            } else {
                (along, across)
            };
            if x < self.width && y < self.height {
                self.light(x, y)
            } else {
                0
            }
        };
        // `inward` tells on which side of the line the dark one is.
        let side = |line: usize, from: usize, to: usize, upright: bool, inward: bool| {
            let places = from + 6..to - 6;
            (line - slack..=line + slack)
                .flat_map(|line| gaps.clone().map(move |gap| (line, gap)))
                .map(|(line, gap)| {
                    let dark = if inward { line + gap } else { line - gap };
                    let shows =
                        |&k: &usize| light(k, line, upright) - light(k, dark, upright) >= step;
                    places.clone().filter(shows).count() as f32 / places.len() as f32
                })
                .fold(0.0, f32::max)
        };
        [
            side(left, top, bottom, true, true),
            side(right, top, bottom, true, false),
            side(top, left, right, false, true),
            side(bottom, left, right, false, false),
        ]
    }

    /// The part of the page's slots whose frames are where the page has them.
    fn share(&self, page: &Page) -> f32 {
        page.slots.iter().filter(|s| self.uncovered(s)).count() as f32 / page.slots.len() as f32
    }

    /// How well the page's slots stand at their height, to the pixel.
    fn level(&self, page: &Page) -> f32 {
        let sides = page.slots.iter().map(|s| self.sides(s, 0));
        sides.map(|[_, _, top, bottom]| top + bottom).sum()
    }

    fn uncovered(&self, slot: &Slot) -> bool {
        self.shown(slot) >= if slot.icon { SHOWN_ICON } else { SHOWN }
    }

    /// How much bluer than red the slot's inner edge is: a held item sits on navy, an empty slot is plain dark.
    fn blueness(&self, slot: &Slot) -> i32 {
        self.edge(slot, |[r, _, b]| i32::from(b) - i32::from(r))
    }

    /// The middle value along the slot's inner edge.
    fn edge(&self, slot: &Slot, value: impl Fn([u8; 3]) -> i32) -> i32 {
        let across = (6..slot.w - 6).flat_map(|k| [(k, 5), (k, slot.h - 5)]);
        let down = (6..slot.h - 6).flat_map(|k| [(5, k), (slot.w - 5, k)]);
        let mut all: Vec<i32> = across
            .chain(down)
            .map(|(dx, dy)| value(self.at(slot.x + dx, slot.y + dy)))
            .collect();
        all.sort_unstable();
        all[all.len() / 2]
    }

    /// How many times as bright as normal the page's held slots are; `None` when it has none.
    fn light_of(&self, page: &Page) -> Option<f32> {
        let all = page.slots.iter().chain(page.free);
        let held = all.filter(|s| self.blueness(s) >= NAVY);
        let mut blue: Vec<i32> = held
            .map(|s| self.edge(s, |[_, _, b]| i32::from(b)))
            .collect();
        blue.sort_unstable();
        let blue = *blue.get(blue.len() / 2)?;
        Some(digits::linear(blue as f32) / digits::linear(NAVY_BLUE))
    }

    fn brightest(&self, slot: &Slot) -> u8 {
        (5..slot.h - 5)
            .flat_map(|dy| (5..slot.w - 5).map(move |dx| (dx, dy)))
            .filter(|&(dx, dy)| !slot.icon || dx >= ICON || dy >= ICON)
            .flat_map(|(dx, dy)| self.at(slot.x + dx, slot.y + dy))
            .max()
            .unwrap_or(0)
    }
}

/// The same picture's stash at another size: each new pixel is the mean of what it covers, or between its neighbors.
fn resized(frame: &Frame, scale: f32) -> Panel {
    /// For each new pixel, the old ones it is made of and their shares.
    fn shares(old: usize, new: usize, step: f32) -> Vec<Vec<(usize, f32)>> {
        let reach = step.max(1.0);
        (0..new)
            .map(|i| {
                let middle = (i as f32 + 0.5) * step - 0.5;
                let near = (middle - reach).ceil().max(0.0) as usize
                    ..=((middle + reach).floor() as usize).min(old - 1);
                let part = near.map(|k| (k, 1.0 - (k as f32 - middle).abs() / reach));
                let part: Vec<_> = part.filter(|p| p.1 > 0.0).collect();
                let all: f32 = part.iter().map(|p| p.1).sum();
                part.into_iter().map(|(k, p)| (k, p / all)).collect()
            })
            .collect()
    }
    let height = (frame.height as f32 * scale).round() as usize;
    let width = (frame.width as f32 * scale).round() as usize;
    let width = width.min((PANEL as f32 * height as f32 / HEIGHT as f32).ceil() as usize);
    let step = frame.height as f32 / height as f32;
    let columns = shares(frame.width, width, step);
    // First every old row at the new width, then the rows.
    let narrow: Vec<f32> = (0..frame.height)
        .flat_map(|y| columns.iter().map(move |part| (y, part)))
        .flat_map(|(y, part)| {
            part.iter().fold([0.0; 3], |sum, &(x, p)| {
                let c = frame.at(x, y);
                [0, 1, 2].map(|i| sum[i] + f32::from(c[i]) * p)
            })
        })
        .collect();
    let row = width * 3;
    let rows = shares(frame.height, height, step);
    let rgb = rows
        .iter()
        .flat_map(|part| (0..row).map(move |i| (part, i)))
        .map(|(part, i)| {
            let v: f32 = part.iter().map(|&(y, p)| narrow[y * row + i] * p).sum();
            v.round() as u8
        })
        .collect();
    Panel {
        width,
        height,
        rgb,
        white: frame.white,
    }
}

/// The same picture with its light divided by `light`.
fn dimmed(frame: &Frame, light: f32) -> Panel {
    let to: Vec<u8> = (0..=255u8)
        .map(|v| digits::srgb((digits::linear(f32::from(v)) / light).min(1.0)))
        .collect();
    Panel {
        width: frame.width,
        height: frame.height,
        rgb: frame.rgb.iter().map(|&v| to[usize::from(v)]).collect(),
        white: to[255],
    }
}

struct Panel {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
    white: u8,
}

impl Panel {
    fn frame(&self) -> Frame<'_> {
        Frame {
            width: self.width,
            height: self.height,
            rgb: &self.rgb,
            white: self.white,
        }
    }
}

/// One stash page in the picture.
struct View<'a> {
    taken: &'a Frame<'a>,
    /// The stash at `HEIGHT`, where the slot map fits.
    panel: &'a Frame<'a>,
    /// The counts, in the picture as taken.
    text: Text<'a>,
    /// The picture's height as a part of `HEIGHT`.
    scale: f32,
    /// An empty slot is darker than this.
    empty: u8,
}

impl<'a> View<'a> {
    fn new(taken: &'a Frame<'a>, panel: &'a Frame<'a>, page: &Page) -> Self {
        let scale = taken.height as f32 / HEIGHT as f32;
        let starts: Vec<_> = page
            .slots
            .iter()
            .chain(page.free)
            .filter(|s| taken.uncovered(s) && panel.blueness(s) >= NAVY)
            .map(|s| taken_at(scale, s.x + TEXT.0, s.y + TEXT.1))
            .collect();
        View {
            taken,
            panel,
            text: Text::new(taken, &starts),
            scale,
            empty: if starts.is_empty() {
                EMPTY_UNMEASURED
            } else {
                EMPTY
            },
        }
    }

    fn count(&self, slot: &Slot) -> Count {
        if !self.taken.uncovered(slot) {
            return Count::Unsure(Why::Covered);
        }
        match self.panel.blueness(slot) {
            NAVY.. => {}
            ..=PLAIN if self.panel.brightest(slot) < self.empty => return Count::Empty,
            _ => return Count::Unsure(Why::Unreadable),
        }
        let (right, _) = taken_at(self.scale, slot.x + slot.w - 5, 0);
        self.text.count(
            taken_at(self.scale, slot.x + TEXT.0, slot.y + TEXT.1),
            right,
        )
    }

    /// What a free slot holds; `None` when it is empty.
    fn free(&self, slot: &Slot, centre: bool) -> Option<Held> {
        let held = |found, count| Some(Held { found, count });
        if !self.taken.uncovered(slot) {
            return held(Found::Unknown, Count::Unsure(Why::Covered));
        }
        if self.panel.blueness(slot) <= PLAIN && self.panel.brightest(slot) < self.empty {
            return None;
        }
        if !centre {
            let size = if slot.w < 70 {
                Size::Small
            } else {
                Size::Normal
            };
            let count = self.count(slot);
            let found = art::find(self.panel, slot.x + ART, slot.y + ART, size, count);
            return held(found, count);
        }
        let (x, y) = (slot.x + (slot.w - 54) / 2, slot.y + (slot.h - 54) / 2);
        let (left, foot) = taken_at(self.scale, x + CENTRE_TEXT.0, y + CENTRE_TEXT.1);
        // An item that does not stack has no number here. Other numbers are drawn unlike the ones in `digits.bin`.
        let count = if self.text.ink(left, foot, None) {
            Count::Unsure(Why::Unreadable)
        } else {
            Count::Exact(1)
        };
        let found = art::find(self.panel, x, y, Size::Centre, count);
        held(found, count)
    }
}

/// Where a place in the slot map is in the picture as taken.
fn taken_at(scale: f32, x: usize, y: usize) -> (usize, usize) {
    let at = |v: usize| (v as f32 * scale).round() as usize;
    (at(x), at(y))
}

/// A copy of the stash at `HEIGHT`, unless the picture has that height.
fn at_height_of_the_map(frame: &Frame) -> Option<Panel> {
    (frame.height != HEIGHT).then(|| resized(frame, HEIGHT as f32 / frame.height as f32))
}

/// The page in the picture and what its slots hold. An error means the
/// picture as a whole cannot be read.
pub fn read(frame: &Frame) -> Result<Reads, String> {
    if frame.rgb.len() != frame.width * frame.height * 3 {
        return Err("the picture's size and data do not match".into());
    }
    if !HEIGHTS.contains(&frame.height) || frame.width < frame.height {
        return Err(format!(
            "The game window is {} by {}; it can be read from {} to {} pixels high, and not when it is higher than wide",
            frame.width,
            frame.height,
            HEIGHTS.start(),
            HEIGHTS.end()
        ));
    }
    // Above this shape the game adds side bars and the stash moves.
    if frame.width * 10 > frame.height * 24 {
        return Err("The game window is too wide to be read so far".into());
    }
    // In a folder, the slots are where the slot map has them once the folder's row is taken off.
    let row = FOLDER * frame.height as f32 / HEIGHT as f32;
    let lower = [row.floor(), row.ceil()].map(|rows| frame.without_rows(rows as usize));
    let (share, page, in_folder) = [(frame, false), (&lower[0], true), (&lower[1], true)]
        .into_iter()
        .flat_map(|(frame, in_folder)| PAGES.iter().map(move |p| (frame.share(p), p, in_folder)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("there are pages");
    // The row may be no whole number of pixels; the game rounds it one way or the other.
    let mut frame = match &lower {
        _ if !in_folder => frame,
        [less, more] if less.level(page) >= more.level(page) => less,
        [_, more] => more,
    };
    if share < MIN_SHARE {
        return Err("This stash tab cannot be read. Open another and press the key again.".into());
    }
    let dim;
    let undone;
    let first = at_height_of_the_map(frame);
    let light = first
        .as_ref()
        .map_or_else(|| frame.light_of(page), |p| p.frame().light_of(page));
    let copy = match light {
        Some(light) if !NORMAL_LIGHT.contains(&light) => {
            dim = dimmed(frame, light);
            undone = dim.frame();
            frame = &undone;
            at_height_of_the_map(frame)
        }
        _ => first,
    };
    let small = copy.as_ref().map(Panel::frame);
    let view = View::new(frame, small.as_ref().unwrap_or(frame), page);
    let fixed = page.slots.iter().map(|slot| Reading {
        name: slot.name,
        count: view.count(slot),
    });
    let centre = page.centre.iter().map(|s| view.free(s, true));
    let free = page.free.iter().map(|s| view.free(s, false));
    Ok(Reads {
        page: page.name,
        fixed: fixed.collect(),
        free: centre.chain(free).collect(),
    })
}

#[cfg(test)]
mod tests;
