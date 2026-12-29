//! How a PlanStair is built, by its `Style` (`PlanStairStyle`; Paul's
//! 2026-12-25 ask: "change the style and material of the staircase like
//! industrial, residential"). Each style is a real way stairs are made,
//! not just a colour:
//!
//! - **Basic**: the plain look from before styles, solid blocks or open
//!   treads on two beams. Stairs saved before styles are Basic.
//! - **Residential**: hardwood treads with a nosing over painted riser
//!   boards, between closed stringers (skirt boards) that run above the
//!   treads' line, on cut stringers that show from below when it's open.
//! - **Industrial**: galvanized steel channel stringers (a C10's web and flanges)
//!   carrying welded bar grating treads with a checker plate nosing, no
//!   risers; landings of checker plate on a channel frame.
//! - **Concrete**: cast steps on a sloped waist slab, or solid to the
//!   ground, its sides and underside formed concrete.
//! - **Stone**: granite treads with a bullnose over stone riser faces, on a
//!   masonry core clad in the same stone (on a waist slab, or solid to the ground).
//! - **Modern**: thick open treads on one steel spine down the middle,
//!   each on a bracket.
//! - **Deck**: two boards a tread on three cut (sawtooth) stringers, as
//!   outdoor deck stairs, in new pressure-treated lumber.
//!
//! The stair's Material, Color and MaterialVariant are its treads' (and
//! landings' tops); its risers and its sides (stringers, skirts, spine,
//! core and supports) have `RiserColor`/`RiserMaterialVariant` and
//! `SideColor`/`SideMaterialVariant`. A Basic stair is all one look.
//! What's under a flight or a landing is [`super::undersides`]'s.
//!
//! Stringers and the like are side outlines (along, up) pushed across
//! (`mesh_edit::profile::extrude`), so they can have a level foot, plumb
//! ends and teeth; treads and risers are boxes, so they collide simply.

use std::sync::Arc;

use axcenity_core::EnumItem;
use axcenity_mesh_edit::profile::{self, Extrusion};
use glam::DVec2;

use super::undersides::{self, Kit, Span, SupportKind, Underside};
use super::*;
use crate::building::Swept;

/// How a PlanStair is built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StairStyle {
    #[default]
    Basic,
    Residential,
    Industrial,
    Concrete,
    Stone,
    Modern,
    Deck,
}

/// A piece of stairs that has a look of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StairPart {
    Treads,
    Risers,
    Sides,
}

impl StairStyle {
    /// The styles in the order the panel shows them: the ones people pick
    /// first, the plain one last.
    pub const ALL: [StairStyle; 7] = [
        StairStyle::Residential,
        StairStyle::Industrial,
        StairStyle::Concrete,
        StairStyle::Stone,
        StairStyle::Modern,
        StairStyle::Deck,
        StairStyle::Basic,
    ];

