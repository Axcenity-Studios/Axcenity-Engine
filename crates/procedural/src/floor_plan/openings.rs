//! What a PlanOpening makes (world building stage 2): a frame round the
//! hole, and for a door its threshold and leaves (one, a pair or none,
//! solid with panels or glazed; hinged and swung into the room by `Open`
//! degrees, or `SwingAngle` when `IsOpen`; sliding along the inside face;
//! or one curtain rolling up), for a window its glass split into panes and
//! a ledge outside. A `Model` stretches a model file over the hole instead.
//! Doors move between shut and `IsOpen` in Play: `Generators` makes their
//! blocks again partway (`Opening::opened`) and moves the parts.
//!
//! An opening's inside is worked out from the walls: the side of its wall
//! the walls close a space on. Where both sides are closed (a wall between
//! two rooms) or neither, it's the wall's left side, seen from its `Start`
//! (with Y down). `Flip` swaps the two. Doors open into the inside;
//! ledges stand outside.

use super::*;

/// Units thick: a door leaf.
const LEAF: f32 = 0.2;
/// Units wide: the frame round a glazed leaf's glass (its stiles and top
/// rail).
const STILE: f32 = 0.45;
/// Units tall: a glazed leaf's bottom rail.
const BOTTOM_RAIL: f32 = 1.2;
/// Units wide and deep: the bars between panes of glass.
const BAR: f32 = 0.12;
const BAR_DEPTH: f32 = 0.2;
/// Units a leaf clears the floor by.
const GAP: f32 = 0.05;
/// Units a window ledge stands out from its wall, and how thick it is.
const LEDGE: f32 = 0.4;
const LEDGE_THICKNESS: f32 = 0.15;
/// Units a leaf's panels stand out from it.
const PANEL: f32 = 0.04;
/// Units up from a leaf's bottom: its handle.
const HANDLE_HEIGHT: f32 = 3.4;
/// Smallest pane of glass, in units across or up.
const SMALLEST_PANE: f32 = 0.4;
/// Units tall: a door's threshold plate.
const THRESHOLD: f32 = 0.08;
/// Units square: the box a roll-up door's curtain rolls into.
const DRUM: f32 = 0.9;
/// Units of a roll-up door's curtain left showing when it's open.
const CURTAIN_LEFT: f32 = 0.15;
/// How much of its width a sliding leaf moves when open.
const SLIDE: f32 = 0.95;

/// A ready-made door, window or opening: the editor's presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    pub kind: OpeningKind,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
    pub leaves: u8,
    pub glazed: bool,
    /// Panes across and up.
    pub panes: (u32, u32),
    pub operation: DoorOperation,
}

const fn preset(
    name: &'static str,
    kind: OpeningKind,
    (width, height, sill): (f32, f32, f32),
    leaves: u8,
    glazed: bool,
    panes: (u32, u32),
) -> Preset {
    Preset {
        name,
        kind,
        width,
        height,
        sill,
        leaves,
        glazed,
        panes,
        operation: DoorOperation::Hinged,
    }
}

