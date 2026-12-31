//! The fit gate (`docs/development/character-studio/asset-quality.md`
//! §3): garments worn by the human base's cast, applied and posed by the
//! player as a game poses them (`character_capture`'s stage), with no
//! body vertex more than 1 mm outside a garment where the garment covers
//! it, no lower layer through an upper one, and no skin a garment hides
//! out from under its cloth. The garments: the underwear cut from the
//! body, MakeHuman's two system outfits on the whole cast, and every
//! garment of the repository's wardrobe on its own. The poses: rest, the
//! T-pose and a frame of the walk.

use std::path::PathBuf;

use axcenity_assets::{Assets, Model};
use axcenity_avatar::fit::{Surface, uncovered};
use axcenity_avatar::{Description, WornItem};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_render::glam::{Mat3, Vec3};

use super::character_capture::{HeldPose, Stage, Stance, repository_library, stage_world};

/// A base model's always-worn parts: not garments.
const FACE_PARTS: [&str; 7] = [
    "Eyes", "Teeth", "Tongue", "EyeShell", "Lashes", "Brows", "LipSeal",
];
/// The worst a body vertex may be outside a garment that covers it.
pub(super) const POKE: f32 = 0.001;

/// The cast and body benchmarks whose names start with `family`.
pub(super) fn benchmarks(family: &str) -> Vec<Description> {
    let folder = repository_library().join("benchmarks");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            name.starts_with(family)
                && (name.contains("-cast-") || name.contains("-body-"))
                && name.ends_with(".character.json")
        })
        .collect();
    names.sort();
    names
        .iter()
        .map(|name| {
            Description::from_json(&std::fs::read_to_string(folder.join(name)).unwrap()).unwrap()
        })
        .collect()
}

/// A posed mesh in its file's space: corners, their normals, and the
/// triangles drawn.
#[derive(Clone)]
pub(super) struct Posed {
    pub name: String,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

fn posed(
    world: &World,
    assets: &Assets,
    animators: &axcenity_anim::Animators,
    part: InstanceId,
) -> Posed {
    posed_at(world, assets, animators, part, 0)
}

/// `part` as `animators` last posed it, at its level of detail `level`
/// (0 the full model; a garment's simpler copies are checked for
/// clearance too: `wardrobe_tests`).
pub(super) fn posed_at(
    world: &World,
    assets: &Assets,
    animators: &axcenity_anim::Animators,
    part: InstanceId,
    level: usize,
) -> Posed {
    let mesh_id = match world.get(part).and_then(|p| p.property("MeshId")) {
        Some(Value::String(id)) => id.clone(),
        _ => panic!("a MeshPart without a MeshId"),
    };
    let model: std::sync::Arc<Model> = assets.model_blocking(&mesh_id).unwrap();
    let pose = animators.poses()[&part].clone();
    let fit = model.rig.as_ref().unwrap().fit;
    let unfit = fit.inverse();
    let turn = Mat3::from_mat4(fit).transpose();
    let mut out = Posed {
        name: world.get(part).unwrap().name().to_owned(),
        positions: Vec::new(),
        normals: Vec::new(),
        triangles: Vec::new(),
    };
    for (index, primitive) in model.primitives.iter().enumerate() {
        let start = out.positions.len() as u32;
        let moved = pose.primitive(&model, index, level);
        out.positions.extend(
            moved
                .positions
                .iter()
                .map(|p| unfit.transform_point3(Vec3::from(*p))),
        );
        out.normals.extend(
            moved
                .normals
                .iter()
                .map(|n| (turn * Vec3::from(*n)).normalize_or_zero()),
        );
        let indices = if level == 0 {
            &primitive.indices
        } else {
            &primitive.lods[level - 1].indices
        };
        out.triangles.extend(
            indices
                .chunks_exact(3)
                .map(|t| [t[0] + start, t[1] + start, t[2] + start]),
        );
    }
    out
}

/// The body and its garments, as the stage posed them.
pub(super) fn worn(
    assets: &Assets,
    description: &Description,
    stance: Stance,
) -> (Posed, Vec<Posed>) {
    let (world, animators) = stage_world(assets, description, stance, &[]).unwrap();
    let (body, garments, _) = worn_in(&world, assets, &animators);
    (body, garments)
}

/// The body, its garments and its hair (`Hair_*` parts) as `animators`
/// last posed them in `world`.
pub(super) fn worn_in(
    world: &World,
    assets: &Assets,
    animators: &axcenity_anim::Animators,
) -> (Posed, Vec<Posed>, Vec<Posed>) {
    let parts = world.all_below(world.workspace(), |class| class == ClassName::MeshPart);
    let body = *parts
        .iter()
        .find(|part| world.get(**part).unwrap().name() == "Body")
        .expect("a body");
    let name_of = |part: InstanceId| {
        world
            .get(part)
            .map(|c| c.name().to_owned())
            .unwrap_or_default()
    };
    // Only skinned meshes the Animator posed (not an accessory's
    // Attachment or a part without a model).
    let posed_parts: Vec<InstanceId> = world
        .get(body)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|part| {
            animators.poses().contains_key(part)
                && matches!(
                    world.get(*part).and_then(|p| p.property("MeshId")),
                    Some(Value::String(id)) if !id.is_empty()
                )
        })
        .collect();
    let garments = posed_parts
        .iter()
        .copied()
        .filter(|part| {
            let name = name_of(*part);
            !FACE_PARTS.contains(&name.as_str()) && !name.starts_with("Hair_")
        })
        .map(|part| posed(world, assets, animators, part))
        .collect();
    let hair = posed_parts
        .iter()
        .copied()
        .filter(|part| name_of(*part).starts_with("Hair_"))
        .map(|part| posed(world, assets, animators, part))
        .collect();
    (posed(world, assets, animators, body), garments, hair)
}

/// Corners at the same place are one; a corner on an edge with one
/// triangle is on a hem. Returns which corners are on (or next to) one.
pub(super) fn hem_corners(mesh: &Posed) -> Vec<bool> {
    use std::collections::HashMap;
    let mut first: HashMap<[i64; 3], u32> = HashMap::new();
    let weld: Vec<u32> = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(k, p)| {
            *first
                .entry((*p * 1e5).round().as_i64vec3().to_array())
                .or_insert(k as u32)
        })
        .collect();
    let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
    for t in &mesh.triangles {
        let t = t.map(|v| weld[v as usize]);
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *uses.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut on = vec![false; mesh.positions.len()];
    let mut hem_welds = std::collections::HashSet::new();
    for ((a, b), n) in uses {
        if n == 1 {
            hem_welds.insert(a);
            hem_welds.insert(b);
        }
    }
    for (k, w) in weld.iter().enumerate() {
        on[k] = hem_welds.contains(w);
    }
    on
}

/// Which corners of `under` (a body or a lower layer) `garment` covers,
/// both at rest: those whose closest point on the garment, within
/// `reach`, is away from its hems (two rings of triangles in from an
/// open edge, which on the underwear is the rim folded under the skin),
/// lies along the garment's normal from them and faces the way they do.
/// Past a hem, or beside a garment (an arm by a shirt's side), is not
/// covered.
pub(super) fn covered(under: &Posed, garment: &Posed, reach: f32) -> Vec<bool> {
    let mut hem = hem_corners(garment);
    for _ in 0..2 {
        let mut grown = hem.clone();
        for t in &garment.triangles {
            if t.iter().any(|v| hem[*v as usize]) {
                for v in t {
                    grown[*v as usize] = true;
                }
            }
        }
        hem = grown;
    }
    let inner: Vec<[u32; 3]> = garment
        .triangles
        .iter()
        .copied()
        .filter(|t| t.iter().all(|v| !hem[*v as usize]))
        .collect();
    let surface = Surface::new(garment.positions.clone(), garment.normals.clone(), inner);
    let whole = Surface::new(
        garment.positions.clone(),
        garment.normals.clone(),
        garment.triangles.clone(),
    );
    under
        .positions
        .iter()
        .zip(&under.normals)
        .map(|(p, n)| {
            surface.closest(*p, reach).is_some_and(|hit| {
                hit.is_over(*p)
                    && n.dot(hit.normal) > 0.5
                    // Skin nearer a hem (or the rim folded under it) than
                    // the cloth over it by more than `BESIDE_HEM` is
                    // beside the hem, not under the cloth (review fixes
                    // 2: the boxer briefs' gusset edge).
                    && whole
                        .closest(*p, reach)
                        .is_none_or(|near| hit.distance <= near.distance + BESIDE_HEM)
            })
        })
        .collect()
}

/// How much farther than the garment's nearest point (a hem's, or its
/// rim's) the cloth over a corner may be for the corner to be under it.
const BESIDE_HEM: f32 = 0.01;

/// How many of `under`'s covered corners (`covered`, from
/// [`covered`] at rest) are more than `POKE` outside `garment` in this
/// pose, and the worst. A corner counts only where it is drawn.
pub(super) fn poke_through(
    label: &str,
    under: &Posed,
    garment: &Posed,
    covered: &[bool],
) -> (usize, f32) {
    let surface = Surface::new(
        garment.positions.clone(),
        garment.normals.clone(),
        garment.triangles.clone(),
    );
    let mut drawn = vec![false; under.positions.len()];
    for t in &under.triangles {
        for v in t {
            drawn[*v as usize] = true;
        }
    }
    let mut count = 0;
    let mut worst = f32::NEG_INFINITY;
    for (k, (p, n)) in under.positions.iter().zip(&under.normals).enumerate() {
        if !drawn[k] || !covered.get(k).copied().unwrap_or(false) {
            continue;
        }
        let Some(hit) = surface.closest(*p, 0.05) else {
            continue;
        };
        // The garment's inside (a shoe's lining, a jacket's inner shell)
        // faces the skin: being past it is being inside the garment.
        if n.dot(hit.normal) <= 0.0 {
            continue;
        }
        let out = hit.signed(*p);
        worst = worst.max(out);
        if out > POKE {
            count += 1;
            if std::env::var_os("AXCENITY_FIT_GATE_DEBUG").is_some() {
                println!(
                    "  {label} {} out {:.1} mm at {p} (corner {k}); cloth {} normal {}",
                    garment.name,
                    out * 1000.0,
                    hit.point,
                    hit.normal,
                );
            }
        }
    }
    (count, worst)
}

