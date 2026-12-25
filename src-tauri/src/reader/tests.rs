use super::Count::{Empty, Exact, Unsure};
use super::*;

/// What the owner's Currency page held on 2026-12-24. The digit patterns were learned from other pages only.
#[rustfmt::skip]
const TRUTH: [(&str, Count); 37] = [
    ("Orb of Transmutation", Exact(34)),
    ("Greater Orb of Transmutation", Exact(26)),
    ("Perfect Orb of Transmutation", Exact(10)),
    ("Orb of Augmentation", Exact(16)),
    ("Greater Orb of Augmentation", Exact(37)),
    ("Perfect Orb of Augmentation", Exact(16)),
    ("Regal Orb", Exact(97)),
    ("Greater Regal Orb", Exact(30)),
    ("Perfect Regal Orb", Exact(3)),
    ("Exalted Orb", Exact(197)),
    ("Greater Exalted Orb", Exact(11)),
    ("Perfect Exalted Orb", Exact(2)),
    ("Chaos Orb", Exact(43)),
    ("Greater Chaos Orb", Exact(29)),
    ("Perfect Chaos Orb", Exact(1)),
    ("Orb of Alchemy", Exact(57)),
    ("Vaal Orb", Exact(42)),
    ("Orb of Annulment", Exact(8)),
    ("Orb of Chance", Exact(9)),
    ("Fracturing Orb", Empty),
    ("Divine Orb", Exact(344)),
    ("Mirror of Kalandra", Empty),
    ("Hinekora's Lock", Empty),
    ("Lesser Jeweller's Orb", Exact(34)),
    ("Greater Jeweller's Orb", Exact(24)),
    ("Perfect Jeweller's Orb", Exact(4)),
    ("Artificer's Orb", Exact(16)),
    ("Arcanist's Etcher", Exact(56)),
    ("Armourer's Scrap", Exact(159)),
    ("Blacksmith's Whetstone", Exact(36)),
    ("Glassblower's Bauble", Exact(43)),
    ("Gemcutter's Prism", Exact(89)),
    ("Scroll of Wisdom", Exact(1930)),
    ("Transmutation Shard", Empty),
    ("Regal Shard", Exact(2)),
    ("Chance Shard", Exact(5)),
    ("Artificer's Shard", Exact(4)),
];

struct Picture {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Picture {
    fn blank() -> Self {
        Picture {
            width: 3440,
            height: 1440,
            rgb: vec![0; 3440 * 1440 * 3],
        }
    }

    /// The stash panel of the owner's frame, put back where it was in the game window.
    fn currency() -> Self {
        let mut p = Self::blank();
        p.paste(
            include_bytes!("../../../fixtures/screens/currency.png"),
            0,
            150,
        );
        p
    }

    fn paste(&mut self, png: &[u8], left: usize, top: usize) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgb);
        let row = info.width as usize * 3;
        for y in 0..info.height as usize {
            let at = ((top + y) * self.width + left) * 3;
            self.rgb[at..at + row].copy_from_slice(&buf[y * row..(y + 1) * row]);
        }
    }

    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, color: [u8; 3]) {
        for y in y..y + h {
            for x in x..x + w {
                let at = (y * self.width + x) * 3;
                self.rgb[at..at + 3].copy_from_slice(&color);
            }
        }
    }

    /// Changes the stash panel's colors; the rest of the window is not read.
    fn map(&self, f: impl Fn(usize, u8) -> u8) -> Self {
        let mut rgb = self.rgb.clone();
        for y in 150..1020 {
            let row = y * self.width * 3;
            for (i, v) in rgb.iter_mut().enumerate().skip(row).take(880 * 3) {
                *v = f(i, *v);
            }
        }
        Picture { rgb, ..*self }
    }

    fn frame(&self) -> Frame<'_> {
        Frame {
            width: self.width,
            height: self.height,
            rgb: &self.rgb,
        }
    }

    fn free(&self) -> Vec<Held> {
        read(&self.frame()).unwrap().free
    }

    fn page(&self) -> Result<(&'static str, Vec<Reading>), String> {
        read(&self.frame()).map(|r| (r.page, r.fixed))
    }

    fn read(&self) -> Result<Vec<Reading>, String> {
        self.page().map(|(_, readings)| readings)
    }
}

