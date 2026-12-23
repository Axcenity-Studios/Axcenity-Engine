//! Ready-made acoustic values for the surfaces buildings are made of, for
//! a material file's `soundAbsorption` and `soundInsulation` (the material
//! editor's Acoustics presets; Paul's building acoustics ask, 2026-12-23).
//!
//! Absorption is the share of the sound reaching a surface that it soaks
//! up, averaged over speech frequencies, as published absorption tables
//! give it (the noise reduction coefficient); insulation is what a piece
//! as built stops of the sound through it, in decibels (the weighted sound
//! reduction index, Rw). Both are typical values: a real wall's depend on
//! how it's built.

/// One preset: its name, as the material editor shows it, and its values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AcousticPreset {
    pub name: &'static str,
    /// The share of the sound reaching it that it soaks up, 0 to 1.
    pub absorption: f32,
    /// What a piece of it stops of the sound through it, in decibels.
    pub insulation: f32,
}

const fn preset(name: &'static str, absorption: f32, insulation: f32) -> AcousticPreset {
    AcousticPreset {
        name,
        absorption,
        insulation,
    }
}

/// The presets, from the hardest walls to the softest furnishings.
pub const ACOUSTIC_PRESETS: [AcousticPreset; 13] = [
    // A 150 mm cast wall or floor slab.
    preset("Concrete", 0.02, 52.0),
    // A brick wall one brick thick, plastered.
    preset("Brick", 0.03, 48.0),
    // Plaster on masonry.
    preset("Plaster", 0.03, 45.0),
    // A stud wall of plasterboard either side, no fill.
    preset("Drywall", 0.05, 36.0),
    // A double-glazed window.
    preset("Double glazing", 0.03, 33.0),
    // A solid timber door.
    preset("Solid door", 0.06, 30.0),
    // A single pane of window glass.
    preset("Glass pane", 0.04, 28.0),
    // Timber boards or panelling on battens.
    preset("Wood panel", 0.1, 25.0),
    // A hollow-core interior door.
    preset("Hollow door", 0.08, 20.0),
    // Glazed tiles: they reflect nearly everything.
    preset("Tile", 0.01, 15.0),
    // Foam or fibre panels on a wall or ceiling.
    preset("Acoustic panel", 0.85, 10.0),
    // A heavy curtain hung clear of the wall.
    preset("Curtain", 0.5, 5.0),
    // Carpet with underlay, laid on a floor.
    preset("Carpet", 0.3, 3.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_in_range_named_once_and_hardest_first() {
        let mut names = std::collections::HashSet::new();
        for preset in ACOUSTIC_PRESETS {
            assert!(names.insert(preset.name), "{} twice", preset.name);
            assert!((0.0..=1.0).contains(&preset.absorption), "{preset:?}");
            assert!((0.0..=120.0).contains(&preset.insulation), "{preset:?}");
        }
        assert!(
            ACOUSTIC_PRESETS
                .windows(2)
                .all(|pair| pair[0].insulation >= pair[1].insulation)
        );
    }
}
