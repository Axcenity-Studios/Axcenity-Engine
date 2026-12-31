//! The Draw Road tool in the Scene View (`docs/architecture/splines.md`,
//! Drawing roads): click points on the ground for a road, path or trail
//! through them. With the Roads panel's Lay as you go (on by default)
//! each leg is laid as soon as its end is clicked, and drawing carries on
//! from there until a click on another road joins it, a double-click,
//! Enter or Escape; with it off, the whole road is laid on Enter (or a
//! double-click on the last point). The app makes the Spline, its points
//! and the TerrainPath, and shapes the ground under it, each leg one undo
//! step (`app/roads.rs`).
//!
//! Like the Angular tool, each turn snaps to whole steps of the Rotate
//! snap (15° unless it's set otherwise; the first leg's heading snaps
//! too), and Shift draws freely. While drawing, the leg's length shows at
//! the mouse and its angle to the leg before is drawn at the last point
//! as an arc on the ground (`angle_arc.rs`, as floor plan walls draw
//! theirs), and a typed length places
//! the next point that far along the snapped heading on Enter (`12<90`
//! at an angle to the leg before), as a floor plan wall's does
//! (`typed_line.rs`: it starts only with a digit, so the camera's W, A, S
//! and D keys still fly). Backspace takes the last point
//! back; Escape forgets the road, or puts the tool away when there's
//! none. Alt-drag still orbits.
//!
//! The card at the mouse shows the next leg's length (in the unit chosen
//! in Settings) and its slope. A leg steeper than the kind of
//! road allows, or turning more sharply than [`SHARPEST_TURN`], is drawn
//! red with the reason on the card, and a click there puts no point. So
//! is one whose curve bends tighter than the road is wide, crosses the
//! road's own line or runs along inside another road ([`shape_blocked`],
//! by the shape check every road tool shares).
//! A railway curving tighter than its line speed lets it is blocked too
//! (`procedural::rail::cant`), measured on the smooth line its Spline
//! will take through the last points and the mouse.
//!
//! The Roads panel picks how it draws (`road_draw.rs`): a line of clicks,
//! curves (a click for where each stretch bends towards, then one for its
//! end), freehand (drag; letting go finishes) or a grid of streets
//! between two corners. The next point snaps to a road's end, then its
//! middle (a junction in one click), then a nearby road's heading, then
//! whole turns, each as the panel's Snap to boxes allow.

use axcenity_core::{ClassName, World};
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui::{self, Color32, Stroke};

use super::road_draw::{self, DrawMode, NearbyRoad, RoadSnaps, Snapped};
use super::typed_line::{self, TypedLine};
use crate::screen::Screen;

/// The road being drawn: its line and its strip's edges, in the blue of
/// every ghost of what a tool would make (`ghost::FITS`), its 3D ghost
/// under them (`app/road_ghost.rs`).
const LINE_COLOR: Color32 = super::ghost::FITS;
const EDGE_COLOR: Color32 = Color32::from_rgba_premultiplied(46, 107, 166, 166);
/// The road being drawn where its next leg can't go (`ghost::BLOCKED`).
const BLOCKED_COLOR: Color32 = super::ghost::BLOCKED;
const BLOCKED_EDGE: Color32 = Color32::from_rgba_premultiplied(170, 40, 34, 170);
/// Turns snap to this many degrees when the Rotate snap is off.
const TURN_STEP: f32 = 15.0;
/// The sharpest turn a road may make at a point, in degrees: sharper, its
/// strip folds over itself.
pub const SHARPEST_TURN: f32 = 90.0;

/// What the kind of road being drawn allows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadLimits {
    /// How wide its strip is drawn (units): the road, curbs and sidewalks.
    pub width: f32,
    /// The steepest a leg may climb, rise over run (0.1 is 10%).
    pub steepest: f32,
    /// The tightest a railway may curve (radius, units), from the speed
    /// it's laid for; 0 for any other kind.
    pub tightest: f32,
}

/// Why the next leg can't go where the mouse is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blocked {
    /// Climbing `slope` (rise over run), more than `most`.
    Steep { slope: f32, most: f32 },
    /// Turning `turn` degrees from the leg before, more than `most`.
    Sharp { turn: f32, most: f32 },
    /// Bending round `radius` units, tighter than `least`: the road's
    /// inner edge would fold over itself.
    Tight { radius: f32, least: f32 },
    /// Crossing its own line.
    CrossesItself,
    /// Running along inside another road.
    RunsAlong,
    /// Meeting another road `angle` degrees from its heading, less than
    /// `least`: too shallow for a junction.
    SharpMeeting { angle: f32, least: f32 },
    /// A railway curving round `radius` units, tighter than its line
    /// speed lets it (`most`).
    TightForSpeed { radius: f32, most: f32 },
    /// Passing over or under another road (or itself) `have` units from
    /// it: too far to join it, too close to pass with `need` between.
    Clearance { have: f32, need: f32 },
    /// Past the edge of the ground: nothing under the point (no terrain
    /// or part), so the road would hang in the air there.
    NothingUnder,
    /// A click nearer the last point than a leg can be (half the road's
    /// width, `least` units): placing it would fold the road on itself.
    /// Until 2026-12-30 such a click was dropped without a word, and from
    /// far off two clicks along a road can land that close.
    TooShort { least: f32 },
    /// A click with nothing under the pointer (the sky).
    NothingThere,
}

impl Blocked {
    /// What the card says, in the editor's language.
    pub fn text(self) -> String {
        match self {
            Blocked::Steep { slope, most } => axcenity_locale::tr_args(
                "Too steep: {slope}, the most is {most}",
                &[("slope", &percent(slope)), ("most", &percent(most))],
            ),
            Blocked::Sharp { turn, most } => axcenity_locale::tr_args(
                "Too sharp: a {turn} turn, the most is {most}",
                &[
                    ("turn", &format!("{turn:.0}°")),
                    ("most", &format!("{most:.0}°")),
                ],
            ),
            Blocked::TightForSpeed { radius, most } => {
                let said = axcenity_locale::tr_args(
                    "Too tight for its line speed: a {radius} curve, the tightest is {most}",
                    &[
                        ("radius", &format!("{:.0} m", radius * 0.35)),
                        ("most", &format!("{:.0} m", most * 0.35)),
                    ],
                );
                // And the speed that curve suits, as a slower line may take it.
                let suits = axcenity_procedural::rail::fastest_for(f64::from(radius) * 0.35);
                if suits > 0.0 {
                    format!(
                        "{said}. {}",
                        axcenity_locale::tr_args(
                            "It suits {speed} km/h.",
                            &[("speed", &suits)]
                        )
                    )
                } else {
                    said
                }
            }
            // In plain words, with a round number (the coordinator,
            // 2026-12-29: "a bend 11.004 round" means nothing to a beginner).
            Blocked::Tight { least, .. } => axcenity_locale::tr_args(
                "The road can't bend tighter than {least} here",
                &[("least", &whole(f64::from(least)))],
            ),
            Blocked::CrossesItself => axcenity_locale::tr("Crosses itself").to_owned(),
            Blocked::RunsAlong => axcenity_locale::tr("Runs along inside another road").to_owned(),
            Blocked::SharpMeeting { angle, least } => axcenity_locale::tr_args(
                "Meets a road too shallowly: {angle}, the least is {least}",
                &[
                    ("angle", &format!("{angle:.0}°")),
                    ("least", &format!("{least:.0}°")),
                ],
            ),
            Blocked::Clearance { have, need } => axcenity_locale::tr_args(
                "Too close to another road: {have} apart, needs {need}",
                &[
                    ("have", &tenths(f64::from(have))),
                    ("need", &tenths(f64::from(need))),
                ],
            ),
            Blocked::NothingUnder => {
                axcenity_locale::tr("There's no ground under it").to_owned()
            }
            Blocked::TooShort { least } => axcenity_locale::tr_args(
                "It's too close to the last point: a leg needs at least {least}",
                &[("least", &whole(f64::from(least)))],
            ),
            Blocked::NothingThere => {
                axcenity_locale::tr("There's nothing under the pointer: click on the ground")
                    .to_owned()
            }
        }
    }
}

/// `units` (a length in world units) as a round number a beginner reads at
/// a glance: whole feet with feet or inches chosen, else whole metres
/// (`6 m`), as plain units mean nothing on their own.
fn whole(units: f64) -> String {
    use axcenity_core::units::{LengthUnit, METRES_PER_UNIT};
    let metres = units * METRES_PER_UNIT;
    match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Inches | LengthUnit::Feet | LengthUnit::FeetAndInches => {
            format!("{:.0} ft", metres / 0.3048)
        }
        _ => format!("{metres:.0} m"),
    }
}

/// `units` (a length in world units) in the chosen unit, to a tenth of
/// one: `2.8 m`, not `2.796 m`, as a card has no room for more. With
/// plain Units chosen, metres, as `whole` does: the second town block
/// walk (2026-12-30) read a bridge's clearance as a bare "20.5".
fn tenths(units: f64) -> String {
    use axcenity_core::units::LengthUnit;
    let unit = match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units => LengthUnit::Metres,
        unit => unit,
    };
    let step = unit.in_units();
    axcenity_core::units::format_length((units / step * 10.0).round() / 10.0 * step, unit)
}

impl Blocked {
    /// What the shared shape check (`procedural::road_shape`) found, as
    /// the card says it.
    pub fn of_shape(reason: axcenity_procedural::road_shape::ShapeReason) -> Self {
        use axcenity_procedural::road_shape::ShapeReason;
        match reason {
            ShapeReason::Steep { slope, most } => Blocked::Steep { slope, most },
            ShapeReason::Tight { radius, least } => Blocked::Tight { radius, least },
            ShapeReason::CrossesItself => Blocked::CrossesItself,
            ShapeReason::RunsAlong => Blocked::RunsAlong,
            ShapeReason::SharpMeeting { angle, least } => Blocked::SharpMeeting { angle, least },
            ShapeReason::Clearance { have, need } => Blocked::Clearance { have, need },
        }
    }
}

/// A slope (rise over run) as a whole percent: `8%`.
fn percent(slope: f32) -> String {
    format!("{:.0}%", slope.abs() * 100.0)
}

/// A slope (rise over run, up positive) as the card shows it: `8% up
/// (1:12)`, or `Level`.
pub fn slope_text(slope: f32) -> String {
    if slope.abs() < 0.005 {
        return axcenity_locale::tr("Level").to_owned();
    }
    let ratio = format!("1:{:.0}", (1.0 / slope.abs()).max(1.0));
    let much = percent(slope);
    let fill: [(&str, &dyn std::fmt::Display); 2] = [("percent", &much), ("ratio", &ratio)];
    if slope > 0.0 {
        axcenity_locale::tr_args("Slope {percent} up ({ratio})", &fill)
    } else {
        axcenity_locale::tr_args("Slope {percent} down ({ratio})", &fill)
    }
}

/// Whether `next` is too near the `last` point for a leg (closer than
/// half the road is wide, across the ground).
pub fn too_close(last: Vec3, next: Vec3, limits: RoadLimits) -> bool {
    Vec2::new(next.x - last.x, next.z - last.z).length() < (limits.width * 0.5).max(1e-3)
}

/// Where a click at `at` just past a track's `end` (nearer than a leg may
/// be) puts the next point: the shortest leg on from the end, towards the
/// click, or along the way the track went (`way`) when it's on the end.
fn past_the_end(end: Vec3, way: Vec3, at: Vec3, limits: RoadLimits) -> Vec3 {
    let to = Vec2::new(at.x - end.x, at.z - end.z);
    let along = Vec2::new(way.x, way.z);
    let towards = if to.length() > 0.5 { to } else { along }.normalize_or_zero();
    let reach = (limits.width * 0.5).max(1e-3) + 0.01;
    let spot = Vec2::new(end.x, end.z) + towards * reach;
    // At the click's height: it's beside the end, on what's under it.
    Vec3::new(spot.x, at.y, spot.y)
}

/// The climb from `a` to `b`, rise over run (up positive).
pub fn slope(a: Vec3, b: Vec3) -> f32 {
    let run = Vec2::new(b.x - a.x, b.z - a.z).length();
    if run < 1e-3 { 0.0 } else { (b.y - a.y) / run }
}

/// Why a leg from the last of `points` to `next` can't be drawn, if it
/// can't. A leg shorter than half the road is wide isn't judged: the
/// mouse is by the last point, where a small rise reads as a steep climb
/// (and a click there places nothing, [`too_close`]).
pub fn blocked(points: &[Vec3], next: Vec3, limits: RoadLimits) -> Option<Blocked> {
    let &last = points.last()?;
    if too_close(last, next, limits) {
        return None;
    }
    let climb = slope(last, next);
    if climb.abs() > limits.steepest + 1e-4 {
        return Some(Blocked::Steep {
            slope: climb,
            most: limits.steepest,
        });
    }
    if let [.., a, b] = points {
        let before = Vec2::new(b.x - a.x, b.z - a.z);
        let after = Vec2::new(next.x - b.x, next.z - b.z);
        if before.length() > 1e-3 {
            let turn = before.angle_to(after).to_degrees().abs();
            if turn > SHARPEST_TURN + 0.01 {
                return Some(Blocked::Sharp {
                    turn,
                    most: SHARPEST_TURN,
                });
            }
        }
    }
    if limits.tightest > 0.0
        && let Some(radius) = tightest_curve(points, next)
        && radius < limits.tightest * 0.98
    {
        return Some(Blocked::TightForSpeed {
            radius,
            most: limits.tightest,
        });
    }
    None
}

/// The tightest radius (units) the smooth line through the last few of
/// `points` and on to `next` bends at, as a path's Spline curves through
/// them, or `None` where it runs straight.
fn tightest_curve(points: &[Vec3], next: Vec3) -> Option<f32> {
    use axcenity_core::{
        Vector3,
        spline::{ControlPoint, SplineCurve},
    };
    let from = points.len().saturating_sub(3);
    let controls: Vec<ControlPoint> = points[from..]
        .iter()
        .chain([&next])
        .map(|p| ControlPoint::at(Vector3::new(p.x, p.y, p.z)))
        .collect();
    if controls.len() < 3 {
        return None;
    }
    let curve = SplineCurve::new(&controls, false)?;
    let line: Vec<axcenity_render::glam::DVec3> = curve
        .polyline(1.0)
        .into_iter()
        .map(|p| axcenity_render::glam::DVec3::new(f64::from(p.x), f64::from(p.y), f64::from(p.z)))
        .collect();
    axcenity_procedural::rail::tightest_bend(&line).map(|r| r as f32)
}