fn count_of(readings: &[Reading], name: &str) -> Count {
    readings.iter().find(|r| r.name == name).unwrap().count
}

/// Fails on a count that is neither right nor marked unsure. Returns how many were read.
fn no_wrong_count(readings: &[Reading], what: &str) -> usize {
    let mut read = 0;
    for (r, (name, truth)) in readings.iter().zip(TRUTH) {
        assert_eq!(r.name, name);
        if !matches!(r.count, Unsure(_)) {
            assert_eq!(r.count, truth, "{name}, {what}");
            read += 1;
        }
    }
    read
}

#[test]
fn reads_every_fixed_slot_of_the_owners_page() {
    let readings = Picture::currency().read().unwrap();
    let got: Vec<_> = readings.iter().map(|r| (r.name, r.count)).collect();
    assert_eq!(got, TRUTH);
}

/// Taken after the reader was finished, so nothing in it was tuned on this frame. The owner checked the first six of
/// these counts in game; the rest were read from the frame.
#[test]
fn reads_a_later_page_it_was_not_tuned_on() {
    let changed = [
        ("Divine Orb", 336),
        ("Scroll of Wisdom", 1890),
        ("Vaal Orb", 45),
        ("Armourer's Scrap", 163),
        ("Greater Jeweller's Orb", 22),
        ("Chaos Orb", 45),
        ("Greater Orb of Transmutation", 27),
        ("Perfect Orb of Transmutation", 11),
        ("Greater Orb of Augmentation", 38),
        ("Greater Chaos Orb", 28),
        ("Perfect Jeweller's Orb", 5),
        ("Arcanist's Etcher", 59),
        ("Blacksmith's Whetstone", 37),
        ("Glassblower's Bauble", 44),
    ];
    let truth = TRUTH.map(|(name, before)| {
        let now = changed.iter().find(|c| c.0 == name);
        (name, now.map_or(before, |c| Exact(c.1)))
    });
    let mut p = Picture::blank();
    p.paste(
        include_bytes!("../../../fixtures/screens/currency-2.png"),
        0,
        150,
    );
    let got: Vec<_> = p
        .read()
        .unwrap()
        .iter()
        .map(|r| (r.name, r.count))
        .collect();
    assert_eq!(got, truth);
}

