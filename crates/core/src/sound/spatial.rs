//! Where a spatial Sound is heard from, how loud it is at a distance
//! (`RollOffMode`, roadmap G8) and how walls between it and the listener
//! muffle it. Shared by `audio`, which plays it, and `sim`, which casts the
//! rays.

use crate::{ClassName, Instance, InstanceId, Material, Value, Vector3, World};

/// `Enum.RollOffMode`'s items.
pub const ROLL_OFF_MODES: [&str; 4] = ["Inverse", "Linear", "LinearSquare", "InverseTapered"];

/// How a spatial Sound gets quieter with distance, between
/// `RollOffMinDistance` (full) and `RollOffMaxDistance` (silent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RollOff {
    /// `min / distance`, as sound behaves in the open: halving at twice
    /// the min distance. Cut off at the max distance.
    #[default]
    Inverse,
    /// A straight line from full to silent.
    Linear,
    /// The square of [`Linear`](RollOff::Linear): quieter sooner.
    LinearSquare,
    /// Inverse while that's quieter, then LinearSquare, so it fades out
    /// smoothly before the max distance.
    InverseTapered,
}

impl RollOff {
    /// The mode `name` (one of [`ROLL_OFF_MODES`]), or Inverse.
    pub fn named(name: &str) -> RollOff {
        match name {
            "Linear" => RollOff::Linear,
            "LinearSquare" => RollOff::LinearSquare,
            "InverseTapered" => RollOff::InverseTapered,
            _ => RollOff::Inverse,
        }
    }

    /// A Sound's `RollOffMode`.
    pub fn of(sound: &Instance) -> RollOff {
        match sound.property("RollOffMode") {
            Some(Value::EnumItem(item)) => RollOff::named(&item.item),
            Some(Value::String(name)) => RollOff::named(name),
            _ => RollOff::default(),
        }
    }

    /// The amplitude, 0 to 1, at `distance` units from the listener.
    pub fn gain(self, distance: f32, min: f32, max: f32) -> f32 {
        if !distance.is_finite() || distance >= max {
            return 0.0;
        }
        if distance <= min {
            return 1.0;
        }
        let linear = 1.0 - (distance - min) / (max - min).max(f32::EPSILON);
        let inverse = min / distance;
        match self {
            RollOff::Inverse => inverse,
            RollOff::Linear => linear,
            RollOff::LinearSquare => linear * linear,
            RollOff::InverseTapered => inverse.min(linear * linear),
        }
        .clamp(0.0, 1.0)
    }
}

/// The most walls counted between a Sound and the listener.
pub const MAX_WALLS: u32 = 3;

/// What `walls` between a spatial Sound and the listener do to it: the
/// amplitude it keeps and the low-pass cutoff in hertz. `walls` is in
/// plain walls (a unit-thick Plastic one is 1; [`wall_weight`]): each one
/// halves it (-6 dB) and takes off more of the highs, at most
/// [`MAX_WALLS`]. Less than one wall (a pane of glass, a curtain) dulls it
/// less, smoothly down to nothing.
pub fn muffle(walls: f32) -> (f32, f64) {
    let walls = if walls.is_finite() {
        walls.clamp(0.0, MAX_WALLS as f32)
    } else {
        0.0
    };
    if walls <= 0.0 {
        return (1.0, OPEN_CUTOFF);
    }
    let cutoff = if walls < 1.0 {
        // From open to one wall's 2 kHz, evenly in octaves.
        OPEN_CUTOFF * (2_000.0 / OPEN_CUTOFF).powf(f64::from(walls))
    } else {
        4_000.0 / 2f64.powf(f64::from(walls))
    };
    (0.5f32.powf(walls), cutoff)
}

/// How many plain walls a wall of `material` (`None` for terrain: earth and
/// rock) `thickness` units thick counts as for the sound through it
/// ([`muffle`]): a unit-thick Plastic wall is 1. Dense stone and concrete
/// stop more, wood and glass less, cloth little; and thicker stops more,
/// by the square root of how thick (the mass law: about 6 dB more each time
/// a wall's weight doubles, at most 3 times as thick as a unit counted).
pub fn wall_weight(material: Option<Material>, thickness: f32) -> f32 {
    let dense = match material {
        None => 1.8,
        Some(material) => match material {
            Material::Concrete => 1.6,
            Material::Brick | Material::Marble | Material::Granite | Material::Slate => 1.5,
            Material::Sand => 1.4,
            Material::Metal => 1.3,
            Material::Ice => 1.1,
            Material::Plastic | Material::SmoothPlastic | Material::Rubber => 1.0,
            Material::Wood | Material::WoodPlanks => 0.9,
            Material::Glass | Material::Neon => 0.5,
            Material::Fabric => 0.3,
        },
    };
    let thickness = if thickness.is_finite() {
        thickness.clamp(0.25, 3.0)
    } else {
        1.0
    };
    dense * thickness.sqrt()
}

