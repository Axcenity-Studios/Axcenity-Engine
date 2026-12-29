//! Changing one road junction after it's made: click it in the Scene
//! view and pick its crosswalks, stop lines and signs or signals, with its
//! corner size and the road that has the way under More options.
//!
//! A junction is made by its roads (`procedural::crossings`); what one
//! does differently is kept in an Intersection inside one of its roads
//! (`procedural::intersections`). A click on a junction without one only
//! picks it ([`EditorApp::picked_junction`]); the first change makes the
//! Intersection, in the same undo step, and selects it. Reset deletes it,
//! putting the junction back as its roads make it. Copy and Paste carry
//! its settings to another junction. Moving a road keeps its
//! Intersections at their junctions (`intersections::follow_junctions`).

use crate::theme::icons;
use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::intersections::{self, Junction};
use axcenity_render::glam::DVec2;
use eframe::egui;

use super::EditorApp;
use crate::widgets::Tip;

/// The settings an Intersection carries, as Copy takes them.
const SETTINGS: [&str; 6] = [
    "Crosswalks",
    "StopLines",
    "TurnArrows",
    "Control",
    "CornerRadius",
    "MainRoad",
];

/// What the intersection card asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum IntersectionAction {
    Set(&'static str, Value),
    Reset,
    Copy,
    Paste,
}

/// The junction the card is about: its roads and, if it has one, its
/// Intersection's settings.
pub(crate) struct IntersectionCard {
    pub junction: Junction,
    /// Each road there with its name, for the main road choice.
    pub roads: Vec<(InstanceId, String)>,
    /// The Intersection's values (Automatic for each it doesn't have).
    pub values: Vec<(&'static str, Value)>,
    pub can_paste: bool,
}

impl IntersectionCard {
    fn value(&self, name: &str) -> Option<&Value> {
        self.values
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value)
    }