    /// Its name, as `PlanStairStyle` has it.
    pub fn name(self) -> &'static str {
        match self {
            StairStyle::Basic => "Basic",
            StairStyle::Residential => "Residential",
            StairStyle::Industrial => "Industrial",
            StairStyle::Concrete => "Concrete",
            StairStyle::Stone => "Stone",
            StairStyle::Modern => "Modern",
            StairStyle::Deck => "Deck",
        }
    }

    /// What it's like, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            StairStyle::Basic => {
                "Plain blocks, as stairs were before styles: solid steps, or open treads on two beams."
            }
            StairStyle::Residential => {
                "A house's stairs: oak treads with a rounded-over nosing, white riser boards and white skirt boards up both sides."
            }
            StairStyle::Industrial => {
                "Galvanized steel channel stringers and open bar grating treads with a checker plate nosing, as in factories and fire escapes."
            }
            StairStyle::Concrete => {
                "Cast concrete steps on a sloped slab, or solid down to the ground outdoors, its sides showing the forms they were cast in."
            }
            StairStyle::Stone => {
                "Thick granite treads with a bullnose over granite risers, on a masonry core clad in the same stone."
            }
            StairStyle::Modern => {
                "Thick open treads with no risers, each on a bracket on one black steel spine down the middle."
            }
            StairStyle::Deck => {
                "Outdoor wood stairs of new pressure-treated lumber: two boards a step on three cut (sawtooth) stringers."
            }
        }
    }

    pub fn of(value: Option<&Value>) -> StairStyle {
        match value {
            Some(Value::EnumItem(item)) => StairStyle::ALL
                .into_iter()
                .find(|style| style.name() == item.item)
                .unwrap_or_default(),
            _ => StairStyle::Basic,
        }
    }

    /// The pieces it has looks for: a Basic stair is one look, concrete
    /// steps are their treads' through and through, and open treads have
    /// no risers.
    pub fn parts(self) -> &'static [StairPart] {
        match self {
            StairStyle::Basic => &[StairPart::Treads],
            StairStyle::Concrete | StairStyle::Industrial | StairStyle::Modern => {
                &[StairPart::Treads, StairPart::Sides]
            }
            StairStyle::Residential | StairStyle::Stone | StairStyle::Deck => {
                &[StairPart::Treads, StairPart::Risers, StairPart::Sides]
            }
        }
    }

    /// What holds it up, when its Underside is Supports.
    fn support(self) -> (SupportKind, bool) {
        match self {
            StairStyle::Basic | StairStyle::Residential | StairStyle::Deck => {
                (SupportKind::Timber, false)
            }
            StairStyle::Industrial => (SupportKind::Steel, false),
            StairStyle::Concrete | StairStyle::Stone => (SupportKind::Concrete, false),
            StairStyle::Modern => (SupportKind::Slim, true),
        }
    }

    /// The built-in material its risers and sides are, under their colour
    /// (or their file).
    fn riser_material(self) -> Material {
        match self {
            StairStyle::Stone => Material::Slate,
            StairStyle::Deck => Material::Wood,
            _ => Material::SmoothPlastic,
        }
    }

    fn side_material(self) -> Material {
        match self {
            StairStyle::Industrial | StairStyle::Modern => Material::Metal,
            StairStyle::Concrete | StairStyle::Stone => Material::Concrete,
            StairStyle::Deck => Material::Wood,
            _ => Material::SmoothPlastic,
        }
    }

    /// The settings it gives a PlanStair when it's picked: its pieces'
    /// materials and paint colours, its nosing and how its risers are.
    /// A piece drawn with one of [`StairStyle::files`] is drawn as its
    /// file is pictured instead (its colour white), unless the file is
    /// one to tint.
    pub fn settings(self) -> Vec<(&'static str, Value)> {
        let rgb = |r: f32, g: f32, b: f32| Value::Color3(Color3::new(r, g, b));
        let white = rgb(0.95, 0.94, 0.91);
        let oak = rgb(0.62, 0.44, 0.27);
        let mut out = vec![("Style", item("PlanStairStyle", self.name()))];
        let (material, color, riser, side, nosing) = match self {
            StairStyle::Basic => (
                Material::Wood,
                rgb(0.55, 0.4, 0.28),
                white.clone(),
                white.clone(),
                0.08,
            ),
            StairStyle::Residential => (Material::Wood, oak, white.clone(), white.clone(), 0.08),
            // Hot-dip galvanized all through: grating and channels the
            // same light, dull grey as a real steel stair outside.
            StairStyle::Industrial => (
                Material::Metal,
                rgb(0.68, 0.69, 0.7),
                white.clone(),
                rgb(0.64, 0.65, 0.66),
                0.03,
            ),
            StairStyle::Concrete => (
                Material::Concrete,
                rgb(0.74, 0.73, 0.7),
                white.clone(),
                rgb(0.74, 0.73, 0.7),
                0.03,
            ),
            StairStyle::Stone => (
                Material::Slate,
                rgb(0.74, 0.74, 0.73),
                rgb(0.74, 0.74, 0.73),
                rgb(0.74, 0.74, 0.73),
                0.09,
            ),
            StairStyle::Modern => (
                Material::Wood,
                rgb(0.66, 0.48, 0.32),
                white.clone(),
                rgb(0.07, 0.07, 0.08),
                0.08,
            ),
            // New pressure-treated lumber, a light honey brown.
            StairStyle::Deck => (
                Material::Wood,
                rgb(0.8, 0.66, 0.47),
                rgb(0.8, 0.66, 0.47),
                rgb(0.8, 0.66, 0.47),
                0.08,
            ),
        };
        out.push(("Material", Value::Material(material)));
        out.push(("Color", color));
        out.push(("RiserColor", riser));
        out.push(("SideColor", side));
        out.push(("Nosing", Value::Number(nosing)));
        if self == StairStyle::Deck {
            out.push(("OpenRisers", Value::Bool(true)));
        }
        out
    }

    /// The architectural library material each of its pieces' files is
    /// (by its stem, and whether it's tinted by the piece's colour), or
    /// `None` for paint, with the colour property it goes with:
    /// `MaterialVariant` and `Color` (treads), `RiserMaterialVariant` and
    /// `RiserColor`, `SideMaterialVariant` and `SideColor`.
    pub fn files(self) -> [StyleFile; 3] {
        let painted = Some(("painted_satin_wood", true));
        let (treads, risers, sides) = match self {
            StairStyle::Basic => (None, None, None),
            // Galvanized all through, as steel stairs outdoors are.
            StairStyle::Industrial => (
                Some(("galvanized_steel", false)),
                None,
                Some(("galvanized_steel", false)),
            ),
            // Steps troweled, sides and underside cast against forms.
            StairStyle::Concrete => (None, None, Some(("formed_concrete", false))),
            StairStyle::Residential => (Some(("stained_oak", false)), painted, painted),
            // Clad in the same stone down its sides and under it, so it
            // doesn't read as concrete from below: a granite with no
            // grain, so it looks the same whichever way a piece runs.
            StairStyle::Stone => (
                Some(("honed_granite", false)),
                Some(("honed_granite", false)),
                Some(("honed_granite", false)),
            ),
            StairStyle::Modern => (
                Some(("stained_oak", false)),
                None,
                Some(("matte_black_metal", false)),
            ),
            StairStyle::Deck => (Some(("new_deck_boards", false)), None, None),
        };
        [
            StyleFile {
                key: "MaterialVariant",
                color: "Color",
                file: treads,
            },
            StyleFile {
                key: "RiserMaterialVariant",
                color: "RiserColor",
                file: risers,
            },
            StyleFile {
                key: "SideMaterialVariant",
                color: "SideColor",
                file: sides,
            },
        ]
    }

    /// The railing style (`PlanRailingStyle`) that goes with it, if it
    /// picks one.
    pub fn railing(self) -> Option<&'static str> {
        match self {
            StairStyle::Basic => None,
            StairStyle::Residential => Some("Turned"),
            StairStyle::Industrial => Some("Pipe"),
            StairStyle::Concrete | StairStyle::Stone => Some("Metal"),
            StairStyle::Modern => Some("Glass"),
            StairStyle::Deck => Some("Porch"),
        }
    }
}

