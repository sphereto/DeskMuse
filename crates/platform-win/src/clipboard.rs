//! The text on the clipboard. Only read when the user asks for something to be done with what they copied.

/// The copied text, or `None` if there is none. Text that a password manager put there, marked as not for other programs,
/// counts as none.
#[cfg(windows)]
pub fn text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;
    let private: Vec<u16> = "ExcludeClipboardContentFromMonitorProcessing\0"
        .encode_utf16()
        .collect();

    // Another program may have it open for a moment.
    // SAFETY: a null window is allowed; the clipboard is closed again below whenever this succeeded.
    let opened = (0..10).any(|attempt| {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        unsafe { OpenClipboard(std::ptr::null_mut()) != 0 }
    });
    if !opened {
        return None;
    }
    // SAFETY: the clipboard is open, so the memory it hands out stays valid until it is closed. The memory is only read
    // while locked, and never past the size Windows gives for it.
    unsafe {
        let mark = RegisterClipboardFormatW(private.as_ptr());
        let mut found = None;
        if mark == 0 || IsClipboardFormatAvailable(mark) == 0 {
            let handle = GetClipboardData(CF_UNICODETEXT);
            if !handle.is_null() {
                let at = GlobalLock(handle).cast::<u16>();
                if !at.is_null() {
                    let letters = std::slice::from_raw_parts(at, GlobalSize(handle) / 2);
                    let end = letters.iter().position(|c| *c == 0);
                    found = Some(String::from_utf16_lossy(
                        &letters[..end.unwrap_or(letters.len())],
                    ));
                    GlobalUnlock(handle);
                }
            }
        }
        CloseClipboard();
        found.filter(|text| !text.trim().is_empty())
    }
}

/// Off Windows, `COMPANION_FAKE_CLIPBOARD` stands in for it.
#[cfg(not(windows))]
pub fn text() -> Option<String> {
    std::env::var("COMPANION_FAKE_CLIPBOARD")
        .ok()
        .filter(|text| !text.trim().is_empty())
}
