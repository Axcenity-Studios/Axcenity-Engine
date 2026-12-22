//! The Sequencer's timeline, laid out as a video editor's: a ruler, then a
//! lane per track with its name on the left and its clips (sections) on
//! the right, all under one playhead.
//!
//! - **Lanes** ([`lanes`]): the Camera's shots always, then only what the
//!   sequence has: subtitles, each object it moves (a lane of diamonds
//!   where any of its properties has a key, unfolding to a lane per
//!   property) with its animation clips, sounds, fades, letterbox, the
//!   sky (environment keys), levels and events. Clips that overlap in a
//!   kind of track stack into a second lane, as a video editor's V1, V2.
//! - **Select** drags a clip (or its ends to trim it) and key diamonds,
//!   and snaps to the playhead, other clips' ends, keys and events (hold
//!   Alt to place freely). **Cut** splits the clip clicked where it was
//!   clicked; **C** splits the selected one at the playhead
//!   ([`SequenceDoc::split`]).
//! - The ruler sets the playhead. **Ctrl+wheel** zooms the time around
//!   the pointer, **Shift+wheel** moves along it; **Fit** shows it all.

use axcenity_locale::tr;
use std::collections::BTreeSet;

use egui::Color32;

use super::*;
use crate::animation::property_editor::PropertyDoc;

/// The track names' column, in points.
pub const HEADER: f32 = 172.0;
/// A lane's height, in points.
const LANE: f32 = 24.0;
/// The ruler's height, in points.
const RULER: f32 = 22.0;
/// How close (in points) a dragged time comes to an edit point before it
/// jumps to it.
const SNAP: f32 = 8.0;
/// The least time the view shows when zoomed all the way in, in seconds.
const MIN_SPAN: f64 = 0.25;

/// What a click on a clip does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Pick, move and trim.
    #[default]
    Select,
    /// Split the clip where it's clicked.
    Cut,
}

/// What a lane holds.
#[derive(Clone, Debug, PartialEq)]
pub enum LaneKind {
    /// Sections of a row, by index (one lane of a stack).
    Sections(Row, Vec<usize>),
    /// Every key track of one bound target, as diamonds where any has a key.
    Object(String),
    /// One key track, by id.
    Track(String),
    Events,
}

/// Whether `lane` shows `section`.
pub fn holds(lane: &Lane, section: Section) -> bool {
    matches!(&lane.kind, LaneKind::Sections(row, indices)
        if *row == section.row && indices.contains(&section.index))
}

/// One lane of the timeline.
#[derive(Clone, Debug)]
pub struct Lane {
    pub kind: LaneKind,
    pub label: String,
    pub icon: &'static str,
    pub color: Color32,
    /// Drawn indented under the lane before it (a property of an object).
    pub nested: bool,
    /// The object it folds open or shut, if it's an object's lane.
    pub fold: Option<String>,
    /// What the name's hover says.
    pub hint: &'static str,
}

/// Each kind of track's color: told apart by lightness as well as hue.
mod colors {
    use eframe::egui::Color32;
    pub const CAMERA: Color32 = Color32::from_rgb(63, 182, 168);
    pub const TEXT: Color32 = Color32::from_rgb(224, 164, 58);
    pub const OBJECT: Color32 = Color32::from_rgb(111, 158, 240);
    pub const ANIMATION: Color32 = Color32::from_rgb(92, 192, 122);
    pub const SOUND: Color32 = Color32::from_rgb(88, 185, 217);
    pub const LOOK: Color32 = Color32::from_rgb(154, 161, 173);
    pub const SKY: Color32 = Color32::from_rgb(226, 136, 90);
    pub const LEVEL: Color32 = Color32::from_rgb(169, 139, 232);
    pub const EVENT: Color32 = Color32::from_rgb(240, 200, 80);
    pub const UI: Color32 = Color32::from_rgb(214, 120, 180);
}

/// What a drag on the timeline moves.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    Section {
        section: Section,
        grab: Grab,
        from: f64,
    },
    /// Keys and where each started; `anchor` is the grabbed key's time.
    Keys {
        start: Vec<(KeyRef, f64)>,
        from: f64,
        anchor: f64,
    },
    Event(usize),
    Scrub,
}

type KeyRef = (String, String);

/// What the pointer is over in a lane.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Section {
        section: Section,
        start: f64,
        end: f64,
        grab: Grab,
    },
    Keys {
        time: f64,
        keys: Vec<KeyRef>,
    },
    Event(usize),
    /// An empty stretch of a lane (right-clicked): on the Camera lane it
    /// offers the scene's cameras for a new shot at `time`.
    Empty {
        camera: bool,
        time: f64,
    },
}

/// The name a binding is shown by: its last name, or its tag.
pub fn binding_label(binding: &str) -> String {
    if binding == CAMERA_TARGET {
        return tr("Camera moves").to_owned();
    }
    if let Some(tag) = binding.strip_prefix(axcenity_anim::sequence::TAG_PREFIX) {
        return format!("{tag} (tag)");
    }
    binding.rsplit('/').next().unwrap_or(binding).to_owned()
}

