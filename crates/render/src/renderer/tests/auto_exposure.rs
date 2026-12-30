//! Automatic exposure (`renderer/auto_exposure.rs`): the exposure brings
//! the scene's brightness to the key, within the world's limits, plus its
//! compensation; it eases from one exposure to the next, says when it is
//! done, and leaves the manual exposure alone while it's off.

use super::*;
use crate::{AutoExposure, RoomLight, Shading};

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

/// A camera cut (`forget_history`) takes the new view's brightness at
/// once: the frames after it are at the key, not easing in from the old
/// view's exposure.
#[test]
fn after_a_cut_the_new_view_is_exposed_at_once() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let mut time = 0.0;
    let mut list = glowing(0.05, Some(wide()), 1.0);
    run(&mut renderer, &device, &mut list, &mut time, 12);
    renderer.forget_history();
    let mut list = glowing(0.4, Some(wide()), 1.0);
    // A few frames: the meterings drawn before the cut come back first.
    let frames = run(&mut renderer, &device, &mut list, &mut time, 6);
    let (exposure, adapting) = *frames.last().unwrap();
    let stops = (0.4 * exposure).log2() - KEY_LOG2;
    assert!(stops.abs() < 0.25, "{stops} stops off the key after a cut");
    assert!(!adapting, "still adapting after a cut");
}

/// One pixel of `rgba`.
struct Pixel([u8; 4]);

impl TextureSource for Pixel {
    fn key(&self) -> u64 {
        0xe4b05
    }
    fn size(&self) -> (u32, u32) {
        (1, 1)
    }
    fn rgba(&self) -> &[u8] {
        &self.0
    }
}

/// A world whose textures are still uploading draws them white, far
/// brighter than they are: once they're there, the exposure is the loaded
/// scene's at once, not seconds of easing up from the white one's.
#[test]
fn a_world_that_loads_starts_at_its_own_exposure() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut block = big_block();
    block.material = Material {
        base_color: [1.0; 3],
        base_color_texture: Some(Arc::new(Pixel([40, 40, 40, 255]))),
        shading: Shading::Unlit,
        ..Material::default()
    };
    let mut list = list_of(vec![block]);
    list.post = PostProcessing {
        auto_exposure: Some(wide()),
        bloom_enabled: false,
        ..PostProcessing::default()
    };
    // Drawn with its texture from the start.
    let mut settled = TextureRenderer::new(&device, &queue, 64, 64);
    let (expected, _) = *run(&mut settled, &device, &mut list.clone(), &mut 0.0, 12)
        .last()
        .unwrap();

    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.set_background_uploads(true);
    let mut time = 0.0;
    let mut white = false;
    for _ in 0..200 {
        run(&mut renderer, &device, &mut list, &mut time, 1);
        if renderer.pending_uploads() == 0 {
            break;
        }
        white = true;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(white, "the texture uploaded before the first frame");
    // A few frames for the meterings of the white frames to come back.
    let (exposure, adapting) = *run(&mut renderer, &device, &mut list, &mut time, 6)
        .last()
        .unwrap();
    let stops = (exposure / expected).log2();
    assert!(
        stops.abs() < 0.1,
        "{stops} stops from the loaded scene's exposure ({exposure} vs {expected})"
    );
    assert!(!adapting, "still adapting once loaded");
}

/// A glowing slab `light` (linear grey) at `x`, `width` wide and tall
/// enough to fill the view's height, its front at `front` units ahead.
fn slab(x: f32, width: f32, front: f32, light: f32) -> DrawItem {
    let mut item = big_block();
    item.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(width, 8.0, 1.0),
        glam::Quat::IDENTITY,
        Vec3::new(x, 0.0, -front - 0.5),
    );
    item.material = Material {
        base_color: [0.0; 3],
        emissive: [srgb_of(light); 3],
        ..Material::default()
    };
    item
}

/// Bright snow beside a dark wood: the left half of the view glows 2 with
/// a thin stripe of 1, the right 0.02 with one of 0.01. Local exposure
/// (`LocalExposure`) brings the bright half down and the dark half up, each
/// keeping its stripe: each stripe shows at least as much as before (the
/// bright one coming out of the tone curve's shoulder).
#[test]
fn local_exposure_brings_a_bright_half_down_and_a_dark_half_up_keeping_their_detail() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIZE: u32 = 128;
    // Row 64 at columns: the bright half, its stripe, the dark half, its
    // stripe.
    let columns = [44usize, 23, 84, 104];
    let shot = |local: f32| {
        let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
        let mut list = list_of(vec![
            slab(-2.0, 4.0, 4.5, 2.0),
            slab(2.0, 4.0, 4.5, 0.02),
            slab(-2.0, 0.15, 4.4, 1.0),
            slab(2.0, 0.15, 4.4, 0.01),
        ]);
        list.sun.intensity = 0.0;
        list.ambient.intensity = 0.0;
        list.post = PostProcessing {
            auto_exposure: Some(AutoExposure { local, ..wide() }),
            tone_mapping: crate::ToneMapping::AgX,
            bloom_enabled: false,
            ..PostProcessing::default()
        };
        run(&mut renderer, &device, &mut list, &mut 0.0, 12);
        let pixels = renderer.read_pixels();
        columns.map(|x| i32::from(pixels[(64 * SIZE as usize + x) * 4]))
    };
    let plain = shot(0.0);
    let local = shot(0.5);
    eprintln!("plain {plain:?}, local {local:?}");
    let [bright, bright_stripe, dark, dark_stripe] = local;
    assert!(
        bright + 20 < plain[0],
        "the bright half came down: {bright} against {}",
        plain[0]
    );
    assert!(
        dark > plain[2] + 20,
        "the dark half came up: {dark} against {}",
        plain[2]
    );
    assert!(
        bright - bright_stripe > plain[0] - plain[1],
        "the bright stripe shows more: {bright} - {bright_stripe} against {} - {}",
        plain[0],
        plain[1]
    );
    assert!(
        dark - dark_stripe >= plain[2] - plain[3],
        "the dark stripe shows as much: {dark} - {dark_stripe} against {} - {}",
        plain[2],
        plain[3]
    );
}

