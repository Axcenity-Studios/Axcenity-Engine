//! A roof's edges (world building, the sweep's trims): a fascia board
//! along its eaves over the slope's cut edge, a K-style gutter hung on the
//! fascia by hangers across its top, and downspouts from the gutters down the walls to the
//! ground. Each is a profile swept along the eaves (`sweeps.rs`), mitred
//! round the corners: one piece round a hip roof, one along each run of
//! eaves between a gable roof's ends. A flat roof gets a fascia round its
//! edge.
//!
//! Under the eaves is a level soffit board from the fascia back to the
//! wall (Boxed, swept along the eaves too), or the rafters' tails showing
//! under the slope (Open), or nothing.

use axcenity_mesh_edit::profile::{Joins, Moulding, Sweep};
use glam::{DVec2, DVec3};

use super::roofs::{Roof, UnderEaves, velocity};
use super::*;

/// Units: how thick the fascia board is, where a gutter hangs on it.
const FASCIA: f32 = 0.15;
/// Units: how far below the fascia's top a gutter's rim is.
const GUTTER_DROP: f32 = 0.1;
/// Units across and down: a gutter (`gutter_profile`), a 5 inch K-style
/// one (about 14 by 10 cm).
const GUTTER: (f32, f32) = (0.4, 0.28);
/// Units: a drip edge's reach out past the fascia's face, how far it runs
/// up the roof's top, how far down into the gutter its lip turns, and how
/// thick it is.
const DRIP: (f64, f64, f64, f64) = (0.04, 0.3, 0.12, 0.02);
/// How far short of a slab's mitre a drip edge's flange ends, so the two
/// faces aren't in one plane.
const HAIR: f32 = 0.004;
/// Units: how thick a gutter's sheet is.
const GUTTER_SHEET: f64 = 0.025;
/// Units between a gutter's hangers (about 0.8 m, 30 inches), and each
/// hanger's width along the gutter and thickness.
const HANGER_SPACING: f32 = 2.4;
const HANGER: (f32, f32) = (0.1, 0.02);
/// Units thick a gutter's end cap is.
const CAP: f32 = 0.03;
/// Units thick the board closing a boxed eave's end is.
const RETURN: f32 = 0.05;
/// How far an eave return stands out past the ends (and under the
/// underside) of the soffit and the roof lining it closes, so their faces
/// never lie in one plane with its own.
const RETURN_PROUD: f32 = 0.006;
/// Units a downspout's middle stands off the wall's face: its back just
/// clear of it.
pub(super) const OFF_WALL: f32 = 0.09;
/// Units: a downspout's rectangle (a 2 by 3 inch pipe, 5 by 7.5 cm),
/// across along the wall and deep out from it, and how round its bends
/// are.
const SPOUT: (f32, f32) = (0.22, 0.145);
const BEND: f64 = 0.25;
/// Units: how far under the fascia's foot (its drip, `Moulding::Fascia`
/// 0.8 deep) a downspout's offset back to the wall runs.
const FASCIA_DEPTH: f32 = 0.8;
const UNDER_FASCIA: f32 = 0.05;
/// Units: the straps holding a downspout to the wall, each one's height
/// and how far each side of the pipe it reaches.
const STRAP: (f32, f32) = (0.06, 0.03);
/// Units past the corner of the walls that a downspout comes down.
pub(super) const SPOUT_IN: f32 = 0.5;
/// Units above the ground a downspout's mouth is (its middle): the mouth's
/// lowest edge 0.2 (about 7 cm) over the splash block's channel. The
/// mouth is cut square across the pipe, which leaves the wall at 45°, so
/// its lowest edge is half the pipe's depth times cos 45° under its
/// middle.
const MOUTH: f32 = SPLASH.2 - SPLASH_SUNK + 0.2 + SPOUT.1 / 2.0 * std::f32::consts::FRAC_1_SQRT_2;
/// Units out from the wall (and down) that a downspout's foot kicks it, at
/// 45°.
const KICK: f32 = 0.35;
/// Units: a splash block's width, length (out from the wall) and
/// thickness under its channel, and how far it sinks into the ground.
const SPLASH: (f32, f32, f32) = (1.0, 2.0, 0.15);
const SPLASH_SUNK: f32 = 0.1;
/// Units: a splash block's raised sides, how wide each is and how high
/// over its channel, and how thick the end closing its channel against
/// the wall is.
const SPLASH_SIDES: (f32, f32) = (0.15, 0.1);
const SPLASH_BACK: f32 = 0.15;
/// Units under the fascia's top that a soffit's top is, at least: in the
/// fascia's groove, over its drip (`Moulding::Fascia` is 0.8 deep).
const SOFFIT_DROP: f32 = 0.68;
/// Units: how thick a soffit board is.
const SOFFIT: f32 = 0.07;
/// Units between open eaves' rafters, and each one's width and depth.
const RAFTER_SPACING: f32 = 2.0;
const RAFTER: (f32, f32) = (0.17, 0.45);
/// Units a rafter's tail runs back in over the wall's top.
const RAFTER_IN: f32 = 0.3;
/// Units: how thick the painted lining under a roof's slabs is, and how
/// far under the slab it hangs, so the two never draw in the same place.
const LINING: f32 = 0.03;
const LINING_GAP: f32 = 0.005;

/// A pitched roof's eave frame, the one place its eaves are worked out
/// from: the corners of its slopes' foot at the walls' outer faces
/// (`outer`), which edges are gable `ends`, how fast each edge's slope
/// rises (`speeds`, 1 for most shapes; a saltbox's long back is slower),
/// so edge `i`'s eave reaches `overhang * speeds[i]` past the walls (in
/// time, so eaves of different pitches end level), the height of the
/// roof's top at the eaves' edge (`top`), of its underside over the
/// walls' outer faces (`base`), and how steeply its foot rises at speed 1
/// (`foot_rise`). `roofs.rs` lays the slabs past the walls from it, and
/// the fascia, gutters, downspouts and what's under the eaves come from
/// it here ([`EaveFrame::blocks`]), so they meet the roof's edge exactly.
pub(super) struct EaveFrame<'a> {
    pub outer: &'a [Vec2],
    pub ends: &'a [bool],
    pub speeds: &'a [f32],
    pub overhang: f32,
    pub top: f32,
    pub base: f32,
    pub foot_rise: f32,
    /// What comes up through the roof (a chimney's stack, on the plan,
    /// anticlockwise), which the eaves stop short of
    /// (`roof_keep_out.rs`).
    pub keep_out: &'a [Vec<Vec2>],
}

impl EaveFrame<'_> {
    /// How far edge `i`'s eave reaches past the wall's outer face.
    pub fn reach(&self, i: usize) -> f32 {
        self.overhang * self.speeds[i]
    }

    /// The fascia, gutters, downspouts and what's under the eaves that
    /// `roof` asks for, in `out`: one run of [`Eaves`] for each speed the
    /// slopes start at (all one for most shapes).
    pub fn blocks(&self, out: &mut Vec<Block>, plan: &Plan, roof: &Roof) {
        let n = self.outer.len();
        let mut speeds: Vec<f32> = (0..n)
            .filter(|&i| !self.ends[i])
            .map(|i| self.speeds[i])
            .collect();
        speeds.sort_by(f32::total_cmp);
        speeds.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        for speed in speeds {
            let apart: Vec<bool> = (0..n)
                .map(|i| self.ends[i] || (self.speeds[i] - speed).abs() >= 1e-4)
                .collect();
            // The eaves of the other speeds, which this run meets on a
            // mitre at its ends rather than stopping as at a gable.
            let beside: Vec<Option<f32>> = (0..n)
                .map(|i| (apart[i] && !self.ends[i]).then(|| self.reach(i)))
                .collect();
            let eaves = Eaves {
                outer: self.outer,
                ends: &apart,
                beside: &beside,
                overhang: self.overhang * speed,
                top: self.top,
                base: self.base,
                pitch: (self.foot_rise / speed.max(1e-3)).atan(),
                porch: None,
                keep_out: self.keep_out,
            };
            eaves.blocks(out, plan, roof);
        }
    }
}

