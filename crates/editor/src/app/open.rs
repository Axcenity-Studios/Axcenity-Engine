//! Opening an Instance from the Explorer (cohesion pass CW3.2): the one
//! place that picks its editor (`explorer::opens_with`) and shows a tab
//! that's already open rather than another.

use super::*;
use crate::explorer::{Opens, opens_with, scene_bounds};

impl EditorApp {
    /// Opens `id` as a double-click on its Explorer row does: a script in
    /// its tab, UI in the UI Designer, an Animation's clip or an Animator's
    /// state machine in the Animation tab, a Camera looked through, and
    /// anything else in the scene selected and framed in the viewport.
    pub(in crate::app) fn open_instance(&mut self, ctx: &egui::Context, id: InstanceId) {
        let world = shown(&self.world, &self.play);
        let opens = opens_with(world, id);
        let bounds = scene_bounds(world, id);
        match opens {
            Opens::Script => self.open_script_instance(id),
            Opens::UiDesigner => {
                self.select_from_viewport(Some(id));
                self.layout.open(Pane::UiDesigner);
            }
            Opens::Clip(path) => {
                self.select_from_viewport(Some(id));
                self.open_animation_clip(&path, false);
            }
            Opens::StateMachine => {
                self.select_from_viewport(Some(id));
                self.open_animator_controller(id);
            }
            Opens::View => {
                let Some((center, radius)) = bounds else {
                    return;
                };
                self.select_from_viewport(Some(id));
                let seconds = if ctx.global_style().animation_time > 0.0 {
                    FRAME_SECONDS
                } else {
                    0.0
                };
                let now = ctx.input(|input| input.time);
                self.viewport.frame(center, radius, now, seconds);
                self.layout.open(Pane::Scene);
                ctx.request_repaint();
            }
            Opens::Camera => {
                self.select_from_viewport(Some(id));
                self.look_through(id);
                self.layout.open(Pane::Scene);
                ctx.request_repaint();
            }
            Opens::Nothing => {}
        }
    }
}

impl EditorApp {
    /// Follows a code tab's Go to Definition (G4) out of the tab: an
    /// Instance opens as a double-click on its Explorer row opens it (a
    /// script in its tab, anything else selected and framed), and an API
    /// member or global opens its entry in Help > Learn's API page.
    pub(in crate::app) fn go_to_definition(
        &mut self,
        ctx: &egui::Context,
        definition: crate::script_completion::Definition,
    ) {
        use crate::script_completion::Definition;
        match definition {
            Definition::Instance(id) => self.open_instance(ctx, id),
            Definition::Api(name) => {
                self.start.look_up_reference(&name);
                self.learn_open = true;
            }
            // The tab moved its own cursor.
            Definition::Here(_) => {}
        }
    }
}

/// How long the camera takes to swing round to a double-clicked object.
const FRAME_SECONDS: f32 = 0.45;

impl EditorApp {
    /// Shows `id` alone in the Object Viewer tab (cohesion pass CW5.2),
    /// a copy of it as it is now, and brings the tab forward.
    pub(in crate::app) fn view_instance(&mut self, id: InstanceId) {
        let world = shown(&self.world, &self.play);
        let name = world
            .get(id)
            .map_or_else(String::new, |instance| instance.name().to_owned());
        if self.object_viewer.show_instance(world, id) {
            self.layout.open(Pane::ObjectViewer);
        } else {
            self.output.info(format!(
                "{name} has no part to look at in the Object Viewer."
            ));
        }
    }

    /// Shows the model, prefab or material file at `path` in the Object Viewer tab.
    pub(in crate::app) fn view_asset(&mut self, path: &str) {
        use crate::asset_browser::look::{self, Found};
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let kind = if path.ends_with(crate::asset_browser::PREFAB_SUFFIX) {
            crate::asset_browser::AssetKind::Prefab
        } else if path.ends_with(axcenity_assets::MATERIAL_SUFFIX) {
            crate::asset_browser::AssetKind::Material
        } else {
            crate::asset_browser::AssetKind::Model
        };
        let shown = match look::subject(kind, path, &self.assets, true) {
            Found::Ready(subject) => subject.show_in(&mut self.object_viewer),
            Found::Loading => false,
            Found::Failed(err) => {
                self.output.error(format!("Can't view {name}: {err}"));
                return;
            }
        };
        if shown {
            self.layout.open(Pane::ObjectViewer);
        } else {
            self.output.info(format!(
                "{name} has no part to look at in the Object Viewer."
            ));
        }
    }
}
