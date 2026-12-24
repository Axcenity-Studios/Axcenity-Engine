//! The Floor Plan panel's drawing: the level being edited seen from
//! above as a plan drawing ([`Sheet`]), with each room's name and floor
//! area and the outside dimensions, kept up to date as the plan changes.
//! Click a wall, door, window, room or stairs in it to select it;
//! double-click a room to name it (its Name, saved with the plan). A
//! building with levels above gets a tab for each.

use super::plan_sheet::{Ink, Sheet, triangles};
use super::*;
use crate::widgets::Tip;
use axcenity_render::glam::Vec2;

/// What the drawing asks the editor to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DrawingAction {
    Select(InstanceId),
    Rename(InstanceId, String),
}

/// What the person has picked for the drawing, kept with the editor's
/// window state.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub(crate) struct DrawingSettings {
    pub open: bool,
    pub dimensions: bool,
}

impl Default for DrawingSettings {
    fn default() -> Self {
        DrawingSettings {
            open: false,
            dimensions: true,
        }
    }
}

fn settings_id() -> egui::Id {
    egui::Id::new("floor plan drawing")
}

/// The drawing's settings.
pub(crate) fn settings(ctx: &egui::Context) -> DrawingSettings {
    ctx.data_mut(|d| d.get_persisted(settings_id()))
        .unwrap_or_default()
}

pub(crate) fn set_settings(ctx: &egui::Context, settings: DrawingSettings) {
    ctx.data_mut(|d| d.insert_persisted(settings_id(), settings));
}

/// The room being named in the drawing, and its name so far.
fn renaming_id() -> egui::Id {
    egui::Id::new("floor plan drawing rename")
}

/// The Floor Plan panel's Drawing toggle.
pub(super) fn drawing_button(ui: &mut egui::Ui) {
    let mut shown = settings(ui.ctx());
    if super::plan_tool_icons::drawing_card(ui, shown.open)
            .tip("Show the plan as a drawing: walls, doors and windows, stairs, each room's name and floor area, and dimensions. Click something in it to select it; double-click a room to name it.")
            .clicked()
        {
            shown.open = !shown.open;
            set_settings(ui.ctx(), shown);
        }
}

impl EditorApp {
    /// The drawing of `plan`'s level, under the panel's rows, when it's
    /// switched on.
    pub(super) fn plan_drawing(&mut self, ui: &mut egui::Ui, plan: InstanceId, docked: bool) {
        let mut shown = settings(ui.ctx());
        if !shown.open {
            return;
        }
        let Some(sheet) = Sheet::of(&self.world, plan) else {
            return;
        };
        let levels = self.levels_of(plan);
        let mut pick_level = None;
        let mut print = false;
        ui.horizontal_wrapped(|ui| {
            if levels.len() > 1 {
                for &(level, ref name) in &levels {
                    if ui
                        .selectable_label(level == plan, name)
                        .tip("Draw this level, and edit it.")
                        .clicked()
                        && level != plan
                    {
                        pick_level = Some(level);
                    }
                }
                ui.separator();
            }
            if ui
                .checkbox(&mut shown.dimensions, "Dimensions")
                .tip("Lengths along the outside faces of the walls, and the whole width and depth, in the units Settings > Units shows.")
                .changed()
            {
                set_settings(ui.ctx(), shown);
            }
            if ui
                .button(theme::with_icon(icons::PRINTER, "Print…"))
                .tip("Lay every level out on paper at a drawing scale, with a title block, north arrow and the door and window schedule, and save it as PDF or SVG.")
                .clicked()
            {
                print = true;
            }
        });
        if print {
            self.open_print_window(ui.ctx());
        }
        let width = if docked {
            ui.available_width()
        } else {
            ui.available_width().min(640.0)
        }
        .max(240.0);
        let height = if docked {
            (width * 0.75).min(ui.available_height() - 8.0).max(200.0)
        } else {
            width * 0.62
        };
        let action = draw(
            ui,
            &sheet,
            egui::vec2(width, height),
            &self.selection,
            shown.dimensions,
        );
        if let Some(level) = pick_level {
            self.select_from_viewport(Some(level));
        }
        match action {
            Some(DrawingAction::Select(id)) => self.select_from_viewport(Some(id)),
            Some(DrawingAction::Rename(id, name)) => self.rename_plan_item(id, name),
            None => {}
        }
    }

