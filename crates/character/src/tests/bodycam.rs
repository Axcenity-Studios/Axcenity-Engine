//! The body camera (`bodycam.rs`): a first-person camera that moves with
//! the body by the controller's `BodyCamera`, scaled by the player's
//! `CameraMotion`.

use super::*;
use axcenity_core::locomotion::MoveKind;

/// The camera's roll and pitch over `frames` steps of `input`, from a
/// first-person character with `BodyCamera` at `strength`, the player's
/// camera motion at `motion`.
fn camera_over(
    strength: f64,
    motion: f32,
    input: MoveInput,
    frames: usize,
) -> Vec<CharacterCamera> {
    let (mut world, controller, _) = standing_as(ClassName::FirstPersonController);
    world
        .set_property(controller, "BodyCamera", Value::Number(strength))
        .unwrap();
    let mut controllers = Controllers::default();
    let assets = Assets::default();
    let input = MoveInput {
        camera_motion: Some(motion),
        ..input
    };
    (0..frames)
        .map(|_| controllers.step(&mut world, &assets, input, FRAME).unwrap())
        .collect()
}

fn widest(cameras: &[CharacterCamera], of: impl Fn(&CharacterCamera) -> f32) -> f32 {
    let values: Vec<f32> = cameras.iter().map(of).collect();
    let most = values.iter().copied().fold(f32::MIN, f32::max);
    let least = values.iter().copied().fold(f32::MAX, f32::min);
    most - least
}

#[test]
fn off_the_camera_holds_still_and_on_it_rocks_with_each_step() {
    let still = camera_over(0.0, 1.0, forward(), 120);
    assert_eq!(widest(&still[30..], |c| c.orientation.z), 0.0);
    assert_eq!(widest(&still[30..], |c| c.orientation.x), 0.0);
    let half = camera_over(0.5, 1.0, forward(), 120);
    let full = camera_over(1.0, 1.0, forward(), 120);
    // Walking at 16 units a second: a stride's sway and a step's dip.
    let (roll, pitch) = (
        widest(&full[30..], |c| c.orientation.z),
        widest(&full[30..], |c| c.orientation.x),
    );
    assert!(roll > 3.0 && roll < 9.0, "roll {roll}");
    assert!(pitch > 2.0 && pitch < 9.0, "pitch {pitch}");
    let half_roll = widest(&half[30..], |c| c.orientation.z);
    assert!(
        (half_roll / roll - 0.5).abs() < 0.05,
        "{half_roll} of {roll}"
    );
    // Where it goes is the same at any strength.
    for (a, b) in still.iter().zip(&full) {
        assert!((a.heard_at.z - b.heard_at.z).abs() < 1e-4);
    }
    // The player's camera motion at 0 holds it still too.
    let calmed = camera_over(1.0, 0.0, forward(), 120);
    assert_eq!(widest(&calmed[30..], |c| c.orientation.z), 0.0);
}

#[test]
fn standing_it_breathes_and_strafing_leans_it() {
    let standing = camera_over(1.0, 1.0, MoveInput::default(), 300);
    let breath = widest(&standing[60..], |c| c.orientation.x);
    assert!(breath > 0.4 && breath < 3.0, "breathing {breath}");
    let right = MoveInput {
        right: true,
        ..MoveInput::default()
    };
    let strafing = camera_over(1.0, 1.0, right, 90);
    let lean: f32 = strafing[60..].iter().map(|c| c.orientation.z).sum::<f32>() / 30.0;
    // Going right tips the right side down (a negative roll).
    assert!(lean < -1.0, "lean {lean}");
}

#[test]
fn a_landing_dips_the_camera_more_after_a_longer_fall() {
    let dip_after = |height: f32| {
        let (mut world, controller, body) = standing_as(ClassName::FirstPersonController);
        world
            .set_property(controller, "BodyCamera", Value::Number(1.0))
            .unwrap();
        let mut controllers = Controllers::default();
        let assets = Assets::default();
        for _ in 0..30 {
            controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
        }
        let start = controllers.view(&world).unwrap().orientation.x;
        world
            .set_property(
                body,
                "Position",
                Value::Vector3(Vector3::new(0.0, 1.0 + height, 0.0)),
            )
            .unwrap();
        let mut lowest = start;
        for _ in 0..120 {
            let camera = controllers
                .step(&mut world, &assets, MoveInput::default(), FRAME)
                .unwrap();
            lowest = lowest.min(camera.orientation.x);
        }
        start - lowest
    };
    let (small, big) = (dip_after(3.0), dip_after(20.0));
    assert!(small > 0.5, "{small}");
    assert!(
        big > small * 1.5,
        "{big} after a long fall, {small} after a short one"
    );
}

/// The camera's sway at full strength over `seconds`, from a made-up
/// movement record: `velocity(t)` units a second, on the ground.
fn swayed(seconds: f32, velocity: impl Fn(f32) -> Vector3) -> Vec<crate::bodycam::Sway> {
    let mut cam = crate::bodycam::Bodycam::default();
    let id = World::new().workspace();
    (0..(seconds * 60.0) as usize)
        .map(|frame| {
            let t = frame as f32 * FRAME;
            let velocity = velocity(t);
            let moving = velocity.x.hypot(velocity.z) > 0.5;
            let record = MoveFrame {
                kind: if moving {
                    MoveKind::Run
                } else {
                    MoveKind::Idle
                },
                velocity,
                grounded: true,
                ..MoveFrame::default()
            };
            cam.step(id, Some(&record), 0.0, FRAME);
            cam.sway(1.0, true)
        })
        .collect()
}

