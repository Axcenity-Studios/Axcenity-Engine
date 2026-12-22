//! The Motion Set section of a Motion Matching state's settings (MM5):
//! which set the state picks frames from, the set itself, and its
//! database.
//!
//! - **Set**: picked from the project's `*.motionset.json` files, or made
//!   from the state machine's own clips.
//! - **Editing**: each clip's mirrored copy, tags and the stretches never
//!   picked, the clips in the set, how much each feature counts and the
//!   frame rate. A change is written once the gesture ends (nothing held,
//!   nothing typed in), like the rest of the Animation tab, so the
//!   preview binds the set again.
//! - **Build**: builds the database on the preview model's skeleton, as a
//!   game would, and shows what it holds: each clip's frames, how many
//!   may be picked, its tags, and the time and memory it took.

use axcenity_locale::tr;
use std::path::Path;
use std::time::Instant;

use axcenity_anim::files::clip_name;
use axcenity_anim::motion_db::MotionDatabase;
use axcenity_anim::motion_set::{
    FeatureWeights, MOTION_SET_EXTENSION, MotionClip, MotionSetFile, SearchKind,
};
use axcenity_assets::{Assets, Rig};
use eframe::egui;

use crate::theme::icons;

/// What a Build found.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub clips: Vec<BuiltClip>,
    pub frames: usize,
    pub usable: usize,
    pub bytes: usize,
    pub seconds: f64,
    /// Clips left out, and why.
    pub problems: Vec<String>,
}

/// One clip of a built database (a mirrored copy is its own).
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltClip {
    pub name: String,
    pub mirrored: bool,
    pub frames: usize,
    pub usable: usize,
    pub tags: Vec<String>,
}

/// The section's state while a state machine is open.
pub struct MotionSetPanel {
    /// The set as read, and from where; read again when the state names
    /// another or after a write.
    read: Option<(String, Result<MotionSetFile, String>)>,
    /// The set has changes not yet written.
    dirty: bool,
    /// The last Build, of which set.
    built: Option<(String, Result<Built, String>)>,
    /// The clip picked to add.
    adding: String,
    /// A tag being typed for a clip.
    tagging: Option<(usize, String)>,
    /// How the preview moves, as there's no controller: the model file's
    /// units a second, and degrees to the left.
    pub walk_speed: f32,
    pub walk_turn: f32,
    /// Counts the set's writes, so the preview binds it again.
    pub written: u64,
}

impl Default for MotionSetPanel {
    fn default() -> Self {
        Self {
            read: None,
            dirty: false,
            built: None,
            adding: String::new(),
            tagging: None,
            walk_speed: 0.0,
            walk_turn: 0.0,
            written: 0,
        }
    }
}

