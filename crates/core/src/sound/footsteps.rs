//! What a footstep sounds like: the ground it lands on, blended with the
//! weather there (dry, wet, snowy), as layers of short sounds played
//! together ([`layers`]). Plain data, so `sim` (which finds the steps)
//! and `audio` (which plays them) agree without either linking the other.
//!
//! The engine ships one bank of CC0 recordings for each [`Bank`], built
//! into the program (`assets/sounds/footsteps/`, with each file's source
//! and licence in `sources.json` beside them). Their sound IDs start with
//! [`BUILT_IN`]; `audio` reads them from the program, not the project. A
//! game replaces a bank with its own files by putting Sounds named after
//! the bank (`Concrete`, `Wet`, ...) in a Folder named `Footsteps` in
//! SoundService: each Sound's `SoundId` is one take.

use crate::Material;

/// Sound IDs of the built-in footstep takes start with this.
pub const BUILT_IN: &str = "builtin:footsteps/";

/// What a foot lands on, as far as its sound goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Surface {
    /// Concrete, stone, brick, tiles, plastic: anything hard and dull.
    Concrete,
    Wood,
    Metal,
    /// Grass, moss and leaves.
    Grass,
    /// Bare earth and paths.
    Dirt,
    Gravel,
    Sand,
    /// Ground that is snow itself (a snowy terrain layer or part).
    Snow,
    /// Carpet, cloth, rubber: soft and quiet.
    Fabric,
    /// Shallow water.
    Water,
}

impl Surface {
    pub const ALL: [Surface; 10] = [
        Surface::Concrete,
        Surface::Wood,
        Surface::Metal,
        Surface::Grass,
        Surface::Dirt,
        Surface::Gravel,
        Surface::Sand,
        Surface::Snow,
        Surface::Fabric,
        Surface::Water,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Surface::Concrete => "Concrete",
            Surface::Wood => "Wood",
            Surface::Metal => "Metal",
            Surface::Grass => "Grass",
            Surface::Dirt => "Dirt",
            Surface::Gravel => "Gravel",
            Surface::Sand => "Sand",
            Surface::Snow => "Snow",
            Surface::Fabric => "Fabric",
            Surface::Water => "Water",
        }
    }

    /// The surface a part's `Material` sounds like.
    pub fn of_material(material: Material) -> Surface {
        match material {
            Material::Wood | Material::WoodPlanks => Surface::Wood,
            Material::Metal => Surface::Metal,
            Material::Sand => Surface::Sand,
            Material::Fabric | Material::Rubber => Surface::Fabric,
            Material::Plastic
            | Material::SmoothPlastic
            | Material::Marble
            | Material::Granite
            | Material::Concrete
            | Material::Slate
            | Material::Brick
            | Material::Glass
            | Material::Neon
            | Material::Ice => Surface::Concrete,
        }
    }

    /// The surface a name says, such as a `FootstepSurface` attribute
    /// ("Gravel"), a material variant or texture file ("Grass004_Color"),
    /// or a terrain layer ("Forest floor"). `None` when no word in it is
    /// known. Earlier words in [`KEYWORDS`] win, so "Sandstone" is stone
    /// and "Snowy rocks" snow.
    pub fn from_name(name: &str) -> Option<Surface> {
        let name = name.to_ascii_lowercase();
        if let Some(surface) = Surface::ALL
            .into_iter()
            .find(|surface| surface.as_str().eq_ignore_ascii_case(&name))
        {
            return Some(surface);
        }
        KEYWORDS
            .iter()
            .find(|(words, _)| words.iter().any(|word| name.contains(word)))
            .map(|&(_, surface)| surface)
    }

    /// How loud a plain step on it is, relative to concrete.
    fn gain(self) -> f32 {
        match self {
            Surface::Concrete => 0.8,
            Surface::Wood => 0.85,
            Surface::Metal => 0.75,
            Surface::Grass => 0.9,
            Surface::Dirt => 0.7,
            Surface::Gravel => 0.75,
            Surface::Sand => 0.55,
            Surface::Snow => 0.8,
            Surface::Fabric => 0.5,
            Surface::Water => 0.75,
        }
    }

    /// The takes a plain, dry step on it plays.
    fn bank(self) -> Bank {
        match self {
            Surface::Concrete => Bank::Concrete,
            Surface::Wood => Bank::Wood,
            Surface::Metal => Bank::Metal,
            Surface::Grass => Bank::Grass,
            Surface::Dirt => Bank::Dirt,
            Surface::Gravel => Bank::Gravel,
            Surface::Sand => Bank::Sand,
            Surface::Snow => Bank::Snow,
            Surface::Fabric => Bank::Fabric,
            Surface::Water => Bank::Splash,
        }
    }

    /// How rain changes a step on it.
    fn when_wet(self) -> Wet {
        match self {
            // Water films on hard ground and puddles in its dips.
            Surface::Concrete | Surface::Metal => Wet {
                layer: Some((Bank::Wet, 0.75)),
                dulls: 0.2,
                puddles: 0.4,
            },
            Surface::Wood => Wet {
                layer: Some((Bank::Wet, 0.6)),
                dulls: 0.25,
                puddles: 0.25,
            },
            // Earth turns to mud.
            Surface::Dirt => Wet {
                layer: Some((Bank::Mud, 0.8)),
                dulls: 0.5,
                puddles: 0.35,
            },
            Surface::Gravel => Wet {
                layer: Some((Bank::Wet, 0.45)),
                dulls: 0.15,
                puddles: 0.2,
            },
            Surface::Grass => Wet {
                layer: Some((Bank::Wet, 0.4)),
                dulls: 0.3,
                puddles: 0.0,
            },
            // Wet sand packs down: quieter, with a little squelch.
            Surface::Sand => Wet {
                layer: Some((Bank::Wet, 0.3)),
                dulls: 0.45,
                puddles: 0.0,
            },
            // Slush.
            Surface::Snow => Wet {
                layer: Some((Bank::Wet, 0.45)),
                dulls: 0.3,
                puddles: 0.0,
            },
            Surface::Fabric => Wet {
                layer: Some((Bank::Wet, 0.25)),
                dulls: 0.0,
                puddles: 0.0,
            },
            Surface::Water => Wet {
                layer: None,
                dulls: 0.0,
                puddles: 0.0,
            },
        }
    }
}

