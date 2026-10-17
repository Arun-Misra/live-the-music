use std::time::{Duration, Instant};

use wasapi::{AudioClient, AudioClock};

/// Reads the WASAPI device clock rather than estimating position from wall time or
/// decoded frames queued ahead of the hardware.
pub(crate) struct PlaybackClock {
    clock: AudioClock,
    frequency: u64,
    last_report: Instant,
    clock_read_error_reported: bool,
}

impl PlaybackClock {
    pub(crate) fn new(audio_client: &AudioClient) -> Option<Self> {
        let clock = match audio_client.get_audioclock() {
            Ok(clock) => clock,
            Err(error) => {
                crate::diagnostics::emit_event(
                    "playback_clock_unavailable",
                    &[
                        ("stage", "get_audioclock".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
                return None;
            }
        };
        let frequency = match clock.get_frequency() {
            Ok(frequency) if frequency > 0 => frequency,
            Ok(_) => {
                crate::diagnostics::emit_event(
                    "playback_clock_unavailable",
                    &[("stage", "zero_clock_frequency".to_string())],
                );
                return None;
            }
            Err(error) => {
                crate::diagnostics::emit_event(
                    "playback_clock_unavailable",
                    &[
                        ("stage", "get_frequency".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
                return None;
            }
        };
        Some(Self {
            clock,
            frequency,
            last_report: Instant::now(),
            clock_read_error_reported: false,
        })
    }

    /// Reports actual device position at a UI-friendly cadence. WASAPI's clock freezes
    /// when the stream is stopped for pause, so paused time is not added to track position.
    pub(crate) fn report_if_due(&mut self, mut report: impl FnMut(u64)) {
        if self.last_report.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_report = Instant::now();
        match self.clock.get_position() {
            Ok((position, _qpc_position)) => {
                report(audio_clock_position_ms(position, self.frequency))
            }
            Err(error) if !self.clock_read_error_reported => {
                self.clock_read_error_reported = true;
                crate::diagnostics::emit_event(
                    "playback_clock_read_failed",
                    &[("error", format!("{error:?}"))],
                );
            }
            Err(_) => {}
        }
    }
}

fn audio_clock_position_ms(position: u64, frequency: u64) -> u64 {
    if frequency == 0 {
        return 0;
    }
    ((u128::from(position) * 1000) / u128::from(frequency)).min(u128::from(u64::MAX)) as u64
}

#[cfg(test)]
mod tests {
    use super::audio_clock_position_ms;

    #[test]
    fn audio_clock_ticks_convert_to_milliseconds_without_overflow() {
        assert_eq!(audio_clock_position_ms(48_000, 48_000), 1_000);
        assert_eq!(audio_clock_position_ms(96_000, 48_000), 2_000);
        assert_eq!(audio_clock_position_ms(u64::MAX, 1), u64::MAX);
        assert_eq!(audio_clock_position_ms(10, 0), 0);
    }
}
