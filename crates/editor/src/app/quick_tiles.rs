//! Rows of picture tiles in the Floor Plan panel (Paul's 2026-12-25 ask:
//! the Trim row should show the most used materials or a basic set, and
//! the walls should share that menu instead of a dropdown). Each row shows
//! a few tiles: what the project already uses most for that row, then a
//! basic set, the current choice outlined; its last tile, More, opens the
//! whole list under the row. The Trim, Door and Floor rows
//! (`plan_materials.rs`, `floor_plan_panel.rs`), the Walls row
//! (`wall_finishes.rs`) and the roof's Covering row (`roof_coverings.rs`)
//! all use it, so they read the same.

use std::collections::HashMap;

use axcenity_core::{Color3, Value, World};
use axcenity_procedural::floor_plan::{RoofCovering, WallFinish};
use eframe::egui;

use super::EditorApp;
use super::architectural_materials;
use super::material_picker::{TILE, TilePicture, picture_tile, sentence_case};
use crate::theme::icons;
use crate::widgets::Tip;

/// How many of the project's most used materials a row puts first.
pub(super) const MOST_USED: usize = 3;
/// The space between tiles, in points.
const GAP: f32 = 6.0;

/// One tile of a row: what it picks, its name, its hover and its picture.
#[derive(Clone, Debug)]
pub(super) struct QuickTile<K> {
    pub key: K,
    pub name: String,
    pub hover: String,
    pub picture: TilePicture,
}

/// What a click on a row asked for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Clicked<K> {
    Pick(K),
    /// The More tile: open the whole list under the row, or close it.
    More,
}

/// How wide a row's tiles are, `width` points across: as many as fit at
/// [`TILE`] or wider, sharing it evenly.
fn tile_width(width: f32) -> f32 {
    let columns = ((width + GAP) / (TILE + GAP)).floor().max(1.0);
    ((width - GAP * (columns - 1.0)) / columns)
        .floor()
        .max(TILE)
}

/// Draws `tiles` side by side, wrapping, the one whose key is `current`
/// outlined; then, when `more` is `Some(open)`, a More tile (Done while
/// the whole list is open). Gives what was clicked.
pub(super) fn tile_row<K: Clone + PartialEq>(
    ui: &mut egui::Ui,
    tiles: &[QuickTile<K>],
    current: Option<&K>,
    more: Option<bool>,
) -> Option<Clicked<K>> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
        let width = tile_width(ui.available_width());
        for tile in tiles {
            let chosen = current == Some(&tile.key);
            let response = picture_tile(ui, &tile.name, tile.picture, width, chosen, false)
                .on_hover_text(format!("{}\n{}", tile.name, tile.hover));
            if response.clicked() {
                clicked = Some(Clicked::Pick(tile.key.clone()));
            }
        }
        if let Some(open) = more {
            let (icon, name, tip) = if open {
                (icons::CARET_UP, "Done", "Close the whole list.")
            } else {
                (
                    icons::DOTS_THREE,
                    "More",
                    "Every material there is, with a search, to pick from.",
                )
            };
            if picture_tile(ui, name, TilePicture::Icon(icon), width, open, false)
                .tip(tip)
                .clicked()
            {
                clicked = Some(Clicked::More);
            }
        }
    });
    clicked
}

/// Whether a row's whole list is open, kept in egui's memory by `salt`.
pub(super) fn is_open(ctx: &egui::Context, salt: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_id(salt)).unwrap_or(false))
}

/// Opens or closes a row's whole list.
pub(super) fn set_open(ctx: &egui::Context, salt: &str, open: bool) {
    ctx.data_mut(|d| d.insert_temp(open_id(salt), open));
}

fn open_id(salt: &str) -> egui::Id {
    egui::Id::new(("quick tiles open", salt))
}

/// The material files `key` names across the world, most used first (by
/// how many instances name each; ties by name), `count` at most.
pub(super) fn most_used(world: &World, key: &str, count: usize) -> Vec<String> {
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for id in world.descendants(world.root()) {
        if let Some(Value::String(path)) = world.get(id).and_then(|i| i.property(key))
            && path.ends_with(".material.json")
        {
            *uses.entry(path.as_str()).or_default() += 1;
        }
    }
    let mut ranked: Vec<(&str, usize)> = uses.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(count)
        .map(|(path, _)| path.to_owned())
        .collect()
}