/// Words that name each surface, checked in order (see [`Surface::from_name`]).
const KEYWORDS: &[(&[&str], Surface)] = &[
    (&["snow", "frost", "slush"], Surface::Snow),
    (&["water", "puddle", "stream", "shallow"], Surface::Water),
    (
        &["gravel", "pebble", "rubble", "scree", "shingle"],
        Surface::Gravel,
    ),
    (
        &[
            "concrete", "stone", "rock", "cliff", "brick", "asphalt", "tile", "marble", "granite",
            "slate", "cobble", "paving", "pavement", "road", "plaster", "ceramic", "terrazzo",
            "glass",
        ],
        Surface::Concrete,
    ),
    (&["sand", "beach", "dune", "desert"], Surface::Sand),
    (
        &[
            "grass", "moss", "leaves", "leaf", "lawn", "meadow", "foliage", "hay", "straw",
        ],
        Surface::Grass,
    ),
    (
        &[
            "mud", "dirt", "soil", "ground", "earth", "clay", "forest", "trail", "mulch",
        ],
        Surface::Dirt,
    ),
    (
        &[
            "wood",
            "plank",
            "timber",
            "floorboard",
            "bark",
            "parquet",
            "deck",
        ],
        Surface::Wood,
    ),
    (
        &[
            "metal",
            "steel",
            "iron",
            "grate",
            "grating",
            "aluminium",
            "aluminum",
            "rust",
        ],
        Surface::Metal,
    ),
    (
        &[
            "carpet", "fabric", "rug", "cloth", "leather", "rubber", "foam",
        ],
        Surface::Fabric,
    ),
];

/// How rain changes a step on a surface.
struct Wet {
    /// The layer a wet step adds, at this much of the step's loudness.
    layer: Option<(Bank, f32)>,
    /// How much quieter the dry sound gets when soaked (0 to 1).
    dulls: f32,
    /// How loud splashes from puddles get when it's soaked.
    puddles: f32,
}

/// One set of takes, played as a layer of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Bank {
    Concrete,
    Wood,
    Metal,
    Grass,
    Dirt,
    Gravel,
    Sand,
    Snow,
    Fabric,
    /// A wet slap: water on a hard surface.
    Wet,
    /// Water splashing: puddles and wading.
    Splash,
    /// A squelch: wet earth.
    Mud,
}

