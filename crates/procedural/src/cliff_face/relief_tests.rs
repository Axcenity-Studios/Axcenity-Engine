use super::*;

/// A straight cliff along X, facing -Z, from 0 to 72: columns of a top
/// block over a lower one, every fourth stepped `recess` back.
fn cliff(recess: f32) -> Vec<CoastRock> {
    let rock = |place, middle: Vec3, size: Vec3| CoastRock {
        place,
        middle,
        facing: Vec2::new(0.0, -1.0),
        turn: 0.0,
        lean: 0.0,
        roll: 0.0,
        size,
        cuts: Vec::new(),
        stone: 1,
        soil: 0.0,
    };
    let mut rocks = Vec::new();
    for k in 0..12 {
        let x = 3.0 + 6.0 * k as f32;
        let back = if k % 4 == 2 { recess } else { 0.0 };
        rocks.push(rock(
            RockPlace::Lower,
            Vec3::new(x, 6.0, 3.0 + back),
            Vec3::new(6.0, 12.0, 6.0),
        ));
        rocks.push(rock(
            RockPlace::Top,
            Vec3::new(x, 18.0, 3.5 + back),
            Vec3::new(6.0, 12.0, 6.0),
        ));
    }
    rocks
}

fn line() -> Vec<Vec2> {
    vec![
        Vec2::new(-10.0, -2.0),
        Vec2::new(40.0, -2.0),
        Vec2::new(90.0, -2.0),
    ]
}

#[test]
fn the_face_is_one_surface_along_the_line_drawn_in_pieces_apart_from_its_collision() {
    let made = relief(&cliff(0.0), 0.0, &line());
    // 72 units long: two pieces drawn; their collision beside them, the
    // part under the top in one model a piece and each part holding the
    // top in its own (a model's box keeps grass off: none reaches far
    // behind the edge).
    assert_eq!(made.drawn.len(), 2);
    assert!(made.collision.len() > 2 * 2, "{}", made.collision.len());
    let turf = [
        crate::cliff_face::TURF_MATERIAL,
        crate::cliff_face::SOIL_MATERIAL,
    ];
    for model in &made.drawn {
        assert_eq!(model.objects[0].0, "CliffFace");
        assert_eq!(model.objects[1].0, "CliffFace_LOD1");
        assert_eq!(model.objects.len(), 2, "no collision of its own");
        assert!(model.triangles > 1000, "{}", model.triangles);
        for (_, primitives) in &model.objects {
            for p in primitives {
                assert!(p.positions.iter().flatten().all(|c| c.is_finite()));
                assert!(
                    !turf.contains(&p.material.name.as_str()),
                    "the turf is apart"
                );
            }
        }
    }
    // The turf beside each, apart so it isn't bedded into the ground as
    // the rock is.
    assert_eq!(made.turf.len(), 2);
    for model in &made.turf {
        assert_eq!(model.objects.len(), 1);
        assert_eq!(model.objects[0].0, "CliffTurf");
        assert!(
            model.objects[0]
                .1
                .iter()
                .all(|p| turf.contains(&p.material.name.as_str()))
        );
        assert!(model.triangles > 50, "{}", model.triangles);
    }
    for model in &made.collision {
        assert!(model.objects.len() >= 2);
        // Behind the top's front (Z 0 to 3.5 here) by no more than a
        // piece reaches.
        assert!(
            model.middle.z + model.size.z * 0.5 < 3.5 + 6.0 + 4.5,
            "{:?}",
            model.middle
        );
        assert!(
            model.objects[1..]
                .iter()
                .all(|(name, _)| name.starts_with("CliffFace_COL"))
        );
    }
    // A station of the soil's edge a column, along the whole cliff, on
    // its top, facing the sea.
    assert!(made.edge.len() >= 110, "{}", made.edge.len());
    for s in &made.edge {
        assert!(s.out.dot(Vec2::new(0.0, -1.0)) > 0.99, "{s:?}");
        assert!(s.at.y > 22.0 && s.at.y <= 24.3, "{s:?}");
        assert!((0.0..=1.5).contains(&s.lip), "{s:?}");
    }
    assert!(!made.plants.is_empty());
}

#[test]
fn the_same_rocks_make_the_same_surface() {
    let a = relief(&cliff(0.0), 0.0, &line());
    let b = relief(&cliff(0.0), 0.0, &line());
    assert_eq!(a.edge, b.edge);
    assert_eq!(a.plants, b.plants);
}

#[test]
fn a_block_stepped_far_back_leaves_no_deep_slot() {
    let made = relief(&cliff(8.0), 0.0, &line());
    // The top's front over the stepped blocks stands back from the rest
    // by far less than they do.
    let depth = |x0: f32, x1: f32| {
        let at: Vec<f32> = made
            .edge
            .iter()
            .filter(|s| s.at.x > x0 && s.at.x < x1)
            .map(|s| s.at.z)
            .collect();
        at.iter().sum::<f32>() / at.len() as f32
    };
    let stepped = depth(13.0, 17.0);
    let beside = depth(1.0, 11.0);
    assert!(stepped - beside < 4.5, "{stepped} {beside}");
}