/// Why the road through `points` and on through `ahead` can't be built
/// where `ahead` goes, by the shape check every road tool shares
/// (`procedural::road_shape`), on the curve the road will follow: a bend
/// tighter than the road is wide, the road crossing itself, or running
/// along inside one of `roads`. (Each leg's climb is
/// [`blocked`]'s to say.)
pub fn shape_blocked(
    points: &[Vec3],
    ahead: &[Vec3],
    limits: RoadLimits,
    roads: &[NearbyRoad],
) -> Option<Blocked> {
    use axcenity_core::Vector3;
    use axcenity_core::spline::{ControlPoint, SplineCurve};
    use axcenity_procedural::road_shape::{self, OtherRoad, ShapeLimits, ShapeReason};
    if points.is_empty() || ahead.is_empty() {
        return None;
    }
    let controls: Vec<ControlPoint> = points
        .iter()
        .chain(ahead)
        .map(|p| ControlPoint::at(Vector3::new(p.x, p.y, p.z)))
        .collect();
    let curve = SplineCurve::new(&controls, false)?;
    let line: Vec<Vec3> = curve
        .polyline(1.0)
        .into_iter()
        .map(|p| Vec3::new(p.x, p.y, p.z))
        .collect();
    // Where the stretch the mouse adds begins: a bend ahead of the last
    // point counts, as its curve changes there too.
    let from = curve
        .stretch_starts()
        .get(points.len() - 1)
        .copied()
        .unwrap_or(0.0);
    let others: Vec<OtherRoad> = roads
        .iter()
        .map(|road| OtherRoad {
            line: &road.line,
            half: road.half,
        })
        .collect();
    let shape = ShapeLimits {
        steepest: limits.steepest,
        half: limits.width / 2.0,
    };
    road_shape::check(&line, &shape, &others)
        .into_iter()
        .filter(|problem| problem.to > from)
        .find_map(|problem| match problem.reason {
            ShapeReason::Steep { .. } => None,
            reason => Some(Blocked::of_shape(reason)),
        })
}

/// What the Draw Road tool did this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum RoadAction {
    /// A road through these points (two or more), in the world: the last
    /// of it, when it was laid as it was drawn.
    Finish(Vec<Vec3>),
    /// Laying as it's drawn: the road so far (two or more points), laid
    /// now, with more to come.
    Lay(Vec<Vec3>),
    /// A grid of streets: a ring round it and the streets across it.
    Grid(Vec<road_draw::Street>),
    /// A roundabout's ring through these points, round to the first again.
    Roundabout(Vec<Vec3>),
    /// Escape with nothing drawn: put the tool away.
    Stop,
    /// Page Up (more than 0) or Page Down pressed this many steps: raise
    /// or lower the next point.
    Raise(f64),
    /// The next point's height dragged (press and drag up or down): raise
    /// it to about this many units over what's under it.
    RaiseTo(f64),
    /// Ctrl+Page Up over a road: raise the next point at least this many
    /// units over what's under it, so the leg bridges over the road.
    RaiseAtLeast(f64),
    /// Alt+click with nothing drawn: draw like the road here (shared
    /// rule 17).
    Pick(Vec3),
    /// A click where the next point can't go: why, for the status line.
    Refused(Blocked),
    /// Finished (Enter, or a double-click) with only one point placed:
    /// no road yet, and the point stays for the next click.
    OnePoint,
}

/// How the road is being drawn this frame: what its kind allows, the
/// mode and snaps picked in the Roads panel, and the roads already there.
#[derive(Clone, Copy, Debug)]
pub struct RoadDrawing<'a> {
    pub limits: RoadLimits,
    pub mode: DrawMode,
    pub snaps: RoadSnaps,
    /// About how far apart a grid's streets are (units).
    pub block: f32,
    pub roads: &'a [NearbyRoad],
    /// Lay each leg (or curve stretch) as soon as it's clicked, carrying
    /// on from its end, rather than all of it on Enter.
    pub lay_as_you_go: bool,
    /// With an Automatic height, units the next point is raised over
    /// what's under it (lowered, below 0), which Page Up and Page Down
    /// change ([`RoadAction::Raise`]). `None`: always on the ground.
    pub raise: Option<f32>,
    /// The ends of roads a leg starting or ending there carries on (the
    /// same road made longer, not a second one), and what the mouse says
    /// there in place of "End".
    pub carry_on_ends: &'a [Vec3],
    pub carry_on_words: &'static str,
    /// Railway is being laid: the words at the mouse say track, not road.
    pub track: bool,
}

impl RoadDrawing<'_> {
    /// The words at the mouse for what `hover` snapped to: at an end that
    /// a leg carries on, [`Self::carry_on_words`].
    pub fn snap_words(&self, kind: Snapped, hover: Option<Vec3>) -> &'static str {
        let carries_on = kind == Snapped::End
            && hover.is_some_and(|at| {
                self.carry_on_ends
                    .iter()
                    .any(|end| Vec2::new(end.x - at.x, end.z - at.z).length() <= CARRY_ON_NEAR)
            });
        if carries_on {
            self.carry_on_words
        } else {
            kind.label(self.track)
        }
    }
}

/// How near (units, from above) the mouse's snapped spot must be to an end
/// for its words to say the road is carried on: as near as laying it
/// takes ([`crate::app`]'s carry on).
const CARRY_ON_NEAR: f32 = 0.25;

/// How near on screen (points) the mouse must come to a road's end, point,
/// middle or junction to snap to it, whatever the zoom.
const CATCH: f32 = 14.0;
/// How many times [`CATCH`] the mouse may move from what it caught before
/// letting go of it.
const HOLD: f32 = 1.6;
/// Units between the points the line being drawn is shown through.
const SHOWN_STEP: f32 = 2.5;
/// Units the mouse moves while drawing freehand before the next point.
const FREE_STEP: f32 = 6.0;
/// Units between the points a grid's street is laid through, so each
/// follows the ground; its ring's are closer, about as far apart as
/// those of its rounded corners, so the curve through them doesn't
/// swing wide where a corner meets a side.
const GRID_STEP: f32 = 30.0;
const RING_STEP: f32 = 8.0;
/// How many steps Page Up or Page Down moves with Shift held.
pub(crate) const RAISE_SHIFT_STEPS: f64 = 5.0;

/// The road being drawn and where the next point would go.
#[derive(Default)]
pub struct RoadToolInput {
    pub points: Vec<Vec3>,
    /// Where a click would put the next point (snapped), if over anything.
    pub hover: Option<Vec3>,
    /// A length being typed for the next leg.
    pub typed: String,
    /// Why the leg to `hover` can't be drawn, if it can't.
    pub blocked: Option<Blocked>,
    /// What `hover` snapped to, if anything.
    pub snapped: Option<Snapped>,
    /// How the leg to `hover` meets the road it crosses nearest `hover`
    /// (or ends on, its middle): on the level or over or under it.
    pub meeting: Option<RoadMeeting>,
    /// The end, point, middle or junction the mouse caught, held while it
    /// stays near ([`HOLD`]), so it doesn't flick to another beside it.
    caught: Option<(Vec3, Snapped)>,
    /// Drawing curves: where the stretch being drawn bends towards.
    pub bend: Option<Vec3>,
    /// The mode the points so far were drawn in: changing it starts again.
    pub mode: DrawMode,
    /// A track's end that drawing carries on from until the first click
    /// (the Transit panel's Draw more track), and the way the track went
    /// there. With the pointer behind it (a turn of more than a right
    /// angle, which no track takes) the end is let go, so a click there
    /// starts a new track beside it.
    pub carry_on: Option<(Vec3, Vec3)>,
    /// The way the last curve stretch left its last point, seen from
    /// above, so a curve drawn on from it starts that way too. `None`
    /// after a leg, whose own way is the one to carry on.
    exit: Option<Vec2>,
    /// Pressed and dragged up or down: the next point's height is being
    /// dragged, where it goes held still.
    lifting: Option<Lifting>,
    /// The first leg too steep: how far back it would have to start, and
    /// where a click moves the start to ([`Approach`]).
    pub approach: Option<Approach>,
    /// Whether the first point was put on a road (its end, a point or its
    /// middle): it can't be moved back for a longer approach.
    start_on_road: bool,
}

/// A first leg too steep for the road to climb (or come down): it needs
/// `run` units across the ground from the next point to where the road
/// starts, and a click moves the start to `start`, `more` units farther
/// back along the leg on the ground there, where there's room. The second
/// town block walk (2026-12-30): a bridge over a street begun 38 m off was
/// refused, "Too steep: 19%, the most is 12%", with nothing said about how
/// far off it had to begin.
/// On a later leg (`first` false) the next point is what has to go
/// farther from the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    pub run: f32,
    pub start: Option<Vec3>,
    pub more: f32,
    pub first: bool,
    /// Whether there was ground behind the start to look at.
    pub room: bool,
}

impl Approach {
    /// The card's line: how far away the road must start, and what a
    /// click does about it.
    pub fn text(self) -> String {
        use axcenity_locale::tr_args;
        let run = tenths(f64::from(self.run));
        match (self.first, self.start) {
            (true, Some(_)) => tr_args(
                "It must start {run} from here: click to start it {more} farther back",
                &[("run", &run), ("more", &tenths(f64::from(self.more)))],
            ),
            (true, None) if !self.room => tr_args(
                "It must start {run} from here, and there's no room for that behind it",
                &[("run", &run)],
            ),
            (true, None) => tr_args("It must start {run} from here", &[("run", &run)]),
            (false, _) => tr_args(
                "This point must be {run} from the last one",
                &[("run", &run)],
            ),
        }
    }
}

/// How far back a first leg from `start` to `hover`, too steep as it is,
/// has to start, and where on the ground the start can go for that
/// ([`Approach`]): along the leg away from `hover`, if there's ground there
/// (not past the edge) and the leg from it fits. `free` is false when the
/// start can't move (it's on a road).
fn approach(
    world: &World,
    start: Vec3,
    hover: Vec3,
    limits: RoadLimits,
    roads: &[NearbyRoad],
    free: bool,
) -> Option<Approach> {
    let most = limits.steepest;
    let flat = Vec2::new(hover.x - start.x, hover.z - start.z);
    let way = flat.try_normalize().filter(|_| most > 0.0)?;
    let tip = Vec2::new(hover.x, hover.z);
    let mut run = (hover.y - start.y).abs() / most;
    let mut found = None;
    if free {
        // The ground there may be higher or lower: look again from it.
        for _ in 0..6 {
            let spot = tip - way * (run * 1.02 + 0.1);
            let down = axcenity_scene::Ray {
                origin: Vec3::new(spot.x, hover.y.max(start.y) + 500.0, spot.y),
                direction: Vec3::NEG_Y,
            };
            let Some((at, on)) = surface_point(world, down) else {
                break;
            };
            if !on && has_ground(world) {
                break;
            }
            let need = (hover.y - at.y).abs() / most;
            if Vec2::new(hover.x - at.x, hover.z - at.z).length() >= need {
                run = need;
                found = Some(at);
                break;
            }
            run = need;
        }
    }
    let start_at = found.filter(|&at| {
        blocked(&[at], hover, limits).is_none()
            && shape_blocked(&[at], &[hover], limits, roads).is_none()
    });
    Some(Approach {
        run,
        start: start_at,
        more: start_at.map_or(0.0, |at| Vec2::new(at.x - start.x, at.z - start.z).length()),
        first: true,
        room: !free || found.is_some(),
    })
}

/// The next point's height being dragged while drawing: it goes at `foot`
/// (what's under it), raised `from` when the button went down, with the
/// mouse then pointing `base` high on the upright line through `foot`.
#[derive(Clone, Copy, Debug)]
struct Lifting {
    foot: Vec3,
    from: f32,
    base: f32,
}

impl RoadToolInput {
    /// Forgets the road being drawn.
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Where a click moves the start to for a longer approach, when the
    /// first leg is too steep and there's room behind it ([`Approach`]).
    pub fn offered_start(&self) -> Option<Vec3> {
        self.approach.and_then(|approach| approach.start)
    }

    /// Until the first click, drawing starts at the end carried on from,
    /// unless the pointer is behind it: then nowhere yet, so the click
    /// starts a new track there.
    pub fn follow_carry_on(&mut self) {
        let Some((end, way)) = self.carry_on else {
            return;
        };
        if self.points.len() > 1 || self.bend.is_some() {
            self.carry_on = None;
            return;
        }
        let behind = self.hover.is_some_and(|hover| {
            let to = Vec3::new(hover.x - end.x, 0.0, hover.z - end.z);
            to.length() > 0.5 && way.dot(to) < 0.0
        });
        self.points = if behind { Vec::new() } else { vec![end] };
    }

    /// The way the road drawn so far leaves its last point, seen from
    /// above: the last curve stretch's way out, else the last leg's, else
    /// the way the track being carried on went, else the way out of the
    /// end of one of `roads` the first point is on. `None` with nothing to
    /// carry on.
    fn heading(&self, roads: &[road_draw::NearbyRoad]) -> Option<Vec2> {
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        match self.points.as_slice() {
            [.., a, b] => self.exit.or_else(|| (flat(*b) - flat(*a)).try_normalize()),
            &[first] => {
                if let Some((end, way)) = self.carry_on
                    && end.distance(first) < 0.5
                {
                    return flat(way).try_normalize();
                }
                roads.iter().filter(|road| !road.closed).find_map(|road| {
                    let line = &road.line;
                    let out = |end: Vec3, before: Vec3| {
                        (end.distance(first) < 0.5)
                            .then(|| (flat(end) - flat(before)).try_normalize())
                            .flatten()
                    };
                    match line.as_slice() {
                        [a, b, ..] if a.distance(first) < 0.5 => out(*a, *b),
                        [.., a, b] => out(*b, *a),
                        _ => None,
                    }
                })
            }
            [] => None,
        }
    }

