//! Insert ▸ Nature ▸ Hedge: turns each selected block into a clipped
//! hedge of its size, turned the way it was (`procedural::hedge`). The
//! recipe (`.axhedge`), the model's pieces (`.glb`, with their simpler
//! copies) and the leaf maps are written into the project's
//! `assets/hedges/`, and the block is swapped for a Model of anchored
//! MeshParts, in one step that undoes (`docs/editor/hedges.md`).

use std::path::Path;

use axcenity_mesh_edit::MaterialMaps;
use axcenity_procedural::hedge::{self, HedgeLook, HedgeRecipe};
use axcenity_render::glam::{Vec2, Vec3};

use crate::viewport::road::RoadAction;

use axcenity_locale::{tr, tr_key};

use super::ivy::GrownPiece;
use super::*;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// Where a project keeps its hedges.
pub(crate) const HEDGE_FOLDER: &str = "assets/hedges";

/// A hedge recipe file's extension.
pub(crate) const HEDGE_EXTENSION: &str = "axhedge";

/// The smallest block that makes a hedge, in units (about 20 cm).
const SMALLEST: f32 = 0.6;

pub(crate) use axcenity_procedural::hedge::TEXTURES;

/// The kinds of hedge the menu makes.
pub(crate) fn look_name(look: HedgeLook) -> &'static str {
    match look {
        HedgeLook::Privet => tr_key("Privet hedge"),
        HedgeLook::Boxwood => tr_key("Box hedge"),
        HedgeLook::Yew => tr_key("Yew hedge"),
    }
}

pub(crate) fn look_description(look: HedgeLook) -> &'static str {
    match look {
        HedgeLook::Privet => tr_key("A garden hedge of small glossy oval leaves."),
        HedgeLook::Boxwood => {
            tr_key("A low, tight hedge of tiny round leaves, for bed edges and knot gardens.")
        }
        HedgeLook::Yew => {
            tr_key("A dark, dense hedge of flat needles, for tall formal walls of green.")
        }
    }
}

/// Insert ▸ Nature's Hedge items; the one picked. `from_blocks` when
/// blocks are selected, which each become a hedge (else it's drawn).
pub(in crate::app) fn hedge_menu(ui: &mut egui::Ui, from_blocks: bool) -> Option<HedgeLook> {
    let mut choice = None;
    let how = if from_blocks {
        tr("Each selected block becomes a hedge of its size.")
    } else {
        tr("Click points along the ground to draw it; Enter finishes it.")
    };
    crate::widgets::menu_button(ui, Some(icons::PLANT), tr("Hedge"), |ui| {
        for look in HedgeLook::ALL {
            let button = ui.add(egui::Button::new(theme::menu_item(
                ui.ctx(),
                icons::PLANT,
                tr(look_name(look)),
            )));
            if button
                .tip(format!("{} {how}", tr(look_description(look))))
                .clicked()
            {
                choice = Some(look);
                ui.close();
            }
        }
    });
    choice
}

/// A block a hedge takes the place of: where its middle is, how it's
/// turned (`Orientation`, degrees) and its size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HedgeBox {
    pub position: Vec3,
    pub orientation: Vector3,
    pub size: Vec3,
}

/// The pieces a hedge was made of, ready to insert.
pub(crate) struct Made {
    pub name: String,
    pub pieces: Vec<GrownPiece>,
    pub orientation: Vector3,
    pub sprigs: usize,
    pub triangles: usize,
}

/// The first free `Hedge<N>` name in the project's hedge folder.
fn next_stem(folder: &Path) -> (String, u32) {
    (1..)
        .map(|n| (format!("Hedge{n}"), n))
        .find(|(stem, _)| {
            !folder.join(format!("{stem}.{HEDGE_EXTENSION}")).exists()
                && !folder.join(format!("{stem}_1.glb")).exists()
        })
        .expect("some number is free")
}

