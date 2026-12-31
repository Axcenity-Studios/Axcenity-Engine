//! The Transit panel's guided path (`docs/editor/transit-lines.md`): three
//! steps in order, one lit at a time: draw the track (the road tool with a
//! railway kind, its ghost and height keys), click it to add stations
//! (`viewport/line_tool.rs`, with a ghost platform under the pointer),
//! then Play to watch it run. Every later step says what it waits for, a
//! problem says what's wrong in a sentence with a button that fixes it
//! where one can, and everything else is under More options.

use axcenity_core::spline::ControlPoint;
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit::{self, LineRoute, LineSettings};
use eframe::egui;

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::viewport::line_tool::StationGhost;
use crate::widgets::Tip;
use axcenity_render::glam::{Vec2, Vec3};

/// The kind of track step 1 draws: two tracks, so trains can pass.
pub(in crate::app) const TRACK_KIND: PathPreset = PathPreset::DoubleTrack;

/// Seconds after "Play to watch it run" that a train comes into the
/// first stop.
pub(in crate::app) const WATCH_ARRIVES: f64 = 5.0;

/// The kind of road step 1 draws for a bus line: a town street, with
/// pavements for its stops.
pub(in crate::app) const ROAD_KIND: PathPreset = PathPreset::Street;

/// How far apart two railway ends may be for "Join the tracks", in
/// metres. Further than this, a gap wants new track, not a nudge.
const JOIN_REACH_M: f64 = 40.0;

/// Metres in a world unit.
const METRES: f64 = 0.35;

/// Where a newcomer is on the path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Step {
    /// There's no railway yet.
    Track,
    /// A railway, but fewer than two stations on the line.
    Stations,
    /// Two stations or more: Play shows it running.
    Run,
}

/// The step a line is at, with `railways` in the world and `stops` on it.
pub(in crate::app) fn step_of(railways: usize, stops: usize) -> Step {
    if railways == 0 {
        Step::Track
    } else if stops < 2 {
        Step::Stations
    } else {
        Step::Run
    }
}

/// How a step's card looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Card {
    Done,
    Now,
    Later,
}

/// Where the panel's line was when the Console last spoke of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Said {
    Drawing,
    Adding,
    Idle,
}

/// One step's card: its number (a tick when done), its title, a short
/// summary on the right, and what's inside.
pub(in crate::app) fn card(
    ui: &mut egui::Ui,
    number: u8,
    title: &str,
    state: Card,
    summary: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    let palette = theme::palette(ui.ctx());
    let (fill, stroke) = match state {
        Card::Now => (palette.accent_soft, palette.accent),
        _ => (palette.surface, palette.border),
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_enabled_ui(state != Card::Later, |ui| {
                ui.horizontal(|ui| {
                    let (mark, color) = match state {
                        Card::Done => (icons::CHECK.to_owned(), palette.success),
                        Card::Now => (number.to_string(), palette.accent),
                        Card::Later => (number.to_string(), palette.text_weak),
                    };
                    ui.label(egui::RichText::new(mark).strong().color(color));
                    ui.label(egui::RichText::new(title).strong());
                    if !summary.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(summary).weak());
                        });
                    }
                });
                body(ui);
            });
        });
    ui.add_space(4.0);
}

/// A railway end that "Join the tracks" can move: the end point of one
/// railway's Spline, and where the other railway's end is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Join {
    /// The SplinePoint to move.
    pub point: InstanceId,
    /// Where to move it: the other railway's end point.
    pub to: Vector3,
    /// How far apart they are now, in metres.
    pub metres: f64,
}

/// The Spline points at each end of the railway `path` (first, last).
fn end_points(world: &World, path: InstanceId) -> Option<[(InstanceId, Vector3); 2]> {
    let spline = world.get(path)?.parent()?;
    let points: Vec<(InstanceId, Vector3)> = world
        .get(spline)?
        .children()
        .iter()
        .filter(|&&c| {
            world
                .get(c)
                .is_some_and(|i| i.class() == ClassName::SplinePoint)
        })
        .filter_map(|&c| Some((c, ControlPoint::of(world, c)?.position)))
        .collect();
    Some([*points.first()?, *points.last()?])
}

/// How to join the railways of two stops that no railway joins: the
/// nearest pair of their ends, when they're within [`JOIN_REACH_M`].
/// The second stop's railway end moves onto the first's.
pub(in crate::app) fn join_for(world: &World, from: InstanceId, to: InstanceId) -> Option<Join> {
    if from == to {
        return None;
    }
    let a = end_points(world, from)?;
    let b = end_points(world, to)?;
    let mut best: Option<Join> = None;
    for (_, at) in a {
        for (point, p) in b {
            let d = ((p.x - at.x).powi(2) + (p.y - at.y).powi(2) + (p.z - at.z).powi(2)).sqrt();
            let metres = f64::from(d) * METRES;
            if best.is_none_or(|j| metres < j.metres) {
                best = Some(Join {
                    point,
                    to: at,
                    metres,
                });
            }
        }
    }
    best.filter(|j| j.metres <= JOIN_REACH_M)
}

/// The Station `line`'s last stop calls at, if it calls at one.
pub(in crate::app) fn last_station(world: &World, line: InstanceId) -> Option<InstanceId> {
    let stop = *transit::stops_of(world, line).last()?;
    match world.get(stop)?.property("Station")? {
        Value::Instance(Some(station)) => Some(*station),
        _ => None,
    }
}

