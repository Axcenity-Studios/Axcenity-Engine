//! The Sequencer tab (Phase 51): a cutscene sequence (`*.sequence.json`)
//! on one timeline.
//!
//! The Animation tab's pieces do the keys: the timeline (playhead, events
//! and the end, which is the duration) and the property editor's dope
//! sheet and Curves view, over the sequence's property tracks and its own
//! camera keys (`@Camera`). Under the timeline, a row of sections for each
//! other track: camera cuts, the Environment track's keys (each names an
//! environment preset: the sky and the weather blend from one key to the
//! next), clips on Animators, Sounds, fades, letterbox, subtitles and
//! levels; drag a section to move it, or its ends to resize it, and pick
//! one to set it in the inspector below.
//!
//! Above the timeline, the Animation tab's transport bar (start, a frame
//! back, play or pause, a frame on, end, stop, a seek bar, the time and the
//! preview's rate), with its keys while the mouse is over the tab, and a
//! second row of the Sequencer's own (AP5, `transport::sequence_bar`):
//! play backwards, loop playback, a play range (In and Out, shaded on the
//! seek bar and the rows) and the previous and next edit point
//! ([`SequenceDoc::edit_points`]).
//!
//! **Preview** shows the sequence in the Scene view at the playhead without
//! entering Play: a copy of the world put where the sequence has it (by the
//! same `SequenceRun` the game plays), posed by its own Animators and seen
//! from the camera cut, with its Sounds while it plays.
//!
//! Each edit is written to the file once the mouse is let go, as one undo
//! step.

use axcenity_locale::tr;
use std::path::Path;

use axcenity_anim::environment::{ClockTurn, EnvironmentKey};
use axcenity_anim::sequence::{
    AnimationSection, AudioSection, CAMERA_TARGET, CameraCut, FadeSection, LetterboxSection,
    LevelSection, SEQUENCE_EXTENSION, SEQUENCES_FOLDER, SequenceFile, SequenceRun, Shot,
    SubtitleSection, TextSection, Transition, UiSection,
};
use axcenity_anim::{
    Animators, ClipEvent, Easing, EasingDirection, EasingStyle, EvaluatedProperty, Interp, Poses,
    PropertyName,
};
use axcenity_assets::Assets;
use axcenity_audio::{GameAudio, Listener};
use axcenity_core::{ClassName, InstanceId, Vector3, World};
use eframe::egui;

use crate::animation::object_preview::Focus;
use crate::animation::property_editor::PropertyDoc;
use crate::animation::transport;
use crate::gizmo::PartValues;
use crate::theme::{self, icons};

/// How long a new sequence is, in seconds.
pub(crate) const NEW_DURATION: f64 = 10.0;
/// How close (in points) to a section's end grabs the end.
const EDGE: f32 = 6.0;
/// The longest frame the playhead moves by while playing.
const MAX_FRAME_SECONDS: f64 = 0.1;

/// The path of the sequence called `name`.
pub fn sequence_path(name: &str) -> String {
    format!("{SEQUENCES_FOLDER}/{}{SEQUENCE_EXTENSION}", name.trim())
}

/// The name of the sequence at `path` (`Intro` for
/// `assets/sequences/Intro.sequence.json`).
pub fn sequence_name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(SEQUENCE_EXTENSION).unwrap_or(file)
}

/// The rows of sections, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Camera,
    /// The Environment track: keys that name environment presets.
    Environment,
    Animation,
    Audio,
    Fade,
    Letterbox,
    Subtitle,
    Level,
    /// Titles on screen.
    Text,
    /// The game's own Screens and Panels, shown for a while.
    Ui,
}

impl Row {
    pub const ALL: [Row; 10] = [
        Row::Camera,
        Row::Environment,
        Row::Animation,
        Row::Audio,
        Row::Fade,
        Row::Letterbox,
        Row::Subtitle,
        Row::Level,
        Row::Text,
        Row::Ui,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Row::Camera => tr("Camera cuts"),
            Row::Environment => tr("Environment"),
            Row::Animation => tr("Animation"),
            Row::Audio => tr("Audio"),
            Row::Fade => tr("Fade"),
            Row::Letterbox => tr("Letterbox"),
            Row::Subtitle => tr("Subtitles"),
            Row::Level => tr("Levels"),
            Row::Text => tr("Text"),
            Row::Ui => tr("UI"),
        }
    }

    /// Whether its sections are moments, not spans: a camera cut or an
    /// environment key is at one time and lasts until the next.
    pub fn is_point(self) -> bool {
        matches!(self, Row::Camera | Row::Environment)
    }
}

/// A section, by its row and its place in that row's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub row: Row,
    pub index: usize,
}

/// What a section's drag moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    Body { start: f64, end: f64 },
    Start,
    End,
}

/// What's selected in the Explorer, for binding new tracks and keying it.
#[derive(Clone)]
pub struct Picked {
    pub id: InstanceId,
    /// Its path binding (`Workspace/Door`).
    pub path: String,
    /// Its tags, for binding by tag instead.
    pub tags: Vec<String>,
    pub name: String,
    /// Its class, to tell a Camera (a shot) from a Sound or a part.
    pub class: ClassName,
}

impl Picked {
    /// What's selected, as the Sequencer binds it.
    pub fn of(world: &World, id: InstanceId) -> Option<Self> {
        let instance = world.get(id)?;
        Some(Self {
            id,
            path: axcenity_anim::sequence::binding_path(world, id)?,
            tags: instance.tags().to_vec(),
            name: instance.name().to_owned(),
            class: instance.class(),
        })
    }

    /// Whether a camera shot can look through it: a Camera, or a Spline a
    /// camera rides.
    pub fn is_camera(&self) -> bool {
        matches!(self.class, ClassName::Camera | ClassName::Spline)
    }

    /// Whether a UI section can show it: a Screen, or anything on one.
    pub fn is_ui(&self) -> bool {
        self.class == ClassName::ScreenGui || self.class.is_gui()
    }
}

/// A Camera (or a Spline a camera rides) in the world, for the shot picker.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraChoice {
    pub id: InstanceId,
    /// Its path binding.
    pub path: String,
    pub name: String,
    pub spline: bool,
}

/// Every Camera and Spline in the Workspace, in tree order.
pub fn cameras_in(world: &World) -> Vec<CameraChoice> {
    world
        .descendants(world.workspace())
        .into_iter()
        .filter_map(|id| {
            let instance = world.get(id)?;
            let spline = match instance.class() {
                ClassName::Camera => false,
                ClassName::Spline => true,
                _ => return None,
            };
            // The Workspace's own CurrentCamera is the game's, not a shot.
            if instance.class() == ClassName::Camera && instance.name() == "CurrentCamera" {
                return None;
            }
            Some(CameraChoice {
                id,
                path: axcenity_anim::sequence::binding_path(world, id)?,
                name: instance.name().to_owned(),
                spline,
            })
        })
        .collect()
}

/// What the tab is shown with.
pub struct SequencerScene<'a> {
    /// Every sequence file in the project.
    pub files: &'a [String],
    /// Every clip (`*.anim.json`), for animation sections.
    pub clips: &'a [String],
    /// The project's levels, for level sections.
    pub levels: &'a [String],
    /// Every environment preset's name (the built-ins, then the
    /// project's), for the Environment track's keys.
    pub presets: &'a [String],
    pub picked: Option<Picked>,
    /// Every Camera and Spline in the world, for the shot picker.
    pub cameras: &'a [CameraChoice],
    /// The world as the preview shows it now, to key what's picked.
    pub world: &'a World,
    /// The editor's fly camera, to key the sequence's own camera.
    pub camera: (Vector3, Vector3),
    pub editable: bool,
}

/// What the tab asks the editor for.
#[derive(Clone, Debug, PartialEq)]
pub enum SequencerAction {
    Open(String),
    New(String),
    /// A Sequence Instance in the Workspace that plays the open file.
    Insert(String),
    /// Open the Render Movie window (`movie.rs`).
    RenderMovie,
    /// Put a new Camera where the Scene view's camera is and give it the
    /// shot: the picked shot's camera, or a new shot at the playhead.
    NewCamera,
}

/// One open sequence.
pub struct SequenceDoc {
    pub path: String,
    /// Its sections. Its keys, events and duration are `keys.file`'s.
    pub file: SequenceFile,
    pub keys: PropertyDoc,
    /// The file as last written (or read).
    written: String,
    pub selected: Option<Section>,
    /// What the timeline's drag moves.
    drag: Option<lanes::Drag>,
    /// What was right-clicked, for its menu.
    menu: Option<lanes::Hit>,
    /// Bind new sections by the picked Instance's first tag.
    pub by_tag: bool,
    /// Select or Cut.
    pub tool: lanes::Tool,
    /// Drags jump to edit points nearby.
    pub snap_edges: bool,
    /// The time the timeline shows, when zoomed in.
    pub view: Option<(f64, f64)>,
    /// Objects whose lanes are unfolded, a lane per property.
    pub folds: std::collections::BTreeSet<String>,
    /// Picking a camera for a shot (its cut's id) in the Scene view or the
    /// Explorer: what was selected when picking began, so the next Camera
    /// selected is the pick.
    pub picking: Option<(String, Option<InstanceId>)>,
    /// A section just added, whose lane the timeline scrolls into view the
    /// next time it's drawn (a new Environment key's lane was below the
    /// others, out of sight).
    pub reveal: Option<Section>,
}

