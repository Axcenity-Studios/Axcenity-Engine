//! Sectional garage doors (`Operation` Sectional, the building list's
//! group 6): hinged steel sections that ride up tracks, turn round a
//! curve over the head and lie back under the ceiling, in short or long
//! raised panels or flush, with a row of lights in the top section.

use axcenity_core::{EnumItem, Value, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{Layout, Opening, PRESETS, Plan, opening_blocks, wall_blocks};
use crate::floor_plan_tests::{assets, floor_plan, opening, square, v3_of};
use crate::{DOOR_SECONDS, Generators};

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

/// A square house's first wall (at z 0, the house on its +z side) with a
/// 9 by 7 ft sectional garage door 10 along it, set as `properties` say:
/// the plan and the door.
fn garage(properties: &[(&str, Value)]) -> (Plan, Opening) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Width", Value::Number(7.8)),
        ("Height", Value::Number(6.1)),
        ("Offset", Value::Number(10.0)),
        ("Leaves", Value::Number(1.0)),
        ("Operation", item("PlanDoorOperation", "Sectional")),
    ]
    .iter()
    .chain(properties)
    {
        world.set_property(door, name, value.clone()).unwrap();
    }
    let plan = Plan::of(&world, plan).unwrap();
    let door = plan.openings.iter().find(|o| o.id == door).unwrap().clone();
    (plan, door)
}

/// The door's blocks, `opened` that far.
fn blocks_at(plan: &Plan, door: &Opening, opened: f32) -> Vec<Block> {
    let door = Opening {
        opened,
        ..door.clone()
    };
    opening_blocks(plan, &Layout::of(plan), &door)
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

/// Where `block`'s solid's points are, on the plan.
fn points(block: &Block) -> Vec<Vec3> {
    let Look::Swept(swept) = &block.look else {
        panic!("{} is not a solid", block.name);
    };
    swept
        .body
        .positions
        .iter()
        .map(|&p| block.center + block.rotation * Vec3::from(p))
        .collect()
}

fn bounds(points: impl IntoIterator<Item = Vec3>) -> (Vec3, Vec3) {
    points.into_iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), p| (low.min(p), high.max(p)),
    )
}

#[test]
fn a_garage_door_is_hinged_sections_standing_inside_the_wall_and_covering_its_hole() {
    let (plan, door) = garage(&[]);
    let blocks = blocks_at(&plan, &door, 0.0);
    let sections = named(&blocks, "Leaf");
    // A 7 ft door has four sections of about 21 in.
    assert_eq!(sections.len(), 4);
    let wall = &plan.walls[0];
    let hole = plan.hole(&door).unwrap();
    let (low, high) = bounds(sections.iter().flat_map(|s| points(s)));
    // Wider than the hole (it covers its jambs), and from its foot to
    // over its head.
    assert!(
        low.x < 10.0 - 3.9 + 0.3 && high.x > 10.0 + 3.9 - 0.3,
        "{low} {high}"
    );
    assert!(low.y < 0.3 && high.y > hole.top - 0.4, "{low} {high}");
    // Behind the wall's inside face, about 2 in thick with its panels.
    assert!(low.z > wall.thickness / 2.0, "{low}");
    assert!(high.z - low.z < 0.3, "{low} {high}");
    // Upright, stacked edge to edge.
    let mut heights: Vec<(f32, f32)> = sections
        .iter()
        .map(|s| {
            let (l, h) = bounds(points(s));
            (l.y, h.y)
        })
        .collect();
    heights.sort_by(|a, b| a.0.total_cmp(&b.0));
    for pair in heights.windows(2) {
        assert!((pair[1].0 - pair[0].1).abs() < 0.01, "{heights:?}");
    }
    // A rubber seal under the bottom one, a lift handle outside it.
    let seal = named(&blocks, "Seal");
    assert_eq!(seal.len(), 1);
    assert!(seal[0].center.y < heights[0].0, "{:?}", seal[0].center);
    let handle = named(&blocks, "Handle");
    assert_eq!(handle.len(), 1);
    assert!(
        handle[0].center.z < low.z + 0.1,
        "outside: {:?}",
        handle[0].center
    );
}