/// A piece's material file in a style: its property, its colour's, and
/// the library material (stem, and whether it's tinted) or `None` for
/// paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleFile {
    pub key: &'static str,
    pub color: &'static str,
    pub file: Option<(&'static str, bool)>,
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// The looks of a stair's pieces.
#[derive(Clone, Debug)]
pub(super) struct Looks {
    pub tread: Look,
    pub riser: Look,
    pub side: Look,
}

/// How a stair is built: its style, looks, underside and supports.
#[derive(Clone, Debug)]
pub(super) struct Build {
    pub style: StairStyle,
    pub looks: Looks,
    pub underside: Underside,
    /// Open stairs saved before Underside (Solid off): posts under their
    /// landings only, as they had.
    pub legacy_open: bool,
    pub kit: Kit,
    pub nosing: f32,
    pub open_risers: bool,
}

impl Build {
    pub(super) fn of(stair: &Stair) -> Build {
        let tread = part(stair.material, stair.color, 0.0).with_variant(stair.variant.as_deref());
        let style = stair.style;
        let looks = if style == StairStyle::Basic {
            Looks {
                tread: tread.clone(),
                riser: tread.clone(),
                side: tread,
            }
        } else {
            Looks {
                riser: part(style.riser_material(), stair.riser_color, 0.0)
                    .with_variant(stair.riser_variant.as_deref()),
                side: part(style.side_material(), stair.side_color, 0.0)
                    .with_variant(stair.side_variant.as_deref()),
                tread,
            }
        };
        let (kind, middle) = style.support();
        Build {
            style,
            kit: Kit {
                kind,
                look: looks.side.clone(),
                middle,
            },
            looks,
            underside: stair.underside,
            legacy_open: stair.legacy_open,
            nosing: stair.nosing,
            open_risers: stair.open_risers,
        }
    }

    /// Whether what's under it is filled in.
    pub(super) fn solid(&self) -> bool {
        self.underside == Underside::Solid
    }
}

/// A flight on the plan: from `from` going `d` for `length`, `width`
/// wide, `treads` steps the first one's top a `riser` above `lift`, over
/// ground at `ground`.
#[derive(Clone, Copy, Debug)]
pub(super) struct FlightAt {
    pub from: Vec2,
    pub d: Vec2,
    pub length: f32,
    pub width: f32,
    pub treads: u32,
    pub lift: f32,
    pub riser: f32,
    pub ground: f32,
}

impl FlightAt {
    fn going(&self) -> f32 {
        self.length / self.treads as f32
    }

    /// Units up per unit along.
    fn slope(&self) -> f32 {
        self.riser / self.going()
    }

    /// The top of tread `k` (from 0).
    fn top(&self, k: u32) -> f32 {
        self.lift + (k + 1) as f32 * self.riser
    }

    /// The line through the treads' front edges, `x` along.
    fn nose(&self, x: f32) -> f32 {
        self.lift + self.riser + x * self.slope()
    }

    fn frame(&self) -> Frame {
        Frame {
            origin: self.from,
            x: self.d,
            z: self.d.perp(),
        }
    }

    /// A point `x` along and `z` across, `y` up.
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        let p = self.from + self.d * x + self.d.perp() * z;
        Vec3::new(p.x, y, p.y)
    }

    /// Its underside under the line `(a, slope)` less `depth` straight
    /// down, from where that meets the ground to its top: a [`Span`].
    fn span(&self, (a, slope): (f32, f32), depth: f32) -> Span {
        let bottom = |x: f32| a + x * slope - depth;
        let start = if bottom(0.0) < self.ground && slope > 1e-4 {
            ((self.ground - a + depth) / slope).clamp(0.0, self.length)
        } else {
            0.0
        };
        Span {
            from: self.from + self.d * start,
            to: self.from + self.d * self.length,
            width: self.width,
            under: (
                bottom(start).max(self.ground),
                bottom(self.length).max(self.ground),
            ),
            ground: self.ground,
        }
    }
}

