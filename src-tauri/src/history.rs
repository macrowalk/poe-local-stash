//! What the stash was worth, over time: one small file per league.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::disk;
use crate::prices::PriceTable;
use crate::value::Valuation;

/// What is noted within this time of a point's start is the same point, so reading several pages in a row is one step in the chart.
const STEP_MS: i64 = 600_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// When the point was first noted.
    pub from: i64,
    /// When the newer of the stash and its prices was fetched.
    pub at: i64,
    /// In the prices' primary currency.
    pub total: f64,
}

/// Notes what the stash is worth now and returns every point up to now, oldest first. Later points come from a clock
/// that was ahead: they stay in the file and are left out until their time has come.
pub fn note(
    dir: &Path,
    league: &str,
    worth: Option<&Valuation>,
    prices: &PriceTable,
) -> Result<Vec<Point>, String> {
    let file = dir.join("history").join(disk::file_name(league));
    let mut points: Vec<Point> = disk::read(&file)?.unwrap_or_default();
    let Some(worth) = worth else {
        return Ok(points);
    };
    let at = worth.taken_at.max(prices.fetched_at);
    let mut point = Point {
        from: at,
        at,
        total: worth.total,
    };
    let mut here = points.partition_point(|p| p.from <= at);
    let last = here.checked_sub(1).map(|i| points[i].clone());
    match last {
        Some(last) if last.at == at && last.total == worth.total => {}
        last => {
            if let Some(last) = last.filter(|last| at - last.from < STEP_MS) {
                point.from = last.from;
                points[here - 1] = point;
            } else {
                points.insert(here, point);
                here += 1;
            }
            disk::write(&file, &points)?;
        }
    }
    points.truncate(here);
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::TestDir;

    fn worth(at: i64, total: f64) -> Valuation {
        Valuation {
            taken_at: at,
            total,
            tabs: vec![],
            rows: vec![],
            unsure: vec![],
        }
    }

    fn prices(fetched_at: i64) -> PriceTable {
        PriceTable {
            league: "Standard".into(),
            fetched_at,
            primary: "divine".into(),
            rates: Default::default(),
            by_name: Default::default(),
            change: Default::default(),
            traded: Default::default(),
            old: Default::default(),
        }
    }

    const MIN: i64 = 60_000;

    #[test]
    fn pages_read_in_a_row_are_one_point_and_later_ones_are_new() {
        let dir = TestDir::new("history");
        let mut seen = vec![];
        for (at, total) in [(0, 1.0), (MIN, 3.0), (2 * MIN, 5.0), (60 * MIN, 6.0)] {
            seen = note(&dir.0, "Standard", Some(&worth(at, total)), &prices(0)).unwrap();
        }
        let points: Vec<_> = seen.iter().map(|p| (p.at / MIN, p.total)).collect();
        assert_eq!(points, [(2, 5.0), (60, 6.0)]);
    }

    #[test]
    fn new_prices_make_a_point_and_looking_again_does_not() {
        let dir = TestDir::new("history-prices");
        let w = worth(0, 1.0);
        note(&dir.0, "Standard", Some(&w), &prices(0)).unwrap();
        let w = worth(0, 2.0);
        for _ in 0..3 {
            let points = note(&dir.0, "Standard", Some(&w), &prices(30 * MIN)).unwrap();
            assert_eq!(points.len(), 2);
        }
        assert_eq!(
            note(&dir.0, "Standard", None, &prices(90 * MIN))
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn a_clock_that_was_ahead_hides_no_later_point() {
        let dir = TestDir::new("history-ahead");
        let mut seen = vec![];
        for hour in [0, 24, 32, 25, 26, 27] {
            let worth = worth(hour * 60 * MIN, hour as f64);
            seen = note(&dir.0, "Standard", Some(&worth), &prices(0)).unwrap();
        }
        let totals = |points: &[Point]| points.iter().map(|p| p.total).collect::<Vec<_>>();
        assert_eq!(totals(&seen), [0.0, 24.0, 25.0, 26.0, 27.0]);
        // The one from the wrong clock is kept, and seen again once its time has come.
        let later = worth(40 * 60 * MIN, 40.0);
        let seen = note(&dir.0, "Standard", Some(&later), &prices(0)).unwrap();
        assert_eq!(totals(&seen), [0.0, 24.0, 25.0, 26.0, 27.0, 32.0, 40.0]);
    }

    #[test]
    fn a_damaged_history_is_set_aside_and_a_new_one_begins() {
        let dir = TestDir::new("history-damaged");
        let folder = dir.0.join("history");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Standard.json"), [0xff, 0]).unwrap();
        let points = note(&dir.0, "Standard", Some(&worth(0, 1.0)), &prices(0)).unwrap();
        assert_eq!(points.len(), 1);
        assert_eq!(
            std::fs::read(folder.join("Standard.bad")).unwrap(),
            [0xff, 0]
        );
    }

    #[test]
    fn reading_all_the_time_still_leaves_points() {
        let dir = TestDir::new("history-busy");
        let mut seen = vec![];
        for i in 0..60 {
            seen = note(
                &dir.0,
                "Standard",
                Some(&worth(i * MIN, 1.0 + i as f64)),
                &prices(0),
            )
            .unwrap();
        }
        assert!(seen.len() == 6, "{seen:?}");
    }
}