/// A free path for a new set next to the state machine at `machine`.
pub fn new_set_path(project: &Path, machine: &str) -> String {
    let folder = machine.rsplit_once('/').map_or("", |(folder, _)| folder);
    let name = machine.rsplit('/').next().unwrap_or(machine);
    let stem = name
        .split('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Locomotion");
    (1u32..)
        .map(|n| {
            let stem = if n == 1 {
                stem.to_owned()
            } else {
                format!("{stem} {n}")
            };
            if folder.is_empty() {
                format!("{stem}{MOTION_SET_EXTENSION}")
            } else {
                format!("{folder}/{stem}{MOTION_SET_EXTENSION}")
            }
        })
        .find(|path| !project.join(path).exists())
        .expect("some number is free")
}

/// A set of `clips`, each tagged with its name, with mirrored copies: a
/// start that's usually enough for locomotion.
pub fn set_from_clips(clips: &[String]) -> MotionSetFile {
    let mut set = MotionSetFile::default();
    for clip in clips {
        if set.clips.iter().any(|c| &c.clip == clip) {
            continue;
        }
        let mut entry = MotionClip::new(clip.clone());
        entry.tags = vec![clip_name(clip).to_owned()];
        entry.mirror = true;
        set.clips.push(entry);
    }
    set
}

pub fn read_set(project: &Path, path: &str) -> Result<MotionSetFile, String> {
    let text = std::fs::read_to_string(project.join(path)).map_err(|err| err.to_string())?;
    MotionSetFile::from_json(&text).map_err(|err| err.0)
}

pub fn write_set(project: &Path, path: &str, set: &MotionSetFile) -> std::io::Result<()> {
    axcenity_anim::files::write_file(&project.join(path), &set.to_json())
}

/// Builds `set`'s database on `rig` (without the disk cache), as a game
/// would, and says what it holds.
pub fn build(assets: &Assets, set: &MotionSetFile, rig: &Rig) -> Result<Built, String> {
    let started = Instant::now();
    let rigs = assets.rig_definitions();
    let (db, problems) = MotionDatabase::build(set, rig, &rigs, |clip| {
        axcenity_anim::load_clip(assets, clip)
    })?;
    let seconds = started.elapsed().as_secs_f64();
    let usable_in = |first: usize, count: usize| {
        db.frames[first..first + count]
            .iter()
            .filter(|frame| frame.usable)
            .count()
    };
    Ok(Built {
        clips: db
            .clips
            .iter()
            .map(|clip| BuiltClip {
                name: clip_name(&clip.path).to_owned(),
                mirrored: clip.mirrored,
                frames: clip.count,
                usable: usable_in(clip.first, clip.count),
                tags: clip.tags.clone(),
            })
            .collect(),
        frames: db.frames.len(),
        usable: db.frames.iter().filter(|frame| frame.usable).count(),
        bytes: db.bytes(),
        seconds,
        problems,
    })
}

impl MotionSetPanel {
    /// The set at `path`, read when it's not the one read last.
    fn set(&mut self, project: &Path, path: &str) -> Option<&mut MotionSetFile> {
        if self.read.as_ref().is_none_or(|(read, _)| read != path) {
            self.read = Some((path.to_owned(), read_set(project, path)));
            self.dirty = false;
            self.tagging = None;
        }
        self.read.as_mut()?.1.as_mut().ok()
    }

    /// The set read, to change as the section would; it's written at the
    /// next settled frame.
    #[cfg(test)]
    pub fn edit(&mut self) -> Option<&mut MotionSetFile> {
        self.dirty = true;
        self.read.as_mut()?.1.as_mut().ok()
    }

    /// Writes the set if it changed and nothing is held or typed in.
    /// Returns whether it wrote.
    pub fn write_if_settled(
        &mut self,
        ctx: &egui::Context,
        project: &Path,
    ) -> std::io::Result<bool> {
        let busy = ctx.input(|input| input.pointer.any_down())
            || ctx.memory(|memory| memory.focused().is_some());
        if !self.dirty || busy {
            return Ok(false);
        }
        self.write_now(project)
    }

    /// Writes the set if it changed. Returns whether it wrote.
    pub fn write_now(&mut self, project: &Path) -> std::io::Result<bool> {
        let Some((path, Ok(set))) = &self.read else {
            return Ok(false);
        };
        if !self.dirty {
            return Ok(false);
        }
        write_set(project, path, set)?;
        self.dirty = false;
        self.written += 1;
        Ok(true)
    }

    /// The section. `set` is the state's Motion Set path, which the picker
    /// and New change; `machine` is the state machine's path, and
    /// `machine_clips` the clips its other states play.
    #[allow(clippy::too_many_arguments)] // Each is a different input to the section.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        assets: &Assets,
        rig: Option<&Rig>,
        sets: &[String],
        clips: &[String],
        machine: &str,
        machine_clips: &[String],
        set: &mut String,
    ) -> Result<(), String> {
        ui.add_space(4.0);
        ui.strong(format!("{} Motion Set", icons::DATABASE));
        crate::responsive::form(ui, "motion set pick", |ui| {
            ui.label(tr("Set"));
            let shown = if set.is_empty() {
                "(none)".to_owned()
            } else {
                clip_name(set).to_owned()
            };
            egui::ComboBox::from_id_salt("motion set picker")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for path in sets {
                        if ui
                            .selectable_label(set == path, clip_name(path))
                            .on_hover_text(path)
                            .clicked()
                        {
                            set.clone_from(path);
                        }
                    }
                });
            ui.end_row();
        });
        if ui
            .button(format!("{} New from this state machine's clips", icons::PLUS))
            .on_hover_text(tr("A Motion Set of every clip the other states play, each mirrored and tagged with its name"))
            .clicked()
        {
            let path = new_set_path(project, machine);
            write_set(project, &path, &set_from_clips(machine_clips))
                .map_err(|err| format!("couldn't write `{path}`: {err}"))?;
            *set = path;
            self.read = None;
            self.written += 1;
        }
        if set.is_empty() {
            ui.weak(tr("Pick a Motion Set, or make one from the clips."));
            return Ok(());
        }
        let path = set.clone();
        self.set(project, &path);
        let file = match &mut self.read {
            Some((_, Ok(file))) => file,
            Some((_, Err(problem))) => {
                let problem = problem.clone();
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("It can't be read: {problem}"),
                );
                return Ok(());
            }
            None => return Ok(()),
        };
        let mut changed = false;
        changed |= clips_editor(ui, file, clips, &mut self.adding, &mut self.tagging);
        changed |= weights_editor(ui, file);
        self.dirty |= changed;

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let build = ui.add_enabled(
                rig.is_some(),
                egui::Button::new(format!("{} Build", icons::HAMMER)),
            );
            let build =
                build.on_disabled_hover_text(tr("Pick a preview model with a skeleton first"));
            if build
                .on_hover_text(tr(
                    "Build the database on the preview model's skeleton and show what it holds",
                ))
                .clicked()
                && let Some(rig) = rig
            {
                self.built = Some((path.clone(), build_set(assets, file, rig)));
            }
        });
        if let Some((built_from, built)) = &self.built
            && *built_from == path
        {
            database_view(ui, built);
        }

        ui.add_space(4.0);
        ui.strong(tr("Preview moving"));
        crate::responsive::form(ui, "motion set preview walk", |ui| {
            ui.label(tr("Speed"));
            ui.add(
                egui::DragValue::new(&mut self.walk_speed)
                    .range(0.0..=20.0)
                    .speed(0.02)
                    .suffix(" /s"),
            )
            .on_hover_text(tr(
                "How fast the preview means to move, in the model file's units a second (0 stands)",
            ));
            ui.end_row();
            ui.label(tr("Turn"));
            ui.add(
                egui::DragValue::new(&mut self.walk_turn)
                    .range(-180.0..=180.0)
                    .speed(1.0)
                    .suffix("°"),
            )
            .on_hover_text(tr(
                "Which way it means to go, turned left from the way the clips travel",
            ));
            ui.end_row();
        });
        Ok(())
    }
}

