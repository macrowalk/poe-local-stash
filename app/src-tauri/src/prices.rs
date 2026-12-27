//! Prices from poe.ninja's PoE2 economy API, kept on disk so the app works offline.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::disk;

const BASE: &str = "https://poe.ninja/poe2/api/economy";
/// Every item group found to hold prices (probed 2026-12-24). Each one is a request.
const TYPES: [&str; 15] = [
    "Currency",
    "Fragments",
    "Runes",
    "Expedition",
    "Abyss",
    "Ritual",
    "Essences",
    "Breach",
    "Delirium",
    "SoulCores",
    "Idols",
    "UncutGems",
    "LineageSupportGems",
    "Forgemarks",
    "Verisium",
];
/// poe.ninja marks its answers good for 600 seconds (`cache-control`, read 2026-12-24).
const FRESH_MS: i64 = 600_000;
/// A refresh goes on without this many lists; one more and it has failed, so a lost network is not asked 15 times.
const MAX_FAILED: usize = 3;
/// The error of a try that ended before anything was sent to poe.ninja. Only such a try is not followed by a wait.
const OFFLINE: &str = "no internet connection, or poe.ninja could not be found";
const LEAGUE_FILE: &str = "league-list.json";
/// New leagues are rare.
const LEAGUES_FRESH_MS: i64 = 3_600_000;

