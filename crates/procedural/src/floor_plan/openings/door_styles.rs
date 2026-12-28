//! Door leaf styles (the building list's door and window styles, group 6;
//! Paul's 2026-12-25 list): how a door's leaf is made when it isn't a
//! glass one (`DoorStyle`).
//!
//! Each is drawn the way a joiner makes it, from photos of real doors:
//! stiles up its sides and rails across (their grain across too), sized
//! as an 80 in leaf's are and scaled to the leaf, with panels, glass or
//! boards between. A raised panel is one solid: a tongue in the frame's
//! grooves, bevelled up to a flat field on both faces, its bevels meeting
//! in mitres at the corners. A Craftsman leaf has three lights over a
//! dentil shelf and two tall flat panels; a Plank leaf is boards, their
//! edges chamfered into V-grooves outside, held by ledges and braces
//! inside; a Dutch leaf is split across over its handle, glass in its top
//! half and a shelf on its bottom one, the two halves latched together.
//!
//! As every leaf is, its `Leaf` pieces come first and its `Panel`s after
//! (breakable doors take a `Leaf` after a leaf's other parts as the next
//! leaf's), and a swept piece is made in the leaf's own frame and turned
//! with it, so the door rig swings it like the leaf's boxes.

use std::sync::Arc;

use axcenity_mesh_edit::profile::{self, Body, Edge, Extrusion};

use super::*;
use crate::building::{Swept, TILE_SIZE};

/// How a door's leaves are made (`DoorStyle`), unless they're glazed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DoorStyle {
    /// Flat panels set into a plain frame: two up, side by side on a wide
    /// leaf (a door's look before styles).
    #[default]
    Shaker,
    /// One flush slab.
    Slab,
    /// Two raised panels, one over the other.
    TwoPanel,
    /// Four raised panels: two tall over two short.
    FourPanel,
    /// The colonial six: two short at the top, two tall, two at the foot.
    SixPanel,
    /// Three lights over a dentil shelf, two tall flat panels under it.
    Craftsman,
    /// Boards side by side, ledged and braced inside.
    Plank,
    /// Split across: glass in its top half, a shelf on its bottom one.
    Dutch,
}

impl DoorStyle {
    pub const ALL: [DoorStyle; 8] = [
        DoorStyle::Shaker,
        DoorStyle::Slab,
        DoorStyle::TwoPanel,
        DoorStyle::FourPanel,
        DoorStyle::SixPanel,
        DoorStyle::Craftsman,
        DoorStyle::Plank,
        DoorStyle::Dutch,
    ];

    /// Its `PlanDoorStyle` item.
    pub fn name(self) -> &'static str {
        match self {
            DoorStyle::Shaker => "Shaker",
            DoorStyle::Slab => "Slab",
            DoorStyle::TwoPanel => "TwoPanel",
            DoorStyle::FourPanel => "FourPanel",
            DoorStyle::SixPanel => "SixPanel",
            DoorStyle::Craftsman => "Craftsman",
            DoorStyle::Plank => "Plank",
            DoorStyle::Dutch => "Dutch",
        }
    }

    /// What the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            DoorStyle::Shaker => "Shaker",
            DoorStyle::Slab => "Flush",
            DoorStyle::TwoPanel => "Two panel",
            DoorStyle::FourPanel => "Four panel",
            DoorStyle::SixPanel => "Six panel",
            DoorStyle::Craftsman => "Craftsman",
            DoorStyle::Plank => "Plank",
            DoorStyle::Dutch => "Dutch",
        }
    }

    /// One line on what it looks like, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            DoorStyle::Shaker => "Flat panels set into a plain square frame.",
            DoorStyle::Slab => "One smooth, flat slab, as most modern inside doors are.",
            DoorStyle::TwoPanel => "Two raised panels with bevelled edges, one over the other.",
            DoorStyle::FourPanel => "Four raised panels: two tall ones over two short ones.",
            DoorStyle::SixPanel => {
                "The classic colonial door: six raised panels, the top two short."
            }
            DoorStyle::Craftsman => {
                "Three panes of glass over a shelf on little blocks, and two tall flat panels."
            }
            DoorStyle::Plank => {
                "Boards side by side with V-grooves between, held by ledges and braces inside."
            }
            DoorStyle::Dutch => {
                "Split across over its handle: glass in the top half, a shelf on the bottom one."
            }
        }
    }

    pub fn of(value: Option<&Value>) -> DoorStyle {
        match value {
            Some(Value::EnumItem(item)) => DoorStyle::ALL
                .into_iter()
                .find(|style| style.name() == item.item)
                .unwrap_or_default(),
            _ => DoorStyle::default(),
        }
    }
}

