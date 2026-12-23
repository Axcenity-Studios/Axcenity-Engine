//! How the game ran, in its log (production readiness P5): ten seconds
//! in and then once a minute, a line with the frame rate, the frame times
//! and, online, the round trip and lost packets, so a player's log says
//! how their game ran without anyone opening the Game Console's Stats.

use std::time::Instant;

use axcenity_net::PeerStats;

/// The first line comes this many seconds in, so short runs get one.
pub const FIRST_AFTER: f64 = 10.0;
/// Then one every this many seconds.
pub const EVERY: f64 = 60.0;

/// The frames since the last line.
#[derive(Debug, Default)]
pub struct PerfLog {
    /// Each frame's real length, in milliseconds.
    frames: Vec<f32>,
    /// Seconds since the last line (or the start).
    seconds: f64,
    /// Whether the first line has been written.
    started: bool,
    /// When the last frame was noted.
    last: Option<Instant>,
}

impl PerfLog {
    /// Notes a frame that ended at `now`, timed from the one before as it
    /// was (the frame step's own time is capped for the game, and a
    /// hitch would hide); returns the log line when one is due, with the
    /// connections `network` gives then (this device's to its server when
    /// joined, every player's when hosting; none offline).
    pub fn frame(
        &mut self,
        now: Instant,
        network: impl FnOnce() -> Vec<PeerStats>,
    ) -> Option<String> {
        // The first frame only starts the clock.
        let last = self.last.replace(now)?;
        let real_seconds = (now - last).as_secs_f64();
        self.frames.push((real_seconds * 1000.0) as f32);
        self.seconds += real_seconds;
        let due = if self.started { EVERY } else { FIRST_AFTER };
        if self.seconds < due {
            return None;
        }
        let line = line(&mut self.frames, self.seconds, &network());
        self.frames.clear();
        self.seconds = 0.0;
        self.started = true;
        Some(line)
    }
}

/// The line for `frames` (milliseconds, sorted here) over `seconds`.
fn line(frames: &mut [f32], seconds: f64, network: &[PeerStats]) -> String {
    frames.sort_by(f32::total_cmp);
    let at = |share: f64| {
        let index = ((frames.len() as f64 - 1.0) * share).round() as usize;
        frames[index.min(frames.len() - 1)]
    };
    let mut line = format!(
        "Performance, last {seconds:.0} s: {:.1} frames a second; frame time median {:.1} ms, \
         1% slowest {:.1} ms, slowest {:.1} ms",
        frames.len() as f64 / seconds,
        at(0.5),
        at(0.99),
        frames.last().copied().unwrap_or_default(),
    );
    match network {
        [] => {}
        [joined] if joined.player.is_none() => line.push_str(&format!(
            "; round trip {:.0} ms, {:.1}% packets lost",
            joined.link.rtt * 1000.0,
            joined.link.packet_loss * 100.0
        )),
        players => {
            let mut trips: Vec<f64> = players.iter().map(|peer| peer.link.rtt * 1000.0).collect();
            trips.sort_by(f64::total_cmp);
            let lost = players
                .iter()
                .map(|peer| peer.link.packet_loss)
                .fold(0.0, f64::max);
            line.push_str(&format!(
                "; {} joined, round trip median {:.0} ms, slowest {:.0} ms, at most {:.1}% packets lost",
                players.len(),
                trips[trips.len() / 2],
                trips[trips.len() - 1],
                lost * 100.0
            ));
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use axcenity_core::InstanceId;
    use axcenity_net::LinkStats;

    use super::*;

    fn peer(player: Option<InstanceId>, rtt: f64, loss: f64) -> PeerStats {
        PeerStats {
            player,
            link: LinkStats {
                rtt,
                packet_loss: loss,
                ..LinkStats::default()
            },
            loopback_bytes_sent: None,
        }
    }

    #[test]
    fn a_line_comes_ten_seconds_in_then_once_a_minute_with_the_frame_times() {
        let mut log = PerfLog::default();
        let mut lines = Vec::new();
        let mut now = Instant::now();
        assert_eq!(
            log.frame(now, Vec::new),
            None,
            "the first frame starts the clock"
        );
        // 60 frames a second, with one 50 ms hitch a second.
        for frame in 0..(60 * 75) {
            let seconds = if frame % 60 == 59 { 0.05 } else { 1.0 / 60.0 };
            now += std::time::Duration::from_secs_f64(seconds);
            if let Some(line) = log.frame(now, Vec::new) {
                lines.push(line);
            }
        }
        assert_eq!(lines.len(), 2, "{lines:#?}");
        assert!(
            lines[0].starts_with("Performance, last 10 s: 5"),
            "{}",
            lines[0]
        );
        assert!(lines[0].contains("median 16.7 ms"), "{}", lines[0]);
        assert!(lines[0].contains("slowest 50.0 ms"), "{}", lines[0]);
        assert!(
            lines[1].starts_with("Performance, last 60 s"),
            "{}",
            lines[1]
        );
        assert!(!lines[1].contains("round trip"), "offline: {}", lines[1]);
    }

    #[test]
    fn online_the_line_has_the_round_trip_and_lost_packets() {
        let joined = line(&mut [16.0; 10], 1.0, &[peer(None, 0.034, 0.002)]);
        assert!(
            joined.ends_with("; round trip 34 ms, 0.2% packets lost"),
            "{joined}"
        );
        let id = |n| InstanceId::from_bits(n);
        let hosting = line(
            &mut [16.0; 10],
            1.0,
            &[
                peer(Some(id(1)), 0.020, 0.0),
                peer(Some(id(2)), 0.080, 0.01),
                peer(Some(id(3)), 0.040, 0.0),
            ],
        );
        assert!(
            hosting.ends_with(
                "; 3 joined, round trip median 40 ms, slowest 80 ms, at most 1.0% packets lost"
            ),
            "{hosting}"
        );
    }
}
