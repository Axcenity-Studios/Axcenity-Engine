//! The Model Studio tab's actions (Phase 55; the tab is `model_studio.rs`):
//! opening a model file, and saving it as a `.glb` as one step of the
//! editor's history, which MeshParts using it reload at once. A model with
//! modifiers (Phase 57) saves its sidecar too, and opens from it. Painted
//! maps (Phase 59) save as PNGs in `textures/` beside it, and their layers
//! in its sidecar folder. Bake (Phase 61) writes its maps there too, as a
//! step of its own.

use std::sync::Arc;

use axcenity_assets::ModelFormat;
use axcenity_mesh_edit::{ModelDoc, paint_folder, sidecar_path};
use eframe::egui_wgpu::RenderState;

use super::openers::Editor;
use super::*;
use crate::asset_browser::{AssetKind, AssetPayload};
use crate::history::BlobChange;
use crate::model_studio::{MaterialDropTarget, StudioAction, StudioDoc};
use crate::opener::Picked;

impl EditorApp {
    pub(in crate::app) fn model_studio_pane(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
    ) {
        let entries = self.asset_browser.entries();
        let of_kind = |kinds: &[AssetKind]| -> Vec<String> {
            let mut paths: Vec<String> = entries
                .iter()
                .filter(|entry| kinds.contains(&entry.kind))
                .map(|entry| entry.path.clone())
                .collect();
            paths.sort();
            paths
        };
        let models = of_kind(&[AssetKind::Model]);
        self.model_studio.images = of_kind(&[AssetKind::Image, AssetKind::Texture]);
        // Forward dragged/dropped material assets from the Assets panel.
        let dragged_mat = egui::DragAndDrop::payload::<AssetPayload>(ui.ctx())
            .filter(|payload| {
                payload.0.kind == AssetKind::Material
                    || payload.0.path.ends_with(".material.json")
                    || payload.0.path.ends_with(".vmat")
            })
            .map(|payload| payload.0.path.clone());
        let pointer_released = ui.input(|i| i.pointer.any_released());
        self.model_studio.dragged_material = dragged_mat.clone();
        self.model_studio.dropped_material = if pointer_released && dragged_mat.is_some() {
            dragged_mat
        } else {
            None
        };
        let editable = self.project.is_some() && !self.playing();
        let actions = self
            .model_studio
            .show(ui, render_state, &models, self.snap, editable);
        if self.model_studio.dropped_material.is_none() && pointer_released {
            let _ = egui::DragAndDrop::take_payload::<AssetPayload>(ui.ctx());
        }
        self.model_studio.dragged_material = None;
        self.model_studio.dropped_material = None;
        for notice in std::mem::take(&mut self.model_studio.notices) {
            self.output.info(notice);
        }
        for action in actions {
            self.studio_action(action);
        }
        let open = self.model_studio.doc.as_ref().map(|doc| doc.path.clone());
        self.note_opened(
            Editor::ModelStudio,
            0,
            open.clone().filter(|path| !path.is_empty()),
        );
        if open.is_none()
            && let Some(Picked::Open(path)) = self.opener(ui, Editor::ModelStudio, &models, &[])
        {
            self.open_in_model_studio(&path);
        }
    }

    /// Does what the Model Studio asked for.
    pub(in crate::app) fn studio_action(&mut self, action: StudioAction) {
        match action {
            StudioAction::Open(path) => self.open_in_model_studio(&path),
            StudioAction::Save => {
                self.save_model_studio();
            }
            StudioAction::BrushImage(path) => self.load_brush_image(&path),
            StudioAction::StampImage(path) => self.load_studio_stamp(&path),
            StudioAction::ProjectorImage(path) => self.load_studio_projector(&path),
            StudioAction::Bake => {
                self.bake_model_studio();
            }
            StudioAction::EditInBlender => {
                let unsaved = self
                    .model_studio
                    .doc
                    .as_ref()
                    .is_some_and(|doc| doc.unsaved() || doc.path.is_empty());
                let path = if unsaved {
                    self.save_model_studio()
                } else {
                    self.model_studio.doc.as_ref().map(|doc| doc.path.clone())
                };
                if let Some(path) = path {
                    self.edit_in_blender(&path);
                }
            }
            StudioAction::Reload(path) => {
                // Its edits were given up when the user chose to load it.
                if let Some(doc) = &mut self.model_studio.doc {
                    doc.mark_saved();
                }
                self.open_in_model_studio(&path);
            }
            StudioAction::ApplyMaterialAsset { path, target } => {
                self.apply_material_asset_to_studio(&path, target);
            }
        }
    }

