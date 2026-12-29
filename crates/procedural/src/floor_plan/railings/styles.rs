//! Railing styles (`RailingStyle` on a PlanStair or PlanRamp, `Style` on
//! a PlanRailing): what each is built from, at real sizes.
//!
//! - **Porch**: a wood cap rail on a sub-rail, a bottom rail, 38 mm square
//!   balusters and posts with a base trim and a cap ([`super::parts`]).
//! - **Turned**: a Victorian porch's: a moulded rail, turned 57 mm
//!   balusters with square blocks at their ends, and turned newel posts
//!   with a ball on top.
//! - **Modern**: a flat 2x6 wood cap over plain square posts, with slim
//!   black metal pickets.
//! - **Metal**: black aluminium: square tube posts with base and cap
//!   plates, a tube top rail and bottom rail, 19 mm pickets.
//! - **Cable**: black tube posts at most 4 ft apart, a tube top rail and
//!   stainless cables 76 mm apart.
//! - **Glass**: aluminium posts and rails holding a glass panel in each
//!   bay.
//! - **Pipe**: an industrial guard of round steel pipe: a top rail, a mid
//!   rail and a toe board, on posts with a flange at their feet.
//!
//! Metal styles draw in the railing's own Material when that's Metal (so
//! its Color picks the paint), and otherwise in the style's own finish.

use glam::DVec2;

use super::super::*;
use super::parts::{self, MM};

/// A railing's style (`PlanRailingStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Porch,
    Turned,
    Modern,
    Metal,
    Cable,
    Glass,
    Pipe,
}

impl Style {
    /// Every style, in the order the enum lists them.
    pub const ALL: [Style; 7] = [
        Style::Porch,
        Style::Turned,
        Style::Modern,
        Style::Metal,
        Style::Cable,
        Style::Glass,
        Style::Pipe,
    ];

    /// The style a property's value names: Porch for anything else.
    pub fn of(value: Option<&Value>) -> Style {
        let Some(Value::EnumItem(item)) = value else {
            return Style::Porch;
        };
        Style::ALL
            .into_iter()
            .find(|style| style.name() == item.item)
            .unwrap_or_default()
    }

    /// Its name, as the enum's item.
    pub fn name(self) -> &'static str {
        match self {
            Style::Porch => "Porch",
            Style::Turned => "Turned",
            Style::Modern => "Modern",
            Style::Metal => "Metal",
            Style::Cable => "Cable",
            Style::Glass => "Glass",
            Style::Pipe => "Pipe",
        }
    }

    pub(super) fn kit(self) -> &'static Kit {
        &KITS[self as usize]
    }
}

/// What fills a railing between its rails and posts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Infill {
    /// Square wood balusters, `across` square, each its own tone.
    Square(f32),
    /// Turned balusters from `across` square stock.
    Turned(f32),
    /// Square metal pickets, `across` square.
    Pickets(f32),
    /// Cables of `thick` across, `gap` apart up the railing.
    Cables { gap: f32, thick: f32 },
    /// A glass panel `thick` thick in each bay.
    Glass { thick: f32 },
    /// A rail halfway up, of the top rail's pipe.
    MidRail,
}

impl Infill {
    /// Whether it's upright pieces along the rail (as opposed to lines
    /// or panels from post to post).
    pub(super) fn upright(self) -> bool {
        matches!(
            self,
            Infill::Square(_) | Infill::Turned(_) | Infill::Pickets(_)
        )
    }
}

/// How a post is shaped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PostShape {
    /// Base trim, collar and bevelled cap.
    Porch,
    /// A porch post with a turned ball on its cap.
    Newel,
    /// Plain and square, its top chamfered.
    Plain,
    /// A square tube on a base plate, under a cap plate.
    Tube,
    /// A round pipe on a flange, its top domed.
    Pipe,
}

/// What a part of a railing is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Finish {
    /// The railing's own look.
    Own,
    /// Metal: the railing's own if its Material is Metal, else painted
    /// this colour (linear RGB 0-1 as a Color3's).
    Metal([f32; 3]),
    /// Glass, a little green.
    Glass,
}

