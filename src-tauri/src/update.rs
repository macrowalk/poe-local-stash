//! Newer builds of the app, from the repo's GitHub Releases. The app is one file, which replaces itself.
//! A release holds the app, `latest.json` (its version and the app's sha256) and `latest.json.sig`, the signature
//! over that note. The signature covers the version too, so an old build cannot be passed off as a new one.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const REPO: &str = "https://github.com/macrowalk/poe-local-stash";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Its other half signs the releases and is not in the repo.
const KEY: &str = "RWRE+ZekD945+FcDgH17oFwZcYRiJC70eQjggzv9z2oFPe6n/y+7hen8";
/// Tells the new app that the old one started it.
pub const UPDATED: &str = "--updated";
const APP_BYTES: u64 = 200 * 1024 * 1024;
const NOTE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Deserialize)]
pub struct Note {
    pub version: String,
    sha256: String,
}

/// The release the note tells of, when it is signed with `key` and newer than `running`.
fn newer(note: &str, signature: &str, key: &str, running: &str) -> Result<Option<Note>, String> {
    let key = PublicKey::from_base64(key).map_err(|e| e.to_string())?;
    Signature::decode(signature)
        .and_then(|s| key.verify(note.as_bytes(), &s, false))
        .map_err(|e| format!("the update is not signed by this app's maker: {e}"))?;
    let note: Note = serde_json::from_str(note).map_err(|e| e.to_string())?;
    let version = |v: &str| semver::Version::parse(v).map_err(|e| format!("version {v}: {e}"));
    Ok((version(&note.version)? > version(running)?).then_some(note))
}

/// Puts the new app where the old one is, which is kept beside it as `.old`. Windows lets a running app be renamed
/// but not overwritten.
fn swap(exe: &Path, app: &[u8], sha256: &str) -> Result<(), String> {
    let got: String = Sha256::digest(app)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != sha256 {
        return Err("the download is damaged, try again".into());
    }
    let fail = |e: std::io::Error| format!("{}: {e}", exe.display());
    let new = exe.with_extension("new");
    let written = std::fs::File::create(&new).and_then(|mut file| {
        file.write_all(app)?;
        file.sync_all()
    });
    let placed = written
        .and_then(|()| std::fs::rename(exe, exe.with_extension("old")))
        .and_then(|()| std::fs::rename(&new, exe).inspect_err(|_| drop(undo(exe))));
    placed.map_err(|e| {
        let _ = std::fs::remove_file(&new);
        fail(e)
    })
}

/// Puts the old app back.
fn undo(exe: &Path) -> std::io::Result<()> {
    std::fs::rename(exe.with_extension("old"), exe)
}

