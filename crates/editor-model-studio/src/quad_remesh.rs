//! Quad Remesh in Sculpt mode's Detail section (`mesh_edit::quad_remesh`,
//! tool comparison stage 8): the active object rebuilt as about a face
//! count of even quads on its surface, as one undo step. A sculpt's
//! many triangles become a clean quad base for Add Level, or a light
//! object to bake onto.

use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::{MAX_QUADS, MIN_QUADS, quad_remesh};
use eframe::egui;

use super::ModelStudio;
use super::sculpt_layers::merged_note;
use crate::responsive;
use crate::theme::{self, icons};

impl ModelStudio {
    /// The active object rebuilt as about `self.sculpt.quad_faces` quads,
    /// as one undo step ("Quad Remesh"). The status says what came of it.
    pub fn quad_remesh(&mut self) -> bool {
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let Some(mesh) = doc.mesh() else {
            return false;
        };
        let label = tr("Quad Remesh");
        let (done, status) = match quad_remesh(mesh, self.sculpt.quad_faces) {
            Ok(mesh) => {
                let faces = mesh.face_count();
                let done = tr_args(
                    "{label}: {faces} faces",
                    &[("label", &label), ("faces", &faces)],
                );
                // Regions don't carry over to new faces.
                if doc.put_mesh(label, mesh, Vec::new()) {
                    (true, format!("{done}. {}", merged_note(label)))
                } else {
                    (true, done)
                }
            }
            Err(why) => (false, why),
        };
        self.sculpt.status = Some(status);
        done
    }

    /// The face count and the Quad Remesh button.
    pub(super) fn quad_remesh_ui(&mut self, ui: &mut egui::Ui) {
        let mut run = false;
        responsive::form(ui, "studio sculpt quad remesh", |ui| {
            ui.label(tr("Quad faces"));
            ui.add(
                egui::DragValue::new(&mut self.sculpt.quad_faces)
                    .speed(10.0)
                    .range(MIN_QUADS..=MAX_QUADS),
            )
            .on_hover_text(tr("About how many quads Quad Remesh makes"));
            ui.end_row();
        });
        if ui
            .button(theme::with_icon(icons::GRID_FOUR, tr("Quad Remesh")))
            .on_hover_text(tr(
                "Rebuild the surface as even quads, about the count above, on its shape: a clean \
                 base for Add Level, or a light copy to bake onto (uvs and regions go)",
            ))
            .clicked()
        {
            run = true;
        }
        if run {
            self.quad_remesh();
        }
    }
}