/// A gable or hip roof's eaves: the corners of its slopes' foot at the
/// walls' outer faces (`outer`), which edges are gable `ends` (no
/// eaves), how far the eaves reach past the walls, the height of the
/// roof's top at the eaves' edge, the height of its underside over the
/// walls' outer faces (`base`), and its pitch (radians).
pub(super) struct Eaves<'a> {
    pub outer: &'a [Vec2],
    pub ends: &'a [bool],
    pub overhang: f32,
    pub top: f32,
    pub base: f32,
    pub pitch: f32,
    /// A porch roof's eave (`porches.rs`): where its downspouts come
    /// down, past the ends of its deck. `None` for a building's roof.
    pub porch: Option<PorchSpouts>,
    /// For each edge in `ends` that isn't a gable but another run's eave
    /// (a slope of another speed beside this run's, a saltbox's back),
    /// how far that eave reaches past its wall: this run meets it on a
    /// mitre at the eaves' corner instead of stopping as at a rake. Empty
    /// where there's none.
    pub beside: &'a [Option<f32>],
    /// What comes up through the roof, which the eaves stop short of
    /// ([`EaveFrame::keep_out`]). Empty where there's none.
    pub keep_out: &'a [Vec<Vec2>],
}

/// Where a porch roof's eave brings its downspouts down: `inset` in from
/// each end of its gutter, and `back` farther in than a wall's downspout
/// comes, past the line its eave runs along. A shed porch's come down the
/// outer side of its end posts, so they don't stand free in front of the
/// house ([`super::porches`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct PorchSpouts {
    pub inset: f32,
    pub back: f32,
}

impl PorchSpouts {
    /// Past each end of a pitched porch roof's gutter, a little in.
    pub const IN_FROM_ENDS: PorchSpouts = PorchSpouts {
        inset: SPOUT_IN,
        back: 0.0,
    };

    /// Down the outer side of a shed porch's end posts (`width` square,
    /// their outsides at the deck's ends), clear of their bases, when its
    /// eave reaches `side` past them: its middle halfway back across
    /// the post.
    pub fn beside_posts(side: f32, width: f32) -> PorchSpouts {
        let clear = SPOUT.0 / 2.0 + 0.03 + width * (super::structure::FLARE - 1.0) / 2.0;
        PorchSpouts {
            inset: (side - clear).max(0.0),
            back: OFF_WALL + width / 2.0,
        }
    }
}

/// A run of eaves along the plan (anticlockwise, round to the start if
/// `closed`), and where an open one meets another run's eave at its
/// start or end, how the two meet.
struct Run {
    points: Vec<Vec2>,
    closed: bool,
    meets: [Option<Meet>; 2],
    /// Whether it stops at its start and at its end against something
    /// coming up through the roof (a chimney's stack): no rake board or
    /// return there, its trims just end.
    stops: [bool; 2],
    /// The longest stretch of the run it was cut from, by which an
    /// automatic layout gives it a gutter or not.
    longest: f32,
}

/// Where an open run of eaves meets the eave of another speed at an
/// outside corner (`Eaves::beside`): the corner its edge is at (`at`),
/// the plan normal of the upright plane its fascia, drip edge and gutter
/// end on (halfway between the two eaves' ways, so the two runs' boards
/// meet as a picture frame's do: they're one profile) and of the plane
/// its soffit ends on (from the eaves' corner in to the walls' corner,
/// where the two boards of different widths meet), and how far the
/// other eave reaches past its wall (`reach`).
#[derive(Clone, Copy)]
struct Meet {
    at: Vec2,
    frame: Vec2,
    hip: Vec2,
    reach: f32,
}

impl Meet {
    /// `p`, moved along the way `along` onto the frame's mitre plane.
    fn onto(&self, p: Vec2, along: Vec2) -> Vec2 {
        let d = along.dot(self.frame);
        if d.abs() < 1e-4 {
            return p;
        }
        p - along * ((p - self.at).dot(self.frame) / d)
    }
}

/// The planes an open sweep along `points` is cut on: each end's `plane`
/// where it meets another run, square at the other. None when both are
/// square.
fn cut_ends(points: &[Vec2], meets: [Option<Vec2>; 2]) -> Option<[DVec3; 2]> {
    let n = points.len();
    if meets == [None, None] || n < 2 {
        return None;
    }
    let flat = |v: Vec2| DVec3::new(f64::from(v.x), 0.0, f64::from(v.y));
    Some([
        flat(meets[0].unwrap_or(points[1] - points[0])),
        flat(meets[1].unwrap_or(points[n - 1] - points[n - 2])),
    ])
}

