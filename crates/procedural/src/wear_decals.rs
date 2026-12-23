//! The built-in wear decals: cracks, a patched pothole, worn lane paint,
//! tyre marks, an oil stain, gravel and leaves along a curb, and a worn
//! dirt trail, each a projected decal with a colour picture, a normal map,
//! a roughness map and a height map (`assets/decals/README.md`).
//!
//! This is the plain data about them (names, files, real sizes, how each
//! lies), so the editor's Insert menu and Scatter palette and the road
//! generator place them the same way. The editor writes their files into a
//! project (`app/wear_decals.rs`); everything here only names them.

use axcenity_core::{Color3, Value, Vector3};
use glam::{Mat3, Quat, Vec3};

use crate::orientation_from_rotation;
use crate::rng::Rng;

/// Where a project keeps the wear decals' maps.
pub const WEAR_DECAL_FOLDER: &str = "assets/decals";

/// Units in a metre (1 unit = 0.35 m).
const UNITS_A_METRE: f32 = 1.0 / 0.35;

/// One of the built-in wear decals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WearDecal {
    AsphaltCracks,
    ConcreteCracks,
    PatchedPothole,
    WornLanePaint,
    /// The same maps as [`WearDecal::WornLanePaint`], tinted yellow.
    WornYellowLine,
    TireMarks,
    OilStain,
    CurbGravel,
    CurbLeaves,
    DirtTrail,
}

/// The four maps of a wear decal, as paths in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WearDecalFiles {
    /// sRGB colour, with where it shows in alpha (`Texture`).
    pub color: String,
    /// OpenGL normal map (`NormalMap`).
    pub normal: String,
    /// Roughness in red (`RoughnessMap`).
    pub roughness: String,
    /// Height in red, light at the surface (`HeightMap`).
    pub height: String,
}

impl WearDecalFiles {
    /// The paths, in the order color, normal, roughness, height.
    pub fn all(&self) -> [&str; 4] {
        [&self.color, &self.normal, &self.roughness, &self.height]
    }
}

impl WearDecal {
    pub const ALL: [WearDecal; 10] = [
        WearDecal::AsphaltCracks,
        WearDecal::ConcreteCracks,
        WearDecal::PatchedPothole,
        WearDecal::WornLanePaint,
        WearDecal::WornYellowLine,
        WearDecal::TireMarks,
        WearDecal::OilStain,
        WearDecal::CurbGravel,
        WearDecal::CurbLeaves,
        WearDecal::DirtTrail,
    ];

