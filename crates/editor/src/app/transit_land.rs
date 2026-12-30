//! Whether a train line's stations fit the track and land it's drawn on
//! (`docs/editor/transit-lines.md`). The first station fits the line's
//! trains to a short track (`planned_station_click`); when the track has
//! no room for the next station, step 2 says to draw more track (and, on
//! land too small for it, offers to make the land bigger); and when the
//! track gets longer under trains the panel fitted shorter, it offers
//! their length back in one click. Until 2026-12-30 step 1 warned about
//! the land before any track was drawn, and the first station then fitted
//! shorter trains anyway: two answers to one question.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_procedural::rail::station::{
    STATION_LENGTH, longer_platforms, platform_for, room_for_one_more,
};
use axcenity_procedural::transit::{self, LineSettings};
use axcenity_render::glam::DVec3;
use axcenity_terrain::tiles::{self, Side};
use eframe::egui;

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::terrain_studio::TileFill;
use crate::viewport::road::Blocked;
use crate::widgets::Tip;

/// The attribute on a line holding the train length the panel last fitted
/// or offered: a Cars other than it was picked by hand.
pub(in crate::app) const FITTED_CARS: &str = "FittedCars";
/// Metres of track that `stations` stations of `cars`-car platforms
/// take, end to end: their platforms, the gaps between them and the
/// clear track past each end.
pub(in crate::app) fn stations_need(stations: usize, cars: usize) -> f64 {
    use axcenity_procedural::rail::station::{END_CLEAR, STATION_GAP};
    let n = stations as f64;
    n * platform_for(cars) * METRES + (n - 1.0).max(0.0) * STATION_GAP + 2.0 * END_CLEAR
}

/// Room kept from the land's edges at each end of the track, metres.
const EDGE_ROOM: f64 = 10.0;
/// Metres in a unit.
const METRES: f64 = 0.35;

/// The ground a line is drawn on: a Terrain (with every tile it meets)
/// or a flat anchored Part, such as a baseplate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Land {
    pub id: InstanceId,
    pub terrain: bool,
    /// Metres along X and along Z.
    pub size: [f64; 2],
}

impl Land {
    /// The longest straight track it takes, along its longer side, its
    /// ends kept [`EDGE_ROOM`] from its edges, metres.
    pub(in crate::app) fn room(&self) -> f64 {
        (self.size[0].max(self.size[1]) - 2.0 * EDGE_ROOM).max(0.0)
    }
}

/// A box's corners on X and Z (units): its middle and size.
fn span(world: &World, id: InstanceId) -> Option<[f32; 4]> {
    let instance = world.get(id)?;
    let at = instance.property("Position").and_then(Value::as_vector3)?;
    let size = instance.property("Size").and_then(Value::as_vector3)?;
    Some([
        at.x - size.x / 2.0,
        at.z - size.z / 2.0,
        at.x + size.x / 2.0,
        at.z + size.z / 2.0,
    ])
}

/// The biggest land in the world: its Terrains (each with the tiles it
/// meets) and its flat anchored Parts at least 14 m across, whichever
/// has the longest side.
pub(in crate::app) fn biggest_land(world: &World) -> Option<Land> {
    let workspace = world.workspace();
    let mut lands = Vec::new();
    for id in world.all_below(workspace, |class| class == ClassName::Terrain) {
        let boxes: Vec<[f32; 4]> = tiles::connected(world, id)
            .into_iter()
            .filter_map(|tile| span(world, tile))
            .collect();
        if let Some(first) = boxes.first() {
            let all = boxes.iter().fold(*first, |a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            });
            lands.push(Land {
                id,
                terrain: true,
                size: [
                    f64::from(all[2] - all[0]) * METRES,
                    f64::from(all[3] - all[1]) * METRES,
                ],
            });
        }
    }
    for id in world.all_below(workspace, |class| class == ClassName::Part) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let anchored = matches!(instance.property("Anchored"), Some(Value::Bool(true)));
        let Some(size) = instance.property("Size").and_then(Value::as_vector3) else {
            continue;
        };
        let flat = size.y * 4.0 < size.x.min(size.z);
        if anchored && flat && f64::from(size.x.min(size.z)) * METRES >= 14.0 {
            lands.push(Land {
                id,
                terrain: false,
                size: [f64::from(size.x) * METRES, f64::from(size.z) * METRES],
            });
        }
    }
    lands
        .into_iter()
        .max_by(|a, b| a.room().total_cmp(&b.room()))
}

