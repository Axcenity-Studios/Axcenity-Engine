//! Converts model formats the engine doesn't read at run time into `.glb`
//! files, when they're imported (ADR-0027). Editor only: the player and
//! server never link this crate, so they never compile a USD reader.
//!
//! [`convert`] reads a file and returns the `.glb` it becomes, which the
//! editor then imports as if the user had picked that `.glb`: the Import
//! dialog, cooking, asset IDs, levels of detail, collision pieces and
//! built games all work as for any glTF model. Behavior:
//! `docs/editor/import.md`; why: `docs/research/import-formats-and-plugins.md`.
//!
//! Each format is a [`Converter`], listed by [`converters`]. Only USD for
//! now ([`usd`]): `.usd`, `.usda`, `.usdc` and `.usdz`. A format joins the
//! list only once it has a reader that's tested and licensed to ship
//! (`docs/project/licensing.md`); IFC, DXF and the like are planned, not
//! here (engineering toolkit M10, `docs/editor/import.md`). 2D drawings
//! to trace over, such as a DXF floor plan, are an [`Underlay`] instead.

pub mod dxf;
mod element;
mod glb;
mod textures;
mod underlay;
pub mod usd;

use std::path::Path;

pub use element::{ElementInfo, PropertySet};
pub use underlay::{
    Drawing, DrawingLayer, Polyline, Underlay, read_underlay, underlay_for, underlays,
};

/// One file format converted to a `.glb` on import.
///
/// `Sync` so the list of them can be a `static`: a converter keeps no
/// state of its own between files.
pub trait Converter: Sync {
    /// The format's name, as Output and the Import dialog say it ("USD").
    fn name(&self) -> &'static str;
    /// The extensions (lowercase, without the dot) of the files it reads.
    fn extensions(&self) -> &'static [&'static str];
    /// Reads the file at `path`. Never panics on a bad file
    /// ([`convert`] catches it anyway) and never stops for something it
    /// leaves out: that's a line in [`Converted::warnings`].
    fn convert(&self, path: &Path, options: &ConvertOptions) -> Result<Converted, ConvertError>;
}

/// How to convert a file. Nothing is asked yet: the fields come with the
/// formats that need them (which storeys of a building to bring in, a
/// drawing's units when it doesn't say).
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct ConvertOptions {}

/// Every format converted on import, in the order they're tried.
pub fn converters() -> &'static [&'static dyn Converter] {
    static CONVERTERS: [&dyn Converter; 1] = [&usd::Usd];
    &CONVERTERS
}

/// The converter that reads `path`, by its extension (any case).
pub fn converter_for(path: &Path) -> Option<&'static dyn Converter> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    converters()
        .iter()
        .copied()
        .find(|converter| converter.extensions().contains(&extension.as_str()))
}

/// The extensions (lowercase) of the files [`convert`] reads.
pub const CONVERTED_EXTENSIONS: [&str; 4] = ["usd", "usda", "usdc", "usdz"];

/// Whether `path` is a file [`convert`] reads, by its extension (any case).
pub fn is_converted(path: &Path) -> bool {
    converter_for(path).is_some()
}

/// A file converted to glTF.
#[derive(Debug)]
pub struct Converted {
    /// The `.glb` file's bytes, textures embedded.
    pub glb: Vec<u8>,
    /// What didn't come across, each finishing the sentence "Converting
    /// `kitchen.usdz`: …", such as a texture that isn't there.
    pub warnings: Vec<String>,
    /// How many metres one unit of the file was (USD's `metersPerUnit`),
    /// where it says: the `.glb` is in metres already, so this only tells
    /// the Import dialog what the file was drawn in.
    pub metres_per_file_unit: Option<f64>,
    /// For a file placed on the Earth (a site survey, a geo-referenced
    /// building), the metres taken off every position so the model sits
    /// near the origin, in glTF's axes. Adding it back gives the file's
    /// own coordinates. `None` when nothing was moved.
    pub origin_shift: Option<[f64; 3]>,
    /// What the file says about the building elements it holds (a wall's
    /// ID, type, storey and property sets), by the `.glb` node each one
    /// became, for the import to give each node's part as Attributes
    /// ([`ElementInfo::attributes`]; not wired into the import until a
    /// converter fills it). USD has none.
    pub elements: Vec<ElementInfo>,
}

/// Why a file couldn't be converted. The messages finish the sentence
/// "Could not import `…`: ".
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("it isn't a file Axcenity converts (.usd, .usda, .usdc or .usdz)")]
    NotConverted,
    #[error("it isn't a valid USD file: {0}")]
    Usd(String),
    #[error("it has no meshes to draw")]
    NoMeshes,
    #[error("it isn't a valid {0} file: the file is damaged")]
    Damaged(&'static str),
    #[error("the {0} file is bigger than {1} MB")]
    TooBig(&'static str, u64),
    #[error("it has no lines to trace")]
    NoLines,
}

/// Converts the file at `path` into a `.glb`, by its extension.
pub fn convert(path: &Path) -> Result<Converted, ConvertError> {
    convert_with(path, &ConvertOptions::default())
}

/// [`convert`] with `options`.
pub fn convert_with(path: &Path, options: &ConvertOptions) -> Result<Converted, ConvertError> {
    let Some(converter) = converter_for(path) else {
        return Err(ConvertError::NotConverted);
    };
    // The readers are new to us and read files from anywhere: a panic in
    // one is a bad file, never a crashed editor. Nothing it touched is
    // used after a panic (converters keep no state), so it's unwind safe.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        converter.convert(path, options)
    }))
    .unwrap_or_else(|_| Err(ConvertError::Damaged(converter.name())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usd_is_the_first_converter_and_finds_its_files_in_any_case() {
        let names: Vec<&str> = converters().iter().map(|c| c.name()).collect();
        assert_eq!(names, ["USD"]);
        let every: Vec<&str> = converters()
            .iter()
            .flat_map(|converter| converter.extensions().iter().copied())
            .collect();
        assert_eq!(every, CONVERTED_EXTENSIONS, "the Import dialog's list");
        for file in ["kitchen.usdz", "Kitchen.USDA", "a/b.usdc", "x.usd"] {
            assert_eq!(
                converter_for(Path::new(file)).map(|c| c.name()),
                Some("USD"),
                "{file}"
            );
            assert!(is_converted(Path::new(file)));
        }
        for file in ["plan.dxf", "house.ifc", "model.glb", "usd"] {
            assert!(converter_for(Path::new(file)).is_none(), "{file}");
        }
        assert!(matches!(
            convert(Path::new("house.ifc")),
            Err(ConvertError::NotConverted)
        ));
        let drawings: Vec<&str> = underlays().iter().map(|u| u.name()).collect();
        assert_eq!(drawings, ["DXF"]);
        assert_eq!(
            underlay_for(Path::new("Plans/Ground Floor.DXF")).map(|u| u.name()),
            Some("DXF")
        );
        assert!(underlay_for(Path::new("plan.dwg")).is_none());
    }
}
