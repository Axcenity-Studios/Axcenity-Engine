//! Hand guides (controller-free play, H7): beside a bare hand, a see-through
//! "ghost" hand shows the gesture that hand can make now, over and over,
//! with a one-line caption above it. Paul, from the Quest (2026-12-24):
//! the bare-hands menu wants "quick helper pictures to give people an idea
//! of what to do", and teleport and smooth movement "would be better with
//! some guides".
//!
//! Each hand shows at most one guide, picked by what it can do this frame:
//! with the menu open, the hand pointing at it shows the pinch that clicks
//! (and drags to scroll); otherwise the move hand shows the teleport (or,
//! moving smoothly, the push that walks), and while a teleport waits, the
//! open hand that cancels it; the other hand first shows how to open the
//! menu from its palm, then the turn. A guide stops showing once its
//! gesture has been done [`LEARNED`] times, and hides while its hand is
//! busy (pinching) so it never stands in the way. What was learned lasts
//! the play session.
//!
//! In the room, in metres, as OpenXR places it (Y up), like the hands.

use std::sync::{Arc, OnceLock};

use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{DrawItem, Material, MeshSource, Shading, Shape, TextureSource};

use super::hands::{self, FINGERS, JOINTS, Look};
use super::moving::{MoveMode, TurnMode};
use super::{Room, UNITS_PER_METRE};

/// How many times a gesture is done before its guide stops showing.
pub(crate) const LEARNED: u32 = 3;
/// How long one showing of a gesture takes, in seconds, before it starts
/// again.
const LOOP: f32 = 2.4;
/// How far beside the real hand the ghost hand floats (outward, away from
/// the body's middle), and how far above it, in metres.
const BESIDE: f32 = 0.13;
const ABOVE: f32 = 0.03;
/// The caption: how far over the ghost hand's wrist, and its size (metres
/// and pixels).
const CAPTION_ABOVE: f32 = 0.075;
const CAPTION_SIZE: [f32; 2] = [0.12, 0.022];
const CAPTION_PIXELS: [u32; 2] = [640, 116];
/// The ghost hand's look: pale blue, half see-through, lit by nothing.
const GHOST: [f32; 3] = [0.55, 0.78, 1.0];
const GHOST_OPACITY: f32 = 0.45;
/// Draw ids: the ghost hands' pieces (as [`hands`] numbers them) and the
/// two captions.
const GHOST_ID: u64 = 0x5652_4775_6964_0000;
const CAPTION_ID: u64 = 0x5652_4361_7074_0000;

/// A gesture a guide shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Guide {
    /// The menu hand's palm turned to the eyes brings up its button.
    OpenMenu,
    /// A pinch at the menu clicks; held and moved, it drags or scrolls.
    Click,
    /// Pinch, aim the arc, let go: teleport.
    Teleport,
    /// While a teleport waits, opening the hand flat drops it.
    Cancel,
    /// Pinch and swipe sideways: a snap turn.
    SnapTurn,
    /// Pinch and push away: walk, as far as it's pushed.
    Walk,
    /// Pinch and move sideways: turn smoothly.
    SmoothTurn,
}

impl Guide {
    const ALL: [Guide; 7] = [
        Guide::OpenMenu,
        Guide::Click,
        Guide::Teleport,
        Guide::Cancel,
        Guide::SnapTurn,
        Guide::Walk,
        Guide::SmoothTurn,
    ];

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|&guide| guide == self)
            .unwrap_or(0)
    }

    /// The caption over it.
    pub(crate) fn caption(self) -> &'static str {
        match self {
            Guide::OpenMenu => "Turn your palm to you for the menu",
            Guide::Click => "Pinch to click, pinch and drag to scroll",
            Guide::Teleport => "Pinch, aim, let go to teleport",
            Guide::Cancel => "Open your hand flat to cancel",
            Guide::SnapTurn => "Pinch and swipe to turn",
            Guide::Walk => "Pinch and push to walk",
            Guide::SmoothTurn => "Pinch and move sideways to turn",
        }
    }
}

