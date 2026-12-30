use glam::{Vec2, Vec3};

use super::grow;
use super::recipe::{BranchLevel, Curve, Preset, TREE_FORMAT, TreeRecipe};
use super::skeleton::Stem;
use super::{generate, mesher};

fn every_preset() -> impl Iterator<Item = TreeRecipe> {
    Preset::ALL.into_iter().map(TreeRecipe::preset)
}

/// A species grown level by level (as recipes saved before trees were
/// grown are), for what only the levels do.
fn in_levels(preset: Preset) -> TreeRecipe {
    let mut recipe = TreeRecipe::preset(preset);
    recipe.growth.method = super::GrowthMethod::Levels;
    recipe
}

/// The species set out in levels rather than grown: the spruces' and
/// pines' whorls (grown, they came out a pole and a looping round crown,
/// 2026-12-25).
const IN_LEVELS: [Preset; 5] = [
    Preset::Spruce,
    Preset::BlueSpruce,
    Preset::Pine,
    Preset::WhitePine,
    Preset::PineSapling,
];

/// The white pine as it was grown before it was set out in levels
/// (2026-12-25): a crown of seven flat tiers, which the tests of grown
/// tiers read.
fn tiered_pine() -> TreeRecipe {
    let mut recipe = TreeRecipe::preset(Preset::WhitePine);
    let growth = &mut recipe.growth;
    growth.method = super::GrowthMethod::Grown;
    (growth.tiers, growth.scaffolds, growth.sprouting) = (7, 0, 0);
    (growth.crown_base, growth.crown_width, growth.widest) = (0.32, 0.32, 0.35);
    (growth.lobes, growth.lobe_size, growth.gaps) = (0.8, 0.15, 0.35);
    (growth.buds, growth.leader, growth.crooked) = (2200, 0.9, 0.3);
    growth.leafy_below = super::Growth::default().leafy_below;
    (growth.fullness, growth.up) = (1.6, 0.3);
    recipe
}

#[test]
fn the_same_recipe_and_variant_give_the_same_tree() {
    for recipe in every_preset() {
        let a = generate(&recipe, 3);
        let b = generate(&recipe, 3);
        assert_eq!(a.levels.len(), b.levels.len());
        for (a, b) in a.levels.iter().zip(&b.levels) {
            for (a, b) in [(&a.base, &b.base), (&a.bark, &b.bark)] {
                assert_eq!(a.positions, b.positions, "{}", recipe.name);
                assert_eq!(a.indices, b.indices, "{}", recipe.name);
            }
        }
    }
}

#[test]
fn another_variant_is_another_tree() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let a = generate(&recipe, 0);
    let b = generate(&recipe, 1);
    assert_ne!(a.full().bark.positions, b.full().bark.positions);
}

#[test]
fn a_recipe_reads_back_as_written_and_fills_what_a_file_leaves_out() {
    for recipe in every_preset() {
        let read = TreeRecipe::from_json(&recipe.to_json()).unwrap();
        assert_eq!(read, recipe);
    }
    // An older or hand-written file: only a name and a trunk length, and a
    // field this engine doesn't know.
    let read =
        TreeRecipe::from_json(r#"{"name": "Mine", "trunk": {"length": 12}, "future": 1}"#).unwrap();
    assert_eq!(read.name, "Mine");
    assert_eq!(read.trunk.length, 12.0);
    assert_eq!(read.trunk.radius, super::Trunk::default().radius);
    // A newer format is refused, not misread.
    let newer = format!(r#"{{"format": {}}}"#, TREE_FORMAT + 1);
    assert!(TreeRecipe::from_json(&newer).is_err());
    assert!(TreeRecipe::from_json("not json").is_err());
}

#[test]
fn a_curve_runs_through_its_points_and_holds_its_ends() {
    let curve = Curve::new(&[[1.0, 0.0], [0.0, 1.0], [0.5, 0.8]]);
    assert_eq!(curve.at(-1.0), 1.0);
    assert_eq!(curve.at(0.0), 1.0);
    assert!((curve.at(0.25) - 0.9).abs() < 1e-6);
    assert!((curve.at(0.75) - 0.4).abs() < 1e-6);
    assert_eq!(curve.at(2.0), 0.0);
    assert_eq!(Curve::default().at(0.3), 1.0);
}

#[test]
fn every_branch_starts_inside_the_limb_it_grows_on() {
    // A palm has no branches.
    for recipe in every_preset().filter(|recipe| recipe.fronds.is_none()) {
        let tree = generate(&recipe, 2);
        let stems = &tree.skeleton.stems;
        assert!(
            stems.len() > 10,
            "{} grew {} limbs",
            recipe.name,
            stems.len()
        );
        for stem in stems.iter().skip(1) {
            let (parent, t) = stem.parent.expect("a branch has a parent");
            assert!(parent < stems.len() && stems[parent].level + 1 == stem.level);
            let (on, _, radius) = stems[parent].at(t);
            assert!(stem.points[0].distance(on) <= radius + 1e-4);
            // Never thicker than the limb it grows on.
            assert!(stem.radii[0] <= radius + 1e-4, "{}", recipe.name);
        }
    }
}

#[test]
fn branches_leave_their_parent_at_about_their_angle() {
    let mut recipe = in_levels(Preset::Oak);
    recipe.levels = vec![BranchLevel {
        angle: 60.0,
        angle_spread: 0.0,
        gravity: 0.0,
        upward: 0.0,
        randomness: 0.0,
        ..BranchLevel::default()
    }];
    let tree = generate(&recipe, 0);
    let stems = &tree.skeleton.stems;
    for stem in &stems[1..] {
        let (parent, t) = stem.parent.unwrap();
        let (_, along, _) = stems[parent].at(t);
        let angle = stem.direction(0).angle_between(along).to_degrees();
        assert!((angle - 60.0).abs() < 1.0, "{angle}");
    }
}

#[test]
fn the_pipe_model_thickens_the_trunk_under_its_limbs() {
    let mut recipe = in_levels(Preset::Oak);
    recipe.pipe = 0.0;
    let thin = generate(&recipe, 0);
    recipe.pipe = 1.0;
    let thick = generate(&recipe, 0);
    let trunk = |tree: &super::Tree| tree.skeleton.stems[0].at(0.5).2;
    assert!(trunk(&thick) > trunk(&thin));
    // Where nothing grows beyond, a limb keeps its own taper.
    let tip = |tree: &super::Tree| *tree.skeleton.stems[0].radii.last().unwrap();
    assert!((tip(&thick) - tip(&thin)).abs() < 1e-5);
}

#[test]
fn thin_limbs_are_left_out_with_what_would_grow_on_them() {
    let mut recipe = in_levels(Preset::Oak);
    let all = generate(&recipe, 0).skeleton.stems.len();
    recipe.mesh.min_radius = 0.2;
    let some = generate(&recipe, 0);
    assert!(some.skeleton.stems.len() < all);
    assert!(some.skeleton.stems.iter().all(|s| s.radii[0] >= 0.2));
}

#[test]
fn the_bark_is_a_clean_mesh_facing_out() {
    for recipe in every_preset() {
        for variant in 0..6 {
            let tree = generate(&recipe, variant);
            for level in &tree.levels {
                assert!(!level.base.indices.is_empty(), "{}", recipe.name);
                let name = format!("{} {variant}", recipe.name);
                clean_and_facing_out(&level.base, &format!("{name} base"));
                clean_and_facing_out(&level.bark, &format!("{name} bark"));
            }
        }
    }
}

fn clean_and_facing_out(mesh: &mesher::TreeMesh, name: &str) {
    {
        let n = mesh.positions.len();
        assert_eq!(mesh.normals.len(), n);
        assert_eq!(mesh.uvs.len(), n);
        assert_eq!(mesh.tangents.len(), n);
        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(mesh.indices.iter().all(|&i| (i as usize) < n));
        for (p, normal) in mesh.positions.iter().zip(&mesh.normals) {
            assert!(p.iter().all(|v| v.is_finite()), "{name}");
            let length = Vec3::from(*normal).length();
            assert!((length - 1.0).abs() < 1e-3, "{name}: {length}");
        }
        // Every triangle's winding agrees with its corners' normals (it
        // faces out), but for the ones too small to have a direction.
        let mut against = Vec::new();
        for triangle in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(mesh.positions[triangle[i] as usize]));
            let face = (b - a).cross(c - a);
            if face.length() < 1e-7 {
                continue;
            }
            let normal: Vec3 = triangle
                .iter()
                .map(|&i| Vec3::from(mesh.normals[i as usize]))
                .sum();
            if face.dot(normal) < 0.0 {
                against.push((triangle.to_vec(), [a, b, c]));
            }
        }
        assert!(
            against.is_empty(),
            "{name}: faces against their normals {against:?}"
        );
    }
}

#[test]
fn the_bark_texture_runs_on_along_each_limb_and_from_its_parent() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = generate(&recipe, 0);
    let stems = &tree.skeleton.stems;
    for stem in &stems[1..] {
        let (parent, t) = stem.parent.unwrap();
        let expected = stems[parent].v_start + stems[parent].length() * t;
        assert!((stem.v_start - expected).abs() < 1e-3);
        assert!(stem.along.windows(2).all(|w| w[1] >= w[0]));
    }
    // Around a limb, U makes whole repeats, so its seam meets itself.
    let corners = mesher::ring_corners(&recipe, stems[0].radii[0]) as usize;
    // (The grain's spiral shifts a whole ring alike.)
    let uvs = &tree.full().bark.uvs;
    let around = uvs[corners][0] - uvs[0][0];
    assert!(around >= 1.0 && (around - around.round()).abs() < 1e-4);
}

#[test]
fn rings_have_as_many_corners_as_their_thickness_needs_within_the_limits() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    assert_eq!(mesher::ring_corners(&recipe, 0.001), recipe.mesh.radial_min);
    assert_eq!(mesher::ring_corners(&recipe, 50.0), recipe.mesh.radial_max);
    let middle = mesher::ring_corners(&recipe, 0.3);
    assert!(middle > recipe.mesh.radial_min && middle < recipe.mesh.radial_max);
}

#[test]
fn a_tree_is_a_model_as_tall_as_it_was_grown() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        let model = tree.to_model(&recipe).unwrap();
        let names: Vec<&str> = model
            .primitives
            .iter()
            .map(|p| p.material.name.as_str())
            .collect();
        // A tree with bark of another look higher up has it after the bark.
        let upper = recipe.bark.upper.is_some();
        let bark: &[&str] = if upper {
            &["TrunkBase", "Bark", "UpperBark"]
        } else {
            &["TrunkBase", "Bark"]
        };
        // Flowers or berries come last, after the leaves.
        let names = match names.split_last() {
            Some((&"Blossoms", rest)) if recipe.leaves.blossoms.is_some() => rest.to_vec(),
            _ => names,
        };
        // A palm's fronds come last.
        let names = match names.split_last() {
            Some((&"Fronds", rest)) if recipe.fronds.is_some() => rest.to_vec(),
            _ => {
                assert!(recipe.fronds.is_none(), "{} has no fronds", recipe.name);
                names
            }
        };
        if recipe.leaves.enabled {
            assert_eq!(names[..names.len() - 1], *bark);
            assert_eq!(names.last(), Some(&"Leaves"));
            let leaves = &model.primitives[names.len() - 1].material;
            assert!(leaves.double_sided && leaves.translucency > 0.0 && leaves.flutter > 0.0);
        } else {
            assert_eq!(names, bark);
        }
        for primitive in &model.primitives {
            // The base sways with the rest, so they never part.
            assert_eq!(primitive.material.sway, model.primitives[1].material.sway);
            assert!(primitive.material.sway > 0.0);
            assert_eq!(primitive.lods.len(), tree.levels.len() - 1);
            // Fitted as the full model is: about its 1×1×1 box (a simpler
            // copy's grown leaves may reach a little past it).
            for copy in &primitive.lods {
                let far = copy
                    .positions
                    .iter()
                    .flatten()
                    .fold(0.0f32, |m, v| m.max(v.abs()));
                assert!(far <= 0.7, "{}: {far}", recipe.name);
            }
        }
        // The trunk's length and sunk foot, give or take its lean and the
        // limbs that reach above it.
        let tall = recipe.trunk.length + recipe.trunk.sink;
        // (A Joshua tree's arms reach far above its short trunk.)
        let most = if recipe.fronds.is_some() && !recipe.levels.is_empty() {
            2.6
        } else {
            1.6
        };
        assert!(
            model.size[1] > tall * 0.85 && model.size[1] < tall * most,
            "{}: {:?}",
            recipe.name,
            model.size
        );
    }
}

