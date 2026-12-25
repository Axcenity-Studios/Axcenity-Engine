//! The Sketch panel's rows, each drawn on its own so the panel can show
//! only the step being done ([`super::steps`]): the drawing tools, each
//! feature's settings, edges and hollow, parameters, formulas, patterns,
//! the picked item's sizes and Cut Parts.

use axcenity_core::{InstanceId, Value, World};
use axcenity_procedural::sketch as sketches;
use eframe::egui;

use super::*;
use crate::app::ribbon_pictures::{SketchPicture, draw_sketch};
use crate::viewport::sketch::SketchInput;

/// What the rows show, worked out once a frame.
#[derive(Clone, Copy)]
pub(super) struct Rows<'a> {
    pub world: &'a World,
    pub sketch: Option<InstanceId>,
    pub extrude: Option<InstanceId>,
    pub sweep: Option<InstanceId>,
    pub revolve: Option<InstanceId>,
    pub loft: Option<InstanceId>,
    pub splines: &'a [(InstanceId, String)],
    pub other_sketches: &'a [(InstanceId, String)],
    pub parameters: &'a [(String, f64, InstanceId)],
    pub formula_target: Option<InstanceId>,
    pub pattern_target: Option<InstanceId>,
    pub profile: Option<InstanceId>,
    pub point: Option<InstanceId>,
    pub hole: Option<InstanceId>,
    pub cuts: bool,
}

/// The shown feature's on/off switch (tool comparison stage 9): off, it
/// makes and cuts nothing, and keeps its settings.
fn on_switch(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    ask: &mut PanelAsk,
) {
    let mut on = sketches::is_on(instance);
    if crate::widgets::toggle(ui, &mut on)
        .tip(
            "Off, it's as if it weren't there: its solid goes, or a cut fills in \
             again. Its settings are kept for when it's turned on.\nIn scripts: Enabled",
        )
        .changed()
    {
        ask.edits.push((id, "Enabled", Value::Bool(on)));
    }
}

/// The drawing tools, the Grid, the tool's own settings, Look at and Finish.
#[allow(unused_variables)]
pub(super) fn tools(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    ui.horizontal_wrapped(|ui| {
        for tool in SketchTool::ALL {
            let picture = match tool {
                SketchTool::Select => SketchPicture::Select,
                SketchTool::Line => SketchPicture::Line,
                SketchTool::Rectangle => SketchPicture::Rectangle,
                SketchTool::Circle => SketchPicture::Circle,
                SketchTool::Polygon => SketchPicture::Polygon,
                SketchTool::Slot => SketchPicture::Slot,
                SketchTool::Arc => SketchPicture::Arc,
                SketchTool::Hole => SketchPicture::Hole,
            };
            if crate::ribbon::picture_choice(ui, input.tool == tool, tool.label(), |p, r| {
                draw_sketch(p, r, picture)
            })
            .tip(tool.hint())
                .clicked()
            {
                input.stop();
                input.tool = tool;
            }
        }
        let moulding_button = crate::ribbon::picture_button(ui, "Moulding", |p, r| {
            draw_sketch(p, r, SketchPicture::Moulding)
        });
        egui::Popup::menu(&moulding_button).show(|ui| {
            for moulding in sketches::Moulding::ALL {
                if ui.button(moulding.label()).clicked() {
                    ask.moulding = Some(moulding);
                    ui.close();
                }
            }
        });
        moulding_button.tip("Draw a built-in profile (handrail, baseboard, crown, cornice, fascia, gutter, string course, plinth) to sweep along a Spline. Its points stay editable.");
        ui.separator();
        // One piece, so a narrow docked tab can't wrap the label away from its box.
        ui.horizontal(|ui| {
            ui.label("Grid");
            let mut grid = f64::from(input.grid);
            if length_box(ui, &mut grid, 0.0..=64.0)
                .tip("How far apart the points it snaps to are; 0 for none. Hold Shift while drawing for none.")
                .changed()
            {
                input.grid = grid as f32;
            }
        });
        if input.tool == SketchTool::Polygon {
            ui.label("Sides");
            ui.add(egui::DragValue::new(&mut input.sides).range(3..=64));
        }
        if input.tool == SketchTool::Slot {
            ui.label("Width");
            length_box(ui, &mut input.slot_width, 0.05..=1000.0);
        }
        if input.tool == SketchTool::Hole {
            ui.label("Diameter");
            length_box(ui, &mut input.hole_diameter, 0.01..=1000.0);
            ui.label("Depth");
            length_box(ui, &mut input.hole_depth, 0.01..=1000.0);
            for (i, kind) in HOLE_TYPES.iter().enumerate() {
                if ui.selectable_label(input.hole_type == i, *kind).clicked() {
                    input.hole_type = i;
                }
            }
        }
        if crate::ribbon::picture_button(ui, "Look at", |p, r| draw_sketch(p, r, SketchPicture::LookAt))
            .tip("Look straight at the sketch's plane.")
            .clicked()
        {
            ask.look_at = true;
        }
        if crate::ribbon::picture_button(ui, "Finish", |p, r| draw_sketch(p, r, SketchPicture::Finish))
            .tip("Stop sketching. The sketch stays as it is, flat, to come back to: pick it in the Explorer or click its shapes.")
            .clicked()
        {
            ask.finish = true;
        }
        if crate::ribbon::picture_button(ui, "New Sketch", |p, r| draw_sketch(p, r, SketchPicture::NewSketch))
            .tip("Finish this sketch and start another: click a face or the ground for it.")
            .clicked()
        {
            ask.new_sketch = true;
        }
    });
}

