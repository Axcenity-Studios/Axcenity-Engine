use super::*;
use axcenity_core::UserInputState::{Begin, Change, End};

const W: f32 = 2400.0;
const H: f32 = 1080.0;

fn controls() -> TouchControls {
    let mut controls = TouchControls::default();
    controls.set_screen(W, H);
    controls.set_context(TouchContext {
        shown: true,
        ..TouchContext::default()
    });
    controls
}

fn centre_of(controls: &TouchControls, name: &str) -> [f32; 2] {
    let control = controls.layout().control(name).unwrap();
    control.centre(W, H, [0.0; 4])
}

fn stick(held: &TouchHeld) -> [f32; 2] {
    held.sticks
        .iter()
        .find(|(action, _)| action == "Move")
        .map(|(_, push)| *push)
        .unwrap()
}

#[test]
fn a_thumb_on_the_stick_pushes_move_and_lets_go_when_lifted() {
    let mut controls = controls();
    let [cx, cy] = centre_of(&controls, "Move");
    // Landing a little off the stick still takes it.
    assert!(controls.touch(1, Begin, [cx + 10.0, cy]));
    assert!(controls.touch(1, Change, [cx, cy - 1000.0]));
    let [x, y] = stick(&controls.held());
    assert!(
        x.abs() < 0.01 && (y - 1.0).abs() < 0.01,
        "pushed up: {x} {y}"
    );
    let half = controls
        .layout()
        .control("Move")
        .unwrap()
        .diameter(W, H, [0.0; 4])
        * 0.5;
    controls.touch(1, Change, [cx + half * 0.3, cy]);
    let [x, y] = stick(&controls.held());
    assert!(x > 0.3 && x < 0.5 && y.abs() < 0.01, "half right: {x} {y}");
    assert!(controls.touch(1, End, [cx, cy]));
    assert_eq!(stick(&controls.held()), [0.0, 0.0]);
    assert_eq!(
        controls.take_look(),
        [0.0, 0.0],
        "the stick turned no camera"
    );
}

#[test]
fn buttons_hold_their_action_and_run_toggles() {
    let mut controls = controls();
    let jump = centre_of(&controls, "Jump");
    let run = centre_of(&controls, "Run");
    assert!(controls.touch(1, Begin, jump));
    assert!(controls.held().actions.contains("Jump"));
    // A second finger on another button at the same time.
    assert!(controls.touch(2, Begin, run));
    assert!(controls.touch(2, End, run));
    let held = controls.held();
    assert!(held.actions.contains("Jump") && held.actions.contains("Run"));
    controls.touch(1, End, jump);
    assert_eq!(controls.held().actions, BTreeSet::from(["Run".to_owned()]));
    // Tapped again, Run lets go.
    controls.touch(3, Begin, run);
    controls.touch(3, End, run);
    assert!(controls.held().actions.is_empty());
}

#[test]
fn a_finger_elsewhere_turns_the_camera_and_is_not_taken() {
    let mut controls = controls();
    assert!(!controls.touch(7, Begin, [1200.0, 400.0]));
    assert!(!controls.touch(7, Change, [1230.0, 390.0]));
    assert!(!controls.touch(7, Change, [1250.0, 380.0]));
    assert_eq!(controls.take_look(), [50.0, -20.0]);
    assert_eq!(controls.take_look(), [0.0, 0.0], "taken once");
    assert!(!controls.touch(7, End, [1250.0, 380.0]));
}

#[test]
fn tool_and_prompt_buttons_only_show_when_they_are_needed() {
    let mut controls = controls();
    let fire = centre_of(&controls, "Primary");
    let use_ = centre_of(&controls, "Interact");
    assert!(!controls.touch(1, Begin, fire), "no Tool: Fire isn't there");
    controls.touch(1, End, fire);
    assert!(
        !controls.touch(2, Begin, use_),
        "no prompt: Use isn't there"
    );
    controls.touch(2, End, use_);
    controls.set_context(TouchContext {
        shown: true,
        tool: true,
        prompt: true,
    });
    assert!(controls.touch(3, Begin, fire));
    assert!(controls.touch(4, Begin, use_));
    let held = controls.held();
    assert!(held.actions.contains("Primary") && held.actions.contains("Interact"));
}

#[test]
fn hidden_controls_take_nothing_and_draw_nothing() {
    let mut controls = controls();
    let jump = centre_of(&controls, "Jump");
    controls.touch(1, Begin, jump);
    // The game menu opens: the held button lets go.
    controls.set_context(TouchContext::default());
    assert!(controls.held().actions.is_empty());
    assert!(controls.items().is_empty());
    assert!(!controls.touch(2, Begin, jump));
    assert_eq!(controls.take_look(), [0.0, 0.0]);
}

