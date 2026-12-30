//! What a selection box picks up (Paul 2026-12-25): the kinds a scene is
//! built from, each switched on or off, and whether a thing counts when the
//! box only touches it or only when it's wholly inside. Clicks can follow
//! the same kinds. Kept between runs (`BoxFilter::to_text`).

use axcenity_core::{ClassName, Instance, InstanceId, Value, World};
use axcenity_locale::tr;
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::theme::icons;

/// A kind of thing in a scene, as someone building one thinks of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoxKind {
    /// Blocks, spheres, wedges and the shapes sketches make.
    Parts,
    /// Imported and made models (MeshParts, unions) and what's in a Model.
    Models,
    /// Floor plans' walls, rooms, roofs and the rest, and building
    /// generators.
    Buildings,
    /// Roads, splines and what stands along a street: signs, signals,
    /// poles.
    Roads,
    /// Trees and what spline scatters lay.
    Plants,
    Characters,
    /// Lights and the probes that catch light.
    Lights,
    /// Joints, gears, movers, welds and Attachments.
    Joints,
    /// Cameras, sounds, effects, pins, checkpoints and volumes.
    Other,
}

impl BoxKind {
    pub const ALL: [BoxKind; 9] = [
        BoxKind::Parts,
        BoxKind::Models,
        BoxKind::Buildings,
        BoxKind::Roads,
        BoxKind::Plants,
        BoxKind::Characters,
        BoxKind::Lights,
        BoxKind::Joints,
        BoxKind::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BoxKind::Parts => tr("Parts"),
            BoxKind::Models => tr("Models"),
            BoxKind::Buildings => tr("Buildings"),
            BoxKind::Roads => tr("Roads and streets"),
            BoxKind::Plants => tr("Plants"),
            BoxKind::Characters => tr("Characters"),
            BoxKind::Lights => tr("Lights"),
            BoxKind::Joints => tr("Joints"),
            BoxKind::Other => tr("Everything else"),
        }
    }

    /// What it covers, for its row's hover.
    pub fn hint(self) -> &'static str {
        match self {
            BoxKind::Parts => tr("Blocks, spheres, wedges and the shapes sketches make."),
            BoxKind::Models => tr("Imported and made models, unions, and parts inside a Model."),
            BoxKind::Buildings => {
                tr("Floor plans' walls, rooms, roofs, stairs and the rest, and buildings.")
            }
            BoxKind::Roads => tr("Roads, splines, and signs, signals and poles along a street."),
            BoxKind::Plants => tr("Trees, and what a spline scatter lays."),
            BoxKind::Characters => tr("Characters, picked whole."),
            BoxKind::Lights => tr("Point, spot and area lights, and light probes."),
            BoxKind::Joints => {
                tr("Hinges, sliders, springs, gears, welds, movers and Attachments.")
            }
            BoxKind::Other => {
                tr("Cameras, sounds, particle effects, pins, checkpoints, decals and volumes.")
            }
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            BoxKind::Parts => icons::CUBE,
            BoxKind::Models => icons::PACKAGE,
            BoxKind::Buildings => icons::HOUSE,
            BoxKind::Roads => icons::ROAD_HORIZON,
            BoxKind::Plants => icons::TREE,
            BoxKind::Characters => icons::PERSON,
            BoxKind::Lights => icons::LIGHTBULB,
            BoxKind::Joints => icons::LINK,
            BoxKind::Other => icons::DOTS_THREE,
        }
    }
}

/// What a selection box picks up.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxFilter {
    /// The kinds switched off; none by default, so a box picks everything.
    pub off: Vec<BoxKind>,
    /// Only what's wholly inside the box counts, not what it touches.
    pub whole: bool,
    /// Clicks in the Scene View skip the kinds switched off too, picking
    /// what's behind them.
    pub clicks: bool,
}

impl BoxFilter {
    pub fn allows(&self, kind: BoxKind) -> bool {
        !self.off.contains(&kind)
    }

    pub fn set(&mut self, kind: BoxKind, on: bool) {
        self.off.retain(|other| *other != kind);
        if !on {
            self.off.push(kind);
        }
    }

    /// Every kind on.
    pub fn all(&mut self) {
        self.off.clear();
    }

    /// Every kind off: the box picks nothing until one is switched on.
    pub fn none(&mut self) {
        self.off = BoxKind::ALL.to_vec();
    }

    /// True when the box leaves something out: a kind off, or only what's
    /// wholly inside. The Scene View bar marks its button then.
    pub fn narrows(&self) -> bool {
        !self.off.is_empty() || self.whole
    }

    /// True when a click should skip `id`'s kind.
    pub fn skips_click(&self, world: &World, id: InstanceId) -> bool {
        self.clicks && !self.allows(kind_of(world, id))
    }

