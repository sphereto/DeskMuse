//! Whether the PC is running on its battery.

#[cfg(windows)]
pub fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    // SAFETY: the struct is plain numbers, for which all zeroes is a valid value.
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` is valid and writable for the whole call.
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    // 0 is battery, 1 is mains, 255 is unknown (some desktops).
    ok != 0 && status.ACLineStatus == 0
}

#[cfg(not(windows))]
pub fn on_battery() -> bool {
    std::env::var_os("COMPANION_FAKE_BATTERY").is_some()
}
