//! File ▸ Export as Model… and the Explorer's Export as Model…: the
//! selection (or a whole building, or the whole world) written as a `.glb`
//! an `.obj` or a USD `.usdz` for other programs (`mesh_edit::scene_export`), with each
//! part named as in the Explorer, its looks and textures, and lengths in
//! real metres.
//!
//! Before anything is written the window lists the assets in it whose
//! licence limits sharing them (from the Toolbox's records in
//! `.axcenity/asset-sources.json`) and those that came from an asset
//! library, which may be private; the parts using them can be left out.
//! Assets that ask for a credit get a `<name> credits.txt` beside the file.

use std::path::{Path, PathBuf};

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::scene_export::{
    self, ExportNode, ExportOptions, ExportReport, Scale, export_bounds, ground_middle,
};
use axcenity_toolbox::{license, provenance};
use eframe::egui;

use super::EditorApp;
use super::group_mesh::built_in_embedded;
use crate::theme::{self, icons};
use crate::widgets::{self, Role};

/// The file an export writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ModelFileFormat {
    /// glTF binary: one file with its textures inside.
    #[default]
    Glb,
    /// Wavefront OBJ with an `.mtl` and a textures folder beside it.
    Obj,
    /// USD: a `.usdz` with its textures inside, or (a path ending in
    /// `.usda`) the text layer with a textures folder beside it.
    Usd,
}

impl ModelFileFormat {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            ModelFileFormat::Glb => "glb",
            ModelFileFormat::Obj => "obj",
            ModelFileFormat::Usd => "usdz",
        }
    }
}

/// How an export is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExportSettings {
    pub format: ModelFileFormat,
    /// Real-world metres (true) or the engine's units.
    pub metres: bool,
    /// Keep world places (true) or stand it on the file's origin.
    pub keep_place: bool,
    /// Leave out the parts using assets whose licence limits sharing.
    pub leave_out_limited: bool,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: ModelFileFormat::Glb,
            metres: true,
            keep_place: false,
            leave_out_limited: false,
        }
    }
}

/// An asset in an export whose licence or source limits sharing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Limit {
    /// Its project path.
    pub path: String,
    /// Why, as a sentence: "CC BY-NC 4.0: not for anything sold".
    pub why: String,
    /// Its credit line, when its licence asks for one (it's written to
    /// the credits file and doesn't by itself stop sharing).
    pub credit: Option<String>,
    /// True when sharing it may not be allowed at all (an unknown or
    /// no-changes licence, or an asset library's piece), not only asks
    /// for a credit or limits selling.
    pub limits_sharing: bool,
    /// The parts (by node) that use it.
    pub nodes: Vec<usize>,
}

/// The Export as Model window's state.
#[derive(Default)]
pub(in crate::app) struct ExportModelWindow {
    pub open: bool,
    /// What's exported (`Workspace` for the whole world).
    pub roots: Vec<InstanceId>,
    pub settings: ExportSettings,
    /// Export the whole floor plan building a root is part of.
    pub whole_building: bool,
}

/// The topmost FloorPlan holding `id` (or `id` itself), if it's in one.
fn building_of(world: &axcenity_core::World, id: InstanceId) -> Option<InstanceId> {
    let mut found = None;
    let mut at = Some(id);
    while let Some(here) = at {
        let instance = world.get(here)?;
        if instance.class() == ClassName::FloorPlan {
            found = Some(here);
        }
        at = instance.parent();
    }
    found
}

/// `path` with no `#object` part.
fn file_of(path: &str) -> &str {
    path.split('#').next().unwrap_or_default()
}

impl EditorApp {
    /// Opens Export as Model for the selection (the whole world when
    /// nothing is selected).
    pub(in crate::app) fn export_model_with_dialog(&mut self) {
        let mut roots = self.selection.clone();
        if roots.is_empty() {
            roots.extend(self.selected);
        }
        let window = &mut self.export_model;
        window.roots = roots;
        window.whole_building = false;
        window.open = true;
    }