/// Every preset, a kind's in the order the editor lists them; the first
/// of a kind is what its tool makes unless another is picked.
pub const PRESETS: &[Preset] = &[
    preset(
        "Panel Door",
        OpeningKind::Door,
        (4.0, 7.5, 0.0),
        1,
        false,
        (1, 1),
    ),
    preset(
        "Glazed Door",
        OpeningKind::Door,
        (4.0, 7.5, 0.0),
        1,
        true,
        (1, 3),
    ),
    preset(
        "Double Doors",
        OpeningKind::Door,
        (6.0, 7.5, 0.0),
        2,
        false,
        (1, 1),
    ),
    preset(
        "French Doors",
        OpeningKind::Door,
        (6.0, 7.5, 0.0),
        2,
        true,
        (1, 4),
    ),
    Preset {
        operation: DoorOperation::Sliding,
        ..preset(
            "Sliding Patio Door",
            OpeningKind::Door,
            (8.0, 7.5, 0.0),
            2,
            true,
            (1, 1),
        )
    },
    Preset {
        operation: DoorOperation::RollUp,
        ..preset(
            "Garage Door",
            OpeningKind::Door,
            (9.0, 7.5, 0.0),
            1,
            false,
            (1, 1),
        )
    },
    preset(
        "Doorway",
        OpeningKind::Door,
        (4.0, 7.5, 0.0),
        0,
        false,
        (1, 1),
    ),
    preset(
        "Single",
        OpeningKind::Window,
        (4.0, 4.0, 3.0),
        1,
        false,
        (1, 1),
    ),
    preset(
        "Casement",
        OpeningKind::Window,
        (4.0, 4.0, 3.0),
        1,
        false,
        (2, 1),
    ),
    preset(
        "Six Panes",
        OpeningKind::Window,
        (4.5, 4.0, 3.0),
        1,
        false,
        (3, 2),
    ),
    preset(
        "Tall",
        OpeningKind::Window,
        (3.0, 6.0, 1.5),
        1,
        false,
        (2, 3),
    ),
    preset(
        "Picture",
        OpeningKind::Window,
        (8.0, 5.0, 2.0),
        1,
        false,
        (1, 1),
    ),
    preset(
        "Opening",
        OpeningKind::Opening,
        (5.0, 7.5, 0.0),
        0,
        false,
        (1, 1),
    ),
    preset(
        "Wide Opening",
        OpeningKind::Opening,
        (8.0, 8.0, 0.0),
        0,
        false,
        (1, 1),
    ),
    preset(
        "Pass-Through",
        OpeningKind::Opening,
        (4.0, 3.0, 3.5),
        0,
        false,
        (1, 1),
    ),
];

impl Preset {
    /// `kind`'s presets, each with its place in [`PRESETS`].
    pub fn of_kind(kind: OpeningKind) -> impl Iterator<Item = (usize, &'static Preset)> {
        PRESETS
            .iter()
            .enumerate()
            .filter(move |(_, preset)| preset.kind == kind)
    }

    /// The PlanOpening properties it sets.
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let number = |n: f32| Value::Number(f64::from(n));
        vec![
            (
                "Kind",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanOpeningKind".to_owned(),
                    item: self.kind.name().to_owned(),
                }),
            ),
            ("Width", number(self.width)),
            ("Height", number(self.height)),
            ("Sill", number(self.sill)),
            ("Leaves", number(f32::from(self.leaves))),
            ("Glazed", Value::Bool(self.glazed)),
            ("PanesAcross", number(self.panes.0 as f32)),
            ("PanesUp", number(self.panes.1 as f32)),
            (
                "Operation",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanDoorOperation".to_owned(),
                    item: self.operation.name().to_owned(),
                }),
            ),
        ]
    }

    /// Whether `opening` is built the way this preset builds one.
    pub fn matches(&self, opening: &Opening) -> bool {
        let close = |a: f32, b: f32| (a - b).abs() < 0.001;
        opening.kind == self.kind
            && close(opening.width, self.width)
            && close(opening.height, self.height)
            && close(opening.sill, self.sill)
            && (self.kind != OpeningKind::Door
                || (opening.leaves == self.leaves
                    && opening.glazed == self.glazed
                    && opening.operation == self.operation))
            && ((!self.glazed && self.kind != OpeningKind::Window) || opening.panes == self.panes)
    }
}

/// How open `opening` lets sound through, from 0 (shut) to 1 (wide open),
/// for the sound portals (`sim::portals`; the building acoustics thread
/// wrote it 2026-12-23, this crate owns it): a plain opening or a doorway
/// without leaves is open, a window is shut (no window opens yet), a hinged
/// door by how far its leaves stand from the frame (the sine of their
/// angle: a quarter turn is wide open), and a sliding or roll-up door by
/// how far through opening it is.
pub fn aperture(opening: &Opening) -> f32 {
    match opening.kind {
        OpeningKind::Opening => 1.0,
        OpeningKind::Window => 0.0,
        OpeningKind::Door if opening.leaves == 0 => 1.0,
        OpeningKind::Door => {
            let opened = opening.opened.clamp(0.0, 1.0);
            match opening.operation {
                DoorOperation::Hinged => {
                    let angle = opening.open + (opening.swing - opening.open) * opened;
                    angle.min(std::f32::consts::FRAC_PI_2).sin().clamp(0.0, 1.0)
                }
                DoorOperation::Sliding | DoorOperation::RollUp => opened,
            }
        }
    }
}