    /// Where the mouse puts the next point: on a road's end, point, middle
    /// or junction within `reach` units (what [`CATCH`] is on screen
    /// there), or anywhere on a road, then beside a road, then at a whole
    /// turn, as `drawing`'s snaps allow. Shift draws freely: no snaps.
    fn place(
        &mut self,
        world: &World,
        at: Vec3,
        free: bool,
        step: f32,
        reach: f32,
        drawing: &RoadDrawing,
    ) -> (Vec3, Option<Snapped>) {
        if free {
            self.caught = None;
            return (at, None);
        }
        // A curve's bend lies straight on from the road it carries on, so
        // the curve leaves it the way it was going, with no kink where
        // they meet (Paul, 2026-12-30: "as smooth as possible").
        if drawing.mode == DrawMode::Curve
            && self.bend.is_none()
            && let Some(&last) = self.points.last()
            && let Some(way) = self.heading(drawing.roads)
        {
            self.caught = None;
            let ahead = Vec2::new(at.x - last.x, at.z - last.z)
                .dot(way)
                .max(drawing.limits.width);
            let to = Vec2::new(last.x, last.z) + way * ahead;
            return (on_ground(world, to, at.y), None);
        }
        // What it caught, while it stays near.
        let near =
            |spot: Vec3, within: f32| Vec2::new(spot.x - at.x, spot.z - at.z).length() <= within;
        // Raised or lowered, only a road at about the next point's height
        // catches it: one well over or under is passed over or under. Any
        // step off the ground lets go of a road on it (nearer the raised
        // height than the ground), so Page Up over a street starts a
        // bridge over it: in the town block walk (2026-12-30) the caught
        // street held on through the raise and the click joined it.
        let raise = drawing.raise.unwrap_or(0.0);
        let at_its_height = |point: Vec3| {
            raise == 0.0
                || (point.y - (at.y + raise)).abs()
                    <= axcenity_procedural::elevation::MEET_HEIGHT.min(raise.abs() * 0.5)
        };
        if let Some((spot, kind)) = self.caught
            && near(spot, reach * HOLD)
            && at_its_height(spot)
        {
            return (spot, Some(kind));
        }
        self.caught = None;
        if let Some((point, kind)) =
            road_draw::snap_to_roads_within(at, drawing.roads, drawing.snaps, reach)
                .filter(|&(point, _)| at_its_height(point))
        {
            if kind != Snapped::Road {
                self.caught = Some((point, kind));
            }
            return (point, Some(kind));
        }
        if matches!(
            drawing.mode,
            DrawMode::Free | DrawMode::Grid | DrawMode::Roundabout
        ) {
            return (at, None);
        }
        // A curve's heading is its bend's.
        let from = self.bend.or(self.points.last().copied());
        if let Some(from) = from
            && drawing.snaps.parallel
        {
            let way = Vec2::new(at.x - from.x, at.z - from.z);
            if let Some(heading) = road_draw::parallel_heading(from, way, drawing.roads) {
                let to = Vec2::new(from.x, from.z) + heading * way.length();
                return (on_ground(world, to, at.y), Some(Snapped::Parallel));
            }
        }
        if drawing.snaps.angles && self.bend.is_none() {
            (snapped(world, &self.points, at, step), None)
        } else {
            (at, None)
        }
    }

    /// A click (or a lifted point let go) at `at` while drawing lines or
    /// curves: the next point placed, or why it can't be (`Refused`, for
    /// the status line). A click on the last point again (a double-click's
    /// second click, `double`) places nothing and says nothing.
    fn click_line(
        &mut self,
        world: &World,
        mut at: Vec3,
        double: bool,
        drawing: &RoadDrawing,
    ) -> Option<RoadAction> {
        let again = self
            .points
            .last()
            .is_some_and(|last| last.distance(at) < 0.5);
        let mut close = self
            .points
            .last()
            .is_some_and(|&last| too_close(last, at, drawing.limits));
        // Carrying a track on, a click just past its end (nearer than a
        // leg may be, or caught by the end itself, as a click a few
        // metres past it is) still extends it: by the shortest leg,
        // towards the click, or on the way the track went.
        let mut again = again;
        if (close || again)
            && !double
            && let Some((end, way)) = self.carry_on
            && self.points == [end]
        {
            at = past_the_end(end, way, at, drawing.limits);
            close = false;
            again = false;
        }
        // Too steep from where it starts, with room behind: the start goes
        // back far enough, as the card said a click would.
        if let Some(Approach {
            start: Some(start), ..
        }) = self.approach.filter(|_| !again && !close)
            && matches!(self.blocked, Some(Blocked::Steep { .. }))
            && let [first] = self.points.as_mut_slice()
        {
            *first = start;
            self.blocked = None;
            self.approach = None;
        }
        if let Some(why) = self.blocked.filter(|_| !again) {
            return Some(RoadAction::Refused(why));
        }
        if again || close {
            // Too near the last point, and not a double-click on it.
            return (close && !again && !double).then_some(RoadAction::Refused(
                Blocked::TooShort {
                    least: drawing.limits.width * 0.5,
                },
            ));
        }
        // The first point is placed: the end carried on from (or not) is
        // settled.
        self.carry_on = None;
        match (self.mode, self.bend) {
            (DrawMode::Curve, None) if !self.points.is_empty() => {
                self.bend = Some(at);
            }
            (DrawMode::Curve, Some(bend)) => {
                // A click on the bend again is a straight stretch to it.
                if bend.distance(at) < 0.5 {
                    self.points.push(at);
                    self.exit = None;
                } else {
                    let more = self.curve_to(world, bend, at);
                    self.points.extend(more);
                    self.exit = Vec2::new(at.x - bend.x, at.z - bend.z).try_normalize();
                }
                self.bend = None;
            }
            _ => {
                if self.points.is_empty() {
                    self.start_on_road = self.snapped.is_some_and(Snapped::joins);
                }
                self.points.push(at);
                self.exit = None;
            }
        }
        None
    }

    /// The points a click at `at` adds while drawing curves: the stretch
    /// from the last point bending towards `bend`, on the ground.
    fn curve_to(&self, world: &World, bend: Vec3, at: Vec3) -> Vec<Vec3> {
        let Some(&last) = self.points.last() else {
            return vec![at];
        };
        // Each point as far over the ground as its share of the way from
        // the last point's height over it to the end's.
        let over = |p: Vec3| p.y - on_ground(world, Vec2::new(p.x, p.z), p.y).y;
        let (from, to) = (over(last), over(at));
        // Over even ground (within half a unit of a straight slope from
        // end to end) the turn alone says how many points: a long, gentle
        // curve on flat land is a few, not one every 150 units.
        let ground = |p: Vec3| on_ground(world, Vec2::new(p.x, p.z), p.y).y;
        let (low, high) = (ground(last), ground(at));
        let fine = road_draw::curve_points(last, bend, at, 10.0);
        let even = fine.iter().enumerate().all(|(i, &p)| {
            let t = (i + 1) as f32 / fine.len().max(1) as f32;
            (ground(p) - (low + (high - low) * t)).abs() < 0.5
        });
        let longest = if even {
            f32::INFINITY
        } else {
            road_draw::CURVE_LONGEST_STRETCH
        };
        let curve = road_draw::curve_stops_over(last, bend, at, longest);
        let count = curve.len().max(1) as f32;
        let mut points: Vec<Vec3> = curve
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let t = (i + 1) as f32 / count;
                on_ground(world, Vec2::new(p.x, p.z), p.y) + Vec3::Y * (from + (to - from) * t)
            })
            .collect();
        if let Some(end) = points.last_mut() {
            *end = at;
        }
        points
    }

    /// The road a click at the mouse would make of what's drawn so far, in
    /// the world: the points placed and the leg (or curve stretch, on the
    /// ground) to the mouse. Empty unless drawing legs or curves with the
    /// mouse over somewhere and a point placed.
    pub fn would_lay(&self, world: &World) -> Vec<Vec3> {
        let Some(hover) = self.hover.filter(|_| {
            matches!(self.mode, DrawMode::Line | DrawMode::Curve) && !self.points.is_empty()
        }) else {
            return Vec::new();
        };
        let mut line = self.points.clone();
        // Started farther back for a longer approach, as a click would.
        if let Some(start) = self.offered_start()
            && let [first] = line.as_mut_slice()
        {
            *first = start;
        }
        match self.bend {
            Some(bend) => line.extend(self.curve_to(world, bend, hover)),
            None => {
                // On the last point again: nothing more.
                if line.last().is_some_and(|last| last.distance(hover) >= 0.5) {
                    line.push(hover);
                }
            }
        }
        line
    }

    /// Why the next stretch to `hover` can't be drawn, in this mode.
    fn why_not(&self, world: &World, hover: Vec3, drawing: &RoadDrawing) -> Option<Blocked> {
        let limits = drawing.limits;
        match (self.mode, self.bend) {
            (DrawMode::Line, _) | (DrawMode::Curve, None) => blocked(&self.points, hover, limits)
                .or_else(|| shape_blocked(&self.points, &[hover], limits, drawing.roads)),
            (DrawMode::Curve, Some(bend)) => {
                // Its first leg turns from the leg before; each leg climbs.
                let mut legs = self.points.clone();
                if let Some(turn) =
                    blocked(&legs, bend, limits).filter(|b| matches!(b, Blocked::Sharp { .. }))
                {
                    return Some(turn);
                }
                for point in self.curve_to(world, bend, hover) {
                    if let Some(steep @ Blocked::Steep { .. }) = blocked(&legs, point, limits) {
                        return Some(steep);
                    }
                    legs.push(point);
                }
                let ahead = &legs[self.points.len()..];
                shape_blocked(&self.points, ahead, limits, drawing.roads)
            }
            (DrawMode::Free | DrawMode::Grid | DrawMode::Roundabout, _) => None,
        }
    }

    /// The Draw Road tool's input: hover, clicks, drags and keys. `step`
    /// is the Rotate snap in degrees (0 when it's off).
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        step: f32,
        drawing: RoadDrawing,
    ) -> Option<RoadAction> {
        if self.mode != drawing.mode {
            self.stop();
            self.mode = drawing.mode;
        }
        let step = if step > 0.0 { step } else { TURN_STEP };
        let (pointer, free) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.shift));
        let met = pointer
            .filter(|_| response.contains_pointer())
            .and_then(|pointer| surface_point(world, screen.ray(pointer)));
        let raw = met.map(|(at, _)| at);
        // Past the ground's edge (the plane under it, not a terrain or
        // part), once there's ground in the world to draw on.
        let nothing_under = met.is_some_and(|(_, on)| !on) && has_ground(world);
        let placed = raw.map(|at| {
            let reach = CATCH * screen.studs_per_point(at);
            self.place(world, at, free, step, reach, &drawing)
        });
        // Raised or lowered over what's under it, unless it's on a road.
        let raise = drawing.raise.unwrap_or(0.0);
        self.hover = placed.map(|(at, kind)| match kind {
            Some(kind) if kind.joins() => at,
            _ => at + Vec3::Y * raise,
        });
        self.snapped = placed.and_then(|(_, kind)| kind);
        // Press and drag up or down while drawing a line or curve with an
        // Automatic height: the next point's height follows the mouse, the
        // point held still where it was pressed; let go, it's placed.
        let lifts = drawing.raise.is_some()
            && matches!(self.mode, DrawMode::Line | DrawMode::Curve)
            && !ui.input(|input| input.modifiers.alt);
        if lifts
            && self.lifting.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some((foot, kind)) = placed
            && !kind.is_some_and(Snapped::joins)
            && let Some(base) = pointer.and_then(|pointer| height_on_upright(screen, foot, pointer))
        {
            self.lifting = Some(Lifting {
                foot,
                from: raise,
                base,
            });
        }
        if !lifts {
            self.lifting = None;
        }
        if let Some(lift) = self.lifting {
            self.hover = Some(lift.foot + Vec3::Y * raise);
            self.snapped = None;
        }
        self.follow_carry_on();
        let on_a_road = self.snapped.is_some_and(Snapped::joins);
        self.blocked = self.hover.and_then(|hover| {
            if nothing_under && !on_a_road && self.lifting.is_none() {
                return Some(Blocked::NothingUnder);
            }
            self.why_not(world, hover, &drawing)
        });
        // Too steep from where it starts: how far back it must start, and
        // a start there to move to.
        let drawn = self.bend.is_none() && matches!(self.mode, DrawMode::Line | DrawMode::Curve);
        self.approach = match (self.blocked, self.hover, self.points.as_slice()) {
            (Some(Blocked::Steep { most, .. }), Some(hover), points) if drawn && most > 0.0 => {
                match points {
                    &[start] => {
                        let free = !self.start_on_road && self.carry_on.is_none();
                        approach(world, start, hover, drawing.limits, drawing.roads, free)
                    }
                    &[.., last] => Some(Approach {
                        run: (hover.y - last.y).abs() / most,
                        start: None,
                        more: 0.0,
                        first: false,
                        room: true,
                    }),
                    [] => None,
                }
            }
            _ => None,
        };
        // Under the next point: what's there, the ground or a road's deck.
        let base = match placed {
            Some((at, Some(kind))) if kind.joins() => at.y,
            _ => self.hover.map_or(0.0, |hover| hover.y - raise),
        };
        self.meeting = match (self.points.last(), self.hover) {
            (Some(&last), Some(hover)) if self.snapped != Some(Snapped::End) => {
                meeting(last, hover, base, drawing.roads)
            }
            _ => None,
        };
        // A length (and an angle) typed for the next leg, as the floor
        // plan's walls take one: only once a road is started, and only
        // from a digit, so the camera's keys still fly.
        if !self.points.is_empty() && self.mode == DrawMode::Line {
            typed_line::take_typing(ui, &mut self.typed);
            // Tab from the length on to the angle (shared tool rule 8).
            typed_line::take_tab(ui, &mut self.typed);
        }
        // Page Up and Page Down raise and lower the next point, five steps
        // with Shift.
        if drawing.raise.is_some() {
            // Ctrl+Page Up: high enough to bridge over the road the leg
            // meets; Ctrl+Page Down: back on the ground.
            let (over, down) = ui.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::COMMAND, egui::Key::PageUp),
                    input.consume_key(egui::Modifiers::COMMAND, egui::Key::PageDown),
                )
            });
            if over && let Some(meeting) = self.meeting {
                return Some(RoadAction::RaiseAtLeast(f64::from(meeting.bridge)));
            }
            if down {
                return Some(RoadAction::RaiseTo(0.0));
            }
            let steps = ui.input_mut(|input| {
                let mut steps = 0.0;
                for (key, way) in [(egui::Key::PageUp, 1.0), (egui::Key::PageDown, -1.0)] {
                    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
                        while input.consume_key(modifiers, key) {
                            steps += if modifiers.shift {
                                way * RAISE_SHIFT_STEPS
                            } else {
                                way
                            };
                        }
                    }
                }
                steps
            });
            if steps != 0.0 {
                return Some(RoadAction::Raise(steps));
            }
        }
        // Let go after dragging the next point's height: it's placed there,
        // as a click places it.
        let mut lifted = None;
        if let Some(lift) = self.lifting {
            if ui.input(|input| input.pointer.primary_down()) {
                let to = pointer
                    .and_then(|pointer| height_on_upright(screen, lift.foot, pointer))
                    .map(|y| lift.from + (y - lift.base));
                if let Some(to) = to
                    && (to - raise).abs() > 1e-3
                {
                    return Some(RoadAction::RaiseTo(f64::from(to)));
                }
                return None;
            }
            self.lifting = None;
            lifted = self.hover;
        }
        let mut typed = None;
        let mut finish = false;
        let mut escape = false;
        let mut back = false;
        ui.input(|input| {
            for event in &input.events {
                if let egui::Event::Key {
                    key, pressed: true, ..
                } = event
                {
                    match key {
                        egui::Key::Enter if self.typed.is_empty() => finish = true,
                        egui::Key::Enter => {
                            typed = TypedLine::of(&self.typed);
                            self.typed.clear();
                        }
                        egui::Key::Escape => escape = true,
                        // Typing takes Backspace while there's text.
                        egui::Key::Backspace => back = true,
                        _ => {}
                    }
                }
            }
        });
        if escape {
            if !self.typed.is_empty() {
                self.typed.clear();
                return None;
            }
            if self.points.is_empty() {
                return Some(RoadAction::Stop);
            }
            // What's laid stays: Escape only stops drawing more of it.
            let laid = drawing.lay_as_you_go
                && matches!(self.mode, DrawMode::Line | DrawMode::Curve)
                && self.points.len() >= 2;
            let points = std::mem::take(&mut self.points);
            self.stop();
            self.mode = drawing.mode;
            if laid {
                return Some(RoadAction::Finish(points));
            }
            return None;
        }
        let had = self.points.len();
        if back && self.bend.take().is_none() {
            self.points.pop();
            self.carry_on = None;
            self.exit = None;
        }
        if let (Some(line), Some(&last)) = (typed, self.points.last()) {
            let toward = self
                .hover
                .map(|hover| Vec2::new(hover.x - last.x, hover.z - last.z));
            let way = line.direction(reference(&self.points), toward);
            let at = Vec2::new(last.x, last.z) + way * line.length;
            let next = on_ground(world, at, last.y) + Vec3::Y * raise;
            if self.why_not(world, next, &drawing).is_none() {
                self.points.push(next);
                self.exit = None;
            }
        }
        let alt = ui.input(|input| input.modifiers.alt);
        if alt
            && self.points.is_empty()
            && response.clicked()
            && let Some(at) = raw
        {
            return Some(RoadAction::Pick(at));
        }
        match self.mode {
            DrawMode::Free => {
                if !alt && let Some(at) = self.hover {
                    if response.drag_started() {
                        self.points = vec![at];
                    } else if response.dragged()
                        && self.points.last().is_some_and(|last| {
                            Vec2::new(at.x - last.x, at.z - last.z).length() >= FREE_STEP
                        })
                    {
                        self.points.push(at);
                    }
                }
                if response.drag_stopped() {
                    if let Some(at) = self.hover
                        && self
                            .points
                            .last()
                            .is_some_and(|last| last.distance(at) > 0.5)
                    {
                        self.points.push(at);
                    }
                    finish = true;
                }
            }
            DrawMode::Grid => {
                if response.clicked()
                    && !alt
                    && let Some(at) = self.hover
                {
                    match self.points.first().copied() {
                        None => self.points.push(at),
                        Some(corner) => {
                            let streets: Vec<road_draw::Street> = road_draw::grid_streets(
                                corner,
                                at,
                                drawing.block,
                                drawing.limits.width / 2.0,
                            )
                            .into_iter()
                            .map(|street| road_draw::Street {
                                points: road_draw::filled(
                                    &street.points,
                                    if street.closed { RING_STEP } else { GRID_STEP },
                                    street.closed,
                                )
                                .into_iter()
                                .map(|p| {
                                    on_ground(world, Vec2::new(p.x, p.z), p.y) + Vec3::Y * raise
                                })
                                .collect(),
                                closed: street.closed,
                            })
                            .collect();
                            self.stop();
                            self.mode = drawing.mode;
                            if !streets.is_empty() {
                                return Some(RoadAction::Grid(streets));
                            }
                        }
                    }
                }
                // A grid is finished by its second corner.
                finish = false;
            }
            DrawMode::Roundabout => {
                if response.clicked()
                    && !alt
                    && let Some(at) = self.hover
                {
                    match self.points.first().copied() {
                        None => self.points.push(at),
                        Some(middle) => {
                            let ring: Vec<Vec3> = road_draw::roundabout_ring(
                                middle,
                                at,
                                drawing.limits.width / 2.0,
                                RING_STEP,
                            )
                            .into_iter()
                            .map(|p| on_ground(world, Vec2::new(p.x, p.z), p.y) + Vec3::Y * raise)
                            .collect();
                            self.stop();
                            self.mode = drawing.mode;
                            return Some(RoadAction::Roundabout(ring));
                        }
                    }
                }
                // A roundabout is finished by its second click.
                finish = false;
            }
            DrawMode::Line | DrawMode::Curve => {
                // A click on the sky places nothing: say so.
                if response.clicked() && !alt && self.hover.is_none() && lifted.is_none() {
                    return Some(RoadAction::Refused(Blocked::NothingThere));
                }
                let clicked = (response.clicked() && !alt).then_some(self.hover).flatten();
                if let Some(at) = lifted.or(clicked)
                    && let Some(refused) =
                        self.click_line(world, at, response.double_clicked(), &drawing)
                {
                    return Some(refused);
                }
                if response.double_clicked() && !alt {
                    finish = true;
                }
                // Laying as it's drawn: each leg goes down when it's
                // clicked. One ending on another road's end carries that
                // road on, so it finishes there. One clicked on a street
                // carries on through it, a crossing there (the town block
                // walk, 2026-12-30: a street drawn across two others was
                // left as stubs, the stretch between never laid); Enter
                // or a double-click there ends it at a T instead. A track
                // clicked onto another still ends there.
                if drawing.lay_as_you_go && !finish && self.points.len() > had.max(1) {
                    if self.snapped.is_some_and(|kind| ends_drawing(kind, drawing.track)) {
                        finish = true;
                    } else {
                        return Some(RoadAction::Lay(self.points.clone()));
                    }
                }
            }
        }
        if finish && self.points.len() >= 2 {
            let points = std::mem::take(&mut self.points);
            self.stop();
            self.mode = drawing.mode;
            return Some(RoadAction::Finish(points));
        }
        if finish && self.mode == DrawMode::Free {
            self.points.clear();
        }
        // Enter on one point made nothing and said nothing (2026-12-30).
        // The point is let go too: in the town block walk it was kept, and
        // the next stage's first click (a side path, 80 m off) laid a road
        // from it.
        if finish
            && self.points.len() == 1
            && matches!(self.mode, DrawMode::Line | DrawMode::Curve)
        {
            self.stop();
            self.mode = drawing.mode;
            return Some(RoadAction::OnePoint);
        }
        None
    }
}