    fn item(&self, name: &str) -> String {
        match self.value(name) {
            Some(Value::EnumItem(item)) => item.item.clone(),
            _ => "Automatic".to_owned(),
        }
    }
}

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// The intersection card: the few plain choices, then More options, then
/// Reset, Copy and Paste; with `choices` off (under the Intersection's own
/// rows in Properties) only the buttons.
pub(crate) fn intersection_card(
    ui: &mut egui::Ui,
    card: &IntersectionCard,
    choices: bool,
) -> Option<IntersectionAction> {
    let mut action = None;
    if !choices {
        ui.add_space(4.0);
        return actions(ui, card);
    }
    crate::widgets::section_label(ui, tr("Intersection"));
    let names: Vec<&str> = card.roads.iter().map(|(_, name)| name.as_str()).collect();
    ui.label(
        egui::RichText::new(tr_args(
            "Where {roads} meet. Automatic is as the roads make it.",
            &[("roads", &names.join(", "))],
        ))
        .small(),
    );
    ui.add_space(4.0);
    let choice = [
        ("Automatic", tr("Automatic")),
        ("On", tr("On")),
        ("Off", tr("Off")),
    ];
    let control = [
        ("Automatic", tr("Automatic")),
        ("None", tr("None")),
        ("Yield", tr("Yield")),
        ("Stop", tr("Stop")),
        ("AllWayStop", tr("All-way stop")),
        ("Signals", tr("Signals")),
    ];
    let row = |ui: &mut egui::Ui,
               label: &str,
               tip: &str,
               name: &'static str,
               enum_name: &str,
               items: &[(&'static str, &str)]|
     -> Option<IntersectionAction> {
        ui.label(egui::RichText::new(label).strong()).tip(tip);
        let now = card.item(name);
        let mut picked = items
            .iter()
            .map(|(item, _)| *item)
            .find(|item| *item == now)
            .unwrap_or("Automatic");
        let before = picked;
        let choices: Vec<(&'static str, &str, &str)> = items
            .iter()
            .map(|(item, shown)| (*item, *shown, tip))
            .collect();
        super::road_panel::balanced_choices(ui, &mut picked, &choices);
        ui.add_space(6.0);
        (picked != before).then(|| IntersectionAction::Set(name, enum_value(enum_name, picked)))
    };
    action = action.or(row(
        ui,
        tr("Crosswalks"),
        tr("Zebra crossings on every way in."),
        "Crosswalks",
        "IntersectionChoice",
        &choice,
    ));
    action = action.or(row(
        ui,
        tr("Stop lines"),
        tr("Stop lines where traffic stops. On paints them on roads without a centre line too."),
        "StopLines",
        "IntersectionChoice",
        &choice,
    ));
    action = action.or(row(
        ui,
        tr("Signs or signals"),
        tr(
            "What stands where traffic comes in: none, YIELD or STOP signs for the smaller \
            roads, STOP on every way in, or traffic signals.",
        ),
        "Control",
        "IntersectionControl",
        &control,
    ));
    egui::CollapsingHeader::new(tr("More options"))
        .id_salt("intersection_more")
        .default_open(false)
        .show(ui, |ui| {
            if let Some(turn) = row(
                ui,
                tr("Turn arrows"),
                tr(
                    "Arrows in each lane coming in, saying where it can go. Automatic paints \
                    them where two or more lanes come in.",
                ),
                "TurnArrows",
                "IntersectionChoice",
                &choice,
            ) {
                action = Some(turn);
            }
            egui::Grid::new("intersection_more_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr("Corner radius")).tip(tr(
                        "How round its corners are, in units. 0 is automatic: the roads' own.",
                    ));
                    let mut radius = card
                        .value("CornerRadius")
                        .and_then(Value::as_number)
                        .unwrap_or(0.0);
                    let response = axcenity_editor_kit::numeric::scrub(
                        ui,
                        "intersection_corner_radius",
                        &mut radius,
                        0.0..=60.0,
                        "",
                        Some(0.0),
                    );
                    if response.changed() {
                        action = Some(IntersectionAction::Set(
                            "CornerRadius",
                            Value::Number(radius.max(0.0)),
                        ));
                    }
                    ui.end_row();
                    ui.label(tr("Main road")).tip(tr(
                        "The road that has the way: the others stop or give way to it.",
                    ));
                    let main = match card.value("MainRoad") {
                        Some(Value::Instance(main)) => *main,
                        _ => None,
                    };
                    let shown = main
                        .and_then(|id| card.roads.iter().find(|(r, _)| *r == id))
                        .map_or_else(|| tr("Automatic").to_owned(), |(_, name)| name.clone());
                    egui::ComboBox::from_id_salt("intersection_main_road")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(main.is_none(), tr("Automatic"))
                                .clicked()
                                && main.is_some()
                            {
                                action = Some(IntersectionAction::Set(
                                    "MainRoad",
                                    Value::Instance(None),
                                ));
                            }
                            for (id, name) in &card.roads {
                                if ui.selectable_label(main == Some(*id), name).clicked()
                                    && main != Some(*id)
                                {
                                    action = Some(IntersectionAction::Set(
                                        "MainRoad",
                                        Value::Instance(Some(*id)),
                                    ));
                                }
                            }
                        });
                    ui.end_row();
                });
        });
    ui.add_space(4.0);
    actions(ui, card).or(action)
}

/// Reset, Copy and Paste.
fn actions(ui: &mut egui::Ui, card: &IntersectionCard) -> Option<IntersectionAction> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        let changed = card.junction.intersection.is_some();
        if ui
            .add_enabled(
                changed,
                egui::Button::new(format!(
                    "{} {}",
                    icons::ARROW_COUNTER_CLOCKWISE,
                    tr("Reset")
                )),
            )
            .tip(tr("Put this intersection back as its roads make it."))
            .clicked()
        {
            action = Some(IntersectionAction::Reset);
        }
        if ui
            .button(format!("{} {}", icons::COPY, tr("Copy")))
            .tip(tr("Copy these settings, to paste on another intersection."))
            .clicked()
        {
            action = Some(IntersectionAction::Copy);
        }
        if ui
            .add_enabled(
                card.can_paste,
                egui::Button::new(format!("{} {}", icons::CLIPBOARD_TEXT, tr("Paste"))),
            )
            .tip(tr("Give this intersection the settings you copied."))
            .clicked()
        {
            action = Some(IntersectionAction::Paste);
        }
    });
    action
}

