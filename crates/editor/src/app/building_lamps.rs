//! Lamps for a building, where people look for a light: the ribbon's
//! Lights menu and search list a Ceiling Light (hung in a room) and a Wall
//! Lantern (on an outside wall) beside Point Light. Each one picks
//! the Floor Plan tool that makes it (Ceiling Light, or Wall Fixture with
//! the lantern) on the floor plan the view is on, so placing it works the
//! way the tool does. A Point Light that lands on a floor plan's roof
//! offers the Ceiling Light instead.

use axcenity_locale::{tr, tr_key};
use axcenity_procedural::floor_plan::{CeilingKind, FixtureKind};

use super::place_building::PlanPick;
use super::*;

/// A lamp for a building, as the Lights menu and search list it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lamp {
    /// A flush light hung from a room's ceiling.
    Ceiling,
    /// A coach lantern on a wall's outside.
    Wall,
}

impl Lamp {
    pub(crate) const ALL: [Lamp; 2] = [Lamp::Ceiling, Lamp::Wall];

    /// Its name on the menu and in search (English; shown through `tr`).
    pub(crate) fn label(self) -> &'static str {
        match self {
            Lamp::Ceiling => tr_key("Ceiling Light"),
            Lamp::Wall => tr_key("Wall Lantern"),
        }
    }

    /// The line under its name on the menu.
    fn about(self) -> &'static str {
        match self {
            Lamp::Ceiling => tr_key("Hangs from a room's ceiling"),
            Lamp::Wall => tr_key("A lantern on an outside wall"),
        }
    }

    /// What search says it does.
    pub(crate) fn hint(self) -> &'static str {
        match self {
            Lamp::Ceiling => tr_key(
                "Click inside a room of the floor plan you're looking at to hang a ceiling \
                 light there. It shines a warm light from dusk to dawn.",
            ),
            Lamp::Wall => tr_key(
                "Click a wall of the floor plan you're looking at to put a lantern on its \
                 outside there. It shines a warm light from dusk to dawn.",
            ),
        }
    }

    /// Other words search finds it by.
    pub(crate) fn words(self) -> &'static [&'static str] {
        match self {
            Lamp::Ceiling => &[
                "Lamp",
                "Light",
                "Ceiling lamp",
                "Room light",
                "Flush Light",
                "Pendant Light",
            ],
            Lamp::Wall => &[
                "Lamp",
                "Light",
                "Wall lamp",
                "Wall Sconce",
                "Porch light",
                "Outside light",
            ],
        }
    }

    /// The Floor Plan tool and kind that make it.
    fn pick(self) -> PlanPick {
        match self {
            Lamp::Ceiling => PlanPick::Ceiling(index_of(&CeilingKind::ALL, CeilingKind::Flush)),
            Lamp::Wall => PlanPick::Fixture(index_of(&FixtureKind::ALL, FixtureKind::WallLantern)),
        }
    }

    fn draw(self, painter: &egui::Painter, rect: egui::Rect) {
        match self {
            Lamp::Ceiling => super::ceiling_lights::draw_kind(painter, rect, CeilingKind::Flush),
            Lamp::Wall => super::wall_fixtures::draw_kind(painter, rect, FixtureKind::WallLantern),
        }
    }
}

fn index_of<T: PartialEq>(all: &[T], kind: T) -> usize {
    all.iter().position(|each| *each == kind).unwrap_or(0)
}

/// Why a lamp can't be placed now: there's no floor plan to put it in.
pub(crate) const NO_PLAN: &str = tr_key(
    "Ceiling lights hang in a floor plan's rooms, wall lanterns on its walls. Draw one with Floor Plan first.",
);

impl EditorApp {
    /// The floor plan a lamp goes in: the one being edited, else the house
    /// under the middle of the view, else the one nearest the camera's
    /// focus.
    pub(crate) fn plan_for_lamp(&self) -> Option<InstanceId> {
        if let Some(plan) = self.floor_plan_editing() {
            return Some(plan);
        }
        let spot = self.viewport.spawn_spot(&self.world);
        if let Some(plan) = self.plan_under(spot.point) {
            return Some(self.house_of(plan));
        }
        let focus = self.viewport.focus();
        let workspace = self.world.workspace();
        self.world
            .descendants_iter(workspace)
            .filter_map(|id| {
                let plan = self.world.get(id)?;
                if plan.class() != ClassName::FloorPlan {
                    return None;
                }
                let at = plan.property("Position").and_then(Value::as_vector3)?;
                let at = axcenity_render::glam::Vec3::new(at.x, at.y, at.z);
                Some((id, at.distance_squared(focus)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| self.house_of(id))
    }

    /// The outermost floor plan `plan` is in: a house's ground floor, not a
    /// level inside it (from above, the view is on the top level's roof,
    /// but the living room is downstairs).
    fn house_of(&self, plan: InstanceId) -> InstanceId {
        std::iter::successors(Some(plan), |&id| self.world.get(id)?.parent())
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|plan| plan.class() == ClassName::FloorPlan)
            })
            .last()
            .unwrap_or(plan)
    }