/// Whether a leg clicked to a spot that snapped as `kind` ends the drawing
/// there: another road's end, which the road carries on (or a track's
/// spot on another track, `track`). On a street's middle, a point or a
/// junction, a road carries on through, crossing it.
fn ends_drawing(kind: Snapped, track: bool) -> bool {
    kind.joins() && (track || kind == Snapped::End)
}

/// How a leg meets a road it crosses, said on its card before the click
/// (the town block walk, 2026-12-30: nothing said whether a click over a
/// street would make a crossing or a bridge, and it made a crossing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadMeeting {
    pub level: MeetLevel,
    /// Units the next point must be raised over what's under it for the
    /// leg to clear the road (`road_shape::PASS_OVER`): Ctrl+Page Up.
    pub bridge: f32,
}

/// On the level (a crossing), over or under (by `clear` units between
/// the two lines), or between (too close: the shape check says so).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeetLevel {
    Crossing,
    Over { clear: f32 },
    Under { clear: f32 },
    TooClose,
}

impl RoadMeeting {
    /// The card's line: what a click makes, and for a crossing or one
    /// too close, how to bridge over instead.
    pub fn text(self) -> String {
        use axcenity_locale::{tr, tr_args};
        let raise = tr("Ctrl+Page Up raises it to bridge over");
        match self.level {
            MeetLevel::Crossing => format!("{}\n{raise}", tr("A crossing on the level")),
            MeetLevel::Over { clear } => tr_args(
                "A bridge over the road, {clear} clear",
                &[("clear", &tenths(f64::from(clear)))],
            ),
            MeetLevel::Under { clear } => tr_args(
                "Passes under the road, {clear} clear",
                &[("clear", &tenths(f64::from(clear)))],
            ),
            MeetLevel::TooClose => raise.to_owned(),
        }
    }
}

/// Units more than `road_shape::PASS_OVER` Ctrl+Page Up raises to, so
/// rounding doesn't leave it a hair too close.
const BRIDGE_MARGIN: f32 = 0.05;

/// How the leg from `last` to `hover` (with `base`, what's under
/// `hover`) meets the road it crosses nearest `hover`, ends on included.
fn meeting(last: Vec3, hover: Vec3, base: f32, roads: &[NearbyRoad]) -> Option<RoadMeeting> {
    use axcenity_procedural::{elevation::MEET_HEIGHT, road_shape::PASS_OVER};
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let (a, b) = (flat(last), flat(hover));
    // (t along the leg, the road's height there)
    let mut nearest: Option<(f32, f32)> = None;
    let mut keep = |t: f32, y: f32| {
        if nearest.is_none_or(|(had, _)| t > had) {
            nearest = Some((t, y));
        }
    };
    for road in roads {
        let mut line: Vec<Vec3> = road.line.clone();
        if road.closed && let Some(&first) = road.line.first() {
            line.push(first);
        }
        for pair in line.windows(2) {
            let (c, d) = (flat(pair[0]), flat(pair[1]));
            // Ends on it: the next point is on the road.
            let along = (d - c).length_squared();
            if along > 1e-6 {
                let s = ((b - c).dot(d - c) / along).clamp(0.0, 1.0);
                if (c + (d - c) * s).distance(b) <= road.half {
                    keep(1.0, pair[0].y + (pair[1].y - pair[0].y) * s);
                    continue;
                }
            }
            let (r, q) = (b - a, d - c);
            let cross = r.perp_dot(q);
            if cross.abs() < 1e-6 {
                continue;
            }
            let t = (c - a).perp_dot(q) / cross;
            let s = (c - a).perp_dot(r) / cross;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s) && t > 1e-3 {
                keep(t, pair[0].y + (pair[1].y - pair[0].y) * s);
            }
        }
    }
    let (t, road_y) = nearest?;
    let leg_y = last.y + (hover.y - last.y) * t;
    let apart = leg_y - road_y;
    let level = if apart.abs() <= MEET_HEIGHT {
        MeetLevel::Crossing
    } else if apart >= PASS_OVER {
        MeetLevel::Over { clear: apart }
    } else if apart <= -PASS_OVER {
        MeetLevel::Under { clear: -apart }
    } else {
        MeetLevel::TooClose
    };
    // The next point's height that puts the leg PASS_OVER over the road
    // at `t`, over what's under it.
    let to = last.y + (road_y + PASS_OVER + BRIDGE_MARGIN - last.y) / t;
    Some(RoadMeeting {
        level,
        bridge: (to - base).max(0.0),
    })
}

/// Where `ray` first meets a part or the ground (`true`), or the plane at
/// height 0 (`false`).
fn surface_point(world: &World, ray: axcenity_scene::Ray) -> Option<(Vec3, bool)> {
    if let Some(hit) = axcenity_scene::pick_hit(world, ray, None) {
        return Some((ray.at(hit.distance), true));
    }
    (ray.direction.y.abs() > 1e-4)
        .then(|| -ray.origin.y / ray.direction.y)
        .filter(|&t| t > 0.0)
        .map(|t| (ray.origin + ray.direction * t, false))
}

/// Whether the world has a Terrain to draw roads on: in an empty world a
/// road goes on the plane at height 0.
fn has_ground(world: &World) -> bool {
    !world
        .all_below(world.workspace(), |class| class == ClassName::Terrain)
        .is_empty()
}

/// The surface straight under `at` (X, Z), or `at` at height `y`. What a
/// railway made (its rails, ballast, buffer stops) isn't the ground: a
/// curve drawn on from a track's end measured its height over the buffer
/// stop there, so it started a metre or more down and climbed out over
/// its length, a dip on flat land (Paul, 2026-12-30). A road's deck
/// still counts, so a path drawn across a bridge stays on it.
fn on_ground(world: &World, at: Vec2, y: f32) -> Vec3 {
    let from = Vec3::new(at.x, y + 500.0, at.y);
    let ray = axcenity_scene::Ray {
        origin: from,
        direction: Vec3::NEG_Y,
    };
    axcenity_scene::pick_hit_where(world, ray, |id| laid_by_a_railway(world, id))
        .map_or(Vec3::new(at.x, y, at.y), |hit| ray.at(hit.distance))
}

/// Whether `id` was made by a railway (a TerrainPath of track).
fn laid_by_a_railway(world: &World, id: axcenity_core::InstanceId) -> bool {
    axcenity_core::spline::generator_of(world, id)
        .and_then(|g| world.get(g))
        .and_then(axcenity_procedural::PathSettings::of)
        .is_some_and(|s| s.surface == axcenity_procedural::paths::Surface::Track)
}

/// `at` moved so the leg from the last of `points` turns by a whole number
/// of `step` degrees from the leg before (heads that way, for the first
/// leg), keeping its length, and put on the surface there.
pub fn snapped(world: &World, points: &[Vec3], at: Vec3, step: f32) -> Vec3 {
    let Some(&last) = points.last() else {
        return at;
    };
    let way = Vec2::new(at.x - last.x, at.z - last.z);
    let length = way.length();
    if length < 1e-3 {
        return at;
    }
    let before = points
        .len()
        .checked_sub(2)
        .map(|i| Vec2::new(last.x - points[i].x, last.z - points[i].z))
        .filter(|v| v.length() > 1e-3)
        .map_or(0.0, |v| v.y.atan2(v.x));
    let turn = way.y.atan2(way.x) - before;
    let step = step.to_radians();
    let heading = before + (turn / step).round() * step;
    let to = Vec2::new(last.x, last.z) + Vec2::new(heading.cos(), heading.sin()) * length;
    on_ground(world, to, at.y)
}

