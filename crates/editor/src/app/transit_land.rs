//! Whether a train line's two stations fit the land it's drawn on
//! (`docs/editor/transit-lines.md`). Step 1 of the Transit panel says so
//! at the first point when they don't: how big the land is, how much
//! straight track two stations need for the line's trains (by the same
//! rules a station click keeps, `rail::station::two_stations_need`), and
//! buttons to take shorter trains or make the land bigger. A starter
//! scene's 112 m field or 179 m terrain has no room for two six-car
//! stations (330 m), and a newcomer was left with one station and "Too
//! near the end of the track" everywhere else.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_procedural::rail::station::{STATION_LENGTH, platform_for, two_stations_need};
use axcenity_procedural::transit::{self, LineSettings};
use axcenity_render::glam::DVec3;
use axcenity_terrain::tiles::{self, Side};
use eframe::egui;

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::terrain_studio::TileFill;
use crate::viewport::road::Blocked;
use crate::widgets::Tip;

/// Cars in a short train, and its speed (km/h): light rail's, so its
/// track may bend as tight as 73 m (`rail::tightest_radius`).
pub(in crate::app) const SHORT_TRAIN: usize = 2;
pub(in crate::app) const SHORT_SPEED: f64 = 40.0;
/// The attribute on a line holding the train length the panel last fitted
/// or offered: a Cars other than it was picked by hand.
pub(in crate::app) const FITTED_CARS: &str = "FittedCars";
/// Metres between a line's first two stations' platforms, at least, when
/// the panel fits its trains to the track: a ride, not a hop.
const RIDE_GAP: f64 = 60.0;

/// Metres of track that `stations` stations of `cars`-car platforms
/// take, end to end: their platforms, the gaps between them and the
/// clear track past each end.
fn stations_need(stations: usize, cars: usize) -> f64 {
    use axcenity_procedural::rail::station::{END_CLEAR, STATION_GAP};
    let n = stations as f64;
    n * platform_for(cars) * METRES + (n - 1.0).max(0.0) * STATION_GAP + 2.0 * END_CLEAR
}

/// How much straight track (metres) two stations for `cars`-car trains
/// need with a ride between them, and the track kept clear past each end.
pub(in crate::app) fn ride_need(cars: usize) -> f64 {
    use axcenity_procedural::rail::station::END_CLEAR;
    2.0 * platform_for(cars) * METRES + RIDE_GAP + 2.0 * END_CLEAR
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

    /// In step 1, under its instructions: when two of the line's stations
    /// won't fit the biggest land, how big it is, what they need, and
    /// buttons to take shorter trains or make the land bigger.
    /// Whether two of the panel's line's stations won't fit the biggest
    /// land: what [`Self::land_note`] speaks of.
    pub(in crate::app) fn land_too_small(&self) -> bool {
        let (Some(settings), Some(land)) = (self.edited_line_settings(), biggest_land(&self.world))
        else {
            return false;
        };
        land.room() < two_stations_need(platform_for(settings.cars))
    }

    pub(in crate::app) fn land_note(&mut self, ui: &mut egui::Ui, playing: bool) {
        let Some(settings) = self.edited_line_settings() else {
            return;
        };
        let Some(land) = biggest_land(&self.world) else {
            return;
        };
        let need = two_stations_need(platform_for(settings.cars));
        if land.room() >= need {
            return;
        }
        let short = two_stations_need(platform_for(SHORT_TRAIN));
        let mut words = tr_args(
            "This land is {long} m long. Two stations for {cars}-car trains need about {need} m of straight track.",
            &[
                ("long", &land.size[0].max(land.size[1]).round()),
                ("cars", &settings.cars),
                ("need", &need.round()),
            ],
        );
        if settings.cars > SHORT_TRAIN {
            words.push(' ');
            words.push_str(&tr_args(
                "For 2-car trains, about {need} m.",
                &[("need", &short.round())],
            ));
        }
        ui.label(egui::RichText::new(words).weak());
        let mut shorter = false;
        let mut bigger = false;
        ui.add_enabled_ui(!playing, |ui| {
            ui.horizontal_wrapped(|ui| {
                if settings.cars > SHORT_TRAIN {
                    shorter = ui
                        .button(tr("Use 2-car trains"))
                        .tip(tr("Shorter platforms, and a slower line (40 km/h) whose track can bend tighter. Its stations get shorter platforms too."))
                        .clicked();
                }
                let can_grow = !land.terrain || self.project.is_some();
                if can_grow {
                    bigger = ui
                        .button(tr("Make the land bigger"))
                        .tip(if land.terrain {
                            tr("Adds a flat terrain tile beside it, as Tiles in the Terrain panel does. The terrain there now stays as it is.")
                        } else {
                            tr("Makes it long enough for two stations.")
                        })
                        .clicked();
                }
            });
        });
        if shorter {
            self.use_short_trains();
        }
        if bigger {
            self.make_land_bigger(land, need);
        }
    }

    /// The panel's line takes 2-car trains at light rail's speed, its own
    /// stations' platforms shortened to fit them and its new track laid
    /// for that speed: one undo step.
    pub(in crate::app) fn use_short_trains(&mut self) {
        self.use_trains(SHORT_TRAIN, Some(SHORT_SPEED));
    }

    /// The panel's line takes `cars`-car trains (at `speed` km/h, if
    /// given), its own stations' platforms fitted to them: one undo step.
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
    /// a track too short for two of them with a ride between (unless its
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
            && ride_need(settings.cars) > metres
            && let Some(cars) = (1..settings.cars).rev().find(|&c| ride_need(c) <= metres)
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