/// The Scene view's ghost for a click at `spot` (the line's stop
/// `next`) that does `click`, its platforms `long` units long.
pub(in crate::app) fn station_ghost(
    spot: Vec3,
    next: usize,
    click: transit::StationClick,
    long: f64,
    last: Option<InstanceId>,
    fewer: Option<usize>,
) -> StationGhost {
    use axcenity_procedural::rail::station::TooClose;
    let (outline, fits, words) = match click {
        // The stop just added: a second click (a double-click) mustn't
        // add it again, so it isn't offered.
        transit::StationClick::At(station) if Some(station.id) == last => {
            let name = if station.name.is_empty() {
                tr("This station").to_owned()
            } else {
                station.name
            };
            (
                Vec::new(),
                false,
                tr_args(
                    "{name} is stop {number}: click further along for the next one.",
                    &[("name", &name), ("number", &(next - 1))],
                ),
            )
        }
        transit::StationClick::At(station) => {
            let name = if station.name.is_empty() {
                tr("this station").to_owned()
            } else {
                station.name
            };
            (
                Vec::new(),
                true,
                tr_args(
                    "Click to add {name} as stop {number}",
                    &[("name", &name), ("number", &next)],
                ),
            )
        }
        transit::StationClick::New { footprint, at, .. } => {
            // Too near the track's end, it goes as near as it fits: the
            // ghost shows where.
            let slid = Vec3::new(at.x as f32 - spot.x, 0.0, at.z as f32 - spot.z).length()
                > (1.0 / METRES) as f32;
            let words = if let Some(cars) = fewer {
                // The line's first station on a short track: its trains
                // fitted so a second one fits too.
                tr_args(
                    "Click to add station {number} here, for {cars}-car trains so two stations fit this track",
                    &[("number", &next), ("cars", &cars)],
                )
            } else if slid {
                tr_args(
                    "Click to add station {number}, as near here as it fits",
                    &[("number", &next)],
                )
            } else {
                tr_args("Click to add station {number} here", &[("number", &next)])
            };
            (
                footprint
                    .outline
                    .iter()
                    .map(|quad| quad.map(|c| c.as_vec3()))
                    .collect(),
                true,
                words,
            )
        }
        transit::StationClick::Blocked { why, outline } => {
            // A track too short for this line's trains but long enough
            // for shorter ones: a click takes those, there and then.
            let fits = fewer.is_some();
            let words = match (why, fewer) {
                // Too near another station, but shorter trains (and the
                // line's own stations shortened with them) make room.
                (TooClose::NearStation { name, .. }, Some(cars)) => tr_args(
                    "Too near {name} for this line's trains. Click to use {cars}-car trains and add the station.",
                    &[("name", &name), ("cars", &cars)],
                ),
                (why, _) => refusal_words(why, long),
            };
            let outline = outline
                .iter()
                .map(|quad| quad.map(|c| c.as_vec3()))
                .collect();
            (outline, fits, words)
        }
    };
    StationGhost {
        spot,
        outline,
        fits,
        words,
    }
}

/// Why no station of platforms `long` units long goes where it was
/// clicked, and what to do, in words.
pub(in crate::app) fn refusal_words(
    why: axcenity_procedural::rail::station::TooClose,
    long: f64,
) -> String {
    use axcenity_procedural::rail::station::TooClose;
    match why {
        TooClose::NearEnd { .. } => tr_args(
            "Too near the end of the track: a station needs {metres} m of platform and 10 m of track past each end.",
            &[("metres", &(long * METRES).round())],
        ),
        TooClose::NearStation { name, metres } if metres < 1.0 => tr_args(
            "That would overlap {name}'s platforms: stations need 30 m between them.",
            &[("name", &name)],
        ),
        TooClose::NearStation { name, metres } => tr_args(
            "Too near {name} ({metres} m): stations need 30 m between their platforms.",
            &[("name", &name), ("metres", &metres.round())],
        ),
        TooClose::NoRailway => tr("No track here.").to_owned(),
        TooClose::TooShort { metres, cars } if cars > 0 => tr_args(
            "This track is {metres} m long, too short for this line's trains. Click to use {cars}-car trains and add the station.",
            &[("metres", &metres.round()), ("cars", &cars)],
        ),
        TooClose::TooShort { metres, .. } => tr_args(
            "This track is {metres} m long: a station needs at least {need} m. Draw more track first.",
            &[
                ("metres", &metres.round()),
                (
                    "need",
                    &(axcenity_procedural::rail::station::platform_for(1) * METRES + 20.0).round(),
                ),
            ],
        ),
    }
}

/// What a problem offers to fix it.
enum Fix {
    Join(Join),
    AddStation,
}

impl EditorApp {
    /// The railway each of the line's stops is on, in stop order (None
    /// where it's at none).
    fn stop_railways(&self, found: &LineRoute) -> Vec<Option<InstanceId>> {
        let rails = transit::railways(&self.world);
        found
            .stops
            .iter()
            .map(|s| {
                s.on.and_then(|on| rails.get(on.railway).map(|(id, ..)| *id))
            })
            .collect()
    }

    /// The fix a problem of `found` offers, if any.
    fn fix_for(&self, found: &LineRoute, problem: &transit::Problem) -> Option<Fix> {
        let Some(stop) = problem.stop else {
            return (found.stops.len() < 2).then_some(Fix::AddStation);
        };
        let k = found.stops.iter().position(|s| s.id == stop)?;
        if found.stops.len() < 2 || found.route.is_some() {
            return None;
        }
        let on = self.stop_railways(found);
        let before = if k == 0 { found.stops.len() - 1 } else { k - 1 };
        join_for(&self.world, on[before]?, on[k]?).map(Fix::Join)
    }

