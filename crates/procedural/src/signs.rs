//! A **RoadSign** makes a road sign standing where it is: its plates
//! (thin aluminium, corners rounded, faces of retroreflective sheeting
//! drawn by `signs/faces.rs`), bolted to a punched U-channel, a
//! perforated square tube, a round pipe (in band clamps) or a wooden post,
//! or street name blades in brackets on the post's top.
//!
//! The sign's box is its `Position`, `Orientation` and `Size`: its foot is
//! the bottom of the box, `Size.Y` how high its top stands, and `Size.X`
//! how big its plates are (2.18, the default, is each sign's conventional
//! road size). Its face looks along -Z (its front). The whole sign is one
//! MeshPart, `:runtime/sign<N>.glb`, made again when a setting changes.

pub(crate) mod canvas;
pub mod faces;
pub(crate) mod finish;

use crate::{
    NEXT_MODEL, Outcome, add_result, orientation_from_rotation, rotation_from_orientation, v3,
    vector3,
};
use axcenity_assets::{AlphaMode, Assets, Model, ModelMaterial, Primitive};
use axcenity_core::{InstanceId, Material, Value, World};
use faces::{Face, Kind, Plaque, Spec};
use glam::{Vec2, Vec3};
use std::sync::Arc;

/// One inch in units (a unit is 0.35 m).
pub const INCH: f32 = 0.0254 / 0.35;

/// Each sign's conventional size, the `Size.X` that draws it as the sign
/// book does: a 30 inch sign's width.
pub const CONVENTIONAL_WIDTH: f32 = 30.0 * INCH;

/// How thick a plate is: 0.080 in aluminium.
const PLATE: f32 = 0.08;

/// How far a copy of galvanized steel's spangle reaches: four inches.
const TILE: f32 = 4.0 * INCH;

/// What holds a sign up (`Post`, `Enum.RoadSignPost`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Post {
    /// A 3 lb/ft galvanized U-channel, punched 3/8 in every inch.
    UChannel,
    /// A 2 in perforated square tube in a ground sleeve (breakaway).
    SquareTube,
    /// A 2-3/8 in galvanized pipe, the plates in band clamps.
    RoundPipe,
    /// A 4x4 treated wooden post.
    Wood,
    /// None: just the plates (to hang on something else).
    None,
}

impl Post {
    fn named(name: &str) -> Post {
        match name {
            "SquareTube" => Post::SquareTube,
            "RoundPipe" => Post::RoundPipe,
            "Wood" => Post::Wood,
            "None" => Post::None,
            _ => Post::UChannel,
        }
    }

    /// Half its width, inches.
    fn half_width(self) -> f32 {
        match self {
            Post::UChannel => 1.25,
            Post::SquareTube => 1.0,
            Post::RoundPipe => 1.19,
            Post::Wood => 1.75,
            Post::None => 0.0,
        }
    }

    /// How far its back is from its middle, inches: where the nuts sit.
    fn back(self) -> f32 {
        match self {
            Post::UChannel => 1.18,
            Post::SquareTube => 1.0,
            Post::RoundPipe => 1.19,
            Post::Wood => 1.75,
            Post::None => 0.0,
        }
    }

    /// How far its front is from its middle, inches: where the plates'
    /// backs sit.
    fn front(self) -> f32 {
        match self {
            Post::UChannel => 0.07,
            Post::SquareTube => 1.0,
            // The clamp brackets stand the plates off the pipe.
            Post::RoundPipe => 1.19 + 0.75,
            Post::Wood => 1.75,
            Post::None => 0.0,
        }
    }
}

/// A RoadSign's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SignSettings {
    pub spec: Spec,
    pub post: Post,
    /// How bright its sheeting shines back at headlights, 0 to 1.
    pub reflectivity: f32,
    /// Its plates' size against the conventional one.
    pub scale: f32,
    /// How high its top stands above its foot, units.
    pub height: f32,
}