impl Eaves<'_> {
    /// The eaves' edge as runs of corners on the plan: one closed loop
    /// round a hip roof, else one run along each stretch of eaves between
    /// gable ends, each with whether it's closed, and for each of its
    /// corners the outward direction of the wall face under it.
    fn runs(&self) -> Vec<Run> {
        let (outer, ends, o) = (self.outer, self.ends, self.overhang);
        let n = outer.len();
        if n < 3 || ends.len() != n {
            return Vec::new();
        }
        // Inward normal of edge `i`, and its way along.
        let along = |i: usize| (outer[(i + 1) % n] - outer[i]).normalize_or_zero();
        let normal = |i: usize| along(i).perp();
        // Where the eaves of edges `i` and `i + 1` meet, out past corner
        // `i + 1`, each reaching its own way out.
        let corner = |i: usize, (reach, next_reach): (f32, f32)| {
            let next = (i + 1) % n;
            outer[next] - velocity((normal(i), reach), (normal(next), next_reach))
        };
        let Some(first_end) = (0..n).find(|&i| ends[i]) else {
            // Round a hip roof: each corner where two eaves meet.
            let loop_: Vec<Vec2> = (0..n).map(|i| corner((i + n - 1) % n, (o, o))).collect();
            return vec![Run {
                points: loop_,
                closed: true,
                meets: [None, None],
                stops: [false; 2],
                longest: 0.0,
            }];
        };
        // How edge `i` (coming in) and `i + 1` meet at their eaves'
        // corner `at`.
        let meet = |i: usize, at: Vec2, reach: f32| {
            let next = (i + 1) % n;
            Meet {
                at,
                frame: (along(i) + along(next)).normalize_or_zero(),
                hip: (at - outer[next]).normalize_or_zero().perp(),
                reach,
            }
        };
        let mut runs = Vec::new();
        let mut run: Vec<Vec2> = Vec::new();
        let mut meets = [None, None];
        for k in 1..=n {
            let i = (first_end + k) % n;
            if ends[i] {
                if run.len() >= 2 {
                    runs.push(Run {
                        points: std::mem::take(&mut run),
                        closed: false,
                        meets,
                        stops: [false; 2],
                        longest: 0.0,
                    });
                }
                run.clear();
                meets = [None, None];
                continue;
            }
            if run.is_empty() {
                let prev = (i + n - 1) % n;
                run.push(match self.beside(prev) {
                    Some(reach) => {
                        let at = corner(prev, (reach, o));
                        meets[0] = Some(meet(prev, at, reach));
                        at
                    }
                    None => outer[i] - normal(i) * o,
                });
            }
            let next = (i + 1) % n;
            run.push(match (ends[next], self.beside(next)) {
                (true, Some(reach)) => {
                    let at = corner(i, (o, reach));
                    meets[1] = Some(meet(i, at, reach));
                    at
                }
                (true, None) => outer[next] - normal(i) * o,
                (false, _) => corner(i, (o, o)),
            });
        }
        runs
    }

    /// [`Eaves::runs`], each cut where it passes through anything coming
    /// up through the roof ([`Eaves::keep_out`]).
    fn kept(&self) -> Vec<Run> {
        let mut kept = Vec::new();
        for run in self.runs() {
            let n = run.points.len();
            let stretches = if run.closed { n } else { n.saturating_sub(1) };
            let longest = (0..stretches)
                .map(|k| run.points[k].distance(run.points[(k + 1) % n]))
                .fold(0.0, f32::max);
            let pieces = super::roof_keep_out::split(&run.points, run.closed, self.keep_out);
            if let [(_, [false, false])] = &pieces[..] {
                kept.push(Run { longest, ..run });
                continue;
            }
            let count = pieces.len();
            for (k, (points, stops)) in pieces.into_iter().enumerate() {
                // Where it still meets another run's eave at the run's own
                // start or end.
                let meets = [
                    run.meets[0].filter(|_| k == 0 && !stops[0]),
                    run.meets[1].filter(|_| k + 1 == count && !stops[1]),
                ];
                kept.push(Run {
                    points,
                    closed: false,
                    meets,
                    stops,
                    longest,
                });
            }
        }
        kept
    }

    /// How far the eave of edge `i` reaches, where it's another run's
    /// ([`Eaves::beside`]).
    fn beside(&self, i: usize) -> Option<f32> {
        self.beside.get(i).copied().flatten()
    }

    /// Whether edge `i` is a gable end (in `ends` and no other run's
    /// eave).
    pub(super) fn gable(&self, i: usize) -> bool {
        self.ends[i] && self.beside(i).is_none()
    }

    /// How far a corner of edge `i`'s eave reaches out past its wall: its
    /// own overhang, or the other run's where that reaches farther.
    pub(super) fn corner_reach(&self, i: usize) -> f32 {
        self.beside(i)
            .map_or(self.overhang, |r| r.max(self.overhang))
    }

    /// The fascia, gutters, downspouts and what's under the eaves that
    /// `roof` asks for, in `out`.
    pub fn blocks(&self, out: &mut Vec<Block>, plan: &Plan, roof: &Roof) {
        if self.overhang <= 0.01 {
            return;
        }
        let trim = super::roof_trim::fascia_look(plan, roof);
        match roof.under_eaves {
            UnderEaves::Boxed => {
                self.soffits(out, plan, &super::roof_trim::soffit_look(plan, roof))
            }
            UnderEaves::Open => self.rafters(
                out,
                &super::roof_trim::dressed(
                    roof,
                    super::roof_trim::TrimPart::Soffit,
                    super::roof_trim::painted(plan),
                ),
            ),
            UnderEaves::Plain => {}
        }
        self.brackets(out, roof);
        if !(roof.fascia || roof.gutters) {
            return;
        }
        // Painted aluminium: a satin paint, not bare shiny metal.
        let metal = super::roof_trim::gutter_look(plan, roof);
        let fascia = sweeps::profile_of(Moulding::Fascia);
        let gutter = gutter_profile();
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let porch_roofs = if self.porch.is_some() {
            Vec::new()
        } else {
            super::porches::roofed(plan)
        };
        let gutter_gaps: Vec<Vec<Vec2>> = porch_roofs
            .iter()
            .filter_map(|porch| porch.gutter_gap())
            .collect();
        for Run {
            points,
            closed,
            meets,
            stops,
            longest,
        } in self.kept()
        {
            // Round the outline as it goes (anticlockwise on the plan),
            // outward is the path's left: the profiles, drawn at its
            // right, are mirrored.
            let how = Sweep {
                closed,
                flip: true,
                ..sweeps::open()
            };
            // Cut where it meets another run's eave, as a frame's corner.
            let framed = |path: &[Vec2]| Sweep {
                ends: cut_ends(path, meets.map(|m| m.map(|m| m.frame))),
                ..how
            };
            // An open run (between gable ends) reaches on past the rake
            // line by the board's whole depth out (its drip lip too), so
            // its fascia's end is flush with the rake board's face and
            // covers the corner between them, and its gutter ends there
            // too.
            let board_out = fascia.iter().fold(0.0_f64, |most, p| most.max(p.x.abs())) as f32;
            // Not where it meets another run: it ends on the mitre there;
            // nor against a chimney: it just ends there.
            let at_rakes = [
                meets[0].is_none() && !stops[0],
                meets[1].is_none() && !stops[1],
            ];
            let reaching = if closed {
                points.clone()
            } else {
                lengthened(&points, board_out, at_rakes)
            };
            if roof.fascia {
                let path: Vec<Vec3> = reaching.iter().map(|&p| lift(p, self.top)).collect();
                let framed_fascia = framed(&reaching);
                out.extend(sweeps::swept(
                    "Fascia",
                    &fascia,
                    &path,
                    &framed_fascia,
                    &trim,
                ));
                // Over its top, in the roof's colour, so the roof's edge
                // overhangs the fascia rather than the white board's top
                // showing past it.
                let drip = drip_edge(self.pitch);
                let look = super::roof_trim::flashing_look(roof);
                if closed {
                    out.extend(sweeps::swept("DripEdge", &drip, &path, &how, &look));
                } else {
                    // An open run's drip edge stops at the rake line, where
                    // the rake board comes down over the roof's edge; only
                    // its part over the fascia (the cap and the lip) runs
                    // on past it with the fascia, so no flange climbs out
                    // through the rake board's foot.
                    let along: Vec<Vec3> = points.iter().map(|&p| lift(p, self.top)).collect();
                    let lip = drip_lip();
                    if meets.iter().all(Option::is_none) {
                        out.extend(sweeps::swept("DripEdge", &drip, &along, &how, &look));
                    } else {
                        // Where it meets another run's eave, its flange up
                        // the roof ends on the hip between the two slopes
                        // (on the other one, it would stand up out of it)
                        // and its cap and lip on the frame's mitre.
                        // A hair short of it, so its end isn't in one plane
                        // with the slabs' mitre there.
                        let mut short = points.clone();
                        let last = short.len() - 1;
                        if meets[0].is_some() {
                            short[0] += (points[1] - points[0]).normalize_or_zero() * HAIR;
                        }
                        if meets[1].is_some() {
                            short[last] +=
                                (points[last - 1] - points[last]).normalize_or_zero() * HAIR;
                        }
                        let hipped = Sweep {
                            ends: cut_ends(&short, meets.map(|m| m.map(|m| m.hip))),
                            ..how
                        };
                        let flange = drip_flange(self.pitch);
                        let short: Vec<Vec3> = short.iter().map(|&p| lift(p, self.top)).collect();
                        out.extend(sweeps::swept("DripEdge", &flange, &short, &hipped, &look));
                        out.extend(sweeps::swept(
                            "DripEdge",
                            &lip,
                            &along,
                            &framed(&points),
                            &look,
                        ));
                    }
                    let (last, end) = (points.len() - 1, reaching.len() - 1);
                    for piece in [[path[0], along[0]], [along[last], path[end]]] {
                        if piece[0].distance(piece[1]) > 1e-4 {
                            out.extend(sweeps::swept("DripEdge", &lip, &piece, &how, &look));
                        }
                    }
                }
            }
            record(|laid| laid.eaves.push((points.clone(), closed, self.top)));
            if !roof.gutters {
                continue;
            }
            let pieces =
                roof.gutter_layout
                    .pieces((&points, longest), closed, &reaching, &plan.by_hand);
            record(|laid| {
                for (corners, _, _) in &pieces {
                    let middles = corners.windows(2).map(|w| (w[0] + w[1]) / 2.0);
                    laid.gutters.extend(middles);
                }
                if let [(corners, true, _)] = &pieces[..] {
                    laid.gutters
                        .push((corners[corners.len() - 1] + corners[0]) / 2.0);
                }
            });
            let run_ends = (points.first().copied(), points.last().copied());
            // Stopped at the sides of a porch roof that rises over it.
            let pieces = gapped(pieces, &gutter_gaps);
            for (points, closed, reaching) in pieces {
                let how = Sweep {
                    closed,
                    flip: true,
                    ..sweeps::open()
                };
                // Where this gutter reaches the run's end at another run's
                // eave, it meets that one's gutter on the mitre.
                let meets = [
                    meets[0].filter(|_| points.first().copied() == run_ends.0),
                    meets[1].filter(|_| points.last().copied() == run_ends.1),
                ];
                // On the fascia's face, its rim a little under the fascia's
                // top.
                let on_fascia = offset(&points, closed, FASCIA);
                let rim = self.top - GUTTER_DROP;
                let mut hung = offset(&reaching, closed, FASCIA);
                if !closed && hung.len() >= 2 {
                    let last = hung.len() - 1;
                    if let Some(meet) = meets[0] {
                        hung[0] = meet.onto(hung[0], (hung[1] - hung[0]).normalize_or_zero());
                    }
                    if let Some(meet) = meets[1] {
                        let along = (hung[last] - hung[last - 1]).normalize_or_zero();
                        hung[last] = meet.onto(hung[last], along);
                    }
                }
                let path: Vec<Vec3> = hung.iter().map(|&p| lift(p, rim)).collect();
                let framed_gutter = Sweep {
                    ends: cut_ends(&hung, meets.map(|m| m.map(|m| m.frame))),
                    ..how
                };
                out.extend(sweeps::swept(
                    "Gutter",
                    &gutter,
                    &path,
                    &framed_gutter,
                    &metal,
                ));
                out.extend(hangers(&hung, closed, rim, &metal));
                // Each open end capped, but where it meets another gutter.
                if !closed && hung.len() >= 2 {
                    let cap = sweeps::hull(&gutter);
                    let last = hung.len() - 1;
                    let open_ends = [
                        (hung[0], hung[1], meets[0].is_none()),
                        (hung[last], hung[last - 1], meets[1].is_none()),
                    ];
                    for (end, toward, _) in open_ends.into_iter().filter(|e| e.2) {
                        let inward = (toward - end).normalize_or_zero();
                        let path = [lift(end, rim), lift(end + inward * CAP, rim)];
                        // Along the run's way, so the profile faces out as
                        // the gutter's does.
                        let path = if end == hung[0] {
                            path
                        } else {
                            [path[1], path[0]]
                        };
                        out.extend(sweeps::swept("GutterCap", &cap, &path, &how, &metal));
                    }
                }
                // Past the walls' corner: the eaves reach on past it by the
                // overhang (where it meets another run's eave, by that
                // one's), the gutter by the fascia too.
                let insides = meets.map(|meet| match self.porch {
                    Some(spouts) => spouts.inset,
                    None => meet.map_or(self.overhang, |m| m.reach) + FASCIA + SPOUT_IN,
                });
                // One downspout where two runs meet: the one coming in to
                // the corner has it.
                let spots = roof.gutter_layout.spots(
                    &on_fascia,
                    closed,
                    insides,
                    meets[0].is_some(),
                    &plan.by_hand,
                );
                for (at, out_dir) in spots {
                    record(|laid| laid.downspouts.push(at));
                    // Under the gutter's middle, out of its bottom straight down
                    // past the fascia's foot, bent back to the wall at 45°
                    // just under the eaves, down it to just over the ground
                    // there (the terrain or a part laid as ground under the
                    // house, else the plan's ground) and kicked out and down
                    // from the wall at 45° over the splash block.
                    let middle = at + out_dir * (GUTTER.0 / 2.0);
                    let back_by = self.porch.map_or(0.0, |spouts| spouts.back);
                    let wall = at - out_dir * (FASCIA + self.overhang - OFF_WALL + back_by);
                    let bottom = rim - GUTTER.1;
                    let under = self.top - FASCIA_DEPTH - UNDER_FASCIA - SPOUT.0 / 2.0;
                    let back = middle.distance(wall);
                    // Over a porch's roof, it stops on that roof.
                    let porch_roof = self
                        .porch
                        .is_none()
                        .then(|| porch_roofs.iter().find_map(|porch| porch.roof_over(wall)))
                        .flatten();
                    let drop = under.min(bottom - 0.3);
                    let head = [
                        lift(middle, bottom + 0.05),
                        lift(middle, drop),
                        lift(wall, drop - back),
                    ];
                    let splash = roof.splash_blocks && porch_roof.is_none();
                    let own = (roof.gutter_layout == GutterLayout::ByHand)
                        .then(|| super::hoppers::own_head_at(&plan.own_heads, at, MARK_REACH))
                        .flatten();
                    let fittings = roof.downspouts.with_own(own);
                    downspout_with(
                        out, plan, &metal, &head, out_dir, porch_roof, splash, &fittings,
                    );
                }
            }
        }
    }
}

