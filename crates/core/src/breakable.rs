//! Make Breakable's settings by Material (destruction D2): how a Fracture
//! made for a part of each Material breaks, so glass shatters into shards
//! at a knock, wood snaps under a heavy load, brick and stone crumble a
//! piece at a time and fall where nothing holds them, and metal takes a
//! lot. [`apply`] writes them onto a Fracture; [`joint_strength`] gives a
//! weld between two breakable parts the strength of what it joins.

use crate::{EnumItem, Material, PartType, Value, Vector3};

/// How a part of one Material breaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakable {
    /// Every piece breaks off at once (glass, ice), or a little at a time.
    pub progressive: bool,
    /// More, smaller pieces toward the middle, as where something struck.
    pub impact: bool,
    /// About how big a piece is, in units: the part gets its size over
    /// this, cubed, pieces (see [`pieces_for`]).
    pub piece_size: f32,
    /// Units a second a hit must close at to break it (`Threshold`).
    pub threshold: f64,
    /// `Strength` and `ConnectionStrength`, for Progressive damage.
    pub strength: f64,
    pub connection: f64,
    /// What a unit of the faces between its pieces carries (`LoadStrength`).
    pub load: f64,
    /// How much its connections' strength varies (`Variation`).
    pub variation: f64,
    /// What the faces inside look like.
    pub interior: Material,
    /// Seconds its pieces last (`DebrisLifetime`).
    pub debris: f64,
}

/// The fewest and most pieces Make Breakable cuts a part into.
pub const MIN_PIECES: u32 = 4;
pub const MAX_PIECES: u32 = 64;

/// How a part of `material` breaks.
pub fn for_material(material: Material) -> Breakable {
    let base = Breakable {
        progressive: true,
        impact: false,
        piece_size: 2.0,
        threshold: 70.0,
        strength: 400.0,
        connection: 150.0,
        load: 25_000.0,
        variation: 0.3,
        interior: material,
        debris: 10.0,
    };
    match material {
        Material::Glass => Breakable {
            progressive: false,
            impact: true,
            piece_size: 1.0,
            threshold: 25.0,
            load: 8_000.0,
            debris: 6.0,
            ..base
        },
        Material::Ice => Breakable {
            progressive: false,
            impact: true,
            piece_size: 1.2,
            threshold: 30.0,
            load: 6_000.0,
            debris: 6.0,
            ..base
        },
        Material::Wood | Material::WoodPlanks => Breakable {
            threshold: 45.0,
            strength: 300.0,
            connection: 120.0,
            load: 40_000.0,
            variation: 0.35,
            ..base
        },
        Material::Brick => Breakable {
            piece_size: 1.5,
            threshold: 50.0,
            strength: 400.0,
            connection: 150.0,
            load: 12_000.0,
            variation: 0.25,
            debris: 12.0,
            ..base
        },
        Material::Concrete | Material::Slate | Material::Sand => Breakable {
            threshold: 60.0,
            strength: 700.0,
            connection: 250.0,
            load: 20_000.0,
            debris: 12.0,
            ..base
        },
        Material::Marble | Material::Granite => Breakable {
            threshold: 70.0,
            strength: 900.0,
            connection: 300.0,
            load: 30_000.0,
            variation: 0.2,
            debris: 12.0,
            ..base
        },
        Material::Metal => Breakable {
            piece_size: 2.5,
            threshold: 120.0,
            strength: 2_000.0,
            connection: 800.0,
            load: 120_000.0,
            variation: 0.15,
            ..base
        },
        Material::Rubber | Material::Fabric => Breakable {
            threshold: 150.0,
            strength: 1_200.0,
            connection: 500.0,
            load: 60_000.0,
            ..base
        },
        Material::Plastic | Material::SmoothPlastic | Material::Neon => base,
    }
}

/// How many pieces a part of `size` (with `shape`) is cut into for pieces
/// about `piece_size` big: its volume over a piece's, from [`MIN_PIECES`]
/// to [`MAX_PIECES`].
pub fn pieces_for(size: Vector3, shape: Option<PartType>, piece_size: f32) -> u32 {
    let filled = match shape {
        Some(PartType::Ball) => 0.52,
        Some(PartType::Cylinder | PartType::Capsule) => 0.79,
        Some(PartType::Wedge) => 0.5,
        Some(PartType::CornerWedge) => 0.33,
        _ => 1.0,
    };
    let volume = (size.x * size.y * size.z).abs() * filled;
    // A thin part (a pane, a plank) is cut straight through, so its pieces
    // are as thick as it is: count them by its face instead.
    let mut sides = [size.x.abs(), size.y.abs(), size.z.abs()];
    sides.sort_by(f32::total_cmp);
    let piece = piece_size.max(0.1);
    let count = if sides[0] < 0.25 * sides[1] {
        sides[1] * sides[2] * filled / (piece * piece)
    } else {
        volume / (piece * piece * piece)
    };
    if !count.is_finite() {
        return MIN_PIECES;
    }
    (count.round() as u32).clamp(MIN_PIECES, MAX_PIECES)
}