impl EditorApp {
    /// A click in the Scene view on a road at one of its junctions picks
    /// that junction (selecting its Intersection, if it has one), not the
    /// road. True if it did.
    pub(super) fn junction_clicked(&mut self, clicked: &crate::viewport::Clicked) -> bool {
        self.picked_junction = None;
        if self.playing() || clicked.modifiers.shift || clicked.modifiers.command {
            return false;
        }
        let (Some(part), Some(at)) = (clicked.part, clicked.at) else {
            return false;
        };
        if self
            .world
            .get(part)
            .is_none_or(|i| i.class() != ClassName::TerrainPath)
        {
            return false;
        }
        let at = DVec2::new(f64::from(at.x), f64::from(at.z));
        let Some(junction) = intersections::junction_at(&self.world, at) else {
            return false;
        };
        match junction.intersection {
            Some(id) => self.select_from_viewport(Some(id)),
            None => {
                self.select_from_viewport(None);
                self.picked_junction = Some(junction);
            }
        }
        true
    }

    /// The junction the intersection card is about: the picked one, or the
    /// selected Intersection's (worked out again only when the world
    /// changes).
    pub(super) fn shown_junction(&mut self) -> Option<Junction> {
        let selected = self.selected.filter(|&id| {
            self.selection.len() <= 1 && intersections::Intersection::of(&self.world, id).is_some()
        });
        if selected.is_none() && !self.selection.is_empty() {
            return None;
        }
        let revision = self.world.revision_version();
        let picked = self.picked_junction.as_ref().map(|j| j.middle);
        if let Some((seen, key, shown)) = &self.junction_cache
            && *seen == revision
            && *key == selected
            && (selected.is_some() || shown.as_ref().map(|j| j.middle) == picked)
        {
            return shown.clone();
        }
        let shown = match selected {
            Some(id) => {
                let held = intersections::Intersection::of(&self.world, id)?;
                intersections::junctions(&self.world)
                    .into_iter()
                    .find(|junction| junction.intersection == Some(id))
                    .or(Some(Junction {
                        // Not at a junction any more: still shown, to reset.
                        middle: held.at,
                        height: 0.0,
                        roads: vec![held.road],
                        biggest: held.road,
                        priority: held.road,
                        outline: Vec::new(),
                        intersection: Some(id),
                        problems: Vec::new(),
                        corners: Vec::new(),
                    }))
            }
            // The roads may have changed since it was picked.
            None => self
                .picked_junction
                .as_ref()
                .and_then(|picked| intersections::junction_at(&self.world, picked.middle)),
        };
        if selected.is_none() {
            self.picked_junction = shown.clone();
        }
        self.junction_cache = Some((revision, selected, shown.clone()));
        shown
    }

    /// A handle on each rounded corner of the junction shown, at the
    /// middle of its arc, sliding in and out along the corner (towards its
    /// centre), to size the corners by dragging (`drag_junction_corner`).
    pub(super) fn junction_corner_handles(&mut self) -> Vec<axcenity_plugins::Handle> {
        let Some(junction) = self.shown_junction() else {
            return Vec::new();
        };
        let y = junction.height + 0.2;
        let accent = crate::theme::overlay::SELECTED;
        let color = axcenity_core::Color3::new(
            f32::from(accent.r()) / 255.0,
            f32::from(accent.g()) / 255.0,
            f32::from(accent.b()) / 255.0,
        );
        junction
            .corners
            .iter()
            .enumerate()
            .filter(|(_, corner)| corner.radius_for(1.0).is_some())
            .map(|(k, corner)| {
                let toward = (corner.center - corner.point).normalize_or_zero();
                axcenity_plugins::Handle {
                    id: k as u64,
                    position: Vector3::new(
                        corner.arc_middle.x as f32,
                        y,
                        corner.arc_middle.y as f32,
                    ),
                    color,
                    size: 6.0,
                    axis: Some(Vector3::new(toward.x as f32, 0.0, toward.y as f32)),
                }
            })
            .collect()
    }

