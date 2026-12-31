//! What a PlanOpening makes (world building stage 2): a frame round the
//! hole, and for a door its threshold and leaves (one, a pair or none,
//! solid with panels or glazed; hinged and swung into the room by `Open`
//! degrees, or `SwingAngle` when `IsOpen`; sliding along the inside face;
//! or one curtain rolling up), for a window its glass split into panes and
//! a ledge outside. A `Model` stretches a model file over the hole instead.
//! Doors and windows that open move between shut and `IsOpen` in Play:
//! `Generators` makes their blocks again partway (`Opening::opened`) and
//! moves the parts. A casement or awning window swings its sashes out to
//! `SwingAngle`, a double-hung one slides its lower sash up and a sliding
//! one slides its inside sash across; fixed glass stays shut.
//!
//! An opening's inside is worked out from the walls: the side of its wall
//! the walls close a space on. Where both sides are closed (a wall between
//! two rooms) or neither, it's the wall's left side, seen from its `Start`
//! (with Y down). `Flip` swaps the two. Doors open into the inside;
//! ledges stand outside.

use axcenity_mesh_edit::profile::Sweep;
use glam::{DVec2, DVec3};

use super::*;

// Shaped tops: arches and circles.
pub(crate) mod shaped;
pub mod surrounds;
pub use shaped::OpeningTop;
// Door leaf styles: raised panels, Craftsman, plank, Dutch.
pub mod door_styles;
pub mod grilles;
// Sectional garage doors.
pub mod garage;
mod solids;
pub mod free_shape;

/// Units thick: a door leaf.
const LEAF: f32 = 0.2;
/// Units wide: the frame round a glazed leaf's glass (its stiles and top
/// rail).
const STILE: f32 = 0.45;
/// Units tall: a glazed leaf's bottom rail.
const BOTTOM_RAIL: f32 = 1.2;
/// Units wide and deep: the bars between panes of glass (muntins). 2.5 cm
/// across, about a real muntin's 7/8 in; 4.2 cm read as a heavy grid
/// from the street.
const BAR: f32 = 0.07;
const BAR_DEPTH: f32 = 0.2;
/// Units a leaf clears the floor by.
const GAP: f32 = 0.05;
/// Units a window ledge stands out from its wall, and how thick it is.
const LEDGE: f32 = 0.4;
const LEDGE_THICKNESS: f32 = 0.15;
/// Radians a window ledge slopes down outward, to shed the rain: about
/// 10°, a common sill bevel.
const LEDGE_SLOPE: f32 = 0.17;
/// Units up from a leaf's bottom: its handle.
const HANDLE_HEIGHT: f32 = 3.4;
/// Units from a leaf's free edge to its handle's spindle (the middle of
/// its plate): a 2 3/8 to 2 3/4 in backset.
const HANDLE_BACKSET: f32 = 0.19;
/// Units long a built-in lever is, from its spindle: about 120 mm.
const LEVER: f32 = 0.34;
/// Smallest pane of glass, in units across or up.
const SMALLEST_PANE: f32 = 0.4;
/// Units tall: a door's threshold plate.
const THRESHOLD: f32 = 0.08;
/// Units a door's threshold reaches out past an outside wall's face, over
/// its plinth (`cladding.rs`, 0.06 proud).
const THRESHOLD_NOSE: f32 = 0.12;
/// Units square: the box a roll-up door's curtain rolls into.
const DRUM: f32 = 0.9;
/// Units of a roll-up door's curtain left showing when it's open.
const CURTAIN_LEFT: f32 = 0.15;
/// How much of its width a sliding leaf moves when open.
const SLIDE: f32 = 0.95;
/// Units wide: a door's jambs and head, flush with the wall's faces.
const DOOR_JAMB: f32 = 0.12;
/// Units wide and proud: the casing round a door on each face of its
/// wall, set back `REVEAL` from the jamb's edge.
const CASING: f32 = 0.35;
const CASING_PROUD: f32 = 0.06;
const REVEAL: f32 = 0.03;
/// Units a door's casing reaches past its hole onto the wall: what an
/// opening keeps clear of a corner past the walls' faces.
pub(super) const CASING_REACH: f32 = CASING - DOOR_JAMB + REVEAL;
/// A garage door's casing (one that lifts): a slim brick mould in the
/// door's own colour, units wide and proud, as the photos have it, not a
/// house door's deep moulding.
const GARAGE_CASING: f32 = 0.16;
const GARAGE_CASING_PROUD: f32 = 0.035;
/// A flat casing's boards (`Casing` Flat), units wide and proud: about
/// 5½ by 1 in, as on a Colonial door, wider and plainer than the moulding.
const FLAT_CASING: f32 = 0.45;
const FLAT_CASING_PROUD: f32 = 0.08;
/// Units of a door's `Height` a transom takes at its top (`Transom`
/// lights): its bar, a row of lights about 22 cm tall and its head.
pub const TRANSOM: f32 = 0.75;
/// The shortest a door's leaves may be under a transom: a door shorter
/// than this and a transom gets none.
const LOWEST_UNDER_TRANSOM: f32 = 5.0;

/// How a door's casing is shaped (`Casing`, `PlanCasing`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CasingStyle {
    /// A moulded casing, as every door had before.
    #[default]
    Moulded,
    /// Flat boards with eased edges, wider: a Colonial or farmhouse door's.
    Flat,
}

impl CasingStyle {
    pub const ALL: [CasingStyle; 2] = [CasingStyle::Moulded, CasingStyle::Flat];

    /// Its `PlanCasing` item.
    pub fn name(self) -> &'static str {
        match self {
            CasingStyle::Moulded => "Moulded",
            CasingStyle::Flat => "Flat",
        }
    }

    pub fn of(value: Option<&Value>) -> CasingStyle {
        match value {
            Some(Value::EnumItem(item)) => CasingStyle::ALL
                .into_iter()
                .find(|style| style.name() == item.item)
                .unwrap_or_default(),
            _ => CasingStyle::default(),
        }
    }
}

/// How much of `opening`'s top (in its hole `hole`, flat) is a transom:
/// a door with hinged or sliding leaves and `Transom` lights, tall enough
/// for leaves of [`LOWEST_UNDER_TRANSOM`] under it.
pub(super) fn transom_of(opening: &Opening, hole: &Hole) -> Option<f32> {
    (opening.kind == OpeningKind::Door
        && opening.transom > 0
        && opening.leaves > 0
        && !opening.operation.rises()
        && !hole.is_shaped()
        && hole.top - hole.sill >= LOWEST_UNDER_TRANSOM + TRANSOM)
        .then_some(TRANSOM)
}

/// Units a door's casing stands out past an outside finish's relief.
const CASING_OVER_RELIEF: f32 = 0.03;

