//! Material files on a floor plan's own pieces (Paul's 2026-12-24
//! materials list): the doors' leaves (`LeafMaterialVariant`, the Doors &
//! Windows step) and the plan's trims round its openings and rooms
//! (`TrimMaterialVariant`, the Finishes step), picked from a row of tiles
//! (`quick_tiles.rs`) or, under More, the shared material picker. The plan
//! draws them as pictured, their grain up the upright pieces and along the
//! ones lying across.

use super::architectural_materials;
use super::material_picker::PickedMaterial;
use super::quick_tiles::{self, Clicked, QuickTile};
use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{Opening, OpeningKind, Plan};

/// What a row's Change… picks: a material file, or back to paint.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Finish {
    File(String),
    Painted,
}

impl EditorApp {
    /// The Door row for the selected doors: what their leaves are made of
    /// and Change…, which opens the material picker under it.
    pub(super) fn door_material_row(&mut self, ui: &mut egui::Ui, chosen: &[Opening]) {
        let doors: Vec<&Opening> = chosen
            .iter()
            .filter(|o| o.kind == OpeningKind::Door)
            .collect();
        let Some(first) = doors.first() else {
            return;
        };
        let same = doors.iter().all(|d| d.leaf_variant == first.leaf_variant);
        let current = same.then(|| first.leaf_variant.clone());
        let row = Row {
            label: "Door",
            salt: "plan door leaves",
            key: "LeafMaterialVariant",
            paint: first.leaf_color,
            basic: &DOOR_BASICS,
            tip: "Pick what the selected doors' leaves are made of: a wood, metal or glass, drawn as pictured with its grain up the door. Painted goes back to their LeafColor; More has every material.",
        };
        if let Some(finish) = material_row(self, ui, &row, current) {
            let ids: Vec<InstanceId> = doors.iter().map(|d| d.id).collect();
            self.set_plan_materials(&ids, "LeafMaterialVariant", "Door", &finish);
        }
    }

    /// The Trim row for `plan`: what its frames, casings, sills,
    /// baseboards and crowns are made of, and Change….
    pub(super) fn trim_material_row(&mut self, ui: &mut egui::Ui, plan: InstanceId) {
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let current = Some(read.settings.trim_variant.clone());
        let row = Row {
            label: "Trim",
            salt: "plan trims",
            key: "TrimMaterialVariant",
            paint: read.settings.trim_color,
            basic: &TRIM_BASICS,
            tip: "Pick what the plan's door and window frames, casings, sills, baseboards and crowns are made of, drawn as pictured with the grain along each piece. Painted goes back to its TrimColor; More has every material.",
        };
        if let Some(finish) = material_row(self, ui, &row, current) {
            self.set_plan_materials(&[plan], "TrimMaterialVariant", "Trim", &finish);
        }
    }

    /// Sets `key` on `ids` to `finish`'s file, or clears it, as one undo
    /// step, and makes the plan again.
    pub(super) fn set_plan_materials(
        &mut self,
        ids: &[InstanceId],
        key: &'static str,
        what: &str,
        finish: &Finish,
    ) {
        let value = match finish {
            Finish::File(path) => {
                self.install_library_file(path);
                path.clone()
            }
            Finish::Painted => String::new(),
        };
        let edits: Vec<(InstanceId, Vec<Edit>)> = ids
            .iter()
            .map(|&id| (id, vec![Edit::Property(key, Value::String(value.clone()))]))
            .collect();
        if edits.is_empty() {
            return;
        }
        let label = match finish {
            Finish::File(path) => format!("{} {what}", PickedMaterial::File(path.clone()).name()),
            Finish::Painted => format!("Painted {what}"),
        };
        self.change_many(Field::Property(key), label, edits);
        self.history.seal();
        self.generate_frame();
    }
}

/// The architectural materials a Trim row offers first: painted white,
/// two woods and black metal.
pub(super) const TRIM_BASICS: [&str; 4] = [
    "painted_satin_wood",
    "stained_oak",
    "dark_walnut",
    "matte_black_metal",
];

