//! 2D drawings to trace over (engineering toolkit M10): a DXF floor plan
//! laid on the ground under a floor plan's walls. An [`Underlay`] reads
//! one into polylines on layers. None is listed yet: a format joins
//! [`underlays`] once it has a reader that's tested and licensed to ship.

use std::path::Path;

use crate::{ConvertError, ConvertOptions};

/// One 2D drawing format read as lines to trace over.
pub trait Underlay: Sync {
    /// The format's name, as Output says it ("DXF").
    fn name(&self) -> &'static str;
    /// The extensions (lowercase, without the dot) of the files it reads.
    fn extensions(&self) -> &'static [&'static str];
    /// Reads the drawing at `path`. As with a converter, what it leaves
    /// out is a line in [`Drawing::warnings`], never a stop.
    fn read(&self, path: &Path, options: &ConvertOptions) -> Result<Drawing, ConvertError>;
}

/// A drawing's lines, flat on the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// Its layers, in the file's order: each line names one by index.
    pub layers: Vec<DrawingLayer>,
    pub polylines: Vec<Polyline>,
    /// How many metres one unit of the drawing is, if it says.
    pub metres_per_file_unit: Option<f64>,
    /// What didn't come across, as [`Converted::warnings`](crate::Converted::warnings).
    pub warnings: Vec<String>,
}

/// A layer of a drawing, which can be shown or hidden as one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawingLayer {
    pub name: String,
    /// Its colour (sRGB), if the file gives one.
    pub color: Option<[u8; 3]>,
}

/// A line through points on the ground, in the drawing's units: x along
/// the drawing's x, y along its y (up the page).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Polyline {
    /// The layer it's on, by index in [`Drawing::layers`].
    pub layer: usize,
    pub points: Vec<[f64; 2]>,
    /// Whether its last point joins its first.
    pub closed: bool,
}

/// Every drawing format read as an underlay. None yet.
pub fn underlays() -> &'static [&'static dyn Underlay] {
    &[]
}
