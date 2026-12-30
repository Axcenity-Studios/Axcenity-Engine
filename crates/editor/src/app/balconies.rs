//! Balconies in the Floor Plan panel's Doors & Windows step: the kind the
//! Balcony tool puts in front of a door (a slab, a deck on brackets or a
//! Juliet rail), and the selected balconies' kind, switched in one undo
//! step. A click on an upper floor's door is the ordinary case: the
//! balcony stands in front of its middle, a little wider than it. Its
//! size, railing and look are in Properties.

use axcenity_core::EnumItem;
use axcenity_procedural::floor_plan::{BalconyKind, Plan};
use egui::{Color32, Painter, Rect, Stroke, pos2};

use super::floor_plan_panel::{options, selection_title};
use super::option_pictures::{CARD_WIDTH, INK, PICTURE, TRIM, WALL, card};
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

/// How much wider than its door a new slab or deck is, each side.
pub(crate) const PAST_DOOR: f32 = 1.0;

/// What the panel asked for the selected balconies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BalconyAsk {
    Kind(BalconyKind),
}

/// A kind's name, on its card and as a new balcony's name.
pub(crate) fn kind_label(kind: BalconyKind) -> &'static str {
    match kind {
        BalconyKind::Slab => "Slab Balcony",
        BalconyKind::Brackets => "Bracket Balcony",
        BalconyKind::Juliet => "Juliet Balcony",
    }
}

pub(crate) fn kind_tip(kind: BalconyKind) -> &'static str {
    match kind {
        BalconyKind::Slab => {
            "A thin concrete slab standing out from the floor, railed round its three open sides."
        }
        BalconyKind::Brackets => {
            "Wood boards on a steel frame, hung off the wall on welded brackets, railed round."
        }
        BalconyKind::Juliet => "No floor: a rail fixed across the door, in its opening.",
    }
}

/// What a new balcony of `kind` in front of a door `width` wide starts
/// with, past its wall and place.
pub(crate) fn kind_properties(kind: BalconyKind, width: Option<f32>) -> Vec<(&'static str, Value)> {
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    let mut out = vec![("Kind", item("PlanBalconyKind", kind.name()))];
    let past = if kind == BalconyKind::Juliet {
        0.0
    } else {
        PAST_DOOR
    };
    if let Some(width) = width {
        out.push(("Width", Value::Number(f64::from(width + 2.0 * past))));
    }
    match kind {
        BalconyKind::Slab => {}
        BalconyKind::Brackets => out.push(("Depth", Value::Number(3.5))),
        BalconyKind::Juliet => out.push(("Depth", Value::Number(1.0))),
    }
    out
}

impl EditorApp {
    /// The Doors & Windows step's balcony options for `plan`: the kind the
    /// Balcony tool puts in front of a door while it's picked, and the
    /// selected balconies' kind.
    pub(super) fn balcony_options(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
    ) -> Option<BalconyAsk> {
        if self.viewport.plan.tool == PlanTool::Balcony {
            let input = &mut self.viewport.plan;
            options(ui, "New balcony", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, kind) in BalconyKind::ALL.into_iter().enumerate() {
                        if kind_button(ui, input.balcony_kind == index, kind)
                            .tip(kind_tip(kind))
                            .clicked()
                        {
                            input.balcony_kind = index;
                        }
                    }
                });
            });
        }
        let read = Plan::of(&self.world, plan)?;
        let chosen: Vec<_> = read
            .balconies
            .iter()
            .filter(|b| self.selection.contains(&b.id))
            .collect();
        let first = chosen.first()?;
        let ids: Vec<InstanceId> = chosen.iter().map(|b| b.id).collect();
        let title = selection_title(kind_label(first.kind), &ids, &self.world);
        let mut ask = None;
        options(ui, &title, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in BalconyKind::ALL {
                    let on = chosen.iter().all(|b| b.kind == kind);
                    if kind_button(ui, on, kind).tip(kind_tip(kind)).clicked() && !on {
                        ask = Some(BalconyAsk::Kind(kind));
                    }
                }
            });
        });
        ask
    }

    /// Does what the panel asked for the selected balconies, one undo step.
    pub(super) fn do_balcony_ask(&mut self, ask: BalconyAsk) {
        let BalconyAsk::Kind(kind) = ask;
        let ids: Vec<InstanceId> = self
            .selection
            .iter()
            .copied()
            .filter(|&id| self.world.get(id).map(|i| i.class()) == Some(ClassName::PlanBalcony))
            .collect();
        if ids.is_empty() {
            return;
        }
        let value = Value::EnumItem(EnumItem {
            enum_name: "PlanBalconyKind".to_owned(),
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

/// A kind's card: a small picture of it in front of a door.
fn kind_button(ui: &mut egui::Ui, on: bool, kind: BalconyKind) -> egui::Response {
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

const DOOR: Color32 = Color32::from_rgb(120, 150, 176);
const SLAB: Color32 = Color32::from_rgb(200, 198, 190);
const BOARDS: Color32 = Color32::from_rgb(140, 100, 70);
const METAL: Color32 = Color32::from_rgb(36, 36, 40);

/// `kind` seen from the front, in front of a glazed door on a wall: its
/// floor, what holds it up and its railing.
pub(crate) fn draw_kind(painter: &Painter, rect: Rect, kind: BalconyKind) {
    painter.rect_filled(rect, 2.0, WALL);
    let at = |x: f32, y: f32| {
        pos2(
            rect.min.x + rect.width() * x,
            rect.min.y + rect.height() * y,
        )
    };
    let line = Stroke::new(1.0, INK);
    // The door, its foot the balcony's floor.
    let floor = 0.66;
    painter.rect(
        Rect::from_min_max(at(0.36, 0.14), at(0.64, floor)),
        0.0,
        TRIM,
        line,
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_max(at(0.39, 0.18), at(0.61, floor - 0.02)),
        0.0,
        DOOR,
    );
    let (left, right) = match kind {
        BalconyKind::Juliet => (0.37, 0.63),
        _ => (0.16, 0.84),
    };
    let metal = Stroke::new(1.5, METAL);
    match kind {
        BalconyKind::Slab => {
            painter.rect(
                Rect::from_min_max(at(left, floor), at(right, floor + 0.06)),
                0.0,
                SLAB,
                line,
                egui::StrokeKind::Inside,
            );
        }
        BalconyKind::Brackets => {
            painter.rect(
                Rect::from_min_max(at(left, floor), at(right, floor + 0.05)),
                0.0,
                BOARDS,
                Stroke::new(1.0, METAL),
                egui::StrokeKind::Inside,
            );
            // Two welded brackets under it, seen from the front.
            for x in [0.26, 0.74] {
                painter.line_segment([at(x, floor + 0.05), at(x, floor + 0.2)], metal);
            }
        }
        BalconyKind::Juliet => {}
    }
    // The railing: its top rail and posts, pickets between.
    let top = floor - 0.24;
    painter.line_segment([at(left, top), at(right, top)], Stroke::new(2.0, METAL));
    let pickets = if kind == BalconyKind::Juliet { 5 } else { 11 };
    for k in 0..=pickets {
        let x = left + (right - left) * k as f32 / pickets as f32;
        painter.line_segment([at(x, top), at(x, floor)], metal);
    }
}
