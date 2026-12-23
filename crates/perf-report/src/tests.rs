use super::*;

fn context(name: &str) -> Context {
    Context {
        name: name.to_owned(),
        recorded: format!("2026-11-29T00:00:{name}Z"),
        source: Source {
            host: "editor Play".into(),
            project: "Bench".into(),
            scene: "Main".into(),
            engine: "test".into(),
            commit: "0123456789abcdef".into(),
            build: "release".into(),
        },
        machine: Machine {
            os: "linux".into(),
            cpu: Some("Test CPU".into()),
            cpu_threads: 8,
            ..Machine::default()
        },
        resolution: Some(Resolution {
            width: 1920,
            height: 1080,
            render_scale: 1.0,
            scaling: Scaling::Native,
        }),
        ..Context::default()
    }
}

/// `count` frames `ms` long, the first `slow` of them `slow_ms`.
fn measured(count: usize, ms: u64, slow: usize, slow_ms: u64) -> Measured {
    Measured {
        intervals: (0..count)
            .map(|i| Duration::from_millis(if i < slow { slow_ms } else { ms }))
            .collect(),
        cpu_ms: 5.0,
        steps: vec![
            Timing {
                name: "physics".into(),
                mean_ms: 2.0,
            },
            Timing {
                name: "scripts".into(),
                mean_ms: 1.0,
            },
        ],
        gpu_ms: Some(3.0),
        passes: vec![Timing {
            name: "Scene".into(),
            mean_ms: 1.0,
        }],
        counts: vec![Count {
            name: "Draw calls".into(),
            median: 100,
        }],
        memory_peak_bytes: Some(100_000_000),
        ..Measured::default()
    }
}

fn report(name: &str, count: usize, ms: u64) -> Report {
    Report::new(context(name), measured(count, ms, 0, 0)).unwrap()
}

#[test]
fn a_report_has_the_same_frame_rate_numbers_as_bench() {
    let measured = measured(1000, 10, 10, 40);
    let pacing = FramePacing::of(&measured.intervals).unwrap();
    let report = Report::new(context("01"), measured).unwrap();
    assert!((report.pacing.average_fps - pacing.average_fps).abs() < 1e-9);
    assert!((report.pacing.low_1pct_fps - 25.0).abs() < 1e-6);
    assert!((report.pacing.median_fps - 100.0).abs() < 1e-6);
    assert_eq!(report.pacing.max_ms, 40.0);
    assert_eq!(report.frames, 1000);
    assert!((report.seconds - 10.3).abs() < 1e-9);
    assert_eq!(report.bound, Bound::of(10.0, 5.0, Some(3.0)).label());
}

#[test]
fn no_frames_make_no_report() {
    assert!(Report::new(context("01"), Measured::default()).is_none());
}

#[test]
fn regressions_follow_the_initiatives_thresholds() {
    let before = report("01", 600, 10);
    // 2% slower: about the same; 4% slower: a median regression.
    let mut slightly = before.clone();
    slightly.pacing.median_fps *= 0.98;
    let mut slower = before.clone();
    slower.pacing.median_fps *= 0.96;
    slower.pacing.low_1pct_fps *= 0.97;
    slower.memory_peak_bytes = before.memory_peak_bytes.map(|bytes| bytes * 106 / 100);
    slower.steps[0].mean_ms *= 1.2;
    slower.steps[1].mean_ms *= 0.5;
    let verdict = |after: &Report, name: &str| {
        after
            .compare(&before)
            .into_iter()
            .find(|change| change.name == name)
            .unwrap()
            .verdict
    };
    assert_eq!(verdict(&slightly, "Frame rate, median"), Verdict::Same);
    assert_eq!(verdict(&slower, "Frame rate, median"), Verdict::Regression);
    assert_eq!(verdict(&slower, "1% low"), Verdict::Same);
    assert_eq!(verdict(&slower, "Memory"), Verdict::Regression);
    // Readings with no threshold are only worse or better.
    assert_eq!(verdict(&slower, "CPU, physics"), Verdict::Worse);
    assert_eq!(verdict(&slower, "CPU, scripts"), Verdict::Better);
    assert_eq!(slower.regressions(&before).len(), 2);
    assert!(slightly.regressions(&before).is_empty());
    let markdown = slower.markdown(Some(&before));
    assert!(markdown.contains("| Frame rate, median |"), "{markdown}");
    assert!(markdown.contains("regression"), "{markdown}");
    assert!(markdown.contains("-4.0%"), "{markdown}");
    assert!(!markdown.contains("Not measured alike"), "{markdown}");
    let csv = slower.compare_csv(&before);
    assert!(csv.starts_with("reading,before,after,unit,change_percent,verdict\n"));
    assert!(csv.contains("\"Frame rate, median\",100,96,fps,"), "{csv}");
    assert!(csv.contains(",-4.00,regression\n"), "{csv}");
}

