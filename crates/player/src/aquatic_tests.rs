//! Advanced physics AP1f: the Aquatic Playground sample does what it
//! says. What's lighter than water floats by its share, Plastic hovers,
//! Metal sinks, the raft lists toward its load, the river carries its log,
//! the wave pool's raft rides its waves, Rubber floats in the mud pit, and
//! the diving crate splashes.

use axcenity_core::{Value, Vector3};
use axcenity_scene::Particles;

use super::tests::start_example_in;
use super::*;

const FRAME: f64 = 1.0 / 60.0;

/// The pool's surface at rest.
const SURFACE: f32 = -0.5;

/// The sample through the frame loop's order (scripts, physics, touches),
/// on the game's clock, with a host's particles watching for splashes.
struct Game {
    world: World,
    scripts: ScriptRuntime,
    physics: Physics,
    particles: Particles,
    clock: u32,
    most_drops: usize,
    _folder: super::tests::TempCopy,
}

impl Game {
    fn start() -> Self {
        let (world, scripts, folder) = start_example_in("aquatic");
        Self {
            world,
            scripts,
            physics: Physics::new(),
            particles: Particles::new(),
            clock: 0,
            most_drops: 0,
            _folder: folder,
        }
    }

    /// Runs to `seconds`, calling `watch` after each frame.
    fn run_until(&mut self, seconds: f64, mut watch: impl FnMut(&World)) {
        while f64::from(self.clock) * FRAME < seconds {
            let world = &mut self.world;
            world.set_game_clock(f64::from(self.clock) * FRAME);
            self.scripts.step(world, FRAME);
            self.physics.step(world, FRAME);
            let touches = self.physics.take_touches();
            self.scripts.fire_touched(world, &touches);
            self.scripts.heartbeat(world, FRAME);
            for line in self.scripts.take_output() {
                assert!(line.kind != OutputKind::Error, "{}", line.text);
            }
            self.particles.update(world, FRAME as f32);
            self.most_drops = self.most_drops.max(self.particles.count());
            watch(world);
            self.clock += 1;
        }
    }

    fn at(&self, name: &str) -> Vector3 {
        position(&self.world, name)
    }
}

fn position(world: &World, name: &str) -> Vector3 {
    let id = world
        .find_first_child(world.workspace(), name)
        .unwrap_or_else(|| panic!("no {name}"));
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn the_aquatic_playground_floats_sinks_drifts_and_splashes() {
    let mut game = Game::start();
    let crate_start = game.at("DiveCrate");
    let log_start = game.at("DriftLog");
    game.run_until(1.9, |_| {});
    // The floats dropped in at the start splashed; the crate is still up.
    assert!(game.most_drops > 0, "no splash from the floats");
    assert_eq!(game.at("DiveCrate"), crate_start);
    // Their droplets are gone by now.
    assert_eq!(game.particles.count(), 0);

    // The crate drops at 2 s and hits the water about 0.4 s later.
    game.most_drops = 0;
    game.run_until(3.0, |_| {});
    assert!(game.most_drops > 0, "the crate didn't splash");

    // Once it has settled, the wave pool's raft rides the waves.
    game.run_until(4.5, |_| {});
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    game.run_until(7.5, |world| {
        let y = position(world, "WaveRaft").y;
        low = low.min(y);
        high = high.max(y);
    });

    // Lighter than water floats by its share under (Wood 0.35, Ice 0.92).
    let plank = game.at("WoodPlank").y;
    let wood_center = SURFACE - 1.0 * 0.35 + 0.5;
    assert!((plank - wood_center).abs() < 0.15, "plank at {plank}");
    let ice = game.at("IceBlock").y;
    let ice_center = SURFACE - 2.0 * 0.92 + 1.0;
    assert!((ice - ice_center).abs() < 0.2, "ice at {ice}");
    // Plastic is as dense as water: it stays where it started, under.
    let plastic = game.at("PlasticCrate").y;
    assert!((plastic - (-3.0)).abs() < 0.3, "plastic at {plastic}");
    // Metal lies on the floor (its top at -8); Rubber has sunk.
    let metal = game.at("MetalBlock").y;
    assert!((metal - (-7.0)).abs() < 0.1, "metal at {metal}");
    let rubber = game.at("RubberBall").y;
    assert!(rubber < -3.0, "rubber at {rubber}");
    // The raft floats, listing toward the metal crate on its +X side.
    let (near, far) = (game.at("RaftPlank4").y, game.at("RaftPlank1").y);
    assert!(near > SURFACE - 1.0 && far < SURFACE + 0.5, "{near} {far}");
    assert!(near < far - 0.05, "lists toward the load: {near} vs {far}");
    // The dropped crate came back up and floats.
    let dived = game.at("DiveCrate").y;
    assert!(
        dived > SURFACE - 1.0 && dived < SURFACE + 1.2,
        "crate at {dived}"
    );
    // The river carried its log downstream.
    let log = game.at("DriftLog");
    assert!(
        log.x > log_start.x + 10.0,
        "log from {log_start:?} to {log:?}"
    );
    // Rubber floats in the mud (surface 2.5, 1.3 / 1.6 of it under).
    let mud_ball = game.at("MudBall").y;
    assert!(mud_ball > 1.5 && mud_ball < 2.6, "mud ball at {mud_ball}");
    // The wave raft went up and down with the waves.
    assert!(high - low > 0.2, "wave raft between {low} and {high}");

    // At 8 s the script lifts the crate back onto the tower.
    game.run_until(8.2, |_| {});
    assert_eq!(game.at("DiveCrate"), crate_start);
}
