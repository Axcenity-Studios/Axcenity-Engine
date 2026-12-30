//! Telling characters apart (the first-game walk, 2026-12-30: both players
//! and the enemy were the same man in the same navy shirt, so nobody could
//! tell who was who or who was hitting whom).
//!
//! A character still in the default game character's navy shirt
//! ([`DEFAULT_TOP`]) can be put in a plain white T-shirt dyed one colour
//! ([`wear_plain_top`]): every player after the first gets one of
//! [`PLAYER_COLOURS`] as they spawn, and an Enemy Fighter [`ENEMY_COLOUR`].
//! A character dressed some other way keeps its look. A tint multiplies a
//! material's colour, so only a white garment can take any colour.

use crate::{Colour, Description, Library, MaterialValue, WornItem};

/// The default game character's top: the navy shirt.
pub const DEFAULT_TOP: &str = "makehuman/male-casualsuit01-shirt";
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

/// Puts `description` in [`PLAIN_TOP`] dyed `colour`, in place of
/// [`DEFAULT_TOP`]. False, changing nothing, when it doesn't wear the
/// default top (it was dressed some other way) or `library` hasn't the
/// plain one.
pub fn wear_plain_top(description: &mut Description, library: &Library, colour: Colour) -> bool {
    if library.item(PLAIN_TOP).is_none() {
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

    #[test]
    fn the_default_top_becomes_the_plain_one_in_its_colour_and_others_stay() {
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
        assert!(library.item(DEFAULT_TOP).is_some());
        let mut dressed = Description::new("Enemy", "axcenity/human");
        dressed.items = vec![
            WornItem::new(DEFAULT_TOP),
            WornItem::new("makehuman/shoes01"),
        ];
        assert!(wear_plain_top(&mut dressed, &library, ENEMY_COLOUR));
        assert_eq!(dressed.items[0].id, PLAIN_TOP);
        assert_eq!(
            dressed.items[0].materials[PLAIN_TOP_MATERIAL]["tint"],
            MaterialValue::Colour(ENEMY_COLOUR)
        );
        assert_eq!(dressed.items[1].id, "makehuman/shoes01");
        // Dressed some other way: left as it is.
        let mut own = Description::new("Mine", "axcenity/human");
        own.items = vec![WornItem::new("makehuman/polo-t-shirt")];
        let before = own.clone();
        assert!(!wear_plain_top(&mut own, &library, ENEMY_COLOUR));
        assert_eq!(own, before);
        assert_ne!(player_colour(0), player_colour(1));
        assert_eq!(player_colour(0), player_colour(PLAYER_COLOURS.len()));
    }
}