impl SequenceDoc {
    pub fn open(path: String, file: SequenceFile) -> Self {
        let written = file.to_json();
        let mut keys = PropertyDoc::open(path.clone(), file.keyed_clip());
        keys.new_keys = Default::default();
        keys.sequence = true;
        Self {
            path,
            file,
            keys,
            written,
            selected: None,
            drag: None,
            menu: None,
            by_tag: false,
            tool: lanes::Tool::Select,
            snap_edges: true,
            view: None,
            folds: Default::default(),
            picking: None,
            reveal: None,
        }
    }

    /// The whole sequence as it is now.
    pub fn current(&self) -> SequenceFile {
        let mut file = self.file.clone();
        file.set_keyed(self.keys.file.clone());
        file
    }

    pub fn duration(&self) -> f64 {
        self.keys.file.duration
    }

    /// Writes the file if it changed: the text before and after.
    pub fn write(&mut self, project: &Path) -> std::io::Result<Option<(String, String)>> {
        let after = self.current().to_json();
        if after == self.written {
            return Ok(None);
        }
        axcenity_anim::files::write_file(&project.join(&self.path), &after)?;
        let before = std::mem::replace(&mut self.written, after.clone());
        Ok(Some((before, after)))
    }

    /// Shows `file` (the file after an undo) in place of what's shown.
    pub fn show_file(&mut self, file: SequenceFile) {
        self.written = file.to_json();
        self.keys.show_file(file.keyed_clip());
        self.file = file;
        if self
            .selected
            .is_some_and(|s| s.index >= self.sections(s.row).len())
        {
            self.selected = None;
        }
    }

    /// Each section of `row`: its start, end and label.
    pub fn sections(&self, row: Row) -> Vec<(f64, f64, String)> {
        let f = &self.file;
        let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
        match row {
            Row::Camera => {
                let mut cuts: Vec<(f64, f64, String)> = Vec::new();
                for (i, cut) in f.camera_cuts.iter().enumerate() {
                    let end = f
                        .camera_cuts
                        .get(i + 1)
                        .map_or(self.duration(), |next| next.time);
                    let label = if cut.camera.is_empty() {
                        tr("Camera moves").to_owned()
                    } else {
                        name(&cut.camera)
                    };
                    cuts.push((cut.time, end, label));
                }
                cuts
            }
            Row::Environment => f
                .environment
                .iter()
                .enumerate()
                .map(|(i, key)| {
                    let end = f
                        .environment
                        .get(i + 1)
                        .map_or(self.duration(), |next| next.time);
                    (key.time, end, key.preset.clone())
                })
                .collect(),
            Row::Animation => f
                .animations
                .iter()
                .map(|s| {
                    (
                        s.start,
                        s.end,
                        axcenity_anim::files::clip_name(&s.clip).to_owned(),
                    )
                })
                .collect(),
            Row::Audio => f
                .audio
                .iter()
                .map(|s| (s.start, s.end, name(&s.sound)))
                .collect(),
            Row::Fade => f
                .fades
                .iter()
                .map(|s| {
                    (
                        s.start,
                        s.end,
                        format!("{:.0}% → {:.0}%", s.from * 100.0, s.to * 100.0),
                    )
                })
                .collect(),
            Row::Letterbox => f
                .letterbox
                .iter()
                .map(|s| (s.start, s.end, format!("{:.0}%", s.size * 100.0)))
                .collect(),
            Row::Subtitle => f
                .subtitles
                .iter()
                .map(|s| {
                    let label = if s.text.is_empty() { &s.key } else { &s.text };
                    (s.start, s.end, label.clone())
                })
                .collect(),
            Row::Level => f
                .levels
                .iter()
                .map(|s| (s.start, s.end, s.level.clone()))
                .collect(),
            Row::Text => f
                .texts
                .iter()
                .map(|s| {
                    let label = if s.text.is_empty() { &s.key } else { &s.text };
                    (s.start, s.end, label.clone())
                })
                .collect(),
            Row::Ui => {
                f.ui.iter()
                    .map(|s| (s.start, s.end, lanes::binding_label(&s.target)))
                    .collect()
            }
        }
    }

