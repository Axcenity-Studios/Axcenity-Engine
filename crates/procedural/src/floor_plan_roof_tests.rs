//! World building stage 4: a PlanRoof over any outline. The slopes of a
//! hip or gable roof are the outline's straight skeleton: every point of a
//! slope is as high as it is far in from its own wall, and the slopes
//! cover the whole outline once.

use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, World};
use glam::Vec2;

use crate::floor_plan::{Slope, gable_ends, slopes};
use crate::floor_plan_tests::{floor_plan, make, parts, square, wall};

fn outline(points: &[(f32, f32)]) -> Vec<Vec2> {
    points.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
}

fn rectangle() -> Vec<Vec2> {
    outline(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)])
}

fn l_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 10.0),
        (10.0, 10.0),
        (10.0, 20.0),
        (0.0, 20.0),
    ])
}

fn u_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 20.0),
        (20.0, 20.0),
        (20.0, 8.0),
        (10.0, 8.0),
        (10.0, 20.0),
        (0.0, 20.0),
    ])
}

fn t_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 8.0),
        (19.0, 8.0),
        (19.0, 24.0),
        (11.0, 24.0),
        (11.0, 8.0),
        (0.0, 8.0),
    ])
}

/// An odd shape: a slanted side and a notch.
fn odd_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (26.0, 3.0),
        (24.0, 18.0),
        (15.0, 12.0),
        (9.0, 19.0),
        (-2.0, 14.0),
    ])
}

fn signed_area(triangle: &[(Vec2, f32); 3]) -> f32 {
    let [a, b, c] = triangle.map(|(p, _)| p);
    (b - a).perp_dot(c - a) / 2.0
}

/// Every corner of every slope is as far in from its own edge as it is
/// high; the sloping faces cover the outline once, all facing up.
fn check(outline: &[Vec2], speeds: &[f32], made: &[Slope]) {
    let n = outline.len();
    assert!(!made.is_empty());
    let mut covered = 0.0;
    for (triangle, edge) in made {
        let (a, b) = (outline[*edge], outline[(*edge + 1) % n]);
        let normal = (b - a).normalize().perp();
        for (p, t) in triangle {
            let inwards = (*p - a).dot(normal);
            assert!(
                (inwards - t * speeds[*edge]).abs() < 1e-2,
                "edge {edge}: {p} is {inwards} in at {t}"
            );
            assert!(*t >= -1e-4, "{t}");
        }
        let area = signed_area(triangle);
        assert!(area > -1e-3, "edge {edge}: {triangle:?} faces down");
        covered += area;
    }
    let whole = crate::building::area(outline) / 2.0;
    assert!(
        (covered - whole).abs() < whole * 1e-3,
        "{covered} of {whole}"
    );
}

fn highest(made: &[Slope]) -> f32 {
    made.iter()
        .flat_map(|(triangle, _)| triangle.iter().map(|(_, t)| *t))
        .fold(0.0, f32::max)
}

#[test]
fn a_hip_roof_on_a_rectangle_rises_to_a_ridge_down_its_middle() {
    let outline = rectangle();
    let made = slopes(&outline, &[1.0; 4]);
    check(&outline, &[1.0; 4], &made);
    assert!((highest(&made) - 5.0).abs() < 1e-3);
    // The ridge runs from 5 to 15 along the middle.
    let ridge: Vec<Vec2> = made
        .iter()
        .flat_map(|(triangle, _)| triangle.iter())
        .filter(|(_, t)| (*t - 5.0).abs() < 1e-3)
        .map(|(p, _)| *p)
        .collect();
    for p in &ridge {
        assert!((p.y - 5.0).abs() < 1e-3 && p.x > 4.99 && p.x < 15.01, "{p}");
    }
    assert!(ridge.iter().any(|p| (p.x - 5.0).abs() < 1e-3));
    assert!(ridge.iter().any(|p| (p.x - 15.0).abs() < 1e-3));
}

#[test]
fn hip_roofs_cover_l_t_u_and_odd_outlines() {
    for (name, outline, high) in [
        ("L", l_shape(), 5.0),
        ("T", t_shape(), 4.0),
        ("U", u_shape(), 5.0),
        ("odd", odd_shape(), 0.0),
    ] {
        let speeds = vec![1.0; outline.len()];
        let made = slopes(&outline, &speeds);
        check(&outline, &speeds, &made);
        if high > 0.0 {
            assert!(
                (highest(&made) - high).abs() < 1e-2,
                "{name}: {}",
                highest(&made)
            );
        }
    }
}

#[test]
fn a_gable_roof_stands_still_over_the_short_ends() {
    let outline = rectangle();
    let ends = gable_ends(&outline);
    assert_eq!(ends, [false, true, false, true]);
    let speeds: Vec<f32> = ends.iter().map(|&e| if e { 0.0 } else { 1.0 }).collect();
    let made = slopes(&outline, &speeds);
    check(&outline, &speeds, &made);
    // The ridge runs the whole length, end to end.
    let ridge: Vec<f32> = made
        .iter()
        .flat_map(|(triangle, _)| triangle.iter())
        .filter(|(_, t)| (*t - 5.0).abs() < 1e-3)
        .map(|(p, _)| p.x)
        .collect();
    assert!(ridge.iter().any(|x| x.abs() < 1e-3));
    assert!(ridge.iter().any(|x| (x - 20.0).abs() < 1e-3));
    // A square has two ends, opposite each other.
    let square = outline_of_square();
    assert_eq!(gable_ends(&square), [true, false, true, false]);
    // An L's two arm ends.
    assert_eq!(
        gable_ends(&l_shape()),
        [false, true, false, false, true, false]
    );
    // An L whose main wing's side runs only to the inside corner, shorter
    // than the wing is wide: still a gable at that wing's end.
    let stubby = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 11.0),
        (5.0, 11.0),
        (5.0, 6.0),
        (0.0, 6.0),
    ]
    .map(|(x, z)| Vec2::new(x, z));
    assert_eq!(
        gable_ends(&stubby),
        [false, false, true, false, false, true]
    );
}

fn outline_of_square() -> Vec<Vec2> {
    outline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)])
}

fn roof(world: &mut World, plan: InstanceId, shape: &str) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            id,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: shape.to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

