mod backup;
mod disk;
mod game;
mod history;
mod prices;
pub mod reader;
mod stash;
mod update;
mod value;
mod window;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

#[derive(Serialize)]
struct View {
    prices: prices::Prices,
    /// `None` until a page of this league is read.
    valuation: Option<value::Valuation>,
    history: Vec<history::Point>,
    /// The older readings a gain can be counted from, newest first.
    readings: Vec<i64>,
    gain: Option<value::Gain>,
    /// The stash pages the key can read.
    readable: Vec<&'static str>,
    /// Where each of those pages has its slots.
    layouts: BTreeMap<&'static str, Vec<reader::Place>>,
}

/// The league on the screen, which a reading belongs to.
#[derive(Default)]
struct Shown(Mutex<String>);

/// What holds the key that reads the stash, or why nothing can.
struct ReadKey(Result<game::Keys, String>);

#[derive(Serialize)]
struct Taken {
    /// The key as the player reads it.
    name: String,
    /// Why the key is not held.
    problem: Option<String>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}

fn league_dir(dir: &Path, league: &str) -> PathBuf {
    dir.join("snapshots")
        .join(disk::file_name(league).trim_end_matches(".json"))
}

/// Held while saved stashes or the history are read and changed, so two changes at once cannot undo each other.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The numbers the league's stashes are saved under, newest last.
fn saved(dir: &Path, league: &str) -> Result<Vec<i64>, String> {
    let folder = league_dir(dir, league);
    let entries = match std::fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", folder.display())),
    };
    let number = |e: std::fs::DirEntry| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok();
    let mut all: Vec<i64> = entries.flatten().filter_map(number).collect();
    all.sort_unstable();
    Ok(all)
}

fn write(dir: &Path, number: i64, snapshot: &stash::Snapshot) -> Result<(), String> {
    let file = league_dir(dir, &snapshot.league).join(format!("{number}.json"));
    disk::write(&file, snapshot)
}

/// Saves a stash as the league's newest. Its number is the time now, or one more than the last number when that is
/// later, so the newest stash stays the newest when the clock is set back.
fn save(dir: &Path, now: i64, snapshot: &stash::Snapshot) -> Result<(), String> {
    let last = saved(dir, &snapshot.league)?.pop();
    write(dir, last.map_or(now, |last| now.max(last + 1)), snapshot)
}

fn load(dir: &Path, league: &str, number: i64) -> Result<Option<stash::Snapshot>, String> {
    let file = league_dir(dir, league).join(format!("{number}.json"));
    Ok(disk::read(&file)?.filter(|s: &stash::Snapshot| s.source == stash::SCREEN))
}

/// The league's newest stash and its number.
fn newest(dir: &Path, league: &str) -> Result<Option<(i64, stash::Snapshot)>, String> {
    for number in saved(dir, league)?.into_iter().rev() {
        if let Some(snapshot) = load(dir, league, number)? {
            return Ok(Some((number, snapshot)));
        }
    }
    Ok(None)
}

/// The stash on the screen.
fn latest(dir: &Path, league: &str) -> Result<Option<stash::Snapshot>, String> {
    Ok(newest(dir, league)?.map(|(_, snapshot)| snapshot))
}

/// Pages read less than this apart belong to one reading of the stash.
const APART_MS: i64 = 600_000;
/// So many older readings are offered to compare with.
const MAX_READINGS: usize = 30;

/// The number of the last stash of each older reading, newest first. The reading going on now is not among them.
fn ends(dir: &Path, league: &str) -> Result<Vec<i64>, String> {
    let all = saved(dir, league)?;
    let ends = all.windows(2).filter(|w| w[1] - w[0] >= APART_MS);
    Ok(ends.map(|w| w[0]).rev().collect())
}

/// The older readings that `now` can be compared with, newest first.
fn readings(dir: &Path, league: &str, now: &stash::Snapshot) -> Result<Vec<i64>, String> {
    let mut found = Vec::new();
    for number in ends(dir, league)? {
        if load(dir, league, number)?.is_some_and(|old| value::comparable(&old, now)) {
            found.push(number);
        }
        if found.len() == MAX_READINGS {
            break;
        }
    }
    Ok(found)
}

