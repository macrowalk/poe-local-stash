//! Where the window stands and how large it is, kept for the next start.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::disk;

/// In the screen's own pixels.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Place {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

/// The part of a screen that windows can use.
#[derive(Clone, Copy)]
struct Area {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// What to keep after the window was seen so. A maximized one keeps the place it goes back to.
fn next(last: Option<Place>, seen: Place) -> Place {
    match last {
        Some(last) if seen.maximized => Place {
            maximized: true,
            ..last
        },
        _ => seen,
    }
}

/// Whether enough of the title bar is on a screen to drag the window by. A screen can be gone since the last time.
fn reachable(place: &Place, areas: &[Area]) -> bool {
    const TITLE_BAR: u32 = 30;
    let shared = |a: i32, a_long: u32, b: i32, b_long: u32| {
        let end = (i64::from(a) + i64::from(a_long)).min(i64::from(b) + i64::from(b_long));
        end - i64::from(a.max(b))
    };
    areas.iter().any(|area| {
        shared(place.x, place.width, area.x, area.width) >= 100
            && shared(place.y, TITLE_BAR, area.y, area.height) >= 10
    })
}

fn see(window: &WebviewWindow) -> tauri::Result<Place> {
    let (at, size) = (window.outer_position()?, window.inner_size()?);
    Ok(Place {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
        maximized: window.is_maximized()?,
    })
}

fn put(window: &WebviewWindow, place: &Place) -> tauri::Result<()> {
    let areas: Vec<Area> = window
        .available_monitors()?
        .iter()
        .map(|m| m.work_area())
        .map(|a| Area {
            x: a.position.x,
            y: a.position.y,
            width: a.size.width,
            height: a.size.height,
        })
        .collect();
    if reachable(place, &areas) {
        // The place first: on a screen with another scale Windows changes the size.
        window.set_position(PhysicalPosition::new(place.x, place.y))?;
        window.set_size(PhysicalSize::new(place.width, place.height))?;
    }
    if place.maximized {
        window.maximize()?;
    }
    Ok(())
}

/// Keeps the place of the window from now on.
pub struct Keeper {
    changed: Sender<()>,
    last: Arc<Mutex<Option<Place>>>,
    file: PathBuf,
}

impl Keeper {
    /// Puts the window where it was the last time and shows it. It is hidden until then, so it does not jump.
    pub fn start(window: &WebviewWindow, dir: &Path) -> Self {
        let file = dir.join("window.json");
        let kept = disk::read::<Place>(&file).unwrap_or_else(|why| {
            eprintln!("{why}");
            None
        });
        if let Some(Err(why)) = kept.map(|place| put(window, &place)) {
            eprintln!("{why}");
        }
        if let Err(why) = window.show() {
            eprintln!("{why}");
        }
        let last = Arc::new(Mutex::new(kept.or_else(|| see(window).ok())));
        let (changed, changes) = channel();
        let (w, l, f) = (window.clone(), last.clone(), file.clone());
        std::thread::spawn(move || {
            // Looked at only once it is still: while it is being maximized it is moved before it says so.
            while changes.recv().is_ok() {
                loop {
                    match changes.recv_timeout(Duration::from_millis(500)) {
                        Ok(()) => {}
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                keep(&w, &l, &f);
            }
        });
        Self {
            changed,
            last,
            file,
        }
    }

    pub fn changed(&self) {
        let _ = self.changed.send(());
    }

    pub fn closing(&self, window: &WebviewWindow) {
        keep(window, &self.last, &self.file);
    }
}

fn keep(window: &WebviewWindow, last: &Mutex<Option<Place>>, file: &Path) {
    // A minimized window has no place of its own.
    if window.is_minimized().unwrap_or(true) {
        return;
    }
    // Seen before the lock is taken: the window answers on the main thread, which may be waiting for the lock.
    let Ok(seen) = see(window) else { return };
    let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
    let place = next(*last, seen);
    if *last != Some(place) {
        *last = Some(place);
        if let Err(why) = disk::write(file, &place) {
            eprintln!("{why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Place = Place {
        x: 300,
        y: 200,
        width: 1000,
        height: 700,
        maximized: false,
    };
    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 2560,
        height: 1400,
    };
    const LEFT: Area = Area { x: -1920, ..SCREEN };

    #[test]
    fn a_maximized_window_keeps_the_place_it_goes_back_to() {
        let full = Place {
            x: -8,
            y: -8,
            width: 2560,
            height: 1400,
            maximized: true,
        };
        let kept = next(Some(PLACE), full);
        assert_eq!(
            kept,
            Place {
                maximized: true,
                ..PLACE
            }
        );
        let moved = Place { x: 50, ..PLACE };
        assert_eq!(next(Some(kept), moved), moved);
        assert_eq!(next(None, full), full);
    }

    #[test]
    fn a_window_on_a_screen_that_is_gone_is_not_put_back_there() {
        let on_left = Place { x: -1500, ..PLACE };
        assert!(reachable(&on_left, &[SCREEN, LEFT]));
        assert!(!reachable(&on_left, &[SCREEN]));
        assert!(!reachable(&PLACE, &[]));
    }

    #[test]
    fn the_title_bar_must_be_in_reach() {
        let at = |x, y| reachable(&Place { x, y, ..PLACE }, &[SCREEN]);
        // At the edges Windows counts an unseen border of some pixels.
        assert!(at(-8, 0) && at(-8, -8));
        // Half out at a side or the bottom is where the player put it.
        assert!(at(-500, 200) && at(2000, 1300));
        assert!(!at(-980, 200) && !at(2540, 200));
        assert!(!at(300, -300) && !at(300, 1398));
    }
}
