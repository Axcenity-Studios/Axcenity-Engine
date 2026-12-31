//! A new project's player on slopes and standing still, measured frame by
//! frame (2026-12-30, Paul's review: feet off the ground, a foot left
//! out after stopping, an arm stuttering).
use super::*;
use axcenity_core::{ClassName, PartType, Vector3};

/// Metres a unit.
const METRES: f32 = 0.35;

fn solid(game: &mut Game, shape: PartType, size: Vector3, at: Vector3, turn: f32) {
    let part = game.world.create(ClassName::Part).unwrap();
    for (key, value) in [
        ("Anchored", Value::Bool(true)),
        ("Shape", Value::PartType(shape)),
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(at)),
        ("Orientation", Value::Vector3(Vector3::new(0.0, turn, 0.0))),
    ] {
        game.world.set_property(part, key, value).unwrap();
    }
    game.world
        .set_parent(part, Some(game.world.workspace()))
        .unwrap();
}

/// A new project's player with the ground under the feet looked at, on
/// a floor 600 across; and the floor's height.
fn on_a_big_floor(name: &str) -> (Game, f32) {
    let mut game = Game::new(name);
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    (game, floor)
}

/// How far up (units) each foot's lowest point (its ankle and the ball
/// of its foot, as far above the ground under it as standing on the flat
/// had them) is off the ground under it.
struct Feet {
    body: InstanceId,
    mesh: String,
    skip: Vec<InstanceId>,
    rest: [f32; 4],
}

const POINTS: [&str; 4] = ["LeftFoot", "LeftToes", "RightFoot", "RightToes"];

impl Feet {
    /// Read standing still on the flat.
    fn new(game: &Game) -> Self {
        let character = game.character();
        let body = game.world.find_first_child(character, "Body").unwrap();
        let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
        else {
            panic!("no mesh");
        };
        let skip = game.world.all_below(character, |c| c.is_a("BasePart"));
        let mut feet = Self {
            body,
            mesh,
            skip,
            rest: [0.0; 4],
        };
        feet.rest = feet
            .over(game)
            .map(|over| over.expect("ground under a foot"));
        feet
    }

    fn over(&self, game: &Game) -> [Option<f32>; 4] {
        POINTS.map(|bone| {
            let at = bone_world(game, self.body, &self.mesh, bone);
            axcenity_character::foot_ground(
                &game.world,
                &game.assets,
                Vector3::new(at.x, at.y + 1.5, at.z),
                Vector3::new(0.0, -6.0, 0.0),
                &self.skip,
            )
            .map(|hit| at.y - hit.position.y)
        })
    }

    /// Each foot's lowest point off the ground (units).
    fn up(&self, game: &Game) -> [f32; 2] {
        let over = self.over(game);
        let off = |i: usize| over[i].map_or(f32::INFINITY, |over| over - self.rest[i]);
        [off(0).min(off(1)), off(2).min(off(3))]
    }

    /// Each foot's ankle above where standing flat has it (units): the
    /// heel raised.
    fn heels(&self, game: &Game) -> [f32; 2] {
        let over = self.over(game);
        [0, 2].map(|i| over[i].map_or(f32::INFINITY, |over| over - self.rest[i]))
    }
}