/// A rail's cross-section: its profile, how deep it hangs under its line
/// (the middle of its top for a top rail, of its underside for the
/// bottom one) and its size as a box when it can't be swept.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rail {
    pub profile: fn() -> Vec<DVec2>,
    pub depth: f32,
    pub size: (f32, f32),
}

/// Everything a style is built from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kit {
    pub top: Rail,
    /// The bottom rail, if any, and the gap under it.
    pub bottom: Option<(Rail, f32)>,
    /// Whether long bottom rails are held up by a block (wood ones).
    pub supports: bool,
    pub infill: Infill,
    pub post: PostShape,
    /// Half a post across, at its shaft.
    pub post_half: f32,
    /// How far a post stands above the rail's top.
    pub above: f32,
    /// The most units between posts along a run.
    pub bay: f32,
    /// What its posts and rails, and its infill, are drawn in.
    pub frame: Finish,
    pub fill: Finish,
}

const BLACK: [f32; 3] = [0.035, 0.035, 0.037];
const ALUMINIUM: [f32; 3] = [0.62, 0.63, 0.64];
const STAINLESS: [f32; 3] = [0.7, 0.71, 0.72];
const GALVANIZED: [f32; 3] = [0.5, 0.52, 0.53];
/// 8 ft, the most a wood railing's top rail spans between posts.
const WOOD_BAY: f32 = 2438.0 * MM;

const KITS: [Kit; 7] = [
    // Porch.
    Kit {
        top: Rail {
            profile: parts::top_rail_profile,
            depth: parts::TOP_DEPTH,
            size: (120.0 * MM, parts::TOP_DEPTH),
        },
        bottom: Some((
            Rail {
                profile: parts::bottom_rail_profile,
                depth: parts::BOTTOM.1,
                size: parts::BOTTOM,
            },
            parts::BOTTOM_GAP,
        )),
        supports: true,
        infill: Infill::Square(38.0 * MM),
        post: PostShape::Porch,
        post_half: 70.0 * MM,
        above: 0.3,
        bay: WOOD_BAY,
        frame: Finish::Own,
        fill: Finish::Own,
    },
    // Turned.
    Kit {
        top: Rail {
            profile: moulded_rail,
            depth: MOULDED.1,
            size: (MOULDED.0, MOULDED.1),
        },
        bottom: Some((
            Rail {
                profile: parts::bottom_rail_profile,
                depth: parts::BOTTOM.1,
                size: parts::BOTTOM,
            },
            parts::BOTTOM_GAP,
        )),
        supports: true,
        infill: Infill::Turned(57.0 * MM),
        post: PostShape::Newel,
        post_half: 70.0 * MM,
        above: 0.3 + 200.0 * MM,
        bay: WOOD_BAY,
        frame: Finish::Own,
        fill: Finish::Own,
    },
    // Modern.
    Kit {
        top: Rail {
            profile: flat_cap,
            depth: 38.0 * MM,
            size: (140.0 * MM, 38.0 * MM),
        },
        bottom: Some((
            Rail {
                profile: flat_bottom,
                depth: 38.0 * MM,
                size: (89.0 * MM, 38.0 * MM),
            },
            parts::BOTTOM_GAP,
        )),
        supports: true,
        infill: Infill::Pickets(19.0 * MM),
        post: PostShape::Plain,
        post_half: 44.5 * MM,
        above: 0.15,
        bay: WOOD_BAY,
        frame: Finish::Own,
        fill: Finish::Metal(BLACK),
    },
    // Metal.
    Kit {
        top: Rail {
            profile: tube_rail,
            depth: 38.0 * MM,
            size: (51.0 * MM, 38.0 * MM),
        },
        bottom: Some((
            Rail {
                profile: tube_bottom,
                depth: 25.0 * MM,
                size: (38.0 * MM, 25.0 * MM),
            },
            76.0 * MM,
        )),
        supports: false,
        infill: Infill::Pickets(19.0 * MM),
        post: PostShape::Tube,
        post_half: 31.5 * MM,
        above: 6.0 * MM,
        bay: 1829.0 * MM,
        frame: Finish::Metal(BLACK),
        fill: Finish::Metal(BLACK),
    },
    // Cable.
    Kit {
        top: Rail {
            profile: tube_rail,
            depth: 38.0 * MM,
            size: (51.0 * MM, 38.0 * MM),
        },
        bottom: None,
        supports: false,
        infill: Infill::Cables {
            gap: 76.0 * MM,
            thick: 5.0 * MM,
        },
        post: PostShape::Tube,
        post_half: 31.5 * MM,
        above: 6.0 * MM,
        bay: 1219.0 * MM,
        frame: Finish::Metal(BLACK),
        fill: Finish::Metal(STAINLESS),
    },
    // Glass.
    Kit {
        top: Rail {
            profile: tube_rail,
            depth: 38.0 * MM,
            size: (51.0 * MM, 38.0 * MM),
        },
        bottom: Some((
            Rail {
                profile: tube_bottom,
                depth: 25.0 * MM,
                size: (38.0 * MM, 25.0 * MM),
            },
            76.0 * MM,
        )),
        supports: false,
        infill: Infill::Glass { thick: 10.0 * MM },
        post: PostShape::Tube,
        post_half: 25.5 * MM,
        above: 6.0 * MM,
        bay: 1524.0 * MM,
        frame: Finish::Metal(ALUMINIUM),
        fill: Finish::Glass,
    },
    // Pipe.
    Kit {
        top: Rail {
            profile: pipe_rail,
            depth: 2.0 * PIPE,
            size: (2.0 * PIPE, 2.0 * PIPE),
        },
        bottom: Some((
            Rail {
                profile: toe_board,
                depth: TOE.1,
                size: TOE,
            },
            6.0 * MM,
        )),
        supports: false,
        infill: Infill::MidRail,
        post: PostShape::Pipe,
        post_half: 24.0 * MM,
        above: -PIPE,
        bay: 2438.0 * MM,
        frame: Finish::Metal(GALVANIZED),
        fill: Finish::Metal(GALVANIZED),
    },
];