#[test]
fn every_roof_shape_stands_on_the_walls_and_reaches_past_them() {
    let rise = 30f32.to_radians().tan();
    // 20 x 20 to the walls' middles, 1 thick: 21 across outside; a shed
    // rises on past its high wall by the overhang.
    for (shape, top) in [
        ("Flat", 10.5),
        ("Shed", 10.0 + 22.0 * rise),
        ("Gable", 10.0 + 10.5 * rise),
        ("Hip", 10.0 + 10.5 * rise),
    ] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, shape);
        make(&mut world);
        let made = parts(&world, &[id]);
        assert!(made.iter().any(|(name, ..)| name == "Roof"), "{shape}");
        // Nothing lower than the eaves, an overhang (1) below the walls'
        // tops, nor higher than the ridge (the roof itself: downspouts
        // run down the walls).
        let lowest = 10.0 - if shape == "Flat" { 0.0 } else { rise } - 0.6;
        for (name, center, ..) in made.iter().filter(|(n, ..)| n == "Roof" || n == "Gable") {
            assert!(
                center.y > lowest && center.y < top + 0.5,
                "{shape} {name}: {center}"
            );
        }
        let highest = made.iter().map(|(_, c, ..)| c.y).fold(0.0, f32::max);
        // (A part's middle is half way up its slope at most.)
        assert!(
            highest > 10.0 + (top - 10.0) * 0.4,
            "{shape}: {highest} of {top}"
        );
        // Out past the walls by the overhang: a flat roof is one slab 23
        // across.
        let far = made
            .iter()
            .map(|(_, c, s, _)| {
                if shape == "Flat" {
                    c.x + s.x / 2.0
                } else {
                    c.x
                }
            })
            .fold(0.0, f32::max);
        let past = if shape == "Flat" { 21.49 } else { 20.5 };
        assert!(far > past, "{shape}: {far}");
        // Only gable and shed roofs fill their walls up.
        let filled = made.iter().any(|(name, ..)| name == "Gable");
        assert_eq!(filled, shape == "Gable" || shape == "Shed", "{shape}");
    }
}

#[test]
fn a_roof_follows_an_l_shaped_plan() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (from, to) in [
        ((0.0, 0.0), (20.0, 0.0)),
        ((20.0, 0.0), (20.0, 10.0)),
        ((20.0, 10.0), (10.0, 10.0)),
        ((10.0, 10.0), (10.0, 20.0)),
        ((10.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
        // An inside wall doesn't change the roof.
        ((0.0, 10.0), (10.0, 10.0)),
    ] {
        wall(&mut world, plan, from, to);
    }
    let id = roof(&mut world, plan, "Hip");
    make(&mut world);
    let made = parts(&world, &[id]);
    // Nothing over the L's missing corner (a splash block on the ground
    // there is under a downspout, and the gutter's hangers along the eave
    // there reach out past it).
    for (name, center, ..) in &made {
        if !name.starts_with("SplashBlock") && name != "GutterHanger" {
            assert!(!(center.x > 11.5 && center.z > 11.5), "{name} {center}");
        }
    }
    assert!(made.len() > 20, "{}", made.len());
}

#[test]
fn a_gable_roof_runs_on_past_its_ends_as_far_as_its_eaves() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let id = roof(&mut world, plan, "Gable");
    make(&mut world);
    let made = parts(&world, &[id]);
    let named = |name: &str| -> Vec<_> { made.iter().filter(|(n, ..)| n == name).collect() };
    // 21 across outside and an overhang of 1 all round: its slopes and
    // eaves cover 23 x 23 on the plan, 0.5 thick along the slope, but for
    // the sliver each slope's slab gives up along the ridge to end on its
    // upright plane (half of 0.5 by 0.5 tan 30° each, 23 long).
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let made_roof = read.roofs.iter().find(|r| r.id == id).unwrap();
    let roof: f32 =
        crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made_roof), made_roof)
            .iter()
            .filter(|b| b.name == "Roof")
            .map(crate::floor_plan::roof_slabs::volume)
            .sum();
    let pitch = 30f32.to_radians();
    let expected = 0.5 * 23.0 * 23.0 / pitch.cos() - 2.0 * 0.5 * 0.5 * 0.5 * pitch.tan() * 23.0;
    assert!((roof - expected).abs() < 0.5, "{roof} of {expected}");
    // The walled-up ends stay over the walls (edges 0 and 2: z 0 and 20),
    // in two halves a wall's quarter out and in from its middle: the
    // outside finish outside, the room's inside.
    for (name, out) in [("Gable", 0.25), ("GableInside", -0.25)] {
        let halves = named(name);
        assert!(!halves.is_empty(), "{name}");
        for (_, center, ..) in halves {
            assert!(
                (center.z + out).abs() < 0.01 || (center.z - 20.0 - out).abs() < 0.01,
                "{name} {center}"
            );
        }
    }
}