/// What to make from the sketch once it's drawn: Extrude, Cut, Sweep,
/// Revolve, Loft, or a Sweep round a face. Nothing is made until one is
/// picked. With several shapes, the picked one is used.
pub(super) fn make(ui: &mut egui::Ui, rows: Rows, ask: &mut PanelAsk) {
    let Some(sketch) = rows.sketch else {
        return;
    };
    let closed = sketches::outlines(rows.world, sketch)
        .iter()
        .any(|(_, o)| o.len() >= 3);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Make").strong())
            .tip("Make a solid from the sketch. Nothing is made until you pick one; it stays open to adjust until you press Enter or Done.");
        ui.add_enabled_ui(closed, |ui| {
            for (picture, label, tip, set) in [
                (SketchPicture::Extrude, "Extrude", "Push the shape up into a solid. Drag its arrow or type how far.", 0),
                (SketchPicture::Cut, "Cut", "Cut the shape into what the sketch is on, as a hole or pocket. Drag its red arrow or type how deep.", 1),
                (SketchPicture::Sweep, "Sweep", "Carry the shape along a Spline: a handrail, moulding or gutter.", 2),
                (SketchPicture::Revolve, "Revolve", "Turn the shape round one of the sketch's axes: a vase, a column, a wheel.", 3),
                (SketchPicture::Loft, "Loft", "Blend the shape into another sketch's.", 4),
                (SketchPicture::AroundFace, "Around a Face", "Click a flat face next, and the shape runs all round its edge, as a moulding round a box's top.", 5),
            ] {
                if crate::ribbon::picture_button(ui, label, |p, r| draw_sketch(p, r, picture)).tip(tip).clicked() {
                    match set {
                        0 => ask.add_extrude = true,
                        1 => ask.add_cut = true,
                        2 => ask.add_sweep = true,
                        3 => ask.add_revolve = true,
                        4 => ask.add_loft = true,
                        _ => ask.sweep_around = true,
                    }
                }
            }
        })
        .response
        .on_disabled_hover_text("Draw a closed shape first: a rectangle, circle, polygon, slot, or a line back to where it started.");
    });
}