/// How many plain walls the part an impact rang from (a footstep's floor,
/// `SoundAction::PlayAt`'s `struck`) counts as for that knock, heard on
/// its other side. A floor stops a knock on itself less well than talk
/// through it, and a light one far less: floorboards on joists drum, so
/// steps upstairs come through a wooden ceiling as dull thuds a concrete
/// slab mostly keeps back (impact sound, ISO 717-2: a bare timber floor
/// lets through about 15 dB more than a concrete one). Carpet takes the
/// blow, so a carpeted floor passes less of it than talk.
pub fn impact_weight(material: Option<Material>, thickness: f32) -> f32 {
    impact_share(material) * wall_weight(material, thickness)
}

/// The share of its weight as a wall ([`wall_weight`], or a material
/// file's insulation) that a floor of `material` counts for a knock on
/// itself ([`impact_weight`]).
pub fn impact_share(material: Option<Material>) -> f32 {
    match material {
        // The ground has nothing under it to drum into.
        None => 1.0,
        Some(material) => match material {
            Material::Wood | Material::WoodPlanks => 0.35,
            Material::Metal => 0.5,
            Material::Plastic | Material::SmoothPlastic | Material::Glass | Material::Neon => 0.7,
            Material::Rubber => 1.1,
            Material::Fabric => 1.3,
            _ => 0.85,
        },
    }
}

/// Decibels one plain wall stops ([`muffle`] counts in plain walls, each
/// halving the sound): a material file's `soundInsulation` divided by it
/// is the walls it counts as. A stud wall of drywall (about 36 dB) is a
/// little over one, a concrete wall (52) under two, a hollow door (20)
/// two thirds of one. A part's `Material` table ([`wall_weight`]) is on
/// the same scale.
pub const PLAIN_WALL_DB: f32 = 30.0;

/// How many plain walls a piece that stops `insulation` decibels counts
/// as ([`PLAIN_WALL_DB`]).
pub fn insulation_walls(insulation: f32) -> f32 {
    if insulation.is_finite() {
        insulation.max(0.0) / PLAIN_WALL_DB
    } else {
        0.0
    }
}

/// How much of the sound reaching a surface of `material` (`None` for
/// terrain) it takes in rather than reflects, 0 to 1 (a room's reverb is
/// longer the less its walls take in): hard stone, metal and glass a few
/// percent, wood a tenth, earth and sand a quarter, cloth half.
pub fn absorption(material: Option<Material>) -> f32 {
    match material {
        None => 0.25,
        Some(material) => match material {
            Material::Marble | Material::Granite | Material::Slate | Material::Ice => 0.02,
            Material::Concrete | Material::Brick | Material::Metal | Material::Glass => 0.04,
            Material::Neon | Material::SmoothPlastic | Material::Plastic => 0.05,
            Material::Wood | Material::WoodPlanks => 0.1,
            Material::Sand | Material::Rubber => 0.3,
            Material::Fabric => 0.5,
        },
    }
}

/// The low-pass cutoff of a Sound nothing is in front of: above hearing.
pub const OPEN_CUTOFF: f64 = 20_000.0;

/// Engine units per metre: the 1.75 m humanoid is 5 units tall
/// ([`crate::units::UNITS_PER_METRE`]).
pub const UNITS_PER_METRE: f32 = crate::units::UNITS_PER_METRE as f32;

/// The speed of sound in air at 20 °C, in metres a second.
pub const SPEED_OF_SOUND: f32 = 343.0;

/// How long a sound takes to travel `distance` units through air, in
/// seconds: a shot 100 m off is heard about 0.3 s after it's seen.
pub fn travel_time(distance: f32) -> f64 {
    if !distance.is_finite() || distance <= 0.0 {
        return 0.0;
    }
    f64::from(distance / UNITS_PER_METRE / SPEED_OF_SOUND)
}