#[test]
fn a_lower_wing_has_its_own_roof_on_its_lower_walls() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // A house 20 x 20 and a wing 10 deep along its front, its outside
    // walls 7 high, the house's 10.
    for (from, to, height) in [
        ((0.0, 0.0), (20.0, 0.0), 0.0),
        ((20.0, 0.0), (20.0, 20.0), 0.0),
        ((20.0, 20.0), (0.0, 20.0), 0.0),
        ((0.0, 20.0), (0.0, 0.0), 0.0),
        ((0.0, 0.0), (0.0, -10.0), 7.0),
        ((0.0, -10.0), (20.0, -10.0), 7.0),
        ((20.0, -10.0), (20.0, 0.0), 7.0),
    ] {
        let id = wall(&mut world, plan, from, to);
        if height > 0.0 {
            world
                .set_property(id, "Height", Value::Number(height))
                .unwrap();
        }
    }
    let house = crate::floor_plan_tests::room(&mut world, plan, (10.0, 10.0));
    let wing = crate::floor_plan_tests::room(&mut world, plan, (10.0, -5.0));
    let main_roof = roof(&mut world, plan, "Hip");
    let wing_roof = roof(&mut world, plan, "Gable");
    world
        .set_property(wing, "Roof", Value::Instance(Some(wing_roof)))
        .unwrap();
    let _ = house;
    make(&mut world);
    let rise = 30f32.to_radians().tan();
    let main = parts(&world, &[main_roof]);
    let side = parts(&world, &[wing_roof]);
    assert!(!main.is_empty() && !side.is_empty());
    // The main roof covers the house alone, from its 10 high walls (its
    // slopes: downspouts run down the walls).
    let slopes = |made: &Vec<(String, glam::Vec3, glam::Vec3, bool)>| -> Vec<_> {
        made.iter()
            .filter(|(n, ..)| n == "Roof" || n == "Gable")
            .cloned()
            .collect()
    };
    let (main, side) = (slopes(&main), slopes(&side));
    for (name, center, ..) in &main {
        assert!(center.z > -2.0, "main {name}: {center}");
        assert!(center.y > 10.0 - rise - 0.6, "main {name}: {center}");
    }
    // The wing's covers the wing, from its 7 high walls, below the house's.
    for (name, center, ..) in &side {
        assert!(center.z < 1.6, "wing {name}: {center}");
        assert!(center.y > 7.0 - rise - 0.6, "wing {name}: {center}");
        assert!(center.y < 7.0 + 5.5 * rise + 0.5, "wing {name}: {center}");
    }
    let lowest = side
        .iter()
        .map(|(_, c, ..)| c.y)
        .fold(f32::INFINITY, f32::min);
    assert!(lowest < 7.5, "{lowest}");
    // With no room of its own the wing's roof would cover the whole plan.
    world
        .set_property(wing, "Roof", Value::Instance(None))
        .unwrap();
    make(&mut world);
    let main = parts(&world, &[main_roof]);
    assert!(
        main.iter().any(|(_, c, ..)| c.z < -3.0),
        "the main roof covers the wing again"
    );
}

#[test]
fn joined_spaces_lose_the_side_they_share() {
    let a = outline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    let b = outline(&[(10.0, 0.0), (20.0, 0.0), (20.0, 10.0), (10.0, 10.0)]);
    let joined = crate::floor_plan::joined(vec![a, b]);
    assert_eq!(joined.len(), 1);
    let area = crate::building::area(&joined[0]) / 2.0;
    assert!((area - 200.0).abs() < 1e-3, "{area}");
}

/// The swept pieces named `name` `roof` makes: each one's points (its
/// solid's corners) and path, on the plan.
fn swept_named(
    world: &World,
    plan: InstanceId,
    roof: InstanceId,
    name: &str,
) -> Vec<(Vec<glam::Vec3>, Vec<glam::Vec3>, bool)> {
    let read = crate::floor_plan::Plan::of(world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let roof = read.roofs.iter().find(|r| r.id == roof).unwrap();
    crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, roof), roof)
        .into_iter()
        .filter(|b| b.name == name)
        .map(|b| {
            let crate::building::Look::Swept(swept) = &b.look else {
                panic!("{name} is swept: {b:?}");
            };
            let at = |p: &glam::Vec3| b.center + *p;
            let points = swept
                .body
                .positions
                .iter()
                .map(|&p| at(&glam::Vec3::from(p)))
                .collect();
            (points, swept.path.iter().map(at).collect(), swept.closed)
        })
        .collect()
}

/// Sets `roof`'s GutterLayout to AtEveryEnd: a gutter on every eave and a
/// downspout at each end and corner, as houses saved before it keep.
pub(crate) fn at_every_end(world: &mut World, roof: InstanceId) {
    let layout = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofGutterLayout".to_owned(),
        item: "AtEveryEnd".to_owned(),
    });
    world.set_property(roof, "GutterLayout", layout).unwrap();
}