/// The paint colour `color` as a tile's swatch.
pub(super) fn swatch(color: Color3) -> TilePicture {
    let [r, g, b] = [color.r, color.g, color.b].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
    TilePicture::Swatch(egui::Color32::from_rgb(r, g, b))
}

impl EditorApp {
    /// The tile for the material file `path`: an architectural material's,
    /// a wall finish's or a roof covering's own picture and words, else the
    /// project file's name and its picture once the Assets panel has read
    /// it.
    pub(super) fn file_tile<K>(&mut self, ctx: &egui::Context, path: &str, key: K) -> QuickTile<K> {
        if let Some(entry) = architectural_materials::LIBRARY
            .iter()
            .find(|entry| entry.material_file() == path)
        {
            return library_tile(ctx, entry, key);
        }
        if let Some(finish) =
            WallFinish::looks().find(|finish| finish.material_file().as_deref() == Some(path))
        {
            return finish_tile(ctx, finish, key);
        }
        if let Some(covering) = RoofCovering::ALL
            .into_iter()
            .find(|covering| covering.material_file().as_deref() == Some(path))
        {
            return covering_tile(ctx, covering, key);
        }
        let picture = self
            .asset_browser
            .materials(ctx)
            .into_iter()
            .find(|pick| pick.entry.path == path)
            .and_then(|pick| pick.thumbnail.as_ref().map(egui::TextureHandle::id))
            .map_or(TilePicture::Blank, TilePicture::Texture);
        QuickTile {
            key,
            name: crate::asset_browser::display_name(path),
            hover: path.to_owned(),
            picture,
        }
    }
}

/// An architectural material's tile.
pub(super) fn library_tile<K>(
    ctx: &egui::Context,
    entry: &'static architectural_materials::Entry,
    key: K,
) -> QuickTile<K> {
    QuickTile {
        key,
        name: entry.name.to_owned(),
        hover: entry.tip.to_owned(),
        picture: architectural_materials::thumbnail(ctx, entry)
            .map_or(TilePicture::Blank, |t| TilePicture::Texture(t.id())),
    }
}

/// A wall finish's tile.
pub(super) fn finish_tile<K>(ctx: &egui::Context, finish: WallFinish, key: K) -> QuickTile<K> {
    QuickTile {
        key,
        name: finish.label().to_owned(),
        hover: finish.tip().to_owned(),
        picture: super::wall_finishes::thumbnail(ctx, finish)
            .map_or(TilePicture::Blank, |t| TilePicture::Texture(t.id())),
    }
}

/// A roof covering's tile.
pub(super) fn covering_tile<K>(
    ctx: &egui::Context,
    covering: RoofCovering,
    key: K,
) -> QuickTile<K> {
    let (name, hover) = super::roof_coverings::words(covering);
    QuickTile {
        key,
        name: sentence_case(name),
        hover: hover.to_owned(),
        picture: super::roof_coverings::thumbnail(ctx, covering)
            .map_or(TilePicture::Swatch(egui::Color32::from_gray(150)), |t| {
                TilePicture::Texture(t.id())
            }),
    }
}

/// `first` then `rest`, each key once, in that order.
pub(super) fn first_then<K: PartialEq>(first: Vec<K>, rest: Vec<K>) -> Vec<K> {
    let mut all = first;
    for key in rest {
        if !all.contains(&key) {
            all.push(key);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_used_files_come_first_and_each_once() {
        let mut world = World::new();
        let workspace = world.workspace();
        for path in [
            "b.material.json",
            "a.material.json",
            "b.material.json",
            "not a file",
        ] {
            let part = world.create(axcenity_core::ClassName::Part).unwrap();
            let _ = world.set_property(part, "MaterialVariant", Value::String(path.into()));
            let _ = world.set_parent(part, Some(workspace));
        }
        assert_eq!(
            most_used(&world, "MaterialVariant", 3),
            ["b.material.json", "a.material.json"]
        );
        assert_eq!(most_used(&world, "MaterialVariant", 1), ["b.material.json"]);
        assert_eq!(
            first_then(vec![2, 1], vec![1, 3, 2, 4]),
            [2, 1, 3, 4],
            "the basic set leaves out what's already first"
        );
    }
}