/// Units thick and how far above the treads' line they run: a
/// Residential stair's skirt boards (a 1x12, 11¼ inches square to its
/// slope).
const SKIRT: (f32, f32, f32) = (0.08, 0.18, 0.82);
/// Units thick: hardwood treads, riser boards.
const HARDWOOD: f32 = 0.08;
const RISER_BOARD: f32 = 0.055;
/// Units: a C10 channel's depth, web and flange (width, thickness), and
/// how far above the treads' line its top is.
const CHANNEL: (f32, f32, f32, f32) = (0.73, 0.02, 0.19, 0.03);
const CHANNEL_ABOVE: f32 = 0.15;
/// Units: bar grating's bearing bars (thick, deep, apart) and cross rods
/// (apart).
const BAR: (f32, f32, f32) = (0.016, 0.09, 0.086);
const ROD_APART: f32 = 0.29;
/// Units thick, square to its slope: a concrete stair's waist slab.
const WAIST: f32 = 0.44;
/// Units thick: stone treads and riser faces.
const STONE: (f32, f32) = (0.15, 0.07);
/// Units thick: a concrete step's troweled top, over its formed core.
const CONCRETE_TOP: f32 = 0.04;
/// Units: a Modern stair's tread thickness, and its spine (wide, deep).
const SLAB_TREAD: f32 = 0.22;
const SPINE: (f32, f32) = (0.29, 0.73);
/// Units: deck boards (thick, gap), a 2x12 cut stringer (thick, its
/// throat square to its slope).
const DECK_BOARD: (f32, f32) = (0.073, 0.02);
const CUT_STRINGER: (f32, f32) = (0.11, 0.36);
/// Units one copy of a texture covers on an extruded side.
const TILE: f32 = 8.0;

/// A flight's pieces in `build`'s style (not Basic, which stairs.rs
/// makes as it always has), and what's under it.
pub(super) fn flight(out: &mut Vec<Block>, f: &FlightAt, build: &Build) {
    match build.style {
        StairStyle::Basic => {}
        StairStyle::Residential => residential(out, f, build),
        StairStyle::Industrial => industrial(out, f, build),
        StairStyle::Concrete | StairStyle::Stone => masonry(out, f, build),
        StairStyle::Modern => modern(out, f, build),
        StairStyle::Deck => deck(out, f, build),
    }
}

fn residential(out: &mut Vec<Block>, f: &FlightAt, build: &Build) {
    let (thick, above, depth) = SKIRT;
    let frame = f.frame();
    let inner = f.width / 2.0 - thick;
    let looks = &build.looks;
    for k in 0..f.treads {
        let (front, top) = (f.going() * k as f32, f.top(k));
        out.extend(frame.block(
            "Step",
            (front - build.nosing, front + f.going()),
            (top - HARDWOOD, top),
            (-inner, inner),
            &looks.tread,
        ));
        let below = if k == 0 { f.lift } else { f.top(k - 1) };
        out.extend(frame.block(
            "Riser",
            (front, front + RISER_BOARD),
            (below, top - HARDWOOD),
            (-inner, inner),
            &looks.riser,
        ));
    }
    let line = (f.nose(0.0) + above, f.slope());
    let vertical = depth * (1.0 + f.slope().powi(2)).sqrt();
    let start = -build.nosing - 0.1;
    let outline = board(start, f.length, line, vertical, f.ground);
    for z in [-f.width / 2.0, inner] {
        out.extend(prism("Skirt", f, (z, thick), &outline, &looks.side));
    }
    let span = f.span(line, vertical);
    if build.solid() {
        out.extend(undersides::fill(&span, &looks.side));
        return;
    }
    // Open underneath, as a real one is before it's plastered: the cut
    // stringers between the skirts, the backs of the treads and risers
    // showing between them.
    let seat = |k: u32| f.top(k) - HARDWOOD;
    cut_stringers(out, f, &seat, RISER_BOARD, (-inner, inner), &looks.side);
    undersides::under(out, &span, build.underside, &build.kit);
}