/// Glasses stand off the face and rest on the nose and the ears, so they
/// aren't measured as cloth over skin (the cheek a few centimetres below a
/// rim is beside them, not through them). Instead: seen from the front (the
/// face looks along +z), no skin in front of the frame where the frame is
/// over it (the brow or the nose through a lens or the bridge), and no point
/// along an arm's edges inside the head or an ear (a ray from it crosses the
/// skin an odd number of times both ways along x). How many skin corners and
/// arm points are more than `POKE` through, and the worst (metres).
pub(super) fn eyewear_fit(label: &str, body: &Posed, glasses: &Posed) -> (usize, f32) {
    let foremost = glasses
        .positions
        .iter()
        .map(|p| p.z)
        .fold(f32::NEG_INFINITY, f32::max);
    let hinge = foremost - EYEWEAR_FRONT;
    let corners = |t: &[u32; 3], of: &Posed| t.map(|v| of.positions[v as usize]);
    let front: Vec<[Vec3; 3]> = glasses
        .triangles
        .iter()
        .map(|t| corners(t, glasses))
        .filter(|c| c.iter().all(|p| p.z > hinge))
        .collect();
    let (lo, hi) = front.iter().flatten().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let mut count = 0;
    let mut worst = f32::NEG_INFINITY;
    let debug = std::env::var_os("AXCENITY_FIT_GATE_DEBUG").is_some();
    // Skin in front of the frame: a ray from it back along -z meets the frame.
    for p in &body.positions {
        if p.x < lo.x || p.x > hi.x || p.y < lo.y || p.y > hi.y || p.z < lo.z - 0.005 {
            continue;
        }
        let through = front
            .iter()
            .filter_map(|c| ray_hit(*p, Vec3::NEG_Z, c))
            .fold(f32::NEG_INFINITY, f32::max);
        if through.is_finite() {
            worst = worst.max(through);
            if through > POKE {
                count += 1;
                if debug {
                    println!(
                        "  {label} {} skin {:.1} mm in front of the frame at {p}",
                        glasses.name,
                        through * 1000.0
                    );
                }
            }
        }
    }
    // Arms inside the head or an ear: only the skin beside the head counts.
    // An arm is tested along each of its edges, not only at its corners: a
    // long edge can run through the thin top of an ear with both its ends
    // clear. A ray along x keeps its y and z, so the side's triangles are
    // kept by the cells of a grid on (y, z) they cover.
    let side: Vec<[Vec3; 3]> = body
        .triangles
        .iter()
        .map(|t| corners(t, body))
        .filter(|c| c.iter().all(|p| p.x.abs() > 0.04))
        .collect();
    let cell = |y: f32, z: f32| ((y / ARM_CELL).floor() as i32, (z / ARM_CELL).floor() as i32);
    let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
    for (k, c) in side.iter().enumerate() {
        let (lo, hi) = c.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        let ((i0, j0), (i1, j1)) = (cell(lo.y, lo.z), cell(hi.y, hi.z));
        for i in i0..=i1 {
            for j in j0..=j1 {
                grid.entry((i, j)).or_default().push(k);
            }
        }
    }
    let mut edges: Vec<(u32, u32)> = glasses
        .triangles
        .iter()
        .filter(|t| t.iter().all(|&v| glasses.positions[v as usize].z < hinge))
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let mut samples: Vec<Vec3> = glasses
        .positions
        .iter()
        .copied()
        .filter(|p| p.z < hinge)
        .collect();
    for (a, b) in edges {
        let (a, b) = (glasses.positions[a as usize], glasses.positions[b as usize]);
        let steps = (a.distance(b) / ARM_STEP) as usize;
        samples.extend((1..steps).map(|k| a.lerp(b, k as f32 / steps as f32)));
    }
    for p in samples {
        let Some(near) = grid.get(&cell(p.y, p.z)) else {
            continue;
        };
        let out = if p.x >= 0.0 { Vec3::X } else { Vec3::NEG_X };
        let crossings = |way: Vec3| {
            near.iter()
                .filter(|&&k| ray_hit(p, way, &side[k]).is_some())
                .count()
        };
        if crossings(out) % 2 == 1 && crossings(-out) % 2 == 1 {
            let depth = body
                .positions
                .iter()
                .map(|q| q.distance(p))
                .fold(f32::INFINITY, f32::min);
            worst = worst.max(depth);
            if depth > POKE {
                count += 1;
                if debug {
                    println!(
                        "  {label} {} arm {:.1} mm inside the head or an ear at {p}",
                        glasses.name,
                        depth * 1000.0
                    );
                }
            }
        }
    }
    (count, worst.max(0.0))
}

/// A pair's front (frame and lenses): its corners within this of its
/// foremost (metres); the rest is its arms.
const EYEWEAR_FRONT: f32 = 0.02;

/// An arm is tested at points this far apart along each edge, and the
/// skin's triangles kept by cells this wide on (y, z) (metres).
const ARM_STEP: f32 = 0.0005;
const ARM_CELL: f32 = 0.004;

