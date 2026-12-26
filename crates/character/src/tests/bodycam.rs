//! The body camera (`bodycam.rs`): a first-person camera that moves with
//! the body by the controller's `BodyCamera`, scaled by the player's
//! `CameraMotion`.

use super::*;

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
    assert!(roll > 2.0 && roll < 6.0, "roll {roll}");
    assert!(pitch > 0.8 && pitch < 4.0, "pitch {pitch}");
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
    assert!(breath > 0.2 && breath < 1.5, "breathing {breath}");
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
