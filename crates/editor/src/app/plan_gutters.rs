//! Gutters on houses made before the sparser layout (Paul 2026-12-24,
//! "a ton of gutters placed everywhere"): a roof saved before PlanRoof's
//! `GutterLayout` loads as `AtEveryEnd`, a gutter on every eave with a
//! downspout at each end. The Floor Plan panel's Roof step offers Fewer
//! Gutters while the building has one, which sets every such roof in the
//! whole building, each level's and each wing's, to `Automatic` in one
//! undo step.

use axcenity_core::{EnumItem, Value};

use super::*;
use crate::widgets::Tip;

/// The Roof step's Fewer Gutters button: whether it was pressed.
pub(super) fn fewer_gutters_button(ui: &mut egui::Ui) -> bool {
    ui.button(theme::with_icon(icons::DROP, "Fewer Gutters"))
        .tip("This house has a gutter on every eave with a downspout at each end, as houses were made before. Lay all its roofs' gutters out as a builder would: none over porches and other short eaves, and about one downspout every 12 m.")
        .clicked()
}

const LAYOUT: &str = "GutterLayout";
const ENUM: &str = "PlanRoofGutterLayout";

impl EditorApp {
    /// The roofs in the building `plan` is part of that still have a
    /// gutter on every eave (the layout from before Automatic).
    pub(super) fn roofs_with_every_gutter(&self, plan: InstanceId) -> Vec<InstanceId> {
        let root = self.building_of(plan);
        self.world
            .descendants(root)
            .into_iter()
            .filter(|&id| {
                self.world.get(id).is_some_and(|roof| {
                    roof.class() == ClassName::PlanRoof
                        && roof.property("Gutters") == Some(&Value::Bool(true))
                        && matches!(
                            roof.property(LAYOUT),
                            Some(Value::EnumItem(item)) if item.item == "AtEveryEnd"
                        )
                })
            })
            .collect()
    }

    /// Sets every roof in `plan`'s building that has a gutter on every
    /// eave to Automatic, as one undo step.
    pub(super) fn use_fewer_gutters(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        let roofs = self.roofs_with_every_gutter(plan);
        if roofs.is_empty() {
            return;
        }
        let automatic = Value::EnumItem(EnumItem {
            enum_name: ENUM.to_owned(),
            item: "Automatic".to_owned(),
        });
        let edits = roofs
            .into_iter()
            .map(|roof| (roof, vec![Edit::Property(LAYOUT, automatic.clone())]))
            .collect();
        let name = self
            .world
            .get(self.building_of(plan))
            .map_or(String::new(), |i| i.name().to_owned());
        self.change_many(
            Field::Property(LAYOUT),
            format!("Fewer Gutters on {name}"),
            edits,
        );
        self.generate_frame();
    }
}