#[test]
fn the_floor_runs_through_a_garage_doorway_with_only_its_seal_on_it() {
    // Cars drive over a garage door's foot: no threshold across it, the
    // jambs down to the floor, and the shut door's rubber seal on it.
    for operation in ["Sectional", "RollUp"] {
        let (plan, door) = garage(&[("Operation", item("PlanDoorOperation", operation))]);
        let blocks = blocks_at(&plan, &door, 0.0);
        assert!(named(&blocks, "Threshold").is_empty(), "{operation}");
        let jambs: Vec<_> = named(&blocks, "Frame")
            .into_iter()
            .filter(|b| b.size.y > 3.0)
            .collect();
        assert_eq!(jambs.len(), 2, "{operation}");
        for jamb in jambs {
            let foot = jamb.center.y - jamb.size.y / 2.0;
            assert!(foot.abs() < 0.01, "{operation} jamb from {foot}");
        }
    }
    // The wall under it is the floor's concrete running through, not
    // the wall's brick or plaster.
    let (plan, door) = garage(&[]);
    let walls = wall_blocks(&plan, &Layout::of(&plan), 0);
    let under: Vec<_> = walls
        .iter()
        .filter(|b| b.name == "Wall" && (b.center.x - 10.0).abs() < 0.5 && b.center.y < 0.0)
        .collect();
    assert_eq!(under.len(), 1, "{under:?}");
    let Look::Part { material, .. } = &under[0].look else {
        panic!("{:?}", under[0].look);
    };
    assert_eq!(*material, axcenity_core::Material::Concrete);
    let blocks = blocks_at(&plan, &door, 0.0);
    let seal = named(&blocks, "Seal")[0];
    let foot = seal.center.y - seal.size.y / 2.0;
    assert!(foot.abs() < 0.01, "the seal stands on the floor: {foot}");
}

#[test]
fn its_panels_are_raised_on_the_outside_short_long_or_none() {
    for (style, panels) in [("ShortPanel", 4), ("LongPanel", 2), ("Flush", 0)] {
        let (plan, door) = garage(&[("GarageStyle", item("PlanGarageStyle", style))]);
        let blocks = blocks_at(&plan, &door, 0.0);
        let section = named(&blocks, "Leaf")[0];
        let points = points(section);
        let (low, high) = bounds(points.iter().copied());
        // The slab's outside face; what's proud of it is its panels.
        let face = high.z - 0.15;
        let mut proud: Vec<f32> = points
            .iter()
            .filter(|p| p.z < face - 0.005)
            .map(|p| p.x)
            .collect();
        proud.sort_by(f32::total_cmp);
        proud.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        // Each panel's raised face starts and ends somewhere along the
        // section (its bevels run down to the slab).
        assert_eq!(proud.len(), panels * 2, "{style}: {low} {high} {proud:?}");
    }
}