/// Removes the app the last update replaced. That fails while it still runs, so this also waits for it to end, at
/// most `patience`.
pub fn clear_old(exe: &Path, patience: Duration) {
    let old = exe.with_extension("old");
    let start = Instant::now();
    while old.exists() && std::fs::remove_file(&old).is_err() && start.elapsed() < patience {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Fetches `url`, or fails when it holds more than `most` bytes.
fn download(url: &str, most: u64, patience: Duration) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(patience))
        .user_agent(concat!("poe-local-stash/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(most).read_to_vec())
        .map_err(|e| format!("GitHub: {e}"))
}

/// The newest release, when it is newer than this app. Only the Windows app updates itself.
pub fn check() -> Result<Option<Note>, String> {
    if !cfg!(windows) {
        return Ok(None);
    }
    let text = |name| {
        let url = format!("{REPO}/releases/latest/download/{name}");
        let bytes = download(&url, NOTE_BYTES, Duration::from_secs(20))?;
        String::from_utf8(bytes).map_err(|e| e.to_string())
    };
    newer(
        &text("latest.json")?,
        &text("latest.json.sig")?,
        KEY,
        VERSION,
    )
}

/// Opens the repo's page in the player's browser.
#[cfg(windows)]
pub fn open_repo() {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    // SAFETY: a plain call; the address outlives it.
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(REPO),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
}

#[cfg(not(windows))]
pub fn open_repo() {}

/// Puts the newest release in this app's place and starts it. The caller then ends this one.
pub fn install() -> Result<(), String> {
    let note = check()?.ok_or("there is no newer version")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let url = format!(
        "{REPO}/releases/download/v{}/poe-local-stash.exe",
        note.version
    );
    let app = download(&url, APP_BYTES, Duration::from_secs(600))?;
    swap(&exe, &app, &note.sha256)?;
    std::process::Command::new(&exe)
        .arg(UPDATED)
        .spawn()
        .map(drop)
        .map_err(|e| {
            let _ = undo(&exe);
            format!("the new version did not start: {e}")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::TestDir;

    // Made with a key that was thrown away.
    const TEST_KEY: &str = "RWTVEGWEYMtkPjzrMmPpWuWAEl1Hr05DNK4AgVB01dFXGy1HRT2JLK46";
    const NOTE: &str = r#"{"version":"0.2.0","sha256":"3e251d279782d6b3aff8badc87bbb7c56ab11550d8441c03ae951d1c9d759274"}"#;
    const SIGNATURE: &str = "untrusted comment: signature from tauri secret key
RUTVEGWEYMtkPoPmH9Dv78aJ5wjDrwwi0hiNtAJTTtkbGIhZivJeOIoaER/jompYTxacIfIXSofgc6yFL6QmfmhEF16KSuD1bAQ=
trusted comment: timestamp:1798215390	file:latest.json
3X9YQdHtatxPrldlLa/uLFvyO0jbEdoDdCWlbBcmRC3nK6KYD6OUxjnNbnjSUhdMA7RGxsrHPbLh+2Xcu4AiDg==";

    fn sha256() -> String {
        serde_json::from_str::<Note>(NOTE).unwrap().sha256
    }

    fn app(name: &str) -> (TestDir, std::path::PathBuf) {
        let dir = TestDir::new(name);
        std::fs::create_dir_all(&dir.0).unwrap();
        let exe = dir.0.join("app.exe");
        std::fs::write(&exe, "old app").unwrap();
        (dir, exe)
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        let offered = |running| newer(NOTE, SIGNATURE, TEST_KEY, running).unwrap();
        assert_eq!(offered("0.1.9").unwrap().version, "0.2.0");
        assert!(offered("0.2.0").is_none());
        assert!(offered("0.10.0").is_none());
    }

    #[test]
    fn a_note_that_was_changed_or_signed_by_another_is_refused() {
        let changed = NOTE.replace("0.2.0", "0.3.0");
        assert!(newer(&changed, SIGNATURE, TEST_KEY, "0.1.0").is_err());
        assert!(newer(NOTE, SIGNATURE, KEY, "0.1.0").is_err());
    }

    #[test]
    fn a_download_larger_than_allowed_is_refused() {
        use std::io::Read;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let answers = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut to, _) = server.accept().unwrap();
                let _ = to.read(&mut [0; 4096]);
                let _ = to.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n0123456789");
            }
        });
        let get = |most| download(&url, most, Duration::from_secs(5));
        assert_eq!(get(100).unwrap(), b"0123456789");
        assert!(get(5).is_err());
        answers.join().unwrap();
    }

    #[test]
    fn the_new_app_takes_the_old_one_s_place_and_can_be_undone() {
        let (_dir, exe) = app("swap");
        swap(&exe, b"new app", &sha256()).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new app");
        undo(&exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"old app");
    }

    #[test]
    fn a_download_that_is_not_the_signed_app_changes_nothing() {
        let (dir, exe) = app("bad-download");
        assert!(swap(&exe, b"new ap", &sha256()).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old app");
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn the_old_app_is_cleared_away() {
        let (dir, exe) = app("clear");
        swap(&exe, b"new app", &sha256()).unwrap();
        clear_old(&exe, Duration::ZERO);
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    /// Run by `scripts/release.sh` on what it has built, before anything is sent.
    #[test]
    #[ignore = "needs a built release"]
    fn the_built_release_is_one_the_app_takes() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist-release"));
        let text = |name| std::fs::read_to_string(dir.join(name)).unwrap();
        let note = newer(&text("latest.json"), &text("latest.json.sig"), KEY, "0.0.0");
        let note = note.unwrap().unwrap();
        assert_eq!(note.version, env!("CARGO_PKG_VERSION"));
        let built = std::fs::read(dir.join("poe-local-stash.exe")).unwrap();
        let (_dir, exe) = app("built");
        swap(&exe, &built, &note.sha256).unwrap();
    }
}
