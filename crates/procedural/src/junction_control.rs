//! What a paved road puts up where it meets a bigger one, by its
//! `JunctionControl` (`Enum.TerrainPathJunctionControl`): a YIELD or STOP
//! sign at each of its stop lines, STOP signs with ALL WAY plaques on
//! every way in, or a mast arm traffic signal over every way in, the two
//! roads' signals taking turns. A junction gets the more of what its two
//! roads ask for (None, Yield, Stop, AllWayStop, then Signals); a road
//! coming into a roundabout always gets Yield, and the ring nothing.
//!
//! Everything it puts up is a RoadSign or a TrafficSignal (each a
//! generator of its own) made by the road that gives way, as its results:
//! made again with the road, never saved. Right-hand traffic: a sign
//! stands at the near right corner, 2 ft behind the curb just before its
//! curb return begins (and no nearer the junction than the stop line), and
//! a signal's pole at the far right corner, at the back of the corner
//! behind the sidewalk on the line through the curb ramp, its arm reaching
//! back over the lanes coming in and carrying a street name sign for the
//! street it crosses. Both stay clear of the curb ramp in the middle of
//! the return and the crosswalks. Where a way in has no corner on that
//! side (the straight side of a T), a sign stands just off the road's
//! edge and a pole behind the sidewalk.
//!
//! It reads only `junctions`' public API: where the stop lines are
//! ([`junctions::stop_lines`]) and the mouths and corners
//! ([`junctions::layout`]). Behavior: `docs/editor/traffic-control.md`.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use glam::DVec2;

use crate::add_instance;
use crate::junctions::{self, Corner, Meeting, Paved, StopLine, right};
use crate::paths::PathSettings;

/// Units (2 ft) past a road's edge, or in from a curb return, a sign's
/// post or a signal's pole stands.
const SET_BACK: f64 = 1.75;
/// Seconds of a junction's signal cycle: each road's green and yellow,
/// then a second of all red before the other's green.
const GREEN: f64 = 25.0;
const YELLOW: f64 = 4.0;
const ALL_RED: f64 = 1.0;
/// Units past the end of a curb return a post stands, clear of the
/// curb ramp in its middle.
const RAMP_CLEAR: f64 = 1.0;
/// Units behind the back of a sidewalk a signal's pole stands: its
/// footing (15 in round) and a foot more.
const POLE_BEHIND: f64 = 2.2;
/// How tall a sign stands from its foot to its top (the RoadSign's
/// default `Size.Y`: a 7 ft bottom over a sidewalk).
const SIGN_HEIGHT: f32 = 8.3;

/// What a junction is controlled by, from least to most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    None,
    Yield,
    Stop,
    AllWayStop,
    Signals,
}

impl Control {
    /// The `JunctionControl` of the TerrainPath `id` (None if it has none).
    pub fn of(world: &World, id: InstanceId) -> Control {
        match world.get(id).and_then(|i| i.property("JunctionControl")) {
            Some(Value::EnumItem(item)) => match item.item.as_str() {
                "Yield" => Control::Yield,
                "Stop" => Control::Stop,
                "AllWayStop" => Control::AllWayStop,
                "Signals" => Control::Signals,
                _ => Control::None,
            },
            _ => Control::None,
        }
    }

    /// Whether the bigger road's ways in get devices too.
    pub(crate) fn every_way(self) -> bool {
        matches!(self, Control::AllWayStop | Control::Signals)
    }
}

/// One way into a junction: where traffic comes from and what stands
/// beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Approach {
    /// The way traffic drives in, seen from above (unit length).
    pub arriving: DVec2,
    /// Whether it's the bigger road's way in (its signals take the
    /// other turn).
    pub major: bool,
    /// Where its sign or signal pole stands (X and Z) and the ground's
    /// height there.
    pub at: DVec2,
    pub ground: f32,
    /// How far its signal's arm reaches back over the lanes coming in.
    pub reach: f64,
    /// Lanes coming in.
    pub lanes: u32,
    /// The street it crosses, for the street name sign on its signal's
    /// arm (empty for none).
    pub street: String,
}

/// The name a road shows on street name signs: its `StreetName`, or its
/// Spline's name once renamed (not a drawn road's own, such as Street2).
pub fn street_name(world: &World, id: InstanceId) -> String {
    let Some(road) = world.get(id) else {
        return String::new();
    };
    if let Some(Value::String(name)) = road.property("StreetName")
        && !name.trim().is_empty()
    {
        return name.trim().to_owned();
    }
    let Some(spline) = road.parent().and_then(|p| world.get(p)) else {
        return String::new();
    };
    let name = spline.name().trim();
    let stem = name
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end();
    let drawn = stem == "Spline"
        || crate::paths::PathPreset::ALL
            .iter()
            .any(|preset| preset.name() == stem);
    if drawn {
        String::new()
    } else {
        name.to_owned()
    }
}