fn industrial(out: &mut Vec<Block>, f: &FlightAt, build: &Build) {
    let (depth, web, flange, flange_thick) = CHANNEL;
    let frame = f.frame();
    let looks = &build.looks;
    let half = f.width / 2.0;
    let inner = half - flange;
    // Bar grating treads between the channels' webs.
    for k in 0..f.treads {
        let top = f.top(k);
        let (front, back) = (
            f.going() * k as f32 - build.nosing,
            f.going() * (k + 1) as f32,
        );
        let (thick, deep, apart) = BAR;
        // A checker plate nosing, then bearing bars across, then cross
        // rods along their tops.
        out.extend(frame.block(
            "Step",
            (front, front + deep),
            (top - deep, top),
            (-inner, inner),
            &looks.tread,
        ));
        let mut x = front + deep + apart;
        while x < back - thick / 2.0 {
            out.extend(frame.block(
                "Bar",
                (x - thick / 2.0, x + thick / 2.0),
                (top - deep, top),
                (-inner, inner),
                &looks.tread,
            ));
            x += apart;
        }
        let rods = ((inner * 2.0) / ROD_APART).floor().max(1.0) as u32;
        for r in 1..rods {
            let z = -inner + inner * 2.0 * r as f32 / rods as f32;
            out.extend(frame.block(
                "Rod",
                (front + deep, back),
                (top - 0.025, top),
                (z - thick / 2.0, z + thick / 2.0),
                &looks.tread,
            ));
        }
        // The carrier angle each end of the tread is bolted on.
        for z in [-inner, inner - 0.02] {
            out.extend(frame.block(
                "Carrier",
                (front, back),
                (top - deep - 0.06, top - deep),
                (z, z + 0.02),
                &looks.side,
            ));
        }
    }
    // A channel each side: its web, toes out, and its two flanges.
    let line = (f.nose(0.0) + CHANNEL_ABOVE, f.slope());
    let vertical = depth * (1.0 + f.slope().powi(2)).sqrt();
    let start = -build.nosing - 0.1;
    let outline = board(start, f.length, line, vertical, f.ground);
    let span = f.span(line, vertical);
    let low = (span.from - f.from).dot(f.d);
    for side in [-1.0f32, 1.0] {
        let web_z = if side < 0.0 { -inner - web } else { inner };
        out.extend(prism("Stringer", f, (web_z, web), &outline, &looks.side));
        let flange_z = side * (inner + web + (flange - web) / 2.0);
        let wide = flange - web;
        let top_line = |x: f32| line.0 + x * line.1;
        out.extend(undersides::slab(
            "Flange",
            f.at(start, top_line(start), flange_z),
            f.at(f.length, top_line(f.length), flange_z),
            wide,
            flange_thick,
            &looks.side,
        ));
        out.extend(undersides::slab(
            "Flange",
            f.at(low, top_line(low) - vertical + flange_thick, flange_z),
            f.at(
                f.length,
                top_line(f.length) - vertical + flange_thick,
                flange_z,
            ),
            wide,
            flange_thick,
            &looks.side,
        ));
    }
    if build.solid() {
        out.extend(undersides::fill(&span, &looks.side));
    } else {
        undersides::under(out, &span, build.underside, &build.kit);
    }
}

