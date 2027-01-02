//! The computer's volume and media keys, pressed the way a keyboard presses them.

#[derive(Debug, Clone, Copy)]
pub enum Key {
    Up,
    Down,
    Mute,
    PlayPause,
    Next,
    Previous,
}

/// Presses a volume key. One press is a small step, so up and down press it several times.
#[cfg(windows)]
pub fn press(key: Key) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE,
        VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, keybd_event,
    };

    let (code, times) = match key {
        Key::Up => (VK_VOLUME_UP, 5),
        Key::Down => (VK_VOLUME_DOWN, 5),
        Key::Mute => (VK_VOLUME_MUTE, 1),
        Key::PlayPause => (VK_MEDIA_PLAY_PAUSE, 1),
        Key::Next => (VK_MEDIA_NEXT_TRACK, 1),
        Key::Previous => (VK_MEDIA_PREV_TRACK, 1),
    };
    for _ in 0..times {
        for flags in [
            KEYEVENTF_EXTENDEDKEY,
            KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP,
        ] {
            // SAFETY: takes plain numbers only and reads no memory of ours. The key codes fit in a byte.
            unsafe { keybd_event(code as u8, 0, flags, 0) };
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn press(_key: Key) -> Result<(), String> {
    Err("I can only do that on Windows".into())
}

/// Sets the volume of the speakers in use, in percent, and unmutes them.
#[cfg(windows)]
pub fn set(percent: u8) -> Result<(), String> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };

    let level = f32::from(percent.min(100)) / 100.0;
    let change = || -> windows::core::Result<()> {
        // SAFETY: sets up COM for this thread ("already set up" is fine), then only calls methods of objects Windows
        // just returned. The null event context is allowed.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let speakers = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let volume: IAudioEndpointVolume = speakers.Activate(CLSCTX_ALL, None)?;
            volume.SetMasterVolumeLevelScalar(level, std::ptr::null())?;
            volume.SetMute(false, std::ptr::null())
        }
    };
    change().map_err(|_| "I couldn\u{2019}t change the volume".into())
}

#[cfg(not(windows))]
pub fn set(_percent: u8) -> Result<(), String> {
    Err("I can only do that on Windows".into())
}