#[test]
fn every_copy_is_simpler_than_the_last_and_within_its_budget() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        assert_eq!(tree.levels.len(), 4, "{}", recipe.name);
        let budgets = std::iter::once(recipe.mesh.triangles)
            .chain(recipe.mesh.lods.iter().map(|lod| lod.triangles));
        let mut before = usize::MAX;
        for (level, budget) in tree.levels.iter().zip(budgets) {
            let triangles = level.triangles();
            assert!(triangles <= budget as usize, "{}: {triangles}", recipe.name);
            assert!(triangles < before, "{}: {triangles}", recipe.name);
            before = triangles;
        }
        assert!(tree.triangles() > 500, "{}", recipe.name);
    }
    // A tight budget leaves the thin limbs out, the trunk always in.
    let mut recipe = TreeRecipe::preset(Preset::Oak);
    let full = generate(&recipe, 0).triangles();
    recipe.mesh.triangles = (full / 3) as u32;
    let tight = generate(&recipe, 0);
    assert!(tight.triangles() <= full / 3);
    assert!(!tight.full().bark.indices.is_empty());
}

#[test]
fn simpler_copies_keep_the_limbs_where_they_are() {
    let tree = generate(&TreeRecipe::preset(Preset::Oak), 0);
    let bounds = |level: &super::TreeLevel| {
        level
            .base
            .positions
            .iter()
            .chain(&level.bark.positions)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p)))
            })
    };
    let (low, high) = bounds(tree.full());
    for level in &tree.levels[1..] {
        let (lo, hi) = bounds(level);
        assert!(lo.cmpge(low - 0.05).all() && hi.cmple(high + 0.05).all());
        // The trunk's top is the same point in every copy.
        let tip = |l: &super::TreeLevel| l.bark.positions[trunk_tip(&tree, l)];
        assert_eq!(tip(level), tip(tree.full()));
    }
}

/// Where the trunk's tip point is in a copy's bark: right after its rings.
fn trunk_tip(tree: &super::Tree, level: &super::TreeLevel) -> usize {
    // The trunk's tube comes first; its tip is the first corner with the
    // tip's own normal, straight along the trunk.
    let along = tree.skeleton.stems[0].direction(tree.skeleton.stems[0].points.len() - 1);
    level
        .bark
        .normals
        .iter()
        .position(|n| Vec3::from(*n).distance(along) < 1e-6)
        .unwrap()
}

#[test]
fn the_trunk_base_meets_the_trunk_without_a_gap() {
    for mut recipe in every_preset() {
        // Bark of another look higher up takes triangles from both, but
        // not one corner moves (`bark_of_another_look_starts_part_way_up`).
        recipe.bark.upper = None;
        let tree = generate(&recipe, 0);
        for level in &tree.levels {
            let trunk = mesher::ring_corners(&recipe, tree.skeleton.stems[0].radii[0]);
            // The trunk's corners in this copy: its first ring's U reaches
            // a whole number again at the last corner.
            let first_ring: Vec<Vec3> = level
                .bark
                .positions
                .iter()
                .zip(&level.bark.uvs)
                .take_while(|(_, uv)| uv[1] == level.bark.uvs[0][1])
                .map(|(p, _)| Vec3::from(*p))
                .collect();
            let n = first_ring.len() - 1;
            assert!(n as u32 <= trunk);
            let base = &level.base.positions;
            let top_count = base
                .iter()
                .rev()
                .zip(level.base.uvs.iter().rev())
                .take_while(|(_, uv)| uv[1] == level.base.uvs.last().unwrap()[1])
                .count();
            let top: Vec<Vec3> = base[base.len() - top_count..]
                .iter()
                .map(|p| Vec3::from(*p))
                .collect();
            let times = (top.len() - 1) / n;
            assert_eq!((top.len() - 1) % n, 0, "{}", recipe.name);
            for (j, point) in top.iter().enumerate() {
                let low = first_ring[j / times];
                let high = first_ring[(j / times + 1).min(n)];
                let f = (j % times) as f32 / times as f32;
                let on = low.lerp(high, f);
                assert!(point.distance(on) < 1e-4, "{}: {j}", recipe.name);
            }
        }
    }
}

#[test]
fn buttresses_swell_the_base_only_where_it_is_detailed() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = generate(&recipe, 0);
    let trunk = &tree.skeleton.stems[0];
    // How far round the ground's ring the radius swings, as a share.
    let swing = |level: &super::TreeLevel| {
        // (across the ground: the lowest ring lies flat, deep under it)
        let ring = level
            .base
            .positions
            .iter()
            .take_while(|p| p[1] == level.base.positions[0][1])
            .count();
        let center = trunk.points[0];
        let radii: Vec<f32> = level.base.positions[..ring]
            .iter()
            .map(|p| Vec2::new(p[0] - center.x, p[2] - center.z).length())
            .collect();
        let max = radii.iter().copied().fold(0.0, f32::max);
        let min = radii.iter().copied().fold(f32::INFINITY, f32::min);
        max / min - 1.0
    };
    assert!(
        swing(tree.full()) > recipe.trunk.buttress * 0.6,
        "{}",
        swing(tree.full())
    );
    // The coarsest copies' bases are plain round tubes.
    let last = tree.levels.last().unwrap();
    assert!(swing(last) < 0.02, "{}", swing(last));
}

#[test]
fn leafy_trees_have_leaves_in_every_copy_with_their_crown_data() {
    for recipe in every_preset().filter(|r| r.leaves.enabled) {
        let tree = generate(&recipe, 0);
        let full = &tree.full().leaves;
        assert!(
            full.triangles() > 1000,
            "{}: {}",
            recipe.name,
            full.triangles()
        );
        assert_eq!(
            tree.leaf_clusters
                * recipe.leaves.per_cluster as usize
                * super::leaves::leaf_triangles(super::leaves::bends(&recipe.leaves)),
            full.triangles()
        );
        for level in &tree.levels {
            let leaves = &level.leaves;
            assert_eq!(leaves.crown.len(), leaves.positions.len());
            for crown in &leaves.crown {
                let out = Vec3::new(crown[0], crown[1], crown[2]);
                assert!((out.length() - 1.0).abs() < 1e-3);
                assert!((0.0..=1.0).contains(&crown[3]));
            }
            assert!(level.bark.crown.is_empty() && level.base.crown.is_empty());
            if !leaves.indices.is_empty() {
                clean_and_facing_out(leaves, &recipe.name);
            }
        }
        // A simpler copy's leaves are the first clusters' (same places):
        // its first card's base (between its first and last corners) is
        // where the full tree's first leaf starts, give or take its fold.
        let lod1 = &tree.levels[1].leaves;
        assert!(lod1.triangles() < full.triangles());
        let corner = |mesh: &mesher::TreeMesh, i: usize| Vec3::from(mesh.positions[i]);
        let base = (corner(lod1, 0) + corner(lod1, 3)) / 2.0;
        let full_base = if recipe.leaves.textured() {
            // The last of six corners, or of four on a stiff card.
            let last = if super::leaves::bends(&recipe.leaves) {
                5
            } else {
                3
            };
            (corner(full, 0) + corner(full, last)) / 2.0
        } else {
            corner(full, 0)
        };
        let gap = base.distance(full_base);
        assert!(gap < recipe.leaves.size * 0.2, "{}: {gap}", recipe.name);
    }
    let dead = generate(&TreeRecipe::preset(Preset::Dead), 0);
    assert!(dead.levels.iter().all(|l| l.leaves.indices.is_empty()));
}

#[test]
fn the_crown_shades_itself_and_thins_where_dark() {
    let mut recipe = TreeRecipe::preset(Preset::Oak);
    // Few clusters of few leaves, so neither crown is cut to the triangle
    // budget.
    (recipe.leaves.clusters, recipe.leaves.per_cluster) = (1.0, 3);
    recipe.leaves.shade_thinning = 0.0;
    let dense = generate(&recipe, 0);
    recipe.leaves.shade_thinning = 1.0;
    let thinned = generate(&recipe, 0);
    assert!(thinned.leaf_clusters < dense.leaf_clusters);
    // Low in the crown is darker than its top.
    let leaves = &dense.full().leaves;
    let crown = dense.crown;
    let (mut low, mut high) = ((0.0, 0), (0.0, 0));
    for (p, c) in leaves.positions.iter().zip(&leaves.crown) {
        let y = p[1] - crown.center.y;
        if y < -crown.half_size.y * 0.3 {
            low = (low.0 + c[3], low.1 + 1);
        } else if y > crown.half_size.y * 0.3 {
            high = (high.0 + c[3], high.1 + 1);
        }
    }
    assert!(low.1 > 0 && high.1 > 0);
    assert!(low.0 / low.1 as f32 + 0.1 < high.0 / high.1 as f32);
}

#[test]
fn any_first_few_leaf_clusters_spread_over_the_whole_crown() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = generate(&recipe, 0);
    let leaves = &tree.full().leaves;
    let per_cluster = recipe.leaves.per_cluster as usize * 6;
    let bounds = |corners: &[[f32; 3]]| {
        corners
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p)))
            })
    };
    let (lo, hi) = bounds(&leaves.positions);
    let first = tree.leaf_clusters / 10 * per_cluster;
    let (flo, fhi) = bounds(&leaves.positions[..first]);
    let share = (fhi - flo) / (hi - lo);
    assert!(share.min_element() > 0.6, "{share}");
}

#[test]
fn leaves_have_places_on_the_outer_half_of_the_finest_limbs() {
    let recipe = in_levels(Preset::Oak);
    let tree = generate(&recipe, 0);
    assert!(!tree.leaf_anchors.is_empty());
    let deepest = tree.skeleton.stems.iter().map(|s| s.level).max().unwrap();
    assert_eq!(deepest, recipe.levels.len());
    assert!(
        tree.leaf_anchors
            .iter()
            .all(|a| a.position.is_finite() && (a.direction.length() - 1.0).abs() < 1e-3)
    );
}

/// Writes each preset's bark as an OBJ into `AXCENITY_TREE_OBJ` (a folder),
/// to look at outside the engine. `cargo test -p axcenity-procedural
/// write_preset_trees -- --ignored`.
#[test]
#[ignore]
fn write_preset_trees() {
    let Ok(folder) = std::env::var("AXCENITY_TREE_OBJ") else {
        return;
    };
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        let named = tree
            .levels
            .iter()
            .enumerate()
            .map(|(index, level)| (format!("LOD{index}"), level))
            .chain(tree.proxy.iter().map(|level| ("PROXY".to_owned(), level)));
        for (index, level) in named {
            let mut obj = String::new();
            let mut offset = 1;
            for (name, mesh) in [
                ("TrunkBase", &level.base),
                ("Bark", &level.bark),
                ("Leaves", &level.leaves),
            ] {
                obj.push_str(&format!("o {name}\n"));
                for p in &mesh.positions {
                    obj.push_str(&format!("v {} {} {}\n", p[0], p[1], p[2]));
                }
                for n in &mesh.normals {
                    obj.push_str(&format!("vn {} {} {}\n", n[0], n[1], n[2]));
                }
                for uv in &mesh.uvs {
                    obj.push_str(&format!("vt {} {}\n", uv[0], 1.0 - uv[1]));
                }
                for t in mesh.indices.chunks(3) {
                    let [a, b, c] = [t[0] + offset, t[1] + offset, t[2] + offset];
                    obj.push_str(&format!("f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}\n"));
                }
                offset += mesh.positions.len() as u32;
            }
            let path = std::path::Path::new(&folder).join(format!("{}_{index}.obj", recipe.name));
            std::fs::write(&path, obj).unwrap();
            println!(
                "{} {index}: {} triangles (base {})",
                recipe.name,
                level.triangles(),
                level.base.triangles()
            );
        }
        println!("{}: {} limbs", recipe.name, tree.skeleton.stems.len());
    }
}

#[test]
fn textured_leaves_are_cards_showing_one_leaf_of_their_picture_each() {
    for recipe in every_preset().filter(|r| r.leaves.enabled) {
        assert!(recipe.leaves.textured(), "{}", recipe.name);
        let tree = generate(&recipe, 0);
        let materials = super::Tree::textures(&recipe);
        let leaves = materials.iter().find(|m| m.material == "Leaves").unwrap();
        assert_eq!(
            leaves.color.as_deref(),
            Some(recipe.leaves.texture.as_str())
        );
        for level in &tree.levels {
            let mesh = &level.leaves;
            // Six corners a card when detailed (folded along its midrib),
            // four in the simpler copies.
            let corners = match mesh.positions.len() * 2 / mesh.triangles().max(1) {
                3 => 6,
                4 => 4,
                ratio => panic!("{}: {ratio}", recipe.name),
            };
            for card in mesh.uvs.chunks(corners) {
                let inside = |cell: &[f32; 4]| {
                    card.iter().all(|uv| {
                        (cell[0] - 1e-4..=cell[2] + 1e-4).contains(&uv[0])
                            && (cell[1] - 1e-4..=cell[3] + 1e-4).contains(&uv[1])
                    })
                };
                assert!(
                    recipe.leaves.cells.iter().any(inside),
                    "{}: {card:?}",
                    recipe.name
                );
            }
        }
    }
    let plain = TreeRecipe::preset(Preset::Dead);
    assert!(
        super::Tree::textures(&plain)
            .iter()
            .all(|m| m.material != "Leaves")
    );
}