/// The other pages' slots, cut from the owner's frames, and their counts row by row (`-` is empty). The counts were read
/// from the frames by Claude before this reader existed. The digit patterns were learned from these same frames, so
/// this shows that the slots are in place, not how the reader does on a page it has never seen.
const OTHER_PAGES: [(&str, &[u8], &str); 12] = [
    (
        "Abyss",
        include_bytes!("../../../fixtures/screens/abyss.png"),
        "- / - / - 16 2 / 1 3 - - / - 12 - / 1 - 2 2 1 1 - 2",
    ),
    (
        "Essence",
        include_bytes!("../../../fixtures/screens/essence.png"),
        "1 - 16 9 1 1 11 8 / - 1 15 14 - - 10 2 / 1 - 7 19 - - 21 7 / - - 18 11 - - 9 2 / 1 - 13 3 - 1 8 3 / - - 7 8 - - 14 3 / - 1 20 5 - - 1 - 21 6 / 1 2 12 4 - - - - 12 13 / 1 1 22 4 3 - - - 4 - / - - 4 4 - -",
    ),
    (
        "Runes",
        include_bytes!("../../../fixtures/screens/runes.png"),
        "2 1 24 7 1 20 - - 17 / 1 1 25 2 1 19 - 1 20 / - - 8 - - 9 - 1 17 / 1 - 10 1 - 18 - 2 8 / - - - - / - - - - 2 2 3 / - 3 1 1 1 - 1 1 1 / 1 4 1 - - - - - 3",
    ),
    (
        "Kalguuran Runes",
        include_bytes!("../../../fixtures/screens/kalguuran-runes.png"),
        "2 1 - 2 - - 3 - - / - 3 - - - - - - / 3 2 - 2 6 3 1 - 9 / 1 - - - - - - / - - 1 - - - - - - / - - 2 - / 1 - - - - - - / - - - - - - 2 -",
    ),
    (
        "Soul Cores",
        include_bytes!("../../../fixtures/screens/soul-cores.png"),
        "- - 1 - - 3 - - / - - 1 1 - - - - / - - - - - - - - / - - - - - - - / - - - - - - - / - - - - - - / - - - -",
    ),
    (
        "Idols",
        include_bytes!("../../../fixtures/screens/idols.png"),
        "- 1 2 2 1 2 - - / 2 - - 1 - - - / - - - 1 - - - / - - - - 1 - - / - 2 -",
    ),
    (
        "Ancient Augments",
        include_bytes!("../../../fixtures/screens/ancient-augments.png"),
        "- - - - / - - - - / - / - - - - / - - - -",
    ),
    (
        "Ritual",
        include_bytes!("../../../fixtures/screens/ritual.png"),
        "- / 1 5 / 17 15 6 - - 2 / 4 - - - / - - - 16 2 - / - 1 / - 14 - - - -",
    ),
    (
        "Delirium",
        include_bytes!("../../../fixtures/screens/delirium.png"),
        "- - / - / 15 7 5 1 - 1 / 2 3 - - / - - - - - - / - - - - / - - - - - -",
    ),
    (
        "Expedition",
        include_bytes!("../../../fixtures/screens/expedition.png"),
        "54 4 - - 2 / 34K 40 - / 25 12 10 - / - - - 3 9 7 11 / 2 - - 1 - - / 1 9 5 2",
    ),
    (
        "Breach",
        include_bytes!("../../../fixtures/screens/breach.png"),
        "- - / 2 - - - - - / - - 5 - - - - / - - - - - - / - - - - - - -",
    ),
    (
        "Fragments",
        include_bytes!("../../../fixtures/screens/fragments.png"),
        "- - - / 402 - - / 5 - - - - - / - - 1",
    ),
];

#[test]
fn knows_every_page_and_reads_its_slots() {
    for (name, png, counts) in OTHER_PAGES {
        let mut p = Picture::blank();
        p.paste(png, 0, 150);
        let (page, readings) = p.page().unwrap();
        assert_eq!(page, name);
        let got: Vec<_> = readings.iter().map(|r| r.count).collect();
        let truth: Vec<_> = counts
            .split_whitespace()
            .filter(|c| *c != "/")
            .map(|c| match c {
                "-" => Empty,
                "34K" => Exact(34_000),
                c => Exact(c.parse().unwrap()),
            })
            .collect();
        assert_eq!(got, truth, "{name}");
    }
}

/// What the free slots held, by eye: a reliquary key in the centre, then the makings of forgemarks and bloodmarks.
#[test]
fn a_free_slot_is_known_by_its_art_and_an_unpriced_item_is_not_guessed() {
    let held = |found, count| Held {
        found,
        count: Exact(count),
    };
    let mut truth = vec![held(Found::Item("Twilight Reliquary Key"), 1)];
    truth.extend(
        [
            ("Auric Gold", 1),
            ("Sanguine Iron", 2),
            ("Crimson Iron", 3),
            ("Bloodvial of Sevira", 1),
            ("Bloodvial of Rithva", 1),
            ("Bloodvial of Komaki", 1),
            ("Bloodvial of Eldra", 1),
        ]
        .map(|(name, n)| held(Found::Item(name), n)),
    );
    assert_eq!(Picture::currency().free(), truth);

    let (_, png, _) = OTHER_PAGES.iter().find(|p| p.0 == "Essence").unwrap();
    let mut p = Picture::blank();
    p.paste(png, 0, 150);
    // The centre item is not priced; its 79 is drawn in a way the reader does not know.
    let truth = [
        Held {
            found: Found::Unknown,
            count: Unsure(Why::Unreadable),
        },
        held(Found::Item("Preserved Jawbone"), 1),
    ];
    assert_eq!(p.free(), truth);
}

#[test]
fn empty_free_slots_are_left_out() {
    let (_, png, _) = OTHER_PAGES.iter().find(|p| p.0 == "Delirium").unwrap();
    let mut p = Picture::blank();
    p.paste(png, 0, 150);
    assert_eq!(p.free(), []);
}