/// Units an inch of an 80 in leaf is, for a leaf `tall` units tall: a
/// shorter or taller leaf's rails scale with it.
fn inch(tall: f32) -> f32 {
    tall / 80.0
}

/// Units a raised panel's field (its flat middle) is below its stiles'
/// faces.
const FIELD_DOWN: f32 = 0.02;
/// Units a raised panel's bevel reaches in from its frame's edge.
const BEVEL: f32 = 0.11;
/// Units a raised panel's field stands square over its bevel: the small
/// step that catches a line of light round it.
const FIELD_STEP: f32 = 0.014;
/// Units thick a raised panel's tongue is, in its frame's grooves.
const TONGUE: f32 = 0.04;
/// Units a panel runs into its frame's grooves, out of sight.
const GROOVE: f32 = 0.02;
/// Units wide a plank leaf's boards are at most: about 5.5 in.
const BOARD: f32 = 0.42;
/// Units the V-groove between two boards is chamfered on each.
const BOARD_CHAMFER: f32 = 0.014;
/// Units thick a plank leaf's boards are; its ledges and braces make up
/// the rest of the leaf inside.
const BOARDS: f32 = 0.1;
/// Units a plank leaf's ledges and braces are wide.
const LEDGE_WIDE: f32 = 0.42;
/// Units a plank leaf's ledges stop short of its hinge edge and its
/// latch edge.
const LEDGE_IN: (f32, f32) = (0.06, 0.14);
/// Units a Dutch leaf's halves are apart inside, where they meet.
const DUTCH_GAP: f32 = 0.015;
/// Units a Dutch leaf's shelf reaches out of its bottom half, and is
/// thick.
const SHELF: (f32, f32) = (0.18, 0.07);
/// Units wide a Craftsman leaf must be for two panels and three lights.
const CRAFTSMAN_TWO: f32 = 2.0;
/// Units a Dutch leaf is split over its handle.
const SPLIT_OVER_HANDLE: f32 = 0.45;

/// What fills a run of a leaf between two rails.
#[derive(Clone, Copy)]
enum Fill {
    /// Flat panels, this many across.
    Flat(usize),
    /// Raised panels, this many across.
    Raised(usize),
    /// Glass, in this many panes across and up.
    Glass(u32, u32),
}

/// A leaf's frame: rails `rails` inches tall from its foot up (one more
/// than `runs`), and between each two a run `runs` (its share of what the
/// rails leave, and what fills it).
struct Framing {
    rails: Vec<f32>,
    runs: Vec<(f32, Fill)>,
}

impl DoorStyle {
    /// Its frame and panels, for a leaf `w` units wide (two columns on a
    /// wide leaf) whose own panes are `panes`; None for a style that isn't
    /// framed from rails and runs.
    fn framing(self, w: f32, panes: (u32, u32)) -> Option<Framing> {
        let across = if w > TWO_COLUMNS { 2 } else { 1 };
        let framing = |rails: &[f32], runs: &[(f32, Fill)]| {
            Some(Framing {
                rails: rails.to_vec(),
                runs: runs.to_vec(),
            })
        };
        match self {
            DoorStyle::Slab | DoorStyle::Shaker | DoorStyle::Plank | DoorStyle::Dutch => None,
            DoorStyle::TwoPanel => framing(
                &[9.0, 7.5, 4.5],
                &[(24.0, Fill::Raised(1)), (34.0, Fill::Raised(1))],
            ),
            DoorStyle::FourPanel => framing(
                &[9.0, 7.5, 4.5],
                &[(22.0, Fill::Raised(across)), (37.0, Fill::Raised(across))],
            ),
            DoorStyle::SixPanel => framing(
                &[9.0, 7.5, 4.5, 4.5],
                &[
                    (18.0, Fill::Raised(across)),
                    (26.0, Fill::Raised(across)),
                    (13.5, Fill::Raised(across)),
                ],
            ),
            DoorStyle::Craftsman => {
                // Three lights across (two on a narrow leaf), unless its
                // own panes say otherwise, over two tall panels (one on a
                // narrow leaf).
                let wide = w > CRAFTSMAN_TWO;
                let lights = match (panes, wide) {
                    ((1, 1), true) => (3, 1),
                    ((1, 1), false) => (2, 1),
                    (panes, _) => panes,
                };
                framing(
                    &[10.0, 5.0, 4.5],
                    &[
                        (39.0, Fill::Flat(if wide { 2 } else { 1 })),
                        (21.0, Fill::Glass(lights.0, lights.1)),
                    ],
                )
            }
        }
    }
}