impl Eaves<'_> {
    /// Level boards under the eaves, from their edge (the fascia's back)
    /// in to the walls' faces, swept along each run of eaves.
    fn soffits(&self, out: &mut Vec<Block>, plan: &Plan, look: &Look) {
        // In the fascia's groove, but under the slope's underside at the
        // eaves' edge however steep it is.
        let underside = self.base - self.overhang * self.pitch.tan();
        let top = (self.top - SOFFIT_DROP).min(underside - 0.02);
        let (o, t) = (self.overhang as f64, SOFFIT as f64);
        // Drawn at the path's right and mirrored outward (as the fascia
        // is): in from the edge is -X.
        let board = [(0.0, 0.0), (0.0, -t), (-o, -t), (-o, 0.0)].map(|(x, y)| DVec2::new(x, y));
        for Run {
            points,
            closed,
            meets,
            stops,
            ..
        } in self.kept()
        {
            // Where it meets another run's soffit, the two boards (of
            // different widths) end on the line from the eaves' corner in
            // to the walls'.
            let how = Sweep {
                closed,
                flip: true,
                ends: cut_ends(&points, meets.map(|m| m.map(|m| m.hip))),
                ..sweeps::open()
            };
            let path: Vec<Vec3> = points.iter().map(|p| Vec3::new(p.x, top, p.y)).collect();
            out.extend(sweeps::swept("Soffit", &board, &path, &how, look));
            // Vents and service details: its soffit vents.
            super::vents::soffit_vents(out, plan, (&points, closed), top - SOFFIT, self.overhang);
            if closed || points.len() < 2 {
                continue;
            }
            // Each open end (at a gable's rake) closed by an upright board
            // from the soffit's underside up to the slope's underside, the
            // eave's edge back to the wall, so the box doesn't show open
            // under the rake board.
            let last = points.len() - 1;
            // Not against a chimney, which the box runs into.
            let open_ends = [
                (points[0], points[1], meets[0].is_none() && !stops[0]),
                (
                    points[last],
                    points[last - 1],
                    meets[1].is_none() && !stops[1],
                ),
            ];
            for (edge, toward, _) in open_ends.into_iter().filter(|e| e.2) {
                let along = (toward - edge).normalize_or_zero();
                // In from the eaves' edge to the wall: the outline goes
                // anticlockwise, so in is to the run's left.
                let inward = if edge == points[0] {
                    along.perp()
                } else {
                    -along.perp()
                };
                let wall = edge + inward * self.overhang;
                // A hair under the soffit's underside, which it would
                // otherwise lie on.
                let low = top - SOFFIT - RETURN_PROUD;
                // Its back, past the gable: a board along the eave wall's
                // face from the rake line back to the gable wall, from the
                // soffit's underside up to the slope's underside there, so
                // the box closes against the wall instead of the return's
                // edge hanging in the air beside the corner.
                // Each a hair out past the soffit's and lining's ends, so
                // its face isn't in one plane with theirs (flicker).
                let edge = edge - along * RETURN_PROUD;
                let wall = wall - along * RETURN_PROUD;
                // It butts the gable wall's siding or bricks (which run on
                // up under it), not into them.
                let thick = plan.settings.wall_thickness;
                let gable_middle = wall + along * (self.overhang + thick / 2.0) + inward * thick;
                let long = self.overhang - super::gables::reach_under(plan, gable_middle);
                if long > RETURN {
                    let middle = wall + along * (long / 2.0) + inward * (RETURN / 2.0);
                    out.push(Block {
                        name: "EaveReturn",
                        center: Vec3::new(middle.x, (low + self.base) / 2.0, middle.y),
                        rotation: turn(along),
                        size: Vec3::new(long, self.base - low, RETURN),
                        look: look.clone(),
                    });
                }
                let (edge, wall) = (edge + along * (RETURN / 2.0), wall + along * (RETURN / 2.0));
                let high = |at_wall: bool| {
                    if at_wall { self.base } else { underside }
                };
                let corners = [
                    Vec3::new(edge.x, low, edge.y),
                    Vec3::new(wall.x, low, wall.y),
                    Vec3::new(wall.x, high(true), wall.y),
                    Vec3::new(edge.x, high(false), edge.y),
                ];
                for [a, b, c] in [[0, 1, 2], [0, 2, 3]].map(|t| t.map(|k| corners[k])) {
                    for (center, rotation, size) in triangle_wedges(a, b, c, RETURN) {
                        out.push(Block {
                            name: "EaveReturn",
                            center,
                            rotation,
                            size,
                            look: as_wedge(look),
                        });
                    }
                }
            }
        }
    }

    /// Open eaves: a rafter's tail every [`RAFTER_SPACING`] along each
    /// eave, from over the wall's top out to the eaves' edge, its top
    /// against the slope's underside. None within the overhang of a
    /// corner with the next eave, where the slopes meet.
    fn rafters(&self, out: &mut Vec<Block>, look: &Look) {
        let (outer, ends, o) = (self.outer, self.ends, self.overhang);
        let n = outer.len();
        if n < 3 || ends.len() != n {
            return;
        }
        let rise = self.pitch.tan();
        // A rafter's middle line `inwards` in from the walls' faces.
        let middle = self.base - RAFTER.1 / 2.0 * (1.0 + rise * rise).sqrt();
        let at = |p: Vec2, inwards: f32| Vec3::new(p.x, middle + inwards * rise, p.y);
        for i in (0..n).filter(|&i| !ends[i]) {
            let (a, b) = (outer[i], outer[(i + 1) % n]);
            let length = a.distance(b);
            let d = (b - a) / length.max(1e-6);
            let inward = d.perp();
            // Right up to a gable; clear of a corner where it meets
            // another eave, as far as the farther of the two reaches.
            let clear = |j: usize| {
                if self.gable(j) {
                    RAFTER.0
                } else {
                    self.corner_reach(j) + RAFTER.0
                }
            };
            let (from, to) = (clear((i + n - 1) % n), length - clear((i + 1) % n));
            if to < from {
                continue;
            }
            let count = ((to - from) / RAFTER_SPACING).floor() as usize + 1;
            let first = from + (to - from - (count - 1) as f32 * RAFTER_SPACING) / 2.0;
            for k in 0..count {
                let foot = a + d * (first + k as f32 * RAFTER_SPACING);
                // None through a chimney's stack.
                let sides = [-1.0, 1.0].map(|side| d * (side * RAFTER.0 / 2.0));
                if sides.iter().any(|&side| {
                    let (from, to) = (foot + side - inward * o, foot + side + inward * RAFTER_IN);
                    super::roof_keep_out::crosses(from, to, self.keep_out)
                }) {
                    continue;
                }
                let tail = at(foot - inward * o, -o);
                let back = at(foot + inward * RAFTER_IN, RAFTER_IN);
                out.extend(railings::beam("Rafter", back, tail, RAFTER, look));
            }
        }
    }
}