/// How wide and proud a door's casing `size` is on the outside face of
/// the wall at `index`: prouder than the finish's relief there (siding
/// courses, bricks), which `cladding::skin` stops at its sides and head.
pub(super) fn casing_proud(plan: &Plan, index: usize, (wide, proud): (f32, f32)) -> (f32, f32) {
    let butts = super::wall_sides::outside_finish(plan, index)
        .and_then(|side| side.finish.relief())
        .is_some_and(|relief| relief.butts_casings());
    if butts {
        (
            wide,
            proud.max(super::cladding::outside_reach(plan, index) + CASING_OVER_RELIEF),
        )
    } else {
        (wide, proud)
    }
}

/// How wide and proud `opening`'s casing is.
fn casing_size(opening: &Opening) -> (f32, f32) {
    if opening.operation.rises() {
        (GARAGE_CASING, GARAGE_CASING_PROUD)
    } else if opening.casing == CasingStyle::Flat {
        (FLAT_CASING, FLAT_CASING_PROUD)
    } else {
        (CASING, CASING_PROUD)
    }
}

/// How far a door's casing reaches past each side of its hole.
pub(super) fn casing_reach(opening: &Opening) -> f32 {
    casing_size(opening).0 - DOOR_JAMB + REVEAL
}
/// Units between a hinged leaf and its jambs and head (and a pair's two
/// leaves), and between a leaf and the threshold.
const CLEAR: f32 = 0.03;
/// Units: a panelled leaf's stiles and top rail, its bottom rail, and the
/// lock rail at its handle.
const RAIL: f32 = 0.4;
const PANEL_BOTTOM_RAIL: f32 = 0.8;
const LOCK_RAIL: f32 = 0.5;
/// Units thick: a leaf's recessed panels, in the middle of it.
const PANEL_THICKNESS: f32 = 0.08;
/// A leaf wider than this has two columns of panels.
const TWO_COLUMNS: f32 = 2.6;
/// Units wide and deep: the stops on a hinged door's jambs and head that
/// its leaf shuts against, covering the gaps round it.
const STOP: f32 = 0.08;
const STOP_DEPTH: f32 = 0.08;
/// Units tall: a hinge's knuckle.
const HINGE: f32 = 0.35;
/// Units: a window sash's stiles and rails, and how deep it is.
const SASH: f32 = 0.2;
const SASH_DEPTH: f32 = 0.15;
/// Units thick and how far a window's stool stands out past its frame
/// inside, and how far it reaches past the frame's sides.
const STOOL: (f32, f32) = (0.12, 0.25);
/// (Short of where a room's finish stops at a corner, 0.01 short of it,
/// for a window kept as close to the corner as `Plan::hole` lets it:
/// ending there, the stool's end lay in the finish's end and flickered.)
const STOOL_EAR: f32 = 0.24;
/// Units tall and proud: the apron under a window's stool.
const APRON: (f32, f32) = (0.4, 0.06);
/// A window lower than this off the floor has no stool.
const STOOL_LOWEST: f32 = 1.0;
/// The most a window's sashes swing open: a casement's side-hung sash a
/// quarter turn, an awning's top-hung one less, as its stays allow.
const MOST_WINDOW_OPEN: f32 = std::f32::consts::FRAC_PI_2;
const MOST_AWNING_OPEN: f32 = std::f32::consts::FRAC_PI_4;
/// How much of its travel a double-hung or sliding window's moving sash
/// goes when `IsOpen`: it stops a little short of the far side of its
/// frame, where the other sash's meeting rail is.
const SASH_TRAVEL: f32 = 0.9;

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
    /// How a window opens.
    pub window: WindowType,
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
        window: WindowType::Fixed,
    }
}

/// A new door's hole, in units (0.35 m): 2.95 wide (1.03 m) hangs a
/// leaf of about 36 in (0.93 m) between its jambs, which leaves about
/// 32 in clear when it's open; 6.0 tall (2.1 m) hangs an 80 in (2.03 m)
/// leaf. US
/// residential sizes: IRC R318.2 asks one door out of 32 in by 78 in clear
/// at least, the ADA 32 in by 80 in (`docs/editor/floor-plans.md`).
const DOOR: (f32, f32, f32) = (2.95, 6.0, 0.0);
/// A pair of 36 in leaves (72 in), the same height.
const DOOR_PAIR: (f32, f32, f32) = (5.6, 6.0, 0.0);

/// Every preset, a kind's in the order the editor lists them; the first
/// of a kind is what its tool makes unless another is picked. Doors are
/// real-world sizes (see [`DOOR`]); saved openings keep their own.
/// Windows' heads are level with a door's (6, 2.1 m) and openings' 6.75,
/// for a 2.7 m storey (walls 7.75); in taller walls they're as they were
/// before 2026-12-30 ([`Preset::for_walls`]).
pub const PRESETS: &[Preset] = &[
    preset("Panel Door", OpeningKind::Door, DOOR, 1, false, (1, 1)),
    preset("Glazed Door", OpeningKind::Door, DOOR, 1, true, (1, 3)),
    preset(
        "Double Doors",
        OpeningKind::Door,
        DOOR_PAIR,
        2,
        false,
        (1, 1),
    ),
    preset(
        "French Doors",
        OpeningKind::Door,
        DOOR_PAIR,
        2,
        true,
        (1, 4),
    ),
    Preset {
        operation: DoorOperation::Sliding,
        ..preset(
            "Sliding Patio Door",
            OpeningKind::Door,
            // An 8 ft (96 in) slider, 80 in tall.
            (6.9, 6.0, 0.0),
            2,
            true,
            (1, 1),
        )
    },
    Preset {
        operation: DoorOperation::Sectional,
        ..preset(
            "Garage Door",
            OpeningKind::Door,
            // A single 9 ft by 7 ft garage door.
            (7.8, 6.1, 0.0),
            1,
            false,
            (1, 1),
        )
    },
    preset("Doorway", OpeningKind::Door, DOOR, 0, false, (1, 1)),
    // Six over six: two sashes, the top one outside the bottom one, their
    // meeting rails across its middle, each split three across and two up
    // by muntins. 1.05 m wide and 1.47 m tall, its head 2.1 m up (level
    // with a door's, as on a real house, under a 2.7 m storey's eaves):
    // panes about 25 cm wide and 25 cm tall.
    // The window most houses have, so the Window tool's first, and Quick
    // Building's windows.
    Preset {
        window: WindowType::DoubleHung,
        ..preset(
            "Double Hung",
            OpeningKind::Window,
            (3.0, 4.2, 1.8),
            1,
            false,
            (3, 2),
        )
    },
    preset(
        "Single",
        OpeningKind::Window,
        (4.0, 3.5, 2.5),
        1,
        false,
        (1, 1),
    ),
    Preset {
        window: WindowType::Casement,
        ..preset(
            "Casement",
            OpeningKind::Window,
            (4.0, 3.5, 2.5),
            2,
            false,
            (1, 1),
        )
    },
    // Three over three.
    Preset {
        window: WindowType::DoubleHung,
        ..preset(
            "Six Panes",
            OpeningKind::Window,
            (4.5, 4.2, 1.8),
            1,
            false,
            (3, 1),
        )
    },
    Preset {
        window: WindowType::Sliding,
        ..preset(
            "Slider",
            OpeningKind::Window,
            (6.0, 3.5, 2.5),
            1,
            false,
            (1, 1),
        )
    },
    Preset {
        window: WindowType::Awning,
        ..preset(
            "Awning",
            OpeningKind::Window,
            (4.0, 2.0, 4.0),
            1,
            false,
            (1, 1),
        )
    },
    preset(
        "Tall",
        OpeningKind::Window,
        (3.0, 5.0, 1.0),
        1,
        false,
        (2, 3),
    ),
    preset(
        "Picture",
        OpeningKind::Window,
        (8.0, 4.2, 1.8),
        1,
        false,
        (1, 1),
    ),
    preset(
        "Opening",
        OpeningKind::Opening,
        (5.0, 6.75, 0.0),
        0,
        false,
        (1, 1),
    ),
    preset(
        "Wide Opening",
        OpeningKind::Opening,
        (8.0, 6.75, 0.0),
        0,
        false,
        (1, 1),
    ),
    preset(
        "Pass-Through",
        OpeningKind::Opening,
        (4.0, 3.0, 3.0),
        0,
        false,
        (1, 1),
    ),
];