/// How far along `way` (a unit vector) from `from` the ray meets the
/// triangle `c` (Moller-Trumbore), if it does.
fn ray_hit(from: Vec3, way: Vec3, c: &[Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (c[1] - c[0], c[2] - c[0]);
    let h = way.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-12 {
        return None;
    }
    let f = 1.0 / det;
    let s = from - c[0];
    let u = f * s.dot(h);
    let q = s.cross(e1);
    let v = f * way.dot(q);
    let t = f * e2.dot(q);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}

/// The body triangles the worn items hide (review fixes 2): those `bare`
/// (the body with nothing worn) draws and `dressed` doesn't. Both are the
/// same body at rest, so they share their corners.
pub(super) fn hidden_triangles(bare: &Posed, dressed: &Posed) -> Vec<[u32; 3]> {
    let drawn: std::collections::HashSet<[u32; 3]> = dressed.triangles.iter().copied().collect();
    bare.triangles
        .iter()
        .copied()
        .filter(|t| !drawn.contains(t))
        .collect()
}

/// Holes: how many corners of the body's `hidden` triangles (left out of
/// the drawing by the worn items, [`hidden_triangles`]) have no cloth
/// over them in this pose, by more than `POKE` (`avatar::fit::uncovered`),
/// and the worst. Hiding skin takes it out of [`poke_through`]'s count,
/// so this is what keeps hiding honest: hidden skin with nothing over it
/// is a hole a player sees through.
///
/// Since ADR-0045 (a garment's cover map hides the skin under it,
/// triangle by triangle, set back from its openings) hidden skin that the
/// cloth has sunk a little under is no hole: cloth is what is seen there,
/// which is what hiding the skin is for. Before, the rule was
/// `outside_cloth`, which counted it; an import still hides whole
/// *regions* by that stricter rule (`pose_safe_hides`).
pub(super) fn holes(
    label: &str,
    body: &Posed,
    hidden: &[[u32; 3]],
    garments: &[Posed],
) -> (usize, f32) {
    // The garment check measures every frame of a clip, so the surfaces
    // are built and the corners measured on several threads at once (one
    // thread took 0.11 s a frame, and the three clips ran past nextest's
    // limit). `std::thread::scope` lets the threads borrow what is here.
    let (surfaces, skin) = std::thread::scope(|scope| {
        let skin = scope.spawn(|| {
            let mut all = body.triangles.clone();
            all.extend_from_slice(hidden);
            Surface::new(body.positions.clone(), body.normals.clone(), all)
        });
        let surfaces: Vec<Surface> = garments
            .iter()
            .filter(|g| !is_footwear(g))
            .map(|g| Surface::new(g.positions.clone(), g.normals.clone(), g.triangles.clone()))
            .collect();
        (surfaces, skin.join().expect("the skin's surface"))
    });
    let mut corners: Vec<u32> = hidden.iter().flatten().copied().collect();
    corners.sort_unstable();
    corners.dedup();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let share = corners.len().div_ceil(threads).max(1);
    let (surfaces, skin) = (&surfaces, &skin);
    std::thread::scope(|scope| {
        let parts: Vec<_> = corners
            .chunks(share)
            .map(|part| {
                scope.spawn(move || {
                    let mut count = 0;
                    let mut worst = f32::NEG_INFINITY;
                    for &k in part {
                        let (p, n) = (body.positions[k as usize], body.normals[k as usize]);
                        let out = uncovered(surfaces, skin, p, n);
                        worst = worst.max(out);
                        if out > POKE {
                            count += 1;
                            if std::env::var_os("AXCENITY_FIT_GATE_DEBUG").is_some() {
                                println!(
                                    "  {label} hole: hidden corner {k} out {:.1} mm at {p} (normal {n})",
                                    out * 1000.0
                                );
                            }
                        }
                    }
                    (count, worst)
                })
            })
            .collect();
        parts
            .into_iter()
            .map(|part| part.join().expect("a share of the corners"))
            .fold((0, f32::NEG_INFINITY), |(count, worst), (c, w)| {
                (count + c, worst.max(w))
            })
    })
}

/// The name holes are recorded under in the gate.
pub(super) const HOLES: &str = "hidden skin showing";

/// The lower layers the gate checks under whatever else is worn: the
/// human base's underwear (cut from the body, and the feminine frame's
/// sports set). A lower layer never comes through an upper one where the
/// upper one covers it at rest.
const UNDER: [&str; 6] = [
    "BoxerBriefs",
    "Bandeau",
    "Briefs",
    "Bralette",
    "SportsBra",
    "SportsBriefs",
];

/// Whether a failure named `garment` is the base's underwear's own (the
/// skin through it, or a corner of it out), whatever else is worn.
fn underwear_only(garment: &str) -> bool {
    let named = garment
        .strip_prefix("skin ")
        .and_then(|rest| rest.strip_prefix(SEEN_THROUGH))
        .map_or(garment, str::trim_start);
    UNDER.contains(&named)
}

/// The cover each garment of `garments` gives at rest: (garment name,
/// covered body corners), and for each lower layer worn ([`UNDER`]) and
/// each garment over it, the lower layer's corners the upper one covers.
pub(super) struct Cover {
    pub body: Vec<(String, Vec<bool>)>,
    layers: Vec<(String, String, Vec<bool>)>,
    /// The body triangles the worn items hide ([`hidden_triangles`]),
    /// checked for holes in every pose.
    hidden: Vec<[u32; 3]>,
    /// Items that rest on the skin rather than wrap it (glasses).
    resting: Vec<String>,
}

/// `bare` is the same body at rest with nothing worn, to find the skin
/// the worn items hide.
/// What the garments cover at rest. Those named in `resting` (glasses)
/// rest on the skin rather than wrap it: they are measured by
/// [`eyewear_fit`] instead.
pub(super) fn cover_at_rest(
    body: &Posed,
    garments: &[Posed],
    bare: &Posed,
    resting: &[&str],
) -> Cover {
    let mut layers = Vec::new();
    for lower in garments.iter().filter(|g| UNDER.contains(&g.name.as_str())) {
        for upper in garments {
            if UNDER.contains(&upper.name.as_str()) || is_footwear(upper) {
                continue;
            }
            let covered = covered(lower, upper, 0.02);
            if covered.contains(&true) {
                layers.push((lower.name.clone(), upper.name.clone(), covered));
            }
        }
    }
    Cover {
        hidden: hidden_triangles(bare, body),
        body: garments
            .iter()
            .filter(|g| !is_footwear(g))
            .map(|g| (g.name.clone(), covered(body, g, 0.04)))
            .collect(),
        layers,
        resting: resting.iter().map(|name| (*name).to_owned()).collect(),
    }
}

/// `description` with nothing worn: its whole body drawn.
pub(super) fn undressed(description: &Description) -> Description {
    let mut bare = description.clone();
    bare.items.clear();
    bare
}

/// Shoes made for the footwear check (`garment_checks`, which knows a
/// closed shoe's inside: the foot over the shoe's inner floor is inside
/// it, not through it) are named `Shoes_…` and left out of the cover rule
/// here. MakeHuman's shoes (`Shoes01`…) aren't: they are measured as any
/// garment is.
pub(super) fn is_footwear(garment: &Posed) -> bool {
    garment.name.starts_with("Shoes_")
}

/// One garment (or a lower layer through an upper one) on one body in one
/// pose with body vertices more than `POKE` out.
pub(super) struct Failure {
    pub garment: String,
    pub pose: String,
    pub body: String,
    pub count: usize,
    pub worst: f32,
}

/// A pose's name in the gate's records.
pub(super) fn pose_name(stance: Stance) -> String {
    match stance {
        Stance::Rest => "rest".to_owned(),
        Stance::Idle => "idle".to_owned(),
        Stance::Clip { name, frames } => format!("{name}@{frames}"),
        Stance::Held(pose) => format!("{pose:?}"),
    }
}

/// For looking at a case: with `AXCENITY_FIT_GATE_DUMP` set to a folder,
/// writes the posed body (its covered corners marked) and garments of the
/// bodies whose names contain `AXCENITY_FIT_GATE_DUMP_ONLY` as OBJ files.
fn dump(name: &str, stance: Stance, body: &Posed, garments: &[Posed], cover: &Cover) {
    use std::fmt::Write;
    let Some(folder) = std::env::var_os("AXCENITY_FIT_GATE_DUMP") else {
        return;
    };
    let only = std::env::var("AXCENITY_FIT_GATE_DUMP_ONLY").unwrap_or_default();
    if !name.contains(&only) {
        return;
    }
    let folder = PathBuf::from(folder);
    let _ = std::fs::create_dir_all(&folder);
    let write = |mesh: &Posed, file: String, marks: Option<&[bool]>| {
        let mut text = String::new();
        for (k, p) in mesh.positions.iter().enumerate() {
            // A covered corner is coloured red.
            let red = marks.is_some_and(|m| m.get(k).copied().unwrap_or(false));
            let colour = if red { "1 0 0" } else { "0.8 0.8 0.8" };
            let _ = writeln!(text, "v {} {} {} {colour}", p.x, p.y, p.z);
        }
        for t in &mesh.triangles {
            let _ = writeln!(text, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1);
        }
        let _ = std::fs::write(folder.join(file), text);
    };
    let pose = pose_name(stance);
    let mut any = vec![false; body.positions.len()];
    for (_, covered) in &cover.body {
        for (a, c) in any.iter_mut().zip(covered) {
            *a |= *c;
        }
    }
    write(body, format!("{name}-{pose}-body.obj"), Some(&any));
    for garment in garments {
        write(garment, format!("{name}-{pose}-{}.obj", garment.name), None);
    }
}

/// Measures every garment of a posed character against the cover it
/// gives at rest; returns how many checks ran and what failed.
pub(super) fn measure(
    name: &str,
    stance: Stance,
    body: &Posed,
    garments: &[Posed],
    cover: &Cover,
    failures: &mut Vec<Failure>,
) -> usize {
    dump(name, stance, body, garments, cover);
    let mut checked = 0;
    let mut fail = |garment: &str, count: usize, worst: f32| {
        if count > 0 {
            failures.push(Failure {
                garment: garment.to_owned(),
                pose: pose_name(stance),
                body: name.to_owned(),
                count,
                worst,
            });
        }
    };
    for garment in garments {
        let Some((_, covered)) = cover.body.iter().find(|(n, _)| *n == garment.name) else {
            continue;
        };
        let label = format!("{name} {}", pose_name(stance));
        let (count, worst) = if cover.resting.contains(&garment.name) {
            eyewear_fit(&label, body, garment)
        } else {
            poke_through(&label, body, garment, covered)
        };
        checked += 1;
        fail(&garment.name, count, worst);
    }
    // Layered pairs: the lower layer never comes through the upper one.
    for (lower, upper, covered) in &cover.layers {
        let (Some(l), Some(u)) = (
            garments.iter().find(|g| g.name == *lower),
            garments.iter().find(|g| g.name == *upper),
        ) else {
            continue;
        };
        let label = format!("{name} {}", pose_name(stance));
        let (count, worst) = poke_through(&label, l, u, covered);
        checked += 1;
        fail(&format!("{lower} through {upper}"), count, worst);
    }
    // Holes: skin the worn items hide that their cloth doesn't cover here.
    if !cover.hidden.is_empty() {
        let label = format!("{name} {}", pose_name(stance));
        let (count, worst) = holes(&label, body, &cover.hidden, garments);
        checked += 1;
        fail(HOLES, count, worst);
    }
    // Seen from outside, as the game draws it: the skin, or a lower
    // layer, through the cloth over it (`see_through`).
    let mut meshes = vec![body];
    meshes.extend(garments.iter());
    let index = |name: &str| garments.iter().position(|g| g.name == name).map(|k| k + 1);
    let mut pairs = Vec::new();
    let mut labels = Vec::new();
    for (garment, _) in &cover.body {
        if cover.resting.contains(garment) {
            continue;
        }
        if let Some(g) = index(garment) {
            pairs.push((0, g));
            labels.push(format!("skin {SEEN_THROUGH} {garment}"));
        }
    }
    for (lower, upper, _) in &cover.layers {
        if let (Some(l), Some(u)) = (index(lower), index(upper)) {
            pairs.push((l, u));
            labels.push(format!("{lower} {SEEN_THROUGH} {upper}"));
        }
    }
    for (label, (pixels, worst)) in labels
        .iter()
        .zip(crate::see_through::seen_through(&meshes, &pairs))
    {
        checked += 1;
        if pixels >= SEEN_PIXELS {
            fail(label, pixels, worst);
        }
    }
    checked
}

/// What the gate calls the skin or a lower layer seen through a garment
/// from outside (`see_through`), as `skin seen through Shirt`.
pub(super) const SEEN_THROUGH: &str = "seen through";
/// How many pixels of it, over every view, fail (4 mm pixels, so about a
/// square centimetre: fewer come and go with the grid, a pixel or two at
/// the edge of a fold). A failure's worst is the side of a square of all
/// it shows, over the views.
const SEEN_PIXELS: usize = 6;

/// A recorded defect of a draft garment the gate still finds, per garment
/// and pose: at most `cases` bodies failing, none worse than `worst`
/// metres. A garment and pose not listed must have none. Lower these as
/// items improve; never raise them to pass one, and never list a
/// `production` item.
pub(super) struct Known {
    pub garment: &'static str,
    pub pose: &'static str,
    pub cases: usize,
    pub worst: f32,
}

/// Fails on any garment and pose with more failing bodies, or a worse
/// one, than `known` records (none, when it records nothing).
pub(super) fn check(label: &str, failures: &[Failure], known: &[Known]) {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<(&str, &str), (usize, f32)> = BTreeMap::new();
    for failure in failures {
        println!(
            "  {} {} {}: {} vertices out, worst {:.2} mm",
            failure.body,
            failure.pose,
            failure.garment,
            failure.count,
            failure.worst * 1000.0
        );
        let group = groups
            .entry((failure.garment.as_str(), failure.pose.as_str()))
            .or_default();
        group.0 += 1;
        group.1 = group.1.max(failure.worst);
    }
    let mut problems = Vec::new();
    for ((garment, pose), (cases, worst)) in &groups {
        let allowed = known
            .iter()
            .find(|k| k.garment == *garment && k.pose == *pose)
            .map_or((0, 0.0), |k| (k.cases, k.worst));
        if *cases > allowed.0 || *worst > allowed.1 + 1e-4 {
            problems.push(format!(
                "{garment} {pose}: {cases} bodies failing, worst {:.2} mm (recorded {}, {:.2} mm)",
                worst * 1000.0,
                allowed.0,
                allowed.1 * 1000.0
            ));
        }
    }
    // A record no longer earned: its defect is gone (remove it), or is
    // now more than `SLACK` under it (lower it). Records follow an item
    // down, and a gate that stopped finding a recorded case is caught.
    for k in known {
        match groups.get(&(k.garment, k.pose)) {
            None => problems.push(format!(
                "{} {}: recorded {} bodies, {:.2} mm, now none: remove the record",
                k.garment,
                k.pose,
                k.cases,
                k.worst * 1000.0
            )),
            Some((_, worst)) if *worst < k.worst - super::garment_checks::SLACK => {
                problems.push(format!(
                    "{} {}: recorded {:.2} mm, now {:.2} mm: lower the record",
                    k.garment,
                    k.pose,
                    k.worst * 1000.0,
                    worst * 1000.0
                ))
            }
            Some(_) => {}
        }
    }
    assert!(problems.is_empty(), "{label}: {problems:#?}");
}

/// The ratchet: a garment and pose recorded in `known` passes at its
/// record and fails past it, or when its defect is gone or well under the
/// record (the record must come down); one not recorded fails on any case.
#[test]
fn the_gate_holds_garments_to_their_records() {
    let failure = |count, worst| Failure {
        garment: "Draft".to_owned(),
        pose: "rest".to_owned(),
        body: "a body".to_owned(),
        count,
        worst,
    };
    let known = [Known {
        garment: "Draft",
        pose: "rest",
        cases: 1,
        worst: 0.005,
    }];
    check("at its record", &[failure(3, 0.0045)], &known);
    for (label, failures, known) in [
        ("gone", vec![], &known[..]),
        ("well under", vec![failure(1, 0.003)], &known[..]),
        ("worse", vec![failure(1, 0.006)], &known[..]),
        (
            "more bodies",
            vec![failure(1, 0.0045), failure(1, 0.0045)],
            &known[..],
        ),
        ("not recorded", vec![failure(1, 0.004)], &[]),
    ] {
        let caught = std::panic::catch_unwind(|| check(label, &failures, known));
        assert!(caught.is_err(), "{label}");
    }
}

/// A flat square of cloth (`size` across, `cells` a side, at height `z`,
/// facing up), named `name`.
fn sheet(name: &str, size: f32, cells: u32, z: f32) -> Posed {
    let mut out = Posed {
        name: name.to_owned(),
        positions: Vec::new(),
        normals: Vec::new(),
        triangles: Vec::new(),
    };
    for j in 0..=cells {
        for i in 0..=cells {
            let at = |k: u32| (k as f32 / cells as f32 - 0.5) * size;
            out.positions.push(Vec3::new(at(i), at(j), z));
            out.normals.push(Vec3::Z);
        }
    }
    let row = cells + 1;
    for j in 0..cells {
        for i in 0..cells {
            let a = j * row + i;
            out.triangles.push([a, a + 1, a + row + 1]);
            out.triangles.push([a, a + row + 1, a + row]);
        }
    }
    out
}

/// Skin under the middle of a sheet of cloth is covered; with a hem's
/// rim (a strip that is all hem) much nearer it than the cloth over it,
/// it is beside the hem, not under the cloth (`BESIDE_HEM`).
#[test]
fn skin_nearer_a_hem_than_the_cloth_over_it_is_not_covered() {
    let skin = Posed {
        name: "Body".to_owned(),
        positions: vec![Vec3::new(0.0, 0.0, -0.025)],
        normals: vec![Vec3::Z],
        triangles: Vec::new(),
    };
    let cloth = sheet("Cloth", 0.2, 10, 0.0);
    assert_eq!(covered(&skin, &cloth, 0.04), [true]);
    // A small rim 5 mm over the skin, 20 mm under the cloth: one cell,
    // all of it hem.
    let mut with_rim = cloth.clone();
    let rim = sheet("Rim", 0.01, 1, -0.02);
    let start = with_rim.positions.len() as u32;
    with_rim.positions.extend(rim.positions);
    with_rim.normals.extend(rim.normals);
    with_rim
        .triangles
        .extend(rim.triangles.iter().map(|t| t.map(|v| v + start)));
    assert_eq!(covered(&skin, &with_rim, 0.04), [false]);
    // The rim 18 mm off, the cloth 25 mm: within `BESIDE_HEM`, covered.
    let mut far_rim = cloth.clone();
    let rim = sheet("Rim", 0.01, 1, -0.007);
    let start = far_rim.positions.len() as u32;
    far_rim.positions.extend(rim.positions);
    far_rim.normals.extend(rim.normals);
    far_rim
        .triangles
        .extend(rim.triangles.iter().map(|t| t.map(|v| v + start)));
    assert_eq!(covered(&skin, &far_rim, 0.04), [true]);
}

/// The walk at its widest stride.
const WALK: Stance = Stance::Clip {
    name: "Walk",
    frames: 18,
};

/// The human base (ADR-0047: MakeHuman's body and clothes) in the gate:
/// the underwear cut from the body, alone, and a MakeHuman outfit with
/// shoes over it, on the human cast, measured with the same rule as the
/// other bases' garments, at rest, in the walk and in the T-pose. Its
/// garments follow the body by their own copies of its shapes, so nothing
/// here is fitted by `avatar::fit`.
#[test]
fn human_clothes_cover_the_human_cast() {
    let stage = Stage::new("fit-gate-human", &repository_library()).expect("the stage");
    let mut failures = Vec::new();
    let mut checked = 0;
    let cast = benchmarks("human-")
        .into_iter()
        .filter(|d| d.name.contains("-cast-"));
    for description in cast {
        let feminine = description.name.contains("-feminine-");
        let outfit: [&str; 3] = if feminine {
            [
                "makehuman/female-casualsuit01-tshirt",
                "makehuman/female-casualsuit01-jeans",
                "makehuman/shoes04",
            ]
        } else {
            [
                "makehuman/male-casualsuit01-shirt",
                "makehuman/male-casualsuit01-jeans",
                "makehuman/shoes01",
            ]
        };
        let mut dressed = description.clone();
        for id in outfit {
            if !dressed.items.iter().any(|worn| worn.id == id) {
                dressed.items.push(WornItem::new(id));
            }
        }
        let (bare, _) = worn(&stage.assets, &undressed(&description), Stance::Rest);
        let outfits = [
            (
                format!("{} underwear", description.name),
                description.clone(),
            ),
            (description.name.clone(), dressed),
        ];
        for (name, outfit) in &outfits {
            let (body, garments) = worn(&stage.assets, outfit, Stance::Rest);
            let cover = cover_at_rest(&body, &garments, &bare, &[]);
            checked += measure(name, Stance::Rest, &body, &garments, &cover, &mut failures);
            for stance in [WALK, Stance::Held(HeldPose::TPose)] {
                let (body, garments) = worn(&stage.assets, outfit, stance);
                checked += measure(name, stance, &body, &garments, &cover, &mut failures);
            }
        }
    }
    println!(
        "human: {checked} garment checks, {} failing",
        failures.len()
    );
    // First measured on 2026-11-24, as open defects of drafts. The cut
    // underwear (boxer briefs, bandeau; since 2026-11-30 the feminine
    // frame's briefs and bralette too) has none in any pose. The MakeHuman
    // outfits are as their authors fitted them: the women's T-shirt and
    // jeans let a few corners of skin through, 2 mm at rest on the heavy
    // and muscular bodies and up to 9 mm in the stride; the men's shirt
    // and jeans one corner by 1 mm on the muscular body. "Hidden skin
    // showing" is skin the outfits' files hide (`delete_verts`, their cover
    // maps) that their cloth doesn't cover: one corner at the men's
    // collar at rest (34 mm), and the ankles and insteps between the jeans
    // and the shoes in the stride.
    // 2026-11-25: the two walk records fell (8.87 to 7.03 mm, 55.13 to
    // 48.57 mm) when each body shape was brought into the pose about its
    // own joints (`build.py` `shape_moves`), and the underwear under each
    // outfit joined the gate ([`UNDER`]): no corner of it through either
    // outfit in any of the three poses. The walk records were measured
    // again the same day in the library's jog (ADR-0049): the women's
    // 7.03 to 5.29 mm, the men's 1 body and 1.06 mm to 4 bodies and
    // 1.77 mm; and once more when the takes were baked on the human
    // base's own skeleton (ADR-0050; the arms and legs now point as the
    // library's do): the men's 1.77 to 4.25 mm. And when the collarbones
    // were turned against the chest instead of the world (`mocap.SWUNG`,
    // the motion review of 2026-11-25: in the jog they had been left 51
    // degrees behind the leaning chest): hidden skin showing in the
    // stride, 48.57 to 34.72 mm. 2026-11-30: when the body corners began
    // moving the joints their shapes move (the old body's hands and arms,
    // `Corner::bones`), the men's walk fell from 4 bodies and 4.25 mm to
    // one and 1.58 mm, and hidden skin showing in the stride to 32.04 mm.
    // The same day the feminine frame's bandeau gave way to a bralette,
    // whose band is narrower: the bare body (in its underwear) hides less,
    // so more of what the women's outfit hides is checked, and one corner
    // of its back, between the shoulder blades, shows by 3.17 mm on the
    // old woman in the T-pose (a defect of the outfit the bandeau masked).
    // And the cast gained a curvy and a brawny person on each frame, set
    // with the body's own sliders (`body.py`): they show the outfits' same
    // known flaws, on more bodies (the women's walk at her chest, 1.8 mm;
    // the hidden skin in the stride, under the men's armpit and at the
    // women's chest), and the men's collar at rest by 34.61 mm on the
    // curvy man (34.50 on the others). 2026-12-22: with the shoulders'
    // pose correctives (`correctives.py`), the sports bra's edge is beside
    // the skin by 1.01 mm on one body in the T-pose, where the shoulder's
    // `Level` shape rounds the skin by its strap. 2026-12-23: with the
    // shapes' normals corrected (no corner moved; the gate reads along the
    // normals), the women's outfit in the stride: 14 bodies by up to
    // 4.66 mm (was 13 by 5.29 mm). 2026-12-24: the outfits are pieces
    // (`split_outfits.py`): the shirt and the T-shirt carry the outfits'
    // records (the T-shirt's walk 4.14 mm on 13 bodies, its cloth being
    // the outfit's). Skin the outfit's file hid shows on more bodies
    // beside the men's jeans hem in the T-pose, 4.63 mm on seven bodies.
    // (At first also at the women's right hip, up to 11.8 mm at rest and
    // in the T-pose: the T-shirt hid skin by the jeans' waistband, and on
    // the feminine frame its hem rides higher; now skin within 1 cm of a
    // piece worn under another is neither's to hide, `INNER_EDGE`.)
    // 2026-12-24: the jog's chest and upper back straightened
    // (`posture.py`: they bent 35 to 45 degrees past standing; Paul saw a
    // hump between the shoulder blades), the collarbones keeping their turn
    // in the world: the women's T-shirt in the stride shows skin on 6
    // bodies instead of 13, by up to 5.80 mm on the heavyset woman (was
    // 4.14), and hidden skin showing in the stride fell to 29.44 mm.
    // 2026-12-25: the men's shirt's back and sides drawn in nearer the
    // body (`garment_refit.py`): hidden skin at rest 34.61 to 22.80 mm on
    // 7 bodies (the collar's 34.5 mm is gone); in the stride one body
    // fewer, but one hidden corner deep in the brawny man's front armpit
    // crease, its normal pointing into the crease, reads 37.38 mm (29.44
    // on the muscular man before). Leaving the armpit, the sides or the
    // front of the shirt as they were moved it to another body or made it
    // deeper (35.9 to 40.7 mm).
    // 2026-12-26: the walks' upper arms come in toward the body
    // (`relaxed_arms.py`, KEEP 0.6 of how far out the library held them):
    // in the stride the women's T-shirt shows skin on 14 bodies, by up to
    // 9.38 mm (under the muscular woman's bust), and hidden skin showing
    // reads 44.39 mm on 28 (behind the elder man's right shoulder, where
    // the swung-back arm meets the back). Drawn close against the
    // library's arms (the gate's OBJ dumps) the two look the same: the
    // same few specks at the sleeves' edges, nothing new open. Turning
    // the arms in by as little as 2 degrees, or about their own length
    // instead, moved the readings up all the same.
    //
    // Since 2026-12-29 the T-shirt is eased off the skin
    // (`garment_room.py`): none of its readings at rest or with the arms
    // out, and in the stride 13 bodies by up to 7.51 mm.
    // 2026-12-29: elbows and knees bend on their hinges (`hinges.py`, the
    // upper arms turned about their length): in the stride the T-shirt
    // reads 11.09 mm under the elder woman's bust and hidden skin 41.71 mm.
    // Drawn as the game draws them from 36 views round the chest, the
    // elder and distinctive women show fewer skin pixels through it than
    // before (352 to 314, 924 to 801).
    // 2026-12-29: what shows through from outside (`see_through`, a
    // record's worst the side of a square of all of it): the women's
    // jeans by the waistband on most bodies, the men's shirt at its sides
    // on 3 of the 14. The same day the jeans and the sports set were eased
    // off the skin (`garment_room.py`): the jeans show none on any of the
    // 14, and the sports bra's edge no longer reads beside the skin in the
    // T-pose. Later that day the men's shirt was lengthened 5 cm
    // (`hem_length.py`) and eased 4 mm off the skin (`garment_room.py`):
    // its corner readings went, and it shows the skin only on the
    // muscular man, at rest and in the T-pose. Then it was laid close to
    // the skin below the waistband (`hem_length.py` `SNUG`), and the edge
    // of what is hidden under the jeans sinks only to 2 mm off the body
    // (`assets` `SINK_CLEAR`): the hidden skin in the T-pose (7 bodies,
    // 4.63 mm) went. 2026-12-30: the skin under the shirt's armpits that its
    // file hides and no cloth stays over is drawn (`skin_cover.py`
    // `DRAWN_IN`): the hidden skin in the stride 41.71 to 25.15 mm.
    let known = [
        ("FemaleCasualsuit01Tshirt", "Walk@18", 13, 0.01109),
        (
            "skin seen through MaleCasualsuit01Shirt",
            "rest",
            1,
            0.01131,
        ),
        (
            "skin seen through MaleCasualsuit01Shirt",
            "TPose",
            1,
            0.01058,
        ),
        ("hidden skin showing", "rest", 7, 0.02280),
        ("hidden skin showing", "Walk@18", 28, 0.02515),
    ]
    .map(|(garment, pose, cases, worst)| Known {
        garment,
        pose,
        cases,
        worst,
    });
    check("human", &failures, &known);
}

/// No garment of the wardrobe has a slit in its mesh: a small closed loop
/// of open edges ([`crate::see_through::hole_rings`]) at least
/// [`crate::see_through::HOLE_ACROSS`] across (a button's or a buckle's
/// hole is shorter), where its pieces were never joined. The
/// fisherman sweater's halves were open 34 mm down the breastbone and the
/// polo's placket 13 mm under the collar (2026-12-30, `garment_holes.py`);
/// both lay shut at rest and in the gate's poses, and opened only as the
/// chest bent, so the skin showed through them in play while the drawn
/// check found nothing. Measured on each garment at rest on the default
/// body of a frame it is cut for.
#[test]
fn no_garment_of_the_human_wardrobe_has_a_slit() {
    let stage = Stage::new("fit-gate-slits", &repository_library()).expect("the stage");
    let (library, catalogue, problems) = axcenity_avatar::Library::read(&repository_library());
    assert!(problems.is_empty(), "{problems:?}");
    let bodies = benchmarks("human-");
    let mut slits = Vec::new();
    let mut measured = 0;
    for entry in &catalogue.expect("the catalogue").items {
        let item = library.item(&entry.id).expect("a listed item");
        let Some(part) = item
            .model
            .as_ref()
            .and_then(|model| model.object.as_deref())
            .and_then(|object| object.rsplit('/').next())
        else {
            continue;
        };
        if item.kind == axcenity_avatar::ItemKind::Groom || UNDER.contains(&part) {
            continue;
        }
        let frame = if item.tags.iter().any(|t| t == "female") {
            "feminine"
        } else {
            "masculine"
        };
        let name = format!("human-{frame}-body-default");
        let description = bodies
            .iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("no benchmark {name}"));
        let mut dressed = description.clone();
        dressed.items.push(WornItem::new(&item.id));
        let (_, garments) = worn(&stage.assets, &dressed, Stance::Rest);
        let garment = garments
            .iter()
            .find(|g| g.name == part)
            .unwrap_or_else(|| panic!("{part} isn't worn"));
        measured += 1;
        for ring in crate::see_through::hole_rings(garment) {
            let across = crate::see_through::across(&ring);
            if across >= crate::see_through::HOLE_ACROSS {
                let middle = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
                slits.push(format!(
                    "{part}: {} corners, {:.1} mm across, at {middle}",
                    ring.len(),
                    across * 1000.0
                ));
            }
        }
    }
    assert!(measured >= 49, "{measured} garments");
    assert!(slits.is_empty(), "{slits:#?}");
}