/// Puts each section of `spans` in the first lane where it doesn't overlap
/// the one before: each lane's indices, in time order.
fn stacked(spans: &[(f64, f64, String)], keep: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..spans.len()).filter(|&i| keep(i)).collect();
    order.sort_by(|&a, &b| spans[a].0.total_cmp(&spans[b].0));
    let mut lanes: Vec<(f64, Vec<usize>)> = Vec::new();
    for i in order {
        let (start, end, _) = spans[i];
        match lanes
            .iter_mut()
            .find(|(free_at, _)| *free_at <= start + 1e-9)
        {
            Some(lane) => {
                lane.0 = end;
                lane.1.push(i);
            }
            None => lanes.push((end, vec![i])),
        }
    }
    lanes.into_iter().map(|(_, lane)| lane).collect()
}

/// The open sequence's lanes, top to bottom; `folds` are the objects shown
/// unfolded (a lane per property).
pub fn lanes(doc: &SequenceDoc, folds: &BTreeSet<String>) -> Vec<Lane> {
    let mut out = Vec::new();
    let push_row = |out: &mut Vec<Lane>,
                    row: Row,
                    label: &str,
                    icon: &'static str,
                    color: Color32,
                    hint: &'static str,
                    keep: &dyn Fn(usize) -> bool| {
        let spans = doc.sections(row);
        for (n, lane) in stacked(&spans, keep).into_iter().enumerate() {
            out.push(Lane {
                kind: LaneKind::Sections(row, lane),
                label: if n == 0 {
                    label.to_owned()
                } else {
                    format!("{label} {}", n + 1)
                },
                icon,
                color,
                nested: false,
                fold: None,
                hint,
            });
        }
    };
    // The Camera's shots, always, so there's somewhere to put the first.
    let cuts = (0..doc.file.camera_cuts.len()).collect();
    out.push(Lane {
        kind: LaneKind::Sections(Row::Camera, cuts),
        label: "Camera".to_owned(),
        icon: icons::VIDEO_CAMERA,
        color: colors::CAMERA,
        nested: false,
        fold: None,
        hint: "The shots: from each cut to the next, the view is that Camera's",
    });
    let tracks = &doc.keys.file.tracks;
    let mut objects: Vec<String> = Vec::new();
    if tracks.iter().any(|t| t.target == CAMERA_TARGET) {
        objects.push(CAMERA_TARGET.to_owned());
    }
    push_row(
        &mut out,
        Row::Subtitle,
        "Subtitles",
        icons::CHAT_TEXT,
        colors::TEXT,
        "Lines at the bottom of the screen",
        &|_| true,
    );
    push_row(
        &mut out,
        Row::Text,
        "Text",
        icons::TEXT_T,
        colors::TEXT,
        "Titles on screen: placed, sized, colored and faded",
        &|_| true,
    );
    push_row(
        &mut out,
        Row::Ui,
        "UI",
        icons::BROWSER,
        colors::UI,
        "The game's own menus and HUD, each shown from its start to its end",
        &|_| true,
    );
    for target in doc
        .file
        .animations
        .iter()
        .map(|s| &s.target)
        .chain(tracks.iter().map(|t| &t.target))
    {
        if !objects.contains(target) {
            objects.push(target.clone());
        }
    }
    for target in &objects {
        let keyed: Vec<&axcenity_anim::PropertyTrack> =
            tracks.iter().filter(|t| &t.target == target).collect();
        if !keyed.is_empty() {
            let open = folds.contains(target);
            out.push(Lane {
                kind: LaneKind::Object(target.clone()),
                label: binding_label(target),
                icon: if target == CAMERA_TARGET {
                    icons::VIDEO_CAMERA
                } else {
                    icons::CUBE
                },
                color: if target == CAMERA_TARGET {
                    colors::CAMERA
                } else {
                    colors::OBJECT
                },
                nested: false,
                fold: Some(target.clone()),
                hint: "Its keys: a diamond where any of its properties has one. The arrow shows \
                       each property.",
            });
            if open {
                for track in keyed {
                    out.push(Lane {
                        kind: LaneKind::Track(track.id.clone()),
                        label: track.property.as_str().to_owned(),
                        icon: "",
                        color: colors::OBJECT,
                        nested: true,
                        fold: None,
                        hint: "This property's keys",
                    });
                }
            }
        }
        let name = binding_label(target);
        push_row(
            &mut out,
            Row::Animation,
            &format!("{name} animation"),
            icons::PERSON_SIMPLE_WALK,
            colors::ANIMATION,
            "Animation clips played on it",
            &|i| doc.file.animations[i].target == *target,
        );
    }
    push_row(
        &mut out,
        Row::Audio,
        "Sound",
        icons::WAVEFORM,
        colors::SOUND,
        "Sounds, each from its clip's start",
        &|_| true,
    );
    push_row(
        &mut out,
        Row::Fade,
        "Fade",
        icons::CIRCLE_HALF,
        colors::LOOK,
        "The screen covered in a color",
        &|_| true,
    );
    push_row(
        &mut out,
        Row::Letterbox,
        "Letterbox",
        icons::FRAME_CORNERS,
        colors::LOOK,
        "Black bars at the top and bottom",
        &|_| true,
    );
    push_row(
        &mut out,
        Row::Environment,
        "Sky",
        icons::CLOUD_SUN,
        colors::SKY,
        "Environment keys: the time of day, the air, clouds, weather and wind blend from one \
         preset to the next",
        &|_| true,
    );
    push_row(
        &mut out,
        Row::Level,
        "Levels",
        icons::STACK,
        colors::LEVEL,
        "Another level added beside this one",
        &|_| true,
    );
    if !doc.keys.file.events.is_empty() {
        out.push(Lane {
            kind: LaneKind::Events,
            label: "Events".to_owned(),
            icon: icons::FLAG,
            color: colors::EVENT,
            nested: false,
            fold: None,
            hint: "Scripts hear each as EventReached when it's passed. Drag one to move it, \
                   right-click to remove it.",
        });
    }
    out
}