/// The most the pitch changes in one step, in degrees.
fn sharpest(sways: &[crate::bodycam::Sway]) -> f32 {
    sways
        .windows(2)
        .map(|w| (w[1].pitch - w[0].pitch).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_jogs_footfalls_land_harder_than_a_walks_and_jolt_sideways() {
    let ahead = |speed: f32| move |_| Vector3::new(0.0, 0.0, -speed);
    let walk = swayed(4.0, ahead(5.0));
    let jog = swayed(4.0, ahead(12.0));
    let (walked, jogged) = (sharpest(&walk[60..]), sharpest(&jog[60..]));
    assert!(jogged > walked * 2.0, "{jogged} jogging, {walked} walking");
    // A footfall nudges the camera across, to one side then the other.
    let across: Vec<f32> = jog[60..].iter().map(|s| s.right).collect();
    let most = across.iter().copied().fold(f32::MIN, f32::max);
    let least = across.iter().copied().fold(f32::MAX, f32::min);
    assert!(most > 0.05 && least < -0.05, "{least}..{most}");
    // Never a fast roll: under 60 degrees a second even jogging.
    let rolling = jog
        .windows(2)
        .map(|w| (w[1].roll - w[0].roll).abs() / FRAME)
        .fold(0.0, f32::max);
    assert!(rolling < 60.0, "{rolling} degrees a second");
}

#[test]
fn a_sudden_stop_tips_the_view_down_then_back_past_level_and_settles() {
    // Jogging, then stopped dead at 2 s.
    let sways = swayed(4.5, |t| {
        Vector3::new(0.0, 0.0, if t < 2.0 { -12.0 } else { 0.0 })
    });
    let calm = |s: &crate::bodycam::Sway| s.pitch;
    let after = &sways[120..];
    let down = after.iter().map(calm).fold(f32::MAX, f32::min);
    let back = after[..60].iter().map(calm).fold(f32::MIN, f32::max);
    assert!(down < -1.5, "dips {down}");
    assert!(back > 0.3, "dips {down}, comes back past level by {back}");
    // A second and a half later only breathing and drift are left.
    let late = &after[90..];
    let settled = late.iter().map(|s| s.pitch.abs()).fold(0.0, f32::max);
    assert!(settled < 1.0, "{settled}");
}

#[test]
fn standing_its_drift_never_repeats() {
    let sways = swayed(40.0, |_| Vector3::new(0.0, 0.0, 0.0));
    // No stretch of two seconds comes back the same at any delay up to
    // twenty seconds, as a sum of waves would.
    let yaw: Vec<f32> = sways.iter().map(|s| s.yaw).collect();
    let window = 120;
    let closest = (30..1200)
        .map(|delay| {
            (0..window)
                .map(|i| (yaw[600 + i] - yaw[600 + i + delay]).abs())
                .fold(0.0, f32::max)
        })
        .fold(f32::MAX, f32::min);
    assert!(
        closest > 0.05,
        "a stretch comes back within {closest} degrees"
    );
}

/// Hand combat: a blow taken from the front snaps the view up and it
/// settles; one from the side turns and tips it away; the player's camera
/// motion at 0 holds it still, and another character's blow does nothing.
#[test]
fn a_blow_snaps_the_view_with_it_and_it_settles() {
    let run = |push: Vector3, strength: f32, motion: f32, who: Option<InstanceId>| {
        let (mut world, controller, _) = standing_as(ClassName::FirstPersonController);
        world
            .set_property(controller, "BodyCamera", Value::Number(0.5))
            .unwrap();
        let mut controllers = Controllers::default();
        let assets = Assets::default();
        let input = MoveInput {
            camera_motion: Some(motion),
            ..MoveInput::default()
        };
        let mut cameras: Vec<CharacterCamera> = (0..30)
            .map(|_| controllers.step(&mut world, &assets, input, FRAME).unwrap())
            .collect();
        let before = *cameras.last().unwrap();
        controllers.jolt(who.unwrap_or(controller), push, strength);
        cameras.clear();
        for _ in 0..90 {
            cameras.push(controllers.step(&mut world, &assets, input, FRAME).unwrap());
        }
        (before, cameras)
    };
    // The camera looks along -Z: a blow from the front pushes along +Z.
    let (before, after) = run(Vector3::new(0.0, 0.0, 1.0), 1.0, 1.0, None);
    let up = after[..15]
        .iter()
        .map(|c| c.orientation.x - before.orientation.x)
        .fold(f32::MIN, f32::max);
    assert!(up > 3.0 && up < 8.0, "the view snaps up {up}");
    let settled = (after[89].orientation.x - before.orientation.x).abs();
    assert!(settled < 1.0, "and settles {settled}");
    // From the left: pushed toward +X (the camera's right).
    let (before, after) = run(Vector3::new(1.0, 0.0, 0.0), 1.0, 1.0, None);
    let turned = after[..15]
        .iter()
        .map(|c| c.orientation.y - before.orientation.y)
        .fold(f32::MAX, f32::min);
    assert!(turned < -1.5, "it turns away {turned}");
    // Camera motion off, or someone else's camera: nothing.
    let (before, after) = run(Vector3::new(0.0, 0.0, 1.0), 1.0, 0.0, None);
    assert_eq!(after[5].orientation.x, before.orientation.x);
    let (_, plain) = run(Vector3::new(0.0, 0.0, 1.0), 0.0, 1.0, None);
    let (_, other) = run(
        Vector3::new(0.0, 0.0, 1.0),
        1.0,
        1.0,
        Some(InstanceId::from_bits(123_456)),
    );
    assert_eq!(plain[10].orientation.x, other[10].orientation.x);
}
