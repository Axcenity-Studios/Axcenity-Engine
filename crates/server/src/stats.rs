//! `--stats <seconds>`: the server's numbers while it serves (multiplayer
//! readiness MP1): how long its frames took, how many players are in, and
//! their connections' round trips, loss and bandwidth, as renet measures
//! them. A line that often on stdout, and a JSON line in `--stats-file`.
//! The Instance count and Lua memory show leaks under churn (MP2).
//!
//! For hosting (performance initiative PI-1) it also says what the server
//! costs the machine: the process's CPU time over the interval (in cores,
//! where the system says; Linux reads `/proc/self/stat`), its memory, the
//! frame rate it ran at and whether it was idle, how many frames took more
//! than twice their budget (spikes), the frame steps that grow with players
//! (network send, physics, scripts), and CPU and bandwidth per player.
//!
//! PI-1b adds the frame's mean and p99, overruns (frames past their
//! budget, which delay the next), how often a packet woke the server from
//! its idle rest, and memory against the first interval's, so a slow leak
//! over hours shows as a growing number.
//!
//! Shield Phase 11 adds `shield_ms`: the checks Shield governs a frame on
//! average (`Network::take_shield_time`), so its cost at 8, 32 and 64
//! players can be read beside the frame (`scripts/shield-cost.py`).

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use axcenity_core::bench::Laps;
use axcenity_net::Network;
use axcenity_sim::Sim;

