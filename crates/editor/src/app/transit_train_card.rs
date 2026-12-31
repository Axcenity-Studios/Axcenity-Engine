//! A line's train selected ("Train 1", a Model its TransitLine makes, or
//! a car of it), or a bus line's bus ("Bus 1"): a card at the top of Properties says what it is, in the
//! line's terms, over the Model's own groups. It showed only Streaming,
//! Pivot, Attributes and Tags before (2026-12-30 walk), with nothing to
//! say it was a train, which line made it, or how to make it longer.
//!
//! What a train is comes from its line: every train of a line has the
//! line's cars and top speed, so the card changes the line (and says so),
//! fitting the line's platforms to a longer train as the Transit panel's
//! own offers do (`transit_land.rs` `trains_edits_for`).

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::transit::{self, LineSettings, Mode};
use axcenity_render::glam::{DVec3, Vec3};
use eframe::egui;

use super::*;
use crate::widgets::Tip;

/// What a line's vehicles are called: a bus line's "Bus 1", "Bus 2", …,
/// any other line's "Train 1", ….
pub(in crate::app) fn vehicle_prefix(mode: Mode) -> &'static str {
    if mode == Mode::Bus { "Bus " } else { "Train " }
}

/// Where a line's train is now in its round, for its card.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) enum TrainNow {
    /// Standing at a stop, its doors open.
    At(String),
    /// On its way to the next stop.
    Next(String),
}

/// Which stop of a line's timetable `table` its train is at, or goes to
/// next, `phase` seconds into its round: (leg, stop of the leg, standing).
pub(in crate::app) fn next_stop(
    table: &transit::timetable::LineTimetable,
    phase: f64,
) -> Option<(usize, usize, bool)> {
    let times: Vec<(usize, usize, f64, f64)> = table.stop_times().collect();
    if let Some(&(leg, stop, ..)) = times
        .iter()
        .find(|&&(_, _, arrive, leave)| arrive <= phase && phase < leave)
    {
        return Some((leg, stop, true));
    }
    times
        .iter()
        .find(|&&(_, _, arrive, _)| arrive > phase)
        .or(times.first())
        .map(|&(leg, stop, ..)| (leg, stop, false))
}

impl EditorApp {
    /// The line, its train's Model and which train it is (from 0), when
    /// `id` is a train line's train or a part of one.
    pub(in crate::app) fn line_train_of(
        &self,
        id: InstanceId,
    ) -> Option<(InstanceId, InstanceId, usize)> {
        let mut at = Some(id);
        while let Some(current) = at {
            let instance = self.world.get(current)?;
            let parent = instance.parent();
            if instance.class() == ClassName::Model
                && let Some(line) = parent.filter(|&p| {
                    self.world
                        .get(p)
                        .is_some_and(|l| l.class() == ClassName::TransitLine)
                })
            {
                let settings = LineSettings::of(&self.world, line)?;
                let k = instance
                    .name()
                    .strip_prefix(vehicle_prefix(settings.mode))
                    .and_then(|n| n.trim().parse::<usize>().ok())?
                    .checked_sub(1)?;
                return Some((line, current, k));
            }
            at = parent;
        }
        None
    }

    /// Where train `k` of `line` is now: at a stop or going to the next.
    pub(in crate::app) fn train_now(
        &self,
        line: InstanceId,
        k: usize,
        now: f64,
    ) -> Option<TrainNow> {
        let settings = LineSettings::of(&self.world, line)?;
        let found = transit::line_route(&self.world, line);
        let route = found.route.as_ref()?;
        let table = transit::timetable::LineTimetable::new(route, &settings)?;
        let (leg, stop, standing) = next_stop(&table, table.phase(k, now))?;
        let index = route.legs.get(leg)?.stops.get(stop)?.stop;
        let name = found.stops.get(index)?.name.clone();
        Some(if standing {
            TrainNow::At(name)
        } else {
            TrainNow::Next(name)
        })
    }

    /// How many trains `line` runs now, and how long once round, seconds.
    fn line_trains(&self, line: InstanceId) -> Option<(usize, f64)> {
        let settings = LineSettings::of(&self.world, line)?;
        let found = transit::line_route(&self.world, line);
        let route = found.route.as_ref()?;
        let seconds = transit::round_trip_seconds(route, settings.speed_kmh, settings.stop_secs);
        let trains = if route.single_track {
            1
        } else {
            transit::vehicles_needed(seconds, settings.every)
        };
        Some((trains, seconds))
    }