/// Air absorption, dB per metre per hertz², fitted to ISO 9613-1 at 20 °C
/// and 70% humidity (about 0.1 dB/m at 8 kHz, 0.03 at 4 kHz): air takes
/// out the highs roughly as the square of frequency.
const AIR_ABSORPTION: f64 = 1.64e-9;

/// The low-pass cutoff in hertz that the air between a sound and the
/// listener, `distance` units apart, amounts to: where it has taken 3 dB
/// off. [`OPEN_CUTOFF`] (nothing heard taken off) within about 4.5 m;
/// about 4.3 kHz at 100 m and 1.9 kHz at 500 m, which is why a distant
/// shot is a dull thump.
pub fn air_cutoff(distance: f32) -> f64 {
    if !distance.is_finite() || distance <= 0.0 {
        return OPEN_CUTOFF;
    }
    let metres = f64::from(distance / UNITS_PER_METRE);
    (3.0 / (AIR_ABSORPTION * metres)).sqrt().min(OPEN_CUTOFF)
}

/// Where a spatial Sound is heard from, in units: the nearest ancestor
/// Part, MeshPart or Terrain, or the Sound's own `Position`.
pub fn emitter_position(world: &World, sound: InstanceId) -> Vector3 {
    let at = |instance: &Instance| {
        let position = instance
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap_or(Vector3::new(0.0, 0.0, 0.0));
        let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
        Vector3::new(finite(position.x), finite(position.y), finite(position.z))
    };
    match emitter_part(world, sound).and_then(|part| world.get(part)) {
        Some(part) => at(part),
        None => world.get(sound).map_or(Vector3::new(0.0, 0.0, 0.0), at),
    }
}

