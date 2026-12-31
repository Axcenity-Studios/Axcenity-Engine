//! The Properties panel: the selected Instance's name, class and properties,
//! in collapsible groups, each with a control that fits its type.
//!
//! The panel never changes the world itself. [`show`] returns the [`Edit`]
//! the user made, and the app applies it, which keeps the panel easy to test
//! and gives one place to notice unsaved changes.

use axcenity_locale::{tr, tr_args, tr_key};
use std::collections::HashMap;

use axcenity_core::{
    CFrame, ClassName, Color3, EnumItem, Instance, InstanceId, Material, PartType, ParticleType,
    PhysicalProperties, TextureChannel, ToneMapping, UDim2, Value, Vector2, Vector3, World,
    is_attribute_name,
};

use axcenity_assets::{Assets, is_asset_reference};
use eframe::egui;

use crate::theme::{self, icons};
use crate::widgets::Tip;
pub use axcenity_editor_kit::widgets::transparency_slider;
use axcenity_editor_tools::edit::Field;
pub use axcenity_editor_tools::edit::{Change, Edit, adjusted};

pub use crate::gizmo::MIN_SIZE;
/// Numbers show at most this many decimals, so a typed 0.3 doesn't show up
/// as 0.30000001 (the closest a 32-bit float gets).
const MAX_DECIMALS: usize = 3;

/// Whether the Properties panel lets you rename this Instance. Services keep
/// their names, and a Script is named after its file, so renaming it here
/// would be lost on the next load.
pub fn can_rename(instance: &Instance) -> bool {
    !instance.class().is_service()
}

/// Whether the Name box in this panel can rename `instance`. Renaming a
/// script renames its file, which shouldn't happen at every key typed, so
/// Scripts are renamed in the Explorer instead, all at once.
pub fn can_rename_here(instance: &Instance) -> bool {
    can_rename(instance) && !crate::tree::is_file_script(instance)
}

/// An Instance the empty Properties panel offers to select: its id, name
/// and class.
pub type Shortcut = (InstanceId, String, ClassName);

/// What was picked under the empty Properties panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NothingSelectedPick {
    Select(InstanceId),
    ProjectSettings,
}

/// Under the scene's quick settings when nothing is selected, folded:
/// the place's settings (Workspace, Lighting and the other services, a
/// click away), what was selected recently, and the project's settings.
pub fn nothing_selected(
    ui: &mut egui::Ui,
    place: &[Shortcut],
    recent: &[Shortcut],
) -> Option<NothingSelectedPick> {
    let mut pick = None;
    // Folded: the scene's quick settings come first (layout A, 2026-12-29).
    ui.add_space(theme::space::M);
    egui::CollapsingHeader::new(tr("Services and recent"))
        .id_salt("nothing selected services")
        .default_open(false)
        .show(ui, |ui| {
            let mut picked = None;
            let mut list = |ui: &mut egui::Ui, title: &str, items: &[Shortcut]| {
                if items.is_empty() {
                    return;
                }
                ui.add_space(theme::space::M);
                crate::widgets::section_label(ui, title);
                ui.add_space(theme::space::XXS);
                for (id, name, class) in items {
                    if shortcut_row(ui, name, *class).clicked() {
                        picked = Some(NothingSelectedPick::Select(*id));
                    }
                }
            };
            list(ui, "Place settings", place);
            list(ui, "Recently selected", recent);
            if picked.is_some() {
                pick = picked;
            }
            ui.add_space(theme::space::M);
            let palette = theme::palette(ui.ctx());
            if ui
                .add(crate::widgets::button(
                    crate::widgets::Role::Secondary,
                    Some(icons::FOLDER_SIMPLE),
                    "Project Settings…",
                    &palette,
                ))
                .tip(tr("The project's name, branding and the rest, in Settings"))
                .clicked()
            {
                pick = Some(NothingSelectedPick::ProjectSettings);
            }
        });
    pick
}

/// The heading of Properties with nothing selected: "Scene", and one line
/// saying the settings under it are the whole scene's (layout A, Paul
/// 2026-12-29: the scene's quick settings, not a big "Nothing selected").
fn scene_heading(ui: &mut egui::Ui) {
    let palette = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(icons::GLOBE_HEMISPHERE_WEST)
                .size(theme::size::ICON_MEDIUM)
                .color(palette.text_secondary),
        );
        ui.label(
            egui::RichText::new(tr("Scene"))
                .family(theme::heading_family())
                .color(palette.text_strong),
        );
    });
    ui.label(
        egui::RichText::new(tr(
            "Nothing selected: these change the whole scene. Select something to see its \
             properties.",
        ))
        .size(theme::type_scale::SMALL)
        .color(palette.text_weak),
    );
}