    /// Moves `section` to run from `start` to `end` (a cut or an
    /// environment key only moves its time).
    pub fn set_span(&mut self, section: Section, start: f64, end: f64) {
        let duration = self.duration();
        let start = start.clamp(0.0, duration);
        let end = end.clamp(start, duration);
        let f = &mut self.file;
        let i = section.index;
        let span = |s: &mut f64, e: &mut f64| {
            *s = start;
            *e = end;
        };
        match section.row {
            Row::Camera => {
                if let Some(cut) = f.camera_cuts.get_mut(i) {
                    cut.time = start;
                }
                let id = f.camera_cuts.get(i).map(|c| c.id.clone());
                f.camera_cuts.sort_by(|a, b| a.time.total_cmp(&b.time));
                if let Some(id) = id {
                    let index = f.camera_cuts.iter().position(|c| c.id == id);
                    self.selected = index.map(|index| Section {
                        row: Row::Camera,
                        index,
                    });
                }
            }
            Row::Environment => {
                // The selection follows a picked key that moves past another.
                let picked = self.selected == Some(section);
                if let Some(key) = f.environment.get_mut(i) {
                    key.time = start;
                }
                let id = f.environment.get(i).map(|key| key.id.clone());
                f.environment.sort_by(|a, b| a.time.total_cmp(&b.time));
                if picked && let Some(id) = id {
                    let index = f.environment.iter().position(|key| key.id == id);
                    self.selected = index.map(|index| Section {
                        row: Row::Environment,
                        index,
                    });
                }
            }
            Row::Animation => {
                if let Some(s) = f.animations.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Audio => {
                if let Some(s) = f.audio.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Fade => {
                if let Some(s) = f.fades.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Letterbox => {
                if let Some(s) = f.letterbox.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Subtitle => {
                if let Some(s) = f.subtitles.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Level => {
                if let Some(s) = f.levels.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Text => {
                if let Some(s) = f.texts.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
            Row::Ui => {
                if let Some(s) = f.ui.get_mut(i) {
                    span(&mut s.start, &mut s.end);
                }
            }
        }
    }

    /// Takes `section` out.
    pub fn delete(&mut self, section: Section) {
        let f = &mut self.file;
        let i = section.index;
        fn take<T>(list: &mut Vec<T>, i: usize) {
            if i < list.len() {
                list.remove(i);
            }
        }
        match section.row {
            Row::Camera => take(&mut f.camera_cuts, i),
            Row::Environment => take(&mut f.environment, i),
            Row::Animation => take(&mut f.animations, i),
            Row::Audio => take(&mut f.audio, i),
            Row::Fade => take(&mut f.fades, i),
            Row::Letterbox => take(&mut f.letterbox, i),
            Row::Subtitle => take(&mut f.subtitles, i),
            Row::Level => take(&mut f.levels, i),
            Row::Text => take(&mut f.texts, i),
            Row::Ui => take(&mut f.ui, i),
        }
        self.selected = None;
    }

    /// An id for a new section of `row`.
    fn new_id(&self, prefix: &str) -> String {
        let f = &self.file;
        let taken: Vec<&str> = f
            .camera_cuts
            .iter()
            .map(|s| s.id.as_str())
            .chain(f.environment.iter().map(|s| s.id.as_str()))
            .chain(f.animations.iter().map(|s| s.id.as_str()))
            .chain(f.audio.iter().map(|s| s.id.as_str()))
            .chain(f.fades.iter().map(|s| s.id.as_str()))
            .chain(f.letterbox.iter().map(|s| s.id.as_str()))
            .chain(f.subtitles.iter().map(|s| s.id.as_str()))
            .chain(f.levels.iter().map(|s| s.id.as_str()))
            .chain(f.texts.iter().map(|s| s.id.as_str()))
            .chain(f.ui.iter().map(|s| s.id.as_str()))
            .collect();
        (1..)
            .map(|n| format!("{prefix}{n}"))
            .find(|id| !taken.contains(&id.as_str()))
            .expect("there's always a free number")
    }

    /// Adds a section to `row` at the playhead, `binding` (when it takes
    /// one) bound to what's picked; `extra` is its clip, string key, level
    /// or environment preset. Returns it.
    pub fn add(&mut self, row: Row, binding: String, extra: &str) -> Section {
        let start = self.keys.playhead.clamp(0.0, self.duration());
        let end = (start + 2.0).min(self.duration());
        let index = match row {
            Row::Camera => {
                let id = self.new_id("cut");
                let f = &mut self.file;
                f.camera_cuts.push(CameraCut {
                    id: id.clone(),
                    time: start,
                    camera: binding,
                    transition: Default::default(),
                });
                f.camera_cuts.sort_by(|a, b| a.time.total_cmp(&b.time));
                f.camera_cuts.iter().position(|c| c.id == id).unwrap_or(0)
            }
            Row::Environment => {
                let id = self.new_id("sky");
                let f = &mut self.file;
                // A key at this very time is replaced, as a property key is.
                f.environment.retain(|key| key.time != start);
                f.environment
                    .push(EnvironmentKey::new(id.clone(), start, extra));
                f.environment.sort_by(|a, b| a.time.total_cmp(&b.time));
                f.environment
                    .iter()
                    .position(|key| key.id == id)
                    .unwrap_or(0)
            }
            Row::Animation => {
                let id = self.new_id("clip");
                let f = &mut self.file;
                f.animations.push(AnimationSection {
                    id,
                    start,
                    end,
                    target: binding,
                    clip: extra.to_owned(),
                    blend_in: 0.25,
                    blend_out: 0.25,
                    offset: 0.0,
                });
                f.animations.len() - 1
            }
            Row::Audio => {
                let id = self.new_id("sound");
                let f = &mut self.file;
                f.audio.push(AudioSection {
                    id,
                    start,
                    end,
                    sound: binding,
                    offset: 0.0,
                });
                f.audio.len() - 1
            }
            Row::Fade => {
                let id = self.new_id("fade");
                let f = &mut self.file;
                f.fades.push(FadeSection {
                    id,
                    start,
                    end: (start + 1.0).min(end),
                    from: 1.0,
                    to: 0.0,
                    color: [0.0, 0.0, 0.0],
                });
                f.fades.len() - 1
            }
            Row::Letterbox => {
                let id = self.new_id("bars");
                let f = &mut self.file;
                f.letterbox.push(LetterboxSection {
                    id,
                    start,
                    end,
                    size: 0.12,
                    ramp: 0.5,
                });
                f.letterbox.len() - 1
            }
            Row::Subtitle => {
                let id = self.new_id("line");
                let f = &mut self.file;
                f.subtitles.push(SubtitleSection {
                    id,
                    start,
                    end,
                    key: extra.to_owned(),
                    text: String::new(),
                });
                f.subtitles.len() - 1
            }
            Row::Level => {
                let id = self.new_id("level");
                let f = &mut self.file;
                f.levels.push(LevelSection {
                    id,
                    start,
                    end,
                    level: extra.to_owned(),
                });
                f.levels.len() - 1
            }
            Row::Text => {
                let id = self.new_id("title");
                let f = &mut self.file;
                let end = (start + 3.0).min(self.keys.file.duration);
                let text = if extra.is_empty() { "Title" } else { extra };
                let mut title = TextSection::new(id, start, end, text);
                title.fade_in = 0.5;
                title.fade_out = 0.5;
                f.texts.push(title);
                f.texts.len() - 1
            }
            Row::Ui => {
                let id = self.new_id("ui");
                let f = &mut self.file;
                f.ui.push(UiSection {
                    id,
                    start,
                    end,
                    target: binding,
                });
                f.ui.len() - 1
            }
        };
        let section = Section { row, index };
        self.selected = Some(section);
        self.reveal = Some(section);
        section
    }

    /// The binding `picked` is keyed and added by: its first tag with Bind
    /// by tag; otherwise the binding a track of this sequence already finds
    /// it by (older files name the World by its old name, `Workspace/…`),
    /// so a new key joins that track; otherwise its path.
    pub fn binding(&self, world: &World, picked: &Picked) -> String {
        if self.by_tag && !picked.tags.is_empty() {
            return binding_of(picked, true);
        }
        self.keys
            .file
            .tracks
            .iter()
            .map(|track| &track.target)
            .find(|target| {
                !target.starts_with(axcenity_anim::sequence::TAG_PREFIX)
                    && axcenity_anim::sequence::resolve_binding(world, target) == Some(picked.id)
            })
            .cloned()
            .unwrap_or_else(|| picked.path.clone())
    }

    /// Gives the shot at the selected cut `camera` (a binding), or adds a
    /// shot of it at the playhead when no shot is picked. Returns the shot.
    pub fn use_camera(&mut self, camera: String) -> Section {
        if let Some(section) = self.selected.filter(|s| s.row == Row::Camera)
            && let Some(cut) = self.file.camera_cuts.get_mut(section.index)
        {
            cut.camera = camera;
            return section;
        }
        self.add(Row::Camera, camera, "")
    }

    /// Whether sections of `row` can be cut in two. The sky's keys name
    /// presets, so there's no preset half way through a blend, and a
    /// letterbox's slide is the same at both ends.
    pub fn can_split(row: Row) -> bool {
        !matches!(row, Row::Environment | Row::Letterbox)
    }

    /// Cuts `section` in two at `at`, as a video editor's razor does: the
    /// second half carries on where the first stopped (a clip or a Sound
    /// from part way in, a fade from the value it had reached; a shot
    /// keeps its camera from a new cut). Returns the second half, selected,
    /// or `None` when `at` isn't inside it or its row can't be cut.
    pub fn split(&mut self, section: Section, at: f64) -> Option<Section> {
        let (start, end, _) = self.sections(section.row).get(section.index)?.clone();
        // Not on (or a hair from) an end: that would make an empty half.
        if !Self::can_split(section.row) || at <= start + 1e-6 || at >= end - 1e-6 {
            return None;
        }
        let row = section.row;
        let i = section.index;
        let index = match row {
            Row::Camera => {
                let id = self.new_id("cut");
                let f = &mut self.file;
                let camera = f.camera_cuts[i].camera.clone();
                f.camera_cuts.push(CameraCut {
                    id: id.clone(),
                    time: at,
                    camera,
                    transition: Default::default(),
                });
                f.camera_cuts.sort_by(|a, b| a.time.total_cmp(&b.time));
                f.camera_cuts.iter().position(|c| c.id == id)?
            }
            Row::Animation => {
                let id = self.new_id("clip");
                let f = &mut self.file;
                let first = &mut f.animations[i];
                let mut second = first.clone();
                first.end = at;
                // The halves meet without fading out and back in.
                first.blend_out = 0.0;
                second.id = id;
                second.start = at;
                second.offset = first.offset + (at - first.start);
                second.blend_in = 0.0;
                f.animations.insert(i + 1, second);
                i + 1
            }
            Row::Audio => {
                let id = self.new_id("sound");
                let f = &mut self.file;
                let first = &mut f.audio[i];
                let mut second = first.clone();
                first.end = at;
                second.id = id;
                second.start = at;
                second.offset = first.offset + (at - first.start);
                f.audio.insert(i + 1, second);
                i + 1
            }
            Row::Fade => {
                let id = self.new_id("fade");
                let f = &mut self.file;
                let first = &mut f.fades[i];
                let share = ((at - first.start) / (first.end - first.start)) as f32;
                let reached = first.from + (first.to - first.from) * share;
                let mut second = first.clone();
                first.end = at;
                first.to = reached;
                second.id = id;
                second.start = at;
                second.from = reached;
                f.fades.insert(i + 1, second);
                i + 1
            }
            Row::Subtitle => {
                let id = self.new_id("line");
                let f = &mut self.file;
                let first = &mut f.subtitles[i];
                let mut second = first.clone();
                first.end = at;
                second.id = id;
                second.start = at;
                f.subtitles.insert(i + 1, second);
                i + 1
            }
            Row::Level => {
                let id = self.new_id("level");
                let f = &mut self.file;
                let first = &mut f.levels[i];
                let mut second = first.clone();
                first.end = at;
                second.id = id;
                second.start = at;
                f.levels.insert(i + 1, second);
                i + 1
            }
            Row::Text => {
                let id = self.new_id("title");
                let f = &mut self.file;
                let first = &mut f.texts[i];
                let mut second = first.clone();
                // The halves meet without fading out and back in.
                first.end = at;
                first.fade_out = 0.0;
                second.id = id;
                second.start = at;
                second.fade_in = 0.0;
                f.texts.insert(i + 1, second);
                i + 1
            }
            Row::Ui => {
                let id = self.new_id("ui");
                let f = &mut self.file;
                let first = &mut f.ui[i];
                let mut second = first.clone();
                first.end = at;
                second.id = id;
                second.start = at;
                f.ui.insert(i + 1, second);
                i + 1
            }
            Row::Environment | Row::Letterbox => return None,
        };
        let second = Section { row, index };
        self.selected = Some(second);
        Some(second)
    }

    /// Sets the duration: keys, events and sections past it move to it.
    pub fn set_duration(&mut self, duration: f64) {
        let duration = duration.max(0.1);
        self.keys.file.duration = duration;
        for key in self.keys.file.tracks.iter_mut().flat_map(|t| &mut t.keys) {
            key.time = key.time.min(duration);
        }
        for event in &mut self.keys.file.events {
            event.time = event.time.min(duration);
        }
        for row in Row::ALL {
            for (index, (start, end, _)) in self.sections(row).into_iter().enumerate() {
                self.set_span(Section { row, index }, start, end);
            }
        }
        self.keys.playhead = self.keys.playhead.min(duration);
    }

    /// Moves the playhead on while it plays, as `mode` says.
    pub fn tick(&mut self, dt: f64, mode: &transport::PlayMode) {
        transport::advance(&mut self.keys, mode, dt);
    }

    /// Where Previous and Next edit point go: the start and end, every
    /// section's start and end (camera cuts included) and every event,
    /// sorted, each once.
    pub fn edit_points(&self) -> Vec<f64> {
        let mut points = vec![0.0, self.duration()];
        for row in Row::ALL {
            for (start, end, _) in self.sections(row) {
                points.extend([start, end]);
            }
        }
        points.extend(self.keys.file.events.iter().map(|event| event.time));
        points.sort_by(f64::total_cmp);
        points.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        points
    }
}

/// Where the preview is.
pub struct Preview {
    /// What it was made from: the edit world's revision and the sequence.
    made_from: ((u64, bool), String),
    pub world: World,
    run: SequenceRun,
    animators: Animators,
    shown_at: Option<f64>,
    pub camera: Option<Shot>,
    /// The temporary changes (moves not keyed yet) it shows on top.
    temporary: Vec<EvaluatedProperty>,
}

impl Preview {
    /// The sequence time it shows, if it has been put at one.
    pub fn shown_at(&self) -> Option<f64> {
        self.shown_at
    }

    pub fn poses(&self) -> &Poses {
        self.animators.poses()
    }
}

/// The Sequencer tab.
/// Narrower than this (points), a section's settings sit under its strip
/// instead of docking on the right.
const SETTINGS_BESIDE: f32 = 640.0;

#[derive(Default)]
pub struct Sequencer {
    pub doc: Option<SequenceDoc>,
    /// The section's settings collapsed out of the way (they dock on the
    /// right when there's room, as every workspace's settings do).
    pub settings_closed: bool,
    /// The keys and curves in detail (the bottom panel) shown. Shut at
    /// first: the timeline's lanes show the keys.
    pub keys_open: bool,
    /// Show the open sequence in the Scene view.
    pub preview_on: bool,
    /// While previewing, the Scene view is the editor's own camera rather
    /// than the sequence's shots, to fly around and move things from any
    /// side (Look through shots, off).
    pub own_view: bool,
    new_name: String,
    preview: Option<Preview>,
    /// How fast the preview plays (the transport's rate).
    pub rate: transport::Rate,
    /// Loop, backwards and the play range (AP5), kept while the editor runs.
    pub mode: transport::PlayMode,
    audio: GameAudio,
    /// Errors to show once.
    pub errors: Vec<String>,
    /// Warnings to show once, such as no audio output.
    pub warnings: Vec<String>,
    /// The frame it was last drawn in, so a second place that shows it in
    /// the same frame (the Animation tab's Sequencer view beside the
    /// Sequencer tab) says where it is instead of drawing the same widgets
    /// and panels twice.
    drawn_frame: Option<u64>,
}

impl Sequencer {
    /// Opens `file` from `path`.
    pub fn open(&mut self, path: String, file: SequenceFile) {
        self.doc = Some(SequenceDoc::open(path, file));
        // Another sequence's range means nothing here; loop stays.
        self.mode.range = None;
        self.mode.backwards = false;
        self.preview = None;
        self.preview_on = true;
    }

    /// Whether the open sequence is at `path`.
    pub fn is_open(&self, path: &str) -> bool {
        self.doc.as_ref().is_some_and(|doc| doc.path == path)
    }

    /// The preview to draw in the Scene view, made for the world as it is
    /// (`revision` is the edit history's) at the playhead. `None` while
    /// it's off or nothing is open.
    pub fn preview(
        &mut self,
        world: &World,
        assets: &Assets,
        revision: (u64, bool),
    ) -> Option<&Preview> {
        let Some((file, time, playing, temporary)) = self
            .doc
            .as_mut()
            .filter(|_| self.preview_on)
            // Sounds play forwards only.
            .map(|doc| {
                doc.keys.drop_stale_pending();
                let playing = doc.keys.playing && !self.mode.backwards;
                let temporary = doc.keys.pending().to_vec();
                (doc.current(), doc.keys.playhead, playing, temporary)
            })
        else {
            self.stop_preview();
            return None;
        };
        let made_from = (revision, file.to_json());
        // A temporary change taken back (discarded, or dropped as the
        // playhead moved) can't be undone on the copy: it's made again.
        // One that only changes value is shown over the last.
        let taken_back = |p: &Preview| {
            p.temporary.iter().any(|old| {
                !temporary
                    .iter()
                    .any(|new| new.target == old.target && new.property == old.property)
            })
        };
        if self
            .preview
            .as_ref()
            .is_none_or(|p| p.made_from != made_from || taken_back(p))
        {
            self.stop_preview();
            match SequenceRun::new(file) {
                Ok(run) => {
                    self.preview = Some(Preview {
                        made_from,
                        world: world.clone(),
                        // The Environment track's presets, the project's
                        // own included.
                        run: run.with_presets(assets),
                        animators: Animators::new(),
                        shown_at: None,
                        camera: None,
                        temporary: Vec::new(),
                    });
                }
                Err(why) => {
                    self.errors
                        .push(format!("The sequence can't play: {}", why.0));
                    self.preview_on = false;
                    return None;
                }
            }
        }
        let preview = self.preview.as_mut().expect("made above");
        let reshown = preview.shown_at != Some(time);
        if reshown {
            preview.shown_at = Some(time);
            let applied = show_at(preview, assets, time);
            // Sounds only while it plays, not while scrubbing.
            let cues = if playing {
                applied.sounds
            } else {
                preview.run.stop_sounds()
            };
            let actions = axcenity_script::sequence_sound_actions(&mut preview.world, cues);
            let listener = match applied.camera {
                Some(shot) => Listener::from_view(shot.position, shot.orientation),
                None => Listener::default(),
            };
            let update = self.audio.update(actions, &preview.world, assets, listener);
            self.errors
                .extend(update.errors.into_iter().map(|e| format!("Audio: {e}")));
            self.warnings
                .extend(update.warnings.into_iter().map(|w| format!("Audio: {w}")));
        }
        let preview = self.preview.as_mut().expect("made above");
        if reshown || preview.temporary != temporary {
            apply_temporary(&mut preview.world, &temporary);
            preview.animators.update(&mut preview.world, assets, 0.0);
            preview.temporary = temporary;
        }
        self.preview.as_ref()
    }

    /// A change tried over the preview (the Scene view's tools and the
    /// Properties panel while it shows): `changed` goes on its copy of the
    /// world, and what that does to `objects` (or, with none, to what
    /// changed) is a temporary change of the sequence, shown until it's
    /// keyed, discarded or the playhead moves, or with Record on, keys at
    /// the playhead. Properties a sequence can't key change only the copy.
    pub fn try_change(&mut self, changed: PartValues, objects: &[InstanceId]) {
        let (Some(doc), Some(preview)) = (&mut self.doc, &mut self.preview) else {
            return;
        };
        if !self.preview_on {
            return;
        }
        let world = &mut preview.world;
        let mut properties: Vec<PropertyName> = Vec::new();
        let mut ids: Vec<InstanceId> = objects.to_vec();
        for (id, values) in changed {
            if objects.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
            for (name, value) in values {
                let _ = world.set_property(id, name, value);
                if let Some(property) = PropertyName::from_name(name)
                    && !properties.contains(&property)
                {
                    properties.push(property);
                }
            }
        }
        let world = &*world;
        let values: Vec<EvaluatedProperty> = ids
            .iter()
            .filter_map(|&id| Picked::of(world, id))
            .filter_map(|picked| picked_focus(world, &picked, doc.binding(world, &picked)))
            .flat_map(|focus| focus.values)
            .filter(|value| properties.contains(&value.property))
            .collect();
        if !values.is_empty() {
            let record = doc.keys.recording;
            doc.keys.edit_from(values, record, |_| None);
        }
    }

    /// The preview as last made, while it's on.
    pub fn shown(&self) -> Option<&Preview> {
        self.preview
            .as_ref()
            .filter(|_| self.preview_on && self.doc.is_some())
    }

    /// An environment preset's file changed: the preview is made again
    /// with it the next time it's asked for.
    pub fn presets_changed(&mut self) {
        self.stop_preview();
    }

    /// Stops the preview's Sounds and forgets it.
    fn stop_preview(&mut self) {
        if let Some(mut preview) = self.preview.take() {
            let cues = preview.run.finish(&mut preview.world);
            let actions = axcenity_script::sequence_sound_actions(&mut preview.world, cues);
            if !actions.is_empty() {
                let assets = Assets::default();
                let _ = self
                    .audio
                    .update(actions, &preview.world, &assets, Listener::default());
            }
        }
    }

    /// Whether it's been drawn this frame already.
    pub fn drawn_frame_is(&self, ctx: &egui::Context) -> bool {
        self.drawn_frame == Some(ctx.cumulative_frame_nr())
    }

    /// Whether it's already been drawn this frame somewhere else: then
    /// `ui` gets a line saying so (egui would warn about every widget and
    /// panel drawn twice).
    pub fn shown_elsewhere(&mut self, ui: &mut egui::Ui) -> bool {
        let frame = ui.ctx().cumulative_frame_nr();
        if self.drawn_frame == Some(frame) {
            ui.add_space(8.0);
            ui.weak(theme::with_icon(
                icons::FILM_SLATE,
                tr("The Sequencer is shown in another place too, so it's edited there."),
            ));
            return true;
        }
        self.drawn_frame = Some(frame);
        false
    }

    /// What the Animation tab's Sequencer view says while the Sequencer has
    /// its own tab open, where it's edited.
    pub fn in_its_own_tab(ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.weak(theme::with_icon(
            icons::FILM_SLATE,
            tr("The Sequencer is open in its own tab, so it's edited there. Close that tab to edit \
             it here instead."),
        ));
    }

    /// Shows the tab. Returns what it asks the editor for, and whether the
    /// open file was changed (to write once the mouse is let go).
    pub fn show(&mut self, ui: &mut egui::Ui, scene: &SequencerScene) -> Vec<SequencerAction> {
        let mut actions = Vec::new();
        if self.shown_elsewhere(ui) {
            return actions;
        }
        // The transport's keys first, before any widget of the tab's can
        // take Space or an arrow.
        if let Some(doc) = &mut self.doc
            && ui.rect_contains_pointer(ui.max_rect())
            && transport::keys_free(ui.ctx())
        {
            let edits = doc.edit_points();
            for command in ui.input_mut(transport::sequencer_keys) {
                transport::apply_with(&mut doc.keys, &mut self.mode, &edits, command);
            }
        }
        let dt =
            f64::from(ui.input(|input| input.unstable_dt)).min(MAX_FRAME_SECONDS) * self.rate.0;
        if let Some(doc) = &mut self.doc {
            doc.tick(dt, &self.mode);
            if doc.keys.playing {
                ui.ctx().request_repaint();
            }
        }
        crate::responsive::toolbar(ui, |ui| {
            let shown = self
                .doc
                .as_ref()
                .map_or("Open a sequence…".to_owned(), |doc| {
                    sequence_name(&doc.path).to_owned()
                });
            egui::ComboBox::from_id_salt("sequencer file")
                .selected_text(theme::with_icon(icons::FILM_SLATE, &shown))
                .show_ui(ui, |ui| {
                    if scene.files.is_empty() {
                        ui.weak(tr("No sequences yet"));
                    }
                    for path in scene.files {
                        if ui
                            .selectable_label(self.is_open(path), sequence_name(path))
                            .clicked()
                        {
                            actions.push(SequencerAction::Open(path.clone()));
                        }
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.new_name)
                    .hint_text(tr("New name"))
                    .desired_width(90.0),
            );
            let name = self.new_name.trim().to_owned();
            if ui
                .add_enabled(
                    scene.editable && !name.is_empty(),
                    egui::Button::new(icons::PLUS),
                )
                .on_hover_text(tr("Make a new sequence with this name"))
                .clicked()
            {
                actions.push(SequencerAction::New(name));
                self.new_name.clear();
            }
        });
        // With none open, the app draws the start screen below (`app/openers.rs`).
        let Some(doc) = &mut self.doc else {
            return actions;
        };
        doc.keys.drop_stale_pending();
        // Picking a shot's camera: the next Camera selected is it.
        if let Some((cut, before)) = doc.picking.clone()
            && let Some(picked) = scene.picked.as_ref().filter(|p| p.is_camera())
            && Some(picked.id) != before
        {
            if let Some(shot) = doc.file.camera_cuts.iter_mut().find(|c| c.id == cut) {
                shot.camera = picked.path.clone();
            }
            doc.picking = None;
        }
        // What's picked is keyed as the preview shows it.
        let shown = self.preview.as_ref().map_or(scene.world, |p| &p.world);
        // Over the tab, its keys (below) are its own.
        let hovered = ui.rect_contains_pointer(ui.max_rect());
        // Wide enough, the keys dock at the bottom and the picked section's
        // settings on the right, both resizable and collapsible as in every
        // workspace; the sections fill the middle.
        let docked = ui.available_width() >= SETTINGS_BESIDE;
        let mut panels = crate::panels::Panels {
            left: false,
            right: !self.settings_closed,
            bottom: self.keys_open,
        };
        crate::responsive::toolbar(ui, |ui| {
            if docked {
                panels.toggles(
                    ui,
                    &[
                        (crate::panels::Edge::Bottom, "the keys and curves"),
                        (crate::panels::Edge::Right, "the section's settings"),
                    ],
                );
                ui.separator();
            }
            let mut duration = doc.duration();
            ui.label(tr("Length"));
            if ui
                .add(
                    egui::DragValue::new(&mut duration)
                        .speed(0.1)
                        .range(0.1..=3600.0)
                        .suffix(" s"),
                )
                .changed()
            {
                doc.set_duration(duration);
            }
            ui.toggle_value(&mut self.preview_on, format!("{} Preview", icons::EYE))
                .on_hover_text(tr(
                    "Show the sequence at the playhead in the Scene view, without Play",
                ));
            if self.preview_on {
                let mut through = !self.own_view;
                if ui
                    .toggle_value(
                        &mut through,
                        format!("{} {}", icons::VIDEO_CAMERA, tr("Shots")),
                    )
                    .on_hover_text(tr(
                        "On, the Scene view looks through the sequence's shots. Off, it's your \
                         own camera, to fly around and move things from any side.",
                    ))
                    .changed()
                {
                    self.own_view = !through;
                }
            }
            if ui
                .add_enabled(
                    scene.editable,
                    egui::Button::new(format!("{} Insert", icons::PLUS)),
                )
                .on_hover_text(tr("Put a Sequence that plays this file in the World"))
                .clicked()
            {
                actions.push(SequencerAction::Insert(doc.path.clone()));
            }
        });
        let previewing = self.preview_on;
        if docked {
            // Panels first, then what fills the middle, so nothing drawn
            // after them covers their edges.
            crate::panels::panel(
                ui,
                crate::panels::Edge::Bottom,
                "sequencer keys",
                &mut panels.bottom,
                |ui| keys_area(ui, doc, scene, shown),
            );
            crate::panels::panel(
                ui,
                crate::panels::Edge::Right,
                "sequencer section settings",
                &mut panels.right,
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("sequencer section settings scroll")
                        .show(ui, |ui| section_inspector(ui, doc, scene, &mut actions))
                },
            );
            self.settings_closed = !panels.right;
            self.keys_open = panels.bottom;
            // The lanes scroll on their own; nothing else here does.
            egui::CentralPanel::default().show(ui, |ui| {
                sections_area(
                    ui,
                    doc,
                    scene,
                    previewing,
                    &mut self.rate,
                    &mut self.mode,
                    &mut actions,
                )
            });
        } else {
            sections_area(
                ui,
                doc,
                scene,
                previewing,
                &mut self.rate,
                &mut self.mode,
                &mut actions,
            );
            ui.separator();
            section_inspector(ui, doc, scene, &mut actions);
            ui.separator();
            keys_area(ui, doc, scene, shown);
        }
        // Over the tab: C cuts the selected clip at the playhead, Delete
        // removes it (or the selected keys), K keys what's picked.
        if hovered && transport::keys_free(ui.ctx()) && scene.editable {
            use crate::shortcuts::{Action, pressed};
            let (cut, delete) = ui.input(|input| {
                (
                    pressed(input, Action::CutAtPlayhead),
                    pressed(input, Action::DeleteKeys),
                )
            });
            if cut && let Some(section) = doc.selected {
                doc.split(section, doc.keys.playhead);
            }
            if delete
                && doc.keys.selected.is_empty()
                && let Some(section) = doc.selected
            {
                doc.delete(section);
            }
            if doc.keys.shortcuts(ui)
                && let Some(focus) = scene
                    .picked
                    .as_ref()
                    .and_then(|picked| picked_focus(shown, picked, doc.binding(shown, picked)))
            {
                doc.keys.key_focus(&focus);
            }
        }
        actions
    }

    /// Writes the open sequence if it changed and the mouse is up: the
    /// path and the text before and after.
    pub fn flush(
        &mut self,
        ctx: &egui::Context,
        project: &Path,
    ) -> Option<std::io::Result<(String, String, String)>> {
        if ctx.input(|input| input.pointer.any_down()) {
            return None;
        }
        let doc = self.doc.as_mut()?;
        match doc.write(project) {
            Ok(Some((before, after))) => Some(Ok((doc.path.clone(), before, after))),
            Ok(None) => None,
            Err(err) => Some(Err(err)),
        }
    }
}

/// The middle of the Sequencer: the transport, the timeline (playhead,
/// events, and the end as the duration), the sections and the Add menu.
fn sections_area(
    ui: &mut egui::Ui,
    doc: &mut SequenceDoc,
    scene: &SequencerScene,
    previewing: bool,
    rate: &mut transport::Rate,
    mode: &mut transport::PlayMode,
    actions: &mut Vec<SequencerAction>,
) {
    let range = mode.range.map(|_| mode.bounds(doc.duration()));
    // Both rows draw every frame; a click is on one of them.
    let main = transport::bar_with(ui, &doc.keys, rate, range);
    let more = transport::sequence_bar(ui, &doc.keys, mode, |ui| {
        ui.add_space(6.0);
        if ui
            .small_button(theme::with_icon(icons::FILM_STRIP, tr("Render Movie")))
            .on_hover_text(tr(
                "Draw the sequence frame by frame into a video file or a folder of \
                 PNGs: camera cuts, transitions, the overlay, particles and weather, at \
                 any size and quality",
            ))
            .clicked()
        {
            actions.push(SequencerAction::RenderMovie);
        }
    });
    if let Some(command) = main.or(more) {
        let edits = doc.edit_points();
        transport::apply_with(&mut doc.keys, mode, &edits, command);
    }
    let range = mode.range.map(|_| mode.bounds(doc.duration()));
    // The preview's Scene view has no tools: say how to change a pose.
    if scene.editable {
        change_status(ui, doc, previewing);
    }
    // The tools, then Record and Add: what goes on the timeline.
    crate::responsive::toolbar(ui, |ui| {
        lanes::tools(ui, doc);
        ui.separator();
        if scene.editable {
            record_toggle(ui, &mut doc.keys.recording);
        }
        add_menu(ui, doc, scene);
    });
    let shown = scene.world;
    lanes::show(ui, doc, scene, shown, range, actions);
}

/// Record: on, a change made over the preview (moving something in the
/// Scene view, or a value in Properties) keys it at the playhead, as Auto
/// Key does in the Animation tab. Red while on.
fn record_toggle(ui: &mut egui::Ui, recording: &mut bool) {
    let text = format!("{} {}", icons::RECORD, tr("Record"));
    let text = if *recording {
        egui::RichText::new(text).color(theme::palette(ui.ctx()).error)
    } else {
        egui::RichText::new(text)
    };
    if ui
        .selectable_label(*recording, text)
        .on_hover_text(tr(
            "On, moving something in the Scene view or changing it in Properties keys it at the \
             playhead. Off, changes are temporary until you key them.",
        ))
        .clicked()
    {
        *recording = !*recording;
    }
}

/// What a change made over the preview does now, above the timeline: with
/// Record on it keys (red); changes not keyed yet are temporary (amber),
/// with Key them and Discard; otherwise, a line on trying changes.
fn change_status(ui: &mut egui::Ui, doc: &mut SequenceDoc, previewing: bool) {
    let palette = theme::palette(ui.ctx());
    let temporary = doc.keys.pending().len();
    if doc.keys.recording {
        let text = if previewing {
            format!(
                "{} Recording: changes in the Scene view or Properties key at {}",
                icons::RECORD,
                crate::animation::transport::clock(doc.keys.playhead)
            )
        } else {
            format!(
                "{} Recording: turn Preview on to change things over the sequence",
                icons::RECORD
            )
        };
        ui.label(egui::RichText::new(text).color(palette.error));
    } else if temporary > 0 {
        let mut key = false;
        let mut discard = false;
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, palette.warning))
            .corner_radius(theme::radius::CONTROL)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let what = if temporary == 1 {
                        "1 temporary change".to_owned()
                    } else {
                        format!("{temporary} temporary changes")
                    };
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {what}, not keyed yet. Moving the playhead drops it.",
                            icons::WARNING
                        ))
                        .color(palette.warning),
                    );
                    key = ui
                        .button(theme::with_icon(icons::KEY, tr("Key them")))
                        .on_hover_text(tr("Keep the changes as keys at the playhead"))
                        .clicked();
                    discard = ui
                        .button(tr("Discard"))
                        .on_hover_text(tr("Put things back as the sequence has them"))
                        .clicked();
                });
            });
        if key {
            doc.keys.key_pending();
        } else if discard {
            doc.keys.discard_pending();
        }
    } else if previewing {
        ui.weak(theme::with_icon(
            icons::EYE,
            tr("Move things in the Scene view (or change them in Properties) to try changes on the \
             sequence. They stay temporary until you key them, or turn on Record to key as you go."),
        ));
    }
}