impl SignSettings {
    pub fn of(instance: &axcenity_core::Instance) -> SignSettings {
        let item = |name: &str| match instance.property(name) {
            Some(Value::EnumItem(item)) => item.item.clone(),
            _ => String::new(),
        };
        let text = |name: &str| {
            instance
                .property(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let size = instance
            .property("Size")
            .and_then(Value::as_vector3)
            .map_or(Vec3::new(CONVENTIONAL_WIDTH, 8.3, 0.4), v3);
        SignSettings {
            spec: Spec {
                kind: Kind::named(&item("Sign")),
                text: text("Text"),
                cross_street: text("CrossStreet"),
                left: item("Direction") == "Left",
                plaque: Plaque::named(&item("Plaque")),
                plaque_text: text("PlaqueText"),
                fluorescent: instance.property("Fluorescent") != Some(&Value::Bool(false)),
            },
            post: Post::named(&item("Post")),
            reflectivity: instance
                .property("Reflectivity")
                .and_then(Value::as_number)
                .unwrap_or(1.0)
                .clamp(0.0, 1.0) as f32,
            scale: (size.x / CONVENTIONAL_WIDTH).clamp(0.25, 4.0),
            height: size.y.max(0.1),
        }
    }
}

/// A RoadSign's sign: one MeshPart named Sign.
pub(crate) fn make_sign(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let Some(instance) = world.get(id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let settings = SignSettings::of(instance);
    let position = instance
        .property("Position")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ZERO, v3);
    let orientation = instance
        .property("Orientation")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ZERO, v3);
    let can_collide = instance
        .property("CanCollide")
        .cloned()
        .unwrap_or(Value::Bool(true));
    let name = instance.name().to_owned();
    let model = match sign_model(&settings) {
        Ok(model) => model,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The RoadSign `{name}` can't be made: {why}.")),
            );
        }
    };
    let turn = rotation_from_orientation(orientation);
    // The model's foot is its origin; the box's middle is half way up.
    let foot = Vec3::new(0.0, settings.height / 2.0, 0.0);
    let center = position + turn * (Vec3::from(model.center) - foot);
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/sign{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    assets.insert(&model_id, model);
    let properties = vec![
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(model_id.clone())),
        ("Position", Value::Vector3(vector3(center))),
        (
            "Orientation",
            Value::Vector3(orientation_from_rotation(turn)),
        ),
        ("Size", Value::Vector3(vector3(size))),
        ("Material", Value::Material(Material::Metal)),
        ("CanCollide", can_collide),
    ];
    let results = add_result(world, id, "Sign", properties)
        .into_iter()
        .collect();
    (results, vec![model_id], None)
}

/// Triangles being gathered for one material.
#[derive(Default)]
pub(crate) struct Mesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Mesh {
    pub(crate) fn corner(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.uvs.push(uv);
        self.positions.len() as u32 - 1
    }

    /// A flat polygon (convex, or star-shaped round its first point's
    /// middle), its corners anticlockwise seen from the side `n` faces.
    pub(crate) fn polygon(&mut self, points: &[Vec3], n: Vec3, uvs: &[[f32; 2]]) {
        let first = self.positions.len() as u32;
        for (&p, &uv) in points.iter().zip(uvs) {
            self.corner(p, n, uv);
        }
        // A fan from the middle copes with a shield's dip.
        let count = points.len() as u32;
        let middle = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let mid_uv = {
            let sum = uvs
                .iter()
                .fold([0.0, 0.0], |s, uv| [s[0] + uv[0], s[1] + uv[1]]);
            [sum[0] / count as f32, sum[1] / count as f32]
        };
        let m = self.corner(middle, n, mid_uv);
        for i in 0..count {
            self.indices.extend([m, first + i, first + (i + 1) % count]);
        }
    }