fn build_set(assets: &Assets, set: &MotionSetFile, rig: &Rig) -> Result<Built, String> {
    build(assets, set, rig)
}

/// The set's clips. Returns whether anything changed.
fn clips_editor(
    ui: &mut egui::Ui,
    file: &mut MotionSetFile,
    clips: &[String],
    adding: &mut String,
    tagging: &mut Option<(usize, String)>,
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (index, clip) in file.clips.iter_mut().enumerate() {
        ui.push_id(("motion set clip", index), |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(clip_name(&clip.clip)).on_hover_text(&clip.clip);
                changed |= ui
                    .checkbox(&mut clip.mirror, tr("Mirrored copy"))
                    .on_hover_text(tr("Add a copy mirrored left to right (a turn left becomes a turn right)"))
                    .changed();
                if ui
                    .small_button(icons::TRASH)
                    .on_hover_text(tr("Take this clip out of the set"))
                    .clicked()
                {
                    remove = Some(index);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.weak(tr("Tags"));
                let mut untag = None;
                for (n, tag) in clip.tags.iter().enumerate() {
                    if ui
                        .small_button(format!("{tag} {}", icons::X))
                        .on_hover_text(tr("Remove this tag"))
                        .clicked()
                    {
                        untag = Some(n);
                    }
                }
                if let Some(n) = untag {
                    clip.tags.remove(n);
                    changed = true;
                }
                match tagging {
                    Some((at, text)) if *at == index => {
                        let response = ui.add(
                            egui::TextEdit::singleline(text)
                                .desired_width(80.0)
                                .hint_text(tr("Tag")),
                        );
                        if response.lost_focus() {
                            let tag = text.trim().to_owned();
                            if !tag.is_empty() && !clip.tags.contains(&tag) {
                                clip.tags.push(tag);
                                changed = true;
                            }
                            *tagging = None;
                        } else {
                            response.request_focus();
                        }
                    }
                    _ => {
                        if ui
                            .small_button(icons::PLUS)
                            .on_hover_text(tr("Add a tag, such as Walk or Stop"))
                            .clicked()
                        {
                            *tagging = Some((index, String::new()));
                        }
                    }
                }
            });
            let mut unexclude = None;
            for (n, range) in clip.exclude.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.weak(tr("Never pick"));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut range[0])
                                .range(0.0..=f64::MAX)
                                .speed(0.01)
                                .suffix(" s"),
                        )
                        .changed();
                    ui.weak(tr("to"));
                    let from = range[0];
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut range[1])
                                .range(from..=f64::MAX)
                                .speed(0.01)
                                .suffix(" s"),
                        )
                        .changed();
                    if ui.small_button(icons::X).clicked() {
                        unexclude = Some(n);
                    }
                });
            }
            if let Some(n) = unexclude {
                clip.exclude.remove(n);
                changed = true;
            }
            if ui
                .small_button(format!("{} Never pick a stretch", icons::PLUS))
                .on_hover_text(tr("Frames in it still play when the clip runs through them, but a search never jumps to them"))
                .clicked()
            {
                clip.exclude.push([0.0, 0.5]);
                changed = true;
            }
        });
    }
    if let Some(index) = remove {
        file.clips.remove(index);
        *tagging = None;
        changed = true;
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let addable: Vec<&String> = clips
            .iter()
            .filter(|clip| !file.clips.iter().any(|c| &c.clip == *clip))
            .collect();
        egui::ComboBox::from_id_salt("motion set add clip")
            .selected_text(if adding.is_empty() {
                tr("Clip to add…").to_owned()
            } else {
                clip_name(adding).to_owned()
            })
            .show_ui(ui, |ui| {
                for clip in addable {
                    if ui
                        .selectable_label(adding == clip, clip_name(clip))
                        .on_hover_text(clip.as_str())
                        .clicked()
                    {
                        adding.clone_from(clip);
                    }
                }
            });
        if ui
            .add_enabled(
                !adding.is_empty(),
                egui::Button::new(format!("{} Add", icons::PLUS)),
            )
            .clicked()
        {
            let mut clip = MotionClip::new(std::mem::take(adding));
            clip.tags = vec![clip_name(&clip.clip).to_owned()];
            file.clips.push(clip);
            changed = true;
        }
    });
    changed
}