/// The Sequencer's keys in detail: the dope sheet and Curves over the
/// property tracks (`shown` is the world the picked thing is keyed from).
fn keys_area(ui: &mut egui::Ui, doc: &mut SequenceDoc, scene: &SequencerScene, shown: &World) {
    let focus = scene
        .picked
        .as_ref()
        .and_then(|picked| picked_focus(shown, picked, doc.binding(shown, picked)));
    if doc.keys.keys(ui, focus.as_ref())
        && let Some(focus) = &focus
    {
        doc.keys.key_focus(focus);
    }
}

/// Puts temporary changes (moves not keyed yet) on `world`, each on the
/// Instance its binding finds, as a track's key would.
fn apply_temporary(world: &mut World, temporary: &[EvaluatedProperty]) {
    let mut applied = axcenity_anim::Applied::default();
    for change in temporary {
        let Some(id) = axcenity_anim::sequence::resolve_binding(world, &change.target) else {
            continue;
        };
        let rooted = EvaluatedProperty {
            target: ".".to_owned(),
            ..change.clone()
        };
        axcenity_anim::apply_evaluated(world, id, &[rooted], &mut applied);
    }
}

/// Puts the preview's world where the sequence has it at `time`, posed.
pub fn show_at(
    preview: &mut Preview,
    assets: &Assets,
    time: f64,
) -> axcenity_anim::sequence::Applied {
    let mut applied = preview.run.apply(&mut preview.world, time);
    preview.animators.update(&mut preview.world, assets, 0.0);
    // Camera rigs put their Cameras straight where their targets are: a
    // frame scrubbed to has no frame before it to catch up from.
    axcenity_core::camera_rig::step(&mut preview.world, None);
    applied.camera = applied.camera.map(|shot| shot.refreshed(&preview.world));
    preview.camera = applied.camera;
    applied
}

