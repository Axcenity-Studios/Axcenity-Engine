//! Editing a Lattice modifier's points in the 3D view. Edit Points on a
//! Lattice's card turns it on (Object mode only): the view draws the
//! lattice over the model, a click picks a point (Shift adds or takes one
//! away) and a drag moves the picked points across the view, as one undo
//! step. Esc, Edit Points again, another mode or another object ends it.

use std::collections::BTreeSet;

use axcenity_locale::tr;
use axcenity_mesh_edit::{
    ModifierKind, Purpose, evaluate, lattice_lines, lattice_points, mesh_bounds,
};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::{Mode, ModelStudio, StudioDoc, view};
use crate::screen::Screen;
use crate::theme;

/// How close (in points) a click must be to pick a lattice point.
const PICK: f32 = 12.0;

/// The lattice being edited, if any, and its picked points.
#[derive(Default)]
pub struct LatticeEdit {
    /// The object and the place in its stack of the Lattice being edited.
    pub editing: Option<(usize, usize)>,
    /// Its picked points, by place in its list.
    pub picked: BTreeSet<usize>,
    /// The box the lattice spans (round the mesh as the modifiers above it
    /// leave it), and the document revision it was worked out for.
    cage: Option<(u64, (usize, usize), Vec3, Vec3)>,
    drag: Option<Drag>,
}

/// A drag of the picked points: the plane it slides them across (through
/// the point pressed, facing the view) and their moves when it started.
struct Drag {
    origin: Vec3,
    normal: Vec3,
    start: Vec<[f32; 3]>,
}

impl LatticeEdit {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Edit Points on (or off) for the Lattice at `index` of `object`.
    pub fn toggle(&mut self, object: usize, index: usize) {
        let on = self.editing != Some((object, index));
        self.stop();
        if on {
            self.editing = Some((object, index));
        }
    }

    pub fn stop(&mut self) {
        *self = LatticeEdit::default();
    }

    /// The Lattice being edited, if it's still there and editable: the
    /// active object's, in Object mode.
    fn target(&self, doc: &StudioDoc) -> Option<(usize, usize)> {
        let (object, index) = self.editing?;
        let modifier = doc.model.objects.get(object)?.modifiers.get(index)?;
        (doc.mode == Mode::Object
            && doc.active == object
            && matches!(modifier.kind, ModifierKind::Lattice { .. }))
        .then_some((object, index))
    }

    /// The box the lattice spans, worked out again when the document has
    /// changed (but not mid-drag, where only the lattice itself changes).
    fn cage(&mut self, doc: &StudioDoc, target: (usize, usize)) -> Option<(Vec3, Vec3)> {
        let fresh = |cage: &(u64, (usize, usize), Vec3, Vec3)| {
            cage.1 == target && (cage.0 == doc.revision || self.drag.is_some())
        };
        if !self.cage.as_ref().is_some_and(fresh) {
            let object = &doc.model.objects[target.0];
            let mesh = object.mesh.as_ref()?;
            let above = &object.modifiers[..target.1];
            let (min, max) = mesh_bounds(&evaluate(mesh, above, Purpose::Viewport).mesh);
            self.cage = Some((doc.revision, target, min, max));
        }
        self.cage.as_ref().map(|cage| (cage.2, cage.3))
    }
}

/// The settings of the Lattice at `target`.
fn lattice_of(doc: &StudioDoc, (object, index): (usize, usize)) -> ([u32; 3], Vec<[f32; 3]>) {
    match &doc.model.objects[object].modifiers[index].kind {
        ModifierKind::Lattice { size, moves } => (*size, moves.clone()),
        _ => unreachable!("checked by target"),
    }
}

/// The view hint while lattice points are being edited.
pub(super) fn hint() -> String {
    tr("Click a lattice point · Shift-click: pick more · drag: move them across the view · Esc: done").to_owned()
}

impl ModelStudio {
    /// True while a Lattice's points are being edited in the view.
    pub(super) fn editing_lattice(&self) -> bool {
        self.doc
            .as_ref()
            .is_some_and(|doc| self.lattice.target(doc).is_some())
    }

