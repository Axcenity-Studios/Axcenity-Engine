//! The Transit panel's ferry route (`docs/editor/ferries.md`), in the
//! same three steps as a line's (`transit_steps.rs`): a ferry at a slip,
//! the slip it sails to (a click on it in the Scene view), then Play.
//! Its route is drawn on the water while it's being made: blue when a
//! ferry can sail it, orange with a mark where it can't, and why in the
//! panel (land in the way, too shallow, the far slip's ramp facing land).

use axcenity_procedural::ferry::placed::{self, RouteCheck};
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32};

use axcenity_locale::{tr, tr_args};

use super::transit_steps::{Card, card};
use super::*;
use crate::viewport::line_tool::{LineView, StopMark};
use crate::widgets::Tip;

/// A route a ferry can sail.
pub(in crate::app) const CLEAR: Color32 = Color32::from_rgb(60, 140, 230);
/// A route it can't.
pub(in crate::app) const BLOCKED: Color32 = Color32::from_rgb(240, 140, 40);

/// The ferry route's state in the Transit panel between frames.
#[derive(Default)]
pub(in crate::app) struct FerryRoute {
    /// The panel is on a ferry route rather than a line.
    pub on: bool,
    /// The ferry it's for, kept while a slip is selected.
    pub current: Option<InstanceId>,
    /// The next slip selected becomes the ferry's Destination.
    pub picking: bool,
    /// Play has been seen with a route, so step 3 offers riding next.
    pub played: bool,
    /// The world revision and ferry the route check was made for.
    checked: Option<(u64, InstanceId, Option<RouteCheck>)>,
    /// What the Scene view draws for it.
    pub view: Option<LineView>,
    /// The Ferries page put the panel on the route (nothing selected):
    /// leaving the page puts it back.
    pub by_page: bool,
    /// The step the Console last said, so it speaks once a step.
    pub said: Option<(usize, bool, usize, bool, bool)>,
}

/// The Ferry or FerrySlip `id` is, or is inside (a part one made).
fn owner(world: &World, id: InstanceId, class: ClassName) -> Option<InstanceId> {
    let mut at = Some(id);
    while let Some(id) = at {
        let instance = world.get(id)?;
        if instance.class() == class {
            return Some(id);
        }
        at = instance.parent();
    }
    None
}

/// Every Ferry in the Workspace, in tree order.
pub(in crate::app) fn ferries(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| class == ClassName::Ferry)
}

fn slips(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| class == ClassName::FerrySlip)
}

/// A slip's name in a box to rename it, after `label`: the new name
/// while it's typed, and whether typing is done.
fn slip_name_row(
    ui: &mut egui::Ui,
    label: &str,
    slip: InstanceId,
    name: &str,
    playing: bool,
) -> Option<(InstanceId, Option<String>, bool)> {
    let mut text = name.to_owned();
    let edit = ui
        .horizontal(|ui| {
            ui.label(label);
            ui.add_enabled(
                !playing,
                egui::TextEdit::singleline(&mut text).desired_width(ui.available_width()),
            )
            .tip(tr(
                "The slip's name, as the Transit panel and the Explorer show it.",
            ))
        })
        .inner;
    let changed = edit.changed() && !text.trim().is_empty();
    (changed || edit.lost_focus()).then(|| (slip, changed.then_some(text), edit.lost_focus()))
}

