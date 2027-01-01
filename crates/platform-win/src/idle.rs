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

/// For testing elsewhere: `COMPANION_FAKE_IDLE_MS` is the answer, or `@` and the path of a file to read it from.
#[cfg(not(windows))]
pub fn input_idle_ms() -> u64 {
    std::env::var("COMPANION_FAKE_IDLE_MS")
        .ok()
        .and_then(|ms| match ms.strip_prefix('@') {
            Some(path) => std::fs::read_to_string(path).ok(),
            None => Some(ms),
        })
        .map(|ms| ms.trim().to_string())
        .and_then(|ms| ms.parse().ok())
        .unwrap_or(0)
}
