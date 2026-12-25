//! The Sketch panel one step at a time.
//!
//! The panel shows only the step being done, with one sentence that says
//! what to do next, and a strip naming the steps: **Face** (where to draw,
//! while New Sketch waits for a click), **Draw** (the drawing tools, the
//! picked shape's sizes, and Make: what to make from the sketch, as nothing
//! is made by drawing) and **Make**, or the feature being shaped
//! (**Extrude**, **Cut**, **Sweep**, **Revolve** or **Loft**: only its
//! settings, open to adjust until Enter or Done keeps it, Escape or Cancel
//! takes it back; Edit Sketch goes back). What the step doesn't need sits
//! under **More options**, which stays open once opened, so every setting
//! is still a click away. The step follows the selection: a sketch, shape,
//! point or hole is Draw; a feature or the solid it made is that feature.

use crate::app::ribbon_pictures::{SketchPicture, draw_sketch};
use axcenity_core::{ClassName, InstanceId, World};
use eframe::egui;

use super::panel::{self, Rows};
use super::*;
use crate::viewport::sketch::SketchInput;

/// The step the Sketch panel is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// New Sketch: waiting for a click on a face or the ground.
    Face,
    /// Drawing shapes on the sketch.
    Draw,
    /// Shaping the picked feature (its class).
    Shape(ClassName),
}

/// The features a sketch makes, in the order the panel lists them.
const FEATURES: [ClassName; 4] = [
    ClassName::Extrude,
    ClassName::Sweep,
    ClassName::Revolve,
    ClassName::Loft,
];

/// The step for `selected` in `sketch` (or Face while placing one).
pub(super) fn step_of(
    world: &World,
    sketch: Option<InstanceId>,
    selected: Option<InstanceId>,
    placing: bool,
) -> Step {
    if placing {
        return Step::Face;
    }
    let feature = selected
        .map(|id| axcenity_core::spline::generator_of(world, id).unwrap_or(id))
        .and_then(|id| world.get(id))
        .filter(|i| i.parent().is_some() && i.parent() == sketch)
        .map(|i| i.class())
        .filter(|class| FEATURES.contains(class));
    feature.map_or(Step::Draw, Step::Shape)
}

/// The one sentence that says what to do next.
pub(super) fn sentence(step: Step, has_shapes: bool) -> &'static str {
    match step {
        Step::Face => "Click a face or the ground to draw on it.",
        Step::Draw if has_shapes => "Draw more, or pick what to make from it under Make.",
        Step::Draw => "Pick a tool and draw a shape on the grid.",
        Step::Shape(ClassName::Sweep) => "Pick the Spline the shape runs along.",
        Step::Shape(ClassName::Revolve) => "Pick the axis and how far round it turns.",
        Step::Shape(ClassName::Loft) => "Pick the sketch it blends into.",
        Step::Shape(_) => "Drag the arrow or type a distance. Enter keeps it.",
    }
}

fn feature_label(class: ClassName) -> &'static str {
    match class {
        ClassName::Sweep => "Sweep",
        ClassName::Revolve => "Revolve",
        ClassName::Loft => "Loft",
        _ => "Extrude",
    }
}

/// The strip naming the steps, the one being done lit. Returns true when
/// Draw was clicked from a later step (go back to drawing).
fn strip(ui: &mut egui::Ui, step: Step, cut: bool) -> bool {
    let palette = crate::theme::palette(ui.ctx());
    let made = match step {
        Step::Shape(_) if cut => "Cut",
        Step::Shape(class) => feature_label(class),
        _ => "Make",
    };
    let steps = [
        ("Face", step == Step::Face),
        ("Draw", step == Step::Draw),
        (made, matches!(step, Step::Shape(_))),
    ];
    let reached = match step {
        Step::Face => 0,
        Step::Draw => 1,
        Step::Shape(_) => 2,
    };
    let mut back = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (k, (name, on)) in steps.into_iter().enumerate() {
            if k > 0 {
                ui.label(egui::RichText::new("·").color(palette.text_weak));
            }
            let text = egui::RichText::new(name);
            let text = if on {
                text.strong().color(palette.accent_text)
            } else {
                text.color(palette.text_weak)
            };
            if k == 1 && reached == 2 {
                let link = ui
                    .add(egui::Label::new(text.underline()).sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .tip("Back to drawing: edit the sketch's shapes.");
                back |= link.clicked();
            } else {
                ui.label(text);
            }
        }
    });
    back
}

/// The step's title, shown as the Sketch menu's name: which sketch the
/// shapes go into while drawing, or what's being made.
pub(super) fn title(step: Step, name: &str, cut: bool) -> String {
    match step {
        Step::Face => "New Sketch".to_owned(),
        Step::Draw if !name.is_empty() => format!("Drawing in {name}"),
        Step::Draw => "Sketch".to_owned(),
        // A Cut is an Extrude that cuts: named as what it does.
        Step::Shape(_) if cut => "Cut".to_owned(),
        Step::Shape(class) => feature_label(class).to_owned(),
    }
}

/// The Sketch menu's name in the shared header: its picture and the
/// step's title.
pub(super) fn heading(ui: &mut egui::Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 16.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        draw_sketch(
            &ui.painter_at(rect.expand(1.0)),
            rect,
            SketchPicture::NewSketch,
        );
    }
    ui.label(
        egui::RichText::new(title)
            .strong()
            .color(crate::theme::palette(ui.ctx()).text_strong),
    );
}