    /// The name a placed decal gets, such as `AsphaltCracks`.
    pub fn name(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => "AsphaltCracks",
            WearDecal::ConcreteCracks => "ConcreteCracks",
            WearDecal::PatchedPothole => "PatchedPothole",
            WearDecal::WornLanePaint => "WornLanePaint",
            WearDecal::WornYellowLine => "WornYellowLine",
            WearDecal::TireMarks => "TireMarks",
            WearDecal::OilStain => "OilStain",
            WearDecal::CurbGravel => "CurbGravel",
            WearDecal::CurbLeaves => "CurbLeaves",
            WearDecal::DirtTrail => "DirtTrail",
        }
    }

    /// Its name in a menu.
    pub fn label(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => "Asphalt cracks",
            WearDecal::ConcreteCracks => "Concrete cracks",
            WearDecal::PatchedPothole => "Patched pothole",
            WearDecal::WornLanePaint => "Worn lane paint",
            WearDecal::WornYellowLine => "Worn yellow line",
            WearDecal::TireMarks => "Tire marks",
            WearDecal::OilStain => "Oil stain",
            WearDecal::CurbGravel => "Gravel along a curb",
            WearDecal::CurbLeaves => "Dirt and leaves along a curb",
            WearDecal::DirtTrail => "Worn dirt trail",
        }
    }

    /// What it is and how it lies, for a menu item's tip.
    pub fn description(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => {
                "A patch of alligator cracking with two long cracks through it, 3 m across: \
                 grooves with ravelled edges and grime along them."
            }
            WearDecal::ConcreteCracks => {
                "Long, branching cracks across a concrete slab, 3 m across, with small chips \
                 broken out of their edges."
            }
            WearDecal::PatchedPothole => {
                "A pothole filled with newer asphalt and sealed round with tar, 1.6 m long, \
                 with a small open pothole and cracks beside it."
            }
            WearDecal::WornLanePaint => {
                "A 3 m dash of white lane line 12 cm wide, worn off the asphalt's grains. Set \
                 its Color to tint it."
            }
            WearDecal::WornYellowLine => {
                "The worn lane line in yellow, for a centre line: a 3 m dash 12 cm wide."
            }
            WearDecal::TireMarks => {
                "A car's skid marks, two tyres 1.55 m apart, 4 m long along the decal's width."
            }
            WearDecal::OilStain => {
                "A dark oil stain 1.2 m across, glossy where it's fresh, with drops round it."
            }
            WearDecal::CurbGravel => {
                "Grit and gravel swept against a curb, 3 m long, thinning to single stones \
                 away from it. Its top edge goes against the curb."
            }
            WearDecal::CurbLeaves => {
                "Dirt washed against a curb with fallen leaves in it, 3 m long. Its top edge \
                 goes against the curb."
            }
            WearDecal::DirtTrail => {
                "A worn dirt trail 4 m long and about 85 cm wide, trodden lower in the middle, \
                 its edges breaking up into the ground."
            }
        }
    }

    /// The decal whose maps it uses (its own, but for the yellow line).
    fn maps_of(self) -> WearDecal {
        match self {
            WearDecal::WornYellowLine => WearDecal::WornLanePaint,
            other => other,
        }
    }

    /// Its maps' paths in the project, such as
    /// `assets/decals/AsphaltCracks_color.png`.
    pub fn files(self) -> WearDecalFiles {
        let stem = self.maps_of().name();
        let path = |suffix: &str| format!("{WEAR_DECAL_FOLDER}/{stem}_{suffix}");
        WearDecalFiles {
            color: path("color.png"),
            normal: path("normal.jpg"),
            roughness: path("roughness.jpg"),
            height: path("height.jpg"),
        }
    }

    /// The decal whose colour picture is at `path` (as [`files`](Self::files)
    /// names it), if any. The yellow line's picture is the lane paint's.
    pub fn from_picture(path: &str) -> Option<WearDecal> {
        WearDecal::ALL
            .into_iter()
            .find(|decal| decal.files().color == path)
    }

    /// Its real width and height in units: the picture's width runs along
    /// a road, a track or a curb, for those that lie along one.
    pub fn size(self) -> [f32; 2] {
        let metres = match self.maps_of() {
            WearDecal::AsphaltCracks | WearDecal::ConcreteCracks => [3.0, 3.0],
            WearDecal::PatchedPothole => [1.6, 1.2],
            WearDecal::WornLanePaint | WearDecal::WornYellowLine => [3.0, 0.375],
            WearDecal::TireMarks | WearDecal::DirtTrail => [4.0, 2.0],
            WearDecal::OilStain => [1.2, 1.2],
            WearDecal::CurbGravel | WearDecal::CurbLeaves => [3.0, 0.75],
        };
        metres.map(|m| m * UNITS_A_METRE)
    }

    /// Units its height map's darkest point lies below the surface (its
    /// `Depth`): how deep a crack, a patch or a trail's middle is.
    pub fn depth(self) -> f32 {
        let metres = match self.maps_of() {
            WearDecal::AsphaltCracks => 0.02,
            WearDecal::ConcreteCracks => 0.015,
            WearDecal::PatchedPothole => 0.03,
            WearDecal::CurbGravel => 0.012,
            WearDecal::CurbLeaves => 0.01,
            WearDecal::DirtTrail => 0.05,
            _ => 0.0,
        };
        metres * UNITS_A_METRE
    }

    /// Whether its picture's top edge goes against a curb (the box's +Y):
    /// what gathers along one.
    pub fn against_curb(self) -> bool {
        matches!(self, WearDecal::CurbGravel | WearDecal::CurbLeaves)
    }

    /// Whether its width is meant to run along a road or a path (so it
    /// shouldn't be turned at random): lines, tracks, curbs and trails.
    pub fn runs_along(self) -> bool {
        matches!(
            self,
            WearDecal::WornLanePaint
                | WearDecal::WornYellowLine
                | WearDecal::TireMarks
                | WearDecal::CurbGravel
                | WearDecal::CurbLeaves
                | WearDecal::DirtTrail
        )
    }

    /// Its tint (`Color`): white but for the yellow line.
    pub fn color(self) -> Color3 {
        match self {
            WearDecal::WornYellowLine => Color3::new(0.93, 0.72, 0.16),
            _ => Color3::new(1.0, 1.0, 1.0),
        }
    }

    /// How deep its box is, in units: 35% of its longer side, from 1 to 4
    /// (as the Scatter pane's decals), deep enough to follow a bumpy road
    /// without reaching a curb's top.
    pub fn box_depth(self) -> f32 {
        let [width, height] = self.size();
        (width.max(height) * 0.35).clamp(1.0, 4.0)
    }

    /// The ProjectedDecal properties that make it, but for where it is
    /// (`Position`, `Orientation`): its maps, size, tint and depth.
    /// `scale` multiplies its real size.
    pub fn properties(self, scale: f32) -> Vec<(&'static str, Value)> {
        let files = self.files();
        let [width, height] = self.size().map(|side| side * scale);
        let string = |path: String| Value::String(path);
        vec![
            ("Texture", string(files.color)),
            ("NormalMap", string(files.normal)),
            ("RoughnessMap", string(files.roughness)),
            ("HeightMap", string(files.height)),
            ("Color", Value::Color3(self.color())),
            (
                "Size",
                Value::Vector3(Vector3::new(width, height, self.box_depth())),
            ),
            ("Depth", Value::Number(f64::from(self.depth() * scale))),
        ]
    }
}

