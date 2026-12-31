//! The Place panel's Furniture group: the project's own prefabs and
//! models (what its Assets panel lists from its `assets` folder, not the
//! global assets nor the editor's built-in props), each section a folder
//! they're in. Armed, a piece's ghost goes where a click will put it: on
//! the floor under the mouse, turned back against a wall near it and flush
//! (`back_to_wall.rs`, as a drop from the Assets panel), or hung on the
//! wall under the mouse; in the open it faces the camera. `,` and `.` turn
//! it 15° more. A model that has a prefab of the same name is listed once,
//! as the prefab.
//!
//! The engine's starter furniture (`asset_libraries::starter_furniture`,
//! an asset library every project lists) is listed with them, in the same
//! sections. A starter piece is copied into the project when it's armed,
//! as any library asset is when it's used (`EditorApp::use_global_asset`),
//! so its ghost and what's placed are the project's own from then on.

use std::collections::BTreeSet;
use std::sync::Mutex;

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, World};
use axcenity_locale::tr;
use axcenity_project::Prefabs;
use axcenity_render::glam::Vec3;

use super::back_to_wall::{self, Body};
use super::place_browser::{Category, Item, Pose, yaw_facing};
use super::*;
use crate::asset_browser::{AssetEntry, AssetKind, PREFAB_SUFFIX, display_name, is_effect};
use crate::viewport::ghost::{Scratch, Verdict};

/// The start of a Furniture piece's id; the rest is its asset's path.
const PREFIX: &str = "asset:";

/// The asset path of the Furniture piece `piece`.
pub(in crate::app) fn path_of(piece: &str) -> Option<&str> {
    piece.strip_prefix(PREFIX)
}

/// `text` kept for the rest of the run, once. The panel's pieces are
/// named by `&'static str` (the built-in ones are constants), so a
/// project's piece names are kept here: one copy of each name ever listed.
fn kept(text: &str) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(&have) = kept.get(text) {
        return have;
    }
    // Leaked on purpose: a name stays listed while the editor runs.
    let text: &'static str = Box::leak(text.to_owned().into_boxed_str());
    kept.insert(text);
    text
}

/// The section a project asset is listed under: the folder it's in
/// (`kitchen` for `assets/prefabs/fixtures/kitchen/Sink.prefab.json`),
/// its first letter a capital and its dashes spaces (`living-room` is
/// Living room).
fn section_of(path: &str) -> String {
    let folder = path
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder)
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .replace(['-', '_'], " ");
    let mut letters = folder.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// A piece's file name as words, as a tile's label: `KitchenBaseCabinet90`
