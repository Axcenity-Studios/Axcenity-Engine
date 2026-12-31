//! The level crossing example: its self-driving car stops for the
//! crossing while it's closed, and never on the tracks.

use axcenity_core::{InstanceId, Value, Vector3};

use super::tests::start_example;
use super::*;

/// The example running in the player's frame order: the character (and
/// `Seated`), scripts (which run the trains and the crossing), the
/// kinematic hold, physics.
struct Game {
    world: World,
    scripts: ScriptRuntime,
    assets: Assets,
    characters: Controllers,
    physics: Physics,
    printed: Vec<String>,
    /// The shared clock when it started, and the seconds it has run.
    began: f64,
    seconds: f64,
    /// Held while it runs: it moves the process's one shared clock.
    _clock: std::sync::MutexGuard<'static, ()>,
}

/// One game moving the shared clock at a time.
static CLOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Drop for Game {
    fn drop(&mut self) {
        axcenity_procedural::shift_signal_clock(0.0);
    }
}

/// Seconds a frame.
const STEP: f32 = 1.0 / 60.0;
/// Where the railway's middle crosses the street (Z), and how far from it
/// either way a car's on the tracks (its panels and a little more).
const TRACK_Z: f32 = -120.0;
const ON_TRACKS: f32 = 6.0;
/// From the chassis's middle to its front.
const FRONT: f32 = 5.0;
/// Where the street's middle crosses the railway (X).
const STREET_X: f32 = -46.0;

impl Game {
    fn start() -> Self {
        let clock = CLOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (world, mut scripts) = start_example("level-crossing");
        let assets = Assets::default();
        // The scripts' frame lays the paths, in the assets physics reads.
        scripts.set_assets(assets.clone());
        Self {
            world,
            scripts,
            physics: Physics::with_assets(assets.clone()),
            assets,
            characters: Controllers::default(),
            printed: Vec::new(),
            began: axcenity_procedural::signal_clock(),
            seconds: 0.0,
            _clock: clock,
        }
    }

    /// One frame. The trains and the crossing keep the shared clock, which
    /// is wall time: it's moved so it runs with the game's frames, which
    /// take longer than a 60th of a second each here.
    fn frame(&mut self) {
        self.seconds += f64::from(STEP);
        axcenity_procedural::shift_signal_clock(0.0);
        let wall = axcenity_procedural::signal_clock();
        axcenity_procedural::shift_signal_clock(self.began + self.seconds - wall);
        self.characters
            .step(&mut self.world, &self.assets, MoveInput::default(), STEP);
        fire_seated(&mut self.scripts, &mut self.world, &mut self.characters);
        self.scripts.step(&mut self.world, f64::from(STEP));
        self.characters.keep_kinematic(&mut self.world);
        self.physics.step(&mut self.world, f64::from(STEP));
        self.scripts.heartbeat(&mut self.world, f64::from(STEP));
        self.printed
            .extend(self.scripts.take_output().into_iter().map(|line| line.text));
    }

    fn find(&self, path: &[&str]) -> InstanceId {
        path.iter().fold(self.world.workspace(), |at, name| {
            self.world.find_first_child(at, name).unwrap()
        })
    }

    fn vector(&self, id: InstanceId, name: &str) -> Vector3 {
        self.world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_vector3)
            .unwrap()
    }

    /// The crossing's moving parts.
    fn crossing_parts(&self) -> Vec<InstanceId> {
        let street = self.find(&["Street"]);
        self.world
            .descendants_iter(street)
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.attribute("CrossingClosed").is_some())
            })
            .collect()
    }

    fn closed(&self) -> bool {
        self.crossing_parts().iter().any(|&id| {
            self.world.get(id).unwrap().attribute("CrossingClosed") == Some(&Value::Bool(true))
        })
    }

    /// The stop line the car (driving toward -Z) comes to: its Z.
    fn stop_line(&self) -> f32 {
        self.crossing_parts()
            .iter()
            .filter_map(|&id| {
                self.world
                    .get(id)?
                    .attribute("CrossingStopLine")?
                    .as_vector3()
            })
            .map(|at| at.z)
            .filter(|z| *z > TRACK_Z)
            .fold(f32::MIN, f32::max)
    }
}

impl Game {
    /// How far along the railway (X) the train's parts reach.
    fn train_span(&self) -> (f32, f32) {
        let train = self.find(&["Train"]);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for id in self.world.descendants_iter(train) {
            let part = self.world.get(id).unwrap();
            let (Some(at), Some(size)) = (
                part.property("Position").and_then(Value::as_vector3),
                part.property("Size").and_then(Value::as_vector3),
            ) else {
                continue;
            };
            lo = lo.min(at.x - size.x / 2.0);
            hi = hi.max(at.x + size.x / 2.0);
        }
        (lo, hi)
    }

    /// A gate arm and how far either way of the street's middle (along
    /// the railway) a train is on the road.
    fn arm(&self) -> (InstanceId, f32) {
        let arm = self
            .crossing_parts()
            .into_iter()
            .find(|&id| self.world.get(id).unwrap().attribute("GatePivot").is_some())
            .expect("a gate arm");
        let clear = self
            .world
            .get(arm)
            .unwrap()
            .attribute("CrossingClear")
            .and_then(Value::as_number)
            .unwrap();
        (arm, clear as f32)
    }
}

