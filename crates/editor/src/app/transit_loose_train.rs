//! A Train inserted on its own (Transport ▸ Metro ▸ Metro train, or a
//! Station and Train put on a track one by one) runs back and forth on its
//! track, on no line: the metro walk (2026-12-30) found nothing said so.
//! Its card at the top of Properties says it, and offers to make a line
//! calling at the stations on its track, which then runs the trains.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::rail::station;
use axcenity_procedural::transit::Mode;
use eframe::egui;

use super::EditorApp;
use crate::theme;
use crate::widgets::Tip;

impl EditorApp {
    /// The loose Train `id` is, or is inside: a Train that isn't one of a
    /// line's (those are Models under the TransitLine).
    pub(in crate::app) fn loose_train_of(&self, id: InstanceId) -> Option<InstanceId> {
        let mut at = Some(id);
        while let Some(current) = at {
            let instance = self.world.get(current)?;
            if instance.class() == ClassName::Train {
                return Some(current);
            }
            at = instance.parent();
        }
        None
    }

    /// The Stations on the track the Train `train` runs on, in order
    /// along it (a railway's own old platforms aren't a Station).
    pub(in crate::app) fn loose_train_stations(&self, train: InstanceId) -> Vec<InstanceId> {
        let Some(railway) = station::train_railway(&self.world, train) else {
            return Vec::new();
        };
        station::stations_on(&self.world, railway)
            .into_iter()
            .map(|on| on.id)
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::Station)
            })
            .collect()
    }

    /// The card at the top of Properties for a Train on no line.
    pub(in crate::app) fn loose_train_card(&mut self, ui: &mut egui::Ui) {
        let Some(picked) = self.selected.filter(|_| self.selection.len() == 1) else {
            return;
        };
        let Some(train) = self.loose_train_of(picked) else {
            return;
        };
        let stations = self.loose_train_stations(train).len();
        let playing = self.playing();
        let palette = theme::palette(ui.ctx());
        let mut make = false;
        egui::Frame::new()
            .fill(palette.elevated)
            .stroke(egui::Stroke::new(1.0, palette.border))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr("This train isn't on a line")).strong());
                ui.label(tr(
                    "It runs back and forth on its own track. A line runs its trains to a timetable, calling at each station in turn, with signs and announcements.",
                ));
                let (label, tip) = if stations >= 2 {
                    (
                        tr("Make a line from these stations"),
                        tr_args(
                            "Makes a line calling at the {count} stations on this track, in order. The line runs its own trains, so this one is taken out. One undo step.",
                            &[("count", &stations)],
                        ),
                    )
                } else {
                    (
                        tr("Make a line on this track"),
                        tr("Makes a line on this track: then click the track where each station goes. The line runs its own trains, so this one is taken out.").to_owned(),
                    )
                };
                ui.add_space(theme::space::XS);
                if ui
                    .add_enabled(
                        !playing,
                        crate::widgets::button(crate::widgets::Role::Primary, None, label, &palette),
                    )
                    .tip(tip)
                    .on_disabled_hover_text(tr("Press Stop to edit."))
                    .clicked()
                {
                    make = true;
                }
            });
        ui.add_space(theme::space::XS);
        if make {
            self.make_line_from_train(train);
        }
    }

    /// A line in place of the loose Train `train`: calling at the Stations
    /// on its track in order, its trains as many cars, a metro line for
    /// metro stock. The train is taken out, as the line runs its own. One
    /// undo step; the line is selected with the Transit panel open on it
    /// (at Add stations when its track has fewer than two).
    pub(in crate::app) fn make_line_from_train(&mut self, train: InstanceId) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        let instance = self.world.get(train)?;
        let metro = matches!(
            instance.property("Stock"),
            Some(Value::EnumItem(item)) if item.item == "Metro"
        );
        let cars = instance.property("Cars").and_then(Value::as_number);
        let mode = if metro { Mode::Metro } else { Mode::Train };
        let stations = self.loose_train_stations(train);
        let before = self.world.clone();
        let (name, mut properties) = self.new_line_properties(mode);
        if let Some(cars) = cars {
            properties.retain(|(key, _)| *key != "Cars");
            properties.push(("Cars", Value::Number(cars)));
        }
        let world = &mut self.world;
        let workspace = world.workspace();
        let line = world.create(ClassName::TransitLine).ok()?;
        for (key, value) in properties {
            let _ = world.set_property(line, key, value);
        }
        let named = crate::tree::unique_name(world, workspace, &name.replace(' ', ""));
        world.set_name(line, &named).ok()?;
        world.set_parent(line, Some(workspace)).ok()?;
        for (k, &at) in stations.iter().enumerate() {
            let Some(position) = world
                .get(at)
                .and_then(|s| s.property("Position"))
                .and_then(Value::as_vector3)
            else {
                continue;
            };
            let Ok(stop) = world.create(ClassName::TransitStop) else {
                continue;
            };
            let _ = world.set_property(
                stop,
                "Position",
                Value::Vector3(Vector3::new(position.x, position.y, position.z)),
            );
            let _ = world.set_property(stop, "Station", Value::Instance(Some(at)));
            let _ = world.set_name(stop, format!("Stop{}", k + 1));
            let _ = world.set_parent(stop, Some(line));
        }
        let _ = world.destroy(train);
        self.history.seal();
        self.history.record_world(
            &mut self.world,
            tr("Make a line from these stations").to_owned(),
            before,
        );
        self.history.seal();
        self.selected = Some(line);
        self.selection = vec![line];
        self.transit.current = Some(line);
        self.transit.adding = stations.len() < 2;
        self.open_transit_panel();
        self.generate_frame();
        self.output.info(if stations.len() >= 2 {
            tr_args(
                "{line} calls at the {count} stations on the track: press Play to watch it run.",
                &[("line", &name), ("count", &stations.len())],
            )
        } else {
            tr_args(
                "{line}: click on the track where each station goes, in the order trains call there.",
                &[("line", &name)],
            )
        });
        Some(line)
    }
}
