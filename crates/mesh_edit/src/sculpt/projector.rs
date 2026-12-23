//! The Projector: an image laid over the view (placed, turned and sized
//! by hand, as texture paint's stencil is) that strokes go through. Where
//! a vertex shows on the view, the image's grey (times its alpha) scales
//! how much a shaping brush or the Mask brush does there, and its color
//! is what Vertex Paint paints. Outside the image, those brushes do
//! nothing.
//!
//! The sculpt doesn't know the camera: [`ToView`] is how the Studio says
//! where a point shows, set with the projector before each stroke.

use std::fmt;
use std::sync::Arc;

use glam::{Vec2, Vec3};

use super::Sculpt;
use crate::paint::BrushImage;

/// Where a point of the object shows on the view, in points (`None`
/// behind the camera).
#[derive(Clone)]
pub struct ToView(pub Arc<dyn Fn(Vec3) -> Option<Vec2> + Send + Sync>);

impl fmt::Debug for ToView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ToView")
    }
}

/// The projector strokes go through.
#[derive(Clone, Debug)]
pub struct SculptProjector {
    /// The image and where it is on the view (as a stencil).
    pub image: BrushImage,
    pub to_view: ToView,
    /// Its grey shapes what the shaping brushes and Mask do.
    pub shape: bool,
    /// Vertex Paint paints its colors.
    pub color: bool,
}

impl SculptProjector {
    /// The image at `p`'s place on the view: sRGB color and alpha, 0 to 1.
    fn rgba(&self, p: Vec3) -> Option<[f32; 4]> {
        (self.to_view.0)(p).and_then(|at| self.image.stencil_rgba(at))
    }
}

impl Sculpt {
    /// The projector strokes go through from now on (none: no projector).
    pub fn set_projector(&mut self, projector: Option<SculptProjector>) {
        self.projector = projector;
    }

    pub fn projector(&self) -> Option<&SculptProjector> {
        self.projector.as_ref()
    }

    /// How much the projector lets a shaping brush do at `p`: its grey
    /// times its alpha there, none outside it, all without one (or with
    /// one that doesn't shape).
    pub(super) fn projected_shape(&self, p: Vec3) -> f32 {
        match &self.projector {
            Some(projector) if projector.shape => projector.rgba(p).map_or(0.0, |[r, g, b, a]| {
                (0.2126 * r + 0.7152 * g + 0.0722 * b) * a
            }),
            _ => 1.0,
        }
    }

    /// The color Vertex Paint paints at `p` and how much of it, if the
    /// projector gives the colors (none outside it).
    pub(super) fn projected_color(&self, p: Vec3) -> Option<([f32; 3], f32)> {
        let projector = self
            .projector
            .as_ref()
            .filter(|projector| projector.color)?;
        Some(
            projector
                .rgba(p)
                .map_or(([0.0; 3], 0.0), |[r, g, b, a]| ([r, g, b], a)),
        )
    }
}
