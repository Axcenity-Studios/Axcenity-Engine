//! The fonts game UI text can use: the ones built into the engine, and a
//! project's own `.ttf` and `.otf` files, which come in the draw list
//! ([`DrawList::fonts`](crate::DrawList)) and are loaded the first time
//! they're seen. CSS names a font by its family, such as `Poppins`.

use std::sync::Arc;

use axcenity_platform::streamed::Embedded;
use glyphon::cosmic_text::fontdb;

/// A font built into the engine, by the family name CSS uses for it.
#[derive(Clone, Copy, Debug)]
pub struct BuiltInFont {
    pub family: &'static str,
    /// What kind of font it is, for the font picker.
    pub kind: &'static str,
    data: Embedded,
}

/// Built in, in the order the font picker lists them. Each is under the SIL
/// Open Font License (its `*-OFL.txt` is next to it in `assets/fonts`).
/// Montserrat is the default; JetBrains Mono is `monospace` and Lora `serif`.
pub const BUILT_IN_FONTS: [BuiltInFont; 12] = [
    font(
        "Montserrat",
        "sans-serif",
        axcenity_platform::streamed::Embedded::Here(
            include_bytes!("../../../assets/fonts/Montserrat-Regular.ttf"),
            "fonts/Montserrat-Regular.ttf",
        ),
    ),
    font(
        "Inter",
        "sans-serif",
        axcenity_platform::embedded!("fonts/Inter-Regular.ttf"),
    ),
    font(
        "Roboto",
        "sans-serif",
        axcenity_platform::embedded!("fonts/Roboto-Variable.ttf"),
    ),
    font(
        "Poppins",
        "sans-serif",
        axcenity_platform::embedded!("fonts/Poppins-Regular.ttf"),
    ),
    font(
        "Nunito",
        "rounded",
        axcenity_platform::embedded!("fonts/Nunito-Variable.ttf"),
    ),
    font(
        "Oswald",
        "condensed",
        axcenity_platform::embedded!("fonts/Oswald-Variable.ttf"),
    ),
    font(
        "Bebas Neue",
        "display",
        axcenity_platform::embedded!("fonts/BebasNeue-Regular.ttf"),
    ),
    font(
        "Bangers",
        "comic",
        axcenity_platform::embedded!("fonts/Bangers-Regular.ttf"),
    ),
    font(
        "Lobster",
        "script",
        axcenity_platform::embedded!("fonts/Lobster-Regular.ttf"),
    ),
    font(
        "Press Start 2P",
        "pixel",
        axcenity_platform::embedded!("fonts/PressStart2P-Regular.ttf"),
    ),
    font(
        "Lora",
        "serif",
        axcenity_platform::embedded!("fonts/Lora-Variable.ttf"),
    ),
    font(
        "JetBrains Mono",
        "monospace",
        axcenity_platform::embedded!("fonts/JetBrainsMono-Regular.ttf"),
    ),
];

const fn font(family: &'static str, kind: &'static str, data: Embedded) -> BuiltInFont {
    BuiltInFont { family, kind, data }
}

/// The bold, italic and bold italic faces of the built-in families that
/// have them (SIL OFL, from the same projects). Each joins its family by the
/// name inside it. The `-Variable` italics are drawn at their regular
/// weight, so their bold is thickened, as Roboto, Nunito, Oswald and Lora's
/// upright bold is.
const VARIANTS: [Embedded; 15] = [
    axcenity_platform::embedded!("fonts/Montserrat-Bold.ttf"),
    axcenity_platform::embedded!("fonts/Montserrat-Italic.ttf"),
    axcenity_platform::embedded!("fonts/Montserrat-BoldItalic.ttf"),
    axcenity_platform::embedded!("fonts/Inter-Bold.ttf"),
    axcenity_platform::embedded!("fonts/Inter-Italic.ttf"),
    axcenity_platform::embedded!("fonts/Inter-BoldItalic.ttf"),
    axcenity_platform::embedded!("fonts/Poppins-Bold.ttf"),
    axcenity_platform::embedded!("fonts/Poppins-Italic.ttf"),
    axcenity_platform::embedded!("fonts/Poppins-BoldItalic.ttf"),
    axcenity_platform::embedded!("fonts/JetBrainsMono-Bold.ttf"),
    axcenity_platform::embedded!("fonts/JetBrainsMono-Italic.ttf"),
    axcenity_platform::embedded!("fonts/JetBrainsMono-BoldItalic.ttf"),
    axcenity_platform::embedded!("fonts/Roboto-Italic-Variable.ttf"),
    axcenity_platform::embedded!("fonts/Nunito-Italic-Variable.ttf"),
    axcenity_platform::embedded!("fonts/Lora-Italic-Variable.ttf"),
];

/// A font file from the project, for UI text.
#[derive(Clone, Debug)]
pub struct UiFont {
    /// Its project-relative path, which tells fonts apart.
    pub path: String,
    pub data: Arc<Vec<u8>>,
}

/// Every built-in face, regular and variants. In a web page all but the
/// default (Montserrat) arrive after the engine starts
/// (`axcenity_platform::streamed`): `bytes` is `None` until then.
pub(crate) fn built_in_faces() -> impl Iterator<Item = Embedded> {
    BUILT_IN_FONTS
        .iter()
        .map(|font| font.data)
        .chain(VARIANTS.iter().copied())
}

/// Every built-in face's data that's here now (see [`built_in_faces`]).
#[cfg(test)]
pub(crate) fn built_in_data() -> impl Iterator<Item = &'static [u8]> {
    built_in_faces().filter_map(|face| face.bytes())
}

/// The built-in fonts a web build fetches after the engine starts, by
/// their path under `assets/`: all but the default. The same on every
/// system, so a desktop editor can copy them into a web build.
pub fn web_streamed_files() -> impl Iterator<Item = &'static str> {
    built_in_faces()
        .map(|face| face.path())
        .filter(|path| *path != DEFAULT_FONT_FILE)
}

/// What [`ScenePipeline`](crate::renderer) keeps among its loaded fonts for a
/// built-in face: never a project path, which has no `:`.
pub(crate) fn built_in_key(face: Embedded) -> String {
    format!("built-in:{}", face.path())
}

/// The font that's always in the program, also in a web page.
const DEFAULT_FONT_FILE: &str = "fonts/Montserrat-Regular.ttf";

/// A font database with only the built-in faces, without the system's.
#[cfg(test)]
pub(crate) fn built_in_database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for data in built_in_data() {
        db.load_font_data(data.to_vec());
    }
    db
}

/// The family names in a font file (usually one), as CSS names them. Empty
/// when it isn't a font that can be read.
pub fn font_families(data: &[u8]) -> Vec<String> {
    let mut db = fontdb::Database::new();
    db.load_font_data(data.to_vec());
    let mut families: Vec<String> = Vec::new();
    for face in db.faces() {
        for (name, _) in &face.families {
            if !families.contains(name) {
                families.push(name.clone());
            }
        }
    }
    families
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_font_reads_as_the_family_it_is_listed_as() {
        for font in BUILT_IN_FONTS {
            assert_eq!(
                font_families(font.data.bytes().unwrap()),
                vec![font.family.to_owned()],
                "{}",
                font.family
            );
        }
        assert!(font_families(b"not a font").is_empty());
    }

    #[test]
    fn every_variant_joins_a_built_in_family() {
        for data in VARIANTS {
            let families = font_families(data.bytes().unwrap());
            assert_eq!(families.len(), 1, "{families:?}");
            assert!(
                BUILT_IN_FONTS.iter().any(|font| font.family == families[0]),
                "{families:?}"
            );
        }
    }
}
