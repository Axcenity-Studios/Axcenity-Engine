//! Heads and sills in the Floor Plan panel (world building): a row of
//! pictures of what goes over the selected doors and windows outside (a
//! soldier course, a flat arch, a stone lintel, a keystone, a crown, a
//! pediment, or what matches the wall), and one of what a window stands
//! on (a wood ledge, a stone or brick sill). A head chosen that has no
//! room under the wall's top says so. Each pick is one undo step.

use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{Opening, OpeningHead, OpeningKind, OpeningSill, Plan};
use egui::{Color32, Painter, Rect, Shape, Stroke, pos2, vec2};

/// Points across and up a picture, and across a card.
const PICTURE: egui::Vec2 = vec2(44.0, 44.0);
const CARD_WIDTH: f32 = 64.0;

const BRICK: Color32 = Color32::from_rgb(152, 78, 58);
const BRICK_LIGHT: Color32 = Color32::from_rgb(178, 98, 74);
const STONE: Color32 = Color32::from_rgb(206, 200, 186);

impl EditorApp {
    /// The head and sill rows for `openings` (the selected ones): doors
    /// and windows, which take a head; windows, which take a sill.
    pub(super) fn opening_surround_rows(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let heads: Vec<Opening> = openings
            .iter()
            .filter(|o| o.kind != OpeningKind::Opening && o.model.is_none())
            .cloned()
            .collect();
        if heads.is_empty() {
            return;
        }
        let windows: Vec<Opening> = heads
            .iter()
            .filter(|o| o.kind == OpeningKind::Window)
            .cloned()
            .collect();
        let mut head_pick = None;
        let mut sill_pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Head");
            for head in OpeningHead::ALL {
                let on = heads.iter().all(|o| o.head_style == head);
                if head_button(ui, on, head).tip(head.tip()).clicked() {
                    head_pick = Some(head);
                }
            }
        });
        // A head chosen by hand that's left off: it would stand past the
        // wall's top.
        let left_off = heads.iter().any(|o| {
            !matches!(o.head_style, OpeningHead::Auto | OpeningHead::None)
                && self
                    .surround_of(o)
                    .is_some_and(|(head, _)| head == OpeningHead::None)
        });
        if left_off {
            ui.label(
                egui::RichText::new(
                    "There's no room for this head under the wall's top (or over an arch): lower the opening, or raise the wall.",
                )
                .small()
                .color(crate::theme::palette(ui.ctx()).text_weak),
            );
        }
        if !windows.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Sill");
                for sill in OpeningSill::ALL {
                    let on = windows.iter().all(|o| o.sill_style == sill);
                    if sill_button(ui, on, sill).tip(sill.tip()).clicked() {
                        sill_pick = Some(sill);
                    }
                }
            });
        }
        if let Some(head) = head_pick {
            self.set_opening_heads(&heads, head);
        }
        if let Some(sill) = sill_pick {
            self.set_opening_sills(&windows, sill);
        }
    }

    /// `opening`'s head and sill as made.
    fn surround_of(&self, opening: &Opening) -> Option<(OpeningHead, OpeningSill)> {
        crate::viewport::floor_plan::editing(&self.world, Some(opening.id))
            .and_then(|plan| Plan::of(&self.world, plan))
            .and_then(|plan| plan.hole(opening))
            .map(|hole| (hole.surround.head, hole.surround.sill))
    }

    /// Gives `openings` the head `head`, as one undo step.
    pub(super) fn set_opening_heads(&mut self, openings: &[Opening], head: OpeningHead) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .filter(|o| o.head_style != head && o.kind != OpeningKind::Opening)
            .map(|o| {
                (
                    o.id,
                    vec![Edit::Property(
                        "HeadStyle",
                        item("PlanOpeningHead", head.name()),
                    )],
                )
            })
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = self.surround_name(first, edits.len());
        let what = match head {
            OpeningHead::Auto => format!("Match the head of {who} to its wall"),
            OpeningHead::None => format!("Take the head off {who}"),
            head => format!("Give {who} a {} head", head.label().to_lowercase()),
        };
        self.change_many(Field::Property("HeadStyle"), what, edits);
        self.generate_frame();
    }

    /// Gives the windows among `openings` the sill `sill`, as one undo
    /// step.
    pub(super) fn set_opening_sills(&mut self, openings: &[Opening], sill: OpeningSill) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .filter(|o| o.sill_style != sill && o.kind == OpeningKind::Window)
            .map(|o| {
                (
                    o.id,
                    vec![Edit::Property(
                        "SillStyle",
                        item("PlanOpeningSill", sill.name()),
                    )],
                )
            })
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = self.surround_name(first, edits.len());
        let what = match sill {
            OpeningSill::Auto => format!("Match the sill of {who} to its wall"),
            OpeningSill::None => format!("Take the sill off {who}"),
            sill => format!("Give {who} a {}", sill.label().to_lowercase()),
        };
        self.change_many(Field::Property("SillStyle"), what, edits);
        self.generate_frame();
    }

    /// The name an undo step gives `count` openings, `first` among them.
    fn surround_name(&self, first: InstanceId, count: usize) -> String {
        if count == 1 {
            self.world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned())
        } else {
            format!("{count} Openings")
        }
    }
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A head's card: a window in a wall with that head over it.
fn head_button(ui: &mut egui::Ui, on: bool, head: OpeningHead) -> egui::Response {
    super::option_pictures::card(
        ui,
        on,
        head.label(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            let window = draw_window(painter, rect);
            draw_head(painter, window, head);
        },
    )
}