    /// Loads a `.material.json` (or `.vmat`) asset and applies it to a Model
    /// Studio material slot or face selection.
    fn apply_material_asset_to_studio(&mut self, path: &str, target: MaterialDropTarget) {
        let name = std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Material")
            .trim_end_matches(".material")
            .to_owned();
        let mut model_mat = axcenity_assets::ModelMaterial {
            name,
            ..axcenity_assets::ModelMaterial::default()
        };
        if let Some(mat) = self.assets.material(path) {
            model_mat.base_color = [mat.color[0], mat.color[1], mat.color[2], mat.opacity];
            model_mat.metalness = mat.metalness;
            model_mat.roughness = mat.roughness;
            model_mat.emissive = [
                mat.emissive_color[0] * mat.emissive_strength,
                mat.emissive_color[1] * mat.emissive_strength,
                mat.emissive_color[2] * mat.emissive_strength,
            ];
            model_mat.double_sided = mat.double_sided;
            model_mat.uv_scale = mat.tiling;
            model_mat.uv_offset = mat.offset;
        }
        self.model_studio.apply_loaded_material(target, model_mat);
    }

    /// Opens the model at `mesh_id` (a project path or asset ID, maybe
    /// with a `#` pick, whose first object becomes the active one) in the
    /// Model Studio. An FBX saves as a `.glb` beside it.
    pub(in crate::app) fn open_in_model_studio(&mut self, mesh_id: &str) {
        if self.load_into_model_studio(mesh_id) {
            self.layout.open(Pane::ModelStudio);
        }
    }

    /// The Animation tab's Rig view asked for `mesh_id`: opens it in the
    /// Model Studio (without bringing its tab up) in Armature mode.
    pub(in crate::app) fn open_rig_in_model_studio(&mut self, mesh_id: &str) {
        if self.load_into_model_studio(mesh_id)
            && let Some(doc) = &mut self.model_studio.doc
        {
            doc.set_mode(crate::model_studio::Mode::Armature);
        }
    }

