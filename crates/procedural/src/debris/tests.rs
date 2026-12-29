use glam::Vec3;

use super::*;

fn every_recipe() -> Vec<DebrisRecipe> {
    let mut all = Vec::new();
    for kind in Kind::ALL {
        for environment in Environment::ALL {
            all.push(DebrisRecipe {
                detail: Detail::Low,
                ..DebrisRecipe::new(kind, environment)
            });
        }
    }
    all
}

fn finite(mesh: &DebrisMesh) -> bool {
    mesh.positions.iter().flatten().all(|v| v.is_finite())
        && mesh.normals.iter().flatten().all(|v| v.is_finite())
        && mesh.uvs.iter().flatten().all(|v| v.is_finite())
}

#[test]
fn every_kind_in_every_environment_grows_a_sound_model_with_simpler_copies() {
    for recipe in every_recipe() {
        let debris = generate(&recipe);
        let name = recipe.title();
        assert_eq!(debris.levels.len(), 3, "{name}");
        let triangles = debris.triangles();
        assert!(triangles[0] > 40, "{name}: {triangles:?}");
        assert!(
            triangles[1] < triangles[0] && triangles[2] < triangles[1],
            "{name}: each copy simpler: {triangles:?}"
        );
        for mesh in &debris.levels {
            assert!(finite(mesh), "{name}");
            assert_eq!(mesh.positions.len(), mesh.normals.len());
            assert_eq!(mesh.positions.len(), mesh.uvs.len());
            assert!(
                mesh.indices
                    .iter()
                    .all(|&i| (i as usize) < mesh.positions.len())
            );
            assert!(
                mesh.uvs
                    .iter()
                    .flatten()
                    .all(|&c| (-1e-4..=1.0001).contains(&c)),
                "{name}: texture places inside the texture"
            );
        }
        // About as big as asked: its longest side within a third of it.
        let size = debris.size();
        let longest = size.max_element();
        assert!(
            longest > recipe.size * 0.6 && longest < recipe.size * 1.6,
            "{name}: {size} for {}",
            recipe.size
        );
        assert!(debris.to_model(&recipe).is_ok(), "{name}");
    }
}

#[test]
fn the_same_recipe_grows_the_same_piece_and_another_seed_another() {
    let recipe = DebrisRecipe::new(Kind::Boulder, Environment::Forest);
    let a = generate(&recipe);
    let b = generate(&recipe);
    assert_eq!(a.levels, b.levels);
    let other = generate(&DebrisRecipe { seed: 5, ..recipe });
    assert_ne!(a.levels[0].positions, other.levels[0].positions);
}

#[test]
fn a_rocks_surface_faces_out_and_its_copies_nest_inside_one_texture() {
    let recipe = DebrisRecipe::new(Kind::Boulder, Environment::Desert);
    let debris = generate(&recipe);
    let full = &debris.levels[0];
    let centre =
        full.positions.iter().map(|&p| Vec3::from(p)).sum::<Vec3>() / full.positions.len() as f32;
    let mut out = 0;
    for tri in full.indices.chunks_exact(3) {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(full.positions[i as usize]));
        if (b - a).cross(c - a).dot((a + b + c) / 3.0 - centre) > 0.0 {
            out += 1;
        }
    }
    let share = out as f32 / full.triangles() as f32;
    assert!(share > 0.97, "{share} of triangles face out");
    // The simpler copies are the same grid's points: each corner of the
    // coarsest is a corner of the full one, at the same texture place.
    let coarse = &debris.levels[2];
    for (p, uv) in coarse.positions.iter().zip(&coarse.uvs).step_by(7) {
        let found = full
            .positions
            .iter()
            .zip(&full.uvs)
            .any(|(q, w)| q == p && w == uv);
        assert!(found, "{p:?} at {uv:?}");
    }
}

#[test]
fn a_rock_is_cut_flat_underneath_to_sit_on_the_ground() {
    let recipe = DebrisRecipe::new(Kind::Rock, Environment::Forest);
    let debris = generate(&recipe);
    let full = &debris.levels[0];
    let low = full.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let size = debris.size();
    // Many corners on the flat: within 2% of its height of the lowest.
    let flat = full
        .positions
        .iter()
        .filter(|p| p[1] < low + size.y * 0.02)
        .count();
    assert!(
        flat > full.positions.len() / 20,
        "{flat} of {}",
        full.positions.len()
    );
}