#[test]
fn the_top_rolls_back_into_the_ground() {
    let rocks = cliff(0.0);
    let drawn: Vec<&CoastRock> = rocks.iter().collect();
    let line = Line::new(&line()).unwrap();
    let surface = &surfaces(&drawn, &line)[0];
    let top = surface.face_rows;
    let rolled = (0..surface.us.len())
        .filter(|&i| {
            let (a, b) = (surface.corners[top][i], surface.corners[top - 4][i]);
            // Two units under the top it stands out further.
            b.z < a.z - 0.3
        })
        .count();
    assert!(
        rolled * 3 >= surface.us.len() * 2,
        "{rolled} of {}",
        surface.us.len()
    );
    // And its strip runs back under the ground from there.
    let back = surface.corners.last().unwrap();
    assert!(
        back.iter()
            .zip(&surface.corners[top])
            .all(|(b, t)| b.z > t.z + 13.0 && b.y < t.y)
    );
}

#[test]
fn the_turf_lies_over_the_grounds_edge_behind_the_lip_with_grass_on_it() {
    // A straight edge along X at 20 high, facing -Z, its lip ragged.
    let edge: Vec<SoilEdge> = (0..60)
        .map(|i| SoilEdge {
            at: Vec3::new(0.6 * i as f32, 20.0, 0.0),
            out: Vec2::new(0.0, -1.0),
            lip: 0.1 + 1.3 * hash(i as f32 * 0.37),
            beyond: Vec2::ZERO,
        })
        .collect();
    let us: Vec<f32> = edge.iter().map(|s| s.at.x).collect();
    let (turf, _, plants) = rim(&edge, &us, (0, 59));
    // No gaps: where the turf is pulled back to show the soil's bank it
    // still covers the ground behind.
    // Several sections a column, so its front wavers between them.
    assert_eq!(turf.len(), 59 * TURF_STEPS * 3);
    let level = 20.0 + SOIL_OVER;
    for (k, face) in turf.chunks(3).enumerate() {
        let c = k / TURF_STEPS;
        let lip = edge[c].lip.min(edge[c + 1].lip);
        let lip_most = edge[c].lip.max(edge[c + 1].lip);
        let points = || face.iter().flatten();
        // Over the ground from the soil's edge back past its own edge
        // (which, steep where it drops to the face, showed as a grey
        // shelf), then under it.
        let over = &face[1];
        assert!(over.iter().all(|p| p.y > level), "{k}: {over:?}");
        let reach = over.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        assert!(reach >= lip + TURF_OVER - 0.01, "{k}: {reach}");
        let back = points().map(|p| p.z).fold(f32::MIN, f32::max);
        assert!(back >= lip + TURF_BACK - 0.01, "{k}: {back}");
        assert!(
            points()
                .filter(|p| p.z > lip_most + TURF_OVER + 0.5)
                .all(|p| p.y < level)
        );
    }
    // Grass standing on it behind the edge, as well as leaning out at it.
    let behind = plants
        .iter()
        .filter(|p| p.kind == LipKind::Grass && p.foot.z > 1.5 && p.lean < 16.0)
        .count();
    assert!(behind > 8, "{behind}");
    // Grass over the whole of it, out to a hand's width short of its
    // front, where there is no ground for the ground's own to grow on.
    let (mut out_over, mut columns) = (0, 0);
    for (c, station) in edge.iter().enumerate().take(59) {
        let x = station.at.x;
        let near: Vec<&LipPlant> = plants
            .iter()
            .filter(|p| p.kind == LipKind::Grass && (p.foot.x - x).abs() < 0.35)
            .collect();
        columns += 1;
        // In front of the soil's edge, over the rock or the air (but
        // where the turf is pulled back to show the bank).
        if near.iter().any(|p| p.foot.z < station.lip - 0.05) {
            out_over += 1;
        }
        assert!(near.iter().any(|p| p.foot.z > station.lip), "{c}: behind");
    }
    assert!(out_over * 10 >= columns * 7, "{out_over} of {columns}");
    // Some hanging down over the front.
    assert!(plants.iter().any(|p| p.lean > 70.0));
}

#[test]
fn the_turfs_front_wavers_between_columns_and_dips_where_the_soil_has_crumbled() {
    let edge: Vec<SoilEdge> = (0..200)
        .map(|i| SoilEdge {
            at: Vec3::new(0.6 * i as f32, 20.0, 0.0),
            out: Vec2::new(0.0, -1.0),
            lip: 0.5,
            beyond: Vec2::ZERO,
        })
        .collect();
    let us: Vec<f32> = edge.iter().map(|s| s.at.x).collect();
    let (_, soil, _) = rim(&edge, &us, (0, 199));
    // The front of the soil under it: its top corners, along the edge.
    let fronts: Vec<Vec3> = soil
        .iter()
        .filter(|f| f.len() == 4 && toward_out(f))
        .map(|f| {
            // Its first top corner along the edge.
            let mut corners = f.clone();
            corners.sort_by(|a, b| a.x.total_cmp(&b.x));
            if corners[0].y > corners[1].y {
                corners[0]
            } else {
                corners[1]
            }
        })
        .collect();
    // Not straight between columns: a front corner between two columns
    // off the line through theirs.
    let off = fronts
        .windows(3)
        .filter(|w| ((w[0].z + w[2].z) * 0.5 - w[1].z).abs() > 0.03)
        .count();
    assert!(off * 4 > fronts.len(), "{off} of {}", fronts.len());
    // And in a few places a good deal lower.
    let low = fronts.iter().filter(|p| p.y < 20.0 - 0.3).count();
    assert!(
        low > 0 && low * 4 < fronts.len(),
        "{low} of {}",
        fronts.len()
    );
}

/// Whether `face` (a soil face of the turf) faces out to sea (-Z here).
fn toward_out(face: &[Vec3]) -> bool {
    let n = (face[1] - face[0]).cross(face[2] - face[0]);
    n.z < -0.5 * n.length()
}
