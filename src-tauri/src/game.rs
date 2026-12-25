//! The game's window on Windows: the key that asks for a reading, and one picture for each press of it.
//! The app sends nothing to the game: no key, no mouse move.

pub const KEY: &str = "F9";

/// The game's client area, 8-bit red, green, blue.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

#[cfg(not(windows))]
pub fn on_key(_pressed: impl Fn() + Send + 'static) -> Result<(), String> {
    Err("Reading the stash works on Windows only".into())
}

#[cfg(not(windows))]
pub fn picture() -> Result<Picture, String> {
    Err("Reading the stash works on Windows only".into())
}

#[cfg(windows)]
pub use on_windows::{on_key, picture};

#[cfg(windows)]
mod on_windows {
    use std::sync::mpsc;

    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_NOREPEAT, VK_F9};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetForegroundWindow, GetMessageW, GetWindowTextW, MSG, WM_HOTKEY,
    };

    use super::{Picture, KEY};

    const TITLE: &str = "Path of Exile 2";

    /// Calls `pressed` once for each press of the key; holding it down counts once.
    pub fn on_key(pressed: impl Fn() + Send + 'static) -> Result<(), String> {
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY: plain calls with no window; the key belongs to this thread, whose loop below gets its messages.
            let registered = unsafe { RegisterHotKey(None, 1, MOD_NOREPEAT, u32::from(VK_F9.0)) };
            let taken = registered.is_err();
            let _ = tell
                .send(registered.map_err(|e| {
                    format!("{KEY} cannot be used, another program may have it: {e}")
                }));
            if taken {
                return;
            }
            let mut message = MSG::default();
            // SAFETY: `message` outlives the call. 0 is quit and -1 an error; both end the loop.
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
                if message.message == WM_HOTKEY {
                    pressed();
                }
            }
        });
        told.recv().map_err(|e| e.to_string())?
    }

    /// One picture of the game, which must be the window in front. The mouse pointer is not part of it.
    pub fn picture() -> Result<Picture, String> {
        // SAFETY: every handle is checked or released below, and each buffer is as large as the call is told.
        unsafe {
            let window = GetForegroundWindow();
            let mut title = [0u16; 64];
            let length = GetWindowTextW(window, &mut title) as usize;
            if String::from_utf16_lossy(&title[..length]).trim() != TITLE {
                return Err(format!("{TITLE} is not the window in front. Click into the game and press {KEY} again."));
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