/// The last reading up to `time` that `now` can be compared with, else the first one after it.
fn reading_at(
    dir: &Path,
    league: &str,
    now: &stash::Snapshot,
    time: i64,
) -> Result<Option<i64>, String> {
    let (before, after): (Vec<i64>, Vec<i64>) =
        ends(dir, league)?.into_iter().partition(|n| *n <= time);
    for number in before.into_iter().chain(after.into_iter().rev()) {
        if load(dir, league, number)?.is_some_and(|old| value::comparable(&old, now)) {
            return Ok(Some(number));
        }
    }
    Ok(None)
}

/// The reading to compare with when none is picked: the last from before `today`, else the oldest.
fn baseline(readings: &[i64], today: i64) -> Option<i64> {
    let before = readings.iter().copied().find(|r| *r < today);
    before.or(readings.last().copied())
}

/// Keeps the prices with the newest stash when they are of the time it was read, to tell later what they did since.
fn note_prices(dir: &Path, league: &str, prices: &prices::PriceTable) -> Result<(), String> {
    match newest(dir, league)? {
        Some((number, mut stash))
            if stash.each.is_none() && (prices.fetched_at - stash.taken_at).abs() < APART_MS =>
        {
            stash.note_prices(&prices.by_name);
            write(dir, number, &stash)
        }
        _ => Ok(()),
    }
}