impl Leaf {
    /// The leaf made in its style (not glazed): true if it was, false if
    /// it's too small for one and wants a slab.
    pub(super) fn styled(&self, frame: &Frame, glass: &Look, out: &mut Vec<Block>) -> bool {
        let (w, tall) = (self.width, self.top - self.bottom);
        // A door's glazing bars are part of it, in its colour on both
        // faces.
        let bars = &self.look;
        if w <= RAIL * 2.0 + SMALLEST_PANE || tall <= 3.0 {
            return false;
        }
        match self.style {
            DoorStyle::Slab => false,
            DoorStyle::Shaker => {
                self.panelled(frame, out);
                true
            }
            DoorStyle::Plank => {
                self.planked(frame, out);
                true
            }
            DoorStyle::Dutch => {
                self.dutch(frame, (glass, bars), out);
                true
            }
            style => match style.framing(w, self.panes) {
                Some(framing) => {
                    let mut panels = Vec::new();
                    self.framed(
                        frame,
                        (self.bottom, self.top),
                        &framing,
                        (glass, bars),
                        out,
                        &mut panels,
                    );
                    if style == DoorStyle::Craftsman {
                        self.dentil_shelf(frame, &framing, out);
                    }
                    out.append(&mut panels);
                    true
                }
                None => false,
            },
        }
    }

    /// Rail heights `framing` makes between `y` (foot to top), each run's
    /// span up.
    fn runs(&self, y: (f32, f32), framing: &Framing) -> Vec<(f32, f32)> {
        let tall = y.1 - y.0;
        let rails: Vec<f32> = framing
            .rails
            .iter()
            .map(|r| r * inch(self.top - self.bottom))
            .collect();
        let free = (tall - rails.iter().sum::<f32>()).max(0.0);
        let shares: f32 = framing.runs.iter().map(|(share, _)| share).sum();
        let mut at = y.0 + rails[0];
        let mut spans = Vec::new();
        for (i, (share, _)) in framing.runs.iter().enumerate() {
            let run = free * share / shares;
            spans.push((at, at + run));
            at += run + rails.get(i + 1).copied().unwrap_or(0.0);
        }
        spans
    }

    /// A framed leaf (or half of one) from `y.0` to `y.1`: stiles up its
    /// sides, `framing`'s rails across and between its rails what fills
    /// each run, with stiles between columns. Its `Leaf` pieces go to
    /// `out`, its panels to `panels` (to follow every Leaf piece).
    fn framed(
        &self,
        frame: &Frame,
        y: (f32, f32),
        framing: &Framing,
        (glass, bars): (&Look, &Look),
        out: &mut Vec<Block>,
        panels: &mut Vec<Block>,
    ) {
        let w = self.width;
        let body = (-LEAF, 0.0);
        let rails = across_grain(&self.look);
        out.extend(frame.block("Leaf", (0.0, RAIL), y, body, &self.look));
        out.extend(frame.block("Leaf", (w - RAIL, w), y, body, &self.look));
        let spans = self.runs(y, framing);
        // Rails: under the first run, between runs and over the last.
        let mut from = y.0;
        for span in &spans {
            out.extend(frame.block("Leaf", (RAIL, w - RAIL), (from, span.0), body, &rails));
            from = span.1;
        }
        out.extend(frame.block("Leaf", (RAIL, w - RAIL), (from, y.1), body, &rails));
        let mut shared = Vec::new();
        for (span, &(_, fill)) in spans.iter().zip(&framing.runs) {
            let across = match fill {
                Fill::Flat(n) | Fill::Raised(n) => n.max(1),
                Fill::Glass(..) => 1,
            };
            let columns = columns((RAIL, w - RAIL), across, RAIL);
            for pair in columns.windows(2) {
                out.extend(frame.block("Leaf", (pair[0].1, pair[1].0), *span, body, &self.look));
            }
            for &column in &columns {
                match fill {
                    Fill::Flat(_) => {
                        let panel = (
                            -(LEAF + PANEL_THICKNESS) / 2.0,
                            -(LEAF - PANEL_THICKNESS) / 2.0,
                        );
                        panels.extend(frame.block("Panel", column, *span, panel, &self.look));
                    }
                    Fill::Raised(_) => {
                        panels.extend(raised_panel(frame, column, *span, &self.look, &mut shared));
                    }
                    Fill::Glass(across, up) => {
                        glazing(
                            frame,
                            (column, *span),
                            -LEAF / 2.0,
                            (across, up),
                            (glass, bars),
                            panels,
                        );
                    }
                }
            }
        }
    }

