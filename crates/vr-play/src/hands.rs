//! The wearer's hands in the game (VR play, VR3): each tracked hand drawn
//! where it is, as a plain glove built from the engine's own shapes, a
//! rounded bone from joint to joint with the palm filled in between.
//!
//! The 26 joints are OpenXR's (`XR_EXT_hand_tracking`): the palm, the
//! wrist, then each finger from the hand out, the thumb first. A finger's
//! first joint (its metacarpal) is at the heel of the hand, and its
//! second is the knuckle, so the bones between them lie in the palm.

use axcenity_render::glam::{Mat3, Mat4, Quat, Vec3};
use axcenity_render::{DrawItem, Material, Shape};

use super::UNITS_PER_METRE;

/// How many joints a tracked hand has.
pub(crate) const JOINTS: usize = 26;

const WRIST: usize = 1;
/// Each finger's joints from the heel of the hand to its tip, the thumb
/// first.
pub(crate) const FINGERS: [&[usize]; 5] = [
    &[2, 3, 4, 5],
    &[6, 7, 8, 9, 10],
    &[11, 12, 13, 14, 15],
    &[16, 17, 18, 19, 20],
    &[21, 22, 23, 24, 25],
];

/// How thick each finger's bones are drawn, in metres from the middle,
/// from the palm's to the fingertip's: an adult's hand in a thin glove.
const THICKNESS: [&[f32]; 5] = [
    &[0.0125, 0.0105, 0.0090],
    &[0.0120, 0.0090, 0.0080, 0.0070],
    &[0.0120, 0.0090, 0.0080, 0.0070],
    &[0.0115, 0.0085, 0.0075, 0.0065],
    &[0.0105, 0.0075, 0.0065, 0.0058],
];

/// How thick the palm is filled in between the fingers' bones.
const PALM: f32 = 0.0115;

/// The glove: light, matte, the same on every game's lighting.
const COLOR: [f32; 3] = [0.74, 0.77, 0.82];

/// Draw ids for the hands' pieces, so the renderer knows each from frame
/// to frame (where it was, for motion). Nothing `scene` hashes lands on
/// them by more than chance.
const FIRST_ID: u64 = 0x5652_4861_6E64_0000;

/// How a hand is drawn: its material, whether it casts a shadow, and the
/// first of its pieces' draw ids.
pub(crate) struct Look {
    pub(crate) material: Material,
    pub(crate) casts_shadow: bool,
    pub(crate) first_id: u64,
}

impl Look {
    /// The wearer's own hands: the glove.
    fn glove() -> Self {
        Self {
            material: Material {
                base_color: COLOR,
                roughness: 0.62,
                ..Material::default()
            },
            casts_shadow: true,
            first_id: FIRST_ID,
        }
    }
}