#[test]
fn opening_it_rides_its_sections_up_round_the_curve_and_back_under_the_ceiling() {
    let (plan, door) = garage(&[]);
    let wall = &plan.walls[0];
    let hole = plan.hole(&door).unwrap();
    let shut = blocks_at(&plan, &door, 0.0);
    let open = blocks_at(&plan, &door, 1.0);
    // The same parts however far open, so the door rig moves them.
    for t in [0.25, 0.5, 0.75] {
        let blocks = blocks_at(&plan, &door, t);
        assert_eq!(blocks.len(), shut.len(), "at {t}");
        let names: Vec<_> = blocks.iter().map(|b| b.name).collect();
        assert_eq!(names, shut.iter().map(|b| b.name).collect::<Vec<_>>());
    }
    assert_eq!(open.len(), shut.len());
    let sections = named(&open, "Leaf");
    let (low, high) = bounds(sections.iter().flat_map(|s| points(s)));
    // Clear of the doorway, under the ceiling, back into the room.
    assert!(low.y > hole.top - 0.2, "{low}");
    assert!(high.y < wall.height, "{high}");
    assert!(high.z > 6.0, "{high}");
    // Lying back: the last ones flat, their outside face up.
    let last = sections.last().unwrap();
    let up = last.rotation * Vec3::Y;
    assert!(up.y.abs() < 0.05 && up.z > 0.95, "{up}");
    let (l, h) = bounds(points(last));
    assert!(h.y - l.y < 0.3, "flat: {l} {h}");
    // The tracks stay put.
    let tracks = |blocks: &[Block]| -> Vec<Vec3> {
        named(blocks, "Track").iter().map(|b| b.center).collect()
    };
    assert_eq!(tracks(&shut), tracks(&open));
}

#[test]
fn its_sections_stay_hinged_edge_to_edge_round_the_curve() {
    let (plan, door) = garage(&[]);
    for t in [0.2, 0.45, 0.7] {
        let blocks = blocks_at(&plan, &door, t);
        let sections = named(&blocks, "Leaf");
        // Each section's outside face's bottom and top edges, through the
        // middle of the door.
        let edges: Vec<(Vec3, Vec3)> = sections
            .iter()
            .map(|s| {
                let up = s.rotation * Vec3::Y;
                let out = s.rotation * Vec3::Z;
                let points = points(s);
                let along = |p: &Vec3| (*p - s.center).dot(up);
                let foot = points.iter().map(along).fold(f32::MAX, f32::min);
                let head = points.iter().map(along).fold(f32::MIN, f32::max);
                let middle = Vec3::new(10.0, s.center.y, s.center.z);
                let face = points
                    .iter()
                    .map(|p| (*p - s.center).dot(out))
                    .fold(f32::MAX, f32::min);
                (
                    middle + up * foot + out * face,
                    middle + up * head + out * face,
                )
            })
            .collect();
        for pair in edges.windows(2) {
            let gap = pair[0].1.distance(pair[1].0);
            assert!(
                gap < 0.1,
                "at {t}: {gap} between {:?} and {:?}",
                pair[0],
                pair[1]
            );
        }
    }
}

#[test]
fn a_garage_doors_tracks_run_up_its_sides_round_and_back_level() {
    let (plan, door) = garage(&[]);
    let blocks = blocks_at(&plan, &door, 0.0);
    let tracks = named(&blocks, "Track");
    // Up, round in eight pieces and back, on each side, each piece a
    // channel: a web and two flanges.
    assert_eq!(tracks.len(), 2 * 10 * 3);
    let sections = named(&blocks, "Leaf");
    let (low, high) = bounds(sections.iter().flat_map(|s| points(s)));
    for track in &tracks {
        let side = track.center.x;
        assert!(side < low.x || side > high.x, "beside the door: {side}");
    }
    // The spring's tube over the head, against the wall.
    let springs = named(&blocks, "Spring");
    // Its shaft, three bearing plates, the coil and its two cones.
    assert_eq!(springs.len(), 7);
    assert!(springs.iter().all(|s| s.center.y > high.y), "{springs:?}");
}

#[test]
fn under_a_low_ceiling_its_tracks_curve_tighter_to_keep_under_it() {
    let (mut plan, door) = garage(&[]);
    plan.walls[0].height = 7.0;
    for t in [0.0, 1.0] {
        let blocks = blocks_at(&plan, &door, t);
        for block in named(&blocks, "Track")
            .iter()
            .chain(&named(&blocks, "Leaf"))
        {
            let top = block.center.y + (block.rotation * block.size / 2.0).abs().y;
            assert!(top <= 7.0 + 0.05, "{} at {t}: {top}", block.name);
        }
    }
}

