//! A ferry route's bottom bar, status words and first steps, the same
//! as a line's (`transit_pill.rs`, `transit_steps.rs`): the bar's three
//! steps with what ends or starts the one being done, a Console line
//! each time the route moves on a step (the status bar shows the
//! newest), the Ferries page opening the route, a new ferry put straight
//! into a slip's berth, and water to sail on when there's none
//! (2026-12-30, from the metro and ferry walk).

use axcenity_core::water::WaterBodies;
use axcenity_procedural::ferry::placed;
use axcenity_render::glam::{DVec3, Vec3};

use axcenity_locale::{tr, tr_args};

use super::scene_pill;
use super::transit_ferry::ferries;
use super::*;

/// Where a ferry route is, for its bar and its status words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct FerryAt {
    pub ferry: Option<InstanceId>,
    pub slips: usize,
    pub water: bool,
    pub docked: Option<InstanceId>,
    pub destination: Option<InstanceId>,
    /// It has a route it can sail.
    pub clear: bool,
    pub picking: bool,
}

impl FerryAt {
    /// The step being done: 1 a ferry at a slip, 2 the slip it sails to,
    /// 3 Play.
    pub(in crate::app) fn step(&self) -> usize {
        match (self.docked, self.destination) {
            (None, _) => 1,
            (Some(_), Some(_)) if self.clear && !self.picking => 3,
            _ => 2,
        }
    }
}

/// How far along the camera's aim water is looked for, units.
const AIM_REACH: f32 = 3000.0;

/// Where the camera's aim (from `eye` toward `look_at`) first meets
/// water: on its surface there, if it does within [`AIM_REACH`].
pub(in crate::app) fn water_on_aim(world: &World, eye: Vec3, look_at: Vec3) -> Option<Vec3> {
    let bodies = WaterBodies::of(world);
    if bodies.is_empty() {
        return None;
    }
    let way = (look_at - eye).normalize_or_zero();
    if way == Vec3::ZERO {
        return None;
    }
    let mut along = 0.0;
    while along < AIM_REACH {
        let p = eye + way * along;
        if let Some(sample) = bodies.at(axcenity_core::Vector3::new(p.x, p.y, p.z)) {
            return Some(Vec3::new(p.x, sample.surface, p.z));
        }
        along += 2.0;
    }
    None
}

impl EditorApp {
    /// Where the ferry route is now.
    pub(in crate::app) fn ferry_at(&mut self) -> FerryAt {
        let ferry = self.route_ferry();
        let docked = ferry.and_then(|f| placed::docked_at(&self.world, f));
        let destination = ferry.and_then(|f| match self.world.get(f)?.property("Destination")? {
            Value::Instance(Some(slip)) => Some(*slip),
            _ => None,
        });
        let clear = self.ferry_route_clear();
        FerryAt {
            ferry,
            slips: self
                .world
                .all_below(self.world.workspace(), |c| c == ClassName::FerrySlip)
                .len(),
            water: !WaterBodies::of(&self.world).is_empty(),
            docked,
            destination,
            clear,
            picking: self.transit.ferry.picking,
        }
    }

    /// Whether the ferry route's bar is along the Scene View's bottom: a
    /// ferry route being made in edit mode (not while a floor plan is
    /// edited). The terrain's bar gives way to it.
    pub(in crate::app) fn ferry_bar_shows(&self) -> bool {
        !self.playing() && self.transit.ferry.on && self.floor_plan_editing().is_none()
    }

