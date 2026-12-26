//! What the selected stairs' and ramps' handles do (the building tools
//! plan's step 8; the handles are `viewport/floor_plan/stair_handles.rs`):
//! a bend splits a straight flight or ramp piece in two at a landing, and
//! a swing turns a run's bottom piece round its top. Each is one undo
//! step.

use axcenity_core::{InstanceId, Value, Vector2};
use axcenity_render::glam::Vec2;

use super::floor_plans::tidy;
use super::*;

/// "Stairs" or "Ramp", by what `class` is, for an undo step's name.
fn noun(class: ClassName) -> &'static str {
    if class == ClassName::PlanRamp {
        "Ramp"
    } else {
        "Stairs"
    }
}

fn point(at: Vec2) -> Value {
    Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)))
}

impl EditorApp {
    /// Bends `piece` (a straight PlanStair or a PlanRamp) at `at`: it ends
    /// there, and a copy carries on from there to where it ended. A
    /// flight with its own Rise, and a ramp, share it by length (a flight
    /// without one shares the run's climb as before). One step.
    pub(super) fn bend_plan_run(&mut self, piece: InstanceId, at: Vec2) {
        let Some(instance) = self.world.get(piece) else {
            return;
        };
        let class = instance.class();
        let (Some(plan), Some(Value::Vector2(start)), Some(Value::Vector2(end))) = (
            instance.parent(),
            instance.property("Start").cloned(),
            instance.property("End").cloned(),
        ) else {
            return;
        };
        let rise = match instance.property("Rise") {
            Some(Value::Number(rise)) => *rise as f32,
            _ => 0.0,
        };
        let name = instance.name().to_owned();
        let (start, end) = (Vec2::new(start.x, start.y), Vec2::new(end.x, end.y));
        let (first, second) = (start.distance(at), at.distance(end));
        if first < 0.5 || second < 0.5 {
            return;
        }
        let lower = rise * first / (first + second);
        let Ok(copy) = self.world.duplicate(piece) else {
            return;
        };
        let copy_name = tree::unique_name(&self.world, plan, &name);
        let _ = self.world.set_name(copy, &copy_name);
        let _ = self.world.set_property(copy, "Start", point(at));
        let _ = self.world.set_property(copy, "End", point(end));
        if rise > 0.0 {
            let _ =
                self.world
                    .set_property(copy, "Rise", Value::Number(f64::from(tidy(rise - lower))));
        }
        // Just after it in the tree, so a run reads in order.
        let index = history::place_of(&self.world, piece).map_or_else(
            || self.world.get(plan).map_or(0, |p| p.children().len()),
            |place| place.index + 1,
        );
        let place = Place {
            parent: plan,
            index,
        };
        if history::put(&mut self.world, copy, Some(place)).is_err() {
            let _ = self.world.destroy(copy);
            return;
        }
        let before = history::snapshot(&self.world, piece);
        let _ = self.world.set_property(piece, "End", point(at));
        if rise > 0.0 {
            let _ = self
                .world
                .set_property(piece, "Rise", Value::Number(f64::from(tidy(lower))));
        }
        let properties = super::texture_set::property_changes(
            piece,
            before,
            history::snapshot(&self.world, piece),
        );
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Bend {}", noun(class)),
            vec![Move {
                id: copy,
                before: None,
                after: Some(place),
            }],
            properties,
        );
        self.history.seal();
        self.generate_frame();
        self.select_from_viewport(Some(piece));
    }

    /// Swings the foot of `piece` round to `start` (a drag: its steps
    /// merge into one).
    pub(super) fn swing_plan_foot(&mut self, piece: InstanceId, start: Vec2) {
        let Some(class) = self.world.get(piece).map(|i| i.class()) else {
            return;
        };
        self.change(
            piece,
            Field::Property("Start"),
            format!("Swing {}", noun(class)),
            vec![Edit::Property("Start", point(start))],
        );
        self.generate_frame();
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::{InstanceId, Value};
    use axcenity_procedural::floor_plan::{Plan, RailingStyle};
    use axcenity_render::glam::Vec2;

    use super::super::porch_options::PorchKind;
    use super::super::tests::inserted;
    use super::*;
    use crate::viewport::floor_plan::PlanAction;

    fn item(app: &EditorApp, id: InstanceId, name: &str) -> String {
        match app.world.get(id).and_then(|i| i.property(name)) {
            Some(Value::EnumItem(item)) => item.item.clone(),
            other => format!("{other:?}"),
        }
    }

    fn count(app: &EditorApp, plan: InstanceId, class: ClassName) -> usize {
        app.world.get(plan).map_or(0, |p| {
            p.children()
                .iter()
                .filter(|&&c| app.world.get(c).is_some_and(|i| i.class() == class))
                .count()
        })
    }

    #[test]
    fn a_bend_splits_a_flight_at_a_landing_in_one_step() {
        let mut app = EditorApp::new(None);
        let plan = inserted(&mut app, Insertable::FloorPlan, None);
        app.plan_action(PlanAction::AddStair {
            plan,
            start: Vec2::new(0.0, 0.0),
            end: Vec2::new(0.0, 20.0),
        });
        app.history.seal();
        let stair = app.selected.unwrap();
        app.plan_action(PlanAction::BendRun {
            piece: stair,
            at: Vec2::new(0.0, 10.0),
        });
        assert_eq!(app.history.undo_label(), Some("Bend Stairs"));
        assert_eq!(count(&app, plan, ClassName::PlanStair), 2);
        let read = Plan::of(&app.world, plan).unwrap();
        // One run through the bend: the second flight's foot is the
        // first's top, on a landing, up to the floor above.
        let (first, second) = (&read.stairs[0], &read.stairs[1]);
        assert_eq!(first.end, Vec2::new(0.0, 10.0));
        assert_eq!(
            (second.start, second.end),
            (first.end, Vec2::new(0.0, 20.0))
        );
        assert!((second.flight.base - first.flight.top()).abs() < 1e-4);
        assert!(first.flight.landing.is_some());
        // Its look comes along.
        assert_eq!(
            item(&app, read.stairs[1].id, "Style"),
            item(&app, stair, "Style")
        );
        app.undo();
        assert_eq!(count(&app, plan, ClassName::PlanStair), 1);
    }

    #[test]
    fn a_bent_ramp_shares_its_rise_by_length() {
        let mut app = EditorApp::new(None);
        let plan = inserted(&mut app, Insertable::FloorPlan, None);
        app.plan_action(PlanAction::AddRamp {
            plan,
            start: Vec2::new(0.0, 0.0),
            end: Vec2::new(0.0, 40.0),
        });
        app.history.seal();
        let ramp = app.selected.unwrap();
        let rise = |app: &EditorApp, id| match app.world.get(id).and_then(|i| i.property("Rise")) {
            Some(Value::Number(n)) => *n as f32,
            _ => 0.0,
        };
        let total = rise(&app, ramp);
        app.plan_action(PlanAction::BendRun {
            piece: ramp,
            at: Vec2::new(10.0, 30.0),
        });
        assert_eq!(app.history.undo_label(), Some("Bend Ramp"));
        let read = Plan::of(&app.world, plan).unwrap();
        let [first, second] = read.ramps.as_slice() else {
            panic!("{:?}", read.ramps.len());
        };
        let shared = rise(&app, first.id) + rise(&app, second.id);
        assert!((shared - total).abs() < 0.01, "{shared} of {total}");
        assert!(rise(&app, first.id) > rise(&app, second.id));
    }

    #[test]
    fn a_swing_turns_the_foot_and_is_named() {
        let mut app = EditorApp::new(None);
        let plan = inserted(&mut app, Insertable::FloorPlan, None);
        app.plan_action(PlanAction::AddStair {
            plan,
            start: Vec2::new(0.0, 0.0),
            end: Vec2::new(0.0, 12.0),
        });
        app.history.seal();
        let stair = app.selected.unwrap();
        app.plan_action(PlanAction::SwingFoot {
            piece: stair,
            start: Vec2::new(12.0, 12.0),
        });
        app.history.seal();
        assert_eq!(app.history.undo_label(), Some("Swing Stairs"));
        let read = Plan::of(&app.world, plan).unwrap();
        assert_eq!(read.stairs[0].start, Vec2::new(12.0, 12.0));
    }

    #[test]
    fn the_railing_rows_choice_comes_with_new_stairs_ramps_and_porches() {
        let mut app = EditorApp::new(None);
        let plan = inserted(&mut app, Insertable::FloorPlan, None);
        app.viewport.plan.stair_railing_style = RailingStyle::Glass;
        app.plan_action(PlanAction::AddStair {
            plan,
            start: Vec2::new(0.0, 0.0),
            end: Vec2::new(0.0, 12.0),
        });
        let stair = app.selected.unwrap();
        assert_eq!(item(&app, stair, "RailingStyle"), "Glass");
        assert_eq!(item(&app, stair, "Railing"), "Both");
        app.viewport.plan.ramp_railings = false;
        app.plan_action(PlanAction::AddRamp {
            plan,
            start: Vec2::new(20.0, 0.0),
            end: Vec2::new(20.0, 30.0),
        });
        let ramp = app.selected.unwrap();
        assert_eq!(item(&app, ramp, "Railing"), "None");
        app.viewport.plan.ramp_railings = true;
        app.viewport.plan.ramp_railing_style = RailingStyle::Pipe;
        app.plan_action(PlanAction::AddRamp {
            plan,
            start: Vec2::new(40.0, 0.0),
            end: Vec2::new(40.0, 30.0),
        });
        let ramp = app.selected.unwrap();
        assert_eq!(item(&app, ramp, "Railing"), "Both");
        assert_eq!(item(&app, ramp, "RailingStyle"), "Pipe");
        // A deck comes with a railing; picked Cable, it's a cable one.
        app.viewport.plan.porch_kind = PorchKind::ALL
            .iter()
            .position(|&k| k == PorchKind::Deck)
            .unwrap();
        app.viewport.plan.porch_railing = Some(Some(RailingStyle::Cable));
        app.plan_action(PlanAction::AddPorch {
            plan,
            start: Vec2::new(0.0, -20.0),
            end: Vec2::new(16.0, -20.0),
        });
        let porch = app.selected.unwrap();
        assert_eq!(item(&app, porch, "RailingStyle"), "Cable");
        assert_eq!(
            app.world.get(porch).and_then(|i| i.property("Railings")),
            Some(&Value::Bool(true))
        );
        // None: no railing round it.
        app.viewport.plan.porch_railing = Some(None);
        app.plan_action(PlanAction::AddPorch {
            plan,
            start: Vec2::new(0.0, -40.0),
            end: Vec2::new(16.0, -40.0),
        });
        let porch = app.selected.unwrap();
        assert_eq!(
            app.world.get(porch).and_then(|i| i.property("Railings")),
            Some(&Value::Bool(false))
        );
    }

    /// The Stairs, Ramp and Porch tools' Railing rows draw in the panel
    /// (pictures saved when `AXCENITY_SNAPSHOTS` names a folder).
    #[test]
    fn the_railing_rows_draw_in_the_panel() {
        use crate::viewport::floor_plan::PlanTool;
        let mut app = EditorApp::new(None);
        let plan = inserted(&mut app, Insertable::FloorPlan, None);
        app.select_from_viewport(Some(plan));
        app.viewport.plan.porch_kind = PorchKind::ALL
            .iter()
            .position(|&k| k == PorchKind::Deck)
            .unwrap();
        let size = egui::vec2(1000.0, 900.0);
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        for (tool, name) in [
            (PlanTool::Stairs, "stairs-tool-railing.png"),
            (PlanTool::Ramp, "ramp-tool-railing.png"),
            (PlanTool::Porch, "porch-tool-railing.png"),
        ] {
            app.viewport.plan.tool = tool;
            let ctx = crate::theme::test_context();
            for _ in 0..3 {
                let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
                    app.floor_plan_panel(ui.ctx(), viewport);
                });
            }
            if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
                let path = std::path::PathBuf::from(folder).join(name);
                crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
                    let colors = crate::theme::palette(ui.ctx());
                    ui.painter().rect_filled(viewport, 0.0, colors.inset);
                    app.floor_plan_panel(ui.ctx(), viewport);
                });
            }
        }
    }
}