/// Which of the sketch's closed shapes the feature `feature` is made from,
/// when there's more than one: a switch for each (all on uses them all).
pub(super) fn shapes(ui: &mut egui::Ui, rows: Rows, feature: InstanceId, ask: &mut PanelAsk) {
    let (Some(sketch), Some(instance)) = (rows.sketch, rows.world.get(feature)) else {
        return;
    };
    let all = sketches::outlines(rows.world, sketch);
    let closed: Vec<(InstanceId, Vec<axcenity_render::glam::DVec2>)> =
        all.into_iter().filter(|(_, o)| o.len() >= 3).collect();
    let outer: Vec<(InstanceId, String)> = closed
        .iter()
        .filter(|(id, o)| {
            !closed.iter().any(|(other, around)| {
                other != id && axcenity_mesh_edit::profile::contains(around, o[0])
            })
        })
        .filter_map(|(id, _)| Some((*id, rows.world.get(*id)?.name().to_owned())))
        .collect();
    if outer.len() < 2 {
        return;
    }
    let chosen = sketches::chosen_names(instance);
    let uses = |name: &str| chosen.is_empty() || chosen.iter().any(|c| c == name);
    ui.horizontal_wrapped(|ui| {
        ui.label("Shapes")
            .tip("Which of the sketch's shapes it's made from. A shape inside one goes with it, as a hole.\nIn scripts: Shapes");
        for (_, name) in &outer {
            let on = uses(name);
            if ui
                .selectable_label(on, name.as_str())
                .tip("Use this shape, or not.")
                .clicked()
            {
                let mut names: Vec<String> = outer
                    .iter()
                    .map(|(_, n)| n.clone())
                    .filter(|n| if n == name { !on } else { uses(n) })
                    .collect();
                if names.is_empty() {
                    // None left would make nothing: keep this one.
                    names.push(name.clone());
                }
                let text = if names.len() == outer.len() {
                    String::new()
                } else {
                    names.join("\n")
                };
                ask.edits.push((feature, "Shapes", Value::String(text)));
            }
        }
    });
}

/// The Extrude: how far, which way, the taper.
#[allow(unused_variables)]
pub(super) fn extrude(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    ui.horizontal_wrapped(|ui| {
        picture_label(ui, "Extrude", SketchPicture::Extrude);
        match extrude.and_then(|id| Some((id, world.get(id)?))) {
            Some((id, instance)) => {
                on_switch(ui, id, instance, ask);
                let read = |name| {
                    instance.property(name).and_then(Value::as_number).unwrap_or(0.0)
                };
                let mut distance = read("Distance");
                ui.label("Distance");
                if length_box(ui, &mut distance, -100_000.0..=100_000.0)
                    .tip("How far it rises off the sketch (below it when negative).")
                    .changed()
                {
                    ask.edits.push((id, "Distance", number(distance)));
                }
                let cut = axcenity_procedural::sketch::is_cut(instance);
                ui.label("Makes")
                    .tip("What it makes: a new solid, or a cut out of what it reaches.\nIn scripts: Operation");
                for (on, label, tip) in [
                    (false, "New solid", "Make a solid of the shapes."),
                    (true, "Cut", "Cut the shapes out of the sketch solids they reach, and of parts with Cut Parts."),
                ] {
                    if ui.selectable_label(cut == on, label).tip(tip).clicked() {
                        let name = if on { "Cut" } else { "NewBody" };
                        ask.edits.push((id, "Operation", item("ExtrudeOperation", name)));
                    }
                }
                let symmetric = matches!(
                    instance.property("Direction"),
                    Some(Value::EnumItem(e)) if e.item == "Symmetric"
                );
                ui.label("Grows")
                    .tip("Which way it grows from the sketch.\nIn scripts: Direction");
                for (on, label, tip) in [
                    (false, "One side", "Rise from the sketch."),
                    (true, "Both ways", "Go half the distance to each side of the sketch (an even split)."),
                ] {
                    if ui.selectable_label(symmetric == on, label).tip(tip).clicked() {
                        let name = if on { "Symmetric" } else { "OneSide" };
                        ask.edits.push((id, "Direction", item("ExtrudeDirection", name)));
                    }
                }
                if cut
                    && crate::ribbon::picture_button(ui, "Through all", |p, r| draw_sketch(p, r, SketchPicture::Cut))
                        .tip("Cut right through what the sketch is on.")
                        .clicked()
                {
                    ask.through_all = Some(id);
                }
                let mut taper = read("Taper");
                ui.label("Taper");
                if ui
                    .add(
                        egui::DragValue::new(&mut taper)
                            .range(-60.0..=60.0)
                            .speed(0.25)
                            .suffix("°")
                            .max_decimals(2),
                    )
                    .tip("Degrees its sides lean in as it rises (out when negative).")
                    .changed()
                {
                    ask.edits.push((id, "Taper", number(taper)));
                }
                if crate::ribbon::picture_button(ui, "Another", |p, r| draw_sketch(p, r, SketchPicture::Extrude))
                    .tip("Another Extrude of the same shapes, to push them another way.")
                    .clicked()
                {
                    ask.add_extrude = true;
                }
            }
            None => {
                if crate::ribbon::picture_button(ui, "Add Extrude", |p, r| draw_sketch(p, r, SketchPicture::Extrude))
                    .tip("Push the sketch's shapes up into a solid.")
                    .clicked()
                {
                    ask.add_extrude = true;
                }
            }
        }
    });
}