/// The car's middle (Z) and speed toward -Z each frame.
fn drive(game: &mut Game, seconds: f32, mut each: impl FnMut(&mut Game, f32, f32, f32)) {
    let chassis = game.find(&["AutoCar", "Chassis"]);
    let mut last = game.vector(chassis, "Position").z;
    for frame in 0..(seconds / STEP) as usize {
        game.frame();
        let z = game.vector(chassis, "Position").z;
        each(game, frame as f32 * STEP, z, (last - z) / STEP);
        last = z;
    }
}

#[test]
fn the_crossing_car_eases_to_a_stop_at_the_line_waits_for_the_train_and_goes_on() {
    let mut game = Game::start();
    // The crossing's laid by the first frame.
    game.frame();
    let line = game.stop_line();
    // Its line 8 ft before the gate, beyond 15 ft from the rails.
    assert!(
        line > TRACK_Z + 4.6 / 0.35 && line < TRACK_Z + 9.0 / 0.35,
        "{line}"
    );
    let (mut waited, mut opened, mut gone) = (0.0_f32, None, None);
    let mut speeds: Vec<f32> = Vec::new();
    // Each frame: whether the train's on the road, and the arm's height.
    let (arm, clear) = game.arm();
    let mut gates: Vec<(f32, bool, f32)> = Vec::new();
    drive(&mut game, 75.0, |game, t, z, speed| {
        let front = z - FRONT;
        let closed = game.closed();
        speeds.push(speed);
        let (lo, hi) = game.train_span();
        let on_road = hi > STREET_X - clear && lo < STREET_X + clear;
        gates.push((t, on_road, game.vector(arm, "Position").y));
        if closed && opened.is_none() {
            // Never past the line while the crossing's closed, unless it
            // was over it already.
            assert!(front > line, "over the line at {t} s, its front at {front}");
            if speed.abs() < 0.5 {
                waited += STEP;
                assert!(
                    front < line + 3.0,
                    "stopped short at {front}, the line {line}"
                );
            }
        }
        if !closed && waited > 0.0 && opened.is_none() {
            opened = Some(t);
        }
        // Never stops on the tracks.
        if (z - TRACK_Z).abs() < ON_TRACKS + FRONT {
            assert!(speed > 5.0, "{speed} on the tracks at {t} s, at {z}");
        }
        if z < TRACK_Z - 30.0 && gone.is_none() {
            gone = Some(t);
        }
    });
    assert!(waited > 5.0, "it waited {waited} s for the train");
    let (opened, gone) = (
        opened.expect("the crossing opened"),
        gone.expect("it went on"),
    );
    assert!(gone > opened, "went at {gone} s, opened at {opened} s");
    // The gates were down before the train came onto the road, and stayed
    // down till it was all past.
    let down = gates.iter().map(|g| g.2).fold(f32::MAX, f32::min);
    assert!(gates.iter().any(|g| g.1), "the train never crossed");
    for &(t, on_road, arm_y) in &gates {
        if on_road {
            assert!(
                arm_y < down + 0.01,
                "the gate at {arm_y} (down {down}) with the train on the road at {t} s"
            );
        }
    }
    // It eased down rather than stopping dead, and pulled away gently:
    // never slowing by more than 3.5 m/s² over half a second, nor
    // speeding up by more than 3 m/s².
    let half = (0.5 / STEP) as usize;
    for (k, w) in speeds.windows(half + 1).enumerate() {
        let slowed = (w[0] - w[half]) / 0.5;
        assert!(
            (-3.0 / 0.35..3.5 / 0.35).contains(&slowed),
            "slowed by {slowed} units/s² at {} s",
            k as f32 * STEP
        );
    }
    assert!(
        game.printed
            .iter()
            .any(|l| l.contains("reached the end of the street")),
        "{:?}",
        game.printed
    );
}

#[test]
fn a_crossing_car_too_near_or_past_the_line_when_the_crossing_closes_goes_on_across() {
    // How far short of the line its front is when the crossing closes: a
    // car 1 unit short at full speed can't stop before it, so it carries
    // on, as one already 2 units over it does.
    for short_by in [1.0, -2.0] {
        let mut game = Game::start();
        // No train: the crossing's told it's closed by hand.
        let train = game.find(&["Train"]);
        game.world.destroy(train).unwrap();
        game.frame();
        let line = game.stop_line();
        let mut told = false;
        let mut across = false;
        drive(&mut game, 12.0, |game, t, z, speed| {
            let front = z - FRONT;
            if !told && front < line + short_by {
                told = true;
                for part in game.crossing_parts() {
                    game.world
                        .set_attribute(part, "CrossingClosed", Some(Value::Bool(true)))
                        .unwrap();
                }
            }
            if told && !across {
                assert!(game.closed(), "at {t} s");
                assert!(
                    speed > 15.0,
                    "{short_by} short: slowed to {speed} at {z}, {t} s"
                );
                across = z < TRACK_Z - ON_TRACKS - FRONT;
            }
        });
        assert!(
            told && across,
            "{short_by} short: told {told}, across {across}"
        );
    }
}