/// Prints each preset's limbs per level and triangles per copy, to check
/// budgets: `cargo test -p axcenity-procedural print_tree_stats -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn print_tree_stats() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        let mut per_level = [0usize; 6];
        for stem in &tree.skeleton.stems {
            per_level[stem.level] += 1;
        }
        println!(
            "{}: limbs per level {:?}",
            recipe.name,
            &per_level[..=recipe.levels.len()]
        );
        let frame = leaf_frame(&tree.full().leaves);
        let proxy = tree.proxy.iter().map(|p| ("proxy".to_owned(), p));
        for (index, level) in tree
            .levels
            .iter()
            .enumerate()
            .map(|(i, l)| (format!("LOD{i}"), l))
            .chain(proxy)
        {
            let (cells, fragments) = leaf_layers(&level.leaves, frame);
            println!(
                "  {index}: base {} bark {} leaves {} = {}; leaf cards from the side: {:.0}% of the crown's box covered, {:.2} layers deep",
                level.base.triangles(),
                level.bark.triangles(),
                level.leaves.triangles(),
                level.triangles(),
                cells * 100.0,
                fragments / cells.max(1e-6),
            );
        }
    }
}

/// The side view the leaf cards are counted in: the full tree's leaves'
/// box seen along +Z, `(low, high)` in X and Y.
fn leaf_frame(leaves: &mesher::TreeMesh) -> (glam::Vec2, glam::Vec2) {
    leaves.positions.iter().fold(
        (
            glam::Vec2::splat(f32::INFINITY),
            glam::Vec2::splat(f32::NEG_INFINITY),
        ),
        |(low, high), p| {
            let q = glam::Vec2::new(p[0], p[1]);
            (low.min(q), high.max(q))
        },
    )
}

/// The leaf cards of `leaves` seen from the side (along +Z) on a grid over
/// `frame`: the share of its cells any card covers, and the cards over all
/// cells counted together as a share of the cells (each a fragment the
/// cut-out test runs on, so their sum over the covered share is how many
/// layers deep the crown is drawn).
fn leaf_layers(leaves: &mesher::TreeMesh, frame: (glam::Vec2, glam::Vec2)) -> (f32, f32) {
    const GRID: usize = 160;
    let (low, high) = frame;
    let size = (high - low).max(glam::Vec2::splat(1e-3));
    let mut count = vec![0u32; GRID * GRID];
    let cell = |p: [f32; 3]| (glam::Vec2::new(p[0], p[1]) - low) / size * GRID as f32;
    for t in leaves.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| cell(leaves.positions[t[i] as usize]));
        let lo = a.min(b).min(c).floor().max(glam::Vec2::ZERO);
        let hi = a
            .max(b)
            .max(c)
            .ceil()
            .min(glam::Vec2::splat(GRID as f32 - 1.0));
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-9 {
            continue;
        }
        for y in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let p = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = (b - p).perp_dot(c - p) / area;
                let w1 = (c - p).perp_dot(a - p) / area;
                if w0 >= 0.0 && w1 >= 0.0 && w0 + w1 <= 1.0 {
                    count[x + GRID * y] += 1;
                }
            }
        }
    }
    let total = (GRID * GRID) as f32;
    let covered = count.iter().filter(|&&n| n > 0).count() as f32 / total;
    let fragments = count.iter().map(|&n| n as f32).sum::<f32>() / total;
    (covered, fragments)
}

#[test]
fn simpler_copies_keep_the_crowns_shell_and_draw_fewer_layers() {
    for mut recipe in every_preset().filter(|r| r.leaves.enabled) {
        // Whole cells, whose foot is between the first and last corners.
        recipe.leaves.trim_cards = false;
        let tree = generate(&recipe, 0);
        let (clusters, crown) = super::leaves::clusters(&recipe, &tree.leaf_anchors);
        let frame = leaf_frame(&tree.full().leaves);
        let (full_cover, full_fragments) = leaf_layers(&tree.full().leaves, frame);
        for (index, lod) in recipe.mesh.lods.iter().enumerate().take(2) {
            let leaves = &tree.levels[index + 1].leaves;
            // No card stands inside the copy's shell: each card's foot
            // (between its first and last corners) is near its cluster's
            // place, up its short stalk.
            let shell = super::leaves::Shell::of(&clusters, &crown);
            let deepest = leaves
                .positions
                .chunks_exact(4)
                .map(|card| shell.depth((Vec3::from(card[0]) + Vec3::from(card[3])) / 2.0))
                .fold(f32::INFINITY, f32::min);
            assert!(
                deepest > lod.shell * 0.5,
                "{} LOD{}: {deepest}",
                recipe.name,
                index + 1
            );
            assert!(
                clusters.iter().any(|c| shell.inside(c, lod.shell)),
                "{}: nothing to leave out",
                recipe.name
            );
            // The outline stays about as full, drawn in fewer layers.
            let (cover, fragments) = leaf_layers(leaves, frame);
            assert!(
                cover > full_cover * 0.75,
                "{} LOD{}: {cover} {full_cover}",
                recipe.name,
                index + 1
            );
            let (layers, full_layers) = (fragments / cover, full_fragments / full_cover);
            assert!(
                layers < full_layers * 0.9,
                "{} LOD{}: {layers} {full_layers}",
                recipe.name,
                index + 1
            );
        }
    }
}

#[test]
fn the_stand_in_is_thick_limbs_and_a_few_big_cards_on_the_crowns_shell() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        let detail = recipe.mesh.proxy.as_ref().unwrap();
        let proxy = tree.proxy.as_ref().expect("a stand-in");
        assert!(
            proxy.triangles() <= detail.triangles as usize,
            "{}",
            recipe.name
        );
        assert!(proxy.bark.triangles() > 0);
        assert_eq!(proxy.bark.colors.len(), proxy.bark.positions.len());
        // Fewer triangles than the farthest drawn copy but one.
        let lod2 = &tree.levels[2];
        assert!(proxy.triangles() < lod2.triangles(), "{}", recipe.name);
        if !recipe.leaves.enabled {
            assert!(proxy.leaves.indices.is_empty());
            continue;
        }
        // Crossed pairs of cards (two triangles each).
        assert_eq!(proxy.leaves.triangles() % 4, 0);
        let frame = leaf_frame(&tree.full().leaves);
        let (full_cover, full_fragments) = leaf_layers(&tree.full().leaves, frame);
        let (cover, fragments) = leaf_layers(&proxy.leaves, frame);
        // About the crown's outline, a quarter fewer layers deep at least
        // (a broadleaf's, a third as many).
        assert!(
            cover > full_cover * 0.6,
            "{}: {cover} {full_cover}",
            recipe.name
        );
        let (layers, full_layers) = (fragments / cover, full_fragments / full_cover);
        assert!(
            layers < full_layers * 0.75,
            "{}: {layers} {full_layers}",
            recipe.name
        );
    }
}

#[test]
fn the_model_keeps_the_stand_in_apart_and_the_file_names_it() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = generate(&recipe, 0);
    let model = tree.to_model(&recipe).unwrap();
    assert_eq!(model.proxy.len(), 2);
    assert_eq!(model.primitives.len(), 3);
    assert_eq!(model.proxy[1].material.name, "Leaves");
    // Placed as the model is: inside its unit box, give or take.
    assert!(
        model
            .proxy
            .iter()
            .flat_map(|p| &p.positions)
            .all(|p| p.iter().all(|v| v.abs() <= 0.6))
    );
    let objects = tree.objects(&recipe);
    let names: Vec<&str> = objects.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Tree", "Tree_LOD1", "Tree_LOD2", "Tree_PROXY"]);
}

#[test]
fn side_limbs_are_welded_onto_their_parents() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        // (A slender birch's limbs are all fine twigs.)
        if let Some(share) = mesher::welded_share(&recipe, &tree.skeleton) {
            assert!(share > 0.6, "{}: {share}", recipe.name);
        }
    }
}

#[test]
fn limbs_carry_on_into_terminal_twigs() {
    let recipe = in_levels(Preset::Oak);
    assert!(recipe.levels[2].terminal);
    let tree = generate(&recipe, 0);
    let stems = &tree.skeleton.stems;
    // Every limb of the level before whose tip is thick enough to mesh a
    // twig has one growing on from it, about straight on.
    let parents: Vec<usize> = (0..stems.len())
        .filter(|&i| {
            // (Its tip after the pipe model; a little thicker than when the
            // twig grew.)
            stems[i].level == 2 && *stems[i].radii.last().unwrap() >= recipe.mesh.min_radius * 1.5
        })
        .collect();
    assert!(parents.len() >= 10, "{}", parents.len());
    let carried = parents
        .iter()
        .filter(|&&parent| {
            let tip = stems[parent].direction(stems[parent].points.len() - 1);
            stems.iter().any(|child| {
                child.parent == Some((parent, 1.0)) && child.direction(0).dot(tip) > 0.7
            })
        })
        .count();
    assert_eq!(carried, parents.len());
}

#[test]
fn the_roots_spread_under_the_ground() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        let trunk = &tree.skeleton.stems[0];
        assert!((trunk.points[0].y + recipe.trunk.sink).abs() < 0.01);
        // (a clump has no trunk at the ground to spread from)
        if recipe.growth.clump <= 0.0 {
            let at_ground = trunk.at(recipe.trunk.sink / trunk.length()).2;
            assert!(trunk.radii[0] > at_ground * 1.3, "{}", recipe.name);
        }
        let base = &tree.full().base;
        let lowest = base
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        // At least 25 cm down all round, deeper under a wide foot, for a
        // slope (`a_trunks_foot_runs_on_under_the_ground_as_a_wall`); a
        // clump's foot is all under the soil as it was.
        let deep = if recipe.growth.clump > 0.0 {
            -1.2..=-0.3
        } else {
            -4.0..=-0.25 / 0.35
        };
        assert!(deep.contains(&lowest), "{}: {lowest}", recipe.name);
    }
}

#[test]
fn a_trunks_foot_runs_on_steeply_down_under_the_ground() {
    // The coordinator's Oak review (2026-12-29): under the ground its foot
    // spread out into a shelf, which its lean lifted out of the soil on one
    // side as a thin sheet on the grass and left as a cut edge just above
    // it on the other. Under the ground it now goes on steeply down (its
    // roots running on into the soil, the next review), a quarter of a
    // metre and more under its outer edge, so it is buried on a slope of
    // 15 degrees too.
    for recipe in every_preset() {
        if recipe.growth.clump > 0.0 || recipe.growth.stems > 0 {
            continue;
        }
        let tree = generate(&recipe, 0);
        let base = &tree.full().base.positions;
        let centre = tree.skeleton.stems[0]
            .at(recipe.trunk.sink / tree.skeleton.stems[0].length())
            .0;
        let out = |p: &[f32; 3]| Vec2::new(p[0] - centre.x, p[2] - centre.z).length();
        // (its edge at the ground, and how high that is)
        let (at_ground, edge) = base
            .iter()
            .filter(|p| (0.0..0.3).contains(&p[1]))
            .map(|p| (out(p), p[1]))
            .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        assert!(at_ground > 0.0, "{}", recipe.name);
        // Past that edge, at least as far down from it as out (and 2 cm
        // for the drift of a leaning foot).
        for p in base.iter().filter(|p| p[1] < -0.05) {
            let past = out(p) - at_ground * 1.05 - 0.05;
            assert!(
                past <= edge - p[1],
                "{}: {past} out past its foot only {} under its edge",
                recipe.name,
                edge - p[1]
            );
        }
        let lowest = base.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        assert!(
            // (a leaning foot's edge drifts from where it stands)
            lowest <= -(0.25 / 0.35 + (15f32).to_radians().tan() * at_ground * 0.9),
            "{}: {lowest} for a foot {at_ground} wide",
            recipe.name
        );
    }
}

