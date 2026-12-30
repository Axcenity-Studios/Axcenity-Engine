//! A cliff's face as meshes, from the Coast tool's rocks
//! (`terrain::coast_rocks`): each rock is its box cut by its flat cuts (a
//! convex solid with flat faces and sharp edges, a few dozen triangles),
//! the rocks standing within one [`CHUNK`] square are one model with a
//! primitive per stone colour, the texture is laid on every face at one
//! scale in world units ([`TILE`]) so every block is the same stone, and
//! each rock is its own collision piece. Behavior: `docs/terrain.md`.

use std::collections::BTreeMap;

use axcenity_assets::{ModelMaterial, Primitive};
use axcenity_terrain::coast_rocks::{BARE, CoastRock, RockPlace, TOP_STONE, WET_STONE};
use glam::{EulerRot, Quat, Vec3};

/// The side of the squares (world X and Z, units) whose rocks are one
/// model: a few draws for a stretch of cliff, not one a block.
pub const CHUNK: f32 = 96.0;
/// Units the stone's texture repeats every, on every face.
pub const TILE: f32 = 7.0;

/// How far up a face looks to be weathered as a top ([`TOP_STONE`]):
/// about 45 degrees.
const LOOKS_UP: f32 = 0.7;

/// One model of the face: its objects (`CliffFace`, then a `CliffFace_COL…`
/// piece a rock) in units about `middle` (world), its box's middle.
pub struct FaceModel {
    pub objects: Vec<(String, Vec<Primitive>)>,
    pub middle: Vec3,
    pub size: Vec3,
    pub triangles: usize,
}

/// `rock`'s turn, as a part's Orientation is applied (about Y, then X,
/// then Z).
fn rotation(rock: &CoastRock) -> Quat {
    let o = rock.orientation();
    Quat::from_euler(
        EulerRot::YXZ,
        o.y.to_radians(),
        o.x.to_radians(),
        o.z.to_radians(),
    )
}

mod fracture;
pub mod relief;

/// `rock`'s solid: its faces, each a convex polygon counter-clockwise seen
/// from outside, in world space. Its collision, and its drawing far away.
pub fn solid(rock: &CoastRock) -> Vec<Vec<Vec3>> {
    to_world(rock, local_solid(rock))
}

/// `rock`'s face as drawn up close: its solid broken up
/// ([`fracture`]), inside it everywhere.
pub fn drawn(rock: &CoastRock) -> Vec<Vec<Vec3>> {
    to_world(rock, fracture::local_blocks(rock))
}

/// `faces` in `rock`'s own frame moved into the world.
fn to_world(rock: &CoastRock, faces: Vec<Vec<Vec3>>) -> Vec<Vec<Vec3>> {
    let turn = rotation(rock);
    faces
        .into_iter()
        .map(|face| face.into_iter().map(|p| rock.middle + turn * p).collect())
        .collect()
}

/// [`solid`] in `rock`'s own frame (about its middle, unturned).
fn local_solid(rock: &CoastRock) -> Vec<Vec<Vec3>> {
    let mut faces = box_faces(rock.size * 0.5);
    for cut in &rock.cuts {
        let clipped = clip(&faces, cut.normal, cut.offset);
        // A cut that would leave too little of it is passed over.
        if clipped.len() >= 4 {
            faces = clipped;
        }
    }
    faces
}

/// The faces of a box `h` from its middle each way (outward wound).
fn box_faces(h: Vec3) -> Vec<Vec<Vec3>> {
    let corner = |x: f32, y: f32, z: f32| Vec3::new(x * h.x, y * h.y, z * h.z);
    vec![
        // +X, -X, +Y, -Y, +Z, -Z.
        vec![
            corner(1., -1., -1.),
            corner(1., 1., -1.),
            corner(1., 1., 1.),
            corner(1., -1., 1.),
        ],
        vec![
            corner(-1., -1., 1.),
            corner(-1., 1., 1.),
            corner(-1., 1., -1.),
            corner(-1., -1., -1.),
        ],
        vec![
            corner(-1., 1., -1.),
            corner(-1., 1., 1.),
            corner(1., 1., 1.),
            corner(1., 1., -1.),
        ],
        vec![
            corner(-1., -1., 1.),
            corner(-1., -1., -1.),
            corner(1., -1., -1.),
            corner(1., -1., 1.),
        ],
        vec![
            corner(1., -1., 1.),
            corner(1., 1., 1.),
            corner(-1., 1., 1.),
            corner(-1., -1., 1.),
        ],
        vec![
            corner(-1., -1., -1.),
            corner(-1., 1., -1.),
            corner(1., 1., -1.),
            corner(1., -1., -1.),
        ],
    ]
}