/// Walls at least this tall (today's class default is 10, 3.5 m) get the
/// presets' sizes from before 2026-12-30, so a window added to an older,
/// taller house matches the ones it has ([`Preset::for_walls`]).
pub const TALL_WALLS: f32 = 9.0;

impl Preset {
    /// This preset for walls `wall_height` tall: in [`TALL_WALLS`], its
    /// height and sill from before 2026-12-30, when windows' heads stood
    /// 7 to 7.5 up and openings 7.5 and 8 tall.
    pub fn for_walls(&self, wall_height: f32) -> Preset {
        if wall_height < TALL_WALLS {
            return *self;
        }
        let (height, sill) = match self.name {
            "Double Hung" => (5.0, 2.0),
            "Single" | "Casement" => (4.0, 3.0),
            "Six Panes" => (5.0, 2.5),
            "Slider" => (4.0, 3.0),
            "Awning" => (2.0, 5.0),
            "Tall" => (6.0, 1.5),
            "Picture" => (5.0, 2.0),
            "Opening" => (7.5, 0.0),
            "Wide Opening" => (8.0, 0.0),
            "Pass-Through" => (3.0, 3.5),
            _ => (self.height, self.sill),
        };
        Preset {
            height,
            sill,
            ..*self
        }
    }

    /// `kind`'s presets, each with its place in [`PRESETS`].
    pub fn of_kind(kind: OpeningKind) -> impl Iterator<Item = (usize, &'static Preset)> {
        PRESETS
            .iter()
            .enumerate()
            .filter(move |(_, preset)| preset.kind == kind)
    }

    /// The PlanOpening properties it sets (sizes to a thousandth, so 2.95
    /// is saved as 2.95, not as its nearest `f32`).
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let number = |n: f32| Value::Number((f64::from(n) * 1000.0).round() / 1000.0);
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
            (
                "WindowType",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanWindowType".to_owned(),
                    item: self.window.name().to_owned(),
                }),
            ),
        ]
    }

    /// Whether `opening` is built the way this preset builds one (at its
    /// size for any walls; a door with a transom over it as tall again as
    /// [`TRANSOM`]).
    pub fn matches(&self, opening: &Opening) -> bool {
        let close = |a: f32, b: f32| (a - b).abs() < 0.001;
        let height = if opening.kind == OpeningKind::Door && opening.transom > 0 {
            opening.height - TRANSOM
        } else {
            opening.height
        };
        // Its size, or its size in taller walls (an older house's).
        let sized = |preset: &Preset| {
            close(opening.width, preset.width)
                && close(height, preset.height)
                && close(opening.sill, preset.sill)
        };
        opening.kind == self.kind
            && (sized(self) || sized(&self.for_walls(TALL_WALLS)))
            && (self.kind != OpeningKind::Door
                || (opening.leaves == self.leaves
                    && opening.glazed == self.glazed
                    && opening.operation == self.operation))
            && ((!self.glazed && self.kind != OpeningKind::Window) || opening.panes == self.panes)
            && (self.kind != OpeningKind::Window
                || (opening.window == self.window
                    && (self.window != WindowType::Casement || opening.leaves == self.leaves)))
    }
}

