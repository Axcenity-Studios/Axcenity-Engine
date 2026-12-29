//! A debris recipe (`.axdebris`): what kind of thing it is (a boulder, a
//! pebble, a stick, a log...), which environment it belongs to (that picks
//! the stone, the wood and what settles on them), its seed, size, a few
//! shape settings and how much detail it gets. The same recipe always
//! gives the same model and textures.

use serde::{Deserialize, Serialize};

/// The newest recipe format this engine reads.
pub const DEBRIS_FORMAT: u32 = 1;

/// What a recipe makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// A big rock, about as tall as a person's waist to their chest.
    #[default]
    Boulder,
    /// A rock a person could just about lift.
    Rock,
    /// A hand-sized stone, for scattering in their hundreds.
    Stone,
    /// A small rounded pebble, for gravel and stream beds.
    Pebble,
    /// A flat, wide piece of rock, lying or tilted.
    Slab,
    /// A tall rock face that sticks out of the ground.
    Outcrop,
    /// A tall, blocky piece of a cliff: flat faces meeting at sharp
    /// corners, cut by deep joints and a few ledges, for building a rock
    /// face from (the Coast tool stands them in a cliff's face).
    Crag,
    /// A thin dead stick.
    Stick,
    /// A fallen branch with a few side limbs.
    Branch,
    /// A fallen trunk with broken or sawn ends.
    Log,
    /// What's left of a felled or snapped tree: a short, flared trunk with
    /// its roots spreading over the ground.
    Stump,
}

impl Kind {
    pub const ALL: [Kind; 11] = [
        Kind::Boulder,
        Kind::Rock,
        Kind::Stone,
        Kind::Pebble,
        Kind::Slab,
        Kind::Outcrop,
        Kind::Crag,
        Kind::Stick,
        Kind::Branch,
        Kind::Log,
        Kind::Stump,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Boulder => "Boulder",
            Kind::Rock => "Rock",
            Kind::Stone => "Stone",
            Kind::Pebble => "Pebble",
            Kind::Slab => "Slab",
            Kind::Outcrop => "Outcrop",
            Kind::Crag => "Crag",
            Kind::Stick => "Stick",
            Kind::Branch => "Branch",
            Kind::Log => "Log",
            Kind::Stump => "Stump",
        }
    }

    /// What it is, in a sentence (the editor's hints).
    pub fn description(self) -> &'static str {
        match self {
            Kind::Boulder => "A big rock, waist to chest high, with cut faces and cracks.",
            Kind::Rock => "A rock about knee high, one a person could just about lift.",
            Kind::Stone => "A hand-sized stone, for scattering by the hundred.",
            Kind::Pebble => "A small rounded pebble, for gravel and stream beds.",
            Kind::Slab => "A flat, wide piece of rock, lying or tilted.",
            Kind::Outcrop => "A tall rock face sticking out of the ground.",
            Kind::Crag => {
                "A tall, blocky piece of cliff with sharp corners, deep joints and ledges."
            }
            Kind::Stick => "A thin dead stick, broken at the ends.",
            Kind::Branch => "A fallen branch with a few side limbs.",
            Kind::Log => "A fallen trunk, snapped or sawn at its ends.",
            Kind::Stump => "A tree stump with its roots spread over the ground.",
        }
    }

    /// Whether it's made of wood (else of stone).
    pub fn is_wood(self) -> bool {
        matches!(self, Kind::Stick | Kind::Branch | Kind::Log | Kind::Stump)
    }

    /// Its usual longest side, in units (1 unit = 0.35 m).
    pub fn default_size(self) -> f32 {
        match self {
            Kind::Boulder => 5.0,
            Kind::Rock => 2.0,
            Kind::Stone => 0.7,
            Kind::Pebble => 0.25,
            Kind::Slab => 5.0,
            Kind::Outcrop => 12.0,
            Kind::Crag => 24.0,
            Kind::Stick => 3.0,
            Kind::Branch => 7.0,
            Kind::Log => 12.0,
            Kind::Stump => 5.0,
        }
    }

    /// The sizes the editor's slider offers, in units.
    pub fn size_range(self) -> (f32, f32) {
        let size = self.default_size();
        (size * 0.25, size * 3.0)
    }

    /// The shape settings it starts with.
    pub fn default_shape(self) -> Shape {
        let shape = Shape::default();
        match self {
            Kind::Boulder => shape,
            Kind::Rock => Shape {
                length: 1.4,
                height: 0.75,
                ..shape
            },
            Kind::Stone => Shape {
                length: 1.5,
                height: 0.6,
                sharpness: 0.45,
                roughness: 0.4,
                cracks: 0.2,
                ..shape
            },
            Kind::Pebble => Shape {
                length: 1.4,
                height: 0.55,
                sharpness: 0.1,
                roughness: 0.2,
                cracks: 0.0,
                ..shape
            },
            Kind::Slab => Shape {
                length: 1.3,
                height: 0.25,
                sharpness: 0.75,
                cracks: 0.4,
                layers: 0.4,
                ..shape
            },
            Kind::Outcrop => Shape {
                length: 1.2,
                height: 1.4,
                sharpness: 0.85,
                cracks: 0.6,
                layers: 0.3,
                ..shape
            },
            // Taller than wide, deeper than a slab: a cliff's buttress.
            Kind::Crag => Shape {
                length: 1.5,
                height: 2.2,
                sharpness: 1.0,
                roughness: 0.35,
                cracks: 0.7,
                layers: 0.35,
                ..shape
            },
            Kind::Stick => Shape {
                thickness: 0.5,
                bend: 0.4,
                forks: 1,
                ..shape
            },
            Kind::Branch => Shape {
                thickness: 0.5,
                bend: 0.5,
                forks: 3,
                ..shape
            },
            Kind::Log => Shape {
                thickness: 0.5,
                bend: 0.15,
                forks: 2,
                ..shape
            },
            // Its side limbs are its roots.
            Kind::Stump => Shape {
                thickness: 0.5,
                bend: 0.5,
                forks: 5,
                ..shape
            },
        }
    }

    /// The name of its recipe and model files.
    pub fn file_stem(self) -> &'static str {
        self.name()
    }
}