#[test]
fn a_broadleafs_foot_swells_out_of_a_column_not_a_cone() {
    // Paul's Maple forest (showcase draft 6): seen from above, every bare
    // trunk tapered from its foot to its crown like a stump. The flare is
    // over near the ground; above it the trunk is a column.
    for (preset, saved) in [Preset::Oak, Preset::Maple]
        .into_iter()
        .flat_map(|preset| [(preset, false), (preset, true)])
    {
        let mut recipe = TreeRecipe::preset(preset);
        if saved {
            // As a recipe saved before 2026-12-21 has it.
            recipe.trunk.flare_height = 2.5;
            recipe.trunk.buttress_height = 3.0;
        }
        let tree = generate(&recipe, 0);
        let trunk = &tree.skeleton.stems[0];
        let crown = recipe.growth.crown_base * recipe.trunk.length;
        let radius_at = |h: f32| trunk.at((h + recipe.trunk.sink) / trunk.length()).2;
        let foot = radius_at(0.05);
        let middle = radius_at(crown * 0.5);
        let top = radius_at(crown * 0.95);
        assert!(
            foot > middle * 1.2,
            "{}: no flare ({foot} vs {middle})",
            recipe.name
        );
        assert!(
            middle < top * 1.05,
            "{}: the bare trunk tapers like a cone ({middle} halfway vs {top} under the crown)",
            recipe.name
        );
    }
}

#[test]
fn a_dead_tree_ends_in_weathered_splinters_and_snags() {
    let recipe = TreeRecipe::preset(Preset::Dead);
    let tree = generate(&recipe, 0);
    let stems = &tree.skeleton.stems;
    assert!(stems[0].broken);
    let snags = stems.iter().filter(|stem| stem.broken).count();
    assert!(snags >= 4, "{snags}");
    let bark = &tree.full().bark;
    assert_eq!(bark.weathering.len(), bark.positions.len());
    // Splinters are bare wood; the bark weathers going up, none at the foot.
    let splinters = bark.weathering.iter().filter(|&&w| w == 1.0).count();
    assert!(splinters > 0);
    let top = stems[0].points.last().unwrap().y;
    for (w, p) in bark.weathering.iter().zip(&bark.positions) {
        assert!((0.0..=1.0).contains(w));
        if p[1] < top * 0.2 {
            assert_eq!(*w, 0.0);
        }
    }
    let base = &tree.full().base;
    for (w, p) in base.weathering.iter().zip(&base.positions) {
        if p[1] < top * 0.2 {
            assert_eq!(*w, 0.0);
        }
    }
    // A living oak's only broken ends are the stumps of limbs it lost,
    // on its trunk.
    let oak = generate(&TreeRecipe::preset(Preset::Oak), 0);
    assert!(
        oak.skeleton
            .stems
            .iter()
            .all(|stem| !stem.broken || stem.parent.map(|p| p.0) == Some(0))
    );
}

#[test]
fn a_pine_set_out_in_levels_has_whorls_with_dead_stubs_at_the_bottom() {
    let recipe = in_levels(Preset::Pine);
    let level = &recipe.levels[0];
    let tree = generate(&recipe, 0);
    let stems = &tree.skeleton.stems;
    let mut heights: Vec<f32> = stems
        .iter()
        .filter(|s| s.level == 1)
        .map(|s| s.parent.unwrap().1)
        .collect();
    heights.sort_by(f32::total_cmp);
    // Tiers: limbs of one whorl start within a few hundredths of each
    // other, and the tiers are far apart.
    let gap = (level.end - level.start) / level.whorls as f32;
    let tiers = 1 + heights
        .windows(2)
        .filter(|pair| pair[1] - pair[0] > gap * 0.5)
        .count();
    assert_eq!(tiers, level.whorls as usize, "{heights:?}");
    // The lowest boughs are dead stubs: snapped, bare and leafless.
    let stubs: Vec<usize> = (0..stems.len())
        .filter(|&i| stems[i].level == 1 && stems[i].parent.unwrap().1 < level.bare_below)
        .collect();
    assert!(!stubs.is_empty());
    for &i in &stubs {
        assert!(stems[i].broken);
        assert!(stems.iter().all(|s| s.parent.map(|p| p.0) != Some(i)));
    }
    let lowest_leaf = tree
        .leaf_anchors
        .iter()
        .map(|a| a.position.y)
        .fold(f32::INFINITY, f32::min);
    let highest_stub = stubs
        .iter()
        .map(|&i| stems[i].points[0].y)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(lowest_leaf > highest_stub, "{lowest_leaf} {highest_stub}");
}

#[test]
fn clusters_toward_a_pines_top_are_smaller_and_turned_up() {
    // (The Pine's own tufts are as big at its top and not turned up, for
    // a full, rounded top.)
    let mut recipe = TreeRecipe::preset(Preset::Pine);
    (recipe.leaves.top_scale, recipe.leaves.top_lift) = (0.6, 0.6);
    let tree = generate(&recipe, 0);
    let (clusters, crown) = super::leaves::clusters(&recipe, &tree.leaf_anchors);
    let top = crown.center.y + crown.half_size.y * 0.8;
    let middle = crown.center.y;
    let (high, low): (Vec<_>, Vec<_>) = clusters
        .iter()
        .filter(|c| c.position.y > top || c.position.y < middle)
        .partition(|c| c.position.y > top);
    assert!(!high.is_empty() && !low.is_empty());
    let mean = |set: &[&super::leaves::Cluster], f: &dyn Fn(&super::leaves::Cluster) -> f32| {
        set.iter().map(|c| f(c)).sum::<f32>() / set.len() as f32
    };
    assert!(mean(&high, &|c| c.scale) < 0.85);
    assert!(mean(&low, &|c| c.scale) > 0.99);
    assert!(mean(&high, &|c| c.axis.y) > mean(&low, &|c| c.axis.y) + 0.2);
}

#[test]
fn a_broadleaf_crown_keeps_air_pockets_inside_but_a_full_outline() {
    let mut recipe = TreeRecipe::preset(Preset::Oak);
    recipe.leaves.pockets = 0.0;
    let anchors = generate(&recipe, 0).leaf_anchors;
    let (solid, crown) = super::leaves::clusters(&recipe, &anchors);
    recipe.leaves.pockets = 0.5;
    let (holed, _) = super::leaves::clusters(&recipe, &anchors);
    let depth = |p: Vec3| ((p - crown.center) / crown.half_size).length();
    let inner =
        |set: &[super::leaves::Cluster]| set.iter().filter(|c| depth(c.position) < 0.8).count();
    let outer = |set: &[super::leaves::Cluster]| set.len() - inner(set);
    assert!((inner(&holed) as f32) < inner(&solid) as f32 * 0.85);
    // The shell is thinned by shade a little differently, never by pockets.
    assert!(outer(&holed) as f32 > outer(&solid) as f32 * 0.9);
}

#[test]
fn built_in_pictures_cards_are_trimmed_to_their_leaves_with_as_many_triangles() {
    let area = |mesh: &mesher::TreeMesh| {
        mesh.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.positions[i as usize]));
                (b - a).cross(c - a).length() * 0.5
            })
            .sum::<f32>()
    };
    let cells = super::recipe::textures::spray_cells();
    for recipe in every_preset().filter(|r| r.leaves.enabled && r.leaves.textured()) {
        let mut whole = recipe.clone();
        whole.leaves.trim_cards = false;
        let (trimmed, whole) = (generate(&recipe, 0), generate(&whole, 0));
        for (a, b) in trimmed.levels.iter().zip(&whole.levels) {
            // The same cards and triangles, so budgets and LODs hold.
            assert_eq!(
                a.leaves.triangles(),
                b.leaves.triangles(),
                "{}",
                recipe.name
            );
        }
        let (a, b) = (area(&trimmed.full().leaves), area(&whole.full().leaves));
        assert!(a < b * 0.8, "{}: {a} of {b}", recipe.name);
        // Each card's corners stay in one cell of the picture, so no
        // neighbour's twig shows.
        let leaves = &trimmed.full().leaves;
        // Six corners a card that bends, four a stiff one.
        let corners = if super::leaves::bends(&recipe.leaves) {
            6
        } else {
            4
        };
        for card in leaves.uvs.chunks_exact(corners) {
            let share = 1.0 / corners as f32;
            let middle = card.iter().fold([0.0, 0.0], |m, uv| {
                [m[0] + uv[0] * share, m[1] + uv[1] * share]
            });
            let cell = cells
                .iter()
                .find(|c| (c[0]..=c[2]).contains(&middle[0]) && (c[1]..=c[3]).contains(&middle[1]))
                .expect("a card inside the picture");
            for uv in card {
                assert!(
                    (cell[0] - 1e-4..=cell[2] + 1e-4).contains(&uv[0]),
                    "{}: {uv:?}",
                    recipe.name
                );
                assert!(
                    (cell[1] - 1e-4..=cell[3] + 1e-4).contains(&uv[1]),
                    "{}: {uv:?}",
                    recipe.name
                );
            }
        }
    }
    // A picture of your own keeps whole cells.
    let mut own = TreeRecipe::preset(Preset::Oak);
    own.leaves.texture = "textures/my_leaves.png".into();
    let mut whole = own.clone();
    whole.leaves.trim_cards = false;
    assert_eq!(
        generate(&own, 0).full().leaves.positions,
        generate(&whole, 0).full().leaves.positions
    );
}

#[test]
fn leaf_cards_face_out_of_the_crown_in_crossed_pairs_with_bent_light() {
    for mut recipe in every_preset().filter(|r| r.leaves.enabled) {
        // Whole cells, whose foot is between the first and last corners.
        recipe.leaves.trim_cards = false;
        let tree = generate(&recipe, 0);
        let leaves = &tree.full().leaves;
        let crown = tree.crown;
        // Six corners a card that bends, four a stiff one; the last is
        // the foot's other corner either way.
        let corners = if super::leaves::bends(&recipe.leaves) {
            6
        } else {
            4
        };
        let last = corners - 1;
        let cards = leaves.positions.len() / corners;
        let (mut outward, mut crossed, mut bent) = (0, 0, 0.0);
        let face = |card: usize| {
            let p = |k: usize| Vec3::from(leaves.positions[card * corners + k]);
            (p(1) - p(0)).cross(p(last) - p(0)).normalize_or_zero()
        };
        for card in 0..cards {
            let p = |k: usize| Vec3::from(leaves.positions[card * corners + k]);
            // Its four outer corners.
            let middle = if corners == 6 {
                (p(0) + p(2) + p(3) + p(5)) / 4.0
            } else {
                (p(0) + p(1) + p(2) + p(3)) / 4.0
            };
            let f = face(card);
            if f.dot(crown.normal(middle)) > 0.0 {
                outward += 1;
            }
            // Crosswise to the card before, from the same foot.
            if card > 0 {
                let q = |k: usize| Vec3::from(leaves.positions[(card - 1) * corners + k]);
                // (Give or take the fold, which lifts a card off its foot.)
                let foot = |a: Vec3, b: Vec3| (a + b) / 2.0;
                let same_foot = foot(p(0), p(last)).distance(foot(q(0), q(last)))
                    < recipe.leaves.fold * recipe.leaves.size * 2.0 + 1e-4;
                if same_foot && f.dot(face(card - 1)).abs() < 0.3 {
                    crossed += 1;
                }
            }
            for k in 0..corners {
                let n = Vec3::from(leaves.normals[card * corners + k]);
                bent += 1.0 - n.dot(f).clamp(-1.0, 1.0);
            }
        }
        let share = outward as f32 / cards as f32;
        assert!(share > 0.7, "{}: {share}", recipe.name);
        // (Pine brushes and spruce shelves aren't crossed.)
        assert!(
            recipe.leaves.crossed < 0.1 || crossed as f32 > cards as f32 * 0.1,
            "{}: {crossed} of {cards}",
            recipe.name
        );
        // On average the light leans well off the flat card.
        let bent = bent / (cards * corners) as f32;
        assert!(bent > 0.05, "{}: {bent}", recipe.name);
    }
}

#[test]
fn every_corner_carries_its_packed_colour() {
    for recipe in every_preset() {
        let tree = generate(&recipe, 0);
        for level in &tree.levels {
            for mesh in [&level.base, &level.bark, &level.leaves] {
                assert_eq!(mesh.colors.len(), mesh.positions.len(), "{}", recipe.name);
                assert!(
                    mesh.colors
                        .iter()
                        .all(|c| c.iter().all(|v| (0.0..=1.0).contains(v))),
                    "{}",
                    recipe.name
                );
            }
        }
        // The weathering rides in A.
        let bark = &tree.full().bark;
        for (color, weathering) in bark.colors.iter().zip(&bark.weathering) {
            assert!((color[3] - weathering).abs() < 1e-6);
        }
    }
}