/// What a typed angle and the label's angle are measured from: the last
/// leg, or the X axis before there is one.
fn reference(points: &[Vec3]) -> Vec2 {
    match points {
        [.., a, b] => Vec2::new(b.x - a.x, b.z - a.z)
            .try_normalize()
            .unwrap_or(Vec2::X),
        _ => Vec2::X,
    }
}

/// `points` as the road's Spline curves through them, every few units,
/// and where the stretch from point `from` starts in that line.
fn as_laid(points: &[Vec3], from: usize) -> (Vec<Vec3>, usize) {
    use axcenity_core::{
        Vector3,
        spline::{ControlPoint, SplineCurve},
    };
    let controls: Vec<ControlPoint> = points
        .iter()
        .map(|p| ControlPoint::at(Vector3::new(p.x, p.y, p.z)))
        .collect();
    let curve = match SplineCurve::new(&controls, false) {
        Some(curve) if points.len() >= 3 => curve,
        _ => return (points.to_vec(), from),
    };
    let starts = curve.stretch_starts();
    let mut line = vec![points[0]];
    let mut start = 0;
    for (i, pair) in starts.windows(2).enumerate() {
        if i == from {
            start = line.len() - 1;
        }
        let (at, long) = (pair[0], pair[1] - pair[0]);
        let steps = (long / SHOWN_STEP).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let p = curve.position_at_distance(at + long * k as f32 / steps as f32);
            line.push(Vec3::new(p.x, p.y, p.z));
        }
    }
    (line, start)
}

/// Draws the road being drawn: its points, its line (on to the mouse) and
/// its strip `width` units wide, and the card with the next leg's length,
/// slope and turn (red, with the reason, where it can't go).
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    input: &RoadToolInput,
    drawing: &RoadDrawing,
) {
    let width = drawing.limits.width;
    if input.mode == DrawMode::Grid {
        paint_grid(painter, screen, input, drawing);
        return;
    }
    if input.mode == DrawMode::Roundabout {
        paint_roundabout(painter, screen, input, drawing);
        return;
    }
    // A longer approach offered: drawn from where a click starts it, a
    // dashed line back to the start placed, and not refused.
    let offered = input.offered_start();
    let refused = input.blocked.is_some() && offered.is_none();
    let mut line: Vec<Vec3> = input.points.clone();
    if let Some(start) = offered
        && let [first] = line.as_mut_slice()
    {
        if let (Some(from), Some(to)) = (screen.point(*first), screen.point(start)) {
            painter.add(egui::Shape::dashed_line(
                &[from, to],
                Stroke::new(1.5, LINE_COLOR),
                6.0,
                4.0,
            ));
            painter.circle_stroke(to, 6.0, Stroke::new(2.0, LINE_COLOR));
        }
        *first = start;
    }
    if let Some(hover) = input.hover {
        match (input.bend, input.points.last()) {
            (Some(bend), Some(&last)) => {
                line.extend(road_draw::curve_stops(last, bend, hover));
            }
            _ if input.mode == DrawMode::Free && input.points.is_empty() => {}
            _ => line.push(hover),
        }
    }
    if let Some(at) = input.bend.and_then(|bend| screen.point(bend)) {
        painter.circle_stroke(at, 5.0, Stroke::new(1.5, LINE_COLOR));
        if let Some(from) = input.points.last().and_then(|&p| screen.point(p)) {
            painter.add(egui::Shape::dashed_line(
                &[from, at],
                Stroke::new(1.0, EDGE_COLOR),
                4.0,
                4.0,
            ));
        }
    }
    // With an Automatic height the plate at the cursor names what it
    // snapped to (one label there, not two over each other).
    let plate = drawing.raise.is_some();
    if let (Some(kind), Some(at)) = (input.snapped, input.hover.and_then(|h| screen.point(h))) {
        let words = drawing.snap_words(kind, input.hover);
        paint_snap_mark(painter, at, kind, (!plate).then_some(words));
    }
    // The legs past the points placed are the ones the mouse would add,
    // drawn as the road's Spline will curve through the points.
    let (line, placed) = as_laid(&line, input.points.len().saturating_sub(1));
    for (i, pair) in line.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let red = refused && i >= placed && input.hover.is_some();
        let (line_color, edge_color) = if red {
            (BLOCKED_COLOR, BLOCKED_EDGE)
        } else {
            (LINE_COLOR, EDGE_COLOR)
        };
        let along = Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero();
        let side = Vec3::new(-along.y, 0.0, along.x) * (width / 2.0);
        for offset in [side, -side] {
            if let (Some(p), Some(q)) = (screen.point(a + offset), screen.point(b + offset)) {
                painter.line_segment([p, q], Stroke::new(1.5, edge_color));
            }
        }
        if let (Some(p), Some(q)) = (screen.point(a), screen.point(b)) {
            painter.line_segment([p, q], Stroke::new(3.0, line_color));
        }
    }
    for &point in &input.points {
        if let Some(at) = screen.point(point) {
            painter.circle_filled(at, 5.0, LINE_COLOR);
            painter.circle_stroke(at, 5.0, Stroke::new(1.5, Color32::BLACK));
        }
    }
    // How far the next point is off the ground, when it's raised.
    let raise = match (input.hover, input.snapped) {
        (Some(_), Some(kind)) if kind.joins() => 0.0,
        (Some(_), _) => drawing.raise.unwrap_or(0.0),
        _ => 0.0,
    };
    if let Some(hover) = input.hover {
        paint_raise(painter, screen, hover, raise);
    }
    // With an Automatic height, how high the next point goes, always at
    // the cursor, with how to change it until a road is started.
    if drawing.raise.is_some()
        && let Some(at) = input.hover.and_then(|h| screen.point(h))
    {
        // Joining a road: its height, so only what it joins. Beside one:
        // that, then the height.
        // Past the ground's edge there's no height over it to tell.
        let nothing_under = matches!(input.blocked, Some(Blocked::NothingUnder));
        let mut text = match input.snapped {
            Some(kind) if kind.joins() => drawing.snap_words(kind, input.hover).to_owned(),
            Some(kind) => format!(
                "{}\n{}",
                kind.label(drawing.track),
                raise_text(f64::from(raise))
            ),
            None if nothing_under => Blocked::NothingUnder.text(),
            None => raise_text(f64::from(raise)),
        };
        if input.points.is_empty() && !input.snapped.is_some_and(Snapped::joins) {
            text.push('\n');
            text.push_str(axcenity_locale::tr(
                "Page Up and Page Down, or press and drag up or down",
            ));
        }
        paint_plate(painter, at, text);
    }
    let (Some(hover), Some(&last)) = (input.hover, input.points.last()) else {
        if let Some(at) = input.hover.and_then(|h| screen.point(h)) {
            painter.circle_stroke(at, 6.0, Stroke::new(2.0, LINE_COLOR));
        }
        return;
    };
    // The angle at the last point, drawn as a floor plan wall's is: an
    // arc on the ground between the leg before and the next one.
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let before = match input.points.as_slice() {
        [.., a, b] => Some(flat(*a) - flat(*b)),
        _ => None,
    };
    // (None where the road runs straight on: 180° tells nobody anything.)
    if input.bend.is_none()
        && input.mode != DrawMode::Free
        && !straight_on(before, flat(hover) - flat(last))
    {
        let corner = super::angle_arc::Corner {
            corner: flat(last),
            before,
            way: flat(hover) - flat(last),
            sweep: None,
        };
        let color = if refused { BLOCKED_COLOR } else { LINE_COLOR };
        super::angle_arc::paint(
            painter,
            screen,
            |p, lift| Vec3::new(p.x, last.y + lift, p.y),
            &corner,
            0.1,
            color,
        );
    }
    let Some(at) = screen.point(last.lerp(hover, 0.5)) else {
        return;
    };
    let text = card_text(input, last, hover);
    // With a longer approach offered, the click lays it: not refused.
    paint_card(painter, at, text, refused);
}

/// Whether the leg `way` from the last point runs straight on from the
/// one `before` it (pointing back along that one), as its angle label
/// would read: 180°.
fn straight_on(before: Option<Vec2>, way: Vec2) -> bool {
    before.is_some_and(|before| {
        let degrees = before.angle_to(way).abs().to_degrees();
        (degrees * 10.0).round() >= 1800.0
    })
}

/// How high the next point is over the ground, in the user's unit: "+4
/// m over the ground", "-2 m under the ground" or "On the ground".
pub fn raise_text(raise: f64) -> String {
    use axcenity_locale::{tr, tr_args};
    if raise == 0.0 {
        return tr("On the ground").to_owned();
    }
    let length = tenths(raise.abs());
    if raise > 0.0 {
        tr_args("+{length} over the ground", &[("length", &length)])
    } else {
        tr_args("-{length} under the ground", &[("length", &length)])
    }
}

/// With the next point raised or lowered by `raise`, a dashed line from
/// `hover` down (or up) to the ground under it.
fn paint_raise(painter: &egui::Painter, screen: &Screen, hover: Vec3, raise: f32) {
    if raise == 0.0 {
        return;
    }
    if let (Some(top), Some(foot)) = (screen.point(hover), screen.point(hover - Vec3::Y * raise)) {
        painter.add(egui::Shape::dashed_line(
            &[top, foot],
            Stroke::new(1.5, EDGE_COLOR),
            4.0,
            3.0,
        ));
        painter.circle_stroke(foot, 3.0, Stroke::new(1.0, EDGE_COLOR));
    }
}

/// A small card beside and below `at` (the cursor): how high the next
/// point goes.
fn paint_plate(painter: &egui::Painter, at: egui::Pos2, text: String) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, Color32::WHITE);
    let rect = egui::Rect::from_min_size(
        at + egui::vec2(16.0, 14.0),
        galley.size() + egui::vec2(10.0, 6.0),
    );
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(170));
    painter.galley(rect.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
}

/// How high (y) the upright line through `through` passes nearest the
/// mouse's ray at `pointer`: where a height dragged with the mouse is.
/// `None` looking straight down that line.
pub fn height_on_upright(screen: &Screen, through: Vec3, pointer: egui::Pos2) -> Option<f32> {
    let ray = screen.ray(pointer);
    // The nearest points of the lines through + t·Y and origin + s·d (d
    // one long, b = d·Y, w = through − origin): t = (b·(d·w) − w·Y) / (1 − b²).
    let d = ray.direction.normalize_or_zero();
    let w = through - ray.origin;
    let b = d.y;
    let denom = 1.0 - b * b;
    if denom < 1e-4 {
        return None;
    }
    let t = (b * d.dot(w) - w.y) / denom;
    Some(through.y + t)
}

/// The up and down handle shown on a road's selected point, dragged to
/// raise or lower it (shared with Page Up and Page Down): the point, where
/// it is, and how high over the ground it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct LiftHandle {
    pub point: axcenity_core::InstanceId,
    pub at: Vec3,
    pub label: String,
}

/// How near on screen (points) the mouse must come to another road's end
/// for a dragged road end to snap onto it ([`join_end_near`]).
const JOIN_SNAP: f32 = 18.0;

/// The end of `ends` (another road's, that a dragged road end can join)
/// within [`JOIN_SNAP`] of `pointer` on screen, the nearest.
pub fn join_end_near(screen: &Screen, ends: &[Vec3], pointer: egui::Pos2) -> Option<Vec3> {
    ends.iter()
        .filter_map(|&end| Some((screen.point(end)?.distance(pointer), end)))
        .filter(|&(away, _)| away <= JOIN_SNAP)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, end)| end)
}

/// A ring round each road end a dragged road end can join (`ends`), the
/// one it's on (`at`) filled: where to let go to make two roads one.
pub fn paint_join_ends(painter: &egui::Painter, screen: &Screen, ends: &[Vec3], at: Option<Vec3>) {
    for &end in ends {
        let Some(spot) = screen.point(end) else {
            continue;
        };
        let on = at.is_some_and(|at| {
            axcenity_render::glam::Vec2::new(at.x - end.x, at.z - end.z).length() < 0.05
        });
        if on {
            painter.circle_filled(spot, JOIN_SNAP * 0.6, LINE_COLOR.gamma_multiply(0.5));
        }
        painter.circle_stroke(spot, JOIN_SNAP * 0.6, Stroke::new(2.0, LINE_COLOR));
    }
}

/// Screen points from a road point up to its height handle's knob.
const LIFT_REACH: f32 = 56.0;
/// How near on screen (points) the mouse must be to the knob to take it.
const LIFT_GRAB: f32 = 10.0;

/// Where the handle on a point at `at` stands on screen: its foot and knob.
fn lift_knob(screen: &Screen, at: Vec3) -> Option<(egui::Pos2, egui::Pos2)> {
    let foot = screen.point(at)?;
    let up = LIFT_REACH * screen.studs_per_point(at);
    let knob = screen.point(at + Vec3::Y * up)?;
    Some((foot, knob))
}

/// Where the knob of the height handle on a point at `at` is on screen.
pub fn lift_knob_at(screen: &Screen, at: Vec3) -> Option<egui::Pos2> {
    lift_knob(screen, at).map(|(_, knob)| knob)
}

/// Whether `pointer` is on the knob of the height handle on a point at `at`.
pub fn on_lift_knob(screen: &Screen, at: Vec3, pointer: egui::Pos2) -> bool {
    lift_knob(screen, at).is_some_and(|(_, knob)| knob.distance(pointer) <= LIFT_GRAB)
}

