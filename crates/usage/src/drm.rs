//! The process's GPU on Linux, from the kernel's DRM client statistics
//! (<https://docs.kernel.org/gpu/drm-usage-stats.html>): every open
//! `/dev/dri` file has a `/proc/self/fdinfo/<fd>` that names its card
//! (`drm-pdev`), how long each of its engines has been busy
//! (`drm-engine-<name>`, in nanoseconds, or `drm-cycles-<name>` against
//! `drm-total-cycles-<name>` on Intel's xe) and the video memory it holds
//! (`drm-resident-vram`, or amdgpu's older `drm-memory-vram`). Several
//! files can share a client (`drm-client-id`): each client counts once.
//!
//! amdgpu, Intel (i915, xe), nouveau, Nova and the Arm and Qualcomm drivers
//! write these; NVIDIA's own driver doesn't, so there the process's GPU is
//! `None`. Plain file reads: no `unsafe`, and nothing on other systems.

use std::collections::HashMap;
use std::time::Instant;

/// The process's GPU, as one read found it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Process {
    /// Its busiest engine on its card, 0 to 100, since the read before.
    pub busy: Option<f32>,
    /// Video memory it holds on that card, in bytes.
    pub vram: Option<u64>,
    /// The card's PCI address, `0000:03:00.0`.
    pub pdev: Option<String>,
}

/// What the last read found, to time the engines against.
#[derive(Default)]
pub struct Clients {
    /// Another process's id, or `None` for this one.
    pid: Option<u32>,
    last: Option<(Instant, Totals)>,
}

/// Each engine's busy time on one card, summed over the process's
/// clients.
type Totals = HashMap<String, Engine>;

impl Clients {
    /// Another process's clients (one of the same user's).
    pub fn of(pid: Option<u32>) -> Self {
        Self { pid, last: None }
    }

    /// Reads the process's DRM files now.
    pub fn read(&mut self, now: Instant) -> Process {
        if !cfg!(target_os = "linux") {
            return Process::default();
        }
        let folder = match self.pid {
            Some(pid) => format!("/proc/{pid}"),
            None => "/proc/self".to_owned(),
        };
        let clients = clients_of(std::path::Path::new(&folder));
        let (process, totals) = summarize(&clients);
        let busy = self
            .last
            .as_ref()
            .and_then(|(then, before)| busy(before, &totals, (now - *then).as_nanos() as u64));
        self.last = Some((now, totals));
        Process { busy, ..process }
    }
}

/// One DRM client, from its `fdinfo`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Client {
    pub id: String,
    pub pdev: Option<String>,
    pub engines: Vec<(String, Engine)>,
    pub vram: Option<u64>,
}

/// How busy an engine has been since the client started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Engine {
    /// Busy nanoseconds (`drm-engine-<name>`), out of `capacity` engines of
    /// the kind working at once (`drm-engine-capacity-<name>`, 1 unless
    /// given).
    pub ns: Option<u64>,
    pub capacity: u32,
    /// Busy cycles and every cycle the engine ran, where the driver counts
    /// those instead (`drm-cycles-`, `drm-total-cycles-`).
    pub cycles: Option<(u64, u64)>,
}

/// The fdinfo text of one DRM file, or `None` for any other file.
pub fn parse(text: &str) -> Option<Client> {
    let mut client = Client::default();
    let mut id = None;
    let mut resident: Option<u64> = None;
    let mut legacy: Option<u64> = None;
    let mut capacities = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let Some(key) = key.trim().strip_prefix("drm-") else {
            continue;
        };
        if key == "client-id" {
            id = Some(value.to_owned());
        } else if key == "pdev" {
            client.pdev = Some(value.to_owned());
        } else if let Some(name) = key.strip_prefix("engine-capacity-") {
            if let Ok(count) = value.parse::<u32>() {
                capacities.push((name.to_owned(), count));
            }
        } else if let Some(name) = key.strip_prefix("engine-") {
            if let Some(ns) = value.strip_suffix("ns").and_then(|n| n.trim().parse().ok()) {
                engine(&mut client, name).ns = Some(ns);
            }
        } else if let Some(name) = key.strip_prefix("total-cycles-") {
            if let Ok(total) = value.parse::<u64>() {
                let entry = engine(&mut client, name);
                entry.cycles = Some((entry.cycles.map_or(0, |c| c.0), total));
            }
        } else if let Some(name) = key.strip_prefix("cycles-") {
            if let Ok(busy) = value.parse::<u64>() {
                let entry = engine(&mut client, name);
                entry.cycles = Some((busy, entry.cycles.map_or(0, |c| c.1)));
            }
        } else if key.starts_with("resident-vram") {
            // `vram` (amdgpu) or `vram0`, `vram1` (xe's memory regions).
            if let Some(bytes) = bytes(value) {
                *resident.get_or_insert(0) += bytes;
            }
        } else if key == "memory-vram" {
            legacy = bytes(value);
        }
    }
    client.id = id?;
    for (name, count) in capacities {
        engine(&mut client, &name).capacity = count.max(1);
    }
    client.vram = resident.or(legacy);
    Some(client)
}

