//! The game's window on Windows: the key that asks for a reading, and one picture for each press of it.
//! The app sends nothing to the game: no key, no mouse move.

/// A key with what is held down with it, as the player reads it: "F9", "Ctrl+Shift+G".
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    name: String,
    /// The number Windows knows the key by.
    code: u32,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

impl Key {
    /// Only keys that do not get in the way: while the app runs, no other program gets this key.
    pub fn parse(name: &str) -> Result<Self, String> {
        const RULE: &str = "Use F1 to F11, or a letter or number with Ctrl or Alt";
        let mut key = Key {
            name: name.into(),
            code: 0,
            ctrl: false,
            alt: false,
            shift: false,
        };
        let mut parts: Vec<&str> = name.split('+').collect();
        let last = parts.pop().unwrap_or_default();
        for held in parts {
            match held {
                "Ctrl" => key.ctrl = true,
                "Alt" => key.alt = true,
                "Shift" => key.shift = true,
                _ => return Err(RULE.into()),
            }
        }
        key.code = match (
            last.as_bytes(),
            last.strip_prefix('F').map(str::parse::<u32>),
        ) {
            // F12 belongs to Windows.
            (_, Some(Ok(n @ 1..=11))) => 0x6F + n,
            (&[c @ (b'A'..=b'Z' | b'0'..=b'9')], _) if key.ctrl || key.alt => c.into(),
            _ => return Err(RULE.into()),
        };
        if key.alt && last == "F4" {
            return Err("Windows closes programs with Alt+F4".into());
        }
        Ok(key)
    }
}

/// The game's client area, 8-bit red, green, blue.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

#[cfg(not(windows))]
pub struct Keys;

#[cfg(not(windows))]
impl Keys {
    pub fn listen(_pressed: impl Fn(&str) + Send + 'static) -> Result<Self, String> {
        Ok(Self)
    }

    pub fn take(&self, key: Option<Key>) -> Result<(), String> {
        key.map_or(Ok(()), |_| {
            Err("Reading the stash works on Windows only".into())
        })
    }
}

#[cfg(not(windows))]
pub fn picture(_key: &str) -> Result<Picture, String> {
    Err("Reading the stash works on Windows only".into())
}

#[cfg(windows)]
pub use on_windows::{picture, Keys};

#[cfg(windows)]
mod on_windows {
    use std::sync::mpsc;

    use windows::Win32::Foundation::{
        ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, POINT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetForegroundWindow, GetMessageW, GetWindowTextW, PeekMessageW,
        PostThreadMessageW, MSG, PM_NOREMOVE, WM_APP, WM_HOTKEY,
    };

    use super::{Key, Picture};

    const TITLE: &str = "Path of Exile 2";

    type Ask = (Option<Key>, mpsc::Sender<Result<(), String>>);

    /// The thread that holds the key: Windows ties a key to the thread that took it, and tells only that one of a press.
    pub struct Keys {
        thread: u32,
        ask: mpsc::Sender<Ask>,
    }

    impl Keys {
        /// Calls `pressed` with the key's name once for each press; holding it down counts once. It starts with no key.
        pub fn listen(pressed: impl Fn(&str) + Send + 'static) -> Result<Self, String> {
            let (tell, told) = mpsc::channel();
            let (ask, asked) = mpsc::channel::<Ask>();
            std::thread::spawn(move || {
                let mut message = MSG::default();
                // SAFETY: `message` outlives the calls. The first one gives this thread the queue that `take` posts to.
                let _ = tell.send(unsafe {
                    let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
                    GetCurrentThreadId()
                });
                let mut held: Option<Key> = None;
                // SAFETY: as above. 0 is quit and -1 an error; both end the loop.
                while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
                    match (message.message, &held) {
                        (WM_HOTKEY, Some(key)) => pressed(&key.name),
                        (WM_APP, _) => {
                            for (key, answer) in asked.try_iter() {
                                if held.take().is_some() {
                                    // SAFETY: a plain call; this thread took the key.
                                    let _ = unsafe { UnregisterHotKey(None, 1) };
                                }
                                let taken = key.as_ref().map_or(Ok(()), register);
                                if taken.is_ok() {
                                    held = key;
                                }
                                let _ = answer.send(taken);
                            }
                        }
                        _ => {}
                    }
                }
            });
            let thread = told.recv().map_err(|e| e.to_string())?;
            Ok(Self { thread, ask })
        }