/// The name for a new FerrySlip: "Slip 1", "Slip 2" and so on, the first
/// number no slip has.
pub(in crate::app) fn next_slip_name(world: &World) -> String {
    let taken: Vec<String> = slips(world)
        .into_iter()
        .filter_map(|id| world.get(id).map(|i| i.name().to_owned()))
        .collect();
    (1..)
        .map(|n: usize| tr_args("Slip {number}", &[("number", &n)]))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

/// How long a route is, metres.
fn metres(check: &RouteCheck) -> f64 {
    check
        .line
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum::<f64>()
        * 0.35
}

impl EditorApp {
    /// Opens the Transit panel on a ferry route: for the ferry selected,
    /// else the first there is, at its first step not done.
    pub(in crate::app) fn insert_ferry_route(&mut self) {
        self.open_transit_panel();
        // A line's tools are put away: its track drawing and Add stops.
        if self.transit.drawing_track {
            self.transit.drawing_track = false;
            self.road_tool = None;
            self.viewport.road_tool.stop();
        }
        self.transit.adding = false;
        let picked = self
            .selected
            .and_then(|id| owner(&self.world, id, ClassName::Ferry))
            .or_else(|| ferries(&self.world).first().copied());
        let route = &mut self.transit.ferry;
        route.on = true;
        route.current = picked;
        route.picking = false;
        if let Some(ferry) = picked {
            self.select_from_viewport(Some(ferry));
        }
    }

    /// The ferry the route is for, if it's still there.
    pub(in crate::app) fn route_ferry(&self) -> Option<InstanceId> {
        self.transit
            .ferry
            .current
            .filter(|&id| owner(&self.world, id, ClassName::Ferry) == Some(id))
    }

    /// Each frame: a ferry selected becomes the route's; while picking,
    /// a slip selected becomes its Destination; a line selected takes
    /// the panel back to lines. Then what the Scene view draws for it.
    pub(in crate::app) fn follow_ferry_route(&mut self) {
        self.follow_ferry_page();
        self.follow_ferry_selection();
        self.say_ferry_step();
        self.transit.ferry.view = if self.transit.ferry.on && !self.playing() {
            self.ferry_view()
        } else {
            None
        };
    }

    fn follow_ferry_selection(&mut self) {
        if !self.transit.ferry.on {
            return;
        }
        if self.playing() {
            if self.route_ferry().is_some() {
                self.transit.ferry.played = true;
            }
            return;
        }
        let Some(selected) = self.selected else {
            return;
        };
        let line = |class| matches!(class, ClassName::TransitLine | ClassName::TransitStop);
        if self.world.get(selected).is_some_and(|i| line(i.class())) {
            self.transit.ferry.on = false;
            return;
        }
        if let Some(ferry) = owner(&self.world, selected, ClassName::Ferry) {
            self.transit.ferry.current = Some(ferry);
            return;
        }
        // Picking, a slip selected sets the route: one clicked, or the far
        // slip just put in and still selected when Pick the slip is
        // pressed. Never the slip the ferry lies at: that's where it
        // sails from, so the next click picks.
        let slip = owner(&self.world, selected, ClassName::FerrySlip);
        if let (true, Some(slip), Some(ferry)) =
            (self.transit.ferry.picking, slip, self.route_ferry())
            && axcenity_procedural::ferry::placed::docked_at(&self.world, ferry) != Some(slip)
        {
            self.transit.ferry.picking = false;
            self.set_line_property(
                ferry,
                "Destination",
                Value::Instance(Some(slip)),
                tr("Set where a ferry sails"),
            );
            self.select_from_viewport(Some(ferry));
        }
    }

    /// Whether the current ferry has a route it can sail.
    pub(in crate::app) fn ferry_route_clear(&mut self) -> bool {
        self.ferry_check().is_some_and(|c| c.problem.is_none())
    }

    /// The route of the current ferry to its Destination, kept while the
    /// world doesn't change.
    fn ferry_check(&mut self) -> Option<RouteCheck> {
        let ferry = self.route_ferry()?;
        let revision = self.world.revision_version();
        let route = &mut self.transit.ferry;
        match &route.checked {
            Some((r, f, check)) if *r == revision && *f == ferry => check.clone(),
            _ => {
                let check = placed::route_check(&self.world, ferry);
                route.checked = Some((revision, ferry, check.clone()));
                check
            }
        }
    }

    /// What the Scene view draws for the ferry route: its line on the
    /// water, a mark at each end, and one where it can't go.
    fn ferry_view(&mut self) -> Option<LineView> {
        let check = self.ferry_check()?;
        let point = |p: axcenity_render::glam::DVec3| Vec3::new(p.x as f32, p.y as f32, p.z as f32);
        let color = if check.problem.is_none() {
            CLEAR
        } else {
            BLOCKED
        };
        let mark = |at: Vec3, number: &str, problem: bool| StopMark {
            at,
            number: number.to_owned(),
            name: String::new(),
            problem,
        };
        let mut stops = Vec::new();
        if let (Some(&first), Some(&last)) = (check.line.first(), check.line.last()) {
            stops.push(mark(point(first), "1", false));
            stops.push(mark(point(last), "2", check.problem.is_some()));
        }
        if let Some(placed::RouteProblem::Land { at } | placed::RouteProblem::Shallow { at, .. }) =
            &check.problem
        {
            stops.push(mark(point(*at), "!", true));
        }
        Some(LineView {
            color,
            badge: String::new(),
            legs: vec![check.line.iter().map(|&p| point(p)).collect()],
            stops,
            ..LineView::default()
        })
    }

    /// The ferries, under the lines: each with where it sails.
    pub(in crate::app) fn ferry_list(&mut self, ui: &mut egui::Ui) {
        let current = self.transit.ferry.on.then(|| self.route_ferry()).flatten();
        let mut picked = None;
        for ferry in ferries(&self.world) {
            let Some(instance) = self.world.get(ferry) else {
                continue;
            };
            let name = instance.name().to_owned();
            let to = match instance.property("Destination") {
                Some(Value::Instance(Some(slip))) => {
                    self.world.get(*slip).map(|s| s.name().to_owned())
                }
                _ => None,
            };
            let text = match to {
                Some(to) => tr_args(
                    "{name} · sails to {slip}",
                    &[("name", &name), ("slip", &to)],
                ),
                None => tr_args("{name} · no route", &[("name", &name)]),
            };
            let clicked = ui
                .horizontal(|ui| {
                    ui.label(egui::RichText::new(icons::BOAT).color(CLEAR));
                    ui.add(egui::Button::selectable(current == Some(ferry), text))
                        .clicked()
                })
                .inner;
            if clicked {
                picked = Some(ferry);
            }
        }
        if let Some(ferry) = picked {
            let route = &mut self.transit.ferry;
            route.on = true;
            route.current = Some(ferry);
            route.picking = false;
            self.select_from_viewport(Some(ferry));
        }
    }

    /// The guided steps for a ferry route.
    pub(in crate::app) fn ferry_steps(&mut self, ui: &mut egui::Ui) {
        let playing = self.playing();
        let ferry = self.route_ferry();
        let slip_count = slips(&self.world).len();
        let docked = ferry.and_then(|f| placed::docked_at(&self.world, f));
        let destination = ferry.and_then(|f| match self.world.get(f)?.property("Destination")? {
            Value::Instance(Some(slip)) => Some(*slip),
            _ => None,
        });
        let check = self.ferry_check();
        let mut insert = None;
        let mut play = false;
        let water = !axcenity_core::water::WaterBodies::of(&self.world).is_empty();
        let mut add_water = false;
        let mut dock = false;
        // A slip no ferry lies at, nearest the ferry, for Dock it at.
        let free = ferry
            .filter(|_| docked.is_none())
            .and_then(|f| self.world.get(f)?.property("Position")?.as_vector3())
            .and_then(|p| {
                let near = axcenity_render::glam::DVec3::new(p.x.into(), p.y.into(), p.z.into());
                let (slip, at, turn) = placed::free_berth(&self.world, near)?;
                let name = self.world.get(slip)?.name().to_owned();
                Some((slip, name, at, turn))
            });

        // 1. A ferry at a slip.
        let state = if docked.is_some() {
            Card::Done
        } else {
            Card::Now
        };
        let summary = match slip_count {
            0 => String::new(),
            1 => tr("1 slip").to_owned(),
            n => tr_args("{count} slips", &[("count", &n)]),
        };
        let name_of = |id: Option<InstanceId>| {
            id.and_then(|id| self.world.get(id).map(|i| (id, i.name().to_owned())))
        };
        let (lies_at, sails_to) = (name_of(docked), name_of(destination));
        let mut rename = None;
        card(ui, 1, tr("A ferry at a slip"), state, &summary, |ui| {
            if let Some((slip, name)) = &lies_at {
                rename = rename
                    .take()
                    .or(slip_name_row(ui, tr("Lies at"), *slip, name, playing));
            }
            if state != Card::Now {
                return;
            }
            ui.add_enabled_ui(!playing, |ui| {
                if !water {
                    ui.label(tr(
                        "A ferry needs water to sail on, and there's none here yet. Add a lake or the sea, then put a slip on its shore.",
                    ));
                    if ui
                        .button(tr("Add water"))
                        .tip(tr(
                            "Opens the Terrain Studio's Water brush to paint a pond, lake or sea on the land (with no terrain, inserts a block of water).",
                        ))
                        .clicked()
                    {
                        add_water = true;
                    }
                } else if slip_count == 0 {
                    ui.label(tr(
                        "Put a slip on a quay, its ramp reaching out over the water.",
                    ));
                    if ui.button(tr("Insert a ferry slip")).clicked() {
                        insert = Some(Insertable::FerrySlip);
                    }
                } else if ferry.is_none() {
                    ui.label(tr(
                        "Insert a ferry: it goes straight into the slip's berth. Or click a ferry in the Scene view.",
                    ));
                    if ui.button(tr("Insert a ferry")).clicked() {
                        insert = Some(Insertable::Ferry);
                    }
                } else {
                    ui.label(tr(
                        "Move the ferry within 30 m of a slip, out over the water in front of its ramp, and it docks there.",
                    ));
                    if let Some(slip) = &free
                        && ui
                            .button(tr_args("Dock it at {slip}", &[("slip", &slip.1)]))
                            .clicked()
                    {
                        dock = true;
                    }
                }
            });
        });

        // 2. The slip it sails to.
        let clear = check.as_ref().is_some_and(|c| c.problem.is_none());
        let state = match (docked, destination) {
            (None, _) => Card::Later,
            (Some(_), Some(_)) if clear && !self.transit.ferry.picking => Card::Done,
            _ => Card::Now,
        };
        let summary = check
            .as_ref()
            .filter(|c| c.problem.is_none())
            .map(|c| tr_args("{metres} m", &[("metres", &metres(c).round())]))
            .unwrap_or_default();
        let picking = self.transit.ferry.picking;
        let mut pick = None;
        card(ui, 2, tr("The slip it sails to"), state, &summary, |ui| {
            if let Some(problem) = check.as_ref().and_then(|c| c.problem.as_ref()) {
                let palette = theme::palette(ui.ctx());
                ui.add(
                    egui::Label::new(egui::RichText::new(problem.words()).color(palette.error))
                        .wrap(),
                );
            }
            if state == Card::Later {
                ui.label(egui::RichText::new(tr("After the ferry is at a slip.")).weak());
                return;
            }
            if let Some((slip, name)) = &sails_to {
                rename = rename
                    .take()
                    .or(slip_name_row(ui, tr("Sails to"), *slip, name, playing));
            }
            ui.add_enabled_ui(!playing, |ui| {
                if slip_count < 2 {
                    ui.label(tr("Put a second slip across the water, facing this one."));
                    if ui.button(tr("Insert a ferry slip")).clicked() {
                        insert = Some(Insertable::FerrySlip);
                    }
                } else if picking {
                    ui.label(tr(
                        "Click the slip across the water in the Scene view. Its route shows on the water: blue if the ferry can sail it, orange if it can't.",
                    ));
                    if ui.button(tr("Cancel")).clicked() {
                        pick = Some(false);
                    }
                } else {
                    let text = if destination.is_some() {
                        tr("Pick another slip")
                    } else {
                        tr("Pick the slip")
                    };
                    if ui.button(text).clicked() {
                        pick = Some(true);
                    }
                }
            });
        });
        if let Some(on) = pick {
            self.transit.ferry.picking = on;
        }
        if let Some((slip, name, done)) = rename {
            if let Some(name) = name {
                self.change(
                    slip,
                    Field::Name,
                    tr("Rename slip").to_owned(),
                    vec![Edit::Name(name)],
                );
            }
            if done {
                self.history.seal();
            }
        }

        // 3. Play.
        let ready = state == Card::Done;
        let state = if ready { Card::Now } else { Card::Later };
        card(ui, 3, tr("Play to watch it sail"), state, "", |ui| {
            if state == Card::Later {
                ui.label(egui::RichText::new(tr("After it has a route it can sail.")).weak());
                return;
            }
            if playing {
                ui.label(tr("Sailing. Press Stop to come back and change it."));
                return;
            }
            let palette = theme::palette(ui.ctx());
            if ui
                .add(crate::widgets::button(
                    crate::widgets::Role::Primary,
                    Some(icons::PLAY),
                    tr("Play to watch it sail"),
                    &palette,
                ))
                .clicked()
            {
                play = true;
            }
            if self.transit.ferry.played {
                ui.label(
                    egui::RichText::new(tr(
                        "Next: ride it. Press Play and walk down the slip's ramp onto the car deck before it sails.",
                    ))
                    .weak(),
                );
            }
        });
        if let Some(what) = insert {
            let near = self.selected;
            self.act(Action::Insert { what, near });
        }
        if add_water {
            self.open_water_tool();
        }
        if let (true, Some(f), Some((_, _, at, turn))) = (dock, ferry, &free) {
            let vector = |x: f64, y: f64, z: f64| {
                Value::Vector3(axcenity_core::Vector3::new(x as f32, y as f32, z as f32))
            };
            self.change(
                f,
                Field::Property("Position"),
                tr("Dock a ferry").to_owned(),
                vec![
                    Edit::Property("Position", vector(at.x, at.y, at.z)),
                    Edit::Property(
                        "Orientation",
                        vector(turn.x.into(), turn.y.into(), turn.z.into()),
                    ),
                ],
            );
            self.history.seal();
        }
        if play {
            self.play_to_watch_sail();
        }
    }

    /// Step 3's Play for a ferry: the Scene view's camera first goes to
    /// the quay beside the slip the ferry lies at, at a person's eye
    /// height, looking at the ship, as a train line's Play starts on its
    /// platform (it started high over the sea, 2026-12-30 walk). It's the
    /// ordinary camera: any camera key moves it.
    pub(in crate::app) fn play_to_watch_sail(&mut self) {
        if let Some((eye, target)) = self.sail_watch_spot() {
            self.viewport.look_at(eye, target);
        }
        self.play();
    }

    /// Where a ferry's Play puts the camera, and what it looks at.
    pub(in crate::app) fn sail_watch_spot(&self) -> Option<(Vec3, Vec3)> {
        let slip = placed::docked_at(&self.world, self.route_ferry()?)?;
        let (eye, target) = placed::quay_view(&self.world, slip)?;
        Some((eye.as_vec3(), target.as_vec3()))
    }

    /// The ferry route's settings, under More options.
    pub(in crate::app) fn ferry_options(&mut self, ui: &mut egui::Ui) {
        let Some(ferry) = self.route_ferry() else {
            ui.label(tr(
                "Pick a ferry in step 1 to set how fast it goes and how long it stops.",
            ));
            return;
        };
        let playing = self.playing();
        let number = |world: &World, name: &str| {
            world
                .get(ferry)
                .and_then(|i| i.property(name))
                .and_then(Value::as_number)
                .unwrap_or(0.0)
        };
        let rows = [
            (
                "Speed",
                tr("Speed"),
                [1.0, 60.0],
                " km/h",
                tr("How fast it sails between the slips."),
            ),
            (
                "StopTime",
                tr("Stop time"),
                [17.0, 600.0],
                " s",
                tr("Seconds it lies at each slip, its ramp down, before it sails."),
            ),
        ];
        ui.add_enabled_ui(!playing, |ui| {
            for (name, label, range, suffix, tip) in rows {
                ui.horizontal(|ui| {
                    ui.label(label).tip(tip);
                    let mut v = number(&self.world, name);
                    let response = axcenity_editor_kit::numeric::slider(
                        ui,
                        ("ferry route", name),
                        &mut v,
                        range[0]..=range[1],
                        suffix,
                    );
                    if response.changed() {
                        self.set_line_property(
                            ferry,
                            name,
                            Value::Number(v),
                            tr("Change a ferry's timetable"),
                        );
                    }
                    if response.drag_stopped() || response.lost_focus() {
                        self.history.seal();
                    }
                });
            }
        });
    }
}
