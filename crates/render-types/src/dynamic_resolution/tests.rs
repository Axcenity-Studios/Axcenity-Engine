use super::*;

/// A GPU whose frame is `fixed` ms plus `per_scale2` ms for each square of
/// the scale (pixels grow with it), with a little noise, and a CPU that
/// takes `cpu` ms. Runs `frames` frames, a GPU reading each frame, and
/// returns each frame's scale.
fn run(
    steer: &mut ResolutionSteer,
    settings: &DynamicResolution,
    (fixed, per_scale2, cpu): (f32, f32, Option<f32>),
    frames: usize,
) -> Vec<f32> {
    let mut noise = 0x2545_f491_u32;
    let mut scales = Vec::new();
    let mut readings = 0;
    for _ in 0..frames {
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        let wobble = 1.0 + ((noise % 1000) as f32 / 1000.0 - 0.5) * 0.06;
        let scale = steer.scale();
        let gpu = (fixed + per_scale2 * scale * scale) * wobble;
        readings += 1;
        let next = steer.frame(
            settings,
            FrameReading {
                gpu_ms: Some(gpu),
                gpu_readings: readings,
                cpu_ms: cpu,
            },
        );
        scales.push(next);
    }
    scales
}

fn on_a_step(scale: f32) -> bool {
    ((scale / SCALE_STEP) - (scale / SCALE_STEP).round()).abs() < 1e-4
}

#[test]
fn a_gpu_over_its_target_comes_down_and_settles_within_it() {
    let settings = DynamicResolution::default();
    let mut steer = ResolutionSteer::new(&settings);
    // 26 ms at full scale against a 16.7 ms frame.
    let scales = run(&mut steer, &settings, (2.0, 24.0, Some(5.0)), 600);
    let settled = *scales.last().unwrap();
    let gpu = 2.0 + 24.0 * settled * settled;
    assert!(
        gpu <= settings.target_ms() * LOWER_ABOVE * 1.04,
        "settled at {settled}: {gpu} ms"
    );
    assert!(settled < 1.0 && settled >= settings.min_scale);
    // Settled: the last 300 frames don't move.
    assert!(
        scales[300..].iter().all(|&scale| scale == settled),
        "{scales:?}"
    );
    assert!(scales.iter().all(|&scale| on_a_step(scale)));
}

#[test]
fn a_cpu_bound_frame_keeps_its_scale() {
    let settings = DynamicResolution::default();
    let mut steer = ResolutionSteer::new(&settings);
    // The GPU is over the target, but the CPU takes longer still.
    let scales = run(&mut steer, &settings, (2.0, 18.0, Some(30.0)), 200);
    assert!(scales.iter().all(|&scale| scale == 1.0));
    assert_eq!(steer.steering(), Steering::CpuBound);
}

#[test]
fn room_to_spare_raises_it_again_to_the_highest() {
    let settings = DynamicResolution {
        max_scale: 1.25,
        ..DynamicResolution::default()
    };
    let mut steer = ResolutionSteer::new(&settings);
    let heavy = run(&mut steer, &settings, (2.0, 30.0, None), 300);
    assert!(*heavy.last().unwrap() < 0.9);
    // The scene gets lighter.
    let light = run(&mut steer, &settings, (1.0, 4.0, None), 600);
    assert_eq!(*light.last().unwrap(), 1.25);
    assert!(light.iter().all(|&scale| scale <= 1.25));
}

#[test]
fn it_never_leaves_the_range_and_stops_at_the_lowest() {
    let settings = DynamicResolution {
        min_scale: 0.7,
        ..DynamicResolution::default()
    };
    let mut steer = ResolutionSteer::new(&settings);
    // Too heavy even at the lowest.
    let scales = run(&mut steer, &settings, (20.0, 40.0, None), 400);
    assert_eq!(*scales.last().unwrap(), 0.7);
    assert!(scales.iter().all(|&scale| (0.7..=1.0).contains(&scale)));
    assert_eq!(steer.steering(), Steering::Holding);
}

#[test]
fn without_gpu_times_it_stays_where_it_started() {
    let settings = DynamicResolution::default();
    let mut steer = ResolutionSteer::new(&settings);
    for _ in 0..100 {
        steer.frame(
            &settings,
            FrameReading {
                gpu_ms: None,
                gpu_readings: 0,
                cpu_ms: Some(40.0),
            },
        );
    }
    assert_eq!(steer.scale(), 1.0);
    assert_eq!(steer.steering(), Steering::Measuring);
}

#[test]
fn a_reading_counts_once() {
    let settings = DynamicResolution::default();
    let mut steer = ResolutionSteer::new(&settings);
    // The same slow reading, frame after frame: one reading, no window.
    for _ in 0..100 {
        steer.frame(
            &settings,
            FrameReading {
                gpu_ms: Some(40.0),
                gpu_readings: 1,
                cpu_ms: None,
            },
        );
    }
    assert_eq!(steer.scale(), 1.0);
}

#[test]
fn a_new_setting_counts_at_once() {
    let settings = DynamicResolution::default();
    let mut steer = ResolutionSteer::new(&settings);
    let lower = DynamicResolution {
        max_scale: 0.8,
        ..settings
    };
    steer.frame(&lower, FrameReading::default());
    assert_eq!(steer.scale(), 0.8);
}

#[test]
fn the_average_is_of_the_frames_drawn() {
    let settings = DynamicResolution::default();
    let mut steer = ResolutionSteer::new(&settings);
    let scales = run(&mut steer, &settings, (2.0, 24.0, None), 120);
    // Each frame's scale is the one it was drawn at, before the reading.
    let drawn: Vec<f32> = std::iter::once(1.0)
        .chain(scales.iter().copied())
        .take(120)
        .collect();
    let mean = drawn.iter().sum::<f32>() / drawn.len() as f32;
    assert!((steer.average_scale() - mean).abs() < 1e-3);
}

#[test]
fn settings_are_kept_within_their_ranges() {
    let odd = DynamicResolution {
        target_fps: f32::NAN,
        min_scale: 1.9,
        max_scale: 0.666,
    }
    .checked();
    assert_eq!(odd.target_fps, 60.0);
    assert!((odd.max_scale - 0.65).abs() < 1e-6);
    assert_eq!(odd.min_scale, odd.max_scale);
    let fast = DynamicResolution {
        target_fps: 10_000.0,
        ..DynamicResolution::default()
    }
    .checked();
    assert_eq!(fast.target_fps, 360.0);
    // Within the render scale's own range.
    let wide = DynamicResolution {
        min_scale: 0.1,
        max_scale: 9.0,
        ..DynamicResolution::default()
    }
    .checked();
    assert_eq!((wide.min_scale, wide.max_scale), (0.5, 2.0));
}
