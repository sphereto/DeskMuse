//! A plain Windows message box, for when something is so wrong that the app's own windows may not work either.

/// Shows it and waits until it is closed, so call this on a thread of its own.
#[cfg(windows)]
pub fn show(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };

    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (title, text) = (wide(title), wide(text));
    // SAFETY: both texts are null-terminated and live through the call; no owner window is allowed.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
        )
    };
}

#[cfg(not(windows))]
pub fn show(title: &str, text: &str) {
    eprintln!("[notice] {title}: {text}");
}
