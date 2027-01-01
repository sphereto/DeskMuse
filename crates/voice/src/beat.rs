//! Finds the beat in music from nothing but how loud it is, moment to moment. No sound is ever recorded or kept.
//!
//! Loudness jumps when a drum hits. If those jumps repeat at a steady distance, that distance is the beat. Talking
//! jumps too, but not steadily, so a podcast has no beat here.

use std::collections::VecDeque;

/// Loudness is kept in slices this long.
const SLICE_MS: u64 = 20;
/// Six seconds: long enough to be sure, short enough to follow a new song.
const SLICES: usize = 300;
/// 75 to 150 beats a minute. Faster or slower songs are heard at half or double speed, which still fits.
const SHORTEST: usize = 20;
const LONGEST: usize = 40;
/// How alike the loudness must be one beat later (1 is a perfect copy).
const SURE: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub bpm: f32,
    /// How long ago the latest beat was.
    pub since_ms: f32,
}

#[derive(Default)]
pub struct BeatFinder {
    /// How much louder each slice was than the one before it.
    jumps: VecDeque<f32>,
    slice: Option<u64>,
    loudest: f32,
    before: f32,
}

impl BeatFinder {
    /// Adds a loudness reading (0 to 1). Readings may come unevenly; the loudest in each slice counts.
    pub fn push(&mut self, now_ms: u64, level: f32) {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let slice = now_ms / SLICE_MS;
        let Some(current) = self.slice else {
            self.slice = Some(slice);
            self.loudest = level;
            return;
        };
        if slice <= current {
            self.loudest = self.loudest.max(level);
            return;
        }
        // The PC slept or stalled: what came before says nothing about now.
        if slice - current > SLICES as u64 / 4 {
            *self = Self::default();
            return;
        }
        for _ in current..slice {
            self.jumps.push_back((self.loudest - self.before).max(0.0));
            self.before = self.loudest;
        }
        while self.jumps.len() > SLICES {
            self.jumps.pop_front();
        }
        self.slice = Some(slice);
        self.loudest = level;
    }

    /// The beat, once it is clear.
    pub fn beat(&self) -> Option<Beat> {
        if self.jumps.len() < SLICES {
            return None;
        }
        let mean = self.jumps.iter().sum::<f32>() / SLICES as f32;
        let x: Vec<f32> = self.jumps.iter().map(|j| j - mean).collect();
        let alike = |lag: usize| -> f32 {
            let sum: f32 = x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum();
            // Fewer pairs are compared at longer distances.
            sum * SLICES as f32 / (SLICES - lag) as f32
        };
        let power = alike(0);
        if power < 1e-4 {
            return None;
        }
        // A beat that falls between slices is smeared over two, so neighbours are counted together.
        let score =
            |lag: usize| (alike(lag - 1) + 2.0 * alike(lag) + alike(lag + 1)) / (2.0 * power);
        let (lag, best) = (SHORTEST..=LONGEST)
            .map(|lag| (lag, score(lag)))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        if best < SURE {
            return None;
        }
        // The top of the curve through the best distance and its neighbours is finer than one slice.
        let (left, right) = (score(lag - 1), score(lag + 1));
        let bend = left - 2.0 * best + right;
        let nudge = if bend < 0.0 {
            (0.5 * (left - right) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let period = lag as f32 + nudge;

        // Slide a comb of beats over the recent past; where it catches the most jumps is where the beats are.
        let caught = |ago: usize| -> f32 {
            (0..6)
                .filter_map(|n| {
                    let back = (ago as f32 + n as f32 * period).round() as usize;
                    SLICES.checked_sub(1 + back).map(|i| self.jumps[i])
                })
                .sum()
        };
        let ago = (0..lag).max_by(|a, b| caught(*a).total_cmp(&caught(*b)))?;
        Some(Beat {
            bpm: 60_000.0 / (period * SLICE_MS as f32),
            since_ms: ago as f32 * SLICE_MS as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Repeatable noise from 0 to 1.
    fn noise(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 16) as f32 / 65_535.0
    }

    /// Listens to `level(ms)` for ten seconds, reading at uneven moments as a real PC would.
    fn listen(mut level: impl FnMut(u64) -> f32) -> BeatFinder {
        let mut finder = BeatFinder::default();
        let (mut now, mut seed) = (0, 7);
        while now < 10_000 {
            finder.push(now, level(now));
            now += 8 + (noise(&mut seed) * 8.0) as u64;
        }
        finder
    }

    fn drums(bpm: f64) -> impl FnMut(u64) -> f32 {
        let mut seed = 3;
        move |now| {
            let into_beat = (now as f64 % (60_000.0 / bpm)) as f32;
            0.35 + 0.5 * (-into_beat / 90.0).exp() + 0.1 * noise(&mut seed)
        }
    }

    #[test]
    fn steady_drums_are_found_at_the_right_speed() {
        for bpm in [80.0, 97.0, 120.0, 128.0, 145.0] {
            let beat = listen(drums(bpm)).beat().expect("a beat");
            assert!((f64::from(beat.bpm) - bpm).abs() < 3.0, "{bpm}: {beat:?}");
            let truth = (10_000.0 % (60_000.0 / bpm)) as f32;
            let period = 60_000.0 / beat.bpm;
            let off = (beat.since_ms - truth).abs() % period;
            assert!(
                off.min(period - off) < 60.0,
                "{bpm}: {beat:?}, truth {truth}"
            );
        }
    }

    #[test]
    fn talking_and_silence_have_no_beat() {
        let mut seed = 11;
        let (mut until, mut loud) = (0, 0.0);
        let talking = listen(|now| {
            if now >= until {
                // Syllables and pauses of all lengths.
                until = now + 60 + (noise(&mut seed) * 340.0) as u64;
                loud = noise(&mut seed) * 0.8;
            }
            loud
        });
        assert_eq!(talking.beat(), None);
        assert_eq!(listen(|_| 0.0).beat(), None);
        assert_eq!(listen(|_| 1.0).beat(), None);
        assert_eq!(listen(|_| f32::NAN).beat(), None);
    }

    #[test]
    fn a_long_gap_starts_over() {
        let mut finder = listen(drums(120.0));
        assert!(finder.beat().is_some());
        finder.push(60_000, 0.5);
        assert_eq!(finder.beat(), None);
    }
}