/// A block glowing `light` (linear rgb) filling the view, with automatic
/// exposure (two stops under the key, so no channel reaches the tone
/// curve's shoulder) and `white_balance`, seen from a room when `indoors`,
/// settled: the middle pixel's log2 red over green and blue over green.
fn balanced(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    light: [f32; 3],
    white_balance: f32,
    indoors: bool,
) -> [f32; 2] {
    let mut renderer = TextureRenderer::new(device, queue, 64, 64);
    let mut list = glowing(
        0.0,
        Some(AutoExposure {
            white_balance,
            compensation: -2.0,
            ..wide()
        }),
        1.0,
    );
    list.items[0].material.emissive = light.map(srgb_of);
    if indoors {
        // A room round the camera: its floor a unit under it, its ceiling
        // a unit over.
        let at = list.camera.position;
        let mut cells = Vec::new();
        for _ in 0..16 {
            cells.push([0.0, 0.0, 0.0, at.y - 1.0]);
            cells.push([0.0, 0.0, 0.0, at.y + 1.0]);
            cells.push([0.0; 4]);
        }
        list.room_light = Some(RoomLight {
            origin: [at.x - 2.0, at.z - 2.0],
            size: 4,
            cells: std::sync::Arc::new(cells),
            key: 1,
            version: 1,
        });
    }
    run(&mut renderer, device, &mut list, &mut 0.0, 12);
    let pixels = renderer.read_pixels();
    let at = (32 * 64 + 32) * 4;
    let linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = [0, 1, 2].map(|c| linear(pixels[at + c]));
    [(r / g).log2(), (b / g).log2()]
}

/// Automatic white balance takes the light's warmth out of a grey lit by
/// a 2,700 K lamp in a room, about half of it at 0.5 and all of it at 1
/// (up to 1.5 stops on red or blue),
/// and leaves the picture alone outdoors, when off, and in a room whose
/// light is near white already. A green that's no grey at all (a lawn)
/// isn't taken for the light's colour.
#[test]
fn white_balance_takes_out_the_lights_warmth_indoors_only() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // A grey under a 2,700 K lamp: about 1.3 stops more red than green and
    // 2.1 less blue.
    let lamp = [0.3, 0.12, 0.028];
    let drawn = [(0.3f32 / 0.12).log2(), (0.028f32 / 0.12).log2()];
    let warm = [0.5f32, -0.866];
    let warmth = drawn[0] * warm[0] + drawn[1] * warm[1];
    // At most 1.5 stops on red or blue (`BALANCE_MOST_STOPS`).
    let want =
        |strength: f32| [0, 1].map(|c| drawn[c] - (strength * warmth * warm[c]).clamp(-1.5, 1.5));
    let off = balanced(&device, &queue, lamp, 0.0, true);
    let outdoors = balanced(&device, &queue, lamp, 0.5, false);
    let half = balanced(&device, &queue, lamp, 0.5, true);
    let full = balanced(&device, &queue, lamp, 1.0, true);
    eprintln!(
        "log2 red/green, blue/green: drawn {drawn:?}, off {off:?}, outdoors {outdoors:?}, \
         half {half:?} (want {:?}), full {full:?} (want {:?})",
        want(0.5),
        want(1.0)
    );
    for c in 0..2 {
        assert!((off[c] - drawn[c]).abs() < 0.1, "off: {off:?}");
        assert!(
            (outdoors[c] - drawn[c]).abs() < 0.1,
            "outdoors: {outdoors:?}"
        );
        assert!((half[c] - want(0.5)[c]).abs() < 0.12, "half: {half:?}");
        assert!((full[c] - want(1.0)[c]).abs() < 0.15, "all: {full:?}");
    }
    // A room by day, a little warm from its wood and cream walls (0.47
    // stops along the warm line): left as it is, not turned blue.
    let day = [0.14, 0.12, 0.09];
    let day_drawn = [(0.14f32 / 0.12).log2(), (0.09f32 / 0.12).log2()];
    let daylit = balanced(&device, &queue, day, 1.0, true);
    for c in 0..2 {
        assert!(
            (daylit[c] - day_drawn[c]).abs() < 0.08,
            "day: {daylit:?} drawn {day_drawn:?}"
        );
    }
    let lawn = [0.03, 0.3, 0.03];
    let green = balanced(&device, &queue, lawn, 1.0, true);
    let lawn_drawn = (0.1f32).log2();
    assert!(
        (green[0] - lawn_drawn).abs() < 0.15 && (green[1] - lawn_drawn).abs() < 0.15,
        "{green:?}"
    );
}