    /// What Export as Model writes for `window`: the roots, each once
    /// (one inside another is written with it), as whole buildings when
    /// asked.
    fn export_roots(&self) -> Vec<InstanceId> {
        let window = &self.export_model;
        let mut roots: Vec<InstanceId> = if window.roots.is_empty() {
            vec![self.world.workspace()]
        } else {
            window
                .roots
                .iter()
                .map(|&id| {
                    if window.whole_building {
                        building_of(&self.world, id).unwrap_or(id)
                    } else {
                        id
                    }
                })
                .filter(|&id| self.world.get(id).is_some())
                .collect()
        };
        roots.dedup();
        let all = roots.clone();
        roots.retain(|&id| {
            !all.iter()
                .any(|&other| other != id && self.world.is_descendant_of(id, other))
        });
        let mut seen = std::collections::HashSet::new();
        roots.retain(|id| seen.insert(*id));
        roots
    }

    /// `roots` and everything in them as the file's objects: each part,
    /// and each group holding parts, under its parent. Parts kept for
    /// Separate or Ungroup Mesh (not in the world) are left out. Returns
    /// the objects, each one's instance, and notes on what couldn't be
    /// carried.
    pub(in crate::app) fn export_nodes(
        &self,
        roots: &[InstanceId],
    ) -> (Vec<ExportNode>, Vec<InstanceId>, Vec<String>) {
        let mut nodes = Vec::new();
        let mut ids = Vec::new();
        let mut notes = Vec::new();
        for &root in roots {
            self.add_export_nodes(root, None, &mut nodes, &mut ids, &mut notes, 0);
        }
        (nodes, ids, notes)
    }

    fn add_export_nodes(
        &self,
        id: InstanceId,
        parent: Option<usize>,
        nodes: &mut Vec<ExportNode>,
        ids: &mut Vec<InstanceId>,
        notes: &mut Vec<String>,
        depth: usize,
    ) {
        let Some(instance) = self.world.get(id) else {
            return;
        };
        if depth > 256
            || instance.class() == ClassName::GroupedParts
            || axcenity_core::csg::in_union(&self.world, id)
        {
            return;
        }
        let start = nodes.len();
        let part = if instance.class().is_base_part() {
            match axcenity_mesh_edit::group_source_with(
                &self.world,
                &self.assets,
                id,
                built_in_embedded,
            ) {
                Ok((source, part_notes)) => {
                    notes.extend(part_notes);
                    Some(source)
                }
                Err(problem) => {
                    notes.push(format!("{problem}, so it was left out."));
                    None
                }
            }
        } else {
            None
        };
        nodes.push(ExportNode {
            name: instance.name().to_owned(),
            parent,
            part,
        });
        ids.push(id);
        for &child in instance.children() {
            self.add_export_nodes(child, Some(start), nodes, ids, notes, depth + 1);
        }
        // A group with no drawn part in it isn't written.
        let drawn = nodes[start..]
            .iter()
            .any(|node| node.part.as_ref().is_some_and(|part| part.drawn));
        if !drawn {
            nodes.truncate(start);
            ids.truncate(start);
        }
    }

    /// The project files each object of the export uses: its model, its
    /// material variant and its looks' textures.
    fn export_files(&self, nodes: &[ExportNode], ids: &[InstanceId]) -> Vec<(usize, String)> {
        let mut files = Vec::new();
        for (index, (node, &id)) in nodes.iter().zip(ids).enumerate() {
            let Some(part) = &node.part else {
                continue;
            };
            if let Some(instance) = self.world.get(id) {
                for property in ["MeshId", "MaterialVariant"] {
                    if let Some(path) = instance
                        .property(property)
                        .and_then(Value::as_str)
                        .filter(|path| !path.is_empty())
                    {
                        let resolved = self.assets.resolve(path);
                        files.push((index, file_of(&resolved).to_owned()));
                    }
                }
            }
            for look in &part.looks {
                for file in look.maps.files() {
                    files.push((index, file.to_owned()));
                }
            }
        }
        files.retain(|(_, path)| !path.is_empty() && !path.starts_with(':'));
        files
    }

