//! The airliner is at its real size, stands on its wheels with its
//! engines clear of the ground, and every part faces out; its nose slopes
//! at the windscreen, its fin curves into the roof, its windows lie on
//! its skin, and its lights are on the right sides.

use super::airliner::*;

fn bounds(fixture: &crate::street_kit::Fixture, name: Option<&str>) -> ([f32; 3], [f32; 3]) {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for part in &fixture.parts {
        if name.is_some_and(|n| n != part.name) {
            continue;
        }
        for p in &part.body.positions {
            for k in 0..3 {
                low[k] = low[k].min(p[k] * 0.35);
                high[k] = high[k].max(p[k] * 0.35);
            }
        }
    }
    (low, high)
}

#[test]
fn it_is_an_airliners_size_and_stands_on_its_wheels() {
    let plane = airliner();
    let (low, high) = bounds(&plane, None);
    let length = high[2] - low[2];
    let span = high[0] - low[0];
    assert!((length - AIRLINER_LENGTH as f32).abs() < 0.3, "{length}");
    assert!((span - AIRLINER_SPAN as f32).abs() < 0.3, "{span}");
    assert!(
        (high[1] - AIRLINER_HEIGHT as f32).abs() < 0.3,
        "{}",
        high[1]
    );
    // On its tyres, nothing else below them.
    assert!(low[1].abs() < 0.02, "{}", low[1]);
    let (engine_low, _) = bounds(&plane, Some("AirlinerNacelles"));
    assert!(
        engine_low[1] > 0.4 && engine_low[1] < 0.9,
        "engines {}",
        engine_low[1]
    );
    let (body_low, _) = bounds(&plane, Some("Airliner"));
    assert!(body_low[1] > 1.2, "belly {}", body_low[1]);
}

/// Parts that are open sheets or hollow stretches, not closed shapes.
const OPEN: &[&str] = &[
    "AirlinerWindows",
    "AirlinerWindowGlass",
    "AirlinerSeams",
    "AirlinerEngineLips",
    "AirlinerNacelles",
    "AirlinerBelly",
    "AirlinerCabinFloor",
    "AirlinerCabinWalls",
    "AirlinerCabinWindows",
    "AirlinerCockpitFloor",
    "AirlinerCockpitWalls",
    "AirlinerCockpitOverhead",
    "AirlinerCabinExits",
    "AirlinerCabinCeiling",
    "AirlinerWindowFrames",
    "AirlinerWindowShades",
    "AirlinerServicePanels",
];

#[test]
fn every_part_faces_out() {
    for part in airliner().parts {
        if OPEN.contains(&part.name) {
            // An open part's triangles turn the way its normals point.
            let b = &part.body;
            let at = |i: u32| glam::DVec3::from(b.positions[i as usize].map(f64::from));
            for t in b.indices.chunks_exact(3) {
                let face = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
                let n: glam::DVec3 = t
                    .iter()
                    .map(|&i| glam::DVec3::from(b.normals[i as usize].map(f64::from)))
                    .sum();
                assert!(
                    face.dot(n) >= -1e-9,
                    "{} at {:?}",
                    part.name,
                    at(t[0]) * 0.35
                );
            }
        } else {
            assert!(part.body.volume() > 0.0, "{}", part.name);
        }
    }
}

#[test]
fn the_nose_is_a_full_dome_under_a_steep_windscreen() {
    // Traced from a side photo: the windscreen is the steep stretch, about
    // 45°, the dome below it and the roof above it gentler.
    let top = |d: f64| fuselage_at(NOSE + d).0;
    let slope = |a: f64, b: f64| (top(b) - top(a)) / (b - a);
    let windscreen = slope(1.5, 2.0);
    assert!(
        windscreen > 38f64.to_radians().tan() && windscreen < 52f64.to_radians().tan(),
        "{windscreen}"
    );
    assert!(slope(0.6, 1.2) < 0.7 * windscreen, "{}", slope(0.6, 1.2));
    assert!(slope(2.6, 3.5) < 0.6 * windscreen, "{}", slope(2.6, 3.5));
    // Its tip a little under the body's middle.
    let (tip, _, _) = fuselage_at(NOSE);
    assert!(tip < BODY_Y - 0.3 && tip > BODY_Y - 0.8, "{tip}");
}

