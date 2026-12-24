//! The control for turning a texture (`TextureRotation` on a part, a
//! MeshPart, a SurfaceAppearance or a terrain layer): a typed or dragged
//! angle, and a strip of the angles textures are most often turned to.

use eframe::egui;

use crate::theme;
use axcenity_editor_kit::numeric;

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

/// Draws `degrees` as an angle to type or scrub, with a strip of the preset
/// angles under it (the one it's at shown picked). Returns true when the
/// user changed it.
pub fn turn_control(ui: &mut egui::Ui, degrees: &mut f64) -> bool {
    turn_control_at(ui, degrees).0
}

/// [`turn_control`], also returning where each preset was drawn.
fn turn_control_at(ui: &mut egui::Ui, degrees: &mut f64) -> (bool, Vec<egui::Rect>) {
    ui.vertical(|ui| {
        let spec = numeric::Scrub {
            range: [0.0, 360.0],
            unit: "°",
            default: Some(0.0),
            scale: numeric::Scale::Linear,
        };
        let scrub = numeric::scrub_with(ui, "turn", degrees, &spec);
        let mut changed = scrub.changed();
        // As wide as the box above it.
        let (picked, rects) = preset_strip(ui, preset_of(*degrees), scrub.rect.width());
        if let Some(preset) = picked {
            *degrees = f64::from(preset);
            changed = true;
        }
        (changed, rects)
    })
    .inner
}

/// The presets as equal cells across `width` (inspector overhaul:
/// one tidy strip, never wrapping), `at` shown picked. Returns the preset
/// clicked, if any, and where each cell was drawn.
fn preset_strip(ui: &mut egui::Ui, at: Option<i32>, width: f32) -> (Option<i32>, Vec<egui::Rect>) {
    let palette = theme::palette(ui.ctx());
    let (strip, _) = ui.allocate_exact_size(egui::vec2(width, STRIP_HEIGHT), egui::Sense::hover());
    ui.painter().rect(
        strip,
        theme::radius::CONTROL,
        palette.inset,
        egui::Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    let cells = PRESET_TURNS.len() as f32;
    let each = (strip.width() - 2.0) / cells;
    let font = egui::FontId::new(theme::type_scale::SMALL, theme::medium_family());
    let mut clicked = None;
    let mut rects = Vec::with_capacity(PRESET_TURNS.len());
    for (index, preset) in PRESET_TURNS.into_iter().enumerate() {
        let rect = egui::Rect::from_min_size(
            egui::pos2(strip.left() + 1.0 + index as f32 * each, strip.top() + 1.0),
            egui::vec2(each, strip.height() - 2.0),
        );
        let label = format!("{preset}°");
        let response = ui.interact(
            rect,
            ui.id().with(("turn preset", preset)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                true,
                at == Some(preset),
                &label,
            )
        });
        let picked = at == Some(preset);
        if picked {
            ui.painter().rect_filled(
                rect.shrink(1.0),
                theme::radius::CONTROL,
                palette.control_active,
            );
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(1.0), theme::radius::CONTROL, palette.border);
        }
        let color = if picked || response.hovered() {
            palette.text_strong
        } else {
            palette.text_weak
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font.clone(),
            color,
        );
        if response.clicked() && !picked {
            clicked = Some(preset);
        }
        rects.push(rect);
    }
    (clicked, rects)
}

/// How tall the preset strip is.
const STRIP_HEIGHT: f32 = 22.0;

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn the_presets_share_one_strip_across_a_narrow_column() {
        let ctx = theme::test_context();
        let mut degrees = 0.0;
        let mut rects = Vec::new();
        let mut room = egui::Rect::NOTHING;
        let _ = theme::run(&ctx, egui::RawInput::default(), |ui| {
            ui.allocate_ui(egui::vec2(140.0, 200.0), |ui| {
                ui.set_max_width(140.0);
                room = ui.max_rect();
                rects = turn_control_at(ui, &mut degrees).1;
            });
        });
        assert_eq!(rects.len(), PRESET_TURNS.len());
        for rect in &rects {
            assert!(rect.right() <= room.right() + 0.5, "{rect:?} in {room:?}");
            // One row, equal cells.
            assert_eq!(rect.top(), rects[0].top());
            assert!((rect.width() - rects[0].width()).abs() < 0.01);
        }
    }
}