    /// The assets of an export whose licence or source limits sharing
    /// them, each once with the parts using it, in path order.
    pub(in crate::app) fn export_limits(
        &self,
        nodes: &[ExportNode],
        ids: &[InstanceId],
    ) -> Vec<Limit> {
        let snapshot = self
            .project
            .as_ref()
            .and_then(|project| provenance::Snapshot::read(&project.folder).ok())
            .unwrap_or_default();
        let libraries: Vec<(String, PathBuf)> = self
            .asset_browser
            .library_folders()
            .map(|(name, folder)| (name.to_owned(), folder.to_path_buf()))
            .collect();
        let mut limits: Vec<Limit> = Vec::new();
        for (node, path) in self.export_files(nodes, ids) {
            if let Some(limit) = limits.iter_mut().find(|limit| limit.path == path) {
                if !limit.nodes.contains(&node) {
                    limit.nodes.push(node);
                }
                continue;
            }
            let limit = if let Some(record) = snapshot.source_of(&path) {
                let policy = license::policy(&record.license);
                let name = license::display(&record.license, &record.license_version);
                let mut reasons = Vec::new();
                if !policy.known {
                    reasons.push(tr("its license isn't known").to_owned());
                }
                if policy.known && !policy.modify {
                    reasons.push(tr("its license allows no changes").to_owned());
                }
                if policy.known && !policy.commercial {
                    reasons.push(tr("not for anything sold").to_owned());
                }
                if policy.share_alike {
                    reasons.push(tr("shared changes keep its license").to_owned());
                }
                let credit = policy.credit.then(|| {
                    license::credit_line(record, &provenance::source_name(&record.provider))
                });
                if credit.is_some() {
                    reasons.push(tr("credit its author").to_owned());
                }
                if reasons.is_empty() {
                    continue;
                }
                Limit {
                    path: path.clone(),
                    why: format!("{name}: {}", reasons.join(", ")),
                    credit,
                    limits_sharing: !policy.known || !policy.modify,
                    nodes: vec![node],
                }
            } else if let Some((library, _)) = libraries.iter().find(|(_, folder)| {
                axcenity_assets::safe_path(&path).is_some_and(|p| folder.join(p).is_file())
            }) {
                Limit {
                    path: path.clone(),
                    why: tr_args(
                        "from the asset library {library}, which may be private",
                        &[("library", library)],
                    ),
                    credit: None,
                    limits_sharing: true,
                    nodes: vec![node],
                }
            } else {
                continue;
            };
            limits.push(limit);
        }
        limits.sort_by(|a, b| a.path.cmp(&b.path));
        limits
    }