    /// What the mouse does in the view while a Lattice's points are being
    /// edited, and the lattice drawn over the model. Clicks are the
    /// lattice's then, so the view's own pick is dropped from `event`.
    pub(super) fn lattice_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        event: &mut view::Event,
    ) {
        let (pressed, down, shift, escape) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.modifiers.shift,
                input.key_pressed(egui::Key::Escape),
            )
        });
        if escape {
            self.lattice.stop();
            if let Some(doc) = &mut self.doc {
                doc.end_modifier_edit();
            }
            return;
        }
        let over = event
            .pointer
            .is_some_and(|at| response.rect.contains(at) && response.contains_pointer());
        let mouse = Mouse {
            at: event.pointer.filter(|_| over || self.lattice.dragging()),
            pressed: pressed && over,
            down,
            shift,
        };
        let Some((points, size)) = self.lattice_mouse(&event.screen, mouse) else {
            return;
        };
        // The view's own clicks (picking objects) wait until it's done.
        if !matches!(event.action, view::ViewAction::Cursor(_)) {
            event.action = view::ViewAction::None;
        }
        paint(
            ui,
            response.rect,
            &event.screen,
            &points,
            size,
            &self.lattice.picked,
        );
    }

    /// Picks and drags lattice points with `mouse` on `screen`, and gives
    /// the points (after this frame's move) and the lattice's size to
    /// draw. `None` when no Lattice is being edited.
    pub(super) fn lattice_mouse(
        &mut self,
        screen: &Screen,
        mouse: Mouse,
    ) -> Option<(Vec<Vec3>, [u32; 3])> {
        let doc = self.doc.as_mut()?;
        let edit = &mut self.lattice;
        let Some(target) = edit.target(doc) else {
            if edit.editing.is_some() {
                edit.stop();
            }
            return None;
        };
        let (min, max) = edit.cage(doc, target)?;
        let (size, moves) = lattice_of(doc, target);
        let points = lattice_points(min, max, size, &moves);
        if mouse.pressed
            && edit.drag.is_none()
            && let Some(at) = mouse.at
        {
            match nearest(screen, &points, at) {
                Some(point) if mouse.shift && edit.picked.contains(&point) => {
                    edit.picked.remove(&point);
                }
                Some(point) => {
                    if !mouse.shift && !edit.picked.contains(&point) {
                        edit.picked.clear();
                    }
                    edit.picked.insert(point);
                    edit.drag = Some(Drag {
                        origin: points[point],
                        normal: screen.ray(at).direction,
                        start: moves.clone(),
                    });
                    doc.end_modifier_edit();
                }
                None if !mouse.shift => edit.picked.clear(),
                None => {}
            }
        }
        if let Some(drag) = &edit.drag {
            if !mouse.down {
                edit.drag = None;
                doc.end_modifier_edit();
            } else if let Some(at) = mouse.at
                && let Some(hit) = on_plane(screen, at, drag.origin, drag.normal)
            {
                let step = hit - drag.origin;
                let mut moved = drag.start.clone();
                moved.resize(points.len(), [0.0; 3]);
                for &point in &edit.picked {
                    moved[point] = (Vec3::from(moved[point]) + step).to_array();
                }
                if moved != moves {
                    let mut stack = doc.model.objects[target.0].modifiers.clone();
                    stack[target.1].kind = ModifierKind::Lattice { size, moves: moved };
                    doc.set_modifiers(tr("Move Lattice Points"), stack);
                }
            }
        }
        let (_, moves) = lattice_of(doc, target);
        Some((lattice_points(min, max, size, &moves), size))
    }
}

/// The mouse over the view, for [`ModelStudio::lattice_mouse`]: where it
/// is (if over the view or dragging), whether the left button went down
/// this frame and is down, and whether Shift is held.
#[derive(Clone, Copy)]
pub(super) struct Mouse {
    pub at: Option<egui::Pos2>,
    pub pressed: bool,
    pub down: bool,
    pub shift: bool,
}

/// The point of `points` nearest `at` on the view, if one is close enough.
fn nearest(screen: &Screen, points: &[Vec3], at: egui::Pos2) -> Option<usize> {
    points
        .iter()
        .enumerate()
        .filter_map(|(k, &point)| Some((k, screen.point(point)?.distance(at))))
        .filter(|&(_, distance)| distance <= PICK)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// Where the view ray through `at` meets the plane through `origin`
/// square to `normal`.
fn on_plane(screen: &Screen, at: egui::Pos2, origin: Vec3, normal: Vec3) -> Option<Vec3> {
    let ray = screen.ray(at);
    let facing = ray.direction.dot(normal);
    if facing.abs() < 1e-6 {
        return None;
    }
    let along = (origin - ray.origin).dot(normal) / facing;
    (along > 0.0).then(|| ray.origin + ray.direction * along)
}

/// The lattice's lines and points, the picked ones in the accent colour.
fn paint(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    points: &[Vec3],
    size: [u32; 3],
    picked: &BTreeSet<usize>,
) {
    let painter = ui.painter_at(rect);
    let accent = theme::palette(ui.ctx()).accent;
    let line = egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(150));
    for [a, b] in lattice_lines(size) {
        if let Some(segment) = screen.line(points[a], points[b]) {
            painter.line_segment(segment, line);
        }
    }
    for (k, &point) in points.iter().enumerate() {
        let Some(at) = screen.point(point) else {
            continue;
        };
        if picked.contains(&k) {
            painter.circle_filled(at, 5.0, accent);
            painter.circle_stroke(at, 5.0, egui::Stroke::new(1.0_f32, egui::Color32::WHITE));
        } else {
            painter.circle_filled(at, 3.5, egui::Color32::WHITE);
            painter.circle_stroke(at, 3.5, egui::Stroke::new(1.0_f32, egui::Color32::BLACK));
        }
    }
}
