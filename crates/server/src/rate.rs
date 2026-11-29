//! How often the server runs its frame (performance initiative PI-1).
//!
//! `--tick-rate <hz>` sets the frame rate (60 unless given). Physics keeps
//! its own fixed 1/60 s step whatever the rate (`physics::STEP_SECONDS`,
//! up to ten steps a frame), so a slower server simulates the same world;
//! what changes is how often scripts' Heartbeat runs, how often players
//! are sent updates and how much CPU the server takes.
//!
//! `--idle-tick-rate <hz>` is a slower rate for while nobody is connected
//! or connecting (`Network::is_hosting_nobody`). It is off unless given.
//! Both rates are at least [`MIN_TICK_RATE`], so a frame is never longer
//! than the 0.1 s the server lets one frame's clock advance and physics
//! never has more than its ten steps to catch up: game time runs at the
//! same speed whatever the rate.

use std::time::Duration;

/// The default and the shared frame schedule's rate.
pub const DEFAULT_TICK_RATE: u32 = 60;
/// Slowest rate: a 0.1 s frame, the longest the server's clock takes in
/// one step, and six physics steps (ten at most).
pub const MIN_TICK_RATE: u32 = 10;
/// Fastest rate: past this the frame is shorter than the physics step,
/// which only adds frames that simulate nothing.
pub const MAX_TICK_RATE: u32 = 240;

/// The server's two rates, checked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    /// Frames a second while anyone is connected or connecting.
    pub tick: u32,
    /// Frames a second while nobody is, if slower.
    pub idle: Option<u32>,
}

impl Default for Rates {
    fn default() -> Self {
        Rates {
            tick: DEFAULT_TICK_RATE,
            idle: None,
        }
    }
}

impl Rates {
    /// From the command line's values, or why they can't be used.
    pub fn new(tick: Option<u32>, idle: Option<u32>) -> Result<Rates, String> {
        let tick = tick.unwrap_or(DEFAULT_TICK_RATE);
        let range = MIN_TICK_RATE..=MAX_TICK_RATE;
        if !range.contains(&tick) {
            return Err(format!(
                "--tick-rate takes frames a second from {MIN_TICK_RATE} to {MAX_TICK_RATE}, not {tick}"
            ));
        }
        if let Some(idle) = idle
            && !(MIN_TICK_RATE..=tick).contains(&idle)
        {
            return Err(format!(
                "--idle-tick-rate takes frames a second from {MIN_TICK_RATE} to the tick rate ({tick}), not {idle}"
            ));
        }
        Ok(Rates {
            tick,
            // The same as the tick rate is no idle rate at all.
            idle: idle.filter(|&idle| idle < tick),
        })
    }

    /// The rate for this frame: the idle rate while `nobody` is
    /// connected, when there is one.
    pub fn current(&self, nobody: bool) -> u32 {
        match (nobody, self.idle) {
            (true, Some(idle)) => idle,
            _ => self.tick,
        }
    }

    /// How long a frame at `rate` frames a second is.
    pub fn frame(rate: u32) -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(rate.max(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_sixty_with_no_idle_rate() {
        let rates = Rates::new(None, None).unwrap();
        assert_eq!(rates, Rates::default());
        assert_eq!(rates.current(true), 60);
        assert_eq!(rates.current(false), 60);
        // The frame the server always had (16,667 µs).
        let frame = Rates::frame(60).as_micros();
        assert!((16_666..=16_667).contains(&frame), "{frame}");
    }

    #[test]
    fn the_idle_rate_applies_only_while_nobody_is_connected() {
        let rates = Rates::new(Some(30), Some(10)).unwrap();
        assert_eq!(rates.current(false), 30);
        assert_eq!(rates.current(true), 10);
        assert_eq!(Rates::frame(10), Duration::from_millis(100));
    }

    #[test]
    fn an_idle_rate_equal_to_the_tick_rate_is_none() {
        assert_eq!(Rates::new(Some(30), Some(30)).unwrap().idle, None);
    }

    #[test]
    fn rates_outside_the_range_say_what_they_take() {
        for bad in [0, 9, 241, 1000] {
            let err = Rates::new(Some(bad), None).unwrap_err();
            assert!(err.contains("--tick-rate takes"), "{err}");
        }
        let err = Rates::new(Some(30), Some(60)).unwrap_err();
        assert!(err.contains("to the tick rate (30)"), "{err}");
        let err = Rates::new(None, Some(5)).unwrap_err();
        assert!(err.contains("--idle-tick-rate takes"), "{err}");
    }

    #[test]
    fn no_frame_is_longer_than_the_clock_step_the_server_allows() {
        // The server's loop advances its clock at most 0.1 s a frame, and
        // physics catches up ten steps at most: the slowest rate fits both.
        let longest = Rates::frame(MIN_TICK_RATE).as_secs_f64();
        assert!(longest <= 0.1 + 1e-9);
        assert!(longest / (1.0 / 60.0) <= 10.0);
    }
}