fn piece(look: &Look, shape: Shape, transform: Mat4, id: u64) -> DrawItem {
    DrawItem {
        shape,
        transform,
        material: look.material.clone(),
        uv_tile: 0.0,
        casts_shadow: look.casts_shadow,
        id,
        cull_distance: 0.0,
        lod_bias: 1.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

/// One hand's pieces. `joints` are its 26 joints in the world, in units;
/// `hand` is 0 for the left and 1 for the right. A hand with a joint that
/// isn't a number draws nothing.
pub(crate) fn hand_items(joints: &[Vec3; JOINTS], hand: usize) -> Vec<DrawItem> {
    hand_items_as(&Look::glove(), joints, hand)
}

/// [`hand_items`] drawn as `look` says.
pub(crate) fn hand_items_as(look: &Look, joints: &[Vec3; JOINTS], hand: usize) -> Vec<DrawItem> {
    if joints.iter().any(|joint| !joint.is_finite()) {
        return Vec::new();
    }
    let mut balls = Vec::new();
    let mut bones = Vec::new();
    for (finger, thickness) in FINGERS.iter().zip(THICKNESS) {
        for (bone, &radius) in finger.windows(2).zip(thickness) {
            bones.push((joints[bone[0]], joints[bone[1]], radius));
            // A ball rounds the far end of each bone: the knuckles, the
            // finger joints and the tip.
            balls.push((joints[bone[1]], radius));
        }
        // The heel of the hand, from the wrist to where the finger starts.
        bones.push((joints[WRIST], joints[finger[0]], PALM));
        balls.push((joints[finger[0]], PALM));
    }
    balls.push((joints[WRIST], PALM));
    // The palm between the fingers, from the index finger to the little
    // one: a slab between each two neighbours' bones, and a bone across
    // their knuckles to round its end.
    let mut slabs = Vec::new();
    for pair in FINGERS[1..].windows(2) {
        let (a, b) = (pair[0], pair[1]);
        bones.push((joints[a[1]], joints[b[1]], PALM * 0.9));
        slabs.push([joints[a[0]], joints[a[1]], joints[b[0]], joints[b[1]]]);
    }
    // The web from the thumb to the index finger: bones across it, since
    // the two spread too far apart for a slab.
    let (thumb, index) = (FINGERS[0], FINGERS[1]);
    for along in [0.35, 0.7, 1.0] {
        let across = |finger: &[usize]| joints[finger[0]].lerp(joints[finger[1]], along);
        bones.push((across(thumb), across(index), PALM * 0.8));
    }

    let mut items = Vec::with_capacity(balls.len() + bones.len() + slabs.len());
    let first = look.first_id + (hand as u64) * 0x100;
    for [a0, a1, b0, b1] in slabs {
        let id = first + 1 + items.len() as u64;
        // Along the two bones, across from one to the other, and as
        // thick as they are, less a little so their roundness shows.
        let along = (a1 - a0 + b1 - b0) * 0.5;
        let across = (b0 + b1 - a0 - a1) * 0.5;
        let z = along.normalize_or_zero();
        let x = (across - z * across.dot(z)).normalize_or_zero();
        let y = z.cross(x);
        let thick = 1.84 * PALM * UNITS_PER_METRE;
        let middle = (a0 + a1 + b0 + b1) * 0.25;
        let transform = Mat4::from_cols(
            (x * across.dot(x)).extend(0.0),
            (y * thick).extend(0.0),
            (z * along.length()).extend(0.0),
            middle.extend(1.0),
        );
        items.push(piece(look, Shape::Block, transform, id));
    }
    for (at, radius) in balls {
        let size = Vec3::splat(2.0 * radius * UNITS_PER_METRE);
        let transform = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, at);
        let id = first + 1 + items.len() as u64;
        items.push(piece(look, Shape::Sphere, transform, id));
    }
    for (from, to, radius) in bones {
        let along = to - from;
        let length = along.length();
        // A piece that isn't drawn still uses up its id, so the others
        // keep theirs.
        let id = first + 1 + items.len() as u64;
        // The engine's cylinder lies along X, one unit long and wide.
        let turn = if length > 1e-5 {
            Quat::from_rotation_arc(Vec3::X, along / length)
        } else {
            Quat::IDENTITY
        };
        let wide = 2.0 * radius * UNITS_PER_METRE;
        let transform = Mat4::from_scale_rotation_translation(
            Vec3::new(length.max(1e-5), wide, wide),
            turn,
            (from + to) * 0.5,
        );
        items.push(piece(look, Shape::Cylinder, transform, id));
    }
    items
}

/// A hand's 26 joints by its shape alone, in metres: the wrist at the
/// origin, the fingers along -Z, the palm facing down (-Y) and the thumb
/// toward the body's middle. `hand` is 0 for the left and 1 for the
/// right; `curl` is how far each finger is closed, the thumb first, from
/// 0 (flat) to 1 (a fist).
pub(crate) fn hand_shape(hand: usize, curl: [f32; 5]) -> [Vec3; JOINTS] {
    let mirror = if hand == 0 { -1.0 } else { 1.0 };
    let mut joints = [Vec3::ZERO; JOINTS];
    joints[0] = Vec3::new(0.0, 0.0, -0.05);
    // Each finger: where it starts across the heel of the hand, how far
    // out it fans, and its bones' lengths (an adult's hand).
    let fingers: [(f32, f32, &[f32]); 5] = [
        (-0.022, -0.75, &[0.040, 0.034, 0.026]),
        (-0.018, -0.10, &[0.068, 0.042, 0.026, 0.022]),
        (-0.004, 0.0, &[0.066, 0.046, 0.030, 0.023]),
        (0.010, 0.10, &[0.060, 0.042, 0.028, 0.022]),
        (0.022, 0.22, &[0.054, 0.032, 0.020, 0.019]),
    ];
    // How far each joint of a finger bends in a fist, from the knuckle
    // out, in radians.
    const BEND: [f32; 3] = [1.4, 1.6, 0.9];
    for (finger, ((start, fan, lengths), chain)) in fingers.into_iter().zip(FINGERS).enumerate() {
        let curl = curl[finger].clamp(0.0, 1.0);
        let mut at = Vec3::new(start, 0.0, -0.022);
        joints[chain[0]] = at;
        if finger == 0 {
            // The thumb closes across the palm: it swings in under the
            // index finger and its two joints bend.
            let swing = Quat::from_rotation_y(-fan * (1.0 - 0.6 * curl))
                * Quat::from_rotation_x(-0.45 * curl);
            let mut along = swing * Vec3::NEG_Z;
            let across = swing * Vec3::Y;
            for (bone, (&length, &joint)) in lengths.iter().zip(&chain[1..]).enumerate() {
                if bone > 0 {
                    along = Quat::from_axis_angle(across, -0.55 * curl) * along;
                }
                at += along * length;
                joints[joint] = at;
            }
            continue;
        }
        let fan = Quat::from_rotation_y(-fan);
        let mut bent = 0.0;
        for (bone, (&length, &joint)) in lengths.iter().zip(&chain[1..]).enumerate() {
            // The bone in the palm doesn't bend; each one after it bends
            // further toward the palm.
            if bone > 0 {
                bent += BEND[bone - 1] * curl;
            }
            at += fan * Quat::from_rotation_x(-bent) * Vec3::NEG_Z * length;
            joints[joint] = at;
        }
    }
    joints.map(|joint| Vec3::new(joint.x * mirror, joint.y, joint.z))
}

/// Where the middle of a held controller's handle is in [`hand_shape`]'s
/// terms: under the palm, below the knuckles.
const HANDLE: Vec3 = Vec3::new(0.0, -0.030, -0.078);

/// The joints of a hand holding a controller, in the room (metres), from
/// the controller's grip pose (OpenXR's: -Z along the handle from the
/// little finger to the thumb, +X out of the left palm and into the
/// right one). The index finger follows the `trigger` and the others the
/// grip's `squeeze`, each 0 to 1.
pub(crate) fn held_hand(
    hand: usize,
    position: Vec3,
    orientation: Quat,
    trigger: f32,
    squeeze: f32,
) -> [Vec3; JOINTS] {
    let rest = 0.62 + 0.25 * squeeze.clamp(0.0, 1.0);
    let index = 0.30 + 0.50 * trigger.clamp(0.0, 1.0);
    let shape = hand_shape(hand, [0.55, index, rest, rest, rest]);
    // The shape's axes in the grip's: its fingers (-Z) run along the
    // grip's -Y, and its thumb's side is the grip's -Z.
    let turn = if hand == 0 {
        Mat3::from_cols(Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)
    } else {
        Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y)
    };
    let handle = Vec3::new(
        if hand == 0 { -HANDLE.x } else { HANDLE.x },
        HANDLE.y,
        HANDLE.z,
    );
    shape.map(|joint| position + orientation * (turn * (joint - handle)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An open hand, in metres ([`hand_shape`]).
    pub(crate) fn open_hand(side: usize) -> [Vec3; JOINTS] {
        hand_shape(side, [0.0; 5])
    }

    #[test]
    fn a_hand_is_drawn_at_its_joints_at_the_worlds_scale() {
        let at = Vec3::new(10.0, 5.0, -3.0);
        let joints = open_hand(1).map(|joint| at + joint * UNITS_PER_METRE);
        let items = hand_items(&joints, 1);
        // A ball a joint but the palm's, and a bone or a piece of palm
        // between them.
        let balls: Vec<_> = items
            .iter()
            .filter(|item| matches!(item.shape, Shape::Sphere))
            .collect();
        assert_eq!(balls.len(), JOINTS - 1);
        // The fingers' bones, the heel's, across the knuckles, the
        // thumb's web, and the palm's slabs.
        assert_eq!(items.len() - balls.len(), 19 + 5 + 3 + 3 + 3);
        for joint in &joints[1..] {
            assert!(
                balls
                    .iter()
                    .any(|ball| (ball.transform.w_axis.truncate() - *joint).length() < 1e-4),
                "no ball at {joint}"
            );
        }
        // The index finger's tip is a 14 mm ball, in units.
        let tip = balls
            .iter()
            .find(|ball| (ball.transform.w_axis.truncate() - joints[10]).length() < 1e-4)
            .unwrap();
        let wide = tip.transform.x_axis.length();
        assert!((wide - 0.014 * UNITS_PER_METRE).abs() < 1e-5, "{wide}");
        // Every bone reaches from one joint to another: its ends are
        // half its length either side of its middle, along its X.
        for bone in items
            .iter()
            .filter(|item| matches!(item.shape, Shape::Cylinder))
        {
            let middle = bone.transform.w_axis.truncate();
            let half = bone.transform.x_axis.truncate() * 0.5;
            // An end is a joint, or part way along a bone in the palm.
            let on_a_joint = |end: Vec3| {
                joints[1..].windows(2).any(|pair| {
                    let bone = pair[1] - pair[0];
                    let along = ((end - pair[0]).dot(bone) / bone.length_squared()).clamp(0.0, 1.0);
                    (pair[0] + bone * along - end).length() < 1e-3
                })
            };
            assert!(on_a_joint(middle + half) && on_a_joint(middle - half));
        }
    }

    #[test]
    fn each_piece_keeps_its_own_id_and_the_two_hands_share_none() {
        let left = hand_items(&open_hand(0), 0);
        let right = hand_items(&open_hand(1), 1);
        let mut ids: Vec<u64> = left.iter().chain(&right).map(|item| item.id).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
        assert!(ids.iter().all(|&id| id != 0));
        // The same hand a frame later has the same ids, piece for piece.
        let again = hand_items(&open_hand(0).map(|joint| joint + Vec3::X), 0);
        assert!(left.iter().zip(&again).all(|(a, b)| a.id == b.id));
    }

    #[test]
    fn a_hand_the_headset_lost_draws_nothing() {
        let mut joints = open_hand(1);
        joints[7].x = f32::NAN;
        assert!(hand_items(&joints, 1).is_empty());
    }

    #[test]
    fn a_fist_closes_the_fingers_onto_the_palm_and_keeps_every_bone_its_length() {
        for hand in 0..2 {
            let open = hand_shape(hand, [0.0; 5]);
            let fist = hand_shape(hand, [1.0; 5]);
            for finger in FINGERS {
                for bone in finger.windows(2) {
                    let length =
                        |joints: &[Vec3; JOINTS]| (joints[bone[1]] - joints[bone[0]]).length();
                    assert!((length(&open) - length(&fist)).abs() < 1e-5);
                }
            }
            // Open, the fingertips are far out and level with the palm;
            // closed, they're under it and back near the knuckles.
            for finger in &FINGERS[1..] {
                let (tip, knuckle) = (finger[4], finger[1]);
                assert!(open[tip].y.abs() < 1e-5 && open[tip].z < open[knuckle].z - 0.05);
                assert!(fist[tip].y < -0.01, "hand {hand}: {}", fist[tip]);
                assert!((fist[tip] - fist[knuckle]).length() < 0.06);
            }
            // The left hand is the right one mirrored.
            let other = hand_shape(1 - hand, [1.0; 5]);
            for (a, b) in fist.iter().zip(&other) {
                assert!((Vec3::new(-a.x, a.y, a.z) - *b).length() < 1e-6);
            }
        }
    }

    #[test]
    fn a_held_hand_wraps_the_controllers_handle() {
        // A right controller held out as for a handshake: the handle
        // upright (the grip's -Z up), the palm facing left (the grip's +X
        // to the right, its +Y back toward the wearer).
        let upright = Quat::from_mat3(&Mat3::from_cols(Vec3::X, Vec3::Z, Vec3::NEG_Y));
        assert!((upright * Vec3::NEG_Z - Vec3::Y).length() < 1e-5);
        let at = Vec3::new(0.2, 1.2, -0.4);
        let right = held_hand(1, at, upright, 0.0, 0.0);
        // The wrist is behind the handle (toward the wearer) and the
        // knuckles in front; the thumb's side is up; the fingers come
        // round the handle on its left, where the palm faces.
        let (wrist, knuckle, tip, thumb) = (right[1], right[12], right[15], right[5]);
        assert!(wrist.z > at.z + 0.04, "{wrist}");
        assert!(knuckle.z < at.z, "{knuckle}");
        assert!(right[7].y > right[22].y + 0.03, "index above little");
        assert!(thumb.y > at.y, "{thumb}");
        assert!(
            right[0].x > at.x && tip.x < at.x,
            "palm {} tip {tip}",
            right[0]
        );
        // Every joint is within a hand's length of the handle.
        assert!(right.iter().all(|joint| (*joint - at).length() < 0.13));
        // The left hand in the same grip is its mirror image.
        let left = held_hand(0, Vec3::new(-at.x, at.y, at.z), upright, 0.0, 0.0);
        for (l, r) in left.iter().zip(&right) {
            assert!((Vec3::new(-l.x, l.y, l.z) - *r).length() < 1e-5, "{l} {r}");
        }
        // Pulling the trigger closes the index finger and nothing else.
        let pulled = held_hand(1, at, upright, 1.0, 0.0);
        assert!((pulled[10] - right[10]).length() > 0.02);
        assert!((pulled[15] - right[15]).length() < 1e-6);
        // Squeezing the grip closes the other three.
        let squeezed = held_hand(1, at, upright, 0.0, 1.0);
        assert!((squeezed[15] - right[15]).length() > 0.005);
        assert!((squeezed[10] - right[10]).length() < 1e-6);
    }

    /// The picture a wearer has of their own hands, held out over a
    /// floor: `AXCENITY_SNAPSHOTS=<folder>` keeps it as `vr-hands.png`.
    #[test]
    fn the_wearers_hands_show_in_front_of_them() {
        use axcenity_core::{ClassName, Value, Vector3, World};

        let Some((device, queue)) = crate::tests::test_gpu() else {
            return;
        };
        let mut world = World::new();
        let floor = world.create(ClassName::Part).unwrap();
        world.set_parent(floor, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("Size", Value::Vector3(Vector3::new(60.0, 1.0, 60.0))),
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ] {
            world.set_property(floor, name, value).unwrap();
        }
        // Eyes 1.63 m up, looking ahead and a little down at hands held
        // out 40 cm in front, 30 cm apart.
        let eyes = Vec3::new(0.0, 1.63, 0.0) * UNITS_PER_METRE;
        let camera = axcenity_render::Camera {
            position: eyes,
            look_at: eyes + Vec3::new(0.0, -0.55, -1.0),
            fov_y_degrees: 60.0,
        };
        let (width, height) = (640, 480);
        let assets = axcenity_assets::Assets::default();
        let mut renderer = axcenity_render::TextureRenderer::new(&device, &queue, width, height);
        let mut draw = |hands: bool| {
            let mut list = axcenity_scene::build_draw_list(&world, &assets, camera);
            for side in 0..2 {
                let across = if side == 0 { -0.15 } else { 0.15 };
                let wrist = Vec3::new(across, 1.63 - 0.24, -0.30);
                // Turned a little palm-inward and tipped up, as held-out
                // hands are.
                let turn = Quat::from_rotation_z(if side == 0 { -0.5 } else { 0.5 })
                    * Quat::from_rotation_x(0.35);
                let joints = open_hand(side).map(|joint| (wrist + turn * joint) * UNITS_PER_METRE);
                if hands {
                    list.items.extend(hand_items(&joints, side));
                }
            }
            renderer.render(&list).unwrap();
            renderer.read_pixels()
        };
        let bare = draw(false);
        let with = draw(true);
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::tests::write_png(
                &std::path::Path::new(&folder).join("vr-hands.png"),
                &with,
                (width, height),
            );
        }
        // Where each hand is, the picture changed: a hand covers a few
        // percent of each half, and nothing like all of it.
        let changed = |left: bool| {
            (0..height)
                .flat_map(|y| (0..width / 2).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let x = if left { x } else { x + width / 2 };
                    let i = ((y * width + x) * 4) as usize;
                    (0..3).any(|c| bare[i + c].abs_diff(with[i + c]) > 24)
                })
                .count() as f32
                / (width * height / 2) as f32
        };
        for (name, share) in [("left", changed(true)), ("right", changed(false))] {
            assert!(share > 0.02 && share < 0.35, "the {name} hand: {share}");
        }
    }
}
