//! Weathering (2026-12-23, `docs/rendering/weathering.md`): how old what a
//! `Weathering` is in looks. Moss and damp near the ground and on what
//! faces up, rust on metal, paint peeling and grime streaked down walls,
//! each growing with the Weathering's `Age`, by what each Material takes
//! of it and, with `FollowsClimate`, by how wet and mild Lighting's
//! Climate is. The renderer draws the masks (`aging.wgsl`); this module
//! works out how much of each a part gets.

use crate::climate::{ClimateConfig, find_climate};
use crate::{ClassName, Instance, InstanceId, Material, Value, World};

/// A Weathering's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weathering {
    pub enabled: bool,
    /// 0 new to 1 long abandoned.
    pub age: f64,
    /// How much of each it comes to at an `age` of 1, 0 to 1.
    pub moss: f64,
    pub damp: f64,
    pub rust: f64,
    pub peeling_paint: f64,
    pub grime: f64,
    /// How high damp rises from the ground, in units.
    pub damp_height: f64,
    /// The share of each that comes to what the weather can't reach (a
    /// room's walls, floor and trim), 0 to 1.
    pub indoors: f64,
    pub follows_climate: bool,
    pub seed: f64,
}

impl Default for Weathering {
    fn default() -> Self {
        Weathering {
            enabled: true,
            age: 0.5,
            moss: 0.6,
            damp: 0.6,
            rust: 0.6,
            peeling_paint: 0.5,
            grime: 0.6,
            damp_height: 3.0,
            indoors: 0.2,
            follows_climate: true,
            seed: 0.0,
        }
    }
}

impl Weathering {
    /// `instance`'s settings (a Weathering), each share kept to 0 to 1.
    pub fn read(instance: &Instance) -> Weathering {
        let base = Weathering::default();
        let number = |name, default: f64| match instance.property(name) {
            Some(Value::Number(value)) if value.is_finite() => *value,
            _ => default,
        };
        let share = |name, default| number(name, default).clamp(0.0, 1.0);
        let flag = |name, default| {
            instance
                .property(name)
                .and_then(Value::as_bool)
                .unwrap_or(default)
        };
        Weathering {
            enabled: flag("Enabled", base.enabled),
            age: share("Age", base.age),
            moss: share("Moss", base.moss),
            damp: share("Damp", base.damp),
            rust: share("Rust", base.rust),
            peeling_paint: share("PeelingPaint", base.peeling_paint),
            grime: share("Grime", base.grime),
            damp_height: number("DampHeight", base.damp_height).clamp(0.0, 50.0),
            indoors: share("Indoors", base.indoors),
            follows_climate: flag("FollowsClimate", base.follows_climate),
            seed: number("Seed", base.seed),
        }
    }
}

/// The Weathering that ages `id`: the first one among its own children,
/// else its parent's, and so on up to the Workspace, else Lighting's first.
/// The nearest wins even when it's off (`Enabled` false), so a Weathering
/// that's off keeps what it's in new.
pub fn governing(world: &World, id: InstanceId) -> Option<InstanceId> {
    let mut at = Some(id);
    while let Some(current) = at {
        let instance = world.get(current)?;
        if let Some(found) = weathering_in(world, current) {
            return Some(found);
        }
        if current == world.workspace() {
            break;
        }
        at = instance.parent();
    }
    weathering_in(world, world.lighting())
}

/// The first Weathering among `parent`'s children: the one that ages what
/// `parent` holds.
pub fn weathering_in(world: &World, parent: InstanceId) -> Option<InstanceId> {
    world
        .get(parent)?
        .children()
        .iter()
        .copied()
        .find(|&child| {
            world
                .get(child)
                .is_some_and(|child| child.class() == ClassName::Weathering)
        })
}

/// How much more (over 1) or less of the growth a climate brings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClimateGrowth {
    pub moss: f64,
    pub damp: f64,
    pub rust: f64,
}

impl ClimateGrowth {
    /// No climate: everything as the Weathering says.
    pub const NONE: ClimateGrowth = ClimateGrowth {
        moss: 1.0,
        damp: 1.0,
        rust: 1.0,
    };
}