#[test]
fn eaves_get_a_fascia_a_gutter_on_it_and_downspouts_down_the_walls() {
    // 20 x 20 to the walls' middles, 1 thick: the walls' outer faces are
    // at -0.5 and 20.5, the eaves 1 further out.
    // How far past the walls' middles a point is (seen from above).
    let past_faces = |p: glam::Vec3| (-p.x).max(-p.z).max(p.x - 20.0).max(p.z - 20.0);
    // Hip: one fascia and one gutter all the way round, a downspout by
    // each corner.
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    // A downspout by every corner, as before the layout was a choice.
    at_every_end(&mut world, hip);
    let fascia = swept_named(&world, plan, hip, "Fascia");
    assert_eq!(fascia.len(), 1);
    let (points, path, closed) = &fascia[0];
    assert!(*closed && path.len() == 4, "{path:?}");
    // Its path is the eaves' edge, 1.5 past the walls' middles; the board
    // is out past it, never back under the roof.
    for p in path {
        assert!((past_faces(*p) - 1.5).abs() < 1e-3, "{p}");
    }
    for p in points {
        assert!(
            past_faces(*p) > 1.5 - 1e-3 && past_faces(*p) < 1.5 + 0.21,
            "{p}"
        );
    }
    let gutters = swept_named(&world, plan, hip, "Gutter");
    assert_eq!(gutters.len(), 1);
    for p in &gutters[0].0 {
        assert!(
            past_faces(*p) > 1.65 - 1e-3 && past_faces(*p) < 1.65 + 0.61,
            "{p}"
        );
    }
    let spouts = swept_named(&world, plan, hip, "Downspout");
    assert_eq!(spouts.len(), 4);
    for (points, path, _) in &spouts {
        // From the gutter's bottom down to the ground beside the wall.
        let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(low < 0.5 && low > 0.0, "{low}");
        // Down the wall 0.09 off its face, then kicked out 0.35 from it
        // and down at 45°, its mouth's lowest edge 0.2 over the splash
        // block's channel (0.05 over the ground).
        let (foot, outlet) = (path[path.len() - 2], path[path.len() - 1]);
        assert!((past_faces(foot) - 0.59).abs() < 1e-3, "{foot}");
        assert!((past_faces(outlet) - 0.94).abs() < 1e-3, "{outlet}");
        let mouth = 0.25 + 0.145 / 2.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!((outlet.y - mouth).abs() < 1e-3, "{outlet}");
        assert!((foot.y - outlet.y - 0.35).abs() < 1e-3, "45°: {foot}");
        let above = path[path.len() - 3];
        assert!((above.x - foot.x).abs() < 1e-4 && (above.z - foot.z).abs() < 1e-4);
        // Out of the gutter straight down past the fascia's foot (0.8 under
        // the roof's top at the eaves), only then back to the wall at 45°,
        // tucked under the eaves.
        let (outlet_top, bend) = (path[0], path[1]);
        assert!((outlet_top.x - bend.x).abs() < 1e-4 && (outlet_top.z - bend.z).abs() < 1e-4);
        let fascia_top = fascia[0].1[0].y;
        assert!(bend.y < fascia_top - 0.8 - 0.11, "{bend} {fascia_top}");
        let back = glam::Vec2::new(bend.x - above.x, bend.z - above.z).length();
        assert!(
            (bend.y - above.y - back).abs() < 1e-3,
            "45°: {bend} {above}"
        );
        // A rectangular pipe, 0.145 deep out from the wall (its back just
        // off the wall's face) where it runs straight down it, from the
        // top of its foot's round bend (0.25 round, so about 0.1 up).
        let run: Vec<f32> = points
            .iter()
            .filter(|p| p.y > foot.y + 0.09 && p.y < foot.y + 0.2)
            .map(|p| past_faces(*p))
            .collect();
        let (back, front) = (
            run.iter().copied().fold(f32::MAX, f32::min),
            run.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!(
            (back - 0.5175).abs() < 1e-3 && (front - 0.6625).abs() < 1e-3,
            "{back} {front}"
        );
        // The pipe is its full width (0.22 across) where it bends out at
        // its foot, never pinched to a point there.
        let out = (outlet - foot).with_y(0.0).normalize();
        let along_wall = glam::Vec3::Y.cross(out);
        let elbow: Vec<f32> = points
            .iter()
            .filter(|p| (p.y - foot.y).abs() < 0.3 && (**p - foot).length() < 0.5)
            .map(|p| (*p - foot).dot(along_wall))
            .collect();
        let across = elbow.iter().copied().fold(f32::MIN, f32::max)
            - elbow.iter().copied().fold(f32::MAX, f32::min);
        assert!((across - 0.22).abs() < 0.02, "{across}");
    }
    // A splash block under each, on the ground out from the wall.
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == hip).unwrap();
    let blocks = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made);
    let splashes: Vec<_> = blocks.iter().filter(|b| b.name == "SplashBlock").collect();
    assert_eq!(splashes.len(), 4);
    for block in &splashes {
        // Level ground: a trough, its channel 0.05 over it between sides
        // 0.1 higher, from 0.2 out (an end closes it against the wall) to
        // 2.05 out, its middle under the pipe.
        assert!(
            (block.center.y + block.size.y / 2.0 - 0.15).abs() < 1e-3,
            "{block:?}"
        );
        let at = glam::Vec3::new(block.center.x, 0.0, block.center.z);
        assert!((past_faces(at) - 1.625).abs() < 1e-3, "{at}");
        let crate::building::Look::Swept(swept) = &block.look else {
            panic!("swept");
        };
        for p in &swept.path {
            assert!((block.center.y + p.y - 0.05).abs() < 1e-3, "{p}");
        }
        let under = spouts.iter().any(|(_, path, _)| {
            let mouth = path[path.len() - 1];
            let (from, to) = (block.center + swept.path[0], block.center + swept.path[1]);
            let line = (to - from).normalize();
            let along = (mouth - from).dot(line);
            let off = (mouth - from - line * along).with_y(0.0).length();
            along > 0.0 && along < 0.5 && off < 1e-3
        });
        assert!(under, "a mouth over the channel's wall end, on its middle");
    }
    assert_eq!(
        blocks.iter().filter(|b| b.name == "SplashBlockEnd").count(),
        4
    );
    world
        .set_property(hip, "SplashBlocks", Value::Bool(false))
        .unwrap();
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let made = read.roofs.iter().find(|r| r.id == hip).unwrap();
    assert!(
        crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made)
            .iter()
            .all(|b| b.name != "SplashBlock")
    );
    // Gable: no eaves over the gable ends, so a fascia and gutter along
    // each of the two long sides, a downspout at each end of each.
    let gable = roof(&mut world, plan, "Gable");
    at_every_end(&mut world, gable);
    world.destroy(hip).unwrap();
    let fascia = swept_named(&world, plan, gable, "Fascia");
    assert_eq!(fascia.len(), 2);
    assert!(
        fascia
            .iter()
            .all(|(_, path, closed)| !closed && path.len() == 2)
    );
    assert_eq!(swept_named(&world, plan, gable, "Gutter").len(), 2);
    assert_eq!(swept_named(&world, plan, gable, "Downspout").len(), 4);
    // At the rakes: each gutter end capped, each fascia running on to be
    // flush with the rake board's face, and the boxed eave's end closed.
    assert_eq!(swept_named(&world, plan, gable, "GutterCap").len(), 4);
    let (_, path, _) = &fascia[0];
    let along = (path[1] - path[0]).normalize();
    let reach = |name: &str| {
        swept_named(&world, plan, gable, name)
            .iter()
            .flat_map(|(points, _, _)| points.iter().map(|p| p.dot(along)).collect::<Vec<_>>())
            .fold((f32::MAX, f32::MIN), |(low, high), x| {
                (low.min(x), high.max(x))
            })
    };
    let (fascia_reach, rake_reach) = (reach("Fascia"), reach("Rake"));
    assert!(
        (fascia_reach.0 - rake_reach.0).abs() < 0.01
            && (fascia_reach.1 - rake_reach.1).abs() < 0.01,
        "{fascia_reach:?} {rake_reach:?}"
    );
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let made = read.roofs.iter().find(|r| r.id == gable).unwrap();
    assert!(
        crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made)
            .iter()
            .any(|b| b.name == "EaveReturn")
    );
    // Off: none. A flat roof without a parapet has a fascia round its
    // edge.
    world
        .set_property(gable, "Gutters", Value::Bool(false))
        .unwrap();
    assert!(swept_named(&world, plan, gable, "Gutter").is_empty());
    assert!(swept_named(&world, plan, gable, "Downspout").is_empty());
    world
        .set_property(gable, "Fascia", Value::Bool(false))
        .unwrap();
    assert!(swept_named(&world, plan, gable, "Fascia").is_empty());
    let flat = roof(&mut world, plan, "Flat");
    world
        .set_property(flat, "Parapet", Value::Number(0.0))
        .unwrap();
    world.destroy(gable).unwrap();
    let fascia = swept_named(&world, plan, flat, "Fascia");
    assert_eq!(fascia.len(), 1);
    assert!(fascia[0].2);
    make(&mut world);
    assert_eq!(
        parts(&world, &[flat])
            .iter()
            .filter(|(n, ..)| n == "Fascia")
            .count(),
        1
    );
}

