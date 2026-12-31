//! The selected transit line in the Scene View (`docs/editor/transit-lines.md`):
//! its route drawn in its colour along the railways, a numbered marker at
//! each stop, and, red, a straight dashed line where nothing joins two
//! stops. With Add stops on (the Lines panel), every station that can be
//! a stop shows a ring; pointing at one names it, and a click adds it as
//! the line's next stop (a click elsewhere near a track adds a stop
//! there, with no platform). Escape puts Add stops away. The app adds the
//! stop, as one undo step (`app/transit_lines.rs`).

use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke};

use crate::screen::Screen;

/// How near the mouse must be to a station's ring, in points.
const STATION_REACH: f32 = 18.0;
/// The red of a gap no railway joins.
const GAP_COLOR: Color32 = Color32::from_rgb(235, 70, 60);

/// A stop as the Scene view shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct StopMark {
    pub at: Vec3,
    /// What's written on it: its place in the line's order (a bus stop's
    /// other side has the same).
    pub number: String,
    pub name: String,
    /// It has a problem (shown red, its words in the Lines panel).
    pub problem: bool,
}

/// A place a stop can go: a station's middle, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct StationSpot {
    pub at: Vec3,
    pub name: String,
    /// The line's last stop calls here: a click (a double-click's
    /// second) doesn't add it again, so it isn't offered.
    pub last: bool,
    /// Which stop of a turn-back line already calls here (from 1): its
    /// trains call there both ways, so a click doesn't add it again.
    pub already: Option<usize>,
}

/// What the Scene view draws for the selected line, and whether clicks
/// add stops to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineView {
    pub color: Color32,
    pub badge: String,
    /// The route's legs, each a line along the track it runs on.
    pub legs: Vec<Vec<Vec3>>,
    /// Where trains cross over to the other track to turn back, each a
    /// line along the route: drawn with a turn-back mark that says so.
    pub crossovers: Vec<Vec<Vec3>>,
    pub stops: Vec<StopMark>,
    /// Straight lines between stops nothing joins.
    pub gaps: Vec<(Vec3, Vec3)>,
    /// Where stops can go, while Add stops is on.
    pub stations: Vec<StationSpot>,
    /// Railway lines (or, for a bus line, roads) a stop can stand beside,
    /// while Add stops is on.
    pub tracks: Vec<Vec<Vec3>>,
    pub adding: bool,
    /// A bus line: its stops go by roads, not at stations.
    pub bus: bool,
    /// Each stop clicked gets its other side across the road too (a bus
    /// line out and back).
    pub pairs: bool,
    /// On a rail line, what a click at the track spot under the pointer
    /// would do (the app works it out from [`LineToolInput::track_spot`]).
    pub ghost: Option<StationGhost>,
    /// Said by the pointer off any track, in place of what Add stops says
    /// (a station being moved: `app/transit_station_card.rs`).
    pub hint: Option<String>,
}

/// The station a click would make or call at, under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct StationGhost {
    /// The track spot it's for.
    pub spot: Vec3,
    /// Its platforms' tops, as quads (blue if it fits, else a faint
    /// orange where it would have gone).
    pub outline: Vec<[Vec3; 4]>,
    pub fits: bool,
    /// What a click does, or why it can't.
    pub words: String,
}

/// What the tool did this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum LineToolAction {
    /// A stop at this point (a station's middle, or beside a track).
    AddStop(Vec3),
    /// The stop `stops[k]` dragged to this point.
    MoveStop(usize, Vec3),
    /// Escape: Add stops off.
    Done,
}

/// Between frames: what the mouse points at.
#[derive(Default)]
pub struct LineToolInput {
    pointer: Option<egui::Pos2>,
    /// The station pointed at, or the spot on a track.
    hover: Option<Hover>,
    /// A stop being dragged, and where it is now.
    dragging: Option<(usize, Vec3)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Hover {
    Station(usize),
    /// A spot on track `.1` of [`LineView::tracks`].
    Track(Vec3, usize),
}

impl LineToolInput {
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Points at `spot` on the first track, as the mouse would.
    #[cfg(test)]
    pub fn point_at_track(&mut self, spot: Vec3) {
        self.hover = Some(Hover::Track(spot, 0));
    }