/// A turned style's moulded top rail, across and deep (cap and sub-rail).
const MOULDED: (f32, f32) = (95.0 * MM, 80.0 * MM);
/// The radius of a pipe rail (1¼ in pipe, 42 mm across).
pub(super) const PIPE: f32 = 21.0 * MM;
/// A toe board: 10 mm thick, 89 mm tall (OSHA asks at least 3½ in).
const TOE: (f32, f32) = (10.0 * MM, 89.0 * MM);

fn mm(x: f32, y: f32) -> DVec2 {
    DVec2::new(f64::from(x * MM), f64::from(y * MM))
}

/// A Victorian moulded handrail: a cap with a big round nose each side
/// over a narrower sub-rail, the line the middle of its top.
fn moulded_rail() -> Vec<DVec2> {
    let r = |p: DVec2, radius: f32| (p, f64::from(radius * MM));
    parts::rounded(&[
        r(mm(-28.5, -80.0), 3.0),
        r(mm(28.5, -80.0), 3.0),
        r(mm(28.5, -40.0), 0.0),
        r(mm(40.0, -40.0), 4.0),
        r(mm(47.5, -30.0), 8.0),
        r(mm(47.5, -12.0), 14.0),
        r(mm(30.0, 0.0), 10.0),
        r(mm(-30.0, 0.0), 10.0),
        r(mm(-47.5, -12.0), 14.0),
        r(mm(-47.5, -30.0), 8.0),
        r(mm(-40.0, -40.0), 4.0),
        r(mm(-28.5, -40.0), 0.0),
    ])
}

/// A rectangle `w` across and `h` tall (mm), its top's middle at the
/// line when `hang`, else its underside's, its corners eased `ease`.
fn rectangle(w: f32, h: f32, ease: f32, hang: bool) -> Vec<DVec2> {
    let (low, high) = if hang { (-h, 0.0) } else { (0.0, h) };
    let e = f64::from(ease * MM);
    parts::rounded(&[
        (mm(-w / 2.0, low), e),
        (mm(w / 2.0, low), e),
        (mm(w / 2.0, high), e),
        (mm(-w / 2.0, high), e),
    ])
}