/// A flat roof's fascia: round its edge `over` (anticlockwise), its top
/// at `top`.
/// What's under the eaves is drawn in: painted boards (the soffit, the
/// boards closing its ends and the lining under a roof's slopes), never
/// the roof's covering.
pub(super) fn soffit_look(plan: &Plan) -> Look {
    part(Material::WoodPlanks, plan.settings.trim_color, 0.0)
}

/// A painted board lining under each slab of roof in `out` (the blocks
/// named "Roof"), so its covering (shingles, slate, tiles) never shows
/// from below: not under a gable's rake or the eaves' overhang, nor from
/// inside. Each lines its slab's whole underside, the same shape just
/// under it.
pub(super) fn line_undersides(out: &mut Vec<Block>, look: &Look) {
    let linings: Vec<Block> = out
        .iter()
        .filter(|block| block.name == "Roof")
        .flat_map(|block| match super::roof_slabs::model_slab(block) {
            Some((_, under)) => model_lining(under, look),
            None => lining_under(block, look).into_iter().collect(),
        })
        .collect();
    out.extend(linings);
}

/// The lining under a slab drawn as a model (`roof_slabs.rs`), whose
/// underside is the triangle `under`: a wedge pair just under it, if it
/// lies more flat than upright.
fn model_lining(under: [Vec3; 3], look: &Look) -> Vec<Block> {
    let [a, b, c] = under;
    let mut down = (b - a).cross(c - a).normalize_or_zero();
    if down.y > 0.0 {
        down = -down;
    }
    if down.y > -0.1 {
        return Vec::new();
    }
    let by = down * (LINING_GAP + LINING / 2.0);
    triangle_wedges(a + by, b + by, c + by, LINING)
        .into_iter()
        .map(|(center, rotation, size)| Block {
            name: "RoofLining",
            center,
            rotation,
            size,
            look: as_wedge(look),
        })
        .collect()
}

/// The lining under one slab of roof, if it lies more flat than upright.
fn lining_under(slab: &Block, look: &Look) -> Option<Block> {
    let wedge = matches!(slab.look, Look::Part { wedge: true, .. });
    // A wedge's thickness is across its X (`triangle_wedges`), a box
    // slab's up its Y.
    let (axis, thick) = if wedge {
        (slab.rotation * Vec3::X, slab.size.x)
    } else {
        (slab.rotation * Vec3::Y, slab.size.y)
    };
    let down = if axis.y > 0.0 { -axis } else { axis };
    if down.y > -0.1 {
        return None;
    }
    let mut size = slab.size;
    if wedge {
        size.x = LINING;
    } else {
        size.y = LINING;
    }
    Some(Block {
        name: "RoofLining",
        center: slab.center + down * (thick / 2.0 + LINING_GAP + LINING / 2.0),
        rotation: slab.rotation,
        size,
        look: if wedge { as_wedge(look) } else { look.clone() },
    })
}

pub(super) fn flat_fascia(out: &mut Vec<Block>, plan: &Plan, roof: &Roof, over: &[Vec2], top: f32) {
    let trim = super::roof_trim::fascia_look(plan, roof);
    let path: Vec<Vec3> = over.iter().map(|p| Vec3::new(p.x, top, p.y)).collect();
    let how = Sweep {
        closed: true,
        flip: true,
        ..sweeps::open()
    };
    let fascia = sweeps::profile_of(Moulding::Fascia);
    out.extend(sweeps::swept("Fascia", &fascia, &path, &how, &trim));
}

/// An open run of `points` with its first and last stretches lengthened
/// `by` at the ends that `which` says.
/// Gutter `pieces` (each its points, whether it's closed, and how far it
/// reaches) cut where they pass through any of `gaps` (on the plan,
/// anticlockwise): a porch roof rising over the eave there. A piece left
/// shorter than a hand's width is dropped.
fn gapped(
    pieces: Vec<(Vec<Vec2>, bool, Vec<Vec2>)>,
    gaps: &[Vec<Vec2>],
) -> Vec<(Vec<Vec2>, bool, Vec<Vec2>)> {
    if gaps.is_empty() {
        return pieces;
    }
    let mut kept = Vec::new();
    for (points, closed, reaching) in pieces {
        let cut = super::roof_keep_out::split(&reaching, closed, gaps);
        if let [(_, [false, false])] = &cut[..] {
            kept.push((points, closed, reaching));
            continue;
        }
        for (piece, _) in cut {
            let long: f32 = piece.windows(2).map(|w| w[0].distance(w[1])).sum();
            if long > 0.3 {
                kept.push((piece.clone(), false, piece));
            }
        }
    }
    kept
}

fn lengthened(points: &[Vec2], by: f32, which: [bool; 2]) -> Vec<Vec2> {
    let mut out = points.to_vec();
    let n = out.len();
    if n < 2 {
        return out;
    }
    let start = (out[0] - out[1]).normalize_or_zero();
    let end = (out[n - 1] - out[n - 2]).normalize_or_zero();
    if which[0] {
        out[0] += start * by;
    }
    if which[1] {
        out[n - 1] += end * by;
    }
    out
}

/// `points` (anticlockwise, round to the start if `closed`) moved `by`
/// outward, to their right on the plan, corners where the moved
/// stretches meet.
fn offset(points: &[Vec2], closed: bool, by: f32) -> Vec<Vec2> {
    let n = points.len();
    let stretches = if closed { n } else { n - 1 };
    let normal = |i: usize| (points[(i + 1) % n] - points[i]).normalize_or_zero().perp();
    (0..n)
        .map(|k| {
            let before = if k == 0 && !closed {
                None
            } else {
                Some((k + n - 1) % n)
            };
            let after = (k < stretches).then_some(k);
            match (before, after) {
                (Some(a), Some(b)) => points[k] - velocity((normal(a), 1.0), (normal(b), 1.0)) * by,
                (Some(a), None) => points[k] - normal(a) * by,
                (None, Some(b)) => points[k] - normal(b) * by,
                (None, None) => points[k],
            }
        })
        .collect()
}

/// A K-style gutter's section, drawn at the path's right as the mouldings
/// are (out from the fascia is +X, the rim at 0): a flat back flange up
/// against the fascia (a little over the rim), a flat bottom, the front
/// stepping out in an ogee to its top, and a bead rolled inwards over the
/// trough there. One sheet [`GUTTER_SHEET`] thick, anticlockwise.
fn gutter_profile() -> Vec<DVec2> {
    let (across, down) = (f64::from(GUTTER.0), f64::from(GUTTER.1));
    let h = GUTTER_SHEET / 2.0;
    // The sheet's middle line, from the flange's top round to the bead.
    let line = [
        (h, 0.06),
        (h, -down + h),
        (across * 0.7, -down + h),
        (across * 0.82, -down * 0.73),
        (across * 0.82, -down * 0.47),
        (across * 0.92, -down * 0.33),
        (across - h, -0.1 * down),
        (across - h, 0.0),
        (across - 0.035, 0.03),
        (across - 0.07, 0.01),
    ]
    .map(|(x, y)| DVec2::new(x, y));
    let ring = thickened(&line, h);
    let area: f64 = (0..ring.len())
        .map(|k| ring[k].perp_dot(ring[(k + 1) % ring.len()]))
        .sum();
    if area < 0.0 {
        ring.into_iter().rev().collect()
    } else {
        ring
    }
}