#[test]
fn boxed_eaves_have_a_level_soffit_back_to_the_walls_and_open_eaves_show_rafter_tails() {
    // How far past the walls' middles a point is (seen from above): the
    // walls' outer faces are 0.5 out, the eaves' edge 1.5.
    let past_faces = |p: glam::Vec3| (-p.x).max(-p.z).max(p.x - 20.0).max(p.z - 20.0);
    let rise = 30f32.to_radians().tan();
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    // Boxed (the default): one level board round a hip roof, from the
    // eaves' edge in to the walls, under the slope.
    let soffits = swept_named(&world, plan, hip, "Soffit");
    assert_eq!(soffits.len(), 1);
    let (points, _, closed) = &soffits[0];
    assert!(*closed);
    let underside_at_edge = 10.0 - rise;
    for p in points {
        let past = past_faces(*p);
        assert!(past > 0.5 - 1e-3 && past < 1.5 + 1e-3, "{p}");
        assert!(p.y < underside_at_edge, "{p}");
        assert!(p.y > underside_at_edge - 0.3, "{p}");
    }
    assert!(swept_named(&world, plan, hip, "Rafter").is_empty());
    // Open: no soffit, a rafter's tail every 2 units along each wall,
    // clear of the corners, sloping down out to the eaves' edge.
    world
        .set_property(
            hip,
            "Eaves",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofEaves".to_owned(),
                item: "Open".to_owned(),
            }),
        )
        .unwrap();
    assert!(swept_named(&world, plan, hip, "Soffit").is_empty());
    make(&mut world);
    let made = parts(&world, &[hip]);
    let rafters: Vec<_> = made.iter().filter(|(n, ..)| n == "Rafter").collect();
    // 21 along each outer face, 1.17 clear of each corner: 10 each.
    assert_eq!(rafters.len(), 40, "{}", rafters.len());
    for (_, center, size, _) in &rafters {
        let past = past_faces(*center);
        assert!(past > 0.5 && past < 1.5, "{center}");
        // Its top against the slope's underside at its middle.
        let underside = 10.0 - (past - 0.5) * rise;
        assert!(
            center.y < underside && center.y > underside - 0.45,
            "{center}"
        );
        assert!(
            (size.x - 1.3 / 30f32.to_radians().cos()).abs() < 0.01,
            "{size}"
        );
    }
    // Plain: neither.
    world
        .set_property(
            hip,
            "Eaves",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofEaves".to_owned(),
                item: "Plain".to_owned(),
            }),
        )
        .unwrap();
    assert!(swept_named(&world, plan, hip, "Soffit").is_empty());
    assert!(swept_named(&world, plan, hip, "Rafter").is_empty());
}