/// The junctions the road `id` gives way at, each with what controls it
/// and its ways in. Empty when neither road at any of them asks for
/// anything (the usual case, read without laying anything out).
pub fn approaches(world: &World, id: InstanceId) -> Vec<(Control, Vec<Approach>)> {
    let own = Control::of(world, id);
    let asks = |road| Control::of(world, road) != Control::None;
    let intersection_asks = |i: InstanceId| {
        crate::intersections::Intersection::of(world, i)
            .is_some_and(|i| i.control.is_some_and(|c| c != Control::None))
    };
    if own == Control::None
        && !world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .any(asks)
        && !world
            .all_below(world.workspace(), |class| class == ClassName::Intersection)
            .into_iter()
            .any(intersection_asks)
    {
        return Vec::new();
    }
    let spacing = crate::roads::SPACING;
    let all = Paved::all(world, spacing);
    let Some(me) = all.iter().find(|road| road.id == id) else {
        return Vec::new();
    };
    let others: Vec<Paved> = all.iter().filter(|road| road.id != id).cloned().collect();
    let (_, meetings) = junctions::layout(me, &others, |_, _| 0.0);
    let stops: Vec<StopLine> = junctions::stop_lines(world, id)
        .into_iter()
        .filter(|stop| stop.gives_way)
        .collect();
    // The Intersections that change this road's junctions.
    let held: Vec<(DVec2, Vec<InstanceId>, crate::intersections::Intersection)> =
        if me.intersections.is_empty() && others.iter().all(|o| o.intersections.is_empty()) {
            Vec::new()
        } else {
            crate::intersections::junctions(world)
                .into_iter()
                .filter(|junction| junction.roads.contains(&id))
                .filter_map(|junction| {
                    let held =
                        crate::intersections::Intersection::of(world, junction.intersection?)?;
                    Some((junction.middle, junction.roads, held))
                })
                .collect()
        };
    let mut found = Vec::new();
    for group in junctions_of(me, &others, &meetings) {
        // An Intersection there says what controls it, and whether this
        // road has the way.
        let over = held
            .iter()
            .filter(|(_, roads, _)| roads.contains(&group.major.id))
            .map(|(middle, _, held)| (middle.distance(group.center), held))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, held)| held);
        let control = over
            .and_then(|i| i.control)
            .unwrap_or_else(|| own.max(Control::of(world, group.major.id)));
        let main = over.and_then(|i| i.main_road) == Some(id);
        if control == Control::None || main && !control.every_way() {
            continue;
        }
        let mut settings = me.settings.clone();
        if let Some(crosswalks) = over.and_then(|i| i.crosswalks) {
            settings.crosswalks = crosswalks;
        }
        // Each mouth's stop line: the one ahead of it, facing the way in.
        let lines: Vec<(&Meeting, &StopLine)> = group
            .meetings
            .iter()
            .filter_map(|meeting| {
                let mouth = &meeting.mouth;
                let reach = junctions::stop_distance(&settings) + mouth.clear();
                let line = mouth.point + mouth.out * reach;
                let stop = stops
                    .iter()
                    .filter(|stop| {
                        DVec2::new(f64::from(stop.arriving.x), f64::from(stop.arriving.y))
                            .dot(-mouth.out)
                            > 0.9
                    })
                    .map(|stop| (seen_from_above(stop).distance(line), stop))
                    .filter(|(off, stop)| *off < f64::from(stop.half_width) + 12.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0))?
                    .1;
                Some((*meeting, stop))
            })
            .collect();
        // Traffic coming into a roundabout gives way to it, whatever was
        // asked, and its ring never stops.
        let control = if lines.iter().any(|(_, stop)| stop.roundabout) {
            Control::Yield
        } else {
            control
        };
        let corners: Vec<Corner> = group
            .meetings
            .iter()
            .flat_map(|m| m.mouth.corners.iter().map(|(_, corner)| *corner))
            .collect();
        let mut ways = Vec::new();
        let mut ground = None;
        for (meeting, stop) in &lines {
            let mouth = &meeting.mouth;
            let surface = stop.middle.y - crate::roads::LINE_RISE as f32;
            ground.get_or_insert(surface);
            ways.push(way(
                -mouth.out,
                false,
                group.center,
                &me.settings,
                &group.major.settings,
                &corners,
                control,
                surface,
                Some((seen_from_above(stop) - group.center).dot(mouth.out)),
                street_name(world, group.major.id),
            ));
        }
        let Some(surface) = ground else {
            continue;
        };
        if control.every_way() {
            for arriving in [group.tangent, -group.tangent] {
                ways.push(way(
                    arriving,
                    true,
                    group.center,
                    &group.major.settings,
                    &me.settings,
                    &corners,
                    control,
                    surface,
                    Some(
                        f64::from(me.settings.width) / 2.0
                            + junctions::stop_distance(&group.major.settings),
                    ),
                    street_name(world, id),
                ));
            }
        }
        found.push((control, ways));
    }
    found
}