/// What the hands could do this frame, for picking the guides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Seen {
    /// Each hand, left then right: whether it's bare (seen, holding no
    /// controller) and whether it pinches now.
    pub(crate) bare: [bool; 2],
    pub(crate) pinched: [bool; 2],
    /// The hand that moves the wearer (the other turns them and has the
    /// menu's button).
    pub(crate) move_hand: usize,
    pub(crate) move_mode: MoveMode,
    pub(crate) turn_mode: TurnMode,
    pub(crate) menu_open: bool,
    /// The hand pointing at the open menu, if one is.
    pub(crate) pointing: Option<usize>,
    /// Whether a teleport's arc is out, waiting to land or be dropped.
    pub(crate) arc_out: bool,
    /// The player turned the guides off (`XRHandGuides`, the menu's VR
    /// page): none shows.
    pub(crate) turned_off: bool,
}

/// The guides' state from frame to frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct Guides {
    /// How many times each gesture ([`Guide::ALL`]'s order) has been done.
    done: [u32; 7],
    /// Each hand's guide this frame and how far into its loop it is.
    shown: [Option<(Guide, f32)>; 2],
}

impl Guides {
    /// Counts `guide`'s gesture as done once more.
    pub(crate) fn did(&mut self, guide: Guide) {
        let done = &mut self.done[guide.index()];
        *done = done.saturating_add(1);
    }

    fn learned(&self, guide: Guide) -> bool {
        self.done[guide.index()] >= LEARNED
    }

    /// Picks each hand's guide for `seen`, `seconds` after the last step.
    pub(crate) fn step(&mut self, seen: Seen, seconds: f32) {
        let picked = [0, 1].map(|side| self.pick(side, seen));
        for (shown, picked) in self.shown.iter_mut().zip(picked) {
            *shown = picked.map(|guide| {
                // The same guide goes on through its loop; a new one starts
                // at its start.
                let clock = match *shown {
                    Some((was, clock)) if was == guide => (clock + seconds / LOOP).fract(),
                    _ => 0.0,
                };
                (guide, clock)
            });
        }
    }

    fn pick(&self, side: usize, seen: Seen) -> Option<Guide> {
        if seen.turned_off || !seen.bare[side] {
            return None;
        }
        let moving = side == seen.move_hand;
        let guide = if seen.menu_open {
            // Only the hand that points at the menu, or the move hand while
            // neither does, shows the click.
            let pointer = seen.pointing.unwrap_or(seen.move_hand);
            (side == pointer).then_some(Guide::Click)?
        } else if moving && seen.arc_out {
            Guide::Cancel
        } else if moving {
            match seen.move_mode {
                MoveMode::Teleport => Guide::Teleport,
                MoveMode::Smooth => Guide::Walk,
            }
        } else if !self.learned(Guide::OpenMenu) {
            Guide::OpenMenu
        } else {
            match seen.turn_mode {
                TurnMode::Snap => Guide::SnapTurn,
                TurnMode::Smooth => Guide::SmoothTurn,
            }
        };
        // Learned, or the hand is busy doing something (the cancel shows
        // while the teleport's pinch is held, which is its moment).
        let busy = seen.pinched[side] && guide != Guide::Cancel;
        (!self.learned(guide) && !busy).then_some(guide)
    }

    /// Each hand's guide, left then right, and how far into its loop (0
    /// to 1) it is.
    pub(crate) fn shown(&self) -> [Option<(Guide, f32)>; 2] {
        self.shown
    }
}

