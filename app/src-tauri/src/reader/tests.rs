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

#[derive(Clone)]
struct Picture {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Picture {
    fn blank() -> Self {
        Self::blank_at(HEIGHT)
    }

    fn blank_at(height: usize) -> Self {
        let width = height * 43 / 18;
        Picture {
            width,
            height,
            rgb: vec![0; width * height * 3],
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

    /// Writes a count into a slot as the game does, in a picture at this part of `HEIGHT`.
    fn write(&mut self, slot: &Slot, text: &str, scale: f32) {
        let (left, foot) = taken_at(scale, slot.x + TEXT.0, slot.y + TEXT.1);
        let long = |v: f32| (v * scale) as usize;
        self.fill(
            left - long(3.0),
            foot - long(18.0),
            long(60.0),
            long(21.0),
            [10, 14, 40],
        );
        self.draw(left, foot, text);
    }

    /// Only the characters, over what is there.
    fn draw(&mut self, left: usize, foot: usize, text: &str) {
        let glyphs = digits::drawn(self.height);
        // Every outline is under every character, or a narrow one would lose its edge to the next.
        for outline in [true, false] {
            let mut at = left as f32;
            for c in text.chars() {
                let glyph = glyphs.iter().find(|g| g.symbol == c).unwrap();
                for &(dx, dy, gray) in glyph.pixels.iter().filter(|p| (p.2 == 0) == outline) {
                    let x = (at.round() as usize).strict_add_signed(dx as isize);
                    self.fill(x, foot.strict_add_signed(dy as isize), 1, 1, [gray; 3]);
                }
                at += glyph.advance;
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
        Frame::new(self.width, self.height, &self.rgb)
    }

    /// What the free slots hold, without the empty ones.
    fn free(&self) -> Vec<Held> {
        let free = read(&self.frame()).unwrap().free;
        free.into_iter().flatten().collect()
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
fn an_empty_free_slot_keeps_its_place() {
    let (_, png, _) = OTHER_PAGES.iter().find(|p| p.0 == "Delirium").unwrap();
    let mut p = Picture::blank();
    p.paste(png, 0, 150);
    let free = read(&p.frame()).unwrap().free;
    let page = PAGES.iter().find(|p| p.name == "Delirium").unwrap();
    assert_eq!(page.slots.len() + free.len(), page.places().count());
    assert!(free.iter().all(Option::is_none));

    // By eye: the key in the centre, then two rows of seven.
    let free = read(&Picture::currency().frame()).unwrap().free;
    let held = free.iter().map(|h| if h.is_some() { 'x' } else { '.' });
    assert_eq!(held.collect::<String>(), "xx.x...x...xxxx");
}

/// Every held fixed slot is a free slot whose item is known.
#[test]
fn no_known_item_is_taken_for_another() {
    let (mut named, mut asked) = (0, 0);
    let mut check = |p: &Picture, page: &Page| {
        for slot in page.slots.iter().filter(|s| s.w >= 68) {
            let frame = p.frame();
            let count = View::new(&frame, &frame, page).count(slot);
            if !matches!(count, Exact(_)) {
                continue;
            }
            let size = if slot.w < 70 {
                Size::Small
            } else {
                Size::Normal
            };
            match art::find(&p.frame(), slot.x + ART, slot.y + ART, size, count) {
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

/// `glyphs.txt` is what the game was measured to draw at 1440; the drawn patterns stand in for it.
#[test]
fn the_drawn_digits_are_the_games_own() {
    let mut measured: Vec<(char, Vec<Vec<Option<u8>>>)> = Vec::new();
    for line in include_str!("glyphs.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        if line.len() == 1 {
            measured.push((line.chars().next().unwrap(), Vec::new()));
        } else {
            let row = line.split(' ').map(|c| u8::from_str_radix(c, 16).ok());
            measured.last_mut().unwrap().1.push(row.collect());
        }
    }
    assert_eq!(measured.len(), 11);
    for (symbol, rows) in measured {
        let glyph = digits::drawn(HEIGHT)
            .iter()
            .find(|g| g.symbol == symbol)
            .unwrap();
        // The measured K was cut a column later than the digits.
        let left = i32::from(symbol == 'K');
        let (mut same, mut off) = (0, 0);
        for &(dx, dy, gray) in &glyph.pixels {
            let row = usize::try_from(dy + 16).ok().and_then(|y| rows.get(y));
            let cell = row.and_then(|r| r.get(usize::try_from(dx - left).ok()?));
            match cell {
                Some(Some(seen)) if seen.abs_diff(gray) <= digits::TOLERANCE => same += 1,
                Some(Some(_)) => off += 1,
                _ => {}
            }
        }
        assert!(
            off <= 1 && same > 60,
            "{symbol}: {same} the same, {off} off"
        );
    }
}

/// Every size of the font, written with the patterns themselves: a point is never passed over, and no digit is taken for
/// another.
#[test]
fn a_written_count_is_read_at_every_height() {
    let page = &PAGES[0];
    let slot = page.slots.iter().find(|s| s.name == "Regal Shard").unwrap();
    let check = |height: usize| {
        let scale = height as f32 / HEIGHT as f32;
        let mut p = Picture::blank_at(height);
        let mut read = |text: &str| {
            p.write(slot, text, scale);
            let start = taken_at(scale, slot.x + TEXT.0, slot.y + TEXT.1);
            let (right, _) = taken_at(scale, slot.x + slot.w - 5, 0);
            Text::new(&p.frame(), &[start]).count(start, right)
        };
        for n in [9999]
            .into_iter()
            .chain(0..100)
            .chain((100..10_000).step_by(319))
        {
            assert_eq!(read(&n.to_string()), Exact(n), "{height}");
        }
        for (text, n) in [
            ("35.2K", 35_200),
            ("1.9K", 1_900),
            ("10.1K", 10_100),
            ("352K", 352_000),
        ] {
            assert_eq!(read(text), Exact(n), "{text} at {height}");
        }
        // Not a count in thousands, or a mark between thousands and not a point.
        for text in ["35.2", "35.K", "1.234K", "1.2.3K", "34K5"] {
            let count = read(text);
            assert!(matches!(count, Unsure(_)), "{text} at {height}: {count:?}");
        }
    };
    let heights: Vec<_> = HEIGHTS.step_by(24).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for part in 0..threads {
            let (check, heights) = (&check, &heights);
            s.spawn(move || {
                heights
                    .iter()
                    .skip(part)
                    .step_by(threads)
                    .for_each(|&h| check(h))
            });
        }
    });
}

/// The big slot's number is not read, only noticed; one that goes unnoticed would count as a single item.
#[test]
fn a_number_in_the_centre_slot_is_noticed_at_every_height() {
    let slot = PAGES[0].centre.as_ref().unwrap();
    let clean = Picture::currency();
    std::thread::scope(|s| {
        for height in [900, 1080, 1200, 1440, 1600, 1800, 2160, 2880] {
            let clean = &clean;
            s.spawn(move || {
                let page = at_height(clean, height, (43, 18));
                let count = |p: &Picture| read(&p.frame()).unwrap().free[0].as_ref().unwrap().count;
                assert_eq!(count(&page), Exact(1), "no number at {height}");
                let (x, y) = (slot.x + (slot.w - 54) / 2, slot.y + (slot.h - 54) / 2);
                let scale = height as f32 / HEIGHT as f32;
                let (left, foot) = taken_at(scale, x + CENTRE_TEXT.0, y + CENTRE_TEXT.1);
                for text in ["2", "7", "10", "11", "14", "17", "79"] {
                    let mut p = Picture {
                        rgb: page.rgb.clone(),
                        ..page
                    };
                    p.draw(left, foot, text);
                    assert_eq!(count(&p), Unsure(Why::Unreadable), "{text} at {height}");
                }
            });
        }
    });
}

/// The light is measured on free slots too, for a page whose own slots are all empty.
#[test]
fn in_hdr_a_page_with_only_free_slots_held_reads_the_same() {
    let mut p = Picture::currency();
    for slot in PAGES[0].slots {
        p.fill(slot.x + 4, slot.y + 4, slot.w - 8, slot.h - 8, [12; 3]);
    }
    let truth = read(&p.frame()).unwrap();
    assert!(truth.fixed.iter().all(|r| r.count == Empty));
    assert!(truth.free.iter().flatten().count() >= 7);
    for times in [1.5, 2.7, 3.5] {
        let bright = Picture {
            rgb: p.rgb.iter().map(|&v| brighter(v, times)).collect(),
            ..p
        };
        assert_eq!(read(&bright.frame()).unwrap().free, truth.free, "{times}");
    }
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
    p.height = 600;
    p.rgb.truncate(p.width * p.height * 3);
    assert!(p.read().unwrap_err().contains("600"));
    p.rgb.pop();
    assert!(p.read().is_err());
}

/// The owner's frames of 2026-12-25 with the game at 1920x1080, all but Essence. The counts were read from the frames by
/// Claude before looking at the reader's, and nothing about the digits was learned from these frames.
const PAGES_AT_1080: [(&str, &[u8], &str); 12] = [
    (
        "Currency",
        include_bytes!("../../../fixtures/screens/1080/currency.png"),
        "34 51 14 15 59 18 99 32 3 331 18 2 113 32 1 71 78 11 12 - 387 - - 34 28 5 16 64 195 37 47 97 1890 - 2 6 4",
    ),
    (
        "Fragments",
        include_bytes!("../../../fixtures/screens/1080/fragments.png"),
        "- - - 445 - - 5 - - - - - - - 1",
    ),
    (
        "Abyss",
        include_bytes!("../../../fixtures/screens/1080/abyss.png"),
        "- - - 25 2 1 5 - - - 14 - 2 2 2 2 3 1 - 3",
    ),
    (
        "Runes",
        include_bytes!("../../../fixtures/screens/1080/runes.png"),
        "2 1 24 7 1 20 - - 17 1 1 25 2 1 19 - 1 20 - - 8 - - 9 - 1 17 1 - 10 1 - 18 - 2 8 - - - - - - - - 2 3 4 - 3 1 1 1 - 1 1 2 1 5 1 - - - 1 - 3",
    ),
    (
        "Kalguuran Runes",
        include_bytes!("../../../fixtures/screens/1080/kalguuran-runes.png"),
        "2 1 - 2 - - 3 - - - 3 - - - - - - 5 2 - 2 6 3 1 - 9 1 - - - - - - - - 1 - - - - - - - - 2 - 1 - - - - - - - - - - - - 2 -",
    ),
    (
        "Soul Cores",
        include_bytes!("../../../fixtures/screens/1080/soul-cores.png"),
        "- - 1 - - 3 - - - - 1 1 - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -",
    ),
    (
        "Idols",
        include_bytes!("../../../fixtures/screens/1080/idols.png"),
        "- 1 2 2 1 2 - - 2 - - 1 - - - - - - 1 - - - - - - - 1 - - - 2 1",
    ),
    (
        "Ancient Augments",
        include_bytes!("../../../fixtures/screens/1080/ancient-augments.png"),
        "- - - - - - - - - - - - - - - - -",
    ),
    (
        "Ritual",
        include_bytes!("../../../fixtures/screens/1080/ritual.png"),
        "- 1 5 17 17 6 - - 2 4 - - - - - - 17 2 - - 1 - 17 - - - -",
    ),
    (
        "Delirium",
        include_bytes!("../../../fixtures/screens/1080/delirium.png"),
        "- - - 15 12 6 1 1 1 2 5 - - - - - - - - - - - - - - - - - -",
    ),
    (
        "Expedition",
        include_bytes!("../../../fixtures/screens/1080/expedition.png"),
        "57 4 - - 2 36K 43 - 25 12 11 - - - - 4 10 8 12 2 - - 1 - - 2 10 7 2",
    ),
    (
        "Breach",
        include_bytes!("../../../fixtures/screens/1080/breach.png"),
        "- - 2 - - - - - - - 5 - - - - - - - - - - - - - - - - -",
    ),
];

#[test]
fn reads_the_games_own_pages_at_1080() {
    for (name, png, counts) in PAGES_AT_1080 {
        let mut p = Picture::blank_at(1080);
        p.paste(png, 0, 113);
        let reads = read(&p.frame()).unwrap();
        assert_eq!(reads.page, name);
        let got: Vec<_> = reads.fixed.iter().map(|r| r.count).collect();
        let truth: Vec<_> = counts
            .split(' ')
            .map(|c| match (c, c.strip_suffix('K')) {
                ("-", _) => Empty,
                (_, Some(thousands)) => Exact(thousands.parse::<u32>().unwrap() * 1000),
                _ => Exact(c.parse().unwrap()),
            })
            .collect();
        assert_eq!(got, truth, "{name}");
        if name == "Currency" {
            // The centre holds a jewel, which poe.ninja does not price. The last three differ only in their tops, which
            // stand partly behind the count.
            let free = reads.free.iter().flatten().map(|h| h.found.clone());
            let truth = [
                "?",
                "Auric Gold",
                "Sanguine Iron",
                "Crimson Iron",
                "Bloodvial of Sevira",
                "Bloodvial of Rithva",
                "Bloodvial of Komaki",
                "Bloodvial of Eldra",
            ];
            let truth = truth.map(|name| match name {
                "?" => Found::Unknown,
                name => Found::Item(name),
            });
            assert_eq!(free.collect::<Vec<_>>(), truth);
        }
    }
}

/// The owner's screenshot of 2026-12-28, of a tab in a folder. The tool that took it changed its colors: the white of the
/// counts is 224 and not 255. So it shows where the slots are and which are empty, and a count may be unsure, not wrong.
#[test]
fn finds_the_slots_of_the_games_own_tab_in_a_folder() {
    let mut p = Picture::blank();
    p.paste(
        include_bytes!("../../../fixtures/screens/delirium-in-folder.png"),
        0,
        150 + 47,
    );
    let reads = read(&p.frame()).unwrap();
    assert_eq!(reads.page, "Delirium");
    let truth = "- - - 17 36 27 7 4 3 9 13 1 - - 2 1 - - - 2 - - - 5 - - 1 - -";
    assert_eq!(reads.fixed.len(), truth.split(' ').count());
    for (r, truth) in reads.fixed.iter().zip(truth.split(' ')) {
        match truth.parse() {
            Ok(n) => assert!(
                [Exact(n), Unsure(Why::Unreadable)].contains(&r.count),
                "{r:?}"
            ),
            Err(_) => assert_eq!(r.count, Empty, "{}", r.name),
        }
    }
    assert!(reads.free.iter().all(Option::is_none));
}

/// Not the game's own pictures: the other tabs, moved down as the one in a folder is. Away from `HEIGHT` the place falls
/// between two pixels, and which one the game takes is not known, so both are tried.
#[test]
fn every_page_in_a_folder_reads_the_same() {
    let at_1440 = std::iter::once(Picture::currency()).chain(OTHER_PAGES.iter().map(|page| {
        let mut p = Picture::blank();
        p.paste(page.1, 0, 150);
        p
    }));
    let at_1080 = PAGES_AT_1080.iter().map(|page| {
        let mut p = Picture::blank_at(1080);
        p.paste(page.1, 0, 113);
        p
    });
    let moved = at_1440
        .map(|p| (p, 47))
        .chain(at_1080.flat_map(|p| [(p.clone(), 35), (p, 36)]));
    for (p, down) in moved {
        let truth = read(&p.frame()).unwrap();
        let mut rgb = vec![0; down * p.width * 3];
        rgb.extend(&p.rgb[..p.rgb.len() - rgb.len()]);
        let lower = Picture { rgb, ..p };
        let what = format!("{} at {}, {down} lower", truth.page, lower.height);
        let got = read(&lower.frame()).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(got.page, truth.page, "{what}");
        assert_eq!(got.fixed, truth.fixed, "{what}");
        assert_eq!(got.free, truth.free, "{what}");
    }
}

/// Not the game's own picture: a 1440 one drawn at another height, with each count written again as the font gives it there.
fn at_height(clean: &Picture, height: usize, wide: (usize, usize)) -> Picture {
    let scale = height as f32 / HEIGHT as f32;
    let truth = read(&clean.frame()).unwrap();
    let small = resized(&clean.frame(), scale);
    let width = height * wide.0 / wide.1;
    let mut p = Picture {
        width,
        height,
        rgb: vec![0; width * height * 3],
    };
    let row = small.width.min(width) * 3;
    for y in 0..height {
        let (from, to) = (y * small.width * 3, y * width * 3);
        p.rgb[to..to + row].copy_from_slice(&small.rgb[from..from + row]);
    }
    let page = PAGES.iter().find(|p| p.name == truth.page).unwrap();
    for (slot, r) in page.slots.iter().zip(&truth.fixed) {
        match r.count {
            Exact(n) if n >= 10_000 => p.write(slot, &format!("{}K", n / 1000), scale),
            Exact(n) => p.write(slot, &n.to_string(), scale),
            _ => {}
        }
    }
    p
}

/// It shows that the reader follows the size, not that the game draws its stash this way at that size.
#[test]
fn a_page_drawn_at_another_height_reads_the_same() {
    let pages: Vec<_> = std::iter::once(Picture::currency())
        .chain(OTHER_PAGES.iter().map(|(_, png, _)| {
            let mut p = Picture::blank();
            p.paste(png, 0, 150);
            p
        }))
        .collect();
    std::thread::scope(|s| {
        for (height, wide) in [
            (900, (16, 9)),
            (1024, (5, 4)),
            (1080, (16, 9)),
            (1080, (21, 9)),
            (1200, (16, 10)),
            (1353, (16, 9)),
            (1600, (16, 10)),
            (2160, (16, 9)),
        ] {
            let pages = &pages;
            s.spawn(move || {
                for clean in pages {
                    let truth = read(&clean.frame()).unwrap();
                    let got = read(&at_height(clean, height, wide).frame())
                        .unwrap_or_else(|e| panic!("{height} {}: {e}", truth.page));
                    assert_eq!(got.page, truth.page, "{height}");
                    for (got, truth) in got.fixed.iter().zip(&truth.fixed) {
                        // The smallest digits may have to be asked for now and then.
                        if height > 900 || !matches!(got.count, Unsure(_)) {
                            assert_eq!(got, truth, "{height}");
                        }
                    }
                    // Which free item it is may have to be asked, with the right one offered first.
                    let likeliest = |r: &Reads| -> Vec<_> {
                        r.free
                            .iter()
                            .flatten()
                            .map(|h| match &h.found {
                                Found::Item(name) => Some(*name),
                                Found::OneOf(names) => Some(names[0]),
                                Found::Unknown => None,
                            })
                            .collect()
                    };
                    assert_eq!(
                        likeliest(&got),
                        likeliest(&truth),
                        "{height} {}",
                        truth.page
                    );
                }
            });
        }
    });
}

#[test]
fn at_1080_a_hidden_slot_or_digit_never_gives_a_wrong_count() {
    let clean = at_height(&Picture::currency(), 1080, (16, 9));
    let copy = || Picture {
        rgb: clean.rgb.clone(),
        ..clean
    };
    let mut p = copy();
    p.fill(368, 214, 92, 71, [0, 0, 0]);
    let readings = p.read().unwrap();
    assert_eq!(count_of(&readings, "Divine Orb"), Unsure(Why::Covered));
    assert!(no_wrong_count(&readings, "box") >= 34);
    for color in [[0, 0, 0], [120, 90, 60], [255, 255, 255]] {
        for left in 0..33 {
            let mut p = copy();
            // Not the 11: see the test above on partly hidden digits.
            for s in PAGES[0]
                .slots
                .iter()
                .filter(|s| s.name != "Greater Exalted Orb")
            {
                let (x, y) = taken_at(0.75, s.x + 6, s.y + 6);
                p.fill(x + left, y, 3, 18, color);
            }
            no_wrong_count(&p.read().unwrap(), &format!("{color:?} bar at {left}"));
        }
    }
}

/// The owner's frames of 2026-12-25 with HDR on, where everything is about 2.7 times as bright and cut off at white. The
/// counts were read from the frames by Claude before the reader could read them.
const PAGES_IN_HDR: [(&str, &[u8], &str); 13] = [
    (
        "Currency",
        include_bytes!("../../../fixtures/screens/hdr/currency.png"),
        "34 52 14 15 61 17 99 33 3 342 18 2 117 32 1 73 80 13 12 - 389 - - 34 28 5 16 65 196 37 47 99 1890 - 2 7 4",
    ),
    (
        "Fragments",
        include_bytes!("../../../fixtures/screens/hdr/fragments.png"),
        "- - - 455 - - 5 - - - - - - - 1",
    ),
    (
        "Abyss",
        include_bytes!("../../../fixtures/screens/hdr/abyss.png"),
        "- - - 26 2 1 5 - - - 14 - 2 2 2 2 3 1 - 3",
    ),
    (
        "Essence",
        include_bytes!("../../../fixtures/screens/hdr/essence.png"),
        "1 - 16 9 1 1 13 8 - 1 15 15 - - 13 3 1 - 7 23 - - 21 8 - - 18 12 - - 10 3 1 - 18 3 - 1 8 5 - - 7 9 - - 16 3 - 1 25 5 - - 1 - 21 10 1 2 12 5 - - - - 13 15 1 1 30 5 6 - - - 5 - - - 5 4 - -",
    ),
    (
        "Runes",
        include_bytes!("../../../fixtures/screens/hdr/runes.png"),
        "2 1 24 7 1 20 - - 17 1 1 25 2 1 19 - 1 20 - - 8 - - 9 - 1 17 1 - 10 1 - 18 - 2 8 - - - - - - - - 2 3 4 - 3 1 1 1 - 1 1 2 1 5 1 - - - 1 - 3",
    ),
    (
        "Kalguuran Runes",
        include_bytes!("../../../fixtures/screens/hdr/kalguuran-runes.png"),
        "2 1 - 2 - - 3 - - - 3 - - - - - - 5 2 - 2 6 3 1 - 9 1 - - - - - - - - 1 - - - - - - - - 2 - 1 - - - - - - - - - - - - 2 -",
    ),
    (
        "Soul Cores",
        include_bytes!("../../../fixtures/screens/hdr/soul-cores.png"),
        "- - 1 - - 3 - - - - 1 1 - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -",
    ),
    (
        "Idols",
        include_bytes!("../../../fixtures/screens/hdr/idols.png"),
        "- 1 2 2 1 2 - - 2 - - 1 - - - - - - 1 - - - - - - - 1 - - - 2 1",
    ),
    (
        "Ancient Augments",
        include_bytes!("../../../fixtures/screens/hdr/ancient-augments.png"),
        "- - - - - - - - - - - - - - - - -",
    ),
    (
        "Ritual",
        include_bytes!("../../../fixtures/screens/hdr/ritual.png"),
        "- 1 5 17 17 6 - - 2 4 - - - - - - 17 2 - - 1 - 17 - - - -",
    ),
    (
        "Delirium",
        include_bytes!("../../../fixtures/screens/hdr/delirium.png"),
        "- - - 15 12 6 1 1 1 2 5 - - - - - - - - - - - - - - - - - -",
    ),
    (
        "Expedition",
        include_bytes!("../../../fixtures/screens/hdr/expedition.png"),
        "57 4 - - 2 36K 43 - 25 12 11 - - - - 4 10 8 12 2 - - 1 - - 2 10 7 2",
    ),
    (
        "Breach",
        include_bytes!("../../../fixtures/screens/hdr/breach.png"),
        "- - 2 - - - - - - - 5 - - - - - - - - - - - - - - - - -",
    ),
];

#[test]
fn reads_the_games_own_pages_in_hdr() {
    for (name, png, counts) in PAGES_IN_HDR {
        let mut p = Picture::blank();
        p.paste(png, 0, 150);
        let (page, readings) = p.page().unwrap();
        assert_eq!(page, name);
        let got: Vec<_> = readings.iter().map(|r| r.count).collect();
        let truth: Vec<_> = counts
            .split(' ')
            .map(|c| match (c, c.strip_suffix('K')) {
                ("-", _) => Empty,
                (_, Some(thousands)) => Exact(thousands.parse::<u32>().unwrap() * 1000),
                _ => Exact(c.parse().unwrap()),
            })
            .collect();
        for (r, (got, truth)) in readings.iter().zip(got.iter().zip(&truth)) {
            assert_eq!(got, truth, "{name}, {}", r.name);
        }
        assert_eq!(got.len(), truth.len());
    }
}

/// Each player sets their own brightness, so the reader must find it. The light is changed the way HDR was measured to:
/// the same number of times everywhere, cut off at white. At 1080 too.
#[test]
fn any_hdr_brightness_reads_the_same() {
    let pages: Vec<_> = std::iter::once(Picture::currency())
        .chain(OTHER_PAGES.iter().map(|(_, png, _)| {
            let mut p = Picture::blank();
            p.paste(png, 0, 150);
            p
        }))
        .chain(PAGES_AT_1080.iter().map(|(_, png, _)| {
            let mut p = Picture::blank_at(1080);
            p.paste(png, 0, 113);
            p
        }))
        .collect();
    std::thread::scope(|s| {
        for times in [0.7, 1.05, 1.15, 1.3, 1.6, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0] {
            let pages = &pages;
            s.spawn(move || {
                let (mut same, mut asked) = (0, 0);
                for clean in pages {
                    let truth = read(&clean.frame()).unwrap();
                    let bright = Picture {
                        rgb: clean.rgb.iter().map(|&v| brighter(v, times)).collect(),
                        ..*clean
                    };
                    let got = read(&bright.frame())
                        .unwrap_or_else(|e| panic!("{times} {}: {e}", truth.page));
                    assert_eq!(got.page, truth.page, "{times}");
                    assert_eq!(got.free.len(), truth.free.len(), "{times} {}", truth.page);
                    for (got, truth) in got.fixed.iter().zip(&truth.fixed) {
                        if matches!(got.count, Unsure(_)) {
                            asked += 1;
                        } else {
                            assert_eq!(got, truth, "{times}");
                            same += 1;
                        }
                    }
                    for (got, truth) in got.free.iter().zip(&truth.free) {
                        assert_eq!(got.is_some(), truth.is_some(), "{times}");
                        let (Some(got), Some(truth)) = (got, truth) else {
                            continue;
                        };
                        if let (Found::Item(a), Found::Item(b)) = (&got.found, &truth.found) {
                            assert_eq!(a, b, "{times}");
                        }
                    }
                }
                println!("{times} times as bright: {same} read, {asked} asked");
                // The brightest leave little of a digit's edges to tell it by.
                assert!(asked == 0 || times > 4.0, "{times}: {asked} asked");
            });
        }
    });
}

fn brighter(v: u8, times: f32) -> u8 {
    digits::srgb((digits::linear(f32::from(v)) * times).min(1.0))
}

/// As at normal brightness, with the bars also as light as the picture gets.
#[test]
fn in_hdr_a_hidden_slot_or_digit_never_gives_a_wrong_count() {
    std::thread::scope(|s| {
        for times in [1.6, 2.7, 3.5, 6.0] {
            s.spawn(move || {
                let dark = Picture::currency();
                let clean = Picture {
                    rgb: dark.rgb.iter().map(|&v| brighter(v, times)).collect(),
                    ..dark
                };
                for color in [[0, 0, 0], [120, 90, 60], [255, 255, 255]] {
                    for left in 0..44 {
                        let mut p = Picture {
                            rgb: clean.rgb.clone(),
                            ..clean
                        };
                        // Not the 11: see the test on partly hidden digits.
                        for s in PAGES[0]
                            .slots
                            .iter()
                            .filter(|s| s.name != "Greater Exalted Orb")
                        {
                            p.fill(s.x + 6 + left, s.y + 6, 4, 24, color);
                        }
                        no_wrong_count(
                            &p.read().unwrap(),
                            &format!("{times} times, {color:?} bar at {left}"),
                        );
                    }
                }
            });
        }
    });
}