/// One row under the empty Properties panel: the class's icon, the name and
/// the class, the whole row clickable.
fn shortcut_row(ui: &mut egui::Ui, name: &str, class: ClassName) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let height = ui.spacing().interact_size.y + 2.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    crate::widgets::paint_hover(ui, rect, &response, false, theme::radius::CONTROL);
    let painter = ui.painter();
    let middle = rect.center().y;
    painter.text(
        egui::pos2(rect.left() + 14.0, middle),
        egui::Align2::CENTER_CENTER,
        theme::class_icon(class),
        egui::FontId::proportional(theme::size::ICON_MEDIUM),
        theme::class_color(class, ui.visuals()),
    );
    let class_text = painter.layout_no_wrap(
        class.as_str().to_owned(),
        egui::FontId::proportional(theme::type_scale::SMALL),
        palette.text_weak,
    );
    let name_left = rect.left() + 28.0;
    let class_room = if name == class.as_str() {
        0.0
    } else {
        class_text.size().x + 8.0
    };
    let name_text = crate::widgets::elided(
        ui,
        name,
        egui::FontId::proportional(theme::type_scale::BODY),
        palette.text,
        (rect.right() - 8.0 - class_room - name_left).max(24.0),
        1,
    );
    let name_width = name_text.size().x;
    painter.galley(
        egui::pos2(name_left, middle - name_text.size().y / 2.0),
        name_text,
        palette.text,
    );
    if class_room > 0.0 {
        painter.galley(
            egui::pos2(
                name_left + name_width + 8.0,
                middle - class_text.size().y / 2.0,
            ),
            class_text,
            palette.text_weak,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws the panel for `selected` and returns the edit made this frame, if any.
/// While `playing`, `world` is the game's, and the panel says that changes
/// last only until Stop unless kept: `kept` lists the fields edited during
/// Play and whether each is kept, and each gets a Keep pin by its name.
/// `more` draws further sections (the Style section) at the end, in the
/// same scrolling area; with nothing selected it's drawn under the empty
/// state (where the app puts [`nothing_selected`]).
pub fn show(
    ui: &mut egui::Ui,
    world: &World,
    assets: &Assets,
    selected: Option<InstanceId>,
    playing: bool,
    kept: &[(Field, bool)],
    more: impl FnOnce(&mut egui::Ui),
) -> Option<Edit> {
    let palette = theme::palette(ui.ctx());
    if playing {
        play_notice(
            ui,
            tr(
                "Changes here are undone at Stop unless you keep them: click the pin beside a \
                value you changed. Presets and the Day and Night, Climate, Weather, Water and \
                Camera tools change the project, so they're greyed out or hidden until you \
                stop.",
            ),
        );
    }
    let pin = |field: Field| {
        kept.iter()
            .find(|(edited, _)| *edited == field)
            .map(|(_, kept)| *kept)
    };
    let mut edit = None;
    // The scroll area fills the panel even when nothing is selected. Without
    // it the panel would shrink to fit one line of text and stay that small.
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let Some((id, instance)) = selected.and_then(|id| Some((id, world.get(id)?))) else {
                scene_heading(ui);
                more(ui);
                return;
            };
            // What's selected, so it's clear what the fields below change.
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(theme::class_icon(instance.class()))
                        .size(theme::size::ICON_MEDIUM)
                        .color(theme::class_color(instance.class(), ui.visuals())),
                );
                // The class keeps its room; a long name ends in "…". A name
                // that is its class (Lighting, Workspace) says it once.
                let class = (instance.name() != instance.class().as_str()).then(|| {
                    ui.painter().layout_no_wrap(
                        instance.class().as_str().to_owned(),
                        egui::FontId::proportional(theme::type_scale::SMALL),
                        palette.text_weak,
                    )
                });
                let class_width = class
                    .as_ref()
                    .map_or(0.0, |class| class.size().x + ui.spacing().item_spacing.x);
                let name_room = ui.available_width() - class_width;
                // A name that is its class reads as words
                // (ChromaticAberrationEffect: "Chromatic Aberration Effect").
                let title = if class.is_none() {
                    axcenity_editor_kit::label_text::humanize(instance.name(), "")
                } else {
                    instance.name().to_owned()
                };
                ui.scope(|ui| {
                    ui.set_max_width(name_room.max(24.0));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .family(theme::heading_family())
                                .color(palette.text_strong),
                        )
                        .truncate(),
                    );
                });
                if let Some(class) = class {
                    ui.label(class);
                }
            });
            if !playing && crate::animation::can_animate(instance.class()) {
                let icon = theme::AnimKind::Animator.rich_icon(ui.visuals());
                if ui
                    .button((icon, format!("  Animate {}", instance.name())))
                    .tip(
                        tr("Give it an Animator, a new clip and an Animation playing it, and open the clip with Record on"),
                    )
                    .clicked()
                {
                    edit = Some(Edit::Animate);
                }
            }
            if !playing
                && instance.class() == ClassName::Ragdoll
                && ui
                    .button(theme::with_icon(icons::PERSON_SIMPLE, tr("Build")))
                    .tip(
                        tr("Make a capsule for each main bone of the MeshPart's skeleton and a joint between them, with a humanoid's limits. Replaces what's in the Ragdoll."),
                    )
                    .clicked()
            {
                edit = Some(Edit::BuildRagdoll);
            }
            if !playing {
                collect_rows(ui, world, assets, id, &mut edit);
            }
            if !playing && instance.class() == ClassName::Mechanism {
                mechanism::rows(ui, instance, &mut edit);
            } else if !playing && instance.class() != ClassName::TransitLine {
                // Not a transit line's: the doors inside are its buses',
                // which it makes and opens at each stop itself (they read
                // as the line's own doors, 2026-12-30).
                mechanism::assembly(ui, world, id, &mut edit);
            }
            if !playing
                && instance.class() == ClassName::Fracture
                && ui
                    .button(theme::with_icon(icons::HAMMER, tr("Generate")))
                    .tip(
                        tr("Cut the part into Pieces convex pieces by Seed and Pattern, and save them as <name>.fracture.glb. Generate again after changing the part or these settings."),
                    )
                    .clicked()
            {
                edit = Some(Edit::GenerateFracture);
            }
            // What its pieces are joined by (AP3d), kept between frames
            // since reading it reads the pieces file.
            if !playing && instance.class() == ClassName::Fracture {
                let summary = ui.ctx().data_mut(|data| {
                    data.get_temp_mut_or_default::<crate::fracture_view::FractureView>(
                        egui::Id::new("properties_fracture_view"),
                    )
                    .connections(world, assets, id)
                    .map(crate::fracture_view::summary)
                });
                if let Some(summary) = summary {
                    ui.label(egui::RichText::new(summary).color(palette.text_weak));
                }
            }
            let plan = matches!(
                instance.class(),
                ClassName::FloorPlan
                    | ClassName::PlanWall
                    | ClassName::PlanOpening
                    | ClassName::PlanRoom
                    | ClassName::PlanStair
                    | ClassName::PlanRoof
                    | ClassName::PlanRailing
                    | ClassName::PlanFence
                    | ClassName::PlanRamp
                    | ClassName::PlanColumn
                    | ClassName::PlanBeam
                    | ClassName::PlanSkylight
                    | ClassName::PlanChimney
                    | ClassName::PlanFixture
                    | ClassName::PlanCeilingLight
                    | ClassName::PlanBay
                    | ClassName::PlanBalcony
                    | ClassName::PlanGutter
                    | ClassName::PlanDownspout
                    | ClassName::PlanPorch
                    | ClassName::Sketch
                    | ClassName::SketchProfile
                    | ClassName::SketchPoint
            );
            let generator = axcenity_core::spline::is_generator(instance.class()) || plan;
            // A road sign or signal is made on every device as it is:
            // nothing to bake.
            if !playing
                && generator
                && instance.class() != ClassName::RoadSign
                && instance.class() != ClassName::TrafficSignal
                && instance.class() != ClassName::PedestrianSignal
                && instance.class() != ClassName::SignalCabinet
                && instance.class() != ClassName::WorkZoneDevice
                && instance.class() != ClassName::Train
                && instance.class() != ClassName::TransitLine
                && ui
                    .button(theme::with_icon(icons::PACKAGE, tr("Bake")))
                    .tip(
                        tr("Keep what it made as ordinary Instances, in a Model beside the Spline (or where a building stands), and remove it. A SplineMesh's bent pieces are saved as <name>.spline.glb."),
                    )
                    .clicked()
            {
                edit = Some(Edit::BakeSpline);
            }
            // Anything in a floor plan, whatever its class.
            let floor_plan = axcenity_procedural::floor_plan::plan_of(world, id).is_some();
            if !playing
                && floor_plan
                && ui
                    .button(theme::with_icon(icons::ARROWS_MERGE, tr("Bake as Meshes")))
                    .tip(
                        tr("Bake, then merge each level's parts into one mesh with its parts' looks and collision, for far fewer objects to draw in a game. Moving or scripted parts stay separate. One undo step."),
                    )
                    .clicked()
            {
                edit = Some(Edit::BakeAsMeshes);
            }
            // A TerrainPath shapes the ground itself (Apply to Terrain).
            if !playing
                && ((generator
                    && !matches!(
                        instance.class(),
                        ClassName::BuildingGenerator
                            | ClassName::TerrainPath
                            | ClassName::StreetFixture
                    )
                    && !plan)
                    || instance.class() == ClassName::Spline)
                && ui
                    .button(theme::with_icon(icons::MOUNTAINS, tr("Flatten Terrain Along")))
                    .tip(
                        tr("Flatten a strip of the Terrain under the spline to the curve's height, as wide as its Spline Mesh's road and a unit more each side (8 units without one). One undo step."),
                    )
                    .clicked()
            {
                edit = Some(Edit::FlattenTerrainAlong);
            }
            // A road or track (or its Spline) drawn with a point every
            // few units: the ones its curve doesn't need can go.
            if !playing
                && matches!(instance.class(), ClassName::TerrainPath | ClassName::Spline)
                && crate::splines::points(
                    world,
                    if instance.class() == ClassName::Spline {
                        id
                    } else {
                        instance.parent().unwrap_or(id)
                    },
                )
                .len()
                    > 5
                && ui
                    .button(theme::with_icon(icons::BEZIER_CURVE, tr("Fewer points")))
                    .tip(tr(
                        "Take out the points the curve doesn't need, so there are only a few to move. The curve stays where it is, within a few centimetres. One undo step.",
                    ))
                    .clicked()
            {
                edit = Some(Edit::FewerPoints);
            }
            // A railway or road (or its Spline, as a click on it selects)
            // whose end lies close to another's: one track, or one road.
            if !playing
                && matches!(instance.class(), ClassName::TerrainPath | ClassName::Spline)
                && let Some(join) = crate::app::road_of(world, id)
                    .and_then(|path| crate::app::track_join_for(world, path))
            {
                let (_, name) = join.names(world);
                let railway = join.railway(world);
                let metres = join.metres().round();
                let words = match (railway, join.touching()) {
                    (true, true) => {
                        axcenity_locale::tr_args("This track touches {name}.", &[("name", &name)])
                    }
                    (true, false) => axcenity_locale::tr_args(
                        "This track ends {metres} m from {name}.",
                        &[("metres", &metres), ("name", &name)],
                    ),
                    (false, true) => {
                        axcenity_locale::tr_args("This road touches {name}.", &[("name", &name)])
                    }
                    (false, false) => axcenity_locale::tr_args(
                        "This road ends {metres} m from {name}.",
                        &[("metres", &metres), ("name", &name)],
                    ),
                };
                ui.label(egui::RichText::new(words).weak());
                let (text, tip) = if railway {
                    (
                        tr("Join these two tracks"),
                        tr("Make the two tracks one: the gap closes, and the stations and trains on both stay on it. One undo step."),
                    )
                } else {
                    (
                        tr("Join these two roads"),
                        tr("Make the two roads one: the gap closes and one road runs through, with this road's settings. One undo step."),
                    )
                };
                if ui
                    .button(theme::with_icon(icons::ARROWS_MERGE, text))
                    .tip(tip)
                    .clicked()
                {
                    edit = Some(Edit::JoinTracks);
                }
            }
            if !playing && instance.class() == ClassName::TerrainPath {
                // One click sets every road setting (in one undo step);
                // the kind it's set up as now is lit.
                // As picture tiles, the Roads options' own; left out while
                // those show this frame (the road tool's options on top,
                // where they set this road too).
                let current = axcenity_procedural::PathPreset::of(instance);
                let pass = ui.ctx().cumulative_pass_nr();
                let shown = ui.data(|data| {
                    data.get_temp::<u64>(egui::Id::new(crate::app::KIND_TILES_SHOWN))
                });
                // A railway's kinds are other tracks, after its own
                // settings (the metro walk, 2026-12-30: a track's
                // Properties led with Road, Street, Highway…).
                let rail = is_track(instance);
                if shown != Some(pass) && !rail {
                    // What most roads are changed by, first: in the town
                    // block walk (2026-12-30) Width and the crosswalks were
                    // a long scroll past the kinds, and never found.
                    let traffic = current.is_none_or(crate::app::carries_traffic);
                    let most_used: &[&'static str] = if traffic {
                        &["Width", "LanesEachWay", "SidewalkWidth", "Crosswalks"]
                    } else {
                        &["Width"]
                    };
                    if let Some(made) =
                        property_rows(ui, instance, assets, most_used, "road most used")
                    {
                        edit = Some(made);
                    }
                    crate::widgets::section_label(ui, tr("Kind"));
                    let picked = crate::app::kind_tiles(
                        ui,
                        "properties",
                        &axcenity_procedural::PathPreset::ALL,
                        |kind| current == Some(kind),
                        true,
                    );
                    if let Some(index) = picked.and_then(|kind| {
                        axcenity_procedural::PathPreset::ALL
                            .iter()
                            .position(|&k| k == kind)
                    }) {
                        edit = Some(Edit::TerrainPathPreset(index));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(theme::with_icon(icons::MOUNTAINS, tr("Apply to Terrain")))
                        .tip(
                            tr("Flatten the ground under its Spline to the curve (with Flatten), paint its Layer Width wide and its Shoulder Layer out over Falloff with an edge Edge Noise breaks up, and take painted foliage off it, thinning over Clear Falloff (with Clear Scatter). One undo step."),
                        )
                        .clicked()
                    {
                        edit = Some(Edit::ApplyTerrainPath);
                    }
                    if ui
                        .button(theme::with_icon(icons::PATH, tr("Route")))
                        .tip(
                            tr("Lay the Spline's points over the terrain from its first point to its last, climbing no steeper than Max Grade: round a hill or up it in bends. One undo step."),
                        )
                        .clicked()
                    {
                        edit = Some(Edit::RouteTerrainPath);
                    }
                });
                // An older road's poles are drawn as part of it; one click
                // makes them poles of their own (`procedural::road_poles`).
                let poles = matches!(
                    instance.property("UtilityPoles"),
                    Some(Value::EnumItem(item)) if item.item != "None"
                );
                if poles
                    && instance.property("UtilityPolesSeparate") == Some(&Value::Bool(false))
                    && ui
                        .button(theme::with_icon(icons::LIGHTNING, tr("Make poles separate")))
                        .tip(tr(
                            "Stand this road's utility poles as poles of their own: each can be selected, moved, turned, copied or deleted, and the lines follow. They keep following the road, a moved one where you put it beside it. One undo step.",
                        ))
                        .clicked()
                {
                    edit = Some(Edit::Properties {
                        label: "Make poles separate",
                        values: vec![("UtilityPolesSeparate", Value::Bool(true))],
                        whole: true,
                    });
                }
                // And its streetlights (`procedural::road_lights`).
                let lights = matches!(
                    instance.property("StreetLights"),
                    Some(Value::EnumItem(item)) if item.item != "None"
                );
                if lights
                    && instance.property("StreetLightsSeparate") == Some(&Value::Bool(false))
                    && ui
                        .button(theme::with_icon(icons::LIGHTNING, tr("Make streetlights separate")))
                        .tip(tr(
                            "Stand this road's streetlights as streetlights of their own: each can be selected, moved, turned, copied or deleted, shining its own light. They keep following the road, a moved one where you put it beside it. One undo step.",
                        ))
                        .clicked()
                {
                    edit = Some(Edit::Properties {
                        label: "Make streetlights separate",
                        values: vec![("StreetLightsSeparate", Value::Bool(true))],
                        whole: true,
                    });
                }
            }
            let has_mesh = instance
                .property("MeshId")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.is_empty());
            let grown_tree = instance
                .property("MeshId")
                .and_then(Value::as_str)
                .is_some_and(crate::tree_studio::is_tree_model);
            if !playing
                && instance.class() == ClassName::MeshPart
                && grown_tree
                && ui
                    .button(theme::with_icon(icons::TREE, tr("Edit in Tree Studio")))
                    .tip(
                        tr("Shape this kind of tree in the Tree Studio tab: its species, size, branches, bark, leaves and their color, with a live preview. Every tree of this kind changes with it."),
                    )
                    .clicked()
            {
                edit = Some(Edit::OpenInTreeStudio);
            }
            if !playing
                && instance.class() == ClassName::MeshPart
                && has_mesh
                && ui
                    .button(theme::with_icon(icons::POLYGON, tr("Edit in Model Studio")))
                    .tip(tr("Edit its model's meshes in the Model Studio tab. Saving writes a .glb."))
                    .clicked()
            {
                edit = Some(Edit::OpenInModelStudio);
            }
            if !playing
                && instance.class() == ClassName::MeshPart
                && has_mesh
                && ui
                    .button(theme::with_icon(icons::ARROW_SQUARE_OUT, tr("Edit in Blender")))
                    .tip(
                        tr("Open its model's .glb in Blender. Save there (Ctrl+S) to send it back."),
                    )
                    .clicked()
            {
                edit = Some(Edit::OpenInBlender);
            }
            ui.add_space(2.0);
            // Filter properties: shows only the rows whose names (or whose
            // section's title) match, with their sections open. Kept from
            // one selection to the next.
            let filter_id = egui::Id::new("properties filter");
            let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id)).unwrap_or_default();
            let width = (ui.available_width() - crate::widgets::SEARCH_FIELD_MARGINS).max(60.0);
            crate::widgets::search_field(ui, &mut filter, "Filter properties", width)
                .tip(tr("Show only the properties whose names have this in them"));
            ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            let filter = filter.trim();
            let filtering = !filter.is_empty();
            let open = (filtering || every_section_open(ui.ctx())).then_some(true);
            let shows = |title: &str, name: &str| {
                !filtering
                    || name_matches(instance.class(), name, filter)
                    || matches_filter(title, filter)
                    || matches_filter(tr(title), filter)
            };
            let mut shown_any = false;
            // Only `Locked` itself can be changed on something locked.
            let locked = !playing && world.is_locked(id);
            if locked {
                ui.weak(theme::with_icon(
                    icons::LOCK,
                    tr("Locked. Turn Locked off to change it."),
                ));
            }
            // Widgets remember things such as half-typed numbers by ID. Mixing in
            // the selection gives each Instance its own, so nothing typed for one
            // part turns up on the next one selected.
            ui.push_id(id, |ui| {
                let class = instance.class();
                // The header already says the class, so its own row only
                // shows when the filter asks for it; a service's name can't
                // change and the header says it, so a service has no Data
                // section (Paul's 2026-12-24 review).
                let data = [
                    shows("Data", "Name") && !class.is_service(),
                    filtering && shows("Data", "ClassName"),
                ];
                shown_any |= data.contains(&true);
                section(ui, tr_key("Data"), open, data.contains(&true), |ui| {
                  if data[0] {
                    if let Some(keep) =
                        field_name_with_pin(ui, class, "Data", "Name", pin(Field::Name))
                    {
                        edit = Some(Edit::Keep(Field::Name, keep));
                    }
                    let mut name = instance.name().to_string();
                    if can_rename_here(instance) && !locked {
                        if ui.text_edit_singleline(&mut name).changed() {
                            edit = Some(Edit::Name(name));
                        }
                    } else {
                        let hint = if locked {
                            "It's locked. Turn Locked off to rename it."
                        } else if instance.class().is_script() {
                            "Rename a script in the Explorer (F2). That renames its file too."
                        } else {
                            "Services can't be renamed."
                        };
                        ui.add_enabled(false, egui::TextEdit::singleline(&mut name))
                            .on_disabled_hover_text(hint);
                    }
                    ui.end_row();
                  }
                  if data[1] {
                    described_name(ui, class, "Data", "ClassName");
                    ui.label(instance.class().as_str());
                    ui.end_row();
                  }
                });

                // In a placed prefab copy, what it sets differently (Phase 49).
                let overridden = match playing {
                    true => Default::default(),
                    false => axcenity_core::prefab::place(world, id)
                        .map(|place| place.here().properties)
                        .unwrap_or_default(),
                };
                // What a new one of its class starts with, to offer ↺ on
                // what differs (not during Play, whose changes go at Stop).
                let defaults: HashMap<&str, Value> = if playing {
                    HashMap::new()
                } else {
                    normal_values(world, instance)
                };
                // What ↺ on `name`'s row sets back: it, and the other end
                // of a range or start-and-end row it draws, each that
                // differs from what it starts with.
                let resets_for = |name: &'static str| -> Vec<(&'static str, Value)> {
                    if locked && name != "Locked" {
                        return Vec::new();
                    }
                    std::iter::once(name)
                        .chain(row_partner(instance.class(), name))
                        .filter_map(|name| {
                            let default = defaults.get(name)?;
                            (resettable(default) && instance.property(name) != Some(default))
                                .then(|| (name, default.clone()))
                        })
                        .collect()
                };
                // One property's row: its name (with ↺, the prefab's ↺ or
                // Play's pin) and its control.
                let mut row = |ui: &mut egui::Ui, section: &str, name: &'static str, value: Value| {
                    let field = Field::Property(name);
                    let resets = resets_for(name);
                    if overridden.contains(name) {
                        if let Some(made) = override_name(ui, name) {
                            edit = Some(made);
                        }
                    } else if let Some(default) = defaults.get(name).filter(|_| !resets.is_empty())
                    {
                        if field_name_with_reset(ui, class, section, name, default) {
                            edit = Some(reset_edit(resets));
                        }
                    } else if let Some(keep) =
                        field_name_with_pin(ui, class, section, name, pin(field))
                    {
                        edit = Some(Edit::Keep(field, keep));
                    }
                    // A start and end pair gives way to its curve while the
                    // curve is set.
                    let replaced = instance.class() == ClassName::ParticleEmitter
                        && groups::replacing_curve(name)
                            .and_then(|curve| instance.property(curve))
                            .is_some_and(|curve| match curve {
                                Value::NumberSequence(sequence) => !sequence.is_empty(),
                                Value::ColorSequence(sequence) => !sequence.is_empty(),
                                _ => false,
                            });
                    let enabled = (!locked || name == "Locked") && !replaced;
                    let made = ui.add_enabled_ui(enabled, |ui| match value {
                        // What the game works out (a Climate's Now): read,
                        // never set, so drawn as plain text, not a control.
                        ref shown if groups::is_readout(instance.class(), name) => {
                            values::readout(ui, instance.class(), name, shown);
                            None
                        }
                        // Who sits there is up to the game, not the editor.
                        Value::Instance(target)
                            if name == "Occupant"
                                && instance.class().is_seat() =>
                        {
                            let who = target
                                .and_then(|target| world.full_name(target))
                                .unwrap_or_else(|| "None".to_owned());
                            ui.label(who).tip(
                                tr("The controller sitting here during Play: set by \
                                 walking into the seat or by seat:Sit(controller)."),
                            );
                            None
                        }
                        // An ObjectValue's Value picks from the world.
                        Value::Instance(target) => object_control(ui, world, id, name, target)
                            .map(|target| Edit::Property(name, Value::Instance(target))),
                        // Shows the material's values while it has none.
                        Value::PhysicalProperties(custom) => {
                            physical_control(ui, instance, custom).map(|custom| {
                                Edit::Property(name, Value::PhysicalProperties(custom))
                            })
                        }
                        // An emitter's size, color or transparency at birth
                        // and by the end of each life, on one row.
                        start @ (Value::Number(_) | Value::Color3(_))
                            if let Some(end) = values::life_end(instance.class(), name) =>
                        {
                            let end_value =
                                instance.property(end).cloned().unwrap_or(start.clone());
                            values::life_row(ui, instance.class(), [name, end], [start, end_value])
                        }
                        // Two ends as one range row (EV Range, a fog's
                        // distance); the high end has no row of its own.
                        Value::Number(low)
                            if let Some(pair) = values::range_pair(instance.class(), name) =>
                        {
                            let high = instance
                                .property(pair.high)
                                .and_then(Value::as_number)
                                .unwrap_or(low);
                            values::range_row(ui, name, &pair, low, high)
                        }
                        // Lighting's fixed Exposure, in stops.
                        Value::Number(multiplier)
                            if instance.class() == ClassName::Lighting && name == "Exposure" =>
                        {
                            values::fixed_exposure(ui, multiplier)
                                .map(|multiplier| Edit::Property(name, Value::Number(multiplier)))
                        }
                        // A seat's Disabled, shown the way round every other
                        // switch is: Enabled, on while it can be sat in.
                        Value::Bool(disabled)
                            if instance.class().is_seat() && name == "Disabled" =>
                        {
                            let mut on = !disabled;
                            crate::widgets::toggle(ui, &mut on)
                                .changed()
                                .then_some(Edit::Property(name, Value::Bool(!on)))
                        }
                        // A season's length, in its Climate's unit: game
                        // days, or real minutes.
                        Value::Number(number)
                            if instance.class() == ClassName::ClimateSeason && name == "Length" =>
                        {
                            let in_minutes = instance
                                .parent()
                                .and_then(|climate| world.get(climate))
                                .and_then(|climate| climate.property("LengthUnit"))
                                .is_some_and(|unit| {
                                    matches!(unit, Value::EnumItem(item) if item.item == "RealMinutes")
                                });
                            let rule = values::season_length(in_minutes);
                            values::scrub_row(ui, name, number, &rule)
                                .map(|number| Edit::Property(name, Value::Number(number)))
                        }
                        // A number with no limits of its own, as a scrub box.
                        Value::Number(number)
                            if let Some(rule) = values::scrub_rule(instance.class(), name) =>
                        {
                            values::scrub_row(ui, name, number, &rule)
                                .map(|number| Edit::Property(name, Value::Number(number)))
                        }
                        // A probe's bake: which file it was saved to, and the
                        // button that bakes every probe (Bake Probes).
                        Value::String(bake)
                            if name == "Bake"
                                && matches!(
                                    instance.class(),
                                    ClassName::LightProbeVolume | ClassName::ReflectionProbe
                                ) =>
                        {
                            probe_bake_row(ui, &bake, playing)
                        }
                        // The weather's painted indoor and outdoor cells: made
                        // with the paint tool (Weather tool panel), so only
                        // counted here, never typed.
                        Value::String(mask)
                            if instance.class() == ClassName::Weather && name == "SurfaceMask" =>
                        {
                            let cells = axcenity_scene::parse_surface_mask(&mask).len();
                            let text = match cells {
                                0 => tr("None painted").to_owned(),
                                count => tr_args("{count} cells painted", &[("count", &count)]),
                            };
                            ui.weak(text).tip(tr(
                                "Where weather is kept out or let in by hand: paint it with \
                                 the Surface Mask Paint Tool below the properties.",
                            ));
                            None
                        }
                        // A part's built-in material and its material file, in
                        // one list (its MaterialVariant row isn't shown).
                        Value::Material(material)
                            if name == "Material" && instance.class().is_base_part() =>
                        {
                            let variant = instance
                                .property("MaterialVariant")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            material_control(ui, material, variant, assets)
                        }
                        value => value_control(ui, instance.class(), name, value, assets),
                    })
                    .inner;
                    if made.is_some() {
                        edit = made;
                    }
                    ui.end_row();
                };
                // Each section shows its main settings, then its rare ones
                // folded under "Advanced (N)" at its end, closed until
                // opened (inspector overhaul, Paul 2026-12-24). A class
                // laid out in `labels.rs` keeps its own Advanced section.
                let mut advanced = Vec::new();
                for mut group in sections(instance) {
                    group.properties.retain(|(name, _)| shows(group.title, name));
                    // The Material row picks a part's material file too.
                    if class.is_base_part() {
                        group.properties.retain(|(name, _)| *name != "MaterialVariant");
                    }
                    // Settings that do nothing while another is off wait
                    // until it's on (filtering still finds them).
                    if !filtering {
                        group
                            .properties
                            .retain(|(name, _)| !groups::hidden_by(world, instance, name));
                    }
                    // What a game is doing now (who won, which round) says
                    // nothing while editing.
                    if !playing {
                        group
                            .properties
                            .retain(|(name, _)| !groups::only_in_play(class, name));
                    }
                    if group.title == ADVANCED {
                        advanced.extend(group.properties);
                        continue;
                    }
                    let (rare, common): (Vec<_>, Vec<_>) = group
                        .properties
                        .into_iter()
                        .partition(|(name, _)| is_advanced(class, name));
                    if common.is_empty() && rare.is_empty() {
                        continue;
                    }
                    shown_any = true;
                    let title = group.title;
                    // Every setting in it that isn't as it starts, for the
                    // header's ↺ (not during Play or on a prefab copy's
                    // overrides, which have their own ↺).
                    let mut section_resets: Vec<(&'static str, Value)> = Vec::new();
                    for (name, _) in common.iter().chain(&rare) {
                        if overridden.contains(*name) {
                            continue;
                        }
                        for reset in resets_for(name) {
                            if !section_resets.iter().any(|(had, _)| *had == reset.0) {
                                section_resets.push(reset);
                            }
                        }
                    }
                    let changed = rare
                        .iter()
                        .filter(|(name, value)| {
                            defaults.get(name).is_some_and(|default| default != value)
                        })
                        .count();
                    section_with_header(ui, title, open, preset_header(instance), section_resets, |ui| {
                        // A section of only rare settings is just its fold.
                        if !common.is_empty() {
                            crate::responsive::form(ui, title, |ui| {
                                for (name, value) in common {
                                    row(ui, title, name, value);
                                }
                            });
                        }
                        if !rare.is_empty() {
                            advanced_fold(ui, title, rare.len(), changed, open, |ui| {
                                for (name, value) in rare {
                                    row(ui, title, name, value);
                                }
                            });
                        }
                    });
                }
                // A stair's steps as its settings make them, read-only.
                if let Some(steps) = stairs::of(world, id) {
                    let rows: Vec<(&str, String)> = [
                        Some((tr_key("Steps"), steps.count.to_string())),
                        Some((tr_key("Step height"), stairs::number(steps.height))),
                        steps
                            .tread
                            .map(|tread| (tr_key("Tread depth"), stairs::number(tread))),
                    ]
                    .into_iter()
                    .flatten()
                    .filter(|(label, _)| {
                        shows("Steps", label) || matches_filter(tr(label), filter)
                    })
                    .collect();
                    if !rows.is_empty() {
                        shown_any = true;
                        section(ui, tr_key("Steps"), open, true, |ui| {
                            for (label, value) in rows {
                                field_name(ui, tr(label));
                                ui.label(value).tip(tr(
                                    "Worked out from Climb, Width and Max step height: \
                                     change those to change it.",
                                ));
                                ui.end_row();
                            }
                        });
                    }
                }
                if !advanced.is_empty() {
                    shown_any = true;
                    let changed = advanced
                        .iter()
                        .filter(|(name, value)| {
                            defaults.get(name).is_some_and(|default| default != value)
                        })
                        .count();
                    let title = match changed {
                        0 => tr(ADVANCED).to_owned(),
                        n => tr_args("Advanced · {count} changed", &[("count", &n)]),
                    };
                    section_titled(ui, ADVANCED, &title, false, open, |ui| {
                        for (name, value) in advanced {
                            row(ui, ADVANCED, name, value);
                        }
                    });
                }
                if let Some(made) = track_kinds(ui, instance, playing) {
                    edit = Some(made);
                }
                // A preset picked in a section's header.
                if let Some(made) = ui
                    .ctx()
                    .data_mut(|data| data.remove_temp::<Option<Edit>>(preset_pick_id()))
                    .flatten()
                {
                    edit = Some(made);
                }
                // Services keep neither in the world file.
                // While filtering, they show if their title or one of their
                // attributes or tags matches.
                if !instance.class().is_service() {
                    let attributes = !filtering
                        || matches_filter("Attributes", filter)
                        || instance.attributes().keys().any(|a| matches_filter(a, filter));
                    let tags = !filtering
                        || matches_filter("Tags", filter)
                        || instance.tags().iter().any(|t| matches_filter(t, filter));
                    shown_any |= attributes || tags;
                    ui.add_enabled_ui(!locked, |ui| {
                        if attributes && let Some(made) = attributes_section(ui, instance, open) {
                            edit = Some(made);
                        }
                        if tags && let Some(made) = tags_section(ui, instance, open) {
                            edit = Some(made);
                        }
                    });
                }
                if !shown_any {
                    ui.add_space(8.0);
                    ui.weak(format!("No properties match \"{filter}\"."));
                }
                if instance.class() == ClassName::ScreenGui
                    && instance
                        .property("ScaleMode")
                        .and_then(Value::as_str)
                        .is_some_and(|mode| !mode.eq_ignore_ascii_case("Fixed"))
                {
                    ui.weak(
                        tr("Fit and Scale scale this Screen evenly from DesignWidth × \
                         DesignHeight to the screen. Fit keeps the design's shape, with empty \
                         bars on other screens; Scale fills the whole screen, so things placed \
                         against an edge stay there."),
                    );
                }
                more(ui);
            });
        });
    edit
}