    /// A corner handle was dragged: every corner of the junction takes the
    /// radius that puts that corner's arc where the handle is, live while
    /// dragging and as one undo step when let go.
    pub(super) fn drag_junction_corner(&mut self, moved: crate::viewport::HandleMove) {
        if self.corner_drag.is_none() {
            let Some(junction) = self.shown_junction() else {
                return;
            };
            let Some(corner) = junction.corners.get(moved.id as usize).cloned() else {
                return;
            };
            self.corner_drag = Some(CornerDrag {
                before: self.world.clone(),
                junction,
                corner,
                intersection: None,
            });
        }
        let Some(drag) = self.corner_drag.as_ref() else {
            return;
        };
        let at = DVec2::new(f64::from(moved.position.x), f64::from(moved.position.z));
        let toward = (drag.corner.center - drag.corner.point).normalize_or_zero();
        let reach = (at - drag.corner.point).dot(toward);
        let radius = drag
            .corner
            .radius_for(reach)
            .map(|r| ((r * 2.0).round() / 2.0).clamp(MIN_CORNER, MAX_CORNER));
        if let Some(radius) = radius {
            let junction = drag.junction.clone();
            let id = self.intersection_for(&junction);
            if let Some(id) = id {
                let _ = self
                    .world
                    .set_property(id, "CornerRadius", Value::Number(radius));
            }
            if let Some(drag) = self.corner_drag.as_mut() {
                drag.intersection = drag.intersection.or(id);
            }
        }
        if moved.ended
            && let Some(drag) = self.corner_drag.take()
            && let Some(id) = drag.intersection
        {
            self.history.record_world(
                &mut self.world,
                tr("Size Intersection corners").to_owned(),
                drag.before,
            );
            self.history.seal();
            self.picked_junction = None;
            self.select_from_viewport(Some(id));
        }
    }

    /// The Intersection at `junction`, made (inside its biggest road, at
    /// its middle, outside history) if it has none yet.
    fn intersection_for(&mut self, junction: &Junction) -> Option<InstanceId> {
        if let Some(id) = junction
            .intersection
            .filter(|&id| self.world.get(id).is_some())
            .or_else(|| self.intersection_at(junction))
        {
            return Some(id);
        }
        let id = self.world.create(ClassName::Intersection).ok()?;
        let at = Vector3::new(
            junction.middle.x as f32,
            junction.height,
            junction.middle.y as f32,
        );
        let _ = self.world.set_property(id, "Position", Value::Vector3(at));
        if self.world.set_parent(id, Some(junction.biggest)).is_err() {
            let _ = self.world.destroy(id);
            return None;
        }
        Some(id)
    }

    /// The Intersection a child of `junction`'s biggest road made for it,
    /// if one stands at its middle.
    fn intersection_at(&self, junction: &Junction) -> Option<InstanceId> {
        let road = self.world.get(junction.biggest)?;
        road.children().iter().copied().find(|&id| {
            intersections::Intersection::of(&self.world, id)
                .is_some_and(|held| held.at.distance(junction.middle) < 0.5)
        })
    }

    /// The outline the Scene view draws round the junction shown, a
    /// little over its surface.
    pub(super) fn junction_outline(&mut self) -> Vec<axcenity_render::glam::Vec3> {
        self.shown_junction().map_or_else(Vec::new, |junction| {
            let y = junction.height + 0.15;
            junction
                .outline
                .iter()
                .map(|p| axcenity_render::glam::Vec3::new(p.x as f32, y, p.y as f32))
                .collect()
        })
    }

    /// What the intersection card shows for `junction`.
    pub(super) fn intersection_card_for(&self, junction: &Junction) -> IntersectionCard {
        let mut roads: Vec<(InstanceId, String)> = Vec::new();
        for &id in &junction.roads {
            let name = road_name(&self.world, id);
            let same = roads.iter().filter(|(_, n)| n.starts_with(&name)).count();
            let name = if same == 0 {
                name
            } else {
                format!("{name} ({})", same + 1)
            };
            roads.push((id, name));
        }
        let values = SETTINGS
            .iter()
            .filter_map(|&name| {
                let id = junction.intersection?;
                Some((name, self.world.get(id)?.property(name)?.clone()))
            })
            .collect();
        IntersectionCard {
            junction: junction.clone(),
            roads,
            values,
            can_paste: self.copied_intersection.is_some(),
        }
    }

    /// The intersection card for `junction`, drawn in `ui` (with its
    /// `choices`, or only its buttons); what it asked for is done.
    pub(super) fn intersection_section(
        &mut self,
        ui: &mut egui::Ui,
        junction: &Junction,
        choices: bool,
    ) {
        let card = self.intersection_card_for(junction);
        if let Some(action) = intersection_card(ui, &card, choices) {
            self.intersection_action(junction, action);
            ui.ctx().request_repaint();
        }
    }