/// Removes the stashes nothing shows any more: a reading is compared with by its last one, so those before it can go.
/// The newest two stay, the second in case the newest gets damaged. Files that are no reading stay too.
fn thin_out(dir: &Path, league: &str) -> Result<(), String> {
    let all = saved(dir, league)?;
    let older = &all[..all.len().saturating_sub(1)];
    for pair in older.windows(2).filter(|w| w[1] - w[0] < APART_MS) {
        if load(dir, league, pair[0])?.is_some() {
            let file = league_dir(dir, league).join(format!("{}.json", pair[0]));
            std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    Ok(())
}

/// Puts a page into the newest stash.
fn add_page(dir: &Path, league: &str, now: i64, reads: &reader::Reads) -> Result<(), String> {
    let _one = one_at_a_time();
    let before = latest(dir, league)?;
    save(dir, now, &stash::with_page(before, league, now, reads))?;
    // The page is saved; what could not be removed now is tried again after the next one.
    let _ = thin_out(dir, league);
    Ok(())
}

fn fill(dir: &Path, league: &str, taken_at: i64, answer: &stash::Answer) -> Result<(), String> {
    let _one = one_at_a_time();
    let (number, mut snapshot) = newest(dir, league)?
        .filter(|(_, s)| s.taken_at == taken_at)
        .ok_or("the stash was read again since")?;
    stash::fill(&mut snapshot, answer)?;
    write(dir, number, &snapshot)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn leagues(app: AppHandle) -> Result<Vec<prices::League>, String> {
    let dir = data_dir(&app)?;
    blocking(move || prices::leagues(&dir, &now_ms, &|p, q| prices::http(&dir, p, q))).await
}

/// The leagues known from before, without waiting for poe.ninja.
#[tauri::command]
async fn saved_leagues(app: AppHandle) -> Result<Vec<prices::League>, String> {
    let dir = data_dir(&app)?;
    blocking(move || {
        // The screen asks this first and goes no further when it fails, so an early build that cannot make the copy
        // changes nothing.
        backup::before_early(&dir, update::VERSION, now_ms())?;
        prices::saved_leagues(&dir)
    })
    .await
}

/// What the screen shows of a league. The gain is counted from the last reading up to the time `since`, or else from the last one before
/// `today`, the time the player's day began. With `saved` only the prices on disk are used, and it is `None` when there
/// are none.
#[tauri::command]
async fn view(
    app: AppHandle,
    shown: State<'_, Shown>,
    league: String,
    since: Option<i64>,
    today: i64,
    saved: bool,
) -> Result<Option<View>, String> {
    *shown.0.lock().map_err(|e| e.to_string())? = league.clone();
    let dir = data_dir(&app)?;
    blocking(move || {
        let prices = if saved {
            match prices::saved(&dir, &league)? {
                Some(prices) => prices,
                None => return Ok(None),
            }
        } else {
            prices::load(&dir, &league, &now_ms, &|p, q| prices::http(&dir, p, q))?
        };
        let _one = one_at_a_time();
        note_prices(&dir, &league, &prices.table)?;
        let now = latest(&dir, &league)?;
        let valuation = now.as_ref().map(|s| value::value(s, &prices.table));
        let history = history::note(&dir, &league, valuation.as_ref(), &prices.table)?;
        let mut readings = now
            .as_ref()
            .map_or(Ok(vec![]), |now| readings(&dir, &league, now))?;
        let since = match (&now, since) {
            (Some(now), Some(time)) => reading_at(&dir, &league, now, time)?,
            _ => baseline(&readings, today),
        };
        // One picked on the chart can be older than those offered.
        if let Some(since) = since.filter(|s| !readings.contains(s)) {
            readings.push(since);
        }
        let mut gain = match (now, since) {
            (Some(now), Some(since)) => {
                load(&dir, &league, since)?.map(|old| value::gain(since, &old, &now, &prices.table))
            }
            _ => None,
        };
        if let Some(gain) = gain.as_mut().filter(|g| g.before.is_none()) {
            let then = history.iter().rfind(|p| p.from <= gain.since);
            gain.before = then.map(|p| p.total);
        }
        Ok(Some(View {
            prices,
            valuation,
            history,
            readings,
            gain,
            readable: reader::PAGES.iter().map(|p| p.name).collect(),
            layouts: reader::PAGES
                .iter()
                .map(|p| (p.name, p.places().collect()))
                .collect(),
        }))
    })
    .await
}

/// Saves what the player says of an item the reader was not sure of.
#[tauri::command]
async fn fill_count(
    app: AppHandle,
    league: String,
    taken_at: i64,
    answer: stash::Answer,
) -> Result<(), String> {
    let dir = data_dir(&app)?;
    blocking(move || fill(&dir, &league, taken_at, &answer)).await
}

#[tauri::command]
fn take_key(keys: State<ReadKey>, key: Option<String>) -> Result<Taken, String> {
    let key = key.as_deref().map(game::Key::parse).transpose()?;
    let name = key.as_ref().map(|k| k.name.clone()).unwrap_or_default();
    let taken = match &keys.0 {
        Ok(keys) => keys.take(key),
        Err(why) => Err(why.clone()),
    };
    Ok(Taken {
        name,
        problem: taken.err(),
    })
}

#[tauri::command]
fn version() -> &'static str {
    update::VERSION
}

#[tauri::command]
fn open_repo() {
    update::open_repo();
}

/// The version of a newer release, if there is one. With `early` unfinished builds count too.
#[tauri::command]
async fn check_update(early: bool) -> Result<Option<String>, String> {
    blocking(move || Ok(update::check(early)?.map(|found| found.note.version))).await
}

/// Replaces this app by the newest release and starts that.
#[tauri::command]
async fn install_update(app: AppHandle, early: bool) -> Result<(), String> {
    blocking(move || update::install(early)).await?;
    app.exit(0);
    Ok(())
}

/// One picture, and the league on the screen, which it belongs to.
fn take(app: &AppHandle, key: &str) -> Result<(String, game::Picture), String> {
    let picture = game::picture(key)?;
    let league = app
        .state::<Shown>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    if league.is_empty() {
        return Err("Choose a league first".into());
    }
    Ok((league, picture))
}

/// Reads the picture into the league's newest stash. Returns the league.
fn read_page(
    app: &AppHandle,
    (league, picture): (String, game::Picture),
) -> Result<String, String> {
    let reads = reader::read(&reader::Frame::new(
        picture.width,
        picture.height,
        &picture.rgb,
    ))?;
    let dir = data_dir(app)?;
    add_page(&dir, &league, now_ms(), &reads)?;
    Ok(league)
}

/// Asks the webview to use little memory while the window is minimized. Its scripts go on, so a tab read then still arrives.
#[cfg(windows)]
fn save_memory(window: &tauri::WebviewWindow, minimized: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows::core::Interface;
    let level = if minimized {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    // An older WebView2 does not have it; the app then works as before.
    let _ = window.with_webview(move |webview| {
        // SAFETY: tauri runs this on the thread the webview belongs to.
        let _ = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|w| w.cast::<ICoreWebView2_19>())
                .and_then(|w| w.SetMemoryUsageTargetLevel(level))
        };
    });
}

#[cfg(not(windows))]
fn save_memory(_window: &tauri::WebviewWindow, _minimized: bool) {}

pub fn run() {
    let was_minimized = AtomicBool::new(false);
    tauri::Builder::default()
        .manage(Shown::default())
        .on_window_event(move |window, event| {
            if let (Some(keeper), Some(window)) = (
                window.try_state::<window::Keeper>(),
                window.get_webview_window(window.label()),
            ) {
                match event {
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) => keeper.changed(),
                    WindowEvent::CloseRequested { .. } => keeper.closing(&window),
                    _ => {}
                }
            }
            // Windows tells a minimized window that its size is 0 by 0.
            let WindowEvent::Resized(size) = event else {
                return;
            };
            let minimized = size.width == 0 && size.height == 0;
            if was_minimized.swap(minimized, Ordering::Relaxed) != minimized {
                if let Some(window) = window.get_webview_window(window.label()) {
                    save_memory(&window, minimized);
                }
            }
        })
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                app.manage(window::Keeper::start(&window, &data_dir(app.handle())?));
            }
            // After an update the old app may still be closing, and it holds the key until it is gone.
            if let Ok(exe) = std::env::current_exe() {
                let updated = std::env::args().any(|a| a == update::UPDATED);
                update::clear_old(
                    &exe,
                    std::time::Duration::from_secs(if updated { 5 } else { 0 }),
                );
            }
            // The picture is taken at the press and read on another thread: the next press must not wait for it, or its
            // picture would show a later tab.
            let (hand, pictures) = std::sync::mpsc::channel::<Result<_, String>>();
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                for taken in pictures {
                    let _ = match taken.and_then(|t| read_page(&handle, t)) {
                        Ok(league) => handle.emit("stash-read", league),
                        Err(why) => handle.emit("read-failed", why),
                    };
                }
            });
            let handle = app.handle().clone();
            // The screen takes the key, since the player's choice is kept there.
            let keys = game::Keys::listen(move |key| {
                let _ = hand.send(take(&handle, key));
            });
            app.manage(ReadKey(keys));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            leagues,
            saved_leagues,
            view,
            fill_count,
            take_key,
            check_update,
            install_update,
            version,
            open_repo
        ])
        .run(tauri::generate_context!())
        .expect("the app could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAGUE: &str = "Conquerors of Wraeclast";

    /// A picture of this page with one item on it.
    fn read(dir: &Path, now: i64, page: &'static str, count: reader::Count) {
        let reads = reader::Reads {
            page,
            fixed: vec![reader::Reading {
                name: "Divine Orb",
                count,
            }],
            free: vec![],
        };
        add_page(dir, LEAGUE, now, &reads).unwrap();
    }

    fn shown(dir: &Path) -> stash::Snapshot {
        latest(dir, LEAGUE).unwrap().unwrap()
    }

    #[test]
    fn only_the_league_asked_for_is_shown() {
        let dir = disk::TestDir::new("league");
        assert_eq!(latest(&dir.0, LEAGUE).unwrap(), None);
        read(&dir.0, 1000, "Currency", reader::Count::Exact(5));
        assert!(latest(&dir.0, LEAGUE).unwrap().is_some());
        assert_eq!(latest(&dir.0, "Standard").unwrap(), None);
    }

    #[test]
    fn a_page_is_shown_after_the_clock_went_back() {
        let dir = disk::TestDir::new("clock-back");
        read(&dir.0, 2000, "Currency", reader::Count::Exact(5));
        read(&dir.0, 1000, "Ritual", reader::Count::Exact(6));
        assert_eq!(shown(&dir.0).pages.len(), 2);
    }

    #[test]
    fn a_damaged_stash_is_set_aside_and_the_one_before_it_is_shown() {
        let dir = disk::TestDir::new("damaged-stash");
        read(&dir.0, 1000, "Currency", reader::Count::Exact(5));
        read(&dir.0, 2000, "Ritual", reader::Count::Exact(6));
        let file = |name| league_dir(&dir.0, LEAGUE).join(name);
        std::fs::write(file("2000.json"), "").unwrap();
        assert_eq!(shown(&dir.0).taken_at, 1000);
        assert!(file("2000.bad").exists());
        read(&dir.0, 3000, "Ritual", reader::Count::Exact(6));
        assert_eq!(shown(&dir.0).pages.len(), 2);
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_not_an_empty_stash() {
        let dir = disk::TestDir::new("no-folder");
        std::fs::create_dir_all(dir.0.join("snapshots")).unwrap();
        std::fs::write(league_dir(&dir.0, LEAGUE), "in the way").unwrap();
        assert!(latest(&dir.0, LEAGUE).is_err());
    }

    #[test]
    fn a_file_imported_by_an_older_build_is_passed_over() {
        let dir = disk::TestDir::new("old-import");
        read(&dir.0, 1000, "Currency", reader::Count::Exact(5));
        let mut imported = shown(&dir.0);
        imported.source = "file".into();
        imported.taken_at = 2000;
        save(&dir.0, 2000, &imported).unwrap();
        assert_eq!(shown(&dir.0).taken_at, 1000);
    }

    const MIN: i64 = 60_000;

    #[test]
    fn pages_read_in_a_row_are_one_reading_to_compare_with() {
        let dir = disk::TestDir::new("readings");
        for (at, count) in [(0, 1), (8, 2), (16, 3), (60, 4), (200, 5), (205, 6)] {
            read(&dir.0, at * MIN, "Currency", reader::Count::Exact(count));
        }
        let now = shown(&dir.0);
        assert_eq!(
            readings(&dir.0, LEAGUE, &now).unwrap(),
            [60 * MIN, 16 * MIN]
        );
    }

    #[test]
    fn only_the_last_stash_of_each_reading_and_the_newest_two_are_kept() {
        let dir = disk::TestDir::new("thinned");
        for (at, count) in [
            (0, 1),
            (8, 2),
            (16, 3),
            (60, 4),
            (200, 5),
            (205, 6),
            (209, 7),
        ] {
            read(&dir.0, at * MIN, "Currency", reader::Count::Exact(count));
        }
        let kept = [16, 60, 205, 209].map(|at| at * MIN);
        assert_eq!(saved(&dir.0, LEAGUE).unwrap(), kept);
        let now = shown(&dir.0);
        assert_eq!(now.items[0].stack, 7);
        assert_eq!(
            readings(&dir.0, LEAGUE, &now).unwrap(),
            [60 * MIN, 16 * MIN]
        );
        let old = load(&dir.0, LEAGUE, 16 * MIN).unwrap().unwrap();
        assert_eq!(old.items[0].stack, 3);
    }

    #[test]
    fn a_file_that_is_no_reading_is_not_cleared_away() {
        let dir = disk::TestDir::new("thinned-import");
        read(&dir.0, 0, "Currency", reader::Count::Exact(1));
        let mut imported = shown(&dir.0);
        imported.source = "file".into();
        save(&dir.0, 1000, &imported).unwrap();
        for at in [2000, 3000, 4000] {
            read(&dir.0, at, "Currency", reader::Count::Exact(1));
        }
        assert_eq!(saved(&dir.0, LEAGUE).unwrap(), [1000, 3000, 4000]);
    }

    #[test]
    fn a_reading_with_no_page_in_common_is_not_offered() {
        let dir = disk::TestDir::new("readings-none");
        read(&dir.0, 0, "Currency", reader::Count::Exact(1));
        let mut now = shown(&dir.0);
        now.pages[0].slots = 0;
        read(&dir.0, 60 * MIN, "Currency", reader::Count::Exact(1));
        assert!(readings(&dir.0, LEAGUE, &now).unwrap().is_empty());
    }

    #[test]
    fn compares_with_the_last_before_today_else_the_oldest() {
        let all = [50, 40, 30, 20];
        assert_eq!(baseline(&all, 35), Some(30));
        assert_eq!(baseline(&all, 10), Some(20));
        assert_eq!(baseline(&[], 10), None);
    }

    #[test]
    fn a_time_picked_on_the_chart_means_the_last_reading_up_to_then() {
        let dir = disk::TestDir::new("picked-time");
        for at in [10, 60, 200, 400] {
            read(&dir.0, at * MIN, "Currency", reader::Count::Exact(1));
        }
        let now = shown(&dir.0);
        let at = |time: i64| reading_at(&dir.0, LEAGUE, &now, time * MIN).unwrap();
        assert_eq!(at(60), Some(60 * MIN));
        assert_eq!(at(199), Some(60 * MIN));
        // Later than all, and before all.
        assert_eq!(at(400), Some(200 * MIN));
        assert_eq!(at(1), Some(10 * MIN));
        // One that cannot be compared gives way to the one before it.
        let mut other = load(&dir.0, LEAGUE, 200 * MIN).unwrap().unwrap();
        other.pages[0].slots = 0;
        write(&dir.0, 200 * MIN, &other).unwrap();
        assert_eq!(at(300), Some(60 * MIN));
    }

    fn at_price(each: f64, fetched_at: i64) -> prices::PriceTable {
        prices::PriceTable {
            league: LEAGUE.into(),
            fetched_at,
            primary: "divine".into(),
            rates: Default::default(),
            by_name: [("Divine Orb".to_string(), each)].into(),
            change: Default::default(),
            traded: Default::default(),
            old: Default::default(),
        }
    }

    #[test]
    fn a_stash_keeps_the_prices_of_its_time_only() {
        let dir = disk::TestDir::new("prices-then");
        let each = |stash: stash::Snapshot| stash.each.map(|e| e["Divine Orb"]);
        read(&dir.0, 60 * MIN, "Currency", reader::Count::Exact(1));
        let note = |table| note_prices(&dir.0, LEAGUE, &table).unwrap();
        note(at_price(9.0, 200 * MIN));
        assert_eq!(each(shown(&dir.0)), None);
        note(at_price(2.0, 55 * MIN));
        note(at_price(3.0, 61 * MIN));
        assert_eq!(each(shown(&dir.0)), Some(2.0));
        read(&dir.0, 90 * MIN, "Currency", reader::Count::Exact(1));
        assert_eq!(each(shown(&dir.0)), None);
    }

    #[test]
    fn answers_and_readings_at_once_all_stay() {
        let dir = disk::TestDir::new("at-once");
        std::thread::scope(|s| {
            for page in reader::PAGES.iter().map(|p| p.name) {
                let dir = &dir.0;
                s.spawn(move || read(dir, 1000, page, reader::Count::Exact(1)));
            }
        });
        assert_eq!(shown(&dir.0).pages.len(), reader::PAGES.len());
    }

    #[test]
    fn an_answer_goes_into_the_stash_that_is_shown() {
        let dir = disk::TestDir::new("fill");
        read(
            &dir.0,
            2000,
            "Currency",
            reader::Count::Unsure(reader::Why::Shortened),
        );
        let answer = |count| stash::Answer {
            tab: "Currency".into(),
            slot: None,
            name: "Divine Orb".into(),
            count,
        };
        assert!(fill(&dir.0, LEAGUE, 1999, &answer(7)).is_err());
        fill(&dir.0, LEAGUE, 2000, &answer(7)).unwrap();
        assert_eq!(shown(&dir.0).items[0].stack, 7);
        assert_eq!(shown(&dir.0).unsure, []);
    }
}
