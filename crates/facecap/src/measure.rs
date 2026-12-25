//! What the solver reads off the face points: lid gaps, brow heights, the
//! jaw's drop, the mouth's corners and so on, each one number.
//!
//! Points are first taken into Google's average face's space
//! ([`crate::HeadPose::unplace`]): centimetres, x towards the performer's
//! left, y up, z out of the face. Head turns and moves then no longer show,
//! so a nod doesn't read as raised brows.

use glam::{Vec2, Vec3};

/// Google's face point numbers, by what they are on the performer's face.
/// "Right" and "left" are the performer's own (the right eye shows on the
/// picture's left in a camera that doesn't mirror).
pub mod point {
    pub const RIGHT_EYE_OUTER: usize = 33;
    pub const RIGHT_EYE_INNER: usize = 133;
    pub const RIGHT_LID_UPPER: [usize; 3] = [158, 159, 160];
    pub const RIGHT_LID_LOWER: [usize; 3] = [144, 145, 153];
    pub const LEFT_EYE_OUTER: usize = 263;
    pub const LEFT_EYE_INNER: usize = 362;
    pub const LEFT_LID_UPPER: [usize; 3] = [385, 386, 387];
    pub const LEFT_LID_LOWER: [usize; 3] = [373, 374, 380];
    pub const RIGHT_IRIS: usize = 468;
    pub const LEFT_IRIS: usize = 473;
    /// Along the brow's top edge, inner end last.
    pub const RIGHT_BROW: [usize; 5] = [70, 63, 105, 66, 107];
    pub const LEFT_BROW: [usize; 5] = [300, 293, 334, 296, 336];
    pub const UPPER_LIP_TOP: usize = 0;
    pub const UPPER_LIP_INNER: usize = 13;
    pub const LOWER_LIP_INNER: usize = 14;
    pub const LOWER_LIP_BOTTOM: usize = 17;
    pub const RIGHT_MOUTH_CORNER: usize = 61;
    pub const LEFT_MOUTH_CORNER: usize = 291;
    pub const NOSE_TIP: usize = 1;
    pub const NOSE_BASE: usize = 2;
    pub const NOSE_BRIDGE: usize = 168;
    pub const CHIN: usize = 152;
}

use point::*;

/// One picture's measures, in centimetres of Google's average face (or
/// shares of the eye's width for the eyes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measures {
    /// Lid gap over the eye's width, per eye (right, left).
    pub eye_open: [f32; 2],
    /// The brow's middle, up the face, per side. Measured against the
    /// face itself, not the eye's corners: a closing eye moves its corners.
    pub brow_height: [f32; 2],
    /// The brow's inner end, up the face, per side.
    pub brow_inner: [f32; 2],
    /// The brow's inner end towards the face's middle, per side.
    pub brow_inner_in: [f32; 2],
    /// Chin below the nose bridge.
    pub jaw_drop: f32,
    /// Chin towards the performer's left (positive) or right.
    pub jaw_side: f32,
    /// Chin forward of the nose bridge.
    pub jaw_forward: f32,
    /// Gap between the lips' inner edges.
    pub lip_gap: f32,
    /// Mouth corner to corner.
    pub mouth_width: f32,
    /// Each mouth corner's height against the nose's base, per side (not
    /// against the lips' middle, which drops with the jaw).
    pub corner_up: [f32; 2],
    /// Each corner's distance out from the mouth's middle, per side.
    pub corner_out: [f32; 2],
    /// The mouth's middle towards the performer's left, against the nose.
    pub mouth_side: f32,
    /// Upper lip below the nose base (smaller is raised).
    pub upper_lip: f32,
    /// Lower lip below the nose base, less the jaw's drop.
    pub lower_lip: f32,
    /// Lips forward of the mouth corners.
    pub lips_forward: f32,
    /// The red of both lips at their middle, top to bottom (pressed or
    /// rolled lips thin it).
    pub lip_thickness: f32,
    /// Where each iris sits in its eye: x 0 at the eye's middle, 1 at its
    /// outer corner side by half the eye's width (towards the performer's
    /// left positive); y up, in the same unit.
    pub iris: [Vec2; 2],
}

