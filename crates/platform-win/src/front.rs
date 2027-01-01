//! Which program is in front. Only the program file is asked for, never the window's title or contents.

/// The full path of the program in front, or `None` if Windows will not say or it is this one.
#[cfg(windows)]
pub fn front_program() -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    let mut pid = 0;
    // SAFETY: a window handle may be null or stale; the call then fails and leaves `pid` at 0. `pid` is writable.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    if pid == 0 || pid == std::process::id() {
        return None;
    }
    // SAFETY: takes plain numbers. The handle is checked, used and closed right here.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: `path` has room for `length` characters, and `length` is writable; Windows writes no more than that.
    let ok = unsafe {
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length)
    };
    // SAFETY: `process` is a handle opened above and not used again.
    unsafe { CloseHandle(process) };
    (ok != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
}

/// For testing, `COMPANION_FAKE_FRONT` stands in for the path.
#[cfg(not(windows))]
pub fn front_program() -> Option<String> {
    std::env::var("COMPANION_FAKE_FRONT").ok()
}