#[test]
fn the_packed_colour_sways_out_along_the_limbs_and_flutters_at_the_tips() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = generate(&recipe, 0);
    let full = tree.full();
    let mean = |values: &mut dyn Iterator<Item = f32>| {
        let (sum, count) = values.fold((0.0, 0), |(s, n), v| (s + v, n + 1));
        sum / count.max(1) as f32
    };
    // G: the trunk's foot stands still, the twigs ride the wind.
    let base_sway = mean(&mut full.base.colors.iter().map(|c| c[1]));
    let leaf_sway = mean(&mut full.leaves.colors.iter().map(|c| c[1]));
    assert!(base_sway < 0.05, "{base_sway}");
    assert!(leaf_sway > base_sway + 0.2, "{leaf_sway}");
    // B: thick wood doesn't flutter; leaves do, their tips most.
    let base_flutter = mean(&mut full.base.colors.iter().map(|c| c[2]));
    assert!(base_flutter < 1e-3);
    let leaves = &full.leaves;
    let corner = |card: usize, k: usize| leaves.colors[card * 6 + k][2];
    let cards = leaves.positions.len() / 6;
    let foot = mean(&mut (0..cards).map(|c| (corner(c, 0) + corner(c, 5)) / 2.0));
    let tip = mean(&mut (0..cards).map(|c| (corner(c, 2) + corner(c, 3)) / 2.0));
    assert!(tip > foot + 0.4, "{foot} {tip}");
    // R: leaves deep in the crown's shade are darker than those in the sky.
    let crown = tree.crown;
    let (mut deep, mut open) = (Vec::new(), Vec::new());
    for (p, c) in leaves.positions.iter().zip(&leaves.colors) {
        let depth = ((Vec3::from(*p) - crown.center) / crown.half_size).length();
        if depth < 0.5 {
            deep.push(c[0]);
        } else if depth > 0.9 {
            open.push(c[0]);
        }
    }
    let (deep, open) = (mean(&mut deep.into_iter()), mean(&mut open.into_iter()));
    assert!(deep + 0.05 < open, "{deep} {open}");
}

#[test]
fn every_species_has_its_own_shape() {
    // (width over height of the whole tree, from the bark's box)
    let shape = |preset: Preset| {
        let tree = generate(&TreeRecipe::preset(preset), 0);
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for level in [&tree.full().bark, &tree.full().leaves] {
            for p in &level.positions {
                low = low.min(Vec3::from(*p));
                high = high.max(Vec3::from(*p));
            }
        }
        let size = high - low;
        (size.x.max(size.z) / size.y, size.y)
    };
    let (poplar, _) = shape(Preset::Poplar);
    let (oak, _) = shape(Preset::Oak);
    let (maple, _) = shape(Preset::Maple);
    let (bush, bush_height) = shape(Preset::Bush);
    let (_, spruce_height) = shape(Preset::Spruce);
    assert!(poplar < 0.45, "a poplar is a narrow column: {poplar}");
    assert!(oak > poplar * 1.8 && maple > poplar * 1.5, "{oak} {maple}");
    assert!(bush > 0.8, "a bush is about as wide as it's tall: {bush}");
    assert!(bush_height < 8.0 && spruce_height > 25.0);
    // A spruce is leafy down to the ground; a pine's bottom is bare.
    let lowest_leaf = |preset: Preset| {
        let tree = generate(&TreeRecipe::preset(preset), 0);
        let leaves = &tree.full().leaves;
        let low = leaves
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        low / TreeRecipe::preset(preset).trunk.length
    };
    assert!(lowest_leaf(Preset::Spruce) < 0.15);
    // A Scots pine's lowest boughs, dipping, reach down to about a quarter
    // of the way up (Paul's reference sheet).
    let pine = lowest_leaf(Preset::Pine);
    assert!(pine > 0.2, "a pine's lowest leaf at {pine} of its trunk");
    // A willow's whips hang its leaves far lower than an oak's crown.
    let (willow, oak) = (lowest_leaf(Preset::Willow), lowest_leaf(Preset::Oak));
    assert!(willow < 0.3 && willow < oak * 0.7, "{willow} {oak}");
}

#[test]
fn a_bark_or_leaf_look_is_found_again_from_the_recipe() {
    use super::looks::{BARK_LOOKS, BarkLook, LEAF_LOOKS, LeafLook};
    let mut recipe = TreeRecipe::preset(Preset::Oak);
    for (index, look) in BARK_LOOKS.iter().enumerate() {
        look.apply(&mut recipe.bark);
        assert_eq!(BarkLook::of(&recipe.bark), Some(index), "{}", look.name);
        assert_eq!(recipe.bark.color, look.color);
    }
    for (index, look) in LEAF_LOOKS.iter().enumerate() {
        look.apply(&mut recipe.leaves);
        assert_eq!(LeafLook::of(&recipe.leaves), Some(index), "{}", look.name);
        assert_eq!(recipe.leaves.textured(), !look.texture.is_empty());
        // Every look grows leaves, cut out of its picture when it has one.
        let tree = generate(&recipe, 0);
        assert!(tree.full().leaves.triangles() > 1000, "{}", look.name);
    }
    recipe.bark.texture = "textures/my_bark.png".to_owned();
    assert_eq!(BarkLook::of(&recipe.bark), None);
    // Each species starts on one of the looks.
    for preset in Preset::ALL {
        let recipe = TreeRecipe::preset(preset);
        assert!(BarkLook::of(&recipe.bark).is_some(), "{preset:?}");
        assert!(LeafLook::of(&recipe.leaves).is_some(), "{preset:?}");
    }
}

#[test]
fn every_picture_a_look_names_comes_with_the_engine() {
    use super::looks::{BARK_LOOKS, LEAF_LOOKS};
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/trees");
    let files = BARK_LOOKS
        .iter()
        .flat_map(|look| [look.texture, look.normal_map])
        .chain(
            LEAF_LOOKS
                .iter()
                .flat_map(|look| [look.texture, look.normal_map]),
        )
        .filter(|file| !file.is_empty());
    for file in files {
        assert!(folder.join(file).exists(), "{file}");
    }
}

#[test]
fn a_tree_made_taller_keeps_its_shape() {
    for preset in [Preset::Oak, Preset::Pine, Preset::Bush] {
        let recipe = TreeRecipe::preset(preset);
        let model = generate(&recipe, 0).to_model(&recipe).unwrap();
        let mut taller = recipe.clone();
        taller.set_height(recipe.height() * 1.5);
        assert!((taller.height() - recipe.height() * 1.5).abs() < 1e-3);
        let tall = generate(&taller, 0).to_model(&taller).unwrap();
        let ratio = tall.size[1] / model.size[1];
        assert!((ratio - 1.5).abs() < 0.15, "{preset:?}: {ratio}");
        // As wide for its height, give or take.
        let shape = |size: [f32; 3]| size[0].max(size[2]) / size[1];
        let (a, b) = (shape(model.size), shape(tall.size));
        assert!((a - b).abs() < a * 0.25, "{preset:?}: {a} {b}");
        // Leaves grow by the square root, so the crown stays full.
        let grown = taller.leaves.size / recipe.leaves.size;
        assert!((grown - 1.5f32.sqrt()).abs() < 1e-3, "{preset:?}: {grown}");
    }
    let mut tiny = TreeRecipe::preset(Preset::Oak);
    tiny.set_height(0.0);
    assert_eq!(tiny.height(), super::looks::HEIGHT_RANGE.0);
}

/// Prints each species' size: `cargo test -p axcenity-procedural
/// print_species_sizes -- --ignored --nocapture`.
#[test]
#[ignore]
fn print_species_sizes() {
    for recipe in every_preset() {
        let model = generate(&recipe, 0).to_model(&recipe).unwrap();
        let mut tall = recipe.clone();
        tall.set_height(recipe.height() * 1.5);
        let big = generate(&tall, 0).to_model(&tall).unwrap();
        println!(
            "{}: {:?}, ×1.5 tall: {:?}",
            recipe.name, model.size, big.size
        );
    }
}

#[test]
#[ignore]
fn print_preset_stats() {
    for preset in Preset::ALL {
        let recipe = TreeRecipe::preset(preset);
        let tree = generate(&recipe, 0);
        let full = &tree.levels[0];
        println!(
            "{:8} anchors {:5} clusters {:5} bark tris {:6} leaf tris {:6} lods {:?}",
            preset.name(),
            tree.leaf_anchors.len(),
            tree.leaf_clusters,
            full.bark.indices.len() / 3 + full.base.indices.len() / 3,
            full.leaves.indices.len() / 3,
            tree.levels
                .iter()
                .map(|l| l.triangles())
                .collect::<Vec<_>>()
        );
    }
}

/// The species grown rather than set out in levels.
fn grown_presets() -> impl Iterator<Item = TreeRecipe> {
    every_preset().filter(|recipe| recipe.growth.grown())
}

#[test]
fn every_species_but_the_whorled_conifers_is_grown_and_an_older_recipe_keeps_its_levels() {
    // Palms are one unbranched trunk under their fronds.
    for preset in Preset::ALL {
        let recipe = TreeRecipe::preset(preset);
        if recipe.fronds.is_none() {
            let grown = !IN_LEVELS.contains(&preset);
            assert_eq!(recipe.growth.grown(), grown, "{}", recipe.name);
        }
    }
    // A recipe saved before trees were grown says nothing of it, and
    // grows level by level as it did.
    let mut old = serde_json::to_value(TreeRecipe::preset(Preset::Oak)).unwrap();
    old.as_object_mut().unwrap().remove("growth");
    let read = TreeRecipe::from_json(&old.to_string()).unwrap();
    assert!(!read.growth.grown());
    let (a, b) = (generate(&read, 0), generate(&in_levels(Preset::Oak), 0));
    assert_eq!(a.full().bark.positions, b.full().bark.positions);
}

#[test]
fn a_grown_conifer_has_one_leader_and_dead_stubs_under_its_crown() {
    // Grown as they were before they were set out in levels, as a
    // recipe of one of them can still be.
    for preset in [
        Preset::Pine,
        Preset::WhitePine,
        Preset::Spruce,
        Preset::BlueSpruce,
    ] {
        let mut recipe = if preset == Preset::WhitePine {
            tiered_pine()
        } else {
            TreeRecipe::preset(preset)
        };
        recipe.growth.method = super::GrowthMethod::Grown;
        for variant in 0..3 {
            let tree = generate(&recipe, variant);
            let stems = &tree.skeleton.stems;
            // One trunk nearly to the top, whatever grows beside it.
            let top = stems
                .iter()
                .flat_map(|stem| &stem.points)
                .map(|point| point.y)
                .fold(0.0, f32::max);
            // (The Scots pine, grown without tiers, parts into crooked
            // limbs as an old one does, so only a tiered crown's trunk
            // leads it to the top.)
            if recipe.growth.tiers > 0 {
                let leader = stems[0].points.last().unwrap().y;
                assert!(leader > top * 0.85, "{}: {leader} of {top}", recipe.name);
            }
            // As many stubs as asked for: snapped, bare, with nothing on
            // them, and under every needle.
            let stubs: Vec<usize> = (0..stems.len()).filter(|&i| stems[i].broken).collect();
            assert_eq!(stubs.len(), recipe.growth.stubs as usize, "{}", recipe.name);
            let lowest_leaf = tree
                .leaf_anchors
                .iter()
                .map(|anchor| anchor.position.y)
                .fold(f32::INFINITY, f32::min);
            for &i in &stubs {
                assert_eq!(stems[i].parent.map(|parent| parent.0), Some(0));
                assert!(stems.iter().all(|stem| stem.parent.map(|p| p.0) != Some(i)));
                assert!(stems[i].points[0].y < lowest_leaf);
                assert!(stems[i].length() < recipe.trunk.length * 0.2);
            }
        }
    }
    assert!(TreeRecipe::preset(Preset::Pine).growth.stubs > 0);
}

#[test]
fn a_crown_grown_in_tiers_has_its_boughs_in_plates_with_air_between() {
    // Level, even tiers, so each plate is where it's counted.
    let mut recipe = TreeRecipe::preset(Preset::Pine);
    recipe.growth.method = super::GrowthMethod::Grown;
    recipe.growth.lobes = 0.0;
    recipe.growth.droop = 0.0;
    recipe.growth.up = 0.0;
    recipe.growth.twigs = 0.0;
    recipe.growth.crooked = 0.0;
    recipe.trunk.lean = 0.0;
    let in_plates = |recipe: &TreeRecipe| {
        let tiers = 6.0;
        let bottom = recipe.growth.crown_base * recipe.trunk.length;
        let gap = (recipe.trunk.length - bottom) / tiers;
        let tree = generate(recipe, 0);
        // (the outer half of each bough: near the trunk it climbs or dips
        // to its plate)
        let points: Vec<Vec3> = tree
            .skeleton
            .stems
            .iter()
            .skip(1)
            .flat_map(|stem| &stem.points[stem.points.len() / 2..])
            .copied()
            .filter(|point| point.y > bottom)
            .collect();
        assert!(points.len() > 200, "{}", points.len());
        let near = points
            .iter()
            .filter(|point| (((point.y - bottom) / gap).fract() - 0.5).abs() < 0.25)
            .count();
        near as f32 / points.len() as f32
    };
    // (one build: the plates are counted from the recipe's own crown)
    recipe.growth.variety = 0.0;
    recipe.growth.tiers = 6;
    let tiered = in_plates(&recipe);
    recipe.growth.tiers = 0;
    let even = in_plates(&recipe);
    assert!(tiered > 0.8 && even < 0.65, "{tiered} {even}");
}