    /// Moves a railway's end onto another's and makes the two one track
    /// (so no buffer stops stand between and one train runs through), as
    /// one undo step.
    pub(in crate::app) fn join_tracks(&mut self, join: Join) {
        let before = self.world.clone();
        let _ = self
            .world
            .set_property(join.point, "Position", Value::Vector3(join.to));
        let to = Vec3::new(join.to.x, join.to.y, join.to.z);
        let meets = self.meeting_tracks().into_iter().find(|&(.., a, b)| {
            Vec2::new(a.x - to.x, a.z - to.z).length() < 0.1
                || Vec2::new(b.x - to.x, b.z - to.z).length() < 0.1
        });
        if let Some((path, other, a, b)) = meets {
            self.join_into(path, other, (a, b));
        }
        self.history
            .record_world(&mut self.world, tr("Join the tracks").to_owned(), before);
        self.history.seal();
        self.generate_frame();
    }

    /// Total track length in the world, in metres.
    fn track_metres(&self) -> f64 {
        transit::railways(&self.world)
            .iter()
            .map(|(_, piece, _)| {
                piece
                    .line
                    .windows(2)
                    .map(|w| w[0].distance(w[1]))
                    .sum::<f64>()
            })
            .sum::<f64>()
            * METRES
    }

    /// Step 1 on: the road tool with the track kind; the line stays the
    /// panel's while the new railway is selected.
    pub(in crate::app) fn start_drawing_track(&mut self) {
        if self.edited_line().is_none() {
            self.insert_transit_line(transit::Mode::Metro);
        }
        let bus = self.edited_line_is_bus();
        self.transit.adding = false;
        if bus {
            if !self.road_tool.is_some_and(|k| !k.rail()) {
                self.toggle_road_tool(ROAD_KIND);
            }
        } else if !self.road_tool.is_some_and(|k| k.rail()) {
            self.toggle_road_tool(TRACK_KIND);
        }
        // The track is laid for the line's speed, so a slow line's curves
        // may be as tight as it can take (`rail::tightest_radius`).
        if !bus && let Some(speed) = self.edited_line_speed() {
            self.road_options.line_speed = speed;
        }
        self.transit.drawing_track = true;
        // More track carries the track there is on from its end, rather
        // than starting a second one (Paul: "I want to extend the train
        // track not make a new track"). Backspace lets go of the end, and
        // so does a first click behind it (a track beside this one).
        if !bus
            && self.viewport.road_tool.points.is_empty()
            && let Some((end, way)) = self.track_to_carry_on()
        {
            self.viewport.road_tool.points = vec![end];
            self.viewport.road_tool.carry_on = Some((end, way));
            self.viewport.road_tool.mode = self.road_draw.mode;
        }
    }

    /// The end "Draw more track" starts from: where the railway selected
    /// (or its Spline), else the only one, was drawn to, and the way it
    /// was going there.
    fn track_to_carry_on(&self) -> Option<(Vec3, Vec3)> {
        let rails = transit::railways(&self.world);
        let picked = self.selected.and_then(|id| {
            rails.iter().find(|(path, ..)| {
                *path == id || self.world.get(*path).and_then(|p| p.parent()) == Some(id)
            })
        });
        let (path, ..) = picked.or(match rails.as_slice() {
            [only] => Some(only),
            _ => None,
        })?;
        super::roads::drawn_on_from(&self.world, *path)
    }

    /// Whether the line the panel is making is a bus line.
    pub(in crate::app) fn edited_line_is_bus(&self) -> bool {
        self.edited_line()
            .and_then(|l| LineSettings::of(&self.world, l))
            .is_some_and(|s| !s.mode.on_rails())
    }

    /// What step 1 is about for the line: railways, or roads for a bus.
    pub(in crate::app) fn ways(&self, bus: bool) -> usize {
        if bus {
            transit::roads(&self.world).len()
        } else {
            transit::railways(&self.world).len()
        }
    }

    /// Each frame, while adding stations to a rail line: what a click at
    /// the track spot under the pointer would do, for the Scene view's
    /// ghost: call at the station there, put a new one (its platforms
    /// drawn blue), or why none fits (orange).
    /// The Stations a turn-back line calls at, in its stops' order: its
    /// trains call at each both ways, so Add stations doesn't add one
    /// again (a loop may come back round to one: none for a loop).
    pub(in crate::app) fn already_called(&self, line: InstanceId) -> Vec<InstanceId> {
        if LineSettings::of(&self.world, line).is_none_or(|s| s.looped) {
            return Vec::new();
        }
        self.line_stations(line)
    }