/// Where the debris lies: the stone it's made of, the wood, and what
/// settles on top of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Environment {
    /// Grey granite with moss on top, dark damp wood.
    #[default]
    Forest,
    /// Layered sandstone dusted with sand, sun-bleached dry wood.
    Desert,
    /// Grey granite under a cap of snow, dark wet wood.
    Snow,
    /// Smooth, water-worn stones, pale driftwood.
    Riverbed,
    /// Grey rock spotted with lichen, weathered pine.
    Mountain,
    /// Dark porous basalt with grey ash, charred wood.
    Volcanic,
}

impl Environment {
    pub const ALL: [Environment; 6] = [
        Environment::Forest,
        Environment::Desert,
        Environment::Snow,
        Environment::Riverbed,
        Environment::Mountain,
        Environment::Volcanic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Environment::Forest => "Forest",
            Environment::Desert => "Desert",
            Environment::Snow => "Snow",
            Environment::Riverbed => "Riverbed",
            Environment::Mountain => "Mountain",
            Environment::Volcanic => "Volcanic",
        }
    }

    /// What it looks like, in a sentence (the editor's hints).
    pub fn description(self) -> &'static str {
        match self {
            Environment::Forest => "Gray granite with moss on top; dark, damp wood.",
            Environment::Desert => "Layered sandstone dusted with sand; sun-bleached dry wood.",
            Environment::Snow => "Gray granite under a soft cap of snow; dark wet wood.",
            Environment::Riverbed => "Smooth, water-worn stones; pale driftwood.",
            Environment::Mountain => "Gray rock spotted with lichen; weathered pine.",
            Environment::Volcanic => "Dark, pitted basalt with gray ash; charred wood.",
        }
    }
}

/// How fine the model and its textures are. Simpler copies for far away
/// are always made, and a detailed enough rock draws as virtualized
/// geometry, so even Cinematic costs little in the distance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Detail {
    Low,
    #[default]
    Medium,
    High,
    /// Close-up quality: hundreds of thousands of triangles for a big rock,
    /// and textures up to 3072 texels across.
    Cinematic,
}

impl Detail {
    pub const ALL: [Detail; 4] = [Detail::Low, Detail::Medium, Detail::High, Detail::Cinematic];

    pub fn name(self) -> &'static str {
        match self {
            Detail::Low => "Low",
            Detail::Medium => "Medium",
            Detail::High => "High",
            Detail::Cinematic => "Cinematic",
        }
    }

    /// Grid cells along each of a rock's six faces, for a boulder.
    pub(super) fn rock_cells(self) -> f32 {
        match self {
            Detail::Low => 16.0,
            Detail::Medium => 32.0,
            Detail::High => 56.0,
            Detail::Cinematic => 128.0,
        }
    }

    /// Texels per unit of surface.
    pub(super) fn texels_per_unit(self) -> f32 {
        match self {
            Detail::Low => 64.0,
            Detail::Medium => 128.0,
            Detail::High => 224.0,
            Detail::Cinematic => 384.0,
        }
    }

    /// How many times finer the wood's rings and sides are than Low's.
    pub(super) fn wood_density(self) -> f32 {
        match self {
            Detail::Low => 1.0,
            Detail::Medium => 1.6,
            Detail::High => 2.4,
            Detail::Cinematic => 4.0,
        }
    }
}