#[test]
fn reports_measured_differently_say_how() {
    let before = report("01", 100, 10);
    let mut after = report("02", 100, 10);
    assert!(after.differences(&before).is_empty());
    after.resolution = Some(Resolution {
        width: 1920,
        height: 1080,
        render_scale: 0.75,
        scaling: Scaling::Dynamic,
    });
    after.graphics = Some(serde_json::json!({"shadows": "high"}));
    after.gpu = Some(Gpu {
        name: "Other card".into(),
        backend: "Vulkan".into(),
        ..Gpu::default()
    });
    let differences = after.differences(&before);
    assert_eq!(differences.len(), 4, "{differences:?}");
    assert!(
        differences
            .iter()
            .any(|line| line.starts_with("Scaling: native at 100% → dynamic resolution at 75%"))
    );
    assert!(after.markdown(Some(&before)).contains("Not measured alike"));
}

#[test]
fn a_report_reads_as_markdown_and_csv() {
    let mut report = report("01", 100, 10);
    report.graphics = Some(serde_json::json!({"anti_aliasing": "msaa4"}));
    report.notes.push("first frame: 120.0 ms".into());
    let markdown = report.markdown(None);
    for wanted in [
        "- Measured by: editor Play, Bench (Main)",
        "- Engine: test (release build, commit 012345678)",
        "- Drawn at 1920 × 1080, native (100% render scale)",
        "- CPU: Test CPU, 8 threads",
        "- first frame: 120.0 ms",
        "| CPU, physics | 2.00 ms |",
        "| Draw calls (median) | 100 |",
        "\"anti_aliasing\": \"msaa4\"",
    ] {
        assert!(markdown.contains(wanted), "{wanted} in {markdown}");
    }
    let csv = report.csv();
    assert!(
        csv.starts_with("reading,value,unit\n\"Frame rate, average\",100,fps\n"),
        "{csv}"
    );
    assert_eq!(csv_field("a, b"), "\"a, b\"");
    assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(csv_field("plain"), "plain");
    assert_eq!(csv_field("a,\"b\""), "\"a,\"\"b\"\"\"");
}

#[test]
fn reports_are_saved_and_read_back_oldest_first() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-perf-report-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    let mut second = report("02", 10, 10);
    let mut first = report("01", 10, 20);
    second.save(&folder).unwrap();
    first.save(&folder).unwrap();
    for file in ["01.json", "01.csv", "01.md"] {
        assert!(folder.join(file).exists(), "{file}");
    }
    fs::write(folder.join("notes.json"), "{\"not\": \"a report\"}").unwrap();
    let mut newer = first.clone();
    newer.name = "future".to_owned();
    newer.format = REPORT_FORMAT + 1;
    newer.save(&folder).unwrap();
    assert!(Report::load(&folder.join("future.json")).is_err());
    assert_eq!(Report::load_all(&folder), vec![first.clone(), second]);
    // The same name again is numbered rather than written over.
    let mut again = first.clone();
    again.save(&folder).unwrap();
    assert_eq!(again.name, "01 (2)");
    assert_eq!(Report::load_all(&folder).len(), 3);
    // Nothing half-written is left.
    assert!(fs::read_dir(&folder).unwrap().all(|entry| {
        !entry
            .unwrap()
            .path()
            .to_string_lossy()
            .ends_with(".partial")
    }));
    assert!(Report::load_all(&folder.join("missing")).is_empty());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn counts_read_with_thousands_separators() {
    assert_eq!(thousands(1_234_567.0), "1,234,567");
    assert_eq!(thousands(999.0), "999");
}