/// A drip edge's section (drawn at the path's right, the roof's edge at
/// its origin, the fascia out to +X under it): a flange up under the
/// roof's top (falling `pitch` radians out; 0.01 under it, so the roof's
/// covering shows over it, as shingles lie over a drip edge), then out
/// over the fascia's top a little proud of the roof's top and past the
/// fascia's face, its lip turned down into the gutter in front of the
/// gutter's back flange. Anticlockwise.
fn drip_edge(pitch: f32) -> Vec<DVec2> {
    let (past, up, down, t) = DRIP;
    let out = f64::from(FASCIA) + past;
    let k = f64::from(pitch).tan();
    let under = 0.01;
    // Where the flange turns up out of the roof, just in from its edge.
    let step = 0.02;
    [
        (-up, up * k - under - t),
        (0.0, -under - t),
        (0.0, 0.0),
        (out - t, 0.0),
        (out - t, -down),
        (out, -down),
        (out, t),
        (0.0, t),
        (-step, step * k - under),
        (-up, up * k - under),
    ]
    .map(|(x, y)| DVec2::new(x, y))
    .to_vec()
}

/// The part of [`drip_edge`] out over the fascia: its cap over the
/// fascia's top and its lip down past the fascia's face, without the
/// flange up the roof. Anticlockwise.
/// The part of [`drip_edge`] up the roof from the fascia's face line:
/// its flange, without the cap and lip. Anticlockwise.
fn drip_flange(pitch: f32) -> Vec<DVec2> {
    let whole = drip_edge(pitch);
    [0, 1, 7, 8, 9].map(|k| whole[k]).to_vec()
}

fn drip_lip() -> Vec<DVec2> {
    let (past, _, down, t) = DRIP;
    let out = f64::from(FASCIA) + past;
    [
        (0.0, 0.0),
        (out - t, 0.0),
        (out - t, -down),
        (out, -down),
        (out, t),
        (0.0, t),
    ]
    .map(|(x, y)| DVec2::new(x, y))
    .to_vec()
}

/// The outline of the open line `line` thickened by `h` each side: its
/// left side along it and its right side back, mitred at each bend.
fn thickened(line: &[DVec2], h: f64) -> Vec<DVec2> {
    let n = line.len();
    let normal = |k: usize| (line[k + 1] - line[k]).normalize_or_zero().perp();
    let side = |k: usize| {
        let (before, after) = (normal(k.saturating_sub(1).min(n - 2)), normal(k.min(n - 2)));
        let both = (before + after).normalize_or_zero();
        // Mitred: as far out as it takes to stay `h` off both sides.
        both * (h / both.dot(after).max(0.3))
    };
    let left = (0..n).map(|k| line[k] + side(k));
    let right: Vec<DVec2> = (0..n).rev().map(|k| line[k] - side(k)).collect();
    left.chain(right).collect()
}

/// Hangers holding a gutter (its back on the fascia along `points`, its
/// rim at `rim`) up: a strap across the trough's top from the fascia to
/// the front lip, every [`HANGER_SPACING`] or less along each stretch,
/// none nearer a stretch's end than half that.
fn hangers(points: &[Vec2], closed: bool, rim: f32, look: &Look) -> Vec<Block> {
    let n = points.len();
    let stretches = if closed { n } else { n.saturating_sub(1) };
    let (wide, thick) = HANGER;
    let mut out = Vec::new();
    for k in 0..stretches {
        let (a, b) = (points[k], points[(k + 1) % n]);
        let length = a.distance(b);
        if length < HANGER_SPACING / 2.0 {
            continue;
        }
        let d = (b - a) / length;
        let outward = -d.perp();
        let count = (length / HANGER_SPACING).ceil().max(1.0);
        for i in 0..count as usize {
            let along = (i as f32 + 0.5) * length / count;
            let at = a + d * along + outward * (GUTTER.0 / 2.0);
            out.push(Block {
                name: "GutterHanger",
                center: Vec3::new(at.x, rim - thick / 2.0, at.y),
                rotation: turn(d),
                size: Vec3::new(wide, thick, GUTTER.0 - 0.02),
                look: look.clone(),
            });
        }
    }
    out
}

/// A downspout from `head` (its path from where it leaves a gutter or a
/// scupper to its last point, on the wall's line `OFF_WALL` off the face
/// whose outward way is `out`) down the wall, then kicked out and down
/// from it at 45° by its foot's elbow, its mouth [`MOUTH`] over the ground
/// there (`Plan::ground_at`, the higher of it under the wall and under the
/// mouth), or over `stop_on` (a porch roof's top) if it's over one, and
/// over a splash block's channel (if `splash`). A rectangular pipe,
/// bent round smoothly; two or three straps hold its run down the wall.
/// Nothing if it's less than 1 from leaving to its foot.
// Kept for the downspouts without a roof's pieces (a shed eave's
// scupper's, coming), as [`downspout_with`] with none.
#[allow(dead_code)]
pub(super) fn downspout(
    out: &mut Vec<Block>,
    plan: &Plan,
    look: &Look,
    head: &[Vec3],
    out_dir: Vec2,
    stop_on: Option<f32>,
    splash: bool,
) {
    downspout_with(
        out,
        plan,
        look,
        head,
        out_dir,
        stop_on,
        splash,
        &super::hoppers::Fittings::default(),
    );
}

/// [`downspout`] with `fittings`' head at the top of its run down the
/// wall (`hoppers.rs`; under a gooseneck, or right at `head`'s one point
/// under a scupper), the pipe going into its top and on down from its
/// foot, and its straps drawn as their model. A run too short for the
/// head has none.
#[allow(clippy::too_many_arguments)]
pub(super) fn downspout_with(
    out: &mut Vec<Block>,
    plan: &Plan,
    look: &Look,
    head: &[Vec3],
    out_dir: Vec2,
    stop_on: Option<f32>,
    splash: bool,
    fittings: &super::hoppers::Fittings,
) {
    let Some(&last) = head.last() else {
        return;
    };
    let wall = Vec2::new(last.x, last.z);
    let mouth = wall + out_dir * KICK;
    let low = match stop_on {
        Some(top) => top + MOUTH,
        None => plan.ground_at(wall).max(plan.ground_at(mouth)) + MOUTH,
    };
    let foot = low + KICK;
    if last.y < foot + 1.0 {
        return;
    }
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let path: Vec<Vec3> = head
        .iter()
        .copied()
        .chain([lift(wall, foot), lift(mouth, low)])
        .collect();
    // The whole pipe bends in one upright plane, across the wall: its
    // profile is carried square to that plane's sideways, so it can't turn
    // over where it goes down straight (with `up` overhead, the
    // straight-down stretch between a bend in and a bend out had no
    // sideways of its own, and the pipe pinched to a point there). So the
    // profile's Y is along the wall (the pipe's width) and its X in the
    // plane it bends in (its depth, out from the wall), as a rectangular
    // downspout's elbows bend.
    let along_wall = out_dir.perp();
    let how = Sweep {
        up: glam::DVec3::new(f64::from(along_wall.x), 0.0, f64::from(along_wall.y)),
        joins: Joins::Round { radius: BEND },
        ..sweeps::open()
    };
    // Downspout heads: room for the head over the foot's elbow, else none.
    let mut fittings = fittings.clone();
    if let Some(tall) = fittings.head_height() {
        let top = if head.len() > 1 {
            last.y - 0.35
        } else {
            last.y
        };
        if top - tall < foot + 0.6 {
            fittings.head = super::hoppers::Head::None;
        }
    }
    let face = wall - out_dir * OFF_WALL;
    let fitted = super::hoppers::fit(&fittings, &path, head.len(), face, out_dir, look);
    for pipe in [&fitted.above, &fitted.below] {
        if pipe.len() >= 2 {
            out.extend(sweeps::swept(
                "Downspout",
                &spout_profile(),
                pipe,
                &how,
                look,
            ));
        }
    }
    out.extend(fitted.head);
    // The run below the head, moved out to a head model's outlet: its
    // straps reach back to the wall from it.
    let run = wall + fitted.shift;
    let stand_off = OFF_WALL + fitted.shift.dot(out_dir);
    let straps = straps(
        run,
        out_dir,
        stand_off,
        (foot + 0.5, fitted.straps_up_to),
        look,
    );
    match &fittings.strap {
        Some(model) => out.extend(
            straps
                .into_iter()
                .map(|strap| super::hoppers::strap_model(strap, model, stand_off - OFF_WALL)),
        ),
        None => out.extend(straps),
    }
    if splash {
        out.extend(splash_block(plan, run - out_dir * stand_off, out_dir));
    }
}