/// The properties a Fracture gets for a part of `material`, `size` and
/// `shape`, by name, as [`Value`]s; `seed` picks which pieces.
pub fn properties(
    material: Material,
    size: Vector3,
    shape: Option<PartType>,
    seed: u32,
) -> Vec<(&'static str, Value)> {
    let preset = for_material(material);
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    vec![
        (
            "Pieces",
            Value::Number(f64::from(pieces_for(size, shape, preset.piece_size))),
        ),
        ("Seed", Value::Number(f64::from(seed))),
        (
            "Pattern",
            item(
                "FracturePattern",
                if preset.impact { "Impact" } else { "Uniform" },
            ),
        ),
        ("InteriorMaterial", Value::Material(preset.interior)),
        ("Threshold", Value::Number(preset.threshold)),
        ("DebrisLifetime", Value::Number(preset.debris)),
        (
            "DamageMode",
            item(
                "FractureDamageMode",
                if preset.progressive {
                    "Progressive"
                } else {
                    "Shatter"
                },
            ),
        ),
        ("Strength", Value::Number(preset.strength)),
        ("ConnectionStrength", Value::Number(preset.connection)),
        ("LoadStrength", Value::Number(preset.load)),
        ("Variation", Value::Number(preset.variation)),
    ]
}

/// `BreakForce` and `BreakTorque` for a weld or joint between parts of
/// materials `a` and `b` touching over `area` square units: what the
/// weaker of them carries over that face, pulled and bent (a beam's
/// section, stress × face × depth ÷ 6, with the depth the face's square
/// root). Both at least 1.
pub fn joint_strength(a: Material, b: Material, area: f32) -> (f64, f64) {
    let load = for_material(a).load.min(for_material(b).load);
    let area = f64::from(area.max(0.01));
    let force = load * area;
    let torque = load * area * area.sqrt() / 6.0;
    (force.max(1.0), torque.max(1.0))
}

/// The attribute a generator (a floor plan's opening, wall or railing,
/// `spline::is_generator`) keeps the pieces it made that have broken in:
/// their [`generated_key`]s joined by `;`. It makes them no more, so a
/// broken pane stays broken when the plan is made again, on every device
/// (the generator is replicated; what it makes isn't).
pub const BROKEN_PIECES: &str = "BrokenPieces";

/// A Fracture's attribute naming the pieces that break together: when a
/// generated part breaks, its generator's other parts whose Fractures have
/// the same `BreaksWith` break with it (one door leaf's stiles, rails,
/// panels, handle and hinges come off as one).
pub const BREAKS_WITH: &str = "BreaksWith";

/// The attribute a generated part may carry its key in (see
/// [`generated_key`]), set by its generator.
pub const PIECE_KEY: &str = "PieceKey";

/// The generator that made `part` and the part's key among what it made:
/// its [`PIECE_KEY`] attribute, or else its name and how many of its
/// siblings before it have that name (`Glass#2`), which is the same on
/// every device that made it.
pub fn generated_key(
    world: &crate::World,
    part: crate::InstanceId,
) -> Option<(crate::InstanceId, String)> {
    let instance = world.get(part)?;
    let generator = instance.parent()?;
    if !crate::spline::is_generator(world.get(generator)?.class()) {
        return None;
    }
    // Its generator may have said, as what it left out (broken pieces)
    // moves the rest along.
    if let Some(Value::String(key)) = instance.attribute(PIECE_KEY) {
        return Some((generator, key.clone()));
    }
    let name = instance.name();
    let before = world
        .get(generator)?
        .children()
        .iter()
        .take_while(|&&child| child != part)
        .filter(|&&child| world.get(child).is_some_and(|c| c.name() == name))
        .count();
    Some((generator, format!("{name}#{before}")))
}

/// The keys of the pieces `generator` made that have broken.
pub fn broken_pieces(generator: &crate::Instance) -> Vec<String> {
    match generator.attribute(BROKEN_PIECES) {
        Some(Value::String(text)) => text
            .split(';')
            .filter(|key| !key.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// Notes on their generators that the generated parts `parts` have
/// broken (see [`BROKEN_PIECES`]); parts that aren't generated are left
/// out. Every key is taken before any is written, as each is a part's
/// place among its siblings.
pub fn note_broken_all(world: &mut crate::World, parts: &[crate::InstanceId]) {
    let keys: Vec<(crate::InstanceId, String)> = parts
        .iter()
        .filter_map(|&part| generated_key(world, part))
        .collect();
    for (generator, key) in keys {
        let Some(instance) = world.get(generator) else {
            continue;
        };
        let mut broken = broken_pieces(instance);
        if !broken.contains(&key) {
            broken.push(key);
            let _ = world.set_attribute(
                generator,
                BROKEN_PIECES,
                Some(Value::String(broken.join(";"))),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_shatters_and_brick_crumbles() {
        assert!(!for_material(Material::Glass).progressive);
        assert!(for_material(Material::Glass).impact);
        assert!(for_material(Material::Brick).progressive);
        assert!(for_material(Material::Metal).load > for_material(Material::Wood).load);
        assert!(for_material(Material::Glass).threshold < for_material(Material::Wood).threshold);
    }

    #[test]
    fn bigger_parts_get_more_pieces_within_the_limits() {
        let small = pieces_for(Vector3::new(1.0, 1.0, 1.0), None, 2.0);
        let wall = pieces_for(Vector3::new(12.0, 8.0, 1.0), None, 1.5);
        let huge = pieces_for(Vector3::new(100.0, 100.0, 100.0), None, 1.0);
        assert_eq!(small, MIN_PIECES);
        assert!(wall > small && wall < MAX_PIECES, "{wall}");
        assert_eq!(huge, MAX_PIECES);
        // A pane is counted by its face, not its thin volume.
        let pane = pieces_for(Vector3::new(6.0, 4.0, 0.2), None, 1.0);
        assert_eq!(pane, 24);
    }

    #[test]
    fn a_joint_is_as_strong_as_the_weaker_side_over_its_face() {
        let (force, torque) = joint_strength(Material::Metal, Material::Wood, 2.0);
        assert_eq!(force, for_material(Material::Wood).load * 2.0);
        assert!(torque > 0.0 && torque < force);
    }
}
