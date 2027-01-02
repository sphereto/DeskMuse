//! Small things done to the desktop: locking it, a screenshot, showing it. None of them closes or changes anything.

#[derive(Debug, Clone, Copy)]
pub enum Shortcut {
    /// Windows + Print Screen: saves a picture under Pictures, Screenshots.
    Screenshot,
    /// Windows + D.
    ShowDesktop,
}

#[cfg(windows)]
pub fn press(shortcut: Shortcut) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_D, VK_LWIN, VK_SNAPSHOT, keybd_event,
    };

    let (key, extended) = match shortcut {
        Shortcut::Screenshot => (VK_SNAPSHOT, KEYEVENTF_EXTENDEDKEY),
        Shortcut::ShowDesktop => (VK_D, 0),
    };
    let win = KEYEVENTF_EXTENDEDKEY;
    for (code, flags) in [
        (VK_LWIN, win),
        (key, extended),
        (key, extended | KEYEVENTF_KEYUP),
        (VK_LWIN, win | KEYEVENTF_KEYUP),
    ] {
        // SAFETY: takes plain numbers only and reads no memory of ours. The key codes fit in a byte.
        unsafe { keybd_event(code as u8, 0, flags, 0) };
    }
    Ok(())
}

#[cfg(windows)]
pub fn lock() -> Result<(), String> {
    // SAFETY: takes nothing and returns a plain number.
    if unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation() } != 0 {
        Ok(())
    } else {
        Err("Windows would not lock the screen".into())
    }
}

#[cfg(not(windows))]
pub fn press(_shortcut: Shortcut) -> Result<(), String> {
    Err("I can only do that on Windows".into())
}

#[cfg(not(windows))]
pub fn lock() -> Result<(), String> {
    Err("I can only do that on Windows".into())
}