    /// A Craftsman leaf's shelf outside under its lights, on a row of
    /// little blocks (dentils), across its glass.
    fn dentil_shelf(&self, frame: &Frame, framing: &Framing, out: &mut Vec<Block>) {
        let spans = self.runs((self.bottom, self.top), framing);
        let Some(&glass) = spans.last() else {
            return;
        };
        let inch = inch(self.top - self.bottom);
        let face = -LEAF;
        let x = (RAIL - 0.5 * inch, self.width - RAIL + 0.5 * inch);
        let shelf = (glass.0 - 0.9 * inch, glass.0);
        out.extend(frame.block(
            "Leaf",
            x,
            shelf,
            (face - 1.3 * inch, face),
            &across_grain(&self.look),
        ));
        // The dentils: 1 in blocks about 2.5 in apart, under the shelf,
        // one at each end.
        let (size, gap) = (1.0 * inch, 1.5 * inch);
        let span = x.1 - x.0 - 1.0 * inch;
        let count = ((span + gap) / (size + gap)).floor().max(2.0) as usize;
        let step = (span - size) / (count - 1) as f32;
        let mut body = Body::default();
        for i in 0..count {
            let from = x.0 + 0.5 * inch + step * i as f32;
            if let Some(block) = solid_box(
                (from, from + size),
                (shelf.0 - 0.8 * inch, shelf.0),
                (face - 0.8 * inch, face),
            ) {
                body = joined([body, block]);
            }
        }
        out.extend(leaf_solid(frame, "Leaf", body, &self.look));
    }

    /// A plank leaf: boards up it, chamfered into V-grooves outside, and
    /// inside three ledges across (the middle one at the handle) with a
    /// brace rising from the hinge side between each two.
    fn planked(&self, frame: &Frame, out: &mut Vec<Block>) {
        let (w, bottom, top) = (self.width, self.bottom, self.top);
        let count = (w / BOARD).ceil().max(2.0);
        let board = w / count;
        let mut boards = Body::default();
        for i in 0..count as usize {
            let x = board * i as f32;
            let outline = rectangle((x, x + board), (bottom, top));
            if let Some(b) = extruded(
                &outline,
                -LEAF + BOARDS,
                -1.0,
                BOARDS,
                0.0,
                Edge::Chamfer(f64::from(BOARD_CHAMFER)),
            ) {
                boards = joined([boards, b]);
            }
        }
        out.extend(leaf_solid(frame, "Leaf", boards, &self.look));
        let inside = (-LEAF + BOARDS, 0.0);
        // The ledges stop short of the edges, further on the latch side
        // so they clear its jamb as the leaf swings shut.
        let along = (LEDGE_IN.0, w - LEDGE_IN.1);
        let handle = self.handle_height();
        let ledges = [
            (bottom + 0.35, bottom + 0.35 + LEDGE_WIDE),
            (handle - LEDGE_WIDE / 2.0, handle + LEDGE_WIDE / 2.0),
            (top - 0.35 - LEDGE_WIDE, top - 0.35),
        ];
        for ledge in ledges {
            out.extend(frame.block("Leaf", along, ledge, inside, &across_grain(&self.look)));
        }
        // Each brace's ends cut level against the ledges, its foot on the
        // hinge side: a brace takes the leaf's weight down to its hinges.
        for pair in ledges.windows(2) {
            let (low, high) = (pair[0].1, pair[1].0);
            let rise = high - low;
            let run = along.1 - along.0;
            let wide = LEDGE_WIDE * (rise.hypot(run - LEDGE_WIDE)) / rise;
            let wide = wide.min(run / 2.0);
            let outline = vec![
                DVec2::new(f64::from(along.0), f64::from(low)),
                DVec2::new(f64::from(along.0 + wide), f64::from(low)),
                DVec2::new(f64::from(along.1), f64::from(high)),
                DVec2::new(f64::from(along.1 - wide), f64::from(high)),
            ];
            out.extend(
                extruded(
                    &outline,
                    inside.0,
                    1.0,
                    inside.1 - inside.0,
                    0.0,
                    Edge::Sharp,
                )
                .and_then(|brace| leaf_solid(frame, "Leaf", brace, &self.look)),
            );
        }
    }