    /// Every level of the building `plan` is part of, ground floor first,
    /// with its name.
    fn levels_of(&self, plan: InstanceId) -> Vec<(InstanceId, String)> {
        let mut root = plan;
        while let Some(below) = self
            .world
            .get(root)
            .and_then(|i| i.parent())
            .filter(|&p| self.world.get(p).map(|p| p.class()) == Some(ClassName::FloorPlan))
        {
            root = below;
        }
        std::iter::once(root)
            .chain(self.world.descendants(root))
            .filter_map(|id| {
                let instance = self.world.get(id)?;
                (instance.class() == ClassName::FloorPlan).then(|| (id, instance.name().to_owned()))
            })
            .collect()
    }

    /// Names a room (or anything in a plan) from the drawing, as one undo
    /// step.
    pub(super) fn rename_plan_item(&mut self, id: InstanceId, name: String) {
        let name = name.trim().to_owned();
        if name.is_empty() || self.world.get(id).is_none_or(|i| i.name() == name) {
            return;
        }
        self.change(
            id,
            Field::Name,
            format!("Rename to {name}"),
            vec![Edit::Name(name)],
        );
        self.history.seal();
    }
}

/// Draws `sheet` fitted into `size`, with `selected` marked, and returns
/// what a click or a finished name asks for.
pub(crate) fn draw(
    ui: &mut egui::Ui,
    sheet: &Sheet,
    size: egui::Vec2,
    selected: &[InstanceId],
    dimensions: bool,
) -> Option<DrawingAction> {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors.inset);
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, colors.border),
        egui::StrokeKind::Inside,
    );
    let Some((low, high)) = sheet.bounds() else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Draw walls with the Wall or Room tool,\nand the plan is drawn here.",
            egui::FontId::proportional(13.0),
            colors.text_weak,
        );
        return None;
    };
    let view = View::fit(rect.shrink(18.0), low, high, dimensions);
    let at = |p: Vec2| view.screen(p);
    let hovered = response
        .hover_pos()
        .and_then(|pos| sheet.pick(view.plan(pos), 6.0 / view.scale));
    let marked = |id: InstanceId| selected.contains(&id);
    let ink = colors.text_strong;
    let weak = colors.text_weak;
    let accent = colors.accent;

    // The level below, faint.
    for corners in &sheet.below {
        let points: Vec<egui::Pos2> = corners.iter().map(|&p| at(p)).collect();
        painter.add(egui::Shape::closed_line(
            points,
            egui::Stroke::new(1.0, colors.text_muted.gamma_multiply(0.5)),
        ));
    }
    // Rooms: a fill, the selected and hovered ones tinted.
    for room in &sheet.rooms {
        let fill = if marked(room.id) {
            colors.accent_soft
        } else if hovered == Some(room.id) {
            colors.accent_soft.gamma_multiply(0.5)
        } else {
            colors.surface
        };
        let mut mesh = egui::Mesh::default();
        for [a, b, c] in triangles(&room.outline) {
            let base = mesh.vertices.len() as u32;
            for p in [a, b, c] {
                mesh.colored_vertex(at(p), fill);
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    // Stairs, ramps and the like stand on the floor.
    for shape in &sheet.shapes {
        let points: Vec<egui::Pos2> = shape.corners.iter().map(|&p| at(p)).collect();
        let color = if marked(shape.id) || hovered == Some(shape.id) {
            accent
        } else {
            ink
        };
        if shape.ink == Ink::Above {
            dashed_loop(&painter, &points, egui::Stroke::new(1.0, color));
        } else {
            painter.add(egui::Shape::closed_line(
                points,
                egui::Stroke::new(1.0, color),
            ));
        }
    }
    // The walls, cut through: solid. One mesh with no soft edges, so the
    // pieces meeting at a corner show no seam between them.
    let mut walls = egui::Mesh::default();
    for (id, corners) in &sheet.walls {
        let color = if marked(*id) {
            accent
        } else if hovered == Some(*id) {
            accent.gamma_multiply(0.7)
        } else {
            ink
        };
        fan(
            &mut walls,
            &corners.iter().map(|&p| at(p)).collect::<Vec<_>>(),
            color,
        );
    }
    painter.add(egui::Shape::mesh(walls));
    // Where doors and windows cut them.
    let mut gaps = egui::Mesh::default();
    for (id, corners) in &sheet.gaps {
        let fill = if marked(*id) || hovered == Some(*id) {
            colors.accent_soft
        } else {
            colors.surface
        };
        fan(
            &mut gaps,
            &corners.iter().map(|&p| at(p)).collect::<Vec<_>>(),
            fill,
        );
    }
    painter.add(egui::Shape::mesh(gaps));
    for line in &sheet.lines {
        let color = if marked(line.id) || hovered == Some(line.id) {
            accent
        } else {
            match line.ink {
                Ink::Thin => weak,
                _ => ink,
            }
        };
        let (a, b) = (at(line.a), at(line.b));
        match line.ink {
            Ink::Leaf => {
                painter.line_segment([a, b], egui::Stroke::new(1.6, color));
            }
            Ink::Thin => {
                painter.line_segment([a, b], egui::Stroke::new(0.8, color));
            }
            Ink::Railing => {
                painter.line_segment([a, b], egui::Stroke::new(2.0, color));
            }
            Ink::Above => {
                painter.extend(egui::Shape::dashed_line(
                    &[a, b],
                    egui::Stroke::new(1.0, color),
                    6.0,
                    4.0,
                ));
            }
        }
    }
    for swing in &sheet.swings {
        let color = if marked(swing.id) || hovered == Some(swing.id) {
            accent
        } else {
            weak
        };
        let start = swing.from.y.atan2(swing.from.x);
        let mut end = swing.to.y.atan2(swing.to.x);
        // The short way round, a quarter turn.
        let mut turn = end - start;
        while turn > std::f32::consts::PI {
            turn -= std::f32::consts::TAU;
        }
        while turn < -std::f32::consts::PI {
            turn += std::f32::consts::TAU;
        }
        end = start + turn;
        let points: Vec<egui::Pos2> = (0..=16)
            .map(|i| {
                let angle = start + (end - start) * i as f32 / 16.0;
                at(swing.centre + Vec2::new(angle.cos(), angle.sin()) * swing.radius)
            })
            .collect();
        painter.add(egui::Shape::line(points, egui::Stroke::new(0.8, color)));
    }
    for &(id, centre, radius) in &sheet.circles {
        let color = if marked(id) || hovered == Some(id) {
            accent
        } else {
            ink
        };
        painter.circle_stroke(
            at(centre),
            radius * view.scale,
            egui::Stroke::new(1.5, color),
        );
    }
    for &(id, foot, top) in &sheet.arrows {
        let color = if marked(id) || hovered == Some(id) {
            accent
        } else {
            ink
        };
        let (a, b) = (at(foot), at(top));
        let stroke = egui::Stroke::new(1.0, color);
        painter.line_segment([a, b], stroke);
        let d = (b - a).normalized();
        let side = egui::vec2(-d.y, d.x);
        painter.line_segment([b, b - d * 7.0 + side * 4.0], stroke);
        painter.line_segment([b, b - d * 7.0 - side * 4.0], stroke);
        painter.circle_filled(a, 2.0, color);
        painter.text(
            a - d * 8.0,
            egui::Align2::CENTER_CENTER,
            "UP",
            egui::FontId::proportional(9.0),
            color,
        );
    }
    if dimensions {
        for dimension in &sheet.dimensions {
            draw_dimension(&painter, &view, dimension, weak);
        }
    }
    // Names and areas over everything.
    let renaming: Option<(InstanceId, String)> = ui.data(|d| d.get_temp(renaming_id()));
    for room in &sheet.rooms {
        if renaming.as_ref().is_some_and(|(id, _)| *id == room.id) {
            continue;
        }
        let centre = at(room.at);
        painter.text(
            centre - egui::vec2(0.0, 7.0),
            egui::Align2::CENTER_CENTER,
            &room.name,
            egui::FontId::proportional(12.0),
            colors.text_strong,
        );
        if room.area > 0.0 {
            painter.text(
                centre + egui::vec2(0.0, 7.0),
                egui::Align2::CENTER_CENTER,
                axcenity_editor_kit::lengths::area_text(room.area),
                egui::FontId::proportional(10.0),
                colors.text_secondary,
            );
        }
    }
    scale_bar(&painter, rect, view.scale, weak);

    let mut action = None;
    // Naming a room: a box over its label.
    if let Some((id, mut text)) = renaming {
        if let Some(room) = sheet.rooms.iter().find(|r| r.id == id) {
            let centre = at(room.at);
            let edit_rect = egui::Rect::from_center_size(centre, egui::vec2(130.0, 22.0));
            let edit = ui.put(
                edit_rect,
                egui::TextEdit::singleline(&mut text)
                    .id(egui::Id::new("floor plan room name"))
                    .horizontal_align(egui::Align::Center),
            );
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if edit.lost_focus() || escape {
                ui.data_mut(|d| d.remove::<(InstanceId, String)>(renaming_id()));
                if !escape {
                    action = Some(DrawingAction::Rename(id, text));
                }
            } else {
                ui.data_mut(|d| d.insert_temp(renaming_id(), (id, text)));
            }
        } else {
            ui.data_mut(|d| d.remove::<(InstanceId, String)>(renaming_id()));
        }
    }
    if response.double_clicked()
        && let Some(id) = hovered
        && let Some(room) = sheet.rooms.iter().find(|r| r.id == id)
    {
        ui.data_mut(|d| d.insert_temp(renaming_id(), (id, room.name.clone())));
    } else if response.clicked()
        && let Some(id) = hovered
    {
        action = Some(DrawingAction::Select(id));
    }
    let response = if hovered.is_some() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    response.tip(
        "Click a wall, door, window, room or stairs to select it. Double-click a room to name it.",
    );
    action
}

/// How the plan fits the drawing: plan point `mid` at `centre`, `scale`
/// points a plan unit.
struct View {
    centre: egui::Pos2,
    mid: Vec2,
    scale: f32,
}

impl View {
    fn fit(rect: egui::Rect, low: Vec2, high: Vec2, dimensions: bool) -> View {
        // Room round the edges for the dimensions' text.
        let pad = if dimensions { 2.0 } else { 0.5 };
        let span = (high - low + Vec2::splat(pad * 2.0)).max(Vec2::splat(1.0));
        let scale = (rect.width() / span.x).min(rect.height() / span.y);
        View {
            centre: rect.center(),
            mid: (low + high) / 2.0,
            scale,
        }
    }

    fn screen(&self, p: Vec2) -> egui::Pos2 {
        let d = (p - self.mid) * self.scale;
        self.centre + egui::vec2(d.x, d.y)
    }

    fn plan(&self, pos: egui::Pos2) -> Vec2 {
        let d = pos - self.centre;
        self.mid + Vec2::new(d.x, d.y) / self.scale
    }
}

/// A dimension: extension lines, the line with a tick at each end, and
/// its length along it.
fn draw_dimension(
    painter: &egui::Painter,
    view: &View,
    dimension: &super::plan_sheet::Dimension,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(0.8, color);
    let out = dimension.out;
    let (a, b) = (
        dimension.a + out * dimension.offset,
        dimension.b + out * dimension.offset,
    );
    let (sa, sb) = (view.screen(a), view.screen(b));
    // Extension lines from just off the wall to just past the line.
    for (from, to) in [(dimension.a, a), (dimension.b, b)] {
        painter.line_segment(
            [view.screen(from + out * 0.4), view.screen(to + out * 0.4)],
            stroke,
        );
    }
    painter.line_segment([sa, sb], stroke);
    let along = (sb - sa).normalized();
    let tick = (along + egui::vec2(-along.y, along.x)) * 3.5;
    for p in [sa, sb] {
        painter.line_segment([p - tick, p + tick], egui::Stroke::new(1.2, color));
    }
    let length = (sb - sa).length();
    let text = axcenity_editor_kit::lengths::text(f64::from(dimension.length()));
    let galley = painter.layout_no_wrap(text, egui::FontId::proportional(9.5), color);
    if galley.size().x + 6.0 > length {
        return;
    }
    // Read from left to right, or bottom to top.
    let mut angle = along.y.atan2(along.x);
    if angle > std::f32::consts::FRAC_PI_2 + 0.01 {
        angle -= std::f32::consts::PI;
    } else if angle < -std::f32::consts::FRAC_PI_2 + 0.01 {
        angle += std::f32::consts::PI;
    }
    let middle = sa + (sb - sa) / 2.0;
    let outward = {
        let o = view.screen(a + out) - sa;
        if o.length() > 0.0 { o.normalized() } else { o }
    };
    let centre = middle + outward * (galley.size().y / 2.0 + 1.0);
    let (sin, cos) = angle.sin_cos();
    let half = galley.size() / 2.0;
    // The galley turns about its top left corner.
    let corner = centre - egui::vec2(half.x * cos - half.y * sin, half.x * sin + half.y * cos);
    painter.add(egui::epaint::TextShape::new(corner, galley, color).with_angle(angle));
}

/// A scale bar in the drawing's bottom left: a round length in the units
/// shown, about 80 points long.
fn scale_bar(painter: &egui::Painter, rect: egui::Rect, scale: f32, color: egui::Color32) {
    use axcenity_core::units::LengthUnit;
    let unit = match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Millimetres | LengthUnit::Centimetres => LengthUnit::Metres,
        LengthUnit::FeetAndInches | LengthUnit::Inches => LengthUnit::Feet,
        unit => unit,
    };
    let per = unit.in_units() as f32;
    let want = 80.0 / scale / per;
    if !(want.is_finite() && want > 0.0) {
        return;
    }
    let step = 10f32.powf(want.log10().floor());
    let nice = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * step)
        .find(|&n| n >= want * 0.6)
        .unwrap_or(step * 10.0);
    let points = nice * per * scale;
    let start = rect.left_bottom() + egui::vec2(10.0, -10.0);
    let end = start + egui::vec2(points, 0.0);
    let stroke = egui::Stroke::new(1.0, color);
    painter.line_segment([start, end], stroke);
    for p in [start, end] {
        painter.line_segment([p, p - egui::vec2(0.0, 4.0)], stroke);
    }
    painter.text(
        end + egui::vec2(4.0, 0.0),
        egui::Align2::LEFT_CENTER,
        axcenity_core::units::format_length(f64::from(nice * per), unit),
        egui::FontId::proportional(9.5),
        color,
    );
}

/// A convex shape added to `mesh` as a fan of triangles.
fn fan(mesh: &mut egui::Mesh, points: &[egui::Pos2], color: egui::Color32) {
    if points.len() < 3 {
        return;
    }
    let base = mesh.vertices.len() as u32;
    for &p in points {
        mesh.colored_vertex(p, color);
    }
    for i in 1..points.len() as u32 - 1 {
        mesh.add_triangle(base, base + i, base + i + 1);
    }
}

/// A closed outline drawn dashed.
fn dashed_loop(painter: &egui::Painter, points: &[egui::Pos2], stroke: egui::Stroke) {
    let mut closed = points.to_vec();
    if let Some(&first) = points.first() {
        closed.push(first);
    }
    painter.extend(egui::Shape::dashed_line(&closed, stroke, 5.0, 3.0));
}
