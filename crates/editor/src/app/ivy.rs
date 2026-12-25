//! Insert ▸ Nature ▸ Ivy: grows climbing ivy over the selected parts
//! (walls, a whole floor plan, fences, posts, trunks), from where they meet
//! the ground up over their outside faces (`procedural::ivy`). The recipe
//! (`.axivy`), the model (`.glb`, with its simpler copies) and the leaf
//! maps are written into the project's `assets/ivy/`, and the ivy goes in
//! as one anchored MeshPart, in one step that undoes
//! (`docs/editor/ivy.md`).

use std::path::Path;

use axcenity_mesh_edit::MaterialMaps;
use axcenity_procedural::ivy::{self, IvyLook, IvyRecipe, Surface};
use axcenity_render::glam::Vec3;

use axcenity_locale::{tr, tr_key};

use super::*;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// Where a project keeps its ivy.
pub(crate) const IVY_FOLDER: &str = "assets/ivy";

/// An ivy recipe file's extension.
pub(crate) const IVY_EXTENSION: &str = "axivy";

/// How far out a face must be clear of the selection's other faces to be
/// grown on (a room's inside walls aren't), in units (14 m).
const OPEN_REACH: f32 = 40.0;

/// The ivy's leaf maps (`assets/ivy/textures/`), embedded.
const TEXTURES: [(&str, &[u8]); 4] = [
    (
        "ivy_leaves.png",
        include_bytes!("../../../../assets/ivy/textures/ivy_leaves.png"),
    ),
    (
        "ivy_dead_leaves.png",
        include_bytes!("../../../../assets/ivy/textures/ivy_dead_leaves.png"),
    ),
    (
        "ivy_leaves_normal.jpg",
        include_bytes!("../../../../assets/ivy/textures/ivy_leaves_normal.jpg"),
    ),
    (
        "ivy_leaves_orm.jpg",
        include_bytes!("../../../../assets/ivy/textures/ivy_leaves_orm.jpg"),
    ),
];

/// The kinds of ivy the menu grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum IvyStyle {
    /// A few young stems part way up.
    Young,
    /// A plant that has climbed most of the way.
    Grown,
    /// An old plant blanketing everything, hanging over the edges.
    Overgrown,
    /// Ivy that died: bare stems, a few dry leaves.
    Dead,
}

impl IvyStyle {
    pub(crate) const ALL: [IvyStyle; 4] = [
        IvyStyle::Young,
        IvyStyle::Grown,
        IvyStyle::Overgrown,
        IvyStyle::Dead,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            IvyStyle::Young => tr_key("Young ivy"),
            IvyStyle::Grown => tr_key("Grown ivy"),
            IvyStyle::Overgrown => tr_key("Overgrown ivy"),
            IvyStyle::Dead => tr_key("Dead ivy"),
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            IvyStyle::Young => tr_key(
                "A few young stems climbing part way up the selected walls, fences or trunks.",
            ),
            IvyStyle::Grown => tr_key(
                "Ivy that has climbed most of the way up the selected parts and spread across them.",
            ),
            IvyStyle::Overgrown => tr_key(
                "An old plant covering the selected parts, hanging over their edges and sills.",
            ),
            IvyStyle::Dead => {
                tr_key("Ivy that died on the wall: bare brown stems with a few dry leaves left.")
            }
        }
    }

    /// The recipe it grows, with `seed`.
    pub(crate) fn recipe(self, seed: u32) -> IvyRecipe {
        let base = IvyRecipe {
            seed,
            ..IvyRecipe::default()
        };
        match self {
            IvyStyle::Young => IvyRecipe {
                amount: 0.3,
                density: 1.0,
                leaf_size: 0.85,
                hang: 0.2,
                ..base
            },
            IvyStyle::Grown => IvyRecipe {
                amount: 0.65,
                ..base
            },
            IvyStyle::Overgrown => IvyRecipe {
                amount: 1.0,
                density: 1.6,
                leaf_size: 1.1,
                hang: 0.9,
                ..base
            },
            IvyStyle::Dead => IvyRecipe {
                look: IvyLook::DeadIvy,
                amount: 0.8,
                density: 1.2,
                hang: 0.6,
                ..base
            },
        }
    }
}