/// A rectangular downspout's section ([`SPOUT`]), its corners a little
/// round, anticlockwise round its middle: X its depth, Y its width.
fn spout_profile() -> Vec<DVec2> {
    let (half_x, half_y) = (f64::from(SPOUT.1) / 2.0, f64::from(SPOUT.0) / 2.0);
    let round = 0.02;
    let mut points = Vec::new();
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        let corner = DVec2::new(sx * (half_x - round), sy * (half_y - round));
        // Each corner a quarter circle, from the way of the last side to
        // the next.
        let start = std::f64::consts::FRAC_PI_2 * (k as f64 - 1.0);
        for step in 0..=2 {
            let a = start + std::f64::consts::FRAC_PI_4 * f64::from(step);
            points.push(corner + DVec2::new(a.cos(), a.sin()) * round);
        }
    }
    points
}

/// Straps holding a downspout (its middle at `wall` on the plan, `off` out
/// from the wall's face along `out`) to the wall along its straight run from `low` to
/// `high`: two, or three on a run over 6 units, evenly up it. Each is a
/// band round the pipe's front, from the wall's face to just past the
/// pipe.
fn straps(wall: Vec2, out: Vec2, off: f32, (low, high): (f32, f32), look: &Look) -> Vec<Block> {
    let run = high - low;
    if run < 0.5 {
        return Vec::new();
    }
    let count = if run > 6.0 { 3 } else { 2 };
    let (tall, past) = STRAP;
    // From the wall's face out to just past the pipe's front.
    let (back, front) = (-off, SPOUT.1 / 2.0 + past);
    let middle = wall + out * ((back + front) / 2.0);
    (0..count)
        .map(|k| {
            let y = low + run * (k as f32 + 0.5) / count as f32;
            Block {
                name: "DownspoutStrap",
                center: Vec3::new(middle.x, y, middle.y),
                rotation: turn(out.perp()),
                size: Vec3::new(SPOUT.0 + 2.0 * past, tall, front - back),
                look: look.clone(),
            }
        })
        .collect()
}

/// A concrete splash block under a downspout's mouth, on the ground from
/// `face` (the wall's face under the downspout) out along `out`, its
/// middle under the pipe's line: a trough, its channel between two raised
/// sides closed at the wall's end and open at the far one, tilted with
/// the ground under its ends and sunk into it a little. Its trough
/// (`SplashBlock`) and the end closing it (`SplashBlockEnd`).
fn splash_block(plan: &Plan, face: Vec2, out: Vec2) -> Vec<Block> {
    let (width, length, thick) = SPLASH;
    let near = face + out * 0.05;
    let far = near + out * length;
    let (low, high) = (plan.ground_at(near), plan.ground_at(far));
    // On the channel's floor, `along` (0 to 1) out from the wall's end.
    let floor = |along: f32| {
        let p = near + out * (length * along);
        Vec3::new(p.x, low + (high - low) * along + thick - SPLASH_SUNK, p.y)
    };
    let (w, t) = (f64::from(width) / 2.0, f64::from(thick));
    let (side, tall) = (f64::from(SPLASH_SIDES.0), f64::from(SPLASH_SIDES.1));
    // Across the trough, its channel's floor at 0, anticlockwise.
    let trough = [
        (-w, -t),
        (w, -t),
        (w, tall),
        (w - side, tall),
        (w - side, 0.0),
        (side - w, 0.0),
        (side - w, tall),
        (-w, tall),
    ]
    .map(|(x, y)| DVec2::new(x, y));
    let end = [(-w, -t), (w, -t), (w, tall), (-w, tall)].map(|(x, y)| DVec2::new(x, y));
    let back = SPLASH_BACK / length;
    let look = part(Material::Concrete, Color3::new(0.62, 0.62, 0.6), 0.0);
    let how = sweeps::open();
    [
        sweeps::swept(
            "SplashBlock",
            &trough,
            &[floor(back), floor(1.0)],
            &how,
            &look,
        ),
        sweeps::swept(
            "SplashBlockEnd",
            &end,
            &[floor(0.0), floor(back)],
            &how,
            &look,
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// How a roof's gutters and downspouts are laid out (`PlanRoofGutterLayout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GutterLayout {
    /// As a builder would: a gutter on each run of eaves long enough to
    /// need one (none on a small roof's), and a downspout for every
    /// [`SPOUT_SPAN`] of it, at the run's ends and corners first.
    Automatic,
    /// As houses saved before the layout was a choice: a gutter on every
    /// run of eaves and a downspout at both ends of each (and at every
    /// outside corner round a hip roof).
    AtEveryEnd,
    /// Placed by hand: a gutter on each eave with a PlanGutter by it, a
    /// downspout under it by each PlanDownspout ([`ByHand`]).
    ByHand,
}

/// Gutters and downspouts placed by hand on a plan (PlanGutter and
/// PlanDownspout), each with its point on the plan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ByHand {
    pub gutters: Vec<(InstanceId, Vec2)>,
    pub downspouts: Vec<(InstanceId, Vec2)>,
}

/// Where a roof's eaves, gutters and downspouts are on the plan, as
/// [`laid_out`] finds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidOut {
    /// Each run of eaves' corners, whether it's closed, and how high its
    /// edge's top is on the plan.
    pub eaves: Vec<(Vec<Vec2>, bool, f32)>,
    /// The middle of each stretch of eaves with a gutter.
    pub gutters: Vec<Vec2>,
    /// Each downspout's spot under its gutter.
    pub downspouts: Vec<Vec2>,
}

thread_local! {
    /// While [`laid_out`] runs: what `Eaves::blocks` lays out.
    static LAID_OUT: std::cell::RefCell<Option<LaidOut>> =
        const { std::cell::RefCell::new(None) };
}

fn record(add: impl FnOnce(&mut LaidOut)) {
    LAID_OUT.with(|laid| {
        if let Some(laid) = laid.borrow_mut().as_mut() {
            add(laid);
        }
    });
}

/// What `make` lays out along the eaves it makes (by `Eaves::blocks`,
/// the same as the house gets), for the editor to start placing them by
/// hand from, and to find the eave under a click.
pub(super) fn laid_out(make: impl FnOnce()) -> LaidOut {
    LAID_OUT.with(|laid| *laid.borrow_mut() = Some(LaidOut::default()));
    make();
    LAID_OUT
        .with(|laid| laid.borrow_mut().take())
        .unwrap_or_default()
}

/// How far from an eave (on the plan) a PlanGutter or PlanDownspout may
/// be and still be on it: 6 units, about 2 m.
pub const MARK_REACH: f32 = 6.0;

/// The longest stretch of eaves a run needs before it gets a gutter
/// (Automatic): 18 units, about 6 m. Shorter runs (a bay's, a small
/// porch's, a wing's narrow end) drip as they are.
pub const SHORT_RUN: f32 = 18.0;
/// How much gutter one downspout drains (Automatic): 34 units, about
/// 12 m.
pub const SPOUT_SPAN: f32 = 34.0;

impl GutterLayout {
    pub const ALL: [GutterLayout; 3] = [
        GutterLayout::Automatic,
        GutterLayout::AtEveryEnd,
        GutterLayout::ByHand,
    ];