/// The time the timeline shows, from and to.
pub fn shown_span(doc: &SequenceDoc) -> (f64, f64) {
    let duration = doc.duration().max(1e-3);
    match doc.view {
        Some((from, to)) if to - from >= MIN_SPAN.min(duration) => {
            let span = (to - from).min(duration);
            let from = from.clamp(0.0, duration - span);
            (from, from + span)
        }
        _ => (0.0, duration),
    }
}

/// Zooms the view by `factor` (above 1 shows less time) around `at`.
pub fn zoom(doc: &mut SequenceDoc, factor: f64, at: f64) {
    let duration = doc.duration().max(1e-3);
    let (from, to) = shown_span(doc);
    let span = ((to - from) / factor).clamp(MIN_SPAN.min(duration), duration);
    let share = if to > from {
        (at - from) / (to - from)
    } else {
        0.5
    };
    let from = (at - share * span).clamp(0.0, duration - span);
    doc.view = (span < duration - 1e-9).then_some((from, from + span));
}

/// Moves the view along by `seconds`.
pub fn pan(doc: &mut SequenceDoc, seconds: f64) {
    let duration = doc.duration();
    let (from, to) = shown_span(doc);
    let span = to - from;
    if span >= duration {
        return;
    }
    let from = (from + seconds).clamp(0.0, duration - span);
    doc.view = Some((from, from + span));
}

/// Where a time is across a lane, and back.
#[derive(Clone, Copy)]
struct Map {
    left: f32,
    width: f32,
    from: f64,
    to: f64,
}

impl Map {
    fn x(&self, time: f64) -> f32 {
        self.left + ((time - self.from) / (self.to - self.from).max(1e-9)) as f32 * self.width
    }
    fn time(&self, x: f32) -> f64 {
        self.from + f64::from((x - self.left) / self.width.max(1.0)) * (self.to - self.from)
    }
    fn seconds_per_point(&self) -> f64 {
        (self.to - self.from) / f64::from(self.width.max(1.0))
    }
}

/// Every time a dragged time can snap to: the start and end, each
/// section's ends but `except`'s, cuts, environment keys, events, the
/// playhead and every key.
pub fn snap_points(doc: &SequenceDoc, except: Option<Section>) -> Vec<f64> {
    let mut points = vec![0.0, doc.duration(), doc.keys.playhead];
    for row in Row::ALL {
        for (index, (start, end, _)) in doc.sections(row).into_iter().enumerate() {
            if except != Some(Section { row, index }) {
                points.extend([start, end]);
            }
        }
    }
    points.extend(doc.keys.file.events.iter().map(|e| e.time));
    points.extend(
        doc.keys
            .file
            .tracks
            .iter()
            .flat_map(|t| t.keys.iter().map(|k| k.time)),
    );
    points
}

/// The nearest of `points` within `reach` seconds of `time`.
fn nearest(time: f64, points: &[f64], reach: f64) -> Option<f64> {
    points
        .iter()
        .copied()
        .filter(|p| (p - time).abs() <= reach)
        .min_by(|a, b| (a - time).abs().total_cmp(&(b - time).abs()))
}

/// `time` snapped to an edit point within reach (unless `free`), or else
/// to a whole frame.
fn snapped(doc: &SequenceDoc, time: f64, points: &[f64], reach: f64, free: bool) -> f64 {
    let duration = doc.duration();
    if !free
        && doc.snap_edges
        && let Some(point) = nearest(time, points, reach)
    {
        return clean(point.clamp(0.0, duration));
    }
    let fps = doc.keys.fps.max(1.0);
    clean(((time * fps).round() / fps).clamp(0.0, duration))
}

/// `time` to the microsecond, so sums of frame times are written as
/// `11` rather than `10.999999999999998`.
fn clean(time: f64) -> f64 {
    (time * 1e6).round() / 1e6
}

/// The keys of `target`'s tracks (or of one track), grouped by time.
fn keys_by_time(doc: &PropertyDoc, kind: &LaneKind) -> Vec<(f64, Vec<KeyRef>)> {
    let mut keys: Vec<(f64, KeyRef)> = doc
        .file
        .tracks
        .iter()
        .filter(|t| match kind {
            LaneKind::Object(target) => &t.target == target,
            LaneKind::Track(id) => &t.id == id,
            _ => false,
        })
        .flat_map(|t| {
            t.keys
                .iter()
                .map(move |k| (k.time, (t.id.clone(), k.id.clone())))
        })
        .collect();
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, Vec<KeyRef>)> = Vec::new();
    for (time, key) in keys {
        match out.last_mut() {
            Some((at, group)) if (*at - time).abs() < 1e-6 => group.push(key),
            _ => out.push((time, vec![key])),
        }
    }
    out
}

