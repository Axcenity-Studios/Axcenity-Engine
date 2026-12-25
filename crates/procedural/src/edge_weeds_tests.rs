use glam::Vec3;

use super::*;

/// The faces of a box from `low` to `high`, wound outwards.
fn box_triangles(low: Vec3, high: Vec3) -> Vec<[Vec3; 3]> {
    let c = |x: usize, y: usize, z: usize| {
        Vec3::new(
            if x == 0 { low.x } else { high.x },
            if y == 0 { low.y } else { high.y },
            if z == 0 { low.z } else { high.z },
        )
    };
    let quads = [
        [c(0, 0, 0), c(0, 1, 0), c(1, 1, 0), c(1, 0, 0)],
        [c(0, 0, 1), c(1, 0, 1), c(1, 1, 1), c(0, 1, 1)],
        [c(0, 0, 0), c(0, 0, 1), c(0, 1, 1), c(0, 1, 0)],
        [c(1, 0, 0), c(1, 1, 0), c(1, 1, 1), c(1, 0, 1)],
        [c(0, 0, 0), c(1, 0, 0), c(1, 0, 1), c(0, 0, 1)],
        [c(0, 1, 0), c(0, 1, 1), c(1, 1, 1), c(1, 1, 0)],
    ];
    quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect()
}

/// A wall 12 units long, 8 high and 0.6 thick, standing on y = 0.
fn wall() -> Surface {
    Surface::new(&box_triangles(
        Vec3::new(-6.0, 0.0, -0.3),
        Vec3::new(6.0, 8.0, 0.3),
    ))
}

fn no_ground(_: f32, _: f32) -> Option<f32> {
    None
}

#[test]
fn weeds_stand_on_the_ground_along_the_foot_outside_the_wall() {
    let weeds = place(&wall(), Amount::Weedy, 1, no_ground);
    assert!(
        weeds.len() >= 8,
        "{} weeds along a 12-unit wall",
        weeds.len()
    );
    for weed in &weeds {
        assert_eq!(weed.foot.y, 0.0, "{weed:?}");
        // Outside the wall, and close to it: in the crack at its foot.
        let off = weed.foot.z.abs() - 0.3;
        assert!(off >= 0.0, "inside the wall: {weed:?}");
        assert!(off < 1.0, "{off} units out: {weed:?}");
        assert!(weed.foot.x.abs() < 7.5, "{weed:?}");
        assert!((0.55..=1.25).contains(&weed.scale), "{weed:?}");
    }
    // Along both faces of the wall.
    assert!(weeds.iter().any(|w| w.foot.z > 0.0));
    assert!(weeds.iter().any(|w| w.foot.z < 0.0));
    // Every kind turns up.
    for (i, kind) in WEEDS.iter().enumerate() {
        assert!(
            place(&wall(), Amount::Overgrown, 1, no_ground)
                .iter()
                .any(|w| w.weed == i),
            "no {}",
            kind.name
        );
    }
}

#[test]
fn more_weeds_the_weedier_and_the_same_for_the_same_seed() {
    let counts = Amount::ALL.map(|amount| place(&wall(), amount, 3, no_ground).len());
    assert!(counts[0] < counts[1] && counts[1] < counts[2], "{counts:?}");
    assert_eq!(
        place(&wall(), Amount::Weedy, 3, no_ground),
        place(&wall(), Amount::Weedy, 3, no_ground)
    );
    assert_ne!(
        place(&wall(), Amount::Weedy, 3, no_ground),
        place(&wall(), Amount::Weedy, 4, no_ground)
    );
}

#[test]
fn weeds_follow_the_ground_beside_the_wall() {
    // The ground slopes along the wall; the wall's foot is buried in it.
    let slope = |x: f32, _: f32| Some(0.05 * x);
    for weed in place(&wall(), Amount::Weedy, 2, slope) {
        assert!((weed.foot.y - 0.05 * weed.foot.x).abs() < 1e-4, "{weed:?}");
    }
    // Ground far from the wall's foot (a terrain far below a wall on a
    // roof) isn't where they grow.
    for weed in place(&wall(), Amount::Weedy, 2, |_, _| Some(-40.0)) {
        assert_eq!(weed.foot.y, 0.0);
    }
}

#[test]
fn nothing_grows_without_upright_faces_and_a_slabs_edge_has_some() {
    // Flat ground: a floor, a roof.
    let floor = Surface::new(&[
        [
            Vec3::new(-6.0, 0.0, -6.0),
            Vec3::new(-6.0, 0.0, 6.0),
            Vec3::new(6.0, 0.0, 6.0),
        ],
        [
            Vec3::new(-6.0, 0.0, -6.0),
            Vec3::new(6.0, 0.0, 6.0),
            Vec3::new(6.0, 0.0, -6.0),
        ],
    ]);
    assert!(place(&floor, Amount::Overgrown, 1, no_ground).is_empty());
    assert!(place(&Surface::new(&[]), Amount::Overgrown, 1, no_ground).is_empty());
    // A path's or a kerb's raised edge is a foot of its own.
    let slab = Surface::new(&box_triangles(
        Vec3::new(-6.0, 0.0, -1.0),
        Vec3::new(6.0, 0.15, 1.0),
    ));
    assert!(!place(&slab, Amount::Weedy, 1, no_ground).is_empty());
}

#[test]
fn weeds_in_a_corner_keep_out_of_the_other_wall() {
    // Two walls meeting in an L.
    let mut triangles = box_triangles(Vec3::new(0.0, 0.0, 0.0), Vec3::new(8.0, 4.0, 0.6));
    triangles.extend(box_triangles(
        Vec3::new(0.0, 0.0, 0.6),
        Vec3::new(0.6, 4.0, 8.0),
    ));
    let surface = Surface::new(&ivy::Surface::open_faces(&triangles, 40.0));
    let weeds = place(&surface, Amount::Overgrown, 5, no_ground);
    assert!(!weeds.is_empty());
    for weed in &weeds {
        let p = weed.foot;
        let in_first = (0.0..8.0).contains(&p.x) && (0.0..0.6).contains(&p.z);
        let in_second = (0.0..0.6).contains(&p.x) && (0.6..8.0).contains(&p.z);
        assert!(!in_first && !in_second, "inside a wall: {weed:?}");
    }
}

#[test]
fn a_parts_box_is_the_weeds_own_box_turned_and_scaled() {
    let weed = Placed {
        weed: 1,
        foot: Vec3::new(10.0, 2.0, -3.0),
        yaw: std::f32::consts::FRAC_PI_2,
        scale: 2.0,
    };
    let (middle, size) = weed.part_box();
    let kind = &WEEDS[1];
    assert!((size - (kind.max - kind.min) * 2.0).length() < 1e-5);
    // Its bottom stays where the model's foot is.
    assert!((middle.y - size.y / 2.0 - (2.0 + kind.min.y * 2.0)).abs() < 1e-5);
    let flat = (kind.min + kind.max) / 2.0 * 2.0;
    let turned = Quat::from_rotation_y(weed.yaw) * flat;
    assert!((middle - weed.foot - turned).length() < 1e-5);
}
