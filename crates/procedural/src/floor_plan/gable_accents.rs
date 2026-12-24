//! Ornaments at the peak of each gable (Paul's architecture pieces,
//! 2026-12-23): a model hung in the bargeboards' plane under the rake
//! boards where they meet over the ridge, its arms following the roof's
//! pitch.
//!
//! A gable accent model holds two objects (`Accent` and `Finial`), set
//! up as a bracket's model is (Y up, front -Z facing out, back on +Z):
//! - `Accent`, everything under the peak (the arms, the fretwork between
//!   them, a drop under the peak). The top of its box is the peak, and its
//!   arms fall at 45° from there: as far down as out. It's stretched up or
//!   down to the roof's pitch.
//! - `Finial`, the post standing above the peak. It keeps its proportions.
//!
//! A model without those objects is all accent.

use super::roofs::Roof;
use super::*;

/// How wide an accent is when `GableAccentWidth` is 0: this share of its
/// gable's width, within [`AUTO_WIDTH`].
const AUTO_SHARE: f32 = 0.3;
const AUTO_WIDTH: (f32, f32) = (2.0, 8.0);
/// How deep the rake board (`Moulding::Fascia`) is, square to its slope.
const RAKE_DEPTH: f32 = 0.8;
/// How far the rake board's face stands out past the gable's edge
/// (`Moulding::Fascia`, its drip lip at the foot aside).
const RAKE_FACE: f32 = 0.15;
/// Units an accent's front sits back from the face over it (the rake
/// boards', or with `Fascia` off the roof slab's edge): flush to the eye,
/// in the bargeboards' plane as a real one is fixed, without the two faces
/// fighting over the same pixels. The rest of it sits back under the
/// boards, in the overhang: with its back on the gable's edge instead, a
/// deep one hung out in front of the boards, plain to see from the side.
const SET_BACK: f32 = 0.02;
/// Units an accent keeps clear of the gable's wall behind it: one deeper
/// than the overhang leaves room for is made thinner, so its back doesn't
/// sink into the wall (a deep model's middle went missing in the brick).
const WALL_GAP: f32 = 0.05;

/// One of a model's two objects: its size and the middle of its box in
/// the file, in units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub size: Vec3,
    pub center: Vec3,
}

/// The ornament a roof asks for at its gables' peaks (`GableAccent`).
#[derive(Clone, Debug, PartialEq)]
pub struct GableAccent {
    /// The project model.
    pub model: String,
    /// Units across; 0 is a share of each gable's width.
    pub width: f32,
    /// The `Accent` object (or the whole model) and the `Finial`, once
    /// they're known (`make_plan_item` reads them from the loaded model).
    pub accent: Option<Piece>,
    pub finial: Option<Piece>,
    /// Whether the model has its two objects: if not, it's all accent.
    pub split: bool,
}

impl GableAccent {
    /// What `roof` (a PlanRoof) asks for: none without a model.
    pub(super) fn of(roof: &axcenity_core::Instance) -> Option<GableAccent> {
        Some(GableAccent {
            model: path(roof, "GableAccent")?,
            width: number(roof, "GableAccentWidth", 0.0).clamp(0.0, 100.0),
            accent: None,
            finial: None,
            split: false,
        })
    }

    /// The `MeshId` of the accent, and of the finial if there's one.
    pub fn mesh_ids(&self) -> (String, Option<String>) {
        if self.split {
            (
                format!("{}#Accent", self.model),
                Some(format!("{}#Finial", self.model)),
            )
        } else {
            (self.model.clone(), None)
        }
    }
}

/// The peak of one gable: the middle of the rake boards' underside where
/// they meet over the ridge, in the bargeboards' plane (the roof's gable
/// edge), with the way out from the gable, the gable's width along that
/// edge and the roof's pitch (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub apex: Vec3,
    /// Along the gable's edge as the outline goes (anticlockwise), so its
    /// `perp()` points in, back towards the building.
    pub along: Vec2,
    pub width: f32,
    pub pitch: f32,
}

/// How high a finial's plinth stands over the roof's top at the peak, as a
/// share of its width.
const PLINTH_RISE: f32 = 0.35;

/// Units the shortest a gable accent may be across.
const SMALLEST: f32 = 0.2;