#[test]
fn a_grown_tree_fills_its_crown_and_every_seed_is_its_own_tree() {
    for recipe in grown_presets() {
        let trees: Vec<_> = (0..3).map(|variant| generate(&recipe, variant)).collect();
        for (variant, tree) in trees.iter().enumerate() {
            // Each seed's own build of the recipe.
            let recipe = grow::varied(&recipe, variant as u32);
            let growth = &recipe.growth;
            let height = recipe.trunk.length;
            let stems = &tree.skeleton.stems;
            assert!(stems.len() > 30, "{}: {}", recipe.name, stems.len());
            // Limbs stay within the crown's outline (its lobes and twigs
            // reach a little past it) and reach most of the way up and out.
            let foot = stems[0].points[tree.skeleton.base_end.max(1)];
            let (mut out, mut top) = (0.0f32, 0.0f32);
            for point in stems.iter().flat_map(|stem| &stem.points) {
                out = out.max(Vec3::new(point.x - foot.x, 0.0, point.z - foot.z).length());
                top = top.max(point.y);
            }
            let widest = growth.crown_width * height;
            let lean = recipe.trunk.lean.to_radians().tan() * height + recipe.trunk.wobble;
            let most = widest * (1.0 + growth.lobes) + lean + growth.twig_length * 1.5;
            assert!(out < most, "{}: {out} {most}", recipe.name);
            if !recipe.trunk.broken {
                assert!(out > widest * 0.45, "{}: {out} {widest}", recipe.name);
                assert!(top > height * 0.8, "{}: {top}", recipe.name);
            }
            assert!(top < height * 1.1 + growth.twig_length, "{}", recipe.name);
        }
        // Another seed forks elsewhere: not the same limbs moved a little.
        let limbs = |tree: &super::Tree| tree.skeleton.stems.len();
        assert!(
            limbs(&trees[0]) != limbs(&trees[1]) || limbs(&trees[1]) != limbs(&trees[2]),
            "{}",
            recipe.name
        );
    }
}

#[test]
fn a_grown_trees_limbs_thin_at_every_fork_and_never_kink() {
    for recipe in grown_presets() {
        let tree = generate(&recipe, 0);
        let stems = &tree.skeleton.stems;
        // The trunk is as thick at the ground as the recipe says, before
        // its flare.
        // (a clump's trunk is its foot, under the soil: what comes out of
        // the ground is its stems)
        let trunk = &stems[0];
        let ground = trunk.points.iter().position(|p| p.y >= 0.0).unwrap();
        let flare = (1.0 + recipe.trunk.flare) * 1.15;
        assert!(
            recipe.growth.clump > 0.0
                || (trunk.radii[ground] >= recipe.trunk.radius * 0.99
                    && trunk.radii[ground] <= recipe.trunk.radius * flare * 1.01),
            "{}: {}",
            recipe.name,
            trunk.radii[ground]
        );
        for stem in stems {
            // Never thicker going out.
            assert!(
                stem.radii.windows(2).all(|pair| pair[1] <= pair[0] + 1e-5),
                "{}",
                recipe.name
            );
            let Some((parent, t)) = stem.parent else {
                continue;
            };
            // Thinner than the limb it grows on, where it grows.
            let on = stems[parent].at(t).2;
            assert!(stem.radii[0] <= on * 0.9 + 1e-5, "{}", recipe.name);
            // No turn sharper than a tube takes without folding.
            for k in 1..stem.points.len() - 1 {
                let turn = stem
                    .direction(k - 1)
                    .angle_between(stem.direction(k))
                    .to_degrees();
                assert!(
                    turn <= super::skeleton::MAX_TURN + 0.5,
                    "{}: {turn}",
                    recipe.name
                );
            }
        }
        // Twigs are a small share of the trunk: a real tree's taper.
        let thinnest = stems
            .iter()
            .map(|stem| *stem.radii.last().unwrap())
            .fold(f32::MAX, f32::min);
        assert!(thinnest < recipe.trunk.radius * 0.12, "{}", recipe.name);
    }
}

#[test]
fn a_grown_tree_sheds_small_shoots_deep_in_its_shade() {
    let mut recipe = TreeRecipe::preset(Preset::Oak);
    recipe.growth.twigs = 0.0;
    recipe.growth.prune = 0.0;
    let all = generate(&recipe, 0).skeleton.stems.len();
    recipe.growth.prune = 1.0;
    let pruned = generate(&recipe, 0);
    assert!(pruned.skeleton.stems.len() < all * 9 / 10);
    // What's left still reaches the crown's outside.
    let widest = recipe.growth.crown_width * recipe.trunk.length;
    let out = pruned
        .skeleton
        .stems
        .iter()
        .flat_map(|stem| &stem.points)
        .map(|p| Vec3::new(p.x, 0.0, p.z).length())
        .fold(0.0, f32::max);
    assert!(out > widest * 0.6, "{out}");
}

#[test]
fn a_grown_trees_leaves_are_on_its_thin_outer_limbs() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = generate(&recipe, 0);
    let below = tree.skeleton.leafy_below.unwrap();
    assert!(tree.leaf_anchors.len() > 500);
    assert!(tree.leaf_anchors.iter().all(|a| a.radius <= below));
    // None down on the trunk or the big limbs' inner parts.
    let crown = recipe.growth.crown_base * recipe.trunk.length;
    assert!(tree.leaf_anchors.iter().all(|a| a.position.y > crown * 0.5));
}

/// The thickest limb growing on a tree's trunk, as a share of the
/// trunk's radius.
fn thickest_limb(recipe: &TreeRecipe, variant: u32) -> f32 {
    grow::grow(recipe, variant)
        .stems
        .iter()
        .filter(|stem| stem.level == 1 && !stem.broken)
        .map(|stem| stem.radii[0] / recipe.trunk.radius)
        .fold(0.0, f32::max)
}

#[test]
fn a_broadleaf_with_a_few_main_limbs_parts_into_stout_limbs_not_a_brush() {
    for preset in [Preset::Oak, Preset::Maple, Preset::Willow] {
        let recipe = TreeRecipe::preset(preset);
        assert!(recipe.growth.scaffolds > 0 && recipe.growth.sprouting > 0);
        // The same tree with shoots from anywhere on the trunk, at any age.
        let mut brush = recipe.clone();
        brush.growth.scaffolds = 0;
        brush.growth.sprouting = 0;
        for variant in 0..3 {
            let main = thickest_limb(&recipe, variant);
            let without = thickest_limb(&brush, variant);
            assert!(
                main > 0.4 && main > without,
                "{} {variant}: thickest limb {main} of the trunk, {without} without main limbs",
                recipe.name
            );
        }
    }
}

#[test]
fn a_broadleaf_keeps_short_stout_stumps_of_lost_limbs() {
    let recipe = TreeRecipe::preset(Preset::Oak);
    let tree = grow::grow(&recipe, 0);
    let stems = &tree.stems;
    let stubs: Vec<&Stem> = stems.iter().filter(|stem| stem.broken).collect();
    assert_eq!(stubs.len(), recipe.growth.stubs as usize);
    for stub in stubs {
        let (_, _, trunk) = stems[0].at(stub.parent.unwrap().1);
        assert!(stub.radii[0] > trunk * 0.15, "{} on {trunk}", stub.radii[0]);
        assert!(
            stub.length() < trunk * 3.0,
            "{} long on {trunk}",
            stub.length()
        );
    }
}

#[test]
fn leaf_cards_are_twisted_and_bowed_not_flat() {
    let tree = generate(&TreeRecipe::preset(Preset::Oak), 0);
    let leaves = &tree.full().leaves;
    // A full-detail card is six corners: foot, middle and tip rows.
    let cards: Vec<&[[f32; 3]]> = leaves.positions.chunks_exact(6).take(200).collect();
    assert!(cards.len() == 200, "{} cards", cards.len());
    let bent = cards
        .iter()
        .filter(|card| {
            let p: Vec<Vec3> = card.iter().map(|&c| Vec3::from(c)).collect();
            let normal = (p[1] - p[0]).cross(p[5] - p[0]).normalize_or_zero();
            let size = p[0].distance(p[3]).max(1e-4);
            // How far the tip row stands off the plane of the foot.
            let off = (p[3] - p[0])
                .dot(normal)
                .abs()
                .max((p[2] - p[0]).dot(normal).abs());
            off > size * 0.05
        })
        .count();
    assert!(bent > 150, "only {bent} of 200 cards are bent");
}

#[test]
fn a_grove_of_one_kind_differs_in_build_from_seed_to_seed() {
    let recipe = TreeRecipe::preset(Preset::Poplar);
    assert!(recipe.growth.variety > 0.5);
    let builds: Vec<TreeRecipe> = (0..8)
        .map(|variant| grow::varied(&recipe, variant).into_owned())
        .collect();
    let spread = |of: fn(&TreeRecipe) -> f32| {
        let values: Vec<f32> = builds.iter().map(of).collect();
        let (low, high) = values
            .iter()
            .fold((f32::INFINITY, 0.0f32), |(l, h), &v| (l.min(v), h.max(v)));
        high - low
    };
    assert!(spread(|r| r.trunk.length) > recipe.trunk.length * 0.1);
    assert!(spread(|r| r.growth.crown_base) > 0.05);
    assert!(spread(|r| r.trunk.lean) > recipe.trunk.lean * 0.5);
    // None asked for: the recipe as it is.
    let mut same = recipe.clone();
    same.growth.variety = 0.0;
    assert!(matches!(
        grow::varied(&same, 3),
        std::borrow::Cow::Borrowed(_)
    ));
}

