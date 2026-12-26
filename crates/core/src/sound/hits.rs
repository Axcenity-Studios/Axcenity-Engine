//! What a blow sounds like: a short, dull thud by how hard it lands, a
//! duller one on a raised guard, and a body meeting the ground. Plain
//! data, so `gameplay` (which lands the blows) and `audio` (which plays
//! them) agree without either linking the other.
//!
//! The engine ships a set of CC0 recordings for each [`HitSet`], built
//! into the program (`assets/sounds/hits/`, with each file's source and
//! licence in `sources.json` beside them). Their sound IDs start with
//! [`BUILT_IN`]; `audio` reads them from the program, not the project. A
//! game replaces a set with its own files by putting Sounds named after
//! the set (`Light`, `Body`, `Heavy`, `Fall`) in a Folder named `Hits` in
//! SoundService: each Sound's `SoundId` is one take.

/// Sound IDs of the built-in hit takes start with this.
pub const BUILT_IN: &str = "builtin:hits/";

/// A set of takes for one kind of blow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HitSet {
    /// A light blow (a jab), and a blow on a raised guard.
    Light,
    /// A medium blow (a cross), and a parry.
    Body,
    /// A heavy blow or a knockdown.
    Heavy,
    /// A knocked-down body meeting the ground.
    Fall,
}

impl HitSet {
    pub const ALL: [HitSet; 4] = [HitSet::Light, HitSet::Body, HitSet::Heavy, HitSet::Fall];

    /// Its name, as a Sound that replaces it is named.
    pub fn as_str(self) -> &'static str {
        match self {
            HitSet::Light => "Light",
            HitSet::Body => "Body",
            HitSet::Heavy => "Heavy",
            HitSet::Fall => "Fall",
        }
    }

    /// The set named `name` (any case).
    pub fn from_name(name: &str) -> Option<HitSet> {
        Self::ALL
            .into_iter()
            .find(|set| set.as_str().eq_ignore_ascii_case(name))
    }

    /// The built-in takes' sound IDs (see [`BUILT_IN`]).
    pub fn built_in(self) -> Vec<String> {
        let file = self.as_str().to_ascii_lowercase();
        (1..=5)
            .map(|take| format!("{BUILT_IN}{file}_{take:02}.ogg"))
            .collect()
    }
}

/// Metres within which a blow is heard at full loudness, and past which
/// it isn't heard at all.
pub const DISTANCES_METRES: (f32, f32) = (2.5, 40.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_set_has_five_built_in_takes_named_after_it() {
        assert_eq!(
            HitSet::Light.built_in()[0],
            "builtin:hits/light_01.ogg".to_owned()
        );
        assert_eq!(HitSet::Fall.built_in().len(), 5);
        assert_eq!(HitSet::from_name("heavy"), Some(HitSet::Heavy));
        assert_eq!(HitSet::from_name("Shield"), None);
    }
}