/// Whether the TerrainPath `instance` is a railway: track for its surface.
fn is_track(instance: &Instance) -> bool {
    axcenity_procedural::PathSettings::of(instance)
        .is_some_and(|path| path.surface == axcenity_procedural::paths::Surface::Track)
}

/// A railway's Kind of track tiles (the rail kinds only), after its own
/// settings: one click sets every track setting, in one undo step. Left
/// out while the Roads options show them this frame.
fn track_kinds(ui: &mut egui::Ui, instance: &Instance, playing: bool) -> Option<Edit> {
    use axcenity_procedural::PathPreset;
    if playing || instance.class() != ClassName::TerrainPath {
        return None;
    }
    if !is_track(instance) {
        return None;
    }
    // None for a track laid at a line's own speed: no tile is lit.
    let current = PathPreset::of(instance);
    let pass = ui.ctx().cumulative_pass_nr();
    let shown = ui.data(|data| data.get_temp::<u64>(egui::Id::new(crate::app::KIND_TILES_SHOWN)));
    if shown == Some(pass) {
        return None;
    }
    let mut edit = None;
    crate::widgets::section_label(ui, tr("Kind of track"));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (index, preset) in PathPreset::ALL.into_iter().enumerate() {
            if preset.rail()
                && crate::app::kind_tile(ui, preset, current == Some(preset), true).clicked()
            {
                edit = Some(Edit::TerrainPathPreset(index));
            }
        }
    });
    edit
}

