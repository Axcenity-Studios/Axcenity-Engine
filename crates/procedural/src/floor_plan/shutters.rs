//! Model pieces an opening wears (Paul's architecture pieces, 2026-12-23):
//! a window's shutters, hung on the outside beside it, and a door's
//! handles, deadbolt and kickplate, made with each leaf so they swing
//! with it ([`DoorFit`], used by `openings`' `Leaf::hardware`).
//!
//! The models are set up as the other floor plan models are: Y up, their
//! front (-Z) facing out, their back on +Z. A shutters file has a `Left`
//! and a `Right` object (as seen from the front, so `Left` is on +X); a
//! handle's has `Right` (a lever pointing to the viewer's right, -X) and
//! `Left`; a deadbolt's has `Outside` and `Inside`; a kickplate's
//! `Kickplate`. A file without them is used whole. Handles and deadbolts
//! have their origin at the spindle, on the back.

use super::gable_accents::Piece;
use super::*;

/// Units between a window's frame and each shutter's inner edge.
const SHUTTER_GAP: f32 = 0.04;
/// Units a shutter's back stands off the wall's outside face, over any
/// cladding.
const SHUTTER_OFF_WALL: f32 = 0.02;
/// The deepest a shutter is drawn, in units.
const DEEPEST_SHUTTER: f32 = 0.6;
/// Units a deadbolt is above the handle.
pub(super) const DEADBOLT_ABOVE: f32 = 0.45;
/// Units a kickplate stops short of each edge of its leaf, and above the
/// leaf's foot.
const KICKPLATE_MARGIN: f32 = 0.12;
const KICKPLATE_FOOT: f32 = 0.03;

/// The model files an opening wears, and their objects' boxes once the
/// files are loaded (`make_plan_item` reads them; none before).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fittings {
    pub shutters: Option<String>,
    pub shutter_color: Color3,
    pub handle: Option<String>,
    pub deadbolt: Option<String>,
    pub kickplate: Option<String>,
    /// Each mesh id (a file, or `file#Object`) loaded so far, with its box.
    pub pieces: Vec<(String, Piece)>,
}

impl Fittings {
    /// What `item` (a PlanOpening) asks for.
    pub(super) fn of(item: &axcenity_core::Instance) -> Fittings {
        Fittings {
            shutters: path(item, "Shutters"),
            shutter_color: color(item, "ShutterColor", Color3::new(0.18, 0.3, 0.24)),
            handle: path(item, "HandleModel"),
            deadbolt: path(item, "DeadboltModel"),
            kickplate: path(item, "KickplateModel"),
            pieces: Vec::new(),
        }
    }

    /// Every mesh id worth loading: each file's objects, and the file.
    pub fn mesh_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        let mut add = |file: &Option<String>, objects: &[&str]| {
            if let Some(file) = file {
                ids.extend(objects.iter().map(|object| format!("{file}#{object}")));
                ids.push(file.clone());
            }
        };
        add(&self.shutters, &["Left", "Right"]);
        add(&self.handle, &["Left", "Right"]);
        add(&self.deadbolt, &["Outside", "Inside"]);
        add(&self.kickplate, &["Kickplate"]);
        ids
    }

    /// The mesh id and box of `file`'s `object`, or of the whole file when
    /// it hasn't got that object.
    fn piece(&self, file: &Option<String>, object: &str) -> Option<(String, Piece)> {
        let file = file.as_ref()?;
        let find = |id: &str| {
            self.pieces
                .iter()
                .find(|(known, piece)| known == id && piece.size.min_element() > 1e-5)
                .map(|(id, piece)| (id.clone(), *piece))
        };
        find(&format!("{file}#{object}")).or_else(|| find(file))
    }

    /// A door leaf's models, for `Leaf::hardware`.
    pub(super) fn door(&self) -> DoorFit {
        DoorFit {
            handle: [
                self.piece(&self.handle, "Right"),
                self.piece(&self.handle, "Left"),
            ],
            deadbolt: [
                self.piece(&self.deadbolt, "Outside"),
                self.piece(&self.deadbolt, "Inside"),
            ],
            kickplate: self.piece(&self.kickplate, "Kickplate"),
        }
    }
}

/// A door leaf's model pieces: its handle (`Right`, `Left`), deadbolt
/// (`Outside`, `Inside`) and kickplate.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct DoorFit {
    pub handle: [Option<(String, Piece)>; 2],
    pub deadbolt: [Option<(String, Piece)>; 2],
    pub kickplate: Option<(String, Piece)>,
}

impl DoorFit {
    /// The built-in handle gives way to a model.
    pub fn has_handle(&self) -> bool {
        self.handle.iter().any(Option::is_some)
    }

    /// The built-in deadbolt gives way to a model.
    pub fn has_deadbolt(&self) -> bool {
        self.deadbolt.iter().any(Option::is_some)
    }
}

/// Its rotation for a model facing `out` (on the plan): its front (-Z)
/// that way, Y up. Its +X then points along `out.perp()`.
pub(super) fn facing(out: Vec2) -> Quat {
    turn(out.perp())
}

/// The block drawing `piece` (from mesh `id`) at its own size, its origin
/// at `at` (`up` units high), facing `out`.
pub(super) fn placed(
    name: &'static str,
    (id, piece): &(String, Piece),
    at: Vec2,
    up: f32,
    out: Vec2,
) -> Block {
    let rotation = facing(out);
    let center = Vec3::new(at.x, up, at.y) + rotation * piece.center;
    Block {
        name,
        center,
        rotation,
        size: piece.size,
        look: Look::Model(id.clone()),
    }
}