/// Insert ▸ Nature's Ivy items; the one picked. `can_grow` is false when
/// nothing is selected (each item then says why it's off).
pub(in crate::app) fn ivy_menu(ui: &mut egui::Ui, can_grow: bool) -> Option<IvyStyle> {
    let mut choice = None;
    crate::widgets::menu_button(ui, Some(icons::LEAF), tr("Ivy on the selection"), |ui| {
        for style in IvyStyle::ALL {
            let button = ui.add_enabled(
                can_grow,
                egui::Button::new(theme::menu_item(ui.ctx(), icons::LEAF, tr(style.name()))),
            );
            if button
                .tip(tr(style.description()))
                .on_disabled_hover_text(tr(
                    "Select the walls, fences, posts or trunks to grow it on first.",
                ))
                .clicked()
            {
                choice = Some(style);
                ui.close();
            }
        }
    });
    choice
}

/// Every triangle, in the world, of the parts in `ids` and under them,
/// leaving out glass and the unseen.
pub(crate) fn world_triangles(
    world: &World,
    assets: &Assets,
    ids: &[InstanceId],
) -> Vec<[Vec3; 3]> {
    let mut parts = Vec::new();
    for &id in ids {
        for part in std::iter::once(id).chain(world.descendants(id)) {
            let Some(instance) = world.get(part) else {
                continue;
            };
            if instance.class().is_base_part()
                && instance.class() != ClassName::Terrain
                && !parts.contains(&part)
            {
                parts.push(part);
            }
        }
    }
    let mut triangles = Vec::new();
    for part in parts {
        let Ok((source, _)) = axcenity_mesh_edit::group_source_with(world, assets, part, |_| None)
        else {
            continue;
        };
        if !source.drawn {
            continue;
        }
        let place = |p: Vec3| source.position + source.rotation * p;
        for triangle in &source.mesh.triangles {
            if let axcenity_mesh_edit::Surface::Outer(look) = triangle.surface
                && source
                    .looks
                    .get(look as usize)
                    .is_some_and(|l| l.material.base_color[3] < 0.6)
            {
                // Glass.
                continue;
            }
            let corners = triangle.corners.map(|i| {
                source
                    .mesh
                    .positions
                    .get(i as usize)
                    .copied()
                    .map_or(Vec3::ZERO, place)
            });
            triangles.push(corners);
        }
    }
    triangles
}

/// What growing gave: the files and where the part goes.
pub(crate) struct Grown {
    pub mesh_id: String,
    /// The part's middle and size, in the world.
    pub position: Vec3,
    pub size: Vec3,
    pub leaves: usize,
    pub triangles: usize,
}

/// The first free `Ivy<N>` name in the project's ivy folder.
fn next_stem(folder: &Path) -> (String, u32) {
    (1..)
        .map(|n| (format!("Ivy{n}"), n))
        .find(|(stem, _)| !folder.join(format!("{stem}.glb")).exists())
        .expect("some number is free")
}

