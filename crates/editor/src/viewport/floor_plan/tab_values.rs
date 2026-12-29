//! Tab from one typed box to the next (shared tool rule 8: "Tab moves to
//! the next value, length then angle").
//!
//! While a box shown by the floor plan's Select tool is typed into (a
//! clicked corner's lengths and angles, a selected line's length, a
//! selected wall's or opening's distances), Tab uses what's typed, as
//! Enter would, and goes on to the next box; Shift+Tab goes back. The
//! boxes go lengths first, then angles, then distances, round again
//! after the last. A box left with nothing (or nothing that works out)
//! typed changes nothing. Each value used is its own undo step, as with
//! Enter.
//!
//! A line being drawn (Wall, Railing and Ramp runs) goes from its length
//! on to its angle with Tab too: `typed_line::take_tab`.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::Plan;
use eframe::egui;

use super::corner_edit::{self, Field};
use super::distances::{self, Gap};
use super::{PickMode, PlanAction, Target, typed_line};
use crate::screen::Screen;

/// A box you can type a value into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ValueBox {
    Corner(Field),
    Distance(Gap),
}

impl super::PlanInput {
    /// Tab or Shift+Tab while a box is typed into: what's typed is used
    /// and the next (or the one before) is typed into. `None` when no box
    /// is typed into or no Tab was pressed.
    pub(super) fn tab_input(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        plan: &Plan,
        selection: &[InstanceId],
    ) -> Option<(Option<PlanAction>, bool)> {
        let (now, mut typed) = match (&self.corner.typing, &self.distances.typing) {
            (Some((field, typed)), _) => (ValueBox::Corner(*field), typed.clone()),
            (None, Some((gap, typed))) => (ValueBox::Distance(*gap), typed.clone()),
            (None, None) => return None,
        };
        let back = ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
        if !back && !ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
        {
            return None;
        }
        // What was typed in the same frame as the Tab counts too.
        typed_line::take_typing(ui, &mut typed);
        let point = match self.point {
            Some(Target::Corner(at) | Target::End(at)) => Some(at),
            _ => None,
        };
        let line = match (self.pick, selection) {
            (PickMode::Edge, [id]) => Some(*id),
            _ => None,
        };
        let corner = corner_edit::layout(ui.painter(), screen, plan, point, line, &self.corner);
        let gaps = if point.is_none() {
            distances::layout(ui.painter(), screen, plan, selection, &self.distances)
        } else {
            Vec::new()
        };
        // Lengths, then angles, then distances.
        let mut order = Vec::new();
        if let Some(corner) = &corner {
            order.extend(
                corner
                    .lengths
                    .iter()
                    .map(|b| ValueBox::Corner(Field::Length(corner.sides[b.side].id))),
            );
            order.extend(corner.angles.iter().map(|a| ValueBox::Corner(a.field)));
        }
        order.extend(gaps.iter().map(|b| ValueBox::Distance(b.distance.gap)));
        let at = order.iter().position(|b| *b == now)?;
        let step = if back { order.len() - 1 } else { 1 };
        let next = order[(at + step) % order.len()];
        let action = match now {
            ValueBox::Corner(field) => corner.as_ref().and_then(|layout| {
                corner_edit::typed_change(plan, layout, &self.corner, field, &typed)
            }),
            ValueBox::Distance(gap) => gaps
                .iter()
                .find(|b| b.distance.gap == gap)
                .zip(typed_line::length_of(&typed))
                .and_then(|(b, length)| distances::change(plan, &b.distance, length)),
        };
        self.corner.typing = None;
        self.distances.typing = None;
        match next {
            ValueBox::Corner(field) => {
                // A clicked corner's length picks its line to move, as a
                // click on it does.
                if let Field::Length(id) = field
                    && corner.as_ref().is_some_and(|c| c.corner)
                {
                    self.corner.moving = Some(id);
                }
                self.corner.typing = Some((field, String::new()));
            }
            ValueBox::Distance(gap) => self.distances.typing = Some((gap, String::new())),
        }
        Some((action, true))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{add_wall, add_window, frame_on, screen, setup};
    use super::super::{PlanInput, PlanTool};
    use super::*;
    use axcenity_core::{Value, World};
    use axcenity_render::glam::Vec2;

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn tab() -> egui::Event {
        key(egui::Key::Tab, egui::Modifiers::NONE)
    }

    /// A frame with `events`, `selection` selected.
    fn frame(
        ctx: &egui::Context,
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        selection: &[InstanceId],
        events: Vec<egui::Event>,
    ) -> Option<PlanAction> {
        frame_on(ctx, (&screen(), selection), input, world, plan, events).0
    }

    #[test]
    fn tab_uses_a_windows_typed_distance_and_goes_on_to_the_next_and_back() {
        let (ctx, mut world, plan) = setup();
        let front = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        let window = add_window(&mut world, plan, front, 5.0);
        world
            .set_property(window, "Width", Value::Number(2.0))
            .unwrap();
        let mut input = PlanInput {
            tool: PlanTool::Select,
            ..PlanInput::default()
        };
        input.distances.typing = Some((Gap::Before(window), "1".to_owned()));
        let selection = [window];
        let action = frame(&ctx, &mut input, &world, plan, &selection, vec![tab()]);
        assert_eq!(
            action,
            Some(PlanAction::MoveOpening {
                opening: window,
                offset: 2.0
            })
        );
        assert_eq!(
            input.distances.typing,
            Some((Gap::After(window), String::new()))
        );
        // Past the last, round to the first; nothing typed, nothing moves.
        let action = frame(&ctx, &mut input, &world, plan, &selection, vec![tab()]);
        assert_eq!(action, None);
        assert_eq!(
            input.distances.typing,
            Some((Gap::Before(window), String::new()))
        );
        let back = key(egui::Key::Tab, egui::Modifiers::SHIFT);
        frame(&ctx, &mut input, &world, plan, &selection, vec![back]);
        assert_eq!(
            input.distances.typing,
            Some((Gap::After(window), String::new()))
        );
        assert!(input.takes_keys());
    }

    #[test]
    fn at_a_corner_tab_goes_from_the_lengths_on_to_the_angle() {
        let (ctx, mut world, plan) = setup();
        let first = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        let second = add_wall(
            &mut world,
            plan,
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
        );
        let mut input = PlanInput {
            tool: PlanTool::Select,
            point: Some(Target::Corner(Vec2::new(10.0, 0.0))),
            ..PlanInput::default()
        };
        // Find the order the corner shows its lengths in.
        let mut lengths = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let drawn = Plan::of(&world, plan).unwrap();
            let shown = corner_edit::layout(
                ui.painter(),
                &screen(),
                &drawn,
                Some(Vec2::new(10.0, 0.0)),
                None,
                &input.corner,
            )
            .unwrap();
            lengths = shown
                .lengths
                .iter()
                .map(|b| shown.sides[b.side].id)
                .collect();
        });
        out.textures_delta.clear();
        assert_eq!(lengths.len(), 2);
        assert!(lengths.contains(&first) && lengths.contains(&second));
        input.corner.typing = Some((Field::Length(lengths[0]), String::new()));
        frame(&ctx, &mut input, &world, plan, &[], vec![tab()]);
        assert_eq!(
            input.corner.typing,
            Some((Field::Length(lengths[1]), String::new()))
        );
        assert_eq!(input.corner.moving, Some(lengths[1]));
        frame(&ctx, &mut input, &world, plan, &[], vec![tab()]);
        assert_eq!(
            input.corner.typing,
            Some((Field::angle(first, second), String::new()))
        );
    }

    #[test]
    fn a_selected_walls_length_tabs_on_to_its_distances() {
        let (ctx, mut world, plan) = setup();
        add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(0.0, 10.0));
        let middle = add_wall(&mut world, plan, Vec2::new(4.0, 0.0), Vec2::new(4.0, 10.0));
        let mut input = PlanInput {
            tool: PlanTool::Select,
            pick: PickMode::Edge,
            ..PlanInput::default()
        };
        input.corner.typing = Some((Field::Length(middle), "12".to_owned()));
        let action = frame(&ctx, &mut input, &world, plan, &[middle], vec![tab()]);
        let Some(PlanAction::SetPoints { label, .. }) = action else {
            panic!("{action:?}");
        };
        assert_eq!(label, "Change Length");
        assert_eq!(input.corner.typing, None);
        assert!(matches!(
            input.distances.typing,
            Some((Gap::Apart { wall, .. }, _)) if wall == middle
        ));
    }

    #[test]
    fn tab_takes_a_drawn_lines_length_on_to_its_angle_and_shift_tab_back() {
        let (ctx, world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        let at = super::super::tests::spot((0.0, 0.0));
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![super::super::tests::button(at, true)],
            vec![super::super::tests::button(at, false)],
        ] {
            frame(&ctx, &mut input, &world, plan, &[], events);
        }
        assert!(input.takes_keys(), "a run is being drawn");
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            &[],
            vec![egui::Event::Text("12".into()), tab()],
        );
        assert_eq!(input.typed, "12<");
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            &[],
            vec![egui::Event::Text("90".into())],
        );
        assert_eq!(input.typed, "12<90");
        let back = key(egui::Key::Tab, egui::Modifiers::SHIFT);
        frame(&ctx, &mut input, &world, plan, &[], vec![back]);
        assert_eq!(input.typed, "12");
    }
}
