//! Vents in the Floor Plan panel's Roof step (world building): a louvred
//! vent in each of the roof's gable ends, plumbing vent pipes up through
//! its back slope, and vents in the building's boxed soffits. Each pick is
//! one undo step.

use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{GableVent, Plan, Roof, SoffitVents};

/// The most vent pipes a roof takes (as `PlanRoof.VentPipes`).
const MOST_PIPES: u32 = 4;

/// What a vent row asked for.
enum Ask {
    Gable(GableVent),
    Pipes(u32),
    Soffit(SoffitVents),
}

impl EditorApp {
    /// The Roof step's vent rows for `roof` on `plan`.
    pub(super) fn plan_vent_rows(&mut self, ui: &mut egui::Ui, plan: InstanceId, roof: &Roof) {
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let (gable, pipes) = read
            .roof_vents
            .iter()
            .find(|v| v.id == roof.id)
            .map_or((GableVent::None, 0), |v| (v.gable, v.pipes));
        let soffit = read.settings.soffit_vents;
        let mut ask = None;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Gable vent")
                .tip("A louvred attic vent under the peak of each of the roof's gable ends.");
            for vent in GableVent::ALL {
                if ui
                    .selectable_label(gable == vent, gable_label(vent))
                    .tip(gable_tip(vent))
                    .clicked()
                    && gable != vent
                {
                    ask = Some(Ask::Gable(vent));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Vent pipes").tip(
                "Plumbing vent pipes up through the roof's back slope (away from the front door), each in a rubber boot on a flashing plate. They keep clear of chimneys and skylights.",
            );
            for count in 0..=MOST_PIPES {
                let label = if count == 0 { "None".to_owned() } else { count.to_string() };
                if ui.selectable_label(pipes == count, label).clicked() && pipes != count {
                    ask = Some(Ask::Pipes(count));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Soffit vents")
                .tip("Vents in the boxed soffits under every roof's eaves on this level.");
            for vents in SoffitVents::ALL {
                if ui
                    .selectable_label(soffit == vents, soffit_label(vents))
                    .tip(soffit_tip(vents))
                    .clicked()
                    && soffit != vents
                {
                    ask = Some(Ask::Soffit(vents));
                }
            }
        });
        match ask {
            Some(Ask::Gable(vent)) => self.set_gable_vent(roof.id, vent),
            Some(Ask::Pipes(count)) => self.set_vent_pipes(roof.id, count),
            Some(Ask::Soffit(vents)) => self.set_soffit_vents(plan, vents),
            None => {}
        }
    }

    /// Puts `vent` in `roof`'s gable ends, as one undo step.
    pub(super) fn set_gable_vent(&mut self, roof: InstanceId, vent: GableVent) {
        let who = self.vent_name(roof);
        let what = match vent {
            GableVent::None => format!("Take the gable vents out of {who}"),
            vent => format!(
                "Put {} gable vents in {who}",
                gable_label(vent).to_lowercase()
            ),
        };
        let value = item("PlanGableVent", vent.name());
        self.set_vent_property(roof, "GableVent", value, what);
    }

    /// Gives `roof` `count` vent pipes, as one undo step.
    pub(super) fn set_vent_pipes(&mut self, roof: InstanceId, count: u32) {
        let who = self.vent_name(roof);
        let what = match count {
            0 => format!("Take the vent pipes off {who}"),
            1 => format!("Give {who} a vent pipe"),
            n => format!("Give {who} {n} vent pipes"),
        };
        let value = Value::Number(f64::from(count.min(MOST_PIPES)));
        self.set_vent_property(roof, "VentPipes", value, what);
    }

    /// Puts `vents` in `plan`'s soffits, as one undo step.
    pub(super) fn set_soffit_vents(&mut self, plan: InstanceId, vents: SoffitVents) {
        let who = self.vent_name(plan);
        let what = match vents {
            SoffitVents::None => format!("Take the soffit vents out of {who}"),
            SoffitVents::Strip => format!("Put soffit vent strips in {who}"),
            SoffitVents::Grilles => format!("Put soffit grilles in {who}"),
        };
        let value = item("PlanSoffitVents", vents.name());
        self.set_vent_property(plan, "SoffitVents", value, what);
    }

    fn set_vent_property(
        &mut self,
        id: InstanceId,
        property: &'static str,
        value: Value,
        what: String,
    ) {
        if self.world.get(id).and_then(|i| i.property(property)) == Some(&value) {
            return;
        }
        self.change_many(
            Field::Property(property),
            what,
            vec![(id, vec![Edit::Property(property, value)])],
        );
        self.generate_frame();
    }

    fn vent_name(&self, id: InstanceId) -> String {
        self.world
            .get(id)
            .map_or(String::new(), |i| i.name().to_owned())
    }
}

fn gable_label(vent: GableVent) -> &'static str {
    match vent {
        GableVent::None => "None",
        GableVent::Triangle => "Triangle",
        GableVent::Round => "Round",
        GableVent::HalfRound => "Half Round",
        GableVent::Rectangle => "Rectangle",
    }
}

fn gable_tip(vent: GableVent) -> &'static str {
    match vent {
        GableVent::None => "No vent in the gable ends.",
        GableVent::Triangle => "A triangle under the peak, its top sides at the roof's pitch.",
        GableVent::Round => "A round louvred vent.",
        GableVent::HalfRound => "A half circle, its flat side down.",
        GableVent::Rectangle => "An upright rectangle of louvres.",
    }
}

fn soffit_label(vents: SoffitVents) -> &'static str {
    match vents {
        SoffitVents::None => "None",
        SoffitVents::Strip => "Strip",
        SoffitVents::Grilles => "Grilles",
    }
}

fn soffit_tip(vents: SoffitVents) -> &'static str {
    match vents {
        SoffitVents::None => "Plain soffits.",
        SoffitVents::Strip => "A slotted vent strip down the middle of each soffit.",
        SoffitVents::Grilles => "A small louvred grille every 3 m or so along each soffit.",
    }
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}
