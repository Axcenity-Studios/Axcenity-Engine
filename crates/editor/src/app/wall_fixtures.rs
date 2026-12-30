//! Wall fixtures in the Floor Plan panel's Doors & Windows step: the
//! kind the Wall Fixture tool puts on a wall (an electric meter, a hose
//! tap, a dryer vent or an air conditioner's outdoor unit), and the
//! selected fixtures' kind, switched in one undo step. Their height,
//! color and side are in Properties.

use axcenity_core::EnumItem;
use axcenity_procedural::floor_plan::{FixtureKind, Plan};
use egui::{Color32, Painter, Rect, Stroke, pos2, vec2};

use super::floor_plan_panel::{options, selection_title};
use super::option_pictures::{CARD_WIDTH, HOLE, INK, PICTURE, TRIM, TRIM_SHADE, WALL, card};
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

/// What the panel asked for the selected fixtures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FixtureAsk {
    Kind(FixtureKind),
}

/// A kind's name, on its card and as a new fixture's name.
pub(crate) fn kind_label(kind: FixtureKind) -> &'static str {
    match kind {
        FixtureKind::ElectricMeter => "Electric Meter",
        FixtureKind::HoseTap => "Hose Tap",
        FixtureKind::DryerVent => "Dryer Vent",
        FixtureKind::AirConditioner => "Air Conditioner",
        FixtureKind::WallLantern => "Wall Lantern",
        FixtureKind::WallSconce => "Wall Sconce",
    }
}

/// The name the floor plan's pill and status line give `tool`: the Wall
/// Fixture tool goes by the lamp it puts up while a lamp is picked
/// (`FixtureKind::ALL[fixture_kind]`), the name the Lights menu and the new
/// lamp have.
pub(crate) fn tool_name(tool: PlanTool, fixture_kind: usize) -> &'static str {
    match FixtureKind::ALL.get(fixture_kind) {
        Some(&kind) if tool == PlanTool::Fixture && kind.is_lamp() => kind_label(kind),
        _ => tool.label(),
    }
}

pub(crate) fn kind_tip(kind: FixtureKind) -> &'static str {
    match kind {
        FixtureKind::ElectricMeter => {
            "A round glass meter on its grey socket box, 1.5 m up, with its conduit down into the ground."
        }
        FixtureKind::HoseTap => "A brass frost-free tap with a red wheel, 45 cm up.",
        FixtureKind::DryerVent => "A louvred vent hood with three flaps, 45 cm up.",
        FixtureKind::AirConditioner => {
            "An air conditioner's outdoor unit on a pad 30 cm out from the wall, its pipes running in, with a disconnect box on the wall beside it."
        }
        FixtureKind::WallLantern => {
            "A black coach lantern 1.75 m up, its bulb shining a warm light from dusk to dawn."
        }
        FixtureKind::WallSconce => {
            "An up-and-down cylinder 1.75 m up, washing the wall above and below it with warm light from dusk to dawn."
        }
    }
}