fn flat_cap() -> Vec<DVec2> {
    rectangle(140.0, 38.0, 3.0, true)
}

fn flat_bottom() -> Vec<DVec2> {
    rectangle(89.0, 38.0, 3.0, false)
}

fn tube_rail() -> Vec<DVec2> {
    rectangle(51.0, 38.0, 3.0, true)
}

fn tube_bottom() -> Vec<DVec2> {
    rectangle(38.0, 25.0, 2.0, false)
}

fn toe_board() -> Vec<DVec2> {
    rectangle(TOE.0 / MM, TOE.1 / MM, 1.0, false)
}

/// A round pipe, its top at the line.
fn pipe_rail() -> Vec<DVec2> {
    circle(PIPE, -PIPE)
}

/// A round section `r` across from its middle, its middle `y` under the
/// line: a cable's (`y` 0) or a pipe's.
pub(super) fn circle(r: f32, y: f32) -> Vec<DVec2> {
    let n = 16;
    (0..n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            DVec2::new(a.cos(), a.sin()) * f64::from(r) + DVec2::new(0.0, f64::from(y))
        })
        .collect()
}

/// `look` drawn as `finish` says.
pub(super) fn finished(look: &Look, finish: Finish) -> Look {
    let Look::Part { material, .. } = look else {
        return look.clone();
    };
    match finish {
        Finish::Own => look.clone(),
        Finish::Metal(_) if *material == Material::Metal => look.clone(),
        Finish::Metal([r, g, b]) => Look::Part {
            wedge: false,
            material: Material::Metal,
            color: Color3::new(r, g, b),
            transparency: 0.0,
            place: None,
            variant: None,
        },
        Finish::Glass => Look::Part {
            wedge: false,
            material: Material::Glass,
            color: Color3::new(0.6, 0.76, 0.74),
            transparency: 0.45,
            place: None,
            variant: None,
        },
    }
}

/// A post's section from its foot (0) to its `top`: (half across, height,
/// how round its corners are) up it.
/// `rails` is the lowest and highest a top rail meets it at, from its
/// foot (a turned post keeps square where its rails meet it).
pub(super) fn post_section(
    shape: PostShape,
    half: f32,
    top: f32,
    rails: (f32, f32),
) -> Vec<(f32, f32, f32)> {
    let ease = 3.0 * MM;
    match shape {
        PostShape::Porch => parts::post_section(half, top),
        PostShape::Newel => newel_section(half, top, rails),
        PostShape::Plain => vec![
            (half, 0.0, ease),
            (half, top - 8.0 * MM, ease),
            (half - 8.0 * MM, top, ease),
        ],
        PostShape::Tube => {
            let plate = half + 25.0 * MM;
            let cap = half + 3.0 * MM;
            vec![
                (plate, 0.0, ease),
                (plate, 8.0 * MM, ease),
                (half, 8.0 * MM, 4.0 * MM),
                (half, top - 6.0 * MM, 4.0 * MM),
                (cap, top - 6.0 * MM, 4.0 * MM),
                (cap, top - 2.0 * MM, 4.0 * MM),
                (cap - 2.0 * MM, top, 3.0 * MM),
            ]
        }
        PostShape::Pipe => {
            let flange = half + 40.0 * MM;
            vec![
                (flange, 0.0, flange),
                (flange, 10.0 * MM, flange),
                (half + 6.0 * MM, 10.0 * MM, half + 6.0 * MM),
                (half + 6.0 * MM, 40.0 * MM, half + 6.0 * MM),
                (half, 44.0 * MM, half),
                (half, top - half * 0.6, half),
                (half * 0.7, top - half * 0.15, half * 0.7),
                (1.0 * MM, top, 1.0 * MM),
            ]
        }
    }
}