    /// A Dutch leaf: its two halves split over the handle (apart a little
    /// inside, the shelf over their joint outside), flat panels in the
    /// bottom one and glass in the top one.
    fn dutch(&self, frame: &Frame, (glass, bars): (&Look, &Look), out: &mut Vec<Block>) {
        let (w, bottom, top) = (self.width, self.bottom, self.top);
        let split = (self.handle_height() + SPLIT_OVER_HANDLE).min(top - 1.2);
        let across = if w > TWO_COLUMNS { 2 } else { 1 };
        let lower = Framing {
            rails: vec![9.0, 5.0],
            runs: vec![(1.0, Fill::Flat(across))],
        };
        // Three lights across and two up (two across on a narrow leaf),
        // unless its own panes say otherwise.
        let lights = match self.panes {
            (1, 1) if w > CRAFTSMAN_TWO => (3, 2),
            (1, 1) => (2, 2),
            panes => panes,
        };
        let upper = Framing {
            rails: vec![4.0, 4.5],
            runs: vec![(1.0, Fill::Glass(lights.0, lights.1))],
        };
        let mut panels = Vec::new();
        self.framed(
            frame,
            (bottom, split),
            &lower,
            (glass, bars),
            out,
            &mut panels,
        );
        self.framed(
            frame,
            (split + DUTCH_GAP, top),
            &upper,
            (glass, bars),
            out,
            &mut panels,
        );
        // The shelf on the bottom half, its top a little over the joint.
        out.extend(frame.block(
            "Leaf",
            (0.12, w - 0.06),
            (split - SHELF.1 + DUTCH_GAP + 0.02, split + DUTCH_GAP + 0.02),
            (-LEAF - SHELF.0, -LEAF),
            &across_grain(&self.look),
        ));
        out.append(&mut panels);
    }
}

impl Leaf {
    /// The built-in deadbolt at `at` (along the leaf, up): a round rose on
    /// each face, its key cylinder outside and its thumb turn inside.
    pub(super) fn deadbolt(
        &self,
        frame: &Frame,
        at: (f32, f32),
        metal: &Look,
        out: &mut Vec<Block>,
    ) {
        let rose = circle(at, ROSE);
        let cylinder = circle(at, KEY_CYLINDER);
        let round = Edge::Fillet(f64::from(ROSE_THICK) / 3.0);
        for (face, towards) in [(-LEAF, -1.0), (0.0, 1.0)] {
            let Some(plate) = extruded(&rose, face, towards, ROSE_THICK, 0.0, round) else {
                continue;
            };
            let on = face + towards as f32 * ROSE_THICK;
            let knob = if towards < 0.0 {
                extruded(&cylinder, on, towards, KEY_PROUD, 0.0, round)
            } else {
                // The thumb turn: a flat tab standing up.
                extruded(
                    &rectangle(
                        (at.0 - TURN.0 / 2.0, at.0 + TURN.0 / 2.0),
                        (at.1 - TURN.1 / 2.0, at.1 + TURN.1 / 2.0),
                    ),
                    on,
                    towards,
                    TURN.2,
                    0.0,
                    Edge::Fillet(f64::from(TURN.0) / 4.0),
                )
            };
            let body = joined([plate].into_iter().chain(knob));
            out.extend(leaf_solid(frame, "Deadbolt", body, metal));
        }
    }
}

