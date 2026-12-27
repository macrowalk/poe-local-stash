//! The stash as saved on disk: the pages read so far, and what was on them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::reader::{Count, Found, Reads, Why};

pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub format: u32,
    pub game: Game,
    pub league: String,
    /// Milliseconds since 1970, UTC.
    pub taken_at: i64,
    pub source: String,
    pub items: Vec<Item>,
    /// The stash pages read from the screen and when each was, newest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<PageRead>,
    /// Items that are there but whose count could not be read. Never valued until the player gives the count.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsure: Vec<Unsure>,
    /// What one of each item was worth when this was read; `None` when no prices of that time came in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<BTreeMap<String, f64>>,
}

impl Snapshot {
    /// Notes the prices of what is in here, also of what an unsure item may turn out to be.
    pub fn note_prices(&mut self, by_name: &BTreeMap<String, f64>) {
        let unsure = self.unsure.iter();
        let unsure = unsure.flat_map(|u| u.choices.iter().chain([&u.name]));
        let names = self.items.iter().map(|i| &i.name).chain(unsure);
        let each = names.filter_map(|n| Some((n.clone(), *by_name.get(n)?)));
        self.each = Some(each.collect());
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageRead {
    pub tab: String,
    pub at: i64,
    /// Free slots whose item was not recognised.
    #[serde(default)]
    pub unknown: u32,
    /// How many of the page's slots the build that read it looks at; 0 from builds that did not note it.
    #[serde(default)]
    pub slots: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unsure {
    pub name: String,
    pub tab: String,
    /// What is wrong with the count; `None` when only the item is in doubt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
    /// Which of the page's free slots it is in, if in one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<usize>,
    /// What the item may be, likeliest first, when its picture fits more than one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    /// The count, when only the item is in doubt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Poe2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub tab: String,
    pub stack: u32,
    /// Which of the page's free slots it is in, if in one. Builds before 1.3.0 did not note it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<usize>,
}

/// Older builds could also import files; those have another source and are passed over.
pub const SCREEN: &str = "screen";

/// The stash with one page read again: that page's old items go, the other pages stay. Empty slots are left out.
pub fn with_page(before: Option<Snapshot>, league: &str, taken_at: i64, reads: &Reads) -> Snapshot {
    let page = reads.page;
    let mut snapshot = before.unwrap_or_else(|| Snapshot {
        format: FORMAT,
        game: Game::Poe2,
        league: league.into(),
        taken_at,
        source: SCREEN.into(),
        items: Vec::new(),
        pages: Vec::new(),
        unsure: Vec::new(),
        each: None,
    });
    snapshot.each = None;
    // The first builds read the Currency page only and did not note it.
    if snapshot.pages.is_empty() && !snapshot.items.is_empty() {
        snapshot.pages.push(PageRead {
            tab: "Currency".into(),
            at: snapshot.taken_at,
            unknown: 0,
            slots: 0,
        });
    }
    snapshot.taken_at = taken_at;
    snapshot.items.retain(|i| i.tab != page);
    snapshot.unsure.retain(|u| u.tab != page);
    snapshot.pages.retain(|p| p.tab != page);
    snapshot.pages.push(PageRead {
        tab: page.into(),
        at: taken_at,
        unknown: reads
            .free
            .iter()
            .flatten()
            .filter(|h| h.found == Found::Unknown)
            .count() as u32,
        slots: reads.fixed.len() + reads.free.len(),
    });
    for r in &reads.fixed {
        match r.count {
            Count::Empty => {}
            Count::Exact(count) => snapshot.items.push(counted(r.name, page, None, count)),
            Count::Unsure(why) => snapshot.unsure.push(Unsure {
                name: r.name.into(),
                tab: page.into(),
                why: Some(why),
                slot: None,
                choices: Vec::new(),
                count: None,
            }),
        }
    }
    for (slot, held) in reads.free.iter().enumerate() {
        let Some(held) = held else { continue };
        let names = match &held.found {
            Found::Unknown => continue,
            Found::Item(name) => vec![*name],
            Found::OneOf(names) => names.clone(),
        };
        let (count, why) = match held.count {
            Count::Exact(count) => (Some(count), None),
            Count::Unsure(why) => (None, Some(why)),
            Count::Empty => continue,
        };
        match (&held.found, count) {
            (Found::Item(name), Some(count)) => {
                snapshot.items.push(counted(name, page, Some(slot), count));
            }
            _ => snapshot.unsure.push(Unsure {
                name: names[0].into(),
                tab: page.into(),
                why,
                slot: Some(slot),
                choices: if names.len() > 1 || matches!(held.found, Found::OneOf(_)) {
                    names.iter().map(|n| n.to_string()).collect()
                } else {
                    Vec::new()
                },
                count,
            }),
        }
    }
    snapshot
}

fn counted(name: &str, tab: &str, slot: Option<usize>, stack: u32) -> Item {
    Item {
        id: match slot {
            Some(slot) => format!("{tab}, free slot {slot}: {name}"),
            None => format!("{tab}: {name}"),
        },
        name: name.into(),
        tab: tab.into(),
        stack,
        slot,
    }
}

/// Which unsure item the player answers for, and the answer. A count of 0 means there is no such item.
#[derive(Debug, Clone, Deserialize)]
pub struct Answer {
    pub tab: String,
    #[serde(default)]
    pub slot: Option<usize>,
    pub name: String,
    pub count: u32,
}

pub fn fill(snapshot: &mut Snapshot, answer: &Answer) -> Result<(), String> {
    let name = &answer.name;
    let at = snapshot
        .unsure
        .iter()
        .position(|u| {
            u.tab == answer.tab
                && u.slot == answer.slot
                && (u.name == *name || u.choices.contains(name))
        })
        .ok_or_else(|| format!("{name} has nothing to fill in"))?;
    let unsure = snapshot.unsure.remove(at);
    if answer.count > 0 {
        snapshot
            .items
            .push(counted(name, &unsure.tab, unsure.slot, answer.count));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{Held, Reading};

    fn saved_and_read(s: &Snapshot) -> Snapshot {
        serde_json::from_str(&serde_json::to_string(s).unwrap()).unwrap()
    }

    fn page(page: &'static str, fixed: &[(&'static str, Count)], free: &[Option<Held>]) -> Reads {
        let reading = |&(name, count)| Reading { name, count };
        Reads {
            page,
            fixed: fixed.iter().map(reading).collect(),
            free: free.to_vec(),
        }
    }

    fn stacks(s: &Snapshot) -> Vec<(&str, u32)> {
        s.items.iter().map(|i| (i.name.as_str(), i.stack)).collect()
    }

    fn answer(tab: &str, slot: Option<usize>, name: &str, count: u32) -> Answer {
        Answer {
            tab: tab.into(),
            slot,
            name: name.into(),
            count,
        }
    }

    #[test]
    fn an_unsure_slot_waits_for_the_player_and_an_empty_one_is_left_out() {
        let fixed = [
            ("Divine Orb", Count::Exact(336)),
            ("Mirror of Kalandra", Count::Empty),
            ("Chaos Orb", Count::Unsure(Why::Shortened)),
            ("Vaal Orb", Count::Unsure(Why::Covered)),
        ];
        let mut s = with_page(None, "Standard", 5, &page("Currency", &fixed, &[]));
        assert_eq!(stacks(&s), [("Divine Orb", 336)]);
        assert_eq!(s.unsure.len(), 2);

        fill(&mut s, &answer("Currency", None, "Chaos Orb", 34_090)).unwrap();
        fill(&mut s, &answer("Currency", None, "Vaal Orb", 0)).unwrap();
        assert_eq!(s.unsure, []);
        assert_eq!(stacks(&s), [("Divine Orb", 336), ("Chaos Orb", 34_090)]);
        assert!(fill(&mut s, &answer("Currency", None, "Divine Orb", 1)).is_err());
        assert_eq!(saved_and_read(&s), s);
    }

    #[test]
    fn free_slots_are_added_asked_about_or_counted_as_unknown() {
        let held = |found, count| {
            Some(Held {
                found,
                count: Count::Exact(count),
            })
        };
        let free = [
            held(Found::Item("Divine Orb"), 2),
            held(Found::OneOf(vec!["Exalted Orb", "Greater Exalted Orb"]), 4),
            held(Found::OneOf(vec!["Exalted Orb", "Greater Exalted Orb"]), 6),
            held(Found::Unknown, 7),
        ];
        let fixed = [("Divine Orb", Count::Exact(336))];
        let mut s = with_page(None, "Standard", 5, &page("Currency", &fixed, &free));
        assert_eq!(stacks(&s), [("Divine Orb", 336), ("Divine Orb", 2)]);
        assert_eq!(s.pages[0].unknown, 1);
        assert_eq!(s.unsure[0].count, Some(4));

        assert!(fill(&mut s, &answer("Currency", Some(1), "Chaos Orb", 4)).is_err());
        fill(
            &mut s,
            &answer("Currency", Some(2), "Greater Exalted Orb", 6),
        )
        .unwrap();
        fill(&mut s, &answer("Currency", Some(1), "Exalted Orb", 0)).unwrap();
        assert_eq!(s.unsure, []);
        assert_eq!(stacks(&s)[2..], [("Greater Exalted Orb", 6)]);
        let slots: Vec<_> = s.items.iter().map(|i| i.slot).collect();
        assert_eq!(slots, [None, Some(0), Some(2)]);
        assert_eq!(saved_and_read(&s), s);
    }

    #[test]
    fn a_page_read_again_replaces_itself_and_leaves_the_other_pages() {
        let read = |before, at, tab, name, count| {
            with_page(
                before,
                "Standard",
                at,
                &page(tab, &[(name, Count::Exact(count))], &[]),
            )
        };
        let s = read(None, 1, "Currency", "Divine Orb", 5);
        let s = read(Some(s), 2, "Ritual", "Omen of Light", 1);
        let s = read(Some(s), 3, "Currency", "Divine Orb", 7);
        assert_eq!(stacks(&s), [("Omen of Light", 1), ("Divine Orb", 7)]);
        let pages: Vec<_> = s.pages.iter().map(|p| (p.tab.as_str(), p.at)).collect();
        assert_eq!(pages, [("Ritual", 2), ("Currency", 3)]);
        assert_eq!(s.taken_at, 3);
    }

    #[test]
    fn a_stash_from_the_first_builds_keeps_its_currency_page() {
        let fixed = [("Divine Orb", Count::Exact(5))];
        let mut old = with_page(None, "Standard", 1, &page("Currency", &fixed, &[]));
        old.pages.clear();
        let s = with_page(Some(old), "Standard", 2, &page("Ritual", &[], &[]));
        assert_eq!(s.items.len(), 1);
        assert_eq!((s.pages[0].tab.as_str(), s.pages[0].at), ("Currency", 1));
    }
}