impl Bank {
    pub const ALL: [Bank; 12] = [
        Bank::Concrete,
        Bank::Wood,
        Bank::Metal,
        Bank::Grass,
        Bank::Dirt,
        Bank::Gravel,
        Bank::Sand,
        Bank::Snow,
        Bank::Fabric,
        Bank::Wet,
        Bank::Splash,
        Bank::Mud,
    ];

    /// Its name: the name of a Sound in SoundService's `Footsteps` folder
    /// that replaces it.
    pub fn as_str(self) -> &'static str {
        match self {
            Bank::Concrete => "Concrete",
            Bank::Wood => "Wood",
            Bank::Metal => "Metal",
            Bank::Grass => "Grass",
            Bank::Dirt => "Dirt",
            Bank::Gravel => "Gravel",
            Bank::Sand => "Sand",
            Bank::Snow => "Snow",
            Bank::Fabric => "Fabric",
            Bank::Wet => "Wet",
            Bank::Splash => "Splash",
            Bank::Mud => "Mud",
        }
    }

    pub fn from_name(name: &str) -> Option<Bank> {
        Bank::ALL
            .into_iter()
            .find(|bank| bank.as_str().eq_ignore_ascii_case(name))
    }

    /// The built-in takes' sound IDs (see [`BUILT_IN`]).
    pub fn built_in(self) -> Vec<String> {
        let (file, count) = match self {
            Bank::Concrete => ("concrete", 5),
            Bank::Wood => ("wood", 9),
            Bank::Metal => ("metal", 3),
            Bank::Grass => ("grass", 5),
            Bank::Dirt => ("dirt", 10),
            Bank::Gravel => ("gravel", 5),
            Bank::Sand => ("sand", 3),
            Bank::Snow => ("snow", 10),
            Bank::Fabric => ("fabric", 5),
            Bank::Wet => ("wet", 3),
            Bank::Splash => ("splash", 5),
            Bank::Mud => ("mud", 5),
        };
        (1..=count)
            .map(|take| format!("{BUILT_IN}{file}_{take:02}.ogg"))
            .collect()
    }
}

/// The weather where a foot lands, as it sounds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepWeather {
    /// How wet the ground is, 0 to 1.
    pub wetness: f32,
    /// How much snow covers it, 0 to 1, and how thick it lies, in units.
    pub snow: f32,
    pub snow_thickness: f32,
    /// How hard rain falls there now, 0 to 1: fresh puddles splash more.
    pub rain: f32,
    /// How deep in water the foot is, in units (0 out of it).
    pub water_depth: f32,
}

/// How the character moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// Units a second across the ground.
    pub speed: f32,
    /// The speed it walks at (its `WalkSpeed`), for how hard it treads.
    pub walk_speed: f32,
    pub crouched: bool,
}

/// One sound of a step: takes from `bank`, at `volume` (an amplitude, 1
/// the take's own level) and `speed` (playback speed, so pitch).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub bank: Bank,
    pub volume: f32,
    pub speed: f32,
}

/// Quieter layers than this aren't played.
const QUIETEST: f32 = 0.03;

/// Snow this thick (units) or more covers the ground's own sound; less
/// lets some through.
const SNOW_COVERS: f32 = 0.2;

/// Water this deep (units) or more is wading: the splash is all there is.
const WADING: f32 = 0.6;

/// How loud a step is for how it moves: soft crouched, firmer running.
pub fn tread(gait: Gait) -> f32 {
    if gait.crouched {
        return 0.4;
    }
    let walk = gait.walk_speed.max(1.0);
    let pace = (gait.speed / walk).clamp(0.0, 2.0);
    // A slow walk 0.55, a walk 0.75, a run (twice the walk) 1.
    (0.5 + 0.25 * pace).clamp(0.5, 1.0)
}