    /// Opens `mesh_id` in the Model Studio's state (see
    /// [`Self::open_in_model_studio`]). False if it couldn't be opened.
    fn load_into_model_studio(&mut self, mesh_id: &str) -> bool {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return false;
        };
        let mesh_id = &*self.assets.resolve(mesh_id);
        let (file, pick) = mesh_id.split_once('#').unwrap_or((mesh_id, ""));
        let Some(format) = ModelFormat::of(std::path::Path::new(file)) else {
            self.output.error(format!("`{file}` isn't a model file."));
            return false;
        };
        let Some(relative) = axcenity_assets::safe_path(file) else {
            return false;
        };
        let disk = folder.join(&relative);
        let opened = std::fs::read(&disk)
            .map_err(|err| err.to_string())
            .and_then(|bytes| {
                let parent = disk.parent().unwrap_or(&folder);
                let model =
                    ModelDoc::open(&bytes, parent, format).map_err(|err| err.to_string())?;
                Ok((model, bytes))
            });
        let (mut model, bytes) = match opened {
            Ok(opened) => opened,
            Err(why) => {
                self.output.error(format!(
                    "Could not open `{file}` in the Model Studio: {why}"
                ));
                return false;
            }
        };
        // A `.glb` saves over itself; an FBX or `.gltf` as a `.glb` beside it.
        let glb = studio_path_of(file);
        let same_file = glb == file;
        // Each object's own mesh and modifiers, from the sidecar.
        let sidecar = sidecar_path(file);
        // Paint layers are files in the sidecar folder.
        let layers =
            folder.join(axcenity_assets::safe_path(&paint_folder(file)).unwrap_or_default());
        let mut read_layer = |name: &str| {
            let name = axcenity_assets::safe_file_name(name)?;
            std::fs::read(layers.join(name)).ok()
        };
        if same_file
            && let Some(sidecar_bytes) = axcenity_assets::safe_path(&sidecar)
                .and_then(|path| std::fs::read(folder.join(path)).ok())
            && let Err(why) = model.read_sidecar_with(&sidecar_bytes, &bytes, &mut read_layer)
        {
            self.output.warning(format!(
                "`{sidecar}` wasn't used, so modifiers are already applied (and seams, pins and second uvs are gone): {why}."
            ));
        }
        let mut doc = StudioDoc::new(glb.clone(), model, same_file);
        // A model's own images are named as files beside it (where Import
        // copies them out to), which a model opened from elsewhere hasn't.
        doc.embedded_textures = embedded_textures_for(&glb, &bytes, format);
        // The picked object, by the last name in its path.
        if let Some(first) = pick.split(',').next().filter(|first| !first.is_empty()) {
            let name = first.rsplit('/').next().unwrap_or(first);
            if let Some(index) = doc
                .model
                .objects
                .iter()
                .position(|o| o.name == name && o.mesh.is_some())
            {
                doc.click_object(Some(index), false);
            }
        }
        if !same_file {
            self.output
                .info(format!("`{file}` will be saved as `{glb}`."));
        }
        self.model_studio.open(doc);
        true
    }

    /// Writes the Studio's model to its `.glb` (a new model goes in
    /// `assets/models`), as one undo step of the editor, and reloads it in
    /// every MeshPart using it. Returns the path written.
    pub(in crate::app) fn save_model_studio(&mut self) -> Option<String> {
        let (folder, path) = self.model_studio_path()?;
        let doc = self.model_studio.doc.as_mut()?;
        // Painted maps flattened to PNGs, which the materials then use.
        let textures = doc.model.bake_paint(&path);
        let bytes = doc.model.write_glb();
        // The sidecar goes with it, or an old one goes once nothing needs it.
        let sidecar = sidecar_path(&path);
        let sidecar_bytes = doc.model.write_sidecar(&bytes);
        let mut files: Vec<(String, Option<Vec<u8>>)> = vec![
            (path.clone(), Some(bytes)),
            (sidecar.clone(), sidecar_bytes),
        ];
        files.extend(textures.into_iter().map(|(file, png)| (file, Some(png))));
        // The images embedded in the file it came from, as the files the
        // saved model names, where they aren't there yet (found in the
        // showcase shoot: a reloaded model's textures were missing).
        for (file, content) in &doc.embedded_textures {
            let there = axcenity_assets::safe_path(file).is_some_and(|p| folder.join(p).exists());
            if !there && !files.iter().any(|(written, _)| written == file) {
                files.push((file.clone(), Some(content.clone())));
            }
        }
        // The paint layers, in place of the ones there (a deleted layer's
        // file goes).
        let layers = paint_folder(&path);
        let mut layer_files: Vec<(String, Option<Vec<u8>>)> = doc
            .model
            .paint_files()
            .into_iter()
            .map(|(name, png)| (format!("{layers}/{name}"), Some(png)))
            .collect();
        if let Some(disk) = axcenity_assets::safe_path(&layers).map(|p| folder.join(p))
            && let Ok(entries) = std::fs::read_dir(disk)
        {
            for entry in entries.flatten() {
                let old = format!("{layers}/{}", entry.file_name().to_string_lossy());
                if !layer_files.iter().any(|(file, _)| *file == old) {
                    layer_files.push((old, None));
                }
            }
        }
        files.extend(layer_files);
        let changes = self.write_studio_files(&folder, &files)?;
        if let Some((_, Some(bytes))) = files.first() {
            self.model_studio.note_written(bytes);
        }
        // An emptied sidecar folder goes too.
        if let Some(disk) = axcenity_assets::safe_path(&layers).map(|p| folder.join(p)) {
            let _ = std::fs::remove_dir(disk);
        }
        let doc = self.model_studio.doc.as_mut()?;
        doc.mark_saved();
        let name = doc.name().to_owned();
        self.history
            .record_blobs(&mut self.world, format!("Save {name}"), changes);
        // Taken in now, not when the watcher notices: MeshParts using it
        // draw the new version this frame.
        self.asset_file_changed(&path);
        self.asset_browser.refresh();
        self.output.info(format!("Saved `{path}`."));
        Some(path)
    }

    /// Edit in Blender (R15.4, `blender.rs`): opens the project model at
    /// `mesh_id` (a path or asset ID, a pick ignored) in Blender, found
    /// from Settings > External tools. Only a `.glb` goes: Blender writes
    /// it back in place.
    pub(in crate::app) fn edit_in_blender(&mut self, mesh_id: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let mesh_id = &*self.assets.resolve(mesh_id);
        let file = mesh_id.split_once('#').map_or(mesh_id, |(file, _)| file);
        if !file.to_ascii_lowercase().ends_with(".glb") {
            self.output.warning(format!(
                "Edit in Blender opens .glb files. Open `{file}` in the Model Studio and save \
                 it as a .glb first."
            ));
            return;
        }
        match crate::blender::edit_in_blender(&self.blender_path, &folder, file) {
            Ok(blender) => self.output.info(format!(
                "Opened `{file}` in Blender ({}). Save there (Ctrl+S) to send it back.",
                blender.display()
            )),
            Err(why) => self.output.error(why),
        }
    }

    /// The model file at `path` changed on disk: the Model Studio offers to
    /// load it again if it's the one open (and not the editor's own save).
    pub(in crate::app) fn model_studio_file_changed(&mut self, path: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let open = self
            .model_studio
            .doc
            .as_ref()
            .is_some_and(|doc| doc.path == path);
        if !open {
            return;
        }
        let bytes =
            axcenity_assets::safe_path(path).and_then(|p| std::fs::read(folder.join(p)).ok());
        self.model_studio.file_changed(path, bytes.as_deref());
    }

    /// The project folder and the path the Studio's model saves at, which a
    /// new model is given now (in `assets/models`, named after its first
    /// object).
    fn model_studio_path(&mut self) -> Option<(std::path::PathBuf, String)> {
        let folder = self
            .project
            .as_ref()
            .map(|project| project.folder.clone())?;
        let doc = self.model_studio.doc.as_mut()?;
        if doc.path.is_empty() {
            let name = doc
                .model
                .objects
                .first()
                .map_or("Model".to_owned(), |o| o.name.clone());
            let name = axcenity_assets::safe_file_name(&name).unwrap_or_else(|| "Model".to_owned());
            let models = folder.join(axcenity_assets::MODELS_FOLDER);
            let file = axcenity_assets::unique_file_name(&format!("{name}.glb"), |taken| {
                models.join(taken).exists()
            });
            doc.path = format!("{}/{file}", axcenity_assets::MODELS_FOLDER);
        }
        let path = doc.path.clone();
        Some((folder, path))
    }

    /// Writes (or, for `None`, deletes) each project file, and returns the
    /// changes for one history step. `None`, with the error in the Output,
    /// if one couldn't be written.
    fn write_studio_files(
        &mut self,
        folder: &std::path::Path,
        files: &[(String, Option<Vec<u8>>)],
    ) -> Option<Vec<BlobChange>> {
        let mut changes = Vec::new();
        for (file, after) in files {
            let disk = folder.join(axcenity_assets::safe_path(file)?);
            let before = std::fs::read(&disk).ok();
            if before.is_none() && after.is_none() {
                continue;
            }
            let written = match after {
                Some(after) => disk
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&disk, after)),
                None => std::fs::remove_file(&disk),
            };
            if let Err(err) = written {
                self.output.error(format!("Could not save `{file}`: {err}"));
                return None;
            }
            changes.push(BlobChange {
                path: file.clone(),
                before: before.map(Arc::new),
                after: after.clone().map(Arc::new),
            });
        }
        Some(changes)
    }

    /// Bakes the Studio's reference onto its active object (a step of the
    /// Studio's undo) and writes the maps as PNGs beside the model (a step
    /// of the editor's history). Returns the files written.
    pub(in crate::app) fn bake_model_studio(&mut self) -> Option<Vec<String>> {
        let (folder, path) = self.model_studio_path()?;
        let settings = self.model_studio.bake.settings.clone();
        let doc = self.model_studio.doc.as_mut()?;
        let report = match doc.bake(&path, &settings) {
            Ok(report) => report,
            Err(why) => {
                self.output.error(format!("Could not bake: {why}"));
                self.model_studio.bake.status = Some(why);
                return None;
            }
        };
        let name = doc.model.objects[doc.active].name.clone();
        let files: Vec<(String, Option<Vec<u8>>)> = report
            .files
            .iter()
            .map(|(file, png)| (file.clone(), Some(png.clone())))
            .collect();
        let changes = self.write_studio_files(&folder, &files)?;
        self.history
            .record_blobs(&mut self.world, format!("Bake {name}"), changes);
        for (file, _) in &files {
            self.asset_file_changed(file);
        }
        self.asset_browser.refresh();
        for warning in report.warnings() {
            self.output.warning(format!("Bake {name}: {warning}"));
        }
        self.output.info(format!(
            "Baked {} maps onto {name}. Save the model to keep them on it.",
            files.len()
        ));
        self.model_studio.bake_done(&report);
        Some(files.into_iter().map(|(file, _)| file).collect())
    }

    /// Reads the project image at `path` as the Model Studio's brush image.
    fn load_brush_image(&mut self, path: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let read = axcenity_assets::safe_path(path)
            .ok_or_else(|| "it isn't inside the project".to_owned())
            .and_then(|relative| std::fs::read(folder.join(relative)).map_err(|e| e.to_string()))
            .and_then(|bytes| crate::model_studio::paint::brush_image(path, &bytes));
        match read {
            Ok(image) => self.model_studio.paint.brush.image = Some(image),
            Err(why) => self
                .output
                .error(format!("Could not use `{path}` as a brush image: {why}")),
        }
    }

    /// Reads a project image as the Model Studio brush's stamp.
    fn load_studio_stamp(&mut self, path: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let read = axcenity_assets::safe_path(path)
            .ok_or_else(|| "it isn't inside the project".to_owned())
            .and_then(|relative| std::fs::read(folder.join(relative)).map_err(|e| e.to_string()))
            .and_then(|bytes| self.model_studio.use_stamp_image(path, &bytes));
        if let Err(why) = read {
            self.output
                .error(format!("Could not use `{path}` as a stamp: {why}"));
        }
    }

    /// Reads a project image as the Model Studio's Sculpt Projector.
    fn load_studio_projector(&mut self, path: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let read = axcenity_assets::safe_path(path)
            .ok_or_else(|| "it isn't inside the project".to_owned())
            .and_then(|relative| std::fs::read(folder.join(relative)).map_err(|e| e.to_string()))
            .and_then(|bytes| self.model_studio.use_projector_image(path, &bytes));
        if let Err(why) = read {
            self.output.error(format!(
                "Could not use `{path}` as the Projector's image: {why}"
            ));
        }
    }
}

/// The path the Model Studio opens `mesh_id` (a resolved project path, maybe
/// with a `#` pick) as: the `.glb` it saves to.
pub(in crate::app) fn studio_path_of(mesh_id: &str) -> String {
    let file = mesh_id.split_once('#').map_or(mesh_id, |(file, _)| file);
    format!(
        "{}.glb",
        file.rsplit_once('.').map_or(file, |(stem, _)| stem)
    )
}

/// The images embedded in a model file's `bytes`, as the project files a
/// `.glb` saved at `glb` names for them (`textures/…` in its folder,
/// [`axcenity_assets::Image::file`]) and their bytes.
pub(in crate::app) fn embedded_textures_for(
    glb: &str,
    bytes: &[u8],
    format: ModelFormat,
) -> Vec<(String, Vec<u8>)> {
    let folder = glb.rsplit_once('/').map_or("", |(folder, _)| folder);
    axcenity_assets::embedded_files(bytes, format)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, content)| {
            let file = match folder {
                "" => format!("{}/{name}", axcenity_assets::TEXTURES_FOLDER),
                folder => format!("{folder}/{}/{name}", axcenity_assets::TEXTURES_FOLDER),
            };
            (file, content)
        })
        .collect()
}