/// A door leaf's handle on one face: the hand whose lever points towards
/// `hinge` (on the plan) as it faces `out`, at `at`.
pub(super) fn handle(fit: &DoorFit, at: Vec2, up: f32, out: Vec2, hinge: Vec2) -> Option<Block> {
    // A `Right` lever points along the model's -X.
    let right_points = -out.perp();
    let [right, left] = &fit.handle;
    let hand = if right_points.dot(hinge) >= 0.0 {
        right.as_ref().or(left.as_ref())
    } else {
        left.as_ref().or(right.as_ref())
    }?;
    Some(placed("Handle", hand, at, up, out))
}

/// The shutters `opening` asks for, beside `hole` in `wall`, in `out`: one
/// each side on the outside face, as tall as the hole and each half as
/// wide, kept on the wall.
pub(super) fn shutter_blocks(
    out: &mut Vec<Block>,
    opening: &Opening,
    hole: &Hole,
    wall: &Wall,
    side: f32,
) {
    let fit = &opening.fittings;
    if fit.shutters.is_none() {
        return;
    }
    let d = wall.direction();
    // Towards the inside, and seen from outside, its left.
    let n = d.perp() * side;
    let left = d * side;
    let height = hole.top - hole.sill;
    let width = (hole.to - hole.from) / 2.0;
    if height < 0.1 || width < 0.05 {
        return;
    }
    let face = -n * (wall.thickness / 2.0 + SHUTTER_OFF_WALL);
    let length = wall.length();
    // Seen from outside: (object, which way from the window).
    for (object, way) in [("Left", 1.0), ("Right", -1.0)] {
        let Some((id, piece)) = fit.piece(&fit.shutters, object) else {
            continue;
        };
        // Along the wall from its Start: the window's edge on that side.
        let towards = left * way;
        let edge = if towards.dot(d) > 0.0 {
            hole.to
        } else {
            hole.from
        };
        let step = towards.dot(d);
        let (a, b) = (
            edge + step * SHUTTER_GAP,
            edge + step * (SHUTTER_GAP + width),
        );
        if a.min(b) < 0.0 || a.max(b) > length {
            continue;
        }
        let depth = (piece.size.z * height / piece.size.y.max(1e-4)).min(DEEPEST_SHUTTER);
        let along = (a + b) / 2.0;
        let middle = wall.start + d * along + face - n * (depth / 2.0);
        out.push(Block {
            name: "Shutter",
            center: Vec3::new(middle.x, (hole.sill + hole.top) / 2.0, middle.y),
            rotation: facing(-n),
            size: Vec3::new(width, height, depth),
            look: Look::Model(id),
        });
    }
}

/// A door leaf's deadbolt (both faces) and kickplate (outside), `w` wide
/// from `bottom`, given its handle's spindle `spindle` along the leaf and
/// height `at`. `on_face(along, z)` is a point on the leaf's frame; `out`
/// is the way its outside faces; `outside` and `inside` the faces' z.
#[allow(clippy::too_many_arguments)]
pub(super) fn leaf_fittings(
    fit: &DoorFit,
    on_face: impl Fn(f32, f32) -> Vec2,
    out_dir: Vec2,
    (outside, inside): (f32, f32),
    (w, bottom, top): (f32, f32, f32),
    (spindle, at): (f32, f32),
    out: &mut Vec<Block>,
) {
    let bolt_at = at + DEADBOLT_ABOVE;
    if bolt_at < top - 0.2 {
        let [outer, inner] = &fit.deadbolt;
        if let Some(piece) = outer {
            out.push(placed(
                "Deadbolt",
                piece,
                on_face(spindle, outside),
                bolt_at,
                out_dir,
            ));
        }
        if let Some(piece) = inner {
            out.push(placed(
                "Deadbolt",
                piece,
                on_face(spindle, inside),
                bolt_at,
                -out_dir,
            ));
        }
    }
    if let Some((id, piece)) = &fit.kickplate {
        let across = w - KICKPLATE_MARGIN * 2.0;
        let high = piece.size.y.min((top - bottom) / 4.0);
        if across > 0.2 && high > 0.05 {
            let depth = piece.size.z.max(0.005);
            let middle = on_face(w / 2.0, outside) + out_dir * (depth / 2.0);
            let y = bottom + KICKPLATE_FOOT + high / 2.0;
            out.push(Block {
                name: "Kickplate",
                center: Vec3::new(middle.x, y, middle.y),
                rotation: facing(out_dir),
                size: Vec3::new(across, high, depth),
                look: Look::Model(id.clone()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_facing_a_way_has_its_front_that_way_and_its_x_to_the_left() {
        for out in [Vec2::X, -Vec2::X, Vec2::Y, Vec2::new(0.6, -0.8)] {
            let rotation = facing(out);
            let front = rotation * -Vec3::Z;
            assert!((Vec2::new(front.x, front.z) - out).length() < 1e-5, "{out}");
            let x = rotation * Vec3::X;
            assert!((Vec2::new(x.x, x.z) - out.perp()).length() < 1e-5);
        }
    }

    #[test]
    fn the_handle_whose_lever_points_to_the_hinge_is_chosen() {
        let piece = Piece {
            size: Vec3::splat(0.2),
            center: Vec3::ZERO,
        };
        let fit = DoorFit {
            handle: [
                Some(("h.glb#Right".into(), piece)),
                Some(("h.glb#Left".into(), piece)),
            ],
            ..DoorFit::default()
        };
        let out = -Vec2::Y;
        // Facing -Y, the model's -X (a Right lever) points along -perp.
        let right_points = -out.perp();
        let made = |hinge: Vec2| match handle(&fit, Vec2::ZERO, 3.0, out, hinge).map(|b| b.look) {
            Some(Look::Model(id)) => id,
            _ => String::new(),
        };
        assert_eq!(made(right_points), "h.glb#Right");
        assert_eq!(made(-right_points), "h.glb#Left");
    }
}