/// Makes a `look` hedge filling `place` into the project at `project`.
/// `Ok(None)` when the block is too small for one.
pub(crate) fn make_into_project(
    project: &Path,
    look: HedgeLook,
    place: HedgeBox,
) -> Result<Option<Made>, String> {
    let size = place.size;
    if size.min_element() < SMALLEST {
        return Ok(None);
    }
    let folder = project.join(HEDGE_FOLDER);
    std::fs::create_dir_all(folder.join("textures")).map_err(|e| e.to_string())?;
    let (stem, number) = next_stem(&folder);
    let recipe = HedgeRecipe {
        look,
        seed: number,
        ..HedgeRecipe::default()
    };
    let made = hedge::generate(&recipe, size);
    write_textures(&folder)?;
    let maps = hedge_maps(look);
    // The hedge is made about its foot's middle; the block about its own.
    let rotation = axcenity_scene::rotation_from_orientation(place.orientation);
    let foot = place.position - rotation * Vec3::new(0.0, size.y / 2.0, 0.0);
    let mut pieces = Vec::new();
    for (k, piece) in made.pieces.iter().enumerate() {
        let Some((min, max)) = piece.bounds() else {
            continue;
        };
        let middle = (min + max) / 2.0;
        let file = format!("{stem}_{}.glb", k + 1);
        let glb = axcenity_mesh_edit::write_objects_glb(&piece.objects(look, -middle), &maps);
        std::fs::write(folder.join(&file), glb).map_err(|e| e.to_string())?;
        pieces.push(GrownPiece {
            mesh_id: format!("{HEDGE_FOLDER}/{file}"),
            position: foot + rotation * middle,
            size: (max - min).max(Vec3::splat(0.05)),
        });
    }
    std::fs::write(
        folder.join(format!("{stem}.{HEDGE_EXTENSION}")),
        recipe.to_json(),
    )
    .map_err(|e| e.to_string())?;
    Ok(Some(Made {
        name: stem,
        pieces,
        orientation: place.orientation,
        sprigs: made.sprigs,
        triangles: made.triangles(0),
    }))
}