/// The value at `share` (0 to 1) of sorted `values`, nearest rank.
fn percentile(sorted: &[f64], share: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (share * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// The frame steps whose cost grows with players and the world, reported
/// as a mean over the interval.
const STEPS: [&str; 4] = ["Network", "Network send", "Physics", "Scripts"];

pub struct ServerStats {
    every: Duration,
    started: Instant,
    since: Instant,
    /// This interval's frame times, in ms.
    frames: Vec<f64>,
    /// This interval's frames that took more than twice their budget.
    spikes: usize,
    /// This interval's frames that took more than their budget.
    overruns: usize,
    /// This interval's idle rests a packet ended early.
    woken: usize,
    /// The memory at the first interval's end, to compare with.
    first_memory: Option<u64>,
    /// This interval's frames at the idle rate.
    idle_frames: usize,
    /// The slowest rate run this interval (the idle one, if any).
    lowest_rate: u32,
    /// Each of [`STEPS`]' time this interval.
    steps: [Duration; STEPS.len()],
    /// Time in Shield's checks this interval.
    shield: Duration,
    /// The process's CPU time at the interval's start, where known.
    cpu: Option<Duration>,
    file: Option<File>,
}

impl ServerStats {
    pub fn new(seconds: f64, file: Option<&Path>) -> Result<ServerStats> {
        let file = match file {
            Some(path) => Some(
                File::create(path)
                    .with_context(|| format!("could not write `{}`", path.display()))?,
            ),
            None => None,
        };
        Ok(ServerStats {
            every: Duration::from_secs_f64(seconds),
            started: Instant::now(),
            since: Instant::now(),
            frames: Vec::new(),
            spikes: 0,
            overruns: 0,
            woken: 0,
            first_memory: None,
            idle_frames: 0,
            lowest_rate: u32::MAX,
            steps: [Duration::ZERO; STEPS.len()],
            shield: Duration::ZERO,
            cpu: process_cpu_time(),
            file,
        })
    }

    /// A packet ended the server's idle rest early.
    pub fn woken(&mut self) {
        self.woken += 1;
    }

    /// After each frame, which took `took` to run (not counting the wait),
    /// at `rate` frames a second, with `laps` its steps and `shield` the
    /// time in Shield's checks.
    pub fn frame(
        &mut self,
        took: Duration,
        laps: &Laps,
        rate: u32,
        shield: Duration,
        network: &Network,
        sim: &Sim,
    ) {
        self.frames.push(took.as_secs_f64() * 1000.0);
        self.shield += shield;
        if is_spike(took, rate) {
            self.spikes += 1;
        }
        if is_overrun(took, rate) {
            self.overruns += 1;
        }
        if network.is_hosting_nobody() {
            self.idle_frames += 1;
        }
        self.lowest_rate = self.lowest_rate.min(rate);
        for (name, time) in laps.stages() {
            if let Some(slot) = STEPS.iter().position(|step| step == name) {
                self.steps[slot] += *time;
            }
        }
        if self.since.elapsed() < self.every {
            return;
        }
        let interval = self.since.elapsed().as_secs_f64();
        self.since = Instant::now();
        let mut frames = std::mem::take(&mut self.frames);
        frames.sort_by(f64::total_cmp);
        let links: Vec<_> = network.stats().into_iter().map(|peer| peer.link).collect();
        let mut rtts: Vec<f64> = links.iter().map(|link| link.rtt * 1000.0).collect();
        rtts.sort_by(f64::total_cmp);
        // `+ 0.0`: an empty sum is -0.0, which would print as "-0.0".
        let sum = |f: fn(&axcenity_net::LinkStats) -> f64| links.iter().map(f).sum::<f64>() + 0.0;
        let sent = sum(|link| link.bytes_sent_per_second);
        let received = sum(|link| link.bytes_received_per_second);
        let loss = if links.is_empty() {
            0.0
        } else {
            sum(|link| link.packet_loss) / links.len() as f64
        };
        let fps = frames.len() as f64 / interval;
        let t = self.started.elapsed().as_secs_f64();
        let instances = sim.world.len();
        let lua_bytes = sim.scripts.used_memory();
        let flags = network.flag_count();
        let players = links.len();

        let cpu_now = process_cpu_time();
        let cores = cores_used(self.cpu, cpu_now, interval);
        self.cpu = cpu_now;
        let memory = memory_stats::memory_stats().map(|stats| stats.physical_mem as u64);
        let count = frames.len().max(1) as f64;
        let step_ms: Vec<f64> = self
            .steps
            .iter()
            .map(|time| time.as_secs_f64() * 1000.0 / count)
            .collect();
        let spikes = std::mem::take(&mut self.spikes);
        let overruns = std::mem::take(&mut self.overruns);
        let woken = std::mem::take(&mut self.woken);
        let mean = frames.iter().sum::<f64>() / count;
        if self.first_memory.is_none() {
            self.first_memory = memory;
        }
        let memory_change = memory
            .zip(self.first_memory)
            .map(|(now, first)| now as i64 - first as i64);
        let idle = std::mem::take(&mut self.idle_frames) as f64 / count;
        let rate = std::mem::replace(&mut self.lowest_rate, u32::MAX);
        self.steps = [Duration::ZERO; STEPS.len()];
        let shield_ms = std::mem::take(&mut self.shield).as_secs_f64() * 1000.0 / count;

        let cpu_text = match cores {
            Some(cores) => format!(
                "CPU {:.0}% of a core ({:.1}% a player)",
                cores * 100.0,
                cores * 100.0 / players.max(1) as f64
            ),
            None => "CPU not known here".to_owned(),
        };
        let memory_text = match (memory, memory_change) {
            (Some(bytes), Some(change)) => format!(
                "memory {:.0} MB ({:+.1} MB since the first interval)",
                bytes as f64 / 1e6,
                change as f64 / 1e6
            ),
            _ => "memory not known here".to_owned(),
        };
        println!(
            "[{t:6.1} s] {players} players; {fps:.0} frames a second{}{}, frame mean {mean:.2} ms, p50 {:.2}, \
             p95 {:.2}, p99 {:.2}, max {:.2}, {overruns} over their budget, {spikes} over twice; {cpu_text}; {memory_text}; \
             network {:.3} ms, send {:.3} ms, physics {:.3} ms, scripts {:.3} ms, Shield {shield_ms:.3} ms a frame; \
             round trip p50 {:.0} ms, max {:.0}; loss {:.1}%; sending {:.1} KB/s \
             ({:.1} per player), receiving {:.1} KB/s; {instances} Instances, Lua {:.1} MB; {flags} flags",
            if idle > 0.0 {
                format!(" ({:.0}% idle at {rate})", idle * 100.0)
            } else {
                String::new()
            },
            if woken > 0 {
                format!(", woken by a packet {woken} times")
            } else {
                String::new()
            },
            percentile(&frames, 0.5),
            percentile(&frames, 0.95),
            percentile(&frames, 0.99),
            percentile(&frames, 1.0),
            step_ms[0],
            step_ms[1],
            step_ms[2],
            step_ms[3],
            percentile(&rtts, 0.5),
            percentile(&rtts, 1.0),
            loss * 100.0,
            sent / 1000.0,
            sent / 1000.0 / players.max(1) as f64,
            received / 1000.0,
            lua_bytes as f64 / 1e6,
        );
        if let Some(file) = &mut self.file {
            let line = serde_json::json!({
                "t": t,
                "players": players,
                "fps": fps,
                "idle_share": idle,
                "lowest_rate": rate,
                "frame_mean_ms": mean,
                "frame_p50_ms": percentile(&frames, 0.5),
                "frame_p95_ms": percentile(&frames, 0.95),
                "frame_p99_ms": percentile(&frames, 0.99),
                "frame_max_ms": percentile(&frames, 1.0),
                "overruns": overruns,
                "spikes": spikes,
                "woken_by_packets": woken,
                "cpu_cores": cores,
                "memory_bytes": memory,
                "memory_change_bytes": memory_change,
                "network_ms": step_ms[0],
                "network_send_ms": step_ms[1],
                "physics_ms": step_ms[2],
                "scripts_ms": step_ms[3],
                "shield_ms": shield_ms,
                "rtt_p50_ms": percentile(&rtts, 0.5),
                "rtt_max_ms": percentile(&rtts, 1.0),
                "loss_mean": loss,
                "sent_bytes_per_s": sent,
                "received_bytes_per_s": received,
                "instances": instances,
                "lua_bytes": lua_bytes,
                "flags": flags,
            });
            let _ = writeln!(file, "{line}");
        }
    }
}

/// A frame that took more than twice its budget at `rate` frames a second.
fn is_spike(took: Duration, rate: u32) -> bool {
    took.as_secs_f64() * f64::from(rate) > 2.0
}

/// A frame that took more than its budget: the next one starts late.
fn is_overrun(took: Duration, rate: u32) -> bool {
    took.as_secs_f64() * f64::from(rate) > 1.0
}

/// Cores' worth of CPU used between two readings `seconds` apart.
fn cores_used(before: Option<Duration>, after: Option<Duration>, seconds: f64) -> Option<f64> {
    let used = after?.checked_sub(before?)?;
    (seconds > 0.0).then(|| used.as_secs_f64() / seconds)
}

/// The process's CPU time (all threads, user and system) so far, where the
/// system says without a new dependency: Linux.
fn process_cpu_time() -> Option<Duration> {
    if cfg!(target_os = "linux") {
        cpu_time_from_stat(&std::fs::read_to_string("/proc/self/stat").ok()?)
    } else {
        None
    }
}

/// `utime` and `stime` (fields 14 and 15) of a `/proc/<pid>/stat` line,
/// in clock ticks of 1/100 s (`USER_HZ`, fixed at 100 by Linux's ABI on
/// every architecture the engine builds for). The name (field 2) is in
/// parentheses and may hold spaces, so fields are counted after its `)`.
fn cpu_time_from_stat(stat: &str) -> Option<Duration> {
    let after_name = &stat[stat.rfind(')')? + 1..];
    let mut fields = after_name.split_whitespace();
    // After the name: state is field 3, so utime (14) is the 12th here.
    let utime: u64 = fields.nth(11)?.parse().ok()?;
    let stime: u64 = fields.next()?.parse().ok()?;
    Some(Duration::from_millis((utime + stime) * 10))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_time_is_read_after_a_name_with_spaces() {
        // pid (comm) state ppid pgrp session tty tpgid flags minflt
        // cminflt majflt cmajflt utime stime ...
        let stat =
            "4242 (axcenity server) S 1 4242 4242 0 -1 4194560 2210 0 3 0 150 25 0 0 20 0 9 0";
        assert_eq!(cpu_time_from_stat(stat), Some(Duration::from_millis(1750)));
        assert_eq!(cpu_time_from_stat("garbage"), None);
    }

    #[test]
    fn this_process_reads_its_cpu_time_on_linux() {
        if cfg!(target_os = "linux") {
            assert!(process_cpu_time().is_some());
        } else {
            assert!(process_cpu_time().is_none());
        }
    }

    #[test]
    fn cores_used_is_cpu_time_over_wall_time() {
        let used = cores_used(
            Some(Duration::from_secs(10)),
            Some(Duration::from_secs(13)),
            2.0,
        );
        assert_eq!(used, Some(1.5));
        assert_eq!(cores_used(None, Some(Duration::from_secs(1)), 1.0), None);
        assert_eq!(
            cores_used(Some(Duration::from_secs(1)), Some(Duration::ZERO), 1.0),
            None
        );
    }

    #[test]
    fn an_overrun_is_a_frame_over_its_budget() {
        assert!(!is_overrun(Duration::from_millis(16), 60));
        assert!(is_overrun(Duration::from_millis(17), 60));
        assert!(!is_overrun(Duration::from_millis(99), 10));
    }

    #[test]
    fn a_spike_is_a_frame_over_twice_its_budget() {
        assert!(!is_spike(Duration::from_millis(30), 60));
        assert!(is_spike(Duration::from_millis(34), 60));
        assert!(!is_spike(Duration::from_millis(190), 10));
        assert!(is_spike(Duration::from_millis(210), 10));
    }
}