    /// Its name, as `PlanRoofGutterLayout` has it.
    pub fn name(self) -> &'static str {
        match self {
            GutterLayout::Automatic => "Automatic",
            GutterLayout::AtEveryEnd => "AtEveryEnd",
            GutterLayout::ByHand => "ByHand",
        }
    }

    pub(crate) fn of(value: Option<&axcenity_core::Value>) -> GutterLayout {
        match value {
            Some(axcenity_core::Value::EnumItem(item)) => GutterLayout::ALL
                .into_iter()
                .find(|layout| layout.name() == item.item)
                .unwrap_or(GutterLayout::Automatic),
            _ => GutterLayout::Automatic,
        }
    }

    /// Whether a run of eaves whose longest stretch is `longest` (of the
    /// whole run, before it was cut at a chimney) gets a gutter.
    fn guttered(self, longest: f32) -> bool {
        match self {
            GutterLayout::AtEveryEnd | GutterLayout::ByHand => true,
            GutterLayout::Automatic => longest >= SHORT_RUN,
        }
    }

    /// The gutters along the run of eaves `points` (round to the start if
    /// `closed`; `reaching` is it lengthened past its rakes): each one's
    /// eave corners, whether it's closed, and its corners lengthened where
    /// it ends at a rake. All of it or none (by `longest`, the longest
    /// stretch of the whole run it was cut from), unless placed by hand, where
    /// it's each stretch of eaves with a PlanGutter by it, side by side
    /// ones in one gutter.
    fn pieces(
        self,
        (points, longest): (&[Vec2], f32),
        closed: bool,
        reaching: &[Vec2],
        by_hand: &ByHand,
    ) -> Vec<(Vec<Vec2>, bool, Vec<Vec2>)> {
        if self != GutterLayout::ByHand {
            return if self.guttered(longest) {
                vec![(points.to_vec(), closed, reaching.to_vec())]
            } else {
                Vec::new()
            };
        }
        let n = points.len();
        let stretches = if closed { n } else { n.saturating_sub(1) };
        let mut on = vec![false; stretches];
        for &(_, at) in &by_hand.gutters {
            if let Some((k, distance)) = nearest_stretch(points, closed, at)
                && distance <= MARK_REACH
            {
                on[k] = true;
            }
        }
        if on.iter().all(|&o| o) && closed {
            return vec![(points.to_vec(), true, reaching.to_vec())];
        }
        // Round a closed run, start after a stretch with none.
        let start = if closed {
            on.iter().position(|&o| !o).map_or(0, |k| k + 1)
        } else {
            0
        };
        let mut pieces = Vec::new();
        let mut piece: Vec<usize> = Vec::new();
        for step in 0..=stretches {
            let k = (start + step) % stretches.max(1);
            if step < stretches && on[k] {
                piece.push(k);
                continue;
            }
            if let (Some(&first), Some(&last)) = (piece.first(), piece.last()) {
                let corners: Vec<Vec2> = std::iter::once(first)
                    .chain(piece.iter().map(|&k| (k + 1) % n))
                    .map(|k| points[k])
                    .collect();
                // Out to the rake board's face where it ends at a rake.
                let mut long = corners.clone();
                if !closed && first == 0 {
                    long[0] = reaching[0];
                }
                if !closed && last == stretches - 1 {
                    let end = long.len() - 1;
                    long[end] = reaching[reaching.len() - 1];
                }
                pieces.push((corners, false, long));
            }
            piece.clear();
        }
        pieces
    }

    /// Where the downspouts go along a gutter `points` (on the fascia's
    /// face), each `inside` in from its end or corner, with the outward
    /// direction there: placed by hand, under each PlanDownspout by it.
    ///
    /// `inside` is each end's of an open gutter (a closed one's is the
    /// first); one that `meets` another run's gutter at its start has no
    /// downspout there, the other run having one at its end.
    fn spots(
        self,
        points: &[Vec2],
        closed: bool,
        inside: [f32; 2],
        meets: bool,
        by_hand: &ByHand,
    ) -> Vec<(Vec2, Vec2)> {
        if self == GutterLayout::ByHand {
            return by_hand
                .downspouts
                .iter()
                .filter_map(|&(_, at)| spot_by(points, closed, inside[0], at))
                .collect();
        }
        let every = spout_spots(points, closed, inside);
        let spots = self.spread(points, closed, every);
        if closed || !meets {
            return spots;
        }
        let first = spout_spots(points, closed, inside).first().copied();
        spots.into_iter().filter(|&s| Some(s) != first).collect()
    }

    /// Of the downspouts that could go along `points` (`every`: one at
    /// each end of an open gutter, past each outside corner of a closed
    /// one), as many as its length needs.
    fn spread(self, points: &[Vec2], closed: bool, every: Vec<(Vec2, Vec2)>) -> Vec<(Vec2, Vec2)> {
        if self == GutterLayout::AtEveryEnd || every.is_empty() {
            return every;
        }
        let n = points.len();
        let stretches = if closed { n } else { n.saturating_sub(1) };
        let length: f32 = (0..stretches)
            .map(|k| points[k].distance(points[(k + 1) % n]))
            .sum();
        let wanted = ((length / SPOUT_SPAN).ceil() as usize).max(1);
        if !closed {
            return match wanted {
                // Drained at its far end.
                1 => vec![every[1]],
                2 => every,
                _ => {
                    // Both ends, and the rest evenly between them.
                    let mut spots = vec![every[0]];
                    spots.extend(
                        (1..wanted - 1)
                            .map(|i| point_along(points, length * i as f32 / (wanted - 1) as f32)),
                    );
                    spots.push(every[1]);
                    spots
                }
            };
        }
        // Round a hip roof: as many of its outside corners as it needs,
        // spread evenly round it.
        if wanted >= every.len() {
            return every;
        }
        (0..wanted)
            .map(|i| every[i * every.len() / wanted])
            .collect()
    }
}

/// The stretch of the line `points` (round to the start if `closed`)
/// nearest `at`, and how far it is.
pub fn nearest_stretch(points: &[Vec2], closed: bool, at: Vec2) -> Option<(usize, f32)> {
    let n = points.len();
    let stretches = if closed { n } else { n.saturating_sub(1) };
    (0..stretches)
        .map(|k| (k, distance_to_segment(at, points[k], points[(k + 1) % n])))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = if d.length_squared() > 1e-12 {
        ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + d * t)
}

/// A downspout placed by hand at `at`: under the gutter `points` where
/// it's nearest, kept `inside` in from an open gutter's ends, if `at` is
/// within [`MARK_REACH`] of it, with the outward direction there.
fn spot_by(points: &[Vec2], closed: bool, inside: f32, at: Vec2) -> Option<(Vec2, Vec2)> {
    let (k, distance) = nearest_stretch(points, closed, at)?;
    if distance > MARK_REACH {
        return None;
    }
    let n = points.len();
    let (a, b) = (points[k], points[(k + 1) % n]);
    let d = (b - a).normalize_or_zero();
    // How far along the gutter it is.
    let before: f32 = (0..k).map(|j| points[j].distance(points[j + 1])).sum();
    let along = before + (at - a).dot(d).clamp(0.0, a.distance(b));
    if closed {
        return Some((a + d * (along - before), -d.perp()));
    }
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let along = if length > 2.0 * inside {
        along.clamp(inside, length - inside)
    } else {
        length / 2.0
    };
    Some(point_along(points, along))
}

/// The point `at` along the open line `points` and the outward direction
/// there (to the line's right, as `spout_spots`).
fn point_along(points: &[Vec2], mut at: f32) -> (Vec2, Vec2) {
    for pair in points.windows(2) {
        let length = pair[0].distance(pair[1]);
        let d = (pair[1] - pair[0]).normalize_or_zero();
        if at <= length || pair[1] == points[points.len() - 1] {
            return (pair[0] + d * at.min(length), -d.perp());
        }
        at -= length;
    }
    (points[0], Vec2::ZERO)
}

/// Where a run of gutter (on the fascia's face, `points`) has its
/// downspouts, with the outward way there: `inside` in from each end of
/// an open run, and past each outside corner of a closed one.
fn spout_spots(points: &[Vec2], closed: bool, inside: [f32; 2]) -> Vec<(Vec2, Vec2)> {
    let n = points.len();
    let outward = |a: Vec2, b: Vec2| -(b - a).normalize_or_zero().perp();
    if !closed {
        if n < 2 {
            return Vec::new();
        }
        let (a, b) = (points[0], points[1]);
        let (y, z) = (points[n - 2], points[n - 1]);
        let first = a + (b - a).normalize_or_zero() * inside[0].min(a.distance(b) / 2.0);
        let last = z + (y - z).normalize_or_zero() * inside[1].min(y.distance(z) / 2.0);
        return vec![(first, outward(a, b)), (last, outward(y, z))];
    }
    (0..n)
        .filter_map(|k| {
            let inside = inside[0];
            let (prev, here, next) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
            // Turning left going round anticlockwise: an outside corner.
            if (here - prev).perp_dot(next - here) <= 1e-4 {
                return None;
            }
            let along = (next - here).normalize_or_zero();
            let at = here + along * inside.min(here.distance(next) / 2.0);
            Some((at, outward(here, next)))
        })
        .collect()
}
