//! What a snapshot is worth at a price table.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::prices::PriceTable;
use crate::reader::PAGES;
use crate::stash::{Item, PageRead, Snapshot, Unsure};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Valuation {
    pub taken_at: i64,
    pub total: f64,
    /// Every tab with something in it or read from the screen, highest value first.
    pub tabs: Vec<Tab>,
    /// Highest value first; items with no known price last.
    pub rows: Vec<Row>,
    /// Not in the total.
    pub unsure: Vec<Unsure>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tab {
    pub name: String,
    pub value: f64,
    /// When it was read.
    pub at: i64,
    /// Free slots whose item was not recognised.
    pub unknown: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub item: Item,
    /// The whole stack, in the table's primary currency. `None` when the table has no price for the item.
    pub value: Option<f64>,
    /// The price's change over 7 days, in percent.
    pub change: Option<f64>,
    pub thin: bool,
}

/// What came into the stash and went out of it between two readings, all at the prices of now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gain {
    /// The older reading's number.
    pub since: i64,
    pub total: f64,
    /// What the whole stash was worth at the older reading.
    pub before: Option<f64>,
    /// How much more or less the older reading's items are worth now, on the tabs compared. `None` when the prices of
    /// then were not kept.
    pub prices: Option<f64>,
    /// Highest value first, so what went out is last.
    pub rows: Vec<Gained>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gained {
    pub name: String,
    pub count: i64,
    pub value: f64,
    pub change: Option<f64>,
    pub thin: bool,
}

/// A stack worth more than this part of all the trade poe.ninja saw may not fetch its price. An estimate, not measured.
const MUCH_OF_TRADE: f64 = 0.1;

fn thin(name: &str, value: f64, prices: &PriceTable) -> bool {
    let traded = prices.traded.get(name);
    traded.is_some_and(|traded| value.abs() > traded * MUCH_OF_TRADE)
}

/// How many slots were looked at. Builds before 1.3.0 left the empty free slots out of their number.
fn looked_at(page: &PageRead) -> usize {
    let known = PAGES.iter().find(|p| p.name == page.tab);
    known.map_or(page.slots, |p| p.with_empty_free(page.slots))
}

/// The pages both stashes have, read by builds that read the same slots of them. Pages noted without their number of
/// slots, by older builds, are left out: slots added since would look like a gain.
fn shared<'a>(old: &'a Snapshot, new: &'a Snapshot) -> impl Iterator<Item = &'a str> {
    let same = |n: &&PageRead| {
        n.slots > 0
            && old
                .pages
                .iter()
                .any(|o| o.tab == n.tab && looked_at(o) == looked_at(n))
    };
    new.pages.iter().filter(same).map(|p| p.tab.as_str())
}

pub fn comparable(old: &Snapshot, new: &Snapshot) -> bool {
    shared(old, new).next().is_some()
}

/// Items with no price, and those whose count or name is in doubt in either stash, are left out.
pub fn gain(since: i64, old: &Snapshot, new: &Snapshot, prices: &PriceTable) -> Gain {
    let pages: Vec<&str> = shared(old, new).collect();
    let mut counts: BTreeMap<&str, i64> = BTreeMap::new();
    for (snapshot, sign) in [(old, -1), (new, 1)] {
        for item in &snapshot.items {
            if pages.contains(&item.tab.as_str()) {
                *counts.entry(&item.name).or_default() += sign * i64::from(item.stack);
            }
        }
    }
    let unsure = old.unsure.iter().chain(&new.unsure);
    let doubtful: BTreeSet<&str> = unsure
        .filter(|u| pages.contains(&u.tab.as_str()))
        .flat_map(|u| u.choices.iter().chain([&u.name]))
        .map(String::as_str)
        .collect();
    counts.retain(|name, _| !doubtful.contains(name));
    let then = |item: &Item| Some(old.each.as_ref()?.get(&item.name)? * f64::from(item.stack));
    let moved = |item: &Item| {
        let compared = pages.contains(&item.tab.as_str()) && !doubtful.contains(item.name.as_str());
        let now = prices.by_name.get(&item.name).filter(|_| compared)?;
        Some(now * f64::from(item.stack) - then(item)?)
    };
    let known = old.each.as_ref();
    let mut rows: Vec<Gained> = counts
        .into_iter()
        .filter(|(_, count)| *count != 0)
        .filter_map(|(name, count)| {
            let value = prices.by_name.get(name)? * count as f64;
            Some(Gained {
                name: name.into(),
                count,
                value,
                change: prices.change.get(name).copied(),
                thin: thin(name, value, prices),
            })
        })
        .collect();
    rows.sort_by(|a, b| b.value.total_cmp(&a.value));
    Gain {
        since,
        total: rows.iter().map(|r| r.value).sum(),
        before: known.map(|_| old.items.iter().filter_map(then).sum()),
        prices: known.map(|_| old.items.iter().filter_map(moved).sum()),
        rows,
    }
}

pub fn value(snapshot: &Snapshot, prices: &PriceTable) -> Valuation {
    let mut rows: Vec<Row> = snapshot
        .items
        .iter()
        .map(|item| {
            let each = prices.by_name.get(&item.name);
            let value = each.map(|each| each * f64::from(item.stack));
            Row {
                value,
                change: prices.change.get(&item.name).copied(),
                thin: value.is_some_and(|value| thin(&item.name, value, prices)),
                item: item.clone(),
            }
        })
        .collect();
    rows.sort_by(|a, b| b.value.unwrap_or(-1.0).total_cmp(&a.value.unwrap_or(-1.0)));
    Valuation {
        tabs: tabs(snapshot, &rows),
        taken_at: snapshot.taken_at,
        total: rows.iter().filter_map(|r| r.value).sum(),
        rows,
        unsure: snapshot.unsure.clone(),
    }
}

fn tabs(snapshot: &Snapshot, rows: &[Row]) -> Vec<Tab> {
    let read = |PageRead {
                    tab, at, unknown, ..
                }: &PageRead| Tab {
        name: tab.clone(),
        value: 0.0,
        at: *at,
        unknown: *unknown,
    };
    let mut tabs: Vec<Tab> = snapshot.pages.iter().map(read).collect();
    for row in rows {
        let value = row.value.unwrap_or(0.0);
        match tabs.iter_mut().find(|t| t.name == row.item.tab) {
            Some(tab) => tab.value += value,
            None => tabs.push(Tab {
                name: row.item.tab.clone(),
                value,
                at: snapshot.taken_at,
                unknown: 0,
            }),
        }
    }
    tabs.sort_by(|a, b| b.value.total_cmp(&a.value));
    tabs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{Count, Found, Held, Reading, Reads, Why};
    use crate::stash::with_page;

    fn prices() -> PriceTable {
        let map = |all: &[(&str, f64)]| all.iter().map(|&(n, v)| (n.to_string(), v)).collect();
        PriceTable {
            league: "Standard".into(),
            fetched_at: 0,
            primary: "divine".into(),
            rates: Default::default(),
            by_name: map(&[
                ("Divine Orb", 1.0),
                ("Exalted Orb", 0.005),
                ("Omen of Light", 4.0),
            ]),
            change: map(&[("Exalted Orb", -20.0)]),
            traded: map(&[
                ("Divine Orb", 1000.0),
                ("Exalted Orb", 100.0),
                ("Omen of Light", 30.0),
            ]),
            old: Default::default(),
        }
    }

    fn read(
        before: Option<&Snapshot>,
        page: &'static str,
        held: &[(&'static str, Count)],
    ) -> Snapshot {
        let reads = Reads {
            page,
            fixed: held
                .iter()
                .map(|&(name, count)| Reading { name, count })
                .collect(),
            free: vec![],
        };
        with_page(before.cloned(), "Standard", 1, &reads)
    }

    fn gained(old: &Snapshot, new: &Snapshot) -> Vec<(String, i64, f64)> {
        let gain = gain(0, old, new, &prices());
        assert_eq!(gain.total, gain.rows.iter().map(|r| r.value).sum::<f64>());
        gain.rows
            .into_iter()
            .map(|r| (r.name, r.count, r.value))
            .collect()
    }

    use Count::{Empty, Exact, Unsure as Unread};

    #[test]
    fn values_stacks_and_leaves_unknown_items_unpriced() {
        let held = [
            ("Example Ring", Exact(1)),
            ("Exalted Orb", Exact(100)),
            ("Divine Orb", Exact(3)),
        ];
        let v = value(&read(None, "Currency", &held), &prices());
        assert_eq!(v.total, 3.5);
        assert_eq!(v.rows[0].item.name, "Divine Orb");
        assert_eq!(v.rows[1].change, Some(-20.0));
        assert_eq!(v.rows[2].item.name, "Example Ring");
        assert_eq!(v.rows[2].value, None);
        assert_eq!(v.tabs.iter().map(|t| t.value).sum::<f64>(), v.total);
    }

    #[test]
    fn a_stack_that_is_much_of_the_trade_is_thin() {
        let held = [
            ("Omen of Light", Exact(1)),
            ("Divine Orb", Exact(100)),
            ("Example Ring", Exact(1)),
        ];
        let v = value(&read(None, "Currency", &held), &prices());
        let thin: Vec<_> = v
            .rows
            .iter()
            .filter(|r| r.thin)
            .map(|r| r.item.name.as_str())
            .collect();
        assert_eq!(thin, ["Omen of Light"]);
    }

    #[test]
    fn a_gain_is_the_items_that_came_and_went_at_the_same_prices() {
        let old = read(
            None,
            "Currency",
            &[
                ("Divine Orb", Exact(5)),
                ("Exalted Orb", Exact(300)),
                ("Omen of Light", Empty),
            ],
        );
        let new = read(
            Some(&old),
            "Currency",
            &[
                ("Divine Orb", Exact(7)),
                ("Exalted Orb", Exact(100)),
                ("Omen of Light", Exact(1)),
            ],
        );
        let want = [
            ("Omen of Light", 1, 4.0),
            ("Divine Orb", 2, 2.0),
            ("Exalted Orb", -200, -1.0),
        ];
        assert_eq!(
            gained(&old, &new),
            want.map(|(n, c, v)| (n.to_string(), c, v))
        );
        assert_eq!(gained(&new, &new), []);
    }

    #[test]
    fn a_price_that_moved_is_told_apart_from_what_was_gained() {
        let mut old = read(
            None,
            "Currency",
            &[("Divine Orb", Exact(5)), ("Omen of Light", Exact(2))],
        );
        let new = read(
            Some(&old),
            "Currency",
            &[("Divine Orb", Exact(7)), ("Omen of Light", Exact(1))],
        );
        let of = |old: &Snapshot| {
            let gain = gain(0, old, &new, &prices());
            (gain.before, gain.total, gain.prices)
        };
        assert_eq!(of(&old), (None, -2.0, None));
        // The omen was 6 then and is 4 now.
        old.note_prices(&BTreeMap::from([
            ("Divine Orb".to_string(), 1.0),
            ("Omen of Light".to_string(), 6.0),
            ("Example Ring".to_string(), 1.0),
        ]));
        assert_eq!(old.each.as_ref().unwrap().len(), 2);
        assert_eq!(of(&old), (Some(17.0), -2.0, Some(-4.0)));
        assert_eq!(value(&new, &prices()).total, 17.0 - 2.0 - 4.0);
    }

    #[test]
    fn a_page_read_for_the_first_time_is_no_gain() {
        let old = read(None, "Currency", &[("Divine Orb", Exact(5))]);
        let new = read(Some(&old), "Ritual", &[("Omen of Light", Exact(9))]);
        assert!(comparable(&old, &new));
        assert_eq!(gained(&old, &new), []);
        assert!(!comparable(&read(None, "Ritual", &[]), &old));
    }

    #[test]
    fn a_page_of_which_another_build_read_other_slots_is_not_compared() {
        let old = read(None, "Currency", &[("Divine Orb", Exact(5))]);
        let new = read(
            None,
            "Currency",
            &[("Divine Orb", Exact(5)), ("Omen of Light", Exact(9))],
        );
        assert!(!comparable(&old, &new));
        let mut older = new.clone();
        older.pages[0].slots = 0;
        assert!(!comparable(&older, &older));
    }

    fn read_free(free: Vec<Option<Held>>) -> Snapshot {
        let reads = Reads {
            page: "Currency",
            fixed: vec![],
            free,
        };
        with_page(None, "Standard", 1, &reads)
    }

    #[test]
    fn an_item_put_into_an_empty_free_slot_is_a_gain() {
        let held = Held {
            found: Found::Item("Omen of Light"),
            count: Exact(2),
        };
        let old = read_free(vec![None, None]);
        let new = read_free(vec![None, Some(held)]);
        assert_eq!(gained(&old, &new), [("Omen of Light".into(), 2, 8.0)]);
    }

    /// Builds before 1.3.0 left the empty free slots out of the number.
    #[test]
    fn a_reading_that_did_not_count_the_empty_free_slots_is_still_compared() {
        let mut old = read(None, "Currency", &[("Divine Orb", Exact(5))]);
        let mut new = read(None, "Currency", &[("Divine Orb", Exact(7))]);
        let page = &crate::reader::PAGES[0];
        new.pages[0].slots = page.places().count();
        old.pages[0].slots = new.pages[0].slots - 3;
        assert_eq!(gained(&old, &new), [("Divine Orb".into(), 2, 2.0)]);
        old.pages[0].slots = 20;
        assert!(!comparable(&old, &new));
    }

    #[test]
    fn an_item_whose_count_is_not_known_on_one_side_is_no_gain() {
        let old = read(None, "Currency", &[("Divine Orb", Unread(Why::Covered))]);
        let new = read(None, "Currency", &[("Divine Orb", Exact(300))]);
        assert_eq!(gained(&old, &new), []);
        assert_eq!(gained(&new, &old), []);
    }

    #[test]
    fn an_item_moved_to_another_page_is_no_gain() {
        let old = read(None, "Currency", &[("Divine Orb", Exact(5))]);
        let old = read(Some(&old), "Ritual", &[("Divine Orb", Empty)]);
        let new = read(Some(&old), "Currency", &[("Divine Orb", Empty)]);
        let new = read(Some(&new), "Ritual", &[("Divine Orb", Exact(5))]);
        assert_eq!(gained(&old, &new), []);
    }
}