/// The layers one footstep plays: the ground's own sound (each surface by
/// its share of the ground, `ground`), muffled by snow lying on it and by
/// water, with snow's crunch, a wet slap or squelch and puddle splashes
/// blended in by how snowy and wet it is there. Loudness is for `gait`.
pub fn layers(ground: &[(Surface, f32)], weather: StepWeather, gait: Gait) -> Vec<Layer> {
    let mut out: Vec<Layer> = Vec::new();
    let mut add = |bank: Bank, volume: f32| {
        if let Some(layer) = out.iter_mut().find(|layer| layer.bank == bank) {
            layer.volume += volume;
        } else {
            out.push(Layer {
                bank,
                volume,
                speed: 1.0,
            });
        }
    };
    let total: f32 = ground.iter().map(|&(_, share)| share.max(0.0)).sum();
    let ground: Vec<(Surface, f32)> = if total > 1e-4 {
        ground
            .iter()
            .map(|&(surface, share)| (surface, share.max(0.0) / total))
            .collect()
    } else {
        vec![(Surface::Concrete, 1.0)]
    };

    let wetness = weather.wetness.clamp(0.0, 1.0);
    let cover = weather.snow.clamp(0.0, 1.0);
    // How deep the snow is, as a share of what covers the ground's sound.
    let deep = (weather.snow_thickness.max(0.0) / SNOW_COVERS).clamp(0.0, 1.0);
    // The crunch: some for a dusting, all of it in a layer that covers.
    let crunch = cover * (0.45 + 0.55 * deep);
    // How much of the ground's own sound the snow hides.
    let hidden = cover * deep * 0.9;
    let wade = (weather.water_depth.max(0.0) / WADING).clamp(0.0, 1.0);
    let in_water = weather.water_depth > 0.02;
    // Rain wets what the snow doesn't cover.
    let soaked = wetness * (1.0 - hidden);
    // Puddles form as the ground soaks, and splash more in falling rain.
    let puddle = smoothstep(0.55, 1.0, soaked) * (0.7 + 0.3 * weather.rain.clamp(0.0, 1.0));

    for &(surface, share) in &ground {
        let wet = surface.when_wet();
        let own = share * surface.gain();
        let dry = own * (1.0 - hidden) * (1.0 - wet.dulls * soaked) * (1.0 - 0.8 * wade);
        add(surface.bank(), dry);
        if let Some((bank, level)) = wet.layer {
            add(bank, own * soaked * level * (1.0 - wade));
        }
        if !in_water {
            add(Bank::Splash, own * puddle * wet.puddles);
        }
    }
    if crunch > 0.0 {
        add(Bank::Snow, crunch * Surface::Snow.gain());
        // Snow in the rain is slush.
        add(Bank::Wet, crunch * wetness * 0.35);
    }
    if in_water {
        add(Bank::Splash, 0.45 + 0.55 * wade);
    }

    let tread = tread(gait);
    let speed = if gait.crouched {
        0.97
    } else if gait.speed > gait.walk_speed.max(1.0) * 1.3 {
        1.04
    } else {
        1.0
    };
    out.retain(|layer| layer.volume * tread >= QUIETEST);
    for layer in &mut out {
        layer.volume = (layer.volume * tread).min(1.5);
        layer.speed = speed;
    }
    out
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALK: Gait = Gait {
        speed: 16.0,
        walk_speed: 16.0,
        crouched: false,
    };

    fn volume(layers: &[Layer], bank: Bank) -> f32 {
        layers
            .iter()
            .find(|layer| layer.bank == bank)
            .map_or(0.0, |layer| layer.volume)
    }

    #[test]
    fn names_say_which_surface() {
        assert_eq!(
            Surface::from_name("Grass004_Color.png"),
            Some(Surface::Grass)
        );
        assert_eq!(
            Surface::from_name("PavingStones092"),
            Some(Surface::Concrete)
        );
        assert_eq!(Surface::from_name("Sandstone"), Some(Surface::Concrete));
        assert_eq!(Surface::from_name("Snowy rocks"), Some(Surface::Snow));
        assert_eq!(Surface::from_name("Gravel022"), Some(Surface::Gravel));
        assert_eq!(Surface::from_name("Forest floor"), Some(Surface::Dirt));
        assert_eq!(Surface::from_name("WoodFloor051"), Some(Surface::Wood));
        assert_eq!(Surface::from_name("metal grating"), Some(Surface::Metal));
        assert_eq!(Surface::from_name("Carpet"), Some(Surface::Fabric));
        assert_eq!(Surface::from_name("dirt"), Some(Surface::Dirt));
        assert_eq!(Surface::from_name("Layer 3"), None);
        assert_eq!(Surface::of_material(Material::WoodPlanks), Surface::Wood);
        assert_eq!(Surface::of_material(Material::Slate), Surface::Concrete);
    }

    #[test]
    fn every_bank_has_built_in_takes_that_ship() {
        for bank in Bank::ALL {
            let takes = bank.built_in();
            assert!(!takes.is_empty(), "{bank:?}");
            for take in takes {
                let file = take.strip_prefix(BUILT_IN).unwrap();
                let path = format!(
                    "{}/../../assets/sounds/footsteps/{file}",
                    env!("CARGO_MANIFEST_DIR")
                );
                assert!(std::path::Path::new(&path).is_file(), "{path}");
            }
            assert_eq!(Bank::from_name(bank.as_str()), Some(bank));
        }
    }

    #[test]
    fn a_dry_step_is_the_ground_alone() {
        let step = layers(&[(Surface::Wood, 1.0)], StepWeather::default(), WALK);
        assert_eq!(step.len(), 1);
        assert_eq!(step[0].bank, Bank::Wood);
    }

    #[test]
    fn rain_blends_a_wet_slap_and_puddles_into_hard_ground() {
        let dry = layers(&[(Surface::Concrete, 1.0)], StepWeather::default(), WALK);
        let damp = StepWeather {
            wetness: 0.4,
            ..StepWeather::default()
        };
        let soaked = StepWeather {
            wetness: 1.0,
            rain: 1.0,
            ..StepWeather::default()
        };
        let damp = layers(&[(Surface::Concrete, 1.0)], damp, WALK);
        let soaked = layers(&[(Surface::Concrete, 1.0)], soaked, WALK);
        assert!(volume(&damp, Bank::Wet) > 0.0);
        assert_eq!(volume(&damp, Bank::Splash), 0.0, "no puddles yet");
        assert!(volume(&soaked, Bank::Wet) > volume(&damp, Bank::Wet));
        assert!(volume(&soaked, Bank::Splash) > 0.0);
        assert!(volume(&soaked, Bank::Concrete) < volume(&dry, Bank::Concrete));
    }

    #[test]
    fn wet_earth_squelches() {
        let wet = StepWeather {
            wetness: 0.8,
            ..StepWeather::default()
        };
        let step = layers(&[(Surface::Dirt, 1.0)], wet, WALK);
        assert!(volume(&step, Bank::Mud) > 0.0);
        assert_eq!(volume(&step, Bank::Wet), 0.0);
    }

    #[test]
    fn deep_snow_hides_the_ground_and_a_dusting_lets_it_through() {
        let deep = StepWeather {
            snow: 1.0,
            snow_thickness: 0.6,
            ..StepWeather::default()
        };
        let dusting = StepWeather {
            snow: 0.5,
            snow_thickness: 0.04,
            ..StepWeather::default()
        };
        let deep = layers(&[(Surface::Grass, 1.0)], deep, WALK);
        let dusting = layers(&[(Surface::Grass, 1.0)], dusting, WALK);
        assert!(volume(&deep, Bank::Snow) > volume(&deep, Bank::Grass) * 4.0);
        assert!(volume(&dusting, Bank::Grass) > volume(&dusting, Bank::Snow));
        assert!(volume(&dusting, Bank::Snow) > 0.0);
    }

    #[test]
    fn mixed_ground_plays_each_surface_by_its_share() {
        let step = layers(
            &[(Surface::Grass, 3.0), (Surface::Dirt, 1.0)],
            StepWeather::default(),
            WALK,
        );
        assert!(volume(&step, Bank::Grass) > volume(&step, Bank::Dirt) * 2.0);
        assert!(volume(&step, Bank::Dirt) > 0.0);
    }

    #[test]
    fn wading_splashes_and_drowns_the_ground() {
        let wading = StepWeather {
            water_depth: 0.8,
            ..StepWeather::default()
        };
        let step = layers(&[(Surface::Sand, 1.0)], wading, WALK);
        assert!(volume(&step, Bank::Splash) > volume(&step, Bank::Sand) * 4.0);
    }

    #[test]
    fn running_treads_harder_than_walking_and_crouching_softest() {
        let run = Gait {
            speed: 32.0,
            ..WALK
        };
        let crouch = Gait {
            speed: 8.0,
            crouched: true,
            ..WALK
        };
        assert!(tread(run) > tread(WALK));
        assert!(tread(crouch) < tread(WALK));
    }
}
