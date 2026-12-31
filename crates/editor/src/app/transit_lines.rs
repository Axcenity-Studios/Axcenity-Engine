//! The Lines panel (`docs/editor/transit-lines.md`): metro, train and bus
//! lines (`TransitLine`) and the selected one's stops (`TransitStop`, its
//! children in the order it calls at them), in numbered steps: its name
//! and look, its stops (Add stops clicks stations in the Scene view,
//! `viewport/line_tool.rs`), and how it runs. Its route, found along the
//! railways (`procedural::transit`), is drawn in the Scene view in the
//! line's colour while the line or one of its stops is selected, and
//! what keeps it from running is said beside the stop it's about.

use axcenity_core::{Color3, EnumItem};
use axcenity_procedural::transit::{self, LineRoute, LineSettings, Mode};
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32};

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::history::Place;
use crate::viewport::line_tool::{LineToolAction, LineView, StationSpot, StopMark};
use crate::widgets::Tip;

/// Units a new bus stop keeps from the line's others (15 m).
const STOPS_APART: f32 = 15.0 / 0.35;

/// Made-up lines a new one starts as, in turn: a name, its badge and its
/// colour (sRGB). None is a real system's.
const NEW_LINES: [(&str, &str, [u8; 3]); 8] = [
    ("Copper Line", "C", [200, 115, 50]),
    ("Teal Line", "T", [0, 150, 150]),
    ("Plum Line", "P", [130, 60, 140]),
    ("Amber Line", "A", [240, 170, 20]),
    ("Slate Line", "S", [95, 110, 125]),
    ("Fern Line", "F", [70, 150, 60]),
    ("Coral Line", "R", [235, 100, 90]),
    ("Indigo Line", "I", [60, 70, 170]),
];

/// The Lines panel's state between frames.
#[derive(Default)]
pub(in crate::app) struct TransitLines {
    /// Clicks in the Scene view add stops to the edited line.
    pub adding: bool,
    /// The edited line's route, kept while the world doesn't change.
    found: Option<(u64, InstanceId, LineRoute)>,
    /// What the Scene view draws for the edited line.
    pub view: Option<LineView>,
    /// The world revision, line and Add stops `view` was made for.
    pub(in crate::app) view_for: Option<(u64, InstanceId, bool)>,
    /// The world revision and track spot the Scene view's station ghost
    /// was worked out for.
    pub(in crate::app) ghost_for: Option<(u64, [i32; 3])>,
    /// Make voice lines (`transit_voices.rs`).
    pub voices: super::transit_voices::VoiceLines,
    /// The line the Transit panel is making, kept while something else
    /// (the railway just drawn) is selected.
    pub current: Option<InstanceId>,
    /// Step 1's road tool is out: when it's put away, step 2 starts.
    pub drawing_track: bool,
    /// Play has been seen with a line, so step 3 offers riding next.
    pub played: bool,
    /// Play to watch it run was pressed: the game's first frame moves
    /// the shared clock so a train comes in soon (`play_to_watch`).
    pub watching: bool,
    /// Ride it was pressed on a train's card: where the game's character
    /// is put once it stands (`transit_train_card.rs` `follow_ride`).
    pub ride_at: Option<Vec3>,
    /// The train whose card is showing: (its line, which train, the
    /// Model). The line makes its trains afresh when its cars or speed
    /// change, so `keep_train_picked` picks the new one.
    pub train_picked: Option<(InstanceId, usize, InstanceId)>,
    /// The Station whose card's Move was pressed: the Scene view's
    /// clicks put it on a track (`transit_station_card.rs`).
    pub moving_station: Option<InstanceId>,
    /// Insert ▸ Station being placed (`station_place.rs`).
    pub placing_station: Option<super::station_place::StationPlacing>,
    /// The panel's More options are open.
    pub more_options: bool,
    /// The step the Console (and so the status bar's message) last said,
    /// for which line: a new step says what to do in it, so the bar never
    /// keeps the drawing tool's words once drawing is done (2026-12-30).
    pub said_step: Option<(InstanceId, super::transit_steps::Said)>,
    /// The ferry route the panel is on instead of a line
    /// (`transit_ferry.rs`).
    pub ferry: super::transit_ferry::FerryRoute,
    /// The panel showed at the top of Properties last frame
    /// (`app/tool_panel.rs`), which counts as open for `current`.
    pub(in crate::app) in_properties: bool,
    /// The route a line would take looping or turning back, drawn while
    /// the pointer is on that choice, by (revision, line, looping).
    pub(in crate::app) ends_preview: Option<super::transit_ends::EndsPreview>,
}

fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn bytes(color: Color3) -> [u8; 3] {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [b(color.r), b(color.g), b(color.b)]
}

fn color3(bytes: [u8; 3]) -> Color3 {
    Color3::new(
        f32::from(bytes[0]) / 255.0,
        f32::from(bytes[1]) / 255.0,
        f32::from(bytes[2]) / 255.0,
    )
}

fn color32(color: Color3) -> Color32 {
    let [r, g, b] = bytes(color);
    Color32::from_rgb(r, g, b)
}

/// A line's round badge: its colour with its letter or number in white
/// (dark on a light colour), `size` points across.
pub(in crate::app) fn badge(
    ui: &mut egui::Ui,
    color: Color3,
    text: &str,
    size: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let fill = color32(color);
    let light = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b > 0.62;
    let ink = if light {
        Color32::from_gray(20)
    } else {
        Color32::WHITE
    };
    let painter = ui.painter_at(rect.expand(1.0));
    painter.circle_filled(rect.center(), size / 2.0, fill);
    painter.circle_stroke(
        rect.center(),
        size / 2.0,
        egui::Stroke::new(1.0, Color32::from_black_alpha(90)),
    );
    let shown: String = text.chars().take(3).collect();
    let scale = if shown.chars().count() > 1 {
        0.42
    } else {
        0.58
    };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        shown,
        egui::FontId::proportional(size * scale),
        ink,
    );
    response
}

/// What keeps a line from running, in red, each sentence in full.
fn problem_lines(ui: &mut egui::Ui, problems: &[transit::Problem]) {
    let red = theme::palette(ui.ctx()).error;
    for problem in problems {
        ui.add(egui::Label::new(egui::RichText::new(&problem.text).color(red)).wrap());
    }
}

/// How many cars a new line's trains have: a 6-car metro, a 4-car train
/// (a bus is one).
pub(in crate::app) fn new_line_cars(mode: Mode) -> usize {
    match mode {
        Mode::Metro => 6,
        Mode::Train => 4,
        Mode::Bus => 1,
    }
}