    /// Draws the ferry route's bar over `scene`: its three steps, then
    /// what the step being done needs: a slip, a ferry, the far slip
    /// picked, or Play.
    pub(super) fn ferry_pill(&mut self, ctx: &egui::Context, scene: egui::Rect) {
        if !self.ferry_bar_shows() {
            return;
        }
        let at = self.ferry_at();
        let step = at.step();
        let wide = scene.width() >= scene_pill::NAMED_STEPS_FROM;
        let mut insert = None;
        let mut pick = None;
        let mut water = false;
        let mut play = false;
        scene_pill::scene_pill(ctx, scene, "ferry", |ui| {
            let steps = [
                (1, icons::BOAT, tr("A ferry at a slip")),
                (2, icons::MAP_PIN_LINE, tr("The slip it sails to")),
                (3, icons::PLAY, tr("Watch it sail")),
            ];
            for (number, icon, name) in steps {
                ui.add_enabled_ui(number <= step, |ui| {
                    scene_pill::step_chip(
                        ui,
                        number,
                        icon,
                        name,
                        number == step,
                        number < step,
                        wide,
                    )
                });
            }
            scene_pill::divider(ui);
            match step {
                1 if !at.water => {
                    if scene_pill::icon_tool(ui, false, icons::WAVES, tr("Add water")).clicked() {
                        water = true;
                    }
                }
                1 if at.slips == 0 => {
                    if scene_pill::icon_tool(ui, false, icons::ANCHOR, tr("Insert a ferry slip"))
                        .clicked()
                    {
                        insert = Some(Insertable::FerrySlip);
                    }
                }
                1 => {
                    if scene_pill::icon_tool(ui, false, icons::BOAT, tr("Insert a ferry")).clicked()
                    {
                        insert = Some(Insertable::Ferry);
                    }
                }
                2 if at.slips < 2 => {
                    if scene_pill::icon_tool(ui, false, icons::ANCHOR, tr("Insert a ferry slip"))
                        .clicked()
                    {
                        insert = Some(Insertable::FerrySlip);
                    }
                }
                2 if at.picking => {
                    if scene_pill::icon_tool(ui, true, icons::X, tr("Cancel")).clicked() {
                        pick = Some(false);
                    }
                }
                2 => {
                    let label = if at.destination.is_some() {
                        tr("Pick another slip")
                    } else {
                        tr("Pick the slip")
                    };
                    if scene_pill::icon_tool(ui, false, icons::MAP_PIN_LINE, label).clicked() {
                        pick = Some(true);
                    }
                }
                _ => {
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
                }
            }
        });
        if let Some(on) = pick {
            self.transit.ferry.picking = on;
        }
        if water {
            self.open_water_tool();
        }
        if let Some(what) = insert {
            let near = self.selected;
            self.act(Action::Insert { what, near });
        }
        if play {
            self.play_to_watch_sail();
        }
    }

    /// Opens the editor's own water tool: the Terrain Studio's Water
    /// brush (a pond, lake or sea painted on the land) with a Terrain to
    /// paint on, else a WaterVolume inserted where the camera looks.
    pub(in crate::app) fn open_water_tool(&mut self) {
        let terrain = self.world.all_of(ClassName::Terrain).next();
        if let Some(terrain) = terrain {
            if self.selected != Some(terrain) {
                self.select_from_viewport(Some(terrain));
            }
            self.pick_terrain_tool(crate::terrain_studio::TerrainTool::Water);
        } else {
            self.act(Action::Insert {
                what: Insertable::WaterVolume,
                near: None,
            });
        }
    }

    /// Where Insert ▸ Ferry puts a ferry: in the berth of the slip
    /// nearest where the camera looks that no ferry lies at yet, so it
    /// docks at once; with no such slip, on the water the camera's aim
    /// meets. `None` with neither: it's never put around the camera.
    pub(in crate::app) fn ferry_insert_spot(&self) -> Option<(Vec3, Vec3)> {
        let camera = self.viewport.render_camera();
        let aim = self.viewport.spawn_spot(&self.world).point;
        let near = DVec3::new(f64::from(aim.x), f64::from(aim.y), f64::from(aim.z));
        if let Some((_, at, turn)) = placed::free_berth(&self.world, near) {
            return Some((Vec3::new(at.x as f32, at.y as f32, at.z as f32), turn));
        }
        let on = water_on_aim(&self.world, camera.position, camera.look_at)?;
        // Side on to the camera, as a ship is seen from a quay.
        let toward = camera.position - on;
        let yaw = (-toward.x).atan2(-toward.z).to_degrees().round() + 90.0;
        let yaw = if yaw > 180.0 { yaw - 360.0 } else { yaw };
        Some((on, Vec3::new(0.0, yaw, 0.0)))
    }