    /// The spot on a track under the pointer, if any.
    pub fn track_spot(&self) -> Option<Vec3> {
        match self.hover {
            Some(Hover::Track(spot, _)) => Some(spot),
            _ => None,
        }
    }

    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        view: &LineView,
    ) -> Option<LineToolAction> {
        if !view.adding {
            self.stop();
            return None;
        }
        let escape = !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|input| input.key_pressed(egui::Key::Escape));
        if escape {
            self.stop();
            return Some(LineToolAction::Done);
        }
        let (pointer, alt) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.alt));
        self.pointer = pointer.filter(|_| response.contains_pointer());
        if alt {
            self.hover = None;
            return None;
        }
        // A station dragged by its platforms (`view.hint` is a station
        // being moved): let go on a track puts it there, anywhere else
        // keeps it where it was.
        if view.hint.is_some() && response.drag_stopped_by(egui::PointerButton::Primary) {
            self.hover = self.pointer.and_then(|p| hover_at(screen, view, p));
            return Some(match self.hover {
                Some(Hover::Track(at, _)) => LineToolAction::AddStop(at),
                _ => LineToolAction::Done,
            });
        }
        // A stop dragged moves: it's dropped where the mouse lets go.
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(press) = ui.input(|input| input.pointer.press_origin())
        {
            self.dragging = stop_at(screen, view, press).map(|k| (k, view.stops[k].at));
        }
        if let Some((k, at)) = &mut self.dragging {
            let height = view.stops[*k].at.y;
            if let Some(ground) = self.pointer.and_then(|p| ground_at(screen, p, height)) {
                *at = ground;
            }
            self.hover = None;
            if response.drag_stopped_by(egui::PointerButton::Primary) || !response.dragged() {
                let (k, at) = self.dragging.take().expect("dragging");
                return Some(LineToolAction::MoveStop(k, at));
            }
            return None;
        }
        self.hover = self.pointer.and_then(|p| hover_at(screen, view, p));
        if response.clicked_by(egui::PointerButton::Primary) {
            return match &self.hover {
                Some(Hover::Station(k)) if view.stations[*k].last => None,
                Some(Hover::Station(k)) => Some(LineToolAction::AddStop(view.stations[*k].at)),
                Some(Hover::Track(at, _)) => Some(LineToolAction::AddStop(*at)),
                None => None,
            };
        }
        None
    }
}

/// Where the mouse at `at` meets the level ground at `height`.
fn ground_at(screen: &Screen, at: egui::Pos2, height: f32) -> Option<Vec3> {
    let ray = screen.ray(at);
    if ray.direction.y.abs() < 1e-4 {
        return None;
    }
    let t = (height - ray.origin.y) / ray.direction.y;
    (t > 0.0).then(|| ray.origin + ray.direction * t)
}