    /// A box round `center`, its axes `axes` (right-handed), `half` along
    /// each; texture coordinates in inches.
    pub(crate) fn cuboid(&mut self, center: Vec3, axes: [Vec3; 3], half: [f32; 3]) {
        for (axis, sign) in [
            (0, 1.0),
            (0, -1.0),
            (1, 1.0),
            (1, -1.0),
            (2, 1.0),
            (2, -1.0),
        ] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let n = axes[axis] * sign;
            let corners: Vec<(f32, f32)> = if sign > 0.0 {
                vec![(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            } else {
                vec![(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)]
            };
            let base = self.positions.len() as u32;
            for (a, b) in corners {
                let p = center + n * half[axis] + axes[u] * (a * half[u]) + axes[v] * (b * half[v]);
                self.corner(p, n, [a * half[u] / TILE, b * half[v] / TILE]);
            }
            self.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// A round bar from `from` to `to`, `radius` thick, `sides` round,
    /// its ends closed.
    pub(crate) fn bar(&mut self, from: Vec3, to: Vec3, radius: f32, sides: u32) {
        let along = (to - from).normalize_or_zero();
        if along == Vec3::ZERO {
            return;
        }
        let a = along.any_orthonormal_vector();
        let b = along.cross(a);
        let ring = |i: u32| {
            let t = i as f32 / sides as f32 * std::f32::consts::TAU;
            a * t.cos() + b * t.sin()
        };
        let base = self.positions.len() as u32;
        let round = std::f32::consts::TAU * radius / TILE;
        for i in 0..=sides {
            let n = ring(i);
            let u = i as f32 / sides as f32 * round;
            self.corner(from + n * radius, n, [u, 0.0]);
            self.corner(to + n * radius, n, [u, (to - from).length() / TILE]);
        }
        for i in 0..sides {
            let (p, q) = (base + 2 * i, base + 2 * i + 2);
            self.indices.extend([p, q, q + 1, p, q + 1, p + 1]);
        }
        for (end, n) in [(to, along), (from, -along)] {
            let mut points: Vec<Vec3> = (0..sides).map(|i| end + ring(i) * radius).collect();
            if n.dot(along) < 0.0 {
                points.reverse();
            }
            let uvs = vec![[0.0, 0.0]; points.len()];
            self.polygon(&points, n, &uvs);
        }
    }

    /// An upright box round `center`, `half` along each axis, its sides'
    /// texture running up it (a wooden post's grain), a copy every four
    /// units.
    pub(crate) fn upright(&mut self, center: Vec3, half: Vec3) {
        let per = 1.0 / 4.0;
        for (n, across) in [
            (Vec3::X, Vec3::Z),
            (-Vec3::X, -Vec3::Z),
            (Vec3::Z, -Vec3::X),
            (-Vec3::Z, Vec3::X),
        ] {
            let mid = center + n * half.dot(n.abs());
            let reach = half.dot(across.abs());
            // Anticlockwise from outside: across, then up.
            let corners = [
                mid - across * reach - Vec3::Y * half.y,
                mid + across * reach - Vec3::Y * half.y,
                mid + across * reach + Vec3::Y * half.y,
                mid - across * reach + Vec3::Y * half.y,
            ];
            let base = self.positions.len() as u32;
            let start = center.dot(across) * per;
            for (k, p) in corners.into_iter().enumerate() {
                let u = start
                    + if k == 1 || k == 2 {
                        2.0 * reach * per
                    } else {
                        0.0
                    };
                self.corner(p, n, [u, -(p.y * per)]);
            }
            if across.cross(Vec3::Y).dot(n) > 0.0 {
                self.indices
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                self.indices
                    .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
        for (y, n) in [(half.y, Vec3::Y), (-half.y, -Vec3::Y)] {
            let mut points = vec![
                center + Vec3::new(-half.x, y, -half.z),
                center + Vec3::new(-half.x, y, half.z),
                center + Vec3::new(half.x, y, half.z),
                center + Vec3::new(half.x, y, -half.z),
            ];
            if n.y < 0.0 {
                points.reverse();
            }
            let uvs: Vec<[f32; 2]> = points.iter().map(|p| [p.x * per, p.z * per]).collect();
            self.polygon(&points, n, &uvs);
        }
    }

    pub(crate) fn positions_len(&self) -> u32 {
        self.positions.len() as u32
    }

    pub(crate) fn push_indices(&mut self, indices: impl IntoIterator<Item = u32>) {
        self.indices.extend(indices);
    }

    /// Adds `other`'s triangles, every corner `scale` times as far from
    /// the origin.
    pub(crate) fn append_scaled(&mut self, other: Mesh, scale: f32) {
        let base = self.positions.len() as u32;
        self.positions
            .extend(other.positions.into_iter().map(|p| p.map(|c| c * scale)));
        self.normals.extend(other.normals);
        self.uvs.extend(other.uvs);
        self.indices
            .extend(other.indices.into_iter().map(|i| i + base));
    }

    /// Gives every corner new texture coordinates from where it is (a
    /// worn finish laid on by height).
    pub(crate) fn remap_uvs(&mut self, by: impl Fn(Vec3) -> [f32; 2]) {
        for (uv, &p) in self.uvs.iter_mut().zip(&self.positions) {
            *uv = by(Vec3::from(p));
        }
    }

    pub(crate) fn primitive(self, material: ModelMaterial) -> Option<Primitive> {
        (!self.indices.is_empty()).then(|| {
            Primitive::new(
                self.positions,
                self.normals,
                self.uvs,
                self.indices,
                material,
            )
        })
    }
}

/// Where a plate's own points (inches) are in the model: its frame.
struct PlateFrame {
    /// Toward whoever reads it.
    normal: Vec3,
    /// The reader's right.
    right: Vec3,
    /// The plate's middle on its back.
    back: Vec3,
    turn: f32,
    scale: f32,
}

impl PlateFrame {
    fn at(&self, p: Vec2, out: f32) -> Vec3 {
        let p = Vec2::from_angle(self.turn).rotate(p) * self.scale * INCH;
        self.back + self.right * p.x + Vec3::Y * p.y + self.normal * (out * self.scale * INCH)
    }
}

/// The sign's model, its foot at the origin, its face toward -Z.
pub(crate) fn sign_model(settings: &SignSettings) -> Result<Model, String> {
    let stack = faces::stack(&settings.spec);
    let scale = settings.scale;
    let top = settings.height;
    let post = settings.post;
    let mut faces: Vec<(Arc<Face>, Mesh)> = Vec::new();
    let mut backs = Mesh::default();
    let mut hardware = Mesh::default();
    let mut pieces: Vec<Vec<[f32; 3]>> = Vec::new();
    let on_top = stack.brackets.is_some();
    // Inches from the post's middle to the plates' backs.
    let standoff = if on_top {
        -PLATE / 2.0
    } else {
        post.front() / scale
    };
    for plate in &stack.plates {
        let (normal, right) = if plate.quarter {
            (-Vec3::X, Vec3::Z)
        } else {
            (-Vec3::Z, -Vec3::X)
        };
        let middle =
            Vec3::Y * (top + plate.at.y * scale * INCH) + right * (plate.at.x * scale * INCH);
        let frame = PlateFrame {
            normal,
            right,
            back: middle + normal * ((standoff + plate.forward) * scale * INCH),
            turn: plate.turn,
            scale,
        };
        let face = &plate.face;
        let mesh = match faces.iter_mut().find(|(f, _)| Arc::ptr_eq(f, face)) {
            Some((_, mesh)) => mesh,
            None => {
                faces.push((face.clone(), Mesh::default()));
                &mut faces.last_mut().expect("just pushed").1
            }
        };
        add_plate(mesh, &mut backs, face, &frame);
        let mut hull = Vec::new();
        for &p in &face.outline {
            hull.push(frame.at(p, 0.0).to_array());
            hull.push(frame.at(p, PLATE).to_array());
        }
        pieces.push(hull);
        if post != Post::None && !on_top {
            for &bolt in &face.bolts {
                add_bolt(&mut hardware, &frame, bolt);
                if post == Post::RoundPipe {
                    add_clamp(&mut hardware, &frame, bolt, scale);
                } else if !plate.quarter {
                    // Its nut on the post's back.
                    let behind = (post.front() + post.back()) / scale + plate.forward;
                    add_nut(&mut hardware, &frame, bolt, behind);
                }
            }
        }
    }
    let post_top = top + stack.post_top * scale * INCH;
    let mut steel = Mesh::default();
    let mut punched = Mesh::default();
    let mut wood = Mesh::default();
    if post != Post::None && post_top > 0.0 {
        let bury = 0.3;
        add_post(post, -bury, post_top, &mut steel, &mut punched, &mut wood);
        let half = post.half_width() * INCH;
        pieces.push(box_points(
            Vec3::new(0.0, (post_top - bury) / 2.0, 0.0),
            Vec3::new(half, (post_top + bury) / 2.0, half),
        ));
        if let Some(brackets) = &stack.brackets {
            for &y in brackets {
                add_bracket(&mut hardware, top + y * scale * INCH, scale);
            }
        }
    }
    let mut primitives = Vec::new();
    for (face, mesh) in faces {
        primitives.extend(mesh.primitive(face_material(&face, settings.reflectivity)));
    }
    primitives.extend(backs.primitive(aluminium()));
    primitives.extend(hardware.primitive(galvanized()));
    primitives.extend(steel.primitive(galvanized()));
    primitives.extend(punched.primitive(punched_steel(post)));
    primitives.extend(wood.primitive(treated_wood()));
    Model::from_primitives_with_copies(primitives, pieces).map_err(|err| format!("{err:?}"))
}

/// A sign's plates alone, at their real size, for hardware that carries a
/// sign of its own (the rail crossing signal's crossbuck): their backs on
/// a plane facing -Z, the stack's top middle at `top` (units). Each face's
/// triangles in its sheeting, then the bare backs and edges in aluminium.
pub(crate) fn plates_alone(
    stack: &faces::Stack,
    reflectivity: f32,
    top: Vec3,
) -> Vec<(ModelMaterial, axcenity_mesh_edit::profile::Body)> {
    let mut faces: Vec<(Arc<Face>, Mesh)> = Vec::new();
    let mut backs = Mesh::default();
    for plate in &stack.plates {
        let (normal, right) = (-Vec3::Z, -Vec3::X);
        let frame = PlateFrame {
            normal,
            right,
            back: top
                + Vec3::Y * (plate.at.y * INCH)
                + right * (plate.at.x * INCH)
                + normal * (plate.forward * INCH),
            turn: plate.turn,
            scale: 1.0,
        };
        let face = &plate.face;
        let mesh = match faces.iter_mut().find(|(f, _)| Arc::ptr_eq(f, face)) {
            Some((_, mesh)) => mesh,
            None => {
                faces.push((face.clone(), Mesh::default()));
                &mut faces.last_mut().expect("just pushed").1
            }
        };
        add_plate(mesh, &mut backs, face, &frame);
    }
    let body = |mesh: Mesh| axcenity_mesh_edit::profile::Body {
        positions: mesh.positions,
        normals: mesh.normals,
        uvs: mesh.uvs,
        indices: mesh.indices,
        pieces: Vec::new(),
    };
    let mut out: Vec<_> = faces
        .into_iter()
        .map(|(face, mesh)| (face_material(&face, reflectivity), body(mesh)))
        .collect();
    out.push((aluminium(), body(backs)));
    out
}

/// A plate: its face (and back, when printed both sides) in `face`'s
/// mesh, its bare back and edge in `backs`.
fn add_plate(mesh: &mut Mesh, backs: &mut Mesh, face: &Face, frame: &PlateFrame) {
    let outline = &face.outline;
    let front: Vec<Vec3> = outline.iter().map(|&p| frame.at(p, PLATE)).collect();
    let uvs: Vec<[f32; 2]> = outline.iter().map(|&p| face.uv.at(p)).collect();
    mesh.polygon(&front, frame.normal, &uvs);
    // The back, seen from behind: the outline the other way round.
    let back: Vec<Vec3> = outline.iter().rev().map(|&p| frame.at(p, 0.0)).collect();
    if face.two_faced {
        // Read the right way round from behind: mirrored.
        let uvs: Vec<[f32; 2]> = outline
            .iter()
            .rev()
            .map(|&p| face.uv.at(Vec2::new(-p.x, p.y)))
            .collect();
        mesh.polygon(&back, -frame.normal, &uvs);
    } else {
        let uvs: Vec<[f32; 2]> = outline
            .iter()
            .rev()
            .map(|&p| [p.x / 12.0, p.y / 12.0])
            .collect();
        backs.polygon(&back, -frame.normal, &uvs);
    }
    // The edge.
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let side = (b - a).perp().normalize_or_zero();
        // Outward, in the model: the outline runs anticlockwise.
        let out = (frame.at(a - side, 0.0) - frame.at(a, 0.0)).normalize_or_zero();
        let base = backs.positions.len() as u32;
        for (p, depth) in [(a, 0.0), (b, 0.0), (b, PLATE), (a, PLATE)] {
            backs.corner(frame.at(p, depth), out, [0.0, 0.0]);
        }
        backs
            .indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// A button head bolt and its washer on the plate's face at `at`.
fn add_bolt(mesh: &mut Mesh, frame: &PlateFrame, at: Vec2) {
    let s = frame.scale.sqrt() * INCH;
    let face = frame.at(at, PLATE);
    let n = frame.normal;
    mesh.bar(face, face + n * (0.06 * s), 0.5 * s, 12);
    mesh.bar(face + n * (0.06 * s), face + n * (0.22 * s), 0.3 * s, 8);
}

/// A hex nut `behind` inches behind the plate's back at `at`.
fn add_nut(mesh: &mut Mesh, frame: &PlateFrame, at: Vec2, behind: f32) {
    let s = frame.scale.sqrt() * INCH;
    let back = frame.at(at, -behind);
    mesh.bar(back, back - frame.normal * (0.28 * s), 0.29 * s, 6);
    // The bolt's end through it.
    mesh.bar(back, back - frame.normal * (0.45 * s), 0.15 * s, 6);
}

/// A band clamp round the pipe behind the bolt at `at`: the band, its
/// two ears behind the pipe drawn together by a bolt, and the bracket out
/// to the plate.
fn add_clamp(mesh: &mut Mesh, frame: &PlateFrame, at: Vec2, scale: f32) {
    let y = frame.at(at, 0.0).y;
    let r = 1.19 * INCH;
    let band = 0.6 * INCH;
    mesh.bar(
        Vec3::new(0.0, y - band, 0.0),
        Vec3::new(0.0, y + band, 0.0),
        r + 0.1 * INCH,
        20,
    );
    // The ears and their bolt, behind the pipe.
    let back = -frame.normal;
    for side in [-1.0, 1.0] {
        let ear = back * (r + 0.4 * INCH) + frame.right * (side * 0.32 * INCH) + Vec3::Y * y;
        mesh.cuboid(
            ear,
            [frame.right, Vec3::Y, frame.normal],
            [0.07 * INCH, band, 0.45 * INCH],
        );
    }
    let bolt = back * (r + 0.55 * INCH) + Vec3::Y * y;
    mesh.bar(
        bolt - frame.right * (0.75 * INCH),
        bolt + frame.right * (0.75 * INCH),
        0.16 * INCH,
        8,
    );
    for side in [-1.0, 1.0] {
        let head = bolt + frame.right * (side * 0.45 * INCH);
        mesh.bar(
            head,
            head + frame.right * (side * 0.25 * INCH),
            0.28 * INCH,
            6,
        );
    }
    // The bracket from the band out to the plate's back.
    let depth = 0.75 / scale;
    let middle = frame.at(at, -depth / 2.0);
    mesh.cuboid(
        middle,
        [frame.right, Vec3::Y, frame.normal],
        [0.8 * INCH, band, depth * scale * INCH / 2.0 + 0.1 * INCH],
    );
}

/// A street name bracket on the post's top (or between blades): a cast
/// cap with its set screws, its middle `y` units up.
fn add_bracket(mesh: &mut Mesh, y: f32, scale: f32) {
    let s = scale.sqrt() * INCH;
    mesh.cuboid(
        Vec3::new(0.0, y, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [1.4 * s, 1.0 * s, 1.4 * s],
    );
    // The slots the blades sit in.
    for (axis, other) in [(Vec3::X, Vec3::Z), (Vec3::Z, -Vec3::X)] {
        mesh.cuboid(
            Vec3::new(0.0, y, 0.0),
            [axis, Vec3::Y, other],
            [2.6 * s, 1.0 * s, 0.35 * s],
        );
    }
}

/// The post from `bottom` to `top` (units).
fn add_post(
    post: Post,
    bottom: f32,
    top: f32,
    steel: &mut Mesh,
    punched: &mut Mesh,
    wood: &mut Mesh,
) {
    let mid = (bottom + top) / 2.0;
    let half_h = (top - bottom) / 2.0;
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let at = |x: f32, z: f32| Vec3::new(x * INCH, mid, z * INCH);
    match post {
        Post::UChannel => {
            // The web (punched) toward the sign, flanges and lips behind.
            let t = 0.135;
            add_punched_wall(punched, at(0.0, 0.0), Vec3::X, 0.68, t, bottom, top);
            for side in [-1.0, 1.0] {
                steel.cuboid(
                    at(side * (0.68 + t / 2.0), 0.55),
                    axes,
                    [t / 2.0 * INCH, half_h, 0.62 * INCH],
                );
                steel.cuboid(
                    at(side * (0.68 + t + 0.3), 1.1),
                    axes,
                    [0.3 * INCH, half_h, t / 2.0 * INCH],
                );
            }
        }
        Post::SquareTube => {
            for (normal, right) in [
                (-Vec3::Z, Vec3::X),
                (Vec3::Z, Vec3::X),
                (-Vec3::X, Vec3::Z),
                (Vec3::X, Vec3::Z),
            ] {
                add_punched_wall(
                    punched,
                    Vec3::new(0.0, mid, 0.0) + normal * (0.95 * INCH),
                    right,
                    1.0,
                    0.1,
                    bottom,
                    top,
                );
            }
            // The cap, and the sleeve it stands in.
            steel.cuboid(
                Vec3::new(0.0, top, 0.0),
                axes,
                [1.02 * INCH, 0.05 * INCH, 1.02 * INCH],
            );
            let sleeve_top = 4.0 * INCH;
            steel.cuboid(
                Vec3::new(0.0, (bottom + sleeve_top) / 2.0, 0.0),
                axes,
                [1.13 * INCH, (sleeve_top - bottom) / 2.0, 1.13 * INCH],
            );
        }
        Post::RoundPipe => {
            steel.bar(
                Vec3::new(0.0, bottom, 0.0),
                Vec3::new(0.0, top, 0.0),
                1.19 * INCH,
                16,
            );
            steel.bar(
                Vec3::new(0.0, top, 0.0),
                Vec3::new(0.0, top + 0.4 * INCH, 0.0),
                1.3 * INCH,
                16,
            );
        }
        Post::Wood => {
            wood.upright(
                Vec3::new(0.0, mid, 0.0),
                Vec3::new(1.75 * INCH, half_h, 1.75 * INCH),
            );
        }
        Post::None => {}
    }
}

/// A punched wall `half` inches either side of `middle` along `right`,
/// `thick` inches deep: both its faces cut out where the holes are.
fn add_punched_wall(
    mesh: &mut Mesh,
    middle: Vec3,
    right: Vec3,
    half: f32,
    thick: f32,
    bottom: f32,
    top: f32,
) {
    let normal = right.cross(Vec3::Y);
    let tall = (top - bottom) / INCH;
    for side in [1.0f32, -1.0] {
        let n = normal * side;
        let face = middle + n * (thick / 2.0 * INCH);
        let (l, r) = (face - right * (half * INCH), face + right * (half * INCH));
        let (b, t) = (Vec3::Y * (bottom - middle.y), Vec3::Y * (top - middle.y));
        let corners = [l + b, r + b, r + t, l + t];
        let uvs = [[0.0, tall], [1.0, tall], [1.0, 0.0], [0.0, 0.0]];
        let base = mesh.positions.len() as u32;
        for (p, uv) in corners.into_iter().zip(uvs) {
            mesh.corner(p, n, uv);
        }
        // Anticlockwise seen from the side it faces.
        if right.cross(Vec3::Y).dot(n) > 0.0 {
            mesh.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            mesh.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
}

fn box_points(center: Vec3, half: Vec3) -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(8);
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                out.push((center + half * Vec3::new(x, y, z)).to_array());
            }
        }
    }
    out
}

/// A face's sheeting: its picture, shining back at headlights.
pub(crate) fn face_material(face: &Face, reflectivity: f32) -> ModelMaterial {
    ModelMaterial {
        name: "RoadSignSheeting".to_owned(),
        base_color: [1.0; 4],
        metalness: 0.0,
        roughness: 0.42,
        base_color_texture: Some(face.image.clone()),
        retroreflection: reflectivity,
        ..ModelMaterial::default()
    }
}

/// Mill finish aluminium, brushed: a plate's back and edge.
pub(crate) fn aluminium() -> ModelMaterial {
    ModelMaterial {
        name: "RoadSignAluminium".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(finish::aluminium_back()),
        metalness: 1.0,
        roughness: 0.4,
        ..ModelMaterial::default()
    }
}

/// Hot-dip galvanized steel, its spangle showing: posts, bolts, clamps.
pub(crate) fn galvanized() -> ModelMaterial {
    ModelMaterial {
        name: "RoadSignGalvanized".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(finish::galvanized()),
        metalness: 1.0,
        roughness: 0.5,
        ..ModelMaterial::default()
    }
}

/// A punched post's walls: galvanized, the holes cut out.
fn punched_steel(post: Post) -> ModelMaterial {
    ModelMaterial {
        name: "RoadSignPunched".to_owned(),
        base_color_texture: Some(finish::punched(post == Post::SquareTube)),
        alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
        double_sided: true,
        ..galvanized()
    }
}

/// Treated pine, weathered.
pub(crate) fn treated_wood() -> ModelMaterial {
    crate::sketch::material_look(Material::Wood, axcenity_core::Color3::new(0.43, 0.37, 0.29))
}