/// The materials a Door row offers first.
const DOOR_BASICS: [&str; 5] = [
    "painted_satin_wood",
    "stained_oak",
    "dark_walnut",
    "matte_black_metal",
    "frosted_glass",
];

/// What a material row is for.
pub(super) struct Row<'a> {
    pub label: &'a str,
    /// Keeps this row's More open apart from other rows'.
    pub salt: &'static str,
    /// The property the row sets: its most used files across the project
    /// come first.
    pub key: &'static str,
    /// What Painted draws them in.
    pub paint: Color3,
    /// Stems of the architectural materials offered after the most used.
    pub basic: &'a [&'static str],
    pub tip: &'a str,
}

/// A row: `label` and what it's made of now (`current`: `Some(None)`
/// painted, `None` mixed), then tiles: Painted, what the project uses most
/// for this, a basic set and More, which opens the whole picker under
/// them. Gives what was picked; a built-in material from the picker means
/// paint, since these pieces are wood painted their colour.
pub(super) fn material_row(
    app: &mut EditorApp,
    ui: &mut egui::Ui,
    row: &Row,
    current: Option<Option<String>>,
) -> Option<Finish> {
    let ctx = ui.ctx().clone();
    let open = quick_tiles::is_open(&ctx, row.salt);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.label(row.label).tip(row.tip);
        let name = match &current {
            Some(Some(path)) => PickedMaterial::File(path.clone()).name(),
            Some(None) => "Painted".to_owned(),
            None => "Mixed".to_owned(),
        };
        ui.label(egui::RichText::new(name).strong());
    });
    let basic: Vec<String> = row
        .basic
        .iter()
        .filter_map(|stem| architectural_materials::entry(stem))
        .map(|entry| entry.material_file())
        .collect();
    let mut files = quick_tiles::first_then(
        quick_tiles::most_used(&app.world, row.key, quick_tiles::MOST_USED),
        basic,
    );
    if let Some(Some(path)) = &current
        && !files.contains(path)
    {
        files.insert(0, path.clone());
    }
    let mut tiles = vec![QuickTile {
        key: Finish::Painted,
        name: "Painted".to_owned(),
        hover: "Drawn in their paint color, with no material file.".to_owned(),
        picture: quick_tiles::swatch(row.paint),
    }];
    for path in files {
        tiles.push(app.file_tile(&ctx, &path, Finish::File(path.clone())));
    }
    let chosen = match &current {
        Some(Some(path)) => Some(Finish::File(path.clone())),
        Some(None) => Some(Finish::Painted),
        None => None,
    };
    match quick_tiles::tile_row(ui, &tiles, chosen.as_ref(), Some(open)) {
        Some(Clicked::Pick(finish)) => picked = Some(finish),
        Some(Clicked::More) => quick_tiles::set_open(&ctx, row.salt, !open),
        None => {}
    }
    if open {
        let shown = current.flatten().map(PickedMaterial::File);
        match app.material_picker(ui, row.salt, shown.as_ref(), 300.0) {
            Some(PickedMaterial::File(path)) => picked = Some(Finish::File(path)),
            Some(PickedMaterial::BuiltIn(_)) => picked = Some(Finish::Painted),
            None => {}
        }
    }
    picked
}

impl EditorApp {
    /// Writes `path`'s maps and material file into the project first when
    /// it's one of the architectural materials (a tile can offer one the
    /// project hasn't got yet).
    pub(super) fn install_library_file(&mut self, path: &str) {
        if let Some(entry) = architectural_materials::LIBRARY
            .iter()
            .find(|entry| entry.material_file() == path)
        {
            self.install_architectural_material(entry);
        }
    }
}

/// Opens a row's picker, as its More tile does.
#[cfg(test)]
pub(super) fn open_row(ctx: &egui::Context, salt: &'static str) {
    quick_tiles::set_open(ctx, salt, true);
}