mod curves;
mod files;
mod groups;
mod labels;
mod lengths;
mod many;
mod mechanism;
mod plugin_rows;
mod presets;
mod stairs;
mod values;
#[cfg(test)]
pub use many::shared_names;
pub use many::{count_name, show_many};
pub use plugin_rows::{PluginRows, RowAction, plugin_sections};

pub use files::offer_material_files;
use files::*;
use groups::*;
pub use groups::{is_advanced, is_map, sections};
pub use presets::weather_values as weather_preset_values;
use values::*;
pub(crate) use values::{color_control, enum_items};

/// The types an attribute can be, by name, with the value a new one starts at.
/// Makes the value a new attribute of one type starts at.
type NewValue = fn() -> Value;

pub const ATTRIBUTE_TYPES: [(&str, NewValue); 9] = [
    ("Boolean", || Value::Bool(false)),
    ("Number", || Value::Number(0.0)),
    ("String", || Value::String(String::new())),
    ("Vector3", || Value::Vector3(Vector3::default())),
    ("Vector2", || Value::Vector2(Vector2::default())),
    ("Color", || Value::Color3(Color3::new(1.0, 1.0, 1.0))),
    ("Span2", || Value::UDim2(UDim2::default())),
    ("Transform", || Value::CFrame(CFrame::IDENTITY)),
    ("EnumItem", || {
        Value::EnumItem(EnumItem {
            enum_name: "Material".to_owned(),
            item: "Plastic".to_owned(),
        })
    }),
];

