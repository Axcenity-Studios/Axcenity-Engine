//! The server's numbers for RCON's `status` and the master server
//! heartbeat: recent frames' work, the process's CPU and memory, and each
//! room's players.
//!
//! ```json
//! {"server_mode":"single","uptime_s":12,"tick_rate":60,"tick_ms":{"mean":1.2,"p99":3.4},
//!  "cpu_percent":4.5,"memory_mb":180.2,"rooms_active":1,"max_rooms":1,"players":3,
//!  "max_players":16,"rooms":[{"id":"main","name":"Castle","players":3,"max_players":16}]}
//! ```

use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// Frames the numbers are taken over: 10 s at 60 a second.
const FRAMES: usize = 600;

/// The last [`FRAMES`] frames' work (not the rest between them).
#[derive(Clone, Debug, Default)]
pub struct FrameTimes {
    frames: Vec<f32>,
    next: usize,
}

impl FrameTimes {
    pub fn note(&mut self, work: Duration) {
        let ms = work.as_secs_f32() * 1000.0;
        if self.frames.len() < FRAMES {
            self.frames.push(ms);
        } else {
            self.frames[self.next] = ms;
        }
        self.next = (self.next + 1) % FRAMES;
    }

    pub fn mean_ms(&self) -> f64 {
        if self.frames.is_empty() {
            return 0.0;
        }
        self.frames.iter().map(|&ms| f64::from(ms)).sum::<f64>() / self.frames.len() as f64
    }

    pub fn p99_ms(&self) -> f64 {
        f64::from(crate::health::percentile_99(&self.frames))
    }

    /// Every room's recent frames as one (a multi-room server's `status`).
    pub fn together<'a>(all: impl IntoIterator<Item = &'a FrameTimes>) -> FrameTimes {
        FrameTimes {
            frames: all
                .into_iter()
                .flat_map(|times| times.frames.iter().copied())
                .collect(),
            next: 0,
        }
    }
}

/// The process's CPU use since the last call, in percent of one core
/// (Linux: `/proc/self/stat`; `None` elsewhere or on the first call).
pub struct Cpu {
    last: Option<(Instant, f64)>,
}

impl Cpu {
    pub fn new() -> Self {
        let mut cpu = Self { last: None };
        cpu.percent();
        cpu
    }

    pub fn percent(&mut self) -> Option<f64> {
        let now = Instant::now();
        let seconds = cpu_seconds()?;
        let percent = self.last.and_then(|(then, before)| {
            let wall = now.duration_since(then).as_secs_f64();
            (wall > 0.0).then(|| (seconds - before) / wall * 100.0)
        });
        self.last = Some((now, seconds));
        percent
    }
}

/// CPU seconds the process has used (user and system), on Linux.
fn cpu_seconds() -> Option<f64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The fields after the command's name, which is in brackets and may
    // hold spaces: utime and stime are the 12th and 13th of them.
    let after = stat.rsplit_once(')')?.1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    let ticks: f64 = fields.get(11)?.parse::<f64>().ok()? + fields.get(12)?.parse::<f64>().ok()?;
    // Linux reports in USER_HZ, which is 100 on every architecture it
    // runs a server on.
    Some(ticks / 100.0)
}

/// The process's resident memory, in MiB.
pub fn memory_mb() -> Option<f64> {
    memory_stats::memory_stats().map(|stats| stats.physical_mem as f64 / (1024.0 * 1024.0))
}

/// One room's line in `status`.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub players: usize,
    pub max_players: usize,
}

impl Room {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "players": self.players,
            "max_players": self.max_players,
        })
    }
}

/// What `status` reports.
pub struct Status<'a> {
    pub server_mode: &'a str,
    pub uptime_s: u64,
    pub tick_rate: u32,
    pub frames: &'a FrameTimes,
    pub cpu_percent: Option<f64>,
    pub memory_mb: Option<f64>,
    pub max_rooms: usize,
    pub rooms: Vec<Room>,
}

impl Status<'_> {
    pub fn json(&self) -> Value {
        let round = |n: f64| (n * 100.0).round() / 100.0;
        json!({
            "server_mode": self.server_mode,
            "uptime_s": self.uptime_s,
            "tick_rate": self.tick_rate,
            "tick_ms": {
                "mean": round(self.frames.mean_ms()),
                "p99": round(self.frames.p99_ms()),
            },
            "cpu_percent": self.cpu_percent.map(round),
            "memory_mb": self.memory_mb.map(round),
            "rooms_active": self.rooms.len(),
            "max_rooms": self.max_rooms,
            "players": self.rooms.iter().map(|room| room.players).sum::<usize>(),
            "max_players": self.rooms.iter().map(|room| room.max_players).sum::<usize>(),
            "rooms": self.rooms.iter().map(Room::json).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_times_keep_the_recent_ones() {
        let mut frames = FrameTimes::default();
        assert_eq!((frames.mean_ms(), frames.p99_ms()), (0.0, 0.0));
        for _ in 0..FRAMES {
            frames.note(Duration::from_millis(10));
        }
        frames.note(Duration::from_millis(40));
        assert!(
            (frames.mean_ms() - 10.05).abs() < 0.01,
            "{}",
            frames.mean_ms()
        );
        assert_eq!(frames.p99_ms(), 10.0);
    }

    #[test]
    fn status_adds_up_its_rooms() {
        let frames = FrameTimes::default();
        let status = Status {
            server_mode: "instanced",
            uptime_s: 5,
            tick_rate: 60,
            frames: &frames,
            cpu_percent: Some(12.345),
            memory_mb: None,
            max_rooms: 8,
            rooms: vec![
                Room {
                    id: "a".to_owned(),
                    name: "Room 1".to_owned(),
                    players: 16,
                    max_players: 16,
                },
                Room {
                    id: "b".to_owned(),
                    name: "Room 2".to_owned(),
                    players: 3,
                    max_players: 16,
                },
            ],
        }
        .json();
        assert_eq!(status["players"], 19);
        assert_eq!(status["max_players"], 32);
        assert_eq!(status["rooms_active"], 2);
        assert_eq!(status["cpu_percent"], 12.35);
        assert_eq!(status["memory_mb"], Value::Null);
        assert_eq!(status["rooms"][1]["id"], "b");
    }

    #[test]
    fn cpu_use_is_read_on_linux() {
        let mut cpu = Cpu::new();
        let mut spin = 0u64;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(50) {
            spin = spin.wrapping_add(1);
        }
        assert!(spin > 0);
        let percent = cpu.percent();
        if cfg!(target_os = "linux") {
            assert!(percent.is_some_and(|p| p >= 0.0), "{percent:?}");
        }
    }
}