    /// Takes one train off `line`: it comes less often, so one fewer runs
    /// it (the trains are the line's, made from its timetable, so this is
    /// how one goes). One undo step. False when it runs only one.
    pub(in crate::app) fn remove_line_train(&mut self, line: InstanceId) -> bool {
        let Some((trains, seconds)) = self.line_trains(line) else {
            return false;
        };
        if trains < 2 {
            return false;
        }
        // Minutes between trains so that one fewer is needed, rounded up
        // to a tenth of a minute.
        let every = ((seconds / (trains - 1) as f64 / 60.0) * 10.0).ceil() / 10.0;
        let every = every.clamp(1.0, 60.0);
        let bus = LineSettings::of(&self.world, line).is_some_and(|s| s.mode == Mode::Bus);
        self.history.seal();
        self.set_line_property(
            line,
            "Every",
            Value::Number(every),
            if bus {
                tr("Remove a bus from the line")
            } else {
                tr("Remove a train from the line")
            },
        );
        self.history.seal();
        self.generate_frame();
        let name = LineSettings::of(&self.world, line).map_or_else(String::new, |s| s.name);
        let left = self.line_trains(line).map_or(trains - 1, |(n, _)| n);
        self.toasts.success(if bus {
            if left == 1 {
                tr_args(
                    "{line} now runs one bus, every {every} minutes",
                    &[("line", &name), ("every", &every)],
                )
            } else {
                tr_args(
                    "{line} now runs {trains} buses, one every {every} minutes",
                    &[("line", &name), ("trains", &left), ("every", &every)],
                )
            }
        } else if left == 1 {
            tr_args(
                "{line} now runs one train, every {every} minutes",
                &[("line", &name), ("every", &every)],
            )
        } else {
            tr_args(
                "{line} now runs {trains} trains, one every {every} minutes",
                &[("line", &name), ("trains", &left), ("every", &every)],
            )
        });
        // The train picked has gone, or is another now: the line is
        // what stays.
        self.select_from_viewport(Some(line));
        true
    }

    /// Makes every train of `line` `cars` cars long, its platforms with
    /// them. One undo step.
    pub(in crate::app) fn set_line_cars(&mut self, line: InstanceId, cars: usize) {
        let Some(edits) = self.trains_edits_for(line, cars, None) else {
            return;
        };
        self.history.seal();
        self.change_many(
            crate::history::Field::Property("Cars"),
            tr_args("Use {cars}-car trains", &[("cars", &cars)]),
            edits,
        );
        self.history.seal();
        self.generate_frame();
    }

    /// Ride it: Play, standing on the line's first platform as its train
    /// comes in (the shared clock moved as Play to watch it run moves it),
    /// so stepping aboard is a walk through the doors.
    pub(in crate::app) fn ride_line_train(&mut self, line: InstanceId) {
        self.select_from_viewport(Some(line));
        self.transit.current = Some(line);
        let spot = self.ride_spot();
        self.play();
        self.transit.watching = self.playing();
        self.transit.ride_at = spot.filter(|_| self.playing());
    }

    /// Where a rider stands to board the edited line's train at its first
    /// stop: on the platform beside a door, a little above it to land
    /// (4.5 m across from the track, 4 m behind the train's middle, where
    /// a door of one car or another is), and the way to look: across to
    /// the track. The camera looked one way whatever the platform's, so
    /// a rider often faced the fence with the train behind (2026-12-30).
    pub(in crate::app) fn ride_spot(&mut self) -> Option<(Vec3, Vec3)> {
        let (at, way, platform) = self.first_platform()?;
        let u = |metres: f64| metres / 0.35;
        let spot = at + platform * u(4.5) - way * u(4.0) + DVec3::Y * u(1.5);
        Some((spot.as_vec3(), (-platform).as_vec3()))
    }

