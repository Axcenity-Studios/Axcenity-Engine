//! A Station selected (a click on its platforms anywhere a train isn't
//! standing picks it): a card at the top of Properties, over its own
//! groups, says what it is in a line's terms: its name, the lines that
//! stop there and how long their trains wait, and Move.
//!
//! Move is the Transit panel's Add stops again, for one station: its
//! ghost follows the pointer along any track, blue where it fits, orange
//! where it doesn't and why, and a click puts it there (one undo step,
//! the stops at it with it). Esc keeps it where it was.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::rail::station::{StationSettings, station_on};
use axcenity_procedural::transit::{self, LineSettings, StationMove};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::*;
use crate::viewport::line_tool::{LineToolAction, LineView, StationGhost};
use crate::widgets::Tip;

/// A train's wait at a station, seconds: what − and + step by, and the
/// most a line takes.
const WAIT_STEP: f64 = 5.0;
const LONGEST_WAIT: f64 = 600.0;

impl EditorApp {
    /// The Station selected, alone.
    pub(in crate::app) fn picked_station(&self) -> Option<InstanceId> {
        let id = self.selected.filter(|_| self.selection.len() == 1)?;
        (self.world.get(id)?.class() == ClassName::Station).then_some(id)
    }

    /// The name `station`'s signs show: its StationName, else its own.
    pub(in crate::app) fn station_name(&self, station: InstanceId) -> String {
        let Some(instance) = self.world.get(station) else {
            return String::new();
        };
        StationSettings::of(instance)
            .map(|s| s.name)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| instance.name().to_owned())
    }

    /// The stops of rail lines at `station`, by line, in the lines'
    /// order: a TransitStop whose Station it is, or one with none put on
    /// its platforms.
    pub(in crate::app) fn stops_at_station(
        &self,
        station: InstanceId,
    ) -> Vec<(InstanceId, Vec<InstanceId>)> {
        let on = station_on(&self.world, station);
        let position = |id: InstanceId| {
            self.world
                .get(id)
                .and_then(|i| i.property("Position"))
                .and_then(Value::as_vector3)
        };
        let middle = position(station);
        let half = on.as_ref().map_or(0.0, |s| (s.to - s.from) / 2.0) as f32;
        let mut out = Vec::new();
        for line in self.world.all_of(ClassName::TransitLine) {
            if LineSettings::of(&self.world, line).is_none_or(|s| !s.mode.on_rails()) {
                continue;
            }
            let Some(instance) = self.world.get(line) else {
                continue;
            };
            let stops: Vec<InstanceId> = instance
                .children()
                .iter()
                .copied()
                .filter(|&stop| {
                    let Some(stop_instance) = self.world.get(stop) else {
                        return false;
                    };
                    if stop_instance.class() != ClassName::TransitStop {
                        return false;
                    }
                    match stop_instance.property("Station") {
                        Some(Value::Instance(Some(at))) => *at == station,
                        _ => match (position(stop), middle) {
                            (Some(p), Some(m)) => {
                                let away = Vec3::new(p.x - m.x, 0.0, p.z - m.z).length();
                                away <= half.max(1.0)
                            }
                            _ => false,
                        },
                    }
                })
                .collect();
            if !stops.is_empty() {
                out.push((line, stops));
            }
        }
        out
    }

    /// Move on a station's card: its ghost follows the pointer along the
    /// tracks until a click puts it down or Esc.
    pub(in crate::app) fn start_moving_station(&mut self, station: InstanceId) {
        self.transit.moving_station = Some(station);
        self.transit.view_for = None;
        self.refresh_transit_view();
    }

    /// A station's platforms dragged in the Scene view: it's picked and
    /// moved as Move moves it, put down where the drag lets go
    /// (`viewport/line_tool.rs`), so the status bar's "Drag it to move
    /// it" slides it along a track with the same ghost and undo step.
    pub(in crate::app) fn drag_station(&mut self, station: InstanceId) {
        if self.playing() {
            return;
        }
        self.select_from_viewport(Some(station));
        self.start_moving_station(station);
    }

    pub(in crate::app) fn stop_moving_station(&mut self) {
        self.transit.moving_station = None;
        self.transit.view = None;
        self.transit.view_for = None;
    }

    /// While a station is being moved, the Scene view's tracks to put it
    /// on, as Add stops has them, and what a click does.
    pub(in crate::app) fn station_move_view(&mut self, station: InstanceId) {
        let key = (self.world.revision_version(), station, true);
        if self.transit.view_for != Some(key) {
            self.transit.view_for = Some(key);
            let tracks = transit::railways(&self.world)
                .into_iter()
                .map(|(_, piece, _)| piece.line.iter().map(|p| p.as_vec3()).collect())
                .collect();
            let name = self.station_name(station);
            self.transit.view = Some(LineView {
                color: egui::Color32::from_rgb(70, 140, 255),
                adding: true,
                tracks,
                hint: Some(tr_args(
                    "Click on a track to move {name} there",
                    &[("name", &name)],
                )),
                ..LineView::default()
            });
        }
        let spot = self.viewport.line_tool.track_spot();
        let ghost = spot.and_then(|spot| self.station_move_ghost(station, spot));
        if let Some(view) = self.transit.view.as_mut() {
            view.ghost = ghost;
        }
    }

    /// The ghost for `station` moved to the track spot `spot`.
    fn station_move_ghost(&self, station: InstanceId, spot: Vec3) -> Option<StationGhost> {
        let name = self.station_name(station);
        let long = self
            .world
            .get(station)
            .and_then(StationSettings::of)
            .map_or(0.0, |s| s.length);
        let quads = |outline: &[[axcenity_render::glam::DVec3; 4]]| {
            outline
                .iter()
                .map(|quad| quad.map(|c| c.as_vec3()))
                .collect::<Vec<_>>()
        };
        Some(
            match transit::station_move(&self.world, station, spot.as_dvec3())? {
                StationMove::To { footprint, at, .. } => {
                    let slid = Vec3::new(at.x as f32 - spot.x, 0.0, at.z as f32 - spot.z).length()
                        > (1.0 / 0.35) as f32;
                    StationGhost {
                        spot,
                        outline: quads(&footprint.outline),
                        fits: true,
                        words: if slid {
                            tr_args(
                                "Click to move {name} as near here as it fits",
                                &[("name", &name)],
                            )
                        } else {
                            tr_args("Click to move {name} here", &[("name", &name)])
                        },
                    }
                }
                StationMove::Blocked { why, outline } => StationGhost {
                    spot,
                    outline: quads(&outline),
                    fits: false,
                    words: super::transit_steps::refusal_words(why, long),
                },
            },
        )
    }

    /// The Scene view's click (or Esc) while a station is being moved.
    pub(in crate::app) fn station_move_action(&mut self, action: LineToolAction) {
        let Some(station) = self.transit.moving_station else {
            return;
        };
        match action {
            LineToolAction::AddStop(spot) => {
                if self.move_station_to(station, spot) {
                    self.stop_moving_station();
                    self.select_from_viewport(Some(station));
                }
            }
            LineToolAction::MoveStop(..) => {}
            LineToolAction::Done => self.stop_moving_station(),
        }
    }

    /// Puts `station` on the track nearest `spot`, as near it as it fits,
    /// with the stops at it: one undo step. False (and the reason said)
    /// when it doesn't fit there.
    pub(in crate::app) fn move_station_to(&mut self, station: InstanceId, spot: Vec3) -> bool {
        let stops: Vec<InstanceId> = self
            .stops_at_station(station)
            .into_iter()
            .flat_map(|(_, stops)| stops)
            .collect();
        let long = self
            .world
            .get(station)
            .and_then(StationSettings::of)
            .map_or(0.0, |s| s.length);
        match transit::station_move(&self.world, station, spot.as_dvec3()) {
            Some(StationMove::To { railway, at, .. }) => {
                let at = Value::Vector3(Vector3::new(at.x as f32, at.y as f32, at.z as f32));
                let mut edits = vec![(
                    station,
                    vec![
                        Edit::Property("Position", at.clone()),
                        Edit::Property("Railway", Value::Instance(Some(railway))),
                    ],
                )];
                for stop in stops {
                    edits.push((
                        stop,
                        vec![
                            Edit::Property("Position", at.clone()),
                            Edit::Property("Station", Value::Instance(Some(station))),
                        ],
                    ));
                }
                let name = self.station_name(station);
                self.history.seal();
                self.change_many(
                    Field::Property("Position"),
                    tr_args("Move {name}", &[("name", &name)]),
                    edits,
                );
                self.history.seal();
                self.generate_frame();
                true
            }
            Some(StationMove::Blocked { why, .. }) => {
                self.toasts
                    .refused(super::transit_steps::refusal_words(why, long));
                false
            }
            None => {
                self.toasts
                    .refused(tr("Click on a track: a station stands beside one."));
                false
            }
        }
    }

    /// The card at the top of Properties for a Station selected.
    pub(in crate::app) fn station_card(&mut self, ui: &mut egui::Ui) {
        let Some(station) = self.picked_station() else {
            return;
        };
        let name = self.station_name(station);
        let lines = self.stop_lines(station);
        let on_its_track: Vec<(InstanceId, String)> = self
            .lines_on_its_track(station)
            .into_iter()
            .filter_map(|line| Some((line, LineSettings::of(&self.world, line)?.name)))
            .collect();
        let moving = self.transit.moving_station == Some(station);
        let playing = self.playing();
        let palette = theme::palette(ui.ctx());
        let mut open_line = None;
        let mut wait = None;
        let mut rename = None;
        let mut start_move = false;
        let mut cancel_move = false;
        let mut add_to = None;
        egui::Frame::new()
            .fill(palette.elevated)
            .stroke(egui::Stroke::new(1.0, palette.border))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_enabled_ui(!playing, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Station")).strong());
                        let id = ui.make_persistent_id(("station card name", station));
                        let mut text = ui
                            .data(|d| d.get_temp::<String>(id))
                            .unwrap_or_else(|| name.clone());
                        let response = ui
                            .add(
                                egui::TextEdit::singleline(&mut text)
                                    .desired_width(ui.available_width()),
                            )
                            .tip(tr("Its name, on its signs and in the lines' announcements."));
                        if response.has_focus() {
                            ui.data_mut(|d| d.insert_temp(id, text.clone()));
                        } else {
                            ui.data_mut(|d| d.remove::<String>(id));
                        }
                        if response.lost_focus() && text.trim() != name && !text.trim().is_empty()
                        {
                            rename = Some(text.trim().to_owned());
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(tr("Lines that stop here")).small().strong());
                    if lines.is_empty() && on_its_track.is_empty() {
                        ui.weak(tr(
                            "No line stops here yet. Pick a line, then click this station in its Add stations step.",
                        ));
                    } else if lines.is_empty() {
                        ui.weak(tr("No line stops here yet."));
                    }
                    // A line on this track that doesn't stop here: one
                    // click adds it, in its place along the track.
                    for (line, line_name) in &on_its_track {
                        if ui
                            .button(theme::with_icon(
                                icons::PLUS,
                                &tr_args("Add to {line}", &[("line", line_name)]),
                            ))
                            .tip(tr_args(
                                "{line}'s trains stop here too, in order along the track.",
                                &[("line", line_name)],
                            ))
                            .clicked()
                        {
                            add_to = Some(*line);
                        }
                    }
                    for (line, settings) in &lines {
                        ui.horizontal(|ui| {
                            super::transit_lines::badge(ui, settings.color, &settings.badge, 18.0);
                            if ui
                                .link(&settings.name)
                                .tip(tr("The line's own card: its stations, how often it runs, and more."))
                                .clicked()
                            {
                                open_line = Some(*line);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label(tr_args(
                                "Trains wait {seconds} s at every station of {line}",
                                &[
                                    ("seconds", &format!("{:.0}", settings.stop_secs)),
                                    ("line", &settings.name),
                                ],
                            ))
                            .tip(tr("How long the line's trains stand with their doors open at each station it calls at. It's the line's: every station of it has the same."));
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            if ui
                                .add_enabled(settings.stop_secs > 0.0, egui::Button::new("−"))
                                .tip(tr_args("{seconds} s shorter", &[("seconds", &WAIT_STEP)]))
                                .clicked()
                            {
                                wait = Some((*line, (settings.stop_secs - WAIT_STEP).max(0.0)));
                            }
                            if ui
                                .add_enabled(
                                    settings.stop_secs < LONGEST_WAIT,
                                    egui::Button::new("+"),
                                )
                                .tip(tr_args("{seconds} s longer", &[("seconds", &WAIT_STEP)]))
                                .clicked()
                            {
                                wait = Some((
                                    *line,
                                    (settings.stop_secs + WAIT_STEP).min(LONGEST_WAIT),
                                ));
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if moving {
                        ui.label(tr_args(
                            "Click on a track where {name} goes. Esc keeps it where it is.",
                            &[("name", &name)],
                        ));
                        if ui.button(tr("Cancel")).clicked() {
                            cancel_move = true;
                        }
                    } else if ui
                        .add(egui::Button::new(theme::with_icon(
                            icons::ARROWS_OUT_CARDINAL,
                            tr("Move"),
                        )))
                        .tip(tr("Click a track where it goes. Its platforms go with it, and the lines that stop here still do."))
                        .clicked()
                    {
                        start_move = true;
                    }
                });
            });
        ui.add_space(theme::space::XS);
        if let Some(line) = add_to {
            self.stop_moving_station();
            self.add_station_to_line(station, line);
        } else if let Some(line) = open_line {
            self.stop_moving_station();
            self.select_from_viewport(Some(line));
        } else if let Some((line, seconds)) = wait {
            self.history.seal();
            self.set_line_property(
                line,
                "StopTime",
                Value::Number(seconds),
                tr("Change how long trains wait"),
            );
            self.history.seal();
            self.generate_frame();
        } else if let Some(text) = rename {
            self.history.seal();
            self.set_line_property(
                station,
                "StationName",
                Value::String(text),
                tr("Rename station"),
            );
            self.history.seal();
            self.generate_frame();
        } else if start_move {
            self.start_moving_station(station);
        } else if cancel_move {
            self.stop_moving_station();
        }
        if moving {
            ui.ctx().request_repaint();
        }
    }

    /// The rail lines that stop at another station on `station`'s track
    /// but not at it: its card offers to add it to each.
    pub(in crate::app) fn lines_on_its_track(&self, station: InstanceId) -> Vec<InstanceId> {
        let Some(on) = station_on(&self.world, station) else {
            return Vec::new();
        };
        let stopping: Vec<InstanceId> = self
            .stops_at_station(station)
            .into_iter()
            .map(|(line, _)| line)
            .collect();
        self.world
            .all_of(ClassName::TransitLine)
            .filter(|line| !stopping.contains(line))
            .filter(|&line| LineSettings::of(&self.world, line).is_some_and(|s| s.mode.on_rails()))
            .filter(|&line| {
                transit::stops_of(&self.world, line)
                    .into_iter()
                    .any(|stop| self.stop_along(stop, on.railway).is_some())
            })
            .collect()
    }

    /// How far along `railway` the station of `stop` stands (units), if
    /// its Station is on that railway.
    fn stop_along(&self, stop: InstanceId, railway: InstanceId) -> Option<f64> {
        let Some(Value::Instance(Some(at))) = self.world.get(stop)?.property("Station") else {
            return None;
        };
        station_on(&self.world, *at)
            .filter(|s| s.railway == railway)
            .map(|s| s.middle())
    }

    /// `station` added to `line` as one undo step ("Add stop"): where it
    /// makes the line's way along the track shortest (between the two it
    /// lies between, or past an end), or last when the line runs on other
    /// tracks too.
    pub(in crate::app) fn add_station_to_line(
        &mut self,
        station: InstanceId,
        line: InstanceId,
    ) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        let on = station_on(&self.world, station)?;
        let stops = transit::stops_of(&self.world, line);
        let alongs: Option<Vec<f64>> = stops
            .iter()
            .map(|&stop| self.stop_along(stop, on.railway))
            .collect();
        let k = alongs.map_or(stops.len(), |alongs| best_place(&alongs, on.middle()));
        let children = self.world.get(line)?.children().to_vec();
        let index = stops
            .get(k)
            .and_then(|stop| children.iter().position(|c| c == stop))
            .unwrap_or(children.len());
        let at = self
            .world
            .get(station)?
            .property("Position")
            .and_then(Value::as_vector3)?;
        let id = self.world.create(ClassName::TransitStop).ok()?;
        let name = crate::tree::unique_name(&self.world, line, &format!("Stop{}", stops.len() + 1));
        self.world.set_name(id, &name).ok()?;
        self.world
            .set_property(
                id,
                "Position",
                Value::Vector3(Vector3::new(at.x, at.y, at.z)),
            )
            .ok()?;
        self.world
            .set_property(id, "Station", Value::Instance(Some(station)))
            .ok()?;
        let place = crate::history::Place {
            parent: line,
            index,
        };
        if !self.put_all(vec![(id, Some(place))], tr("Add stop").to_owned()) {
            return None;
        }
        self.generate_frame();
        Some(id)
    }

    /// Each rail line that stops at `station`, with its settings.
    pub(in crate::app) fn stop_lines(
        &self,
        station: InstanceId,
    ) -> Vec<(InstanceId, LineSettings)> {
        self.stops_at_station(station)
            .into_iter()
            .filter_map(|(line, _)| Some((line, LineSettings::of(&self.world, line)?)))
            .collect()
    }

    /// A station being moved stops being moved once it isn't picked (or
    /// is gone), or the game runs.
    pub(in crate::app) fn follow_station_move(&mut self) {
        let Some(station) = self.transit.moving_station else {
            return;
        };
        if self.playing() || self.picked_station() != Some(station) {
            self.stop_moving_station();
            return;
        }
        self.station_move_view(station);
    }
}

/// Where a stop `along` goes among stops at `alongs` (in the line's
/// order) so the line's way along the track grows least: between the two
/// it lies between, or before the first or after the last.
pub(in crate::app) fn best_place(alongs: &[f64], along: f64) -> usize {
    let n = alongs.len();
    let grows = |k: usize| match k {
        _ if n == 0 => 0.0,
        0 => (alongs[0] - along).abs(),
        k if k == n => (alongs[n - 1] - along).abs(),
        k => {
            let (a, b) = (alongs[k - 1], alongs[k]);
            (a - along).abs() + (along - b).abs() - (a - b).abs()
        }
    };
    (0..=n)
        .min_by(|&a, &b| grows(a).total_cmp(&grows(b)))
        .unwrap_or(n)
}
