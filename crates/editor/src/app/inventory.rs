//! The Depot's two lists, and what its Downloaded / Imported list's
//! actions do in the editor.

use super::*;
use crate::asset_inventory::InventoryAction;
use axcenity_locale::tr;

/// Which of the Depot tab's lists shows (ease-of-use M10: they were two
/// tabs, the Depot and Downloaded / Imported Assets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DepotList {
    /// Search a source, or list what's in the asset library.
    #[default]
    Browse,
    /// Every asset downloaded or imported, by type.
    Owned,
}

impl EditorApp {
    /// The Depot tab: its two lists' switch, then the list picked.
    pub(in crate::app) fn depot_pane(&mut self, ui: &mut egui::Ui) {
        let was = self.depot_list;
        // "Downloaded / Imported" doesn't fit a narrow column; its tip
        // still says both.
        let owned = if ui.available_width() < 280.0 {
            tr("Downloaded")
        } else {
            tr("Downloaded / Imported")
        };
        ui.horizontal(|ui| {
            crate::widgets::segmented_tips(
                ui,
                &mut self.depot_list,
                &[
                    (
                        DepotList::Browse,
                        Some(icons::MAGNIFYING_GLASS),
                        tr("Browse"),
                    ),
                    (DepotList::Owned, Some(icons::TRAY_ARROW_DOWN), owned),
                ],
                &[
                    tr("Search ambientCG, Poly Haven and Openverse, or list your library."),
                    tr("Every asset downloaded to this computer or imported into this project."),
                ],
            );
        });
        if was != self.depot_list && self.depot_list == DepotList::Owned {
            self.inventory.refresh();
        }
        ui.separator();
        match self.depot_list {
            DepotList::Browse => self.toolbox_pane(ui),
            DepotList::Owned => self.inventory_pane(ui),
        }
    }

    /// The Depot's Downloaded / Imported list, read again when the project's
    /// files change and every few seconds while shown.
    fn inventory_pane(&mut self, ui: &mut egui::Ui) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        let generation = self.asset_browser.generation();
        if self.inventory.wants_reading(folder.as_deref(), generation) {
            let (files, packages, origins, snapshot) = self.asset_browser.project_assets();
            let generation = self.asset_browser.generation();
            self.inventory.read(
                folder.as_deref(),
                generation,
                &files,
                &packages,
                &origins,
                &snapshot,
            );
        }
        for action in self.inventory.show(ui, folder.is_some()) {
            self.inventory_action(action);
        }
    }

    /// Shows the Depot's Downloaded / Imported list.
    pub(in crate::app) fn open_inventory(&mut self) {
        self.layout.open(Pane::Toolbox);
        self.depot_list = DepotList::Owned;
        self.inventory.refresh();
    }

    fn inventory_action(&mut self, action: InventoryAction) {
        match action {
            InventoryAction::Reveal(path) => {
                self.layout.open(Pane::Assets);
                self.asset_browser.reveal(&path);
            }
            InventoryAction::OpenInToolbox { record, downloaded } => {
                self.open_toolbox(None);
                let folder = self.project.as_ref().map(|project| project.folder.clone());
                self.toolbox
                    .show_record(folder.as_deref(), *record, downloaded);
            }
            InventoryAction::Notice { error: true, text } => self.output.error(text),
            InventoryAction::Notice { error: false, text } => self.output.info(text),
        }
    }
}
