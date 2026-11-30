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
//!
//! Resting at the idle rate doesn't make the server slow to answer
//! (PI-1b): after a tick rate's frame it waits on the game socket, so a
//! packet (a player connecting) wakes it at once, and it wakes for the
//! next timed `task.wait(n)` or `task.delay(n)` too ([`Rates::rest`]).
//! Game time is the time that really passed, so it runs the same across
//! every change of rate.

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

    /// How a frame at `rate` that took `took` rests before the next, with
    /// the next timed script task due `next_task` after the frame began.
    /// At the tick rate it sleeps out the frame. At the idle rate it
    /// sleeps to the end of a tick rate's frame, then waits on the socket
    /// until the idle frame ends or the task is due, whichever is sooner:
    /// never a shorter frame than the tick rate's, so neither a flood of
    /// packets nor a busy script makes a resting server spin.
    pub fn rest(&self, took: Duration, rate: u32, next_task: Option<Duration>) -> Rest {
        let frame = Self::frame(rate);
        if rate >= self.tick {
            return Rest {
                sleep: frame.saturating_sub(took),
                wait: Duration::ZERO,
            };
        }
        let tick = Self::frame(self.tick);
        let end = next_task.map_or(frame, |next| next.clamp(tick, frame));
        Rest {
            sleep: tick.saturating_sub(took),
            wait: end.saturating_sub(took.max(tick)),
        }
    }
}

/// A frame's rest: a plain sleep, then a wait a packet ends early.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    pub sleep: Duration,
    pub wait: Duration,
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
    fn at_the_tick_rate_a_frame_sleeps_out_its_budget() {
        let rates = Rates::new(Some(60), Some(10)).unwrap();
        let rest = rates.rest(ms(5), 60, Some(ms(1)));
        assert_eq!(rest.wait, Duration::ZERO, "a timed task can't shorten it");
        assert!((rest.sleep.as_secs_f64() * 1000.0 - 11.667).abs() < 0.01);
        assert_eq!(
            rates.rest(ms(30), 60, None),
            Rest::default(),
            "an overrun rests not at all"
        );
    }

    #[test]
    fn resting_idle_a_packet_or_the_next_task_ends_the_frame_but_never_before_a_tick() {
        let rates = Rates::new(Some(50), Some(10)).unwrap();
        // Nothing due: a tick's 20 ms, then the socket until 100 ms.
        assert_eq!(
            rates.rest(ms(2), 10, None),
            Rest {
                sleep: ms(18),
                wait: ms(80)
            }
        );
        // A task due 30 ms into the frame ends the wait there.
        assert_eq!(
            rates.rest(ms(2), 10, Some(ms(30))),
            Rest {
                sleep: ms(18),
                wait: ms(10)
            }
        );
        // Due sooner than a tick, or overdue: a tick's frame, no shorter.
        assert_eq!(
            rates.rest(ms(2), 10, Some(ms(5))),
            Rest {
                sleep: ms(18),
                wait: ms(0)
            }
        );
        assert_eq!(
            rates.rest(ms(2), 10, Some(ms(0))),
            Rest {
                sleep: ms(18),
                wait: ms(0)
            }
        );
        // A task past the idle frame waits for the next frame.
        assert_eq!(
            rates.rest(ms(2), 10, Some(ms(500))),
            Rest {
                sleep: ms(18),
                wait: ms(80)
            }
        );
        // A slow idle frame waits only what's left.
        assert_eq!(
            rates.rest(ms(40), 10, None),
            Rest {
                sleep: ms(0),
                wait: ms(60)
            }
        );
        assert_eq!(rates.rest(ms(150), 10, None), Rest::default());
    }

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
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