/// The Extrude's edges and hollow.
#[allow(unused_variables)]
pub(super) fn edges(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    if let Some((id, instance)) = extrude.and_then(|id| Some((id, world.get(id)?))) {
        ui.horizontal_wrapped(|ui| {
            finish_settings(ui, id, instance, &mut ask.edits);
        });
    }
}

/// The Sweep: which Spline, its corners, its side.
#[allow(unused_variables)]
pub(super) fn sweep(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    ui.horizontal_wrapped(|ui| {
        picture_label(ui, "Sweep", SketchPicture::Sweep);
        match sweep.and_then(|id| Some((id, world.get(id)?))) {
            Some((id, instance)) => {
                on_switch(ui, id, instance, ask);
                let path = match instance.property("Path") {
                    Some(Value::Instance(Some(p))) => Some(*p),
                    _ => None,
                };
                let shown = path
                    .and_then(|p| splines.iter().find(|(s, _)| *s == p))
                    .map_or("Pick a Spline", |(_, name)| name.as_str());
                egui::ComboBox::from_id_salt(("sweep path", id))
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (spline, name) in splines {
                            if ui.selectable_label(path == Some(*spline), name).clicked() {
                                ask.edits.push((id, "Path", Value::Instance(Some(*spline))));
                            }
                        }
                        if splines.is_empty() {
                            ui.label("No Splines yet: insert one (Insert › Spline) and draw the path.");
                        }
                    })
                    .response
                    .tip("The Spline the shapes follow. The sketch's X is the path's right and its Y is up.");
                let round = matches!(
                    instance.property("Joins"),
                    Some(Value::EnumItem(e)) if e.item == "Round"
                );
                for (on, label, tip) in [
                    (false, "Mitre", "Sharp corners, cut halfway between the stretches."),
                    (true, "Round", "Bend each corner round an arc."),
                ] {
                    if ui.selectable_label(round == on, label).tip(tip).clicked() {
                        let name = if on { "Round" } else { "Mitre" };
                        ask.edits.push((id, "Joins", item("SweepJoins", name)));
                    }
                }
                if round {
                    let mut radius = instance
                        .property("JoinRadius")
                        .and_then(Value::as_number)
                        .unwrap_or(1.0);
                    if length_box(ui, &mut radius, 0.01..=1000.0)
                        .tip("How far round each corner bends.")
                        .changed()
                    {
                        ask.edits.push((id, "JoinRadius", number(radius)));
                    }
                }
                let mut flip = instance.property("Flip") == Some(&Value::Bool(true));
                if ui
                    .checkbox(&mut flip, "Flip")
                    .tip("Put the shapes on the path's left instead.")
                    .changed()
                {
                    ask.edits.push((id, "Flip", Value::Bool(flip)));
                }
            }
            None => {
                if crate::ribbon::picture_button(ui, "Add Sweep", |p, r| draw_sketch(p, r, SketchPicture::Sweep))
                    .tip("Carry the sketch's shapes along a Spline: a handrail, moulding or gutter.")
                    .clicked()
                {
                    ask.add_sweep = true;
                }
            }
        }
        if crate::ribbon::picture_button(ui, "Around a Face", |p, r| draw_sketch(p, r, SketchPicture::AroundFace))
            .tip("Click a flat face next, and the sketch's shapes run all round its edge, as a moulding round a box's top. Makes the Spline and the Sweep if there isn't one.")
            .clicked()
        {
            ask.sweep_around = true;
        }
    });
}