/// The tools above the lanes: Select and Cut, snapping, zoom and Fit.
pub fn tools(ui: &mut egui::Ui, doc: &mut SequenceDoc) {
    ui.selectable_value(
        &mut doc.tool,
        Tool::Select,
        theme::with_icon(icons::CURSOR, tr("Select")),
    )
    .on_hover_text(tr(
        "Pick a clip, drag it to move it, or drag its ends to trim it",
    ));
    ui.selectable_value(
        &mut doc.tool,
        Tool::Cut,
        theme::with_icon(icons::SCISSORS, tr("Cut")),
    )
    .on_hover_text(tr(
        "Click a clip to cut it in two there. C cuts the selected clip at the playhead.",
    ));
    ui.toggle_value(
        &mut doc.snap_edges,
        theme::with_icon(icons::MAGNET, tr("Snap")),
    )
    .on_hover_text(tr(
        "Dragged clips, ends, keys and the playhead jump to the playhead, clip ends, keys and \
             events nearby. Hold Alt to place freely.",
    ));
    let middle = {
        let (from, to) = shown_span(doc);
        (from + to) / 2.0
    };
    if ui
        .small_button(icons::MAGNIFYING_GLASS_MINUS)
        .on_hover_text(tr("Show more time (Ctrl+wheel over the timeline)"))
        .clicked()
    {
        zoom(doc, 0.5, middle);
    }
    if ui
        .small_button(icons::MAGNIFYING_GLASS_PLUS)
        .on_hover_text(tr(
            "Show less time, closer up (Ctrl+wheel over the timeline)",
        ))
        .clicked()
    {
        zoom(doc, 2.0, middle);
    }
    if ui
        .add_enabled(doc.view.is_some(), egui::Button::new(tr("Fit")).small())
        .on_hover_text(tr("Show the whole sequence"))
        .clicked()
    {
        doc.view = None;
    }
}

/// The ruler and the lanes. `range` is the play range, shaded.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut SequenceDoc,
    scene: &SequencerScene,
    shown: &World,
    range: Option<(f64, f64)>,
    actions: &mut Vec<SequencerAction>,
) {
    let palette = theme::palette(ui.ctx());
    let whole = ui.available_rect_before_wrap();
    let width = ui.available_width().max(HEADER + 120.0);
    let (from, to) = shown_span(doc);
    let map = Map {
        left: whole.left() + HEADER,
        width: (width - HEADER - 6.0).max(60.0),
        from,
        to,
    };
    let free = ui.input(|input| input.modifiers.alt);
    let reach = map.seconds_per_point() * f64::from(SNAP);

    // The ruler: click or drag to move the playhead.
    let (rect, ruler) =
        ui.allocate_exact_size(egui::vec2(width, RULER), egui::Sense::click_and_drag());
    {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, palette.panel);
        painter.text(
            rect.left_center() + egui::vec2(8.0, 0.0),
            egui::Align2::LEFT_CENTER,
            transport::clock(doc.keys.playhead),
            egui::FontId::monospace(theme::type_scale::SMALL),
            palette.text_strong,
        );
        let step = nice_step(to - from, map.width);
        let mut tick = (from / step).ceil() * step;
        while tick <= to + 1e-9 {
            let x = map.x(tick);
            painter.line_segment(
                [
                    egui::pos2(x, rect.bottom() - 6.0),
                    egui::pos2(x, rect.bottom()),
                ],
                egui::Stroke::new(1.0_f32, palette.border_strong),
            );
            painter.text(
                egui::pos2(x + 3.0, rect.top() + 3.0),
                egui::Align2::LEFT_TOP,
                tick_label(tick),
                egui::FontId::proportional(theme::type_scale::CAPTION),
                palette.text_weak,
            );
            tick += step;
        }
        playhead(&painter, map, rect, doc.keys.playhead, palette.accent, true);
    }
    if (ruler.clicked() || ruler.dragged())
        && let Some(pos) = ruler.interact_pointer_pos()
    {
        let points = snap_points(doc, None)
            .into_iter()
            .filter(|p| (p - doc.keys.playhead).abs() > 1e-9)
            .collect::<Vec<_>>();
        doc.keys.playhead = snapped(doc, map.time(pos.x), &points, reach, free);
        doc.keys.playing = false;
    }
    ruler.on_hover_text(tr("Click or drag to move the playhead"));

    let lanes = lanes(doc, &doc.folds.clone());
    egui::ScrollArea::vertical()
        .id_salt("sequencer lanes")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for lane in &lanes {
                let top = ui.cursor().top();
                let drop = lane_row(ui, doc, lane, map, range, free, reach, scene, actions);
                if doc.reveal.is_some_and(|section| holds(lane, section)) {
                    let x = ui.max_rect().x_range();
                    ui.scroll_to_rect(egui::Rect::from_x_y_ranges(x, top..=top + LANE), None);
                    doc.reveal = None;
                }
                if let Some((id, time)) = drop {
                    dropped(doc, scene, shown, id, time);
                }
            }
            // Room under the last lane, where nothing is: a click there
            // picks nothing.
            let (_, rest) = ui.allocate_exact_size(egui::vec2(width, LANE), egui::Sense::click());
            if rest.clicked() {
                doc.selected = None;
                doc.keys.selected.clear();
            }
        });

    // Ctrl+wheel zooms around the pointer; Shift+wheel moves along.
    let over = ui
        .ctx()
        .pointer_hover_pos()
        .filter(|pos| whole.contains(*pos) && pos.x > map.left);
    if let Some(pos) = over {
        let (zoom_by, along) = ui.input(|input| (input.zoom_delta(), input.smooth_scroll_delta.x));
        if (zoom_by - 1.0).abs() > 1e-4 {
            zoom(doc, f64::from(zoom_by), map.time(pos.x));
        }
        if along.abs() > 0.0 {
            pan(doc, -f64::from(along) * map.seconds_per_point());
        }
    }
}

