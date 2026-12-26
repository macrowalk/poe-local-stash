//! JSON files in the app's data folder.

use std::io::Write;
use std::path::Path;

use serde::{de::DeserializeOwned, Serialize};

/// What the file holds. A damaged one is renamed to `.bad` and counts as none, so it can neither stop the app nor be
/// written over.
pub fn read<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, String> {
    let text = match std::fs::read(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let value = serde_json::from_slice(&text).ok();
    if value.is_none() {
        std::fs::rename(file, file.with_extension("bad"))
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(value)
}

/// Writes beside the file, sees it onto the disk, then renames, so a crash or a power cut never leaves half a file.
pub fn write<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    let part = file.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(fail)?;
    out.write_all(text.as_bytes()).map_err(fail)?;
    out.sync_all().map_err(fail)?;
    drop(out);
    std::fs::rename(&part, file).map_err(fail)
}

/// A league's file name: every character but a letter or digit is written as its code, so two leagues never share one.
pub fn file_name(league: &str) -> String {
    let mut name = String::new();
    for c in league.chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c);
        } else {
            name.push_str(&format!("_{:x}_", c as u32));
        }
    }
    name + ".json"
}

#[cfg(test)]
pub struct TestDir(pub std::path::PathBuf);

#[cfg(test)]
impl TestDir {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pls-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

#[cfg(test)]
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_league_name_cannot_leave_the_folder() {
        assert_eq!(file_name("../HC"), "_2e__2e__2f_HC.json");
        assert_ne!(file_name("A B"), file_name("A-B"));
    }
}