/// The `Orientation` (degrees) of a decal lying on a surface facing
/// `normal`: its front (-Z, the way its picture faces) is `normal`, and
/// its box's X runs along `width_along` (flattened onto the surface). Its
/// top edge (+Y) is then `-normal × width_along`. Seen from the front the
/// picture's right-hand side is its -X.
pub fn orientation_on(normal: Vec3, width_along: Vec3) -> Vector3 {
    let normal = normal.normalize_or(Vec3::Y);
    let x = (width_along - normal * width_along.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let z = -normal;
    let y = z.cross(x);
    orientation_from_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, z)))
}

/// What wears a stretch of road or path ([`wear_along`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wear {
    /// On the road's surface: mostly asphalt cracks, with pothole patches,
    /// tyre marks along the way and oil stains.
    Asphalt,
    /// Along both edges, against the curbs: gravel and leaves, their top
    /// edge to the curb.
    Gutter,
    /// A worn dirt trail down the middle, as wide as the path.
    Trail,
}

/// One wear decal [`wear_along`] places.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedWear {
    pub decal: WearDecal,
    /// The middle of its box, on the line's surface.
    pub position: Vec3,
    /// Degrees, as the `Orientation` property.
    pub orientation: Vector3,
    /// Its size against its real size.
    pub scale: f32,
}

impl PlacedWear {
    /// Every ProjectedDecal property that makes it.
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let mut properties = self.decal.properties(self.scale);
        let at = self.position;
        properties.push(("Position", Value::Vector3(Vector3::new(at.x, at.y, at.z))));
        properties.push(("Orientation", Value::Vector3(self.orientation)));
        properties
    }
}