#[test]
fn a_pines_lower_boughs_lie_flat_and_only_its_top_sweeps_up() {
    // The white pine as it grew in tiers (the Scots pine, 2026-12-25, in
    // a crooked umbrella instead).
    let mut recipe = tiered_pine();
    recipe.growth.variety = 0.0;
    let skeleton = grow::grow(&recipe, 0);
    let bottom = recipe.growth.crown_base * recipe.trunk.length;
    let span = recipe.trunk.length - bottom;
    // How steeply each bough's outer half climbs, low in the crown and in
    // its top three tenths.
    let (mut low, mut top) = (Vec::new(), Vec::new());
    for stem in skeleton.stems.iter().filter(|s| s.level == 1 && !s.broken) {
        let n = stem.points.len();
        if n < 4 {
            continue;
        }
        let climb = (stem.points[n - 1] - stem.points[n / 2])
            .normalize_or_zero()
            .y;
        let share = (stem.points[0].y - bottom) / span;
        if share < 0.5 {
            low.push(climb);
        } else if share > 0.7 {
            top.push(climb);
        }
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    assert!(low.len() >= 5 && top.len() >= 2);
    // (before: low ones climbed 0.21, the top 0.38)
    assert!(
        mean(&low) < 0.1 && mean(&top) > mean(&low) + 0.3,
        "{low:?} {top:?}"
    );
}

#[test]
fn soft_needle_shading_follows_the_crown() {
    // Each needle card's light leans further out of the crown.
    let mut recipe = TreeRecipe::preset(Preset::Spruce);
    assert!(recipe.leaves.soft_normals > 0.0);
    let outward = |recipe: &TreeRecipe| {
        let tree = generate(recipe, 0);
        let leaves = &tree.full().leaves;
        let n = leaves.normals.len().min(4000);
        let sum: f32 = (0..n)
            .map(|i| {
                let c = leaves.crown[i];
                Vec3::from(leaves.normals[i]).dot(Vec3::new(c[0], c[1], c[2]))
            })
            .sum();
        sum / n as f32
    };
    let soft = outward(&recipe);
    recipe.leaves.soft_normals = 0.0;
    let hard = outward(&recipe);
    assert!(soft > hard + 0.1, "{soft} {hard}");
}

/// A tree made three times as tall and broader (the showcase shoot's
/// maple: 73 units, crown width 0.8) keeps a crown about as full as its
/// species' own: its bark used to take 44,000 of its 60,000 triangles,
/// leaving room for a tenth of its leaves.
#[test]
fn a_tree_made_big_keeps_a_full_crown() {
    let cover = |recipe: &TreeRecipe| {
        let tree = generate(recipe, 6);
        let full = &tree.levels[0];
        let wood = full.base.triangles() + full.bark.triangles();
        assert!(
            wood as f32 <= recipe.mesh.triangles as f32 * super::BARK_SHARE + 1.0,
            "{}: bark {wood}",
            recipe.name
        );
        leaf_layers(&full.leaves, leaf_frame(&full.leaves)).0
    };
    for preset in [Preset::Maple, Preset::Oak] {
        let recipe = TreeRecipe::preset(preset);
        let mut big = recipe.clone();
        big.set_height(recipe.height() * 3.0);
        big.growth.crown_width = 0.8;
        let (own, made_big) = (cover(&recipe), cover(&big));
        println!("{preset:?}: {own:.2} -> {made_big:.2}");
        assert!(made_big > own * 0.8, "{preset:?}: {own} -> {made_big}");
    }
}

/// A Scots pine's bark changes part way up (Paul's reference sheet, dark
/// plates low and orange above): the same triangles, those above a ragged
/// line in the upper bark's own material, those below in the bark's.
#[test]
fn bark_of_another_look_starts_part_way_up_along_a_ragged_line() {
    let recipe = TreeRecipe::preset(Preset::Pine);
    let upper = recipe.bark.upper.clone().expect("the pine has upper bark");
    let tree = generate(&recipe, 0);
    let mut plain = recipe.clone();
    plain.bark.upper = None;
    let one_bark = generate(&plain, 0);
    let height = tree
        .skeleton
        .stems
        .iter()
        .flat_map(|stem| stem.points.iter().map(|p| p.y))
        .fold(0.0, f32::max);
    let line = upper.from * height;
    // Its tongues, and the flakes either side of them.
    let wander = upper.ragged * 0.15 * height + upper.blend * height;
    let middles = |mesh: &mesher::TreeMesh| -> Vec<f32> {
        mesh.indices
            .chunks_exact(3)
            .map(|t| {
                t.iter()
                    .map(|&c| mesh.positions[c as usize][1])
                    .sum::<f32>()
                    / 3.0
            })
            .collect()
    };
    let area = |mesh: &mesher::TreeMesh| -> f32 {
        mesh.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(mesh.positions[t[k] as usize]));
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    };
    for (level, plain) in tree.levels.iter().zip(&one_bark.levels) {
        // The same bark, only cut where the line crosses a triangle.
        let split = area(&level.base) + area(&level.bark) + area(&level.upper);
        let whole = area(&plain.base) + area(&plain.bark);
        assert!((split - whole).abs() < whole * 1e-3, "{split} {whole}");
        assert!(
            level.base.triangles() + level.bark.triangles() + level.upper.triangles()
                >= plain.base.triangles() + plain.bark.triangles()
        );
        let low = middles(&level.bark);
        let high = middles(&level.upper);
        assert!(!high.is_empty() && !low.is_empty());
        assert!(high.iter().all(|&y| y > line - wander - 1e-3));
        assert!(low.iter().all(|&y| y < line + wander + 1e-3));
        // Ragged: it wanders, so both barks meet over a band of heights.
        let lowest_high = high.iter().copied().fold(f32::MAX, f32::min);
        let highest_low = low.iter().copied().fold(f32::MIN, f32::max);
        assert!(highest_low > lowest_high, "{highest_low} {lowest_high}");
        assert_eq!(level.upper.colors.len(), level.upper.positions.len());
    }
    let model = tree.to_model(&recipe).unwrap();
    let material = &model.primitives[2].material;
    assert_eq!(material.name, "UpperBark");
    assert_eq!(material.base_color[..3], upper.color);
    let textures = super::Tree::textures(&recipe);
    let upper_maps = textures.iter().find(|t| t.material == "UpperBark").unwrap();
    assert_eq!(upper_maps.color.as_deref(), Some(upper.texture.as_str()));
}

#[test]
fn a_second_barks_edge_cuts_through_triangles_instead_of_going_round_them() {
    // Paul's birch (2026-12-29): whole triangles went to one bark or the
    // other, so its dark patches had stair-stepped sides. Now the two
    // barks meet along edges they share, cut across the old triangles.
    let recipe = TreeRecipe::preset(Preset::Birch);
    let tree = generate(&recipe, 0);
    let level = tree.full();
    let key = |p: [f32; 3]| p.map(|v| (v * 1e4).round() as i64);
    let edges = |mesh: &mesher::TreeMesh| -> std::collections::HashSet<_> {
        mesh.indices
            .chunks_exact(3)
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(a, b)| {
                let (a, b) = (
                    key(mesh.positions[a as usize]),
                    key(mesh.positions[b as usize]),
                );
                if a < b { (a, b) } else { (b, a) }
            })
            .collect()
    };
    let upper = edges(&level.upper);
    let lower: std::collections::HashSet<_> = edges(&level.bark)
        .union(&edges(&level.base))
        .cloned()
        .collect();
    let seam = upper.intersection(&lower).count();
    assert!(seam > 50, "{seam} edges shared");
    // The seam's corners are new points on the old edges, not the old
    // rings' corners: most of them stand between two rings.
    let plain = {
        let mut plain = recipe.clone();
        plain.bark.upper = None;
        generate(&plain, 0)
    };
    let old: std::collections::HashSet<_> = plain
        .full()
        .bark
        .positions
        .iter()
        .chain(&plain.full().base.positions)
        .map(|&p| key(p))
        .collect();
    let new_corners = upper
        .intersection(&lower)
        .flat_map(|&(a, b)| [a, b])
        .filter(|p| !old.contains(p))
        .count();
    assert!(new_corners > seam, "{new_corners} of {seam}");
}

#[test]
fn flowers_and_berries_grow_on_the_leaves_in_their_own_material() {
    use super::recipe::BlossomKind;
    for (preset, kind) in [
        (Preset::Bramble, BlossomKind::Flowers),
        (Preset::BerryShrub, BlossomKind::Berries),
    ] {
        let recipe = TreeRecipe::preset(preset);
        let blossoms = recipe.leaves.blossoms.as_ref().unwrap();
        assert_eq!(blossoms.kind, kind);
        let tree = generate(&recipe, 0);
        let full = &tree.full().blossoms;
        // Five petals, or an eight-sided berry, each.
        let per = if kind == BlossomKind::Flowers { 10 } else { 8 };
        assert!(
            full.triangles() >= per * 40,
            "{}: {}",
            recipe.name,
            full.triangles()
        );
        assert_eq!(full.triangles() % per, 0);
        assert_eq!(full.colors.len(), full.positions.len());
        // Among the leaves: within a few leaves of the crown's box.
        let crown = &tree.crown;
        let reach = crown.half_size + Vec3::splat(recipe.leaves.size * 2.0);
        for p in &full.positions {
            let off = (Vec3::from(*p) - crown.center).abs();
            assert!(off.cmple(reach).all(), "{}: {off} of {reach}", recipe.name);
        }
        // Each copy within its budget, and the simpler copies have fewer.
        assert!(tree.triangles() <= recipe.mesh.triangles as usize);
        assert!(tree.levels[1].blossoms.triangles() < full.triangles());
        let model = tree.to_model(&recipe).unwrap();
        let material = &model.primitives.last().unwrap().material;
        assert_eq!(material.name, "Blossoms");
        assert_eq!(&material.base_color[..3], &blossoms.color[..]);
        assert!(material.double_sided && material.foliage_data);
    }
    // Trees without any have none.
    let oak = generate(&TreeRecipe::preset(Preset::Oak), 0);
    assert!(
        oak.levels
            .iter()
            .all(|level| level.blossoms.indices.is_empty())
    );
}

#[test]
fn a_palms_fronds_crown_its_trunk_in_their_own_material() {
    for preset in [Preset::CoconutPalm, Preset::FanPalm, Preset::TreeFern] {
        let recipe = TreeRecipe::preset(preset);
        let tree = generate(&recipe, 0);
        let trunk = &tree.skeleton.stems[0];
        let top = *trunk.points.last().unwrap();
        // One trunk, no leaf clusters: its leaves are its fronds.
        assert_eq!(tree.skeleton.stems.len(), 1, "{}", recipe.name);
        assert!(tree.leaf_anchors.is_empty());
        let full = tree.full();
        assert!(full.leaves.indices.is_empty());
        let fronds = &full.fronds;
        assert!(
            fronds.triangles() > 500,
            "{} {}",
            recipe.name,
            fronds.triangles()
        );
        // Every frond starts at the top and reaches out round it.
        let reach = recipe.fronds.as_ref().unwrap().length;
        let mut sides = [false; 4];
        for p in &fronds.positions {
            let p = glam::Vec3::from(*p);
            assert!(
                (p - top).length() < reach * 1.6,
                "{} {p} {top}",
                recipe.name
            );
            let out = p - top;
            if out.x.abs().max(out.z.abs()) > reach * 0.3 {
                let side = if out.x.abs() > out.z.abs() {
                    usize::from(out.x > 0.0)
                } else {
                    2 + usize::from(out.z > 0.0)
                };
                sides[side] = true;
            }
        }
        assert_eq!(sides, [true; 4], "{}", recipe.name);
        // Some hang below the top, some stand above it.
        assert!(fronds.positions.iter().any(|p| p[1] < top.y - reach * 0.2));
        assert!(fronds.positions.iter().any(|p| p[1] > top.y + reach * 0.2));
        assert_eq!(fronds.colors.len(), fronds.positions.len());
        // Simpler copies have fewer leaflets, never none.
        let counts: Vec<usize> = tree.levels.iter().map(|l| l.fronds.triangles()).collect();
        assert!(
            counts.windows(2).all(|w| w[1] <= w[0] && w[1] > 0),
            "{counts:?}"
        );
        assert!(counts.last() < counts.first());
        // Another of the same species has another crown.
        assert_ne!(
            generate(&recipe, 1).full().fronds.positions,
            fronds.positions
        );
        let model = tree.to_model(&recipe).unwrap();
        let last = &model.primitives.last().unwrap().material;
        assert_eq!(last.name, "Fronds");
        assert!(last.double_sided && last.evergreen && last.foliage_data);
    }
}

#[test]
fn a_joshua_tree_has_a_ball_of_blades_on_every_arm() {
    let recipe = TreeRecipe::preset(Preset::JoshuaTree);
    let tree = generate(&recipe, 0);
    let stems = &tree.skeleton.stems;
    let tips: Vec<glam::Vec3> = (0..stems.len())
        .filter(|&i| !stems.iter().any(|s| s.parent.is_some_and(|(p, _)| p == i)))
        .map(|i| *stems[i].points.last().unwrap())
        .collect();
    assert!((3..=12).contains(&tips.len()), "{} arms", tips.len());
    let fronds = &tree.full().fronds;
    let reach = recipe.fronds.as_ref().unwrap().length * 1.5;
    // Every blade is near an arm's end, and every arm's end has blades.
    for p in &fronds.positions {
        let p = glam::Vec3::from(*p);
        assert!(tips.iter().any(|t| (p - *t).length() < reach), "{p}");
    }
    for tip in &tips {
        let near = fronds
            .positions
            .iter()
            .filter(|p| (glam::Vec3::from(**p) - *tip).length() < reach)
            .count();
        assert!(near > 200, "{tip} {near}");
    }
    // A simpler copy has fewer blades, never none.
    let counts: Vec<usize> = tree.levels.iter().map(|l| l.fronds.triangles()).collect();
    assert!(
        counts.windows(2).all(|w| w[1] <= w[0] && w[1] > 0),
        "{counts:?}"
    );
}

/// A shrub is many thin stems from the ground (Paul's sheet's bush and
/// boxwood), not a small tree's one trunk forking above it, and none of
/// its leaves grow into the ground.
#[test]
fn a_shrubs_stems_fan_out_from_the_ground() {
    for preset in [
        Preset::Bush,
        Preset::Boxwood,
        Preset::BerryShrub,
        Preset::Bramble,
    ] {
        let recipe = TreeRecipe::preset(preset);
        let tree = generate(&recipe, 0);
        let stems = &tree.skeleton.stems;
        let low: Vec<_> = stems
            .iter()
            .filter(|stem| stem.parent.is_some_and(|(parent, _)| parent == 0))
            .filter(|stem| stem.points[0].y < 0.3 && stem.points.len() > 3)
            .collect();
        assert!(low.len() >= 4, "{}: {}", recipe.name, low.len());
        // Leaning out every way round.
        let mut sides = [false; 4];
        for stem in &low {
            let out = stem.points[stem.points.len() - 1] - stem.points[0];
            let quarter = (out.z.atan2(out.x) / std::f32::consts::FRAC_PI_2).floor() as i32;
            sides[quarter.rem_euclid(4) as usize] = true;
        }
        assert!(sides.iter().filter(|&&s| s).count() >= 3, "{}", recipe.name);
        assert!(
            tree.leaf_anchors
                .iter()
                .all(|anchor| anchor.position.y > recipe.leaves.size),
            "{}",
            recipe.name
        );
    }
}