impl EditorApp {
    /// The Doors & Windows step's fixture options for `plan`: the kind the
    /// Wall Fixture tool puts on a wall while it's picked, and the
    /// selected fixtures' kind.
    pub(super) fn fixture_options(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
    ) -> Option<FixtureAsk> {
        if self.viewport.plan.tool == PlanTool::Fixture {
            let input = &mut self.viewport.plan;
            options(ui, "New fixture", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, kind) in FixtureKind::ALL.into_iter().enumerate() {
                        if kind_button(ui, input.fixture_kind == index, kind)
                            .tip(kind_tip(kind))
                            .clicked()
                        {
                            input.fixture_kind = index;
                        }
                    }
                });
            });
        }
        let read = Plan::of(&self.world, plan)?;
        let chosen: Vec<_> = read
            .fixtures
            .iter()
            .filter(|fixture| self.selection.contains(&fixture.id))
            .collect();
        let first = chosen.first()?;
        let ids: Vec<InstanceId> = chosen.iter().map(|f| f.id).collect();
        let title = selection_title(kind_label(first.kind), &ids, &self.world);
        let mut ask = None;
        options(ui, &title, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in FixtureKind::ALL {
                    let on = chosen.iter().all(|f| f.kind == kind);
                    if kind_button(ui, on, kind).tip(kind_tip(kind)).clicked() && !on {
                        ask = Some(FixtureAsk::Kind(kind));
                    }
                }
            });
        });
        ask
    }

    /// Does what the panel asked for the selected fixtures, one undo step.
    pub(super) fn do_fixture_ask(&mut self, ask: FixtureAsk) {
        let FixtureAsk::Kind(kind) = ask;
        let ids: Vec<InstanceId> = self
            .selection
            .iter()
            .copied()
            .filter(|&id| self.world.get(id).map(|i| i.class()) == Some(ClassName::PlanFixture))
            .collect();
        if ids.is_empty() {
            return;
        }
        let value = Value::EnumItem(EnumItem {
            enum_name: "PlanFixtureKind".to_owned(),
            item: kind.name().to_owned(),
        });
        let edits = ids
            .iter()
            .map(|&id| (id, vec![Edit::Property("Kind", value.clone())]))
            .collect();
        self.change_many(
            Field::Property("Kind"),
            format!("Make {}", kind_label(kind)),
            edits,
        );
        self.history.seal();
        self.generate_frame();
    }
}

/// A kind's card: a small picture of it on a wall.
fn kind_button(ui: &mut egui::Ui, on: bool, kind: FixtureKind) -> egui::Response {
    card(
        ui,
        on,
        kind_label(kind),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            draw_kind(painter, rect, kind);
        },
    )
}

const BRICK: Color32 = Color32::from_rgb(150, 82, 64);
const GREY: Color32 = Color32::from_rgb(190, 192, 190);
const BRASS: Color32 = Color32::from_rgb(196, 150, 78);
const RED: Color32 = Color32::from_rgb(170, 36, 28);