#[test]
fn more_detail_makes_more_triangles_and_a_finer_texture() {
    let low = generate(&DebrisRecipe {
        detail: Detail::Low,
        ..DebrisRecipe::new(Kind::Boulder, Environment::Forest)
    });
    let high = generate(&DebrisRecipe {
        detail: Detail::High,
        ..DebrisRecipe::new(Kind::Boulder, Environment::Forest)
    });
    assert!(high.triangles()[0] > low.triangles()[0] * 4);
    assert!(high.texture_size().0 > low.texture_size().0);
    // A detailed boulder is dense enough to be drawn as virtualized
    // geometry (16,384 triangles and up).
    assert!(high.triangles()[0] >= 16_384, "{:?}", high.triangles());
}

#[test]
fn a_branch_has_side_limbs_and_a_log_shows_its_ends() {
    let branch = generate(&DebrisRecipe::new(Kind::Branch, Environment::Forest));
    let Form::Wood { tubes, layout, .. } = &branch.form else {
        panic!("wood");
    };
    assert!(tubes.len() >= 4, "{} limbs", tubes.len());
    // Lying on the ground: wider than tall.
    let size = branch.size();
    assert!(
        size.y < size.x * 0.5 && size.y < size.z.max(size.x),
        "{size}"
    );
    assert!(layout.size >= 128);
    let log = generate(&DebrisRecipe::new(Kind::Log, Environment::Forest));
    let Form::Wood { layout, .. } = &log.form else {
        panic!("wood");
    };
    assert!(layout.tubes[0].start.is_some() && layout.tubes[0].end.is_some());
}

#[test]
fn wood_collides_as_pieces_round_its_limbs_and_rocks_as_their_hull() {
    let stump = generate(&DebrisRecipe::new(Kind::Stump, Environment::Forest));
    let pieces = stump.collision();
    // The trunk and each root, in a piece or more.
    assert!(pieces.len() > 5, "{}", pieces.len());
    let (low, high) = bounds(&stump.levels[0]);
    for piece in &pieces {
        assert_eq!(piece.positions.len(), 16);
        for p in &piece.positions {
            let p = Vec3::from(*p);
            // Close to the wood, never far outside it.
            let slack = Vec3::splat(0.5);
            assert!(
                p.cmpge(low - slack).all() && p.cmple(high + slack).all(),
                "{p}"
            );
        }
    }
    let objects = stump.objects(&DebrisRecipe::new(Kind::Stump, Environment::Forest));
    assert!(objects.iter().any(|(name, _)| name == "Debris_COL1"));
    let model = stump
        .to_model(&DebrisRecipe::new(Kind::Stump, Environment::Forest))
        .expect("model");
    assert_eq!(model.collision.len(), pieces.len());
    let boulder = generate(&DebrisRecipe::new(Kind::Boulder, Environment::Forest));
    assert!(boulder.collision().is_empty());
}

#[test]
fn a_stump_stands_up_with_roots_spread_low_round_its_foot() {
    let recipe = DebrisRecipe::new(Kind::Stump, Environment::Forest);
    let debris = generate(&recipe);
    let size = debris.size();
    // Wider than tall: the roots reach out.
    assert!(size.x > size.y * 0.8 && size.z > size.y * 0.8, "{size}");
    let Form::Wood { layout, .. } = &debris.form else {
        panic!("wood");
    };
    // The trunk, each root and a side root or two off each.
    let roots = recipe.shape.forks as usize;
    assert!((1 + roots * 2..=1 + roots * 3).contains(&layout.tubes.len()));
}

#[test]
fn wood_charts_dont_overlap_and_fit_the_texture() {
    for kind in [Kind::Stick, Kind::Branch, Kind::Log, Kind::Stump] {
        for seed in 0..4 {
            let debris = generate(&DebrisRecipe {
                seed,
                ..DebrisRecipe::new(kind, Environment::Forest)
            });
            let Form::Wood { layout, .. } = &debris.form else {
                panic!("wood");
            };
            let size = layout.size as f32;
            let charts: Vec<_> = layout
                .tubes
                .iter()
                .flat_map(|t| t.bark.iter().map(|p| Some(p.chart)).chain([t.start, t.end]))
                .flatten()
                .collect();
            for (i, a) in charts.iter().enumerate() {
                assert!(
                    a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= size && a.y + a.h <= size,
                    "{kind:?} {a:?}"
                );
                for b in &charts[i + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{kind:?}: {a:?} {b:?}");
                }
            }
        }
    }
}