#[test]
fn the_cockpit_windows_are_one_low_level_band() {
    // Every pane's lowest corner is within 10 cm of 0.5 m over the middle,
    // its highest within 10 cm of 1 m, on both sides.
    for side in [-1.0, 1.0] {
        for pane in super::airliner_skin::cockpit(side) {
            let ys: Vec<f64> = pane.positions.iter().map(|p| f64::from(p[1])).collect();
            let low = ys.iter().copied().fold(f64::MAX, f64::min) - BODY_Y;
            let high = ys.iter().copied().fold(f64::MIN, f64::max) - BODY_Y;
            assert!(
                (low - 0.5).abs() < 0.1 && (high - 1.0).abs() < 0.1,
                "{low} {high}"
            );
        }
        // The windscreen's inner edge comes to a thin post at the middle.
        let windscreen = &super::airliner_skin::cockpit(side)[0];
        let inner = windscreen
            .positions
            .iter()
            .map(|p| f64::from(p[0]).abs())
            .fold(f64::MAX, f64::min);
        assert!(inner < 0.06, "{inner}");
    }
}

#[test]
fn the_fins_front_edge_curves_into_the_roof() {
    // Walking up the fin's leading edge from the roof, it sweeps back
    // steeply at first, then less and less, to the fin's own sweep.
    let roof = BODY_Y + HALF_TALL;
    let mut last: Option<(f64, f64)> = None;
    let mut steepest = f64::MAX;
    for k in 0..=40 {
        let (lead, _, _) = fin_at(k as f64 / 40.0);
        if lead.y < roof {
            continue;
        }
        if let Some((y, z)) = last {
            let back = (lead.z - z) / (lead.y - y);
            assert!(back > 0.0 && back <= steepest + 1e-9, "{back}");
            steepest = back;
        }
        last = Some((lead.y, lead.z));
    }
    // Its foot reaches well ahead of where the straight edge would meet
    // the roof.
    let straight = fin_at(1.0).0;
    let sweep = (fin_at(1.0).0.z - fin_at(0.9).0.z) / (fin_at(1.0).0.y - fin_at(0.9).0.y);
    let at_roof = straight.z - (straight.y - roof) * sweep;
    let foot = (0..=40)
        .map(|k| fin_at(k as f64 / 40.0).0)
        .find(|p| p.y >= roof)
        .unwrap();
    assert!(at_roof - foot.z > 2.0, "{} {}", at_roof, foot.z);
}

#[test]
fn the_windows_lie_just_over_the_skin() {
    let plane = airliner();
    let windows = plane
        .parts
        .iter()
        .find(|p| p.name == "AirlinerWindows")
        .unwrap();
    for p in &windows.body.positions {
        let [x, y, z] = p.map(|c| f64::from(c) * 0.35);
        let (top, bottom, wide) = fuselage_at(z);
        let (middle, tall) = ((top + bottom) / 2.0, (top - bottom) / 2.0);
        let reach = (x / wide).abs().powf(2.0 / ROUND_POWER)
            + ((y - middle) / tall).abs().powf(2.0 / ROUND_POWER);
        assert!(reach > 1.0 && reach < 1.04, "{x} {y} {z}: {reach}");
    }
}

#[test]
fn red_is_on_the_left_wing_and_green_on_the_right() {
    // Facing its nose (-Z), its left is -X.
    let plane = airliner();
    let (red, _) = bounds(&plane, Some("AirlinerLightsRed"));
    let (green, _) = bounds(&plane, Some("AirlinerLightsGreen"));
    assert!(red[0] < -17.0, "{}", red[0]);
    assert!(green[0] > 17.0, "{}", green[0]);
}

