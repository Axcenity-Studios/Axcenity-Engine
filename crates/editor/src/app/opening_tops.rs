//! Shaped tops in the Floor Plan panel (world building): a row of
//! pictures of each top a door, window or opening can have (flat, a
//! shallow arch, a half round, a pointed arch, a circle, a free shape)
//! and a box for how far an arch rises, for the selected openings. A free
//! shape starts as the top it had, and says how its points are moved in
//! the Scene view, with buttons to straighten its edges or make it a box
//! again. Each pick is one undo step.

use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{FreeShape, Hole, Opening, OpeningKind, OpeningTop, Plan};
use egui::{Color32, Painter, Rect, Shape, Stroke, pos2, vec2};

/// Points across and up a top's picture.
const PICTURE: egui::Vec2 = vec2(44.0, 44.0);
/// Points across a top's card.
const CARD_WIDTH: f32 = 64.0;

impl EditorApp {
    /// The tops row for `openings` (the selected ones): their shape, and
    /// their arch's rise when they're arched.
    pub(super) fn opening_top_row(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let Some(first) = openings.first() else {
            return;
        };
        let mut pick = None;
        let mut rise = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Top");
            for top in OpeningTop::ALL {
                // A door can't be a circle: it would have no floor. Nor a
                // free shape: its leaves are square.
                if matches!(top, OpeningTop::Circle | OpeningTop::Free)
                    && openings.iter().all(|o| o.kind == OpeningKind::Door)
                {
                    continue;
                }
                let on = openings.iter().all(|o| o.top == top);
                if top_button(ui, on, top).tip(tip(top)).clicked() {
                    pick = Some(top);
                }
            }
        });
        if first.top.is_arch() {
            ui.horizontal(|ui| {
                ui.label("Arch rise");
                let mut value = self.shown_rise(first);
                let own = first.top.natural_rise(self.shown_width(first));
                let response = axcenity_editor_kit::numeric::scrub(
                    ui,
                    "TopRise",
                    &mut value,
                    0.0..=100.0,
                    "",
                    Some(own),
                )
                .tip("How far the arch rises over the straight sides, in units. In the Scene view, drag the handle on the arch's spring line (where the curve starts): up flattens the arch, down raises it.");
                if response.changed() {
                    rise = Some(value);
                }
            });
        }
        let mut reshape = None;
        if first.top == OpeningTop::Free && first.kind != OpeningKind::Door {
            ui.label(
                egui::RichText::new(
                    "In the Scene view, drag a dot to move a corner and a diamond to bend an edge. Click a diamond to add a corner there; Ctrl-click a dot to take it away. A free-shaped window is fixed glass: it doesn't open.",
                )
                .small()
                .color(crate::theme::palette(ui.ctx()).text_weak),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(crate::theme::with_icon(
                        crate::theme::icons::LINE_SEGMENTS,
                        "Straighten Edges",
                    ))
                    .tip("Make every edge of the shape straight, keeping its corners.")
                    .clicked()
                {
                    reshape = Some(Reshape::Straighten);
                }
                if ui
                    .button(crate::theme::with_icon(
                        crate::theme::icons::SQUARE,
                        "Back to a Box",
                    ))
                    .tip("Start the shape again from the opening's box: four corners, straight edges.")
                    .clicked()
                {
                    reshape = Some(Reshape::Box);
                }
            });
        }
        if let Some(top) = pick {
            self.set_opening_tops(openings, top);
        }
        if let Some(reshape) = reshape {
            self.reshape_openings(openings, reshape);
        }
        if let Some(value) = rise {
            self.set_opening_rise(openings, value);
        }
    }

    /// `opening`'s hole as made.
    fn hole_of(&self, opening: &Opening) -> Option<Hole> {
        crate::viewport::floor_plan::editing(&self.world, Some(opening.id))
            .and_then(|plan| Plan::of(&self.world, plan))
            .and_then(|plan| plan.hole(opening))
    }

    /// How far `opening`'s arch rises as made: its TopRise, or its
    /// shape's own when that's 0, kept inside its wall.
    fn shown_rise(&self, opening: &Opening) -> f32 {
        self.hole_of(opening)
            .map_or(opening.top_rise, |hole| hole.rise)
    }

    /// How wide `opening`'s hole is as made.
    fn shown_width(&self, opening: &Opening) -> f32 {
        self.hole_of(opening)
            .map_or(opening.width, |hole| hole.to - hole.from)
    }

    /// Straightens the free-shaped `openings`' edges, or makes them boxes
    /// again, as one undo step.
    pub(super) fn reshape_openings(&mut self, openings: &[Opening], reshape: Reshape) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .filter(|o| o.top == OpeningTop::Free && o.kind != OpeningKind::Door)
            .map(|o| {
                let shape = match (reshape, FreeShape::of(&o.shape_points)) {
                    (Reshape::Straighten, Some(shape)) => shape.straightened(),
                    _ => FreeShape::rectangle(),
                };
                (
                    o.id,
                    vec![Edit::Property("ShapePoints", Value::String(shape.text()))],
                )
            })
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = self.openings_name(first, edits.len());
        let what = match reshape {
            Reshape::Straighten => format!("Straighten the edges of {who}"),
            Reshape::Box => format!("Make {who} a box again"),
        };
        self.change_many(Field::Property("ShapePoints"), what, edits);
        self.generate_frame();
    }

    /// Gives `openings` the top `top`, as one undo step. A free shape
    /// starts as the top it had (unless it has points of its own from
    /// before); doors keep theirs.
    pub(super) fn set_opening_tops(&mut self, openings: &[Opening], top: OpeningTop) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .filter(|o| o.top != top)
            .filter(|o| !(top == OpeningTop::Free && o.kind == OpeningKind::Door))
            .map(|o| {
                let top = if top == OpeningTop::Circle && o.kind == OpeningKind::Door {
                    OpeningTop::Round
                } else {
                    top
                };
                let mut edits = vec![Edit::Property(
                    "Top",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "PlanOpeningTop".to_owned(),
                        item: top.name().to_owned(),
                    }),
                )];
                if top == OpeningTop::Free && FreeShape::of(&o.shape_points).is_none() {
                    let start = self
                        .hole_of(o)
                        .map_or_else(FreeShape::rectangle, |hole| FreeShape::from_hole(&hole));
                    edits.push(Edit::Property("ShapePoints", Value::String(start.text())));
                }
                (o.id, edits)
            })
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = self.openings_name(first, edits.len());
        self.change_many(
            Field::Property("Top"),
            format!("Make {who} {}", top.label()),
            edits,
        );
        self.generate_frame();
    }

    /// Sets how far `openings`' arches rise (0 for their shape's own).
    pub(super) fn set_opening_rise(&mut self, openings: &[Opening], rise: f32) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .map(|o| {
                (
                    o.id,
                    vec![Edit::Property(
                        "TopRise",
                        Value::Number(f64::from(rise.max(0.0))),
                    )],
                )
            })
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = self.openings_name(first, edits.len());
        self.change_many(
            Field::Property("TopRise"),
            format!("Set the arch rise of {who}"),
            edits,
        );
        self.generate_frame();
    }

    /// The name an undo step gives `count` openings, `first` among them.
    fn openings_name(&self, first: InstanceId, count: usize) -> String {
        if count == 1 {
            self.world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned())
        } else {
            format!("{count} Openings")
        }
    }
}

