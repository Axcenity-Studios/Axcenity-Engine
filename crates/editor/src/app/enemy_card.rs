//! An enemy selected (a character whose Fighter the computer controls, as
//! Insert > Enemy Fighter makes): a card at the top of Properties with what
//! a game maker tunes first, in plain words: how hard it hits, how well it
//! fights, how fast it moves and how much health it has. Each is a setting
//! of one of the character's own pieces (its Fighter, its controller and
//! its Health), which the Explorer still shows with the rest.
//!
//! The first-game walk (2026-12-30) found the enemy's Properties showed
//! only Locked, Streaming Mode, Pivot and Attributes.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::*;
use crate::widgets::Tip;
use axcenity_editor_kit::numeric;

/// The pieces of an enemy the card sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Enemy {
    pub character: InstanceId,
    pub fighter: InstanceId,
    /// Its ThirdPerson- or FirstPersonController, when it has one.
    pub controller: Option<InstanceId>,
    /// Its Health, when it has one.
    pub health: Option<InstanceId>,
}

/// One of the card's settings: which piece it's on and what it sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) enum Setting {
    Hits,
    Skill,
    Speed,
    Health,
}

/// The word for a `Skill`, from 0 (easy) to 1 (hard).
pub(in crate::app) fn skill_word(skill: f64) -> &'static str {
    if skill < 0.34 {
        tr("Easy")
    } else if skill < 0.67 {
        tr("Medium")
    } else {
        tr("Hard")
    }
}

impl EditorApp {
    /// The enemy selected, alone: a Model with a Fighter the computer
    /// controls among its children.
    pub(in crate::app) fn picked_enemy(&self) -> Option<Enemy> {
        let character = self.selected.filter(|_| self.selection.len() == 1)?;
        let model = self.world.get(character)?;
        if model.class() != ClassName::Model {
            return None;
        }
        let child = |wanted: &dyn Fn(&axcenity_core::Instance) -> bool| {
            model
                .children()
                .iter()
                .copied()
                .find(|&id| self.world.get(id).is_some_and(wanted))
        };
        let fighter = child(&|child| {
            child.class() == ClassName::Fighter
                && matches!(
                    child.property("ControlledBy"),
                    Some(Value::EnumItem(item)) if item.item == "Computer"
                )
        })?;
        Some(Enemy {
            character,
            fighter,
            controller: child(&|child| child.class().is_character_controller()),
            health: child(&|child| child.class() == ClassName::Health),
        })
    }

    fn number_of(&self, id: InstanceId, name: &str, default: f64) -> f64 {
        self.world
            .get(id)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_number)
            .unwrap_or(default)
    }

    /// The enemy card, over the character's own groups.
    pub(in crate::app) fn enemy_card(&mut self, ui: &mut egui::Ui) {
        let Some(enemy) = self.picked_enemy() else {
            return;
        };
        let palette = theme::palette(ui.ctx());
        let mut hits = self.number_of(enemy.fighter, "DamageScale", 1.0);
        let mut skill = self.number_of(enemy.fighter, "Skill", 0.5);
        let mut speed = enemy
            .controller
            .map(|id| self.number_of(id, "WalkSpeed", 16.0));
        let mut health = enemy
            .health
            .map(|id| self.number_of(id, "MaxHealth", 100.0));
        let mut changed = None;
        let mut let_go = false;
        egui::Frame::new()
            .fill(palette.elevated)
            .stroke(egui::Stroke::new(1.0, palette.border))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr("Enemy")).strong());
                ui.weak(tr("The computer fights with it. Players knock it out to win."));
                ui.add_space(4.0);
                egui::Grid::new(("enemy card", enemy.character))
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        let mut row = |ui: &mut egui::Ui,
                                       setting: Setting,
                                       label: &str,
                                       tip: &str,
                                       value: &mut f64,
                                       spec: numeric::Scrub<'_>| {
                            ui.label(label).tip(tip);
                            let response =
                                numeric::scrub_with(ui, ("enemy", setting), value, &spec).tip(tip);
                            if response.changed() {
                                changed = Some(setting);
                            }
                            if response.drag_stopped() || response.lost_focus() {
                                let_go = true;
                            }
                            ui.end_row();
                        };
                        let scrub = |range: [f32; 2], unit, default, scale| numeric::Scrub {
                            range,
                            unit,
                            default,
                            scale,
                        };
                        row(
                            ui,
                            Setting::Hits,
                            tr("How hard it hits"),
                            tr("Times every blow's damage. 1 is a normal punch; 2 hurts twice as much."),
                            &mut hits,
                            scrub([0.25, 4.0], "×", Some(1.0), numeric::Scale::Log),
                        );
                        let word = skill_word(skill);
                        row(
                            ui,
                            Setting::Skill,
                            &tr_args("How well it fights ({word})", &[("word", &word)]),
                            tr("0 is easy: it waits longer between attacks and rarely guards. 1 is hard: it closes in fast, combos and guards often."),
                            &mut skill,
                            scrub([0.0, 1.0], "", Some(0.5), numeric::Scale::Linear),
                        );
                        if let Some(speed) = speed.as_mut() {
                            row(
                                ui,
                                Setting::Speed,
                                tr("How fast it moves"),
                                tr("Units a second it walks up to and circles a player at. Players' characters have the same setting on their controller."),
                                speed,
                                scrub([1.0, 40.0], "units/s", None, numeric::Scale::Linear),
                            );
                        }
                        if let Some(health) = health.as_mut() {
                            row(
                                ui,
                                Setting::Health,
                                tr("Health"),
                                tr("How much damage knocks it out. A player has 100."),
                                health,
                                scrub([10.0, 1_000.0], "", Some(100.0), numeric::Scale::Log),
                            );
                        }
                    });
            });
        ui.add_space(theme::space::XS);
        if let Some(setting) = changed {
            self.set_enemy(
                enemy,
                setting,
                [hits, skill, speed.unwrap_or(5.0), health.unwrap_or(100.0)],
            );
        }
        if let_go {
            self.history.seal();
        }
    }

    /// Sets one of the card's settings on the enemy's piece it belongs to;
    /// a drag is one undo step.
    pub(in crate::app) fn set_enemy(
        &mut self,
        enemy: Enemy,
        setting: Setting,
        [hits, skill, speed, health]: [f64; 4],
    ) {
        let (id, name, value, label) = match setting {
            Setting::Hits => (
                Some(enemy.fighter),
                "DamageScale",
                hits,
                tr("Change how hard it hits"),
            ),
            Setting::Skill => (
                Some(enemy.fighter),
                "Skill",
                skill,
                tr("Change how well it fights"),
            ),
            Setting::Speed => (
                enemy.controller,
                "WalkSpeed",
                speed,
                tr("Change how fast it moves"),
            ),
            Setting::Health => (enemy.health, "MaxHealth", health, tr("Change its health")),
        };
        let Some(id) = id else {
            return;
        };
        let mut edits = vec![Edit::Property(name, Value::Number(value))];
        // A new game starts it at full health.
        if setting == Setting::Health {
            edits.push(Edit::Property("Health", Value::Number(value)));
        }
        self.change(id, Field::Property(name), label.to_owned(), edits);
    }
}