/// The asphalt's mix: each decal and its weight.
const ASPHALT_MIX: [(WearDecal, f32); 4] = [
    (WearDecal::AsphaltCracks, 3.0),
    (WearDecal::PatchedPothole, 1.0),
    (WearDecal::TireMarks, 1.0),
    (WearDecal::OilStain, 1.5),
];

/// Units between the places [`Wear::Asphalt`] may put a decal.
const ASPHALT_STEP: f32 = 10.0;

/// A line's point `distance` units along it, and its direction there.
fn point_along(line: &[Vec3], lengths: &[f32], distance: f32) -> (Vec3, Vec3) {
    let i = lengths
        .partition_point(|&length| length <= distance)
        .clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let span = (lengths[i] - lengths[i - 1]).max(1e-6);
    let t = ((distance - lengths[i - 1]) / span).clamp(0.0, 1.0);
    (a.lerp(b, t), (b - a).normalize_or(Vec3::X))
}

/// Wear decals along `line` (a road's or path's middle, on its surface,
/// such as `paths::road_line`'s points), `width` units across. `amount`
/// (0 to 1) is how worn it is: the share of places that get a decal. The
/// same `seed` gives the same decals.
///
/// Each decal faces up off the line's slope. Mind the renderer's limits
/// (`docs/rendering/decals.md`): Medium draws only the nearest 128 within
/// 150 units, and a fully worn gutter puts about 35 decals on each 150
/// units of road.
pub fn wear_along(
    line: &[Vec3],
    width: f32,
    wear: Wear,
    amount: f32,
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    if line.len() < 2 || amount <= 0.0 || width.is_nan() || width <= 0.0 {
        return placed;
    }
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    // The surface's frame at a point: along the line, to its right and up
    // off its slope.
    let frame = |distance: f32| {
        let (at, along) = point_along(line, &lengths, distance);
        let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
        let up = right.cross(along).normalize_or(Vec3::Y);
        (at, along, right, up)
    };
    match wear {
        Wear::Asphalt => {
            let total_weight: f32 = ASPHALT_MIX.iter().map(|(_, weight)| weight).sum();
            let slots = (total / ASPHALT_STEP).floor() as u64;
            for index in 0..slots {
                let mut rng = Rng::new(seed, index);
                if rng.unit() >= amount {
                    continue;
                }
                let mut pick = rng.range(0.0, total_weight);
                let decal = ASPHALT_MIX
                    .iter()
                    .find(|(_, weight)| {
                        pick -= weight;
                        pick < 0.0
                    })
                    .map_or(WearDecal::AsphaltCracks, |(decal, _)| *decal);
                let [w, h] = decal.size();
                // No wider than the road leaves room for.
                let scale = rng.range(0.8, 1.2).min(width * 0.9 / w.max(h)).max(0.1);
                let reach = (width - w.max(h) * scale).max(0.0) / 2.0;
                let distance = (index as f32 + rng.range(0.2, 0.8)) * ASPHALT_STEP;
                let (at, along, right, up) = frame(distance);
                let across = if decal == WearDecal::TireMarks {
                    // Down a lane, its tracks along the road.
                    ((width - h * scale).max(0.0) / 2.0).min(width / 4.0)
                        * if rng.unit() < 0.5 { -1.0 } else { 1.0 }
                } else {
                    rng.range(-reach, reach)
                };
                let width_along = if decal.runs_along() {
                    let turn = rng.range(-0.08, 0.08);
                    Quat::from_axis_angle(up, turn) * along
                } else {
                    Quat::from_axis_angle(up, rng.range(0.0, std::f32::consts::TAU)) * along
                };
                placed.push(PlacedWear {
                    decal,
                    position: at + right * across,
                    orientation: orientation_on(up, width_along),
                    scale,
                });
            }
        }
        Wear::Gutter => {
            for (side, sign) in [(0u64, 1.0f32), (1, -1.0)] {
                let mut distance = 0.0;
                let mut index = 0u64;
                loop {
                    let mut rng = Rng::new(seed ^ (side + 1).wrapping_mul(0x9E37_79B9), index);
                    index += 1;
                    let decal = if rng.unit() < 0.5 {
                        WearDecal::CurbGravel
                    } else {
                        WearDecal::CurbLeaves
                    };
                    let [w, h] = decal.size();
                    let scale = rng.range(0.85, 1.15);
                    let length = w * scale;
                    if distance + length > total {
                        break;
                    }
                    let start = distance;
                    distance += length * rng.range(0.9, 1.3);
                    if rng.unit() >= amount {
                        continue;
                    }
                    let (at, along, right, up) = frame(start + length / 2.0);
                    // Its top edge against this side's curb: +Y is
                    // `-up × X`, so X runs along the road on the right and
                    // back along it on the left.
                    let inside = (width / 2.0 - h * scale / 2.0).max(0.0);
                    placed.push(PlacedWear {
                        decal,
                        position: at + right * (sign * inside),
                        orientation: orientation_on(up, along * sign),
                        scale,
                    });
                }
            }
        }
        Wear::Trail => {
            let decal = WearDecal::DirtTrail;
            let [w, h] = decal.size();
            let scale = (width / h).clamp(0.25, 4.0);
            let length = w * scale;
            // Overlapping a little, so the trail has no gaps.
            let step = length * 0.8;
            let slots = ((total - length).max(0.0) / step).floor() as u64 + 1;
            for index in 0..slots {
                let mut rng = Rng::new(seed, index);
                if rng.unit() >= amount {
                    continue;
                }
                let (at, along, _, up) = frame((index as f32 * step + length / 2.0).min(total));
                let flip = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                placed.push(PlacedWear {
                    decal,
                    position: at,
                    orientation: orientation_on(up, along * flip),
                    scale,
                });
            }
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use axcenity_core::{ClassName, World};

    use super::*;

    #[test]
    fn every_wear_decal_has_its_own_name_files_and_a_real_size() {
        let mut names = std::collections::HashSet::new();
        for decal in WearDecal::ALL {
            assert!(names.insert(decal.name()), "{decal:?}");
            assert!(decal.description().len() > 40, "{decal:?}");
            let files = decal.files();
            for path in files.all() {
                assert!(path.starts_with("assets/decals/"), "{path}");
            }
            let [width, height] = decal.size();
            assert!(
                width >= height && height > 0.5,
                "{decal:?}: {width} x {height}"
            );
            assert!(decal.box_depth() >= 1.0 && decal.box_depth() <= 4.0);
        }
        // Lines, tracks, curbs and trails run along their width.
        assert!(WearDecal::CurbGravel.runs_along() && WearDecal::CurbGravel.against_curb());
        assert!(!WearDecal::OilStain.runs_along());
        // The yellow line is the lane paint, tinted.
        assert_eq!(
            WearDecal::WornYellowLine.files(),
            WearDecal::WornLanePaint.files()
        );
        assert_ne!(
            WearDecal::WornYellowLine.color(),
            WearDecal::WornLanePaint.color()
        );
        assert_eq!(
            WearDecal::from_picture("assets/decals/TireMarks_color.png"),
            Some(WearDecal::TireMarks)
        );
        assert_eq!(WearDecal::from_picture("assets/decals/Other.png"), None);
    }

    #[test]
    fn the_asphalt_wear_lies_on_the_road_and_the_same_seed_gives_the_same_decals() {
        let line: Vec<Vec3> = (0..=20)
            .map(|i| Vec3::new(i as f32 * 10.0, 2.0, 0.0))
            .collect();
        let width = 20.0;
        let wear = wear_along(&line, width, Wear::Asphalt, 1.0, 7);
        // One a 10 units of a 200-unit road, every place taken.
        assert_eq!(wear.len(), 20);
        assert_eq!(wear, wear_along(&line, width, Wear::Asphalt, 1.0, 7));
        assert_ne!(wear, wear_along(&line, width, Wear::Asphalt, 1.0, 8));
        for placed in &wear {
            // Within the road: a track's height across it, anything
            // else turned any way, its longer side.
            let [w, h] = placed.decal.size();
            let across = if placed.decal.runs_along() {
                h
            } else {
                w.max(h)
            };
            let half = across * placed.scale / 2.0;
            assert!(
                placed.position.z.abs() + half <= width / 2.0 + 1e-3,
                "{placed:?}"
            );
            assert!((placed.position.y - 2.0).abs() < 1e-4);
            let rotation = crate::rotation_from_orientation(Vec3::new(
                placed.orientation.x,
                placed.orientation.y,
                placed.orientation.z,
            ));
            // Facing up off the road.
            assert!(
                (rotation * Vec3::NEG_Z).distance(Vec3::Y) < 1e-3,
                "{placed:?}"
            );
        }
        let half_worn = wear_along(&line, width, Wear::Asphalt, 0.5, 7).len();
        assert!((4..=16).contains(&half_worn), "{half_worn}");
        assert!(wear_along(&line, width, Wear::Asphalt, 0.0, 7).is_empty());
    }

    #[test]
    fn gutter_wear_lies_along_both_curbs_with_its_top_edge_against_them() {
        let line: Vec<Vec3> = (0..=10)
            .map(|i| Vec3::new(0.0, 0.0, i as f32 * -10.0))
            .collect();
        let width = 20.0;
        let wear = wear_along(&line, width, Wear::Gutter, 1.0, 3);
        let right = wear.iter().filter(|placed| placed.position.x > 0.0).count();
        let left = wear.iter().filter(|placed| placed.position.x < 0.0).count();
        assert!(right >= 8 && left >= 8, "{right} right, {left} left");
        for placed in &wear {
            assert!(placed.decal.against_curb());
            let rotation = crate::rotation_from_orientation(Vec3::new(
                placed.orientation.x,
                placed.orientation.y,
                placed.orientation.z,
            ));
            let top = rotation * Vec3::Y;
            let side = placed.position.x.signum();
            assert!((top - Vec3::X * side).length() < 1e-3, "{placed:?}");
            let [_, h] = placed.decal.size();
            assert!((placed.position.x.abs() + h * placed.scale / 2.0 - width / 2.0).abs() < 1e-3);
        }
    }

    #[test]
    fn a_trail_runs_down_the_middle_as_wide_as_the_path() {
        let line = [Vec3::ZERO, Vec3::new(60.0, 6.0, 0.0)];
        let wear = wear_along(&line, 6.0, Wear::Trail, 1.0, 1);
        assert!(wear.len() >= 3);
        for placed in &wear {
            assert_eq!(placed.decal, WearDecal::DirtTrail);
            assert!((placed.decal.size()[1] * placed.scale - 6.0).abs() < 1e-3);
            assert!(placed.position.z.abs() < 1e-4);
            let properties = placed.properties();
            assert!(properties.iter().any(|(name, _)| *name == "Position"));
        }
    }

    #[test]
    fn a_wear_decals_properties_make_a_projected_decal_of_it() {
        let mut world = World::new();
        let id = world.create(ClassName::ProjectedDecal).unwrap();
        for (name, value) in WearDecal::PatchedPothole.properties(2.0) {
            world.set_property(id, name, value).unwrap();
        }
        let decal = world.get(id).unwrap();
        assert_eq!(
            decal.property("HeightMap").and_then(Value::as_str),
            Some("assets/decals/PatchedPothole_height.jpg")
        );
        let size = decal.property("Size").and_then(Value::as_vector3).unwrap();
        // 1.6 m, twice over.
        assert!((size.x - 3.2 / 0.35).abs() < 1e-3, "{size:?}");
        let depth = decal.property("Depth").and_then(Value::as_number).unwrap();
        assert!((depth - 0.06 / 0.35).abs() < 1e-4, "{depth}");
    }
}