    pub(in crate::app) fn follow_station_ghost(&mut self) {
        if self.transit.moving_station.is_some() {
            return;
        }
        let spot = self.viewport.line_tool.track_spot();
        let Some(view) = self.transit.view.as_ref() else {
            return;
        };
        let Some(spot) = spot.filter(|_| view.adding && !view.bus) else {
            if let Some(view) = self.transit.view.as_mut() {
                view.ghost = None;
            }
            return;
        };
        let key = (
            self.world.revision_version(),
            (spot * 2.0).round().as_ivec3().to_array(),
        );
        if self.transit.ghost_for == Some(key) && view.ghost.is_some() {
            // The pointer moved a little, within the same half unit: the
            // same ghost, where the pointer is (else it'd hide, and the
            // marker would offer a station a click may refuse).
            if let Some(ghost) = self.transit.view.as_mut().and_then(|v| v.ghost.as_mut()) {
                ghost.spot = spot;
            }
            return;
        }
        let next = view.stops.len() + 1;
        self.transit.ghost_for = Some(key);
        let long = self.line_platform();
        let last = self
            .edited_line()
            .and_then(|line| last_station(&self.world, line));
        let calls = self
            .edited_line()
            .map(|line| self.already_called(line))
            .unwrap_or_default();
        let ghost = self
            .planned_station_click(spot.as_dvec3())
            .map(|(click, fewer)| match click {
                transit::StationClick::At(on) if Some(on.id) != last && calls.contains(&on.id) => {
                    let number = calls.iter().position(|&s| s == on.id).unwrap_or(0) + 1;
                    let name = if on.name.is_empty() {
                        tr("This station").to_owned()
                    } else {
                        on.name
                    };
                    StationGhost {
                        spot,
                        outline: Vec::new(),
                        fits: false,
                        words: crate::viewport::line_tool::already_words(&name, number),
                    }
                }
                click => station_ghost(spot, next, click, long, last, fewer),
            });
        if let Some(view) = self.transit.view.as_mut() {
            view.ghost = ghost;
        }
    }

    /// Step 3's Play: first the Scene view's camera goes low beside the
    /// line's first stop, on its platform, looking along the way the train
    /// leaves, so the person sees it go (from above and far away they
    /// didn't, 2026-12-29 walk). It's the ordinary camera: any camera key
    /// moves it, and a game whose character holds the camera keeps its own.
    pub(in crate::app) fn play_to_watch(&mut self) {
        if let Some((eye, target)) = self.watch_spot() {
            self.viewport.look_at(eye, target);
        }
        self.play();
        // Nobody waits for the timetable: once the game runs (starting
        // it can take seconds), its shared clock is moved so a train
        // comes in soon (`follow_transit_steps`). Stop, and any other
        // Play, put it back.
        self.transit.watching = self.playing();
    }

    /// Seconds to move the shared clock by so the edited line's next
    /// train comes into its first stop [`WATCH_ARRIVES`] seconds from
    /// `now`.
    pub(in crate::app) fn watch_shift(&mut self, now: f64) -> Option<f64> {
        let settings = LineSettings::of(&self.world, self.edited_line()?)?;
        let (_, found) = self.edited_route()?;
        let route = found.route.as_ref()?;
        let table = transit::timetable::LineTimetable::new(route, &settings)?;
        let (leg, stop) = coming_in(route)?;
        table.shift_to_arrive(leg, stop, now, WATCH_ARRIVES)
    }

    /// Where step 3's Play puts the camera, and what it looks at.
    pub(in crate::app) fn watch_spot(&mut self) -> Option<(Vec3, Vec3)> {
        let u = |metres: f64| metres / METRES;
        let (_, found) = self.edited_route()?;
        let leg = found.route.as_ref()?.legs.first()?.clone();
        let stop = leg.stops.first()?.clone();
        let on = found.stops.get(stop.stop).and_then(|s| s.on);
        let end = *leg.alongs.last()?;
        let at = transit::route::point_at(&leg.line, &leg.alongs, stop.along);
        let ahead =
            transit::route::point_at(&leg.line, &leg.alongs, (stop.along + u(5.0)).min(end));
        let way = axcenity_render::glam::DVec3::new(ahead.x - at.x, 0.0, ahead.z - at.z)
            .try_normalize()?;
        let right = axcenity_render::glam::DVec3::new(-way.z, 0.0, way.x);
        // On the platform's side (the doors that open there), a person's
        // eye height over it, a little behind the train's middle. With
        // platforms both sides, the one beside the train's own track: on
        // its side away from the railway's middle.
        let centre = on.and_then(|on| {
            let rails = transit::railways(&self.world);
            let (_, piece, _) = rails.get(on.railway)?;
            let alongs = transit::route::alongs_of(&piece.line);
            Some(transit::route::point_at(&piece.line, &alongs, on.along))
        });
        let outward = centre.map_or(0.0, |c| (at - c).dot(right));
        let side = if stop.left_doors != stop.right_doors {
            if stop.left_doors { -1.0 } else { 1.0 }
        } else if outward.abs() > u(0.5) {
            outward.signum()
        } else {
            1.0
        };
        let up = axcenity_render::glam::DVec3::Y;
        let eye = at + right * side * u(4.5) + up * u(2.7) - way * u(20.0);
        let target = at + way * u(40.0) + up * u(1.5);
        Some((eye.as_vec3(), target.as_vec3()))
    }

    /// When the panel's line goes from one step to the next, the Console
    /// says what to do now, so the status bar's message follows the step
    /// (it kept "Draw Double Track: click where the track starts…" after
    /// Done adding). Drawing says its own words (`toggle_road_tool`).
    fn say_transit_step(&mut self) {
        let Some(line) = self.edited_line() else {
            self.transit.said_step = None;
            return;
        };
        let bus = self.edited_line_is_bus();
        let now = if self.transit.drawing_track && self.road_tool.is_some() {
            Said::Drawing
        } else if self.transit.adding {
            Said::Adding
        } else {
            Said::Idle
        };
        let before = self.transit.said_step.replace((line, now));
        if before.is_none_or(|(was, _)| was != line) {
            return;
        }
        if before.map(|(_, said)| said) == Some(now) {
            return;
        }
        let name = LineSettings::of(&self.world, line)
            .map(|s| s.name)
            .unwrap_or_default();
        // What keeps it from running, if anything: its first problem, or
        // too few stops.
        let (ready, problem, stops) = self.edited_route().map_or((false, None, 0), |(_, found)| {
            (
                found.route.is_some() && found.problems.is_empty(),
                found.problems.first().map(|p| p.text.clone()),
                found.stops.len(),
            )
        });
        let words = match now {
            Said::Drawing => return,
            Said::Adding if bus => tr_args(
                "{line}: click beside a road where each stop goes, in the order buses call there.",
                &[("line", &name)],
            ),
            Said::Adding => tr_args(
                "{line}: click on the track where each station goes, in the order trains call there.",
                &[("line", &name)],
            ),
            Said::Idle if ready => tr_args(
                "{line} is ready: press Play to watch it run.",
                &[("line", &name)],
            ),
            Said::Idle => match problem {
                Some(problem) => problem,
                None if stops >= 2 => return,
                None if bus => tr("One more stop first.").to_owned(),
                None => tr("One more station first.").to_owned(),
            },
        };
        self.output.info(words);
    }

