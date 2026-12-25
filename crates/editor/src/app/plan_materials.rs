//! Material files on a floor plan's own pieces (Paul's 2026-12-24
//! materials list): the doors' leaves (`LeafMaterialVariant`, the Doors &
//! Windows step) and the plan's trims round its openings and rooms
//! (`TrimMaterialVariant`, the Finishes step), picked from the shared
//! material picker. The plan draws them as pictured, their grain up the
//! upright pieces and along the ones lying across.

use super::material_picker::PickedMaterial;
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
        let tip = "Pick what the selected doors' leaves are made of: a wood, metal or glass from the picker, drawn as pictured with its grain up the door. Paint goes back to their LeafColor.";
        if let Some(finish) = material_row(self, ui, "Door", "plan door leaves", current, tip) {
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
        let tip = "Pick what the plan's door and window frames, casings, sills, baseboards and crowns are made of, drawn as pictured with the grain along each piece. Paint goes back to its TrimColor.";
        if let Some(finish) = material_row(self, ui, "Trim", "plan trims", current, tip) {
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
            Finish::File(path) => path.clone(),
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

/// A row: `label`, what it's made of now (`current`: `Some(None)` painted,
/// `None` mixed), Paint when it's a material file, and Change…, which opens
/// the picker under it. Gives what was picked; a built-in material there
/// means paint, since these pieces are wood painted their colour.
pub(super) fn material_row(
    app: &mut EditorApp,
    ui: &mut egui::Ui,
    label: &str,
    salt: &'static str,
    current: Option<Option<String>>,
    tip: &str,
) -> Option<Finish> {
    let open_id = egui::Id::new(("plan material row open", salt));
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.label(label);
        let name = match &current {
            Some(Some(path)) => PickedMaterial::File(path.clone()).name(),
            Some(None) => "Painted".to_owned(),
            None => "Mixed".to_owned(),
        };
        ui.label(egui::RichText::new(name).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = if open { "Done" } else { "Change…" };
            if ui.selectable_label(open, button).tip(tip).clicked() {
                open = !open;
            }
            if !matches!(current, Some(None))
                && ui
                    .button("Paint")
                    .tip("Draw them in their paint color again, with no material file.")
                    .clicked()
            {
                picked = Some(Finish::Painted);
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(open_id, open));
    if open {
        let shown = current.flatten().map(PickedMaterial::File);
        match app.material_picker(ui, salt, shown.as_ref(), 300.0) {
            Some(PickedMaterial::File(path)) => picked = Some(Finish::File(path)),
            Some(PickedMaterial::BuiltIn(_)) => picked = Some(Finish::Painted),
            None => {}
        }
    }
    picked
}

/// Opens a row's picker, as its Change… button does.
#[cfg(test)]
pub(super) fn open_row(ctx: &egui::Context, salt: &'static str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("plan material row open", salt)), true));
}