        /// Lets go of the key held and takes this one. When that fails none is held.
        pub fn take(&self, key: Option<Key>) -> Result<(), String> {
            let (answer, answered) = mpsc::channel();
            self.ask.send((key, answer)).map_err(|e| e.to_string())?;
            // SAFETY: a plain call; the thread has its queue, see `listen`.
            unsafe { PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0)) }
                .map_err(|e| e.to_string())?;
            answered.recv().map_err(|e| e.to_string())?
        }
    }

    fn register(key: &Key) -> Result<(), String> {
        let mut with = MOD_NOREPEAT;
        for (held, flag) in [
            (key.ctrl, MOD_CONTROL),
            (key.alt, MOD_ALT),
            (key.shift, MOD_SHIFT),
        ] {
            if held {
                with |= flag;
            }
        }
        // SAFETY: a plain call with no window, so the key belongs to this thread.
        unsafe { RegisterHotKey(None, 1, with, key.code) }.map_err(|e| {
            if e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
                format!("{} is used by another program", key.name)
            } else {
                format!("{} cannot be used: {e}", key.name)
            }
        })
    }

    /// One picture of the game, which must be the window in front. The mouse pointer is not part of it.
    pub fn picture(key: &str) -> Result<Picture, String> {
        // SAFETY: every handle is checked or released below, and each buffer is as large as the call is told.
        unsafe {
            let window = GetForegroundWindow();
            let mut title = [0u16; 64];
            let length = GetWindowTextW(window, &mut title) as usize;
            if String::from_utf16_lossy(&title[..length]).trim() != TITLE {
                return Err(format!("{TITLE} is not the window in front. Click into the game and press {key} again."));
            }
            let mut area = RECT::default();
            GetClientRect(window, &mut area).map_err(|e| e.to_string())?;
            let mut corner = POINT::default();
            if !ClientToScreen(window, &mut corner).as_bool() || area.right <= 0 || area.bottom <= 0
            {
                return Err("The game's window has no size".into());
            }
            let (width, height) = (area.right as usize, area.bottom as usize);

            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, area.right, area.bottom);
            let before = SelectObject(memory, bitmap.into());
            let copied = BitBlt(
                memory,
                0,
                0,
                area.right,
                area.bottom,
                Some(screen),
                corner.x,
                corner.y,
                SRCCOPY,
            );
            // GetDIBits wants the bitmap out of the device context.
            SelectObject(memory, before);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: area.right,
                    // Negative: the first row is the top one.
                    biHeight: -area.bottom,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = vec![0u8; width * height * 4];
            let rows = GetDIBits(
                memory,
                bitmap,
                0,
                area.bottom as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            copied.map_err(|e| format!("The picture could not be taken: {e}"))?;
            if rows != area.bottom {
                return Err("The picture could not be taken".into());
            }
            let rgb = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[b, g, r, _]| [r, g, b])
                .collect();
            Ok(Picture { width, height, rgb })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Key;

    #[test]
    fn a_key_is_known_by_its_name() {
        let is = |name: &str, code, held: (bool, bool, bool)| {
            let key = Key::parse(name).unwrap();
            assert_eq!((key.code, (key.ctrl, key.alt, key.shift)), (code, held));
            assert_eq!(key.name, name);
        };
        is("F1", 0x70, (false, false, false));
        is("F9", 0x78, (false, false, false));
        is("F11", 0x7A, (false, false, false));
        is("Shift+F5", 0x74, (false, false, true));
        is("Ctrl+Shift+G", 0x47, (true, false, true));
        is("Alt+5", 0x35, (false, true, false));
    }

    #[test]
    fn keys_that_get_in_the_way_are_refused() {
        for name in [
            "G",
            "Shift+G",
            "5",
            "F0",
            "F12",
            "Ctrl+F12",
            "F13",
            "F",
            "Alt+F4",
            "Win+G",
            "Ctrl+Space",
            "Ctrl++",
            "Ctrl",
            "Ctrl+g",
            "",
        ] {
            assert!(Key::parse(name).is_err(), "{name}");
        }
    }
}