/// How much each feature counts, and the frame rate. Returns whether
/// anything changed.
fn weights_editor(ui: &mut egui::Ui, file: &mut MotionSetFile) -> bool {
    let mut changed = false;
    egui::CollapsingHeader::new(tr("How much each feature counts"))
        .id_salt("motion set weights")
        .icon(crate::widgets::chevron)
        .show(ui, |ui| {
            crate::responsive::form(ui, "motion set weights form", |ui| {
                ui.label(tr("Preset"));
                egui::ComboBox::from_id_salt("motion set weights preset")
                    .selected_text(file.weights.preset().unwrap_or("Custom"))
                    .show_ui(ui, |ui| {
                        for (name, weights) in FeatureWeights::PRESETS {
                            if ui
                                .selectable_label(file.weights.preset() == Some(name), name)
                                .clicked()
                                && file.weights != weights
                            {
                                file.weights = weights;
                                changed = true;
                            }
                        }
                    })
                    .response
                    .on_hover_text(
                        tr("Responsive follows the input sooner; Smooth keeps the pose flowing"),
                    );
                ui.end_row();
                let weights = &mut file.weights;
                for (label, value, hint) in [
                    (
                        "Path",
                        &mut weights.trajectory_position,
                        "Where the path goes ahead",
                    ),
                    (
                        "Facing",
                        &mut weights.trajectory_facing,
                        "Which way it faces along the path",
                    ),
                    ("Feet", &mut weights.foot_position, "Where the feet are"),
                    (
                        "Feet speed",
                        &mut weights.foot_velocity,
                        "How fast the feet move",
                    ),
                    (
                        "Hips speed",
                        &mut weights.hip_velocity,
                        "How fast the hips move",
                    ),
                ] {
                    ui.label(label);
                    changed |= ui
                        .add(egui::DragValue::new(value).range(0.0..=10.0).speed(0.01))
                        .on_hover_text(hint)
                        .changed();
                    ui.end_row();
                }
                ui.label(tr("Frame rate"));
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut file.frame_rate)
                            .range(10.0..=120.0)
                            .speed(0.5)
                            .suffix(" fps"),
                    )
                    .on_hover_text(tr("Frames a second the clips are sampled at for the database"))
                    .changed();
                ui.end_row();
                ui.label(tr("Search"));
                ui.horizontal_wrapped(|ui| {
                    changed |= ui
                        .selectable_value(&mut file.search, SearchKind::BruteForce, tr("Every frame"))
                        .on_hover_text(tr("Look at every frame"))
                        .changed();
                    changed |= ui
                        .selectable_value(&mut file.search, SearchKind::Boxes, tr("By boxes"))
                        .on_hover_text(
                            tr("Skip runs of frames that can't be nearer: the same frame, sooner in a big set"),
                        )
                        .changed();
                });
                ui.end_row();
            });
        });
    changed
}