/// How open `opening` lets sound through, from 0 (shut) to 1 (wide open),
/// for the sound portals (`sim::portals`; the building acoustics thread
/// wrote it 2026-12-23, this crate owns it): a plain opening or a doorway
/// without leaves is open, a casement or awning window or a hinged door by
/// how far its sashes or leaves stand from the frame (the sine of their
/// angle: a quarter turn is wide open), any other window is shut, and a
/// sliding or roll-up door by how far through opening it is.
pub fn aperture(opening: &Opening) -> f32 {
    match opening.kind {
        OpeningKind::Opening => 1.0,
        OpeningKind::Window if opening.window.swings() => {
            window_open(opening).sin().clamp(0.0, 1.0)
        }
        // A sliding sash leaves about half the frame clear when it's open.
        OpeningKind::Window if opening.window == WindowType::Fixed => 0.0,
        OpeningKind::Window => opening.opened.clamp(0.0, 1.0) * SASH_TRAVEL * 0.5,
        OpeningKind::Door if opening.leaves == 0 => 1.0,
        OpeningKind::Door => {
            let opened = opening.opened.clamp(0.0, 1.0);
            match opening.operation {
                DoorOperation::Hinged => {
                    let angle = opening.open + (opening.swing - opening.open) * opened;
                    angle.min(std::f32::consts::FRAC_PI_2).sin().clamp(0.0, 1.0)
                }
                DoorOperation::Sliding | DoorOperation::RollUp | DoorOperation::Sectional => opened,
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
#[allow(clippy::too_many_arguments)]
fn glazing(
    frame: &Frame,
    (x, y): ((f32, f32), (f32, f32)),
    z: f32,
    panes: (u32, u32),
    grille: (grilles::Grille, grilles::StainedPattern),
    (glass, bars): (&Look, &Look),
    out: &mut Vec<Block>,
) {
    if grille.0 != grilles::Grille::Grid {
        grilles::patterned(frame, (x, y), z, panes, grille, (glass, bars), out);
        return;
    }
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
    // A garage door's frame and casing are painted in its own colour.
    let trim = if opening.kind == OpeningKind::Door && opening.operation.rises() {
        part(Material::Plastic, opening.leaf_color, 0.0)
    } else {
        super::trim_look(&plan.settings, Material::Wood)
    };
    let casing_wide = casing_size(opening);
    let (glass_material, tint, see_through) = opening.glass.look();
    let glass = part(glass_material, tint, see_through);
    let door = opening.kind == OpeningKind::Door;
    // Shaped tops: an arched window or door is its usual self up to its
    // spring line, the arch's head added at the end; a circle is one fixed
    // light in a round frame.
    let whole = hole;
    // A bay's lights are mulled at its corners: slim frames.
    let window_frame = if plan.bay_lights { BAY_FRAME } else { FRAME };
    let lights = |frame: f32, across: (f32, f32)| shaped::Lights {
        sheet: shaped::Sheet {
            origin: wall.start,
            x: d,
            out: n,
        },
        hole: whole,
        frame,
        across,
        glass: &glass,
        trim: &trim,
        panes: if door { (1, 1) } else { opening.panes },
    };
    let Some(framed) = whole.below_arch() else {
        let mut out = Vec::new();
        lights(window_frame.min((whole.to - whole.from) / 4.0), (-depth, depth)).whole(&mut out);
        return out;
    };
    // A transom over a door: the door is its usual self under it, its
    // head the transom's bar, the row of lights added at the end.
    let transom = transom_of(opening, &framed);
    let hole = match transom {
        Some(tall) => Hole {
            top: framed.top - tall,
            ..framed
        },
        None => framed,
    };
    let (from, to) = (hole.from, hole.to);
    // A door's jambs are flush with the wall, its casing over them; a
    // window's frame stands proud of both faces.
    let frame = if door { DOOR_JAMB } else { window_frame }.min((to - from) / 4.0);
    let head = (hole.top - frame).max(hole.sill);
    let across = if door {
        (-thickness / 2.0, thickness / 2.0)
    } else {
        (-depth, depth)
    };
    // The jambs stand on what lies across the hole's foot (a window's
    // sill piece, a door's threshold), not through it: overlapping, its
    // faces and theirs lay in the same planes and flickered.
    let foot = match opening.kind {
        OpeningKind::Window => (hole.sill + frame).min(head),
        // A garage door that lifts has no threshold: cars drive over its
        // foot, so the floor runs straight through.
        OpeningKind::Door if opening.leaves > 0 && !opening.operation.rises() => {
            (hole.sill + THRESHOLD).min(head)
        }
        _ => hole.sill,
    };
    let mut out = Vec::new();
    out.extend(on_wall.block("Frame", (from, from + frame), (foot, head), across, &trim));
    out.extend(on_wall.block("Frame", (to - frame, to), (foot, head), across, &trim));
    // The head lies across: its grain runs along it.
    out.extend(on_wall.block(
        "Frame",
        (from, to),
        (head, hole.top),
        across,
        &across_grain(&trim),
    ));
    let inner = (from + frame, to - frame);
    if door {
        // Casing on both faces: a moulding swept up one side, over the
        // head and down the other, mitred at the corners.
        let mut swept = Vec::new();
        // Over a shaped door, the casing runs round its arch.
        let casing_top = whole.top.max(head + frame) - frame;
        if casing_top + REVEAL + casing_wide.0 <= wall.height {
            for (face, out_of) in [(thickness / 2.0, n), (-thickness / 2.0, -n)] {
                let at = |along: f32, up: f32| {
                    let p = wall.start + d * along + n * face;
                    Vec3::new(p.x, up, p.y)
                };
                let (left, right) = (from + frame - REVEAL, to - frame + REVEAL);
                let path = match shaped::casing_path(&whole, frame, (left, right), REVEAL) {
                    Some(path) => path.into_iter().map(|p| at(p.x, p.y)).collect(),
                    None => vec![
                        at(left, hole.sill),
                        at(left, casing_top + REVEAL),
                        at(right, casing_top + REVEAL),
                        at(right, hole.sill),
                    ],
                };
                // Outside, it stands out past the finish's courses or
                // bricks, which stop at its sides.
                let size = if out_of == -n && super::foundation::is_outside(plan, layout, index) {
                    casing_proud(plan, index, casing_wide)
                } else {
                    casing_wide
                };
                swept.extend(casing(&path, d, out_of, &trim, size));
            }
        }
        if swept.len() == 2 {
            out.extend(swept);
        } else {
            boxed_casing(
                &mut out,
                &on_wall,
                (from, to, frame),
                (hole.sill, casing_top),
                (thickness, wall.height),
                (&trim, casing_wide),
            );
        }
    }
    // Its head and sill outside.
    out.extend(surrounds::surround_blocks(
        plan, index, opening, &framed, -n,
    ));
    match opening.kind {
        OpeningKind::Window => {
            let bottom = (hole.sill + frame).min(head);
            out.extend(on_wall.block(
                "Frame",
                (from, to),
                (hole.sill, bottom),
                across,
                &across_grain(&trim),
            ));
            if opening.window == WindowType::Fixed {
                glazing(
                    &on_wall,
                    (inner, (bottom, head)),
                    0.0,
                    opening.panes,
                    (opening.grille, opening.stained),
                    (&glass, &trim),
                    &mut out,
                );
            } else {
                let window = Window {
                    on_wall,
                    span: (inner, (bottom, head)),
                    left_end: if side > 0.0 { inner.1 } else { inner.0 },
                    n,
                    opening,
                };
                window.sashes((&glass, &trim), &mut out);
            }
            // Inside: a stool under it, standing out past the frame, and
            // an apron under that.
            if opening.stool && hole.sill > STOOL_LOWEST {
                let face = thickness / 2.0;
                let top = hole.sill + STOOL.0 / 3.0;
                out.extend(on_wall.block(
                    "Stool",
                    (from - STOOL_EAR, to + STOOL_EAR),
                    (top - STOOL.0, top),
                    (face, depth + STOOL.1),
                    &across_grain(&trim),
                ));
                out.extend(on_wall.block(
                    "Apron",
                    (from, to),
                    (top - STOOL.0 - APRON.0, top - STOOL.0),
                    (face, face + APRON.1),
                    &across_grain(&trim),
                ));
            }
            // Curtains or a blind inside, behind the glass.
            dressing::dressing_blocks(
                &mut out,
                &on_wall,
                opening.dressing,
                &dressing::Span {
                    from,
                    to,
                    edge: frame,
                    sill: hole.sill,
                    top: hole.top,
                    face: depth,
                    seed: wall.start.x * 0.731
                        + wall.start.y * 1.917
                        + (from + to) * 0.19
                        + hole.sill * 2.3,
                },
            );
            // A ledge outside, under it, unless it starts at the floor or
            // has a stone or brick sill instead (`surrounds`).
            if hole.sill > LEDGE_THICKNESS * 2.0 && hole.surround.sill == surrounds::Sill::Ledge {
                let ledge = on_wall.block(
                    "Ledge",
                    (from - frame / 2.0, to + frame / 2.0),
                    (hole.sill - LEDGE_THICKNESS, hole.sill),
                    (-thickness / 2.0 - LEDGE, -thickness / 2.0),
                    &across_grain(&trim),
                );
                // Sloped to shed the rain: tipped down outward about its
                // top edge at the wall, under the frame.
                let edge = wall.start + d * (from + to) / 2.0 - n * (thickness / 2.0);
                let pivot = Vec3::new(edge.x, hole.sill, edge.y);
                out.extend(ledge.map(|ledge| sloped(ledge, pivot, d, -n, LEDGE_SLOPE)));
            }
            shutters::shutter_blocks(&mut out, opening, &hole, wall, side);
        }
        OpeningKind::Door => {
            let look = match &opening.leaf_variant {
                Some(path) => {
                    part(Material::Wood, Color3::new(1.0, 1.0, 1.0), 0.0).with_variant(Some(path))
                }
                None => part(Material::Wood, opening.leaf_color, 0.0),
            };
            let rises = opening.operation.rises();
            // A door that lifts closes onto the floor itself (only its
            // seal touches it), a leaf onto its threshold.
            let bottom = if rises {
                hole.sill
            } else {
                hole.sill + (THRESHOLD + CLEAR).min((head - hole.sill) / 4.0)
            };
            let leaves = opening.leaves.min(2);
            if leaves > 0 && !rises {
                // A sill plate across the doorway at the floor, under the
                // leaves, its grain along it; in an outside wall it
                // reaches out over the wall's face (and its plinth) a
                // little, so the doorway's foot is capped outside.
                let nose = if super::foundation::is_outside(plan, layout, index) {
                    THRESHOLD_NOSE
                } else {
                    0.0
                };
                out.extend(on_wall.block(
                    "Threshold",
                    (from, to),
                    (hole.sill, hole.sill + THRESHOLD),
                    (-thickness / 2.0 - nose, thickness / 2.0),
                    &across_grain(&trim),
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
                    let face = thickness / 2.0 + casing_wide.1;
                    out.extend(on_wall.block(
                        "Drum",
                        (from, to),
                        (head, head + DRUM),
                        (face, face + DRUM),
                        &metal,
                    ));
                }
                DoorOperation::Sectional => {
                    let metal = part(Material::Metal, opening.leaf_color, 0.0);
                    garage::Sectional {
                        on_wall: &on_wall,
                        inner,
                        bottom,
                        head,
                        face: thickness / 2.0 + casing_wide.1,
                        ceiling: wall.height,
                        style: opening.garage_style,
                        windows: opening.garage_windows,
                        look: match &opening.leaf_variant {
                            Some(_) => &look,
                            None => &metal,
                        },
                        glass: &glass,
                        opened: t,
                    }
                    .blocks(&mut out);
                }
                _ if leaves == 0 => {}
                operation => {
                    let sliding = operation == DoorOperation::Sliding;
                    // A hinged leaf clears its jambs, its head and its pair.
                    let clear = if sliding { 0.0 } else { CLEAR };
                    if !sliding {
                        let behind = thickness / 2.0 - LEAF;
                        let stop = (behind - STOP_DEPTH, behind);
                        let up = (hole.sill + THRESHOLD, head - STOP);
                        out.extend(on_wall.block(
                            "Stop",
                            (inner.0, inner.0 + STOP),
                            up,
                            stop,
                            &trim,
                        ));
                        out.extend(on_wall.block(
                            "Stop",
                            (inner.1 - STOP, inner.1),
                            up,
                            stop,
                            &trim,
                        ));
                        out.extend(on_wall.block(
                            "Stop",
                            inner,
                            (head - STOP, head),
                            stop,
                            &across_grain(&trim),
                        ));
                    }
                    let count = f32::from(leaves);
                    let leaf = Leaf {
                        width: (inner.1 - inner.0 - clear * (count + 1.0)) / count,
                        bottom,
                        top: head - clear,
                        hinged: !sliding,
                        open: if sliding {
                            0.0
                        } else {
                            opening.open + (opening.swing - opening.open) * t
                        },
                        look,
                        glazed: opening.glazed,
                        panes: opening.panes,
                        style: opening.door_style,
                        grille: (opening.grille, opening.stained),
                        outside: super::foundation::is_outside(plan, layout, index),
                        fit: opening.fittings.door(),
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
                        let along = along + towards.dot(d) * clear;
                        let hinge = wall.start + d * along + n * track - towards * slide;
                        leaf.make(hinge, towards, n, &glass, &mut out);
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
                            let hung = swings(plan, layout, opening);
                            for swing in &hung {
                                leaf.make(swing.hinge, swing.shut, n, &glass, &mut out);
                            }
                            // Of a pair, the second leaf's strip over the
                            // gap between them, outside.
                            if let [_, second] = hung.as_slice() {
                                leaf.astragal(second.hinge, second.shut, n, &mut out);
                            }
                        }
                    }
                }
            }
        }
        OpeningKind::Opening => {}
    }
    // Its porch light, doorbell, house number and mailbox outside.
    out.extend(super::door_details::detail_blocks(plan, layout, opening));
    out.extend(super::stoops::stoop_blocks(plan, layout, opening));
    if whole.is_shaped() {
        lights(frame, across).arch_head(&mut out);
    }
    if transom.is_some() {
        // Its jambs and head carried on up round a row of fixed lights,
        // as many across as `Transom` asks (each at least a pane wide).
        let (bar, top) = (hole.top, framed.top);
        let head = (top - frame).max(bar);
        out.extend(on_wall.block("Frame", (from, from + frame), (bar, head), across, &trim));
        out.extend(on_wall.block("Frame", (to - frame, to), (bar, head), across, &trim));
        out.extend(on_wall.block(
            "Frame",
            (from, to),
            (head, top),
            across,
            &across_grain(&trim),
        ));
        glazing(
            &on_wall,
            (inner, (bar, head)),
            0.0,
            (opening.transom, 1),
            (grilles::Grille::Grid, grilles::StainedPattern::default()),
            (&glass, &trim),
            &mut out,
        );
    }
    out.extend(super::canopies::canopy_blocks(
        plan, opening, &whole, index, side,
    ));
    out.truncate(MAX_BLOCKS);
    out
}

/// How a hinged door's leaf swings: what [`opening_blocks`] hangs it by,
/// and what a clearance check needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// The point on the plan the leaf turns about, on its wall's inside
    /// face.
    pub hinge: Vec2,
    /// Which way the leaf reaches from its hinge when shut.
    pub shut: Vec2,
    /// Towards the inside, the side it swings into.
    pub n: Vec2,
    /// Units across the leaf.
    pub width: f32,
    /// Units along the wall from its `Start`: the frame's clear span
    /// between its jambs.
    pub inner: (f32, f32),
}

/// The leaves `opening` hangs on hinges, each with its swing: none for a
/// window, a plain opening, a model, or a sliding or roll-up door. A pair
/// is hung left then right, seen from outside.
pub fn swings(plan: &Plan, layout: &Layout, opening: &Opening) -> Vec<Swing> {
    if opening.kind != OpeningKind::Door
        || opening.model.is_some()
        || opening.operation != DoorOperation::Hinged
        || opening.leaves == 0
    {
        return Vec::new();
    }
    let Some(hole) = plan.hole(opening) else {
        return Vec::new();
    };
    let Some(index) = opening.wall.and_then(|id| plan.wall_index(id)) else {
        return Vec::new();
    };
    let wall = &plan.walls[index];
    let d = wall.direction();
    let side = inside_side(plan, layout, opening);
    let n = d.perp() * side;
    let frame = DOOR_JAMB.min((hole.to - hole.from) / 4.0);
    let inner = (hole.from + frame, hole.to - frame);
    let leaves = opening.leaves.min(2);
    let count = f32::from(leaves);
    let width = (inner.1 - inner.0 - CLEAR * (count + 1.0)) / count;
    // Seen from outside (looking in), its left is this way.
    let left = d * side;
    let (left_end, right_end) = if side > 0.0 {
        (inner.1, inner.0)
    } else {
        (inner.0, inner.1)
    };
    let hang = |along: f32, shut: Vec2| Swing {
        hinge: wall.start + d * (along + shut.dot(d) * CLEAR) + n * wall.thickness / 2.0,
        shut,
        n,
        width,
        inner,
    };
    let mut out = Vec::new();
    if leaves == 2 || !opening.hinge_right {
        out.push(hang(left_end, -left));
    }
    if leaves == 2 || opening.hinge_right {
        out.push(hang(right_end, left));
    }
    out
}

/// Radians a casement or awning window's sashes stand open: `Open` while
/// it's shut, swinging to `SwingAngle` as it opens (`Opening::opened`).
fn window_open(opening: &Opening) -> f32 {
    let most = if opening.window == WindowType::Awning {
        MOST_AWNING_OPEN
    } else {
        MOST_WINDOW_OPEN
    };
    let shut = opening.open.clamp(0.0, most);
    let open = opening.swing.clamp(shut, most);
    shut + (open - shut) * opening.opened.clamp(0.0, 1.0)
}

/// A window that opens, with its sashes in its frame: its wall's frame,
/// the clear span inside its frame (along, up), the end of that span
/// that's on the left seen from outside, and the way in.
struct Window<'a> {
    on_wall: Frame,
    span: ((f32, f32), (f32, f32)),
    left_end: f32,
    n: Vec2,
    opening: &'a Opening,
}

impl Window<'_> {
    /// Its sashes, as its `WindowType` hangs them: each a frame of
    /// stiles and rails round its glass (split into the opening's
    /// panes), casements and awnings swung out by `Open`.
    fn sashes(&self, (glass, wood): (&Look, &Look), out: &mut Vec<Block>) {
        let ((x0, x1), (y0, y1)) = self.span;
        let (mid_x, mid_y) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let half = SASH_DEPTH / 2.0;
        let (outer, middle, inner) = ((-SASH_DEPTH, 0.0), (-half, half), (0.0, SASH_DEPTH));
        let sash = |x: (f32, f32), y: (f32, f32), z: (f32, f32), out: &mut Vec<Block>| {
            self.sash(x, y, z, (glass, wood), out);
        };
        match self.opening.window {
            WindowType::Fixed => {}
            WindowType::DoubleHung => {
                // The top sash outside, the bottom one inside, their
                // meeting rails side by side; opening slides the bottom
                // one up behind the top one.
                let lift = self.travel(y1 - (mid_y + SASH / 2.0));
                sash((x0, x1), (mid_y - SASH / 2.0, y1), outer, out);
                sash((x0, x1), (y0 + lift, mid_y + SASH / 2.0 + lift), inner, out);
            }
            WindowType::Sliding => {
                // Opening slides the inside sash across behind the other.
                let slide = self.travel((mid_x - SASH / 2.0) - x0);
                sash((x0, mid_x + SASH / 2.0), (y0, y1), outer, out);
                sash(
                    (mid_x - SASH / 2.0 - slide, x1 - slide),
                    (y0, y1),
                    inner,
                    out,
                );
            }
            WindowType::Awning => {
                let mut made = Vec::new();
                sash((x0, x1), (y0, y1), middle, &mut made);
                // Hinged along its top on its outside face.
                let p = self.on_wall.origin + self.on_wall.x * mid_x - self.on_wall.z * half;
                let d = self.on_wall.x;
                self.swing(
                    &mut made,
                    Vec3::new(p.x, y1, p.y),
                    Vec3::new(d.x, 0.0, d.y),
                    Vec3::NEG_Y,
                );
                out.extend(made);
            }
            WindowType::Casement => {
                // A pair meets in the middle, each hinged at its own side;
                // one hangs on its Hinge side, seen from outside.
                let spans: Vec<((f32, f32), f32)> = if self.opening.leaves >= 2 {
                    vec![((x0, mid_x), x0), ((mid_x, x1), x1)]
                } else {
                    let left = self.left_end;
                    let right = if left == x0 { x1 } else { x0 };
                    let hinge = if self.opening.hinge_right {
                        right
                    } else {
                        left
                    };
                    vec![((x0, x1), hinge)]
                };
                for (x, hinge) in spans {
                    let mut made = Vec::new();
                    sash(x, (y0, y1), middle, &mut made);
                    let p = self.on_wall.origin + self.on_wall.x * hinge - self.on_wall.z * half;
                    // From the hinge to the free edge.
                    let free = self.on_wall.x * if hinge == x.0 { 1.0 } else { -1.0 };
                    self.swing(
                        &mut made,
                        Vec3::new(p.x, 0.0, p.y),
                        Vec3::Y,
                        Vec3::new(free.x, 0.0, free.y),
                    );
                    out.extend(made);
                }
            }
        }
    }

    /// How far a sliding sash with `room` to go has slid: its share of
    /// [`SASH_TRAVEL`] as far through opening as the window is.
    fn travel(&self, room: f32) -> f32 {
        room.max(0.0) * SASH_TRAVEL * self.opening.opened.clamp(0.0, 1.0)
    }

    /// `made` turned `Open` about the line through `pivot` along `axis`,
    /// the way that takes `free` (from the hinge to the free edge)
    /// outside.
    fn swing(&self, made: &mut [Block], pivot: Vec3, axis: Vec3, free: Vec3) {
        let angle = window_open(self.opening);
        if angle <= 0.0 {
            return;
        }
        let outside = Vec3::new(-self.n.x, 0.0, -self.n.y);
        let mut turn = Quat::from_axis_angle(axis, angle);
        if (turn * free).dot(outside) < 0.0 {
            turn = Quat::from_axis_angle(axis, -angle);
        }
        for block in made {
            block.center = pivot + turn * (block.center - pivot);
            block.rotation = turn * block.rotation;
        }
    }

    /// One sash from `x.0` to `x.1` along, `y.0` to `y.1` up and `z.0`
    /// to `z.1` across the wall: stiles, rails (their grain across) and
    /// glass in the opening's panes.
    fn sash(
        &self,
        x: (f32, f32),
        y: (f32, f32),
        z: (f32, f32),
        (glass, wood): (&Look, &Look),
        out: &mut Vec<Block>,
    ) {
        let frame = &self.on_wall;
        let middle = (z.0 + z.1) / 2.0;
        let roomy =
            x.1 - x.0 > SASH * 2.0 + SMALLEST_PANE && y.1 - y.0 > SASH * 2.0 + SMALLEST_PANE;
        if !roomy {
            out.extend(frame.block(
                "Glass",
                x,
                y,
                (middle - GLASS / 2.0, middle + GLASS / 2.0),
                glass,
            ));
            return;
        }
        let rail = across_grain(wood);
        out.extend(frame.block("Sash", (x.0, x.0 + SASH), y, z, wood));
        out.extend(frame.block("Sash", (x.1 - SASH, x.1), y, z, wood));
        let between = (x.0 + SASH, x.1 - SASH);
        out.extend(frame.block("Sash", between, (y.0, y.0 + SASH), z, &rail));
        out.extend(frame.block("Sash", between, (y.1 - SASH, y.1), z, &rail));
        glazing(
            frame,
            (between, (y.0 + SASH, y.1 - SASH)),
            middle,
            self.opening.panes,
            (self.opening.grille, self.opening.stained),
            (glass, wood),
            out,
        );
    }
}

/// A door leaf, before it's hung.
struct Leaf {
    width: f32,
    bottom: f32,
    top: f32,
    /// Hung on hinges (not sliding).
    hinged: bool,
    /// Radians it stands open.
    open: f32,
    look: Look,
    glazed: bool,
    panes: (u32, u32),
    /// How it's made when it isn't glazed.
    style: door_styles::DoorStyle,
    /// How its glass is divided.
    grille: (grilles::Grille, grilles::StainedPattern),
    /// In an outside wall: it takes a deadbolt.
    outside: bool,
    /// Its handle, deadbolt and kickplate models.
    fit: shutters::DoorFit,
}

impl Leaf {
    /// The leaf hung at `hinge` (on the inside face of its wall), reaching
    /// `towards` when shut and swung round into the inside, `n`.
    fn make(
        &self,
        hinge: Vec2,
        towards: Vec2,
        n: Vec2,
        glass: &Look,
        out: &mut Vec<Block>,
    ) {
        let frame = self.frame(hinge, towards, n);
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
            let rail = across_grain(&self.look);
            out.extend(frame.block("Leaf", (STILE, w - STILE), (bottom, low), body, &rail));
            out.extend(frame.block("Leaf", (STILE, w - STILE), (high, top), body, &rail));
            glazing(
                &frame,
                ((STILE, w - STILE), (low, high)),
                middle,
                self.panes,
                self.grille,
                // A door's glazing bars are part of it, in its colour.
                (glass, &self.look),
                out,
            );
        } else if !self.styled(&frame, glass, out) {
            out.extend(frame.block("Leaf", (0.0, w), (bottom, top), body, &self.look));
        }
        self.hardware(&frame, &handle, out);
    }

    /// The frame the leaf hung at `hinge` turns with.
    fn frame(&self, hinge: Vec2, towards: Vec2, n: Vec2) -> Frame {
        let (sin, cos) = self.open.sin_cos();
        Frame {
            origin: hinge,
            x: towards * cos + n * sin,
            z: n * cos - towards * sin,
        }
    }

    /// A strip down the leaf's free edge on its outside, over the gap to
    /// the leaf it shuts against.
    fn astragal(&self, hinge: Vec2, towards: Vec2, n: Vec2, out: &mut Vec<Block>) {
        let frame = self.frame(hinge, towards, n);
        let w = self.width;
        out.extend(frame.block(
            "Astragal",
            (w - 0.06, w + CLEAR + 0.06),
            (self.bottom, self.top),
            (-LEAF - 0.03, -LEAF),
            &self.look,
        ));
    }

    /// Where the handle is, units up.
    fn handle_height(&self) -> f32 {
        self.bottom + HANDLE_HEIGHT.min((self.top - self.bottom) / 2.0)
    }

    /// A panelled leaf: stiles up its sides, rails across (their grain
    /// across too) at the bottom, the handle and the top, and recessed
    /// panels between, in two columns on a wide leaf.
    fn panelled(&self, frame: &Frame, out: &mut Vec<Block>) {
        let (w, bottom, top) = (self.width, self.bottom, self.top);
        let body = (-LEAF, 0.0);
        let rails = across_grain(&self.look);
        let lock = self.handle_height();
        let low = (bottom + PANEL_BOTTOM_RAIL).min(lock - LOCK_RAIL);
        let lock = (lock - LOCK_RAIL / 2.0, lock + LOCK_RAIL / 2.0);
        let high = top - RAIL;
        out.extend(frame.block("Leaf", (0.0, RAIL), (bottom, top), body, &self.look));
        out.extend(frame.block("Leaf", (w - RAIL, w), (bottom, top), body, &self.look));
        for rail in [(bottom, low), lock, (high, top)] {
            out.extend(frame.block("Leaf", (RAIL, w - RAIL), rail, body, &rails));
        }
        let columns: &[(f32, f32)] = if w > TWO_COLUMNS {
            &[(RAIL, (w - RAIL) / 2.0), ((w + RAIL) / 2.0, w - RAIL)]
        } else {
            &[(RAIL, w - RAIL)]
        };
        let panel = (
            -(LEAF + PANEL_THICKNESS) / 2.0,
            -(LEAF - PANEL_THICKNESS) / 2.0,
        );
        let zones = [(low, lock.0), (lock.1, high)];
        // Every Leaf piece before the panels: breakable doors take a Leaf
        // after a leaf's other parts as the next leaf's.
        if w > TWO_COLUMNS {
            for zone in zones {
                // The stile between the two columns.
                out.extend(frame.block(
                    "Leaf",
                    ((w - RAIL) / 2.0, (w + RAIL) / 2.0),
                    zone,
                    body,
                    &self.look,
                ));
            }
        }
        for zone in zones {
            for &column in columns {
                out.extend(frame.block("Panel", column, zone, panel, &self.look));
            }
        }
    }

    /// A lever handle on each face near the free edge, on a plate and a
    /// spindle through the leaf, and for a hinged leaf three hinges'
    /// knuckles on the hinge edge, towards the side it opens to.
    fn hardware(&self, frame: &Frame, metal: &Look, out: &mut Vec<Block>) {
        let (w, bottom, top) = (self.width, self.bottom, self.top);
        // The leaf's faces: outside at -LEAF, inside at 0, on its frame.
        let on_face = |along: f32, z: f32| frame.origin + frame.x * along + frame.z * z;
        let outward = -frame.z;
        if w > 1.0 && self.fit.has_handle() {
            // Model handles: one on each face, their levers towards the
            // hinges, and a deadbolt over them.
            let at = self.handle_height();
            let spindle = w - HANDLE_BACKSET;
            let hinge = -frame.x;
            for (z, facing) in [(-LEAF, outward), (0.0, -outward)] {
                out.extend(shutters::handle(
                    &self.fit,
                    on_face(spindle, z),
                    at,
                    facing,
                    hinge,
                ));
            }
        } else if w > 1.0 {
            let at = self.handle_height();
            let spindle = (w - HANDLE_BACKSET - 0.04, w - HANDLE_BACKSET + 0.04);
            out.extend(frame.block(
                "Handle",
                (w - HANDLE_BACKSET - 0.08, w - HANDLE_BACKSET + 0.08),
                (at - 0.3, at + 0.2),
                (-LEAF - 0.02, 0.02),
                metal,
            ));
            out.extend(frame.block(
                "Handle",
                spindle,
                (at - 0.04, at + 0.04),
                (-LEAF - 0.18, 0.18),
                metal,
            ));
            // Each lever points from the spindle towards the hinges.
            for face in [(0.12, 0.18), (-LEAF - 0.18, -LEAF - 0.12)] {
                out.extend(frame.block(
                    "Handle",
                    (spindle.1 - LEVER, spindle.1),
                    (at - 0.035, at + 0.035),
                    face,
                    metal,
                ));
            }
        }
        if w > 1.0 {
            shutters::leaf_fittings(
                &self.fit,
                on_face,
                outward,
                (-LEAF, 0.0),
                (w, bottom, top),
                (w - HANDLE_BACKSET, self.handle_height()),
                out,
            );
            // A hinged door in an outside wall, with the built-in handle,
            // gets the built-in deadbolt over it (a Dutch leaf splits
            // there, so it keeps its handle alone).
            let bolt_at = self.handle_height() + shutters::DEADBOLT_ABOVE;
            if self.outside
                && self.hinged
                && (self.glazed || self.style != door_styles::DoorStyle::Dutch)
                && bolt_at < top - 0.2
                && !self.fit.has_handle()
                && !self.fit.has_deadbolt()
            {
                self.deadbolt(frame, (w - HANDLE_BACKSET, bolt_at), metal, out);
            }
        }
        if self.hinged && top - bottom > HINGE * 4.0 {
            for middle in [bottom + 0.9, (bottom + top) / 2.0, top - 0.7] {
                out.extend(frame.block(
                    "Hinge",
                    (-CLEAR, 0.04),
                    (middle - HINGE / 2.0, middle + HINGE / 2.0),
                    (-0.02, 0.06),
                    metal,
                ));
            }
        }
    }
}