/// What keying the sequence's own camera keys: the Scene view's camera.
fn camera_focus(position: Vector3, orientation: Vector3) -> Focus {
    let value = |property, value: Vec<f32>| EvaluatedProperty {
        target: CAMERA_TARGET.to_owned(),
        property,
        value,
    };
    Focus {
        target: CAMERA_TARGET.to_owned(),
        name: "Camera".to_owned(),
        values: vec![
            value(
                PropertyName::Position,
                vec![position.x, position.y, position.z],
            ),
            value(
                PropertyName::Orientation,
                vec![orientation.x, orientation.y, 0.0],
            ),
            value(PropertyName::FieldOfView, vec![50.0]),
        ],
        transform: vec![PropertyName::Position, PropertyName::Orientation],
    }
}

/// The binding a new track or section of `picked` gets.
fn binding_of(picked: &Picked, by_tag: bool) -> String {
    match picked.tags.first() {
        Some(tag) if by_tag => format!("{}{tag}", axcenity_anim::sequence::TAG_PREFIX),
        _ => picked.path.clone(),
    }
}

/// What can be keyed on `picked`, as it is in `world` now.
/// `target` is the binding it's keyed by ([`SequenceDoc::binding`]).
pub(crate) fn picked_focus(world: &World, picked: &Picked, target: String) -> Option<Focus> {
    let applied = axcenity_anim::Applied::default();
    let root = world.root();
    let path = axcenity_anim::target_path(world, root, picked.id)?;
    // A sequence keys the sky, the weather, lights and lens effects too.
    let values: Vec<EvaluatedProperty> = PropertyName::sequence_keyable()
        .filter(|p| *p != PropertyName::Bone)
        .filter_map(|property| {
            let value = axcenity_anim::current_numbers(world, root, &path, property, &applied)?;
            property
                .widths()
                .contains(&value.len())
                .then(|| EvaluatedProperty {
                    target: target.clone(),
                    property,
                    value,
                })
        })
        .collect();
    if values.is_empty() {
        return None;
    }
    let ui = world.get(picked.id).is_some_and(|i| i.class().is_gui());
    let transform = if ui {
        vec![PropertyName::Position, PropertyName::Size]
    } else {
        vec![PropertyName::Position, PropertyName::Orientation]
    };
    Some(Focus {
        target,
        name: picked.name.clone(),
        values,
        transform,
    })
}