#[test]
fn the_player_drags_pinches_hides_and_keeps_their_layout() {
    let mut controls = controls();
    controls.begin_editing();
    assert!(controls.editing());
    let jump = centre_of(&controls, "Jump");
    let size = controls.layout().control("Jump").unwrap().size;
    // Drag Jump to the left side.
    assert!(controls.touch(1, Begin, jump));
    assert_eq!(controls.selected(), Some("Jump"));
    controls.touch(1, Change, [400.0, jump[1]]);
    // A second finger pinches it bigger: twice the spread, twice the size.
    controls.touch(2, Begin, [500.0, jump[1]]);
    controls.touch(2, Change, [600.0, jump[1]]);
    controls.touch(2, End, [600.0, jump[1]]);
    controls.touch(1, End, [400.0, jump[1]]);
    let moved = controls.layout().control("Jump").unwrap().clone();
    assert_eq!(moved.corner, axcenity_core::touch::Corner::BottomLeft);
    assert!((moved.centre(W, H, [0.0; 4])[0] - 400.0).abs() < 0.5);
    assert!(
        (moved.size - size * 2.0).abs() < 0.001,
        "{} vs {size}",
        moved.size
    );
    // Hide Crouch with the toolbar.
    let crouch = centre_of(&controls, "Crouch");
    controls.touch(3, Begin, crouch);
    controls.touch(3, End, crouch);
    controls.press_edit_button(EditButton::Hide);
    controls.press_edit_button(EditButton::Bolder);
    controls.press_edit_button(EditButton::Done);
    assert!(!controls.editing());
    let saved = controls.take_saved().expect("Done keeps the edits");
    assert_eq!(saved.opacity, Some(0.7));
    assert!(!saved.controls["Crouch"].visible);
    assert_eq!(saved.controls["Jump"].size, moved.size);
    // The next start comes back the same.
    let again = TouchControls::new(TouchLayout::default(), &saved);
    assert_eq!(again.layout(), controls.layout());
    // A hidden control takes no finger.
    assert!(!controls.touch(4, Begin, crouch));
}

#[test]
fn the_toolbar_works_by_touch_and_reset_brings_back_the_games_layout() {
    let mut controls = controls();
    controls.begin_editing();
    let jump = centre_of(&controls, "Jump");
    controls.touch(1, Begin, jump);
    controls.touch(1, Change, [jump[0] - 300.0, jump[1]]);
    controls.touch(1, End, [jump[0] - 300.0, jump[1]]);
    assert_ne!(controls.layout(), controls.game_layout());
    let reset = controls
        .toolbar()
        .into_iter()
        .find(|(button, _)| *button == EditButton::Reset)
        .unwrap()
        .1;
    let at = [reset.x + reset.width * 0.5, reset.y + reset.height * 0.5];
    controls.touch(2, Begin, at);
    controls.touch(2, End, at);
    assert_eq!(controls.layout(), controls.game_layout());
    // Edit mode draws every control with its name and the toolbar.
    let texts: Vec<String> = controls
        .items()
        .into_iter()
        .filter_map(|item| match item {
            UiDrawItem::Text(text) => Some(text.text),
            _ => None,
        })
        .collect();
    for name in ["Move", "Primary", "Interact", "Done", "Reset"] {
        assert!(texts.iter().any(|text| text == name), "{name} in {texts:?}");
    }
}

#[test]
fn the_safe_area_keeps_controls_off_the_notch() {
    let mut controls = controls();
    let before = centre_of(&controls, "Move");
    controls.set_safe_area([120.0, 0.0, 120.0, 60.0]);
    let control = controls.layout().control("Move").unwrap();
    let after = control.centre(W, H, [120.0, 0.0, 120.0, 60.0]);
    assert!(after[0] > before[0] + 100.0 && after[1] < before[1]);
    // And a finger there takes it.
    assert!(controls.touch(1, Begin, after));
}

#[test]
fn a_new_game_layout_keeps_the_players_edits() {
    let mut controls = controls();
    controls.begin_editing();
    controls.press_edit_button(EditButton::Fainter);
    controls.press_edit_button(EditButton::Done);
    let mut game = TouchLayout::default();
    let mut extra = game.control("Jump").unwrap().clone();
    extra.name = "Dash".to_owned();
    extra.action = "Dash".to_owned();
    game.controls.push(extra);
    controls.set_game_layout(game);
    assert!(controls.layout().control("Dash").is_some());
    assert!((controls.layout().opacity - 0.5).abs() < 0.001);
}