/// The Revolve: which axis, how far round.
#[allow(unused_variables)]
pub(super) fn revolve(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    ui.horizontal_wrapped(|ui| {
        picture_label(ui, "Revolve", SketchPicture::Revolve);
        match revolve.and_then(|id| Some((id, world.get(id)?))) {
            Some((id, instance)) => {
                on_switch(ui, id, instance, ask);
                let x = matches!(
                    instance.property("Axis"),
                    Some(Value::EnumItem(e)) if e.item == "X"
                );
                for (on, label, tip) in [
                    (false, "Round Y", "Turn round the sketch's Y axis."),
                    (true, "Round X", "Turn round the sketch's X axis."),
                ] {
                    if ui.selectable_label(x == on, label).tip(tip).clicked() {
                        let name = if on { "X" } else { "Y" };
                        ask.edits.push((id, "Axis", item("RevolveAxis", name)));
                    }
                }
                let mut angle = instance
                    .property("Angle")
                    .and_then(Value::as_number)
                    .unwrap_or(360.0);
                ui.label("Angle");
                if ui
                    .add(
                        egui::DragValue::new(&mut angle)
                            .range(-360.0..=360.0)
                            .speed(1.0)
                            .suffix("°")
                            .max_decimals(1),
                    )
                    .tip("Degrees it turns: 360 all the way round, less for flat ends.")
                    .changed()
                {
                    ask.edits.push((id, "Angle", number(angle)));
                }
            }
            None => {
                if crate::ribbon::picture_button(ui, "Add Revolve", |p, r| {
                    draw_sketch(p, r, SketchPicture::Revolve)
                })
                .tip(
                    "Turn the sketch's shapes round one of its axes: a column, a baluster, a vase.",
                )
                .clicked()
                {
                    ask.add_revolve = true;
                }
            }
        }
    });
}

/// The Loft: the sketch it goes to.
#[allow(unused_variables)]
pub(super) fn loft(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    ui.horizontal_wrapped(|ui| {
        picture_label(ui, "Loft", SketchPicture::Loft);
        match loft.and_then(|id| Some((id, world.get(id)?))) {
            Some((id, instance)) => {
                on_switch(ui, id, instance, ask);
                let to = match instance.property("To") {
                    Some(Value::Instance(Some(t))) => Some(*t),
                    _ => None,
                };
                let shown = to
                    .and_then(|t| other_sketches.iter().find(|(s, _)| *s == t))
                    .map_or("Pick a Sketch", |(_, name)| name.as_str());
                ui.label("To");
                egui::ComboBox::from_id_salt(("loft to", id))
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (other, name) in other_sketches {
                            if ui.selectable_label(to == Some(*other), name).clicked() {
                                ask.edits.push((id, "To", Value::Instance(Some(*other))));
                            }
                        }
                        if other_sketches.is_empty() {
                            ui.label("Make another sketch first (New Sketch), with the shape to go to.");
                        }
                    })
                    .response
                    .tip("The sketch whose shape the solid goes to, from this sketch's biggest shape.");
            }
            None => {
                if crate::ribbon::picture_button(ui, "Add Loft", |p, r| draw_sketch(p, r, SketchPicture::Loft))
                    .tip("Make a solid from this sketch's shape to another sketch's: a square base rising into a round top.")
                    .clicked()
                {
                    ask.add_loft = true;
                }
            }
        }
    });
}