/// `client`'s engine `name`, added if it's new.
fn engine<'a>(client: &'a mut Client, name: &str) -> &'a mut Engine {
    let index = match client.engines.iter().position(|(other, _)| other == name) {
        Some(index) => index,
        None => {
            client.engines.push((
                name.to_owned(),
                Engine {
                    capacity: 1,
                    ..Engine::default()
                },
            ));
            client.engines.len() - 1
        }
    };
    &mut client.engines[index].1
}

/// `1234 KiB`, `12 MiB`, `3 GiB` or plain bytes.
fn bytes(value: &str) -> Option<u64> {
    let mut parts = value.split_whitespace();
    let count: u64 = parts.next()?.parse().ok()?;
    let scale = match parts.next() {
        None => 1,
        Some("KiB") => 1 << 10,
        Some("MiB") => 1 << 20,
        Some("GiB") => 1 << 30,
        Some(_) => return None,
    };
    Some(count.saturating_mul(scale))
}

/// The process's video memory and card from its clients, and each
/// engine's busy time on that card (the one holding the most memory: the
/// Vulkan driver opens every card, but draws on one).
pub fn summarize(clients: &[Client]) -> (Process, Totals) {
    let mut cards: Vec<(Option<&str>, u64)> = Vec::new();
    for client in clients {
        let pdev = client.pdev.as_deref();
        match cards.iter_mut().find(|(other, _)| *other == pdev) {
            Some((_, vram)) => *vram += client.vram.unwrap_or(0),
            None => cards.push((pdev, client.vram.unwrap_or(0))),
        }
    }
    let Some(&(pdev, vram)) = cards.iter().max_by_key(|(_, vram)| *vram) else {
        return (Process::default(), Totals::new());
    };
    let mut totals = Totals::new();
    for client in clients.iter().filter(|c| c.pdev.as_deref() == pdev) {
        for (name, engine) in &client.engines {
            let total = totals.entry(name.clone()).or_insert(Engine {
                capacity: engine.capacity,
                ..Engine::default()
            });
            if let Some(ns) = engine.ns {
                total.ns = Some(total.ns.unwrap_or(0) + ns);
            }
            if let Some((busy, all)) = engine.cycles {
                let (sum_busy, sum_all) = total.cycles.unwrap_or((0, 0));
                // Every client of a card sees the same total cycles.
                total.cycles = Some((sum_busy + busy, sum_all.max(all)));
            }
        }
    }
    let has_vram = clients
        .iter()
        .any(|c| c.pdev.as_deref() == pdev && c.vram.is_some());
    let process = Process {
        busy: None,
        vram: has_vram.then_some(vram),
        pdev: pdev.map(str::to_owned),
    };
    (process, totals)
}

/// The busiest engine between two reads `wall_ns` apart, 0 to 100, like
/// Task Manager's GPU column (the busiest of 3D, copy, video...).
pub fn busy(before: &Totals, now: &Totals, wall_ns: u64) -> Option<f32> {
    if wall_ns == 0 {
        return None;
    }
    now.iter()
        .filter_map(|(name, engine)| {
            let old = before.get(name);
            if let Some((busy, all)) = engine.cycles {
                let (old_busy, old_all) = old.and_then(|o| o.cycles).unwrap_or((0, 0));
                let all = all.saturating_sub(old_all);
                return (all > 0)
                    .then(|| busy.saturating_sub(old_busy) as f64 / all as f64 * 100.0);
            }
            let ns = engine
                .ns?
                .saturating_sub(old.and_then(|o| o.ns).unwrap_or(0));
            Some(ns as f64 / wall_ns as f64 / f64::from(engine.capacity.max(1)) * 100.0)
        })
        .fold(None, |most: Option<f64>, share| {
            Some(most.map_or(share, |most| most.max(share)))
        })
        .map(|share| share.clamp(0.0, 100.0) as f32)
}

/// The DRM clients of the process whose `/proc` folder is `process`,
/// each once.
pub fn clients_of(process: &std::path::Path) -> Vec<Client> {
    let mut clients: Vec<Client> = Vec::new();
    let Ok(fds) = std::fs::read_dir(process.join("fd")) else {
        return clients;
    };
    for fd in fds.flatten() {
        let is_drm =
            std::fs::read_link(fd.path()).is_ok_and(|target| target.starts_with("/dev/dri/"));
        if !is_drm {
            continue;
        }
        let info = process.join("fdinfo").join(fd.file_name());
        let Some(client) = std::fs::read_to_string(info)
            .ok()
            .and_then(|text| parse(&text))
        else {
            continue;
        };
        if !clients
            .iter()
            .any(|other| other.id == client.id && other.pdev == client.pdev)
        {
            clients.push(client);
        }
    }
    clients
}