/// A change to free shapes from the panel's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reshape {
    /// Every edge straight, the points kept.
    Straighten,
    /// The opening's box: four corners.
    Box,
}

/// The shape a free top's card shows: a peak over straight sides, bowed.
const CARD_SHAPE: &str = "0 0 0, 1 0 0, 1 0.6 0.12, 0.5 1 0.12, 0 0.6 0";

/// What each top looks like, for its card's tip.
fn tip(top: OpeningTop) -> &'static str {
    match top {
        OpeningTop::Flat => "A square top, as most doors and windows have.",
        OpeningTop::Segmental => {
            "A shallow arch: a gentle curve over the top, as over a brick window."
        }
        OpeningTop::Round => {
            "A half round over the straight sides. Its glass over the window is fixed; the window under it opens as its type says."
        }
        OpeningTop::Pointed => {
            "A pointed arch, as in a church. Its glass over the window is fixed; the window under it opens as its type says."
        }
        OpeningTop::Circle => {
            "The whole window a circle (an oval when it isn't square). A circle window is fixed glass: it doesn't open."
        }
        OpeningTop::Free => {
            "Any shape you like: move its corners, add more and bend its edges in the Scene view. It starts as the top it had. A free-shaped window is fixed glass: it doesn't open."
        }
    }
}

/// A top's card: a wall with a window of that shape in it.
pub(crate) fn top_button(ui: &mut egui::Ui, on: bool, top: OpeningTop) -> egui::Response {
    super::option_pictures::card(
        ui,
        on,
        top.label(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            draw_top(painter, rect, top);
        },
    )
}

/// A window `top` shaped, in a piece of wall filling `rect`.
pub(crate) fn draw_top(painter: &Painter, rect: Rect, top: OpeningTop) {
    use super::option_pictures::{GLASS_BOTTOM, TRIM, WALL};
    painter.rect_filled(rect.shrink(1.0), 3.0, WALL);
    // A window 4 wide and 5 tall, as the plan makes it.
    let hole = Hole {
        from: 0.0,
        to: 4.0,
        sill: 0.0,
        top: 5.0,
        trim: 0.0,
        shape: top,
        rise: top.natural_rise(4.0),
        free: (top == OpeningTop::Free)
            .then(|| FreeShape::of(CARD_SHAPE))
            .flatten(),
        surround: Default::default(),
        drive_through: false,
        passage: false,
    };
    let area = rect.shrink(8.0);
    let unit = (area.width() / 4.0).min(area.height() / 5.0);
    let origin = pos2(area.center().x - 2.0 * unit, area.center().y + 2.5 * unit);
    let points: Vec<egui::Pos2> = hole
        .outline()
        .into_iter()
        .map(|p| pos2(origin.x + p.x * unit, origin.y - p.y * unit))
        .collect();
    painter.add(Shape::convex_polygon(points, TRIM, Stroke::NONE));
    // The glass inside its frame, a little smaller.
    let middle = rect.center();
    let inner: Vec<egui::Pos2> = hole
        .outline()
        .into_iter()
        .map(|p| {
            let q = pos2(origin.x + p.x * unit, origin.y - p.y * unit);
            middle + (q - middle) * 0.82
        })
        .collect();
    painter.add(Shape::convex_polygon(
        inner,
        GLASS_BOTTOM,
        Stroke::new(1.0, Color32::from_black_alpha(60)),
    ));
    // A free shape's points, as its handles are in the Scene view.
    if let Some(free) = hole.free {
        for k in 0..free.points().len() {
            let p = free.place((hole.from, hole.to, hole.sill, hole.top), k);
            let at = pos2(origin.x + p.x * unit, origin.y - p.y * unit);
            painter.circle_filled(at, 2.5, Color32::WHITE);
            painter.circle_stroke(at, 2.5, Stroke::new(1.0, crate::theme::overlay::SELECTED));
        }
    }
}