/// Add ▸ something at the playhead (bound to what's picked in the
/// Explorer), then Key camera and Bind by tag. Drawn in a toolbar row.
fn add_menu(ui: &mut egui::Ui, doc: &mut SequenceDoc, scene: &SequencerScene) {
    let binding = scene
        .picked
        .as_ref()
        .map(|picked| binding_of(picked, doc.by_tag));
    crate::widgets::menu_button(ui, Some(icons::PLUS), tr("Add"), |ui| {
        let picked = binding.clone().unwrap_or_default();
        let hint = "Select what it binds in the Explorer first";
        ui.weak(tr("At the playhead:"));
        ui.add_enabled_ui(binding.is_some(), |ui| {
            if ui
                .button(tr("Camera shot (the selected Camera)"))
                .on_hover_text(tr(
                    "From the playhead to the next shot, the view is this Camera's",
                ))
                .on_disabled_hover_text(hint)
                .clicked()
            {
                doc.add(Row::Camera, picked.clone(), "");
                ui.close();
            }
        });
        if ui
            .button(tr("Camera shot (the camera's own moves)"))
            .on_hover_text(tr(
                "From the playhead, the view follows the moves Key camera keys (Camera moves)",
            ))
            .clicked()
        {
            doc.add(Row::Camera, String::new(), "");
            ui.close();
        }
        if ui
            .button(tr("Subtitle"))
            .on_hover_text(tr("A line at the bottom of the screen"))
            .clicked()
        {
            doc.add(Row::Subtitle, String::new(), "");
            ui.close();
        }
        if ui
            .button(tr("Text"))
            .on_hover_text(tr(
                "A title on screen: place it, size it, color it and fade it",
            ))
            .clicked()
        {
            doc.add(Row::Text, String::new(), "");
            ui.close();
        }
        let ui_target = scene.picked.as_ref().filter(|p| p.is_ui());
        if ui
            .add_enabled(
                ui_target.is_some(),
                egui::Button::new(tr("UI (the selected Screen or Panel)")),
            )
            .on_hover_text(tr(
                "Shows one of the game's menus or HUD for a while, hidden around it",
            ))
            .on_disabled_hover_text(tr("Select a Screen or a Panel in the Explorer first"))
            .clicked()
            && let Some(target) = ui_target
        {
            doc.add(Row::Ui, binding_of(target, doc.by_tag), "");
            ui.close();
        }
        ui.add_enabled_ui(binding.is_some(), |ui| {
            crate::widgets::menu_button(ui, None, tr("Animation"), |ui| {
                if scene.clips.is_empty() {
                    ui.weak(tr("No clips in the project"));
                }
                for clip in scene.clips {
                    if ui.button(axcenity_anim::files::clip_name(clip)).clicked() {
                        doc.add(Row::Animation, picked.clone(), clip);
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(tr("A clip played on the selected character or Animator"))
            .on_disabled_hover_text(hint);
            if ui
                .button(tr("Sound (the selected Sound)"))
                .on_hover_text(tr(
                    "Adds an audio clip section for the selected Sound instance. Supports live \
                     preview, scrubbing, trimming, and splitting (Cut) on the Audio lane.",
                ))
                .on_disabled_hover_text(hint)
                .clicked()
            {
                doc.add(Row::Audio, picked.clone(), "");
                ui.close();
            }
        });
        if ui
            .button(tr("Fade"))
            .on_hover_text(tr("The screen fades from a color"))
            .clicked()
        {
            doc.add(Row::Fade, String::new(), "");
            ui.close();
        }
        if ui
            .button(tr("Letterbox"))
            .on_hover_text(tr("Black bars at the top and bottom"))
            .clicked()
        {
            doc.add(Row::Letterbox, String::new(), "");
            ui.close();
        }
        crate::widgets::menu_button(ui, None, tr("Sky (environment preset)"), |ui| {
            for preset in scene.presets {
                if ui
                    .button(preset)
                    .on_hover_text(tr(
                        "At the playhead the sky and the weather look like this preset; \
                         between two keys they blend from one to the next",
                    ))
                    .clicked()
                {
                    doc.add(Row::Environment, String::new(), preset);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tr(
            "One key sets the time of day, the air, the clouds, the weather and the wind \
             together, from a preset. Save your own from the Properties panel's Environment \
             presets (with nothing or Lighting selected).",
        ));
        crate::widgets::menu_button(ui, None, tr("Level"), |ui| {
            if scene.levels.is_empty() {
                ui.weak(tr("No other levels in the project"));
            }
            for level in scene.levels {
                if ui.button(level).clicked() {
                    doc.add(Row::Level, String::new(), level);
                    ui.close();
                }
            }
        });
        if ui
            .button(tr("Event"))
            .on_hover_text(tr("A named moment; scripts hear it as EventReached"))
            .clicked()
        {
            let name = format!("Event{}", doc.keys.file.events.len() + 1);
            let time = doc.keys.playhead;
            doc.keys.file.events.push(ClipEvent { time, name });
            doc.keys
                .file
                .events
                .sort_by(|a, b| a.time.total_cmp(&b.time));
            ui.close();
        }
    });
    if ui
        .button(theme::with_icon(icons::VIDEO_CAMERA, tr("Key camera")))
        .on_hover_text(tr(
            "Key the sequence's own camera at the playhead where the Scene view's camera is",
        ))
        .clicked()
    {
        let (position, orientation) = scene.camera;
        doc.keys.key_focus(&camera_focus(position, orientation));
    }
    let can_tag = scene.picked.as_ref().is_some_and(|p| !p.tags.is_empty());
    ui.add_enabled(
        can_tag,
        egui::Checkbox::new(&mut doc.by_tag, tr("Bind by tag")),
    )
    .on_hover_text(tr(
        "New tracks find the selected Instance by its first tag, so prefab copies can be bound",
    ))
    .on_disabled_hover_text(tr("The selected Instance has no tags"));
    match &binding {
        Some(binding) => ui.weak(format!("Adds for {}", lanes::binding_label(binding))),
        None => ui.weak(tr("Select something in the Explorer to add it")),
    };
}

/// A shot's camera: a list of every Camera and Spline in the world, the
/// camera's own moves, the selected one, picking one in the Scene view or
/// the Explorer, and a new one where the Scene view's camera is.
fn camera_rows(
    ui: &mut egui::Ui,
    cut: &mut CameraCut,
    scene: &SequencerScene,
    picking: &mut Option<(String, Option<InstanceId>)>,
    actions: &mut Vec<SequencerAction>,
) {
    const OWN: &str = "The camera's own moves";
    ui.label(tr("Camera"));
    // Older files name the World by its old name, so match what the
    // binding finds rather than its text.
    let current = axcenity_anim::sequence::resolve_binding(scene.world, &cut.camera);
    let is_current = |camera: &CameraChoice| current == Some(camera.id);
    let shown = if cut.camera.is_empty() {
        OWN.to_owned()
    } else {
        match scene.cameras.iter().find(|c| is_current(c)) {
            Some(camera) => camera.name.clone(),
            None => format!(
                "{} {} (not found)",
                icons::WARNING,
                lanes::binding_label(&cut.camera)
            ),
        }
    };
    egui::ComboBox::from_id_salt("sequence shot camera")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut cut.camera, String::new(), OWN)
                .on_hover_text(tr("The moves Key camera keys (the Camera moves lane)"));
            if scene.cameras.is_empty() {
                ui.weak(tr("No Cameras in the Workspace yet"));
            }
            for camera in scene.cameras {
                let icon = if camera.spline {
                    icons::PATH
                } else {
                    icons::VIDEO_CAMERA
                };
                if ui
                    .selectable_label(is_current(camera), theme::with_icon(icon, &camera.name))
                    .on_hover_text(&camera.path)
                    .clicked()
                {
                    cut.camera = camera.path.clone();
                }
            }
        })
        .response
        .on_hover_text(tr(
            "Every Camera in the game, and Splines a camera can ride",
        ));
    ui.end_row();
    ui.label("");
    ui.horizontal_wrapped(|ui| {
        let selected = scene.picked.as_ref().filter(|p| p.is_camera());
        if ui
            .add_enabled(selected.is_some(), egui::Button::new(tr("Use selected")))
            .on_hover_text(tr("The Camera selected in the Explorer or the Scene view"))
            .on_disabled_hover_text(tr(
                "Select a Camera in the Explorer or the Scene view first",
            ))
            .clicked()
            && let Some(picked) = selected
        {
            cut.camera = picked.path.clone();
        }
        let mut on = picking.as_ref().is_some_and(|(id, _)| *id == cut.id);
        if ui
            .toggle_value(&mut on, theme::with_icon(icons::CURSOR_CLICK, tr("Pick")))
            .on_hover_text(tr("Then click a Camera in the Scene view or the Explorer"))
            .changed()
        {
            *picking = on.then(|| (cut.id.clone(), scene.picked.as_ref().map(|p| p.id)));
        }
        if ui
            .button(theme::with_icon(icons::PLUS, tr("New camera from view")))
            .on_hover_text(tr(
                "Put a new Camera where the Scene view's camera is (turn Shots off to aim it) \
                 and use it for this shot",
            ))
            .clicked()
        {
            actions.push(SequencerAction::NewCamera);
        }
    });
    ui.end_row();
    ui.label("");
    if picking.as_ref().is_some_and(|(id, _)| *id == cut.id) {
        ui.colored_label(
            theme::palette(ui.ctx()).accent_text,
            tr("Click a Camera in the Scene view or the Explorer"),
        );
    } else {
        ui.weak(tr(
            "Or drag a Camera from the Explorer onto the Camera lane",
        ));
    }
    ui.end_row();
}

/// A title's settings: its words, where it sits (with Top, Middle and
/// Bottom), how big, its color and its fades.
fn text_rows(ui: &mut egui::Ui, s: &mut TextSection) {
    ui.label(tr("Text"));
    ui.add(
        egui::TextEdit::multiline(&mut s.text)
            .desired_rows(2)
            .desired_width(170.0),
    );
    ui.end_row();
    ui.label(tr("String key"));
    ui.add(egui::TextEdit::singleline(&mut s.key).desired_width(150.0))
        .on_hover_text(tr(
            "Optional: a key in the string table (File > Strings), shown in the player's \
             language instead of the text",
        ));
    ui.end_row();
    ui.label(tr("Place"));
    ui.horizontal_wrapped(|ui| {
        for (name, y) in [("Top", 0.2), ("Middle", 0.5), ("Bottom", 0.75)] {
            if ui
                .selectable_label(s.position == [0.5, y], name)
                .on_hover_text(format!(
                    "Centred across, at the {} of the screen",
                    name.to_lowercase()
                ))
                .clicked()
            {
                s.position = [0.5, y];
            }
        }
    });
    ui.end_row();
    ui.label("");
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut s.position[0])
                .speed(0.01)
                .range(0.0..=1.0)
                .prefix("across "),
        )
        .on_hover_text(tr("0 is the left edge, 1 the right"));
        ui.add(
            egui::DragValue::new(&mut s.position[1])
                .speed(0.01)
                .range(0.0..=1.0)
                .prefix("down "),
        )
        .on_hover_text(tr("0 is the top edge, 1 the bottom"));
    });
    ui.end_row();
    ui.label(tr("Size"));
    ui.add(
        egui::DragValue::new(&mut s.size)
            .speed(1.0)
            .range(8.0..=200.0)
            .suffix(" pt"),
    );
    ui.end_row();
    ui.label(tr("Color"));
    ui.color_edit_button_rgb(&mut s.color);
    ui.end_row();
    for (label, value) in [("Fade in", &mut s.fade_in), ("Fade out", &mut s.fade_out)] {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                .speed(0.05)
                .range(0.0..=10.0)
                .suffix(" s"),
        );
        ui.end_row();
    }
}

