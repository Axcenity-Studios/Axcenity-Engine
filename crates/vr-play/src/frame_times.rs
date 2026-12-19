//! Where a headset frame's time goes on the thread that plays the game,
//! for the log's frame rate line (`RUST_LOG=axcenity_vr_play=debug`).
//!
//! A frame is waited for (the runtime paces the game to the headset),
//! its eyes' pictures are waited for, the host steps the game and makes
//! its draw list, both eyes are drawn and the frame is ended; between
//! frames the host does its own work (the editor's window). When frames
//! come slower than the headset asks for, the largest share says why:
//! the game, the drawing or the host.

use std::time::Duration;

/// The parts of a frame, added up over the frames since the last line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FrameTimes {
    frames: u32,
    /// Waiting for the runtime to want the frame.
    pub(crate) waited: Duration,
    /// Waiting for the eyes' pictures to be free.
    pub(crate) pictures: Duration,
    /// From the frame beginning to its drawing: the host's step of the
    /// game and its draw list.
    pub(crate) game: Duration,
    /// Drawing both eyes (the CPU's side: culling, encoding, submitting).
    pub(crate) drawing: Duration,
    /// Handing the frame back to the runtime.
    pub(crate) ending: Duration,
    /// From one frame's end to the next one's start: the host's own work.
    pub(crate) host: Duration,
    /// The headset's refresh period, as last told.
    pub(crate) period: Duration,
}

impl FrameTimes {
    /// Counts a frame whose parts were added.
    pub(crate) fn frame(&mut self) {
        self.frames += 1;
    }

    /// The parts, a frame's average each, in milliseconds, for the log:
    /// empty before any frame.
    pub(crate) fn summary(&self) -> String {
        if self.frames == 0 {
            return String::new();
        }
        let ms = |time: Duration| time.as_secs_f64() * 1000.0 / f64::from(self.frames);
        let rate = if self.period.is_zero() {
            String::new()
        } else {
            format!(
                "the headset shows {:.0} a second ({:.1} ms each); ",
                1.0 / self.period.as_secs_f64(),
                self.period.as_secs_f64() * 1000.0
            )
        };
        format!(
            "{rate}a frame's time on this thread: waiting for the headset {:.1} ms, \
             for its pictures {:.1} ms, the game and its draw list {:.1} ms, \
             drawing the eyes {:.1} ms, ending {:.1} ms, the host's own work between frames {:.1} ms",
            ms(self.waited),
            ms(self.pictures),
            ms(self.game),
            ms(self.drawing),
            ms(self.ending),
            ms(self.host),
        )
    }

    /// Starts counting afresh, keeping the period.
    pub(crate) fn restart(&mut self) {
        *self = Self {
            period: self.period,
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_says_each_parts_average_and_the_headsets_rate() {
        let mut times = FrameTimes::default();
        assert_eq!(times.summary(), "");
        for _ in 0..4 {
            times.waited += Duration::from_millis(1);
            times.game += Duration::from_millis(20);
            times.drawing += Duration::from_millis(8);
            times.host += Duration::from_millis(4);
            times.frame();
        }
        times.period = Duration::from_micros(11_111);
        let summary = times.summary();
        assert!(
            summary.starts_with("the headset shows 90 a second (11.1 ms each); "),
            "{summary}"
        );
        assert!(
            summary.contains("waiting for the headset 1.0 ms"),
            "{summary}"
        );
        assert!(
            summary.contains("the game and its draw list 20.0 ms"),
            "{summary}"
        );
        assert!(summary.contains("drawing the eyes 8.0 ms"), "{summary}");
        assert!(summary.contains("between frames 4.0 ms"), "{summary}");

        times.restart();
        assert_eq!(times.summary(), "");
        assert_eq!(times.period, Duration::from_micros(11_111));
    }
}