/// The settings that shape it. Rocks use the first group, wood the second.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    /// How much longer than wide (1 = as long as wide).
    pub length: f32,
    /// How tall for its width (1 = as tall as wide).
    pub height: f32,
    /// 0 rounded and worn to 1 sharp, flat cut faces.
    pub sharpness: f32,
    /// How bumpy its surface is, 0 to 1.
    pub roughness: f32,
    /// How deep and many its cracks are, 0 to 1.
    pub cracks: f32,
    /// How strongly it shows layers (strata), 0 to 1.
    pub layers: f32,
    /// How deep it sits in the ground: the share of its height cut flat
    /// underneath, 0 to 0.5.
    pub buried: f32,

    /// Wood: how thick for its kind, 0 to 1.
    pub thickness: f32,
    /// Wood: how much it bends and wanders, 0 to 1.
    pub bend: f32,
    /// Wood: side limbs (a branch's), 0 to 6.
    pub forks: u32,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            length: 1.25,
            height: 0.8,
            sharpness: 0.6,
            roughness: 0.5,
            cracks: 0.35,
            layers: 0.0,
            buried: 0.2,
            thickness: 0.5,
            bend: 0.3,
            forks: 2,
        }
    }
}

/// The generator version a recipe file's model was last made with (its
/// `generator`; 1 for files from before it was noted). A piece made by an
/// older one is made again.
pub fn made_with(text: &str) -> u32 {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| value.get("generator")?.as_u64())
        .map_or(1, |version| version as u32)
}

/// A debris recipe: everything a piece of debris is made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebrisRecipe {
    /// The file format ([`DEBRIS_FORMAT`]).
    pub format: u32,
    pub kind: Kind,
    pub environment: Environment,
    /// Each seed gives another rock or stick of the same kind.
    pub seed: u64,
    /// Its longest side, in units (1 unit = 0.35 m).
    pub size: f32,
    pub shape: Shape,
    /// How much moss, snow, sand or ash settles on it, 0 to 1 (the
    /// environment's own amount at 0.5).
    pub cover: f32,
    /// How many fungi grow on a log or stump, 0 to 1 (the environment's
    /// own amount at 0.5; none where none grow).
    pub fungi: f32,
    /// A tint over its colour, linear (white leaves it as photographed).
    pub tint: [f32; 3],
    pub detail: Detail,
}

impl Default for DebrisRecipe {
    fn default() -> Self {
        Self::new(Kind::Boulder, Environment::Forest)
    }
}

impl DebrisRecipe {
    /// `kind` in `environment`, with its usual size and shape.
    pub fn new(kind: Kind, environment: Environment) -> Self {
        Self {
            format: DEBRIS_FORMAT,
            kind,
            environment,
            seed: 0,
            size: kind.default_size(),
            shape: kind.default_shape(),
            cover: 0.5,
            fungi: 0.5,
            tint: [1.0, 1.0, 1.0],
            detail: Detail::Medium,
        }
    }

    /// Reads a recipe from its file's text.
    pub fn from_json(text: &str) -> Result<DebrisRecipe, String> {
        let recipe: DebrisRecipe = serde_json::from_str(text)
            .map_err(|error| format!("isn't a debris recipe: {error}"))?;
        if recipe.format > DEBRIS_FORMAT {
            return Err(format!(
                "was written by a newer engine (format {}, this one reads {DEBRIS_FORMAT})",
                recipe.format
            ));
        }
        Ok(recipe.clamped())
    }

    /// The recipe as its file's text, noting the generator that makes it
    /// ([`made_with`]).
    pub fn to_json(&self) -> String {
        let mut value = serde_json::to_value(self).expect("a recipe is plain data");
        if let Some(fields) = value.as_object_mut() {
            fields.insert(
                "generator".to_owned(),
                super::DEBRIS_GENERATOR_VERSION.into(),
            );
        }
        serde_json::to_string_pretty(&value).expect("a recipe is plain data") + "\n"
    }

    /// Every setting within its range (a hand-edited file may not be).
    pub fn clamped(mut self) -> Self {
        let finite = |value: f32, default: f32| if value.is_finite() { value } else { default };
        let defaults = self.kind.default_shape();
        let (low, high) = self.kind.size_range();
        self.size = finite(self.size, self.kind.default_size()).clamp(low * 0.1, high * 4.0);
        let s = &mut self.shape;
        s.length = finite(s.length, defaults.length).clamp(1.0, 4.0);
        s.height = finite(s.height, defaults.height).clamp(0.1, 2.0);
        for (value, default) in [
            (&mut s.sharpness, defaults.sharpness),
            (&mut s.roughness, defaults.roughness),
            (&mut s.cracks, defaults.cracks),
            (&mut s.layers, defaults.layers),
            (&mut s.thickness, defaults.thickness),
            (&mut s.bend, defaults.bend),
        ] {
            *value = finite(*value, default).clamp(0.0, 1.0);
        }
        s.buried = finite(s.buried, defaults.buried).clamp(0.0, 0.5);
        s.forks = s.forks.min(8);
        self.cover = finite(self.cover, 0.5).clamp(0.0, 1.0);
        self.fungi = finite(self.fungi, 0.5).clamp(0.0, 1.0);
        for channel in &mut self.tint {
            *channel = finite(*channel, 1.0).clamp(0.0, 2.0);
        }
        self
    }

    /// Its name as the editor shows it: "Forest Boulder".
    pub fn title(&self) -> String {
        format!("{} {}", self.environment.name(), self.kind.name())
    }
}
