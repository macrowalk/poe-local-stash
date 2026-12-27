//! A copy of the player's readings, made the first time each unfinished build runs, in case that build spoils them.

use std::path::Path;

use crate::update;

/// What the player cannot get again. Prices are fetched anew.
const FOLDERS: [&str; 2] = ["snapshots", "history"];
const KEPT: usize = 5;

/// Copies the readings to `backups/<time>-<version>` when `version` is an early one that has not done so yet. The
/// newest few copies are kept.
pub fn before_early(dir: &Path, version: &str, now: i64) -> Result<(), String> {
    if !update::is_early(version) {
        return Ok(());
    }
    make(dir, version, now)
        .map_err(|e| format!("Your readings could not be backed up for this early version: {e}"))
}

fn make(dir: &Path, version: &str, now: i64) -> std::io::Result<()> {
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups)?;
    let mut done = vec![];
    for entry in std::fs::read_dir(&backups)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        // Another name is a copy that was cut short, or not ours.
        if let Some((time, of)) = name.split_once('-') {
            if let Ok(time) = time.parse::<i64>() {
                if of == version {
                    return Ok(());
                }
                done.push((time, name));
            }
        }
    }
    let part = backups.join("part");
    if part.exists() {
        std::fs::remove_dir_all(&part)?;
    }
    std::fs::create_dir(&part)?;
    for folder in FOLDERS {
        if dir.join(folder).exists() {
            copy(&dir.join(folder), &part.join(folder))?;
        }
    }
    std::fs::rename(&part, backups.join(format!("{now}-{version}")))?;
    done.sort();
    let spare = (done.len() + 1).saturating_sub(KEPT);
    for (_, name) in &done[..spare] {
        // One that stays does no harm.
        let _ = std::fs::remove_dir_all(backups.join(name));
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::TestDir;

    fn stash(name: &str) -> TestDir {
        let dir = TestDir::new(name);
        std::fs::create_dir_all(dir.0.join("snapshots/Standard")).unwrap();
        std::fs::write(dir.0.join("snapshots/Standard/1.json"), "old").unwrap();
        dir
    }

    fn copies(dir: &TestDir) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir.0.join("backups"))
            .map(|all| all.map(|e| e.unwrap().file_name().into_string().unwrap()))
            .map(Iterator::collect)
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn an_early_version_copies_the_readings_once() {
        let dir = stash("backup-once");
        before_early(&dir.0, "1.4.0-dev.1", 100).unwrap();
        std::fs::write(dir.0.join("snapshots/Standard/1.json"), "spoiled").unwrap();
        before_early(&dir.0, "1.4.0-dev.1", 200).unwrap();
        assert_eq!(copies(&dir), ["100-1.4.0-dev.1"]);
        let kept = dir
            .0
            .join("backups/100-1.4.0-dev.1/snapshots/Standard/1.json");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "old");
    }

    #[test]
    fn a_finished_version_makes_no_copy() {
        let dir = stash("backup-none");
        before_early(&dir.0, "1.4.0", 100).unwrap();
        assert!(copies(&dir).is_empty());
    }

    #[test]
    fn only_the_newest_copies_are_kept() {
        let dir = stash("backup-few");
        for n in 1..=7 {
            before_early(&dir.0, &format!("1.4.0-dev.{n}"), 100 + n).unwrap();
        }
        assert_eq!(copies(&dir).len(), KEPT);
        assert_eq!(copies(&dir)[0], "103-1.4.0-dev.3");
    }

    #[test]
    fn a_copy_that_cannot_be_made_says_so() {
        let dir = stash("backup-fails");
        std::fs::write(dir.0.join("backups"), "in the way").unwrap();
        assert!(before_early(&dir.0, "1.4.0-dev.1", 100).is_err());
    }
}
