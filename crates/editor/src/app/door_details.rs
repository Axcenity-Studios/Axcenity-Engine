//! What's by a door outside, in the Floor Plan panel (world building):
//! for the selected doors, a porch light (a lantern or an up-and-down
//! cylinder, on the lock side or either side), a doorbell (a lit button or
//! a video doorbell), the house number and a wall mailbox, and the paint
//! of the lights, number and mailbox. Each pick is one undo step; typing a
//! number or dragging the colour is one too.

use super::*;
use crate::widgets::Tip;
use axcenity_core::Color3;
use axcenity_procedural::floor_plan::{Doorbell, Opening, OpeningKind, PorchLight};

impl EditorApp {
    /// The door detail rows for `openings` (the selected ones): only
    /// doors take them.
    pub(super) fn door_detail_rows(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let doors: Vec<Opening> = openings
            .iter()
            .filter(|o| o.kind == OpeningKind::Door)
            .cloned()
            .collect();
        let Some(first) = doors.first() else {
            return;
        };
        let mut pick: Option<(&'static str, Value, String)> = None;
        let who = self.door_detail_name(&doors);
        ui.horizontal_wrapped(|ui| {
            ui.label("Porch light");
            for light in PorchLight::ALL {
                let on = doors.iter().all(|o| o.details.light == light);
                if ui
                    .selectable_label(on, light.label())
                    .tip(light.tip())
                    .clicked()
                    && !on
                {
                    let what = match light {
                        PorchLight::None => format!("Take the porch light off {who}"),
                        light => format!("Light {who} with {}", light_words(light)),
                    };
                    pick = Some(("PorchLight", item("PlanPorchLight", light.name()), what));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Doorbell");
            for bell in Doorbell::ALL {
                let on = doors.iter().all(|o| o.details.bell == bell);
                if ui
                    .selectable_label(on, bell.name())
                    .tip(bell.tip())
                    .clicked()
                    && !on
                {
                    let what = match bell {
                        Doorbell::None => format!("Take the doorbell off {who}"),
                        Doorbell::Button => format!("Give {who} a doorbell"),
                        Doorbell::Video => format!("Give {who} a video doorbell"),
                    };
                    pick = Some(("Doorbell", item("PlanDoorbell", bell.name()), what));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("House number");
            let mut number = first.details.number.clone();
            if ui
                .add(egui::TextEdit::singleline(&mut number).desired_width(64.0))
                .tip("Figures put up beside the door, over the mailbox. Empty for none.")
                .changed()
            {
                let what = format!("Number {who}");
                pick = Some(("HouseNumber", Value::String(number), what));
            }
            let mut mailbox = doors.iter().all(|o| o.details.mailbox);
            if ui
                .checkbox(&mut mailbox, "Mailbox")
                .tip("A wall mailbox beside the door, under its number.")
                .changed()
            {
                let what = if mailbox {
                    format!("Put a mailbox by {who}")
                } else {
                    format!("Take the mailbox off {who}")
                };
                pick = Some(("Mailbox", Value::Bool(mailbox), what));
            }
            let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            let color = first.details.color;
            let mut bytes = [color.r, color.g, color.b].map(byte);
            if crate::color_palette::edit_srgb(ui, &mut bytes)
                .tip("The paint of the porch lights, the house number and the mailbox.")
                .changed()
            {
                let [r, g, b] = bytes.map(|c| f32::from(c) / 255.0);
                let what = format!("Color the fixtures by {who}");
                pick = Some(("FixtureColor", Value::Color3(Color3::new(r, g, b)), what));
            }
        });
        if let Some((property, value, what)) = pick {
            self.set_door_detail(&doors, property, value, what);
        }
    }

    /// Sets `property` to `value` on `doors`, as one undo step named
    /// `what`.
    pub(super) fn set_door_detail(
        &mut self,
        doors: &[Opening],
        property: &'static str,
        value: Value,
        what: String,
    ) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = doors
            .iter()
            .filter(|o| o.kind == OpeningKind::Door)
            .filter(|o| self.world.get(o.id).and_then(|i| i.property(property)) != Some(&value))
            .map(|o| (o.id, vec![Edit::Property(property, value.clone())]))
            .collect();
        if edits.is_empty() {
            return;
        }
        self.change_many(Field::Property(property), what, edits);
        self.generate_frame();
    }

    /// The name an undo step gives `doors`.
    fn door_detail_name(&self, doors: &[Opening]) -> String {
        match doors {
            [one] => self
                .world
                .get(one.id)
                .map_or(String::new(), |i| i.name().to_owned()),
            many => format!("{} doors", many.len()),
        }
    }
}

/// How an undo step names `light`.
fn light_words(light: PorchLight) -> &'static str {
    match light {
        PorchLight::None => "nothing",
        PorchLight::Lantern => "a lantern",
        PorchLight::Lanterns => "two lanterns",
        PorchLight::Cylinder => "a cylinder light",
        PorchLight::Cylinders => "two cylinder lights",
    }
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}
