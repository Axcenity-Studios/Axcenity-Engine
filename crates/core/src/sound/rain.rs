//! What the rain falls on round the listener, as far as its sound goes
//! (Paul, 2026-12-24: rain on metal, glass or other materials should
//! sound different). `sim::RainSurfaces` finds it with rays down through
//! the rain round the listener; the audio crate's weather synth gives each
//! surface its own sound: recordings of rain on a pavement, a metal roof,
//! a window, wooden boards and a lake, a soft crackle in leaves and a dull
//! patter on soft ground.

use crate::Material;
use crate::sound::footsteps::Surface;

/// A kind of surface rain sounds different on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RainSurface {
    /// Concrete, stone, asphalt, tiles, plastic: a bright fizz of splashes.
    Hard,
    /// Sheet metal: a dense, damped patter.
    Metal,
    /// Glass and ice: drops tapping a pane.
    Glass,
    /// Wood: rain on boards.
    Wood,
    /// Plants' leaves: a soft, busy crackle.
    Leaves,
    /// Grass, earth, sand, snow and cloth: a muffled patter.
    Soft,
    /// Water: a soft fizz with small plops.
    Water,
}

impl RainSurface {
    pub const ALL: [RainSurface; 7] = [
        RainSurface::Hard,
        RainSurface::Metal,
        RainSurface::Glass,
        RainSurface::Wood,
        RainSurface::Leaves,
        RainSurface::Soft,
        RainSurface::Water,
    ];

    /// Its place in [`RainMix`]'s shares.
    pub fn index(self) -> usize {
        self as usize
    }

    /// What rain sounds like on ground a foot would call `surface`.
    pub fn of_footstep(surface: Surface) -> RainSurface {
        match surface {
            Surface::Concrete | Surface::Gravel => RainSurface::Hard,
            Surface::Wood => RainSurface::Wood,
            Surface::Metal => RainSurface::Metal,
            Surface::Grass | Surface::Dirt | Surface::Sand | Surface::Snow | Surface::Fabric => {
                RainSurface::Soft
            }
            Surface::Water => RainSurface::Water,
        }
    }

    /// What rain sounds like on something named `name` (a model's own
    /// material, a material variant, a texture): glass by its name
    /// ([`is_glass_name`]), else as a footstep on it would sound.
    pub fn from_name(name: &str) -> Option<RainSurface> {
        if is_glass_name(name) {
            return Some(RainSurface::Glass);
        }
        // Roofs' words first: wooden shingles are wood, not gravel.
        let lower = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
        if has(&[
            "corrugated",
            "zinc",
            "galvan",
            "tinroof",
            "tin_roof",
            "tin roof",
        ]) {
            return Some(RainSurface::Metal);
        }
        if has(&["wood", "timber", "plank", "shake"]) {
            return Some(RainSurface::Wood);
        }
        Surface::from_name(name).map(RainSurface::of_footstep)
    }

    /// What rain sounds like on a part of `material`: as a footstep does,
    /// but glass and ice tap rather than sound like concrete.
    pub fn of_material(material: Material) -> RainSurface {
        match material {
            Material::Glass | Material::Ice => RainSurface::Glass,
            material => RainSurface::of_footstep(Surface::of_material(material)),
        }
    }
}

/// Whether `name` (a material's, a part's, a texture's) is a window's
/// glass: it says glass, glazing, a pane, a windscreen, or a window that
/// isn't its frame, sill, trim, shutter or box. Paul (2026-12-25): the
/// panes of an imported house are only its model's materials.
pub fn is_glass_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(&["glass", "glazing", "windscreen", "windshield"]) {
        return true;
    }
    let pane = name.contains("pane") && !name.contains("panel");
    let window = name.contains("window")
        && !has(&["frame", "sill", "trim", "shutter", "box", "ledge", "casing"]);
    pane || window
}

/// How much of the rain heard falls on each [`RainSurface`]: shares that
/// add up to 1 (all on hard ground when nothing was found).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RainMix(pub [f32; 7]);

impl Default for RainMix {
    fn default() -> Self {
        RainMix::only(RainSurface::Hard)
    }
}

impl RainMix {
    /// All of it on `surface`.
    pub fn only(surface: RainSurface) -> Self {
        let mut shares = [0.0; 7];
        shares[surface.index()] = 1.0;
        RainMix(shares)
    }

    /// The shares of `weights` (any size, each at least 0), or all on hard
    /// ground when they come to nothing.
    pub fn from_weights(weights: [f32; 7]) -> Self {
        let weights = weights.map(|weight| {
            if weight.is_finite() {
                weight.max(0.0)
            } else {
                0.0
            }
        });
        let total: f32 = weights.iter().sum();
        if total <= 1e-6 {
            return RainMix::default();
        }
        RainMix(weights.map(|weight| weight / total))
    }

    /// The share on `surface`.
    pub fn share(&self, surface: RainSurface) -> f32 {
        self.0[surface.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_add_up_and_glass_rings_apart_from_concrete() {
        let mix = RainMix::from_weights([1.0, 3.0, 0.0, 0.0, 0.0, 0.0, f32::NAN]);
        assert!((mix.share(RainSurface::Metal) - 0.75).abs() < 1e-6);
        assert!((mix.0.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert_eq!(RainMix::from_weights([0.0; 7]), RainMix::default());
        assert_eq!(
            RainSurface::of_material(Material::Glass),
            RainSurface::Glass
        );
        assert_eq!(
            RainSurface::of_material(Material::Concrete),
            RainSurface::Hard
        );
        assert_eq!(
            RainSurface::of_material(Material::Metal),
            RainSurface::Metal
        );
        assert_eq!(RainSurface::of_footstep(Surface::Grass), RainSurface::Soft);
    }

    #[test]
    fn a_window_pane_is_known_by_its_name() {
        for glass in [
            "Glass",
            "WindowGlass_02",
            "M_Window",
            "pane",
            "Glazing",
            "windshield",
        ] {
            assert_eq!(
                RainSurface::from_name(glass),
                Some(RainSurface::Glass),
                "{glass}"
            );
        }
        for not in [
            "WindowFrame",
            "window_sill",
            "Panel_Wood",
            "Shutters_window",
        ] {
            assert!(!is_glass_name(not), "{not}");
        }
        assert_eq!(
            RainSurface::from_name("WoodPlanks"),
            Some(RainSurface::Wood)
        );
        assert_eq!(
            RainSurface::from_name("Roof_WoodShingles"),
            Some(RainSurface::Wood)
        );
        assert_eq!(
            RainSurface::from_name("AsphaltShingles"),
            Some(RainSurface::Hard)
        );
        assert_eq!(
            RainSurface::from_name("CorrugatedRoof"),
            Some(RainSurface::Metal)
        );
        assert_eq!(RainSurface::from_name("Siding"), None);
    }
}