/// The accent (and its finial, on a little square plinth) `roof` asks
/// for at each of `peaks`, in `out`.
pub(super) fn gable_accent_blocks(out: &mut Vec<Block>, plan: &Plan, roof: &Roof, peaks: &[Peak]) {
    let Some(accent) = &roof.gable_accent else {
        return;
    };
    // Until the model's known: a box as wide as deep is high, 0.1 deep.
    let own = accent.accent.unwrap_or(Piece {
        size: Vec3::new(2.0, 1.0, 0.1),
        center: Vec3::new(0.0, -0.5, 0.0),
    });
    if own.size.x < 1e-4 {
        return;
    }
    let (accent_id, finial_id) = accent.mesh_ids();
    // The peak in the file: the top of the accent's box, at its front.
    let peak_in_file = own.center + Vec3::new(0.0, own.size.y / 2.0, -own.size.z / 2.0);
    let face = if roof.fascia { RAKE_FACE } else { 0.0 };
    // The gable's wall is the overhang back from its edge.
    let room = (roof.overhang + face - SET_BACK - WALL_GAP).max(0.02);
    for peak in peaks {
        let width = if accent.width > 0.0 {
            accent.width
        } else {
            (peak.width * AUTO_SHARE).clamp(AUTO_WIDTH.0, AUTO_WIDTH.1)
        }
        .min(peak.width)
        .max(SMALLEST);
        let scale = width / own.size.x;
        // No deeper than the room between the boards' face and the wall.
        let deep = scale.min(room / own.size.z.max(1e-4));
        // 45° arms in the file to the roof's pitch.
        let stretch = Vec3::new(scale, scale * peak.pitch.tan(), deep);
        let rotation = turn(peak.along);
        // The file's front (-Z) faces out from the gable.
        let front = peak.apex + rotation * Vec3::new(0.0, 0.0, -(face - SET_BACK));
        let place = |piece: Piece, by: Vec3| {
            (
                front + rotation * ((piece.center - peak_in_file) * by),
                piece.size * by,
            )
        };
        let (center, size) = place(own, stretch);
        if size.min_element() < 1e-4 {
            continue;
        }
        out.push(Block {
            name: "GableAccent",
            center,
            rotation,
            size,
            look: Look::Model(accent_id.clone()),
        });
        if let (Some(finial), Some(id)) = (accent.finial, &finial_id) {
            let (center, size) = place(finial, Vec3::splat(scale));
            out.push(Block {
                name: "Finial",
                center,
                rotation,
                size,
                look: Look::Model(id.clone()),
            });
            // A square plinth astride the ridge where the post comes out of
            // it, so it's seated from the side rather than stuck through
            // the slates: as wide as the post's box is thin, standing
            // PLINTH_RISE of that over the roof's top, its foot down in
            // the slopes on both sides. Its front no farther out than the
            // accent's.
            let side = size.x.min(size.z);
            let top = over_rake(peak.apex.y, peak.pitch, roof.fascia, roof.thickness);
            let foot = top - side / 2.0 * peak.pitch.tan().min(6.0) - 0.02;
            let high = top + side * PLINTH_RISE;
            let out_of = rotation * Vec3::NEG_Z;
            let reach = (front - center).dot(out_of);
            let depth = (side / 2.0).min(reach) + side / 2.0;
            let middle = center + out_of * ((side / 2.0).min(reach) - side / 2.0) / 2.0;
            out.push(Block {
                name: "FinialBase",
                center: Vec3::new(middle.x, (foot + high) / 2.0, middle.z),
                rotation,
                size: Vec3::new(side, high - foot, depth),
                look: part(Material::Plastic, plan.settings.trim_color, 0.0),
            });
        }
    }
}

/// The height of the rake boards' underside where they meet at a peak
/// `top` high, on a roof `pitch` steep, `thickness` thick: the roof slab's
/// underside without them (`fascia` off).
pub(super) fn under_rake(top: f32, pitch: f32, fascia: bool, thickness: f32) -> f32 {
    top - rake_drop(pitch, fascia, thickness)
}

/// The other way round: the roof's top over a peak whose rake boards'
/// underside is `under` high.
fn over_rake(under: f32, pitch: f32, fascia: bool, thickness: f32) -> f32 {
    under + rake_drop(pitch, fascia, thickness)
}

fn rake_drop(pitch: f32, fascia: bool, thickness: f32) -> f32 {
    let depth = if fascia { RAKE_DEPTH } else { thickness };
    depth / pitch.cos().max(0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_the_rake_is_the_boards_depth_down_at_the_peak_measured_upright() {
        let pitch = 45f32.to_radians();
        let under = under_rake(10.0, pitch, true, 0.5);
        assert!((under - (10.0 - 0.8 * 2f32.sqrt())).abs() < 1e-5, "{under}");
        assert!((under_rake(10.0, 0.0, false, 0.5) - 9.5).abs() < 1e-5);
    }

    #[test]
    fn the_rake_boards_depth_and_face_are_the_fascia_profiles() {
        let profile =
            super::super::sweeps::profile_of(axcenity_mesh_edit::profile::Moulding::Fascia);
        let deepest = profile.iter().fold(0.0_f64, |most, p| most.min(p.y));
        assert!((deepest as f32 + RAKE_DEPTH).abs() < 1e-6, "{deepest}");
        // The face: the farthest out at the board's top.
        let face = profile
            .iter()
            .filter(|p| p.y.abs() < 1e-9)
            .fold(0.0_f64, |most, p| most.max(p.x));
        assert!((face as f32 - RAKE_FACE).abs() < 1e-6, "{face}");
    }
}