impl EditorApp {
    /// The panel's line's settings, if it's making one.
    fn edited_line_settings(&self) -> Option<LineSettings> {
        self.edited_line()
            .and_then(|line| LineSettings::of(&self.world, line))
    }

    /// How long the line's stations' platforms are, units: as long as its
    /// trains (`rail::station::platform_for`), 140 m with no line.
    pub(in crate::app) fn line_platform(&self) -> f64 {
        self.edited_line_settings()
            .map_or(STATION_LENGTH, |settings| platform_for(settings.cars))
    }

    /// The line's speed (km/h), which its new track is laid for.
    pub(in crate::app) fn edited_line_speed(&self) -> Option<f64> {
        self.edited_line_settings()
            .map(|settings| settings.speed_kmh)
    }

    /// The panel's line takes `cars`-car trains (at `speed` km/h, if
    /// given), its own stations' platforms fitted to them: one undo step.
    #[cfg(test)]
    pub(in crate::app) fn use_trains(&mut self, cars: usize, speed: Option<f64>) {
        let Some(edits) = self.trains_edits(cars, speed) else {
            return;
        };
        self.history.seal();
        self.change_many(
            Field::Property("Cars"),
            tr_args("Use {cars}-car trains", &[("cars", &cars)]),
            edits,
        );
        self.history.seal();
        if let Some(speed) = speed {
            self.road_options.line_speed = speed;
        }
        self.generate_frame();
    }

