//! What the editor and the whole computer use right now: the CPU, memory,
//! the GPU, video memory and the disk, for the Profiler's Usage tab.
//!
//! A [`Sampler`] reads everything once when asked ([`Sampler::sample`]);
//! a [`Monitor`] asks it about once a second on a thread of its own, only
//! while someone is looking ([`Monitor::watch`]), and keeps the last two
//! minutes of [`Reading`]s. Nothing here runs on the editor's frame.
//!
//! Where it comes from (no `unsafe` code here):
//!
//! - CPU, memory and disk, the process's and the computer's: `sysinfo`
//!   (`/proc` on Linux, the Win32 process and volume counters on Windows,
//!   Mach and IOKit on macOS).
//! - The GPU, busy and video memory: on Windows the same performance
//!   counters as Task Manager's (`sysinfo`: the process's GPU engines and
//!   its dedicated memory) and DXGI (the card's memory); on Linux the
//!   kernel's per-client DRM statistics in `/proc/self/fdinfo` for the
//!   process ([`drm`]) and the driver for the whole card (amdgpu's sysfs,
//!   NVIDIA's NVML, through `sysinfo`); on macOS IOKit for the GPU and Metal
//!   for the memory the process's device holds.
//!
//! Anything the system doesn't say is `None` and the tab says so: never a
//! guess. Each reading's notes are in [`Reading`]'s fields.

mod drm;
#[cfg(target_os = "macos")]
mod metal;
mod monitor;

use std::time::{Duration, Instant};

use sysinfo::{
    DiskRefreshKind, Disks, Gpus, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate,
    System,
};

pub use monitor::Monitor;

/// How often a [`Monitor`] reads.
pub const INTERVAL: Duration = Duration::from_secs(1);
/// How many readings a [`Monitor`] keeps: two minutes at one a second.
pub const HISTORY: usize = 120;

/// One reading, for this process (`engine`) and the whole computer
/// (`system`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Seconds since the [`Monitor`] started, for the graphs' time axis.
    pub seconds: f64,
    /// Busy, as a share of the whole processor (all its cores), 0 to 100,
    /// like Task Manager's CPU column.
    pub cpu: Pair<f32>,
    /// The process's CPU time as cores' worth: 1.5 is one and a half cores
    /// kept busy.
    pub engine_cores: Option<f32>,
    /// Memory in bytes: the process's resident set (working set on
    /// Windows), and what the computer has in use.
    pub memory: Pair<u64>,
    /// The computer's memory, in bytes.
    pub memory_total: Option<u64>,
    /// The GPU's busiest engine (3D, compute, copy...), 0 to 100: the
    /// process's share, and the whole card's. `None` where the driver
    /// doesn't say.
    pub gpu: Pair<f32>,
    /// Video memory in bytes: what the process holds on the card, and what
    /// the card has in use. On macOS memory is shared with the processor,
    /// so the card has no total of its own.
    pub video_memory: Pair<u64>,
    /// The card's own memory, in bytes.
    pub video_memory_total: Option<u64>,
    /// Bytes read from and written to disk each second, since the reading
    /// before.
    pub disk_read: Pair<u64>,
    pub disk_write: Pair<u64>,
}

/// One figure for the process and for the whole computer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pair<T> {
    pub engine: Option<T>,
    pub system: Option<T>,
}

/// The graphics card the editor draws with, as the renderer knows it: to
/// pick it out where the computer has several, and its memory where the
/// system doesn't say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    /// PCI vendor and device (`wgpu::AdapterInfo::vendor`, `device`).
    pub vendor: u32,
    pub device: u32,
    /// Its memory in bytes, where the renderer could read it
    /// (`axcenity_render::video_memory`).
    pub memory: Option<u64>,
}

/// Reads everything [`Reading`] holds, when asked. Rates (CPU busy, disk
/// bytes a second, GPU busy) are over the time since the last
/// [`sample`](Self::sample), so the first one has none.
pub struct Sampler {
    system: Option<System>,
    disks: Option<Disks>,
    gpus: Option<Gpus>,
    pid: Option<Pid>,
    /// Another process watched instead of this one ([`Sampler::of`]).
    other: Option<u32>,
    card: Card,
    started: Instant,
    last: Option<Instant>,
    drm: drm::Clients,
    #[cfg(target_os = "macos")]
    metal: metal::Device,
}