/// Which side of its wall `opening` opens into: 1 for the wall's left
/// (the way its direction's `perp` points), -1 for its right.
pub fn inside_side(plan: &Plan, layout: &Layout, opening: &Opening) -> f32 {
    let flip = if opening.flip { -1.0 } else { 1.0 };
    let (Some(index), Some(hole)) = (
        opening.wall.and_then(|id| plan.wall_index(id)),
        plan.hole(opening),
    ) else {
        return flip;
    };
    let wall = &plan.walls[index];
    let d = wall.direction();
    let middle = wall.start + d * (hole.from + hole.to) / 2.0;
    let reach = d.perp() * (wall.thickness / 2.0 + 0.25);
    let spaces = layout.spaces(plan);
    let closed = |point: Vec2| spaces.iter().any(|space| inside(space, point));
    let side = match (closed(middle + reach), closed(middle - reach)) {
        (false, true) => -1.0,
        _ => 1.0,
    };
    side * flip
}

/// Glass from `x.0` to `x.1` and `y.0` to `y.1` split into `panes` (as
/// many as fit), centred `z` across: each pane and the bars between them.
fn glazing(
    frame: &Frame,
    (x, y): ((f32, f32), (f32, f32)),
    z: f32,
    panes: (u32, u32),
    (glass, bars): (&Look, &Look),
    out: &mut Vec<Block>,
) {
    let fit = |span: (f32, f32), wanted: u32| {
        let most = ((span.1 - span.0) / (SMALLEST_PANE + BAR)).floor().max(1.0) as u32;
        let count = wanted.clamp(1, most.min(12));
        // Each pane's span, with a bar between neighbours.
        let step = (span.1 - span.0) / count as f32;
        (0..count)
            .map(|i| {
                let from = span.0 + step * i as f32 + if i > 0 { BAR / 2.0 } else { 0.0 };
                let to =
                    span.0 + step * (i + 1) as f32 - if i + 1 < count { BAR / 2.0 } else { 0.0 };
                (from, to)
            })
            .collect::<Vec<_>>()
    };
    let columns = fit(x, panes.0);
    let rows = fit(y, panes.1);
    let thin = (z - GLASS / 2.0, z + GLASS / 2.0);
    let deep = (z - BAR_DEPTH / 2.0, z + BAR_DEPTH / 2.0);
    for (i, column) in columns.iter().enumerate() {
        for (j, row) in rows.iter().enumerate() {
            out.extend(frame.block("Glass", *column, *row, thin, glass));
            // The bar above this pane, as wide as it.
            if let Some(next) = rows.get(j + 1) {
                out.extend(frame.block("Bar", *column, (row.1, next.0), deep, bars));
            }
        }
        // The bar right of this column, all the way up.
        if let Some(next) = columns.get(i + 1) {
            out.extend(frame.block("Bar", (column.1, next.0), y, deep, bars));
        }
    }
}