/// Walking up a 20° slope, both feet are off it (3 cm or more) hardly more
/// often than walking on the flat (8 frames in 100: keeping the hips up,
/// the foot behind leaves the slope a little sooner). On a slope the character's box rests
/// on its uphill edge, its middle 10 cm over the ground: foot placement
/// took that for not standing on anything, and both feet hung as the
/// walk had them, 10 to 30 cm up, a fifth to a half of the way up. And
/// the hips stay as high over the slope under them as on the flat, within
/// 5 cm, and stepping over the top within 8: let down as far as the foot
/// behind needed, they sank 13 to 16 cm and he climbed in lunges
/// (2026-12-30, the coordinator on the film).
#[test]
fn walking_up_a_20_degree_slope_keeps_a_foot_on_it() {
    let (mut game, floor) = on_a_big_floor("up-a-slope");
    // 4 high (1.4 m), rising toward -Z from z = -8 (a wedge's high end is
    // its +Z: turned round), and a top 20 long.
    let (rise, angle) = (4.0_f32, 20.0_f32);
    let run = rise / angle.to_radians().tan();
    solid(
        &mut game,
        PartType::Wedge,
        Vector3::new(12.0, rise, run),
        Vector3::new(0.0, floor + rise / 2.0, -8.0 - run / 2.0),
        180.0,
    );
    solid(
        &mut game,
        PartType::Block,
        Vector3::new(12.0, rise, 20.0),
        Vector3::new(0.0, floor + rise / 2.0, -8.0 - run - 10.0),
        0.0,
    );
    game.frames(30, MoveInput::default());
    for pad in game
        .world
        .all_below(game.world.workspace(), |c| c == ClassName::SpawnLocation)
    {
        game.world.destroy(pad).unwrap();
    }
    assert!(
        game.characters
            .teleport(&mut game.world, Vector3::new(0.0, floor + 1.0, 30.0))
    );
    game.frames(60, MoveInput::default());
    let feet = Feet::new(&game);
    let root = game
        .world
        .find_first_child(game.character(), "HumanoidRootPart")
        .unwrap();
    let body = game
        .world
        .find_first_child(game.character(), "Body")
        .unwrap();
    let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
    else {
        panic!("no mesh");
    };
    // How high the hips are over the ground under them.
    let tan = angle.to_radians().tan();
    let hips_up = |game: &Game| {
        let hips = bone_world(game, body, &mesh, "Hips");
        hips.y - floor - ((-8.0 - hips.z).clamp(0.0, run) * tan)
    };
    let (mut flat_hips, mut slope_hips, mut top_hips) = (Vec::new(), Vec::new(), Vec::new());
    let (mut flat, mut flat_up, mut slope, mut slope_up) = (0, 0, 0, 0);
    // A second to get going, then the flat, then the slope.
    game.frames(60, walk());
    let up = 0.03 / METRES;
    for _ in 0..600 {
        game.frames(1, walk());
        let z = game.vector(root, "Position").z;
        let both = feet.up(&game).iter().all(|&off| off > up);
        if z > -6.0 {
            flat += 1;
            flat_up += usize::from(both);
            flat_hips.push(hips_up(&game));
        } else if z < -9.0 && z > -6.0 - run {
            slope += 1;
            slope_up += usize::from(both);
            slope_hips.push(hips_up(&game));
        } else if z < -8.0 - run - 0.5 && z > -8.0 - run - 4.0 {
            // Over the top, the foot behind still on the slope.
            top_hips.push(hips_up(&game));
        } else if z <= -8.0 - run - 4.0 {
            break;
        }
    }
    assert!(flat > 120 && slope > 60, "{flat} frames flat, {slope} up");
    let share = |up: usize, of: usize| up as f32 / of as f32;
    assert!(
        share(slope_up, slope) <= share(flat_up, flat) + 0.08,
        "both feet off the slope {slope_up} of {slope} frames, off the flat {flat_up} of {flat}"
    );
    let middle = |mut v: Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    };
    let flat_hips = middle(flat_hips);
    let sunk = (flat_hips - middle(slope_hips)) * METRES;
    assert!(
        sunk < 0.05,
        "the hips {:.1} cm lower over the slope than over the flat",
        sunk * 100.0
    );
    let lowest = top_hips.iter().copied().fold(f32::INFINITY, f32::min);
    let sunk = (flat_hips - lowest) * METRES;
    assert!(
        sunk < 0.08,
        "the hips as much as {:.1} cm lower stepping over the top",
        sunk * 100.0
    );
    game.no_errors();
}