/// A clump's stems (`Growth::clump`, the Bush) come out of the soil
/// across a ring about a fifth of its width, not all from one point;
/// with no clump they all leave one foot (2026-12-28 review).
#[test]
fn a_clumps_stems_come_up_across_a_ring() {
    // Where each stem off the foot comes out of the soil, and how far
    // that is from the foot.
    let feet = |recipe: &TreeRecipe| -> Vec<f32> {
        let tree = generate(recipe, 0);
        let stems = &tree.skeleton.stems;
        let foot = stems[0].points[0];
        stems
            .iter()
            .filter(|stem| stem.parent.is_some_and(|(parent, _)| parent == 0))
            // (off the foot itself, not shoots off the stem the trunk's
            // chain carries on into)
            .filter(|stem| stem.points[0].y < 0.2)
            .filter_map(|stem| stem.points.iter().find(|p| p.y >= 0.0))
            .map(|p| Vec3::new(p.x - foot.x, 0.0, p.z - foot.z).length())
            .collect()
    };
    let mut recipe = TreeRecipe::preset(Preset::Bush);
    recipe.growth.clump = 0.3;
    recipe.growth.stems = 24;
    recipe.growth.fan = 0.35;
    let ring = recipe.growth.clump * recipe.growth.crown_width * recipe.trunk.length;
    let clump = feet(&recipe);
    assert!(clump.len() >= 12, "{} stems", clump.len());
    let spread = clump.iter().filter(|&&d| d > ring * 0.3).count();
    assert!(
        spread * 2 >= clump.len(),
        "{spread} of {} out across the ring",
        clump.len()
    );
    assert!(clump.iter().all(|&d| d < ring * 1.5), "{clump:?}");
    let mut one = recipe.clone();
    one.growth.clump = 0.0;
    let point = feet(&one);
    assert!(point.iter().all(|&d| d < ring * 0.3), "{point:?}");
}

#[test]
fn a_pines_leader_ends_inside_a_tuft() {
    // Its top boughs are short, so without leaves of its own the trunk's
    // tip poked out of the crown bare (2026-12-25 review).
    let tree = generate(&TreeRecipe::preset(Preset::Pine), 0);
    let trunk = tree
        .skeleton
        .stems
        .iter()
        .find(|s| s.level == 0)
        .expect("a trunk");
    let tip = *trunk.points.last().expect("points");
    let size = TreeRecipe::preset(Preset::Pine).leaves.size;
    assert!(
        tree.leaf_anchors
            .iter()
            .any(|a| a.position.distance(tip) < size * 0.5),
        "no tuft at the leader's tip {tip}"
    );
}

#[test]
fn crowded_whorls_are_closer_together_toward_the_top() {
    let recipe = TreeRecipe::preset(Preset::Spruce);
    assert!(recipe.levels[0].crowding > 0.0);
    let tree = generate(&recipe, 0);
    let mut heights: Vec<f32> = tree
        .skeleton
        .stems
        .iter()
        .filter(|s| s.level == 1)
        .map(|s| s.parent.expect("a bough grows on the trunk").1)
        .collect();
    heights.sort_by(f32::total_cmp);
    // One height per tier (a tier's boughs start within a little of it).
    heights.dedup_by(|a, b| (*a - *b).abs() < 0.008);
    let gaps: Vec<f32> = heights.windows(2).map(|w| w[1] - w[0]).collect();
    let (low, high) = (
        gaps[..3].iter().sum::<f32>(),
        gaps[gaps.len() - 3..].iter().sum::<f32>(),
    );
    assert!(high < low * 0.7, "top gaps {high} against bottom {low}");
}

#[test]
fn a_street_size_is_smaller_with_its_crown_clear_of_the_street() {
    // People plant Maples, Oaks and Birches along streets 8 to 12 m apart:
    // the street size is 10 to 13 m tall, its lowest leaves above a van's
    // roof, its leaves and bark the full-size tree's size (the street
    // review, 2026-12-30; the Oak and Birch the same day, as a row of
    // their full sizes cost nearly as much as one of full-size Maples).
    assert!(TreeRecipe::street_size(Preset::Poplar).is_none());
    let metres = 0.35;
    for preset in [Preset::Maple, Preset::Oak, Preset::Birch] {
        let full = TreeRecipe::preset(preset);
        let street = TreeRecipe::street_size(preset).expect("it has a street size");
        assert_eq!(street.name, full.name, "it opens as a {}", full.name);
        assert_eq!(street.leaves.size, full.leaves.size);
        assert_eq!(street.bark.uv_tile, full.bark.uv_tile);
        // Its farther copies' budgets go down with its smaller crown, so
        // their shadows cost less than the full size's.
        for (near, far) in street.mesh.lods.iter().zip(&full.mesh.lods) {
            assert!(near.triangles * 2 <= far.triangles, "{}", full.name);
        }
        for seed in 0..6 {
            let tree = generate(
                &TreeRecipe {
                    seed,
                    ..street.clone()
                },
                0,
            );
            let level = tree.full();
            let leaves = &level.leaves.positions;
            let top = leaves
                .iter()
                .chain(&level.bark.positions)
                .map(|p| p[1])
                .fold(0.0f32, f32::max);
            let lowest = leaves.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!(
                (9.5..13.0).contains(&(top * metres)),
                "{} seed {seed}: {:.1} m tall",
                full.name,
                top * metres
            );
            assert!(
                lowest * metres > 2.5,
                "{} seed {seed}: its lowest leaves are {:.2} m up",
                full.name,
                lowest * metres
            );
            // A young tree's trunk, slimmer than the full size's.
            let trunk = &tree.skeleton.stems[0];
            let chest = 2.0
                * trunk
                    .at((1.3 / metres + street.trunk.sink) / trunk.length())
                    .2
                * metres;
            assert!(
                (0.2..0.5).contains(&chest),
                "{} seed {seed}: {chest:.2} m across",
                full.name
            );
        }
    }
}

#[test]
fn a_foots_bark_isnt_smeared_over_its_ridges() {
    // The coordinator's Oak foot review (2026-12-29): the bark's picture
    // was laid round the foot by angle and up it by height, so it was
    // smeared out over the flanks of its root ridges, which are much
    // longer than their angle, and over the flare, longer than its height.
    // It now goes evenly by distance round each ring and up the surface.
    // (a Birch's foot is cut by the line of its upper bark)
    for preset in [Preset::Oak, Preset::Maple] {
        let recipe = TreeRecipe::preset(preset);
        let tree = generate(&recipe, 0);
        let base = &tree.full().base;
        // (the lowest ring lies flat: as many points as in each ring)
        let ring = base
            .positions
            .iter()
            .take_while(|p| p[1] == base.positions[0][1])
            .count();
        assert!(ring > 8, "{}", recipe.name);
        let rings = base.positions.len() / ring;
        let point = |i: usize| Vec3::from(base.positions[i]);
        let mut up = Vec::new();
        for r in 0..rings - 1 {
            let at = |j: usize| r * ring + j;
            let length: f32 = (1..ring)
                .map(|j| point(at(j)).distance(point(at(j - 1))))
                .sum();
            let rate = (base.uvs[at(ring - 1)][0] - base.uvs[at(0)][0]) / length;
            for j in 1..ring {
                let step = point(at(j)).distance(point(at(j - 1)));
                let du = base.uvs[at(j)][0] - base.uvs[at(j - 1)][0];
                assert!(
                    (du - rate * step).abs() < 0.02 * rate * length / ring as f32 + 1e-5,
                    "{}: ring {r}, {j}: {du} round for {step}",
                    recipe.name
                );
                let rise = point(at(j) + ring).distance(point(at(j)));
                up.push((base.uvs[at(j) + ring][1] - base.uvs[at(j)][1]) / rise.max(1e-6));
            }
        }
        let (low, high) = up
            .iter()
            .fold((f32::INFINITY, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(
            high / low < 1.01,
            "{}: up the foot {low} to {high}",
            recipe.name
        );
    }
}

#[test]
fn the_maples_trunk_is_as_thick_as_a_real_ones() {
    // A 20 m street sugar maple is 0.6 to 0.8 m across at chest height,
    // with a modest flare; ours was 1.24 m, reading as a baobab beside a
    // 14 m road (the street review, 2026-12-30).
    let metres = 0.35;
    let recipe = TreeRecipe::preset(Preset::Maple);
    let tree = generate(&recipe, 0);
    let trunk = &tree.skeleton.stems[0];
    let across = |m: f32| {
        2.0 * trunk
            .at((m / metres + recipe.trunk.sink) / trunk.length())
            .2
            * metres
    };
    let (chest, ground) = (across(1.3), across(0.0));
    assert!(
        (0.6..0.8).contains(&chest),
        "{chest:.2} m across at chest height"
    );
    assert!(
        (1.2..1.8).contains(&(ground / chest)),
        "its foot {ground:.2} m across against {chest:.2} m at chest height"
    );
}

#[test]
fn root_ridges_are_round_and_sink_into_the_soil_without_overhanging_it() {
    // The grass thread's inserted Oak (2026-12-30): its roots ended as thin
    // flat boards with sharp tips lying on the ground, a dark gap under
    // their edges. Under the ground they had grown twice as far out and
    // knife-sharp, so wherever the ground dipped, a plate overhung it.
    let mut checked = Vec::new();
    for recipe in every_preset() {
        if recipe.trunk.buttress < 0.1 || recipe.growth.clump > 0.0 {
            continue;
        }
        let tree = generate(&recipe, 0);
        let base = &tree.full().base;
        let ring = base
            .uvs
            .iter()
            .take_while(|uv| uv[1] == base.uvs[0][1])
            .count();
        let corners = ring - 1;
        // (A base cut in two barks, as a conifer's lower bark is, has
        // extra corners on its cuts: those aren't rings to compare.)
        let plain = base.positions.len().is_multiple_of(ring)
            && base
                .uvs
                .chunks(ring)
                .all(|r| r.iter().all(|uv| uv[1] == r[0][1]));
        if !plain {
            continue;
        }
        checked.push(recipe.name.clone());
        // Each ring's height and its corners' distances from its middle.
        let rings: Vec<(f32, Vec<f32>)> = base
            .positions
            .chunks(ring)
            .filter(|r| r.len() == ring)
            .map(|r| {
                let r = &r[..corners];
                let mid = r.iter().fold(Vec3::ZERO, |m, p| m + Vec3::from(*p)) / corners as f32;
                let radii = r
                    .iter()
                    .map(|p| (Vec3::from(*p) - mid).with_y(0.0).length())
                    .collect();
                (mid.y, radii)
            })
            .collect();
        // Going down into the soil, no corner draws back in.
        for pair in rings.windows(2) {
            let ((low, lower), (high, upper)) = (&pair[0], &pair[1]);
            if *high > 0.05 {
                continue;
            }
            for (j, (l, u)) in lower.iter().zip(upper).enumerate() {
                assert!(
                    *l > u * 0.97,
                    "{}: corner {j} overhangs at {low:.2} ({l:.3} under {u:.3} at {high:.2})",
                    recipe.name
                );
            }
        }
        // How far a ridge stands out of the trunk round it, and how much
        // of the way round stands out over half that: a blade is narrow.
        // (As a share of the trunk's radius there: a trunk whose buried foot
        // spreads wider, as 1935's roots do, has ridges as much wider.)
        let ridge = |radii: &[f32]| {
            let min = radii.iter().copied().fold(f32::INFINITY, f32::min);
            let max = radii.iter().copied().fold(0.0, f32::max);
            let half = min + 0.5 * (max - min);
            let share = radii.iter().filter(|&&r| r > half).count() as f32 / radii.len() as f32;
            ((max - min) / min.max(1e-3), share)
        };
        let ground = rings
            .iter()
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
            .unwrap();
        let (at_ground, _) = ridge(&ground.1);
        for (h, radii) in rings.iter().filter(|(h, _)| *h <= ground.0) {
            let (out, share) = ridge(radii);
            // (Main's Oak: a fifth of the way round, half a unit down.)
            assert!(
                share > 0.3,
                "{}: ridges at {h:.2} are blades ({share:.2})",
                recipe.name
            );
            // Not running out under the soil (main's Oak: 2.8 times).
            assert!(
                out < at_ground * 1.4 + 0.02,
                "{}: ridges run out to {out:.2} at {h:.2}, {at_ground:.2} at the ground",
                recipe.name
            );
        }
    }
    for name in ["Oak", "Maple"] {
        assert!(
            checked.iter().any(|n| n == name),
            "{name} wasn't checked: {checked:?}"
        );
    }
}