/// `faces` (a convex solid's) with what lies past the plane `normal · p =
/// offset` taken off, and the plane's own face where it cut them.
fn clip(faces: &[Vec<Vec3>], normal: Vec3, offset: f32) -> Vec<Vec<Vec3>> {
    let mut out = Vec::new();
    let mut cap: Vec<Vec3> = Vec::new();
    for face in faces {
        let mut kept = Vec::new();
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            let (da, db) = (normal.dot(a) - offset, normal.dot(b) - offset);
            if da <= 0.0 {
                kept.push(a);
            }
            if (da <= 0.0) != (db <= 0.0) {
                let p = a + (b - a) * (da / (da - db));
                kept.push(p);
                cap.push(p);
            }
        }
        kept.dedup_by(|a, b| a.distance_squared(*b) < 1e-10);
        if kept.len() >= 3 && area(&kept) > 1e-6 {
            out.push(kept);
        }
    }
    let mut unique: Vec<Vec3> = Vec::new();
    for p in cap {
        if unique.iter().all(|q| q.distance_squared(p) > 1e-8) {
            unique.push(p);
        }
    }
    if unique.len() >= 3 {
        // Round its middle, counter-clockwise seen from past the plane.
        let middle = unique.iter().copied().sum::<Vec3>() / unique.len() as f32;
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        unique.sort_by(|a, b| {
            let angle = |p: &Vec3| (*p - middle).dot(v).atan2((*p - middle).dot(u));
            angle(a).total_cmp(&angle(b))
        });
        if area(&unique) > 1e-6 {
            out.push(unique);
        }
    }
    out
}

/// A convex polygon's area.
fn area(polygon: &[Vec3]) -> f32 {
    newell(polygon).length() * 0.5
}

/// Twice a polygon's area along its normal (Newell's method: steady on
/// thin or slightly bent faces).
fn newell(polygon: &[Vec3]) -> Vec3 {
    let mut n = Vec3::ZERO;
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        n += Vec3::new(
            (a.y - b.y) * (a.z + b.z),
            (a.z - b.z) * (a.x + b.x),
            (a.x - b.x) * (a.y + b.y),
        );
    }
    n
}

/// A number from 0 to 1 for `n`, the same every run.
fn hash(n: f32) -> f32 {
    let h = (n * 12.9898 + 4.1).sin() * 43_758.547;
    h - h.floor()
}

/// Corners, normals, texture coordinates and triangles being gathered for
/// one primitive.
#[derive(Default)]
struct Gathered {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Gathered {
    /// Adds `faces` (world) less `middle`, each flat; the texture laid on
    /// each at [`TILE`] units in world space, shifted by `shift`.
    fn add(&mut self, faces: &[Vec<Vec3>], middle: Vec3, shift: [f32; 2]) {
        for face in faces {
            let normal = newell(face).normalize_or(Vec3::Y);
            // Along the face level and up it, or across a flat top.
            let (u, v) = if normal.y.abs() < 0.7 {
                let u = Vec3::Y.cross(normal).normalize();
                (u, u.cross(normal))
            } else {
                (Vec3::X, Vec3::Z)
            };
            let first = self.positions.len() as u32;
            for &p in face {
                self.positions.push((p - middle).to_array());
                self.normals.push(normal.to_array());
                self.uvs
                    .push([p.dot(u) / TILE + shift[0], p.dot(v) / TILE + shift[1]]);
            }
            for i in 1..face.len() as u32 - 1 {
                self.indices.extend([first, first + i, first + i + 1]);
            }
        }
    }