    /// What's left out, in a sentence or two, for the button's hover.
    pub fn summary(&self) -> String {
        let mut said = Vec::new();
        if !self.off.is_empty() {
            let kept: Vec<&str> = BoxKind::ALL
                .into_iter()
                .filter(|kind| self.allows(*kind))
                .map(BoxKind::label)
                .collect();
            said.push(if kept.is_empty() {
                tr("Nothing: every kind is off.").to_owned()
            } else {
                axcenity_locale::tr_args("Only {kinds}.", &[("kinds", &kept.join(", "))])
            });
        }
        if self.whole {
            said.push(tr("Only what's wholly inside the box counts.").to_owned());
        }
        said.join(" ")
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// A filter saved by [`to_text`](Self::to_text). Damaged text gives the
    /// default, which picks everything.
    pub fn from_text(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }
}

/// The kind of `id`, which is what a click or a box selects (a road, not
/// its piece; a character, not its arm).
pub fn kind_of(world: &World, id: InstanceId) -> BoxKind {
    let Some(instance) = world.get(id) else {
        return BoxKind::Other;
    };
    let class = instance.class();
    if is_character(world, instance) {
        return BoxKind::Characters;
    }
    match class {
        ClassName::FloorPlan
        | ClassName::BuildingGenerator
        | ClassName::PlanWall
        | ClassName::PlanOpening
        | ClassName::PlanRoom
        | ClassName::PlanStair
        | ClassName::PlanRoof
        | ClassName::PlanRailing
        | ClassName::PlanRamp
        | ClassName::PlanColumn
        | ClassName::PlanBeam
        | ClassName::PlanSkylight
        | ClassName::PlanFixture
        | ClassName::PlanCeilingLight
        | ClassName::PlanBay
        | ClassName::PlanBalcony
        | ClassName::PlanPorch => BoxKind::Buildings,
        ClassName::TerrainPath
        | ClassName::Spline
        | ClassName::SplineMesh
        | ClassName::StreetFixture
        | ClassName::RoadSign
        | ClassName::TrafficSignal
        | ClassName::PedestrianSignal
        | ClassName::SignalCabinet
        | ClassName::WorkZoneDevice => BoxKind::Roads,
        ClassName::SplineScatter | ClassName::Hedge => BoxKind::Plants,
        ClassName::PointLight
        | ClassName::SpotLight
        | ClassName::RectLight
        | ClassName::ReflectionProbe
        | ClassName::LightProbeVolume => BoxKind::Lights,
        ClassName::GearConstraint | ClassName::WeldConstraint | ClassName::Attachment => {
            BoxKind::Joints
        }
        class if class.is_joint() || class.is_mover() => BoxKind::Joints,
        ClassName::Extrude | ClassName::Sweep | ClassName::Revolve | ClassName::Loft => {
            BoxKind::Parts
        }
        ClassName::MeshPart if is_tree(instance) => BoxKind::Plants,
        class if class.has_model() || class == ClassName::UnionOperation => BoxKind::Models,
        class if class.is_base_part() => {
            if in_model(world, instance) {
                BoxKind::Models
            } else {
                BoxKind::Parts
            }
        }
        ClassName::Model => BoxKind::Models,
        _ => BoxKind::Other,
    }
}

/// A Model with a Humanoid in it.
fn is_character(world: &World, instance: &Instance) -> bool {
    instance.class() == ClassName::Model
        && instance.children().iter().any(|&child| {
            world
                .get(child)
                .is_some_and(|child| child.class() == ClassName::Humanoid)
        })
}

/// A tree grown in Tree Studio, placed as a MeshPart of its model.
fn is_tree(instance: &Instance) -> bool {
    instance
        .property("MeshId")
        .and_then(Value::as_str)
        .is_some_and(|mesh| mesh.starts_with(crate::tree_studio::TREES_FOLDER))
}

/// True when `instance` is inside a Model (but not straight in the
/// Workspace or a Folder).
fn in_model(world: &World, instance: &Instance) -> bool {
    let mut at = instance.parent();
    while let Some(parent) = at.and_then(|id| world.get(id)) {
        if parent.class() == ClassName::Model {
            return true;
        }
        at = parent.parent();
    }
    false
}

/// The filter's rows, for the Scene View bar's menu (or any panel that
/// holds it): each kind with a tick, All and None, Touching or Wholly
/// inside, and whether clicks follow it. True when something changed.
pub fn menu(ui: &mut egui::Ui, filter: &mut BoxFilter) -> bool {
    let before = filter.clone();
    ui.label(egui::RichText::new(tr("A selection box picks up")).strong());
    ui.horizontal(|ui| {
        if ui
            .button(tr("All"))
            .on_hover_text(tr("Every kind on"))
            .clicked()
        {
            filter.all();
        }
        if ui
            .button(tr("None"))
            .on_hover_text(tr("Every kind off, to switch on just the ones you want"))
            .clicked()
        {
            filter.none();
        }
    });
    for kind in BoxKind::ALL {
        let mut on = filter.allows(kind);
        let text = format!("{}  {}", kind.icon(), kind.label());
        if ui
            .checkbox(&mut on, text)
            .on_hover_text(kind.hint())
            .changed()
        {
            filter.set(kind, on);
        }
    }
    ui.separator();
    ui.label(egui::RichText::new(tr("Counts when")).strong());
    ui.radio_value(&mut filter.whole, false, tr("The box touches it"))
        .on_hover_text(tr("Anything the box reaches into, even a corner."));
    ui.radio_value(&mut filter.whole, true, tr("It's wholly inside the box"))
        .on_hover_text(tr("Only what fits completely inside the box."));
    ui.separator();
    ui.checkbox(&mut filter.clicks, tr("Clicks skip the kinds that are off"))
        .on_hover_text(tr(
            "A click on a kind that's off picks what's behind it instead, so you can \
             click through trees to the ground's props, say.",
        ));
    *filter != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_is_kept_as_text_and_damaged_text_picks_everything() {
        let mut filter = BoxFilter::default();
        assert!(!filter.narrows());
        filter.set(BoxKind::Plants, false);
        filter.whole = true;
        filter.clicks = true;
        assert!(filter.narrows() && !filter.allows(BoxKind::Plants));
        assert_eq!(BoxFilter::from_text(&filter.to_text()), filter);
        assert_eq!(BoxFilter::from_text("not json"), BoxFilter::default());
        filter.none();
        assert!(BoxKind::ALL.iter().all(|kind| !filter.allows(*kind)));
        filter.all();
        assert!(BoxKind::ALL.iter().all(|kind| filter.allows(*kind)));
    }

    /// The menu draws (and, with `AXCENITY_SNAPSHOTS`, is saved as a
    /// picture), with a kind off and Wholly inside chosen.
    #[test]
    fn the_filter_menu_draws_in_a_column() {
        let mut filter = BoxFilter::default();
        filter.set(BoxKind::Plants, false);
        filter.whole = true;
        let mut draw = |ui: &mut egui::Ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = menu(ui, &mut filter);
            });
        };
        let ctx = crate::theme::test_context();
        for _ in 0..2 {
            crate::theme::run(&ctx, egui::RawInput::default(), &mut draw);
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("box-select-filter.png"),
                egui::vec2(260.0, 480.0),
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
    }

    #[test]
    fn each_kind_of_thing_falls_in_the_kind_a_builder_would_name() {
        let mut world = World::new();
        let workspace = world.workspace();
        let make = |world: &mut World, class, parent| {
            let id = world.create(class).unwrap();
            world.set_parent(id, Some(parent)).unwrap();
            id
        };
        let block = make(&mut world, ClassName::Part, workspace);
        let model = make(&mut world, ClassName::Model, workspace);
        let in_model = make(&mut world, ClassName::Part, model);
        let mesh = make(&mut world, ClassName::MeshPart, workspace);
        let tree = make(&mut world, ClassName::MeshPart, workspace);
        world
            .set_property(
                tree,
                "MeshId",
                Value::String(format!("{}/oak.glb", crate::tree_studio::TREES_FOLDER)),
            )
            .unwrap();
        let character = make(&mut world, ClassName::Model, workspace);
        make(&mut world, ClassName::Humanoid, character);
        let plan = make(&mut world, ClassName::FloorPlan, workspace);
        let wall = make(&mut world, ClassName::PlanWall, plan);
        let spline = make(&mut world, ClassName::Spline, workspace);
        let road = make(&mut world, ClassName::TerrainPath, spline);
        let light = make(&mut world, ClassName::PointLight, workspace);
        let hinge = make(&mut world, ClassName::HingeConstraint, workspace);
        let camera = make(&mut world, ClassName::Camera, workspace);
        for (id, kind) in [
            (block, BoxKind::Parts),
            (in_model, BoxKind::Models),
            (mesh, BoxKind::Models),
            (tree, BoxKind::Plants),
            (character, BoxKind::Characters),
            (wall, BoxKind::Buildings),
            (road, BoxKind::Roads),
            (spline, BoxKind::Roads),
            (light, BoxKind::Lights),
            (hinge, BoxKind::Joints),
            (camera, BoxKind::Other),
        ] {
            assert_eq!(
                kind_of(&world, id),
                kind,
                "{:?}",
                world.get(id).unwrap().class()
            );
        }
    }
}