/// A Victorian newel post's section, `half` across at its square
/// blocks, `top` tall, its top rails meeting it from `rails.0` to
/// `rails.1` up it: a base trim and a square block at its foot (where the
/// bottom rail meets it), a column turned round between, a square block
/// where the top rail meets it, a collar and cap, and on the cap a turned
/// ball about as wide as the post.
fn newel_section(half: f32, top: f32, rails: (f32, f32)) -> Vec<(f32, f32, f32)> {
    let ease = 3.0 * MM;
    let finial = 200.0 * MM;
    let cap = top - finial;
    let cap_from = cap - 28.0 * MM;
    let foot_block = 280.0 * MM;
    // The upper block, from under the lower rail to the collar.
    let block = (rails.0 - 160.0 * MM).min(cap_from - 60.0 * MM);
    let mut section = vec![
        (half + 18.0 * MM, 0.0, ease),
        (half + 18.0 * MM, 90.0 * MM, ease),
        (half, 102.0 * MM, ease),
        (half, foot_block, ease),
    ];
    let (from, to) = (foot_block + 14.0 * MM, block - 14.0 * MM);
    if to - from > 150.0 * MM {
        let at = |t: f32| from + (to - from) * t;
        section.push((half * 0.92, from, half * 0.92));
        for (t, k) in [
            (0.03, 0.96),
            (0.07, 0.76),
            (0.12, 0.84),
            (0.4, 0.74),
            (0.7, 0.7),
            (0.86, 0.8),
            (0.92, 0.72),
            (0.97, 0.96),
        ] {
            section.push((half * k, at(t), half * k));
        }
        section.push((half * 0.92, to, half * 0.92));
        section.push((half, block, ease));
    }
    let collar = half + 9.0 * MM;
    let wide = half + 21.0 * MM;
    section.extend([
        (half, cap_from - 30.0 * MM, ease),
        (collar, cap_from - 18.0 * MM, ease),
        (collar, cap_from, ease),
        (wide, cap_from, ease),
        (wide, cap, ease),
        (half * 0.75, cap + 6.0 * MM, ease),
        (half * 0.75, cap + 20.0 * MM, ease),
    ]);
    let ring = |k: f32, y: f32| (half * k, cap + y * MM, half * k);
    section.extend([
        ring(0.42, 30.0),
        ring(0.58, 40.0),
        ring(0.38, 55.0),
    ]);
    // The ball: a sphere `half` round its middle, from where it sits on
    // the neck to a point on top, in rings close enough to look round.
    let middle = cap + 122.0 * MM;
    let from = (-0.4f32).asin();
    for k in 0..=16 {
        let a = from + (std::f32::consts::FRAC_PI_2 - from) * k as f32 / 16.0;
        let r = (half * a.cos()).max(1.0 * MM);
        section.push((r, middle + half * a.sin(), r));
    }
    section
}

/// A turned baluster's section from its foot to its top, `half` of its
/// stock across, `top` tall: square blocks at each end (where it meets
/// the rails) and between them a vase turned round, with beads and a
/// neck.
pub(super) fn turned_section(half: f32, top: f32) -> Vec<(f32, f32, f32)> {
    let ease = 3.0 * MM;
    let foot = (120.0 * MM).min(top * 0.2);
    let head = (90.0 * MM).min(top * 0.15);
    let (from, to) = (foot + 12.0 * MM, top - head - 12.0 * MM);
    let at = |t: f32| from + (to - from) * t;
    let r = |k: f32| half * k;
    let mut section = vec![
        (half, 0.0, ease),
        (half, foot, ease),
        // A pommel: the square cut round.
        (r(0.86), foot + 12.0 * MM, r(0.86)),
    ];
    for (t, k) in [
        (0.04, 0.92),
        (0.08, 0.72),
        (0.14, 0.66),
        (0.3, 0.86),
        (0.42, 0.9),
        (0.56, 0.74),
        (0.72, 0.44),
        (0.8, 0.42),
        (0.84, 0.72),
        (0.88, 0.5),
        (0.95, 0.62),
    ] {
        section.push((r(k), at(t), r(k)));
    }
    section.extend([
        (r(0.86), to, r(0.86)),
        (half, top - head, ease),
        (half, top, ease),
    ]);
    section
}
