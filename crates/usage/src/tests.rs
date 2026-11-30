use std::time::Duration;

use super::*;

/// An amdgpu client's `fdinfo`, from a Radeon on Linux 6.x.
const AMDGPU: &str = "pos:\t0\nflags:\t02100002\nmnt_id:\t26\nino:\t1047\n\
drm-driver:\tamdgpu\ndrm-client-id:\t312\ndrm-pdev:\t0000:03:00.0\n\
pasid:\t32771\ndrm-total-cpu:\t0\ndrm-shared-cpu:\t0\ndrm-total-gtt:\t42760 KiB\n\
drm-total-vram:\t2541064 KiB\ndrm-resident-vram:\t2516480 KiB\n\
drm-memory-vram:\t2541064 KiB\ndrm-memory-gtt:\t42760 KiB\n\
drm-engine-gfx:\t1234567890 ns\ndrm-engine-compute:\t0 ns\ndrm-engine-dma:\t5000000 ns\n";

/// Intel xe counts cycles, and memory per region.
const XE: &str = "drm-driver:\txe\ndrm-client-id:\t7\ndrm-pdev:\t0000:00:02.0\n\
drm-resident-vram0:\t1024 KiB\ndrm-cycles-rcs:\t600\ndrm-total-cycles-rcs:\t1000\n\
drm-cycles-bcs:\t10\ndrm-total-cycles-bcs:\t1000\ndrm-engine-capacity-vcs:\t2\n";

#[test]
fn an_amdgpu_client_reads_its_card_engines_and_resident_vram() {
    let client = drm::parse(AMDGPU).expect("a DRM client");
    assert_eq!(client.id, "312");
    assert_eq!(client.pdev.as_deref(), Some("0000:03:00.0"));
    // Resident, not the allocated total or the older `memory-vram`.
    assert_eq!(client.vram, Some(2_516_480 * 1024));
    let gfx = client
        .engines
        .iter()
        .find(|(name, _)| name == "gfx")
        .unwrap()
        .1;
    assert_eq!(gfx.ns, Some(1_234_567_890));
    assert_eq!(gfx.capacity, 1);
}

#[test]
fn older_amdgpu_kernels_report_memory_vram() {
    let text = "drm-client-id: 4\ndrm-pdev: 0000:0a:00.0\ndrm-memory-vram: 2048 KiB\n";
    assert_eq!(drm::parse(text).unwrap().vram, Some(2 << 20));
}

#[test]
fn a_file_that_isnt_a_drm_client_is_skipped() {
    assert_eq!(drm::parse("pos:\t0\nflags:\t02\nmnt_id:\t5\n"), None);
}

#[test]
fn xe_engines_are_busy_cycles_out_of_all_cycles() {
    let client = drm::parse(XE).unwrap();
    assert_eq!(client.vram, Some(1 << 20));
    let rcs = client
        .engines
        .iter()
        .find(|(name, _)| name == "rcs")
        .unwrap()
        .1;
    assert_eq!(rcs.cycles, Some((600, 1000)));
    let vcs = client
        .engines
        .iter()
        .find(|(name, _)| name == "vcs")
        .unwrap()
        .1;
    assert_eq!(vcs.capacity, 2);
    let (_, before) = drm::summarize(&[]);
    let (_, now) = drm::summarize(&[client]);
    // The busiest engine: 600 of 1000 cycles.
    assert_eq!(drm::busy(&before, &now, 1), Some(60.0));
}

#[test]
fn the_process_gpu_is_its_busiest_engine_on_the_card_holding_its_memory() {
    let client = |id: &str, pdev: &str, vram: u64, gfx_ms: u64, dma_ms: u64| drm::Client {
        id: id.into(),
        pdev: Some(pdev.into()),
        vram: Some(vram),
        engines: vec![
            (
                "gfx".into(),
                drm::Engine {
                    ns: Some(gfx_ms * 1_000_000),
                    capacity: 1,
                    cycles: None,
                },
            ),
            (
                "dma".into(),
                drm::Engine {
                    ns: Some(dma_ms * 1_000_000),
                    capacity: 1,
                    cycles: None,
                },
            ),
        ],
    };
    // Vulkan opens the integrated card too, but draws on the big one.
    let before = [
        client("1", "0000:03:00.0", 900, 100, 10),
        client("2", "0000:03:00.0", 100, 0, 0),
        client("3", "0000:00:02.0", 5, 0, 0),
    ];
    let after = [
        client("1", "0000:03:00.0", 900, 500, 60),
        client("2", "0000:03:00.0", 100, 200, 0),
        client("3", "0000:00:02.0", 5, 900, 0),
    ];
    let (process, then) = drm::summarize(&before);
    assert_eq!(process.pdev.as_deref(), Some("0000:03:00.0"));
    assert_eq!(process.vram, Some(1000));
    let (_, now) = drm::summarize(&after);
    // gfx: 400 + 200 ms busy in one second; dma 50 ms. The other card's
    // 900 ms isn't the editor's.
    let busy = drm::busy(&then, &now, 1_000_000_000).unwrap();
    assert!((busy - 60.0).abs() < 1e-3, "{busy}");
}