#[test]
fn a_garage_doors_window_row_is_lights_in_its_top_section() {
    let (plan, door) = garage(&[("GarageWindows", Value::Bool(true))]);
    let blocks = blocks_at(&plan, &door, 0.0);
    let glass = named(&blocks, "Glass");
    assert_eq!(glass.len(), 4, "one to each short panel's place");
    // A long panel door's lights are long, one to each of its panels.
    let (plan, door) = garage(&[
        ("GarageWindows", Value::Bool(true)),
        ("GarageStyle", item("PlanGarageStyle", "LongPanel")),
    ]);
    assert_eq!(named(&blocks_at(&plan, &door, 0.0), "Glass").len(), 2);
    let sections = named(&blocks, "Leaf");
    let top = sections
        .iter()
        .map(|s| bounds(points(s)))
        .max_by(|a, b| a.0.y.total_cmp(&b.0.y))
        .unwrap();
    for light in &glass {
        assert!(
            light.center.y > top.0.y && light.center.y < top.1.y,
            "{:?}",
            light.center
        );
        assert!(light.size.x > 1.0 && light.size.y > 0.5, "{:?}", light.size);
    }
    // Without it, none.
    let (plan, door) = garage(&[]);
    assert!(named(&blocks_at(&plan, &door, 0.0), "Glass").is_empty());
    // And the lights ride up with their section.
    let (plan, door) = garage(&[("GarageWindows", Value::Bool(true))]);
    let open = blocks_at(&plan, &door, 1.0);
    assert!(named(&open, "Glass").iter().all(|g| g.center.z > 2.0));
}

#[test]
fn the_garage_door_preset_is_sectional() {
    let preset = PRESETS.iter().find(|p| p.name == "Garage Door").unwrap();
    assert_eq!(preset.operation.name(), "Sectional");
}

#[test]
fn in_play_a_garage_door_opens_its_sections_in_place() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Width", Value::Number(7.8)),
        ("Height", Value::Number(6.1)),
        ("Offset", Value::Number(10.0)),
        ("Operation", item("PlanDoorOperation", "Sectional")),
        ("GarageWindows", Value::Bool(true)),
    ] {
        world.set_property(door, name, value).unwrap();
    }
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let parts = |world: &World| -> Vec<(axcenity_core::InstanceId, Vec3)> {
        world
            .get(door)
            .unwrap()
            .children()
            .iter()
            .map(|&id| (id, v3_of(world.get(id).unwrap(), "Position")))
            .collect()
    };
    let shut = parts(&world);
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    let frames = ((DOOR_SECONDS + 0.1) * 60.0).round() as usize;
    for _ in 0..frames {
        assert!(generators.update(&mut world, &assets()).is_empty());
        generators.swing_doors(&mut world, 1.0 / 60.0);
    }
    let open = parts(&world);
    // The same parts, moved.
    assert_eq!(
        shut.iter().map(|p| p.0).collect::<Vec<_>>(),
        open.iter().map(|p| p.0).collect::<Vec<_>>()
    );
    assert!(shut.iter().zip(&open).any(|(a, b)| a.1.distance(b.1) > 3.0));
}