    /// Each frame: when drawing the track ends with a railway made, step 2
    /// starts by itself; Play once seen offers riding next.
    pub(in crate::app) fn follow_transit_steps(&mut self) {
        if self.playing() {
            if self.edited_line().is_some() {
                self.transit.played = true;
            }
            if std::mem::take(&mut self.transit.watching)
                && let Some(shift) = self.watch_shift(axcenity_procedural::signal_clock())
            {
                axcenity_procedural::shift_signal_clock(shift);
            }
            return;
        }
        self.transit.watching = false;
        if self.transit.drawing_track && self.road_tool.is_none() {
            self.transit.drawing_track = false;
            let bus = self.edited_line_is_bus();
            if self.ways(bus) > 0
                && let Some(line) = self.edited_line()
            {
                self.transit.adding = true;
                // The line, not the track just drawn, is what's selected
                // (and what Explorer lights and Delete would remove).
                if self.selected != Some(line) {
                    self.select_from_viewport(Some(line));
                }
            }
        }
        self.say_transit_step();
    }

    /// The guided steps for `line` (None: no line yet, so step 1 makes
    /// one).
    pub(in crate::app) fn transit_steps(&mut self, ui: &mut egui::Ui, line: Option<InstanceId>) {
        let playing = self.playing();
        let found = self
            .edited_route()
            .map(|(_, found)| found.clone())
            .unwrap_or_default();
        let settings = line.and_then(|l| LineSettings::of(&self.world, l));
        let bus = settings.as_ref().is_some_and(|s| !s.mode.on_rails());
        let railways = self.ways(bus);
        let looped = settings.as_ref().is_some_and(|s| s.looped);
        // A bus line counts its calls: each stop and its other side are one.
        let stops = if bus {
            let ids: Vec<InstanceId> = found.stops.iter().map(|s| s.id).collect();
            transit::bus_calls(&self.world, &ids).len()
        } else {
            found.stops.len()
        };
        let step = step_of(railways, stops);
        // What keeps it from running, first, each with its fix.
        let problems: Vec<_> = found
            .problems
            .iter()
            .filter(|p| step == Step::Run || p.stop.is_some())
            .cloned()
            .collect();
        if !problems.is_empty() && !playing {
            self.problem_card(ui, &found, &problems, bus);
        }
        // 1. Track.
        let drawing = self.transit.drawing_track && self.road_tool.is_some();
        let state = if step == Step::Track || drawing {
            Card::Now
        } else {
            Card::Done
        };
        let summary = if railways > 0 && !bus {
            tr_args("{metres} m", &[("metres", &self.track_metres().round())])
        } else if railways == 1 {
            tr("1 road").to_owned()
        } else if railways > 0 {
            tr_args("{count} roads", &[("count", &railways)])
        } else {
            String::new()
        };
        let mut draw = false;
        let title = if bus {
            tr("Roads")
        } else {
            tr("Draw the track")
        };
        // Railways drawn apart whose ends meet, or nearly: one click
        // joins them (the selected track's first).
        let meeting = if bus || railways < 2 {
            None
        } else {
            let selected = self
                .selected
                .and_then(|id| super::roads::railway_of(&self.world, id));
            selected
                .into_iter()
                .chain(
                    transit::railways(&self.world)
                        .into_iter()
                        .map(|(path, ..)| path),
                )
                .find_map(|path| super::roads::track_join_for(&self.world, path))
        };
        let mut join = None;
        let carrying_on = drawing && self.viewport.road_tool.carry_on.is_some();
        card(ui, 1, title, state, &summary, |ui| {
            if bus && railways > 0 && !drawing {
                ui.label(tr(
                    "Buses drive the roads there are. Draw more if the route needs them.",
                ));
            }
            if state == Card::Now && carrying_on {
                // Draw more track: the drawing goes on from the track's
                // end (its blue point), so say that, and how to start a
                // separate track instead.
                ui.label(tr(
                    "Drawing on from the end of the track (the blue point): click where it goes next, then at each bend. Double-click or press Enter to finish.",
                ));
                ui.label(
                    egui::RichText::new(tr(
                        "For a separate track, point back along the track, behind its end, and click where it starts.",
                    ))
                    .small()
                    .weak(),
                );
            } else if state == Card::Now {
                ui.label(tr(
                    "Click on the ground where it starts, then at each bend. Double-click or press Enter to finish.",
                ));
            }
            if state == Card::Now {
                ui.label(
                    egui::RichText::new(tr(
                        "Page Up and Page Down raise or lower the next point (with Shift, five steps). A click on another track's end joins it.",
                    ))
                    .weak(),
                );
            }
            ui.add_enabled_ui(!playing, |ui| {
                let text = if drawing {
                    tr("Drawing… (Esc to stop)")
                } else if bus && railways == 0 {
                    tr("Draw a road")
                } else if bus {
                    tr("Draw more road")
                } else if railways == 0 {
                    tr("Draw track")
                } else {
                    tr("Draw more track")
                };
                if ui
                    .add(egui::Button::selectable(
                        drawing,
                        theme::with_icon(icons::PATH, text),
                    ))
                    .tip(if bus {
                        tr("The blue ghost shows where the road will go before you click.")
                    } else {
                        tr("The blue ghost shows where the track will go before you click.")
                    })
                    .clicked()
                {
                    draw = true;
                }
            });
            // Under the button, so it stays in view: a curve too tight for
            // the line's speed (`transit_land.rs`).
            if !bus && drawing {
                self.curve_note(ui, playing);
            }
            // Early: land too short for full-length trains says so.
            if !bus && state == Card::Now {
                self.land_note(ui, playing);
            }
            if !bus && let Some(meet) = meeting {
                let (one, other) = meet.names(&self.world);
                let words = if meet.touching() {
                    tr_args(
                        "{one} touches {other}, but they're two tracks, so trains stop at buffer stops there.",
                        &[("one", &one), ("other", &other)],
                    )
                } else {
                    tr_args(
                        "{one} ends {metres} m from {other}, but they're two tracks, so trains stop at buffer stops there.",
                        &[
                            ("one", &one),
                            ("metres", &meet.metres().round()),
                            ("other", &other),
                        ],
                    )
                };
                ui.label(egui::RichText::new(words).weak());
                ui.add_enabled_ui(!playing, |ui| {
                    if ui
                        .button(tr("Join these two tracks"))
                        .tip(tr("Makes them one track with the first one's settings, so trains run through."))
                        .clicked()
                    {
                        join = Some(meet);
                    }
                });
            }
        });
        if let Some(meet) = join {
            // Drawing is put down first: the join is a step of its own.
            if self.road_tool.is_some() {
                self.road_tool = None;
                self.viewport.road_tool.stop();
            }
            self.join_track_pair(meet);
        }
        if draw {
            if drawing {
                // Done drawing: what's drawn is laid, not lost.
                if let Some(preset) = self.road_tool {
                    self.put_road_tool_down(preset);
                }
            } else {
                self.start_drawing_track();
            }
        }
        // 2. Stations.
        let adding = self.transit.adding;
        let state = match step {
            Step::Track => Card::Later,
            Step::Stations => Card::Now,
            Step::Run if adding => Card::Now,
            Step::Run => Card::Done,
        };
        let summary = if stops > 0 {
            stops.to_string()
        } else {
            String::new()
        };
        let mut toggle_adding = false;
        let mut remove: Option<Vec<InstanceId>> = None;
        // One row per call: a bus stop and its other side are one.
        let rows: Vec<(usize, Vec<InstanceId>)> = if bus {
            let ids: Vec<InstanceId> = found.stops.iter().map(|s| s.id).collect();
            transit::bus_calls(&self.world, &ids)
                .into_iter()
                .map(|call| (call[0], call.iter().map(|&k| ids[k]).collect()))
                .collect()
        } else {
            found
                .stops
                .iter()
                .enumerate()
                .map(|(k, s)| (k, vec![s.id]))
                .collect()
        };
        let mut rename = None;
        let title = if bus {
            tr("Add stops")
        } else {
            tr("Add stations")
        };
        card(ui, 2, title, state, &summary, |ui| {
            if state == Card::Later {
                ui.label(if bus {
                    tr("Draw a road first.")
                } else {
                    tr("Draw the track first.")
                });
                return;
            }
            if state == Card::Now {
                ui.label(if bus {
                    tr("Click beside a road where each stop goes, in the order buses call there. The stop across the road comes with it.")
                } else {
                    tr("Click on the track where each station goes, in the order trains call there.")
                });
            }
            for (row, (k, ids)) in rows.iter().enumerate() {
                let stop = &found.stops[*k];
                ui.horizontal(|ui| {
                    ui.label(format!("{}", row + 1));
                    // A stop standing on a crossing, or in the road (a
                    // street drawn past it since): it runs, but says so.
                    if let Some(note) = found
                        .notes
                        .iter()
                        .find(|n| n.stop.is_some_and(|s| ids.contains(&s)))
                    {
                        ui.colored_label(theme::palette(ui.ctx()).warning, icons::WARNING)
                            .tip(&note.text);
                    }
                    let mut name = stop.name.clone();
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut name).desired_width(140.0))
                        .tip(if bus {
                            tr("The stop's name on its sign and in announcements.")
                        } else {
                            tr("The station's name on signs and in announcements.")
                        });
                    if edit.changed() {
                        rename = Some((stop.id, name, edit.lost_focus()));
                    } else if edit.lost_focus() {
                        rename = Some((stop.id, stop.name.clone(), true));
                    }
                    if ui
                        .add_enabled(!playing, egui::Button::new(icons::X).small())
                        .tip(if bus {
                            tr("Take this stop (both sides of the road) off the line.")
                        } else {
                            tr("Take this station off the line.")
                        })
                        .clicked()
                    {
                        remove = Some(ids.clone());
                    }
                });
                // Out and back with one side only (no room across the
                // road clear of a crossing, or taken off).
                if bus && !looped && ids.len() == 1 {
                    ui.label(
                        egui::RichText::new(tr("↳ One side only: buses both ways stop here."))
                            .small()
                            .weak(),
                    );
                }
            }
            if bus
                && rows.len() >= 2
                && let Some(line) = line
            {
                self.ends_choice(ui, line, playing);
            }
            for note in &found.notes {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&note.text).color(theme::palette(ui.ctx()).warning),
                    )
                    .wrap(),
                );
            }
            // A track with no room for the next station says so, with the
            // way to make room, rather than "click again" to be refused.
            if adding && !bus && stops > 0 && self.no_room_for_next_station() {
                self.room_note(ui, playing, stops + 1);
            } else if adding {
                ui.label(
                    egui::RichText::new(if bus {
                        tr_args("{n}  Click beside a road again…", &[("n", &(stops + 1))])
                    } else {
                        tr_args("{n}  Click the track again…", &[("n", &(stops + 1))])
                    })
                    .weak(),
                );
            }
            if !bus {
                self.longer_trains_note(ui, playing);
            }
            if adding {
                // Ending it is in the bar along the Scene View's bottom,
                // where the pointer is (`transit_pill.rs`).
                ui.label(
                    egui::RichText::new(tr(
                        "When they're all there, press Done adding in the bar at the bottom of the Scene View, or Esc.",
                    ))
                    .weak(),
                );
                return;
            }
            ui.add_enabled_ui(!playing, |ui| {
                let text = if bus && stops == 0 {
                    tr("Add stops")
                } else if bus {
                    tr("Add more stops")
                } else if stops == 0 {
                    tr("Add stations")
                } else {
                    tr("Add more stations")
                };
                if ui
                    .add(egui::Button::selectable(
                        false,
                        theme::with_icon(icons::MAP_PIN_PLUS, text),
                    ))
                    .tip(if bus {
                        tr("A ring follows the pointer beside the roads: click to put a stop there. Esc stops adding.")
                    } else {
                        tr("A blue platform follows the pointer along the track: click to put a station there. Esc stops adding.")
                    })
                    .clicked()
                {
                    toggle_adding = true;
                }
            });
        });
        if toggle_adding {
            if line.is_none() {
                self.insert_transit_line(transit::Mode::Metro);
            }
            self.transit.adding = !adding;
        }
        if let Some((id, name, done)) = rename {
            // A stop at a Station renames the station, so its signs say it
            // too; else the stop's own name.
            let station = self
                .world
                .get(id)
                .and_then(|i| i.property("Station"))
                .and_then(|v| match v {
                    Value::Instance(Some(s)) => Some(*s),
                    _ => None,
                })
                .filter(|&s| {
                    self.world
                        .get(s)
                        .is_some_and(|i| i.class() == ClassName::Station)
                });
            match station {
                Some(station) => self.set_line_property(
                    station,
                    "StationName",
                    Value::String(name),
                    tr("Rename station"),
                ),
                None => {
                    self.set_line_property(id, "StopName", Value::String(name), tr("Rename stop"))
                }
            }
            if done {
                self.history.seal();
            }
        }
        if let Some(ids) = remove
            && let Some(line) = line
        {
            self.remove_transit_stops(line, &ids);
        }
        // 3. Run.
        let waiting = !problems.is_empty() || found.route.is_none();
        let state = if step == Step::Run && !waiting {
            Card::Now
        } else {
            Card::Later
        };
        let mut play = false;
        card(ui, 3, tr("Watch it run"), state, "", |ui| {
            let why = match step {
                Step::Track if bus => Some(tr("Draw a road and add two stops first.").to_owned()),
                Step::Track => Some(tr("Draw the track and add two stations first.").to_owned()),
                Step::Stations if bus && stops == 1 => Some(tr("One more stop first.").to_owned()),
                Step::Stations if bus => Some(tr("Add two stops first.").to_owned()),
                Step::Stations if stops == 1 => Some(tr("One more station first.").to_owned()),
                Step::Stations => Some(tr("Add two stations first.").to_owned()),
                Step::Run if waiting => {
                    Some(tr("Waiting for the problem above to be fixed.").to_owned())
                }
                Step::Run => None,
            };
            if let Some(why) = why {
                ui.label(why);
                return;
            }
            if let Some(settings) = &settings {
                ui.horizontal_wrapped(|ui| {
                    super::transit_lines::badge(ui, settings.color, &settings.badge, 18.0);
                    ui.label(service_words(settings));
                });
            }
            if playing {
                ui.label(tr("Running. Press Stop to come back and change it."));
            } else {
                // The one thing to press here, so it's filled.
                let palette = theme::palette(ui.ctx());
                if ui
                    .add(crate::widgets::button(
                        crate::widgets::Role::Primary,
                        Some(icons::PLAY),
                        tr("Play to watch it run"),
                        &palette,
                    ))
                    .clicked()
                {
                    play = true;
                }
                if self.transit.played {
                    ui.label(
                        egui::RichText::new(if bus {
                            tr("Next: ride it. Press Play, wait at a stop, and step aboard when the doors open.")
                        } else {
                            tr("Next: ride it. Press Play, walk onto a platform, and step aboard when the doors open.")
                        })
                        .weak(),
                    );
                }
            }
        });
        if play {
            self.play_to_watch();
        }
    }

    /// The problems that keep the line from running, each in a sentence
    /// with its fix.
    fn problem_card(
        &mut self,
        ui: &mut egui::Ui,
        found: &LineRoute,
        problems: &[transit::Problem],
        bus: bool,
    ) {
        let palette = theme::palette(ui.ctx());
        let mut fixes = Vec::new();
        egui::Frame::new()
            .fill(palette.error.gamma_multiply(0.15))
            .stroke(egui::Stroke::new(1.0, palette.error))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for problem in problems {
                    ui.add(egui::Label::new(&problem.text).wrap());
                    let fix = self.fix_for(found, problem).filter(|f| !bus || matches!(f, Fix::AddStation));
                    match fix {
                        Some(Fix::Join(join)) => {
                            if ui
                                .button(tr("Join the tracks"))
                                .tip(tr_args(
                                    "Moves the end of one track {metres} m onto the end of the other.",
                                    &[("metres", &join.metres.round())],
                                ))
                                .clicked()
                            {
                                fixes.push(Fix::Join(join));
                            }
                        }
                        Some(Fix::AddStation)
                            if ui
                                .button(if bus { tr("Add a stop") } else { tr("Add a station") })
                                .clicked() =>
                        {
                            fixes.push(Fix::AddStation);
                        }
                        Some(Fix::AddStation) => {}
                        None => {}
                    }
                }
            });
        ui.add_space(4.0);
        for fix in fixes {
            match fix {
                Fix::Join(join) => self.join_tracks(join),
                Fix::AddStation => self.transit.adding = true,
            }
        }
    }
}