/// The stop whose disc is under `at`.
fn stop_at(screen: &Screen, view: &LineView, at: egui::Pos2) -> Option<usize> {
    let lift = Vec3::Y * 0.6;
    view.stops
        .iter()
        .enumerate()
        .filter_map(|(k, s)| Some((k, screen.point(s.at + lift)?.distance(at))))
        .filter(|&(_, d)| d <= 14.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// The station whose ring is under `at`, else the nearest track's spot
/// where the mouse meets the ground at its height (within 25 m of it);
/// beside a road, for a bus line, where the mouse is (the side of the
/// road it's on is the stop's).
fn hover_at(screen: &Screen, view: &LineView, at: egui::Pos2) -> Option<Hover> {
    let station = view
        .stations
        .iter()
        .enumerate()
        .filter_map(|(k, s)| Some((k, screen.point(s.at)?.distance(at))))
        .filter(|&(_, d)| d <= STATION_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((k, _)) = station {
        return Some(Hover::Station(k));
    }
    let ray = screen.ray(at);
    view.tracks
        .iter()
        .enumerate()
        .filter_map(|(k, line)| {
            let height = line.iter().map(|p| p.y).sum::<f32>() / line.len().max(1) as f32;
            if ray.direction.y.abs() < 1e-4 {
                return None;
            }
            let t = (height - ray.origin.y) / ray.direction.y;
            if t <= 0.0 {
                return None;
            }
            let ground = ray.origin + ray.direction * t;
            let (near, away) = nearest_on(line, ground)?;
            let spot = if view.bus { ground } else { near };
            (away <= axcenity_procedural::transit::STOP_REACH as f32).then_some((spot, away, k))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(near, _, k)| Hover::Track(near, k))
}

/// The point of `line` nearest `p` seen from above, and how far it is.
fn nearest_on(line: &[Vec3], p: Vec3) -> Option<(Vec3, f32)> {
    line.windows(2)
        .map(|w| {
            let d = (w[1] - w[0]).with_y(0.0);
            let t = ((p - w[0]).with_y(0.0).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let on = w[0].lerp(w[1], t);
            (on, (p - on).with_y(0.0).length())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// How near (screen points) the pointer must be to a crossover's mark
/// for it to say what it is.
const CROSSOVER_REACH: f32 = 16.0;

/// The point halfway along a crossover's line.
pub fn crossover_middle(line: &[Vec3]) -> Option<Vec3> {
    let length: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = length / 2.0;
    for w in line.windows(2) {
        let d = w[0].distance(w[1]);
        if d >= left && d > 0.0 {
            return Some(w[0].lerp(w[1], left / d));
        }
        left -= d;
    }
    line.last().copied()
}

/// Why a click on a station a turn-back line already calls at adds
/// nothing (the 2026-12-30 walk: it was added again as the last stop, and
/// the line then said no railway joined them).
pub fn already_words(name: &str, number: usize) -> String {
    axcenity_locale::tr_args(
        "{name} is already stop {number}: trains call there both ways. Click further along for the next one.",
        &[("name", &name), ("number", &number.to_string())],
    )
}

fn label(painter: &egui::Painter, at: egui::Pos2, text: &str, fill: Color32) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let rect = label_rect(at, galley.size(), painter.clip_rect());
    painter.rect_filled(rect, 3.0, fill);
    painter.galley(rect.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
}

/// Where a label of text `size` goes above the point `at`: centred over
/// it, slid back inside `view` where it would run past an edge (with the
/// pointer near the Scene view's left edge, "Station 1 is already stop
/// 1…" lost its first words, 2026-12-31 walk).
fn label_rect(at: egui::Pos2, size: egui::Vec2, view: egui::Rect) -> egui::Rect {
    let rect = egui::Rect::from_center_size(
        at - egui::vec2(0.0, 18.0 + size.y / 2.0),
        size + egui::vec2(10.0, 6.0),
    );
    let margin = 4.0;
    let mut shift = egui::Vec2::ZERO;
    if rect.min.x < view.min.x + margin {
        shift.x = view.min.x + margin - rect.min.x;
    } else if rect.max.x > view.max.x - margin {
        shift.x = (view.max.x - margin - rect.max.x).max(view.min.x + margin - rect.min.x);
    }
    if rect.min.y < view.min.y + margin {
        shift.y = view.min.y + margin - rect.min.y;
    }
    rect.translate(shift)
}

#[cfg(test)]
#[test]
fn a_pointer_label_near_an_edge_stays_inside_the_view() {
    let view = egui::Rect::from_min_max(egui::pos2(100.0, 50.0), egui::pos2(900.0, 600.0));
    let size = egui::vec2(400.0, 16.0);
    // In the middle: centred over the pointer.
    let middle = label_rect(egui::pos2(500.0, 300.0), size, view);
    assert!((middle.center().x - 500.0).abs() < 1e-3, "{middle:?}");
    // By the left edge, the right edge and the top: slid back inside.
    for at in [
        egui::pos2(110.0, 300.0),
        egui::pos2(890.0, 300.0),
        egui::pos2(500.0, 55.0),
    ] {
        let rect = label_rect(at, size, view);
        assert!(view.contains_rect(rect), "{at:?}: {rect:?}");
    }
}

/// Insert ▸ Station being placed (`app/station_place.rs`): its platforms
/// where a click puts it (blue, or faint orange where it can't go), a
/// dot at the pointer and what a click does.
pub fn paint_station_place(painter: &egui::Painter, screen: &Screen, ghost: &StationGhost) {
    let lift = Vec3::Y * 0.6;
    let color = if ghost.fits {
        super::ghost::FITS
    } else {
        super::ghost::BLOCKED
    };
    for quad in &ghost.outline {
        let corners: Option<Vec<egui::Pos2>> =
            quad.iter().map(|&c| screen.point(c + lift)).collect();
        if let Some(corners) = corners {
            painter.add(egui::Shape::convex_polygon(
                corners,
                color.gamma_multiply(if ghost.fits { 0.55 } else { 0.3 }),
                Stroke::NONE,
            ));
        }
    }
    if let Some(at) = screen.point(ghost.spot + lift) {
        painter.circle_filled(at, 8.0, color);
        painter.circle_stroke(at, 8.0, Stroke::new(2.0, Color32::WHITE));
        label(painter, at, &ghost.words, Color32::from_black_alpha(190));
    }
}

pub fn paint(painter: &egui::Painter, screen: &Screen, input: &LineToolInput, view: &LineView) {
    let lift = Vec3::Y * 0.6;
    // The route: a dark edge under the line's colour, so it reads on any
    // ground.
    for leg in &view.legs {
        let points: Vec<egui::Pos2> = leg.iter().filter_map(|&p| screen.point(p + lift)).collect();
        painter.add(egui::Shape::line(
            points.clone(),
            Stroke::new(6.0, Color32::from_black_alpha(140)),
        ));
        painter.add(egui::Shape::line(points, Stroke::new(3.5, view.color)));
    }
    // Each crossover: dashed white over the line, a turn-back mark at its
    // middle, and what it is when the pointer is near the mark.
    for crossover in &view.crossovers {
        let points: Vec<egui::Pos2> = crossover
            .iter()
            .filter_map(|&p| screen.point(p + lift))
            .collect();
        painter.add(egui::Shape::dashed_line(
            &points,
            Stroke::new(1.5, Color32::WHITE),
            6.0,
            5.0,
        ));
        let Some(middle) = crossover_middle(crossover).and_then(|p| screen.point(p + lift)) else {
            continue;
        };
        painter.circle_filled(middle, 10.0, Color32::from_black_alpha(190));
        painter.circle_stroke(middle, 10.0, Stroke::new(2.0, view.color));
        painter.text(
            middle,
            egui::Align2::CENTER_CENTER,
            crate::theme::icons::ARROW_U_LEFT_DOWN,
            egui::FontId::proportional(crate::theme::type_scale::SMALL),
            Color32::WHITE,
        );
        if input
            .pointer
            .is_some_and(|p| p.distance(middle) <= CROSSOVER_REACH)
        {
            label(
                painter,
                middle,
                axcenity_locale::tr("Trains cross to the other track here to turn back."),
                Color32::from_black_alpha(190),
            );
        }
    }
    for &(a, b) in &view.gaps {
        if let (Some(a), Some(b)) = (screen.point(a + lift), screen.point(b + lift)) {
            painter.add(egui::Shape::dashed_line(
                &[a, b],
                Stroke::new(3.0, GAP_COLOR),
                10.0,
                7.0,
            ));
        }
    }
    if view.adding {
        for station in &view.stations {
            if let Some(at) = screen.point(station.at + lift) {
                painter.circle_stroke(at, 10.0, Stroke::new(2.0, Color32::WHITE));
            }
        }
    }
    // Each stop: a white disc ringed in the line's colour with its
    // number, red if something's wrong there.
    let font = egui::FontId::proportional(crate::theme::type_scale::SMALL);
    for (k, stop) in view.stops.iter().enumerate() {
        let dragged = input.dragging.filter(|&(d, _)| d == k).map(|(_, at)| at);
        let Some(at) = screen.point(dragged.unwrap_or(stop.at) + lift) else {
            continue;
        };
        let ring = if stop.problem { GAP_COLOR } else { view.color };
        painter.circle_filled(at, 11.0, Color32::WHITE);
        painter.circle_stroke(at, 11.0, Stroke::new(3.0, ring));
        painter.text(
            at,
            egui::Align2::CENTER_CENTER,
            &stop.number,
            font.clone(),
            Color32::BLACK,
        );
    }
    if !view.adding {
        return;
    }
    let next = if view.bus {
        view.stops
            .iter()
            .filter_map(|s| s.number.parse::<usize>().ok())
            .max()
            .unwrap_or(0)
            + 1
    } else {
        view.stops.len() + 1
    };
    match &input.hover {
        Some(Hover::Station(k)) => {
            let station = &view.stations[*k];
            if let Some(at) = screen.point(station.at + lift) {
                let name = if station.name.is_empty() {
                    axcenity_locale::tr("this station").to_owned()
                } else {
                    station.name.clone()
                };
                let text = if station.last {
                    painter.circle_stroke(at, 10.0, Stroke::new(2.0, super::ghost::BLOCKED));
                    axcenity_locale::tr_args(
                        "{name} is stop {number}: click further along for the next one.",
                        &[("name", &name), ("number", &(next - 1).to_string())],
                    )
                } else if let Some(number) = station.already {
                    painter.circle_stroke(at, 10.0, Stroke::new(2.0, super::ghost::BLOCKED));
                    already_words(&name, number)
                } else {
                    painter.circle_filled(at, 10.0, view.color.gamma_multiply(0.6));
                    axcenity_locale::tr_args(
                        "Click to add {name} as stop {number}",
                        &[("name", &name), ("number", &next.to_string())],
                    )
                };
                label(painter, at, &text, Color32::from_black_alpha(190));
            }
        }
        Some(Hover::Track(spot, _)) => {
            // On a rail line, the station a click makes there, as a ghost.
            let ghost = view.ghost.as_ref().filter(|g| !view.bus && g.spot == *spot);
            if let Some(ghost) = ghost {
                let color = if ghost.fits {
                    super::ghost::FITS
                } else {
                    super::ghost::BLOCKED
                };
                for quad in &ghost.outline {
                    let corners: Option<Vec<egui::Pos2>> =
                        quad.iter().map(|&c| screen.point(c + lift)).collect();
                    if let Some(corners) = corners {
                        painter.add(egui::Shape::convex_polygon(
                            corners,
                            // A refused one is fainter: it's only where it
                            // would have gone.
                            color.gamma_multiply(if ghost.fits { 0.55 } else { 0.3 }),
                            Stroke::NONE,
                        ));
                    }
                }
            }
            if let Some(at) = screen.point(*spot + lift) {
                let args: [(&str, &dyn std::fmt::Display); 1] = [("number", &next)];
                let text = if view.pairs {
                    axcenity_locale::tr_args(
                        "Click to add stop {number} here, and its other side across the road",
                        &args,
                    )
                } else if view.bus {
                    axcenity_locale::tr_args("Click to add stop {number} here, at the kerb", &args)
                } else if let Some(ghost) = ghost {
                    ghost.words.clone()
                } else {
                    axcenity_locale::tr_args("Click to add station {number} here", &args)
                };
                let fits = ghost.is_none_or(|g| g.fits);
                if view.bus {
                    painter.circle_stroke(at, 8.0, Stroke::new(2.0, view.color));
                } else {
                    let fill = if fits {
                        super::ghost::FITS
                    } else {
                        super::ghost::BLOCKED
                    };
                    painter.circle_filled(at, 8.0, fill);
                    painter.circle_stroke(at, 8.0, Stroke::new(2.0, Color32::WHITE));
                }
                label(painter, at, &text, Color32::from_black_alpha(190));
            }
        }
        None => {
            if let Some(at) = input.pointer {
                let hint = if let Some(hint) = &view.hint {
                    hint.as_str()
                } else if view.bus {
                    axcenity_locale::tr("Click by roads in the order the bus calls at them")
                } else {
                    // Off the track a click adds nothing: say where to.
                    axcenity_locale::tr("Click on a track to add a station")
                };
                label(painter, at, hint, Color32::from_black_alpha(170));
            }
        }
    }
}
