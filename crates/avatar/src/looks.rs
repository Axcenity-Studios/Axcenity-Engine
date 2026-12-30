//! Telling characters apart (the first-game walk, 2026-12-30: both players
//! and the enemy were the same man in the same navy shirt, so nobody could
//! tell who was who or who was hitting whom).
//!
//! A character in just the default game character's outfit
//! ([`wears_default_outfit`]) can be put in a plain white T-shirt dyed one
//! colour in place of the navy shirt ([`wear_plain_top`]): every player
//! after the first gets one of [`PLAYER_COLOURS`] as they spawn, and an
//! Enemy Fighter [`ENEMY_COLOUR`]. A character dressed some other way (a
//! player's own saved character, clothes the developer picked) keeps its
//! look. A tint multiplies a material's colour, so only a white garment
//! can take any colour.

use std::collections::BTreeSet;

use crate::{Colour, Description, Library, MaterialValue, WornItem};

/// The default game character's top: the navy shirt.
pub const DEFAULT_TOP: &str = "makehuman/male-casualsuit01-shirt";
/// What the default game character wears over its base's own default
/// items (the project crate's `DEFAULT_GAME_OUTFIT`).
pub const DEFAULT_OUTFIT: [&str; 4] = [
    DEFAULT_TOP,
    "makehuman/male-casualsuit01-jeans",
    "makehuman/shoes01",
    "makehuman/hair-short02",
];
/// The plain white T-shirt that takes a colour.
pub const PLAIN_TOP: &str = "makehuman/crude-male-shirt";
/// [`PLAIN_TOP`]'s one material.
const PLAIN_TOP_MATERIAL: &str = "CrudeMaleShirt";

/// The second player's shirt, the third's, and so on round.
pub const PLAYER_COLOURS: [Colour; 4] = [
    Colour([235, 150, 40]),
    Colour([60, 175, 95]),
    Colour([150, 95, 210]),
    Colour([235, 205, 60]),
];

/// An Enemy Fighter's shirt.
pub const ENEMY_COLOUR: Colour = Colour([200, 40, 40]);

/// The shirt of the player `n` places after the first (0: the second).
pub fn player_colour(n: usize) -> Colour {
    PLAYER_COLOURS[n % PLAYER_COLOURS.len()]
}

/// Whether `description` wears just the default game character's clothes,
/// as they come: its base's default items and [`DEFAULT_OUTFIT`] (those
/// `library` has), none swapped, recoloured or changed.
pub fn wears_default_outfit(description: &Description, library: &Library) -> bool {
    let base_items = library
        .base(&description.base)
        .map(|base| base.defaults.items.clone())
        .unwrap_or_default();
    let expected: BTreeSet<&str> = base_items
        .iter()
        .map(String::as_str)
        .chain(
            DEFAULT_OUTFIT
                .into_iter()
                .filter(|id| library.item(id).is_some()),
        )
        .collect();
    let worn: BTreeSet<&str> = description
        .items
        .iter()
        .map(|worn| worn.id.as_str())
        .collect();
    let as_they_come = description.items.iter().all(|worn| {
        worn.variant.is_none()
            && worn.materials.is_empty()
            && worn.parameters.is_empty()
            && worn.transform.is_none()
    });
    worn == expected && as_they_come
}

/// Puts `description` in [`PLAIN_TOP`] dyed `colour`, in place of
/// [`DEFAULT_TOP`]. False, changing nothing, when it doesn't wear just the
/// default outfit ([`wears_default_outfit`]: it was dressed some other
/// way) or `library` hasn't the plain top.
pub fn wear_plain_top(description: &mut Description, library: &Library, colour: Colour) -> bool {
    if library.item(PLAIN_TOP).is_none() || !wears_default_outfit(description, library) {
        return false;
    }
    let Some(top) = description
        .items
        .iter_mut()
        .find(|worn| worn.id == DEFAULT_TOP)
    else {
        return false;
    };
    let mut plain = WornItem::new(PLAIN_TOP);
    plain
        .materials
        .entry(PLAIN_TOP_MATERIAL.to_owned())
        .or_default()
        .insert("tint".to_owned(), MaterialValue::Colour(colour));
    *top = plain;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Library {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters");
        Library::read(&root).0
    }

    /// The human base's default items and the default outfit.
    fn default_outfit(library: &Library) -> Description {
        let mut description = Description::new("Enemy", "axcenity/human");
        let base = library.base("axcenity/human").expect("the human base");
        description.items = base
            .defaults
            .items
            .iter()
            .map(String::as_str)
            .chain(DEFAULT_OUTFIT)
            .map(WornItem::new)
            .collect();
        description
    }

    #[test]
    fn the_default_outfit_takes_the_plain_top_in_its_colour_and_others_stay() {
        let library = shipped();
        let item = library
            .item(PLAIN_TOP)
            .expect("the engine ships the plain top");
        assert!(
            item.materials
                .iter()
                .any(|material| material.name == PLAIN_TOP_MATERIAL),
            "{:?}",
            item.materials
        );
        for id in DEFAULT_OUTFIT {
            assert!(library.item(id).is_some(), "{id}");
        }

        let mut dressed = default_outfit(&library);
        assert!(wear_plain_top(&mut dressed, &library, ENEMY_COLOUR));
        let top = dressed
            .items
            .iter()
            .find(|worn| worn.id == PLAIN_TOP)
            .expect("in the plain top");
        assert_eq!(
            top.materials[PLAIN_TOP_MATERIAL]["tint"],
            MaterialValue::Colour(ENEMY_COLOUR)
        );
        assert!(!dressed.items.iter().any(|worn| worn.id == DEFAULT_TOP));
        assert_eq!(dressed.items.len(), default_outfit(&library).items.len());

        // Dressed some other way, it's left as it is: another top, the navy
        // shirt with other shoes, the navy shirt recoloured.
        let mut other_top = default_outfit(&library);
        for worn in &mut other_top.items {
            if worn.id == DEFAULT_TOP {
                *worn = WornItem::new("makehuman/polo-t-shirt");
            }
        }
        let mut other_shoes = default_outfit(&library);
        other_shoes
            .items
            .retain(|worn| worn.id != "makehuman/shoes01");
        other_shoes.items.push(WornItem::new("makehuman/shoes02"));
        let mut recoloured = default_outfit(&library);
        for worn in &mut recoloured.items {
            if worn.id == DEFAULT_TOP {
                worn.materials
                    .entry("MaleCasualsuit01".to_owned())
                    .or_default()
                    .insert("tint".to_owned(), MaterialValue::Colour(Colour([90, 0, 0])));
            }
        }
        for mut own in [other_top, other_shoes, recoloured] {
            let before = own.clone();
            assert!(!wear_plain_top(&mut own, &library, ENEMY_COLOUR), "{own:?}");
            assert_eq!(own, before);
        }

        assert_ne!(player_colour(0), player_colour(1));
        assert_eq!(player_colour(0), player_colour(PLAYER_COLOURS.len()));
    }
}
