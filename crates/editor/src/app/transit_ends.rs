//! What a line does at its ends: turn back, or loop round from its last
//! stop to its first. A bus line whose stops come back round (its last
//! near its first, or turning back would mean turning round in a dead
//! end) loops by itself as it's made, until Loop or Turn back is picked;
//! the Add stops card shows both, and the route each would take while the
//! pointer is on it. A loop calls at one side of the road only, so going
//! from one to the other takes the stops' other sides off or puts them
//! back, as one undo step.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_procedural::transit::{self, LineSettings};
use axcenity_render::glam::{DVec3, Vec3};
use eframe::egui;

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::widgets::Tip;

/// The line's attribute set once Loop or Turn back has been picked by
/// hand: it no longer loops by itself.
pub(in crate::app) const ENDS_PICKED: &str = "EndsPicked";

/// A route drawn while the pointer is on Loop or Turn back: the world
/// revision, line and which it is, and the route's legs.
pub(in crate::app) type EndsPreview = ((u64, InstanceId, bool), Vec<Vec<Vec3>>);

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// How near its first stop a bus line's last may be for the line to loop
/// by itself, whatever the gaps between its stops, units.
const LOOP_NEAR: f64 = u(150.0);

fn position(world: &World, id: InstanceId) -> DVec3 {
    world
        .get(id)
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .map_or(DVec3::ZERO, |v| {
            DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z))
        })
}

fn flat(a: DVec3, b: DVec3) -> f64 {
    DVec3::new(a.x - b.x, 0.0, a.z - b.z).length()
}

/// Makes `line` loop (or turn back) in `world`: on a bus line a loop's
/// stops lose their other sides, and turning back each stop gets its
/// other side across the road again, where there's room for one.
pub(in crate::app) fn apply_ends(world: &mut World, line: InstanceId, looped: bool) {
    let item = if looped { "Loop" } else { "TurnBack" };
    let ends = Value::EnumItem(EnumItem {
        enum_name: "TransitLineEnds".to_owned(),
        item: item.to_owned(),
    });
    let _ = world.set_property(line, "Ends", ends);
    let Some(settings) = LineSettings::of(world, line) else {
        return;
    };
    if settings.mode.on_rails() {
        return;
    }
    let ids = transit::stops_of(world, line);
    for call in transit::bus_calls(world, &ids) {
        if looped {
            for &k in &call[1..] {
                let _ = world.set_property(ids[k], "Across", Value::Instance(None));
                let _ = crate::history::put(world, ids[k], None);
            }
            let _ = world.set_property(ids[call[0]], "Across", Value::Instance(None));
            continue;
        }
        if call.len() > 1 {
            continue;
        }
        let stop = ids[call[0]];
        let Some((_, Some(there))) = transit::kerb_spots(world, position(world, stop)) else {
            continue;
        };
        let Ok(other) = world.create(ClassName::TransitStop) else {
            continue;
        };
        let there = there.as_vec3();
        let _ = world.set_property(
            other,
            "Position",
            Value::Vector3(Vector3::new(there.x, there.y, there.z)),
        );
        let name = world
            .get(stop)
            .map(|i| i.name().to_owned())
            .unwrap_or_default();
        let name = crate::tree::unique_name(world, line, &format!("{name}Across"));
        let _ = world.set_name(other, &name);
        let _ = world.set_property(other, "Across", Value::Instance(Some(stop)));
        let _ = world.set_property(stop, "Across", Value::Instance(Some(other)));
        let _ = world.set_parent(other, Some(line));
    }
}

/// Whether the bus line `line`, turning back, would be better as a loop:
/// three calls or more, its last near its first (or turning back means
/// turning round in a dead end), and a loop round its stops with no
/// turning round in it.
pub(in crate::app) fn loop_suits(world: &World, line: InstanceId) -> bool {
    let Some(settings) = LineSettings::of(world, line) else {
        return false;
    };
    if settings.mode.on_rails() || settings.looped {
        return false;
    }
    let ids = transit::stops_of(world, line);
    let calls = transit::bus_calls(world, &ids);
    if calls.len() < 3 {
        return false;
    }
    let at: Vec<DVec3> = calls.iter().map(|c| position(world, ids[c[0]])).collect();
    let longest = at.windows(2).map(|w| flat(w[0], w[1])).fold(0.0, f64::max);
    let back = flat(at[0], at[at.len() - 1]);
    let near = back <= LOOP_NEAR.max(longest * 1.2);
    let turns = |found: &transit::LineRoute| {
        found
            .route
            .as_ref()
            .is_none_or(|r| r.legs.iter().any(|l| !l.turns.is_empty()))
    };
    if !near && !turns(&transit::line_route(world, line)) {
        return false;
    }
    let mut looping = world.clone();
    apply_ends(&mut looping, line, true);
    let found = transit::line_route(&looping, line);
    found.problems.is_empty() && !turns(&found)
}

