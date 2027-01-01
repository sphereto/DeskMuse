//! The computer's volume, changed the way a keyboard's volume keys change it.

#[derive(Debug, Clone, Copy)]
pub enum Key {
    Up,
    Down,
    Mute,
}

/// Presses a volume key. One press is a small step, so up and down press it several times.
#[cfg(windows)]
pub fn press(key: Key) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_KEYUP, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, keybd_event,
    };

    let (code, times) = match key {
        Key::Up => (VK_VOLUME_UP, 5),
        Key::Down => (VK_VOLUME_DOWN, 5),
        Key::Mute => (VK_VOLUME_MUTE, 1),
    };
    for _ in 0..times {
        for flags in [0, KEYEVENTF_KEYUP] {
            // SAFETY: takes plain numbers only and reads no memory of ours. The key codes fit in a byte.
            unsafe { keybd_event(code as u8, 0, flags, 0) };
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn press(_key: Key) -> Result<(), String> {
    Err("I can only change the volume on Windows".into())
}