/// What a Build found.
fn database_view(ui: &mut egui::Ui, built: &Result<Built, String>) {
    let built = match built {
        Ok(built) => built,
        Err(problem) => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("It can't be built: {problem}"),
            );
            return;
        }
    };
    // Short lines that wrap only between their parts, so a 260-point
    // column reads them whole (non-breaking spaces keep a number with its
    // unit).
    ui.label(format!(
        "{} frames, {} may be picked",
        built.frames, built.usable
    ));
    ui.weak(format!(
        "{:.1}\u{a0}KB, built in {:.0}\u{a0}ms",
        built.bytes as f64 / 1024.0,
        built.seconds * 1000.0
    ));
    for problem in &built.problems {
        ui.colored_label(ui.visuals().warn_fg_color, problem);
    }
    // One clip a row: its name and frames, then (wrapping, never wider than
    // the column) whether it's the mirrored copy and its tags.
    for clip in &built.clips {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(&clip.name);
            ui.weak(frames_text(clip)).on_hover_text(tr(
                "Frames in it, and how many a search may jump to when that's fewer",
            ));
        });
        let mut about = Vec::new();
        if clip.mirrored {
            about.push("mirrored copy".to_owned());
        }
        if !clip.tags.is_empty() {
            about.push(format!("tags: {}", clip.tags.join(", ")));
        }
        if !about.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(about.join(" · ")).weak().small()).wrap());
        }
    }
}

/// A built clip's frames, and how many may be picked when that's fewer.
fn frames_text(clip: &BuiltClip) -> String {
    if clip.usable == clip.frames {
        format!("{}\u{a0}frames", clip.frames)
    } else {
        format!("{}\u{a0}frames, {}\u{a0}picked", clip.frames, clip.usable)
    }
}

#[cfg(test)]
#[path = "motion_set_panel_tests.rs"]
mod tests;