/// The line's service in a sentence: "Copper Line: a 6-car metro train
/// every 4 minutes, waiting 20 s at each station and turning back at the
/// ends."
pub(in crate::app) fn service_words(settings: &LineSettings) -> String {
    let fill: [(&str, &dyn std::fmt::Display); 5] = [
        ("name", &settings.name),
        ("cars", &settings.cars),
        ("every", &settings.every.round()),
        ("wait", &settings.stop_secs.round()),
        ("kind", &settings.mode.name().to_lowercase()),
    ];
    if !settings.mode.on_rails() {
        let fill = [fill[0], fill[2], fill[3]];
        if settings.looped {
            tr_args(
                "{name}: a bus every {every} minutes, waiting {wait} s at each stop and going round the loop.",
                &fill,
            )
        } else {
            tr_args(
                "{name}: a bus every {every} minutes, waiting {wait} s at each stop and turning back at the ends.",
                &fill,
            )
        }
    } else if settings.looped {
        tr_args(
            "{name}: a {cars}-car {kind} train every {every} minutes, waiting {wait} s at each station and going round the loop.",
            &fill,
        )
    } else {
        tr_args(
            "{name}: a {cars}-car {kind} train every {every} minutes, waiting {wait} s at each station and turning back at the ends.",
            &fill,
        )
    }
}