/// A sill's card: a window in a wall standing on that sill.
fn sill_button(ui: &mut egui::Ui, on: bool, sill: OpeningSill) -> egui::Response {
    super::option_pictures::card(
        ui,
        on,
        sill.label(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            let window = draw_window(painter, rect);
            draw_sill(painter, window, sill);
        },
    )
}

/// A piece of wall filling `rect` with a window in it: the window's rect.
fn draw_window(painter: &Painter, rect: Rect) -> Rect {
    use super::option_pictures::{TRIM, WALL, glass_rect};
    painter.rect_filled(rect.shrink(1.0), 3.0, WALL);
    let window = Rect::from_center_size(rect.center() + vec2(0.0, 2.0), vec2(16.0, 20.0));
    painter.rect_filled(window.expand(1.5), 0.0, TRIM);
    glass_rect(painter, window);
    window
}

fn outlined(painter: &Painter, rect: Rect, fill: Color32) {
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(
        rect,
        0.0,
        super::option_pictures::outline(),
        egui::StrokeKind::Middle,
    );
}

/// Bricks on end side by side over `rect`.
fn bricks_on_end(painter: &Painter, rect: Rect, count: usize, faint: bool) {
    let width = rect.width() / count as f32;
    for k in 0..count {
        let x = rect.min.x + width * k as f32;
        let fill = match (faint, k % 2) {
            (true, _) => BRICK.gamma_multiply(0.55),
            (false, 0) => BRICK,
            _ => BRICK_LIGHT,
        };
        outlined(
            painter,
            Rect::from_min_max(pos2(x, rect.min.y), pos2(x + width, rect.max.y)),
            fill,
        );
    }
}

