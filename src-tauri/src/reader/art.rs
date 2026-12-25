//! Which item a free slot holds, by comparing its art with the picture of every item poe.ninja prices.
//!
//! The game draws a picture at one exact size for each kind of slot. `art.bin` holds every picture as drawn at those
//! sizes, on the navy of a held slot, every second pixel both ways; `art.txt` holds the names, one picture a line.

use super::{Count, Frame};

const NAVY: [u8; 3] = [5, 5, 30];
const PIXELS: &[u8] = include_bytes!("art.bin");
/// One picture at all three sizes.
const RECORD: usize = (35 * 35 + 32 * 32 + 27 * 27) * 3;

/// How far off a picture may be, 0 to 1. Measured on 194 held slots and 18 with items poe.ninja does not price:
/// the right picture is at most 0.46 off and in nine of ten slots under 0.35; for the unpriced ones the nearest picture
/// is 0.70 off or more.
const KNOWN: f32 = 0.55;
const SURE: f32 = 0.35;
/// Pictures this close to the best one could also be it. Measured: the one time the best was wrong, the right one was
/// 1.05 times as far.
const RIVAL: f32 = 1.12;
/// With every other picture this much further off, a known one is sure. Measured on the saved frames: the right picture was
/// the nearest each time the next one was 1.4 times as far or more, and at 1080 in all 159 slots whose item is known.
const CLEAR: f32 = 1.4;

/// How a kind of slot draws its item.
#[derive(Clone, Copy)]
pub(super) enum Size {
    /// 70 pixels, in the 75-pixel slots.
    Normal,
    /// 63 pixels, in Essence's 68-pixel slots.
    Small,
    /// 54 pixels, in the large centre slots.
    Centre,
}

impl Size {
    /// Pixels kept along a side, and where this size starts in a record.
    fn kept(self) -> (usize, usize) {
        match self {
            Size::Normal => (35, 0),
            Size::Small => (32, 35 * 35 * 3),
            Size::Centre => (27, (35 * 35 + 32 * 32) * 3),
        }
    }

    /// Whether the count, which ends at `end`, or a tier mark can be here.
    fn written(self, end: usize, x: usize, y: usize) -> bool {
        match self {
            Size::Normal => (y < 27 && x < end) || (y >= 46 && x >= 42),
            Size::Small => (y < 27 && x < end) || (y >= 39 && x >= 35),
            Size::Centre => y >= 34 && x < 40,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Item(&'static str),
    /// Too close to call, or too far off to be sure of: the likeliest first.
    OneOf(Vec<&'static str>),
    /// Nothing poe.ninja prices.
    Unknown,
}

/// Every picture and how far off it is, the nearest first.
fn ranked(
    frame: &Frame,
    left: usize,
    top: usize,
    size: Size,
    count: Count,
) -> Vec<(f32, &'static str)> {
    let (side, start) = size.kept();
    // A digit is 12.5 wide at most. Of an unsure count the length is not known, and few are longer than three.
    let end = match count {
        Count::Exact(n) if n < 10_000 => 9 + 13 * n.max(1).to_string().len(),
        Count::Exact(_) => 61,
        _ => 46,
    };
    let seen: Vec<Vec<(usize, [u8; 3])>> = (0..9)
        .map(|shift| {
            let (x0, y0) = (left + shift % 3 - 1, top + shift / 3 - 1);
            (0..side * side)
                .map(|i| (i, i % side * 2, i / side * 2))
                .filter(|&(_, x, y)| !size.written(end, x, y))
                .map(|(i, x, y)| (start + i * 3, frame.at(x0 + x, y0 + y)))
                .collect()
        })
        .collect();
    let apart = |a: &[u8], b: &[u8; 3]| -> u32 {
        a.iter()
            .zip(b)
            .map(|(a, b)| u32::from(a.min(&frame.white).abs_diff(*b)))
            .sum()
    };
    let there: Vec<u32> = seen
        .iter()
        .map(|s| s.iter().map(|(_, c)| apart(c, &NAVY)).sum())
        .collect();
    let mut all: Vec<(f32, &'static str)> = PIXELS
        .as_chunks::<RECORD>()
        .0
        .iter()
        .zip(include_str!("art.txt").lines())
        .map(|(picture, names)| {
            let pixel = |at: usize| &picture[at..at + 3];
            let drawn: u32 = seen[0].iter().map(|&(at, _)| apart(pixel(at), &NAVY)).sum();
            let off = seen.iter().zip(&there).map(|(s, &there)| {
                let off: u32 = s.iter().map(|(at, c)| apart(pixel(*at), c)).sum();
                off as f32 / drawn.max(there).max(1) as f32
            });
            (off.fold(f32::MAX, f32::min), names)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// The item whose picture has its top left corner within a pixel of `left`, `top`.
pub(super) fn find(frame: &Frame, left: usize, top: usize, size: Size, count: Count) -> Found {
    let all = ranked(frame, left, top, size, count);
    let best = all[0].0;
    if best > KNOWN {
        return Found::Unknown;
    }
    let names: Vec<_> = all
        .iter()
        .take_while(|(off, _)| *off <= best * RIVAL)
        .flat_map(|(_, names)| names.split('\t'))
        .collect();
    match names[..] {
        [name] if best <= SURE || all[1].0 >= best * CLEAR => Found::Item(name),
        _ => Found::OneOf(names),
    }
}