/// The Attributes section: each attribute with its control and a button
/// that removes it, then a row that adds one by name and type.
fn attributes_section(ui: &mut egui::Ui, instance: &Instance, open: Option<bool>) -> Option<Edit> {
    let mut edit = None;
    section(ui, tr_key("Attributes"), open, true, |ui| {
        for (name, value) in instance.attributes() {
            // The ✕ goes by the name, so the value keeps the whole width.
            ui.horizontal(|ui| {
                field_name(ui, name);
                if widgets_remove(ui, &format!("Remove the attribute {name}")) {
                    edit = Some(Edit::Attribute(name.clone(), None));
                }
            });
            ui.push_id(name, |ui| {
                if let Some(value) = value_edit(ui, name, value.clone()) {
                    edit = Some(Edit::Attribute(name.clone(), Some(value)));
                }
            });
            ui.end_row();
        }
        // The half-typed name and the picked type, kept by egui between frames.
        let id = ui.id().with("new attribute");
        let (mut name, mut kind): (String, usize) =
            ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
        field_name(ui, "Add");
        ui.vertical(|ui| {
            let name_box = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text(tr("Name"))
                    .desired_width(f32::INFINITY),
            );
            // Kept inside the column: the + button at the name box's right
            // edge, the type list filling the rest.
            let row = egui::vec2(name_box.rect.width(), ui.spacing().interact_size.y);
            ui.allocate_ui_with_layout(
                row,
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let taken = instance.attribute(&name).is_some();
                    let valid = is_attribute_name(&name) && !taken;
                    let hint = if taken {
                        "It already has an attribute with this name."
                    } else {
                        "Names are 1 to 100 letters, digits and underscores."
                    };
                    let add = ui
                        .add_enabled(valid, egui::Button::new(icons::PLUS))
                        .on_hover_text(tr("Add the attribute"))
                        .on_disabled_hover_text(hint);
                    if add.clicked() {
                        edit = Some(Edit::Attribute(
                            name.clone(),
                            Some(ATTRIBUTE_TYPES[kind].1()),
                        ));
                        name.clear();
                    }
                    egui::ComboBox::from_id_salt(id.with("type"))
                        .width(ui.available_width())
                        .selected_text(ATTRIBUTE_TYPES[kind].0)
                        .show_ui(ui, |ui| {
                            for (index, (label, _)) in ATTRIBUTE_TYPES.iter().enumerate() {
                                ui.selectable_value(&mut kind, index, *label);
                            }
                        });
                },
            );
        });
        ui.data_mut(|data| data.insert_temp(id, (name, kind)));
        ui.end_row();
    });
    edit
}

/// The Tags row: a chip for each tag (click its ✕ to remove it), and a box
/// that adds one on Enter.
fn tags_section(ui: &mut egui::Ui, instance: &Instance, open: Option<bool>) -> Option<Edit> {
    let mut edit = None;
    section(ui, tr_key("Tags"), open, true, |ui| {
        field_name(ui, "Tags");
        ui.vertical(|ui| {
            // No row for chips until there's a tag (an empty row would
            // push the box along).
            if !instance.tags().is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for tag in instance.tags() {
                        let chip = egui::Button::new(format!("{} {tag}  {}", icons::TAG, icons::X))
                            .corner_radius(10.0)
                            .small();
                        if ui.add(chip).tip(format!("Remove the tag {tag}")).clicked() {
                            edit = Some(Edit::RemoveTag(tag.clone()));
                        }
                    }
                });
            }
            let id = ui.id().with("new tag");
            let mut text: String = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
            let response = ui.add(
                egui::TextEdit::singleline(&mut text)
                    .hint_text(tr("Add a tag"))
                    .desired_width(f32::INFINITY),
            );
            let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let tag = text.trim();
            if entered && !tag.is_empty() {
                edit = Some(Edit::AddTag(tag.to_owned()));
                text.clear();
            }
            ui.data_mut(|data| data.insert_temp(id, text));
        });
        ui.end_row();
    });
    edit
}

/// A small ✕ button. True when clicked.
fn widgets_remove(ui: &mut egui::Ui, tooltip: &str) -> bool {
    ui.small_button(icons::X).tip(tooltip).clicked()
}

/// An ObjectValue's `Value`: a dropdown of every Instance in the Workspace
/// and ReplicatedStorage by its full name, and None. Returns the new
/// target, if one was picked.
fn object_control(
    ui: &mut egui::Ui,
    world: &World,
    owner: InstanceId,
    name: &str,
    target: Option<InstanceId>,
) -> Option<Option<InstanceId>> {
    let target = target.filter(|&target| world.contains(target));
    let current = target
        .and_then(|target| world.full_name(target))
        .unwrap_or_else(|| "None".to_owned());
    let mut picked = None;
    // Keyed by the property too: an object with two (a gear's Joint0 and
    // Joint1) needs two lists.
    egui::ComboBox::from_id_salt(("object value", owner, name))
        .selected_text(current)
        .truncate()
        .show_ui(ui, |ui| {
            if ui.selectable_label(target.is_none(), tr("None")).clicked() {
                picked = Some(None);
            }
            let places = [
                world.workspace(),
                world.replicated_storage(),
                world.server_storage(),
            ];
            for id in places
                .into_iter()
                .flat_map(|place| world.descendants(place))
            {
                if id == owner {
                    continue;
                }
                let name = world.full_name(id).unwrap_or_default();
                if ui.selectable_label(target == Some(id), name).clicked() {
                    picked = Some(Some(id));
                }
            }
        });
    picked.filter(|&picked| picked != target)
}

/// A collapsible group with a two-column grid of names and controls.
/// `open` forces it open (while filtering) or leaves it as it was (`None`);
/// with `shown` false nothing is drawn.
fn section(
    ui: &mut egui::Ui,
    title: &str,
    open: Option<bool>,
    shown: bool,
    rows: impl FnOnce(&mut egui::Ui),
) {
    if !shown {
        return;
    }
    section_titled(ui, title, tr(title), true, open, rows);
}

/// A section's preset dropdown in its header: what it's called now
/// ("Custom" when its values match none) and the edit a pick makes.
pub(crate) struct PresetHeader {
    pub current: &'static str,
    pub choices: Vec<(&'static str, &'static str)>,
    pub pick: Box<dyn Fn(&'static str) -> Option<Edit>>,
}

/// The preset dropdown `instance`'s sections have in their headers.
fn preset_header(instance: &Instance) -> impl Fn(&str) -> Option<PresetHeader> + '_ {
    move |title| presets::header(instance, title)
}

/// [`section`] with an optional preset dropdown at its header's right
/// (`header` gives it for `title`). The rows draw their own forms.
fn section_with_header(
    ui: &mut egui::Ui,
    title: &str,
    open: Option<bool>,
    header: impl Fn(&str) -> Option<PresetHeader>,
    resets: Vec<(&'static str, Value)>,
    rows: impl FnOnce(&mut egui::Ui),
) {
    let picked = std::cell::RefCell::new(None);
    let mut built = crate::widgets::section(section_icon(title), tr(title))
        .id_salt(title)
        .default_open(true)
        .forced(open);
    let preset = header(title);
    let width = preset.as_ref().map_or(0.0, |_| 120.0) + if resets.is_empty() { 0.0 } else { 26.0 };
    if width > 0.0 {
        let picked = &picked;
        built = built.header_extra(width, move |ui| {
            // Drawn right to left: the preset's dropdown, then ↺ before it.
            if let Some(preset) = preset {
                preset_dropdown(ui, preset, picked);
            }
            if !resets.is_empty() {
                let tooltip = tr_args(
                    "Reset this section: sets its {count} changed settings back to how they start",
                    &[("count", &resets.len())],
                );
                if crate::widgets::reset_button(ui, &tooltip) {
                    *picked.borrow_mut() = Some(Edit::Properties {
                        label: "Reset Section",
                        values: resets,
                        whole: true,
                    });
                }
            }
        });
    }
    built.show(ui, rows);
    if let Some(made) = picked.into_inner() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(preset_pick_id(), Some(made)));
    }
}

/// A section header's preset dropdown; a pick goes in `picked`.
fn preset_dropdown(
    ui: &mut egui::Ui,
    preset: PresetHeader,
    picked: &std::cell::RefCell<Option<Edit>>,
) {
    let id = ui.id().with(("preset", preset.current));
    egui::ComboBox::from_id_salt(id)
            .selected_text(egui::RichText::new(tr(preset.current)).small())
            .width(110.0)
            .show_ui(ui, |ui| {
                for (choice, about) in &preset.choices {
                    if ui
                        .selectable_label(preset.current == *choice, tr(choice))
                        .on_hover_text(tr(about))
                        .clicked()
                        && preset.current != *choice
                    {
                        *picked.borrow_mut() = (preset.pick)(choice);
                    }
                }
            })
            .response
            .on_hover_text(tr(
                "A preset sets this section's settings together. Change any of them and it says Custom.",
            ));
}

/// The property drawn on the same row as `name`, if any: a range's high
/// end or a particle's end-of-life value, which has no row of its own.
fn row_partner(class: ClassName, name: &str) -> Option<&'static str> {
    values::range_pair(class, name)
        .map(|pair| pair.high)
        .or_else(|| values::life_end(class, name))
}

/// The edit ↺ makes for `resets`: one property set back, or several (a
/// range's two ends) as one step.
fn reset_edit(mut resets: Vec<(&'static str, Value)>) -> Edit {
    if resets.len() == 1 {
        let (name, value) = resets.remove(0);
        Edit::Property(name, value)
    } else {
        Edit::Properties {
            label: "Reset",
            values: resets,
            whole: true,
        }
    }
}

/// Where a preset picked in a section's header waits for the panel to
/// hand it on (the header is drawn inside the section's own closure).
fn preset_pick_id() -> egui::Id {
    egui::Id::new("properties preset picked")
}

/// Draws every section and Advanced fold open in `ctx` from now on, for
/// the panel gallery's pictures (`scripts/panel-gallery/`).
#[cfg(test)]
pub(crate) fn open_every_section(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(every_section_open_id(), true));
}

/// Whether [`open_every_section`] was called for `ctx`.
fn every_section_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(every_section_open_id()))
        .unwrap_or(false)
}

fn every_section_open_id() -> egui::Id {
    egui::Id::new("properties every section open")
}

/// The fold at the end of a section with its rare settings: "Advanced
/// (N)", saying how many differ from their defaults, closed until opened
/// (open while filtering).
fn advanced_fold(
    ui: &mut egui::Ui,
    title: &str,
    count: usize,
    changed: usize,
    open: Option<bool>,
    rows: impl FnOnce(&mut egui::Ui),
) {
    let palette = theme::palette(ui.ctx());
    let header = match changed {
        0 => tr_args("Advanced ({count})", &[("count", &count)]),
        changed => tr_args(
            "Advanced ({count}) · {changed} changed",
            &[("count", &count), ("changed", &changed)],
        ),
    };
    ui.add_space(2.0);
    egui::CollapsingHeader::new(egui::RichText::new(header).small().color(palette.text_weak))
        .id_salt((title, "advanced"))
        .default_open(false)
        .open(open)
        .show_unindented(ui, |ui| {
            crate::responsive::form(ui, (title, "advanced"), rows);
        });
}