/// Writes the hedges' maps into the project's hedge `folder`'s
/// `textures/`, those it doesn't have yet.
pub(crate) fn write_textures(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder.join("textures")).map_err(|e| e.to_string())?;
    for (name, bytes) in TEXTURES {
        let file = folder.join("textures").join(name);
        if !file.exists() {
            std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// A `look` hedge's (or topiary's) materials' maps, by material name, as
/// a file in the hedge folder names them.
pub(crate) fn hedge_maps(look: HedgeLook) -> Vec<(String, MaterialMaps)> {
    let at = |name: &str| Some(format!("textures/{name}"));
    let [leaf, leaf_normal, leaf_orm] = look.leaf_maps();
    let [inside, inside_normal, inside_orm] = look.inside_maps();
    let [far, far_normal, far_orm] = look.far_maps();
    vec![
        (
            look.leaf_material(),
            MaterialMaps {
                base_color: at(&leaf),
                normal: at(&leaf_normal),
                metal_rough: at(&leaf_orm),
                occlusion: at(&leaf_orm),
                ..MaterialMaps::default()
            },
        ),
        (
            look.inside_material(),
            MaterialMaps {
                base_color: at(&inside),
                normal: at(&inside_normal),
                metal_rough: at(&inside_orm),
                occlusion: at(&inside_orm),
                ..MaterialMaps::default()
            },
        ),
        // The sides and the hollows: the inside's maps under a darker
        // colour.
        (
            look.side_material(),
            MaterialMaps {
                base_color: at(&inside),
                normal: at(&inside_normal),
                metal_rough: at(&inside_orm),
                occlusion: at(&inside_orm),
                ..MaterialMaps::default()
            },
        ),
        (
            look.far_material(),
            MaterialMaps {
                base_color: at(&far),
                normal: at(&far_normal),
                metal_rough: at(&far_orm),
                occlusion: at(&far_orm),
                ..MaterialMaps::default()
            },
        ),
        (
            look.deep_material(),
            MaterialMaps {
                base_color: at(&inside),
                normal: at(&inside_normal),
                metal_rough: at(&inside_orm),
                occlusion: at(&inside_orm),
                ..MaterialMaps::default()
            },
        ),
    ]
}

impl EditorApp {
    /// The selected blocks a hedge can take the place of.
    pub(in crate::app) fn hedge_hosts(&self) -> Vec<(InstanceId, HedgeBox)> {
        let ids: Vec<InstanceId> = if self.selection.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.selection.clone()
        };
        ids.into_iter()
            .filter_map(|id| {
                let instance = self.world.get(id)?;
                if instance.class() != ClassName::Part {
                    return None;
                }
                let shape = instance.property("Shape").and_then(Value::as_str);
                if shape.is_some_and(|shape| shape != "Block") {
                    return None;
                }
                let vector = |name: &str| instance.property(name).and_then(Value::as_vector3);
                let (position, size) = (vector("Position")?, vector("Size")?);
                Some((
                    id,
                    HedgeBox {
                        position: Vec3::new(position.x, position.y, position.z),
                        orientation: vector("Orientation").unwrap_or(Vector3::new(0.0, 0.0, 0.0)),
                        size: Vec3::new(size.x, size.y, size.z),
                    },
                ))
            })
            .collect()
    }

    /// Turns each selected block into a `look` hedge, in one step.
    pub(in crate::app) fn make_hedges(&mut self, look: HedgeLook) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A hedge's model is written into the project: save the project first, then make \
                 it again.",
            );
            return;
        };
        let hosts = self.hedge_hosts();
        if hosts.is_empty() {
            self.output.warning(
                "A hedge takes the place of a block: insert a block the size of the hedge, \
                 select it, then make the hedge.",
            );
            return;
        }
        let started = Instant::now();
        let before = self.world.clone();
        let mut made_any = Vec::new();
        let (mut sprigs, mut triangles) = (0, 0);
        for (block, place) in hosts {
            let made = match make_into_project(&project, look, place) {
                Ok(Some(made)) => made,
                Ok(None) => {
                    self.output.warning(
                        "A block was too small for a hedge (under 20 cm on a side): left as it is.",
                    );
                    continue;
                }
                Err(err) => {
                    self.output
                        .error(format!("Could not write the hedge's files: {err}"));
                    continue;
                }
            };
            sprigs += made.sprigs;
            triangles += made.triangles;
            // The hedge goes where the block was, under the same parent.
            let parent = self
                .world
                .get(block)
                .and_then(|b| b.parent())
                .unwrap_or_else(|| self.world.workspace());
            let name = crate::tree::unique_name(&self.world, parent, "Hedge");
            let Ok(group) = self.world.create(ClassName::Model) else {
                continue;
            };
            let _ = self.world.set_name(group, &name);
            let _ = self.world.set_parent(group, Some(parent));
            let o = made.orientation;
            for piece in made.pieces {
                let Ok(part) = self.world.create(ClassName::MeshPart) else {
                    continue;
                };
                let _ = self.world.set_name(part, "HedgePiece");
                let (p, s) = (piece.position, piece.size);
                for (property, value) in [
                    ("MeshId", Value::String(piece.mesh_id)),
                    ("Size", Value::Vector3(Vector3::new(s.x, s.y, s.z))),
                    ("Position", Value::Vector3(Vector3::new(p.x, p.y, p.z))),
                    ("Orientation", Value::Vector3(o)),
                    ("Anchored", Value::Bool(true)),
                    ("CanCollide", Value::Bool(false)),
                ] {
                    let _ = self.world.set_property(part, property, value);
                }
                let _ = self.world.set_parent(part, Some(group));
            }
            let _ = self.world.destroy(block);
            made_any.push((group, made.name));
        }
        let Some(&(last, _)) = made_any.last() else {
            return;
        };
        let names: Vec<&str> = made_any.iter().map(|(_, name)| name.as_str()).collect();
        self.output.info(format!(
            "Made {} ({} sprigs, {} triangles up close) in {:.1} s.",
            names.join(", "),
            sprigs,
            triangles,
            started.elapsed().as_secs_f32()
        ));
        let label = if made_any.len() == 1 {
            "Insert Hedge".to_owned()
        } else {
            format!("Insert {} hedges", made_any.len())
        };
        self.history.record_world(&mut self.world, label, before);
        self.history.seal();
        self.select_from_viewport(Some(last));
    }
}

#[cfg(test)]
#[path = "hedge_tests.rs"]
mod tests;

/// How wide the Draw Hedge tool's strip is drawn, in units: a new Hedge's
/// Width.
const DRAWN_WIDTH: f32 = 2.5;

/// Points this near the first (units, from above) close the hedge round.
const CLOSES_WITHIN: f32 = 0.5;

/// How the Draw Hedge tool draws: one stretch at a time, as wide as a
/// new hedge, on the ground, steep or tight as it likes.
pub(in crate::app) fn hedge_drawing() -> crate::viewport::road::RoadDrawing<'static> {
    use crate::viewport::road::{RoadDrawing, RoadLimits};
    use crate::viewport::road_draw::{DrawMode, RoadSnaps};
    RoadDrawing {
        limits: RoadLimits {
            width: DRAWN_WIDTH,
            steepest: f32::MAX,
            tightest: 0.0,
        },
        mode: DrawMode::Line,
        snaps: RoadSnaps {
            roads: false,
            ends: false,
            points: false,
            angles: true,
            parallel: false,
        },
        block: 0.0,
        roads: &[],
        lay_as_you_go: false,
        raise: None,
        carry_on_ends: &[],
        carry_on_words: "",
        track: false,
        shape_leg: None,
    }
}