/// Concrete steps, or Stone's treads and risers on a concrete core: on a
/// sloped waist slab, or solid down to the ground.
fn masonry(out: &mut Vec<Block>, f: &FlightAt, build: &Build) {
    let frame = f.frame();
    let looks = &build.looks;
    let stone = build.style == StairStyle::Stone;
    let half = f.width / 2.0;
    let (cap, face) = if stone { STONE } else { (CONCRETE_TOP, 0.0) };
    // The core, risers and waist are cast against forms (the sides'
    // look); only the steps' tops are troweled (the treads').
    let core_look = &looks.side;
    let solid = build.solid();
    for k in 0..f.treads {
        let (front, top) = (f.going() * k as f32, f.top(k));
        let foot = f.lift + k as f32 * f.riser;
        let core_top = top - cap;
        if solid {
            out.extend(frame.block(
                "Core",
                (front, front + f.going()),
                (f.ground, core_top),
                (-half, half),
                core_look,
            ));
        } else {
            // The step over the waist: flat on top, upright at its front,
            // its underside the waist's top.
            out.extend(tooth(
                "Core",
                f,
                (front, front + f.going()),
                (foot, core_top),
                half,
                core_look,
            ));
        }
        if !stone {
            out.extend(frame.block(
                "Step",
                (front, front + f.going()),
                (core_top, top),
                (-half, half),
                &looks.tread,
            ));
            // A small cast lip at the front.
            if build.nosing > 0.0 {
                out.extend(frame.block(
                    "Nosing",
                    (front - build.nosing, front),
                    ((top - 0.15).max(f.ground), top),
                    (-half, half),
                    &looks.tread,
                ));
            }
            continue;
        }
        let below = if k == 0 { f.lift } else { f.top(k - 1) };
        out.extend(frame.block(
            "Riser",
            (front - face, front),
            (below, core_top),
            (-half, half),
            &looks.riser,
        ));
        out.extend(frame.block(
            "Step",
            (front - face - build.nosing, front + f.going()),
            (core_top, top),
            (-half - 0.03, half + 0.03),
            &looks.tread,
        ));
    }
    if solid {
        return;
    }
    // The waist: its top through the risers' feet.
    let line = (f.lift, f.slope());
    let vertical = WAIST * (1.0 + f.slope().powi(2)).sqrt();
    let outline = board(0.0, f.length, line, vertical, f.ground);
    out.extend(prism("Waist", f, (-half, f.width), &outline, core_look));
    let span = f.span(line, vertical);
    undersides::under(out, &span, build.underside, &build.kit);
}

fn modern(out: &mut Vec<Block>, f: &FlightAt, build: &Build) {
    let frame = f.frame();
    let looks = &build.looks;
    let half = f.width / 2.0;
    let (wide, deep) = SPINE;
    // The spine's top passes under each tread's middle, a bracket's
    // height below it.
    let line = (f.lift + f.riser * 0.5 - SLAB_TREAD - 0.12, f.slope());
    let top_of = |x: f32| line.0 + x * line.1;
    for k in 0..f.treads {
        let (front, top) = (f.going() * k as f32, f.top(k));
        out.extend(frame.block(
            "Step",
            (front - build.nosing, front + f.going()),
            (top - SLAB_TREAD, top),
            (-half, half),
            &looks.tread,
        ));
        let middle = front + f.going() / 2.0;
        let reach = f.going() * 0.3;
        out.extend(frame.block(
            "Bracket",
            (middle - reach, middle + reach),
            (top_of(middle - reach) - 0.03, top - SLAB_TREAD),
            (-0.22, 0.22),
            &looks.side,
        ));
    }
    let vertical = deep * (1.0 + f.slope().powi(2)).sqrt();
    // Its foot where its top is just off the ground, on a plate.
    let start = if top_of(0.0) < f.ground + 0.05 && line.1 > 1e-4 {
        ((f.ground + 0.05 - line.0) / line.1).clamp(0.0, f.length * 0.5)
    } else {
        0.0
    };
    let outline = board(start, f.length, line, vertical, f.ground);
    out.extend(prism(
        "Spine",
        f,
        (-wide / 2.0, wide),
        &outline,
        &looks.side,
    ));
    out.extend(frame.block(
        "BasePlate",
        (start - 0.25, start + 0.35),
        (f.ground, f.ground + 0.04),
        (-0.3, 0.3),
        &looks.side,
    ));
    let mut span = f.span(line, vertical);
    span.width = wide;
    if build.solid() {
        let mut full = span;
        full.width = f.width;
        out.extend(undersides::fill(&full, &looks.side));
    } else {
        undersides::under(out, &span, build.underside, &build.kit);
    }
}

fn deck(out: &mut Vec<Block>, f: &FlightAt, build: &Build) {
    let frame = f.frame();
    let looks = &build.looks;
    let half = f.width / 2.0;
    let (board_thick, gap) = DECK_BOARD;
    let going = f.going();
    let seat = |k: u32| f.top(k) - board_thick;
    for k in 0..f.treads {
        let (front, top) = (going * k as f32, f.top(k));
        let from = front - build.nosing;
        let board = (going + build.nosing - gap) / 2.0;
        out.extend(frame.block(
            "Step",
            (from, from + board),
            (seat(k), top),
            (-half, half),
            &looks.tread,
        ));
        out.extend(frame.block(
            "Board",
            (from + board + gap, front + going),
            (seat(k), top),
            (-half, half),
            &looks.tread,
        ));
        if !build.open_risers {
            let below = if k == 0 { f.lift } else { f.top(k - 1) };
            out.extend(frame.block(
                "Riser",
                (front - RISER_BOARD, front),
                (below, seat(k)),
                (-half + 0.01, half - 0.01),
                &looks.riser,
            ));
        }
    }
    let (line, vertical) = cut_stringers(out, f, &seat, 0.0, (-half, half), &looks.side);
    let span = f.span(line, vertical);
    if build.solid() {
        out.extend(undersides::fill(&span, &looks.side));
    } else {
        undersides::under(out, &span, build.underside, &build.kit);
    }
}