/// `block` tipped `angle` about the level line through `pivot` along
/// `along` (on the plan), so its side toward `outward` goes down.
fn sloped(block: Block, pivot: Vec3, along: Vec2, outward: Vec2, angle: f32) -> Block {
    let axis = Vec3::new(along.x, 0.0, along.y).normalize_or_zero();
    let out = Vec3::new(outward.x, 0.0, outward.y);
    let mut turn = Quat::from_axis_angle(axis, angle);
    if (turn * out).y > 0.0 {
        turn = Quat::from_axis_angle(axis, -angle);
    }
    Block {
        center: pivot + turn * (block.center - pivot),
        rotation: turn * block.rotation,
        ..block
    }
}

/// A door casing's profile, across it: X from its inner edge (at the
/// jamb) out onto the wall, Y out of the wall's face. Thinner at the
/// jamb, with a rounded back band at its outer edge.
fn casing_profile((wide, proud): (f32, f32)) -> Vec<DVec2> {
    [
        (0.0, 0.0),
        (wide, 0.0),
        (wide, proud),
        (wide - 0.03, proud + 0.015),
        (wide - 0.07, proud),
        (0.04, proud * 0.6),
        (0.0, proud * 0.45),
    ]
    .into_iter()
    .map(|(x, y): (f32, f32)| DVec2::new(x as f64, y as f64))
    .collect()
}