/// Where in its round a line's train comes running into its first stop:
/// a turn-back line's at the end of its last leg (it waits there, then
/// leaves as the first leg's start), a loop's at its first leg's start.
pub(in crate::app) fn coming_in(route: &transit::route::Route) -> Option<(usize, usize)> {
    let first = route.legs.first()?.stops.first()?.stop;
    let last = route.legs.len() - 1;
    match route.legs[last].stops.last() {
        Some(end) if !route.looped && last > 0 && end.stop == first => {
            Some((last, route.legs[last].stops.len() - 1))
        }
        _ => Some((0, 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_go_track_then_stations_then_run() {
        assert_eq!(step_of(0, 0), Step::Track);
        // Stops without any railway still wait for the track.
        assert_eq!(step_of(0, 3), Step::Track);
        assert_eq!(step_of(1, 0), Step::Stations);
        assert_eq!(step_of(1, 1), Step::Stations);
        assert_eq!(step_of(1, 2), Step::Run);
        assert_eq!(step_of(4, 5), Step::Run);
    }

    /// A railway as the road tool makes it: a Spline with two points and a
    /// Track TerrainPath in it.
    fn railway(world: &mut World, from: f32, to: f32) -> InstanceId {
        let spline = world.create(ClassName::Spline).unwrap();
        world.set_parent(spline, Some(world.workspace())).unwrap();
        for x in [from, to] {
            let point = world.create(ClassName::SplinePoint).unwrap();
            world
                .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
                .unwrap();
            world.set_parent(point, Some(spline)).unwrap();
        }
        let path = world.create(ClassName::TerrainPath).unwrap();
        world.set_parent(path, Some(spline)).unwrap();
        path
    }

    #[test]
    fn join_the_tracks_moves_the_nearest_end_when_it_is_close() {
        let mut world = World::new();
        let a = railway(&mut world, 0.0, 1000.0);
        // 3 m short of the first one's end (8.6 units).
        let b = railway(&mut world, 1008.6, 2000.0);
        let join = join_for(&world, a, b).expect("close ends join");
        assert!((join.metres - 3.0).abs() < 0.05, "{}", join.metres);
        assert_eq!(join.to, Vector3::new(1000.0, 0.0, 0.0));
        let spline_b = world.get(b).unwrap().parent().unwrap();
        assert_eq!(world.get(spline_b).unwrap().children()[0], join.point);
        // Far apart, it's new track that's wanted, not a nudge.
        let c = railway(&mut world, 3000.0, 4000.0);
        assert!(join_for(&world, a, c).is_none());
        assert!(join_for(&world, a, a).is_none());
    }

    #[test]
    fn the_service_sentence_says_what_runs() {
        let settings = LineSettings {
            name: "Copper Line".to_owned(),
            cars: 6,
            every: 4.0,
            stop_secs: 20.0,
            looped: false,
            color: axcenity_core::Color3::new(0.8, 0.45, 0.2),
            mode: transit::Mode::Metro,
            badge: "C".to_owned(),
            speed_kmh: 90.0,
        };
        assert_eq!(
            service_words(&settings),
            "Copper Line: a 6-car metro train every 4 minutes, waiting 20 s at each station and turning back at the ends."
        );
    }
}