    /// Writes the export to `path` with `settings`, and returns what it
    /// wrote (also said in the Output).
    pub(in crate::app) fn write_model_export(
        &mut self,
        path: &Path,
        settings: ExportSettings,
    ) -> Result<ExportReport, String> {
        let roots = self.export_roots();
        let (mut nodes, ids, mut notes) = self.export_nodes(&roots);
        let limits = self.export_limits(&nodes, &ids);
        let mut credits: Vec<String> = Vec::new();
        let mut left_out = 0;
        for limit in &limits {
            if settings.leave_out_limited && limit.limits_sharing {
                for &node in &limit.nodes {
                    if nodes[node].part.take().is_some() {
                        left_out += 1;
                    }
                }
            } else if let Some(credit) = &limit.credit
                && !credits.contains(credit)
            {
                credits.push(credit.clone());
            }
        }
        let bounds = export_bounds(&nodes).ok_or_else(|| {
            tr("Nothing in it can be seen, so there's nothing to export.").to_owned()
        })?;
        let options = ExportOptions {
            scale: if settings.metres {
                Scale::Metres {
                    metres_per_unit: axcenity_core::units::METRES_PER_UNIT as f32,
                }
            } else {
                Scale::Units
            },
            origin: if settings.keep_place {
                axcenity_render::glam::Vec3::ZERO
            } else {
                ground_middle(bounds)
            },
        };
        let assets = &self.assets;
        let read = |file: &str| assets.read_file(file).ok();
        let folder = path.parent().unwrap_or(Path::new("."));
        let stem = path.file_stem().map_or_else(
            || "Model".to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let write = |file: PathBuf, bytes: &[u8]| {
            std::fs::write(&file, bytes)
                .map_err(|err| format!("Could not write {}: {err}", file.display()))
        };
        let mut report = match settings.format {
            ModelFileFormat::Glb => {
                let (bytes, report) = scene_export::export_glb(&nodes, &options, read);
                write(path.to_path_buf(), &bytes)?;
                report
            }
            ModelFileFormat::Obj => {
                let files = scene_export::export_obj(&nodes, &options, &stem, read);
                let plain = scene_export::plain_name(&stem);
                write(path.to_path_buf(), files.obj.as_bytes())?;
                write(folder.join(format!("{plain}.mtl")), files.mtl.as_bytes())?;
                for (file, bytes) in &files.textures {
                    let file = folder.join(file);
                    if let Some(parent) = file.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|err| format!("Could not make {}: {err}", parent.display()))?;
                    }
                    write(file, bytes)?;
                }
                files.report
            }
            ModelFileFormat::Usd => {
                let files = scene_export::export_usda(&nodes, &options, &stem, read);
                let text = path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("usda"));
                if text {
                    write(path.to_path_buf(), files.usda.as_bytes())?;
                    for (file, bytes) in &files.textures {
                        let file = folder.join(file);
                        if let Some(parent) = file.parent() {
                            std::fs::create_dir_all(parent).map_err(|err| {
                                format!("Could not make {}: {err}", parent.display())
                            })?;
                        }
                        write(file, bytes)?;
                    }
                } else {
                    let mut packed = vec![(
                        format!("{}.usda", scene_export::plain_name(&stem)),
                        files.usda.into_bytes(),
                    )];
                    packed.extend(files.textures);
                    let bytes = axcenity_convert::usd::pack_usdz(&packed)
                        .map_err(|err| format!("Could not write {}: {err}", path.display()))?;
                    write(path.to_path_buf(), &bytes)?;
                }
                files.report
            }
        };
        if !credits.is_empty() {
            let mut text = tr("Credits for the assets in this model:").to_owned();
            text.push_str("\n\n");
            for credit in &credits {
                text.push_str(credit);
                text.push('\n');
            }
            write(folder.join(format!("{stem} credits.txt")), text.as_bytes())?;
        }
        notes.append(&mut report.notes);
        report.notes = notes;
        if left_out > 0 {
            report.notes.push(format!(
                "{left_out} parts using assets whose license limits sharing were left out."
            ));
        }
        Ok(report)
    }

    /// Asks where, then writes the export and says how it went.
    fn export_model_to_file(&mut self) {
        let settings = self.export_model.settings;
        let roots = self.export_roots();
        let name = match roots.as_slice() {
            [one] if *one != self.world.workspace() => self
                .world
                .get(*one)
                .map_or_else(|| "Model".to_owned(), |i| i.name().to_owned()),
            _ => self
                .project
                .as_ref()
                .and_then(|project| project.folder.file_name())
                .map_or_else(|| "World".to_owned(), |n| n.to_string_lossy().into_owned()),
        };
        let extension = settings.format.extension();
        let mut dialog = rfd::FileDialog::new()
            .set_title(tr("Export as Model"))
            .set_file_name(format!("{name}.{extension}"))
            .add_filter(extension.to_uppercase(), &[extension]);
        if settings.format == ModelFileFormat::Usd {
            // The text layer too, with its textures in a folder beside it.
            dialog = dialog.add_filter("USDA", &["usda"]);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        match self.write_model_export(&path, settings) {
            Ok(report) => {
                self.output.info(format!(
                    "Exported {} parts ({} triangles, {} materials, {} textures) to {}.",
                    report.parts,
                    report.triangles,
                    report.materials,
                    report.textures,
                    path.display()
                ));
                for note in &report.notes {
                    self.output.warning(note.clone());
                }
                self.toasts.success(tr("Exported the model"));
                self.export_model.open = false;
            }
            Err(problem) => {
                self.output.error(problem);
                self.toasts
                    .error(tr("Could not export the model. Output says why."));
            }
        }
    }

    /// The Export as Model window, while it's open.
    pub(in crate::app) fn export_model_frame(&mut self, ctx: &egui::Context) {
        if !self.export_model.open {
            return;
        }
        let palette = theme::palette(ctx);
        let roots = self.export_roots();
        let in_building = self
            .export_model
            .roots
            .iter()
            .any(|&id| building_of(&self.world, id).is_some_and(|plan| plan != id));
        let (nodes, ids, _) = self.export_nodes(&roots);
        let parts = nodes.iter().filter(|node| node.part.is_some()).count();
        let limits = self.export_limits(&nodes, &ids);
        let what = match roots.as_slice() {
            [one] if *one == self.world.workspace() => tr("the whole world").to_owned(),
            [one] => self
                .world
                .get(*one)
                .map_or_else(String::new, |i| i.name().to_owned()),
            many => tr_args("{n} selected items", &[("n", &many.len())]),
        };
        let mut open = self.export_model.open;
        let mut export = false;
        widgets::tool_window(icons::FILE_ARROW_UP, tr("Export as Model"))
            .fit(440.0)
            .show(ctx, &mut open, |ui| {
                ui.label(tr_args(
                    "Writes {what} ({parts} parts) as one file for Blender, SketchUp, Unreal and other programs.",
                    &[("what", &what), ("parts", &parts)],
                ));
                ui.add_space(theme::space::S);
                let window = &mut self.export_model;
                widgets::segmented(
                    ui,
                    &mut window.settings.format,
                    &[
                        (ModelFileFormat::Glb, None, tr(".glb (one file)")),
                        (ModelFileFormat::Obj, None, tr(".obj + .mtl")),
                        (ModelFileFormat::Usd, None, tr(".usdz (USD)")),
                    ],
                );
                ui.add_space(theme::space::XS);
                widgets::segmented(
                    ui,
                    &mut window.settings.metres,
                    &[
                        (true, None, tr("Real size (meters)")),
                        (false, None, tr("Engine units")),
                    ],
                );
                ui.checkbox(
                    &mut window.settings.keep_place,
                    tr("Keep its place in the world"),
                )
                .on_hover_text(tr(
                    "Off: it stands on the file's origin, centered. On: it stays where it is in the world, for exporting pieces that go back together.",
                ));
                if in_building {
                    ui.checkbox(&mut window.whole_building, tr("Export the whole building"));
                }
                if !limits.is_empty() {
                    ui.add_space(theme::space::S);
                    ui.label(
                        egui::RichText::new(tr(
                            "Some assets in it have licenses that limit sharing them:",
                        ))
                        .color(palette.warning),
                    );
                    for limit in limits.iter().take(8) {
                        ui.label(
                            egui::RichText::new(format!("• {}: {}", limit.path, limit.why))
                                .color(palette.text_weak),
                        );
                    }
                    if limits.len() > 8 {
                        ui.label(tr_args("…and {n} more", &[("n", &(limits.len() - 8))]));
                    }
                    if limits.iter().any(|limit| limit.limits_sharing) {
                        ui.checkbox(
                            &mut window.settings.leave_out_limited,
                            tr("Leave out the parts that use the ones marked as limiting sharing"),
                        );
                    }
                    if limits.iter().any(|limit| limit.credit.is_some()) {
                        ui.label(
                            egui::RichText::new(tr(
                                "Credits are written to a text file beside the model.",
                            ))
                            .color(palette.text_weak),
                        );
                    }
                }
                ui.add_space(theme::space::S);
                let button = widgets::button(
                    Role::Primary,
                    Some(icons::FILE_ARROW_UP),
                    tr("Export…"),
                    &palette,
                );
                export = ui.add_enabled(parts > 0, button).clicked();
            });
        if !open {
            self.export_model.open = false;
        }
        if export {
            self.export_model_to_file();
        }
    }
}