/// Units round a built-in deadbolt's rose is: 2 1/4 in across.
const ROSE: f32 = 0.0815;
/// Units thick its rose is.
const ROSE_THICK: f32 = 0.025;
/// Units round its key cylinder is, and how far it stands out of the rose.
const KEY_CYLINDER: f32 = 0.045;
const KEY_PROUD: f32 = 0.03;
/// Units its thumb turn is wide, tall and deep.
const TURN: (f32, f32, f32) = (0.04, 0.13, 0.06);

/// A circle `r` round `middle` on the leaf, anticlockwise.
fn circle(middle: (f32, f32), r: f32) -> Vec<DVec2> {
    (0..32)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / 32.0;
            DVec2::new(
                f64::from(middle.0) + f64::from(r) * t.cos(),
                f64::from(middle.1) + f64::from(r) * t.sin(),
            )
        })
        .collect()
}

/// `span` split into `count` columns `between` apart.
fn columns(span: (f32, f32), count: usize, between: f32) -> Vec<(f32, f32)> {
    let count = count.max(1);
    let each = (span.1 - span.0 - between * (count - 1) as f32) / count as f32;
    (0..count)
        .map(|i| {
            let from = span.0 + (each + between) * i as f32;
            (from, from + each)
        })
        .collect()
}

/// A raised panel filling `x` by `y` of the leaf: a tongue in the grooves
/// round it, bevelled up to a flat field on both faces. Panels the same
/// size share one solid (`shared`), so they share one model.
fn raised_panel(
    frame: &Frame,
    x: (f32, f32),
    y: (f32, f32),
    look: &Look,
    shared: &mut Vec<((i32, i32), Block)>,
) -> Option<Block> {
    let key = (
        ((x.1 - x.0) * 1000.0).round() as i32,
        ((y.1 - y.0) * 1000.0).round() as i32,
    );
    let mut block = match shared.iter().find(|(k, _)| *k == key) {
        // The same solid: lib.rs makes one model for both.
        Some((_, first)) => first.clone(),
        None => {
            let block = leaf_solid(frame, "Panel", raised_body(x, y)?, look)?;
            shared.push((key, block.clone()));
            block
        }
    };
    // Its middle: across the leaf at its middle, up and along at the
    // panel's.
    let middle = frame.origin + frame.x * (x.0 + x.1) / 2.0 + frame.z * (-LEAF / 2.0);
    block.center = Vec3::new(middle.x, (y.0 + y.1) / 2.0, middle.y);
    Some(block)
}

/// A raised panel's solid in the leaf's frame: its tongue (as thick as a
/// flat panel) round it into the grooves, and on each face a bevel rising
/// to the field.
fn raised_body(x: (f32, f32), y: (f32, f32)) -> Option<Body> {
    let middle = -LEAF / 2.0;
    let outline = rectangle((x.0 - GROOVE, x.1 + GROOVE), (y.0 - GROOVE, y.1 + GROOVE));
    let tongue = TONGUE / 2.0;
    let rise = LEAF / 2.0 - FIELD_DOWN - FIELD_STEP - tongue;
    let run = GROOVE + BEVEL;
    let field = rectangle(
        (x.0 - GROOVE + run, x.1 + GROOVE - run),
        (y.0 - GROOVE + run, y.1 + GROOVE - run),
    );
    if rise <= 0.0 || x.1 - x.0 <= BEVEL * 2.0 || y.1 - y.0 <= BEVEL * 2.0 {
        return None;
    }
    let taper = f64::from(run / rise).atan().to_degrees();
    let slab = extruded(
        &outline,
        middle - tongue,
        1.0,
        tongue * 2.0,
        0.0,
        Edge::Sharp,
    )?;
    let mut parts = vec![slab];
    // On each face its bevel, then its field square over that.
    for (from, towards) in [(middle - tongue, -1.0), (middle + tongue, 1.0)] {
        parts.push(extruded(&outline, from, towards, rise, taper, Edge::Sharp)?);
        let top = from + towards as f32 * rise;
        parts.push(extruded(
            &field,
            top,
            towards,
            FIELD_STEP,
            0.0,
            Edge::Sharp,
        )?);
    }
    Some(joined(parts))
}