#[test]
fn ridges_and_hips_get_caps_valleys_get_flashing_and_gables_get_rake_boards() {
    let rise = 30f32.to_radians().tan();
    // A square hip roof: four hips up to a point, a cap on each, in two
    // halves (each wing trimmed along its eave at the foot).
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    let caps = swept_named(&world, plan, hip, "RidgeCap");
    assert_eq!(caps.len(), 8);
    for (_, path, closed) in &caps {
        assert!(!closed && path.len() >= 2);
        // From a corner of the walls' outer faces up to the middle, on the
        // roof's top.
        let low = path.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let high = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!(low < 10.7 && high > 10.0 + 10.5 * rise, "{path:?}");
    }
    assert!(swept_named(&world, plan, hip, "Flashing").is_empty());
    assert!(swept_named(&world, plan, hip, "Rake").is_empty());
    // A gable roof: one cap along its ridge, a rake board up and down
    // each gable from eave to eave, out at the rakes' edge.
    let gable = roof(&mut world, plan, "Gable");
    world.destroy(hip).unwrap();
    let caps = swept_named(&world, plan, gable, "RidgeCap");
    assert_eq!(caps.len(), 1);
    let ridge = &caps[0].1;
    let ridge_height = 10.0 + 10.5 * rise;
    assert!(
        ridge
            .iter()
            .all(|p| (p.y - ridge.first().unwrap().y).abs() < 1e-3)
    );
    // Seated 0.01 into the roof, so its wings' edges are under both
    // slopes' tops (no daylight under them) and the wings stand out of
    // them.
    // (The rake boards, on the roof's top, show where its crest is.)
    let crest = ridge[0].y + 0.01;
    assert!(crest > ridge_height, "{ridge:?}");
    let slope_at = |x: f32| crest - (x - 10.0).abs() * rise;
    for side in [-1.0, 1.0] {
        let tips: Vec<f32> = caps[0]
            .0
            .iter()
            .filter(|p| ((p.x - 10.0) * side - 0.4).abs() < 1e-3)
            .map(|p| p.y)
            .collect();
        assert!(!tips.is_empty());
        let (bottom, top) = (
            tips.iter().copied().fold(f32::MAX, f32::min),
            tips.iter().copied().fold(f32::MIN, f32::max),
        );
        let slope = slope_at(10.0 + 0.4 * side);
        assert!(
            bottom < slope - 0.005 && top > slope + 0.05,
            "{bottom} {top} {slope}"
        );
    }
    let rakes = swept_named(&world, plan, gable, "Rake");
    assert_eq!(rakes.len(), 2);
    for (_, path, _) in &rakes {
        // Over a gable end (z 0 or 20), 1.5 out past its middle.
        assert!(
            path.iter()
                .all(|p| (p.z + 1.5).abs() < 1e-3 || (p.z - 21.5).abs() < 1e-3),
            "{path:?}"
        );
        // Eave to ridge to eave: down to the eaves' edge at both feet,
        // each run on a hair level there (its foot cut level).
        assert!(path.len() >= 5, "{path:?}");
        let last = path.len() - 1;
        for (end, level) in [(path[1], path[0]), (path[last - 1], path[last])] {
            assert!(
                (end.x + 1.5).abs() < 1e-3 || (end.x - 21.5).abs() < 1e-3,
                "{end}"
            );
            assert!((level.y - end.y).abs() < 1e-5 && level.distance(end) < 0.01);
        }
        let high = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((high - crest).abs() < 1e-3, "{high} {crest}");
    }
    // Off, none.
    for (name, setting) in [("RidgeCap", "RidgeCaps"), ("Rake", "Fascia")] {
        world
            .set_property(gable, setting, Value::Bool(false))
            .unwrap();
        assert!(swept_named(&world, plan, gable, name).is_empty(), "{name}");
    }
    // An L: a valley into its inside corner gets flashing.
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (from, to) in [
        ((0.0, 0.0), (20.0, 0.0)),
        ((20.0, 0.0), (20.0, 10.0)),
        ((20.0, 10.0), (10.0, 10.0)),
        ((10.0, 10.0), (10.0, 20.0)),
        ((10.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, plan, from, to);
    }
    let hip = roof(&mut world, plan, "Hip");
    let flashing = swept_named(&world, plan, hip, "Flashing");
    // One piece a wing, along one path.
    assert_eq!(flashing.len(), 2);
    assert_eq!(flashing[0].1, flashing[1].1);
    let path = &flashing[0].1;
    // From where the eaves meet out past the walls' inside corner (11.5,
    // 11.5: their outer faces meet at 10.5, 10.5, and the eaves reach 1
    // past them), over that corner, up and in: the valley's whole length.
    let low = path.iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    assert!(
        (low.x - 11.5).abs() < 1e-2 && (low.z - 11.5).abs() < 1e-2,
        "{path:?}"
    );
    assert!(
        path.iter()
            .any(|p| (p.x - 10.5).abs() < 1e-2 && (p.z - 10.5).abs() < 1e-2),
        "{path:?}"
    );
    world
        .set_property(hip, "ValleyFlashing", Value::Bool(false))
        .unwrap();
    assert!(swept_named(&world, plan, hip, "Flashing").is_empty());
}

#[test]
fn over_falling_terrain_downspouts_reach_the_ground_under_them() {
    use crate::floor_plan_foundation_tests::{terrain, terrain_data};
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    // A downspout by every corner, as before the layout was a choice.
    at_every_end(&mut world, hip);
    // Ground at world Y -1 - 0.4 x: under the floor everywhere round it.
    terrain(&mut world, terrain_data(|x| -1.0 - 0.4 * x));
    let mut read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    read.grade =
        crate::floor_plan::Grade::sample(&read, &crate::floor_plan::Grade::terrains(&world))
            .map(std::sync::Arc::new);
    let layout = crate::floor_plan::Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == hip).unwrap();
    let blocks = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made);
    let spouts: Vec<_> = blocks
        .iter()
        .filter(|b| b.name == "Downspout")
        .map(|b| {
            let crate::building::Look::Swept(swept) = &b.look else {
                panic!("swept");
            };
            swept.path.iter().map(|p| b.center + *p).collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(spouts.len(), 4);
    for path in &spouts {
        // Its mouth 0.3 over the higher of the ground under the wall
        // side and under the mouth.
        let (foot, outlet) = (path[path.len() - 2], path[path.len() - 1]);
        let ground = (-1.0 - 0.4 * foot.x).max(-1.0 - 0.4 * outlet.x);
        assert!((outlet.y - ground - 0.3).abs() < 0.02, "{outlet} {ground}");
    }
    // Splash blocks follow the slope: tilted, their channels just over it.
    let splashes: Vec<_> = blocks.iter().filter(|b| b.name == "SplashBlock").collect();
    assert_eq!(splashes.len(), 4);
    for block in splashes {
        let crate::building::Look::Swept(swept) = &block.look else {
            panic!("swept");
        };
        for p in &swept.path {
            let floor = block.center + *p;
            let ground = -1.0 - 0.4 * floor.x;
            assert!((floor.y - ground - 0.05).abs() < 0.05, "{floor} {ground}");
        }
    }
}

#[test]
fn gables_take_the_outside_walls_cladding() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let gable = roof(&mut world, plan, "Gable");
    let gable_looks = |world: &World| -> Vec<_> {
        let read = crate::floor_plan::Plan::of(world, plan).unwrap();
        let layout = crate::floor_plan::Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == gable).unwrap();
        crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made)
            .into_iter()
            .filter(|b| b.name == "Gable")
            .map(|b| match b.look {
                // Over a finished wall a mesh, its texture lined up with
                // the wall's.
                crate::building::Look::Part { material, .. } => material,
                crate::building::Look::Swept(swept) => swept.material,
                other => panic!("a gable is a part or a mesh: {other:?}"),
            })
            .collect()
    };
    // No cladding: the wall's own material (plain walls are matte
    // Plastic).
    let plain = gable_looks(&world);
    assert!(!plain.is_empty());
    assert!(plain.iter().all(|&m| m == axcenity_core::Material::Plastic));
    // Clad in wood siding: so is the gable, up to the rake.
    world
        .set_property(plan, "Cladding", Value::Bool(true))
        .unwrap();
    world
        .set_property(
            plan,
            "CladdingMaterial",
            Value::Material(axcenity_core::Material::WoodPlanks),
        )
        .unwrap();
    let clad = gable_looks(&world);
    assert!(!clad.is_empty());
    assert!(
        clad.iter()
            .all(|&m| m == axcenity_core::Material::WoodPlanks)
    );
}