impl Sampler {
    /// Reads this process and the computer.
    pub fn new(card: Card) -> Self {
        Self::reading(None, card)
    }

    /// Reads another process (one of the same user's) and the computer:
    /// the `usage` example uses it to check a running editor's figures.
    /// On macOS the video memory is still this process's.
    pub fn of(pid: u32, card: Card) -> Self {
        Self::reading(Some(pid), card)
    }

    fn reading(other: Option<u32>, card: Card) -> Self {
        let disks = Disks::new_with_refreshed_list_specifics(disk_kind()).ok();
        let pid = match other {
            Some(pid) => Some(Pid::from_u32(pid)),
            None => sysinfo::get_current_pid().ok(),
        };
        Self {
            system: System::new().ok(),
            disks,
            gpus: Gpus::new_with_refreshed_list().ok(),
            pid,
            other,
            card,
            started: Instant::now(),
            last: None,
            drm: drm::Clients::of(other),
            #[cfg(target_os = "macos")]
            metal: metal::Device::new(),
        }
    }

    /// The card the editor draws with, once the renderer knows it.
    pub fn set_card(&mut self, card: Card) {
        self.card = card;
    }

    /// Forget the last reading: the next one starts the rates again. For
    /// after a pause, so the first rates aren't averaged over it.
    pub fn restart(&mut self) {
        self.last = None;
        self.drm = drm::Clients::of(self.other);
    }

    /// Reads everything now.
    pub fn sample(&mut self) -> Reading {
        let now = Instant::now();
        let elapsed = self.last.map(|last| now.duration_since(last));
        self.last = Some(now);
        let mut reading = Reading {
            seconds: now.duration_since(self.started).as_secs_f64(),
            ..Reading::default()
        };
        self.cpu_and_memory(&mut reading, elapsed);
        self.disks(&mut reading, elapsed);
        self.gpu(&mut reading, now, elapsed.is_some());
        reading
    }

    /// CPU, memory and the process's disk.
    fn cpu_and_memory(&mut self, reading: &mut Reading, elapsed: Option<Duration>) {
        let Some(system) = &mut self.system else {
            return;
        };
        system.refresh_cpu_usage();
        system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let threads = system.cpus().len().max(1) as f32;
        if let Some(pid) = self.pid {
            let mut kind = ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage();
            // Linux's process GPU is read from `fdinfo` below instead.
            if cfg!(not(target_os = "linux")) {
                kind = kind.with_gpu_usage().with_gpu_memory();
            }
            system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
        }
        let process = self.pid.and_then(|pid| system.process(pid));
        if elapsed.is_some() {
            reading.cpu.system = Some(system.global_cpu_usage().clamp(0.0, 100.0));
            if let Some(process) = process {
                // sysinfo's is of one core: 250% is two and a half.
                let cores = process.cpu_usage() / 100.0;
                reading.engine_cores = Some(cores);
                reading.cpu.engine = Some((cores / threads * 100.0).clamp(0.0, 100.0));
            }
            // The computer's figure (`/proc/stat`'s ticks on Linux) and the
            // process's (its own exact time) are counted differently: a
            // GPU-bound player read 3% against the computer's 2%. The
            // computer is never less busy than one of its processes.
            if let (Some(system), Some(engine)) = (&mut reading.cpu.system, reading.cpu.engine) {
                *system = system.max(engine);
            }
        }
        let total = system.total_memory();
        reading.memory_total = (total > 0).then_some(total);
        reading.memory.system = (total > 0).then(|| system.used_memory());
        if let Some(process) = process {
            reading.memory.engine = Some(process.memory());
            if let Some(elapsed) = elapsed {
                let usage = process.disk_usage();
                reading.disk_read.engine = Some(per_second(usage.read_bytes, elapsed));
                reading.disk_write.engine = Some(per_second(usage.written_bytes, elapsed));
            }
            // Windows and macOS: the process's GPU from sysinfo (Linux's
            // is read from `fdinfo` below, busiest engine and VRAM only).
            if cfg!(not(target_os = "linux")) {
                reading.gpu.engine = process.gpu_usage().map(|busy| busy.clamp(0.0, 100.0));
                reading.video_memory.engine = process.gpu_memory().filter(|&bytes| bytes > 0);
            }
        }
    }