pub type Query<'a> = &'a [(&'a str, &'a str)];
/// Fetches one path under the API with its query. Tests pass their own.
pub type Fetch<'a> = &'a dyn Fn(&str, Query) -> Result<String, String>;
/// Tells the time in milliseconds since 1970, UTC.
pub type Clock<'a> = &'a dyn Fn() -> i64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct League {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceTable {
    pub league: String,
    pub fetched_at: i64,
    /// The currency every price is counted in, as poe.ninja names it (`divine`).
    pub primary: String,
    /// How many of each other currency one primary buys.
    pub rates: BTreeMap<String, f64>,
    /// Item name to its price in the primary currency.
    pub by_name: BTreeMap<String, f64>,
    /// Item name to its price's change over 7 days, in percent.
    #[serde(default)]
    pub change: BTreeMap<String, f64>,
    /// Item name to the worth of what poe.ninja saw traded, in the primary currency.
    #[serde(default)]
    pub traded: BTreeMap<String, f64>,
    /// The lists that did not come with the last refresh, and when their prices are from; `None` when there are none.
    #[serde(default)]
    pub old: BTreeMap<String, Option<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prices {
    pub table: PriceTable,
    /// Why the table is an old one, when a refresh failed.
    pub refresh_error: Option<String>,
}

#[derive(Deserialize)]
struct Overview {
    core: Core,
    lines: Vec<Line>,
    items: Vec<Named>,
}

#[derive(Deserialize)]
struct Core {
    primary: String,
    rates: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    primary_value: Option<f64>,
    volume_primary_value: Option<f64>,
    sparkline: Option<Sparkline>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sparkline {
    total_change: Option<f64>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

/// Says which app asks and, as poe.ninja wants, where to reach who makes it.
const USER_AGENT: &str = concat!(
    "poe-local-stash/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/macrowalk/poe-local-stash)"
);

/// An answer and the tag poe.ninja gave it, to ask later whether it has changed.
#[derive(Serialize, Deserialize)]
struct Answer {
    tag: String,
    text: String,
}

/// The error in words: `OFFLINE` when the address was not found or there is no network. A connection that was refused or
/// cut, or got no answer, may be poe.ninja's doing and is not one of these.
fn says(e: ureq::Error) -> String {
    use std::io::ErrorKind::{HostUnreachable, NetworkDown, NetworkUnreachable};
    let unsent = match &e {
        ureq::Error::HostNotFound | ureq::Error::Timeout(ureq::Timeout::Resolve) => true,
        // Windows' own numbers for a name that was not found; Rust has no kind for them.
        ureq::Error::Io(e) => {
            matches!(e.raw_os_error(), Some(11001..=11004))
                || matches!(e.kind(), HostUnreachable | NetworkDown | NetworkUnreachable)
        }
        _ => false,
    };
    if unsent {
        return OFFLINE.into();
    }
    format!("poe.ninja: {e}")
}

/// Asks poe.ninja itself, with its last answers kept in `dir`.
pub fn http(dir: &Path, path: &str, query: Query) -> Result<String, String> {
    ask(BASE, dir, path, query)
}

/// An answer that has not changed since the last time is not sent again; the kept one is given.
fn ask(base: &str, dir: &Path, path: &str, query: Query) -> Result<String, String> {
    let mut name = path.to_string();
    for (_, value) in query {
        name = format!("{name} {value}");
    }
    let file = dir.join("answers").join(disk::file_name(&name));
    // One that cannot be read or written is only asked for in full again.
    let kept: Option<Answer> = disk::read(&file).unwrap_or(None);

    // One for all lists, which then come over one connection.
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .timeout_resolve(Some(std::time::Duration::from_secs(5)))
            .user_agent(USER_AGENT)
            .build()
            .into()
    });
    let mut request = AGENT
        .get(format!("{base}/{path}"))
        .query_pairs(query.iter().copied());
    if let Some(kept) = &kept {
        request = request.header("If-None-Match", &kept.tag);
    }
    let mut response = request.call().map_err(says)?;
    if let (304, Some(kept)) = (response.status().as_u16(), kept) {
        return Ok(kept.text);
    }
    let tag = response.headers().get("etag");
    let tag = tag.and_then(|t| t.to_str().ok()).map(String::from);
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("poe.ninja: {e}"))?;
    if let Some(tag) = tag {
        let answer = Answer { tag, text };
        let _ = disk::write(&file, &answer);
        return Ok(answer.text);
    }
    Ok(text)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeagueList {
    fetched_at: i64,
    list: Vec<League>,
}

/// A fetch that has started and not (yet) succeeded.
#[derive(Serialize, Deserialize)]
struct Tried {
    at: i64,
    error: String,
}

/// What `file` keeps while it is younger than `fresh`, else a new fetch. After a failed fetch the next one waits
/// `FRESH_MS`, also across a restart, unless nothing was sent (`OFFLINE`). The second value says why an old copy was given.
fn kept_or_fetched<T: Serialize + DeserializeOwned>(
    file: &Path,
    fresh: i64,
    clock: Clock,
    fetched_at: impl Fn(&T) -> i64,
    fetch: impl FnOnce(Option<&T>) -> Result<T, String>,
) -> Result<(T, Option<String>), String> {
    // One at a time, so a second caller finds what the first one fetched.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());

    // Only now: waiting for another fetch can take a while.
    let now = clock();
    // A file that cannot be read is as good as none; it is fetched again.
    let kept: Option<T> = disk::read(file).unwrap_or(None);
    let kept = match kept {
        Some(t) if (0..fresh).contains(&(now - fetched_at(&t))) => return Ok((t, None)),
        other => other,
    };
    let tried_file = file.with_extension("tried");
    let tried: Option<Tried> = disk::read(&tried_file).unwrap_or(None);
    let wait = |error| format!("{error}; it waits 10 minutes between tries");
    let error = match tried {
        Some(t) if (0..FRESH_MS).contains(&(now - t.at)) => wait(t.error),
        _ => {
            let note = |error: String| disk::write(&tried_file, &Tried { at: clock(), error });
            // Noted before the first request, so a crash halfway also waits.
            note("the last try did not finish".into())?;
            match fetch(kept.as_ref()) {
                Ok(new) => {
                    disk::write(file, &new)?;
                    // Left behind it does no harm: the new prices are asked for first.
                    let _ = std::fs::remove_file(&tried_file);
                    return Ok((new, None));
                }
                Err(e) if e == OFFLINE => {
                    let _ = std::fs::remove_file(&tried_file);
                    format!("{e}; Refresh tries again")
                }
                Err(e) => {
                    note(e.clone())?;
                    wait(e)
                }
            }
        }
    };
    match kept {
        Some(old) => Ok((old, Some(error))),
        None => Err(error),
    }
}

pub fn leagues(dir: &Path, clock: Clock, fetch: Fetch) -> Result<Vec<League>, String> {
    let file = dir.join(LEAGUE_FILE);
    let get = |_: Option<&LeagueList>| {
        let text = fetch("leagues", &[])?;
        let list = serde_json::from_str(&text).map_err(|e| format!("poe.ninja leagues: {e}"))?;
        Ok(LeagueList {
            fetched_at: clock(),
            list,
        })
    };
    let at = |l: &LeagueList| l.fetched_at;
    kept_or_fetched(&file, LEAGUES_FRESH_MS, clock, at, get).map(|(l, _)| l.list)
}

/// The leagues on disk, however old the list is, without asking poe.ninja; none when there is no list.
pub fn saved_leagues(dir: &Path) -> Result<Vec<League>, String> {
    let kept: Option<LeagueList> = disk::read(&dir.join(LEAGUE_FILE))?;
    Ok(kept.map(|l| l.list).unwrap_or_default())
}

pub fn load(dir: &Path, league: &str, clock: Clock, fetch: Fetch) -> Result<Prices, String> {
    let file = dir.join("prices").join(disk::file_name(league));
    let at = |t: &PriceTable| t.fetched_at;
    let get = |kept: Option<&PriceTable>| fetch_table(league, kept, clock, fetch);
    kept_or_fetched(&file, FRESH_MS, clock, at, get).map(|(table, refresh_error)| Prices {
        table,
        refresh_error,
    })
}

/// The prices on disk, however old, without asking poe.ninja or waiting for a refresh that is under way.
pub fn saved(dir: &Path, league: &str) -> Result<Option<Prices>, String> {
    let table = disk::read(&dir.join("prices").join(disk::file_name(league)))?;
    Ok(table.map(|table| Prices {
        table,
        refresh_error: None,
    }))
}

fn fetch_list(league: &str, kind: &str, fetch: Fetch) -> Result<Overview, String> {
    let text = fetch(
        "exchange/current/overview",
        &[("league", league), ("type", kind)],
    )?;
    serde_json::from_str(&text).map_err(|e| format!("poe.ninja {kind}: {e}"))
}

/// Every list's prices. A list that fails, but for the first, keeps its prices from `kept`.
fn fetch_table(
    league: &str,
    kept: Option<&PriceTable>,
    clock: Clock,
    fetch: Fetch,
) -> Result<PriceTable, String> {
    let first = fetch_list(league, TYPES[0], fetch)?;
    let mut table = PriceTable {
        league: league.into(),
        fetched_at: 0,
        primary: first.core.primary.clone(),
        rates: first.core.rates.clone(),
        by_name: BTreeMap::new(),
        change: BTreeMap::new(),
        traded: BTreeMap::new(),
        old: BTreeMap::new(),
    };
    // Old prices in another currency are of no use.
    let kept = kept.filter(|k| k.primary == table.primary);
    add(&mut table, first);
    for kind in &TYPES[1..] {
        let list = fetch_list(league, kind, fetch).and_then(|list| {
            if list.core.primary == table.primary {
                return Ok(list);
            }
            Err(format!(
                "poe.ninja prices {kind} in {}, not {}",
                list.core.primary, table.primary
            ))
        });
        match list {
            Ok(list) => add(&mut table, list),
            // With the list's name it is not `OFFLINE`: poe.ninja has answered before this.
            Err(e) if table.old.len() == MAX_FAILED => return Err(format!("{kind}: {e}")),
            Err(_) => {
                let from =
                    kept.and_then(|k| k.old.get(*kind).copied().unwrap_or(Some(k.fetched_at)));
                table.old.insert(kind.to_string(), from);
            }
        }
    }
    // An unknown league is answered with empty lists, not an error.
    if table.by_name.is_empty() {
        return Err(format!("poe.ninja has no prices for the league {league}"));
    }
    if let Some(kept) = kept.filter(|_| !table.old.is_empty()) {
        for (name, price) in &kept.by_name {
            if !table.by_name.contains_key(name) {
                table.by_name.insert(name.clone(), *price);
                copy(&kept.change, &mut table.change, name);
                copy(&kept.traded, &mut table.traded, name);
            }
        }
    }
    // The ten minutes start at the last request, not the first.
    table.fetched_at = clock();
    Ok(table)
}

fn copy(from: &BTreeMap<String, f64>, to: &mut BTreeMap<String, f64>, name: &str) {
    if let Some(value) = from.get(name) {
        to.insert(name.into(), *value);
    }
}

fn add(table: &mut PriceTable, list: Overview) {
    let names: BTreeMap<_, _> = list.items.into_iter().map(|i| (i.id, i.name)).collect();
    for line in list.lines {
        let (Some(name), Some(value)) = (names.get(&line.id), line.primary_value) else {
            continue;
        };
        table.by_name.insert(name.clone(), value);
        if let Some(traded) = line.volume_primary_value {
            table.traded.insert(name.clone(), traded);
        }
        // The primary's own change is counted in another currency, unlike all the others.
        let change = line.sparkline.and_then(|s| s.total_change);
        if let Some(change) = change.filter(|_| line.id != table.primary) {
            table.change.insert(name.clone(), change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::TestDir;

    const CURRENCY: &str = include_str!("../../fixtures/poe-ninja/currency.json");
    const LEAGUES: &str = include_str!("../../fixtures/poe-ninja/leagues.json");
    const EMPTY: &str = r#"{"core":{"primary":"divine","rates":{}},"lines":[],"items":[]}"#;

    fn online(path: &str, query: Query) -> Result<String, String> {
        Ok(match path {
            "leagues" => LEAGUES,
            _ if query.contains(&("type", "Currency")) => CURRENCY,
            _ => EMPTY,
        }
        .into())
    }

    fn offline(_: &str, _: Query) -> Result<String, String> {
        Err("no network".into())
    }

    /// Answers one request after another with `answers`, and gives back what was asked, in small letters.
    fn server(answers: &'static [&'static str]) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let answer = |text: &&str| {
                let (mut stream, _) = listener.accept().unwrap();
                let lines = BufReader::new(&stream).lines().map(|l| l.unwrap());
                let head: Vec<_> = lines.take_while(|l| !l.is_empty()).collect();
                stream.write_all(text.as_bytes()).unwrap();
                head.join("\n").to_lowercase()
            };
            answers.iter().map(answer).collect()
        });
        (base, asked)
    }

    const ONE: &str =
        "HTTP/1.1 200 OK\r\nETag: W/one\r\nContent-Length: 3\r\nConnection: close\r\n\r\none";
    const TWO: &str =
        "HTTP/1.1 200 OK\r\nETag: W/two\r\nContent-Length: 3\r\nConnection: close\r\n\r\ntwo";
    const SAME: &str = "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n";

    #[test]
    fn a_list_that_has_not_changed_is_not_sent_again() {
        let dir = TestDir::new("same");
        let (base, asked) = server(&[ONE, SAME, TWO, SAME]);
        let get = || ask(&base, &dir.0, "x", &[("league", "A"), ("type", "B")]).unwrap();
        assert_eq!([get(), get(), get(), get()], ["one", "one", "two", "two"]);
        let asked = asked.join().unwrap();
        assert!(!asked[0].contains("if-none-match"));
        assert!(asked[1].contains("if-none-match: w/one"));
        assert!(asked[2].contains("if-none-match: w/one"));
        assert!(asked[3].contains("if-none-match: w/two"));
    }

    #[test]
    fn an_answer_that_cannot_be_kept_is_still_given() {
        let dir = TestDir::new("not-kept");
        std::fs::create_dir_all(&dir.0).unwrap();
        std::fs::write(dir.0.join("answers"), "in the way").unwrap();
        let (base, asked) = server(&[ONE]);
        assert_eq!(ask(&base, &dir.0, "x", &[]).unwrap(), "one");
        asked.join().unwrap();
    }

    #[test]
    fn each_list_has_its_own_kept_answer() {
        let dir = TestDir::new("own-answer");
        let (base, asked) = server(&[ONE, TWO, SAME]);
        let get = |kind| ask(&base, &dir.0, "x", &[("league", "A"), ("type", kind)]).unwrap();
        assert_eq!([get("B"), get("C"), get("B")], ["one", "two", "one"]);
        let asked = asked.join().unwrap();
        assert!(!asked[1].contains("if-none-match"));
        assert!(asked[2].contains("if-none-match: w/one"));
    }

    #[test]
    fn a_damaged_kept_answer_is_asked_for_in_full() {
        let dir = TestDir::new("damaged-answer");
        let (base, asked) = server(&[ONE, TWO]);
        let get = || ask(&base, &dir.0, "leagues", &[]).unwrap();
        assert_eq!(get(), "one");
        for file in std::fs::read_dir(dir.0.join("answers")).unwrap() {
            std::fs::write(file.unwrap().path(), "").unwrap();
        }
        assert_eq!(get(), "two");
        assert!(!asked.join().unwrap()[1].contains("if-none-match"));
    }

    #[test]
    fn a_request_says_which_app_asks_and_where_to_reach_it() {
        let dir = TestDir::new("contact");
        let (base, asked) = server(&[ONE]);
        ask(&base, &dir.0, "leagues", &[]).unwrap();
        let asked = asked.join().unwrap();
        assert!(asked[0].contains("user-agent: poe-local-stash/"));
        assert!(asked[0].contains("https://github.com/macrowalk/poe-local-stash"));
    }

    #[test]
    fn joins_names_to_prices() {
        let dir = TestDir::new("join");
        let p = load(&dir.0, "Standard", &|| 0, &online).unwrap();
        assert_eq!(p.table.primary, "divine");
        assert_eq!(p.table.by_name["Orb of Alchemy"], 0.003708);
        assert_eq!(p.table.rates["exalted"], 312.4);
    }

    #[test]
    fn prices_the_1_0_league_currency_and_verisium() {
        let dir = TestDir::new("league-currency");
        let list = |name: &str| {
            format!(
                r#"{{"core":{{"primary":"divine","rates":{{}}}},"lines":[{{"id":"a","primaryValue":2.0}}],"items":[{{"id":"a","name":"{name}"}}]}}"#
            )
        };
        let fetch = |path: &str, query: Query| match query {
            [_, ("type", "Forgemarks")] => Ok(list("Auric Gold")),
            [_, ("type", "Verisium")] => Ok(list("Swift Alloy")),
            _ => online(path, query),
        };
        let p = load(&dir.0, "Standard", &|| 0, &fetch).unwrap();
        assert_eq!(p.table.by_name["Auric Gold"], 2.0);
        assert_eq!(p.table.by_name["Swift Alloy"], 2.0);
    }

    /// Every list answers, but for those named, which fail.
    fn without<'a>(gone: &'a [&'a str]) -> impl Fn(&str, Query) -> Result<String, String> + 'a {
        move |path, query| match query {
            [_, ("type", kind)] if gone.contains(kind) => Err(format!("no {kind}")),
            [_, ("type", kind @ ("Verisium" | "Forgemarks"))] => Ok(format!(
                r#"{{"core":{{"primary":"divine","rates":{{}}}},"lines":[{{"id":"a","primaryValue":2.0}}],"items":[{{"id":"a","name":"{kind} item"}}]}}"#
            )),
            _ => online(path, query),
        }
    }

    #[test]
    fn a_list_that_fails_keeps_its_old_prices_and_the_rest_are_new() {
        let dir = TestDir::new("one-list");
        load(&dir.0, "Standard", &|| 5, &without(&[])).unwrap();
        for later in [FRESH_MS + 5, 2 * FRESH_MS + 5] {
            let p = load(&dir.0, "Standard", &|| later, &without(&["Verisium"])).unwrap();
            assert_eq!((p.table.fetched_at, p.refresh_error), (later, None));
            assert_eq!(p.table.by_name["Verisium item"], 2.0);
            assert_eq!(p.table.old, [("Verisium".to_string(), Some(5))].into());
        }
        let p = load(&dir.0, "Standard", &|| 3 * FRESH_MS + 5, &without(&[])).unwrap();
        assert_eq!(p.table.old, [].into());
    }

    #[test]
    fn a_list_that_never_came_is_named_and_does_not_stop_the_rest() {
        let dir = TestDir::new("never-list");
        let p = load(&dir.0, "Standard", &|| 5, &without(&["Verisium"])).unwrap();
        assert_eq!(p.table.old, [("Verisium".to_string(), None)].into());
        assert_eq!(p.table.by_name["Forgemarks item"], 2.0);
    }

    #[test]
    fn many_failing_lists_are_a_failed_refresh_and_the_asking_stops() {
        let dir = TestDir::new("many-lists");
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let calls = std::cell::Cell::new(0);
        let dying = |path: &str, query: Query| {
            calls.set(calls.get() + 1);
            match query {
                [_, ("type", "Currency")] => online(path, query),
                _ => Err("no network".to_string()),
            }
        };
        let p = load(&dir.0, "Standard", &|| FRESH_MS, &dying).unwrap();
        assert_eq!(p.table.fetched_at, 0);
        assert!(p.refresh_error.unwrap().contains("no network"));
        assert_eq!(calls.get(), 2 + MAX_FAILED);
    }

    #[test]
    fn keeps_the_week_s_change_and_the_trade_but_no_change_of_the_unit_itself() {
        let dir = TestDir::new("trend");
        let t = load(&dir.0, "Standard", &|| 0, &online).unwrap().table;
        assert_eq!(t.change["Orb of Alchemy"], -10.33);
        assert_eq!(t.traded["Orb of Alchemy"], 404.3);
        assert_eq!(t.change.get("Divine Orb"), None);
    }

    #[test]
    fn a_table_kept_by_an_older_build_is_still_good_offline() {
        let dir = TestDir::new("older-build");
        let file = dir.0.join("prices").join(disk::file_name("Standard"));
        let old = r#"{"league":"Standard","fetchedAt":0,"primary":"divine","rates":{},"byName":{"Chaos Orb":0.04}}"#;
        disk::write(
            &file,
            &serde_json::from_str::<serde_json::Value>(old).unwrap(),
        )
        .unwrap();
        let p = load(&dir.0, "Standard", &|| FRESH_MS, &offline).unwrap();
        assert_eq!(p.table.by_name["Chaos Orb"], 0.04);
    }

    #[test]
    fn a_fresh_table_is_not_fetched_again() {
        let dir = TestDir::new("fresh");
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let p = load(&dir.0, "Standard", &|| FRESH_MS - 1, &offline).unwrap();
        assert_eq!(p.refresh_error, None);
    }

    #[test]
    fn offline_keeps_the_old_table_and_says_why() {
        let dir = TestDir::new("offline");
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let p = load(&dir.0, "Standard", &|| FRESH_MS, &offline).unwrap();
        assert_eq!(p.table.fetched_at, 0);
        assert!(p.refresh_error.unwrap().contains("no network"));
        assert!(load(&dir.0, "Hardcore", &|| 0, &offline).is_err());
    }

    #[test]
    fn a_league_with_no_prices_is_an_error() {
        let dir = TestDir::new("empty");
        let e = load(&dir.0, "nope", &|| 0, &|_, _| Ok(EMPTY.into())).unwrap_err();
        assert!(e.contains("nope"));
    }

    #[test]
    fn leagues_are_kept_for_offline() {
        let dir = TestDir::new("leagues");
        let list = leagues(&dir.0, &|| 0, &online).unwrap();
        assert!(list.iter().any(|l| l.id == "Standard"));
        assert_eq!(
            leagues(&dir.0, &|| LEAGUES_FRESH_MS, &offline).unwrap(),
            list
        );
    }

    #[test]
    fn the_saved_league_list_is_there_however_old_and_empty_when_there_is_none() {
        let dir = TestDir::new("leagues-saved");
        assert_eq!(saved_leagues(&dir.0).unwrap(), []);
        let list = leagues(&dir.0, &|| 0, &online).unwrap();
        assert_eq!(saved_leagues(&dir.0).unwrap(), list);
    }

    #[test]
    fn a_kept_league_list_is_not_fetched_again() {
        let dir = TestDir::new("leagues-fresh");
        let list = leagues(&dir.0, &|| 0, &online).unwrap();
        let never = |_: &str, _: Query| panic!("fetched again");
        assert_eq!(
            leagues(&dir.0, &|| LEAGUES_FRESH_MS - 1, &never).unwrap(),
            list
        );
    }

    #[test]
    fn a_failed_fetch_is_not_tried_again_for_ten_minutes() {
        let dir = TestDir::new("backoff");
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let calls = std::cell::Cell::new(0);
        let failing = |_: &str, _: Query| {
            calls.set(calls.get() + 1);
            Err("server error".to_string())
        };
        for later in [0, 1, FRESH_MS - 1] {
            let p = load(&dir.0, "Standard", &|| FRESH_MS + later, &failing).unwrap();
            assert!(p.refresh_error.unwrap().contains("server error"));
            // Also with nothing kept to fall back on.
            let e = load(&dir.0, "Hardcore", &|| FRESH_MS + later, &failing).unwrap_err();
            assert!(e.contains("server error"));
            assert!(leagues(&dir.0, &|| FRESH_MS + later, &failing).is_err());
        }
        assert_eq!(calls.get(), 3);
        let p = load(&dir.0, "Standard", &|| 2 * FRESH_MS, &online).unwrap();
        assert_eq!((p.table.fetched_at, p.refresh_error), (2 * FRESH_MS, None));
    }

    #[test]
    fn a_try_that_never_got_out_is_followed_by_another_at_once() {
        let dir = TestDir::new("never-out");
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let lost = |_: &str, _: Query| Err(OFFLINE.to_string());
        let p = load(&dir.0, "Standard", &|| FRESH_MS, &lost).unwrap();
        assert_eq!(p.table.fetched_at, 0);
        assert!(!p.refresh_error.unwrap().contains("10 minutes"));
        let p = load(&dir.0, "Standard", &|| FRESH_MS + 2, &online).unwrap();
        assert_eq!((p.table.fetched_at, p.refresh_error), (FRESH_MS + 2, None));

        assert!(leagues(&dir.0, &|| 0, &lost).is_err());
        assert!(leagues(&dir.0, &|| 1, &online).is_ok());
    }

    #[test]
    fn once_poe_ninja_was_asked_the_next_try_still_waits() {
        let dir = TestDir::new("was-asked");
        let failing = |_: &str, _: Query| Err("server error".to_string());
        // The network goes away after poe.ninja has already answered once.
        let halfway = |path: &str, query: Query| match query {
            [_, ("type", "Currency")] => online(path, query),
            _ => Err(OFFLINE.to_string()),
        };
        let never = |_: &str, _: Query| panic!("asked too soon");
        for (league, fetch) in [("A", &failing as Fetch), ("B", &halfway)] {
            assert!(load(&dir.0, league, &|| 0, fetch).is_err());
            let e = load(&dir.0, league, &|| 1, &never).unwrap_err();
            assert!(e.contains("10 minutes"));
        }
    }

    #[test]
    fn only_errors_from_before_poe_ninja_count_as_offline() {
        use std::io::{Error, ErrorKind};
        let offline = |e: Error| says(ureq::Error::Io(e)) == OFFLINE;
        // Windows: no such host, try again, no recovery, no data.
        for code in 11001..=11004 {
            assert!(offline(Error::from_raw_os_error(code)));
        }
        assert!(offline(ErrorKind::NetworkUnreachable.into()));
        assert_eq!(says(ureq::Error::HostNotFound), OFFLINE);
        assert_eq!(says(ureq::Error::Timeout(ureq::Timeout::Resolve)), OFFLINE);
        assert_ne!(says(ureq::Error::Timeout(ureq::Timeout::Global)), OFFLINE);
        for kind in [
            ErrorKind::ConnectionRefused,
            ErrorKind::ConnectionReset,
            ErrorKind::TimedOut,
        ] {
            assert!(!offline(kind.into()));
        }
        for status in [403, 429, 500] {
            assert_ne!(says(ureq::Error::StatusCode(status)), OFFLINE);
        }
    }

    #[test]
    fn saved_prices_are_there_while_new_ones_are_still_coming() {
        let dir = TestDir::new("saved");
        assert_eq!(saved(&dir.0, "Standard").unwrap(), None);
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let during = |path: &str, query: Query| {
            // In the middle of a refresh, on another thread as in the app.
            let (send, got) = std::sync::mpsc::channel();
            let folder = dir.0.clone();
            std::thread::spawn(move || send.send(saved(&folder, "Standard")).unwrap());
            let old = got.recv_timeout(std::time::Duration::from_secs(5));
            assert_eq!(old.unwrap().unwrap().unwrap().table.fetched_at, 0);
            online(path, query)
        };
        let p = load(&dir.0, "Standard", &|| FRESH_MS, &during).unwrap();
        assert_eq!(p.table.fetched_at, FRESH_MS);
    }

    #[test]
    fn the_ten_minutes_count_from_the_last_request() {
        let dir = TestDir::new("slow");
        let time = std::cell::Cell::new(0);
        let slow = |path: &str, query: Query| {
            time.set(time.get() + 10_000);
            online(path, query)
        };
        load(&dir.0, "Standard", &|| time.get(), &slow).unwrap();
        let ended = time.get();
        let never = |_: &str, _: Query| panic!("fetched too soon");
        load(&dir.0, "Standard", &|| ended + FRESH_MS - 1, &never).unwrap();

        // A failure counts from its end too.
        let failing = |_: &str, _: Query| {
            time.set(time.get() + 10_000);
            Err("server error".to_string())
        };
        assert!(load(&dir.0, "Hardcore", &|| time.get(), &failing).is_err());
        let ended = time.get();
        assert!(load(&dir.0, "Hardcore", &|| ended + FRESH_MS - 1, &never).is_err());
    }

    #[test]
    fn a_damaged_file_is_fetched_again() {
        let dir = TestDir::new("damaged");
        load(&dir.0, "Standard", &|| 0, &online).unwrap();
        let file = dir.0.join("prices").join(disk::file_name("Standard"));
        for name in [file.clone(), file.with_extension("tried")] {
            std::fs::write(name, "").unwrap();
        }
        let p = load(&dir.0, "Standard", &|| 1, &online).unwrap();
        assert_eq!(p.table.by_name["Orb of Alchemy"], 0.003708);
    }

    #[test]
    fn two_requests_at_once_fetch_once() {
        let dir = TestDir::new("prices-at-once");
        let calls = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    let slow = |path: &str, query: Query| {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        online(path, query)
                    };
                    load(&dir.0, "Standard", &|| 0, &slow).unwrap();
                });
            }
        });
        assert_eq!(calls.into_inner(), TYPES.len());
    }
}