/// The playhead's line through `rect`, with a tab at the top of the ruler.
fn playhead(
    painter: &egui::Painter,
    map: Map,
    rect: egui::Rect,
    time: f64,
    color: Color32,
    tab: bool,
) {
    let x = map.x(time);
    if x < map.left - 1.0 {
        return;
    }
    painter.line_segment(
        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
        egui::Stroke::new(1.5_f32, color),
    );
    if tab {
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(x - 5.0, rect.top()),
                egui::pos2(x + 5.0, rect.top()),
                egui::pos2(x, rect.top() + 7.0),
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
}

/// A tick's time on the ruler: `0:04` on whole seconds, `0:04.50` between.
fn tick_label(seconds: f64) -> String {
    let rounded = seconds.round();
    if (seconds - rounded).abs() < 1e-6 {
        let whole = rounded as u64;
        format!("{}:{:02}", whole / 60, whole % 60)
    } else {
        transport::clock(seconds)
    }
}

/// A ruler step (seconds) that leaves labels at least 56 points apart.
fn nice_step(span: f64, width: f32) -> f64 {
    let fits = (width / 56.0).max(1.0) as f64;
    [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0]
        .into_iter()
        .find(|step| span / step <= fits)
        .unwrap_or(span)
}

/// Something dragged from the Explorer and let go on the timeline at
/// `time`: a Camera (or a Spline) becomes a shot there, a Sound plays from
/// there, and anything else is keyed there as it is now (a lane of its own).
/// The playhead moves to `time`.
pub fn dropped(
    doc: &mut SequenceDoc,
    scene: &SequencerScene,
    shown: &World,
    id: InstanceId,
    time: f64,
) {
    let Some(picked) = Picked::of(scene.world, id) else {
        return;
    };
    doc.keys.playhead = time.clamp(0.0, doc.duration());
    doc.keys.playing = false;
    let binding = doc.binding(shown, &picked);
    if picked.is_camera() {
        doc.add(Row::Camera, binding, "");
    } else if picked.class == ClassName::Sound {
        doc.add(Row::Audio, binding, "");
    } else if let Some(focus) = picked_focus(shown, &picked, binding) {
        doc.keys.key_focus(&focus);
        doc.selected = None;
    }
}

/// One lane: its name on the left, its clips or keys on the right.
/// Returns an Explorer row let go on it, and the time it was let go at.
#[allow(clippy::too_many_arguments)] // The lane, where it is, and the tab's.
fn lane_row(
    ui: &mut egui::Ui,
    doc: &mut SequenceDoc,
    lane: &Lane,
    map: Map,
    range: Option<(f64, f64)>,
    free: bool,
    reach: f64,
    scene: &SequencerScene,
    actions: &mut Vec<SequencerAction>,
) -> Option<(InstanceId, f64)> {
    let palette = theme::palette(ui.ctx());
    let width = map.left - ui.max_rect().left() + map.width + 6.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width.max(ui.available_width()), LANE),
        egui::Sense::click_and_drag(),
    );
    let head = egui::Rect::from_min_size(rect.min, egui::vec2(HEADER, LANE));
    let area = egui::Rect::from_min_max(egui::pos2(map.left, rect.top()), rect.max);
    let painter = ui.painter_at(rect);

    // The name.
    painter.rect_filled(head, 0.0, palette.panel);
    let mut x = head.left() + if lane.nested { 26.0 } else { 8.0 };
    if let Some(target) = &lane.fold {
        let open = doc.folds.contains(target);
        painter.text(
            egui::pos2(x, head.center().y),
            egui::Align2::LEFT_CENTER,
            if open {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            },
            egui::FontId::proportional(theme::type_scale::SMALL),
            palette.text_weak,
        );
    }
    x += 14.0;
    painter.rect_filled(
        egui::Rect::from_center_size(egui::pos2(x, head.center().y), egui::vec2(8.0, 8.0)),
        2.0,
        lane.color,
    );
    x += 9.0;
    let label = if lane.icon.is_empty() {
        lane.label.clone()
    } else {
        theme::with_icon(lane.icon, &lane.label)
    };
    // An object with a temporary change (not keyed yet) is named in amber.
    let temporary = match &lane.kind {
        LaneKind::Object(target) => doc.keys.pending().iter().any(|p| &p.target == target),
        _ => false,
    };
    painter.with_clip_rect(head.shrink(1.0)).text(
        egui::pos2(x, head.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(theme::type_scale::SMALL),
        if temporary {
            palette.warning
        } else {
            palette.text
        },
    );
    painter.line_segment(
        [
            egui::pos2(head.right(), rect.top()),
            egui::pos2(head.right(), rect.bottom()),
        ],
        egui::Stroke::new(1.0_f32, palette.border),
    );

    // The lane.
    let lane_painter = ui.painter_at(area);
    lane_painter.rect_filled(area.shrink2(egui::vec2(0.0, 0.5)), 0.0, palette.inset);
    if let Some((a, b)) = range {
        lane_painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(map.x(a), area.top()),
                egui::pos2(map.x(b), area.bottom()),
            ),
            0.0,
            palette.accent_soft,
        );
    }
    // A drag starts a few points from where it was pressed: what it grabs
    // (a clip's edge or its body) and where it's held from is the press.
    let pressed_at = response
        .drag_started()
        .then(|| ui.input(|input| input.pointer.press_origin()))
        .flatten();
    let pointer = pressed_at
        .or_else(|| response.interact_pointer_pos())
        .or_else(|| response.hover_pos());
    let mut hit: Option<Hit> = None;
    let fill = |color: Color32| color.gamma_multiply(0.35);
    match &lane.kind {
        LaneKind::Sections(row, indices) => {
            let spans = doc.sections(*row);
            for &index in indices {
                let Some((start, end, text)) = spans.get(index) else {
                    continue;
                };
                let section = Section { row: *row, index };
                let x0 = map.x(*start);
                let x1 = map.x(*end).max(x0 + 4.0);
                let bar = egui::Rect::from_min_max(
                    egui::pos2(x0, area.top() + 2.0),
                    egui::pos2(x1, area.bottom() - 2.0),
                );
                let chosen = doc.selected == Some(section);
                lane_painter.rect(
                    bar,
                    3.0,
                    if chosen {
                        lane.color.gamma_multiply(0.75)
                    } else {
                        fill(lane.color)
                    },
                    egui::Stroke::new(if chosen { 2.0_f32 } else { 1.0 }, lane.color),
                    egui::StrokeKind::Inside,
                );
                lane_painter
                    .with_clip_rect(bar.shrink(2.0).intersect(area))
                    .text(
                        egui::pos2(bar.left().max(area.left()) + 5.0, bar.center().y),
                        egui::Align2::LEFT_CENTER,
                        text,
                        egui::FontId::proportional(theme::type_scale::SMALL),
                        if chosen {
                            palette.text_strong
                        } else {
                            palette.text
                        },
                    );
                if *row == Row::Environment {
                    // The tick where its preset is reached.
                    lane_painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(x0, area.top() + 2.0),
                            egui::pos2(x0 + 2.0, area.bottom() - 2.0),
                        ),
                        0.0,
                        lane.color,
                    );
                }
                if let Some(pos) = pointer
                    && bar.expand2(egui::vec2(EDGE / 2.0, 0.0)).contains(pos)
                    && area.contains(pos)
                {
                    let grab = if !row.is_point() && (pos.x - bar.left()).abs() < EDGE {
                        Grab::Start
                    } else if !row.is_point() && (pos.x - bar.right()).abs() < EDGE {
                        Grab::End
                    } else {
                        Grab::Body {
                            start: *start,
                            end: *end,
                        }
                    };
                    hit = Some(Hit::Section {
                        section,
                        start: *start,
                        end: *end,
                        grab,
                    });
                }
            }
            if *row == Row::Camera {
                // A transition, as a line under its cut over its seconds.
                let mut cuts = SequenceFile::new(doc.duration().max(1e-6));
                cuts.camera_cuts.clone_from(&doc.file.camera_cuts);
                for index in 0..cuts.camera_cuts.len() {
                    if let Some((start, end)) = cuts.transition_span(index) {
                        lane_painter.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(map.x(start), area.bottom() - 4.0),
                                egui::pos2(map.x(end), area.bottom() - 1.0),
                            ),
                            1.0,
                            palette.accent,
                        );
                    }
                }
                if indices.is_empty() {
                    lane_painter.text(
                        area.left_center() + egui::vec2(8.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        tr("No shots yet: select a Camera and Add ▸ Camera shot"),
                        egui::FontId::proportional(theme::type_scale::CAPTION),
                        palette.text_weak,
                    );
                }
            }
        }
        LaneKind::Object(_) | LaneKind::Track(_) => {
            let groups = keys_by_time(&doc.keys, &lane.kind);
            if let (Some(first), Some(last)) = (groups.first(), groups.last()) {
                lane_painter.line_segment(
                    [
                        egui::pos2(map.x(first.0), area.center().y),
                        egui::pos2(map.x(last.0), area.center().y),
                    ],
                    egui::Stroke::new(2.0_f32, fill(lane.color)),
                );
            }
            for (time, keys) in groups {
                let center = egui::pos2(map.x(time), area.center().y);
                let chosen = keys.iter().all(|k| doc.keys.selected.contains(k));
                let size = if lane.nested { 4.5 } else { 5.5 };
                lane_painter.add(egui::Shape::convex_polygon(
                    vec![
                        center + egui::vec2(0.0, -size),
                        center + egui::vec2(size, 0.0),
                        center + egui::vec2(0.0, size),
                        center + egui::vec2(-size, 0.0),
                    ],
                    if chosen {
                        palette.text_strong
                    } else {
                        lane.color
                    },
                    egui::Stroke::new(1.0_f32, palette.inset),
                ));
                if let Some(pos) = pointer
                    && (pos.x - center.x).abs() <= size + 2.0
                    && area.contains(pos)
                {
                    hit = Some(Hit::Keys { time, keys });
                }
            }
        }
        LaneKind::Events => {
            for (index, event) in doc.keys.file.events.iter().enumerate() {
                let x = map.x(event.time);
                lane_painter.line_segment(
                    [
                        egui::pos2(x, area.top() + 2.0),
                        egui::pos2(x, area.bottom() - 2.0),
                    ],
                    egui::Stroke::new(2.0_f32, lane.color),
                );
                lane_painter.text(
                    egui::pos2(x + 4.0, area.center().y),
                    egui::Align2::LEFT_CENTER,
                    &event.name,
                    egui::FontId::proportional(theme::type_scale::CAPTION),
                    palette.text,
                );
                if let Some(pos) = pointer
                    && (pos.x - x).abs() <= 5.0
                    && area.contains(pos)
                {
                    hit = Some(Hit::Event(index));
                }
            }
        }
    }
    playhead(
        &lane_painter,
        map,
        area,
        doc.keys.playhead,
        palette.accent,
        false,
    );

    // What the pointer would do.
    if let Some(pos) = response.hover_pos()
        && area.contains(pos)
    {
        if doc.tool == Tool::Cut && matches!(hit, Some(Hit::Section { .. })) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            lane_painter.line_segment(
                [
                    egui::pos2(pos.x, area.top()),
                    egui::pos2(pos.x, area.bottom()),
                ],
                egui::Stroke::new(1.0_f32, palette.text_strong),
            );
        } else if let Some(Hit::Section {
            grab: Grab::Start | Grab::End,
            ..
        }) = &hit
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }

    let add = ui.input(|input| input.modifiers.shift || input.modifiers.command);
    // A click on the name folds an object open or shut.
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
        && head.contains(pos)
    {
        if let Some(target) = &lane.fold
            && !doc.folds.remove(target)
        {
            doc.folds.insert(target.clone());
        }
        return None;
    }
    if response.secondary_clicked() {
        let camera = matches!(lane.kind, LaneKind::Sections(Row::Camera, _));
        doc.menu = hit.clone().or_else(|| {
            let pos = response.interact_pointer_pos()?;
            area.contains(pos).then(|| Hit::Empty {
                camera,
                time: snapped(doc, map.time(pos.x), &[], 0.0, true),
            })
        });
    }
    if response.drag_started()
        && let Some(pos) = pressed_at.or_else(|| response.interact_pointer_pos())
        && area.contains(pos)
    {
        let at = map.time(pos.x);
        doc.drag = match &hit {
            _ if doc.tool == Tool::Cut => None,
            Some(Hit::Section { section, grab, .. }) => {
                doc.selected = Some(*section);
                doc.keys.selected.clear();
                Some(Drag::Section {
                    section: *section,
                    grab: *grab,
                    from: at,
                })
            }
            Some(Hit::Keys { time, keys }) => {
                if !keys.iter().all(|k| doc.keys.selected.contains(k)) {
                    if !add {
                        doc.keys.selected.clear();
                    }
                    doc.keys.selected.extend(keys.iter().cloned());
                }
                doc.selected = None;
                Some(Drag::Keys {
                    start: selected_keys(&doc.keys),
                    from: at,
                    anchor: *time,
                })
            }
            Some(Hit::Event(index)) => Some(Drag::Event(*index)),
            Some(Hit::Empty { .. }) | None => Some(Drag::Scrub),
        };
    }
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(drag) = doc.drag.clone()
    {
        let at = map.time(pos.x);
        match drag {
            Drag::Section {
                section,
                grab,
                from,
            } => {
                let points = snap_points(doc, Some(section));
                let duration = doc.duration();
                let (start, end, _) = doc.sections(section.row).get(section.index).cloned()?;
                match grab {
                    Grab::Body { start: s0, end: e0 } => {
                        let shift = (at - from).clamp(-s0, duration - e0);
                        let (mut s, mut e) = (s0 + shift, e0 + shift);
                        // Whichever end is nearer an edit point snaps.
                        let by_start = snapped(doc, s, &points, reach, free) - s;
                        let by_end = snapped(doc, e, &points, reach, free) - e;
                        let by = if by_start.abs() <= by_end.abs() {
                            by_start
                        } else {
                            by_end
                        };
                        let by = by.clamp(-s, duration - e);
                        s = clean(s + by);
                        e = clean(e + by);
                        doc.set_span(section, s, e);
                    }
                    Grab::Start => {
                        let s = snapped(doc, at, &points, reach, free).min(end);
                        doc.set_span(section, s, end);
                    }
                    Grab::End => {
                        let e = snapped(doc, at, &points, reach, free).max(start);
                        doc.set_span(section, start, e);
                    }
                }
            }
            Drag::Keys {
                start,
                from,
                anchor,
            } => {
                let moving: BTreeSet<&KeyRef> = start.iter().map(|(k, _)| k).collect();
                let points: Vec<f64> = snap_points(doc, None)
                    .into_iter()
                    .filter(|p| {
                        // Not the moving keys' own times.
                        !start.iter().any(|(_, t)| (t - p).abs() < 1e-9)
                    })
                    .collect();
                let moved = snapped(doc, anchor + at - from, &points, reach, free) - anchor;
                let end = doc.duration();
                for track in &mut doc.keys.file.tracks {
                    for key in &mut track.keys {
                        let id = (track.id.clone(), key.id.clone());
                        if moving.contains(&id)
                            && let Some((_, t)) = start.iter().find(|(k, _)| *k == id)
                        {
                            key.time = clean((t + moved).clamp(0.0, end));
                        }
                    }
                }
            }
            Drag::Event(index) => {
                let points = snap_points(doc, None);
                let time = snapped(doc, at, &points, reach, free);
                if let Some(event) = doc.keys.file.events.get_mut(index) {
                    event.time = time;
                }
            }
            Drag::Scrub => {
                let points = snap_points(doc, None)
                    .into_iter()
                    .filter(|p| (p - doc.keys.playhead).abs() > 1e-9)
                    .collect::<Vec<_>>();
                doc.keys.playhead = snapped(doc, at, &points, reach, free);
                doc.keys.playing = false;
            }
        }
    }
    if response.drag_stopped() {
        if let Some(Drag::Keys { .. }) = doc.drag {
            doc.keys.tidy();
        }
        if let Some(Drag::Event(_)) = doc.drag {
            doc.keys
                .file
                .events
                .sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        doc.drag = None;
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let at = map.time(pos.x);
        match &hit {
            Some(Hit::Section { section, .. }) if doc.tool == Tool::Cut => {
                let points = snap_points(doc, Some(*section));
                let at = snapped(doc, at, &points, reach, free);
                doc.split(*section, at);
            }
            Some(Hit::Section { section, .. }) => {
                doc.selected = Some(*section);
                doc.keys.selected.clear();
            }
            Some(Hit::Keys { time, keys }) => {
                if !add {
                    doc.keys.selected.clear();
                }
                doc.keys.selected.extend(keys.iter().cloned());
                doc.selected = None;
                doc.keys.playhead = *time;
                doc.keys.playing = false;
            }
            Some(Hit::Event(index)) => {
                if let Some(event) = doc.keys.file.events.get(*index) {
                    doc.keys.playhead = event.time;
                    doc.keys.playing = false;
                }
            }
            Some(Hit::Empty { .. }) | None => {
                doc.selected = None;
                doc.keys.selected.clear();
            }
        }
    }
    // An Explorer row dragged over the lane: where it would land.
    let mut drop = None;
    if response
        .dnd_hover_payload::<crate::explorer::DraggedRow>()
        .is_some()
        && let Some(pos) = ui.ctx().pointer_hover_pos()
        && area.contains(pos)
    {
        let points = snap_points(doc, None);
        let at = snapped(doc, map.time(pos.x), &points, reach, free);
        let x = map.x(at);
        lane_painter.rect_stroke(
            area.shrink(1.0),
            2.0,
            egui::Stroke::new(1.5_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
        lane_painter.line_segment(
            [egui::pos2(x, area.top()), egui::pos2(x, area.bottom())],
            egui::Stroke::new(2.0_f32, palette.accent),
        );
        if let Some(row) = response.dnd_release_payload::<crate::explorer::DraggedRow>() {
            drop = Some((row.0, at));
        }
    }
    let hint = lane.hint;
    let menu = doc.menu.clone();
    response.context_menu(|ui| clip_menu(ui, doc, scene, menu.as_ref(), actions));
    if let Some(pos) = ui.ctx().pointer_hover_pos()
        && head.contains(pos)
    {
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            egui::Id::new(("sequencer lane hint", &lane.label)),
            egui::PopupAnchor::Pointer,
        )
        .show(|ui| ui.label(hint));
    }
    drop
}

/// The right-click menu of a clip, keys or an event.
fn clip_menu(
    ui: &mut egui::Ui,
    doc: &mut SequenceDoc,
    scene: &SequencerScene,
    on: Option<&Hit>,
    actions: &mut Vec<SequencerAction>,
) {
    match on {
        Some(Hit::Empty { camera: true, time }) => {
            ui.weak(format!("A shot at {}:", transport::clock(*time)));
            if scene.cameras.is_empty() {
                ui.weak(tr("No Cameras in the Workspace yet"));
            }
            for camera in scene.cameras {
                if ui
                    .button(theme::with_icon(
                        if camera.spline {
                            icons::PATH
                        } else {
                            icons::VIDEO_CAMERA
                        },
                        &camera.name,
                    ))
                    .on_hover_text(&camera.path)
                    .clicked()
                {
                    doc.keys.playhead = *time;
                    doc.add(Row::Camera, camera.path.clone(), "");
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .button(theme::with_icon(icons::PLUS, tr("New camera from view")))
                .on_hover_text(tr(
                    "Put a new Camera where the Scene view's camera is, for this shot",
                ))
                .clicked()
            {
                doc.keys.playhead = *time;
                doc.selected = None;
                actions.push(SequencerAction::NewCamera);
                ui.close();
            }
        }
        Some(Hit::Empty { camera: false, .. }) => {
            ui.weak(tr("Right-click a clip, a key or an event, or use Add"));
        }
        Some(Hit::Section { section, .. }) => {
            let at = doc.keys.playhead;
            let inside = doc
                .sections(section.row)
                .get(section.index)
                .is_some_and(|(s, e, _)| *s < at && at < *e);
            let can = SequenceDoc::can_split(section.row);
            if ui
                .add_enabled(
                    can && inside,
                    egui::Button::new(tr("Cut at the playhead (C)")),
                )
                .on_disabled_hover_text(if can {
                    "Move the playhead inside the clip first"
                } else {
                    "This kind of clip can't be cut"
                })
                .clicked()
            {
                doc.split(*section, at);
                ui.close();
            }
            if ui.button(tr("Delete (Delete)")).clicked() {
                doc.delete(*section);
                ui.close();
            }
        }
        Some(Hit::Keys { keys, .. }) => {
            if ui.button(tr("Delete these keys")).clicked() {
                doc.keys.selected = keys.iter().cloned().collect();
                doc.keys.delete_selected();
                ui.close();
            }
        }
        Some(Hit::Event(index)) => {
            if ui.button(tr("Remove event")).clicked() {
                if *index < doc.keys.file.events.len() {
                    doc.keys.file.events.remove(*index);
                }
                ui.close();
            }
        }
        None => {
            ui.weak(tr("Right-click a clip, a key or an event"));
        }
    }
}

/// The selected keys, and their times.
fn selected_keys(doc: &PropertyDoc) -> Vec<(KeyRef, f64)> {
    doc.file
        .tracks
        .iter()
        .flat_map(|t| t.keys.iter().map(move |k| (t, k)))
        .filter(|(t, k)| doc.selected.contains(&(t.id.clone(), k.id.clone())))
        .map(|(t, k)| ((t.id.clone(), k.id.clone()), k.time))
        .collect()
}