/// The bodies each garment of the wardrobe is measured on, of each body
/// type it is cut for.
const WARDROBE_BODIES: [&str; 3] = ["default", "heavy", "muscular"];

/// The whole wardrobe in the gate (ADR-0050: every CC0 garment of the
/// converted MakeHuman library): each garment worn on its own over the
/// cut underwear, on the default, heavy and muscular bodies of each body
/// type it is cut for (one tagged `male` or `female` on that type alone),
/// at rest, in the walk and in the T-pose. A garment's records are under
/// its part's name: `Part` for skin through its cloth, `Part: hidden skin
/// showing` for skin its file hides that its cloth doesn't cover, `Part:
/// Other` for skin through another worn part while it is on, and `Lower
/// through Part` for the underwear through it.
#[test]
fn every_garment_of_the_human_wardrobe_is_in_the_gate() {
    let stage = Stage::new("fit-gate-wardrobe", &repository_library()).expect("the stage");
    let (library, catalogue, problems) = axcenity_avatar::Library::read(&repository_library());
    assert!(problems.is_empty(), "{problems:?}");
    let bodies = benchmarks("human-");
    let mut failures: Vec<Failure> = Vec::new();
    let (mut garments_measured, mut checked) = (0, 0);
    for entry in &catalogue.expect("the catalogue").items {
        let item = library.item(&entry.id).expect("a listed item");
        let Some(part) = item
            .model
            .as_ref()
            .and_then(|model| model.object.as_deref())
            .and_then(|object| object.rsplit('/').next())
        else {
            continue;
        };
        if item.kind == axcenity_avatar::ItemKind::Groom || UNDER.contains(&part) {
            continue;
        }
        garments_measured += 1;
        let tagged = |tag: &str| item.tags.iter().any(|t| t == tag);
        for frame in ["masculine", "feminine"] {
            if (frame == "masculine" && tagged("female")) || (frame == "feminine" && tagged("male"))
            {
                continue;
            }
            for body in WARDROBE_BODIES {
                let name = format!("human-{frame}-body-{body}");
                let description = bodies
                    .iter()
                    .find(|d| d.name == name)
                    .unwrap_or_else(|| panic!("no benchmark {name}"));
                let mut dressed = description.clone();
                dressed.items.push(WornItem::new(&item.id));
                let label = format!("{name} in {part}");
                let (bare, _) = worn(&stage.assets, &undressed(description), Stance::Rest);
                let from = failures.len();
                let (body_at_rest, garments) = worn(&stage.assets, &dressed, Stance::Rest);
                assert!(
                    garments.iter().any(|g| g.name == part),
                    "{label}: the garment isn't worn"
                );
                // Glasses rest on the nose and the ears (`eyewear_fit`).
                let resting: &[&str] = if item.slot == "eyewear" { &[part] } else { &[] };
                let cover = cover_at_rest(&body_at_rest, &garments, &bare, resting);
                checked += measure(
                    &label,
                    Stance::Rest,
                    &body_at_rest,
                    &garments,
                    &cover,
                    &mut failures,
                );
                for stance in [WALK, Stance::Held(HeldPose::TPose)] {
                    let (body, garments) = worn(&stage.assets, &dressed, stance);
                    checked += measure(&label, stance, &body, &garments, &cover, &mut failures);
                }
                for failure in &mut failures[from..] {
                    if underwear_only(&failure.garment) {
                        // The base's underwear on its own: the same on
                        // this body whatever else is worn, so recorded
                        // once a body under its own name (below).
                        failure.body = name.clone();
                    } else if !failure.garment.contains(part) {
                        failure.garment = format!("{part}: {}", failure.garment);
                    }
                }
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    failures.retain(|f| {
        !underwear_only(&f.garment)
            || seen.insert((f.body.clone(), f.garment.clone(), f.pose.clone()))
    });
    println!(
        "wardrobe: {garments_measured} garments, {checked} garment checks, {} failing",
        failures.len()
    );
    // 49 since the 14 garments whose meshes say AGPL3 went (2026-12-28).
    assert!(garments_measured >= 49, "{garments_measured} garments");
    if std::env::var_os("AXCENITY_FIT_GATE_RECORDS").is_some() {
        records(&failures);
    }
    check("the human wardrobe", &failures, &WARDROBE_KNOWN);
}

/// Prints `failures` as records, a line a garment and pose, to write a
/// first record list from (`AXCENITY_FIT_GATE_RECORDS`).
fn records(failures: &[Failure]) {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<(&str, &str), (usize, f32)> = BTreeMap::new();
    for failure in failures {
        let group = groups
            .entry((failure.garment.as_str(), failure.pose.as_str()))
            .or_default();
        group.0 += 1;
        group.1 = group.1.max(failure.worst);
    }
    for ((garment, pose), (cases, worst)) in groups {
        println!("    known({garment:?}, {pose:?}, {cases}, {worst:.5}),");
    }
}

/// A record of [`WARDROBE_KNOWN`].
const fn known(garment: &'static str, pose: &'static str, cases: usize, worst: f32) -> Known {
    Known {
        garment,
        pose,
        cases,
        worst,
    }
}

/// What the gate finds in the wardrobe, first measured on 2026-11-25:
/// open defects of drafts, as MakeHuman's authors fitted them and as the
/// converter binds them to the body's shapes (nothing here is fitted by
/// `avatar::fit`). 6 of the 51 garments have none. The largest: the
/// elegant dress hides skin its skirt stands clear of (10 cm, the most
/// the measure looks), the men's third casual suit and elegant suit let
/// the heavy body through (34 and 29 mm), the women's second casual suit
/// all three bodies (24 to 29 mm) and the panties 23 mm. The arm sleeves
/// and stockings are one mesh in three textures each, so their records
/// are the same. Measured with the underwear not drawn under a top or a
/// bottom (`Slot::hidden_by`): before that rule the same day, 145
/// records, 25 of them the underwear through what was worn over it.
/// The stride's records were measured again the same day when the
/// collarbones were turned against the chest instead of the world
/// (`mocap.SWUNG`, the motion review; ADR-0049, decision 5): 28 of them
/// moved. Hidden skin showing fell on thirteen garments (the men's first
/// casual suit 46.31 to 16.69 mm, the fifth 46.37 to 30.00 mm, the elegant
/// suit 35.99 to 21.82 mm) and two records went; skin through the cloth
/// rose on seven (the camisole 4.92 to 12.61 mm, the women's first casual
/// suit 1.76 to 8.44 mm, the sport suit 1.76 to 7.43 mm) and two garments
/// gained a record of 1 and 2 mm. The shoulders now sit on the chest as
/// the library's do; the garments are as they were.
/// 2026-11-30: the feminine frame wears briefs and a bralette in place of
/// the boxer briefs and the bandeau, which cover less, so the bare body
/// hides less and more of the skin the outfits' own files hide is checked:
/// three outfits show hidden skin the boxer briefs had covered (the harem
/// pants, the jean shorts, the women's second casual suit, at the legs in
/// the stride), and the fisherman's sweater, whose hem the boxer briefs
/// came through, lets the briefs through instead, a little farther. Those
/// records moved over; four others fell.
/// 2026-12-19: the feminine frame wears the sports briefs and bra
/// (`community_underwear.py`) in place of the briefs and the bralette:
/// the sweater's hem lets the sports briefs through by less (8.03 to
/// 7.43 mm in the stride), and that record moved over. The same day the
/// hands, divided finer and rounded (`refine.py`), put new corners on the
/// thumbs beside the two suits' cuffs, which the gate's rule measures as
/// through them as it does the old ones there (the hand is out of the
/// sleeve: the cuff is within reach of the skin's line): the third casual
/// suit 34.31 to 34.81 mm, the elegant suit 28.95 to 34.82 mm, on the
/// muscular man, as before. Nothing of either suit moved. The sports bra
/// is the first of the base's underwear with a record (the bodies here
/// wear it under every garment, so it is recorded once a body, under its
/// own name): at its neckline and the top of its underband its cloth
/// ends in a thick edge, a hem MakeHuman's makers fold round, and the
/// skin just above that edge is beside it by 1.8 to 2.9 mm on the three
/// bodies, which the rule reads as through it. Leaving out one ring of
/// skin more under it took the readings away but opened holes round its
/// hems, which the picture showed and the rule didn't.
/// 2026-12-22: the human base leans on pose corrective shapes at the
/// shoulders, elbows and knees (`correctives.py`), and every garment
/// follows them by its own copies, carried from the skin under it. The
/// skin keeps its round where linear skinning had thinned it, and the
/// copies follow it closely but not exactly where cloth stands off the
/// skin: in the stride (the elbows bent, the arms hanging) skin through
/// the cloth rose by up to 0.3 mm on four garments (the fourth men's
/// casual suit 1.04 to 1.36 mm, the keyhole tank 1.71 to 1.95 mm).
/// 2026-12-23: the shapes' normals were corrected to turn as the shaped
/// skin does (median error about 20 to 3 degrees in the lowered
/// shoulder). No corner moved, but the gate measures along the surfaces'
/// normals and tells inside from outside by them, so its readings moved
/// where the arms hang: by the armpit, the camisole 12.61 to 14.21 mm,
/// the first women's casual suit 8.55 to 9.16 mm, the elegant suit in
/// the T-pose 3.30 to 3.73 mm, the fourth men's casual suit 1.36 to
/// 1.99 mm and the sixth's hidden skin 11.87 to 15.68 mm; the third's
/// hidden skin fell 16.56 to 11.22 mm and the work suit's 21.98 to
/// 19.18 mm.
/// 2026-12-24: MakeHuman's twelve outfits are 18 pieces
/// (`split_outfits.py`), each recorded under its own name. Worn alone a
/// piece hides only the outfit's hidden skin it is over or beside (where
/// two pieces overlap, the inner one's), so the pieces carry their
/// outfits' records: the shirts' and T-shirts' at the collar and
/// armpits, the shorts' and leggings' at the crotch, the overalls' 19 mm,
/// the skirt's hidden skin farther than the gate looks (100 mm), as the
/// blouse and skirt had it. The masculine jeans of four outfits are one
/// item now (`male-casualsuit03-jeans`).
/// 2026-12-24: the jog's chest and upper back were straightened
/// (`posture.py`), the collarbones keeping their turn in the world, so
/// the chest now leans back from the arms by up to 15 degrees in the
/// stride: measured again, 17 records fell and 15 rose, most by the
/// armpits and the back of the collar (the default shirt's hidden skin on
/// the muscular man 21.69 to 34.45 mm, where it shows 22.24 mm at rest;
/// the fisherman sweater 16.08 to 21.03 mm; the sixth men's T-shirt
/// 9.30 mm on 3 bodies where it had none), and the polo, the camisole and
/// the keyhole tank fit better.
/// 2026-12-24: the default shirt's weights behind each armpit change from
/// back to sleeve over a wider band (`armhole_weights.py`): its hidden
/// skin in the stride 34.45 to 29.26 mm.
/// 2026-12-25: the default shirt's back and sides are drawn in nearer the
/// body (`garment_refit.py`, keeping 6 mm off the skin in the muscular
/// and heavy builds too): its hidden skin at rest 34.40 to 21.80 mm
/// (the default and heavy men's gone, the muscular man's left) and in
/// the stride 29.26 to 21.64 mm; nothing else of it moved.
/// 2026-12-25: every starter animation holds the head 11 degrees higher
/// (`head_level.py`). In the stride the halter turtleneck's armhole edge,
/// which runs from the collar to under the arm, now meets the skin
/// beside it on more bodies: skin through it on 5 bodies (was 4) and
/// hidden skin past it on 5 (was 2), each 1.5 to 3.2 mm at that edge and
/// no worst reading higher. Seen close (the gate's OBJ dumps drawn with
/// back faces culled) nothing shows there. The halter's worst reading is
/// older and does show: on the muscular man its back hem rides 1 to 2 cm
/// above where its cover map stops hiding skin, at rest and in the
/// stride, so a strip of the lower back is open under it.
/// 2026-12-25: that was the halter's own copy of the muscular build
/// (MakeHuman's), which lifts its back hem 14 mm where the skin under it
/// goes 13 mm down. Below the armholes its build shapes now slide over
/// the body as the skin does (`hem_slide.py`): the strip is gone, and the
/// halter's hidden skin is 1.42 mm at rest and in the T-pose (22.21 mm)
/// and 4.02 mm in the stride (27.74 mm); nothing else moved.
/// 2026-12-26: the walks' upper arms come in toward the body
/// (`relaxed_arms.py`): the stride's readings under the arms and at the
/// back of the shoulders moved, up on 17 records (the men's fifth casual
/// jacket's hidden skin most, 35.12 to 47.47 mm) and down on 12, and
/// the women's casual T-shirt's hidden skin and the men's fourth casual
/// T-shirt's poke are new (7.00 and 4.47 mm). Drawn close against the
/// library's arms, no new opening shows (the readings sit in the armpit
/// and shoulder folds, under the arm).
/// 2026-12-29: elbows and knees bend on their hinges (`hinges.py`: each
/// upper arm turns about its length so the elbow folds across its axis,
/// the forearm no longer turned at the elbow): in the stride 14 records
/// rose and 13 fell, the most at the front armpit's fold where the turned
/// upper arm meets the chest (the men's third casual shirt's hidden skin
/// 8.21 to 30.12 mm, the elegant jacket's 19.65 to 32.92 mm) and one
/// corner between the heavy woman's thighs under the elegant skirt (1.45
/// to 16.62 mm). Drawn as the game draws them (the gate's OBJ dumps, a
/// depth buffer, 36 views round each), skin through the cloth covers the
/// same number of pixels as before or fewer on every one looked at.
/// 2026-12-29: the gate draws what shows through from outside
/// (`see_through`): the skin, or the underwear, in front of a garment's
/// outside with the cloth all round it, from 12 sides, 4 mm a pixel, 6
/// pixels or more; a record's worst is the side of a square of all of
/// it. The first readings are its records (`skin seen through` and `seen through`):
/// drawn, they are specks of skin in the cloth (the fisherman sweater's
/// sides and sleeves, 77 mm in the stride, the tucked T-shirt's
/// shoulders, the harem trousers' waistband, the sports set's lower band
/// and the briefs' legs, the women's casual jeans by the waistband).
/// 2026-12-29: the fisherman sweater, the harem trousers, the women's
/// casual jeans and sports top, the overalls, the bodice top and the
/// sports set eased 4 to 5 mm off the skin (`garment_room.py`; the
/// sports set pressed under clothes 1 to 2 mm farther off it): the skin
/// seen through them is gone at rest and in the T-pose but for specks
/// below the harem's and the jeans' waistbands, and in the stride is
/// left at the front of the armpit and below the waistbands. Some corner
/// readings rose in the stride (the sweater 21.02 to 23.87 mm, the
/// sports top 3.40 to 3.53 and its hidden skin 15.92 to 18.62 mm, the
/// boxers through the sweater 1.64 to 5.11 mm), the harem's hidden skin
/// by 0.2 mm and the halter's by 0.05 mm (the sports bra under it), and
/// the briefs read 14.96 mm on the muscular woman at rest and in the
/// T-pose, one corner between the thighs below the crotch.
/// The deepest sweater corners are the swung arm inside its sleeve in
/// front of the chest, read against the sweater's front. Drawn as the
/// game draws them (`see_through`, and with the cloth running on the
/// slim, average and heavy bodies standing and mid-stride), nothing new
/// shows at any of them.
/// 2026-12-29: the tucked T-shirt eased 4 mm off the skin all over, its
/// sleeves less (`garment_room.py` `SLEEVE_OUTSIDES`): the skin seen
/// through it fell from 47 to 25 mm in the T-pose, 47 to 27 mm in the
/// stride and 31 to 10 mm at rest, left at the front of the armholes,
/// and its corner records at rest and in the T-pose went.
/// 2026-12-29: the navy shirt lengthened 5 cm (`hem_length.py`) and eased
/// 4 mm off the skin: its hidden skin at rest and in the T-pose went, and
/// the skin seen through it fell from 16 to 10 mm in the T-pose.
/// 2026-12-30: the fisherman sweater, the polo, the tucked T-shirt and
/// the wool trousers hide the skin well inside them (`skin_cover.py`):
/// the sweater's deepest corner in the stride fell from 23.87 to 6.67 mm
/// (the skin the swung arm reached is hidden now), the tucked T-shirt's
/// skin seen through it from 25 to 11 mm in the T-pose and none at rest.
/// 2026-12-30: the harem trousers eased 8 mm off the skin but at the front
/// of the groin (`garment_room.py` `ROOMS_OFF_MIDDLE`), where more room
/// folded the cloth deeper as the leg came up: the skin seen through them
/// below the waistband (the men's hip bones in the stride, 30.72 mm on the
/// muscular man) is gone, and their corner records at rest and in the
/// T-pose went.
/// Lower these as items improve; never raise one to pass an item.
#[rustfmt::skip]
const WARDROBE_KNOWN: [Known; 165] = [
    known("BodiceStyleTop: hidden skin showing", "rest", 1, 0.00145),
    known("BoxerBriefs seen through PoloTShirt", "Walk@18", 1, 0.00980),
    known("BoxerBriefs through MaleCasualsuit02Top", "Walk@18", 1, 0.00799),
    known("BoxerBriefs through MaleCasualsuit06Tshirt", "Walk@18", 3, 0.01132),
    known("BoxerBriefs through SweaterFisherman", "Walk@18", 2, 0.00511),
    known("CamisoleTop", "TPose", 4, 0.00754),
    known("CamisoleTop", "Walk@18", 6, 0.00309),
    known("CamisoleTop", "rest", 2, 0.00345),
    known("CamisoleTop: hidden skin showing", "TPose", 1, 0.02869),
    known("CamisoleTop: hidden skin showing", "Walk@18", 1, 0.02763),
    known("CamisoleTop: hidden skin showing", "rest", 1, 0.02869),
    known("CrudeMaleShirt", "TPose", 1, 0.00104),
    known("CrudeMaleShirt", "Walk@18", 4, 0.00292),
    known("CrudeMaleShirt: hidden skin showing", "Walk@18", 4, 0.01719),
    known("Crudefemaletshirt: hidden skin showing", "Walk@18", 6, 0.01739),
    known("FemaleCasualsuit01Jeans: hidden skin showing", "Walk@18", 3, 0.00732),
    known("FemaleCasualsuit01Tshirt", "Walk@18", 3, 0.00910),
    known("FemaleCasualsuit01Tshirt: hidden skin showing", "Walk@18", 2, 0.00525),
    known("FemaleCasualsuit01Tshirt: hidden skin showing", "rest", 1, 0.01470),
    known("FemaleCasualsuit02Shorts", "TPose", 3, 0.02464),
    known("FemaleCasualsuit02Shorts", "Walk@18", 3, 0.02888),
    known("FemaleCasualsuit02Shorts", "rest", 3, 0.02464),
    known("FemaleCasualsuit02Shorts: hidden skin showing", "Walk@18", 3, 0.02102),
    known("FemaleElegantsuit01Blouse", "TPose", 3, 0.00372),
    known("FemaleElegantsuit01Blouse", "Walk@18", 3, 0.00342),
    known("FemaleElegantsuit01Blouse", "rest", 3, 0.00337),
    known("FemaleElegantsuit01Blouse: hidden skin showing", "Walk@18", 3, 0.00872),
    known("FemaleElegantsuit01Skirt", "Walk@18", 1, 0.01662),
    known("FemaleElegantsuit01Skirt: hidden skin showing", "TPose", 3, 0.10000),
    known("FemaleElegantsuit01Skirt: hidden skin showing", "Walk@18", 3, 0.04359),
    known("FemaleElegantsuit01Skirt: hidden skin showing", "rest", 3, 0.10000),
    known("FemalePanties01", "TPose", 3, 0.02260),
    known("FemalePanties01", "Walk@18", 3, 0.01792),
    known("FemalePanties01", "rest", 3, 0.02260),
    known("FemaleSportsuit01Leggings: hidden skin showing", "Walk@18", 3, 0.00830),
    known("FemaleSportsuit01Top", "Walk@18", 3, 0.00353),
    known("FemaleSportsuit01Top: hidden skin showing", "Walk@18", 3, 0.01862),
    known("FemaleTop01", "TPose", 3, 0.01935),
    known("FemaleTop01", "Walk@18", 3, 0.01292),
    known("FemaleTop01", "rest", 3, 0.01612),
    known("LegWarmerSocks", "TPose", 3, 0.00117),
    known("LegWarmerSocks", "Walk@18", 3, 0.00117),
    known("LegWarmerSocks", "rest", 3, 0.00117),
    known("MaleCasualsuit01Jeans", "Walk@18", 1, 0.00381),
    known("MaleCasualsuit01Shirt", "TPose", 1, 0.00179),
    known("MaleCasualsuit01Shirt", "Walk@18", 1, 0.00153),
    known("MaleCasualsuit01Shirt", "rest", 1, 0.00179),
    known("MaleCasualsuit01Shirt: hidden skin showing", "Walk@18", 3, 0.03742),
    known("MaleCasualsuit02Top: hidden skin showing", "Walk@18", 3, 0.02152),
    known("MaleCasualsuit03Jeans", "Walk@18", 1, 0.00344),
    known("MaleCasualsuit03Shirt", "TPose", 2, 0.03481),
    known("MaleCasualsuit03Shirt", "Walk@18", 1, 0.03449),
    known("MaleCasualsuit03Shirt", "rest", 1, 0.03481),
    known("MaleCasualsuit03Shirt: hidden skin showing", "Walk@18", 3, 0.03012),
    known("MaleCasualsuit04Tshirt", "Walk@18", 3, 0.00409),
    known("MaleCasualsuit04Tshirt: hidden skin showing", "Walk@18", 2, 0.02152),
    known("MaleCasualsuit05Jacket", "TPose", 2, 0.00485),
    known("MaleCasualsuit05Jacket", "Walk@18", 2, 0.00321),
    known("MaleCasualsuit05Jacket", "rest", 2, 0.00364),
    known("MaleCasualsuit05Jacket: hidden skin showing", "TPose", 3, 0.03880),
    known("MaleCasualsuit05Jacket: hidden skin showing", "Walk@18", 3, 0.05399),
    known("MaleCasualsuit05Jacket: hidden skin showing", "rest", 3, 0.04003),
    known("MaleCasualsuit06Tshirt", "Walk@18", 3, 0.00787),
    known("MaleCasualsuit06Tshirt: hidden skin showing", "TPose", 1, 0.00754),
    known("MaleCasualsuit06Tshirt: hidden skin showing", "Walk@18", 3, 0.01934),
    known("MaleElegantsuit01Jacket", "TPose", 1, 0.03409),
    known("MaleElegantsuit01Jacket", "Walk@18", 3, 0.03482),
    known("MaleElegantsuit01Jacket", "rest", 1, 0.03409),
    known("MaleElegantsuit01Jacket: hidden skin showing", "Walk@18", 3, 0.03292),
    known("MaleWorksuit01Overalls", "TPose", 5, 0.01349),
    known("MaleWorksuit01Overalls", "Walk@18", 5, 0.01578),
    known("MaleWorksuit01Overalls", "rest", 5, 0.01308),
    known("MaleWorksuit01Overalls: hidden skin showing", "TPose", 6, 0.01495),
    known("MaleWorksuit01Overalls: hidden skin showing", "Walk@18", 6, 0.01834),
    known("MaleWorksuit01Overalls: hidden skin showing", "rest", 6, 0.01495),
    known("PantsHarem", "Walk@18", 5, 0.00669),
    known("PantsHarem: hidden skin showing", "TPose", 1, 0.01176),
    known("PantsHarem: hidden skin showing", "Walk@18", 3, 0.02809),
    known("PantsHarem: hidden skin showing", "rest", 1, 0.01176),
    known("PantsWool", "Walk@18", 3, 0.01152),
    known("PoloTShirt", "TPose", 1, 0.00619),
    known("PoloTShirt", "Walk@18", 3, 0.01085),
    known("Shoes02: hidden skin showing", "TPose", 2, 0.00468),
    known("Shoes02: hidden skin showing", "Walk@18", 2, 0.00498),
    known("Shoes02: hidden skin showing", "rest", 2, 0.00468),
    known("Shoes03", "TPose", 3, 0.00718),
    known("Shoes03", "Walk@18", 3, 0.00718),
    known("Shoes03", "rest", 3, 0.00718),
    known("Shoes05: hidden skin showing", "TPose", 2, 0.00468),
    known("Shoes05: hidden skin showing", "Walk@18", 2, 0.00498),
    known("Shoes05: hidden skin showing", "rest", 2, 0.00468),
    known("Shoes06: hidden skin showing", "TPose", 2, 0.00468),
    known("Shoes06: hidden skin showing", "Walk@18", 2, 0.00498),
    known("Shoes06: hidden skin showing", "rest", 2, 0.00468),
    known("Sockslacefrill", "TPose", 3, 0.00198),
    known("Sockslacefrill", "Walk@18", 3, 0.00198),
    known("Sockslacefrill", "rest", 3, 0.00198),
    known("SportsBra", "TPose", 1, 0.00154),
    known("SportsBra", "Walk@18", 1, 0.00172),
    known("SportsBra", "rest", 1, 0.00151),
    known("SportsBriefs", "TPose", 1, 0.01496),
    known("SportsBriefs", "rest", 1, 0.01496),
    known("SportsBriefs through SweaterFisherman", "TPose", 2, 0.00725),
    known("SportsBriefs through SweaterFisherman", "Walk@18", 3, 0.00742),
    known("SportsBriefs through SweaterFisherman", "rest", 2, 0.00725),
    known("SweaterFisherman", "TPose", 1, 0.00305),
    known("SweaterFisherman", "Walk@18", 6, 0.00667),
    known("SweaterFisherman", "rest", 1, 0.00305),
    known("TShirtBasicTucked", "Walk@18", 5, 0.00368),
    known("TankKeyholeNeck", "Walk@18", 5, 0.00537),
    known("TankKeyholeNeck: hidden skin showing", "Walk@18", 1, 0.00494),
    known("TurtleneckHalter", "TPose", 6, 0.00997),
    known("TurtleneckHalter", "Walk@18", 6, 0.00534),
    known("TurtleneckHalter", "rest", 1, 0.00245),
    known("TurtleneckHalter: hidden skin showing", "TPose", 1, 0.00147),
    known("TurtleneckHalter: hidden skin showing", "Walk@18", 6, 0.00411),
    known("TurtleneckHalter: hidden skin showing", "rest", 1, 0.00147),
    known("skin seen through CamisoleTop", "TPose", 3, 0.01649),
    known("skin seen through CamisoleTop", "Walk@18", 3, 0.02263),
    known("skin seen through CamisoleTop", "rest", 2, 0.01442),
    known("skin seen through CrudeMaleShirt", "TPose", 2, 0.01744),
    known("skin seen through CrudeMaleShirt", "Walk@18", 1, 0.01497),
    known("skin seen through CrudeMaleShirt", "rest", 1, 0.00980),
    known("skin seen through Crudefemaletshirt", "TPose", 6, 0.02653),
    known("skin seen through Crudefemaletshirt", "Walk@18", 5, 0.03600),
    known("skin seen through Crudefemaletshirt", "rest", 3, 0.02191),
    known("skin seen through Crudehighsocks", "TPose", 2, 0.02683),
    known("skin seen through Crudehighsocks", "Walk@18", 2, 0.02433),
    known("skin seen through Crudehighsocks", "rest", 2, 0.02683),
    known("skin seen through Crudelowsocks", "TPose", 2, 0.01960),
    known("skin seen through Crudelowsocks", "Walk@18", 2, 0.01744),
    known("skin seen through Crudelowsocks", "rest", 2, 0.01960),
    known("skin seen through FemaleElegantsuit01Blouse", "TPose", 3, 0.01960),
    known("skin seen through FemaleElegantsuit01Blouse", "Walk@18", 3, 0.01960),
    known("skin seen through FemaleElegantsuit01Blouse", "rest", 3, 0.01386),
    known("skin seen through FemaleElegantsuit01Skirt", "Walk@18", 1, 0.01265),
    known("skin seen through FemalePanties01", "TPose", 2, 0.02191),
    known("skin seen through FemalePanties01", "rest", 2, 0.02191),
    known("skin seen through FemaleSportsuit01Leggings", "TPose", 1, 0.00980),
    known("skin seen through FemaleSportsuit01Leggings", "rest", 1, 0.00980),
    known("skin seen through FemaleSportsuit01Top", "Walk@18", 1, 0.01960),
    known("skin seen through FemaleTop01", "TPose", 1, 0.02117),
    known("skin seen through FemaleTop01", "Walk@18", 1, 0.02117),
    known("skin seen through FemaleTop01", "rest", 1, 0.01497),
    known("skin seen through LegWarmerSocks", "TPose", 3, 0.00980),
    known("skin seen through LegWarmerSocks", "rest", 3, 0.00980),
    known("skin seen through MaleCasualsuit01Jeans", "Walk@18", 1, 0.02433),
    known("skin seen through MaleCasualsuit01Shirt", "TPose", 1, 0.00980),
    known("skin seen through MaleCasualsuit01Shirt", "rest", 1, 0.01265),
    known("skin seen through MaleCasualsuit03Jeans", "Walk@18", 1, 0.02592),
    known("skin seen through MaleCasualsuit04Tshirt", "Walk@18", 3, 0.01200),
    known("skin seen through MaleCasualsuit06Tshirt", "TPose", 1, 0.02078),
    known("skin seen through MaleCasualsuit06Tshirt", "Walk@18", 3, 0.03046),
    known("skin seen through MaleCasualsuit06Tshirt", "rest", 1, 0.02800),
    known("skin seen through PoloTShirt", "TPose", 1, 0.04176),
    known("skin seen through Sockslacefrill", "TPose", 3, 0.01789),
    known("skin seen through Sockslacefrill", "Walk@18", 3, 0.01697),
    known("skin seen through Sockslacefrill", "rest", 3, 0.01789),
    known("skin seen through SportsBriefs", "Walk@18", 1, 0.01058),
    known("skin seen through SweaterFisherman", "Walk@18", 3, 0.02117),
    known("skin seen through TShirtBasicTucked", "TPose", 2, 0.01131),
    known("skin seen through TShirtBasicTucked", "Walk@18", 4, 0.02683),
    known("skin seen through TurtleneckHalter", "TPose", 2, 0.03960),
    known("skin seen through TurtleneckHalter", "Walk@18", 1, 0.03046),
    known("skin seen through TurtleneckHalter", "rest", 1, 0.03250),
];

/// Paul's test of 2026-11-25: the human base's underwear came through its
/// outfits. Worn alone the underwear is drawn whole; under an outfit none
/// of it is drawn at all, on every body of the human cast (a top takes the
/// bralette's place and a bottom the briefs': `Slot::hidden_by`),
/// and the socks of the shoes are cut where the jeans cover them.
#[test]
fn the_human_bases_underwear_is_not_drawn_under_an_outfit() {
    let stage = Stage::new("fit-gate-human-layers", &repository_library()).expect("the stage");
    let cast = benchmarks("human-")
        .into_iter()
        .filter(|d| d.name.contains("-cast-") || d.name.contains("-body-"));
    let mut checked = 0;
    for description in cast {
        let feminine = description.name.contains("-feminine-");
        let (top, jeans, shoes) = if feminine {
            (
                "makehuman/female-casualsuit01-tshirt",
                "makehuman/female-casualsuit01-jeans",
                "makehuman/shoes04",
            )
        } else {
            (
                "makehuman/male-casualsuit01-shirt",
                "makehuman/male-casualsuit01-jeans",
                "makehuman/shoes01",
            )
        };
        let triangles = |items: &[&str]| {
            let mut worn_now = description.clone();
            for id in items {
                if !worn_now.items.iter().any(|worn| worn.id == *id) {
                    worn_now.items.push(WornItem::new(*id));
                }
            }
            let (_, garments) = worn(&stage.assets, &worn_now, Stance::Rest);
            move |name: &str| {
                garments
                    .iter()
                    .find(|garment| garment.name.starts_with(name))
                    .map(|garment| garment.triangles.len())
            }
        };
        let alone = triangles(&[shoes]);
        let dressed = triangles(&[shoes, top, jeans]);
        for name in UNDER {
            let Some(whole) = alone(name) else {
                continue;
            };
            assert!(whole > 500, "{}: {name} alone", description.name);
            assert_eq!(
                dressed(name),
                None,
                "{}: {name} under {top} and {jeans}",
                description.name
            );
            checked += 1;
        }
        let (bare, covered) = (alone("Shoes").unwrap(), dressed("Shoes").unwrap());
        assert!(
            covered < bare,
            "{}: the socks under the jeans ({covered} of {bare})",
            description.name
        );
    }
    assert!(checked >= 50, "{checked} checked");
}
