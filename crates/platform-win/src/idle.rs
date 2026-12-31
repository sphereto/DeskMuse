//! How long the user has not touched the keyboard or mouse.

/// Milliseconds since the last input. Which key or button it was is not known here. 0 if Windows will not say.
#[cfg(windows)]
pub fn input_idle_ms() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `last` is valid and writable for the whole call, and says its own size.
    if unsafe { GetLastInputInfo(&mut last) } == 0 {
        return 0;
    }
    // SAFETY: takes nothing and cannot fail.
    let now = unsafe { GetTickCount() };
    // Both clocks start over after 49 days, together.
    u64::from(now.wrapping_sub(last.dwTime))
}

#[cfg(not(windows))]
pub fn input_idle_ms() -> u64 {
    std::env::var("COMPANION_FAKE_IDLE_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .unwrap_or(0)
}