/// What `opening` makes, on the plan: nothing if its wall isn't in the
/// plan or it's a plain Opening without a model.
pub fn opening_blocks(plan: &Plan, layout: &Layout, opening: &Opening) -> Vec<Block> {
    let Some(hole) = plan.hole(opening) else {
        return Vec::new();
    };
    let Some(index) = opening.wall.and_then(|id| plan.wall_index(id)) else {
        return Vec::new();
    };
    let wall = &plan.walls[index];
    let d = wall.direction();
    let side = inside_side(plan, layout, opening);
    // Towards the inside.
    let n = d.perp() * side;
    let thickness = wall.thickness;
    let depth = thickness / 2.0 + FRAME_PROUD;
    if let Some(model) = &opening.model {
        // Stretched over the hole with its front (-Z) facing out.
        let along = (hole.from + hole.to) / 2.0;
        let middle = wall.start + d * along;
        return vec![Block {
            name: "Model",
            center: Vec3::new(middle.x, (hole.sill + hole.top) / 2.0, middle.y),
            rotation: turn(d * side),
            size: Vec3::new(hole.to - hole.from, hole.top - hole.sill, depth * 2.0),
            look: Look::Model(model.clone()),
        }];
    }
    if opening.kind == OpeningKind::Opening {
        return Vec::new();
    }
    let on_wall = Frame {
        origin: wall.start,
        x: d,
        z: n,
    };
    let trim = part(Material::Wood, plan.settings.trim_color, 0.0);
    let glass = part(Material::Glass, Color3::new(0.62, 0.76, 0.86), 0.6);
    let (from, to) = (hole.from, hole.to);
    let frame = FRAME.min((to - from) / 4.0);
    let head = (hole.top - frame).max(hole.sill);
    let across = (-depth, depth);
    let mut out = Vec::new();
    out.extend(on_wall.block(
        "Frame",
        (from, from + frame),
        (hole.sill, head),
        across,
        &trim,
    ));
    out.extend(on_wall.block("Frame", (to - frame, to), (hole.sill, head), across, &trim));
    out.extend(on_wall.block("Frame", (from, to), (head, hole.top), across, &trim));
    let inner = (from + frame, to - frame);
    match opening.kind {
        OpeningKind::Window => {
            let bottom = (hole.sill + frame).min(head);
            out.extend(on_wall.block("Frame", (from, to), (hole.sill, bottom), across, &trim));
            glazing(
                &on_wall,
                (inner, (bottom, head)),
                0.0,
                opening.panes,
                (&glass, &trim),
                &mut out,
            );
            // A ledge outside, under it, unless it starts at the floor.
            if hole.sill > LEDGE_THICKNESS * 2.0 {
                out.extend(on_wall.block(
                    "Ledge",
                    (from - frame / 2.0, to + frame / 2.0),
                    (hole.sill - LEDGE_THICKNESS, hole.sill),
                    (-thickness / 2.0 - LEDGE, -thickness / 2.0),
                    &trim,
                ));
            }
        }
        OpeningKind::Door => {
            let look = part(Material::Wood, opening.leaf_color, 0.0);
            let bottom = hole.sill + GAP.min((head - hole.sill) / 4.0);
            let leaves = opening.leaves.min(2);
            if leaves > 0 || opening.operation == DoorOperation::RollUp {
                // A sill plate across the doorway, under the leaves.
                out.extend(on_wall.block(
                    "Threshold",
                    (from, to),
                    (hole.sill, hole.sill + THRESHOLD),
                    (-thickness / 2.0, thickness / 2.0),
                    &trim,
                ));
            }
            let t = opening.opened.clamp(0.0, 1.0);
            match opening.operation {
                DoorOperation::RollUp => {
                    // One curtain in the doorway's inside half, rising,
                    // and the box it rolls into over the head inside.
                    let metal = part(Material::Metal, opening.leaf_color, 0.0);
                    let lowest = bottom + (head - bottom - CURTAIN_LEFT) * t;
                    out.extend(on_wall.block(
                        "Leaf",
                        inner,
                        (lowest, head),
                        (thickness / 2.0 - LEAF, thickness / 2.0),
                        &metal,
                    ));
                    let face = thickness / 2.0 + FRAME_PROUD;
                    out.extend(on_wall.block(
                        "Drum",
                        (from, to),
                        (head, head + DRUM),
                        (face, face + DRUM),
                        &metal,
                    ));
                }
                _ if leaves == 0 => {}
                operation => {
                    let sliding = operation == DoorOperation::Sliding;
                    let leaf = Leaf {
                        width: (inner.1 - inner.0) / f32::from(leaves),
                        bottom,
                        top: head,
                        open: if sliding {
                            0.0
                        } else {
                            opening.open + (opening.swing - opening.open) * t
                        },
                        look,
                        glazed: opening.glazed,
                        panes: opening.panes,
                    };
                    // Seen from outside (looking in), its left is this way.
                    let left = d * side;
                    let left_end = if side > 0.0 { inner.1 } else { inner.0 };
                    let right_end = if side > 0.0 { inner.0 } else { inner.1 };
                    // A sliding leaf hangs in front of the inside face, on
                    // a track a pair's second leaf is in front of.
                    let track = |i: f32| {
                        thickness / 2.0
                            + if sliding {
                                FRAME_PROUD + GAP + LEAF + (LEAF + GAP) * i
                            } else {
                                0.0
                            }
                    };
                    let mut hang = |along: f32, towards: Vec2, track: f32, slide: f32| {
                        let hinge = wall.start + d * along + n * track - towards * slide;
                        leaf.make(hinge, towards, n, (&glass, &trim), &mut out);
                    };
                    let width = leaf.width;
                    match (sliding, leaves) {
                        // A pair: the left leaf stays, the right one slides
                        // over it.
                        (true, 2) => {
                            hang(left_end, -left, track(0.0), 0.0);
                            hang(right_end, left, track(1.0), -width * SLIDE * t);
                        }
                        // One leaf slides away past its hinge side.
                        (true, _) => {
                            let (end, towards) = if opening.hinge_right {
                                (right_end, left)
                            } else {
                                (left_end, -left)
                            };
                            hang(end, towards, track(0.0), width * SLIDE * t);
                        }
                        (false, _) => {
                            if leaves == 2 || !opening.hinge_right {
                                hang(left_end, -left, track(0.0), 0.0);
                            }
                            if leaves == 2 || opening.hinge_right {
                                hang(right_end, left, track(0.0), 0.0);
                            }
                        }
                    }
                }
            }
        }
        OpeningKind::Opening => {}
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// A door leaf, before it's hung.
struct Leaf {
    width: f32,
    bottom: f32,
    top: f32,
    /// Radians it stands open.
    open: f32,
    look: Look,
    glazed: bool,
    panes: (u32, u32),
}

impl Leaf {
    /// The leaf hung at `hinge` (on the inside face of its wall), reaching
    /// `towards` when shut and swung round into the inside, `n`.
    fn make(
        &self,
        hinge: Vec2,
        towards: Vec2,
        n: Vec2,
        (glass, bars): (&Look, &Look),
        out: &mut Vec<Block>,
    ) {
        let (sin, cos) = self.open.sin_cos();
        let frame = Frame {
            origin: hinge,
            x: towards * cos + n * sin,
            z: n * cos - towards * sin,
        };
        let (w, bottom, top) = (self.width, self.bottom, self.top);
        let body = (-LEAF, 0.0);
        let middle = -LEAF / 2.0;
        let handle = Look::Part {
            wedge: false,
            material: Material::Metal,
            color: Color3::new(0.25, 0.25, 0.27),
            transparency: 0.0,
            place: None,
            variant: None,
        };
        let glazed = self.glazed
            && w > STILE * 2.0 + SMALLEST_PANE
            && top - bottom > STILE + BOTTOM_RAIL + SMALLEST_PANE;
        if glazed {
            let (left, right) = ((0.0, STILE), (w - STILE, w));
            let low = bottom + BOTTOM_RAIL;
            let high = top - STILE;
            out.extend(frame.block("Leaf", left, (bottom, top), body, &self.look));
            out.extend(frame.block("Leaf", right, (bottom, top), body, &self.look));
            out.extend(frame.block("Leaf", (STILE, w - STILE), (bottom, low), body, &self.look));
            out.extend(frame.block("Leaf", (STILE, w - STILE), (high, top), body, &self.look));
            glazing(
                &frame,
                ((STILE, w - STILE), (low, high)),
                middle,
                self.panes,
                (glass, bars),
                out,
            );
        } else {
            out.extend(frame.block("Leaf", (0.0, w), (bottom, top), body, &self.look));
            // Two raised panels on each face, an upper and a lower.
            let inset = (w / 6.0).min(0.5);
            let split = bottom + (top - bottom) * 0.45;
            if w > inset * 3.0 && top - bottom > 3.0 {
                for (low, high) in [
                    (bottom + inset, split - inset / 2.0),
                    (split + inset / 2.0, top - inset),
                ] {
                    for face in [(0.0, PANEL), (-LEAF - PANEL, -LEAF)] {
                        out.extend(frame.block(
                            "Panel",
                            (inset, w - inset),
                            (low, high),
                            face,
                            &self.look,
                        ));
                    }
                }
            }
        }
        // A lever handle through the leaf near its free edge.
        let at = bottom + HANDLE_HEIGHT.min((top - bottom) / 2.0);
        if w > 1.0 {
            out.extend(frame.block(
                "Handle",
                (w - 0.75, w - 0.25),
                (at - 0.06, at + 0.06),
                (-LEAF - 0.2, 0.2),
                &handle,
            ));
        }
    }
}