/// A smooth step from 0 at `from` to 1 at `to`.
fn ease(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How closed the ghost's pinch is at `clock` (0 to 1 through its loop):
/// open, closing, held, opening again.
fn pinch_at(clock: f32) -> f32 {
    ease(0.15, 0.32, clock) * (1.0 - ease(0.78, 0.92, clock))
}

/// The ghost hand at `clock` for `guide`: its shape in
/// [`hands::hand_shape`]'s terms (wrist at the origin, fingers along -Z,
/// palm down), how far it has moved from where it rests (+X to the
/// wearer's right, -Z away from them) and how it's turned.
fn pose(guide: Guide, side: usize, clock: f32) -> ([Vec3; JOINTS], Vec3, Quat) {
    let pinch = pinch_at(clock);
    // Toward the body's middle: +X for the left hand, -X for the right.
    let inward = if side == 0 { 1.0 } else { -1.0 };
    match guide {
        Guide::OpenMenu => {
            // The hand turns over, palm up and toward the eyes, and back.
            let turned = ease(0.15, 0.4, clock) * (1.0 - ease(0.8, 0.95, clock));
            let roll =
                Quat::from_rotation_z(inward * -2.6 * turned) * Quat::from_rotation_x(0.9 * turned);
            (hands::hand_shape(side, [0.0; 5]), Vec3::ZERO, roll)
        }
        Guide::Cancel => {
            // From a held pinch to a flat, open hand.
            let open = ease(0.25, 0.55, clock) * (1.0 - ease(0.85, 0.98, clock));
            (pinched(side, 1.0 - open), Vec3::ZERO, Quat::IDENTITY)
        }
        Guide::Click | Guide::Teleport => {
            // A pinch held a moment; the teleport's aims a little up and
            // out as it's held.
            let aim = if guide == Guide::Teleport {
                Vec3::new(0.0, 0.015, -0.03) * ease(0.32, 0.7, clock) * pinch
            } else {
                Vec3::ZERO
            };
            (pinched(side, pinch), aim, Quat::IDENTITY)
        }
        Guide::SnapTurn | Guide::SmoothTurn => {
            // Pinched, the hand sweeps across about 8 cm and comes back
            // open.
            let across = ease(0.32, 0.65, clock) * (1.0 - ease(0.85, 1.0, clock));
            let out = Vec3::X * (-inward * 0.08 * across);
            (pinched(side, pinch), out, Quat::IDENTITY)
        }
        Guide::Walk => {
            // Pinched, the hand pushes about 10 cm away and comes back.
            let push = ease(0.32, 0.65, clock) * (1.0 - ease(0.85, 1.0, clock));
            (
                pinched(side, pinch),
                Vec3::NEG_Z * (0.10 * push),
                Quat::IDENTITY,
            )
        }
    }
}

/// A hand `closed` (0 to 1) into a pinch: the thumb and index curl and
/// their tips meet; the other fingers curl a little.
fn pinched(side: usize, closed: f32) -> [Vec3; JOINTS] {
    let curl = [0.45, 0.45, 0.2, 0.25, 0.3].map(|curl| curl * closed);
    let mut joints = hands::hand_shape(side, curl);
    let (thumb, index) = (FINGERS[0], FINGERS[1]);
    let (thumb_tip, index_tip) = (thumb[thumb.len() - 1], index[index.len() - 1]);
    let meet = (joints[thumb_tip] + joints[index_tip]) * 0.5;
    for finger in [thumb, index] {
        let tip = joints[finger[finger.len() - 1]];
        let pull = (meet - tip) * closed;
        // The tip goes all the way; the joints before it less, down to
        // none at the finger's root.
        let last = (finger.len() - 1) as f32;
        for (k, &joint) in finger.iter().enumerate() {
            let share = k as f32 / last;
            joints[joint] += pull * share * share;
        }
    }
    joints
}

/// The way the wearer faces, flat: the head's turn about the up axis only.
fn facing(head: Quat) -> Quat {
    let forward = head * Vec3::NEG_Z;
    let flat = Vec3::new(forward.x, 0.0, forward.z);
    if flat.length_squared() < 1e-6 {
        return Quat::IDENTITY;
    }
    let flat = flat.normalize();
    Quat::from_rotation_y(f32::atan2(-flat.x, -flat.z))
}

/// The draw items for the guides `shown` ([`Guides::shown`]) beside the
/// hands whose wrists are at `wrists` (in the room), with the head at
/// `head` (in the room), placed in the world by `room`.
pub(crate) fn guide_items(
    shown: [Option<(Guide, f32)>; 2],
    wrists: [Option<Vec3>; 2],
    head: (Vec3, Quat),
    room: &Room,
) -> Vec<DrawItem> {
    let mut items = Vec::new();
    let turn = facing(head.1);
    let look = Look {
        material: Material {
            base_color: GHOST,
            emissive: GHOST.map(|channel| channel * 0.35),
            opacity: GHOST_OPACITY,
            shading: Shading::Unlit,
            ..Material::default()
        },
        casts_shadow: false,
        first_id: GHOST_ID,
    };
    for side in 0..2 {
        let (Some((guide, clock)), Some(wrist)) = (shown[side], wrists[side]) else {
            continue;
        };
        // Beside the real hand, on its outside, a little up.
        let outward = if side == 0 { -1.0 } else { 1.0 };
        let rest = wrist + turn * Vec3::new(outward * BESIDE, ABOVE, 0.0);
        let (shape, moved, roll) = pose(guide, side, clock);
        let joints = shape.map(|joint| room.place(rest + turn * (moved + roll * joint)));
        items.extend(hands::hand_items_as(&look, &joints, side));
        // The caption over it, facing the eyes.
        let at = rest + Vec3::Y * CAPTION_ABOVE;
        let to_eyes = head.0 - at;
        let flat = Vec3::new(to_eyes.x, 0.0, to_eyes.z);
        let card_turn = if flat.length_squared() > 1e-6 {
            Quat::from_rotation_arc(Vec3::Z, flat.normalize())
        } else {
            turn
        };
        items.push(caption_item(
            guide,
            room.place(at),
            room.facing(card_turn),
            side,
        ));
    }
    items
}

/// A caption's card: a quad facing +Z in its own terms, with the
/// caption's picture on it, `size` metres across.
fn caption_item(guide: Guide, at: Vec3, turn: Quat, side: usize) -> DrawItem {
    let size = Vec3::new(CAPTION_SIZE[0], CAPTION_SIZE[1], 1.0) * UNITS_PER_METRE;
    DrawItem {
        shape: Shape::Mesh(quad()),
        transform: Mat4::from_scale_rotation_translation(size, turn, at),
        material: Material {
            base_color: [1.0; 3],
            base_color_texture: Some(caption_picture(guide)),
            alpha_cutoff: 0.5,
            shading: Shading::Unlit,
            double_sided: true,
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: CAPTION_ID + side as u64,
        cull_distance: 0.0,
        lod_bias: 1.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

/// A guide's caption picture, drawn once.
fn caption_picture(guide: Guide) -> Arc<dyn TextureSource> {
    static PICTURES: OnceLock<Vec<Arc<CaptionPicture>>> = OnceLock::new();
    let pictures = PICTURES.get_or_init(|| {
        Guide::ALL
            .iter()
            .enumerate()
            .map(|(index, guide)| {
                let image = axcenity_xr::hud::draw_caption(
                    guide.caption(),
                    CAPTION_PIXELS[0],
                    CAPTION_PIXELS[1],
                );
                Arc::new(CaptionPicture {
                    key: CAPTION_ID ^ (0x1000 + index as u64),
                    size: (image.width, image.height),
                    rgba: image.pixels,
                })
            })
            .collect()
    });
    pictures[guide.index()].clone()
}

struct CaptionPicture {
    key: u64,
    size: (u32, u32),
    rgba: Vec<u8>,
}

impl TextureSource for CaptionPicture {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// A unit quad in the XY plane facing +Z, the picture's top at +Y.
struct Quad;

const QUAD_POSITIONS: [[f32; 3]; 4] = [
    [-0.5, -0.5, 0.0],
    [0.5, -0.5, 0.0],
    [0.5, 0.5, 0.0],
    [-0.5, 0.5, 0.0],
];
const QUAD_NORMALS: [[f32; 3]; 4] = [[0.0, 0.0, 1.0]; 4];
const QUAD_UVS: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];

impl MeshSource for Quad {
    fn key(&self) -> u64 {
        CAPTION_ID ^ 0xFFFF
    }
    fn positions(&self) -> &[[f32; 3]] {
        &QUAD_POSITIONS
    }
    fn normals(&self) -> &[[f32; 3]] {
        &QUAD_NORMALS
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &QUAD_UVS
    }
    fn indices(&self) -> &[u32] {
        &QUAD_INDICES
    }
}

fn quad() -> Arc<dyn MeshSource> {
    static QUAD: OnceLock<Arc<Quad>> = OnceLock::new();
    QUAD.get_or_init(|| Arc::new(Quad)).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Seen {
        Seen {
            bare: [true, true],
            move_hand: 1,
            ..Seen::default()
        }
    }

    fn guides_of(guides: &mut Guides, seen: Seen) -> [Option<Guide>; 2] {
        guides.step(seen, 0.016);
        guides.shown().map(|shown| shown.map(|(guide, _)| guide))
    }

    #[test]
    fn turned_off_no_hand_shows_a_guide() {
        let mut guides = Guides::default();
        let off = Seen {
            turned_off: true,
            ..seen()
        };
        assert_eq!(guides_of(&mut guides, off), [None, None]);
        let menu = Seen {
            menu_open: true,
            ..off
        };
        assert_eq!(guides_of(&mut guides, menu), [None, None]);
        // Turned on again, they show where they left off.
        assert_eq!(
            guides_of(&mut guides, seen()),
            [Some(Guide::OpenMenu), Some(Guide::Teleport)]
        );
    }

    #[test]
    fn bare_hands_show_the_teleport_and_how_to_open_the_menu_first() {
        let mut guides = Guides::default();
        assert_eq!(
            guides_of(&mut guides, seen()),
            [Some(Guide::OpenMenu), Some(Guide::Teleport)]
        );
        // Opened often enough, the turn hand shows its turn instead.
        for _ in 0..LEARNED {
            guides.did(Guide::OpenMenu);
        }
        assert_eq!(
            guides_of(&mut guides, seen()),
            [Some(Guide::SnapTurn), Some(Guide::Teleport)]
        );
        // A hand holding a controller shows nothing.
        let held = Seen {
            bare: [false, true],
            ..seen()
        };
        assert_eq!(guides_of(&mut guides, held), [None, Some(Guide::Teleport)]);
    }

    #[test]
    fn smooth_movement_shows_the_push_and_the_sideways_turn() {
        let mut guides = Guides::default();
        for _ in 0..LEARNED {
            guides.did(Guide::OpenMenu);
        }
        let smooth = Seen {
            move_mode: MoveMode::Smooth,
            turn_mode: TurnMode::Smooth,
            ..seen()
        };
        assert_eq!(
            guides_of(&mut guides, smooth),
            [Some(Guide::SmoothTurn), Some(Guide::Walk)]
        );
    }

    #[test]
    fn a_waiting_teleport_shows_the_cancel_and_the_open_menu_the_click() {
        let mut guides = Guides::default();
        let waiting = Seen {
            arc_out: true,
            pinched: [false, true],
            ..seen()
        };
        assert_eq!(guides_of(&mut guides, waiting)[1], Some(Guide::Cancel));
        let menu = Seen {
            menu_open: true,
            pointing: Some(0),
            ..seen()
        };
        assert_eq!(guides_of(&mut guides, menu), [Some(Guide::Click), None]);
    }

    #[test]
    fn a_guide_hides_while_its_hand_pinches_and_once_learned() {
        let mut guides = Guides::default();
        let pinching = Seen {
            pinched: [false, true],
            ..seen()
        };
        assert_eq!(guides_of(&mut guides, pinching)[1], None);
        for _ in 0..LEARNED {
            guides.did(Guide::Teleport);
        }
        assert_eq!(guides_of(&mut guides, seen())[1], None);
    }

    #[test]
    fn a_guide_loops_and_a_new_one_starts_at_its_start() {
        let mut guides = Guides::default();
        guides.step(seen(), 0.0);
        for _ in 0..100 {
            guides.step(seen(), 0.05);
        }
        let (_, clock) = guides.shown()[1].unwrap();
        assert!((clock - (5.0 / LOOP).fract()).abs() < 1e-3, "{clock}");
        let smooth = Seen {
            move_mode: MoveMode::Smooth,
            ..seen()
        };
        guides.step(smooth, 0.05);
        assert_eq!(guides.shown()[1], Some((Guide::Walk, 0.0)));
    }

    #[test]
    fn the_ghosts_pinch_closes_its_thumb_and_index_tips_together() {
        let tips = |joints: &[Vec3; JOINTS]| {
            let (thumb, index) = (FINGERS[0], FINGERS[1]);
            joints[thumb[thumb.len() - 1]].distance(joints[index[index.len() - 1]])
        };
        let open = pinched(1, 0.0);
        let closed = pinched(1, 1.0);
        assert!(tips(&open) > 0.04, "{}", tips(&open));
        assert!(tips(&closed) < 0.005, "{}", tips(&closed));
        // Through the loop: open at the start, held in the middle.
        assert_eq!(pinch_at(0.0), 0.0);
        assert!((pinch_at(0.55) - 1.0).abs() < 1e-6);
        assert_eq!(pinch_at(0.99), 0.0);
    }

    #[test]
    fn the_walk_ghost_pushes_away_and_the_turn_ghost_sweeps_outward() {
        let (_, pushed, _) = pose(Guide::Walk, 1, 0.7);
        assert!(pushed.z < -0.09, "{pushed}");
        // The right hand sweeps to the right (outward), the left to the left.
        let (_, right, _) = pose(Guide::SnapTurn, 1, 0.7);
        let (_, left, _) = pose(Guide::SnapTurn, 0, 0.7);
        assert!(right.x > 0.07 && left.x < -0.07, "{right} {left}");
    }

    #[test]
    fn a_shown_guide_draws_a_see_through_ghost_hand_and_its_caption_beside_the_hand() {
        let room = Room {
            ground: Vec3::ZERO,
            turn: Quat::IDENTITY,
            floor: Vec3::ZERO,
            lift: 0.0,
        };
        let wrist = Vec3::new(0.25, 1.1, -0.35);
        let head = (Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY);
        let items = guide_items(
            [None, Some((Guide::Teleport, 0.0))],
            [None, Some(wrist)],
            head,
            &room,
        );
        let (cards, ghost): (Vec<_>, Vec<_>) = items
            .iter()
            .partition(|item| matches!(item.shape, Shape::Mesh(_)));
        assert_eq!(cards.len(), 1);
        assert!(!ghost.is_empty());
        assert!(items.iter().all(|item| !item.casts_shadow));
        assert!(ghost.iter().all(|item| item.material.opacity < 1.0));
        // Outward of the right wrist (to its right), above it.
        let card = cards[0].transform.w_axis.truncate() / UNITS_PER_METRE;
        assert!(card.x > wrist.x + 0.1 && card.y > wrist.y + 0.08, "{card}");
        // No id is shared with the wearer's own hands.
        let own = hands::hand_items(&hands::hand_shape(1, [0.0; 5]), 1);
        assert!(
            items
                .iter()
                .all(|item| own.iter().all(|mine| mine.id != item.id))
        );
    }

    #[test]
    fn every_caption_fits_its_card() {
        for guide in Guide::ALL {
            let image = axcenity_xr::hud::draw_caption(
                guide.caption(),
                CAPTION_PIXELS[0],
                CAPTION_PIXELS[1],
            );
            // Nothing was cut short: the text keeps clear of the ends.
            let middle = CAPTION_PIXELS[1] / 2;
            let at = |x: u32| image.pixels[((middle * image.width + x) * 4) as usize];
            assert!(
                at(CAPTION_PIXELS[1] / 2 + 2) < 120,
                "{guide:?} reaches the left end"
            );
            assert!(
                at(image.width - CAPTION_PIXELS[1] / 2 - 2) < 120,
                "{guide:?} reaches the right end"
            );
        }
    }
}