    /// Inserts a Ferry at [`Self::ferry_insert_spot`] (into `near`'s
    /// place in the tree, as any insert), or says why not.
    pub(in crate::app) fn insert_ferry(&mut self, near: Option<InstanceId>) {
        let Some((at, turn)) = self.ferry_insert_spot() else {
            let words = tr(
                "There's no ferry slip and no water where the camera looks, so no ferry was put in. Look at water, or put a slip on a quay first.",
            );
            self.output.warning(words);
            self.toasts.refused(words);
            return;
        };
        let vector = |v: Vec3| Value::Vector3(axcenity_core::Vector3::new(v.x, v.y, v.z));
        self.insert_named(
            Insertable::Ferry,
            near,
            ClassName::Ferry.as_str(),
            vec![("Position", vector(at)), ("Orientation", vector(turn))],
        );
        self.generate_frame();
        // The camera in its hull would show nothing: step back to see it.
        let length = (axcenity_procedural::ferry::FERRY_LENGTH / 0.35) as f32;
        if self.viewport.fly_camera().position.distance(at) < length {
            self.viewport.frame(at, length * 0.6, 0.0, 0.0);
        }
    }

    /// While the Ferries page is shown with nothing selected, the Transit
    /// panel is on the ferry route (as the Trains and Metro pages show
    /// the lines), and leaving the page puts it back.
    pub(in crate::app) fn follow_ferry_page(&mut self) {
        use crate::ribbon_tabs::{ActiveTab, BuiltInTab};
        let on_page = matches!(
            self.ribbon_tabs.active(),
            ActiveTab::BuiltIn(BuiltInTab::Ferries)
        );
        let (playing, nothing_picked) = (self.playing(), self.selected.is_none());
        let route = &mut self.transit.ferry;
        if on_page && nothing_picked && !route.on && !playing {
            route.on = true;
            route.by_page = true;
            route.picking = false;
            route.current = ferries(&self.world).first().copied();
            self.open_transit_panel();
        } else if !on_page && route.by_page {
            route.by_page = false;
            if route.on && route.current.is_none() && nothing_picked {
                route.on = false;
            }
        }
    }

    /// When the ferry route moves to another step, the Console says what
    /// to do in it, so the status bar follows (it kept the project's
    /// "Opened …" words the whole way).
    pub(in crate::app) fn say_ferry_step(&mut self) {
        if !self.transit.ferry.on || self.playing() {
            self.transit.ferry.said = None;
            return;
        }
        let at = self.ferry_at();
        let key = (
            at.step(),
            at.water,
            at.slips.min(2),
            at.ferry.is_some(),
            at.picking,
        );
        if self.transit.ferry.said.replace(key) == Some(key) {
            return;
        }
        let name = |id: Option<InstanceId>| {
            id.and_then(|id| self.world.get(id))
                .map(|i| i.name().to_owned())
                .unwrap_or_default()
        };
        let words = match at.step() {
            1 if !at.water => tr(
                "A ferry needs water to sail on, and there's none yet: press Add water.",
            )
            .to_owned(),
            1 if at.slips == 0 => tr("Ferry route: put a slip on a quay, its ramp reaching out over the water.").to_owned(),
            1 if at.ferry.is_none() => tr("Insert a ferry: it goes straight into the slip's berth.").to_owned(),
            1 => tr("Move the ferry within 30 m of a slip, out over the water in front of its ramp, and it docks there.").to_owned(),
            2 if at.slips < 2 => tr("Put a second slip across the water, facing this one.").to_owned(),
            2 if at.picking => return,
            2 => tr_args(
                "{ferry} lies at {slip}: press Pick the slip, then click the slip it sails to.",
                &[("ferry", &name(at.ferry)), ("slip", &name(at.docked))],
            ),
            _ => tr_args(
                "{ferry} sails to {slip}: press Play to watch it sail.",
                &[("ferry", &name(at.ferry)), ("slip", &name(at.destination))],
            ),
        };
        self.output.info(words);
    }
}