/// [`section`] with a header that can say more than its `title` (which
/// keeps its open state), and closed at first unless `default_open`.
fn section_titled(
    ui: &mut egui::Ui,
    title: &str,
    header: &str,
    default_open: bool,
    open: Option<bool>,
    rows: impl FnOnce(&mut egui::Ui),
) {
    // Every section's names take the same width (from the panel's), so the
    // fields line up from one section to the next. In a narrow panel the
    // values go under their names instead.
    crate::widgets::section(section_icon(title), header)
        .id_salt(title)
        .default_open(default_open)
        .forced(open)
        .show(ui, |ui| crate::responsive::form(ui, title, rows));
}

/// A probe's Bake row: the file its bake was saved to (or that it has
/// none yet), and a button that bakes every probe in the world, as Bake
/// Probes on the ribbon does. Not during Play.
fn probe_bake_row(ui: &mut egui::Ui, bake: &str, playing: bool) -> Option<Edit> {
    let mut edit = None;
    ui.vertical(|ui| {
        let file = std::path::Path::new(bake)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(bake);
        if bake.is_empty() {
            ui.weak(tr("Not baked yet"));
        } else {
            ui.label(file).tip(bake);
        }
        if ui
            .add_enabled(
                !playing,
                egui::Button::new(theme::with_icon(icons::PACKAGE, tr("Bake Probes"))),
            )
            .tip(tr(
                "Bake every light probe volume and reflection probe in the world, as Bake \
                 Probes on the ribbon does.",
            ))
            .clicked()
        {
            edit = Some(Edit::BakeProbes);
        }
    });
    edit
}

/// The icon a section titled `title` has in its header.
fn section_icon(title: &str) -> &'static str {
    match title {
        "Data" => icons::IDENTIFICATION_CARD,
        "Appearance" => icons::PALETTE,
        "Behavior" => icons::GEAR,
        "Physics" => icons::ATOM,
        "Part" => icons::CUBE,
        "Surface" => icons::IMAGE,
        "Map Settings" => icons::SLIDERS,
        "Terrain" => icons::MOUNTAINS,
        "Tiling" => icons::GRID_FOUR,
        "Auto Material" => icons::MAGIC_WAND,
        "UI" | "Layout" => icons::LAYOUT,
        "Look" => icons::PALETTE,
        "Text" => icons::TEXT_T,
        "Interaction" | "Click" => icons::CURSOR_CLICK,
        "Driving" => icons::CAR,
        "Steering" => icons::STEERING_WHEEL,
        "While Driven" => icons::GAUGE,
        "Seat" => icons::ARMCHAIR,
        "Movement" => icons::PERSON_SIMPLE_WALK,
        "Jumping" => icons::ARROW_FAT_UP,
        "Crouch and Swim" => icons::SWIMMING_POOL,
        "Climbing" => icons::LADDER,
        "Camera" => icons::VIDEO_CAMERA,
        "Mover" => icons::ARROWS_OUT_CARDINAL,
        "Wheel" => icons::TIRE,
        "Suspension" => icons::ARROWS_DOWN_UP,
        "Mechanism" => icons::DOOR_OPEN,
        "Use" => icons::HAND_POINTING,
        "Audio" => icons::SPEAKER_HIGH,
        "Shadows" => icons::SUN,
        "Time of Day" => icons::CLOCK,
        "Sky" => icons::CLOUD_SUN,
        "Fog" => icons::CLOUD_FOG,
        "Atmosphere" => icons::SUN_HORIZON,
        "Clouds" => icons::CLOUD,
        "Weather" => icons::CLOUD_RAIN,
        "Outlines" => icons::PEN_NIB,
        "Wind" => icons::WIND,
        "Decals" => icons::STICKER,
        "Streaming" => icons::BROADCAST,
        "Pivot" => icons::CROSSHAIR,
        "Acoustics" => icons::SPEAKER_HIGH,
        "Footsteps" => icons::FOOTPRINTS,
        "Weather Sounds" => icons::CLOUD_RAIN,
        "Probe" => icons::LIGHTBULB_FILAMENT,
        "Gear" => icons::GEAR_SIX,
        "Height Fog" => icons::CLOUD_FOG,
        "Snow" => icons::SNOWFLAKE,
        "Weathering" => icons::PAINT_ROLLER,
        "Season" | "Season Weather" => icons::CALENDAR,
        "Foliage" | "Leaves" => icons::LEAF,
        "Climate" => icons::GLOBE_HEMISPHERE_WEST,
        "Drives" => icons::FLOW_ARROW,
        "Temperature" => icons::THERMOMETER,
        "Snow and Melt" => icons::CLOUD_SNOW,
        "Now" => icons::PULSE,
        "Other" => icons::LIST_DASHES,
        "Color Correction" => icons::SWATCHES,
        "Lens" => icons::APERTURE,
        "Graphics Volume" => icons::BOUNDING_BOX,
        "Weather Volume" => icons::UMBRELLA,
        "Water" => icons::WAVES,
        "Waves" | "Swell" => icons::WAVE_SINE,
        "Floating" => icons::LIFEBUOY,
        "Emitter" => icons::SPARKLE,
        "Particles" => icons::CIRCLES_THREE,
        "Forces" => icons::WIND,
        "Collisions" => icons::ARROW_ARC_RIGHT,
        "Flipbook" => icons::FILM_STRIP,
        "Glow" => icons::SUN_DIM,
        "Joint" => icons::LINK,
        "Limits" => icons::ARROWS_IN_LINE_HORIZONTAL,
        "Motor" | "Slide Motor" | "Turn Motor" => icons::ENGINE,
        "Muscle" => icons::HAND_GRABBING,
        "Spring" => icons::SPIRAL,
        "Winch" => icons::ANCHOR,
        "Display" => icons::EYE,
        "Spawn" => icons::FLAG,
        "Health" => icons::HEART,
        "Fall Damage" => icons::ARROW_FAT_LINES_DOWN,
        "Prompt" => icons::HAND_TAP,
        "Effect" => icons::APERTURE,
        "Post-processing" => icons::SPARKLE,
        "Exposure" => icons::APERTURE,
        "Tone & Bloom" => icons::SPARKLE,
        "Light" => icons::LIGHTBULB,
        // The building tools' sections (`labels.rs`).
        "Walls" | "Wall" => icons::WALL,
        "Opening" | "Door" => icons::DOOR,
        "Play" => icons::PLAY,
        "Glass" => icons::FRAME_CORNERS,
        "Floor" => icons::SQUARE,
        "Ceiling" => icons::SQUARE_HALF,
        "Stairs" => icons::STAIRS,
        "Steps" => icons::RULER,
        "Railing" => icons::COLUMNS,
        "Roof" => icons::HOUSE_LINE,
        "Placement" => icons::MAP_PIN,
        "Shape" => icons::SHAPES,
        "Point" => icons::BEZIER_CURVE,
        "Hole" => icons::CIRCLE_DASHED,
        "Extrude" => icons::ARROW_FAT_LINE_UP,
        "Sweep" => icons::PATH,
        "Revolve" => icons::ARROWS_CLOCKWISE,
        "Loft" => icons::STACK,
        "Pattern" => icons::DOTS_NINE,
        "Hollow" => icons::CUBE_TRANSPARENT,
        "Attributes" => icons::LIST_BULLETS,
        "Tags" => icons::TAG,
        ADVANCED => icons::SLIDERS_HORIZONTAL,
        // A plugin's rows (`plugin_rows.rs`).
        plugin if plugin.starts_with("plugin:") => icons::PUZZLE_PIECE,
        _ => icons::DOTS_THREE_OUTLINE,
    }
}

/// A property's name in the left column, after its Keep pin when it was
/// edited during Play (`pin` says whether it's kept). Returns the pin's new
/// state when it was clicked.
fn field_name_with_pin(
    ui: &mut egui::Ui,
    class: ClassName,
    section: &str,
    name: &str,
    pin: Option<bool>,
) -> Option<bool> {
    let Some(kept) = pin else {
        described_name(ui, class, section, name);
        return None;
    };
    let mut clicked = None;
    let tooltip = if kept {
        "Kept: Stop copies this value into the world you're editing, as one undo step. \
         Click to let it go at Stop."
    } else {
        "Changed during Play. Click to keep this value after Stop."
    };
    crate::widgets::row_name(
        ui,
        false,
        |ui| described_name(ui, class, section, name),
        |ui| {
            if crate::widgets::icon_button(ui, icons::PUSH_PIN, tooltip, kept).clicked() {
                clicked = Some(!kept);
            }
        },
    );
    clicked
}

/// What `instance` starts with, what ↺ sets each property back to: its
/// class's defaults, with what a new project sets where `instance` is one
/// of the project's own (a service such as Lighting, or the sky's Clouds
/// and Atmosphere in Lighting), so a new project's Lighting reads as
/// unchanged and ↺ puts Auto Exposure back on, not off (Paul 2026-12-25:
/// "go back to normal").
pub(crate) fn normal_values(world: &World, instance: &Instance) -> HashMap<&'static str, Value> {
    let mut values: HashMap<&'static str, Value> =
        instance.class().default_properties().into_iter().collect();
    let parent = instance.parent();
    let service = parent == Some(world.root());
    let in_lighting = parent == Some(world.lighting());
    if service || in_lighting {
        for (name, value) in axcenity_project::new_project_values(instance.class(), in_lighting) {
            values.insert(name, value.clone());
        }
    }
    values
}

/// [`normal_values`]' value for one property, if it has one.
pub(crate) fn normal_value(world: &World, instance: &Instance, name: &str) -> Option<Value> {
    normal_values(world, instance).remove(name)
}

/// Whether a property holding `default` gets ↺ when it's changed: not one
/// that points at another Instance, which the game or a picker sets.
fn resettable(default: &Value) -> bool {
    !matches!(default, Value::Instance(_))
}

/// A changed property's name, marked as changed, with a ↺ after it that
/// sets it back to its class's default (one undo step, like any edit).
/// Returns whether ↺ was clicked.
pub(crate) fn field_name_with_reset(
    ui: &mut egui::Ui,
    class: ClassName,
    section: &str,
    name: &str,
    default: &Value,
) -> bool {
    let mut clicked = false;
    let tooltip = match default_text(default) {
        Some(text) => format!("Changed. Click to reset it to the default, {text}."),
        None => "Changed. Click to reset it to the default.".to_owned(),
    };
    crate::widgets::row_name(
        ui,
        true,
        |ui| described_name(ui, class, section, name),
        |ui| clicked = crate::widgets::reset_button(ui, &tooltip),
    );
    clicked
}

