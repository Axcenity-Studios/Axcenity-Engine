//! Ceiling lights in the Floor Plan panel's Doors & Windows step: the
//! kind the Ceiling Light tool hangs (a flush light or a pendant), and the
//! selected lights' kind, switched in one undo step. Their switch,
//! brightness, warmth and a pendant's drop are in Properties.

use axcenity_core::EnumItem;
use axcenity_procedural::floor_plan::{CeilingKind, Plan};
use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2, vec2};

use super::floor_plan_panel::{options, selection_title};
use super::option_pictures::{CARD_WIDTH, INK, PICTURE, card};
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

/// What the panel asked for the selected ceiling lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CeilingAsk {
    Kind(CeilingKind),
}

/// A kind's name, on its card and as a new light's name.
pub(crate) fn kind_label(kind: CeilingKind) -> &'static str {
    match kind {
        CeilingKind::Flush => "Flush Light",
        CeilingKind::Pendant => "Pendant Light",
    }
}

pub(crate) fn kind_tip(kind: CeilingKind) -> &'static str {
    match kind {
        CeilingKind::Flush => {
            "A drum 33 cm across against the ceiling, a frosted diffuser glowing between two black bands, shining a warm light from dusk to dawn."
        }
        CeilingKind::Pendant => {
            "A wide black bowl shade on a brass rod, white inside, an Edison bulb in it throwing a pool of warm light down from dusk to dawn."
        }
    }
}

impl EditorApp {
    /// The Doors & Windows step's ceiling light options for `plan`: the
    /// kind the Ceiling Light tool hangs while it's picked, and the
    /// selected lights' kind.
    pub(super) fn ceiling_light_options(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
    ) -> Option<CeilingAsk> {
        if self.viewport.plan.tool == PlanTool::CeilingLight {
            let input = &mut self.viewport.plan;
            options(ui, "New ceiling light", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, kind) in CeilingKind::ALL.into_iter().enumerate() {
                        if kind_button(ui, input.ceiling_kind == index, kind)
                            .tip(kind_tip(kind))
                            .clicked()
                        {
                            input.ceiling_kind = index;
                        }
                    }
                });
            });
        }
        let read = Plan::of(&self.world, plan)?;
        let chosen: Vec<_> = read
            .ceiling_lights
            .iter()
            .filter(|light| self.selection.contains(&light.id))
            .collect();
        let first = chosen.first()?;
        let ids: Vec<InstanceId> = chosen.iter().map(|l| l.id).collect();
        let title = selection_title(kind_label(first.kind), &ids, &self.world);
        let mut ask = None;
        options(ui, &title, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in CeilingKind::ALL {
                    let on = chosen.iter().all(|l| l.kind == kind);
                    if kind_button(ui, on, kind).tip(kind_tip(kind)).clicked() && !on {
                        ask = Some(CeilingAsk::Kind(kind));
                    }
                }
            });
        });
        ask
    }

    /// Does what the panel asked for the selected ceiling lights, one undo
    /// step.
    pub(super) fn do_ceiling_ask(&mut self, ask: CeilingAsk) {
        let CeilingAsk::Kind(kind) = ask;
        let ids: Vec<InstanceId> = self
            .selection
            .iter()
            .copied()
            .filter(|&id| {
                self.world.get(id).map(|i| i.class()) == Some(ClassName::PlanCeilingLight)
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        let value = Value::EnumItem(EnumItem {
            enum_name: "PlanCeilingLightKind".to_owned(),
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

/// A kind's card: a small picture of it under a ceiling.
fn kind_button(ui: &mut egui::Ui, on: bool, kind: CeilingKind) -> egui::Response {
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

const CEILING: Color32 = Color32::from_rgb(236, 234, 228);
const ROOM: Color32 = Color32::from_rgb(92, 96, 104);
const GLOW: Color32 = Color32::from_rgb(255, 230, 180);
const POOL: Color32 = Color32::from_rgba_premultiplied(120, 100, 60, 90);
const BRASS: Color32 = Color32::from_rgb(196, 150, 78);

/// `kind` hanging from a ceiling across the card's top, its warm light
/// falling into the room under it.
pub(crate) fn draw_kind(painter: &Painter, rect: Rect, kind: CeilingKind) {
    let ceiling = rect.min.y + rect.height() * 0.16;
    painter.rect_filled(rect, 2.0, ROOM);
    painter.rect_filled(
        Rect::from_min_max(rect.min, pos2(rect.max.x, ceiling)),
        2.0,
        CEILING,
    );
    let at = |x: f32, y: f32| -> Pos2 {
        pos2(
            rect.min.x + rect.width() * x,
            rect.min.y + rect.height() * y,
        )
    };
    match kind {
        CeilingKind::Flush => {
            // Its light spreading down from it, the diffuser and its bands.
            painter.add(egui::Shape::convex_polygon(
                vec![at(0.34, 0.3), at(0.66, 0.3), at(0.95, 1.0), at(0.05, 1.0)],
                POOL,
                Stroke::NONE,
            ));
            let drum = Rect::from_min_max(at(0.3, 0.16), at(0.7, 0.28));
            painter.rect_filled(drum, 0.0, GLOW);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(0.31, 0.28),
                    at(0.69, 0.28),
                    at(0.62, 0.33),
                    at(0.38, 0.33),
                ],
                GLOW,
                Stroke::NONE,
            ));
            for (top, foot) in [(0.16, 0.2), (0.235, 0.28)] {
                painter.rect_filled(Rect::from_min_max(at(0.29, top), at(0.71, foot)), 0.0, INK);
            }
        }
        CeilingKind::Pendant => {
            // The pool of light under the bowl, the rod, collar and band.
            painter.add(egui::Shape::convex_polygon(
                vec![at(0.28, 0.62), at(0.72, 0.62), at(0.9, 1.0), at(0.1, 1.0)],
                POOL,
                Stroke::NONE,
            ));
            painter.line_segment([at(0.5, 0.16), at(0.5, 0.42)], Stroke::new(2.0, BRASS));
            painter.circle_filled(at(0.5, 0.44), rect.height() * 0.045, INK);
            painter.rect_filled(
                Rect::from_center_size(at(0.5, 0.49), vec2(rect.width() * 0.08, 3.0)),
                0.0,
                BRASS,
            );
            let bowl: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 12.0;
                    at(0.5 - 0.22 * a.cos(), 0.62 - 0.12 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(bowl, INK, Stroke::NONE));
            painter.line_segment([at(0.29, 0.62), at(0.71, 0.62)], Stroke::new(1.5, GLOW));
            painter.circle_filled(at(0.5, 0.6), rect.height() * 0.035, GLOW);
        }
    }
}