/// What `config`'s year brings: how wet it is (its seasons' chance of a
/// storm a day, by their lengths) and how mild (the share of the year
/// whose mean temperature is between 2 and 25 degrees, when moss grows).
/// A temperate forest's (0.41 a day, mild three quarters of the year)
/// grows 0.84 of the moss and 1.08 of the damp; a desert's 0.39 and 0.61.
pub fn climate_growth(config: &ClimateConfig) -> ClimateGrowth {
    let total: f64 = config
        .seasons
        .iter()
        .map(|season| season.length.max(0.0))
        .sum();
    if total <= 0.0 {
        return ClimateGrowth::NONE;
    }
    let mut wet = 0.0;
    let mut mild = 0.0;
    for season in &config.seasons {
        let share = season.length.max(0.0) / total;
        wet += share * season.precipitation_chance.clamp(0.0, 1.0);
        let mean = 0.5 * (season.min_temperature + season.max_temperature);
        if (2.0..=25.0).contains(&mean) {
            mild += share;
        }
    }
    ClimateGrowth {
        moss: (0.35 + 1.6 * wet).clamp(0.3, 1.25) * (0.3 + 0.7 * mild),
        damp: (0.5 + 1.4 * wet).clamp(0.4, 1.3),
        rust: (0.5 + 1.2 * wet).clamp(0.4, 1.25),
    }
}

/// [`climate_growth`] of Lighting's Climate, or none without one.
pub fn world_climate_growth(world: &World) -> ClimateGrowth {
    find_climate(world).map_or(ClimateGrowth::NONE, |climate| {
        climate_growth(&ClimateConfig::read(world, climate))
    })
}

/// What shows where paint has peeled off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Underlayer {
    /// Pale plaster or primer.
    #[default]
    Plaster,
    /// Grey, sun-bleached bare wood.
    Wood,
    /// Painted sheet steel (a meter box, an air conditioner's casing):
    /// its paint holds, and it rusts a little at its edges and foot
    /// instead.
    Steel,
}

/// The attribute that says what's under a painted part's paint, over what
/// its Material says: `"Wood"` (a painted picket fence, drawn as smooth
/// paint on Plastic, peels to grey wood), `"Steel"` (painted sheet metal:
/// [`Takes::under_paint`]) or `"Plaster"`.
pub const UNDER_PAINT: &str = "UnderPaint";

impl Underlayer {
    /// Its name, as [`UNDER_PAINT`] has it.
    pub fn name(self) -> &'static str {
        match self {
            Underlayer::Plaster => "Plaster",
            Underlayer::Wood => "Wood",
            Underlayer::Steel => "Steel",
        }
    }

    /// What `instance`'s [`UNDER_PAINT`] attribute names, if it names one.
    pub fn named_on(instance: &Instance) -> Option<Underlayer> {
        match instance.attribute(UNDER_PAINT)? {
            Value::String(name) => [Underlayer::Plaster, Underlayer::Wood, Underlayer::Steel]
                .into_iter()
                .find(|under| under.name().eq_ignore_ascii_case(name.trim())),
            _ => None,
        }
    }
}

/// How much of each a surface of one Material takes, 0 to 1, and what's
/// under its paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takes {
    pub moss: f64,
    pub damp: f64,
    pub rust: f64,
    pub peel: f64,
    pub grime: f64,
    pub under: Underlayer,
}

impl Takes {
    /// These takes with `under` under the paint. Painted steel keeps its
    /// paint: it takes no peeling, a little rust (the shader keeps it to
    /// its edges and foot), little moss and no damp.
    pub fn under_paint(self, under: Underlayer) -> Takes {
        match under {
            Underlayer::Steel => Takes {
                moss: self.moss.min(0.15),
                damp: 0.0,
                rust: 0.5,
                peel: 0.0,
                under,
                ..self
            },
            _ => Takes { under, ..self },
        }
    }
}

