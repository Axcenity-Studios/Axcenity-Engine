//! The Sequencer tab's actions (Phase 51; the tab is `sequencer.rs`):
//! opening and making sequence files, writing each edit as one undo step,
//! putting a Sequence that plays the open file in the Workspace, and the
//! Scene view's preview.

use axcenity_anim::sequence::SequenceFile;

use super::openers::{Editor, unique_name};
use super::*;
use crate::asset_browser::AssetKind;
use crate::opener::{self, Create};
use crate::sequencer::{Picked, SequencerAction, SequencerScene, sequence_name, sequence_path};

impl EditorApp {
    pub(in crate::app) fn sequencer_pane(&mut self, ui: &mut egui::Ui) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        let entries = self.asset_browser.entries();
        let of_kind = |kind| -> Vec<String> {
            let mut paths: Vec<String> = entries
                .iter()
                .filter(|entry| entry.kind == kind)
                .map(|entry| entry.path.clone())
                .collect();
            paths.sort();
            paths
        };
        let files = of_kind(AssetKind::Sequence);
        let clips = of_kind(AssetKind::Animation);
        let levels = folder
            .as_deref()
            .map(axcenity_project::level_names)
            .unwrap_or_default();
        let presets = self.environment_presets.names(&self.assets).to_vec();
        let picked = self.selected.and_then(|id| Picked::of(&self.world, id));
        let cameras = crate::sequencer::cameras_in(&self.world);
        let (position, orientation) = self.viewport.camera_view();
        let scene = SequencerScene {
            files: &files,
            clips: &clips,
            levels: &levels,
            presets: &presets,
            picked,
            cameras: &cameras,
            world: &self.world,
            camera: (position, orientation),
            editable: folder.is_some() && !self.playing(),
        };
        let elsewhere = self.sequencer.drawn_frame_is(ui.ctx());
        let actions = self.sequencer.show(ui, &scene);
        for action in actions {
            match action {
                SequencerAction::Open(path) => self.open_sequence(&path),
                SequencerAction::New(name) => self.new_sequence(&name),
                SequencerAction::Insert(path) => self.insert_sequence(&path),
                SequencerAction::RenderMovie => self.open_render_movie(),
                SequencerAction::NewCamera => self.new_sequence_camera(),
            }
        }
        self.flush_sequence(ui.ctx());
        if !elsewhere {
            self.sequencer_opener(ui, &files);
        }
    }

    /// Notes the open sequence as recent, and with none open draws the
    /// start screen (also inside the Animation window's Sequencer view).
    pub(in crate::app) fn sequencer_opener(&mut self, ui: &mut egui::Ui, files: &[String]) {
        let open = self.sequencer.doc.as_ref().map(|doc| doc.path.clone());
        self.note_opened(Editor::Sequencer, 0, open.clone());
        if open.is_some() {
            return;
        }
        let creates = [Create::new(
            icons::PLUS,
            "New sequence",
            "A new cutscene in assets/sequences, opened here",
        )];
        match self.opener(ui, Editor::Sequencer, files, &creates) {
            Some(opener::Picked::Open(path)) => self.open_sequence(&path),
            Some(opener::Picked::Create(_)) => {
                let folder = self.project.as_ref().map(|project| project.folder.clone());
                let name = unique_name("Sequence", |name| {
                    folder
                        .as_ref()
                        .is_some_and(|f| f.join(sequence_path(name)).exists())
                });
                self.new_sequence(&name);
            }
            None => {}
        }
    }

    /// Writes the open sequence once the mouse is let go, as one undo step.
    pub(in crate::app) fn flush_sequence(&mut self, ctx: &egui::Context) {
        for error in std::mem::take(&mut self.sequencer.errors) {
            self.output.error(error);
        }
        for warning in std::mem::take(&mut self.sequencer.warnings) {
            self.output.warning(warning);
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        match self.sequencer.flush(ctx, &folder) {
            Some(Ok((path, before, after))) => {
                let label = format!("Edit {}", sequence_name(&path));
                self.history.record_files(
                    &mut self.world,
                    label,
                    vec![crate::history::TextChange {
                        path,
                        before: Some(before),
                        after: Some(after),
                    }],
                );
            }
            Some(Err(err)) => self
                .output
                .error(format!("Could not save the sequence: {err}")),
            None => {}
        }
    }

    /// Opens the sequence at `path` in the Sequencer tab.
    pub(in crate::app) fn open_sequence(&mut self, path: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let read = std::fs::read_to_string(folder.join(path))
            .map_err(|err| err.to_string())
            .and_then(|text| SequenceFile::from_json(&text).map_err(|err| err.0));
        match read {
            Ok(file) => {
                self.sequencer.open(path.to_owned(), file);
                self.layout.open(Pane::Sequencer);
            }
            Err(why) => self.output.error(format!("Could not open `{path}`: {why}")),
        }
    }

    /// Makes the sequence `name` (`assets/sequences/<name>.sequence.json`)
    /// as one undo step, and opens it.
    pub(in crate::app) fn new_sequence(&mut self, name: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let name = axcenity_anim::files::file_safe(name);
        let path = sequence_path(&name);
        if folder.join(&path).exists() {
            self.output
                .error(format!("There's already a sequence named `{name}`."));
            return;
        }
        let file = SequenceFile::new(crate::sequencer::NEW_DURATION);
        let text = file.to_json();
        if let Err(err) = axcenity_anim::files::write_file(&folder.join(&path), &text) {
            self.output.error(format!("Could not make `{path}`: {err}"));
            return;
        }
        self.record_asset_files(
            format!("Create {name}"),
            vec![crate::animation::store::FileDiff {
                path: path.clone(),
                before: None,
                after: Some(text),
            }],
            None,
        );
        self.sequencer.open(path.clone(), file);
        self.layout.open(Pane::Sequencer);
        self.output.info(format!(
            "Made the sequence `{path}`. Add camera cuts, sections and keys, then Insert puts \
             a Sequence that plays it in the World."
        ));
    }

    /// New camera from view: a Camera where the Scene view's camera is, in
    /// the Workspace (one undo step, selected), given to the picked shot or
    /// to a new shot at the playhead.
    pub(in crate::app) fn new_sequence_camera(&mut self) {
        if self.playing() || self.sequencer.doc.is_none() {
            return;
        }
        let workspace = self.world.workspace();
        self.insert(crate::tree::Insertable::Camera, Some(workspace));
        let Some(path) = self
            .selected
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::Camera)
            })
            .and_then(|id| axcenity_anim::sequence::binding_path(&self.world, id))
        else {
            return;
        };
        if let Some(doc) = &mut self.sequencer.doc {
            doc.use_camera(path);
        }
    }

    /// Puts a Sequence named after the file, playing it, in the Workspace.
    pub(in crate::app) fn insert_sequence(&mut self, path: &str) {
        if self.playing() {
            return;
        }
        let id = self
            .world
            .create(ClassName::Sequence)
            .expect("not a service");
        let _ = self.world.set_name(id, sequence_name(path));
        self.world
            .set_property(id, "SequenceId", Value::String(path.to_owned()))
            .expect("every Sequence has a SequenceId");
        let workspace = self.world.workspace();
        self.place_new(workspace, vec![id], "Insert Sequence".to_owned());
    }

    /// After an undo or redo changed the open sequence's file: shows it as
    /// it is now (or closes it, if it's gone).
    pub(in crate::app) fn sync_sequence(&mut self, files: &[crate::animation::store::FileDiff]) {
        let Some(path) = self.sequencer.doc.as_ref().map(|doc| doc.path.clone()) else {
            return;
        };
        let Some(file) = files.iter().find(|file| file.path == path) else {
            return;
        };
        match file.after.as_deref().map(SequenceFile::from_json) {
            Some(Ok(sequence)) => {
                if let Some(doc) = &mut self.sequencer.doc {
                    doc.show_file(sequence);
                }
            }
            Some(Err(_)) | None => self.sequencer.doc = None,
        }
    }

    /// Brings the Sequencer's preview up to date for the Scene view, and
    /// whether it shows: while it's on and the tab is open outside Play.
    /// Whether the Scene view shows the Sequencer's preview, so a change
    /// made there (or in Properties) is tried on it, not the edited world.
    pub(in crate::app) fn sequence_previewing(&self) -> bool {
        !self.playing() && self.layout.is_open(Pane::Sequencer) && self.sequencer.shown().is_some()
    }

    /// A change tried on the Sequencer's preview ([`Sequencer::try_change`]).
    ///
    /// [`Sequencer::try_change`]: crate::sequencer::Sequencer::try_change
    pub(in crate::app) fn sequence_edit(
        &mut self,
        changed: crate::gizmo::PartValues,
        objects: &[InstanceId],
    ) {
        self.sequencer.try_change(changed, objects);
    }

    /// Around the Scene view while it shows the Sequencer's preview: red
    /// with Record on (a change there keys), amber while changes aren't
    /// keyed yet (temporary), with a word on which at the top.
    pub(in crate::app) fn sequence_change_frame(&self, ctx: &egui::Context, rect: egui::Rect) {
        let Some(doc) = &self.sequencer.doc else {
            return;
        };
        let palette = theme::palette(ctx);
        let (color, text) = if doc.keys.recording {
            (palette.error, format!("{} Recording", icons::RECORD))
        } else if !doc.keys.pending().is_empty() {
            (
                palette.warning,
                format!(
                    "{} Temporary: not in the sequence until keyed",
                    icons::WARNING
                ),
            )
        } else {
            return;
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("sequence change frame"),
        ));
        painter.rect_stroke(
            rect,
            0,
            egui::Stroke::new(2.0_f32, color),
            egui::StrokeKind::Inside,
        );
        let top =
            rect.top() + super::viewport_bar::top_inset(self.viewport_bar, rect.width()) + 6.0;
        let galley = painter.layout_no_wrap(
            text,
            egui::FontId::proportional(theme::type_scale::BODY),
            color,
        );
        let at = egui::pos2(rect.center().x - galley.size().x / 2.0, top);
        let back = egui::Rect::from_min_size(at, galley.size()).expand2(egui::vec2(8.0, 4.0));
        painter.rect_filled(back, 4, palette.elevated);
        painter.rect_stroke(
            back,
            4,
            egui::Stroke::new(1.0_f32, color),
            egui::StrokeKind::Inside,
        );
        painter.galley(at, galley, color);
    }

    pub(in crate::app) fn update_sequence_preview(&mut self) -> bool {
        if self.playing() || !self.layout.is_open(Pane::Sequencer) {
            self.sequencer.preview_on &= self.layout.is_open(Pane::Sequencer);
            return false;
        }
        let revision = self.history.revision();
        self.sequencer
            .preview(&self.world, &self.assets, revision)
            .is_some()
    }
}