#[test]
fn a_gable_takes_the_finish_of_the_wall_under_it() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let gable = roof(&mut world, plan, "Gable");
    // Each wall its own outside finish (PlanWall OutsideFinish).
    let finishes = [
        ("Brick", axcenity_core::Material::Brick),
        ("LapSiding", axcenity_core::Material::WoodPlanks),
        ("Fieldstone", axcenity_core::Material::Slate),
        ("Concrete", axcenity_core::Material::Concrete),
    ];
    for (&wall, (finish, _)) in walls.iter().zip(finishes) {
        world
            .set_property(
                wall,
                "OutsideFinish",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanWallFinish".to_owned(),
                    item: finish.to_owned(),
                }),
            )
            .unwrap();
    }
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == gable).unwrap();
    let gables: Vec<_> =
        crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made)
            .into_iter()
            .filter(|b| b.name == "Gable")
            .collect();
    assert!(!gables.is_empty());
    // The square's walls run along y 0, x 20, y 20 and x 0: each gable is
    // over the nearest one and in its finish.
    for block in &gables {
        let (x, z) = (block.center.x, block.center.z);
        let away = [z.abs(), (x - 20.0).abs(), (z - 20.0).abs(), x.abs()];
        let under = (0..4).min_by(|&a, &b| away[a].total_cmp(&away[b])).unwrap();
        let material = match &block.look {
            crate::building::Look::Part { material, .. } => *material,
            crate::building::Look::Swept(swept) => swept.material,
            other => panic!("a gable is a part or a mesh: {other:?}"),
        };
        assert_eq!(material, finishes[under].1, "{}", block.name);
    }
}

/// A gable half's material, colour and material file.
type Half = (axcenity_core::Material, Color3, Option<String>);

#[test]
fn a_gables_inside_face_looks_like_the_room_under_it_not_the_siding() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let gable = roof(&mut world, plan, "Gable");
    let finish = |item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: "PlanWallFinish".to_owned(),
            item: item.to_owned(),
        })
    };
    world
        .set_property(plan, "OutsideFinish", finish("Brick"))
        .unwrap();
    // (material, colour, material file) of each half.
    let halves = |world: &World, name: &str| -> Vec<_> {
        let read = crate::floor_plan::Plan::of(world, plan).unwrap();
        let layout = crate::floor_plan::Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == gable).unwrap();
        crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made)
            .into_iter()
            .filter(|b| b.name == name)
            .map(|b| match b.look {
                crate::building::Look::Part {
                    material,
                    color,
                    variant,
                    ..
                } => (material, color, variant),
                crate::building::Look::Swept(swept) => {
                    (swept.material, swept.color, swept.variant.clone())
                }
                other => panic!("a gable is a part or a mesh: {other:?}"),
            })
            .collect()
    };
    let all =
        |made: &[Half], want: &dyn Fn(&Half) -> bool| !made.is_empty() && made.iter().all(want);
    // No room: the wall's own material inside, brick outside.
    let brick = |h: &Half| h.0 == axcenity_core::Material::Brick;
    assert!(all(&halves(&world, "Gable"), &brick));
    let plain = |h: &Half| h.0 == axcenity_core::Material::Plastic && h.2.is_none();
    assert!(all(&halves(&world, "GableInside"), &plain));
    // A room painted: its paint, on the wall's material.
    let room = crate::floor_plan_tests::room(&mut world, plan, (10.0, 10.0));
    let blue = Color3::new(0.2, 0.4, 0.6);
    world
        .set_property(room, "PaintWalls", Value::Bool(true))
        .unwrap();
    world
        .set_property(room, "WallPaint", Value::Color3(blue))
        .unwrap();
    let painted = |h: &Half| h.0 == axcenity_core::Material::Plastic && h.1 == blue;
    assert!(all(&halves(&world, "GableInside"), &painted));
    // A room finished in drywall: the drywall, still brick outside.
    world
        .set_property(room, "WallFinish", finish("Drywall"))
        .unwrap();
    let drywall = |h: &Half| {
        h.2.as_deref()
            .is_some_and(|file| file.contains("drywall") || file.contains("Drywall"))
    };
    let inside = halves(&world, "GableInside");
    assert!(all(&inside, &drywall), "{inside:?}");
    assert!(all(&halves(&world, "Gable"), &brick));
}

#[test]
fn a_painted_lining_covers_the_underside_of_every_slope_so_no_shingles_show_from_below() {
    for shape in ["Gable", "Hip", "Flat", "Shed"] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, shape);
        let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
        let layout = crate::floor_plan::Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == id).unwrap();
        let blocks =
            crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made);
        let slabs: Vec<_> = blocks.iter().filter(|b| b.name == "Roof").collect();
        let linings: Vec<_> = blocks.iter().filter(|b| b.name == "RoofLining").collect();
        assert!(!slabs.is_empty(), "{shape}");
        // Under each slab in painted boards: one the same shape a little
        // below a plain slab, two wedges under a mitred one's underside.
        let mut linings = linings.into_iter();
        for slab in &slabs {
            if let Some((_, under)) = crate::floor_plan::roof_slabs::model_slab(slab) {
                let down = -crate::floor_plan::roof_slabs::upward(under);
                for lining in linings.by_ref().take(2) {
                    assert!(matches!(
                        lining.look,
                        crate::building::Look::Part {
                            wedge: true,
                            material: axcenity_core::Material::WoodPlanks,
                            ..
                        }
                    ));
                    // Its middle just under the underside, by half its own
                    // thickness and a hair.
                    let below = (lining.center - under[0]).dot(down);
                    assert!(
                        below > lining.size.x / 2.0 && below < lining.size.x / 2.0 + 0.02,
                        "{shape}: {below}"
                    );
                }
                continue;
            }
            let lining = linings
                .next()
                .unwrap_or_else(|| panic!("{shape}: no lining under {slab:?}"));
            assert!(
                lining.center.y < slab.center.y,
                "{shape}: {lining:?} under {slab:?}"
            );
            assert_eq!(lining.rotation, slab.rotation, "{shape}");
            let crate::building::Look::Part {
                material, wedge, ..
            } = &lining.look
            else {
                panic!("a lining is a part");
            };
            assert_eq!(*material, axcenity_core::Material::WoodPlanks, "{shape}");
            let crate::building::Look::Part {
                wedge: slab_wedge, ..
            } = &slab.look
            else {
                panic!("a slab is a part");
            };
            assert_eq!(wedge, slab_wedge, "{shape}");
            // Just under the slab: not through it, not hanging far off.
            let gap = (slab.center - lining.center).length();
            let thick = if *wedge { slab.size.x } else { slab.size.y };
            assert!(
                gap > thick / 2.0 && gap < thick / 2.0 + 0.1,
                "{shape}: {gap}"
            );
        }
        assert!(linings.next().is_none(), "{shape}: a lining under no slab");
    }
}

