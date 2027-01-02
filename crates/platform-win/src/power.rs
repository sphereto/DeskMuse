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

/// How full the battery is, in percent, and whether it is plugged in. `None` without a battery.
#[cfg(windows)]
pub fn battery() -> Option<(u8, bool)> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    // SAFETY: the struct is plain numbers, for which all zeroes is a valid value.
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` is valid and writable for the whole call.
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    // 255 is unknown, which is also what a PC without a battery says.
    (ok != 0 && status.BatteryLifePercent <= 100)
        .then_some((status.BatteryLifePercent, status.ACLineStatus == 1))
}

#[cfg(not(windows))]
pub fn battery() -> Option<(u8, bool)> {
    let fake = std::env::var("COMPANION_FAKE_BATTERY").ok()?;
    Some((fake.parse().ok()?, false))
}