/// The step strip and the step's sentence, under the menu's name.
pub(super) fn header(
    ui: &mut egui::Ui,
    step: Step,
    (has_shapes, cut): (bool, bool),
    ask: &mut PanelAsk,
) {
    if strip(ui, step, cut) {
        ask.edit_sketch = true;
    }
    ui.label(
        egui::RichText::new(sentence(step, has_shapes))
            .color(crate::theme::palette(ui.ctx()).text_weak),
    );
}

/// The step's own rows, then More options and, once opened, everything
/// else the sketch has.
pub(super) fn body(
    ui: &mut egui::Ui,
    step: Step,
    rows: Rows,
    input: &mut SketchInput,
    ask: &mut PanelAsk,
) {
    match step {
        Step::Face => return,
        Step::Draw => {
            panel::tools(ui, rows, input, ask);
            panel::sizes(ui, rows, input, ask);
            ui.separator();
            panel::make(ui, rows, ask);
        }
        Step::Shape(class) => {
            feature_row(ui, class, rows, input, ask);
            let feature = match class {
                ClassName::Sweep => rows.sweep,
                ClassName::Revolve => rows.revolve,
                ClassName::Loft => rows.loft,
                _ => rows.extrude,
            };
            if let Some(feature) = feature {
                panel::shapes(ui, rows, feature, ask);
            }
            ui.horizontal_wrapped(|ui| {
                if crate::ribbon::picture_button(ui, "Done", |p, r| {
                    draw_sketch(p, r, SketchPicture::Finish)
                })
                .tip("Keep it and leave the sketch (Enter keeps it and stays).")
                .clicked()
                {
                    ask.done = true;
                }
                if input.shaping
                    && crate::ribbon::picture_button(ui, "Cancel", |p, r| {
                        draw_sketch(p, r, SketchPicture::Cancel)
                    })
                    .tip("Take it back, as if it was never made (Esc).")
                    .clicked()
                {
                    ask.cancel = true;
                }
                if crate::ribbon::picture_button(ui, "Edit Sketch", |p, r| {
                    draw_sketch(p, r, SketchPicture::EditSketch)
                })
                .tip("Back to drawing: edit the sketch's shapes.")
                .clicked()
                {
                    ask.edit_sketch = true;
                }
            });
        }
    }
    ui.separator();
    // The editor's own caret: the font has no ▾.
    let arrow = if input.more {
        icons::CARET_UP
    } else {
        icons::CARET_DOWN
    };
    if ui
        .selectable_label(input.more, format!("More options {arrow}"))
        .tip("Every other setting of this sketch. Stays open until you close it.")
        .clicked()
    {
        input.more = !input.more;
    }
    if !input.more {
        ui.label(
            egui::RichText::new("Edges, Hollow, Pattern, Parameters, Formulas, other features")
                .small()
                .color(crate::theme::palette(ui.ctx()).text_weak),
        );
        return;
    }
    if rows.extrude.is_some() {
        panel::edges(ui, rows, input, ask);
    }
    for class in FEATURES {
        if step != Step::Shape(class) {
            feature_row(ui, class, rows, input, ask);
        }
    }
    panel::pattern(ui, rows, input, ask);
    panel::parameters(ui, rows, input, ask);
    panel::formulas(ui, rows, input, ask);
    panel::cut_parts(ui, rows, input, ask);
}

fn feature_row(
    ui: &mut egui::Ui,
    class: ClassName,
    rows: Rows,
    input: &mut SketchInput,
    ask: &mut PanelAsk,
) {
    match class {
        ClassName::Sweep => panel::sweep(ui, rows, input, ask),
        ClassName::Revolve => panel::revolve(ui, rows, input, ask),
        ClassName::Loft => panel::loft(ui, rows, input, ask),
        _ => panel::extrude(ui, rows, input, ask),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_follows_the_selection() {
        let mut world = World::new();
        let sketch = world.create(ClassName::Sketch).unwrap();
        let profile = world.create(ClassName::SketchProfile).unwrap();
        world.set_parent(profile, Some(sketch)).unwrap();
        let extrude = world.create(ClassName::Extrude).unwrap();
        world.set_parent(extrude, Some(sketch)).unwrap();
        let sweep = world.create(ClassName::Sweep).unwrap();
        world.set_parent(sweep, Some(sketch)).unwrap();
        let s = Some(sketch);
        assert_eq!(step_of(&world, None, None, true), Step::Face);
        assert_eq!(step_of(&world, s, Some(sketch), false), Step::Draw);
        assert_eq!(step_of(&world, s, Some(profile), false), Step::Draw);
        assert_eq!(
            step_of(&world, s, Some(extrude), false),
            Step::Shape(ClassName::Extrude)
        );
        assert_eq!(
            step_of(&world, s, Some(sweep), false),
            Step::Shape(ClassName::Sweep)
        );
    }

    #[test]
    fn every_sentence_fits_one_line_of_a_narrow_panel() {
        let steps = [
            Step::Face,
            Step::Draw,
            Step::Shape(ClassName::Extrude),
            Step::Shape(ClassName::Sweep),
            Step::Shape(ClassName::Revolve),
            Step::Shape(ClassName::Loft),
        ];
        for step in steps {
            for has_shapes in [false, true] {
                let text = sentence(step, has_shapes);
                assert!(text.chars().count() <= 70, "{text}");
                assert!(text.ends_with('.'), "{text}");
            }
        }
    }
}