    /// Each frame of a Ride it: once the game's character stands, it's
    /// put on the platform (moved whole, as a teleport would).
    pub(in crate::app) fn follow_ride(&mut self) {
        let Some((spot, look)) = self.transit.ride_at else {
            return;
        };
        if !self.playing() {
            self.transit.ride_at = None;
            return;
        }
        let Some(play) = self.play.as_mut() else {
            return;
        };
        let world = play.server_mut().world_mut();
        let players = world.players();
        let Some(player) = world
            .get(players)
            .and_then(|p| p.children().first().copied())
        else {
            return;
        };
        let Some(character) = world
            .get(player)
            .and_then(|p| p.property("Character"))
            .and_then(Value::as_instance)
        else {
            return;
        };
        let parts = axcenity_character::body_parts(world, character);
        let Some(from) = parts.first().and_then(|&p| {
            world
                .get(p)
                .and_then(|i| i.property("Position"))
                .and_then(Value::as_vector3)
        }) else {
            return;
        };
        let offset = Vec3::new(spot.x - from.x, spot.y - from.y, spot.z - from.z);
        for part in parts {
            let Some(at) = world
                .get(part)
                .and_then(|i| i.property("Position"))
                .and_then(Value::as_vector3)
            else {
                continue;
            };
            let _ = world.set_property(
                part,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(
                    at.x + offset.x,
                    at.y + offset.y,
                    at.z + offset.z,
                )),
            );
        }
        // Facing the track, so the train coming in is in sight.
        if let Some(play) = self.play.as_mut() {
            play.look_along(look.x, look.z);
        }
        self.transit.ride_at = None;
    }

    /// The line makes its trains afresh when its cars or speed change
    /// (they're its timetable's), so the train picked is a new Model:
    /// pick that one, so its card stays. A train picked away from, or
    /// let go of, is let be.
    pub(in crate::app) fn keep_train_picked(&mut self) {
        let Some((line, k, model)) = self.transit.train_picked else {
            return;
        };
        let alive = |app: &Self, id: InstanceId| {
            app.world
                .get(id)
                .is_some_and(|_| app.world.is_descendant_of(id, app.world.root()))
        };
        if alive(self, model) {
            if self.selected != Some(model) {
                self.transit.train_picked = None;
            }
            return;
        }
        self.transit.train_picked = None;
        if self
            .selected
            .is_some_and(|id| id != model && alive(self, id))
        {
            return;
        }
        let Some(mode) = LineSettings::of(&self.world, line).map(|s| s.mode) else {
            return;
        };
        let name = format!("{}{}", vehicle_prefix(mode), k + 1);
        let again = self.world.get(line).and_then(|l| {
            l.children().iter().copied().find(|&c| {
                self.world
                    .get(c)
                    .is_some_and(|i| i.class() == ClassName::Model && i.name() == name)
            })
        });
        if let Some(again) = again {
            self.select_from_viewport(Some(again));
            self.transit.train_picked = Some((line, k, again));
        }
    }

    /// The card at the top of Properties for a line's train selected.
    pub(in crate::app) fn train_card(&mut self, ui: &mut egui::Ui) {
        let Some(picked) = self.selected.filter(|_| self.selection.len() == 1) else {
            return;
        };
        let Some((line, model, k)) = self.line_train_of(picked) else {
            return;
        };
        self.transit.train_picked = Some((line, k, model));
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return;
        };
        let playing = self.playing();
        let now = axcenity_procedural::signal_clock();
        let where_now = self.train_now(line, k, now);
        let trains = self.line_trains(line).map(|(n, _)| n);
        let bus = settings.mode == Mode::Bus;
        let palette = theme::palette(ui.ctx());
        let mut open_line = false;
        let mut cars = None;
        let mut ride = false;
        let mut remove = false;
        egui::Frame::new()
            .fill(palette.elevated)
            .stroke(egui::Stroke::new(1.0, palette.border))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    super::transit_lines::badge(ui, settings.color, &settings.badge, 22.0);
                    ui.label(
                        egui::RichText::new({
                            let args: [(&str, &dyn std::fmt::Display); 2] =
                                [("n", &(k + 1)), ("line", &settings.name)];
                            if bus {
                                tr_args("Bus {n} of {line}", &args)
                            } else {
                                tr_args("Train {n} of {line}", &args)
                            }
                        })
                        .strong(),
                    );
                });
                if ui
                    .link(tr("Open the line"))
                    .tip(tr("The line's own card: its stations, how often it runs, and more."))
                    .clicked()
                {
                    open_line = true;
                }
                match &where_now {
                    Some(TrainNow::At(name)) => {
                        ui.label(tr_args("At {stop}, its doors open.", &[("stop", name)]));
                    }
                    Some(TrainNow::Next(name)) => {
                        ui.label(if bus {
                            tr_args("Next stop: {stop}", &[("stop", name)])
                        } else {
                            tr_args("Next station: {stop}", &[("stop", name)])
                        });
                    }
                    None => {
                        ui.weak(if bus {
                            tr("It runs once the line has two stops on its roads.")
                        } else {
                            tr("It runs once the line has two stations on its track.")
                        });
                    }
                }
                ui.add_space(4.0);
                ui.add_enabled_ui(!playing, |ui| {
                    // Cars and speed are the line's: say so above them, so
                    // nobody slows a whole line thinking it's one train.
                    ui.label(
                        egui::RichText::new(if bus {
                            tr_args("All buses on {line}", &[("line", &settings.name)])
                        } else {
                            tr_args("All trains on {line}", &[("line", &settings.name)])
                        })
                        .small()
                        .strong(),
                    );
                    egui::Frame::new()
                        .stroke(egui::Stroke::new(1.0, palette.border))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if !bus {
                    ui.horizontal(|ui| {
                        ui.label(tr("Cars"))
                            .tip(tr("Cars in each of the line's trains. Its platforms grow or shrink with them."));
                        if ui
                            .add_enabled(settings.cars > 1, egui::Button::new("−"))
                            .tip(tr("One car fewer"))
                            .clicked()
                        {
                            cars = Some(settings.cars - 1);
                        }
                        ui.label(egui::RichText::new(settings.cars.to_string()).strong());
                        if ui
                            .add_enabled(settings.cars < 8, egui::Button::new("+"))
                            .tip(tr("One car more"))
                            .clicked()
                        {
                            cars = Some(settings.cars + 1);
                        }
                    });
                    }
                    ui.horizontal(|ui| {
                        ui.label(tr("Top speed"))
                            .tip(if bus {
                                tr("The fastest the line's buses go, where the roads allow.")
                            } else {
                                tr("The fastest the line's trains go, where the railway allows.")
                            });
                        let mut speed = settings.speed_kmh;
                        let response = axcenity_editor_kit::numeric::slider(
                            ui,
                            ("train card", "Speed"),
                            &mut speed,
                            20.0..=160.0,
                            " km/h",
                        );
                        if response.changed() {
                            self.set_line_property(
                                line,
                                "Speed",
                                Value::Number(speed.round()),
                                tr("Change line service"),
                            );
                        }
                        if response.drag_stopped() || response.lost_focus() {
                            self.history.seal();
                        }
                    });
                        });
                    ui.add_space(4.0);
                    crate::responsive::toolbar(ui, |ui| {
                        if ui
                            .add_enabled(
                                where_now.is_some(),
                                crate::widgets::button(
                                    crate::widgets::Role::Primary,
                                    Some(icons::PLAY),
                                    tr("Ride it"),
                                    &palette,
                                ),
                            )
                            .tip(if bus {
                                tr("Play, standing at the first stop as a bus comes in: step aboard when the doors open.")
                            } else {
                                tr("Play, standing on the first platform as a train comes in: step aboard when the doors open.")
                            })
                            .clicked()
                        {
                            ride = true;
                        }
                        let can_remove = trains.is_some_and(|n| n > 1);
                        if ui
                            .add_enabled(
                                can_remove,
                                egui::Button::new(theme::with_icon(
                                    icons::TRASH,
                                    tr("Remove from the line"),
                                )),
                            )
                            .tip(match (can_remove, bus) {
                                (true, false) => tr("The line runs one train fewer, so its trains come a little less often."),
                                (true, true) => tr("The line runs one bus fewer, so its buses come a little less often."),
                                (false, false) => tr("A line runs at least one train. To take it away, delete the line."),
                                (false, true) => tr("A line runs at least one bus. To take it away, delete the line."),
                            })
                            .on_disabled_hover_text(if bus {
                                tr("A line runs at least one bus. To take it away, delete the line.")
                            } else {
                                tr("A line runs at least one train. To take it away, delete the line.")
                            })
                            .clicked()
                        {
                            remove = true;
                        }
                    });
                });
            });
        ui.add_space(theme::space::XS);
        if open_line {
            self.select_from_viewport(Some(line));
        } else if let Some(cars) = cars {
            self.set_line_cars(line, cars);
        } else if ride {
            self.ride_line_train(line);
        } else if remove {
            self.remove_line_train(line);
        }
        if where_now.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}