/// A photo of one colour, with a height map.
fn photo(color: [u8; 3], height: u8) -> Photo {
    Photo {
        packed: Picture::plain([height, 200, 255]),
        ..Photo::plain(color)
    }
}

#[test]
fn snow_settles_on_top_of_a_rock_and_not_underneath() {
    let recipe = DebrisRecipe {
        detail: Detail::Low,
        cover: 0.5,
        ..DebrisRecipe::new(Kind::Boulder, Environment::Snow)
    };
    let debris = generate(&recipe);
    let baked = bake(&debris, &recipe, &|set| {
        Some(match set {
            MapSet::Snow => photo([240, 240, 240], 200),
            _ => photo([90, 90, 90], 100),
        })
    });
    let (w, h) = debris.texture_size();
    assert_eq!((baked.width, baked.height), (w, h));
    assert_eq!(baked.color.len(), (w * h) as usize);
    let Form::Rock { charts, .. } = &debris.form else {
        panic!("rock");
    };
    // The middle of the top face (+Y, chart 2) and of the bottom (chart 3).
    let middle = |face: u32| {
        let (col, row) = (face % 3, face / 3);
        let c = charts.chart;
        let i = ((row * c + c / 2) * w + col * c + c / 2) as usize;
        baked.color[i]
    };
    let (top, bottom) = (middle(2), middle(3));
    assert!(top[0] > 200, "top {top:?}");
    assert!(bottom[0] < 140, "bottom {bottom:?}");
    // Every texel's normal map points out of the surface.
    assert!(baked.normal.iter().all(|n| n[2] >= 128), "normals face out");
}