#[test]
fn inside_its_sections_are_hinged_and_roll_in_their_tracks_on_a_hung_spring() {
    let (plan, door) = garage(&[]);
    let wall = &plan.walls[0];
    let shut = blocks_at(&plan, &door, 0.0);
    let sections = named(&shut, "Leaf");
    let (low, high) = bounds(sections.iter().flat_map(|s| points(s)));
    // Painted steel in its own colour, not a mirror of the room.
    let Look::Swept(steel) = &sections[0].look else {
        panic!()
    };
    assert!(steel.dull);
    // A hinge at each end of each of the three joints and middle ones
    // between (an 8 wide door has three), a bracket at each end of the
    // bottom and top edges: all on the sections' inside face.
    let hinges = named(&shut, "Hinge");
    assert_eq!(hinges.len(), 3 * (2 + 3));
    let brackets = named(&shut, "Bracket");
    assert_eq!(brackets.len(), 4);
    for piece in hinges.iter().chain(&brackets) {
        let (l, h) = bounds(corners(piece));
        assert!(
            l.z > high.z - 0.03 && l.z < high.z + 0.01,
            "{}: {l} {h}",
            piece.name
        );
        assert!(
            l.x >= low.x - 0.01 && h.x <= high.x + 0.01,
            "{}: {l} {h}",
            piece.name
        );
    }
    // The middle hinges sit across a joint between two sections.
    let mut joints: Vec<f32> = sections.iter().map(|s| bounds(points(s)).1.y).collect();
    joints.pop();
    for hinge in hinges.iter().filter(|h| h.size.x > 0.15) {
        assert!(
            joints.iter().any(|j| (hinge.center.y - j).abs() < 0.01),
            "{:?} not on a joint of {joints:?}",
            hinge.center
        );
    }
    // A roller (its wheel and stem) at every joint and edge on each side,
    // its wheel between its track's flanges however far open.
    for t in [0.0, 0.3, 0.6, 1.0] {
        let blocks = blocks_at(&plan, &door, t);
        let rollers = named(&blocks, "Roller");
        assert_eq!(rollers.len(), 2 * 2 * 5, "at {t}");
        let flanges: Vec<_> = named(&blocks, "Track")
            .into_iter()
            .filter(|b| b.size.x > 0.05)
            .collect();
        for wheel in rollers.iter().filter(|r| r.size.y > 0.05) {
            let inside = flanges.iter().any(|f| {
                let local = f.rotation.inverse() * (wheel.center - f.center);
                local.x.abs() < f.size.x / 2.0
                    && local.y.abs() < f.size.y / 2.0 + 0.05
                    && local.z.abs() < 0.12
            });
            assert!(
                inside,
                "at {t}: a wheel at {} is off its track",
                wheel.center
            );
            assert!(
                wheel.center.x < low.x || wheel.center.x > high.x,
                "{}",
                wheel.center
            );
        }
    }
    // The level tracks hang from the ceiling; a crossbar joins them.
    let hangers = named(&shut, "Hanger");
    assert_eq!(hangers.len(), 2 * 2 + 1);
    for hanger in &hangers {
        let top = hanger.center.y + hanger.size.y / 2.0;
        assert!((top - wall.height).abs() < 0.07, "{hanger:?}");
    }
    // A cable drum at each end of the spring's shaft, and a lift cable
    // from each down to the bottom bracket, shut or open.
    assert_eq!(named(&shut, "Drum").len(), 2);
    for t in [0.0, 1.0] {
        let blocks = blocks_at(&plan, &door, t);
        let cables = named(&blocks, "Cable");
        assert_eq!(cables.len(), 2);
        let feet: Vec<Vec3> = named(&blocks, "Bracket")[..2]
            .iter()
            .map(|b| b.center)
            .collect();
        for cable in cables {
            let end = cable.center - cable.rotation * Vec3::Y * (cable.size.y / 2.0);
            let near = feet
                .iter()
                .map(|f| end.distance(*f))
                .fold(f32::MAX, f32::min);
            assert!(near < 0.35, "at {t}: {end} vs {feet:?}");
        }
    }
}

/// A box block's eight corners, on the plan.
fn corners(block: &Block) -> Vec<Vec3> {
    let half = block.size / 2.0;
    (0..8)
        .map(|i| {
            let s = Vec3::new(
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            );
            block.center + block.rotation * (half * s)
        })
        .collect()
}