/// How long a transition is when one is first picked, in seconds.
const NEW_TRANSITION: f64 = 1.0;

/// What a transition is called in the picker.
fn transition_label(transition: &Transition) -> &'static str {
    match transition {
        Transition::Cut => "Cut",
        Transition::Dissolve { .. } => "Dissolve",
        Transition::FadeThrough { .. } => "Fade through color",
    }
}

/// A camera cut's transition: its kind, how long it lasts and, for a fade
/// through a color, the color.
fn transition_rows(ui: &mut egui::Ui, transition: &mut Transition) {
    // A change of kind keeps the length.
    let length = match transition.duration() {
        length if length > 0.0 => length,
        _ => NEW_TRANSITION,
    };
    let kinds = [
        (Transition::Cut, "From one frame to the next."),
        (
            Transition::Dissolve { duration: length },
            "The shot before fades into this one. Drawn in rendered movies (Render Movie); \
             the game and this preview show a cut, because a dissolve draws the world twice.",
        ),
        (
            Transition::FadeThrough {
                duration: length,
                color: [0.0, 0.0, 0.0],
            },
            "The screen fades to a color, the cut happens behind it, and it clears again. \
             The same in the game, this preview and a movie.",
        ),
    ];
    ui.label(tr("Transition"));
    egui::ComboBox::from_id_salt("sequence transition")
        .selected_text(transition_label(transition))
        .show_ui(ui, |ui| {
            for (kind, hint) in kinds {
                let chosen = transition_label(transition) == transition_label(&kind);
                if ui
                    .selectable_label(chosen, transition_label(&kind))
                    .on_hover_text(hint)
                    .clicked()
                    && !chosen
                {
                    *transition = kind;
                }
            }
        })
        .response
        .on_hover_text(tr(
            "How this cut takes over from the shot before it. A transition is centred on \
             the cut: half before, half after.",
        ));
    ui.end_row();
    let (Transition::Dissolve { duration } | Transition::FadeThrough { duration, .. }) = transition
    else {
        return;
    };
    ui.label(tr("Lasts"));
    ui.add(
        egui::DragValue::new(duration)
            .speed(0.05)
            .range(0.0..=60.0)
            .suffix(" s"),
    );
    ui.end_row();
    match transition {
        Transition::FadeThrough { color, .. } => {
            ui.label(tr("Color"));
            ui.color_edit_button_rgb(color);
            ui.end_row();
        }
        Transition::Dissolve { .. } => {
            ui.label("");
            ui.weak(tr("In the game and the preview it plays as a cut."));
            ui.end_row();
        }
        Transition::Cut => {}
    }
}