/// The middle of a stop line seen from above.
fn seen_from_above(stop: &StopLine) -> DVec2 {
    DVec2::new(f64::from(stop.middle.x), f64::from(stop.middle.z))
}

/// The mouths of `me` that open out of one bigger road at one spot: a
/// road crossing another gives way on both sides of it.
struct Junction<'a> {
    major: &'a Paved,
    center: DVec2,
    /// The bigger road's own way there.
    tangent: DVec2,
    meetings: Vec<&'a Meeting>,
}

fn junctions_of<'a>(me: &Paved, others: &'a [Paved], meetings: &'a [Meeting]) -> Vec<Junction<'a>> {
    let mut found: Vec<Junction<'a>> = Vec::new();
    for meeting in meetings {
        let mouth = &meeting.mouth;
        // The bigger road it opens out of: the one whose edge the mouth
        // is on, at the spot along it the mouth says.
        let Some((major, near)) = others
            .iter()
            .filter_map(|road| {
                let near = junctions::nearest(&road.plan, &road.along, mouth.point)?;
                let off = (near.offset.abs() - f64::from(road.settings.width) / 2.0).abs()
                    + (near.along - mouth.major_along).abs();
                Some((off, road, near))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(off, ..)| *off < 1.0)
            .map(|(_, road, near)| (road, near))
        else {
            continue;
        };
        let center = near.point;
        let close = f64::from(me.settings.width.max(major.settings.width));
        match found
            .iter_mut()
            .find(|j| j.major.id == major.id && j.center.distance(center) < close)
        {
            Some(junction) => junction.meetings.push(meeting),
            None => found.push(Junction {
                major,
                center,
                tangent: near.tangent.normalize_or_zero(),
                meetings: vec![meeting],
            }),
        }
    }
    found
}

/// The way in `arriving` along `road` into the junction at `center`,
/// across `crossing`: its sign at the near right corner, or its signal's
/// pole at the far right one, and how far back from `center` its stop
/// line stands (no sign stands nearer).
#[allow(clippy::too_many_arguments)]
fn way(
    arriving: DVec2,
    major: bool,
    center: DVec2,
    road: &PathSettings,
    crossing: &PathSettings,
    corners: &[Corner],
    control: Control,
    surface: f32,
    stop: Option<f64>,
    street: String,
) -> Approach {
    let side = right(arriving);
    let half = f64::from(road.width) / 2.0;
    let across = f64::from(crossing.width) / 2.0;
    let far = control == Control::Signals;
    let ahead = if far { 1.0 } else { -1.0 };
    let corner = corners
        .iter()
        .filter(|c| {
            let d = c.center - center;
            d.dot(arriving) * ahead > 0.0 && d.dot(side) > 0.0
        })
        .min_by(|a, b| {
            a.center
                .distance(center)
                .total_cmp(&b.center.distance(center))
        });
    // How far behind a road's edge its sidewalk ends, and a signal's pole
    // (its footing clear) stands behind that.
    let behind = |path: &PathSettings| {
        let curb = if path.curbs {
            f64::from(crate::paths::CURB_WIDTH)
        } else {
            0.0
        };
        let walk = f64::from(path.sidewalk.max(0.0));
        let verge = if walk > 0.0 {
            f64::from(path.verge.max(0.0))
        } else {
            0.0
        };
        curb + verge + walk + POLE_BEHIND
    };
    let at = match corner {
        // A signal's pole stands in the corner behind the sidewalk, on the
        // line from the corner's middle through the curb ramp: out of the
        // ramp, both crosswalks and the walk between them.
        Some(c) if far => {
            let back = behind(road).max(behind(crossing));
            let out = (c.point - c.center).normalize_or_zero();
            c.center + out * (c.radius - back)
        }
        // A sign stands just before the curb return, on this road's own
        // edge: its middle is where the curb ramp is.
        Some(c) => {
            let end = [c.minor_tangent, c.major_tangent]
                .into_iter()
                .max_by(|p, q| {
                    ((*p - center).dot(arriving) * ahead)
                        .total_cmp(&((*q - center).dot(arriving) * ahead))
                })
                .unwrap_or(c.point);
            end + arriving * (ahead * RAMP_CLEAR) + side * SET_BACK
        }
        // The straight side of a T: a signal's pole stands behind that
        // side's sidewalk, between its crosswalks, and a sign just off
        // the road.
        None if far => {
            let (along, out) = if major {
                (across + SET_BACK, half + behind(road))
            } else {
                (across + behind(crossing), half + SET_BACK)
            };
            center + arriving * along + side * out
        }
        None => center - arriving * across + side * (half + SET_BACK),
    };
    // A sign stands no nearer the junction than the stop line.
    let at = match stop {
        Some(back) if !far => {
            let short = back + (at - center).dot(arriving);
            if short > 0.0 {
                at - arriving * short
            } else {
                at
            }
        }
        _ => at,
    };
    let ground = surface + if road.curbs { road.curb_height } else { 0.0 };
    // From the pole back to the road's middle, less a little.
    let reach = ((at - center).dot(side) - 1.0).max(4.0);
    Approach {
        arriving,
        major,
        at,
        ground,
        reach,
        lanes: road.lanes_each_way.max(1),
        street,
    }
}

/// Puts up what the road `id` (`path`) asks for at its junctions, as its
/// results.
pub(crate) fn add(world: &mut World, id: InstanceId, path: &PathSettings) -> Vec<InstanceId> {
    if matches!(
        path.surface,
        crate::paths::Surface::None | crate::paths::Surface::Track
    ) {
        return Vec::new();
    }
    let mut results = Vec::new();
    for (control, ways) in approaches(world, id) {
        for way in ways {
            results.extend(put_up(world, id, control, &way));
        }
    }
    results
}

fn put_up(
    world: &mut World,
    road: InstanceId,
    control: Control,
    way: &Approach,
) -> Option<InstanceId> {
    // Its face (-Z) looks back at the traffic coming in.
    let turn = way.arriving.x.atan2(way.arriving.y).to_degrees() as f32;
    let orientation = Value::Vector3(Vector3::new(0.0, turn, 0.0));
    let (x, z) = (way.at.x as f32, way.at.y as f32);
    let item = |enumeration: &str, name: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enumeration.to_owned(),
            item: name.to_owned(),
        })
    };
    match control {
        Control::None => None,
        Control::Signals => {
            let cycle = 2.0 * (GREEN + YELLOW + ALL_RED);
            add_instance(
                world,
                road,
                ClassName::TrafficSignal,
                "JunctionSignal",
                vec![
                    ("Position", Value::Vector3(Vector3::new(x, way.ground, z))),
                    ("Orientation", orientation),
                    (
                        "Reach",
                        Value::Number(
                            way.reach
                                .max(f64::from(crate::signals::street_sign_needs(&way.street)))
                                .clamp(4.0, 90.0),
                        ),
                    ),
                    ("Heads", Value::Number(f64::from(way.lanes.min(4)))),
                    ("StreetName", Value::String(way.street.clone())),
                    ("GreenTime", Value::Number(GREEN)),
                    ("YellowTime", Value::Number(YELLOW)),
                    ("RedTime", Value::Number(cycle - GREEN - YELLOW)),
                    (
                        "Offset",
                        Value::Number(if way.major { 0.0 } else { cycle / 2.0 }),
                    ),
                ],
            )
        }
        _ => {
            let (sign, plaque, name) = match control {
                Control::Yield => ("Yield", "None", "YieldSign"),
                Control::AllWayStop => ("Stop", "AllWay", "StopSign"),
                _ => ("Stop", "None", "StopSign"),
            };
            add_instance(
                world,
                road,
                ClassName::RoadSign,
                name,
                vec![
                    (
                        "Position",
                        Value::Vector3(Vector3::new(x, way.ground + SIGN_HEIGHT / 2.0, z)),
                    ),
                    ("Orientation", orientation),
                    ("Sign", item("RoadSignKind", sign)),
                    ("Plaque", item("RoadSignPlaque", plaque)),
                ],
            )
        }
    }
}