#[test]
fn a_reading_has_the_cpu_and_memory_and_rates_from_the_second_on() {
    let mut sampler = Sampler::new(Card {
        memory: Some(16 << 30),
        ..Card::default()
    });
    let first = sampler.sample();
    // Rates need two readings.
    assert_eq!(first.cpu.engine, None);
    assert_eq!(first.disk_read.engine, None);
    assert!(first.memory.engine.is_some_and(|bytes| bytes > 0));
    assert!(first.memory_total.is_some_and(|total| total > 0));
    // The renderer's figure stands in where the system has none.
    assert!(first.video_memory_total.is_some());
    std::thread::sleep(Duration::from_millis(250));
    let second = sampler.sample();
    let cpu = second.cpu.engine.expect("the process's CPU");
    assert!((0.0..=100.0).contains(&cpu));
    assert!(second.engine_cores.is_some());
    assert!(
        second
            .cpu
            .system
            .is_some_and(|cpu| (0.0..=100.0).contains(&cpu))
    );
    assert!(second.disk_read.engine.is_some());
    assert!(second.seconds > first.seconds);
    sampler.restart();
    assert_eq!(sampler.sample().cpu.engine, None);
}

#[test]
fn a_monitor_reads_only_while_watched_and_keeps_two_minutes() {
    let mut monitor = Monitor::default();
    assert!(!monitor.is_reading());
    assert!(monitor.readings().is_empty());
    monitor.watch();
    assert!(monitor.is_reading());
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while monitor.readings().is_empty() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!monitor.readings().is_empty(), "no reading within 10 s");
    let fixed = Monitor::with_readings((0..HISTORY + 5).map(|second| Reading {
        seconds: second as f64,
        ..Reading::default()
    }));
    // A test's readings are shown as given; it never reads.
    assert_eq!(fixed.readings().len(), HISTORY + 5);
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_folders_drm_files_are_read_once_per_client() {
    let folder = std::env::temp_dir().join(format!("axcenity-usage-proc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("fd")).unwrap();
    std::fs::create_dir_all(folder.join("fdinfo")).unwrap();
    // Two files of one client (a dup), one of the integrated card, and a
    // file that isn't a card at all.
    for (fd, target, info) in [
        ("3", "/dev/dri/renderD129", AMDGPU),
        ("4", "/dev/dri/renderD129", AMDGPU),
        ("5", "/dev/dri/renderD128", XE),
        ("6", "/tmp/not-a-card", AMDGPU),
    ] {
        std::os::unix::fs::symlink(target, folder.join("fd").join(fd)).unwrap();
        std::fs::write(folder.join("fdinfo").join(fd), info).unwrap();
    }
    let clients = drm::clients_of(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(clients.len(), 2, "{clients:?}");
    let (process, _) = drm::summarize(&clients);
    assert_eq!(process.pdev.as_deref(), Some("0000:03:00.0"));
    assert_eq!(process.vram, Some(2_516_480 * 1024));
}

#[test]
fn the_computer_is_never_less_busy_than_the_editor() {
    let mut sampler = Sampler::new(Card::default());
    sampler.sample();
    // Keep this thread busy so the process has CPU time to count.
    let until = std::time::Instant::now() + Duration::from_millis(300);
    let mut spin = 0u64;
    while std::time::Instant::now() < until {
        spin = spin.wrapping_add(1);
    }
    std::hint::black_box(spin);
    let reading = sampler.sample();
    let (engine, system) = (reading.cpu.engine.unwrap(), reading.cpu.system.unwrap());
    assert!(
        system >= engine,
        "computer {system}% under the editor's {engine}%"
    );
}