/// A door's casing `size` wide and proud on one face of its wall:
/// [`casing_profile`] swept
/// along `path` (its inner edge, up one jamb, over the head and down the
/// other), its X away from the door (the wall going `d`) and its Y
/// `out_of` the face.
fn casing(path: &[Vec3], d: Vec2, out_of: Vec2, look: &Look, size: (f32, f32)) -> Option<Block> {
    let up = DVec3::new(out_of.x as f64, 0.0, out_of.y as f64);
    // Walking up the first jamb, the profile's X is to the right: away
    // from the door if that's back along the wall, else mirrored.
    let right = DVec3::Y.cross(up);
    let away = -DVec3::new(d.x as f64, 0.0, d.y as f64);
    let how = Sweep {
        up,
        flip: right.dot(away) < 0.0,
        ..sweeps::open()
    };
    sweeps::swept("Casing", &casing_profile(size), path, &how, look)
}

/// A door's casing as boxes, where it can't be swept (its head would
/// reach over the wall's top): a leg each side and a head over them, on
/// both faces.
fn boxed_casing(
    out: &mut Vec<Block>,
    on_wall: &Frame,
    (from, to, frame): (f32, f32, f32),
    (sill, head): (f32, f32),
    (thickness, height): (f32, f32),
    (trim, (wide, proud)): (&Look, (f32, f32)),
) {
    let casing_top = (head + REVEAL + wide).min(height);
    let reach = wide - DOOR_JAMB + REVEAL;
    let across_grain = across_grain(trim);
    for face in [
        (thickness / 2.0, thickness / 2.0 + proud),
        (-thickness / 2.0 - proud, -thickness / 2.0),
    ] {
        let legs = (sill, head + REVEAL);
        out.extend(on_wall.block(
            "Casing",
            (from - reach, from + frame - REVEAL),
            legs,
            face,
            trim,
        ));
        out.extend(on_wall.block(
            "Casing",
            (to - frame + REVEAL, to + reach),
            legs,
            face,
            trim,
        ));
        out.extend(on_wall.block(
            "Casing",
            (from - reach, to + reach),
            (head + REVEAL, casing_top),
            face,
            &across_grain,
        ));
    }
}

/// `look` with its texture turned a quarter, so wood's grain runs along a
/// piece lying across (a rail, a head, a sill) instead of up.
pub(super) fn across_grain(look: &Look) -> Look {
    let mut look = look.clone();
    if let Look::Part { place, .. } = &mut look {
        *place = Some(crate::building::TexturePlace {
            degrees: 90.0,
            offset: Vec2::ZERO,
        });
    }
    look
}