    /// Does what the intersection card asked for at `junction`, as one
    /// undo step.
    pub(super) fn intersection_action(&mut self, junction: &Junction, action: IntersectionAction) {
        match action {
            IntersectionAction::Copy => {
                let values = SETTINGS
                    .iter()
                    .filter_map(|&name| {
                        let id = junction.intersection?;
                        Some((name, self.world.get(id)?.property(name)?.clone()))
                    })
                    .collect();
                self.copied_intersection = Some(values);
                self.output.info(tr("Copied the intersection's settings."));
            }
            IntersectionAction::Reset => {
                let Some(id) = junction.intersection else {
                    return;
                };
                let before = self.world.clone();
                if self.world.destroy(id).is_ok() {
                    self.history.record_world(
                        &mut self.world,
                        tr("Reset Intersection").to_owned(),
                        before,
                    );
                    self.history.seal();
                    self.select_from_viewport(None);
                    self.picked_junction = Some(Junction {
                        intersection: None,
                        ..junction.clone()
                    });
                }
            }
            IntersectionAction::Set(name, value) => {
                self.set_intersection(junction, &[(name, value)], tr("Change Intersection"));
            }
            IntersectionAction::Paste => {
                let Some(values) = self.copied_intersection.clone() else {
                    return;
                };
                // A main road from another junction means nothing here.
                let values: Vec<(&'static str, Value)> = values
                    .into_iter()
                    .map(|(name, value)| match (name, &value) {
                        ("MainRoad", Value::Instance(Some(main)))
                            if !junction.roads.contains(main) =>
                        {
                            (name, Value::Instance(None))
                        }
                        _ => (name, value),
                    })
                    .collect();
                self.set_intersection(junction, &values, tr("Paste Intersection"));
            }
        }
    }

    /// Sets `values` on `junction`'s Intersection, making it first (inside
    /// its biggest road, at its middle), as one undo step named `label`,
    /// and selects it.
    fn set_intersection(
        &mut self,
        junction: &Junction,
        values: &[(&'static str, Value)],
        label: &str,
    ) {
        let before = self.world.clone();
        let id = match junction
            .intersection
            .filter(|&id| self.world.get(id).is_some())
        {
            Some(id) => id,
            None => {
                let Ok(id) = self.world.create(ClassName::Intersection) else {
                    return;
                };
                let at = Vector3::new(
                    junction.middle.x as f32,
                    junction.height,
                    junction.middle.y as f32,
                );
                let _ = self.world.set_property(id, "Position", Value::Vector3(at));
                if self.world.set_parent(id, Some(junction.biggest)).is_err() {
                    let _ = self.world.destroy(id);
                    return;
                }
                id
            }
        };
        for (name, value) in values {
            if let Err(err) = self.world.set_property(id, name, value.clone()) {
                self.output.error(format!("Could not do that: {err}"));
            }
        }
        self.history
            .record_world(&mut self.world, label.to_owned(), before);
        self.history.seal();
        self.picked_junction = None;
        self.select_from_viewport(Some(id));
    }
}

/// The name a road goes by on the card: its StreetName, else its
/// Spline's name.
fn road_name(world: &axcenity_core::World, id: InstanceId) -> String {
    if let Some(Value::String(named)) = world.get(id).and_then(|road| road.property("StreetName"))
        && !named.trim().is_empty()
    {
        return named.trim().to_owned();
    }
    world
        .get(id)
        .and_then(|road| road.parent())
        .and_then(|spline| world.get(spline))
        .map_or_else(|| tr("Road").to_owned(), |spline| spline.name().to_owned())
}

/// The plugin number the junction's corner handles go by among the Scene
/// view's handles (no plugin has it).
pub(crate) const CORNER_HANDLES: usize = usize::MAX;

/// The smallest and biggest corner a drag gives, in units.
const MIN_CORNER: f64 = 1.0;
const MAX_CORNER: f64 = 60.0;

/// A corner handle being dragged: the world before, for its one undo step,
/// and the junction and corner as they were when the drag began.
pub(super) struct CornerDrag {
    before: axcenity_core::World,
    junction: Junction,
    corner: intersections::JunctionCorner,
    /// The Intersection it sizes, once the first move found or made it.
    intersection: Option<InstanceId>,
}