/// Walking up a grassy hill, resting on top, and on down to stop at its
/// foot, within a second and a half both feet are down, heels and all (2 cm). A foot the stop
/// left out of reach was held where it was for good, its heel raised 7 cm
/// to reach the ground.
#[test]
fn stopping_after_a_hill_both_feet_come_down() {
    let mut game = Game::dressed("stop-after-a-hill");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world.destroy(ground).unwrap();
    for pad in game
        .world
        .all_below(game.world.workspace(), |c| c == ClassName::SpawnLocation)
    {
        game.world.destroy(pad).unwrap();
    }
    // A Terrain 512 across, flat at 0.3 of its 128 high with a round hill
    // 5 high (1.8 m) in the middle.
    let terrain = game.world.create(ClassName::Terrain).unwrap();
    game.world
        .set_property(
            terrain,
            "Position",
            Value::Vector3(Vector3::new(0.0, -0.3 * 128.0, 0.0)),
        )
        .unwrap();
    game.world
        .set_property(
            terrain,
            "Size",
            Value::Vector3(Vector3::new(512.0, 128.0, 512.0)),
        )
        .unwrap();
    game.world
        .set_parent(terrain, Some(game.world.workspace()))
        .unwrap();
    const SAMPLES: usize = 65;
    let mut data = axcenity_core::TerrainData::flat(SAMPLES, SAMPLES, 0.3).unwrap();
    let rect = data.bounds();
    for (index, height) in data.heights_mut_in(rect).iter_mut().enumerate() {
        let (x, z) = (
            (index % SAMPLES) as f32 - 32.0,
            (index / SAMPLES) as f32 - 32.0,
        );
        *height = 0.3 + 0.04 * (-(x * x + z * z) / 6.0).exp();
    }
    assert!(game.world.set_terrain(terrain, std::sync::Arc::new(data)));
    game.frames(30, MoveInput::default());
    assert!(
        game.characters
            .teleport(&mut game.world, Vector3::new(0.0, 1.0, 35.0))
    );
    game.frames(90, MoveInput::default());
    let feet = Feet::new(&game);
    let root = game
        .world
        .find_first_child(game.character(), "HumanoidRootPart")
        .unwrap();
    // Up onto the top, a rest there, and down the far side.
    for (stop_at, rest) in [(7.0, 240), (-32.0, 0)] {
        for _ in 0..1200 {
            game.frames(1, walk());
            if game.vector(root, "Position").z < stop_at {
                break;
            }
        }
        game.frames(rest, MoveInput::default());
    }
    assert!(game.vector(root, "Position").z < -32.0, "over the hill");
    game.frames(90, MoveInput::default());
    let (mut worst_off, mut worst_heel) = (0.0f32, 0.0f32);
    for _ in 0..60 {
        game.frames(1, MoveInput::default());
        for (off, heel) in feet.up(&game).into_iter().zip(feet.heels(&game)) {
            worst_off = worst_off.max(off);
            worst_heel = worst_heel.max(heel);
        }
    }
    assert!(
        worst_off * METRES < 0.02 && worst_heel * METRES < 0.02,
        "a foot {:.1} cm off the ground, a heel {:.1} cm up",
        worst_off * METRES * 100.0,
        worst_heel * METRES * 100.0
    );
    game.no_errors();
}

/// Standing still, the hands move steadily: their speed against the
/// chest changes by no more than 10 m/s² from one thirtieth of a second
/// to the next (the most in 99 of 100). Keeping them clear of the hips
/// jumped 1 to 2 cm from frame to frame, a forearm hanging along the
/// thigh having its nearest point jump along it: 18 to 20 m/s².
#[test]
fn standing_still_the_hands_move_steadily() {
    let (mut game, _) = on_a_big_floor("steady-hands");
    game.frames(120, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
    else {
        panic!("no mesh");
    };
    let mut hands: [Vec<axcenity_render::glam::Vec3>; 2] = [Vec::new(), Vec::new()];
    for _ in 0..120 {
        game.frames(2, MoveInput::default());
        let chest = bone_world(&game, body, &mesh, "Chest");
        for (side, hand) in ["LeftHand", "RightHand"].into_iter().enumerate() {
            hands[side].push((bone_world(&game, body, &mesh, hand) - chest) * METRES);
        }
    }
    let step: f32 = 2.0 / 60.0;
    for (side, places) in hands.iter().enumerate() {
        let mut changes: Vec<f32> = places
            .windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).length() / (step * step))
            .collect();
        changes.sort_by(f32::total_cmp);
        let most = changes[changes.len() * 99 / 100];
        assert!(most < 10.0, "hand {side}: {most:.1} m/s²");
    }
    game.no_errors();
}
