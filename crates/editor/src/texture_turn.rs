//! The control for turning a texture (`TextureRotation` on a part, a
//! MeshPart, a SurfaceAppearance or a terrain layer): a typed or dragged
//! angle, and a button for each angle textures are most often turned to.

use eframe::egui;

use crate::widgets;

/// The angles, in degrees, the control has a button for.
pub const PRESET_TURNS: [i32; 5] = [0, 45, 90, 180, 270];

/// The preset `degrees` is (a whole turn more or less is the same one), or
/// `None` for any other angle.
pub fn preset_of(degrees: f64) -> Option<i32> {
    let turned = degrees.rem_euclid(360.0);
    PRESET_TURNS
        .into_iter()
        .find(|&preset| (turned - f64::from(preset)).abs() < 1e-6)
}

/// Draws `degrees` as an angle to type or drag, then the preset buttons
/// (the one it's at shown picked). Returns true when the user changed it.
pub fn turn_control(ui: &mut egui::Ui, degrees: &mut f64) -> bool {
    turn_control_at(ui, degrees).0
}

/// [`turn_control`], also returning where each preset button was drawn.
fn turn_control_at(ui: &mut egui::Ui, degrees: &mut f64) -> (bool, Vec<egui::Rect>) {
    let mut changed = false;
    let mut rects = Vec::new();
    // Wraps when the value column is too narrow for both.
    ui.horizontal_wrapped(|ui| {
        changed |= ui
            .add(
                egui::DragValue::new(degrees)
                    .speed(1.0)
                    .suffix("°")
                    .max_decimals(1),
            )
            .changed();
        // `i32::MIN` is no preset: none is shown picked.
        let mut picked = preset_of(*degrees).unwrap_or(i32::MIN);
        let labels = PRESET_TURNS.map(|preset| format!("{preset}°"));
        let options: Vec<(i32, Option<&str>, &str)> = PRESET_TURNS
            .iter()
            .zip(&labels)
            .map(|(&preset, label)| (preset, None, label.as_str()))
            .collect();
        let (clicked, drawn) = widgets::segmented_at(ui, &mut picked, &options);
        rects = drawn;
        if clicked {
            *degrees = f64::from(picked);
            changed = true;
        }
    });
    (changed, rects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn a_turn_is_its_preset_a_whole_turn_either_way() {
        assert_eq!(preset_of(90.0), Some(90));
        assert_eq!(preset_of(450.0), Some(90));
        assert_eq!(preset_of(-90.0), Some(270));
        assert_eq!(preset_of(-360.0), Some(0));
        assert_eq!(preset_of(30.0), None);
    }

    /// One frame of the control at `time`, with `events`.
    fn frame(
        ctx: &egui::Context,
        degrees: &mut f64,
        time: f64,
        events: Vec<egui::Event>,
    ) -> (bool, Vec<egui::Rect>) {
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 200.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = (false, Vec::new());
        let _ = theme::run(ctx, input, |ui| out = turn_control_at(ui, degrees));
        out
    }

    #[test]
    fn clicking_a_preset_turns_the_texture_to_it() {
        let ctx = theme::test_context();
        let mut degrees = 30.0;
        let (_, rects) = frame(&ctx, &mut degrees, 0.0, Vec::new());
        assert_eq!(rects.len(), PRESET_TURNS.len());
        let at = rects[3].center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&ctx, &mut degrees, 0.1, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, &mut degrees, 0.2, vec![press(true)]);
        let (changed, _) = frame(&ctx, &mut degrees, 0.3, vec![press(false)]);
        assert!(changed);
        assert_eq!(degrees, 180.0);
    }
}