/// A default short enough to say in a tooltip.
pub(crate) fn default_text(value: &Value) -> Option<String> {
    let number = |n: f64| {
        let text = format!("{n:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    match value {
        Value::Bool(on) => Some(if *on { "on" } else { "off" }.to_owned()),
        Value::Number(n) => Some(number(*n)),
        Value::String(text) if text.is_empty() => Some("empty".to_owned()),
        Value::String(text) if text.chars().count() <= 24 => Some(format!("\"{text}\"")),
        Value::Vector3(v) => Some(format!(
            "{}, {}, {}",
            number(f64::from(v.x)),
            number(f64::from(v.y)),
            number(f64::from(v.z))
        )),
        Value::EnumItem(item) => Some(item.item.clone()),
        _ => None,
    }
}

/// An overridden property's name in a placed prefab copy: bold, with a ↺
/// after it that sets it back to the prefab's value, and Apply to prefab on
/// a right-click.
fn override_name(ui: &mut egui::Ui, name: &str) -> Option<Edit> {
    let mut edit = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let palette = theme::palette(ui.ctx());
        let label = ui
            .add(
                egui::Label::new(
                    egui::RichText::new(name)
                        .strong()
                        .color(palette.text_strong),
                )
                .truncate()
                .sense(egui::Sense::click()),
            )
            .tip(tr(
                "Overridden: this copy sets it differently from its prefab. Right-click to \
                 apply it to the prefab.",
            ));
        label.context_menu(|ui| {
            if ui
                .button(theme::with_icon(
                    icons::UPLOAD_SIMPLE,
                    tr("Apply to prefab"),
                ))
                .clicked()
            {
                edit = Some(Edit::ApplyOverride(name.to_owned()));
            }
        });
        if crate::widgets::reset_button(ui, tr("Revert to the prefab's value")) {
            edit = Some(Edit::RevertOverride(name.to_owned()));
        }
    });
    edit
}

/// A property's name, in the left column.
fn field_name(ui: &mut egui::Ui, name: &str) {
    let palette = theme::palette(ui.ctx());
    ui.add(egui::Label::new(egui::RichText::new(name).color(palette.text_secondary)).truncate());
}

/// A property's name, as [`field_name`], that says on hover what the
/// property does: the same description scripts' autocomplete and the API
/// reference give it (`axcenity_script::property_description`), looked up
/// only while hovered.
pub(crate) fn described_name(ui: &mut egui::Ui, class: ClassName, section: &str, name: &str) {
    let palette = theme::palette(ui.ctx());
    // Every setting goes by a plain name: the building tools' own
    // (`labels.rs`), or the code name in spaced Title Case without its
    // section's word (inspector overhaul). The code name scripts use is in
    // the hover.
    let plain = shown_name(class, section, name);
    let label = ui.add(
        egui::Label::new(egui::RichText::new(&plain).color(palette.text_secondary))
            .truncate()
            .show_tooltip_when_elided(false),
    );
    let about = description(class, name);
    let renamed = plain != name;
    if label.hovered() && (about.is_some() || renamed) {
        label.on_hover_ui(|ui| {
            ui.set_max_width(320.0);
            ui.strong(&plain);
            if let Some(about) = about {
                ui.label(about);
            }
            if renamed {
                ui.label(
                    egui::RichText::new(tr_args("In scripts: {name}", &[("name", &name)]))
                        .small()
                        .color(palette.text_weak),
                );
            }
        });
    }
}

/// The name `class`'s `name` is shown by in `section`: its plain name from
/// `labels.rs` (translated), one of [`groups::plain_label`]'s, or the code
/// name as spaced Title Case without the section's word.
pub fn shown_name(class: ClassName, section: &str, name: &str) -> String {
    if let Some(plain) = labels::label(class, name).or_else(|| groups::plain_label(class, name)) {
        return tr(plain).to_owned();
    }
    axcenity_editor_kit::label_text::humanize(name, section)
}

/// Whether the filter's text matches `class`'s `name`, by its code name or
/// the plain name Properties shows it by.
pub fn name_matches(class: ClassName, name: &str, filter: &str) -> bool {
    matches_filter(name, filter)
        || labels::label(class, name)
            .or_else(|| groups::plain_label(class, name))
            .is_some_and(|plain| matches_filter(plain, filter) || matches_filter(tr(plain), filter))
}

/// What `class`'s `name` does, for its hover: the Data rows' own words, or
/// the script API's description of the property.
pub fn description(class: ClassName, name: &str) -> Option<&'static str> {
    match name {
        "Name" => Some(
            "What it's called, in the Explorer and in scripts (workspace.Door). Names don't \
             have to be unique.",
        ),
        "ClassName" => Some("What kind of object it is. It can't be changed."),
        _ => axcenity_script::property_description(class, name),
    }
}

/// Types `text` into the Properties filter, as universal search does to go
/// straight to a property (`app/search.rs`). Every selection shares it.
pub fn set_filter(ctx: &egui::Context, text: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("properties filter"), text.to_owned()));
}

/// Whether a property `name` (or a section titled `name`) matches what's
/// typed in the filter: letters in order, ignoring case and spaces, so
/// "walk speed" finds WalkSpeed.
pub fn matches_filter(name: &str, filter: &str) -> bool {
    let squash = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    squash(name).contains(&squash(filter))
}

/// A note above the properties, such as during Play.
fn notice(ui: &mut egui::Ui, icon: &str, text: &str) {
    let palette = theme::palette(ui.ctx());
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new(icon).color(palette.text_weak));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(text)
                            .size(theme::type_scale::SMALL)
                            .color(palette.text_secondary),
                    )
                    .wrap(),
                );
            });
        });
    ui.add_space(4.0);
}

/// The line at the top of Properties during Play: it says that the game
/// is running (so what the panel shows is the game, and what can't change
/// until Stop), with a Stop button beside it. A click is picked up by
/// [`take_stop`].
pub(crate) fn play_notice(ui: &mut egui::Ui, text: &str) {
    let palette = theme::palette(ui.ctx());
    let mut stop = false;
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0_f32, palette.warning))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(icons::PLAY).color(palette.warning));
                ui.label(
                    egui::RichText::new(tr("You're playing"))
                        .strong()
                        .color(palette.text_strong),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    stop = ui
                        .button(theme::with_icon(icons::STOP, tr("Stop")))
                        .on_hover_text(tr("Stop the game and go back to editing."))
                        .clicked();
                });
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .size(theme::type_scale::SMALL)
                        .color(palette.text_secondary),
                )
                .wrap(),
            );
        });
    ui.add_space(4.0);
    if stop {
        ui.ctx()
            .data_mut(|data| data.insert_temp(egui::Id::new(STOP_ASKED), true));
    }
}

/// Where [`play_notice`] keeps a click on Stop until [`take_stop`].
const STOP_ASKED: &str = "properties play notice stop";

/// Whether Stop was clicked on [`play_notice`] since the last call.
pub fn take_stop(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| data.remove_temp::<bool>(egui::Id::new(STOP_ASKED)))
        .unwrap_or(false)
}