/// Every held fixed slot is a free slot whose item is known.
#[test]
fn no_known_item_is_taken_for_another() {
    let (mut named, mut asked) = (0, 0);
    let mut check = |p: &Picture, page: &Page| {
        for slot in page.slots.iter().filter(|s| s.w >= 68) {
            if !matches!(p.frame().count(slot), Exact(_)) {
                continue;
            }
            let size = if slot.w < 70 {
                Size::Small
            } else {
                Size::Normal
            };
            match art::find(&p.frame(), slot.x + ART, slot.y + ART, size) {
                Found::Item(name) => {
                    assert_eq!(name, slot.name);
                    named += 1;
                }
                Found::OneOf(names) => {
                    assert!(names.contains(&slot.name), "{}: {names:?}", slot.name);
                    asked += 1;
                }
                Found::Unknown => panic!("{} is not known", slot.name),
            }
        }
    };
    check(&Picture::currency(), &PAGES[0]);
    for (name, png, _) in OTHER_PAGES {
        let mut p = Picture::blank();
        p.paste(png, 0, 150);
        check(&p, PAGES.iter().find(|page| page.name == name).unwrap());
    }
    println!("{named} named, {asked} asked");
    assert!(named > 2 * asked, "{named} named, {asked} asked");
}

#[test]
fn a_page_names_each_item_once() {
    for page in &PAGES {
        let names: std::collections::HashSet<_> = page.slots.iter().map(|s| s.name).collect();
        assert_eq!(names.len(), page.slots.len(), "{}", page.name);
    }
}

#[test]
fn a_shortened_count_is_taken_in_thousands() {
    let mut p = Picture::currency();
    // The real "34K" from the Expedition page, over the Regal Shard's 2.
    p.paste(
        include_bytes!("../../../fixtures/screens/34k.png"),
        365,
        737,
    );
    assert_eq!(count_of(&p.read().unwrap(), "Regal Shard"), Exact(34_000));
}

/// The real "35.2K" from the owner's Expedition page of 2026-12-25, over the Regal Shard's 2.
#[test]
fn a_real_count_with_a_point_is_read() {
    let slot = PAGES[0]
        .slots
        .iter()
        .find(|s| s.name == "Regal Shard")
        .unwrap();
    let mut p = Picture::currency();
    p.paste(
        include_bytes!("../../../fixtures/screens/35.2k.png"),
        slot.x + 6,
        slot.y + 5,
    );
    assert_eq!(count_of(&p.read().unwrap(), "Regal Shard"), Exact(35_200));
}

/// Drawn from the digit patterns, with points of several sizes; the real one is 2 wide.
#[test]
fn a_shortened_count_with_a_point_is_read_or_unsure_but_never_wrong() {
    let slot = PAGES[0]
        .slots
        .iter()
        .find(|s| s.name == "Regal Shard")
        .unwrap();
    let clean = Picture::currency();
    let read = |text: &str, dot: usize| {
        let mut p = Picture {
            rgb: clean.rgb.clone(),
            ..clean
        };
        let (mut x, y) = (slot.x + TEXT.0, slot.y + TEXT.1);
        p.fill(x - 2, y, 58, TEXT_ROWS, [10, 14, 40]);
        for c in text.chars() {
            if c == '.' {
                p.fill(x, y + 14 - dot, dot + 2, dot + 2, [0; 3]);
                p.fill(x + 1, y + 15 - dot, dot, dot, [0xfe; 3]);
                x += dot + 1;
                continue;
            }
            let glyph = glyphs().iter().find(|g| g.symbol == c).unwrap();
            for &(dx, dy, gray) in &glyph.pixels {
                p.fill(x + dx, y + dy, 1, 1, [gray; 3]);
            }
            x += glyph.width - 1;
        }
        p.frame().count(slot)
    };
    for dot in 2..=4 {
        assert_eq!(read("35.2K", dot), Exact(35_200), "point of {dot}");
        assert_eq!(read("1.9K", dot), Exact(1_900), "point of {dot}");
        assert_eq!(read("10.1K", dot), Exact(10_100), "point of {dot}");
        // Not a count in thousands, or a mark between thousands and not a point.
        for text in ["35.2", "35.K", "1.234K", "1.2.3K"] {
            let count = read(text, dot);
            assert!(matches!(count, Unsure(_)), "{text}, {dot}: {count:?}");
        }
    }
    assert_eq!(read("352K", 2), Exact(352_000));
    assert!(matches!(read("34K5", 2), Unsure(_)));
}

