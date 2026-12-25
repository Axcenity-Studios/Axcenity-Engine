//! File > Export > 360° Panorama…: the scene all round the editor's
//! camera as one equirectangular picture (`crate::panorama`), drawn on a
//! thread like the project's picture.

use std::path::PathBuf;

use eframe::egui;

use super::EditorApp;
use crate::panorama::{DEFAULT_WIDTH, PanoramaJob, Request};
use axcenity_locale::{tr, tr_args};

/// What's asked for and what's being drawn.
#[derive(Default)]
pub(super) struct Panorama {
    /// Where the picture goes, chosen this frame: it's started at the end
    /// of the frame, where the renderer's device is at hand.
    wanted: Option<PathBuf>,
    job: Option<PanoramaJob>,
}

impl EditorApp {
    /// Asks where to save the panorama, then draws it at the end of the
    /// frame.
    pub(in crate::app) fn export_panorama_with_dialog(&mut self) {
        if self.panorama.job.is_some() {
            self.toasts.warning(tr("A panorama is already being made."));
            return;
        }
        let name = self
            .project
            .as_ref()
            .and_then(|project| project.folder.file_name())
            .map_or("Panorama".to_owned(), |name| {
                format!("{} panorama", name.to_string_lossy())
            });
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr("Export 360° panorama"))
            .set_file_name(format!("{name}.jpg"))
            .add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("PNG", &["png"])
            .save_file()
        else {
            return;
        };
        self.panorama.wanted = Some(path);
    }

    /// Starts the panorama asked for this frame: the scene as the Scene
    /// View draws it (no grid, gizmos or icons), from its camera, at the
    /// exposure it shows now, without ray traced effects (the panorama's
    /// renderer is its own).
    pub(super) fn start_panorama(&mut self, render_state: Option<&eframe::egui_wgpu::RenderState>) {
        let Some(path) = self.panorama.wanted.take() else {
            return;
        };
        let Some(render_state) = render_state else {
            self.toasts.error(tr("Panoramas need the wgpu renderer."));
            return;
        };
        let camera = self.viewport.render_camera();
        let list = axcenity_scene::build_draw_list_posed(
            &self.world,
            &self.assets,
            camera,
            &axcenity_scene::Poses::new(),
            &mut self.viewport.terrain,
        );
        let request = Request {
            list,
            position: camera.position,
            heading: camera.look_at - camera.position,
            exposure: self.viewport.auto_exposure_now(),
            width: DEFAULT_WIDTH,
            path,
        };
        self.panorama.job = PanoramaJob::start(
            &render_state.device,
            &render_state.queue,
            request,
            self.graphics.without_ray_traced_effects(),
        );
        if self.panorama.job.is_some() {
            self.output.info("Making the 360° panorama…");
        } else {
            self.toasts
                .error(tr("Could not start the panorama. Output says why."));
            self.output
                .error("Could not start a thread to draw the panorama.");
        }
    }

    /// Says how the panorama went once its thread has saved it.
    pub(super) fn finish_panorama(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.panorama.job else {
            return;
        };
        let Some(result) = job.poll() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        };
        let path = job.path.display().to_string();
        match result {
            Ok(()) => {
                self.output.info(format!("Wrote the panorama to {path}."));
                self.toasts
                    .success(tr_args("Saved the panorama to {path}", &[("path", &path)]));
            }
            Err(error) => {
                self.output
                    .error(format!("Could not make the panorama {path}: {error}"));
                self.toasts
                    .error(tr("Could not make the panorama. Output says why."));
            }
        }
        self.panorama.job = None;
    }
}