/// What a part of `material` takes. Paint peels from plastic (painted
/// plaster, render, boards) and wood; rust is only on metal (the shader
/// keeps it to metallic pixels too); stone, brick and concrete take the
/// most moss and damp; glass only grime.
pub fn takes(material: Material) -> Takes {
    let stone = Takes {
        moss: 1.0,
        damp: 1.0,
        rust: 0.0,
        peel: 0.0,
        grime: 1.0,
        under: Underlayer::Plaster,
    };
    let none = Takes {
        moss: 0.0,
        damp: 0.0,
        rust: 0.0,
        peel: 0.0,
        grime: 0.0,
        under: Underlayer::Plaster,
    };
    match material {
        Material::Plastic => Takes {
            moss: 0.5,
            damp: 0.6,
            peel: 1.0,
            ..stone
        },
        Material::SmoothPlastic => Takes {
            moss: 0.35,
            damp: 0.5,
            peel: 1.0,
            grime: 0.8,
            ..stone
        },
        Material::Wood | Material::WoodPlanks => Takes {
            moss: 0.9,
            damp: 0.9,
            peel: 0.7,
            under: Underlayer::Wood,
            ..stone
        },
        Material::Brick | Material::Concrete | Material::Slate | Material::Granite => stone,
        Material::Marble => Takes { moss: 0.6, ..stone },
        Material::Metal => Takes {
            moss: 0.15,
            damp: 0.0,
            rust: 1.0,
            grime: 0.8,
            ..stone
        },
        Material::Fabric => Takes {
            moss: 0.2,
            damp: 0.6,
            grime: 0.8,
            ..stone
        },
        Material::Rubber => Takes { grime: 0.6, ..none },
        Material::Glass => Takes { grime: 0.7, ..none },
        Material::Sand | Material::Neon | Material::Ice => none,
    }
}

/// What a MeshPart whose Material wasn't chosen (Plastic, the default)
/// takes: its model's own materials could be anything, so a little of
/// everything, rust kept to its metallic pixels by the shader.
pub const MODEL_TAKES: Takes = Takes {
    moss: 0.7,
    damp: 0.8,
    rust: 1.0,
    peel: 0.3,
    grime: 1.0,
    under: Underlayer::Plaster,
};

/// How much of each shows at `age` of what it comes to (0 to 1): grime
/// first, then damp and rust, then moss and peeling paint.
pub fn onset(age: f64) -> [f64; 5] {
    let smooth = |from: f64, to: f64| {
        let t = ((age - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // Peeling climbs evenly from its start to the end of the slider, so
    // each step of Age past it looks more neglected than the last (eased,
    // it was nearly all there by 0.7 and Age 1 looked the same).
    let ramp = |from: f64, to: f64| ((age - from) / (to - from)).clamp(0.0, 1.0);
    // Moss, damp, rust, peel, grime.
    [
        smooth(0.2, 0.9),
        smooth(0.05, 0.55),
        smooth(0.1, 0.7),
        ramp(0.25, 1.0),
        smooth(0.0, 0.45),
    ]
}

/// How weathered a surface is: the shares of it each covers (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aging {
    pub moss: f64,
    pub damp: f64,
    pub rust: f64,
    pub peel: f64,
    pub grime: f64,
    pub under: Underlayer,
    pub damp_height: f64,
    /// The share of each where the weather can't reach (the renderer
    /// reads where from the weather field).
    pub indoors: f64,
    pub seed: f64,
}

/// What `weathering` does to a surface that `takes` it, in a climate that
/// grows `climate` of it. `None` when it's off or comes to nothing.
pub fn aging(weathering: &Weathering, takes: &Takes, climate: ClimateGrowth) -> Option<Aging> {
    if !weathering.enabled {
        return None;
    }
    let climate = if weathering.follows_climate {
        climate
    } else {
        ClimateGrowth::NONE
    };
    let [moss, damp, rust, peel, grime] = onset(weathering.age);
    let grown = |amount: f64, onset: f64, took: f64, more: f64| {
        (amount * onset * took * more).clamp(0.0, 1.0)
    };
    let aging = Aging {
        moss: grown(weathering.moss, moss, takes.moss, climate.moss),
        damp: grown(weathering.damp, damp, takes.damp, climate.damp),
        rust: grown(weathering.rust, rust, takes.rust, climate.rust),
        peel: grown(weathering.peeling_paint, peel, takes.peel, 1.0),
        grime: grown(weathering.grime, grime, takes.grime, 1.0),
        under: takes.under,
        damp_height: weathering.damp_height,
        indoors: weathering.indoors,
        seed: weathering.seed,
    };
    let any = [aging.moss, aging.damp, aging.rust, aging.peel, aging.grime]
        .into_iter()
        .any(|share| share > 0.0);
    any.then_some(aging)
}

#[cfg(test)]
#[path = "weathering_tests.rs"]
mod tests;