/// Rows for the properties of `instance` named in `names` (those it has),
/// drawn as Properties draws them (a name that says on hover what it does,
/// ↺ back to the default, and the same controls), in a form keyed by
/// `salt`. A start and end pair whose curve is set is greyed out, as in
/// Properties. Returns the edit made this frame. The Effect tab's module
/// stack draws an emitter's modules with it (roadmap R17.3).
pub fn property_rows(
    ui: &mut egui::Ui,
    instance: &Instance,
    assets: &Assets,
    names: &[&'static str],
    salt: &str,
) -> Option<Edit> {
    let class = instance.class();
    let defaults: HashMap<&str, Value> = class.default_properties().into_iter().collect();
    let locked = instance.property("Locked") == Some(&Value::Bool(true));
    let mut edit = None;
    crate::responsive::form(ui, salt, |ui| {
        for &name in names {
            let Some(value) = instance.property(name).cloned() else {
                continue;
            };
            match defaults
                .get(name)
                .filter(|default| resettable(default) && **default != value)
            {
                Some(default) if !locked => {
                    if field_name_with_reset(ui, class, "", name, default) {
                        edit = Some(Edit::Property(name, default.clone()));
                    }
                }
                _ => described_name(ui, class, "", name),
            }
            let replaced = class == ClassName::ParticleEmitter
                && groups::replacing_curve(name)
                    .and_then(|curve| instance.property(curve))
                    .is_some_and(|curve| match curve {
                        Value::NumberSequence(sequence) => !sequence.is_empty(),
                        Value::ColorSequence(sequence) => !sequence.is_empty(),
                        _ => false,
                    });
            let enabled = (!locked || name == "Locked") && !replaced;
            let made = ui
                .add_enabled_ui(enabled, |ui| match value {
                    Value::Instance(_) | Value::PhysicalProperties(_) => {
                        ui.weak(tr("(in Properties)"));
                        None
                    }
                    value => value_control(ui, class, name, value, assets),
                })
                .inner;
            if made.is_some() {
                edit = made;
            }
            ui.end_row();
        }
    });
    edit
}

/// The slider for a WeatherVolume's `Snow` or `Wetness`: the share of the
/// world's it has inside, from 0 (none) through 1 (as outside) to 2.
fn weather_share_control(ui: &mut egui::Ui, name: &str, mut share: f64) -> Option<f64> {
    // `Edits`, not `Always`, which writes the value back every frame.
    axcenity_editor_kit::numeric::slider(ui, name, &mut share, 0.0..=2.0, "")
        .changed()
        .then_some(share)
}

/// A computer Fighter's Skill: a slider from Easy (0) to Hard (1).
fn skill_control(ui: &mut egui::Ui, name: &str, mut skill: f64) -> Option<f64> {
    ui.horizontal(|ui| {
        ui.weak(tr("Easy"));
        let changed =
            axcenity_editor_kit::numeric::slider(ui, name, &mut skill, 0.0..=1.0, "").changed();
        ui.weak(tr("Hard"));
        changed.then_some(skill)
    })
    .inner
}

/// Draws the control for one property of a `class` and returns the edit
/// if the user changed it this frame.
fn value_control(
    ui: &mut egui::Ui,
    class: ClassName,
    name: &'static str,
    value: Value,
    assets: &Assets,
) -> Option<Edit> {
    match value {
        // A WeatherVolume's shares go up to 2 (a Weather's own Wetness
        // stops at 1).
        Value::Number(share)
            if class == ClassName::WeatherVolume && matches!(name, "Snow" | "Wetness") =>
        {
            weather_share_control(ui, name, share)
                .map(|share| Edit::Property(name, Value::Number(share)))
        }
        Value::Number(skill) if class == ClassName::Fighter && name == "Skill" => {
            skill_control(ui, name, skill).map(|skill| Edit::Property(name, Value::Number(skill)))
        }
        // A door's leaves, by what they make rather than a count.
        Value::Number(leaves) if class == ClassName::PlanOpening && name == "Leaves" => {
            let current = leaves.round().clamp(0.0, 2.0) as u8;
            choice_control(ui, name, current, &[0, 1, 2], |leaves| match leaves {
                0 => tr("Open doorway"),
                1 => tr("Single door"),
                _ => tr("Double door"),
            })
            .map(|leaves| Edit::Property(name, Value::Number(f64::from(leaves))))
        }
        Value::String(path) if is_map(name) => map_control(ui, name, &path, assets),
        Value::String(path) if name == "SoundId" => sound_control(ui, &path, assets),
        Value::String(path) if name == "LinkMesh" => link_mesh_control(ui, &path, assets),
        Value::String(path) if name == "Image" => image_control(ui, &path),
        Value::String(path) if name == "StateMachine" => controller_control(ui, &path, assets),
        Value::String(path) if name == "Clip" => clip_control(ui, &path, assets),
        Value::String(path)
            if (class == ClassName::PlanRoof
                && matches!(
                    name,
                    "Brackets" | "GableAccent" | "DownspoutHeadModel" | "DownspoutStrapModel"
                ))
                || (class == ClassName::PlanDownspout && name == "HeadModel")
                || (class == ClassName::PlanOpening
                    && matches!(
                        name,
                        "Model" | "Shutters" | "HandleModel" | "DeadboltModel" | "KickplateModel"
                    )) =>
        {
            model_control(ui, name, &path, assets)
        }
        Value::String(path) if name == "BehaviorTree" => behavior_tree_control(ui, &path),
        Value::String(path) if name == "SourceFile" => source_file_control(ui, &path),
        Value::String(path) if name == "SkyImage" => sky_control(ui, &path, assets),
        Value::String(path) if matches!(name, "LookupTable" | "Palette") => {
            grading_control(ui, name, &path, assets)
        }
        // A model named by its asset ID shows the file it names.
        Value::String(mesh_id) if name == "MeshId" && is_asset_reference(&mesh_id) => {
            let shown = assets
                .asset_path(&mesh_id)
                .unwrap_or_else(|| format!("(no file has the ID {mesh_id})"));
            let hover =
                format!("{mesh_id}\n(the model's asset ID: it follows the file when it moves)");
            ui.add_enabled(false, egui::TextEdit::singleline(&mut shown.as_str()))
                .on_disabled_hover_text(hover);
            None
        }
        // Picked by the editor; the Terrain Studio says where it is.
        Value::String(path) if name == "DataFolder" => {
            ui.label(if path.is_empty() {
                "(chosen on save)"
            } else {
                path.as_str()
            })
            .tip(tr(
                "Where this terrain's heights and paint are saved, in the project.",
            ));
            None
        }
        // A platform's length in units means nothing to a beginner (the
        // metro walk, 2026-12-30: "400.0"): its metres beside it.
        Value::Number(units) if name == "PlatformLength" && lengths::is_length(class, name) => ui
            .horizontal(|ui| {
                let edit = length_edit(ui, name, Value::Number(units));
                if axcenity_editor_kit::lengths::shown() == axcenity_core::units::LengthUnit::Units
                {
                    let metres = axcenity_core::units::format_length(
                        units,
                        axcenity_core::units::LengthUnit::Metres,
                    );
                    ui.label(
                        egui::RichText::new(format!("≈ {metres}"))
                            .small()
                            .color(theme::palette(ui.ctx()).text_weak),
                    )
                    .on_hover_text(tr("A unit is 0.35 m."));
                }
                edit
            })
            .inner
            .map(|value| Edit::Property(name, value)),
        value if lengths::is_length(class, name) => {
            length_edit(ui, name, value).map(|value| Edit::Property(name, value))
        }
        value => value_edit(ui, name, value).map(|value| Edit::Property(name, value)),
    }
}

#[cfg(test)]
mod tests;

/// A coin (a part with a Pickup) says what it is, with a button to its
/// settings; a Counter whose goal can never be reached says why
/// (`pickups::needs_a_number`: every coin at once, while coins come back).
fn collect_rows(
    ui: &mut egui::Ui,
    world: &World,
    assets: &Assets,
    id: InstanceId,
    edit: &mut Option<Edit>,
) {
    let Some(instance) = world.get(id) else {
        return;
    };
    // A moving platform's part: what it does, and how fast and how long
    // it waits, here on the part (the obstacle course walk, 2026-12-31).
    let mover = instance
        .children()
        .iter()
        .copied()
        .find(|&c| world.get(c).map(|c| c.class()) == Some(ClassName::MovingPlatform));
    if instance.class().is_base_part()
        && let Some(mover) = mover.and_then(|m| world.get(m).map(|i| (m, i)))
    {
        ui.label(tr(
            "A moving platform: during Play it goes to its see-through End and back, carrying \
             whoever stands on it. Drag the End in the Scene to change where it goes.",
        ));
        let (mover, settings) = mover;
        if let Some(Edit::Property(name, value)) =
            property_rows(ui, settings, assets, &["Speed", "Wait"], "moving platform")
        {
            *edit = Some(Edit::PropertyOf(mover, name, value));
        }
        let end = axcenity_gameplay::moving_platform::end_of(world, mover);
        ui.horizontal_wrapped(|ui| {
            if let Some(end) = end
                && ui
                    .button(theme::with_icon(icons::CROSSHAIR, tr("Select its End")))
                    .tip(tr(
                        "Select the see-through End, to drag it where the platform goes.",
                    ))
                    .clicked()
            {
                *edit = Some(Edit::Select(end));
            }
            if ui
                .button(theme::with_icon(
                    icons::ARROWS_LEFT_RIGHT,
                    tr("Platform settings"),
                ))
                .tip(tr("Select its MovingPlatform: all of its settings."))
                .clicked()
            {
                *edit = Some(Edit::Select(mover));
            }
        });
    }
    // A moving platform's End: whose it is.
    let platform = axcenity_gameplay::moving_platform::moving_platforms(world)
        .into_iter()
        .filter(|&m| axcenity_gameplay::moving_platform::end_of(world, m) == Some(id))
        .find_map(|m| axcenity_gameplay::moving_platform::platform_of(world, m));
    if let Some(platform) = platform {
        ui.label(tr(
            "A moving platform's End: the platform goes here and back during Play. It's hidden \
             in the game.",
        ));
        if ui
            .button(theme::with_icon(
                icons::ARROWS_LEFT_RIGHT,
                tr("Select its platform"),
            ))
            .clicked()
        {
            *edit = Some(Edit::Select(platform));
        }
    }
    if instance.class().is_base_part()
        && let Some(&pickup) = instance
            .children()
            .iter()
            .find(|&&c| world.get(c).map(|c| c.class()) == Some(ClassName::Pickup))
    {
        ui.label(tr("Players collect this by walking into it during Play."));
        if ui
            .button(theme::with_icon(icons::COIN, tr("Coin settings")))
            .tip(tr(
                "Select its Pickup: what collecting it adds, and when it comes back.",
            ))
            .clicked()
        {
            *edit = Some(Edit::Select(pickup));
        }
    }
    if instance.class() == ClassName::Counter
        && axcenity_gameplay::pickups::needs_a_number(world, id)
    {
        let palette = theme::palette(ui.ctx());
        ui.label(
            egui::RichText::new(tr(
                "Some coins come back after they're collected, so they're never all gone at \
                 once: set Goal to A number.",
            ))
            .color(palette.warning),
        );
    }
    if instance.class() == ClassName::Counter {
        let deciding = axcenity_gameplay::game_result::game_results(world)
            .into_iter()
            .find(|&result| item_of(world, result, "WinWhen") == "CounterGoal");
        if let Some(result) = deciding {
            ui.label(tr("Reaching the goal wins the game (Win or Lose)."));
            if ui
                .button(theme::with_icon(icons::TROPHY, tr("Win or Lose settings")))
                .tip(tr(
                    "Select the Win or Lose that ends the game at this goal.",
                ))
                .clicked()
            {
                *edit = Some(Edit::Select(result));
            }
        }
    }
    if instance.class() == ClassName::GameResult {
        result_rows(ui, world, id, edit);
    }
}

fn item_of<'a>(world: &'a World, id: InstanceId, name: &str) -> &'a str {
    match world.get(id).and_then(|i| i.property(name)) {
        Some(Value::EnumItem(item)) => &item.item,
        _ => "",
    }
}

/// Win or Lose says what it wins by: the Counter whose goal ends the game
/// (with a button to it), or what's missing.
fn result_rows(ui: &mut egui::Ui, world: &World, id: InstanceId, edit: &mut Option<Edit>) {
    let palette = theme::palette(ui.ctx());
    let warn = |ui: &mut egui::Ui, words: &str| {
        ui.label(egui::RichText::new(words).color(palette.warning));
    };
    match item_of(world, id, "WinWhen") {
        "CounterGoal" => {
            let counter = world.all_of(ClassName::Counter).next();
            match counter {
                Some(counter) => {
                    ui.label(tr("A player wins by reaching the Counter's goal."));
                    if ui
                        .button(theme::with_icon(icons::HASH, tr("Counter settings")))
                        .tip(tr("Select the Counter: what it counts and its goal."))
                        .clicked()
                    {
                        *edit = Some(Edit::Select(counter));
                    }
                }
                None => warn(
                    ui,
                    tr("There's no Counter yet: insert a Coin, which adds one."),
                ),
            }
        }
        "TouchPart" => {
            let part = world
                .get(id)
                .and_then(|i| i.property("WinPart"))
                .and_then(Value::as_instance)
                .filter(|&part| world.contains(part));
            if part.is_none() {
                warn(
                    ui,
                    tr("Pick the part a player touches to win (a finish line) in Part to Touch."),
                );
            }
        }
        "KnockOutEnemies" => {
            let enemy = world
                .all_of(ClassName::Fighter)
                .any(|fighter| item_of(world, fighter, "ControlledBy") == "Computer");
            if !enemy {
                warn(
                    ui,
                    tr("There's no Enemy Fighter yet: insert one in Characters."),
                );
            }
        }
        _ => {}
    }
}