/// Grows `style` over `triangles` (in the world) into the project at
/// `project`. `Ok(None)` when nothing could grow.
pub(crate) fn grow_into_project(
    project: &Path,
    style: IvyStyle,
    triangles: &[[Vec3; 3]],
) -> Result<Option<Grown>, String> {
    let open = Surface::open_faces(triangles, OPEN_REACH);
    if open.is_empty() {
        return Ok(None);
    }
    // Grown about the bottom middle of what it's on, so the numbers stay
    // small however far out in the world it is.
    let (low, high) = open.iter().flatten().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(l, h), &p| (l.min(p), h.max(p)),
    );
    let origin = Vec3::new((low.x + high.x) / 2.0, low.y, (low.z + high.z) / 2.0);
    let local: Vec<[Vec3; 3]> = open.iter().map(|t| t.map(|p| p - origin)).collect();
    let surface = Surface::new(&local);
    let folder = project.join(IVY_FOLDER);
    std::fs::create_dir_all(folder.join("textures")).map_err(|e| e.to_string())?;
    let (stem, number) = next_stem(&folder);
    let recipe = style.recipe(number);
    let grown = ivy::generate(&recipe, &surface);
    let Some((min, max)) = grown.bounds().filter(|_| !grown.is_empty()) else {
        return Ok(None);
    };
    let middle = (min + max) / 2.0;
    for (name, bytes) in TEXTURES {
        let file = folder.join("textures").join(name);
        if !file.exists() {
            std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
        }
    }
    let maps = vec![(
        recipe.look.leaf_material().to_owned(),
        MaterialMaps {
            base_color: Some(format!("textures/{}", recipe.look.leaf_texture())),
            normal: Some(format!("textures/{}", ivy::LEAF_NORMAL_MAP)),
            metal_rough: ivy::leaf_orm_map(recipe.look).map(|m| format!("textures/{m}")),
            occlusion: ivy::leaf_orm_map(recipe.look).map(|m| format!("textures/{m}")),
            ..MaterialMaps::default()
        },
    )];
    let glb = axcenity_mesh_edit::write_objects_glb(&grown.objects(-middle), &maps);
    std::fs::write(folder.join(format!("{stem}.glb")), glb).map_err(|e| e.to_string())?;
    std::fs::write(
        folder.join(format!("{stem}.{IVY_EXTENSION}")),
        recipe.to_json(),
    )
    .map_err(|e| e.to_string())?;
    Ok(Some(Grown {
        mesh_id: format!("{IVY_FOLDER}/{stem}.glb"),
        position: origin + middle,
        size: (max - min).max(Vec3::splat(0.05)),
        leaves: grown.leaves,
        triangles: grown.triangles(),
    }))
}

impl EditorApp {
    /// What Ivy grows on: the selection (or the one selected).
    pub(in crate::app) fn ivy_hosts(&self) -> Vec<InstanceId> {
        if self.selection.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.selection.clone()
        }
    }

    /// Grows `style` over the selected parts and inserts it.
    pub(in crate::app) fn grow_ivy(&mut self, style: IvyStyle) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "Ivy's model is written into the project: save the project first, then grow it \
                 again.",
            );
            return;
        };
        let hosts = self.ivy_hosts();
        let triangles = world_triangles(&self.world, &self.assets, &hosts);
        if triangles.is_empty() {
            self.output.warning(
                "Ivy grows over the selected parts: select the walls, fences, posts or trunks \
                 to grow it on first.",
            );
            return;
        }
        let started = Instant::now();
        let grown = match grow_into_project(&project, style, &triangles) {
            Ok(Some(grown)) => grown,
            Ok(None) => {
                self.output.warning(
                    "No ivy could grow: it starts where an upright face meets the ground, and \
                     the selection has none open to the outside.",
                );
                return;
            }
            Err(err) => {
                self.output
                    .error(format!("Could not write the ivy's files: {err}"));
                return;
            }
        };
        self.output.info(format!(
            "Grew `{}` ({} leaves, {} triangles) in {:.1} s.",
            grown.mesh_id,
            grown.leaves,
            grown.triangles,
            started.elapsed().as_secs_f32()
        ));
        let (p, s) = (grown.position, grown.size);
        self.insert_named(
            Insertable::MeshPart,
            None,
            "Ivy",
            vec![
                ("MeshId", Value::String(grown.mesh_id)),
                ("Size", Value::Vector3(Vector3::new(s.x, s.y, s.z))),
                ("Position", Value::Vector3(Vector3::new(p.x, p.y, p.z))),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
            ],
        );
    }
}

#[cfg(test)]
#[path = "ivy_tests.rs"]
mod tests;