/// What an environment key's way to the next key is called in the picker.
fn blend_label(key: &EnvironmentKey) -> String {
    match key.interp {
        Interp::Step => "Hold, then switch".to_owned(),
        Interp::Linear => "Linear".to_owned(),
        Interp::Bezier => "Bezier".to_owned(),
        Interp::Ease => {
            let easing = key.easing.unwrap_or_default();
            format!(
                "Ease {} {}",
                easing.style.as_str(),
                easing.direction.as_str()
            )
        }
    }
}

/// An environment key: its preset, how it blends to the next key and
/// which way the clock turns on the way.
fn environment_rows(ui: &mut egui::Ui, key: &mut EnvironmentKey, presets: &[String], last: bool) {
    ui.label(tr("Preset"));
    egui::ComboBox::from_id_salt("sequence environment preset")
        .selected_text(key.preset.clone())
        .show_ui(ui, |ui| {
            for preset in presets {
                ui.selectable_value(&mut key.preset, preset.clone(), preset);
            }
        })
        .response
        .on_hover_text(tr(
            "What the sky and the weather look like at this key: a built-in preset or one \
             saved in this project (assets/environments).",
        ));
    ui.end_row();
    if !presets.contains(&key.preset) {
        ui.label("");
        ui.colored_label(
            theme::palette(ui.ctx()).warning,
            tr("This preset isn't in the project: the key is skipped."),
        );
        ui.end_row();
    }
    ui.label(tr("Blend"));
    egui::ComboBox::from_id_salt("sequence environment blend")
        .selected_text(blend_label(key))
        .show_ui(ui, |ui| {
            let mut pick =
                |ui: &mut egui::Ui, interp: Interp, easing: Option<Easing>, hint: &str| {
                    let choice = EnvironmentKey {
                        interp,
                        easing,
                        ..key.clone()
                    };
                    let chosen = key.interp == interp && key.easing == easing;
                    if ui
                        .selectable_label(chosen, blend_label(&choice))
                        .on_hover_text(hint)
                        .clicked()
                    {
                        key.interp = interp;
                        key.easing = easing;
                        if interp != Interp::Bezier {
                            key.bezier = None;
                        }
                    }
                };
            pick(ui, Interp::Linear, None, "At an even pace to the next key.");
            for direction in [
                EasingDirection::InOut,
                EasingDirection::In,
                EasingDirection::Out,
            ] {
                for style in [EasingStyle::Sine, EasingStyle::Quad, EasingStyle::Cubic] {
                    pick(
                        ui,
                        Interp::Ease,
                        Some(Easing::new(style, direction)),
                        "Slow at the eased end: In at the start, Out at the end, InOut at both.",
                    );
                }
            }
            pick(
                ui,
                Interp::Step,
                None,
                "Keeps this preset until the next key, then changes at once.",
            );
        })
        .response
        .on_hover_text(tr("How the look gets from this key to the next one."));
    ui.end_row();
    ui.label(tr("Clock"));
    egui::ComboBox::from_id_salt("sequence environment clock")
        .selected_text(clock_label(key.clock))
        .show_ui(ui, |ui| {
            for turn in ClockTurn::ALL {
                ui.selectable_value(&mut key.clock, turn, clock_label(turn));
            }
        })
        .response
        .on_hover_text(tr(
            "Which way the time of day turns to the next key. The short way from morning \
             (6) to evening (20) is back through midnight: pick Forward for a day to pass.",
        ));
    ui.end_row();
    if last {
        ui.label("");
        ui.weak(tr("The last key: its look is held to the end."));
        ui.end_row();
    }
}

fn clock_label(turn: ClockTurn) -> &'static str {
    match turn {
        ClockTurn::Shortest => "The short way",
        ClockTurn::Forward => "Forward (time passes)",
        ClockTurn::Backward => "Backward",
    }
}

/// The selected section's settings.
fn section_inspector(
    ui: &mut egui::Ui,
    doc: &mut SequenceDoc,
    scene: &SequencerScene,
    actions: &mut Vec<SequencerAction>,
) {
    let Some(section) = doc.selected else {
        ui.weak(tr("Pick a section to set it, or drag it to move it."));
        return;
    };
    let picked = scene.picked.as_ref().map(|p| binding_of(p, doc.by_tag));
    let mut delete = false;
    let binding = |ui: &mut egui::Ui, label: &str, value: &mut String| {
        ui.label(label);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(value).desired_width(150.0));
            if let Some(picked) = &picked
                && ui
                    .small_button(icons::CURSOR_CLICK)
                    .on_hover_text(format!("Bind {picked}"))
                    .clicked()
            {
                *value = picked.clone();
            }
        });
        ui.end_row();
    };
    let seconds = |ui: &mut egui::Ui, label: &str, value: &mut f64| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                .speed(0.05)
                .range(0.0..=3600.0)
                .suffix(" s"),
        );
        ui.end_row();
    };
    let share = |ui: &mut egui::Ui, label: &str, value: &mut f32| {
        ui.label(label);
        ui.add(egui::Slider::new(value, 0.0..=1.0));
        ui.end_row();
    };
    let span = doc.sections(section.row).get(section.index).cloned();
    let Some((mut start, mut end, _)) = span else {
        doc.selected = None;
        return;
    };
    ui.strong(section.row.label());
    crate::responsive::form(ui, "sequence section", |ui| {
        seconds(
            ui,
            if section.row.is_point() {
                "Time"
            } else {
                "Start"
            },
            &mut start,
        );
        if !section.row.is_point() {
            seconds(ui, tr("End"), &mut end);
        }
        let picking = &mut doc.picking;
        let f = &mut doc.file;
        let i = section.index;
        match section.row {
            Row::Camera => {
                if let Some(cut) = f.camera_cuts.get_mut(i) {
                    camera_rows(ui, cut, scene, picking, actions);
                    transition_rows(ui, &mut cut.transition);
                }
            }
            Row::Environment => {
                let last = i + 1 == f.environment.len();
                if let Some(key) = f.environment.get_mut(i) {
                    environment_rows(ui, key, scene.presets, last);
                }
            }
            Row::Animation => {
                if let Some(s) = f.animations.get_mut(i) {
                    binding(ui, tr("Animator"), &mut s.target);
                    ui.label(tr("Clip"));
                    egui::ComboBox::from_id_salt("sequence clip")
                        .selected_text(axcenity_anim::files::clip_name(&s.clip).to_owned())
                        .show_ui(ui, |ui| {
                            for clip in scene.clips {
                                ui.selectable_value(
                                    &mut s.clip,
                                    clip.clone(),
                                    axcenity_anim::files::clip_name(clip),
                                );
                            }
                        });
                    ui.end_row();
                    seconds(ui, tr("Blend in"), &mut s.blend_in);
                    seconds(ui, tr("Blend out"), &mut s.blend_out);
                }
            }
            Row::Audio => {
                if let Some(s) = f.audio.get_mut(i) {
                    binding(ui, tr("Sound"), &mut s.sound);
                }
            }
            Row::Fade => {
                if let Some(s) = f.fades.get_mut(i) {
                    share(ui, tr("From"), &mut s.from);
                    share(ui, tr("To"), &mut s.to);
                    ui.label(tr("Color"));
                    ui.color_edit_button_rgb(&mut s.color);
                    ui.end_row();
                }
            }
            Row::Letterbox => {
                if let Some(s) = f.letterbox.get_mut(i) {
                    share(ui, tr("Bar height"), &mut s.size);
                    seconds(ui, tr("Slide"), &mut s.ramp);
                }
            }
            Row::Subtitle => {
                if let Some(s) = f.subtitles.get_mut(i) {
                    ui.label(tr("String key"));
                    ui.add(egui::TextEdit::singleline(&mut s.key).desired_width(150.0))
                        .on_hover_text(tr("A key in the string table (File > Strings): shown in the player's language"));
                    ui.end_row();
                    ui.label(tr("Text"));
                    ui.add(egui::TextEdit::singleline(&mut s.text).desired_width(150.0))
                        .on_hover_text(tr("Shown when the string table hasn't got the key"));
                    ui.end_row();
                }
            }
            Row::Text => {
                if let Some(s) = f.texts.get_mut(i) {
                    text_rows(ui, s);
                }
            }
            Row::Ui => {
                if let Some(s) = f.ui.get_mut(i) {
                    binding(ui, tr("Screen or Panel"), &mut s.target);
                    ui.label("");
                    ui.weak(tr("Shown from its start to its end, hidden around it"));
                    ui.end_row();
                }
            }
            Row::Level => {
                if let Some(s) = f.levels.get_mut(i) {
                    ui.label(tr("Level"));
                    egui::ComboBox::from_id_salt("sequence level")
                        .selected_text(s.level.clone())
                        .show_ui(ui, |ui| {
                            for level in scene.levels {
                                ui.selectable_value(&mut s.level, level.clone(), level);
                            }
                        });
                    ui.end_row();
                }
            }
        }
    });
    if ui
        .button(format!("{} Delete section", icons::TRASH))
        .clicked()
    {
        delete = true;
    }
    if delete {
        doc.delete(section);
    } else {
        doc.set_span(section, start, end);
    }
}

pub mod lanes;

#[cfg(test)]
mod tests;