#[test]
fn a_covered_slot_is_unsure_and_the_rest_are_still_read() {
    let mut p = Picture::currency();
    // A tooltip-sized black box over the right part of Orb of Annulment and all of Divine Orb.
    p.fill(520, 190, 80, 190, [0, 0, 0]);
    p.fill(490, 285, 40, 95, [0, 0, 0]);
    let readings = p.read().unwrap();
    assert_eq!(
        count_of(&readings, "Orb of Annulment"),
        Unsure(Why::Covered)
    );
    assert_eq!(count_of(&readings, "Divine Orb"), Unsure(Why::Covered));
    assert_eq!(no_wrong_count(&readings, "box"), 35);
}

/// The bars are narrower than the narrowest digit. Not covered, and a real limit: a last 1 is so thin that a bar over
/// its stem leaves "11" reading as 1. That is why `Frame` must come without the mouse pointer.
#[test]
fn a_partly_hidden_digit_never_leaves_a_shorter_count() {
    let clean = Picture::currency();
    for color in [[0, 0, 0], [120, 90, 60], [255, 255, 255]] {
        for left in 0..44 {
            let mut p = Picture {
                rgb: clean.rgb.clone(),
                ..clean
            };
            for s in PAGES[0]
                .slots
                .iter()
                .filter(|s| s.name != "Greater Exalted Orb")
            {
                p.fill(s.x + 6 + left, s.y + 6, 4, 24, color);
            }
            no_wrong_count(&p.read().unwrap(), &format!("{color:?} bar at {left}"));
        }
    }
}

/// Byte index, value and strength from 0 to 1, to the new value.
type Change<'a> = &'a (dyn Fn(usize, f32, f32) -> f32 + Sync);

#[test]
fn a_changed_picture_never_gives_a_wrong_count() {
    let clean = Picture::currency();
    let row = clean.width * 3;
    let at = |i: usize, back: usize| f32::from(clean.rgb[i.saturating_sub(back)]);
    let changes: [(&str, Change); 6] = [
        ("darker", &|_, v, k| v * (1.0 - 0.8 * k)),
        ("washed out", &|_, v, k| v * (1.0 - k / 2.0) + 64.0 * k),
        ("gamma", &|_, v, k| 255.0 * (v / 255.0).powf(1.0 + k)),
        ("smeared sideways", &|i, v, k| {
            v * (1.0 - k / 2.0) + at(i, 3) * k / 2.0
        }),
        ("smeared down", &|i, v, k| {
            v * (1.0 - k / 2.0) + at(i, row) * k / 2.0
        }),
        ("noise", &|i, v, k| {
            let r = (i as u32).wrapping_mul(2_654_435_761).rotate_left(13);
            v + ((r.wrapping_mul(2_246_822_519) >> 24) as f32 - 128.0) * k
        }),
    ];
    std::thread::scope(|s| {
        for (what, change) in changes {
            let clean = &clean;
            s.spawn(move || {
                let read: Vec<usize> = (1..=8)
                    .map(|step| {
                        let k = step as f32 / 8.0;
                        let p = clean.map(|i, v| change(i, f32::from(v), k) as u8);
                        // A page too changed to be known as the Currency page is refused, which is safe too.
                        p.read().map_or(0, |r| no_wrong_count(&r, what))
                    })
                    .collect();
                println!("{what}, slightly to heavily: {read:?} of 37 read");
            });
        }
    });
}

#[test]
fn refuses_what_it_was_not_measured_for() {
    assert!(Picture::blank()
        .read()
        .unwrap_err()
        .contains("cannot be read"));
    let mut p = Picture::currency();
    p.height = 1080;
    p.rgb.truncate(p.width * p.height * 3);
    assert!(p.read().unwrap_err().contains("1440"));
    p.rgb.pop();
    assert!(p.read().is_err());
}