impl Measures {
    /// Measures `points` (all 478, in average-face space).
    pub fn of(p: &[Vec3]) -> Measures {
        let at = |i: usize| p[i];
        let mean = |ids: &[usize]| ids.iter().map(|&i| p[i]).sum::<Vec3>() / ids.len() as f32;
        let eye = |outer: usize, inner: usize, upper: &[usize], lower: &[usize], iris: usize| {
            let (o, i) = (at(outer), at(inner));
            let width = o.distance(i).max(1e-4);
            let open = mean(upper).distance(mean(lower)) / width;
            let middle = (o + i) * 0.5;
            let half = width * 0.5;
            let iris = at(iris) - middle;
            (open, Vec2::new(iris.x / half, iris.y / half), o, i)
        };
        let (open_r, iris_r, _, ri) = eye(
            RIGHT_EYE_OUTER,
            RIGHT_EYE_INNER,
            &RIGHT_LID_UPPER,
            &RIGHT_LID_LOWER,
            RIGHT_IRIS,
        );
        let (open_l, iris_l, _, li) = eye(
            LEFT_EYE_OUTER,
            LEFT_EYE_INNER,
            &LEFT_LID_UPPER,
            &LEFT_LID_LOWER,
            LEFT_IRIS,
        );
        let brow = |ids: &[usize; 5], inner: Vec3| {
            let height = ids[1..4].iter().map(|&i| p[i].y).sum::<f32>() / 3.0;
            let tip = p[ids[4]];
            (height, tip.y, (tip.x - inner.x).abs())
        };
        let (bh_r, bi_r, bin_r) = brow(&RIGHT_BROW, ri);
        let (bh_l, bi_l, bin_l) = brow(&LEFT_BROW, li);
        let bridge = at(NOSE_BRIDGE);
        let chin = at(CHIN);
        let nose_base = at(NOSE_BASE);
        let (cr, cl) = (at(RIGHT_MOUTH_CORNER), at(LEFT_MOUTH_CORNER));
        let middle = (at(UPPER_LIP_INNER) + at(LOWER_LIP_INNER)) * 0.5;
        let jaw_drop = bridge.y - chin.y;
        Measures {
            eye_open: [open_r, open_l],
            brow_height: [bh_r, bh_l],
            brow_inner: [bi_r, bi_l],
            brow_inner_in: [bin_r, bin_l],
            jaw_drop,
            jaw_side: chin.x - bridge.x,
            jaw_forward: chin.z - bridge.z,
            lip_gap: at(UPPER_LIP_INNER).distance(at(LOWER_LIP_INNER)),
            mouth_width: cr.distance(cl),
            corner_up: [cr.y - nose_base.y, cl.y - nose_base.y],
            corner_out: [(middle.x - cr.x).abs(), (cl.x - middle.x).abs()],
            mouth_side: middle.x - at(NOSE_TIP).x,
            upper_lip: nose_base.y - at(UPPER_LIP_TOP).y,
            lower_lip: nose_base.y - at(LOWER_LIP_BOTTOM).y - jaw_drop,
            lips_forward: (at(UPPER_LIP_TOP).z + at(LOWER_LIP_BOTTOM).z) * 0.5
                - (cr.z + cl.z) * 0.5,
            lip_thickness: at(UPPER_LIP_TOP).distance(at(UPPER_LIP_INNER))
                + at(LOWER_LIP_INNER).distance(at(LOWER_LIP_BOTTOM)),
            // The right eye's outer corner is on the performer's right
            // (negative x), so both eyes' x read the same way: towards the
            // performer's left is positive.
            iris: [iris_r, iris_l],
        }
    }
}