    /// The Stations the panel's line `line` calls at.
    pub(in crate::app) fn line_stations(&self, line: InstanceId) -> Vec<InstanceId> {
        self.world
            .get(line)
            .map(|l| l.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|stop| match self.world.get(stop)?.property("Station") {
                Some(Value::Instance(Some(id))) => Some(*id),
                _ => None,
            })
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|s| s.class() == ClassName::Station)
            })
            .collect()
    }

    /// What `cars`-car trains (at `speed` km/h, if given) change: the
    /// panel's line, marked as fitted by the panel ([`FITTED_CARS`]), and
    /// its own stations' platforms (not one another line's longer trains
    /// call at).
    pub(in crate::app) fn trains_edits(
        &self,
        cars: usize,
        speed: Option<f64>,
    ) -> Option<Vec<(InstanceId, Vec<Edit>)>> {
        self.trains_edits_for(self.edited_line()?, cars, speed)
    }

    /// [`Self::trains_edits`] for the line `line`.
    pub(in crate::app) fn trains_edits_for(
        &self,
        line: InstanceId,
        cars: usize,
        speed: Option<f64>,
    ) -> Option<Vec<(InstanceId, Vec<Edit>)>> {
        let long = platform_for(cars);
        let mut line_edits = vec![
            Edit::Property("Cars", Value::Number(cars as f64)),
            Edit::Attribute(FITTED_CARS.to_owned(), Some(Value::Number(cars as f64))),
        ];
        if let Some(speed) = speed {
            line_edits.push(Edit::Property("Speed", Value::Number(speed)));
        }
        let mut edits = vec![(line, line_edits)];
        // A Station another line's longer trains call at keeps its length.
        let shared_with_longer = |station: InstanceId| {
            super::transit_lines::lines(&self.world)
                .into_iter()
                .filter(|&other| other != line)
                .filter(|&other| {
                    LineSettings::of(&self.world, other).is_some_and(|s| s.cars > cars)
                })
                .any(|other| {
                    axcenity_procedural::transit::stops_of(&self.world, other)
                        .into_iter()
                        .any(|stop| {
                            matches!(
                                self.world.get(stop).and_then(|i| i.property("Station")),
                                Some(Value::Instance(Some(id))) if *id == station
                            )
                        })
                })
        };
        for station in self.line_stations(line) {
            if !edits.iter().any(|(id, _)| *id == station) && !shared_with_longer(station) {
                edits.push((
                    station,
                    vec![Edit::Property("PlatformLength", Value::Number(long))],
                ));
            }
        }
        Some(edits)
    }

    /// Whether the line `line`'s train length was picked by hand (in its
    /// Properties), so the panel never changes it unasked: a Cars other
    /// than the one the panel last fitted or offered, or, never fitted,
    /// than a new line's.
    pub(in crate::app) fn cars_by_hand(&self, line: InstanceId) -> bool {
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return true;
        };
        let fitted = self
            .world
            .get(line)
            .and_then(|l| l.attribute(FITTED_CARS))
            .and_then(Value::as_number);
        match fitted {
            Some(cars) => cars.round() as usize != settings.cars,
            None => settings.cars != super::transit_lines::new_line_cars(settings.mode),
        }
    }

    /// What a click at `spot` does on the panel's rail line, and the
    /// number of cars it takes first, if fewer: the line's first station on
    /// a track too short for two of them (the longest trains that leave
    /// room for two, so nothing longer is offered after; unless their
    /// length was picked by hand), a track too short for its trains, or a
    /// station refused for being too near another that fits with shorter
    /// trains and the line's own stations shortened to match.
    pub(in crate::app) fn planned_station_click(
        &self,
        spot: DVec3,
    ) -> Option<(transit::StationClick, Option<usize>)> {
        use axcenity_procedural::rail::station::TooClose;
        let line = self.edited_line()?;
        let settings = LineSettings::of(&self.world, line)?;
        let click = transit::station_click(&self.world, spot, platform_for(settings.cars))?;
        let own = self.line_stations(line);
        if own.is_empty()
            && !self.cars_by_hand(line)
            && !matches!(click, transit::StationClick::At(_))
            && let Some((_, metres)) = transit::railway_metres_at(&self.world, spot)
            && stations_need(2, settings.cars) > metres
            && let Some(cars) = (1..settings.cars)
                .rev()
                .find(|&c| stations_need(2, c) <= metres)
        {
            let fitted = transit::station_click(&self.world, spot, platform_for(cars))?;
            return Some((fitted, Some(cars)));
        }
        let fewer = match &click {
            transit::StationClick::Blocked {
                why: TooClose::TooShort { cars, .. },
                ..
            } if *cars > 0 => Some(*cars),
            // Too near another station on a track with no room for one
            // more at this length anywhere: shorter trains make room. On a
            // longer track the click is only refused (there's room
            // elsewhere), and the line keeps its trains.
            transit::StationClick::Blocked {
                why: TooClose::NearStation { .. },
                ..
            } if transit::railway_metres_at(&self.world, spot).is_some_and(|(_, metres)| {
                stations_need(own.len() + 1, settings.cars) > metres
            }) =>
            {
                transit::fewer_cars_fit(&self.world, spot, settings.cars, &own)
            }
            _ => None,
        };
        Some((click, fewer))
    }

    /// Whether no track has room for one more of the line's stations, at
    /// its trains' length or, when the panel may shorten them, at one car:
    /// a click anywhere would be refused, so the panel says to draw more
    /// track instead of "click the track again".
    pub(in crate::app) fn no_room_for_next_station(&self) -> bool {
        let Some(line) = self.edited_line() else {
            return false;
        };
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return false;
        };
        let cars = if self.cars_by_hand(line) {
            settings.cars
        } else {
            1
        };
        let railways = transit::railways(&self.world);
        !railways.is_empty()
            && railways
                .iter()
                .all(|(id, ..)| !room_for_one_more(&self.world, *id, platform_for(cars)))
    }

    /// The most cars, up to a new line's, the panel's line `line` may take
    /// again now that its track is longer, and where its stations go for
    /// them (each where it stands, or slid along just enough): only when
    /// the panel fitted its trains shorter, never a length picked by hand.
    pub(in crate::app) fn longer_trains_fit(
        &self,
        line: InstanceId,
    ) -> Option<(usize, Vec<(InstanceId, DVec3)>)> {
        let settings = LineSettings::of(&self.world, line)?;
        let fitted = self.world.get(line)?.attribute(FITTED_CARS).is_some();
        let most = super::transit_lines::new_line_cars(settings.mode);
        if !fitted || self.cars_by_hand(line) || settings.cars >= most {
            return None;
        }
        let stations = self.line_stations(line);
        if stations.is_empty() {
            return None;
        }
        // With one station so far, only a length that still leaves room for
        // a second (as the first station's fit asks):
        // else the offer would leave no room for station 2.
        let room_for_two = |cars: usize, at: &[(InstanceId, DVec3)]| {
            stations.len() >= 2
                || at.iter().all(|&(_, p)| {
                    transit::railway_metres_at(&self.world, p)
                        .is_some_and(|(_, metres)| metres >= stations_need(2, cars))
                })
        };
        ((settings.cars + 1)..=most).rev().find_map(|cars| {
            longer_platforms(&self.world, &stations, platform_for(cars))
                .filter(|at| room_for_two(cars, at))
                .map(|at| (cars, at))
        })
    }

    /// The line `line` takes `cars`-car trains with its stations where
    /// [`Self::longer_trains_fit`] puts them, and the stops at each with
    /// it: one undo step.
    pub(in crate::app) fn use_longer_trains(
        &mut self,
        line: InstanceId,
        cars: usize,
        at: &[(InstanceId, DVec3)],
    ) {
        let Some(mut edits) = self.trains_edits_for(line, cars, None) else {
            return;
        };
        let stops = transit::stops_of(&self.world, line);
        for &(station, p) in at {
            let place = Value::Vector3(Vector3::new(p.x as f32, p.y as f32, p.z as f32));
            let moved =
                self.world.get(station).and_then(|s| s.property("Position")) != Some(&place);
            if !moved {
                continue;
            }
            match edits.iter_mut().find(|(id, _)| *id == station) {
                Some((_, list)) => list.push(Edit::Property("Position", place.clone())),
                None => edits.push((station, vec![Edit::Property("Position", place.clone())])),
            }
            for &stop in &stops {
                let here = matches!(
                    self.world.get(stop).and_then(|i| i.property("Station")),
                    Some(Value::Instance(Some(id))) if *id == station
                );
                if here {
                    edits.push((stop, vec![Edit::Property("Position", place.clone())]));
                }
            }
        }
        self.history.seal();
        self.change_many(
            Field::Property("Cars"),
            tr_args("Use {cars}-car trains", &[("cars", &cars)]),
            edits,
        );
        self.history.seal();
        self.generate_frame();
    }

    /// In step 2, in place of "click the track again" when the track has no
    /// room for station `next`: why, with Draw more track and, on land too
    /// small for that much track, Make the land bigger.
    pub(in crate::app) fn room_note(&mut self, ui: &mut egui::Ui, playing: bool, next: usize) {
        ui.label(
            egui::RichText::new(tr_args(
                "{n}  The track has no room for station {n}. Draw more track for it.",
                &[("n", &next)],
            ))
            .weak(),
        );
        let cars = self
            .edited_line_settings()
            .map_or(1, |settings| settings.cars);
        let need = stations_need(next, cars);
        let land = biggest_land(&self.world).filter(|land| land.room() < need);
        let mut more = false;
        let mut bigger = false;
        ui.add_enabled_ui(!playing, |ui| {
            ui.horizontal_wrapped(|ui| {
                more = ui
                    .button(theme::with_icon(icons::PATH, tr("Draw more track")))
                    .tip(tr("Draws on from the end of the track. Stations need 30 m between them and 10 m from the track's ends."))
                    .clicked();
                if let Some(land) = land
                    && (!land.terrain || self.project.is_some())
                {
                    bigger = ui
                        .button(tr("Make the land bigger"))
                        .tip(tr("There isn't room on this land for that much track."))
                        .clicked();
                }
            });
        });
        if more {
            self.start_drawing_track();
        }
        if bigger && let Some(land) = land {
            self.make_land_bigger(land, need);
        }
    }

    /// In step 1, before a rail line has stations, on land too short for
    /// two stations of its trains (the metro walk, 2026-12-30: the part
    /// sample's 178 m never fits a 6-car metro, and nothing said so until
    /// the track ran out): how long its trains can be here, the one answer
    /// the first station then takes, and Make the land bigger for more.
    pub(in crate::app) fn land_note(&mut self, ui: &mut egui::Ui, playing: bool) {
        let Some(line) = self.edited_line() else {
            return;
        };
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return;
        };
        if !settings.mode.on_rails()
            || self.cars_by_hand(line)
            || !self.line_stations(line).is_empty()
        {
            return;
        }
        let Some(land) = biggest_land(&self.world) else {
            return;
        };
        let room = land.room();
        let full = super::transit_lines::new_line_cars(settings.mode);
        let need = stations_need(2, full);
        if room >= need {
            return;
        }
        let fits = (1..full).rev().find(|&c| stations_need(2, c) <= room);
        let words = match fits {
            Some(cars) => tr_args(
                "This land takes about {room} m of straight track: room for two stations of {cars}-car trains at most (a full train is {full} cars).",
                &[
                    ("room", &(room.floor() as i64)),
                    ("cars", &cars),
                    ("full", &full),
                ],
            ),
            None => tr_args(
                "This land takes about {room} m of straight track: too short for two stations.",
                &[("room", &(room.floor() as i64))],
            ),
        };
        ui.label(egui::RichText::new(words).small().weak());
        let mut bigger = false;
        if !land.terrain || self.project.is_some() {
            ui.add_enabled_ui(!playing, |ui| {
                bigger = ui
                    .small_button(tr("Make the land bigger"))
                    .tip(tr_args(
                        "Room for {need} m of straight track, for two stations of {full}-car trains.",
                        &[("need", &(need.ceil() as i64)), ("full", &full)],
                    ))
                    .clicked();
            });
        }
        if bigger {
            self.make_land_bigger(land, need);
        }
    }

    /// In step 2, when the track got longer under trains the panel fitted
    /// shorter: one click gives them their length back.
    pub(in crate::app) fn longer_trains_note(&mut self, ui: &mut egui::Ui, playing: bool) {
        let Some(line) = self.edited_line() else {
            return;
        };
        let Some((cars, at)) = self.longer_trains_fit(line) else {
            return;
        };
        ui.label(
            egui::RichText::new(tr_args(
                "This line's stations have room for {cars}-car trains.",
                &[("cars", &cars)],
            ))
            .weak(),
        );
        let clicked = ui
            .add_enabled(
                !playing,
                egui::Button::new(tr_args("Use {cars}-car trains", &[("cars", &cars)])),
            )
            .tip(tr(
                "Its stations' platforms get longer to match. A station slides along the track only as far as it needs to.",
            ))
            .clicked();
        if clicked {
            self.use_longer_trains(line, cars, &at);
        }
    }

    /// Makes `land` long enough for `need` metres of straight track: a
    /// Part grown along its longer side (its middle kept), or a flat
    /// tile added beside a Terrain on a free side. One undo step; the
    /// ground already there isn't changed.
    pub(in crate::app) fn make_land_bigger(&mut self, land: Land, need: f64) {
        if land.terrain {
            let free = tiles::free_sides(&self.world, land.id);
            let along_x = land.size[0] >= land.size[1];
            let order = if along_x {
                [Side::PosX, Side::NegX, Side::PosZ, Side::NegZ]
            } else {
                [Side::PosZ, Side::NegZ, Side::PosX, Side::NegX]
            };
            let Some(side) = order.into_iter().find(|s| free.contains(s)) else {
                return;
            };
            // The tile that side is free on: the furthest along it.
            let from = tiles::connected(&self.world, land.id)
                .into_iter()
                .filter(|&tile| tiles::free_sides(&self.world, tile).contains(&side))
                .max_by(|&a, &b| {
                    let along = |id: InstanceId| {
                        let at = self
                            .world
                            .get(id)
                            .and_then(|i| i.property("Position").and_then(Value::as_vector3))
                            .unwrap_or_default();
                        let (dx, dz) = side.step();
                        at.x * dx + at.z * dz
                    };
                    along(a).total_cmp(&along(b))
                })
                .unwrap_or(land.id);
            self.history.seal();
            self.add_terrain_tile(from, side, TileFill::Flat);
            self.history.seal();
            return;
        }
        let Some(size) = self
            .world
            .get(land.id)
            .and_then(|i| i.property("Size").and_then(Value::as_vector3))
        else {
            return;
        };
        let long = ((need + 2.0 * EDGE_ROOM + 10.0) / METRES) as f32;
        let grown = if size.x >= size.z {
            Vector3::new(size.x.max(long), size.y, size.z)
        } else {
            Vector3::new(size.x, size.y, size.z.max(long))
        };
        self.history.seal();
        self.change(
            land.id,
            Field::Property("Size"),
            tr("Make the land bigger").to_owned(),
            vec![Edit::Property("Size", Value::Vector3(grown))],
        );
        self.history.seal();
        self.generate_frame();
    }

    /// While drawing the track: when the next curve is too tight for the
    /// line's speed, a button to slow the line (and the track being laid)
    /// to the speed that curve suits (`rail::fastest_for`).
    pub(in crate::app) fn curve_note(&mut self, ui: &mut egui::Ui, playing: bool) {
        // Kept while the pointer goes to the panel to press the button
        // (the tool's reason goes with its hover), until a leg fits.
        let id = egui::Id::new("transit tight curve");
        let tool = &self.viewport.road_tool;
        match tool.blocked {
            Some(Blocked::TightForSpeed { radius, .. }) => {
                ui.data_mut(|d| d.insert_temp(id, radius));
            }
            None if tool.hover.is_some() => ui.data_mut(|d| d.remove::<f32>(id)),
            _ => {}
        }
        let Some(radius) = ui.data(|d| d.get_temp::<f32>(id)) else {
            return;
        };
        let speed = axcenity_procedural::rail::fastest_for(f64::from(radius) * METRES);
        if speed <= 0.0 {
            return;
        }
        let clicked = ui
            .add_enabled(
                !playing,
                egui::Button::new(tr_args(
                    "Slow the line to {speed} km/h",
                    &[("speed", &speed)],
                )),
            )
            .tip(tr(
                "A slower line's track can bend tighter. Its trains run at that speed too.",
            ))
            .clicked();
        if clicked {
            ui.data_mut(|d| d.remove::<f32>(id));
            self.slow_line_to(speed);
        }
    }

    /// The panel's line and the track being laid for it go `speed` km/h:
    /// one undo step for the line.
    pub(in crate::app) fn slow_line_to(&mut self, speed: f64) {
        if let Some(line) = self.edited_line() {
            self.history.seal();
            self.change(
                line,
                Field::Property("Speed"),
                tr("Slow the line").to_owned(),
                vec![Edit::Property("Speed", Value::Number(speed))],
            );
            self.history.seal();
        }
        self.road_options.line_speed = speed;
    }
}