/// is "Kitchen base cabinet 90". A word in capitals (`TV`) stays as it is.
pub(in crate::app) fn label_of(path: &str) -> String {
    let name = display_name(path);
    let mut words: Vec<String> = Vec::new();
    let mut previous: Option<char> = None;
    for c in name.chars() {
        let starts = match previous {
            None => true,
            Some(p) => {
                (c.is_uppercase() && p.is_lowercase())
                    || (c.is_ascii_digit() && p.is_alphabetic())
                    || (c.is_alphabetic() && p.is_ascii_digit())
            }
        };
        if c == ' ' || c == '_' || c == '-' {
            previous = None;
            continue;
        }
        match words.last_mut() {
            Some(word) if !starts => word.push(c),
            _ => words.push(c.to_string()),
        }
        previous = Some(c);
    }
    words
        .iter()
        .enumerate()
        .map(|(i, word)| {
            let capitals = word.chars().filter(|c| c.is_uppercase()).count();
            if i == 0 || capitals > 1 {
                word.clone()
            } else {
                word.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The file name without its folder and kind: what a prefab and its
/// model share.
fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let name = name.strip_suffix(PREFAB_SUFFIX).unwrap_or(&name);
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_owned()
}

/// The Furniture pieces among a project's own `files`, by section and
/// name.
pub(in crate::app) fn furniture(files: &[AssetEntry]) -> Vec<Item> {
    let prefabs: BTreeSet<String> = files
        .iter()
        .filter(|entry| entry.kind == AssetKind::Prefab && !is_effect(&entry.path))
        .map(|entry| stem(&entry.path))
        .collect();
    let mut listed: Vec<Item> = files
        .iter()
        .filter(|entry| match entry.kind {
            AssetKind::Prefab => !is_effect(&entry.path),
            AssetKind::Model => !prefabs.contains(&stem(&entry.path)),
            _ => false,
        })
        .map(|entry| Item {
            piece: kept(&format!("{PREFIX}{}", entry.path)),
            category: Category::Furniture,
            section: kept(&section_of(&entry.path)),
            label: kept(&label_of(&entry.path)),
            about: kept(&entry.path),
            plan: None,
            part: None,
            light: None,
            vehicle: None,
        })
        .collect();
    listed.sort_by(|a, b| {
        (a.section.to_lowercase(), a.label.to_lowercase())
            .cmp(&(b.section.to_lowercase(), b.label.to_lowercase()))
    });
    listed
}

/// `ids` moved as a whole so the middle of their box's bottom is at the
/// origin: how a Furniture piece stands in its own space.
fn stand_at_origin(world: &mut World, ids: &[InstanceId]) {
    if let Some((min, max)) = super::assets::bounds(world, ids) {
        let foot = Vec3::new((min.x + max.x) / 2.0, min.y, (min.z + max.z) / 2.0);
        super::assets::shift(world, ids, -foot);
    }
}

/// Whether `path` is a prefab's (else it's a model's).
fn is_prefab(path: &str) -> bool {
    path.to_lowercase().ends_with(PREFAB_SUFFIX)
}

/// The project's prefab or model at `path` made in `world`'s Workspace
/// from the project in `folder`, standing at the origin; a model's
/// MeshPart shows `mesh`.
fn make_furniture(
    world: &mut World,
    assets: &Assets,
    folder: &std::path::Path,
    path: &str,
    mesh: String,
) -> Result<Vec<InstanceId>, String> {
    let workspace = world.workspace();
    let ids = if is_prefab(path) {
        Prefabs::in_folder(folder)
            .instantiate(path, world, workspace)
            .map_err(|err| err.to_string())?
    } else {
        let model = assets
            .model_blocking(path)
            .ok_or_else(|| "its model couldn't be loaded".to_owned())?;
        let id = world
            .create(ClassName::MeshPart)
            .map_err(|err| err.to_string())?;
        for (property, value) in super::files::mesh_part_properties(mesh, &model) {
            let _ = world.set_property(id, property, value);
        }
        let _ = world.set_name(id, display_name(path));
        let _ = world.set_parent(id, Some(workspace));
        // A lamp lights up (`bulbs.rs`), its ghost too.
        super::bulbs::light_its_bulb(world, id, &model);
        vec![id]
    };
    if ids.is_empty() {
        return Err("it has nothing in it".to_owned());
    }
    stand_at_origin(world, &ids);
    Ok(ids)
}

/// An armed Furniture piece's own space, made once: its parts' boxes
/// standing at the origin and its `FrontTurn`, radians.
#[derive(Clone, Debug)]
pub(in crate::app) struct Standing {
    pub(in crate::app) body: Body,
    pub(in crate::app) front: f32,
}

impl EditorApp {
    /// The Furniture list again, when the project's assets have changed
    /// since it was made.
    pub(in crate::app) fn refresh_furniture(&mut self) {
        self.asset_browser.poll();
        let generation = self.asset_browser.generation();
        if self.place.furniture_generation == Some(generation) {
            return;
        }
        self.place.furniture_generation = Some(generation);
        let (mut files, ..) = self.asset_browser.project_assets();
        if let Some(starter) = &self.libraries.starter {
            files.extend(self.asset_browser.shared_in(starter));
        }
        self.place.furniture = furniture(&files);
    }

    /// The armed Furniture piece `path`'s ghost look standing at its own
    /// origin, and its own space.
    pub(in crate::app) fn furniture_look(
        &mut self,
        path: &str,
    ) -> Option<(super::place_browser::Look, Standing)> {
        // A starter piece is copied in first (told in Output).
        if !self.asset_browser.is_local(path) && !self.use_global_asset(path) {
            return None;
        }
        let folder = self.project_folder()?;
        let mut scratch = Scratch::of(&World::new(), &[]);
        let ids = match make_furniture(
            &mut scratch.world,
            &self.assets,
            &folder,
            path,
            path.to_owned(),
        ) {
            Ok(ids) => ids,
            Err(err) => {
                self.output
                    .error(format!("Could not place `{path}`: {err}"));
                return None;
            }
        };
        let front = back_to_wall::front_turn(&scratch.world, &ids);
        let body = Body::of(&scratch.world, &ids)?;
        let (_, max) = body.bounds();
        let camera = self.viewport.render_camera();
        let items = scratch.draw_items(&self.assets, camera, &ids);
        (!items.is_empty()).then_some(((items, scratch, max.y), Standing { body, front }))
    }

    /// Where the armed Furniture piece would go with the mouse where it
    /// is, turned `turn` degrees more: on the floor under it, back against
    /// a wall near it, else facing the camera; or hung on the wall under
    /// it. `None` off any surface it can go on.
    pub(in crate::app) fn furniture_pose(&self, standing: &Standing, turn: f64) -> Option<Pose> {
        let ray = self.viewport.pointer_ray?;
        let world = &self.world;
        let hit = axcenity_scene::pick_drawn(world, &self.assets, ray, |_, _| true)?;
        let point = ray.at(hit.distance);
        let turn = (turn as f32).to_radians();
        let mut body = standing.body.clone();
        let grid = back_to_wall::grid_holds(world, Some(hit.part));
        body.rest_at(
            point,
            hit.normal,
            |v| if grid { self.snap.units(v) } else { v },
        );
        let front = standing.front;
        if hit.normal.y >= 0.5 {
            let near = back_to_wall::back_to_wall(
                world,
                &self.assets,
                &mut body,
                Some(hit.part),
                front,
                turn,
            );
            if !near {
                let camera = self.viewport.render_camera().position.as_dvec3();
                let facing = (yaw_facing(camera - body.origin.as_dvec3()) as f32).to_radians();
                // To the nearest step, as a street piece faces the camera.
                let step = (super::place_browser::TURN_STEP as f32).to_radians();
                let facing = (facing / step).round() * step;
                body.turn(front + facing + turn - body.yaw);
            }
        } else if !back_to_wall::hang_on_wall(
            world,
            &self.assets,
            &mut body,
            Some(hit.part),
            point,
            hit.normal,
            front,
            turn,
        ) {
            return None;
        }
        Some(Pose {
            foot: body.origin.as_dvec3(),
            yaw: f64::from(body.yaw.to_degrees()),
            lines_to: None,
            verdict: Verdict::Fits,
        })
    }

    /// The Furniture piece `path` placed standing at `pose`, as one undo
    /// step, selected. False when it couldn't be made.
    pub(in crate::app) fn put_furniture(&mut self, path: &str, pose: &Pose) -> bool {
        let Some(folder) = self.project_folder() else {
            return false;
        };
        let mesh = self.reference_to(path.to_owned());
        let ids = match make_furniture(&mut self.world, &self.assets, &folder, path, mesh) {
            Ok(ids) => ids,
            Err(err) => {
                self.output
                    .error(format!("Could not place `{path}`: {err}"));
                return false;
            }
        };
        // Taken out again, so placing them is one undo step that puts them back.
        for &id in &ids {
            let _ = self.world.set_parent(id, None);
        }
        back_to_wall::move_rigid(
            &mut self.world,
            &ids,
            (pose.yaw as f32).to_radians(),
            pose.foot.as_vec3(),
        );
        let workspace = self.world.workspace();
        self.place_new(workspace, ids, format!("Place {}", display_name(path)));
        true
    }

    /// The Furniture group with nothing in it: how pieces get in, with
    /// the buttons that do it.
    pub(in crate::app) fn no_furniture_yet(&mut self, ui: &mut egui::Ui, can_place: bool) {
        ui.add_space(12.0);
        ui.add(
            egui::Label::new(egui::RichText::new(tr(
                "This project has no furniture of its own yet. Import a model, or save what's \
                 selected as a prefab, and it shows here.",
            )))
            .wrap(),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(can_place, egui::Button::new(tr("Import a model…")))
                .clicked()
            {
                self.import_with_dialog(axcenity_assets::PROJECT_TEXTURES_FOLDER);
            }
            let selected = !self.selection_roots().is_empty();
            if ui
                .add_enabled(
                    can_place && selected,
                    egui::Button::new(tr("Save selection as prefab")),
                )
                .on_disabled_hover_text(tr("Select parts or a Model in the Scene view first."))
                .clicked()
            {
                self.save_prefab();
            }
        });
    }

    /// The Furniture piece `path` dragged from its tile and let go at
    /// `point`: dropped as from the Assets panel.
    pub(in crate::app) fn drop_furniture(&mut self, path: &str, point: Vec3) {
        let kind = if is_prefab(path) {
            AssetKind::Prefab
        } else {
            AssetKind::Model
        };
        let entry = AssetEntry {
            kind,
            path: path.to_owned(),
            name: display_name(path),
        };
        let target = crate::viewport::DropTarget {
            point,
            normal: Vec3::Y,
            part: None,
            ui: None,
            released: true,
        };
        self.drop_asset(&entry, Some(target));
    }
}