/// `head` over `window`.
fn draw_head(painter: &Painter, window: Rect, head: OpeningHead) {
    use super::option_pictures::{TRIM, TRIM_SHADE};
    let top = window.min.y - 1.5;
    let over = |past: f32, tall: f32| {
        Rect::from_min_max(
            pos2(window.min.x - past, top - tall),
            pos2(window.max.x + past, top),
        )
    };
    match head {
        // What it matches: bricks, faint, with stone over half of them.
        OpeningHead::Auto => {
            let band = over(3.0, 6.0);
            bricks_on_end(painter, band, 8, true);
            let half = Rect::from_min_max(pos2(band.center().x, band.min.y), band.max);
            outlined(painter, half, STONE.gamma_multiply(0.7));
        }
        OpeningHead::None => {}
        OpeningHead::Soldier => bricks_on_end(painter, over(3.0, 6.0), 8, false),
        OpeningHead::FlatArch => {
            // Wider at the top, its joints fanning from under its middle.
            let (low, high) = (top, top - 8.0);
            let (l0, r0) = (window.min.x - 1.5, window.max.x + 1.5);
            let (l1, r1) = (l0 - 4.0, r0 + 4.0);
            painter.add(Shape::convex_polygon(
                vec![pos2(l1, high), pos2(r1, high), pos2(r0, low), pos2(l0, low)],
                BRICK,
                super::option_pictures::outline(),
            ));
            let focus = pos2(window.center().x, low + 14.0);
            for k in 1..9 {
                let t = k as f32 / 9.0;
                let at_low = pos2(l0 + (r0 - l0) * t, low);
                let at_high = focus + (at_low - focus) * ((focus.y - high) / (focus.y - low));
                painter.line_segment(
                    [at_low, at_high],
                    Stroke::new(0.6, Color32::from_black_alpha(90)),
                );
            }
        }
        OpeningHead::Lintel => outlined(painter, over(4.0, 5.0), STONE),
        OpeningHead::Keystone => {
            outlined(painter, over(4.0, 5.0), STONE);
            let c = window.center().x;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c - 3.5, top - 7.0),
                    pos2(c + 3.5, top - 7.0),
                    pos2(c + 2.5, top + 0.5),
                    pos2(c - 2.5, top + 0.5),
                ],
                Color32::from_rgb(226, 220, 206),
                super::option_pictures::outline(),
            ));
        }
        OpeningHead::Crown | OpeningHead::Pediment => {
            let frieze = over(2.0, 3.0);
            outlined(painter, frieze, TRIM);
            let cornice = Rect::from_min_max(
                pos2(frieze.min.x - 2.0, frieze.min.y - 2.5),
                pos2(frieze.max.x + 2.0, frieze.min.y),
            );
            outlined(painter, cornice, TRIM_SHADE);
            if head == OpeningHead::Pediment {
                painter.add(Shape::convex_polygon(
                    vec![
                        pos2(cornice.min.x, cornice.min.y),
                        pos2(cornice.center().x, cornice.min.y - 6.0),
                        pos2(cornice.max.x, cornice.min.y),
                    ],
                    TRIM,
                    super::option_pictures::outline(),
                ));
            }
        }
        OpeningHead::Cap => {
            // A narrow board as wide as the casing under a thin cornice.
            let board = over(1.0, 2.0);
            outlined(painter, board, TRIM);
            let cornice = Rect::from_min_max(
                pos2(board.min.x - 1.0, board.min.y - 1.5),
                pos2(board.max.x + 1.0, board.min.y),
            );
            outlined(painter, cornice, TRIM_SHADE);
        }
    }
}

/// `sill` under `window`.
fn draw_sill(painter: &Painter, window: Rect, sill: OpeningSill) {
    use super::option_pictures::{WOOD, WOOD_LIGHT};
    let foot = window.max.y + 1.5;
    let under = |past: f32, tall: f32| {
        Rect::from_min_max(
            pos2(window.min.x - past, foot),
            pos2(window.max.x + past, foot + tall),
        )
    };
    match sill {
        OpeningSill::Auto => {
            let band = under(3.0, 4.0);
            bricks_on_end(painter, band, 10, true);
            let half = Rect::from_min_max(pos2(band.center().x, band.min.y), band.max);
            outlined(painter, half, STONE.gamma_multiply(0.7));
        }
        OpeningSill::Ledge => {
            outlined(painter, under(1.5, 2.0), WOOD_LIGHT);
            outlined(
                painter,
                under(0.5, 3.0)
                    .translate(vec2(0.0, 2.0))
                    .intersect(under(0.5, 5.0)),
                WOOD,
            );
        }
        OpeningSill::Stone => outlined(painter, under(4.0, 4.0), STONE),
        OpeningSill::Brick => bricks_on_end(painter, under(3.0, 4.0), 10, false),
        OpeningSill::None => {}
    }
}
