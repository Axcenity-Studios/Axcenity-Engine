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

/// How wide a finial's plinth is, as a share of the finial's box where
/// it's thinnest.
const PLINTH_SHARE: f32 = 0.75;
/// How high a finial's plinth stands over the roof's top at the peak, as a
/// share of its width.
const PLINTH_RISE: f32 = 0.35;
/// The most of a ridge cap's width a plinth may take, so it sits on the
/// cap with the cap's edges clear beside it: one as wide as the cap had
/// the cap's edge showing through its sides, a dark slit over a strip of
/// its foot.
const CAP_COVER: f32 = 0.7;
/// How thick a plinth's cap is, and how far it stands out all round, as
/// shares of the plinth's width.
const PLINTH_CAP: (f32, f32) = (0.14, 0.1);
/// Units a plinth's foot goes on down into the slope under it.
const FOOT_SINK: f32 = 0.01;
/// Units a plinth's saddle reaches on past the ridge cap's edge down the
/// slope, and stands over the cap's top.
const SADDLE: (f32, f32) = (0.06, 0.03);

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
            let (mut center, size) = place(finial, Vec3::splat(scale));
            // A small square plinth astride the ridge where the post comes
            // out of it, so it's seated from the side rather than stuck
            // through the slates, with a slim cap over it. The post stands
            // on that cap: the roof's top climbs over the boards' underside
            // as the pitch steepens, so where the file puts it would leave
            // its foot inside the plinth on a steep roof.
            let (base, high) = plinth(plan, roof, peak, front, rotation, center, size);
            center.y = high + size.y / 2.0;
            out.push(Block {
                name: "Finial",
                center,
                rotation,
                size,
                look: Look::Model(id.clone()),
            });
            out.extend(base);
        }
    }
}