/// `kind` on a brick wall, its foot on the ground at the card's bottom.
pub(crate) fn draw_kind(painter: &Painter, rect: Rect, kind: FixtureKind) {
    let ground = rect.max.y - rect.height() * 0.14;
    painter.rect_filled(
        Rect::from_min_max(rect.min, pos2(rect.max.x, ground)),
        2.0,
        BRICK,
    );
    painter.rect_filled(
        Rect::from_min_max(pos2(rect.min.x, ground), rect.max),
        2.0,
        WALL,
    );
    let at = |x: f32, y: f32| {
        pos2(
            rect.min.x + rect.width() * x,
            rect.min.y + rect.height() * y,
        )
    };
    let line = Stroke::new(1.0, INK);
    match kind {
        FixtureKind::ElectricMeter => {
            // The conduit, the box and the round glass meter.
            painter.line_segment([at(0.5, 0.7), at(0.5, 0.86)], Stroke::new(3.0, GREY));
            let body = Rect::from_min_max(at(0.36, 0.14), at(0.64, 0.7));
            painter.rect(body, 1.5, GREY, line, egui::StrokeKind::Inside);
            painter.circle(at(0.5, 0.38), rect.height() * 0.16, TRIM, line);
            painter.rect_filled(
                Rect::from_center_size(at(0.5, 0.34), vec2(rect.width() * 0.12, 3.0)),
                0.0,
                INK,
            );
        }
        FixtureKind::HoseTap => {
            painter.rect_filled(
                Rect::from_min_max(at(0.42, 0.47), at(0.6, 0.57)),
                1.0,
                BRASS,
            );
            painter.line_segment([at(0.58, 0.56), at(0.64, 0.68)], Stroke::new(4.0, BRASS));
            painter.circle(at(0.5, 0.42), rect.height() * 0.11, RED, line);
            painter.circle_filled(at(0.5, 0.42), 1.5, INK);
        }
        FixtureKind::DryerVent => {
            let flange = Rect::from_center_size(
                at(0.5, 0.6),
                vec2(rect.height() * 0.42, rect.height() * 0.42),
            );
            painter.rect(flange, 1.5, TRIM, line, egui::StrokeKind::Inside);
            let inner = flange.shrink(flange.width() * 0.16);
            painter.rect_filled(inner, 0.0, HOLE);
            for k in 0..3 {
                let top = inner.min.y + inner.height() * k as f32 / 3.0;
                painter.rect_filled(
                    Rect::from_min_max(
                        pos2(inner.min.x, top),
                        pos2(inner.max.x, top + inner.height() / 3.0 - 1.0),
                    ),
                    1.0,
                    TRIM_SHADE,
                );
            }
        }
        FixtureKind::AirConditioner => {
            // The unit on its pad, its fan grille and the box on the wall.
            painter.rect_filled(
                Rect::from_min_max(at(0.14, 0.82), at(0.7, 0.88)),
                0.0,
                TRIM_SHADE,
            );
            let unit = Rect::from_min_max(at(0.18, 0.4), at(0.66, 0.82));
            painter.rect(unit, 1.0, GREY, line, egui::StrokeKind::Inside);
            for k in 1..8 {
                let y = unit.min.y + unit.height() * k as f32 / 8.0;
                painter.line_segment(
                    [pos2(unit.min.x + 3.0, y), pos2(unit.max.x - 3.0, y)],
                    Stroke::new(0.8, INK),
                );
            }
            painter.rect(
                Rect::from_min_max(at(0.76, 0.2), at(0.88, 0.4)),
                1.0,
                GREY,
                line,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([at(0.82, 0.4), at(0.66, 0.6)], Stroke::new(1.2, INK));
        }
        FixtureKind::WallLantern => {
            // Its plate and arm, the cage round a glowing bulb, its cap.
            painter.rect_filled(Rect::from_min_max(at(0.3, 0.12), at(0.36, 0.62)), 1.0, INK);
            painter.line_segment([at(0.36, 0.18), at(0.52, 0.18)], Stroke::new(2.0, INK));
            painter.line_segment([at(0.36, 0.36), at(0.52, 0.2)], Stroke::new(1.2, INK));
            let cage = Rect::from_min_max(at(0.42, 0.26), at(0.62, 0.6));
            painter.rect_filled(cage, 0.0, Color32::from_rgb(255, 214, 140));
            painter.circle_filled(
                cage.center(),
                rect.height() * 0.05,
                Color32::from_rgb(255, 246, 220),
            );
            painter.rect_stroke(cage, 0.0, Stroke::new(1.5, INK), egui::StrokeKind::Inside);
            painter.line_segment([at(0.52, 0.26), at(0.52, 0.6)], Stroke::new(1.0, INK));
            painter.add(egui::Shape::convex_polygon(
                vec![at(0.4, 0.27), at(0.64, 0.27), at(0.56, 0.2), at(0.48, 0.2)],
                INK,
                Stroke::NONE,
            ));
            painter.rect_filled(Rect::from_min_max(at(0.4, 0.6), at(0.64, 0.64)), 0.0, INK);
        }
        FixtureKind::WallSconce => {
            // Warm light fanning up and down the wall from the cylinder.
            let glow = Color32::from_rgba_unmultiplied(255, 210, 130, 90);
            for (tip, end) in [(0.22, 0.02), (0.58, 0.8)] {
                painter.add(egui::Shape::convex_polygon(
                    vec![at(0.44, tip), at(0.56, tip), at(0.7, end), at(0.3, end)],
                    glow,
                    Stroke::NONE,
                ));
            }
            painter.rect_filled(Rect::from_min_max(at(0.43, 0.22), at(0.57, 0.58)), 2.0, INK);
            for y in [0.22, 0.58] {
                painter.rect_filled(
                    Rect::from_center_size(at(0.5, y), vec2(rect.width() * 0.12, 2.0)),
                    1.0,
                    Color32::from_rgb(255, 214, 140),
                );
            }
        }
    }
}