#[test]
fn a_recipe_reads_back_as_written_and_out_of_range_settings_are_clamped() {
    let recipe = DebrisRecipe {
        seed: 9,
        cover: 0.8,
        ..DebrisRecipe::new(Kind::Slab, Environment::Volcanic)
    };
    assert_eq!(DebrisRecipe::from_json(&recipe.to_json()).unwrap(), recipe);
    let wild = r#"{"kind":"Pebble","environment":"Riverbed","size":-3,"cover":7,"shape":{"length":0.1,"forks":40}}"#;
    let read = DebrisRecipe::from_json(wild).unwrap();
    assert!(read.size > 0.0);
    assert_eq!(read.cover, 1.0);
    assert_eq!(read.shape.length, 1.0);
    assert_eq!(read.shape.forks, 8);
    assert!(DebrisRecipe::from_json(r#"{"format":99}"#).is_err());
    // A recipe says which generator wrote it; one from before says nothing.
    assert_eq!(made_with(&recipe.to_json()), DEBRIS_GENERATOR_VERSION);
    assert_eq!(made_with(wild), 1);
}

/// A stump stands on the ground (y 0) with its roots half sunk in it:
/// nothing of it reaches far under the ground (a flat first ring once
/// spiked down a whole radius and lifted every stump off the ground), its
/// roots arch up off the soil somewhere along them, and a broken top is a
/// hollow: its middle lies below its rim.
#[test]
fn stumps_stand_on_the_ground_with_arching_roots_and_a_hollow_top() {
    for seed in 0..6 {
        let recipe = DebrisRecipe {
            seed,
            ..DebrisRecipe::new(Kind::Stump, Environment::Forest)
        };
        let tubes = super::wood::tubes(&recipe);
        let trunk = &tubes[0];
        let lowest = generate(&recipe).levels[0]
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!(
            lowest > -trunk.radii[0] * 0.6,
            "seed {seed}: reaches {lowest} under the ground (trunk radius {})",
            trunk.radii[0]
        );
        // Some root's centre rises a radius over the ground somewhere.
        let arches = tubes[1..].iter().any(|root| {
            root.points
                .iter()
                .zip(&root.radii)
                .skip(root.points.len() / 3)
                .any(|(p, r)| p.y - r > 0.05 * r)
        });
        assert!(arches, "seed {seed}: no root arches off the ground");
        if trunk.hollow > 0.0 {
            let (rim_out, rim) = super::wood::face_shape(trunk, false, trunk.end, 0.95, 0.3);
            let (middle_out, middle) = super::wood::face_shape(trunk, false, trunk.end, 0.05, 0.3);
            assert!(middle_out < rim_out, "seed {seed}: the pit narrows inwards");
            assert!(
                middle < rim - trunk.radii[trunk.radii.len() - 1] * 0.4,
                "seed {seed}: the pit's floor {middle} isn't well under its rim {rim}"
            );
        }
        // A broken top is blunt: its rim's staves stand low, no needle
        // spikes (Paul's 2026-12-24 note on the round-three pictures).
        if trunk.end == super::wood::End::Broken {
            let r = trunk.radii[trunk.radii.len() - 1];
            let tallest = (0..64)
                .flat_map(|k| [0.8, 0.9].map(|rho| (k, rho)))
                .map(|(k, rho)| {
                    super::wood::face_shape(
                        trunk,
                        false,
                        trunk.end,
                        rho,
                        k as f32 / 64.0 * std::f32::consts::TAU,
                    )
                    .1
                })
                .fold(f32::MIN, f32::max);
            assert!(
                tallest < r * 0.35,
                "seed {seed}: a splinter stands {tallest} over the break (radius {r})"
            );
        }
    }
}

/// A low stump (Height near its bottom) perches on a mound: its trunk's
/// foot is up off the ground, it's narrower than a standing stump, and its
/// roots arch down over the mound to the ground, with thin tendrils off
/// them. A broken top has slumped on one side: its rim is lower there.
#[test]
fn low_stumps_perch_on_a_mound_and_broken_tops_slump() {
    use std::f32::consts::TAU;
    for seed in 0..4 {
        let standing = DebrisRecipe {
            seed,
            ..DebrisRecipe::new(Kind::Stump, Environment::Forest)
        };
        let mut low = standing.clone();
        low.shape.height = 0.2;
        let (tall, perched) = (super::wood::tubes(&standing), super::wood::tubes(&low));
        let (foot, flat) = (perched[0].points[0].y, tall[0].points[0].y);
        assert!(
            foot > flat + 0.4,
            "seed {seed}: the perched trunk's foot is at {foot}"
        );
        assert!(
            perched[0].radii[40] < tall[0].radii[40] * 0.8,
            "seed {seed}: no narrower"
        );
        assert!(
            perched.len() > tall.len() + 8,
            "seed {seed}: no tendrils ({} tubes)",
            perched.len()
        );
        // Most roots come down to the ground somewhere.
        let reach_down = perched[1..]
            .iter()
            .filter(|root| root.points.iter().any(|p| p.y < 0.3))
            .count();
        assert!(
            reach_down * 2 > perched.len() - 1,
            "seed {seed}: roots float over the ground"
        );
        // Its roots wind in an S instead of running out straight.
        let winding = |root: &super::wood::Tube| {
            let (first, last) = (root.points[0], *root.points.last().unwrap());
            let chord = Vec3::new(last.x - first.x, 0.0, last.z - first.z);
            let side = chord.normalize_or(Vec3::X).cross(Vec3::Y);
            let off = root.points.iter().map(|p| (*p - first).dot(side));
            off.clone().fold(f32::MIN, f32::max) - off.fold(f32::MAX, f32::min)
        };
        let wound = |tubes: &[super::wood::Tube]| {
            tubes[1..]
                .iter()
                .map(|r| winding(r) / r.length())
                .sum::<f32>()
                / (tubes.len() - 1) as f32
        };
        assert!(
            wound(&perched) > wound(&tall) * 1.3,
            "seed {seed}: perched roots run straight ({} against {})",
            wound(&perched),
            wound(&tall)
        );
        let trunk = &tall[0];
        if trunk.collapse.share > 0.0 {
            let (p, (n, b), r, _) = trunk.at(1.0);
            // Where round the trunk, and how high, the rim is there.
            let rim = |k: usize| {
                let angle = k as f32 / 32.0 * TAU;
                let q = trunk.settle(p + (n * angle.cos() + b * angle.sin()) * r);
                (q.z.atan2(q.x), q.y)
            };
            let fallen = (0..32).map(rim).fold(
                (0.0, f32::MAX),
                |m, (a, y)| if y < m.1 { (a, y) } else { m },
            );
            let standing = (0..32).map(|k| rim(k).1).fold(f32::MIN, f32::max);
            assert!(
                standing - fallen.1 > r * 0.3,
                "seed {seed}: the rim hardly slumps"
            );
            let off = (fallen.0 - trunk.collapse.toward).rem_euclid(TAU);
            assert!(
                off.min(TAU - off) < 1.0,
                "seed {seed}: slumps away from its side"
            );
        }
    }
}

/// Moss on wood is soft olive-brown: across many spots, red about as
/// strong as green and not much brighter at its tips than in its gaps (the
/// stone's greener, dark-gapped moss read as neon and blotchy on a fallen
/// log in Paul's taiga shots).
#[test]
fn wood_moss_is_soft_olive_brown() {
    let mut sum = Vec3::ZERO;
    let (mut darkest, mut brightest) = (f32::MAX, 0.0f32);
    for i in 0..4000 {
        let t = i as f32;
        let p = Vec3::new(t * 0.013, (t * 0.37).sin() * 2.0, t * 0.0071);
        let c = bake::wood_moss_at(p, 7).color;
        assert!(c.x >= c.y * 0.85, "too green at {p}: {c}");
        sum += c;
        let luma = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        darkest = darkest.min(luma);
        brightest = brightest.max(luma);
    }
    let mean = sum / 4000.0;
    assert!(mean.x >= mean.y * 0.95, "mean {mean} leans green");
    assert!(
        brightest < darkest * 6.0,
        "cushion contrast {darkest}..{brightest}"
    );
}

/// Every wood piece faces out: its triangles wind counter-clockwise seen
/// from outside (a positive volume), and its triangles' corners' normals
/// agree with them, so a renderer that culls back faces shows the bark.
#[test]
fn wood_faces_outward() {
    for kind in [Kind::Stick, Kind::Branch, Kind::Log, Kind::Stump] {
        for seed in 0..4 {
            let recipe = DebrisRecipe {
                seed,
                ..DebrisRecipe::new(kind, Environment::Forest)
            };
            let debris = generate(&recipe);
            let mesh = &debris.levels[0];
            let p = |i: u32| Vec3::from(mesh.positions[i as usize]);
            let mut volume = 0.0;
            let mut agree = 0;
            let triangles = mesh.indices.len() / 3;
            for tri in mesh.indices.chunks_exact(3) {
                let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
                volume += a.dot(b.cross(c)) / 6.0;
                let face = (b - a).cross(c - a);
                let corners: Vec3 = tri
                    .iter()
                    .map(|&i| Vec3::from(mesh.normals[i as usize]))
                    .sum();
                if face.dot(corners) > 0.0 || face.length() < 1e-6 {
                    agree += 1;
                }
            }
            assert!(volume > 0.0, "{kind:?} {seed}: volume {volume}");
            // A few tiny splinters at a broken end lean past their own
            // face's normal.
            assert!(
                agree as f32 > triangles as f32 * 0.95,
                "{kind:?} {seed}: {agree} of {triangles} triangles agree with their normals"
            );
        }
    }
}

#[test]
fn a_crag_is_taller_than_deep_and_its_joints_dont_stretch_the_surface() {
    for seed in 0..4 {
        let recipe = DebrisRecipe {
            seed,
            ..DebrisRecipe::new(Kind::Crag, Environment::Snow)
        };
        let mesh = &generate(&recipe).levels[0];
        let (low, high) = mesh.positions.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), &p| (low.min(Vec3::from(p)), high.max(Vec3::from(p))),
        );
        let size = high - low;
        assert!(size.y > 1.2 * size.z, "seed {seed}: {size}");
        // The surface is found along rays from the middle: a cleft whose
        // far side they can't see stretches triangles across it (smeared
        // streaks on the face).
        let at = |i: u32| Vec3::from(mesh.positions[i as usize]);
        let mut longest: Vec<f32> = mesh
            .indices
            .chunks(3)
            .map(|t| {
                let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
                (a - b).length().max((b - c).length()).max((c - a).length())
            })
            .collect();
        longest.sort_by(f32::total_cmp);
        let median = longest[longest.len() / 2];
        let stretched = longest.iter().filter(|&&l| l > 3.0 * median).count();
        assert!(
            stretched * 200 < longest.len(),
            "seed {seed}: {stretched} of {} triangles stretched",
            longest.len()
        );
    }
}