/// The plinth for a finial at `center`, `size` big, on `peak`, and the
/// height of its cap's top, where the finial stands. Square across,
/// `PLINTH_SHARE` of the finial wide but narrower than the ridge cap it
/// sits on (`CAP_COVER`), standing `PLINTH_RISE` of its width over the
/// roof's top and clear over the cap's crown; its front out to the
/// accent's (`front`), over the rake boards. Its body (`FinialBase`) stands
/// on the roof's top at the ridge and a wedge each side (`FinialFoot`)
/// carries it down to the boards' top along the slope, so its foot follows
/// the pitch: square underneath, its corners stood clear of the boards'
/// peak, which showed as a dark triangle under each from the front. Over a
/// ridge cap, a saddle (`FinialSaddle`) down each slope covers the cap's
/// end. A slim cap (`FinialCap`) stands out round its top.
fn plinth(
    plan: &Plan,
    roof: &Roof,
    peak: &Peak,
    front: Vec3,
    rotation: Quat,
    center: Vec3,
    size: Vec3,
) -> (Vec<Block>, f32) {
    let cos = peak.pitch.cos().max(0.05);
    // The ridge cap under it: how far out from the ridge it reaches, level,
    // and how high its crown stands over the roof's top.
    let cap = if !roof.ridge_caps {
        None
    } else if let Some((width, thick)) = roof.covering.ridge_cap_size() {
        Some((width * cos, thick / cos))
    } else {
        Some(super::roof_creases::CAP)
    };
    let mut side = size.x.min(size.z) * PLINTH_SHARE;
    if let Some((reach, _)) = cap {
        side = side.min(reach * 2.0 * CAP_COVER);
    }
    let top = over_rake(peak.apex.y, peak.pitch, roof.fascia, roof.thickness);
    let crown = cap.map_or(0.0, |(_, stand)| stand);
    let high = top + (side * PLINTH_RISE).max(crown + side * PLINTH_CAP.0 + 0.03);
    // From the accent's front back past the finial's middle.
    let out_of = rotation * Vec3::NEG_Z;
    let ahead = (front - center).dot(out_of).max(0.0);
    let depth = ahead + side / 2.0;
    let middle = center + out_of * (ahead - side / 2.0) / 2.0;
    let look = part(Material::Plastic, plan.settings.trim_color, 0.0);
    let (thick, lip) = (side * PLINTH_CAP.0, side * PLINTH_CAP.1);
    let body_top = high - thick;
    let mut blocks = vec![
        Block {
            name: "FinialBase",
            center: Vec3::new(middle.x, (top + body_top) / 2.0, middle.z),
            rotation,
            size: Vec3::new(side, body_top - top, depth),
            look: look.clone(),
        },
        Block {
            name: "FinialCap",
            center: Vec3::new(middle.x, body_top + thick / 2.0, middle.z),
            rotation,
            size: Vec3::new(side + lip * 2.0, thick, depth + lip * 2.0),
            look: look.clone(),
        },
    ];
    // Each foot: a right triangle across, its square corner under the
    // body's outer edge, its long side on the slope (a hair into it, so no
    // line of light shows between them).
    let fall = side / 2.0 * peak.pitch.tan().min(6.0) + FOOT_SINK;
    let wedge = look.as_wedge();
    for out in [-1.0, 1.0] {
        let outward = rotation * Vec3::X * out;
        blocks.push(Block {
            name: "FinialFoot",
            center: Vec3::new(middle.x, top - fall / 2.0, middle.z) + outward * side / 4.0,
            rotation: foot_turn(outward),
            size: Vec3::new(depth, fall, side / 2.0),
            look: wedge.clone(),
        });
    }
    // Over the ridge cap's end, a saddle each side (`FinialSaddle`): a
    // plate down the slope, past the cap's edge and over its top, so its
    // end doesn't show past the narrow body as a dark wing either side
    // (head-on, on a steep roof).
    if let Some((reach, stand)) = cap {
        let length = reach / cos + SADDLE.0;
        let thick = stand * cos + SADDLE.1;
        let ridge = Vec3::new(middle.x, top, middle.z);
        for out in [-1.0, 1.0] {
            let outward = rotation * Vec3::X * out;
            let down = outward * cos - Vec3::Y * peak.pitch.sin();
            let normal = outward * peak.pitch.sin() + Vec3::Y * cos;
            blocks.push(Block {
                name: "FinialSaddle",
                center: ridge + down * length / 2.0 + normal * (thick / 2.0 - FOOT_SINK),
                rotation: Quat::from_mat3(&glam::Mat3::from_cols(down, normal, down.cross(normal))),
                size: Vec3::new(length, thick, depth),
                look: look.clone(),
            });
        }
    }
    (blocks, high)
}

/// How a plinth's foot on the side `outward` is turned: a wedge stands
/// tall at its back (+Z) and slopes down to its front, so turned over (its
/// Y down) with its back outward, it's full height at the plinth's outer
/// edge and nothing at the ridge underneath, its slope falling outward.
fn foot_turn(outward: Vec3) -> Quat {
    let (y, z) = (Vec3::NEG_Y, outward);
    Quat::from_mat3(&glam::Mat3::from_cols(y.cross(z), y, z))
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
    fn a_plinths_foot_is_full_height_outside_and_slopes_down_from_the_ridge() {
        let outward = Vec3::X;
        let turn = foot_turn(outward);
        // Half sizes: 1 high, 1 across.
        let at = |y: f32, z: f32| turn * Vec3::new(0.0, y, z);
        // The wedge's missing corner (top front) is under the ridge, low.
        assert!((at(1.0, -1.0) - Vec3::new(-1.0, -1.0, 0.0)).length() < 1e-5);
        // Its tall back edge is the outer side, top to bottom.
        assert!((at(-1.0, 1.0) - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-5);
        assert!((at(1.0, 1.0) - Vec3::new(1.0, -1.0, 0.0)).length() < 1e-5);
        // And its front bottom edge is the top at the ridge.
        assert!((at(-1.0, -1.0) - Vec3::new(-1.0, 1.0, 0.0)).length() < 1e-5);
        // Turned, not mirrored.
        assert!((glam::Mat3::from_quat(turn).determinant() - 1.0).abs() < 1e-5);
    }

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