/// The height handle: a stem from the point up to a round knob with an
/// arrow up and one down, and how high the point is beside it.
pub fn paint_lift_handle(painter: &egui::Painter, screen: &Screen, handle: &LiftHandle) {
    let Some((foot, knob)) = lift_knob(screen, handle.at) else {
        return;
    };
    painter.line_segment([foot, knob], Stroke::new(2.0, LINE_COLOR));
    painter.circle_filled(knob, 8.0, LINE_COLOR);
    painter.circle_stroke(knob, 8.0, Stroke::new(1.5, Color32::BLACK));
    for way in [-1.0, 1.0] {
        let tip = knob + egui::vec2(0.0, way * 5.0);
        let base = knob + egui::vec2(0.0, way * 1.0);
        painter.add(egui::Shape::convex_polygon(
            vec![
                tip,
                base + egui::vec2(-3.5, 0.0),
                base + egui::vec2(3.5, 0.0),
            ],
            Color32::WHITE,
            Stroke::NONE,
        ));
    }
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(handle.label.clone(), font, Color32::WHITE);
    let rect = egui::Rect::from_min_size(
        knob + egui::vec2(14.0, -galley.size().y / 2.0 - 3.0),
        galley.size() + egui::vec2(10.0, 6.0),
    );
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(170));
    painter.galley(rect.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
}

/// A road being reshaped by dragging one of its points (`app/road_reshape.rs`):
/// its line as it will be built, half its width, where the point is and
/// why the road can't be built so, if it can't. Drawn as a blue strip, or
/// red with the reason on a card; let go while red, the point goes back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reshaping {
    pub line: Vec<Vec3>,
    pub half: f32,
    pub point: Vec3,
    pub blocked: Option<Blocked>,
}

/// A road being made on a thread of its own: its outline, drawn as a
/// dragged road's is, till its pieces are made, and its Spline's points
/// when that was worked out.
pub struct BeingMade {
    pub path: axcenity_core::InstanceId,
    pub points: Vec<Vec3>,
    pub outline: Reshaping,
}

/// Draws `reshaping`: the strip its road will have, and why not, in the
/// colours every ghost of what a tool would make shares (`ghost::FITS`
/// and `ghost::BLOCKED`), its edges fainter.
pub fn paint_reshaping(painter: &egui::Painter, screen: &Screen, reshaping: &Reshaping) {
    paint_reshaping_strip(painter, screen, reshaping);
    if let (Some(blocked), Some(at)) = (reshaping.blocked, screen.point(reshaping.point)) {
        paint_card(painter, at, blocked.text(), true);
    }
}

/// [`paint_reshaping`]'s strip alone, for a route whose card says why
/// itself (`segment_bar::route_buttons`).
pub fn paint_reshaping_strip(painter: &egui::Painter, screen: &Screen, reshaping: &Reshaping) {
    let line_color = if reshaping.blocked.is_some() {
        super::ghost::BLOCKED
    } else {
        super::ghost::FITS
    };
    let edge_color = line_color.gamma_multiply(0.65);
    for pair in reshaping.line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let along = Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero();
        let side = Vec3::new(-along.y, 0.0, along.x) * reshaping.half;
        for offset in [side, -side] {
            if let (Some(p), Some(q)) = (screen.point(a + offset), screen.point(b + offset)) {
                painter.line_segment([p, q], Stroke::new(1.5, edge_color));
            }
        }
        if let (Some(p), Some(q)) = (screen.point(a), screen.point(b)) {
            painter.line_segment([p, q], Stroke::new(2.0, line_color));
        }
    }
}

/// A roundabout's ring from its middle out to the mouse: its line and its
/// edges, and a card with how far across it is.
fn paint_roundabout(
    painter: &egui::Painter,
    screen: &Screen,
    input: &RoadToolInput,
    drawing: &RoadDrawing,
) {
    let Some(hover) = input.hover else {
        return;
    };
    let Some(&middle) = input.points.first() else {
        if let Some(at) = screen.point(hover) {
            painter.circle_stroke(at, 6.0, Stroke::new(2.0, LINE_COLOR));
        }
        return;
    };
    let half = drawing.limits.width / 2.0;
    let y = middle.y.max(hover.y) + 0.2;
    let circle = |radius: f32| -> Option<Vec<egui::Pos2>> {
        let mut ring = road_draw::roundabout_ring(middle, middle + Vec3::X * radius, 0.0, 4.0);
        ring.push(ring[0]);
        ring.iter()
            .map(|p| screen.point(Vec3::new(p.x, y, p.z)))
            .collect()
    };
    let radius = road_draw::roundabout_radius(middle, hover, half);
    if let Some(line) = circle(radius) {
        painter.add(egui::Shape::line(line, Stroke::new(3.0, LINE_COLOR)));
    }
    for edge in [radius - half, radius + half] {
        if let Some(line) = circle(edge) {
            painter.add(egui::Shape::line(line, Stroke::new(1.0, EDGE_COLOR)));
        }
    }
    if let Some(at) = screen.point(middle) {
        painter.circle_stroke(at, 4.0, Stroke::new(1.5, LINE_COLOR));
    }
    let Some(at) = screen.point(middle + Vec3::new(0.0, y - middle.y, 0.0)) else {
        return;
    };
    let across = axcenity_editor_kit::lengths::text(f64::from(2.0 * (radius + half)));
    let text = axcenity_locale::tr_args("Roundabout, {across} across", &[("across", &across)]);
    paint_card(painter, at, text, false);
}

/// A grid's outline and streets from its first corner to the mouse.
fn paint_grid(
    painter: &egui::Painter,
    screen: &Screen,
    input: &RoadToolInput,
    drawing: &RoadDrawing,
) {
    let Some(hover) = input.hover else {
        return;
    };
    let Some(&corner) = input.points.first() else {
        if let Some(at) = screen.point(hover) {
            painter.circle_stroke(at, 6.0, Stroke::new(2.0, LINE_COLOR));
        }
        return;
    };
    let lines = road_draw::grid_streets(corner, hover, drawing.block, drawing.limits.width / 2.0);
    // Each street's line, a little above the higher corner so it shows
    // over the ground.
    let y = corner.y.max(hover.y) + 0.2;
    for street in &lines {
        let mut points: Vec<egui::Pos2> = street
            .points
            .iter()
            .filter_map(|p| screen.point(Vec3::new(p.x, y, p.z)))
            .collect();
        if points.len() != street.points.len() {
            continue;
        }
        if street.closed
            && let Some(&first) = points.first()
        {
            points.push(first);
        }
        painter.add(egui::Shape::line(points, Stroke::new(3.0, LINE_COLOR)));
    }
    let streets = lines.len();
    let (low, high) = (corner.min(hover), corner.max(hover));
    let size = Vec2::new(high.x - low.x, high.z - low.z);
    let Some(at) = screen.point(corner.lerp(hover, 0.5)) else {
        return;
    };
    let (across, along) = (
        axcenity_editor_kit::lengths::text(f64::from(size.x)),
        axcenity_editor_kit::lengths::text(f64::from(size.y)),
    );
    let text = axcenity_locale::tr_args(
        "{streets} streets, {across} by {along}",
        &[
            ("streets", &streets),
            ("across", &across),
            ("along", &along),
        ],
    );
    paint_card(painter, at, text, false);
}

