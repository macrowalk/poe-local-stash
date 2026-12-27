//! The game's window on Windows: the key that asks for a reading, and one picture for each press of it.
//! The app sends nothing to the game: no key, no mouse move.

/// A key with what is held down with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    /// As the player reads it: "F9", "Ctrl+Shift+G", "Ctrl+[".
    pub name: String,
    /// The number Windows knows the key by.
    code: u32,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

/// What a key types on the player's keyboard.
#[derive(Clone, Copy)]
struct Typed {
    sign: char,
    /// It waits for a letter to go on, such as ` for à.
    waits: bool,
}

impl Key {
    /// Reads "F9", "Ctrl+Shift+G" or, for a key whose sign differs from keyboard to keyboard, its number: "Ctrl+Key219".
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::on(typed, text)
    }

    /// Only keys that do not get in the way: while the app runs, no other program gets this key.
    fn on(keyboard: impl Fn(u32) -> Option<Typed>, text: &str) -> Result<Self, String> {
        const NO: &str = "This key cannot be used. F1 to F11 always can";
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        let mut parts: Vec<&str> = text.split('+').collect();
        let last = parts.pop().unwrap_or_default();
        for held in parts {
            match held {
                "Ctrl" => ctrl = true,
                "Alt" => alt = true,
                "Shift" => shift = true,
                _ => return Err(NO.into()),
            }
        }
        let number = |start| last.strip_prefix(start).and_then(|n| n.parse::<u32>().ok());
        let code = match (last.as_bytes(), number("F"), number("Key")) {
            (&[c @ (b'A'..=b'Z' | b'0'..=b'9')], ..) => c.into(),
            (_, Some(n @ 1..=24), _) => 0x6F + n,
            (_, _, Some(n)) => n,
            _ => return Err(NO.into()),
        };
        // Its own name, and whether it can be used with nothing held.
        let (own, alone) = match code {
            0x21 => ("Page Up".into(), true),
            0x22 => ("Page Down".into(), true),
            0x23 => ("End".into(), true),
            0x24 => ("Home".into(), true),
            0x2D => ("Insert".into(), true),
            0x60..=0x69 => (format!("Num {}", code - 0x60), true),
            0x6A => ("Num *".into(), true),
            0x6B => ("Num +".into(), true),
            0x6D => ("Num -".into(), true),
            0x6E => ("Num .".into(), true),
            0x6F => ("Num /".into(), true),
            // F12 belongs to Windows.
            0x70..=0x7A => (format!("F{}", code - 0x6F), true),
            0x30..=0x39 | 0x41..=0x5A => (char::from(code as u8).into(), false),
            // The keys with signs, which are letters on some keyboards.
            0xBA..=0xC0 | 0xDB..=0xDF | 0xE2 => {
                let typed = keyboard(code).ok_or(NO)?;
                (typed.sign.into(), typed.sign == '`' && !typed.waits)
            }
            _ => return Err(NO.into()),
        };
        let mut name = String::new();
        for (held, text) in [(ctrl, "Ctrl+"), (alt, "Alt+"), (shift, "Shift+")] {
            if held {
                name += text;
            }
        }
        name += &own;
        if !(alone || ctrl || alt) {
            return Err(format!("{name} needs Ctrl or Alt"));
        }
        if alt && own == "F4" {
            return Err("Windows closes programs with Alt+F4".into());
        }
        // The same keys as in zoom.ts.
        let sizes = ["+", "=", "-", "0", "Num +", "Num -", "Num 0"];
        if ctrl && !alt && sizes.contains(&own.as_str()) {
            return Err(format!("{name} changes the size of the app"));
        }
        Ok(Key {
            name,
            code,
            ctrl,
            alt,
            shift,
        })
    }
}