    fn primitive(self, material: ModelMaterial) -> Primitive {
        Primitive::new(
            self.positions,
            self.normals,
            self.uvs,
            self.indices,
            material,
        )
    }
}

/// Stone `index`'s material: its colour over the plain rock picture, as
/// the surface's ([`relief`]).
fn material(index: usize) -> ModelMaterial {
    relief::rock_material(index)
}

/// The face's models: `rocks` in [`CHUNK`] squares by where they stand,
/// in order, but the top blocks apart from the rest, in runs along
/// the cliff with one level of soil over them (`coast_rocks::TOP_RUN`;
/// a bare one stands with the rest). Grass and scatter keep off a part's
/// box (`obstacles`), and the soil lies just over each top block: under
/// one box over tops of several heights, the soil over the lower ones
/// grew nothing. The same every time for the same rocks.
pub fn face_models(rocks: &[CoastRock]) -> Vec<FaceModel> {
    let mut squares: BTreeMap<(i32, i32, usize), Vec<&CoastRock>> = BTreeMap::new();
    let (mut run, mut run_soil) = (0, f32::MIN);
    for rock in rocks.iter().filter(|r| r.place != RockPlace::Scree) {
        let mut square = (
            (rock.middle.x / CHUNK).floor() as i32,
            (rock.middle.z / CHUNK).floor() as i32,
        );
        // A run whole, though it cross a square's edge (a cliff along one
        // made a model of each top).
        let group = if rock.place == RockPlace::Top && rock.soil != BARE {
            if rock.soil != run_soil {
                run += 1;
                run_soil = rock.soil;
            }
            square = (0, 0);
            run
        } else {
            0
        };
        squares
            .entry((square.0, square.1, group))
            .or_default()
            .push(rock);
    }
    squares
        .into_values()
        .filter_map(|rocks| {
            let solids: Vec<Vec<Vec<Vec3>>> = rocks.iter().map(|rock| solid(rock)).collect();
            let drawings: Vec<Vec<Vec<Vec3>>> = rocks.iter().map(|rock| drawn(rock)).collect();
            let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for p in solids.iter().flatten().flatten() {
                low = low.min(*p);
                high = high.max(*p);
            }
            if low.x > high.x {
                return None;
            }
            let middle = (low + high) * 0.5;
            let mut by_stone: BTreeMap<usize, Gathered> = BTreeMap::new();
            let mut far: BTreeMap<usize, Gathered> = BTreeMap::new();
            let mut pieces = Vec::new();
            for (n, ((rock, faces), drawing)) in
                rocks.iter().zip(&solids).zip(&drawings).enumerate()
            {
                let seed = rock.middle.x * 0.731 + rock.middle.y * 1.37 + rock.middle.z * 0.913;
                let shift = [hash(seed), hash(seed + 7.0)];
                // What looks up weathered darker (not a loose stone's).
                let weathers = !matches!(rock.place, RockPlace::Rubble | RockPlace::Talus)
                    && rock.stone != WET_STONE;
                for (gathered, faces) in [(&mut by_stone, drawing), (&mut far, faces)] {
                    let (up, rest): (Vec<Vec<Vec3>>, Vec<Vec<Vec3>>) = faces
                        .iter()
                        .cloned()
                        .partition(|f| weathers && newell(f).normalize_or(Vec3::Y).y > LOOKS_UP);
                    // (The colour the surface has there: the rubble at
                    // its foot is of the same stone.)
                    let stone = if rock.stone == WET_STONE {
                        WET_STONE
                    } else {
                        relief::patch_stone(rock.middle)
                    };
                    gathered.entry(stone).or_default().add(&rest, middle, shift);
                    if !up.is_empty() {
                        gathered
                            .entry(TOP_STONE)
                            .or_default()
                            .add(&up, middle, shift);
                    }
                }
                // (A scree stone isn't collided with: the slope under it is.)
                if rock.place == RockPlace::Talus {
                    continue;
                }
                let mut piece = Gathered::default();
                piece.add(faces, middle, shift);
                pieces.push((
                    format!("CliffFace_COL{}", n + 1),
                    vec![piece.primitive(material(rock.stone))],
                ));
            }
            let primitives: Vec<Primitive> = by_stone
                .into_iter()
                .map(|(stone, gathered)| gathered.primitive(material(stone)))
                .collect();
            let triangles = primitives.iter().map(|p| p.indices.len() / 3).sum();
            // Far away, the plain solids (the engine draws a `_LOD1` copy,
            // matched by material, when the model is small on screen).
            let far: Vec<Primitive> = far
                .into_iter()
                .map(|(stone, gathered)| gathered.primitive(material(stone)))
                .collect();
            let mut objects = vec![
                ("CliffFace".to_owned(), primitives),
                ("CliffFace_LOD1".to_owned(), far),
            ];
            objects.extend(pieces);
            Some(FaceModel {
                objects,
                middle,
                size: high - low,
                triangles,
            })
        })
        .collect()
}

/// The turf material's name, and the soil's under it.
pub const TURF_MATERIAL: &str = "CliffTurf";
pub const SOIL_MATERIAL: &str = "CliffSoil";
/// The turf's and its soil's colours over the ground's own grass and dirt
/// textures (the editor gives the materials those maps): the grass the
/// Grass layer's tint a little darker (the blades shade the ground beside
/// it), so the lip is the ground beside it. Plain colours, it read as
/// lime-green slabs in the engine (2026-12-29); as the tint itself, as a
/// yellow rug laid along the edge, and a little darker still as a pale
/// leafy mat beside the grass, which shades the ground under it green
/// (2026-12-30).
pub const TURF_TINT: [f32; 3] = [0.44, 0.54, 0.32];
pub const SOIL_TINT: [f32; 3] = [0.6, 0.5, 0.42];

/// A plain material of colour `rgb`: rough, not metal, both sides drawn
/// (a root is a thin card).
fn plain(name: &str, rgb: [f32; 3]) -> ModelMaterial {
    ModelMaterial {
        name: name.to_owned(),
        base_color: [rgb[0], rgb[1], rgb[2], 1.0],
        roughness: 1.0,
        metalness: 0.0,
        ..ModelMaterial::default()
    }
}

/// The turf over the cliff's lip (`terrain::coast_turf`) as models, one a
/// [`CHUNK`] square (an object `CliffTurf` with a grass and a soil
/// primitive): drawn, not collided with, so grass still grows on the
/// soil under its box.
pub fn turf_models(rocks: &[CoastRock]) -> Vec<FaceModel> {
    let lip = axcenity_terrain::coast_turf::turf_lip(rocks);
    // A square's turf and soil faces.
    type Faces = Vec<Vec<Vec3>>;
    let mut squares: BTreeMap<(i32, i32), (Faces, Faces)> = BTreeMap::new();
    let square = |poly: &[Vec3]| {
        let p = poly[0];
        ((p.x / CHUNK).floor() as i32, (p.z / CHUNK).floor() as i32)
    };
    for poly in lip.turf {
        squares.entry(square(&poly)).or_default().0.push(poly);
    }
    for poly in lip.soil {
        squares.entry(square(&poly)).or_default().1.push(poly);
    }
    squares
        .into_values()
        .filter_map(|(turf, soil)| {
            let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for p in turf.iter().chain(&soil).flatten() {
                low = low.min(*p);
                high = high.max(*p);
            }
            if low.x > high.x {
                return None;
            }
            let middle = (low + high) * 0.5;
            let mut primitives = Vec::new();
            for (faces, material) in [
                (turf, plain(TURF_MATERIAL, TURF_TINT)),
                (soil, plain(SOIL_MATERIAL, SOIL_TINT)),
            ] {
                if faces.is_empty() {
                    continue;
                }
                let mut gathered = Gathered::default();
                gathered.add(&faces, middle, [0.0, 0.0]);
                primitives.push(gathered.primitive(material));
            }
            let triangles = primitives.iter().map(|p| p.indices.len() / 3).sum();
            Some(FaceModel {
                objects: vec![("CliffTurf".to_owned(), primitives)],
                middle,
                size: high - low,
                triangles,
            })
        })
        .collect()
}

/// A stain running down a block's face from the crack over it, as a
/// projected decal: dark weathering, or rust.
#[derive(Clone, Debug, PartialEq)]
pub struct Streak {
    /// The middle of its box (world).
    pub middle: Vec3,
    /// Its Orientation (degrees): its picture faces the water.
    pub orientation: Vec3,
    /// Its picture's width and height, then how deep it reaches.
    pub size: Vec3,
    /// Which of [`STREAK_PICTURES`] it shows.
    pub picture: usize,
    /// How see-through it is (0 solid).
    pub transparency: f32,
}

/// The streak pictures: two of dark weathering, two of rust, then a broad
/// damp wash ([`DAMP_PICTURE`]).
pub const STREAK_PICTURES: usize = 5;
/// The damp wash's picture: wide soft bands darker where water runs down
/// the face from its top.
pub const DAMP_PICTURE: usize = 4;
/// The share of the fins that also get a damp wash down from their top.
pub const DAMP_SHARE: f32 = 0.35;
/// The share of the face's blocks with a stain: each decal is a draw of
/// its own, so a few wide ones, not many narrow.
pub const STREAK_SHARE: f32 = 0.28;

/// The stains down the face of `rocks`: under the crack over
/// [`STREAK_SHARE`] of the blocks (none on the wet band or the rubble), a
/// third of them rust, and a damp wash down from the top of
/// [`DAMP_SHARE`] of the tall ones.
pub fn streaks(rocks: &[CoastRock]) -> Vec<Streak> {
    let mut all = stains(rocks);
    all.extend(damp(rocks));
    all
}

/// The damp washes: wide, from a tall top's edge most of the way down.
fn damp(rocks: &[CoastRock]) -> Vec<Streak> {
    rocks
        .iter()
        .filter(|rock| rock.place == RockPlace::Top && rock.size.y > 8.0)
        .filter_map(|rock| {
            let seed = rock.middle.x * 0.731 + rock.middle.y * 0.413 + rock.middle.z * 1.171;
            let r = |salt: f32| hash(seed + salt * 2.9);
            if r(0.0) > DAMP_SHARE {
                return None;
            }
            let facing = Vec3::new(rock.facing.x, 0.0, rock.facing.y);
            let across = Vec3::new(-rock.facing.y, 0.0, rock.facing.x);
            let wide = rock.size.x * (0.6 + 0.35 * r(1.0));
            let high = rock.size.y * (0.5 + 0.45 * r(2.0));
            let deep = 4.0 + rock.size.y * 0.25;
            let front = rock.middle
                + facing * (rock.size.z * 0.5)
                + across * (r(3.0) - 0.5) * (rock.size.x - wide);
            let yaw = (-rock.facing.x).atan2(-rock.facing.y).to_degrees();
            Some(Streak {
                middle: Vec3::new(front.x, rock.top() - high * 0.5, front.z),
                orientation: Vec3::new(0.0, yaw, 0.0),
                size: Vec3::new(wide, high, deep),
                picture: DAMP_PICTURE,
                transparency: 0.1 + 0.25 * r(4.0),
            })
        })
        .collect()
}

/// The thin stains from the cracks.
fn stains(rocks: &[CoastRock]) -> Vec<Streak> {
    rocks
        .iter()
        .filter(|rock| matches!(rock.place, RockPlace::Top | RockPlace::Lower) && rock.size.y > 2.0)
        .filter_map(|rock| {
            let seed = rock.middle.x * 0.517 + rock.middle.y * 1.913 + rock.middle.z * 0.271;
            let r = |salt: f32| hash(seed + salt * 3.7);
            if r(0.0) > STREAK_SHARE {
                return None;
            }
            let facing = Vec3::new(rock.facing.x, 0.0, rock.facing.y);
            let across = Vec3::new(-rock.facing.y, 0.0, rock.facing.x);
            let wide = rock.size.x * (0.5 + 0.45 * r(1.0));
            let high = rock.size.y * (0.55 + 0.6 * r(2.0));
            let deep = 4.0 + rock.size.y * 0.25;
            let front = rock.middle
                + facing * (rock.size.z * 0.5)
                + across * (r(3.0) - 0.5) * (rock.size.x - wide);
            let yaw = (-rock.facing.x).atan2(-rock.facing.y).to_degrees();
            let rust = r(4.0) < 0.33;
            Some(Streak {
                middle: Vec3::new(front.x, rock.top() - high * 0.5, front.z),
                orientation: Vec3::new(0.0, yaw, 0.0),
                size: Vec3::new(wide, high, deep),
                picture: usize::from(rust) * 2 + usize::from(r(5.0) < 0.5),
                transparency: 0.15 + 0.35 * r(6.0),
            })
        })
        .collect()
}

/// Streak picture `index` ([`STREAK_PICTURES`]): its width, height and
/// RGBA pixels, row by row from the top: thin stains of uneven width
/// running down from its top edge and fading out, darkest along the top.
pub fn streak_picture(index: usize) -> (u32, u32, Vec<[u8; 4]>) {
    let (w, h) = (128u32, 256u32);
    if index == DAMP_PICTURE {
        return damp_picture(w, h);
    }
    let rust = index >= 2;
    let colour = if rust {
        [118u8, 62, 28]
    } else {
        [38u8, 35, 32]
    };
    let seed = index as f32 * 17.3 + 1.0;
    let lines: Vec<(f32, f32, f32, f32)> = (0..9)
        .map(|i| {
            let r = |salt: f32| hash(seed + i as f32 * 5.1 + salt);
            // Across (0 to 1), width (in pixels), length (share of the
            // height) and strength.
            (
                0.08 + 0.84 * r(0.1),
                2.0 + 9.0 * r(0.2),
                0.3 + 0.7 * r(0.3),
                0.5 + 0.5 * r(0.4),
            )
        })
        .collect();
    let mut pixels = vec![[colour[0], colour[1], colour[2], 0u8]; (w * h) as usize];
    for y in 0..h {
        let down = y as f32 / h as f32;
        for x in 0..w {
            let mut alpha = 0.0f32;
            for &(at, width, length, strength) in &lines {
                // Wandering a little as it runs down.
                let middle = at * w as f32 + 4.0 * (down * 9.0 + at * 20.0).sin();
                let spread = width * (1.0 + down * 0.8);
                let across = ((x as f32 - middle) / spread).abs();
                if across < 1.0 && down < length {
                    let fade = (1.0 - down / length).powf(1.5);
                    alpha = alpha.max(strength * fade * (1.0 - across * across));
                }
            }
            // Darkest along the crack it runs from.
            alpha = alpha.max(0.8 * (1.0 - down / 0.06).max(0.0));
            pixels[(y * w + x) as usize][3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    (w, h, pixels)
}

/// The damp wash ([`DAMP_PICTURE`]): three to five wide soft bands of
/// dark from the top edge, each fading out at its own length, wandering a
/// little, with soft edges and no hard lines.
fn damp_picture(w: u32, h: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let colour = [30u8, 29, 27];
    let bands: Vec<(f32, f32, f32, f32)> = (0..5)
        .map(|i| {
            let r = |salt: f32| hash(91.7 + i as f32 * 7.3 + salt);
            // Across (0 to 1), half width (share of the width), length
            // (share of the height) and strength.
            (
                0.1 + 0.8 * r(0.1),
                0.08 + 0.14 * r(0.2),
                0.45 + 0.55 * r(0.3),
                0.5 + 0.35 * r(0.4),
            )
        })
        .collect();
    let mut pixels = vec![[colour[0], colour[1], colour[2], 0u8]; (w * h) as usize];
    for y in 0..h {
        let down = y as f32 / h as f32;
        for x in 0..w {
            let at = x as f32 / w as f32;
            let mut alpha = 0.0f32;
            for &(middle, half, length, strength) in &bands {
                let middle = middle + 0.03 * (down * 7.0 + middle * 13.0).sin();
                let across = ((at - middle) / (half * (1.0 + 0.5 * down))).abs();
                if across < 1.0 && down < length {
                    let fade = (1.0 - down / length).powf(1.2);
                    let edge = 1.0 - across * across;
                    alpha = alpha.max(strength * fade * edge * edge);
                }
            }
            // Fading in over the top few pixels: no hard edge along the top.
            alpha *= (down / 0.03).min(1.0);
            pixels[(y * w + x) as usize][3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    (w, h, pixels)
}

#[cfg(test)]
#[path = "cliff_face_tests.rs"]
mod tests;