/// The small mark at the mouse saying what it snapped to, and its name
/// beside it ("End", "Point", "Middle", "Junction", "On road").
/// Without `named` (the words), only the mark: the plate at the cursor
/// names it.
fn paint_snap_mark(painter: &egui::Painter, at: egui::Pos2, kind: Snapped, named: Option<&str>) {
    let stroke = Stroke::new(2.0, Color32::WHITE);
    if let Some(words) = named {
        let font = egui::FontId::proportional(crate::theme::type_scale::SMALL);
        let galley = painter.layout_no_wrap(words.to_owned(), font, Color32::WHITE);
        let place = egui::Rect::from_min_size(at + egui::vec2(12.0, 6.0), galley.size())
            .expand2(egui::vec2(4.0, 2.0));
        painter.rect_filled(place, 3.0, Color32::from_black_alpha(170));
        painter.galley(place.min + egui::vec2(4.0, 2.0), galley, Color32::WHITE);
    }
    match kind {
        // A ring on one of a road's points, a small triangle on the middle
        // between two, a cross where roads cross.
        Snapped::Point => {
            painter.circle_stroke(at, 6.0, stroke);
        }
        Snapped::Middle => {
            let r = 7.0;
            let points = vec![
                at + egui::vec2(0.0, -r),
                at + egui::vec2(r * 0.87, r * 0.5),
                at + egui::vec2(-r * 0.87, r * 0.5),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        Snapped::Junction => {
            for (a, b) in [
                (egui::vec2(-7.0, -7.0), egui::vec2(7.0, 7.0)),
                (egui::vec2(-7.0, 7.0), egui::vec2(7.0, -7.0)),
            ] {
                painter.line_segment([at + a, at + b], stroke);
            }
        }
        // A square on an end, a diamond on a road's middle.
        Snapped::End => {
            painter.rect_stroke(
                egui::Rect::from_center_size(at, egui::vec2(12.0, 12.0)),
                0.0,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Snapped::Road => {
            let r = 8.0;
            let points = vec![
                at + egui::vec2(0.0, -r),
                at + egui::vec2(r, 0.0),
                at + egui::vec2(0.0, r),
                at + egui::vec2(-r, 0.0),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        // Two short lines, side by side.
        Snapped::Parallel => {
            for dx in [-3.0, 3.0] {
                painter.line_segment(
                    [
                        at + egui::vec2(dx - 3.0, 9.0),
                        at + egui::vec2(dx + 3.0, -9.0),
                    ],
                    stroke,
                );
            }
        }
    }
}

/// A card of `text` just above `at`, red when the stretch can't go there.
fn paint_card(painter: &egui::Painter, at: egui::Pos2, text: String, red: bool) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, Color32::WHITE);
    let rect = egui::Rect::from_center_size(
        at - egui::vec2(0.0, 14.0 + galley.size().y / 2.0),
        galley.size() + egui::vec2(10.0, 6.0),
    );
    let fill = if red {
        Color32::from_rgba_unmultiplied(120, 20, 16, 220)
    } else {
        Color32::from_black_alpha(170)
    };
    painter.rect_filled(rect, 3.0, fill);
    painter.galley(rect.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
}

/// The card's lines for the leg from `last` to `hover`: what's typed, or
/// the leg's length (its angle is drawn at the point, as a floor plan
/// wall's is), then its slope, then why it can't go there.
pub fn card_text(input: &RoadToolInput, last: Vec3, hover: Vec3) -> String {
    let leg = (Vec2::new(last.x, last.z), Vec2::new(hover.x, hover.z));
    let mut text = if input.typed.is_empty() {
        tenths(f64::from(leg.0.distance(leg.1)))
    } else {
        typed_line::label(&input.typed, leg, reference(&input.points))
    };
    if input.typed.is_empty() {
        text.push('\n');
        text.push_str(&slope_text(slope(last, hover)));
    }
    if let Some(blocked) = input.blocked {
        text.push('\n');
        text.push_str(&blocked.text());
    }
    if let Some(approach) = input.approach {
        text.push('\n');
        text.push_str(&approach.text());
    }
    if let Some(meeting) = input.meeting {
        text.push('\n');
        text.push_str(&meeting.text());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caught_point_holds_until_the_mouse_moves_off_and_shift_lets_go() {
        let world = World::new();
        let mut road = NearbyRoad {
            line: vec![Vec3::new(-50.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0)],
            half: 4.0,
            closed: false,
            targets: Vec::new(),
        };
        road.targets = vec![
            (Vec3::new(0.0, 0.0, 0.0), Snapped::Point),
            (Vec3::new(4.0, 0.0, 0.0), Snapped::Middle),
        ];
        let roads = [road];
        let drawing = RoadDrawing {
            limits: RoadLimits {
                width: 8.0,
                steepest: 0.1,
                tightest: 0.0,
            },
            mode: DrawMode::Line,
            snaps: RoadSnaps::default(),
            block: 100.0,
            roads: &roads,
            lay_as_you_go: true,
            carry_on_ends: &[],
            carry_on_words: "",
            track: false,
            raise: None,
        };
        let mut input = RoadToolInput::default();
        let reach = 2.0;
        let at = |x: f32| Vec3::new(x, 0.0, 0.5);
        let (spot, kind) = input.place(&world, at(0.5), false, 15.0, reach, &drawing);
        assert_eq!((spot, kind), (Vec3::ZERO, Some(Snapped::Point)));
        // Nearer the middle now, but still near the point: held.
        let (_, kind) = input.place(&world, at(2.6), false, 15.0, reach, &drawing);
        assert_eq!(kind, Some(Snapped::Point));
        // Farther: the middle.
        let (spot, kind) = input.place(&world, at(3.5), false, 15.0, reach, &drawing);
        assert_eq!((spot.x, kind), (4.0, Some(Snapped::Middle)));
        // Shift: nothing snaps.
        assert_eq!(
            input.place(&world, at(3.5), true, 15.0, reach, &drawing),
            (at(3.5), None)
        );
    }

    /// The second town block walk (2026-12-30): a road to bridge a street,
    /// begun 38 m off and raised 20 units over it, was refused as too steep
    /// and nothing said how far off it had to begin. The card says how far,
    /// and a click starts it that far back on the ground; with no ground
    /// there it says there's no room; a later leg says how far its point
    /// must be.
    #[test]
    fn a_first_leg_too_steep_says_how_far_back_it_must_start_and_a_click_starts_it_there() {
        use axcenity_core::{Value, Vector3};
        let land = |half: f32| {
            let mut world = World::new();
            let workspace = world.workspace();
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(workspace)).unwrap();
            for (name, value) in [
                ("Position", Vector3::new(0.0, -1.0, 0.0)),
                ("Size", Vector3::new(half * 2.0, 2.0, 1000.0)),
            ] {
                world
                    .set_property(part, name, Value::Vector3(value))
                    .unwrap();
            }
            // A terrain far off: the world has ground, so the plane past
            // the land isn't it.
            let terrain = world.create(ClassName::Terrain).unwrap();
            world.set_parent(terrain, Some(workspace)).unwrap();
            for (name, value) in [
                ("Position", Vector3::new(5000.0, 0.0, 0.0)),
                ("Size", Vector3::new(100.0, 10.0, 100.0)),
            ] {
                world
                    .set_property(terrain, name, Value::Vector3(value))
                    .unwrap();
            }
            let data = axcenity_core::TerrainData::flat(33, 33, 0.5).unwrap();
            world.set_terrain(terrain, std::sync::Arc::new(data));
            world
        };
        let limits = RoadLimits {
            width: 8.0,
            steepest: 0.12,
            tightest: 0.0,
        };
        let (start, hover) = (Vec3::ZERO, Vec3::new(110.0, 20.0, 0.0));
        let world = land(500.0);
        let found = approach(&world, start, hover, limits, &[], true).expect("too steep");
        assert!((found.run - 20.0 / 0.12).abs() < 0.5, "{found:?}");
        let moved = found.start.expect("room behind");
        assert!(moved.x < -50.0 && moved.y.abs() < 0.01, "{moved}");
        assert!((found.more + moved.x).abs() < 0.01, "{found:?}");
        assert!(
            found.text().contains("click to start it"),
            "{}",
            found.text()
        );
        // The click moves the start back and places the point.
        let drawing = RoadDrawing {
            limits,
            mode: DrawMode::Line,
            snaps: RoadSnaps::default(),
            block: 100.0,
            roads: &[],
            lay_as_you_go: true,
            carry_on_ends: &[],
            carry_on_words: "",
            track: false,
            raise: Some(20.0),
        };
        let mut input = RoadToolInput {
            points: vec![start],
            hover: Some(hover),
            blocked: blocked(&[start], hover, limits),
            approach: Some(found),
            ..RoadToolInput::default()
        };
        assert!(matches!(input.blocked, Some(Blocked::Steep { .. })));
        assert_eq!(input.would_lay(&world), vec![moved, hover], "the ghost too");
        let refused = input.click_line(&world, hover, false, &drawing);
        assert!(refused.is_none(), "{refused:?}");
        assert_eq!(input.points, vec![moved, hover]);
        assert!(blocked(&input.points[..1], hover, limits).is_none());
        // Ground only 40 units behind the start: no room.
        let short = approach(&land(40.0), start, hover, limits, &[], true).expect("too steep");
        assert_eq!(short.start, None);
        assert!(short.text().contains("no room"), "{}", short.text());
        // Started on a road: only how far.
        let held = approach(&world, start, hover, limits, &[], false).expect("too steep");
        assert_eq!(held.start, None);
        assert!(!held.text().contains("no room"), "{}", held.text());
    }

    /// Paul 2026-12-29 ("I want to extend the train track"), and the
    /// metro walk 2026-12-30: a click 3.5 m past a track's end, nearer
    /// than half a double track is wide, did nothing and said nothing.
    /// Paul 2026-12-30: a curve laid on from a track's end on flat land
    /// "make a divot". Its height over the ground was measured from the
    /// top of the track's buffer stop at the end, so it started that far
    /// down. What the track made isn't the ground.
    #[test]
    fn a_curve_drawn_on_from_a_tracks_end_on_flat_land_stays_on_the_ground() {
        use axcenity_core::{Value, Vector3};
        let mut world = World::new();
        let workspace = world.workspace();
        let block = |world: &mut World, parent, at: Vector3, size: Vector3| {
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(parent)).unwrap();
            world
                .set_property(part, "Position", Value::Vector3(at))
                .unwrap();
            world
                .set_property(part, "Size", Value::Vector3(size))
                .unwrap();
        };
        // Flat land, its top at 0.
        block(
            &mut world,
            workspace,
            Vector3::new(0.0, -1.0, 0.0),
            Vector3::new(1000.0, 2.0, 1000.0),
        );
        // A track ending at the origin, and the buffer stop it made there.
        let spline = world.create(ClassName::Spline).unwrap();
        world.set_parent(spline, Some(workspace)).unwrap();
        let path = world.create(ClassName::TerrainPath).unwrap();
        world.set_parent(path, Some(spline)).unwrap();
        for (name, value) in axcenity_procedural::PathPreset::Railway.properties() {
            world.set_property(path, name, value).unwrap();
        }
        block(
            &mut world,
            path,
            Vector3::new(0.0, 1.5, 0.0),
            Vector3::new(12.0, 3.0, 6.0),
        );
        let drawing = RoadDrawing {
            limits: RoadLimits {
                width: 12.0,
                steepest: 0.02,
                tightest: 0.0,
            },
            mode: DrawMode::Curve,
            snaps: RoadSnaps::default(),
            block: 100.0,
            roads: &[],
            lay_as_you_go: true,
            carry_on_ends: &[],
            carry_on_words: "",
            track: true,
            raise: None,
        };
        let mut input = RoadToolInput {
            mode: DrawMode::Curve,
            points: vec![Vec3::new(-100.0, 0.0, 0.0), Vec3::ZERO],
            ..RoadToolInput::default()
        };
        let bend = Vec3::new(80.0, 0.0, 0.0);
        assert_eq!(input.click_line(&world, bend, false, &drawing), None);
        let end = Vec3::new(80.0, 0.0, 80.0);
        assert_eq!(input.click_line(&world, end, false, &drawing), None);
        assert!(input.points.len() > 3, "{:?}", input.points);
        for p in &input.points {
            assert!(p.y.abs() < 1e-3, "{:?}", input.points);
        }
        // A long, gentle curve on from it on the flat land: a few points,
        // not one every 150 units (the 2026-12-30 walk's 830 m track had
        // 18 to drag).
        let before = input.points.len();
        let bend = Vec3::new(80.0, 0.0, 300.0);
        assert_eq!(input.click_line(&world, bend, false, &drawing), None);
        let end = Vec3::new(0.0, 0.0, 490.0);
        assert_eq!(input.click_line(&world, end, false, &drawing), None);
        assert_eq!(input.points.len() - before, 2, "{:?}", input.points);
    }

    #[test]
    fn a_curve_drawn_on_from_a_leg_or_a_curve_starts_the_way_it_went() {
        let world = World::new();
        let drawing = RoadDrawing {
            limits: RoadLimits {
                width: 12.0,
                steepest: 0.1,
                tightest: 0.0,
            },
            mode: DrawMode::Curve,
            snaps: RoadSnaps::default(),
            block: 100.0,
            roads: &[],
            lay_as_you_go: true,
            carry_on_ends: &[],
            carry_on_words: "",
            track: true,
            raise: None,
        };
        // Where the mouse at (x, z) puts the next point; Shift held, `free`.
        let place = |input: &mut RoadToolInput, x: f32, z: f32, free: bool| {
            let at = Vec3::new(x, 0.0, z);
            input.place(&world, at, free, 0.0, 1.0, &drawing).0
        };
        let mut input = RoadToolInput {
            mode: DrawMode::Curve,
            points: vec![Vec3::new(-100.0, 0.0, 0.0), Vec3::ZERO],
            ..RoadToolInput::default()
        };
        // The bend goes straight on from the leg, however the mouse is
        // off to one side; Shift puts it anywhere.
        let bend = place(&mut input, 60.0, 40.0, false);
        assert!((bend - Vec3::new(60.0, 0.0, 0.0)).length() < 1e-3, "{bend}");
        let free = place(&mut input, 60.0, 40.0, true);
        assert_eq!(free, Vec3::new(60.0, 0.0, 40.0));
        // Behind the last point, it's still ahead of it.
        let ahead = place(&mut input, -50.0, 5.0, false);
        assert!(ahead.x >= 12.0 - 1e-3 && ahead.z.abs() < 1e-3, "{ahead}");
        // A right-angle curve: a few points, and the next curve starts
        // the way it ended.
        assert_eq!(input.click_line(&world, bend, false, &drawing), None);
        let end = Vec3::new(60.0, 0.0, 60.0);
        assert_eq!(input.click_line(&world, end, false, &drawing), None);
        assert_eq!(input.points.len(), 2 + 3, "{:?}", input.points);
        let next = place(&mut input, 30.0, 100.0, false);
        assert!((next.x - 60.0).abs() < 1e-3 && next.z > 90.0, "{next}");
        // Carrying a track on, the first curve starts the way it went.
        let mut carried = RoadToolInput {
            mode: DrawMode::Curve,
            carry_on: Some((Vec3::ZERO, Vec3::Z)),
            ..RoadToolInput::default()
        };
        carried.follow_carry_on();
        let bend = place(&mut carried, 20.0, 50.0, false);
        assert!(bend.x.abs() < 1e-3 && (bend.z - 50.0).abs() < 1e-3);
        // Starting on the end of another road, the same.
        let road = road_draw::NearbyRoad {
            line: vec![Vec3::new(0.0, 0.0, -80.0), Vec3::ZERO],
            half: 6.0,
            closed: false,
            targets: Vec::new(),
        };
        let roads = [road];
        let on_end = RoadToolInput {
            mode: DrawMode::Curve,
            points: vec![Vec3::ZERO],
            ..RoadToolInput::default()
        };
        assert_eq!(on_end.heading(&roads), Some(Vec2::Y));
        // A new road's first curve bends where it's clicked.
        let new = RoadToolInput {
            mode: DrawMode::Curve,
            points: vec![Vec3::new(500.0, 0.0, 500.0)],
            ..RoadToolInput::default()
        };
        assert_eq!(new.heading(&roads), None);
    }

    #[test]
    fn a_click_just_past_a_tracks_end_extends_it_and_a_too_near_click_says_why() {
        let world = World::new();
        let drawing = RoadDrawing {
            limits: RoadLimits {
                width: 36.0,
                steepest: 0.1,
                tightest: 0.0,
            },
            mode: DrawMode::Line,
            snaps: RoadSnaps::default(),
            block: 100.0,
            roads: &[],
            lay_as_you_go: true,
            carry_on_ends: &[],
            carry_on_words: "",
            track: true,
            raise: None,
        };
        let end = Vec3::new(100.0, 2.0, 0.0);
        let mut input = RoadToolInput {
            carry_on: Some((end, Vec3::X)),
            ..RoadToolInput::default()
        };
        input.follow_carry_on();
        assert_eq!(input.points, [end]);
        // 10 units (3.5 m) on, a little to one side: the shortest leg on.
        let near = end + Vec3::new(10.0, 0.0, 1.0);
        assert_eq!(input.click_line(&world, near, false, &drawing), None);
        assert_eq!(input.points.len(), 2, "{:?}", input.points);
        let next = input.points[1];
        let leg = Vec2::new(next.x - end.x, next.z - end.z);
        assert!(leg.length() >= 18.0 && leg.length() < 18.1, "{leg:?}");
        assert!(leg.x > 17.5, "on towards the click: {leg:?}");
        assert!(input.carry_on.is_none(), "the end is settled");
        // A click caught by the end itself (it snaps there from a few
        // metres past) extends it too, along the way the track went.
        let mut caught = RoadToolInput {
            carry_on: Some((end, Vec3::X)),
            ..RoadToolInput::default()
        };
        caught.follow_carry_on();
        assert_eq!(caught.click_line(&world, end, false, &drawing), None);
        assert_eq!(caught.points.len(), 2);
        assert!(caught.points[1].x > end.x + 17.9, "{:?}", caught.points);
        // Drawing on, a click as near the last point places nothing and
        // says why.
        let refused = input.click_line(&world, next + Vec3::X * 10.0, false, &drawing);
        assert_eq!(
            refused,
            Some(RoadAction::Refused(Blocked::TooShort { least: 18.0 }))
        );
        assert_eq!(input.points.len(), 2);
        let words = Blocked::TooShort { least: 18.0 }.text();
        assert!(words.contains("too close to the last point"), "{words}");
        // A double-click's second click a little off isn't refused.
        assert_eq!(
            input.click_line(&world, next + Vec3::X * 2.0, true, &drawing),
            None
        );
        // Far enough: placed.
        assert_eq!(
            input.click_line(&world, next + Vec3::X * 40.0, false, &drawing),
            None
        );
        assert_eq!(input.points.len(), 3);
    }

    #[test]
    fn a_point_raised_well_over_a_road_passes_over_it_without_snapping() {
        let world = World::new();
        let mut road = NearbyRoad {
            line: vec![Vec3::new(-50.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0)],
            half: 4.0,
            closed: false,
            targets: Vec::new(),
        };
        road.targets = vec![(Vec3::new(0.0, 0.0, 0.0), Snapped::Point)];
        let roads = [road];
        let mut drawing = RoadDrawing {
            limits: RoadLimits {
                width: 8.0,
                steepest: 0.1,
                tightest: 0.0,
            },
            mode: DrawMode::Line,
            snaps: RoadSnaps::default(),
            block: 100.0,
            roads: &roads,
            lay_as_you_go: true,
            carry_on_ends: &[],
            carry_on_words: "",
            track: false,
            raise: Some(2.0),
        };
        let at = Vec3::new(0.5, 0.0, 0.5);
        // A step up off a road on the ground: it lets go, to pass over it
        // (the town block walk, 2026-12-30).
        let (_, kind) = RoadToolInput::default().place(&world, at, false, 15.0, 2.0, &drawing);
        assert_eq!(kind, None);
        // Raised to a raised road's height: it joins that.
        let raised = [NearbyRoad {
            line: roads[0].line.iter().map(|p| *p + Vec3::Y * 2.0).collect(),
            targets: vec![(Vec3::new(0.0, 2.0, 0.0), Snapped::Point)],
            ..roads[0].clone()
        }];
        let on_raised = RoadDrawing {
            roads: &raised,
            ..drawing
        };
        let (_, kind) = RoadToolInput::default().place(&world, at, false, 15.0, 2.0, &on_raised);
        assert_eq!(kind, Some(Snapped::Point));
        // Caught on the ground first, a step up still lets go.
        let mut input = RoadToolInput::default();
        drawing.raise = Some(0.0);
        assert_eq!(input.place(&world, at, false, 15.0, 2.0, &drawing).1, Some(Snapped::Point));
        drawing.raise = Some(2.0);
        assert_eq!(input.place(&world, at, false, 15.0, 2.0, &drawing).1, None);
        // Well over it: it passes over.
        drawing.raise = Some(20.0);
        let (spot, kind) = RoadToolInput::default().place(&world, at, false, 15.0, 2.0, &drawing);
        assert_eq!(kind, None);
        assert_eq!((spot.x, spot.z), (at.x, at.z));
        assert_eq!(raise_text(0.0), "On the ground");
    }

    /// The town block walk (2026-12-30): nothing said whether a click
    /// over a street made a crossing or a bridge. The card says which, and
    /// how high Ctrl+Page Up raises the next point to bridge over.
    #[test]
    fn a_leg_says_whether_it_crosses_a_road_on_the_level_or_bridges_over_it() {
        use axcenity_procedural::road_shape::PASS_OVER;
        let roads = [NearbyRoad {
            line: vec![Vec3::new(-50.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0)],
            half: 4.0,
            closed: false,
            targets: Vec::new(),
        }];
        let last = Vec3::new(0.0, 0.0, -30.0);
        let meets = |hover: Vec3, base: f32| meeting(last, hover, base, &roads).unwrap();
        // Across it on the ground: a crossing, the bridge twice the
        // clearance up at the far end, as the road is halfway.
        let across = meets(Vec3::new(0.0, 0.0, 30.0), 0.0);
        assert_eq!(across.level, MeetLevel::Crossing);
        assert!((across.bridge - 2.0 * (PASS_OVER + BRIDGE_MARGIN)).abs() < 1e-3);
        assert!(across.text().contains("Ctrl+Page Up"), "{}", across.text());
        // Ending on it: the clearance itself.
        let on = meets(Vec3::new(1.0, 0.0, 0.0), 0.0);
        assert_eq!(on.level, MeetLevel::Crossing);
        assert!((on.bridge - (PASS_OVER + BRIDGE_MARGIN)).abs() < 1e-3);
        // Raised that high: a bridge, already as high as it needs.
        let over = meets(Vec3::new(1.0, on.bridge, 0.0), 0.0);
        assert!(matches!(over.level, MeetLevel::Over { clear } if clear > PASS_OVER));
        assert!((over.bridge - on.bridge).abs() < 1e-3);
        assert!(over.text().starts_with("A bridge over the road"), "{}", over.text());
        // Half way up: too close, and how to fix it.
        let between = meets(Vec3::new(1.0, PASS_OVER / 2.0, 0.0), 0.0);
        assert_eq!(between.level, MeetLevel::TooClose);
        // Away from it: nothing to say.
        assert_eq!(meeting(last, Vec3::new(30.0, 0.0, -20.0), 0.0, &roads), None);
    }

    /// The turn at the end of the last leg towards `next`, in degrees (left
    /// positive, seen from above), if there's a leg before it.
    fn turn_degrees(points: &[Vec3], next: Vec3) -> Option<f32> {
        let [.., a, b] = points else {
            return None;
        };
        let before = Vec2::new(b.x - a.x, b.z - a.z);
        let after = Vec2::new(next.x - b.x, next.z - b.z);
        if before.length() < 1e-3 || after.length() < 1e-3 {
            return None;
        }
        // Seen from above with Z towards the viewer, a left turn is clockwise
        // in X and Z, so it's the negative of the plane's angle.
        Some(-before.angle_to(after).to_degrees())
    }

    #[test]
    fn turns_snap_to_whole_steps_from_the_leg_before_and_keep_their_length() {
        let world = World::new();
        let points = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)];
        // About 20 degrees off straight on: 15.
        let at = Vec3::new(10.0 + 9.4, 0.0, 3.4);
        let snapped = snapped(&world, &points, at, 15.0);
        let way = Vec2::new(snapped.x - 10.0, snapped.z);
        assert!((way.length() - Vec2::new(9.4, 3.4).length()).abs() < 1e-3);
        assert!(
            (way.y.atan2(way.x).to_degrees() - 15.0).abs() < 1e-3,
            "{way}"
        );
        // The turn is shown as a left or right turn of 15.
        assert!((turn_degrees(&points, snapped).unwrap().abs() - 15.0).abs() < 1e-3);
        // The first leg's heading snaps too.
        let first = super::snapped(&world, &points[..1], Vec3::new(10.0, 0.0, 1.0), 15.0);
        assert!(first.z.abs() < 1e-3, "{first}");
    }

    #[test]
    fn a_bend_too_tight_a_road_crossing_itself_or_running_inside_another_is_blocked() {
        let limits = RoadLimits {
            width: 12.0,
            steepest: 0.1,
            tightest: 0.0,
        };
        let points = [Vec3::ZERO, Vec3::new(30.0, 0.0, 0.0)];
        // A short leg turning hard bends tighter than the road is wide.
        let tight = shape_blocked(&points, &[Vec3::new(32.0, 0.0, 3.0)], limits, &[]);
        assert!(matches!(tight, Some(Blocked::Tight { .. })), "{tight:?}");
        assert_eq!(
            tight.unwrap().text(),
            "The road can't bend tighter than 2 m here"
        );
        // A long gentle one doesn't.
        assert_eq!(
            shape_blocked(&points, &[Vec3::new(70.0, 0.0, 12.0)], limits, &[]),
            None
        );
        // Round a block and back across its first leg.
        let square = [
            Vec3::ZERO,
            Vec3::new(60.0, 0.0, 0.0),
            Vec3::new(60.0, 0.0, 60.0),
            Vec3::new(0.0, 0.0, 60.0),
        ];
        assert_eq!(
            shape_blocked(&square, &[Vec3::new(20.0, 0.0, -40.0)], limits, &[]),
            Some(Blocked::CrossesItself)
        );
        // Along the middle of a road already there.
        let other = [NearbyRoad {
            line: (0..=100)
                .map(|x| Vec3::new(x as f32 - 50.0, 0.0, 0.0))
                .collect(),
            half: 6.0,
            ..NearbyRoad::default()
        }];
        let beside = [Vec3::new(-30.0, 0.0, 2.0), Vec3::new(-20.0, 0.0, 2.0)];
        assert_eq!(
            shape_blocked(&beside, &[Vec3::new(20.0, 0.0, 2.0)], limits, &other),
            Some(Blocked::RunsAlong)
        );
        // Across it, or ending on it as a side road does, is fine.
        let side = [Vec3::new(0.0, 0.0, -40.0), Vec3::new(0.0, 0.0, -20.0)];
        assert_eq!(
            shape_blocked(&side, &[Vec3::new(0.0, 0.0, 30.0)], limits, &other),
            None
        );
        assert_eq!(shape_blocked(&side, &[Vec3::ZERO], limits, &other), None);
    }

    #[test]
    fn a_road_too_close_over_another_is_blocked_and_one_high_enough_passes() {
        let limits = RoadLimits {
            width: 12.0,
            steepest: 0.2,
            tightest: 0.0,
        };
        let other = [NearbyRoad {
            line: (0..=100)
                .map(|x| Vec3::new(x as f32 - 50.0, 0.0, 0.0))
                .collect(),
            half: 6.0,
            ..NearbyRoad::default()
        }];
        // Crossing it level a little over its middle: too close to pass.
        let near = [Vec3::new(0.0, 8.0, -60.0), Vec3::new(0.0, 8.0, -30.0)];
        let blocked = shape_blocked(&near, &[Vec3::new(0.0, 8.0, 40.0)], limits, &other);
        assert!(
            matches!(blocked, Some(Blocked::Clearance { have, need }) if have == 8.0 && need > 18.0),
            "{blocked:?}"
        );
        // Short, to a tenth of the unit shown.
        let text =
            axcenity_editor_kit::lengths::showing(axcenity_core::units::LengthUnit::Metres, || {
                blocked.unwrap().text()
            });
        assert_eq!(text, "Too close to another road: 2.8 m apart, needs 6.4 m");
        // Well over it: a bridge passing over, not a problem.
        let high = [Vec3::new(0.0, 25.0, -60.0), Vec3::new(0.0, 25.0, -30.0)];
        assert_eq!(
            shape_blocked(&high, &[Vec3::new(0.0, 25.0, 40.0)], limits, &other),
            None
        );
    }

    #[test]
    fn a_leg_too_steep_or_too_sharp_is_blocked_and_the_card_says_why() {
        let limits = RoadLimits {
            width: 20.0,
            steepest: 0.1,
            tightest: 0.0,
        };
        let points = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(20.0, 0.0, 0.0)];
        // 1 up in 20 is 5%: fine.
        assert_eq!(blocked(&points, Vec3::new(40.0, 1.0, 0.0), limits), None);
        // 3 up in 20 is 15%.
        let steep = blocked(&points, Vec3::new(40.0, 3.0, 0.0), limits).unwrap();
        assert!(matches!(steep, Blocked::Steep { .. }));
        // (Tests run in English.)
        {
            assert_eq!(steep.text(), "Too steep: 15%, the most is 10%");
            // A right-angle turn is allowed; a hairpin isn't.
            assert_eq!(blocked(&points, Vec3::new(20.0, 0.0, 20.0), limits), None);
            let sharp = blocked(&points, Vec3::new(10.0, 0.0, 10.0), limits).unwrap();
            assert_eq!(sharp.text(), "Too sharp: a 135° turn, the most is 90°");
            // The card: length, slope, and the reason.
            let input = RoadToolInput {
                points: points.to_vec(),
                hover: Some(Vec3::new(40.0, 3.0, 0.0)),
                typed: String::new(),
                blocked: Some(steep),
                ..RoadToolInput::default()
            };
            let card = axcenity_editor_kit::lengths::showing(
                axcenity_core::units::LengthUnit::Units,
                || card_text(&input, points[1], Vec3::new(40.0, 3.0, 0.0)),
            );
            let lines: Vec<&str> = card.lines().collect();
            assert_eq!(lines.len(), 3, "{card}");
            // Plain Units read as metres (the second town block walk,
            // 2026-12-30, read a bare "110.643").
            assert_eq!(lines[0], "7 m", "{card}");
            assert_eq!(lines[1], "Slope 15% up (1:7)");
            assert_eq!(lines[2], "Too steep: 15%, the most is 10%");
        }
        assert_eq!(slope_text(0.0), axcenity_locale::tr("Level"));
    }

    #[test]
    fn a_leg_shorter_than_half_the_road_is_wide_is_not_judged() {
        let limits = RoadLimits {
            width: 12.0,
            steepest: 0.12,
            tightest: 0.0,
        };
        let points = [Vec3::new(190.0, 0.4, 0.0), Vec3::new(285.0, 0.0, 0.0)];
        // The mouse 0.6 past the last point, a little higher (the walk's
        // 85%): no card, and a click there places nothing.
        let by_it = Vec3::new(285.6, 0.5, 0.0);
        assert!(too_close(points[1], by_it, limits));
        assert_eq!(blocked(&points, by_it, limits), None);
        // Half the width on, the same rise is judged.
        let on = Vec3::new(291.0, 5.0, 0.0);
        assert!(!too_close(points[1], on, limits));
        assert!(matches!(
            blocked(&points, on, limits),
            Some(Blocked::Steep { .. })
        ));
    }

    #[test]
    fn a_point_past_the_ground_meets_only_the_plane_and_says_so() {
        let mut world = World::new();
        let down = axcenity_scene::Ray {
            origin: Vec3::new(300.0, 50.0, 0.0),
            direction: Vec3::NEG_Y,
        };
        // An empty world: the plane at 0 is the ground.
        assert!(!has_ground(&world));
        assert_eq!(
            surface_point(&world, down),
            Some((Vec3::new(300.0, 0.0, 0.0), false))
        );
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        assert!(has_ground(&world));
        assert_eq!(
            Blocked::NothingUnder.text(),
            "There's no ground under it"
        );
        let short = axcenity_editor_kit::lengths::showing(
            axcenity_core::units::LengthUnit::Metres,
            || Blocked::TooShort { least: 20.0 }.text(),
        );
        assert_eq!(
            short,
            "It's too close to the last point: a leg needs at least 7 m"
        );
    }

    #[test]
    fn a_railway_curving_tighter_than_its_line_speed_lets_it_is_blocked() {
        // A main line at 100 km/h curves no tighter than 455 m round.
        let tightest = (axcenity_procedural::rail::tightest_radius(100.0) / 0.35) as f32;
        let limits = RoadLimits {
            width: 20.0,
            steepest: 0.025,
            tightest,
        };
        let points = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(200.0, 0.0, 0.0)];
        // A gentle bend is fine; a 17° one over 70 m legs is too tight.
        assert_eq!(blocked(&points, Vec3::new(400.0, 0.0, 6.0), limits), None);
        let tight = blocked(&points, Vec3::new(400.0, 0.0, 60.0), limits).unwrap();
        let Blocked::TightForSpeed { radius, most } = tight else {
            panic!("{tight:?}");
        };
        assert!(radius < most && most == tightest, "{radius} {most}");
        assert!(
            tight.text().starts_with("Too tight for its line speed: a "),
            "{}",
            tight.text()
        );
        assert!(
            tight.text().contains("the tightest is 456 m"),
            "{}",
            tight.text()
        );
        // And the speed such a curve suits, for a slower line.
        assert!(
            tight.text().ends_with("It suits 50 km/h."),
            "{}",
            tight.text()
        );
        // A road has no such limit.
        let road = RoadLimits {
            tightest: 0.0,
            ..limits
        };
        assert_eq!(blocked(&points, Vec3::new(400.0, 0.0, 60.0), road), None);
    }

    #[test]
    fn a_leg_running_straight_on_shows_no_angle_but_a_turn_does() {
        let back = Some(Vec2::new(-10.0, 0.0));
        assert!(straight_on(back, Vec2::new(25.0, 0.0)));
        // Off by less than the label's tenth of a degree.
        assert!(straight_on(back, Vec2::new(25.0, 0.01)));
        assert!(!straight_on(back, Vec2::new(25.0, 1.0)));
        assert!(!straight_on(back, Vec2::new(0.0, 25.0)));
        // A first leg has no leg before it to run on from.
        assert!(!straight_on(None, Vec2::new(25.0, 0.0)));
    }

    #[test]
    fn a_height_dragged_reads_where_the_mouse_points_on_the_upright_line_through_the_point() {
        use axcenity_render::Camera;
        // Looking level along -Z from 10 up: the screen's middle row is
        // 10 high wherever the upright line stands ahead.
        let camera = Camera {
            position: Vec3::new(0.0, 10.0, 50.0),
            look_at: Vec3::new(0.0, 10.0, 0.0),
            fov_y_degrees: 60.0,
        };
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let screen = Screen::new(camera, rect);
        let point = Vec3::new(0.0, 2.0, 0.0);
        let middle = egui::pos2(400.0, 300.0);
        let y = height_on_upright(&screen, point, middle).unwrap();
        assert!((y - 10.0).abs() < 1e-3, "{y}");
        // Higher on the screen is higher up the line, through its point
        // where the point is drawn.
        let at = screen.point(point + Vec3::Y * 6.0).unwrap();
        let y = height_on_upright(&screen, point, at).unwrap();
        assert!((y - 8.0).abs() < 1e-2, "{y}");
        // Looking straight down the line, it can't be read.
        let down = Camera {
            position: Vec3::new(0.0, 50.0, 0.01),
            look_at: Vec3::new(0.0, 0.0, 0.0),
            fov_y_degrees: 60.0,
        };
        let screen = Screen::new(down, rect);
        assert!(height_on_upright(&screen, Vec3::ZERO, middle).is_none());
    }
}