/// The part a spatial Sound is heard from: its nearest ancestor Part,
/// MeshPart (or another part class with a `Position`) or Terrain.
pub fn emitter_part(world: &World, sound: InstanceId) -> Option<InstanceId> {
    let mut id = world.get(sound).and_then(|instance| instance.parent());
    while let Some(current) = id {
        let instance = world.get(current)?;
        if matches!(
            instance.class(),
            ClassName::Part
                | ClassName::MeshPart
                | ClassName::Seat
                | ClassName::VehicleSeat
                | ClassName::DamageZone
                | ClassName::Terrain
        ) && instance.property("Position").is_some()
        {
            return Some(current);
        }
        id = instance.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn each_roll_off_mode_has_its_curve_between_the_distances() {
        let (min, max) = (10.0, 110.0);
        for mode in ROLL_OFF_MODES.map(RollOff::named) {
            assert_eq!(mode.gain(0.0, min, max), 1.0, "{mode:?} close up");
            assert_eq!(mode.gain(min, min, max), 1.0, "{mode:?} at min");
            assert_eq!(mode.gain(max, min, max), 0.0, "{mode:?} at max");
            assert_eq!(mode.gain(500.0, min, max), 0.0, "{mode:?} past max");
            // Never louder further away.
            let mut last = 1.0;
            for step in 0..=120 {
                let gain = mode.gain(step as f32, min, max);
                assert!(gain <= last + 1e-6, "{mode:?} at {step}");
                last = gain;
            }
        }
        // Halfway: 60 units, so linear is 0.5 and inverse 10/60.
        assert!(close(RollOff::Inverse.gain(60.0, min, max), 1.0 / 6.0));
        assert!(
            close(RollOff::Inverse.gain(20.0, min, max), 0.5),
            "half at twice min"
        );
        assert!(close(RollOff::Linear.gain(60.0, min, max), 0.5));
        assert!(close(RollOff::LinearSquare.gain(60.0, min, max), 0.25));
        // Tapered: inverse near (quieter than LinearSquare there), then
        // LinearSquare near the end.
        assert!(close(RollOff::InverseTapered.gain(20.0, min, max), 0.5));
        let near_end = RollOff::InverseTapered.gain(100.0, min, max);
        assert!(close(near_end, 0.01), "{near_end}");
        assert!(near_end < RollOff::Inverse.gain(100.0, min, max));
    }

    #[test]
    fn a_sound_reads_its_mode_and_unknown_names_are_inverse() {
        let mut world = World::new();
        let sound = world.create(ClassName::Sound).unwrap();
        assert_eq!(
            RollOff::of(world.get(sound).unwrap()),
            RollOff::Inverse,
            "the default"
        );
        let item = |name: &str| {
            Value::EnumItem(crate::EnumItem {
                enum_name: "RollOffMode".to_owned(),
                item: name.to_owned(),
            })
        };
        world
            .set_property(sound, "RollOffMode", item("InverseTapered"))
            .unwrap();
        assert_eq!(
            RollOff::of(world.get(sound).unwrap()),
            RollOff::InverseTapered
        );
        assert_eq!(RollOff::named("Sideways"), RollOff::Inverse);
    }

    #[test]
    fn each_wall_halves_the_sound_and_dulls_it_more() {
        assert_eq!(muffle(0.0), (1.0, OPEN_CUTOFF));
        assert_eq!(muffle(1.0), (0.5, 2_000.0));
        assert_eq!(muffle(2.0), (0.25, 1_000.0));
        assert_eq!(muffle(3.0), (0.125, 500.0));
        assert_eq!(muffle(9.0), muffle(MAX_WALLS as f32));
        // Less than a wall dulls it less, smoothly.
        let (kept, cutoff) = muffle(0.5);
        assert!((kept - 0.5f32.sqrt()).abs() < 1e-6);
        assert!(cutoff > 2_000.0 && cutoff < OPEN_CUTOFF, "{cutoff}");
        assert!(muffle(0.01).1 > 19_000.0);
    }

    /// Paul's Overgrown Street audit (2026-12-06): every wall muffled
    /// alike, a curtain as much as a stone wall.
    #[test]
    fn a_wall_stops_sound_by_its_material_and_thickness() {
        let plastic = wall_weight(Some(Material::Plastic), 1.0);
        assert_eq!(plastic, 1.0);
        let concrete = wall_weight(Some(Material::Concrete), 1.0);
        let glass = wall_weight(Some(Material::Glass), 1.0);
        let fabric = wall_weight(Some(Material::Fabric), 1.0);
        assert!(concrete > plastic && plastic > glass && glass > fabric);
        assert!(wall_weight(Some(Material::Brick), 2.0) > wall_weight(Some(Material::Brick), 1.0));
        assert_eq!(
            wall_weight(Some(Material::Wood), 100.0),
            wall_weight(Some(Material::Wood), 3.0)
        );
        // Hard surfaces reflect, soft ones take the sound in.
        assert!(absorption(Some(Material::Concrete)) < absorption(Some(Material::Wood)));
        assert!(absorption(Some(Material::Wood)) < absorption(Some(Material::Fabric)));
    }

    #[test]
    fn a_sound_is_heard_from_its_nearest_part_or_its_own_position() {
        let mut world = World::new();
        let workspace = world.workspace();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(workspace)).unwrap();
        let at = Vector3::new(4.0, 5.0, 6.0);
        world
            .set_property(part, "Position", Value::Vector3(at))
            .unwrap();
        let folder = world.create(ClassName::Folder).unwrap();
        world.set_parent(folder, Some(part)).unwrap();
        let sound = world.create(ClassName::Sound).unwrap();
        world.set_parent(sound, Some(folder)).unwrap();
        assert_eq!(emitter_part(&world, sound), Some(part));
        assert_eq!(emitter_position(&world, sound), at);

        let loose = world.create(ClassName::Sound).unwrap();
        world.set_parent(loose, Some(workspace)).unwrap();
        let own = Vector3::new(-1.0, 2.0, 3.0);
        world
            .set_property(loose, "Position", Value::Vector3(own))
            .unwrap();
        assert_eq!(emitter_part(&world, loose), None);
        assert_eq!(emitter_position(&world, loose), own);
    }

    #[test]
    fn sound_takes_time_to_travel_and_the_air_dulls_it() {
        let metres = |m: f32| m * UNITS_PER_METRE;
        assert!((travel_time(metres(343.0)) - 1.0).abs() < 1e-6);
        assert_eq!(travel_time(0.0), 0.0);
        assert_eq!(air_cutoff(metres(3.0)), OPEN_CUTOFF);
        let at_100 = air_cutoff(metres(100.0));
        assert!((4_000.0..4_600.0).contains(&at_100), "{at_100}");
        assert!(air_cutoff(metres(500.0)) < at_100);
    }
}
