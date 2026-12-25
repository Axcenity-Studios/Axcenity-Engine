//! Insert ▸ Nature ▸ Edge weeds: dandelions, plantain, clover and meadow
//! grass along the foot of the selected walls, fences, posts or kerbs,
//! where they meet the ground (`procedural::edge_weeds`). The weeds are
//! the built-in ground plants (`assets/plants/`, written into the project
//! when they aren't there), each an anchored MeshPart in one Model, in one
//! step that undoes (`docs/editor/edge-weeds.md`).

use axcenity_locale::{tr, tr_key};
use axcenity_procedural::edge_weeds::{self, Amount, WEEDS};
use axcenity_procedural::ivy::Surface;

use super::*;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// How far out a face must be clear of the selection's other faces to
/// have weeds at its foot (a room's inside walls don't), in units.
const OPEN_REACH: f32 = 40.0;

pub(crate) fn amount_name(amount: Amount) -> &'static str {
    match amount {
        Amount::Few => tr_key("A few weeds"),
        Amount::Weedy => tr_key("Weedy"),
        Amount::Overgrown => tr_key("Overgrown with weeds"),
    }
}

pub(crate) fn description(amount: Amount) -> &'static str {
    match amount {
        Amount::Few => tr_key("A weed here and there at the foot of the selected parts."),
        Amount::Weedy => tr_key(
            "A broken line of dandelions, plantain, clover and grass along the foot of the \
             selected parts.",
        ),
        Amount::Overgrown => {
            tr_key("A neglected foot: weeds all along the selected parts, two or three deep.")
        }
    }
}

/// Insert ▸ Nature's Edge weeds items; the one picked. `can_grow` is false
/// when nothing is selected.
pub(in crate::app) fn edge_weeds_menu(ui: &mut egui::Ui, can_grow: bool) -> Option<Amount> {
    let mut choice = None;
    crate::widgets::menu_button(
        ui,
        Some(icons::FLOWER),
        tr("Edge weeds on the selection"),
        |ui| {
            for amount in Amount::ALL {
                let button = ui.add_enabled(
                    can_grow,
                    egui::Button::new(theme::menu_item(
                        ui.ctx(),
                        icons::FLOWER,
                        tr(amount_name(amount)),
                    )),
                );
                if button
                    .tip(tr(description(amount)))
                    .on_disabled_hover_text(tr(
                        "Select the walls, fences, posts or kerbs to put weeds along first.",
                    ))
                    .clicked()
                {
                    choice = Some(amount);
                    ui.close();
                }
            }
        },
    );
    choice
}

/// The ground's height under world (`x`, `z`): the highest terrain there.
fn ground_under(world: &World, x: f32, z: f32) -> Option<f32> {
    let root = world.root();
    world
        .descendants(root)
        .into_iter()
        .filter_map(|id| {
            let instance = world.get(id)?;
            let placement = axcenity_terrain::Placement::of(instance)?;
            placement.ground_y(world.terrain(id)?, x, z)
        })
        .reduce(f32::max)
}

impl EditorApp {
    /// What edge weeds grow along: the selection, as for ivy.
    pub(in crate::app) fn edge_weed_hosts(&self) -> Vec<InstanceId> {
        self.ivy_hosts()
    }

    /// Puts `amount` of weeds along the foot of the selected parts.
    pub(in crate::app) fn grow_edge_weeds(&mut self, amount: Amount) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "The weeds' models are written into the project: save the project first, then \
                 add them again.",
            );
            return;
        };
        let hosts = self.edge_weed_hosts();
        let triangles = super::ivy::world_triangles(&self.world, &self.assets, &hosts);
        if triangles.is_empty() {
            self.output.warning(
                "Edge weeds grow along the foot of the selected parts: select the walls, fences, \
                 posts or kerbs first.",
            );
            return;
        }
        let open = Surface::open_faces(&triangles, OPEN_REACH);
        let surface = Surface::new(&open);
        // Each go a different seed, so adding more doesn't repeat the last.
        let seed = self.edge_weeds_seed();
        let placed = edge_weeds::place(&surface, amount, seed, |x, z| {
            ground_under(&self.world, x, z)
        });
        if placed.is_empty() {
            self.output.warning(
                "No weeds could go in: they grow where an upright face meets the ground, and the \
                 selection has none open to the outside.",
            );
            return;
        }
        for weed in &WEEDS {
            if let Err(err) = super::terrain::plants::write_plant(&project, weed.model) {
                self.output
                    .error(format!("Could not write the weed `{}`: {err}", weed.model));
                return;
            }
        }
        let before = self.world.clone();
        let parent = crate::tree::insert_parent(&self.world, None, Insertable::Model);
        let name = crate::tree::unique_name(&self.world, parent, "Edge weeds");
        let Ok(group) = self.world.create(ClassName::Model) else {
            return;
        };
        let _ = self.world.set_name(group, &name);
        let _ = self.world.set_parent(group, Some(parent));
        for weed in &placed {
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let kind = &WEEDS[weed.weed];
            let _ = self.world.set_name(part, kind.name.replace(' ', ""));
            let (p, s) = weed.part_box();
            for (property, value) in [
                ("MeshId", Value::String(kind.model.to_owned())),
                ("Size", Value::Vector3(Vector3::new(s.x, s.y, s.z))),
                ("Position", Value::Vector3(Vector3::new(p.x, p.y, p.z))),
                (
                    "Orientation",
                    Value::Vector3(Vector3::new(0.0, weed.yaw.to_degrees(), 0.0)),
                ),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                ("CastShadow", Value::Bool(true)),
            ] {
                let _ = self.world.set_property(part, property, value);
            }
            let _ = self.world.set_parent(part, Some(group));
        }
        self.output.info(format!(
            "Put {} weeds along the foot of the selection.",
            placed.len()
        ));
        self.history
            .record_world(&mut self.world, format!("Insert {name}"), before);
        self.history.seal();
        self.select_from_viewport(Some(group));
    }

    /// A seed from how many weed models the world already has, so each go
    /// along the same wall places different weeds.
    fn edge_weeds_seed(&self) -> u32 {
        let root = self.world.root();
        let models = self
            .world
            .descendants(root)
            .into_iter()
            .filter(|id| {
                self.world.get(*id).is_some_and(|instance| {
                    instance.class() == ClassName::Model
                        && instance.name().starts_with("Edge weeds")
                })
            })
            .count();
        1 + models as u32
    }
}

#[cfg(test)]
#[path = "edge_weeds_tests.rs"]
mod tests;
