//! Right-click on grass in the Scene View: Remove grass here and Thin
//! grass here, which pick the Terrain Studio's Grass brush in its Thin
//! mode and thin the grass under the click with it, so dragging goes on
//! with the same brush (`app/terrain/grass.rs`). A plain left click on a
//! terrain's grass opens the same menu, saying why the grass can't be
//! picked blade by blade (the plant walk, 2026-12-29: a grass layer is
//! what people click in a forest).

use axcenity_core::{ClassName, InstanceId, World};
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::{Screen, Viewport};

/// A pick from the grass menu: the terrain, where on it, and whether to
/// take all of the grass away there or thin it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassPick {
    pub terrain: InstanceId,
    pub point: Vec3,
    pub remove: bool,
}

/// Whether `terrain` grows any grass (has a GrassLayer).
fn grows_grass(world: &World, terrain: InstanceId) -> bool {
    world.get(terrain).is_some_and(|t| {
        t.children()
            .iter()
            .any(|&c| world.get(c).map(|i| i.class()) == Some(ClassName::GrassLayer))
    })
}

/// A plant lower than this, in units, is the floor the grass grows in.
const FLOOR_COVER: f32 = 1.0;

/// Whether `plant` is low floor cover (leaf litter, moss, a grass clump).
fn floor_cover(
    world: &World,
    assets: &axcenity_assets::Assets,
    plant: &axcenity_scene::PlantRef,
) -> bool {
    axcenity_scene::plant_box(world, assets, plant)
        .is_some_and(|b| b.y_axis.truncate().length() < FLOOR_COVER)
}

impl Viewport {
    /// A right click (not a drag, which looks round) on a terrain that
    /// grows grass opens the grass menu, and so does a plain left click
    /// that selected such a terrain (`clicked`, with no plant or part in
    /// front); returns the pick on the frame it's made. Gives way to a
    /// selected light's Point at Here.
    pub(super) fn grass_menu(
        &mut self,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        assets: &axcenity_assets::Assets,
        clicked: Option<&super::Clicked>,
    ) -> Option<GrassPick> {
        let left = clicked
            .filter(|click| {
                click.scattered.is_none() && !click.modifiers.shift && !click.modifiers.command
            })
            .and_then(|click| match &click.plant {
                // A forest's floor is covered in low plants (leaf litter,
                // moss) the grass grows among: a click on one selects it
                // and offers the grass there too (the forest walk).
                Some(plant) => {
                    floor_cover(world, assets, plant).then_some((plant.terrain, click.at?))
                }
                None => Some((click.part?, click.at?)),
            })
            .filter(|(part, _)| {
                world.get(*part).map(|i| i.class()) == Some(ClassName::Terrain)
                    && grows_grass(world, *part)
            });
        let mut opened = false;
        if let Some(at) = left {
            self.grass_menu_at = Some(at);
            self.grass_menu_left = true;
            opened = true;
        } else if response.secondary_clicked() {
            self.grass_menu_left = false;
            self.grass_menu_at = None;
            if self.light_aim_at.is_none()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let ray = screen.ray(pointer);
                self.grass_menu_at = axcenity_scene::pick_hit(world, ray, None)
                    .filter(|hit| {
                        world.get(hit.part).map(|i| i.class()) == Some(ClassName::Terrain)
                            && grows_grass(world, hit.part)
                    })
                    .map(|hit| (hit.part, ray.at(hit.distance)));
                opened = self.grass_menu_at.is_some();
            }
        }
        let (terrain, point) = self.grass_menu_at?;
        let left = self.grass_menu_left;
        let mut picked = None;
        let open = egui::Popup::menu(response)
            .open_memory(if opened {
                Some(egui::SetOpenCommand::Bool(true))
            } else {
                None
            })
            .at_pointer_fixed()
            .width(260.0)
            .show(|ui| {
                if left {
                    ui.label(
                        egui::RichText::new(tr(
                            "Grass grows here as a layer, so it isn't picked blade by \
                            blade. Thin it or take it away where you clicked:",
                        ))
                        .small(),
                    );
                }
                for (remove, name, tip) in [
                    (
                        true,
                        tr("Remove grass here"),
                        tr(
                            "Take all the grass away under the brush, and keep the Grass \
                            brush so you can drag over more.",
                        ),
                    ),
                    (
                        false,
                        tr("Thin grass here"),
                        tr(
                            "Leave only some of the grass under the brush, and keep the \
                            Grass brush so you can drag over more.",
                        ),
                    ),
                ] {
                    if ui.button(name).on_hover_text(tip).clicked() {
                        picked = Some(GrassPick {
                            terrain,
                            point,
                            remove,
                        });
                        ui.close();
                    }
                }
            })
            .is_some();
        if picked.is_some() || !open {
            self.grass_menu_at = None;
        }
        picked
    }
}