/// `x` by `y` on the leaf, anticlockwise.
fn rectangle(x: (f32, f32), y: (f32, f32)) -> Vec<DVec2> {
    let (x0, x1, y0, y1) = (
        f64::from(x.0),
        f64::from(x.1),
        f64::from(y.0),
        f64::from(y.1),
    );
    vec![
        DVec2::new(x0, y0),
        DVec2::new(x1, y0),
        DVec2::new(x1, y1),
        DVec2::new(x0, y1),
    ]
}

/// A box `x` by `y` by `z` in the leaf's frame.
fn solid_box(x: (f32, f32), y: (f32, f32), z: (f32, f32)) -> Option<Body> {
    extruded(&rectangle(x, y), z.0, 1.0, z.1 - z.0, 0.0, Edge::Sharp)
}

/// `outline` (along and up the leaf, anticlockwise) pushed `height`
/// across it from `z` (in the leaf's frame), towards +z when `towards` is
/// 1 or -z when -1, its sides leaning in `taper` degrees, its far edge
/// finished `edge`.
fn extruded(
    outline: &[DVec2],
    z: f32,
    towards: f64,
    height: f32,
    taper: f64,
    edge: Edge,
) -> Option<Body> {
    let body = profile::extrude(
        &[outline.to_vec()],
        &Extrusion {
            bottom: 0.0,
            top: f64::from(height),
            taper,
            tile: f64::from(TILE_SIZE),
            top_edge: edge,
            ..Extrusion::default()
        },
    )
    .ok()?;
    // The extrusion rises along Y from its outline on X and Z: up the
    // leaf is its Z, across it its Y.
    let z = f64::from(z);
    Some(mapped(
        body,
        |p| DVec3::new(p.x, p.z, z + towards * p.y),
        |n| DVec3::new(n.x, n.z, towards * n.y),
        towards > 0.0,
    ))
}

/// `body` with each point moved by `point` and each normal turned by
/// `normal`; `mirrors` when that turns it inside out, so its triangles
/// are wound the other way to face out still.
fn mapped(
    mut body: Body,
    point: impl Fn(DVec3) -> DVec3,
    normal: impl Fn(DVec3) -> DVec3,
    mirrors: bool,
) -> Body {
    let moved = |p: &mut [f32; 3]| *p = point(DVec3::from(p.map(f64::from))).as_vec3().into();
    body.positions.iter_mut().for_each(moved);
    body.pieces.iter_mut().flatten().for_each(moved);
    for n in &mut body.normals {
        *n = normal(DVec3::from(n.map(f64::from))).as_vec3().into();
    }
    if mirrors {
        for triangle in body.indices.chunks_exact_mut(3) {
            triangle.swap(1, 2);
        }
    }
    body
}

/// `bodies` as one.
fn joined(bodies: impl IntoIterator<Item = Body>) -> Body {
    let mut all = Body::default();
    for body in bodies {
        let base = all.positions.len() as u32;
        all.positions.extend(body.positions);
        all.normals.extend(body.normals);
        all.uvs.extend(body.uvs);
        all.indices
            .extend(body.indices.into_iter().map(|i| i + base));
        all.pieces.extend(body.pieces);
    }
    all
}

/// A block of `body` (made in the leaf's frame: along it, up, and across
/// as the frame's Z), drawn as `look`, turned with the leaf as its boxes
/// are, so the door rig can swing it.
fn leaf_solid(frame: &Frame, name: &'static str, body: Body, look: &Look) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return None;
    };
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    if low.x > high.x {
        return None;
    }
    let c = (low + high) / 2.0;
    // A box's Z (the turn's) is the frame's X turned left: the frame's Z
    // is that or its opposite.
    let s = f64::from(frame.z.dot(frame.x.perp()).signum());
    let c64 = c.as_dvec3();
    let body = mapped(
        body,
        |p| {
            let p = p - c64;
            DVec3::new(p.x, p.y, s * p.z)
        },
        |n| DVec3::new(n.x, n.y, s * n.z),
        s < 0.0,
    );
    let middle = frame.origin + frame.x * c.x + frame.z * c.z;
    Some(Block {
        name,
        center: Vec3::new(middle.x, c.y, middle.y),
        rotation: turn(frame.x),
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: Vec::new(),
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: 0.0,
            wire: None,
            dull: false,
        })),
    })
}
