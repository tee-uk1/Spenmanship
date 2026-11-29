//! Hands-free auto-stop: notices when the speaker has finished.
//!
//! Fed the live loudness level (0..1, about 20 times a second). It learns the
//! room's background noise as it goes, so it works with quiet and noisy rooms
//! and with different microphones.

/// How long a pause after speech ends a hands-free dictation.
pub const STOP_AFTER_MS: u64 = 2500;
/// Give up if nothing is said for this long.
pub const NO_SPEECH_MS: u64 = 10_000;

/// Speech is this far above the background noise (the level scale is 60 dB wide,
/// so 0.2 is about 12 dB).
const SPEECH_ABOVE_FLOOR: f32 = 0.2;
/// ...and anything this close to the background noise counts as silence.
const SILENCE_ABOVE_FLOOR: f32 = 0.12;
/// Below about -51 dB is never speech, however quiet the room.
const MIN_SPEECH_LEVEL: f32 = 0.15;
/// Enough speech to be sure someone is talking.
const MIN_SPEECH_MS: u64 = 300;
/// The microphone's first moments can be pure digital silence; ignore them.
const WARM_UP_MS: u64 = 200;
/// How fast the noise estimate creeps up (per update) when it's too low.
const FLOOR_RISE: f32 = 0.0015;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// Spoke, then paused.
    Finished,
    /// Never said anything.
    NoSpeech,
}

#[derive(Debug, Default)]
pub struct AutoStop {
    floor: Option<f32>,
    last_ms: u64,
    speech_ms: u64,
    silent_since: Option<u64>,
    done: bool,
}

impl AutoStop {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one level reading taken `now_ms` after recording started. Returns
    /// `Some` once, when it's time to stop.
    pub fn push(&mut self, level: f32, now_ms: u64) -> Option<Stop> {
        let dt = now_ms.saturating_sub(self.last_ms);
        self.last_ms = now_ms;
        // Exactly zero is a microphone that isn't delivering sound yet, not a quiet room.
        if self.done || now_ms < WARM_UP_MS || level < 0.01 {
            return None;
        }
        let floor = match self.floor {
            None => level,
            Some(f) if level < f => level,
            Some(f) => f + FLOOR_RISE,
        };
        self.floor = Some(floor);

        let speaking = level > floor + SPEECH_ABOVE_FLOOR && level > MIN_SPEECH_LEVEL;
        let silent = level < floor + SILENCE_ABOVE_FLOOR;
        if speaking {
            self.speech_ms += dt;
            self.silent_since = None;
        } else if silent && self.silent_since.is_none() {
            self.silent_since = Some(now_ms);
        }

        let started = self.speech_ms >= MIN_SPEECH_MS;
        let stop = if started {
            self.silent_since.filter(|s| now_ms - s >= STOP_AFTER_MS).map(|_| Stop::Finished)
        } else {
            (now_ms >= NO_SPEECH_MS).then_some(Stop::NoSpeech)
        };
        self.done = stop.is_some();
        stop
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run levels at 50 ms steps; return when it stopped.
    fn run(levels: impl IntoIterator<Item = f32>) -> Option<(Stop, u64)> {
        let mut a = AutoStop::new();
        for (i, l) in levels.into_iter().enumerate() {
            let t = i as u64 * 50;
            if let Some(s) = a.push(l, t) {
                return Some((s, t));
            }
        }
        None
    }

    fn secs(level: f32, s: f32) -> impl Iterator<Item = f32> {
        std::iter::repeat_n(level, (s * 20.0) as usize)
    }

    /// Speech that wobbles between loud and quieter, like real words.
    fn talking(s: f32) -> impl Iterator<Item = f32> {
        (0..(s * 20.0) as usize).map(|i| if i % 6 == 5 { 0.42 } else { 0.62 })
    }

    #[test]
    fn stops_after_a_pause_following_speech() {
        let levels = secs(0.25, 1.0).chain(talking(3.0)).chain(secs(0.26, 5.0));
        let (stop, at) = run(levels).unwrap();
        assert_eq!(stop, Stop::Finished);
        // Speech ended at 4.0 s; stop about 2.5 s later.
        assert!((6400..=6700).contains(&at), "stopped at {at} ms");
    }

    #[test]
    fn short_pauses_between_sentences_dont_stop_it() {
        let levels = secs(0.25, 0.5).chain(talking(2.0)).chain(secs(0.25, 1.5)).chain(talking(2.0)).chain(secs(0.25, 4.0));
        let (_, at) = run(levels).unwrap();
        assert!(at > 6000, "stopped too early at {at} ms");
    }

    #[test]
    fn gives_up_when_nothing_is_said() {
        assert_eq!(run(secs(0.3, 12.0)).unwrap(), (Stop::NoSpeech, NO_SPEECH_MS));
    }

    #[test]
    fn works_in_a_noisy_room() {
        // Background noise at -27 dB; speech well above it.
        let levels = secs(0.55, 1.0).chain((0..60).map(|i| if i % 5 == 0 { 0.7 } else { 0.85 })).chain(secs(0.56, 4.0));
        assert_eq!(run(levels).unwrap().0, Stop::Finished);
    }

    #[test]
    fn digital_silence_at_the_start_is_ignored() {
        // A mic that reports zero for its first moments, then ordinary room noise.
        let levels = secs(0.0, 0.6).chain(secs(0.3, 9.0));
        assert!(run(levels).is_none());
    }

    #[test]
    fn stops_only_once() {
        let mut a = AutoStop::new();
        let mut stops = 0;
        for (i, l) in secs(0.25, 0.5).chain(talking(1.0)).chain(secs(0.25, 8.0)).enumerate() {
            stops += a.push(l, i as u64 * 50).is_some() as usize;
        }
        assert_eq!(stops, 1);
    }
}