#[test]
fn every_lamp_sits_on_the_plane() {
    // Each light's corners are near the body, a wing or the gear: none
    // hangs in the air.
    let plane = airliner();
    let solid: Vec<glam::DVec3> = plane
        .parts
        .iter()
        .filter(|p| !p.name.starts_with("AirlinerLights"))
        .flat_map(|p| {
            p.body
                .positions
                .iter()
                .map(|v| glam::DVec3::from(v.map(f64::from)) * 0.35)
        })
        .collect();
    for part in plane
        .parts
        .iter()
        .filter(|p| p.name.starts_with("AirlinerLights"))
    {
        for v in &part.body.positions {
            let v = glam::DVec3::from(v.map(f64::from)) * 0.35;
            let near = solid.iter().map(|s| s.distance(v)).fold(f64::MAX, f64::min);
            assert!(near < 0.3, "{} at {v:?}: {near}", part.name);
        }
    }
}

#[test]
fn no_skin_lies_in_front_of_any_window_or_door() {
    // Every point of every window pane and door or hatch seam, not only
    // its corners, lies outside the body's own surface. The body's mesh
    // has its corners on that surface and it bulges outwards everywhere,
    // so nothing of it can stand in front of them.
    let plane = airliner();
    for name in ["AirlinerWindows", "AirlinerWindowGlass", "AirlinerSeams"] {
        let body = &plane.parts.iter().find(|p| p.name == name).unwrap().body;
        let at = |i: u32| body.positions[i as usize].map(|c| f64::from(c) * 0.35);
        for t in body.indices.chunks_exact(3) {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            for (wa, wb) in [(1.0 / 3.0, 1.0 / 3.0), (0.5, 0.5), (0.5, 0.0), (0.0, 0.5)] {
                let wc = 1.0 - wa - wb;
                let p: [f64; 3] = std::array::from_fn(|k| a[k] * wa + b[k] * wb + c[k] * wc);
                let (top, bottom, wide) = fuselage_at(p[2]);
                let (middle, tall) = ((top + bottom) / 2.0, (top - bottom) / 2.0);
                let reach = (p[0] / wide).abs().powf(2.0 / ROUND_POWER)
                    + ((p[1] - middle) / tall).abs().powf(2.0 / ROUND_POWER);
                assert!(reach > 1.0, "{name} at {p:?}: {reach}");
            }
        }
    }
}

#[test]
fn its_open_front_door_leaves_a_framed_opening_with_the_door_beside_it() {
    use super::airliner_door::{SILL, TOP, opening};
    let plane = super::airliner::airliner_with(true);
    let (z0, z1) = opening();
    let mut names = Vec::new();
    for part in &plane.parts {
        names.push(part.name);
        let b = &part.body;
        let at = |i: u32| glam::DVec3::from(b.positions[i as usize].map(f64::from)) * 0.35;
        for t in b.indices.chunks_exact(3) {
            let middle = (at(t[0]) + at(t[1]) + at(t[2])) / 3.0;
            // Nothing of the skin or the cabin's wall in the opening.
            if matches!(
                part.name,
                "Airliner" | "AirlinerCabinWalls" | "AirlinerSeams"
            ) {
                let inside = middle.z > z0 + 0.01
                    && middle.z < z1 - 0.01
                    && middle.y > SILL + 0.01
                    && middle.y < TOP - 0.01
                    && middle.x < -1.5;
                assert!(!inside, "{} at {middle}", part.name);
            }
            // The frame and the door face the way their normals do.
            if matches!(part.name, "AirlinerDoorFrame" | "AirlinerDoors") {
                let face = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
                let n: glam::DVec3 = t
                    .iter()
                    .map(|&i| glam::DVec3::from(b.normals[i as usize].map(f64::from)))
                    .sum();
                assert!(face.dot(n) >= -1e-12, "{} at {middle}", part.name);
            }
        }
    }
    assert!(names.contains(&"AirlinerDoorFrame") && names.contains(&"AirlinerDoors"));
    // Shut, there's no frame or door leaf.
    assert!(
        !airliner()
            .parts
            .iter()
            .any(|p| p.name == "AirlinerDoorFrame" || p.name == "AirlinerDoors")
    );
}
