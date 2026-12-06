//! The Climate's biome presets: four seasons each, in game days and
//! degrees Celsius. A season with a `ClimateSeason` override in the
//! Climate takes that instead (`docs/world/climate.md`).

use super::SeasonProfile;

/// One biome preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biome {
    /// `Enum.ClimateBiome`'s item.
    pub name: &'static str,
    /// Spring, Summer, Autumn and Winter.
    pub seasons: [SeasonProfile; 4],
}

/// A season's values in the order `SeasonProfile` lists them, so the
/// table below reads as one row per season.
#[allow(clippy::too_many_arguments)]
const fn season(
    length: f64,
    low: f64,
    high: f64,
    chance: f64,
    storm_hours: (f64, f64),
    dry_spell_hours: (f64, f64),
    intensity: (f64, f64),
) -> SeasonProfile {
    SeasonProfile {
        length,
        min_temperature: low,
        max_temperature: high,
        precipitation_chance: chance,
        storm_hours,
        dry_spell_hours,
        intensity,
    }
}

/// The presets, in `Enum.ClimateBiome`'s order. Seasons are a week of
/// game days each (boreal winters longer), so a year passes in a few
/// sessions at the default `DayLength`.
pub const BIOMES: [Biome; 4] = [
    Biome {
        name: "TemperateForest",
        seasons: [
            season(7.0, 4.0, 15.0, 0.45, (2.0, 10.0), (8.0, 30.0), (0.3, 0.7)),
            season(7.0, 14.0, 26.0, 0.35, (1.0, 5.0), (12.0, 48.0), (0.4, 1.0)),
            season(7.0, 5.0, 15.0, 0.45, (3.0, 12.0), (8.0, 30.0), (0.3, 0.8)),
            season(7.0, -6.0, 2.0, 0.4, (4.0, 16.0), (10.0, 36.0), (0.3, 0.8)),
        ],
    },
    Biome {
        name: "Boreal",
        seasons: [
            season(5.0, -4.0, 8.0, 0.35, (2.0, 8.0), (10.0, 36.0), (0.3, 0.6)),
            season(6.0, 10.0, 21.0, 0.4, (1.0, 6.0), (12.0, 40.0), (0.3, 0.9)),
            season(5.0, -2.0, 8.0, 0.45, (3.0, 12.0), (8.0, 30.0), (0.3, 0.7)),
            season(
                12.0,
                -24.0,
                -12.0,
                0.4,
                (4.0, 18.0),
                (12.0, 48.0),
                (0.3, 0.8),
            ),
        ],
    },
    Biome {
        name: "Alpine",
        seasons: [
            season(6.0, -5.0, 6.0, 0.5, (3.0, 12.0), (8.0, 30.0), (0.3, 0.8)),
            season(6.0, 4.0, 16.0, 0.45, (1.0, 6.0), (10.0, 36.0), (0.4, 1.0)),
            season(6.0, -4.0, 6.0, 0.5, (3.0, 14.0), (8.0, 30.0), (0.3, 0.8)),
            season(
                10.0,
                -16.0,
                -6.0,
                0.55,
                (6.0, 24.0),
                (10.0, 40.0),
                (0.4, 1.0),
            ),
        ],
    },
    Biome {
        name: "Arid",
        seasons: [
            season(7.0, 12.0, 28.0, 0.08, (1.0, 3.0), (48.0, 240.0), (0.4, 0.9)),
            season(7.0, 24.0, 40.0, 0.04, (0.5, 2.0), (72.0, 336.0), (0.6, 1.0)),
            season(7.0, 12.0, 29.0, 0.08, (1.0, 3.0), (48.0, 240.0), (0.4, 0.9)),
            season(7.0, 2.0, 17.0, 0.12, (2.0, 6.0), (36.0, 168.0), (0.3, 0.7)),
        ],
    },
];

/// The biome called `name`, ignoring case and spaces ("temperate forest"
/// is TemperateForest).
pub fn biome(name: &str) -> Option<&'static Biome> {
    let squash = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = squash(name);
    BIOMES.iter().find(|biome| squash(biome.name) == wanted)
}

/// The presets' names, in order.
pub fn biome_names() -> [&'static str; 4] {
    BIOME_NAMES
}

/// `Enum.ClimateBiome`'s items: the presets' names, in order.
pub const BIOME_NAMES: [&str; 4] = ["TemperateForest", "Boreal", "Alpine", "Arid"];
