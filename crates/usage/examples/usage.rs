//! Prints what the Profiler's Usage tab would show, once a second:
//! `cargo run -p axcenity-usage --example usage -- [seconds] [pid]`, the
//! process being this one or, with a pid, a running editor's. To check the
//! readings on a computer against its own tools (Task Manager, `nvtop`,
//! Activity Monitor) without opening the Profiler.

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: u32 = args.next().and_then(|text| text.parse().ok()).unwrap_or(5);
    let card = axcenity_usage::Card::default();
    let mut sampler = match args.next().and_then(|text| text.parse().ok()) {
        Some(pid) => axcenity_usage::Sampler::of(pid, card),
        None => axcenity_usage::Sampler::new(card),
    };
    let mb = |bytes: Option<u64>| bytes.map_or("-".to_owned(), |b| format!("{} MB", b >> 20));
    let pct = |share: Option<f32>| share.map_or("-".to_owned(), |s| format!("{s:.0}%"));
    for _ in 0..=seconds {
        let r = sampler.sample();
        println!(
            "{:>5.1}s  CPU {} / {} ({} cores)  RAM {} / {} of {}  GPU {} / {}  VRAM {} / {} of {}  disk r {}/s w {}/s / r {}/s w {}/s",
            r.seconds,
            pct(r.cpu.engine),
            pct(r.cpu.system),
            r.engine_cores.map_or("-".to_owned(), |c| format!("{c:.1}")),
            mb(r.memory.engine),
            mb(r.memory.system),
            mb(r.memory_total),
            pct(r.gpu.engine),
            pct(r.gpu.system),
            mb(r.video_memory.engine),
            mb(r.video_memory.system),
            mb(r.video_memory_total),
            mb(r.disk_read.engine),
            mb(r.disk_write.engine),
            mb(r.disk_read.system),
            mb(r.disk_write.system),
        );
        std::thread::sleep(axcenity_usage::INTERVAL);
    }
}