impl EditorApp {
    /// Loop or Turn back picked for `line`, as one undo step; it no longer
    /// loops by itself.
    pub(in crate::app) fn set_line_ends(&mut self, line: InstanceId, looped: bool) {
        if self.playing() {
            return;
        }
        let picked = self
            .world
            .get(line)
            .is_some_and(|l| l.attribute(ENDS_PICKED).is_some());
        if LineSettings::of(&self.world, line).is_some_and(|s| s.looped == looped) && picked {
            return;
        }
        let before = self.world.clone();
        apply_ends(&mut self.world, line, looped);
        let _ = self
            .world
            .set_attribute(line, ENDS_PICKED, Some(Value::Bool(true)));
        self.history.seal();
        self.history
            .record_world(&mut self.world, tr("Change line ends").to_owned(), before);
        self.history.seal();
        self.transit.ends_preview = None;
        self.generate_frame();
    }

    /// The route `line` would take looping (or turning back), as lines for
    /// the Scene view, worked out once a world revision.
    pub(in crate::app) fn ends_route(&mut self, line: InstanceId, looped: bool) -> Vec<Vec<Vec3>> {
        let key = (self.world.revision_version(), line, looped);
        if let Some((k, legs)) = &self.transit.ends_preview
            && *k == key
        {
            return legs.clone();
        }
        let mut trial = self.world.clone();
        apply_ends(&mut trial, line, looped);
        let legs: Vec<Vec<Vec3>> = transit::line_route(&trial, line)
            .route
            .map(|route| {
                route
                    .legs
                    .iter()
                    .map(|leg| leg.line.iter().map(|p| p.as_vec3()).collect())
                    .collect()
            })
            .unwrap_or_default();
        self.transit.ends_preview = Some((key, legs.clone()));
        legs
    }

    /// On the Add stops card of a bus line with two stops or more: Loop
    /// and Turn back, the one it does picked, and while the pointer is on
    /// the other, the route that would take drawn in the Scene view.
    pub(in crate::app) fn ends_choice(
        &mut self,
        ui: &mut egui::Ui,
        line: InstanceId,
        playing: bool,
    ) {
        let Some(settings) = LineSettings::of(&self.world, line) else {
            return;
        };
        let mut pick = None;
        let mut hover = None;
        ui.add_enabled_ui(!playing, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("At the ends:"));
                let looping = ui
                    .add(egui::Button::selectable(settings.looped, tr("Loop")))
                    .tip(tr(
                        "From the last stop buses go on round to the first, calling at one side of the road.",
                    ));
                let back = ui
                    .add(egui::Button::selectable(!settings.looped, tr("Turn back")))
                    .tip(tr(
                        "Buses run to the last stop and back to the first, calling at both sides of the road.",
                    ));
                if looping.clicked() {
                    pick = Some(true);
                } else if back.clicked() {
                    pick = Some(false);
                }
                if looping.hovered() && !settings.looped {
                    hover = Some(true);
                } else if back.hovered() && settings.looped {
                    hover = Some(false);
                }
            });
        });
        let words = if settings.looped {
            tr_args(
                "{line} loops: from its last stop buses go on round to the first. Point at Turn back to see that way.",
                &[("line", &settings.name)],
            )
        } else {
            tr_args(
                "{line} turns back at its last stop. Point at Loop to see the way round.",
                &[("line", &settings.name)],
            )
        };
        ui.label(egui::RichText::new(words).small().weak());
        let preview = hover.map(|looped| self.ends_route(line, looped));
        if let Some(view) = self.transit.view.as_mut() {
            view.preview = preview.unwrap_or_default();
        }
        if let Some(looped) = pick {
            self.set_line_ends(line, looped);
        }
    }
}