/// Cut stringers between `sides` (3 on a flight wider than 3 units, else
/// 2): 2x12s whose teeth the treads sit on, each tooth's top at
/// `seat(k)`, its upright face `shift` behind the step's front (a riser
/// board's thickness, where one stands in front of it). Returns the line
/// through the teeth's inner corners and how deep the throat under it is,
/// upright.
fn cut_stringers(
    out: &mut Vec<Block>,
    f: &FlightAt,
    seat: &dyn Fn(u32) -> f32,
    shift: f32,
    sides: (f32, f32),
    look: &Look,
) -> ((f32, f32), f32) {
    let (stringer, throat) = CUT_STRINGER;
    let going = f.going();
    let vertical = throat * (1.0 + f.slope().powi(2)).sqrt();
    // The line through the inner corners of the teeth.
    let line = (seat(0) - f.riser - shift * f.slope(), f.slope());
    let bottom = |x: f32| line.0 + x * line.1 - vertical;
    let mut outline = vec![Vec2::new(shift, f.ground)];
    if bottom(shift) < f.ground && line.1 > 1e-4 {
        let x = ((f.ground - line.0 + vertical) / line.1).min(f.length);
        outline.push(Vec2::new(x, f.ground));
    }
    outline.push(Vec2::new(f.length, bottom(f.length).max(f.ground)));
    for k in (0..f.treads).rev() {
        outline.push(Vec2::new(
            (going * (k + 1) as f32 + shift).min(f.length),
            seat(k),
        ));
        outline.push(Vec2::new(going * k as f32 + shift, seat(k)));
    }
    outline.dedup_by(|a, b| a.distance(*b) < 1e-4);
    let count = if sides.1 - sides.0 > 3.0 { 3 } else { 2 };
    for i in 0..count {
        let z = sides.0 + (sides.1 - sides.0 - stringer) * i as f32 / (count - 1) as f32;
        out.extend(prism("Stringer", f, (z, stringer), &outline, look));
    }
    (line, vertical)
}

/// A landing over `outline` with its top at `top`, in `build`'s style,
/// and what's under it; the ground at `ground`.
pub(super) fn landing(
    out: &mut Vec<Block>,
    outline: &[Vec2],
    (ground, top): (f32, f32),
    build: &Build,
) {
    let looks = &build.looks;
    let rectangle = is_rectangle(outline);
    // Its walking surface, and the frame or slab under it.
    let (surface, body) = match build.style {
        StairStyle::Basic => return,
        StairStyle::Residential => (HARDWOOD, 0.8),
        StairStyle::Industrial => (0.05, CHANNEL.0 * 0.7),
        StairStyle::Concrete => (0.0, 0.6),
        StairStyle::Stone => (STONE.0, 0.45),
        StairStyle::Modern => (SLAB_TREAD, 0.25),
        StairStyle::Deck => (DECK_BOARD.0, 0.6),
    };
    let body_look = if build.style == StairStyle::Concrete {
        &looks.tread
    } else {
        &looks.side
    };
    if surface > 0.0 {
        out.extend(slab_blocks(
            "Landing",
            outline,
            top - surface,
            surface,
            rectangle,
            &looks.tread,
        ));
    }
    let body_top = top - surface;
    let name = if surface > 0.0 {
        "LandingFrame"
    } else {
        "Landing"
    };
    let body_bottom = if build.solid() {
        ground
    } else {
        (body_top - body).max(ground)
    };
    if body_top - body_bottom > 0.01 {
        out.extend(slab_blocks(
            name,
            outline,
            body_bottom,
            body_top - body_bottom,
            rectangle,
            body_look,
        ));
    }
    if !build.solid() {
        undersides::landing(
            out,
            outline,
            (ground, body_bottom),
            build.underside,
            &build.kit,
        );
    }
}

