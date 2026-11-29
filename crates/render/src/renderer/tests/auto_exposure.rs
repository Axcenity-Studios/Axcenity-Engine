//! Automatic exposure (`renderer/auto_exposure.rs`): the exposure brings
//! the scene's brightness to the key, within the world's limits, plus its
//! compensation; it eases from one exposure to the next, says when it is
//! done, and leaves the manual exposure alone while it's off.

use super::*;
use crate::AutoExposure;

/// What a scene metered at this brightness (log2) is brought to.
const KEY_LOG2: f32 = -1.35;

/// A block glowing `light` (linear, grey) filling the view, nothing else lit.
fn glowing(light: f32, auto: Option<AutoExposure>, manual: f32) -> DrawList {
    let mut block = big_block();
    block.material = Material {
        base_color: [0.0; 3],
        emissive: [srgb_of(light); 3],
        ..Material::default()
    };
    let mut list = list_of(vec![block]);
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.0;
    list.post = PostProcessing {
        exposure: manual,
        auto_exposure: auto,
        bloom_enabled: false,
        ..PostProcessing::default()
    };
    list
}

/// The sRGB value whose linear light is `light`.
fn srgb_of(light: f32) -> f32 {
    if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// Draws `list` for `frames` frames a sixtieth of a second apart from
/// `time`, waiting for the GPU after each so its metering comes back:
/// each frame's exposure and whether it was still adapting.
fn run(
    renderer: &mut TextureRenderer,
    device: &wgpu::Device,
    list: &mut DrawList,
    time: &mut f32,
    frames: usize,
) -> Vec<(f32, bool)> {
    (0..frames)
        .map(|_| {
            list.time = *time;
            *time += 1.0 / 60.0;
            renderer.render(list).unwrap();
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            let stats = renderer.stats();
            (stats.exposure, stats.exposure_adapting)
        })
        .collect()
}

fn wide() -> AutoExposure {
    AutoExposure {
        min_stops: -6.0,
        max_stops: 6.0,
        ..AutoExposure::default()
    }
}

#[test]
fn a_dim_scene_is_brightened_and_a_bright_one_darkened_to_the_key() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    for light in [0.03, 0.4, 3.0] {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        let mut list = glowing(light, Some(wide()), 1.0);
        let frames = run(&mut renderer, &device, &mut list, &mut 0.0, 12);
        let (exposure, adapting) = *frames.last().unwrap();
        // The metered brightness times the exposure is the key, to within
        // the histogram's bins (a third of a stop each).
        let stops = (light * exposure).log2() - KEY_LOG2;
        assert!(
            stops.abs() < 0.25,
            "light {light}: exposure {exposure}, {stops} stops off the key"
        );
        assert!(
            !adapting,
            "light {light}: still adapting after the first metering"
        );
    }
}

#[test]
fn the_limits_hold_and_compensation_adds_stops() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let settle = |light: f32, auto: AutoExposure| {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        let mut list = glowing(light, Some(auto), 1.0);
        run(&mut renderer, &device, &mut list, &mut 0.0, 12)
            .last()
            .unwrap()
            .0
    };
    let limits = AutoExposure::default();
    // Far darker and far brighter than the key: held at 2 stops each way.
    assert!((settle(0.001, limits) - 4.0).abs() < 1e-3);
    assert!((settle(50.0, limits) - 0.25).abs() < 1e-3);
    // Never brightening, never darkening.
    let none = AutoExposure {
        min_stops: 0.0,
        max_stops: 0.0,
        ..limits
    };
    assert!((settle(0.001, none) - 1.0).abs() < 1e-3);
    assert!((settle(50.0, none) - 1.0).abs() < 1e-3);
    // A stop of compensation doubles the exposure, a stop less halves it.
    let plain = settle(0.4, wide());
    let brighter = settle(
        0.4,
        AutoExposure {
            compensation: 1.0,
            ..wide()
        },
    );
    let darker = settle(
        0.4,
        AutoExposure {
            compensation: -1.0,
            ..wide()
        },
    );
    assert!(
        (brighter / plain - 2.0).abs() < 0.01,
        "{plain} then {brighter}"
    );
    assert!((darker / plain - 0.5).abs() < 0.01, "{plain} then {darker}");
}

#[test]
fn a_change_of_light_is_eased_into_and_ends_settled() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let auto = wide();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let mut time = 0.0;
    let mut list = glowing(0.05, Some(auto), 1.0);
    let before = run(&mut renderer, &device, &mut list, &mut time, 12)
        .last()
        .unwrap()
        .0;
    // Eight times brighter: the exposure should end three stops lower.
    let mut list = glowing(0.4, Some(auto), 1.0);
    let frames = run(&mut renderer, &device, &mut list, &mut time, 600);
    let stops: Vec<f32> = frames.iter().map(|(exposure, _)| exposure.log2()).collect();
    let gap = before.log2() - stops.last().unwrap();
    assert!(
        (gap - 3.0).abs() < 0.3,
        "{gap} stops from one scene to the other"
    );
    // Never a jump: no frame moves more than its share of the gap at this
    // speed, and none moves back the other way.
    let most = (1.0 - (-auto.speed / 60.0).exp()) * gap + 0.01;
    let mut last = before.log2();
    for (frame, &now) in stops.iter().enumerate() {
        assert!(
            last - now <= most,
            "frame {frame}: {} stops at once",
            last - now
        );
        assert!(now <= last + 1e-4, "frame {frame}: turned back");
        last = now;
    }
    // Half a second in it is still on its way, and says so; by the end it
    // is there and says it's done.
    assert!(frames[30].1, "not adapting half a second after the change");
    assert!(stops[30] > *stops.last().unwrap() + 0.3);
    assert!(
        !frames.last().unwrap().1,
        "still adapting after ten seconds"
    );
}

#[test]
fn off_it_leaves_the_manual_exposure_and_on_it_replaces_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let mut time = 0.0;
    let mut list = glowing(0.05, None, 2.5);
    for (exposure, adapting) in run(&mut renderer, &device, &mut list, &mut time, 6) {
        assert_eq!(exposure, 2.5);
        assert!(!adapting);
    }
    // On, `Exposure` no longer counts: the same scene at two manual
    // exposures settles to the same automatic one.
    let mut low = glowing(0.05, Some(wide()), 0.5);
    let a = run(&mut renderer, &device, &mut low, &mut time, 12)
        .last()
        .unwrap()
        .0;
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let mut high = glowing(0.05, Some(wide()), 4.0);
    let b = run(&mut renderer, &device, &mut high, &mut time, 12)
        .last()
        .unwrap()
        .0;
    assert!((a - b).abs() < 1e-3, "{a} and {b}");
    assert!(a > 2.5, "{a}");
}
