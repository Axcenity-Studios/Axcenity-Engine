//! Bay windows in the Floor Plan panel's Doors & Windows step: the kind
//! the Bay Window tool stands out from a wall (an angled bay, a box bay or
//! a bow window), and the selected bays' kind, switched in one undo step.
//! Their size, base and roof are in Properties. A new bay is made as the
//! house's windows, trim and roof are (`MatchHouseWindows`,
//! `MatchHouseRoof`), so it looks right with no settings.

use axcenity_core::EnumItem;
use axcenity_procedural::floor_plan::{BayShape, Plan};
use egui::{Color32, Painter, Rect, Stroke, pos2};

use super::floor_plan_panel::{options, selection_title};
use super::option_pictures::{CARD_WIDTH, INK, PICTURE, TRIM, TRIM_SHADE, WALL, card};
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

/// What the panel asked for the selected bays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BayAsk {
    Kind(BayShape),
}

/// A kind's name, on its card and as a new bay's name.
pub(crate) fn kind_label(kind: BayShape) -> &'static str {
    match kind {
        BayShape::Angled => "Angled Bay",
        BayShape::Box => "Box Bay",
        BayShape::Bow => "Bow Window",
    }
}

pub(crate) fn kind_tip(kind: BayShape) -> &'static str {
    match kind {
        BayShape::Angled => {
            "Three windows standing out from the wall, the sides at 45°, down to the ground, under a small hipped roof."
        }
        BayShape::Box => {
            "A square-sided bay down to the ground, its wide front split into sashes, under a small hipped roof."
        }
        BayShape::Bow => {
            "Five windows on a gentle curve, hung off the wall on brackets, under a small hipped roof."
        }
    }
}

/// What a new bay of `kind` starts with, past its wall and place: its
/// shape, and the size and base that suit it.
pub(crate) fn kind_properties(kind: BayShape) -> Vec<(&'static str, Value)> {
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    let mut out = vec![("Shape", item("PlanBayShape", kind.name()))];
    if kind == BayShape::Bow {
        out.push(("Width", Value::Number(12.0)));
        out.push(("Depth", Value::Number(1.6)));
        out.push(("Base", item("PlanBayBase", "Brackets")));
    }
    out
}

impl EditorApp {
    /// The Doors & Windows step's bay options for `plan`: the kind the Bay
    /// Window tool stands out from a wall while it's picked, and the
    /// selected bays' kind.
    pub(super) fn bay_options(&mut self, ui: &mut egui::Ui, plan: InstanceId) -> Option<BayAsk> {
        if self.viewport.plan.tool == PlanTool::Bay {
            let input = &mut self.viewport.plan;
            options(ui, "New bay window", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, kind) in BayShape::ALL.into_iter().enumerate() {
                        if kind_button(ui, input.bay_kind == index, kind)
                            .tip(kind_tip(kind))
                            .clicked()
                        {
                            input.bay_kind = index;
                        }
                    }
                });
            });
        }
        let read = Plan::of(&self.world, plan)?;
        let chosen: Vec<_> = read
            .bays
            .iter()
            .filter(|bay| self.selection.contains(&bay.id))
            .collect();
        let first = chosen.first()?;
        let ids: Vec<InstanceId> = chosen.iter().map(|b| b.id).collect();
        let title = selection_title(kind_label(first.shape), &ids, &self.world);
        let mut ask = None;
        options(ui, &title, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in BayShape::ALL {
                    let on = chosen.iter().all(|b| b.shape == kind);
                    if kind_button(ui, on, kind).tip(kind_tip(kind)).clicked() && !on {
                        ask = Some(BayAsk::Kind(kind));
                    }
                }
            });
        });
        ask
    }

    /// Does what the panel asked for the selected bays, one undo step.
    pub(super) fn do_bay_ask(&mut self, ask: BayAsk) {
        let BayAsk::Kind(kind) = ask;
        let ids: Vec<InstanceId> = self
            .selection
            .iter()
            .copied()
            .filter(|&id| self.world.get(id).map(|i| i.class()) == Some(ClassName::PlanBay))
            .collect();
        if ids.is_empty() {
            return;
        }
        let value = Value::EnumItem(EnumItem {
            enum_name: "PlanBayShape".to_owned(),
            item: kind.name().to_owned(),
        });
        let edits = ids
            .iter()
            .map(|&id| (id, vec![Edit::Property("Shape", value.clone())]))
            .collect();
        self.change_many(
            Field::Property("Shape"),
            format!("Make {}", kind_label(kind)),
            edits,
        );
        self.history.seal();
        self.generate_frame();
    }
}

/// A kind's card: a small picture of it on a wall.
fn kind_button(ui: &mut egui::Ui, on: bool, kind: BayShape) -> egui::Response {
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

const GLASS: Color32 = Color32::from_rgb(120, 150, 176);
const ROOF: Color32 = Color32::from_rgb(92, 88, 92);

/// `kind` seen from the front on its wall, the ground at the card's
/// bottom: its windows, its roof and what it stands on.
pub(crate) fn draw_kind(painter: &Painter, rect: Rect, kind: BayShape) {
    let ground = rect.max.y - rect.height() * 0.1;
    painter.rect_filled(
        Rect::from_min_max(rect.min, pos2(rect.max.x, ground)),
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
    // The faces across, as seen: their left edges' x (0..1 of the card),
    // the last the right end.
    let (edges, bottom, top): (&[f32], f32, f32) = match kind {
        BayShape::Angled => (&[0.16, 0.27, 0.73, 0.84], 0.9, 0.3),
        BayShape::Box => (&[0.18, 0.21, 0.79, 0.82], 0.9, 0.3),
        BayShape::Bow => (&[0.1, 0.22, 0.38, 0.62, 0.78, 0.9], 0.62, 0.22),
    };
    let (left, right) = (edges[0], edges[edges.len() - 1]);
    let sill = if kind == BayShape::Bow { bottom } else { 0.66 };
    // Its body under the sill, and its roof over the faces.
    painter.rect(
        Rect::from_min_max(at(left, sill), at(right, bottom)),
        0.0,
        TRIM,
        line,
        egui::StrokeKind::Inside,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            at(left - 0.04, top),
            at(right + 0.04, top),
            at(right - 0.08, top - 0.14),
            at(left + 0.08, top - 0.14),
        ],
        ROOF,
        line,
    ));
    for pair in edges.windows(2) {
        let face = Rect::from_min_max(at(pair[0], top), at(pair[1], sill));
        painter.rect(face, 0.0, TRIM, line, egui::StrokeKind::Inside);
        if face.width() > 4.0 {
            let glass = face.shrink(face.width().min(face.height()) * 0.14);
            painter.rect_filled(glass, 0.0, GLASS);
        }
    }
    painter.line_segment(
        [at(left - 0.03, sill), at(right + 0.03, sill)],
        Stroke::new(2.0, TRIM_SHADE),
    );
    if kind == BayShape::Bow {
        // Two brackets under it.
        for x in [0.3, 0.7] {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(x - 0.03, bottom),
                    at(x + 0.03, bottom),
                    at(x, bottom + 0.16),
                ],
                TRIM,
                line,
            ));
        }
    }
}