    /// The floor plan whose walls, floors or roof are right under `point`
    /// (looking straight down from just above it), with the part there.
    fn plan_part_under(
        &self,
        point: axcenity_render::glam::Vec3,
    ) -> Option<(InstanceId, InstanceId)> {
        let ray = axcenity_scene::Ray {
            origin: point + axcenity_render::glam::Vec3::Y * 0.5,
            direction: axcenity_render::glam::Vec3::NEG_Y,
        };
        let hit = axcenity_scene::pick_hit(&self.world, ray, None)?;
        let plan = crate::viewport::floor_plan::editing(&self.world, Some(hit.part))?;
        Some((plan, hit.part))
    }

    fn plan_under(&self, point: axcenity_render::glam::Vec3) -> Option<InstanceId> {
        self.plan_part_under(point).map(|(plan, _)| plan)
    }

    /// The Lights menu's or search's lamp: selects its floor plan and picks
    /// the tool that makes it, so the next click places it; with no floor
    /// plan, says so.
    pub(crate) fn place_lamp(&mut self, lamp: Lamp) {
        if self.playing() {
            return;
        }
        let Some(plan) = self.plan_for_lamp() else {
            self.output.warning(tr(NO_PLAN));
            return;
        };
        if self.floor_plan_editing() != Some(plan) {
            self.select_from_viewport(Some(plan));
        }
        let pick = lamp.pick();
        if !self.plan_armed(pick) {
            self.arm_plan(pick);
        }
    }

    /// After a light lands on a floor plan's roof: offers to hang a ceiling
    /// lamp in a room instead (the light is taken away if so).
    pub(crate) fn offer_ceiling_lamp(
        &mut self,
        light: InstanceId,
        at: axcenity_render::glam::Vec3,
    ) {
        let Some((plan, part)) = self.plan_part_under(at) else {
            return;
        };
        // A part of a roof (its tiles, ridge or gables, under a PlanRoof),
        // or the roof the plan builds over its walls.
        let on_roof = std::iter::successors(Some(part), |&id| self.world.get(id)?.parent())
            .take_while(|&id| id != plan)
            .filter_map(|id| self.world.get(id))
            .any(|piece| piece.class() == ClassName::PlanRoof || piece.name().starts_with("Roof"));
        if !on_roof || self.toasts.offer.is_some() {
            return;
        }
        let plan = self.house_of(plan);
        let house = self
            .world
            .get(plan)
            .map_or("", |plan| plan.name())
            .to_owned();
        self.toasts.offer = Some(crate::toast::Offer {
            action: crate::toast::OfferAction::CeilingLamp { light, plan },
            text: axcenity_locale::tr_args(
                "The light is on the roof of {house}. To light a room, hang a ceiling light in it instead.",
                &[("house", &house)],
            ),
            button: tr("Ceiling Light").to_owned(),
            decline: Some(tr("Keep it on the roof").to_owned()),
        });
    }

    /// The roof offer's button: the light goes, and the Ceiling Light tool
    /// waits for a click in a room of that plan.
    pub(crate) fn take_ceiling_lamp_offer(&mut self, light: InstanceId, plan: InstanceId) {
        self.toasts.offer = None;
        if self
            .world
            .get(light)
            .and_then(|light| light.parent())
            .is_some()
        {
            self.delete(light);
        }
        if self.tool == Tool::Lighting {
            self.tool = Tool::Select;
        }
        if self.world.get(plan).is_some() {
            self.select_from_viewport(Some(plan));
            self.place_lamp(Lamp::Ceiling);
        }
    }

    /// The Lights menu's lamp rows, under the lights; what was clicked.
    pub(crate) fn lamp_rows(&self, ui: &mut egui::Ui) -> Option<Lamp> {
        let plan = self.plan_for_lamp().is_some();
        ui.separator();
        ui.weak(tr("In a building:"));
        let mut asked = None;
        for lamp in Lamp::ALL {
            let row = ui
                .add_enabled_ui(plan, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                        lamp.draw(ui.painter(), rect);
                        ui.vertical(|ui| {
                            ui.strong(tr(lamp.label()));
                            ui.weak(tr(lamp.about()));
                        });
                    })
                    .response
                })
                .inner;
            let sense = if plan {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let row = ui.interact(row.rect, row.id.with("lamp"), sense);
            let row = if plan {
                row.on_hover_text(tr(lamp.hint()))
            } else {
                row.on_hover_text(tr(NO_PLAN))
            };
            if plan && row.hovered() {
                ui.painter().rect_stroke(
                    row.rect.expand(2.0),
                    3.0,
                    egui::Stroke::new(1.0_f32, theme::palette(ui.ctx()).accent),
                    egui::StrokeKind::Outside,
                );
            }
            if row.clicked() {
                asked = Some(lamp);
                ui.close();
            }
        }
        asked
    }
}