    /// The computer's disks: each device once, though it may be mounted
    /// at several places (Fedora's btrfs `/` and `/home`).
    fn disks(&mut self, reading: &mut Reading, elapsed: Option<Duration>) {
        let Some(disks) = &mut self.disks else {
            return;
        };
        disks.refresh_specifics(true, disk_kind());
        let Some(elapsed) = elapsed else {
            return;
        };
        let mut seen = Vec::new();
        let (mut read, mut written) = (0, 0);
        for disk in disks.iter() {
            if seen.contains(&disk.name()) {
                continue;
            }
            seen.push(disk.name());
            let usage = disk.usage();
            read += usage.read_bytes;
            written += usage.written_bytes;
        }
        if !seen.is_empty() {
            reading.disk_read.system = Some(per_second(read, elapsed));
            reading.disk_write.system = Some(per_second(written, elapsed));
        }
    }

    /// The GPU: the process's share and the card's.
    fn gpu(&mut self, reading: &mut Reading, now: Instant, timed: bool) {
        // The PCI address of the card the process uses most, where the
        // system says (Linux).
        let mut pdev = None;
        if cfg!(target_os = "linux") {
            let process = self.drm.read(now);
            if timed {
                reading.gpu.engine = process.busy;
            }
            reading.video_memory.engine = process.vram;
            pdev = process.pdev;
        }
        #[cfg(target_os = "macos")]
        if self.other.is_none() {
            reading.video_memory.engine = self.metal.allocated();
        }
        if let Some(gpus) = &mut self.gpus {
            gpus.refresh(true);
            let card = pick(gpus, pdev.as_deref());
            if let Some(gpu) = card {
                reading.gpu.system = gpu.usage().map(|busy| busy.clamp(0.0, 100.0));
                reading.video_memory_total = gpu.total_memory().filter(|&bytes| bytes > 0);
                // On Windows sysinfo's "used" is DXGI's figure for the
                // calling process, not the card's: it's the engine's, and
                // the card's isn't known without unsafe code.
                if cfg!(windows) {
                    reading.video_memory.engine = reading
                        .video_memory
                        .engine
                        .or(gpu.used_memory().filter(|&bytes| bytes > 0));
                } else {
                    reading.video_memory.system = gpu.used_memory();
                }
            }
        }
        reading.video_memory_total = reading.video_memory_total.or(self.card.memory);
    }
}

/// Only the disks' reads and writes, not their space or kind.
fn disk_kind() -> DiskRefreshKind {
    DiskRefreshKind::nothing().with_io_usage()
}

fn per_second(bytes: u64, elapsed: Duration) -> u64 {
    (bytes as f64 / elapsed.as_secs_f64().max(1e-3)) as u64
}

/// The card the editor draws with among `gpus`: the one at `pdev` (the
/// PCI address its DRM clients name, Linux), else on Windows the one the
/// process holds the most memory on, else the first that says how busy it
/// is.
fn pick<'a>(gpus: &'a Gpus, pdev: Option<&str>) -> Option<&'a sysinfo::Gpu> {
    if let Some(pdev) = pdev.and_then(|pdev| pdev.parse::<sysinfo::PCI>().ok())
        && let Some(gpu) = gpus.iter().find(|gpu| *gpu.pci() == pdev)
    {
        return Some(gpu);
    }
    if cfg!(windows)
        && let Some(gpu) = gpus
            .iter()
            .filter(|gpu| gpu.used_memory().is_some_and(|bytes| bytes > 0))
            .max_by_key(|gpu| gpu.used_memory())
    {
        return Some(gpu);
    }
    gpus.iter()
        .find(|gpu| gpu.usage().is_some())
        .or_else(|| gpus.iter().next())
}

#[cfg(test)]
mod tests;