#[test]
fn a_garage_doors_trim_is_a_slim_mould_in_its_own_colour() {
    let white = Value::Color3(axcenity_core::Color3::new(0.92, 0.92, 0.9));
    let (plan, door) = garage(&[("LeafColor", white)]);
    let blocks = blocks_at(&plan, &door, 0.0);
    let hole = plan.hole(&door).unwrap();
    let casings = named(&blocks, "Casing");
    assert_eq!(casings.len(), 2, "one each face");
    for casing in &casings {
        let (low, high) = bounds(points(casing));
        // Reaching only a little past the hole, and standing a little
        // proud of the wall.
        assert!(
            low.x > hole.from - 0.12 && high.x < hole.to + 0.12,
            "{low} {high}"
        );
        let proud = (high.z - low.z).min(10.0);
        assert!(proud < 0.06, "{proud}");
        let Look::Swept(swept) = &casing.look else {
            panic!()
        };
        assert_eq!(swept.color, axcenity_core::Color3::new(0.92, 0.92, 0.9));
    }
    for jamb in named(&blocks, "Frame") {
        let Look::Part { color, .. } = &jamb.look else {
            panic!()
        };
        assert_eq!(*color, axcenity_core::Color3::new(0.92, 0.92, 0.9));
    }
    // A house door keeps its deep moulding.
    let (plan, door) = garage(&[
        ("Operation", item("PlanDoorOperation", "Hinged")),
        ("Width", Value::Number(2.95)),
    ]);
    let blocks = blocks_at(&plan, &door, 0.0);
    let hole = plan.hole(&door).unwrap();
    let (low, _) = bounds(points(named(&blocks, "Casing")[0]));
    assert!(low.x < hole.from - 0.2, "{low}");
}

/// The sedan's body (`vehicles::sedan`): its widest, with 10 cm a side
/// for door mirrors (it has none yet), and its tallest, in units.
fn sedan_size() -> (f32, f32) {
    let mesh = crate::vehicles::sedan::body();
    let (low, high) = bounds(
        mesh.bodies
            .iter()
            .flat_map(|(_, body)| body.positions.iter().map(|&p| Vec3::from(p))),
    );
    ((high.x - low.x + 0.2) / 0.35, high.y / 0.35)
}

#[test]
fn a_sedan_drives_through_an_open_garage_door() {
    let (car_wide, car_tall) = sedan_size();
    for (width, cars) in [(7.8, 1), (13.9, 2)] {
        let (plan, door) = garage(&[("Width", Value::Number(width))]);
        let hole = plan.hole(&door).unwrap();
        let open = blocks_at(&plan, &door, 1.0);
        // Between the jambs, and under whatever of the door and its
        // hardware is over the doorway once it's open.
        let jambs: Vec<_> = named(&open, "Frame")
            .into_iter()
            .filter(|b| b.size.y > 3.0)
            .collect();
        let clear_from = jambs
            .iter()
            .map(|b| b.center.x + b.size.x / 2.0)
            .fold(f32::MAX, f32::min);
        let clear_to = jambs
            .iter()
            .map(|b| b.center.x - b.size.x / 2.0)
            .fold(f32::MIN, f32::max);
        let clear_wide = clear_to - clear_from;
        let over = open
            .iter()
            .filter(|b| !matches!(b.name, "Casing"))
            .filter(|b| {
                let x = b.center.x;
                x > clear_from && x < clear_to
            })
            .map(|b| b.center.y - (b.rotation * b.size / 2.0).abs().y)
            .filter(|&y| y > 0.5)
            .fold(hole.top, f32::min);
        // A 9 ft door leaves a family car with its mirrors out about 28
        // cm a side, a 16 ft one two of them side by side 20 cm apart,
        // and 65 cm over the roof.
        let room = (clear_wide - car_wide * cars as f32) / (cars + 1) as f32;
        assert!(room > 0.15 / 0.35, "{width}: {room} units a side");
        assert!(
            over - car_tall > 0.5 / 0.35,
            "{width}: {over} over a {car_tall} car"
        );
    }
}