/// The sketch's parameters.
#[allow(unused_variables)]
pub(super) fn parameters(
    ui: &mut egui::Ui,
    rows: Rows,
    input: &mut SketchInput,
    ask: &mut PanelAsk,
) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    if let Some(sketch) = sketch {
        ui.horizontal_wrapped(|ui| {
            parameter_settings(ui, sketch, parameters, &mut input.new_parameter, ask);
        });
    }
}

/// The picked item's formulas.
#[allow(unused_variables)]
pub(super) fn formulas(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    if let Some((id, instance)) = formula_target.and_then(|id| Some((id, world.get(id)?))) {
        ui.horizontal_wrapped(|ui| {
            formula_settings(ui, id, instance, &mut input.formulas, &mut ask.edits);
        });
    }
}

/// Copies of the picked feature or hole.
#[allow(unused_variables)]
pub(super) fn pattern(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    if let Some((id, instance)) = pattern_target.and_then(|id| Some((id, world.get(id)?))) {
        ui.horizontal_wrapped(|ui| {
            pattern_settings(ui, id, instance, &mut ask.edits);
        });
    }
}

/// The picked shape's, point's or hole's sizes, to type exactly.
#[allow(unused_variables)]
pub(super) fn sizes(ui: &mut egui::Ui, rows: Rows, input: &mut SketchInput, ask: &mut PanelAsk) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    if let Some(id) = profile
        && let Some(instance) = world.get(id)
    {
        ui.horizontal_wrapped(|ui| {
            shape_sizes(ui, id, instance, &mut ask.edits);
            if let Some(radius) = path_corners(world, instance) {
                let mut r = radius;
                ui.label("Corners");
                if length_box(ui, &mut r, 0.0..=100_000.0)
                    .tip("Round every sharp corner of the path by this radius (0 for sharp). Set one corner alone with its SketchPoint's CornerRadius in Properties.")
                    .changed()
                {
                    ask.round_corners = Some((id, r));
                }
            }
        });
    }
    if let Some(id) = point
        && let Some(instance) = world.get(id)
    {
        ui.horizontal_wrapped(|ui| {
            point_settings(ui, id, instance, &mut ask.edits);
        });
    }
    if let Some(id) = hole
        && let Some(instance) = world.get(id)
    {
        ui.horizontal_wrapped(|ui| {
            hole_sizes(ui, id, instance, &mut ask.edits);
        });
    }
}

/// Cut Parts, when the sketch cuts.
#[allow(unused_variables)]
pub(super) fn cut_parts(
    ui: &mut egui::Ui,
    rows: Rows,
    input: &mut SketchInput,
    ask: &mut PanelAsk,
) {
    #[allow(unused_variables)]
    let Rows {
        world,
        sketch,
        extrude,
        sweep,
        revolve,
        loft,
        splines,
        other_sketches,
        parameters,
        formula_target,
        pattern_target,
        profile,
        point,
        hole,
        cuts,
    } = rows;
    if cuts {
        ui.horizontal_wrapped(|ui| {
            if crate::ribbon::picture_button(ui, "Cut Parts", |p, r| draw_sketch(p, r, SketchPicture::Cut))
                .tip("Cut this sketch's holes and Cut extrudes out of the ordinary parts they reach, as unions you can Separate again.")
                .clicked()
            {
                ask.cut_parts = true;
            }
        });
    }
}

/// A row's name with its Sketch picture before it.
fn picture_label(ui: &mut egui::Ui, text: &str, picture: SketchPicture) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 16.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            draw_sketch(&ui.painter_at(rect.expand(1.0)), rect, picture);
        }
        ui.label(text);
    });
}