/// The side outline (along, up) of a board under a flight: its top edge
/// the line `(a, slope)` (`a` up at 0 along), `vertical` deep straight
/// down, from a plumb cut at `start` to one at `end`, its foot cut level
/// on `ground`.
fn board(start: f32, end: f32, (a, slope): (f32, f32), vertical: f32, ground: f32) -> Vec<Vec2> {
    let top = |x: f32| a + x * slope;
    let bottom = |x: f32| top(x) - vertical;
    let mut points = vec![Vec2::new(start, bottom(start).max(ground))];
    if bottom(start) < ground && slope > 1e-4 {
        let x = ((ground - a + vertical) / slope).min(end);
        points.push(Vec2::new(x, ground));
    }
    points.push(Vec2::new(end, bottom(end).max(ground)));
    points.push(Vec2::new(end, top(end).max(ground + 0.01)));
    points.push(Vec2::new(start, top(start).max(ground + 0.01)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-3);
    points
}

/// A step over a waist slab: flat on top at `y.1`, upright at its front
/// from `y.0`, its underside sloping up to the top at its back: a wedge
/// turned over, tall at its front.
fn tooth(
    name: &'static str,
    f: &FlightAt,
    (front, back): (f32, f32),
    (foot, top): (f32, f32),
    half: f32,
    look: &Look,
) -> Option<Block> {
    if top - foot < 0.01 || back - front < 0.01 {
        return None;
    }
    let along = Vec3::new(f.d.x, 0.0, f.d.y);
    // The wedge's own Z towards the front (its tall end), its own Y down
    // (its flat face on top), X across so the axes stay right-handed.
    let (y, z) = (-Vec3::Y, -along);
    let middle = f.at((front + back) / 2.0, (foot + top) / 2.0, 0.0);
    Some(Block {
        name,
        center: middle,
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(y.cross(z), y, z)),
        size: Vec3::new(half * 2.0, top - foot, back - front),
        look: look.as_wedge(),
    })
}

/// `outline` (along, up, on flight `f`'s side) pushed across from `z.0`
/// for `z.1` units, as a solid in `look`, its grain along its longest
/// edge.
fn prism(
    name: &'static str,
    f: &FlightAt,
    (z, thick): (f32, f32),
    outline: &[Vec2],
    look: &Look,
) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        transparency,
        ..
    } = look
    else {
        return None;
    };
    if outline.len() < 3 || thick < 0.005 {
        return None;
    }
    let points: Vec<DVec2> = outline.iter().map(|p| p.as_dvec2()).collect();
    let mut body = profile::extrude(
        &profile::arrange(vec![points]),
        &Extrusion {
            bottom: f64::from(z),
            top: f64::from(z + thick),
            tile: f64::from(TILE),
            ..Extrusion::default()
        },
    )
    .ok()?;
    // Grain along the board's slope: its longest edge.
    let grain = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(a, b)| *b - *a)
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .map_or(0.0, |e| e.y.atan2(e.x));
    let grain = if grain.abs() > std::f32::consts::FRAC_PI_2 {
        grain - grain.signum() * std::f32::consts::PI
    } else {
        grain
    };
    // The solid's X is along, its Z up and its Y across.
    let (x, across) = (Vec3::new(f.d.x, 0.0, f.d.y), {
        let p = f.d.perp();
        Vec3::new(p.x, 0.0, p.y)
    });
    let origin = Vec3::new(f.from.x, 0.0, f.from.y);
    let onto = |p: [f32; 3]| origin + x * p[0] + across * p[1] + Vec3::Y * p[2];
    let turn_v = |v: [f32; 3]| x * v[0] + across * v[1] + Vec3::Y * v[2];
    let (cos, sin) = (grain.cos(), grain.sin());
    for k in 0..body.positions.len() {
        let local = body.positions[k];
        body.positions[k] = onto(local).into();
        let normal = turn_v(body.normals[k]);
        body.normals[k] = normal.into();
        if normal.dot(across).abs() > 0.9 {
            // On its broad faces: the grain (V) along the slope.
            let (u, v) = (local[0], local[2]);
            body.uvs[k] = [(-u * sin + v * cos) / TILE, (u * cos + v * sin) / TILE];
        }
    }
    for piece in &mut body.pieces {
        for p in piece.iter_mut() {
            *p = onto(*p).into();
        }
    }
    // Along, across, up is a mirror of the solid's own axes: turn its
    // triangles back the right way out.
    if x.cross(across).dot(Vec3::Y) < 0.0 {
        for triangle in body.indices.chunks_exact_mut(3) {
            triangle.swap(1, 2);
        }
    }
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let center = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - center).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    Some(Block {
        name,
        center,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: Vec::new(),
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: *transparency,
            wire: None,
            dull: false,
        })),
    })
}