/// Every TransitLine in the world.
pub(in crate::app) fn lines(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| class == ClassName::TransitLine)
}

impl EditorApp {
    /// The line the panel edits: the one selected, or the line of the
    /// stop selected.
    /// With neither selected, the line the Transit panel is making, while
    /// the panel is open (as a tab, or at the top of Properties).
    pub(in crate::app) fn edited_line(&self) -> Option<InstanceId> {
        let is_line = |id: InstanceId| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::TransitLine)
        };
        let picked = self.selected.and_then(|id| {
            let instance = self.world.get(id)?;
            match instance.class() {
                ClassName::TransitLine => Some(id),
                ClassName::TransitStop => instance.parent().filter(|&p| is_line(p)),
                _ => None,
            }
        });
        let shown = self.layout.is_open(crate::layout::Pane::Lines) || self.transit.in_properties;
        picked
            .or_else(|| self.transit.current.filter(|&l| is_line(l) && shown))
            .or_else(|| {
                // The Trains or Metro page with nothing picked: the first
                // train line, so its card (and a join offer) is there.
                if !shown || !self.rail_page_browsing() {
                    return None;
                }
                lines(&self.world).into_iter().find(|&line| {
                    LineSettings::of(&self.world, line).is_some_and(|s| s.mode != Mode::Bus)
                })
            })
    }

    /// Whether the ribbon shows its Trains or Metro page with nothing
    /// selected, in a world that has a line or a railway. The Transit
    /// panel shows then, with the first train line's card: a newcomer who
    /// opens Transport > Trains finds the line there, and the card's offer
    /// to join two tracks that end close together, without picking
    /// anything first (2026-12-30 walk: Paul's two tracks end to end).
    pub(in crate::app) fn rail_page_browsing(&self) -> bool {
        use crate::ribbon_tabs::{ActiveTab, BuiltInTab};
        self.selected.is_none()
            && matches!(
                self.ribbon_tabs.active(),
                ActiveTab::BuiltIn(BuiltInTab::Trains | BuiltInTab::Metro)
            )
            && (!lines(&self.world).is_empty() || !transit::railways(&self.world).is_empty())
    }

    /// Whether the Transit panel is in use: a line or one of its stops
    /// selected, or one of its steps going (drawing track, adding stops,
    /// a ferry route), or the Trains or Metro page browsed with nothing
    /// selected ([`Self::rail_page_browsing`]). Then its rows are at the
    /// top of Properties.
    pub(in crate::app) fn transit_in_use(&self) -> bool {
        let selected = self
            .selected
            .and_then(|id| self.world.get(id))
            .is_some_and(|i| {
                i.class() == ClassName::TransitLine
                    || (i.class() == ClassName::TransitStop
                        && i.parent()
                            .and_then(|p| self.world.get(p))
                            .is_some_and(|p| p.class() == ClassName::TransitLine))
            });
        selected
            || self.transit.adding
            || self.transit.drawing_track
            || self.transit.ferry.on
            || self.rail_page_browsing()
    }

    /// Shows the Transit panel: at the top of Properties while it's in
    /// use, or as its own tab with Properties closed.
    pub(in crate::app) fn open_transit_panel(&mut self) {
        use crate::layout::Pane;
        if !self.layout.is_open(Pane::Lines) && !self.layout.is_open(Pane::Properties) {
            self.layout.open(Pane::Lines);
        }
    }

    /// The edited line's route, found again when the world changes.
    pub(in crate::app) fn edited_route(&mut self) -> Option<(InstanceId, &LineRoute)> {
        let line = self.edited_line()?;
        let revision = self.world.revision_version();
        let fresh = self
            .transit
            .found
            .as_ref()
            .is_some_and(|(r, l, _)| *r == revision && *l == line);
        if !fresh {
            let found = transit::line_route(&self.world, line);
            self.transit.found = Some((revision, line, found));
        }
        self.transit.found.as_ref().map(|(_, l, found)| (*l, found))
    }

    /// What the Scene view draws for the edited line this frame (nothing
    /// with no line selected, or in Play).
    pub(in crate::app) fn refresh_transit_view(&mut self) {
        if self.transit.moving_station.is_some() {
            // A station being moved has the view (`follow_station_move`).
            return;
        }
        if self.playing() {
            self.transit.view = None;
            self.transit.adding = false;
            return;
        }
        let adding = self.transit.adding;
        let Some(line) = self.edited_line() else {
            self.transit.view = None;
            self.transit.view_for = None;
            self.transit.adding = false;
            return;
        };
        let key = (self.world.revision_version(), line, adding);
        if self.transit.view_for == Some(key) {
            return;
        }
        self.transit.view_for = Some(key);
        let Some((line, found)) = self.edited_route() else {
            return;
        };
        let found = found.clone();
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return;
        };
        let mut view = LineView {
            color: color32(settings.color),
            badge: settings.badge.clone(),
            adding,
            bus: !settings.mode.on_rails(),
            pairs: !settings.mode.on_rails() && !settings.looped,
            ..LineView::default()
        };
        let ids: Vec<InstanceId> = found.stops.iter().map(|s| s.id).collect();
        // A bus line's calls: each stop and its other side share a number.
        let calls = if settings.mode.on_rails() {
            (0..ids.len()).map(|k| vec![k]).collect()
        } else {
            transit::bus_calls(&self.world, &ids)
        };
        let call_of = |k: usize| calls.iter().position(|c| c.contains(&k)).unwrap_or(k);
        let rails = if settings.mode.on_rails() {
            transit::railways(&self.world)
        } else {
            Vec::new()
        };
        let roads = if settings.mode.on_rails() {
            Vec::new()
        } else {
            transit::roads(&self.world)
        };
        // Where each stop is: where its train's middle stops, or where it
        // was put (a bus stop, on the pavement; a stop at no railway).
        let place_of = |k: usize| -> Vec3 {
            let info = &found.stops[k];
            if settings.mode.on_rails()
                && let Some(on) = info.on
                && let Some((_, piece, _)) = rails.get(on.railway)
            {
                let alongs = transit::route::alongs_of(&piece.line);
                let p = transit::route::point_at(&piece.line, &alongs, on.along);
                return p.as_vec3() + Vec3::Y * piece.rail_top as f32;
            }
            self.world
                .get(info.id)
                .and_then(|i| i.property("Position"))
                .and_then(Value::as_vector3)
                .map_or(Vec3::ZERO, |v| Vec3::new(v.x, v.y, v.z))
        };
        for (k, info) in found.stops.iter().enumerate() {
            view.stops.push(StopMark {
                at: place_of(k),
                number: (call_of(k) + 1).to_string(),
                name: info.name.clone(),
                problem: found.problems.iter().any(|p| p.stop == Some(info.id)),
            });
        }
        if let Some(route) = &found.route {
            view.legs = route
                .legs
                .iter()
                .map(|leg| leg.line.iter().map(|p| p.as_vec3()).collect())
                .collect();
            // Where trains cross to the other track to turn back, drawn as
            // such (the line jumping tracks read as a mistake).
            view.crossovers = route
                .legs
                .iter()
                .flat_map(|leg| {
                    leg.crossovers.iter().map(move |&(from, to)| {
                        let at = |along| {
                            transit::route::point_at(&leg.line, &leg.alongs, along).as_vec3()
                        };
                        let mut points = vec![at(from)];
                        points.extend(
                            leg.line
                                .iter()
                                .zip(&leg.alongs)
                                .filter(|(_, a)| (from..to).contains(*a))
                                .map(|(p, _)| p.as_vec3()),
                        );
                        points.push(at(to));
                        points
                    })
                })
                .filter(|points: &Vec<Vec3>| points.len() >= 2)
                .collect();
        } else if found
            .problems
            .iter()
            .any(|p| p.text.starts_with("No railway joins") || p.text.starts_with("No road joins"))
        {
            // The first stop nothing joins to the one before it.
            for (k, info) in found.stops.iter().enumerate() {
                let c = call_of(k);
                if c > 0 && found.problems.iter().any(|p| p.stop == Some(info.id)) {
                    view.gaps
                        .push((view.stops[calls[c - 1][0]].at, view.stops[k].at));
                }
            }
        }
        if view.adding {
            for (_, road) in &roads {
                view.tracks
                    .push(road.line.iter().map(|p| p.as_vec3()).collect());
            }
            for (railway, piece, _) in &rails {
                view.tracks
                    .push(piece.line.iter().map(|p| p.as_vec3()).collect());
                let alongs = transit::route::alongs_of(&piece.line);
                let last = super::transit_steps::last_station(&self.world, line);
                let calls = self.already_called(line);
                // Its own platforms and each Station on it.
                for station in
                    axcenity_procedural::rail::station::stations_on(&self.world, *railway)
                {
                    let p = transit::route::point_at(&piece.line, &alongs, station.middle());
                    view.stations.push(StationSpot {
                        at: p.as_vec3() + Vec3::Y * piece.rail_top as f32,
                        last: last == Some(station.id),
                        already: calls
                            .iter()
                            .position(|&s| s == station.id)
                            .map(|k| k + 1)
                            .filter(|_| last != Some(station.id)),
                        name: station.name,
                    });
                }
            }
        }
        self.transit.view = Some(view);
    }

    /// A new line's name and properties for `mode`: the next of
    /// [`NEW_LINES`] not yet used, and the mode's service.
    pub(in crate::app) fn new_line_properties(
        &self,
        mode: Mode,
    ) -> (String, Vec<(&'static str, Value)>) {
        let taken: Vec<String> = lines(&self.world)
            .iter()
            .filter_map(|&l| LineSettings::of(&self.world, l).map(|s| s.name))
            .collect();
        let count = taken.len();
        let (name, letter, color) = NEW_LINES
            .iter()
            .copied()
            .find(|(n, ..)| !taken.iter().any(|t| t == n))
            .unwrap_or(NEW_LINES[count % NEW_LINES.len()]);
        let route_number = (40 + 2 * count).to_string();
        let (badge, every, speed, stop_time) = match mode {
            Mode::Metro => (letter.to_owned(), 4.0, 90.0, 20.0),
            Mode::Train => (letter.to_owned(), 20.0, 120.0, 40.0),
            Mode::Bus => (route_number.clone(), 10.0, 50.0, 15.0),
        };
        let cars = new_line_cars(mode) as f64;
        let line_name = match mode {
            Mode::Bus => format!("Route {route_number}"),
            _ => name.to_owned(),
        };
        let properties = vec![
            ("LineName", Value::String(line_name.clone())),
            ("Badge", Value::String(badge)),
            ("LineColor", Value::Color3(color3(color))),
            ("Mode", enum_item("TransitMode", mode.name())),
            ("Every", Value::Number(every)),
            ("Cars", Value::Number(cars)),
            ("Speed", Value::Number(speed)),
            ("StopTime", Value::Number(stop_time)),
        ];
        (line_name, properties)
    }

    /// A new line of `mode`, made up (the next of [`NEW_LINES`] not yet
    /// used), in the Workspace, selected, with the Lines panel open and
    /// Add stops on.
    pub(in crate::app) fn insert_transit_line(&mut self, mode: Mode) {
        self.transit.ferry.on = false;
        if self.playing() {
            return;
        }
        let (line_name, properties) = self.new_line_properties(mode);
        let workspace = self.world.workspace();
        self.insert_named(
            crate::tree::Insertable::TransitLine,
            Some(workspace),
            &line_name.replace(' ', ""),
            properties,
        );
        self.transit.current = self.selected;
        self.open_transit_panel();
        // Add stations (stops) is on only when there's track (a road) to
        // click: else the panel starts at step 1.
        self.transit.adding = if mode.on_rails() {
            !transit::railways(&self.world).is_empty()
        } else {
            !transit::roads(&self.world).is_empty()
        };
        if mode == Mode::Bus {
            self.keep_bus_files();
        }
    }

    /// Writes the City Bus's files into the project, as Insert ▸ Vehicle
    /// does, so a bus line's buses are drawn with its cabin maps (without
    /// them they're made in memory, plainer).
    fn keep_bus_files(&mut self) {
        let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        let Some(bus) = axcenity_procedural::vehicles::make("City Bus") else {
            return;
        };
        if let Err(err) = super::vehicles::write_vehicle_files(&folder, &bus) {
            self.output
                .error(format!("Could not write the City Bus's files: {err}"));
        }
    }

    /// A stop at `at` added to the edited line as its last, as one undo
    /// step; the line stays selected so the next click adds the next.
    pub(in crate::app) fn add_transit_stop(&mut self, at: Vec3) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        let line = self.edited_line()?;
        let settings = LineSettings::of(&self.world, line)?;
        let stops = transit::stops_of(&self.world, line);
        let number = if settings.mode.on_rails() {
            stops.len()
        } else {
            transit::bus_calls(&self.world, &stops).len()
        } + 1;
        // A bus stop stands on the pavement on the side clicked; out and
        // back, its other side goes across the road too, a little further
        // along, so buses going the other way have their own.
        let (here, mut across) = if settings.mode.on_rails() {
            (at, None)
        } else {
            match transit::kerb_spots(&self.world, at.as_dvec3()) {
                Some((here, _)) if settings.looped => (here.as_vec3(), None),
                Some((here, Some(there))) => (here.as_vec3(), Some(there.as_vec3())),
                // No pavement across the road clear of the crossings: one
                // side only, and it says so.
                Some((here, None)) => {
                    self.toasts.refused(tr_args(
                        "Stop {number}'s other side doesn't fit across the road clear of the crossing, so buses both ways stop at this one.",
                        &[("number", &number)],
                    ));
                    (here.as_vec3(), None)
                }
                None => (at, None),
            }
        };
        // A click near a crossing slides along the pavement clear of it,
        // which can bring it beside a stop already there (2026-12-31
        // walk: Stop 1 slid to 3 m from Stop 2): never two side by side.
        if !settings.mode.on_rails()
            && let Some(near) = stops.iter().find(|&&stop| {
                self.world
                    .get(stop)
                    .and_then(|i| match i.property("Position") {
                        Some(Value::Vector3(p)) => Some(Vec3::new(p.x, p.y, p.z)),
                        _ => None,
                    })
                    .is_some_and(|p| p.distance(here) < STOPS_APART)
            })
        {
            let name = self.world.get(*near).map_or_else(String::new, |i| i.name().to_owned());
            self.toasts.refused(tr_args(
                "{name} is already here: click further along the street for the next stop.",
                &[("name", &name)],
            ));
            return None;
        }
        let make = |world: &mut World, at: Vec3, name: &str| -> Option<InstanceId> {
            let id = world.create(ClassName::TransitStop).ok()?;
            world
                .set_property(
                    id,
                    "Position",
                    Value::Vector3(Vector3::new(at.x, at.y, at.z)),
                )
                .ok()?;
            let name = crate::tree::unique_name(world, line, name);
            world.set_name(id, &name).ok()?;
            Some(id)
        };
        // A bus line whose stops come back round (its last near its first,
        // or turning back would turn round in a dead end) loops by itself,
        // in the same undo step, until Loop or Turn back is picked.
        let mut looping = None;
        let picked = self
            .world
            .get(line)
            .is_some_and(|l| l.attribute(super::transit_ends::ENDS_PICKED).is_some());
        if !settings.mode.on_rails() && !settings.looped && !picked {
            let mut trial = self.world.clone();
            if let Some(id) = make(&mut trial, here, "Trial") {
                let _ = trial.set_parent(id, Some(line));
            }
            if super::transit_ends::loop_suits(&trial, line) {
                looping = Some(self.world.clone());
                across = None;
            }
        }
        // On a rail line a click calls at the station there, or puts a
        // new Station there (unless one doesn't fit, which the Scene
        // view's ghost already says).
        let mut station = None;
        let mut new_station = None;
        // The world before the line's trains were fitted for this click,
        // so the fit and the station are one undo step.
        let mut fitted = None;
        if settings.mode.on_rails() {
            let (mut click, fewer) = match self.planned_station_click(at.as_dvec3()) {
                Some((click, fewer)) => (Some(click), fewer),
                None => (None, None),
            };
            // Fewer cars first (the ghost said so): the line's first
            // station on a short track, a track too short for its trains,
            // or a station too near another; then the station.
            if let Some(cars) = fewer
                && let Some(edits) = self.trains_edits(cars, None)
            {
                fitted = Some((self.world.clone(), cars));
                for (id, edits) in edits {
                    for edit in edits {
                        if let Err(err) = super::edits::set(&mut self.world, id, edit) {
                            self.output.error(format!("Could not change that: {err:#}"));
                        }
                    }
                }
                click = transit::station_click(&self.world, at.as_dvec3(), self.line_platform());
            }
            let already = match &click {
                Some(transit::StationClick::At(on)) => {
                    self.already_called(line).iter().position(|&s| s == on.id)
                }
                _ => None,
            };
            match click {
                // Never the same station twice in a row (a double-click).
                Some(transit::StationClick::At(on))
                    if super::transit_steps::last_station(&self.world, line) == Some(on.id) =>
                {
                    return None;
                }
                // A turn-back line calls at its stations both ways: one
                // it already calls at isn't added again.
                Some(transit::StationClick::At(on)) if already.is_some() => {
                    let k = already.unwrap_or(0);
                    let name = if on.name.is_empty() {
                        tr("This station").to_owned()
                    } else {
                        on.name.clone()
                    };
                    self.toasts
                        .refused(crate::viewport::line_tool::already_words(&name, k + 1));
                    if let Some((before, _)) = fitted {
                        self.world = before;
                    }
                    return None;
                }
                Some(transit::StationClick::At(on)) => station = Some(on.id),
                Some(transit::StationClick::New { railway, at, .. }) => {
                    let id = self.new_station(railway, at.as_vec3())?;
                    station = Some(id);
                    new_station = Some(id);
                }
                // Never silently: the click says why, as the ghost does.
                Some(transit::StationClick::Blocked { why, .. }) => {
                    let words = super::transit_steps::refusal_words(why, self.line_platform());
                    self.toasts.refused(words);
                    if let Some((before, _)) = fitted {
                        self.world = before;
                    }
                    return None;
                }
                // Open ground: no track near enough to put a station on.
                None => {
                    self.toasts.refused(tr("Click on a track to add a station"));
                    return None;
                }
            }
        }
        let Some(id) = make(&mut self.world, here, &format!("Stop{number}")) else {
            if let Some((before, _)) = fitted {
                self.world = before;
            }
            return None;
        };
        if let Some(station) = station {
            let _ = self
                .world
                .set_property(id, "Station", Value::Instance(Some(station)));
        }
        let mut puts = vec![id];
        if let Some(there) = across
            && let Some(other) = make(&mut self.world, there, &format!("Stop{number}Across"))
        {
            let _ = self
                .world
                .set_property(id, "Across", Value::Instance(Some(other)));
            let _ = self
                .world
                .set_property(other, "Across", Value::Instance(Some(id)));
            puts.push(other);
        }
        let end = self.world.get(line).map_or(0, |l| l.children().len());
        let places = puts
            .iter()
            .enumerate()
            .map(|(k, &stop)| {
                let place = Place {
                    parent: line,
                    index: end + k,
                };
                (stop, Some(place))
            })
            .collect();
        let mut places: Vec<(InstanceId, Option<Place>)> = places;
        if let Some(station) = new_station {
            let workspace = self.world.workspace();
            let index = self.world.get(workspace).map_or(0, |w| w.children().len());
            places.insert(
                0,
                (
                    station,
                    Some(Place {
                        parent: workspace,
                        index,
                    }),
                ),
            );
        }
        let label = if new_station.is_some() {
            tr("Add station")
        } else {
            tr("Add stop")
        };
        if let Some((before, cars)) = fitted {
            // The fit and the station: one step, and it says so.
            for (stop, place) in places {
                if let Err(err) = crate::history::put(&mut self.world, stop, place) {
                    self.output.error(format!("Could not do that: {err}"));
                }
            }
            self.history.seal();
            self.history
                .record_world(&mut self.world, label.to_owned(), before);
            self.history.seal();
            self.toasts.success(if cars == 1 {
                tr("Trains on this line are now 1 car long, so the stations fit").to_owned()
            } else {
                tr_args(
                    "Trains on this line are now {cars} cars, so the stations fit",
                    &[("cars", &cars)],
                )
            });
            self.generate_frame();
        } else if let Some(before) = looping {
            // The stop, and the line looping without its stops' other
            // sides: one step, and it says so.
            for (stop, place) in places {
                if let Err(err) = crate::history::put(&mut self.world, stop, place) {
                    self.output.error(format!("Could not do that: {err}"));
                }
            }
            super::transit_ends::apply_ends(&mut self.world, line, true);
            self.history.seal();
            self.history
                .record_world(&mut self.world, label.to_owned(), before);
            self.history.seal();
            self.toasts.success(tr_args(
                "{line} now loops, as its stops come back round: buses go on from the last stop to the first. Turn back is beside Loop on the Add stops card.",
                &[("line", &settings.name)],
            ));
            self.generate_frame();
        } else if !self.put_all(places, label.to_owned()) {
            return None;
        }
        self.selected = Some(line);
        Some(id)
    }

    /// A Station on `railway` at `at`, named "Station N" (N one more than
    /// the stations there are), not yet in the tree.
    fn new_station(&mut self, railway: InstanceId, at: Vec3) -> Option<InstanceId> {
        let name = next_station_name(&self.world);
        let id = self.world.create(ClassName::Station).ok()?;
        let world = &mut self.world;
        world
            .set_property(id, "StationName", Value::String(name.clone()))
            .ok()?;
        world
            .set_property(id, "Railway", Value::Instance(Some(railway)))
            .ok()?;
        // Its platforms as long as the line's trains.
        let long = self.line_platform();
        let world = &mut self.world;
        world
            .set_property(id, "PlatformLength", Value::Number(long))
            .ok()?;
        world
            .set_property(
                id,
                "Position",
                Value::Vector3(Vector3::new(at.x, at.y, at.z)),
            )
            .ok()?;
        let workspace = world.workspace();
        let unique = crate::tree::unique_name(world, workspace, &name);
        world.set_name(id, &unique).ok()?;
        Some(id)
    }

    /// Puts each of `places`' instances at its place in the tree (`None`
    /// takes it out), in order, as one undo step named `label`.
    fn put_all(&mut self, places: Vec<(InstanceId, Option<Place>)>, label: String) -> bool {
        let mut moves = Vec::new();
        for (id, place) in places {
            let before = crate::history::place_of(&self.world, id);
            if let Err(err) = crate::history::put(&mut self.world, id, place) {
                self.output.error(format!("Could not do that: {err}"));
                // What's done so far is still one step.
                self.history.record_tree(&mut self.world, label, moves);
                return false;
            }
            moves.push(crate::history::Move {
                id,
                before,
                after: place,
            });
        }
        self.history.record_tree(&mut self.world, label, moves);
        true
    }

    /// Takes `stops` off their line, as one undo step.
    pub(in crate::app) fn remove_transit_stops(&mut self, line: InstanceId, stops: &[InstanceId]) {
        let places = stops.iter().map(|&stop| (stop, None)).collect();
        self.put_all(places, tr("Take stop off").to_owned());
        self.selected = Some(line);
    }

    /// Moves the bus line `line`'s call `call` (a stop, with its other
    /// side) `by` places along its order, as one undo step.
    pub(in crate::app) fn move_bus_call(&mut self, line: InstanceId, call: usize, by: isize) {
        let stops = transit::stops_of(&self.world, line);
        let mut calls = transit::bus_calls(&self.world, &stops);
        let to = call as isize + by;
        if to < 0 || to as usize >= calls.len() {
            return;
        }
        calls.swap(call, to as usize);
        // The stops in their new order, where the stops were among all
        // the line's children: all out, then back in, in order.
        let mut slots: Vec<usize> = stops
            .iter()
            .filter_map(|&s| crate::history::place_of(&self.world, s).map(|p| p.index))
            .collect();
        slots.sort_unstable();
        let order: Vec<InstanceId> = calls.iter().flatten().map(|&k| stops[k]).collect();
        let mut places: Vec<(InstanceId, Option<Place>)> =
            order.iter().rev().map(|&s| (s, None)).collect();
        // Out from the last, so the indices of the rest hold; then in from
        // the first.
        places.sort_by_key(|&(s, _)| {
            std::cmp::Reverse(crate::history::place_of(&self.world, s).map_or(0, |p| p.index))
        });
        for (k, &stop) in order.iter().enumerate() {
            let index = slots.get(k).copied().unwrap_or(usize::MAX);
            places.push((
                stop,
                Some(Place {
                    parent: line,
                    index,
                }),
            ));
        }
        self.put_all(places, tr("Move stop").to_owned());
    }

    pub(in crate::app) fn line_tool_action(&mut self, action: LineToolAction) {
        if self.transit.moving_station.is_some() {
            self.station_move_action(action);
            return;
        }
        match action {
            LineToolAction::AddStop(at) => {
                self.add_transit_stop(at);
                self.generate_frame();
            }
            LineToolAction::MoveStop(k, at) => {
                let stop = self
                    .edited_route()
                    .and_then(|(_, found)| found.stops.get(k).map(|s| s.id));
                if let Some(stop) = stop {
                    self.history.seal();
                    let at = Value::Vector3(Vector3::new(at.x, at.y, at.z));
                    self.set_line_property(stop, "Position", at, tr("Move stop"));
                    self.history.seal();
                    self.generate_frame();
                }
            }
            LineToolAction::Done => self.transit.adding = false,
        }
        self.refresh_transit_view();
    }

    /// The stop `stop` of `line` moved `by` places along its order (-1
    /// earlier, 1 later), as one undo step.
    pub(in crate::app) fn move_transit_stop(
        &mut self,
        line: InstanceId,
        stop: InstanceId,
        by: isize,
    ) {
        let stops = transit::stops_of(&self.world, line);
        let Some(k) = stops.iter().position(|&s| s == stop) else {
            return;
        };
        let to = k as isize + by;
        if to < 0 || to as usize >= stops.len() {
            return;
        }
        // Where the stop it trades places with is among all the line's
        // children.
        let other = stops[to as usize];
        let Some(index) = crate::history::place_of(&self.world, other).map(|p| p.index) else {
            return;
        };
        self.place(
            stop,
            Some(Place {
                parent: line,
                index,
            }),
            tr("Move stop").to_owned(),
        );
    }

    /// Sets the edited line's or stop's `name` to `value`, merged with
    /// the edits of the same row just before it (a drag).
    pub(in crate::app) fn set_line_property(
        &mut self,
        id: InstanceId,
        name: &'static str,
        value: Value,
        label: &str,
    ) {
        if self.world.get(id).and_then(|i| i.property(name)) == Some(&value) {
            return;
        }
        self.change(
            id,
            Field::Property(name),
            label.to_owned(),
            vec![Edit::Property(name, value)],
        );
    }

    /// The Transit panel: the lines, then the guided steps for the one
    /// being made or edited (`app/transit_steps.rs`), then everything else
    /// under More options.
    pub(in crate::app) fn lines_pane(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let playing = self.playing();
            crate::widgets::section_label(ui, tr("Transit"));
            let all = lines(&self.world);
            let edited = self.edited_line();
            if all.is_empty() && !self.transit.ferry.on {
                ui.label(tr("A train line in three steps. You can change everything later."));
            }
            for &line in &all {
                let Some(settings) = LineSettings::of(&self.world, line) else {
                    continue;
                };
                let stops = transit::stops_of(&self.world, line).len();
                let picked = ui
                    .horizontal(|ui| {
                        badge(ui, settings.color, &settings.badge, 22.0);
                        let text = match stops {
                            0 => tr_args("{name} · no stops", &[("name", &settings.name)]),
                            1 => tr_args("{name} · 1 stop", &[("name", &settings.name)]),
                            _ => tr_args(
                                "{name} · {count} stops",
                                &[("name", &settings.name), ("count", &stops)],
                            ),
                        };
                        ui.add(egui::Button::selectable(edited == Some(line), text))
                            .clicked()
                    })
                    .inner;
                if picked {
                    self.transit.ferry.on = false;
                    self.transit.current = Some(line);
                    self.select_from_viewport(Some(line));
                }
            }
            self.ferry_list(ui);
            ui.add_space(4.0);
            ui.add_enabled_ui(!playing, |ui| {
                crate::responsive::toolbar(ui, |ui| {
                    if ui
                        .button(theme::with_icon(icons::TRAIN_SIMPLE, tr("New train line")))
                        .tip(tr(
                            "A train line: draw its track or use the track there is, add its stations, press Play. Metro or Train is under More options.",
                        ))
                        .clicked()
                    {
                        self.insert_transit_line(Mode::Metro);
                    }
                    if ui
                        .button(theme::with_icon(icons::BUS, tr("New bus line")))
                        .tip(tr(
                            "A bus line: pick the roads, click beside them to add its stops, press Play.",
                        ))
                        .clicked()
                    {
                        self.insert_transit_line(Mode::Bus);
                    }
                    if ui
                        .button(theme::with_icon(icons::BOAT, tr("New ferry route")))
                        .tip(tr(
                            "A ferry route: a ferry at one slip, click the slip it sails to, press Play.",
                        ))
                        .clicked()
                    {
                        self.insert_ferry_route();
                    }
                });
            });
            ui.add_space(8.0);
            let ferry = self.transit.ferry.on;
            if ferry {
                self.ferry_steps(ui);
            } else {
                self.transit_steps(ui, edited);
            }
            ui.add_space(4.0);
            let open = self.transit.more_options;
            let fold = egui::CollapsingHeader::new(tr("More options"))
                .id_salt("transit more options")
                .open(Some(open))
                .show(ui, |ui| match edited {
                    _ if ferry => self.ferry_options(ui),
                    Some(line) => {
                        self.line_look_section(ui, line, playing);
                        ui.add_space(10.0);
                        self.line_stops_section(ui, line, playing);
                        ui.add_space(10.0);
                        self.line_service_section(ui, line, playing);
                        ui.add_space(10.0);
                        self.line_voices_section(ui, playing);
                    }
                    None => {
                        ui.label(tr("Start the line in step 1 to set its name, color and how often it runs."));
                    }
                });
            if fold.header_response.clicked() {
                self.transit.more_options = !open;
            }
            if !open {
                let hint = if ferry {
                    tr("Speed and stop time.")
                } else {
                    tr("Name and color, Metro or Train, stop order, how often it runs, announcements.")
                };
                ui.label(egui::RichText::new(hint).weak());
            }
        });
    }

    fn line_look_section(&mut self, ui: &mut egui::Ui, line: InstanceId, playing: bool) {
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return;
        };
        crate::widgets::section_label(ui, tr("1  Name and color"));
        ui.add_enabled_ui(!playing, |ui| {
            ui.horizontal(|ui| {
                badge(ui, settings.color, &settings.badge, 40.0);
                ui.vertical(|ui| {
                    let mut name = settings.name.clone();
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut name).hint_text(tr("Line name")))
                        .tip(tr("What its signs say and its announcements read, such as \"Copper Line\"."));
                    if edit.changed() {
                        self.set_line_property(line, "LineName", Value::String(name), tr("Rename line"));
                    }
                    if edit.lost_focus() {
                        self.history.seal();
                    }
                    ui.horizontal(|ui| {
                        ui.label(tr("Badge"));
                        let mut text = settings.badge.clone();
                        let edit = ui
                            .add(egui::TextEdit::singleline(&mut text).desired_width(44.0).char_limit(3))
                            .tip(tr("The letter or number on its round badge, on maps, signs and its trains."));
                        if edit.changed() {
                            self.set_line_property(line, "Badge", Value::String(text), tr("Change badge"));
                        }
                        if edit.lost_focus() {
                            self.history.seal();
                        }
                        let mut rgb = bytes(settings.color);
                        if crate::color_palette::edit_srgb(ui, &mut rgb)
                            .tip(tr("Its color on badges, signs, maps and its route."))
                            .changed()
                        {
                            self.set_line_property(
                                line,
                                "LineColor",
                                Value::Color3(color3(rgb)),
                                tr("Change line color"),
                            );
                        }
                    });
                });
            });
            let mut mode = settings.mode;
            if mode == Mode::Bus {
                ui.label(
                    egui::RichText::new(tr(
                        "A bus line: city buses along the roads, kneeling at the kerb at each stop.",
                    ))
                    .weak(),
                );
            } else if crate::widgets::segmented_tips(
                ui,
                &mut mode,
                &[
                    (Mode::Metro, Some(icons::TRAIN_SIMPLE), tr("Metro")),
                    (Mode::Train, Some(icons::TRAIN_REGIONAL), tr("Train")),
                ],
                &[
                    tr("Metro cars with doors on both sides and room to stand."),
                    tr("Regional train cars with rows of seats."),
                ],
            )
            .0
            {
                self.history.seal();
                self.set_line_property(line, "Mode", enum_item("TransitMode", mode.name()), tr("Change line kind"));
                self.history.seal();
            }
        });
    }

    fn line_stops_section(&mut self, ui: &mut egui::Ui, line: InstanceId, playing: bool) {
        crate::widgets::section_label(ui, tr("2  Stops"));
        let found = self
            .edited_route()
            .map(|(_, found)| found.clone())
            .unwrap_or_default();
        ui.add_enabled_ui(!playing, |ui| {
            let on = self.transit.adding;
            if ui
                .add(egui::Button::selectable(
                    on,
                    theme::with_icon(icons::MAP_PIN_PLUS, tr("Add stops")),
                ))
                .tip(tr(
                    "Click stations in the Scene view, in the order the line calls at them. Each click adds the next stop. Esc stops adding.",
                ))
                .clicked()
            {
                self.transit.adding = !on;
            }
            if self.transit.adding {
                let bus = self.transit.view.as_ref().is_some_and(|v| v.bus);
                ui.label(if bus {
                    tr("Click beside roads in the Scene view in order: each click is a stop at the kerb, with its other side across the road. Drag a stop's disc to move it. Press Esc when you're done.")
                } else {
                    tr("Click stations in the Scene view in order: each white ring is one. Press Esc when you're done.")
                });
            }
            if found.stops.is_empty() {
                ui.label(tr("No stops yet."));
            }
            let bus = self.transit.view.as_ref().is_some_and(|v| v.bus);
            if bus {
                self.bus_stop_rows(ui, line, &found);
                return;
            }
            let count = found.stops.len();
            for (k, stop) in found.stops.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{}", k + 1)).strong());
                    if let Some(problem) = found.problems.iter().find(|p| p.stop == Some(stop.id)) {
                        ui.colored_label(theme::palette(ui.ctx()).error, icons::WARNING)
                            .tip(&problem.text);
                    }
                    let mut name = stop.name.clone();
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut name).desired_width(120.0))
                        .tip(tr("The stop's name on signs and in announcements. Empty takes the station's."));
                    if edit.changed() {
                        self.set_line_property(stop.id, "StopName", Value::String(name), tr("Rename stop"));
                    }
                    if edit.lost_focus() {
                        self.history.seal();
                    }
                    if ui
                        .add_enabled(k > 0, egui::Button::new(icons::ARROW_UP).small())
                        .tip(tr("Call here one stop earlier."))
                        .clicked()
                    {
                        self.move_transit_stop(line, stop.id, -1);
                    }
                    if ui
                        .add_enabled(k + 1 < count, egui::Button::new(icons::ARROW_DOWN).small())
                        .tip(tr("Call here one stop later."))
                        .clicked()
                    {
                        self.move_transit_stop(line, stop.id, 1);
                    }
                    if ui
                        .add(egui::Button::new(icons::X).small())
                        .tip(tr("Take this stop off the line."))
                        .clicked()
                    {
                        self.delete(stop.id);
                        self.selected = Some(line);
                    }
                });
                if stop.on.is_some_and(|on| !on.left && !on.right && !on.island) {
                    ui.label(
                        egui::RichText::new(tr("No platform here, so trains stop but no doors open."))
                            .weak(),
                    );
                }
            }
        });
    }

    /// A bus line's stops in the Lines panel: one row a call (its name,
    /// earlier, later, off), and under it its other side across the road,
    /// which can come off by itself.
    fn bus_stop_rows(&mut self, ui: &mut egui::Ui, line: InstanceId, found: &LineRoute) {
        let ids: Vec<InstanceId> = found.stops.iter().map(|s| s.id).collect();
        let calls = transit::bus_calls(&self.world, &ids);
        let count = calls.len();
        let problem = |id: InstanceId| found.problems.iter().find(|p| p.stop == Some(id));
        for (c, call) in calls.iter().enumerate() {
            let stop = &found.stops[call[0]];
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{}", c + 1)).strong());
                for &k in call {
                    if let Some(problem) = problem(found.stops[k].id) {
                        ui.colored_label(theme::palette(ui.ctx()).error, icons::WARNING)
                            .tip(&problem.text);
                    } else if let Some(note) = found
                        .notes
                        .iter()
                        .find(|n| n.stop == Some(found.stops[k].id))
                    {
                        ui.colored_label(theme::palette(ui.ctx()).warning, icons::WARNING)
                            .tip(&note.text);
                    }
                }
                let mut name = stop.name.clone();
                let edit = ui
                    .add(egui::TextEdit::singleline(&mut name).desired_width(120.0))
                    .tip(tr(
                        "The stop's name on signs and in announcements, both sides of the road.",
                    ));
                if edit.changed() {
                    self.set_line_property(
                        stop.id,
                        "StopName",
                        Value::String(name),
                        tr("Rename stop"),
                    );
                }
                if edit.lost_focus() {
                    self.history.seal();
                }
                if ui
                    .add_enabled(c > 0, egui::Button::new(icons::ARROW_UP).small())
                    .tip(tr("Call here one stop earlier."))
                    .clicked()
                {
                    self.move_bus_call(line, c, -1);
                }
                if ui
                    .add_enabled(c + 1 < count, egui::Button::new(icons::ARROW_DOWN).small())
                    .tip(tr("Call here one stop later."))
                    .clicked()
                {
                    self.move_bus_call(line, c, 1);
                }
                if ui
                    .add(egui::Button::new(icons::X).small())
                    .tip(tr("Take this stop off the line, both sides of the road."))
                    .clicked()
                {
                    let both: Vec<InstanceId> = call.iter().map(|&k| ids[k]).collect();
                    self.remove_transit_stops(line, &both);
                }
            });
            if let Some(&other) = call.get(1) {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.label(egui::RichText::new(tr("↳ its other side, across the road")).weak())
                        .tip(tr("Buses going the other way stop here. Drag either side's disc in the Scene view to move it."));
                    if ui
                        .add(egui::Button::new(icons::X).small())
                        .tip(tr("Take this side off: buses both ways stop at the other."))
                        .clicked()
                    {
                        self.remove_transit_stops(line, &[ids[other]]);
                    }
                });
            }
        }
    }

    fn line_service_section(&mut self, ui: &mut egui::Ui, line: InstanceId, playing: bool) {
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return;
        };
        crate::widgets::section_label(ui, tr("3  How it runs"));
        let bus = settings.mode == Mode::Bus;
        ui.add_enabled_ui(!playing, |ui| {
            let mut ends_loop = settings.looped;
            let tips = if bus {
                [
                    tr("Buses run to the last stop, drive round to its other side, and come back to the first, for good."),
                    tr("A ring: from the last stop buses go on round to the first. The roads must join up."),
                ]
            } else {
                [
                    tr("Trains run to the last stop, then back to the first, for good."),
                    tr("A ring: from the last stop trains go on round to the first. The railways must join up."),
                ]
            };
            if crate::widgets::segmented_tips(
                ui,
                &mut ends_loop,
                &[(false, None, tr("Turn back at each end")), (true, None, tr("Loop"))],
                &tips,
            )
            .0
            {
                self.set_line_ends(line, ends_loop);
            }
            // Right under Loop and Turn back too, for a panel scrolled
            // down here.
            let found = self
                .edited_route()
                .map(|(_, f)| f.clone())
                .unwrap_or_default();
            if found.route.is_none() && !found.problems.is_empty() {
                problem_lines(ui, &found.problems);
            }
            // Where buses can't drive round to the other side, they turn
            // round out of sight: say how to make it look better.
            if bus
                && found
                    .route
                    .as_ref()
                    .is_some_and(|r| r.legs.iter().any(|l| !l.turns.is_empty()))
            {
                ui.label(
                    egui::RichText::new(tr(
                        "Buses fade out to turn round where no roads lead round: a loop, a roundabout or a block to drive round at each end would look better.",
                    ))
                    .weak(),
                );
            }
            let rows = if bus {
                vec![
                    ("Every", tr("Every"), settings.every, [1.0, 60.0], " min", tr("Minutes between one bus and the next at each stop.")),
                    ("Speed", tr("Top speed"), settings.speed_kmh, [20.0, 160.0], " km/h", tr("The fastest its buses go between stops.")),
                    ("StopTime", tr("Wait at stops"), settings.stop_secs, [5.0, 120.0], " s", tr("Seconds each bus waits at a stop, kneeling with its doors open.")),
                ]
            } else {
                vec![
                    ("Every", tr("Every"), settings.every, [1.0, 60.0], " min", tr("Minutes between one train and the next at each stop.")),
                    ("Cars", tr("Cars"), settings.cars as f64, [1.0, 8.0], "", tr("Cars in each train.")),
                    ("Speed", tr("Top speed"), settings.speed_kmh, [20.0, 160.0], " km/h", tr("The fastest its trains go, where the railway allows.")),
                    ("StopTime", tr("Wait at stops"), settings.stop_secs, [5.0, 120.0], " s", tr("Seconds the doors stay open at each stop.")),
                ]
            };
            for (name, label, value, range, suffix, tip) in rows {
                ui.horizontal(|ui| {
                    ui.label(label).tip(tip);
                    let mut v = value;
                    let response = axcenity_editor_kit::numeric::slider(ui, ("line", name), &mut v, range[0]..=range[1], suffix);
                    if response.changed() {
                        let v = if name == "Cars" { v.round() } else { v };
                        self.set_line_property(line, name, Value::Number(v), tr("Change line service"));
                    }
                    if response.drag_stopped() || response.lost_focus() {
                        self.history.seal();
                    }
                });
            }
        });
        let found = self
            .edited_route()
            .map(|(_, f)| f.clone())
            .unwrap_or_default();
        if let Some(route) = found.route {
            let seconds =
                transit::round_trip_seconds(&route, settings.speed_kmh, settings.stop_secs);
            let trains = if route.single_track {
                1
            } else {
                transit::vehicles_needed(seconds, settings.every)
            };
            let minutes = (seconds / 60.0).round().max(1.0);
            ui.label(if bus {
                if trains == 1 {
                    tr_args(
                        "A round trip takes about {minutes} minutes, so one bus runs it.",
                        &[("minutes", &minutes)],
                    )
                } else {
                    tr_args(
                        "A round trip takes about {minutes} minutes, so {trains} buses run it.",
                        &[("minutes", &minutes), ("trains", &trains)],
                    )
                }
            } else if trains == 1 {
                tr_args(
                    "A round trip takes about {minutes} minutes, so one train runs it.",
                    &[("minutes", &minutes)],
                )
            } else {
                tr_args(
                    "A round trip takes about {minutes} minutes, so {trains} trains run it.",
                    &[("minutes", &minutes), ("trains", &trains)],
                )
            });
            if route.single_track {
                ui.label(
                    egui::RichText::new(tr(
                        "It runs on a single track, so only one train fits. Use Double Track railways for more.",
                    ))
                    .weak(),
                );
            }
        }
    }
}

/// The name for a new Station: "Station 1", "Station 2" and so on, the
/// first number no station is called.
pub(in crate::app) fn next_station_name(world: &World) -> String {
    let taken: Vec<String> = world
        .all_below(world.workspace(), |class| class == ClassName::Station)
        .into_iter()
        .filter_map(|id| match world.get(id)?.property("StationName") {
            Some(Value::String(name)) => Some(name.clone()),
            _ => None,
        })
        .collect();
    (1..)
        .map(|n: usize| tr_args("Station {number}", &[("number", &n)]))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}