#[cfg(windows)]
fn typed(code: u32) -> Option<Typed> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_CHAR};
    // SAFETY: a plain call. The highest bit marks a sign that waits for a letter.
    let found = unsafe { MapVirtualKeyW(code, MAPVK_VK_TO_CHAR) };
    let sign = char::from_u32(found & 0xFFFF).filter(|c| !c.is_control())?;
    Some(Typed {
        sign,
        waits: found >> 31 == 1,
    })
}

/// A US keyboard.
#[cfg(not(windows))]
fn typed(code: u32) -> Option<Typed> {
    let sign = match code {
        0xBA..=0xC0 => b";=,-./`"[code as usize - 0xBA],
        0xDB..=0xDE => b"[\\]'"[code as usize - 0xDB],
        _ => return None,
    };
    Some(Typed {
        sign: sign.into(),
        waits: false,
    })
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

#[cfg(all(test, not(windows)))]
mod tests {
    use super::{Key, Typed};

    #[test]
    fn a_key_is_known_by_its_text() {
        let is = |text: &str, name: &str, code, held: (bool, bool, bool)| {
            let key = Key::parse(text).unwrap();
            assert_eq!(key.name, name);
            assert_eq!((key.code, (key.ctrl, key.alt, key.shift)), (code, held));
        };
        let none = (false, false, false);
        is("F1", "F1", 0x70, none);
        is("F9", "F9", 0x78, none);
        is("F11", "F11", 0x7A, none);
        is("Shift+F5", "Shift+F5", 0x74, (false, false, true));
        is("Ctrl+Shift+G", "Ctrl+Shift+G", 0x47, (true, false, true));
        is("Alt+5", "Alt+5", 0x35, (false, true, false));
        is("Key192", "`", 0xC0, none);
        is("Ctrl+Key219", "Ctrl+[", 0xDB, (true, false, false));
        is("Alt+Key189", "Alt+-", 0xBD, (false, true, false));
        is("Key45", "Insert", 0x2D, none);
        is("Key33", "Page Up", 0x21, none);
        is("Key101", "Num 5", 0x65, none);
        is("Key107", "Num +", 0x6B, none);
    }

    #[test]
    fn keys_that_get_in_the_way_are_refused_with_the_reason() {
        let why = |text: &str| Key::parse(text).expect_err(text);
        for text in ["G", "F", "Shift+G", "5", "Key189", "Shift+Key219"] {
            assert!(why(text).ends_with("needs Ctrl or Alt"), "{text}");
        }
        for text in [
            "Ctrl+Key187",
            "Ctrl+Key189",
            "Ctrl+Shift+Key187",
            "Ctrl+0",
            "Ctrl+Key107",
            "Ctrl+Key109",
            "Ctrl+Key96",
        ] {
            assert!(why(text).ends_with("changes the size of the app"), "{text}");
        }
        assert!(why("Alt+F4").contains("closes programs"));
        // Enter, Escape, Space, Delete and the Windows key among them.
        for text in [
            "F0",
            "F12",
            "Ctrl+F12",
            "F13",
            "Win+G",
            "Key13",
            "Key27",
            "Ctrl+Key32",
            "Key46",
            "Ctrl+Key91",
            "Key0",
            "Key",
            "Ctrl++",
            "Ctrl",
            "Ctrl+g",
            "",
        ] {
            assert!(why(text).starts_with("This key cannot be used"), "{text}");
        }
    }

    #[test]
    fn a_sign_alone_is_only_the_backtick_that_types_nothing_else() {
        let on = |sign, waits| Key::on(move |_| Some(Typed { sign, waits }), "Key192");
        assert!(on('`', false).is_ok());
        assert!(on('`', true).is_err());
        assert_eq!(on('Ö', false).unwrap_err(), "Ö needs Ctrl or Alt");
        let german = Key::on(
            |_| {
                Some(Typed {
                    sign: 'Ö',
                    waits: false,
                })
            },
            "Ctrl+Key192",
        );
        assert_eq!(german.unwrap().name, "Ctrl+Ö");
    }
}