impl EditorApp {
    /// Insert ▸ Nature ▸ Hedge ▸ `look`: with blocks selected, each becomes
    /// a hedge of its size; else the Draw Hedge tool, to click it along the
    /// ground.
    pub(in crate::app) fn start_hedge(&mut self, look: HedgeLook) {
        if self.hedge_hosts().is_empty() {
            self.toggle_hedge_tool(look);
        } else {
            self.make_hedges(look);
        }
    }

    /// The Draw Hedge tool on (drawing `look`), or off if it already was.
    /// It draws as the Draw Road tool does (`viewport/road.rs`), without
    /// roads to snap to.
    pub(in crate::app) fn toggle_hedge_tool(&mut self, look: HedgeLook) {
        self.viewport.road_tool.stop();
        if self.hedge_tool == Some(look) {
            self.hedge_tool = None;
            return;
        }
        self.put_left_button_tools_away();
        self.utility_line = None;
        self.hedge_tool = Some(look);
        self.output.info(tr(
            "Draw Hedge: click points along the ground; the hedge follows them, full at its \
             corners. Double-click or Enter finishes it, Esc puts the tool away. Turns snap to \
             whole angles (Shift draws freely); type a length for an exact stretch. Backspace \
             takes a point back. Its height, width and look are in Properties afterwards.",
        ));
    }

    /// What the Draw Hedge tool did in the viewport.
    pub(in crate::app) fn hedge_action(&mut self, look: HedgeLook, action: RoadAction) {
        match action {
            RoadAction::Stop => {
                self.hedge_tool = None;
                self.viewport.road_tool.stop();
            }
            RoadAction::Finish(points) => {
                self.draw_hedge(look, &points);
                self.viewport.road_tool.stop();
            }
            RoadAction::Refused(why) => self.toasts.warning(axcenity_locale::tr_args(
                "The next point can't go there. {why}",
                &[("why", &why.text())],
            )),
            _ => {}
        }
    }

    /// A `look` hedge through `points` on the ground (round to the first
    /// again when the last is back at it): a Spline with straight stretches
    /// between its points and a Hedge in it, as one undo step. Selects the
    /// hedge.
    pub(in crate::app) fn draw_hedge(
        &mut self,
        look: HedgeLook,
        points: &[Vec3],
    ) -> Option<InstanceId> {
        if self.playing() || points.len() < 2 {
            return None;
        }
        let mut points = points.to_vec();
        let closes = points.len() > 3
            && points
                .first()
                .zip(points.last())
                .is_some_and(|(a, b)| Vec2::new(a.x - b.x, a.z - b.z).length() < CLOSES_WITHIN);
        if closes {
            points.pop();
        }
        let before = self.world.clone();
        let workspace = self.world.workspace();
        let spline = self.world.create(ClassName::Spline).ok()?;
        let name = tree::unique_name(&self.world, workspace, "Hedge");
        let _ = self.world.set_name(spline, name.clone());
        if closes {
            let _ = self.world.set_property(spline, "Closed", Value::Bool(true));
        }
        let linear = Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "SplineTangentMode".to_owned(),
            item: "Linear".to_owned(),
        });
        for at in &points {
            let point =
                super::splines::new_point(&mut self.world, spline, Vector3::new(at.x, at.y, at.z));
            let _ = self
                .world
                .set_property(point, "TangentMode", linear.clone());
            let _ = self.world.set_parent(point, Some(spline));
        }
        let hedge = self.world.create(ClassName::Hedge).ok()?;
        let _ = self.world.set_name(hedge, "Hedge");
        let _ = self.world.set_property(
            hedge,
            "Look",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "HedgeLook".to_owned(),
                item: look.item().to_owned(),
            }),
        );
        let _ = self
            .world
            .set_property(hedge, "Width", Value::Number(f64::from(DRAWN_WIDTH)));
        let _ = self.world.set_parent(hedge, Some(spline));
        let _ = self.world.set_parent(spline, Some(workspace));
        self.history.record_world(
            &mut self.world,
            format!("Draw {} Hedge", look.name()),
            before,
        );
        self.generate_frame();
        self.select_from_viewport(Some(hedge));
        self.output.info(axcenity_locale::tr_args(
            "Drew {name}. Drag its points to move it; its height, width and look are in \
             Properties.",
            &[("name", &name)],
        ));
        Some(hedge)
    }
}