#[test]
fn gutters_are_k_style_hung_on_hangers_and_painted() {
    let past_faces = |p: glam::Vec3| (-p.x).max(-p.z).max(p.x - 20.0).max(p.z - 20.0);
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    // The section: a flat back up against the fascia, a flat bottom, and
    // its front lip rolled in over the trough, inside 0.4 out and 0.28
    // down (a 5 inch K-style gutter).
    let gutter = &swept_named(&world, plan, hip, "Gutter")[0].0;
    let top = gutter.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let bottom = gutter.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(top - bottom > 0.28 && top - bottom < 0.4, "{top} {bottom}");
    let front = gutter
        .iter()
        .map(|p| past_faces(*p))
        .fold(f32::MIN, f32::max);
    assert!((front - (1.65 + 0.4)).abs() < 0.02, "{front}");
    let back = gutter
        .iter()
        .filter(|p| (past_faces(**p) - 1.65).abs() < 1e-3)
        .count();
    assert!(back > 0, "a flat back on the fascia's face");
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == hip).unwrap();
    let blocks = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made);
    let hangers: Vec<_> = blocks.iter().filter(|b| b.name == "GutterHanger").collect();
    // Each of the four sides (about 23 long at the gutter) has one at
    // most 2.4 apart.
    assert!(hangers.len() >= 4 * 10, "{}", hangers.len());
    for hanger in &hangers {
        // Across the trough's top, from the fascia to the front lip.
        let out = past_faces(hanger.center);
        assert!((out - (1.65 + 0.2)).abs() < 0.05, "{hanger:?}");
        assert!(
            hanger.center.y < top && hanger.center.y > top - 0.1,
            "{hanger:?}"
        );
        let crate::building::Look::Part { material, .. } = &hanger.look else {
            panic!("a hanger is a part");
        };
        // Painted aluminium: satin paint, not shiny metal.
        assert_eq!(*material, axcenity_core::Material::Plastic);
    }
}

#[test]
fn on_a_baseplate_downspouts_and_splash_blocks_reach_it_and_straps_hold_the_pipes() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // The editor sets a plan's floor a step (0.25) up off where it's put:
    // here a baseplate whose top is at 0.
    world
        .set_property(
            plan,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, 0.25, 0.0)),
        )
        .unwrap();
    let base = world.create(ClassName::Part).unwrap();
    for (name, value) in [
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(10.0, -0.5, 10.0)),
        ),
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(80.0, 1.0, 80.0)),
        ),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(true)),
    ] {
        world.set_property(base, name, value).unwrap();
    }
    world.set_parent(base, Some(world.workspace())).unwrap();
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    // A downspout by every corner, as before the layout was a choice.
    at_every_end(&mut world, hip);
    make(&mut world);
    let made = parts(&world, &[hip]);
    let named = |name: &str| -> Vec<_> { made.iter().filter(|m| m.0 == name).collect() };
    let splashes = named("SplashBlock");
    assert_eq!(splashes.len(), 4);
    for (_, at, size, _) in &splashes {
        // On the baseplate, not a step up over it: its channel 0.05 over
        // it, between sides 0.1 higher.
        let top = at.y + size.y / 2.0;
        assert!((top - 0.15).abs() < 0.03, "{at} {size}");
    }
    let spouts = named("Downspout");
    assert_eq!(spouts.len(), 4);
    for (_, at, size, _) in &spouts {
        // The outlet's mouth 0.2 over the splash block's top.
        let bottom = at.y - size.y / 2.0;
        assert!((bottom - 0.25).abs() < 0.03, "{at} {size}");
    }
    // Two or three straps up each downspout.
    let straps = named("DownspoutStrap");
    assert!(straps.len() >= 8 && straps.len() <= 12, "{}", straps.len());
}

#[test]
fn a_drip_edge_in_the_roofs_colour_laps_over_the_fascia_into_the_gutter() {
    let past_faces = |p: glam::Vec3| (-p.x).max(-p.z).max(p.x - 20.0).max(p.z - 20.0);
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let hip = roof(&mut world, plan, "Hip");
    let fascia = swept_named(&world, plan, hip, "Fascia");
    let fascia_top = fascia[0].1[0].y;
    let drips = swept_named(&world, plan, hip, "DripEdge");
    // One round the hip roof's eaves, as the fascia goes.
    assert_eq!(drips.len(), 1);
    let (points, path, closed) = &drips[0];
    assert!(*closed && path.len() == 4);
    // From up the roof's top over the eaves' edge (1.5 out), on over the
    // fascia's top (0.15 thick) to 0.04 past its face, its lip turned
    // down into the gutter, whose back is on the fascia's face and whose
    // rim is 0.1 under the fascia's top.
    let out = points
        .iter()
        .map(|p| past_faces(*p))
        .fold(f32::MIN, f32::max);
    assert!((out - (1.5 + 0.15 + 0.04)).abs() < 1e-3, "{out}");
    let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(low < fascia_top - 0.1 && low > fascia_top - 0.2, "{low}");
    let high = points
        .iter()
        .filter(|p| past_faces(**p) > 1.5)
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!((high - (fascia_top + 0.02)).abs() < 1e-3, "{high}");
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == hip).unwrap();
    let blocks = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made);
    let drip = blocks.iter().find(|b| b.name == "DripEdge").unwrap();
    let crate::building::Look::Swept(swept) = &drip.look else {
        panic!("swept");
    };
    // As the flashing is: the roof's colour as dark as its covering
    // draws it, so it doesn't read as a pale strip (`roof_trim.rs`).
    assert!(swept.color.r < made.color.r && swept.color.r > made.color.r * 0.6);
    let flashing = blocks
        .iter()
        .find(|b| b.name == "Flashing" || b.name == "ValleyFlashing");
    if let Some(crate::building::Look::Swept(flashing)) = flashing.map(|b| &b.look) {
        assert_eq!(flashing.color, swept.color);
    }
    // Without a fascia, none.
    world
        .set_property(hip, "Fascia", Value::Bool(false))
        .unwrap();
    assert!(swept_named(&world, plan, hip, "DripEdge").is_empty());
}
