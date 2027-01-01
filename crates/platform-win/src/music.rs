//! Whether music is playing on this PC, and how loud it is right now.
//!
//! Two questions to Windows: does a media player say it is playing (the same thing the volume flyout shows), and
//! what does the speaker's level meter read. The sound itself is never read, and neither is the song's name.

pub struct Music(imp::Music);

impl Music {
    /// Use it on the thread that made it.
    pub fn new() -> Self {
        Self(imp::Music::new())
    }

    /// A media player is playing. Also picks up a change of speakers, so ask about once a second.
    pub fn playing(&mut self) -> bool {
        self.0.playing()
    }

    /// The loudness at this moment, 0 to 1, whatever the volume is set to.
    pub fn level(&self) -> f32 {
        self.0.level()
    }
}

impl Default for Music {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
mod imp {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Sessions,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{
        IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };

    pub struct Music {
        sessions: Option<Sessions>,
        meter: Option<IAudioMeterInformation>,
    }

    impl Music {
        pub fn new() -> Self {
            // SAFETY: only sets up COM for this thread. "Already set up" is an answer we can ignore, and COM is left
            // running because the thread keeps using it until the program ends.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Self {
                sessions: None,
                meter: None,
            }
        }

        pub fn playing(&mut self) -> bool {
            if self.sessions.is_none() {
                self.sessions = Sessions::RequestAsync().and_then(|s| s.join()).ok();
            }
            let playing = match self.sessions.as_ref().map(any_playing) {
                Some(Ok(playing)) => playing,
                // The service behind it restarted: ask for it again next time.
                _ => {
                    self.sessions = None;
                    false
                }
            };
            // Asked afresh each time, because headphones may have been plugged in.
            self.meter = if playing { meter().ok() } else { None };
            playing && self.meter.is_some()
        }

        pub fn level(&self) -> f32 {
            // SAFETY: a call on a live COM object that returns one number.
            self.meter
                .as_ref()
                .and_then(|meter| unsafe { meter.GetPeakValue() }.ok())
                .unwrap_or(0.0)
        }
    }

    fn any_playing(sessions: &Sessions) -> windows::core::Result<bool> {
        for session in sessions.GetSessions()? {
            // A player that is just closing gives an error; the others still count.
            if session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .is_ok_and(|status| status == Status::Playing)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn meter() -> windows::core::Result<IAudioMeterInformation> {
        // SAFETY: plain COM calls with no pointers of ours; the results are counted references freed by `Drop`.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            devices
                .GetDefaultAudioEndpoint(eRender, eMultimedia)?
                .Activate(CLSCTX_ALL, None)
        }
    }
}

/// For testing on Linux, `COMPANION_FAKE_MUSIC=120` pretends that music at 120 beats a minute is playing.
#[cfg(not(windows))]
mod imp {
    use std::time::Instant;

    pub struct Music {
        bpm: Option<f32>,
        started: Instant,
    }

    impl Music {
        pub fn new() -> Self {
            Self {
                bpm: std::env::var("COMPANION_FAKE_MUSIC")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .filter(|bpm| *bpm > 0.0),
                started: Instant::now(),
            }
        }

        pub fn playing(&mut self) -> bool {
            self.bpm.is_some()
        }

        pub fn level(&self) -> f32 {
            let Some(bpm) = self.bpm else { return 0.0 };
            let into_beat = self.started.elapsed().as_secs_f32() % (60.0 / bpm);
            0.3 + 0.6 * (-into_beat / 0.09).exp()
        }
    }
}
