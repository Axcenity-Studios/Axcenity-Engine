//! The touch controls in the player: fingers on the stick walk the
//! character and on Jump jump it, with no script; a finger elsewhere turns
//! the camera; a tap on the game's GUI presses its button instead; and a
//! script's `EditTouchControls` opens the edit mode, whose Done keeps the
//! player's layout for this game.

use axcenity_core::UserInputState::{Begin, Change, End};
use axcenity_core::{ClassName, Value};

use super::input_tests::open;
use super::*;

const FRAME: f32 = 1.0 / 60.0;
const SIZE: (u32, u32) = (1280, 720);

impl App {
    /// A touch screen's frame: the fingers, the touch controls, then the
    /// characters, scripts and physics.
    fn touch_frame(&mut self) {
        self.frame_size = winit::dpi::PhysicalSize::new(SIZE.0, SIZE.1);
        self.touch_screen = true;
        self.process_touches(SIZE);
        self.process_ui_mouse_events(SIZE);
        self.step_touch_controls();
        let motion = self.controller_input(FRAME);
        self.sim
            .characters
            .step(&mut self.sim.world, &self.sim.assets, motion, FRAME);
        let events = self.input.take_events(self.pointer);
        self.sim.scripts.input_events(&mut self.sim.world, &events);
        self.sim.scripts.step(&mut self.sim.world, f64::from(FRAME));
        self.sim.characters.keep_kinematic(&mut self.sim.world);
        self.sim.physics.step(&mut self.sim.world, f64::from(FRAME));
        self.sim
            .scripts
            .heartbeat(&mut self.sim.world, f64::from(FRAME));
    }

    fn finger(&mut self, id: u64, state: axcenity_core::UserInputState, at: [f32; 2]) {
        self.touches.push((id, state, at));
    }

    fn centre_of(&self, control: &str) -> [f32; 2] {
        self.input.touch.layout().control(control).unwrap().centre(
            SIZE.0 as f32,
            SIZE.1 as f32,
            [0.0; 4],
        )
    }

    fn character_body(&self) -> Vector3 {
        let model = self
            .sim
            .world
            .find_first_child(self.sim.world.workspace(), "Character")
            .unwrap();
        let body = self.sim.world.find_first_child(model, "Body").unwrap();
        self.sim
            .world
            .get(body)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap()
    }

    fn take_lines(&mut self) -> Vec<String> {
        self.sim
            .scripts
            .take_output()
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    fn local_script(&mut self, name: &str, source: &str) {
        let script = self.sim.world.create(ClassName::LocalScript).unwrap();
        self.sim
            .world
            .set_parent(script, Some(self.sim.world.starter_player_scripts()))
            .unwrap();
        self.sim
            .scripts
            .start_script(&mut self.sim.world, script, name, source);
    }
}

use axcenity_core::Vector3;

#[test]
fn the_stick_walks_jump_jumps_and_another_finger_turns_the_camera() {
    let (mut app, _copy) = open("character", None);
    app.sim
        .scripts
        .set_input_devices(axcenity_script::InputDevices {
            touch: true,
            keyboard: false,
            mouse: false,
        });
    app.local_script(
        "fingers.client.lua",
        r#"
        local InputService = game:GetService("InputService")
        print("touch", InputService.TouchEnabled)
        InputService.TouchStarted:Connect(function(input, processed)
            print("finger", processed)
        end)
        "#,
    );
    for _ in 0..60 {
        app.touch_frame();
    }
    let start = app.character_body();
    // A thumb on the stick, pushed up.
    let stick = app.centre_of("Move");
    app.finger(1, Begin, stick);
    app.touch_frame();
    app.finger(1, Change, [stick[0], stick[1] - 200.0]);
    for _ in 0..30 {
        app.touch_frame();
    }
    let walked = app.character_body();
    let distance = (walked.x - start.x).hypot(walked.z - start.z);
    assert!(distance > 3.0, "{start:?} -> {walked:?}");
    app.finger(1, End, [stick[0], stick[1] - 200.0]);
    for _ in 0..30 {
        app.touch_frame();
    }
    let still = app.character_body();
    for _ in 0..10 {
        app.touch_frame();
    }
    let after = app.character_body();
    assert!(
        (after.x - still.x).hypot(after.z - still.z) < 0.2,
        "lifting the thumb stops it"
    );
    // Jump.
    let floor = after.y;
    let jump = app.centre_of("Jump");
    app.finger(2, Begin, jump);
    app.touch_frame();
    app.finger(2, End, jump);
    let mut highest = floor;
    for _ in 0..20 {
        app.touch_frame();
        highest = highest.max(app.character_body().y);
    }
    assert!(highest > floor + 0.5, "{floor} -> {highest}");
    // A finger in the middle of the screen turns the camera, as the mouse.
    app.finger(3, Begin, [640.0, 300.0]);
    app.process_touches(SIZE);
    app.finger(3, Change, [700.0, 300.0]);
    app.process_touches(SIZE);
    app.step_touch_controls();
    assert!(app.look_dx > 10.0, "{}", app.look_dx);
    app.finger(3, End, [700.0, 300.0]);
    app.touch_frame();
    let lines = app.take_lines();
    let fingers: Vec<&str> = lines
        .iter()
        .filter(|line| line.starts_with("finger") || line.starts_with("touch"))
        .map(String::as_str)
        .collect();
    // The stick's and Jump's fingers were the controls'; the camera's the game's.
    assert_eq!(
        fingers,
        [
            "touch\ttrue",
            "finger\ttrue",
            "finger\ttrue",
            "finger\tfalse"
        ]
    );
}

#[test]
fn a_tap_on_the_games_gui_presses_its_button_and_not_the_controls() {
    let (mut app, _copy) = open("menu", None);
    let play = app
        .sim
        .world
        .find_first_descendant(app.sim.world.workspace(), "Play")
        .unwrap();
    app.local_script(
        "play.client.lua",
        r#"
        local play = workspace:FindFirstChild("Play", true)
        play.Activated:Connect(function() play:SetAttribute("Played", true) end)
        game:GetService("InputService").TouchStarted:Connect(function(input, processed)
            play:SetAttribute("FingerProcessed", processed)
        end)
        "#,
    );
    let layout = axcenity_ui::layout_ui_interactive(
        &app.sim.world,
        SIZE.0,
        SIZE.1,
        &app.stylesheets,
        UiInput::default(),
        None,
    );
    let rect = layout.element(play).unwrap().rect;
    let on_play = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];
    app.finger(5, Begin, on_play);
    app.touch_frame();
    app.finger(5, End, on_play);
    app.touch_frame();
    let attribute = |name: &str| {
        app.sim
            .world
            .get(play)
            .and_then(|button| button.attribute(name))
            .cloned()
    };
    assert_eq!(attribute("Played"), Some(Value::Bool(true)));
    assert_eq!(attribute("FingerProcessed"), Some(Value::Bool(true)));
    assert!(app.gui_finger.is_none());
}

#[test]
fn edit_touch_controls_opens_the_edit_mode_and_done_keeps_the_layout() {
    let (mut app, _copy) = open("character", None);
    let data = std::env::temp_dir().join(format!(
        "axcenity-player-touch-edits-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&data);
    app.data_folder = Some(data.clone());
    app.local_script(
        "edit.client.lua",
        r#"game:GetService("GuiService"):EditTouchControls()"#,
    );
    app.touch_frame();
    assert!(app.input.touch.editing());
    // Drag Jump to the top left, then Done.
    let jump = app.centre_of("Jump");
    app.finger(1, Begin, jump);
    app.touch_frame();
    app.finger(1, Change, [200.0, 200.0]);
    app.touch_frame();
    app.finger(1, End, [200.0, 200.0]);
    app.touch_frame();
    assert!(app.character_body().y.is_finite());
    app.input
        .touch
        .press_edit_button(axcenity_ui::EditButton::Done);
    app.touch_frame();
    assert!(!app.input.touch.editing());
    let kept = touch::load_edits(Some(&data));
    let edit = kept.controls.get("Jump").expect("saved for this game");
    assert_eq!(edit.corner, axcenity_core::touch::Corner::TopLeft);
    let again = axcenity_ui::TouchControls::new(app.touch_layout.clone(), &kept);
    assert_eq!(again.layout(), app.input.touch.layout());
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn no_touch_screen_shows_no_controls() {
    let (mut app, _copy) = open("character", None);
    app.frame_size = winit::dpi::PhysicalSize::new(SIZE.0, SIZE.1);
    app.step_touch_controls();
    assert!(app.input.touch.items().is_empty());
    app.touch_screen = true;
    app.step_touch_controls();
    assert!(!app.input.touch.items().is_empty());
    // A game that draws its own turns them off.
    app.local_script(
        "own.client.lua",
        r#"game:GetService("GuiService").TouchControlsEnabled = false"#,
    );
    app.step_touch_controls();
    assert!(app.input.touch.items().is_empty());
}

/// Pictures of the touch controls over a game, on a 20:9 phone screen:
/// as they start, with a Tool in hand and a prompt showing while a thumb
/// pushes the stick, and the edit mode. Run by hand after changing their
/// look:
///
/// ```text
/// AXCENITY_SHOTS=/some/folder cargo test -p axcenity-player write_touch_controls_shots -- --ignored
/// ```
#[test]
#[ignore = "draws the touch controls' pictures; run by hand after changing their look"]
fn write_touch_controls_shots() {
    use axcenity_render::TextureRenderer;
    const VIEW: (u32, u32) = (1600, 720);
    let (device, queue) = super::tests::test_gpu().expect("a GPU to draw with");
    let out = std::env::var_os("AXCENITY_SHOTS").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/touch-controls-shots")
        },
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&out).unwrap();
    let (app, _copy) = open("character", None);
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 6.0, 14.0),
        look_at: Vec3::new(0.0, 2.0, 0.0),
        fov_y_degrees: 70.0,
    };
    let mut renderer = TextureRenderer::new(&device, &queue, VIEW.0, VIEW.1);
    let mut controls = axcenity_ui::TouchControls::default();
    controls.set_screen(VIEW.0 as f32, VIEW.1 as f32);
    let shown = axcenity_ui::TouchContext {
        shown: true,
        ..Default::default()
    };
    let mut shots: Vec<(&str, axcenity_ui::TouchControls)> = Vec::new();
    controls.set_context(shown);
    shots.push(("start", controls.clone()));
    controls.set_context(axcenity_ui::TouchContext {
        shown: true,
        tool: true,
        prompt: true,
    });
    let centre = |controls: &axcenity_ui::TouchControls, name: &str| {
        controls
            .layout()
            .control(name)
            .unwrap()
            .centre(VIEW.0 as f32, VIEW.1 as f32, [0.0; 4])
    };
    let stick = centre(&controls, "Move");
    controls.touch(1, Begin, stick);
    controls.touch(1, Change, [stick[0] + 40.0, stick[1] - 60.0]);
    let fire = centre(&controls, "Primary");
    controls.touch(2, Begin, fire);
    shots.push(("tool-and-prompt", controls.clone()));
    let mut editing = axcenity_ui::TouchControls::default();
    editing.set_screen(VIEW.0 as f32, VIEW.1 as f32);
    editing.set_context(shown);
    editing.begin_editing();
    let jump = centre(&editing, "Jump");
    editing.touch(1, Begin, jump);
    editing.touch(1, End, jump);
    shots.push(("edit-mode", editing));
    for (name, controls) in shots {
        let mut interaction = axcenity_ui::UiInteraction::default();
        for _ in 0..2 {
            let (mut draw_list, _) = axcenity_scene::build_draw_list_with_ui_interaction(
                &app.sim.world,
                &app.sim.assets,
                camera,
                VIEW,
                &[],
                axcenity_scene::UiFrame {
                    interaction: &mut interaction,
                    input: axcenity_ui::UiInput::default(),
                    seconds: 0.5,
                    seen_from: None,
                },
                &axcenity_scene::Poses::new(),
                &mut axcenity_scene::TerrainCache::new(),
            );
            draw_list.ui.extend(controls.items());
            renderer.render(&draw_list).unwrap();
        }
        super::tests::write_png(
            &out.join(format!("touch-{name}.png")),
            &renderer.read_pixels(),
            VIEW,
        );
    }
}

/// Records a finger as the window reports it (`window.rs`'s Touch arm).
fn window_finger(app: &mut App, id: u64, state: axcenity_core::UserInputState, at: [f32; 2]) {
    super::window::follow_finger(&mut app.fingers, id, state, at);
    app.finger(id, state, at);
}

#[test]
fn going_to_the_background_lets_go_of_the_stick_and_the_game_waits() {
    let (mut app, _copy) = open("character", None);
    app.local_script(
        "ends.client.lua",
        r#"
        local InputService = game:GetService("InputService")
        InputService.TouchEnded:Connect(function(input)
            print("ended", input.UserInputState.Name)
        end)
        "#,
    );
    for _ in 0..60 {
        app.touch_frame();
    }
    let stick = app.centre_of("Move");
    window_finger(&mut app, 1, Begin, stick);
    app.touch_frame();
    window_finger(&mut app, 1, Change, [stick[0], stick[1] - 200.0]);
    for _ in 0..20 {
        app.touch_frame();
    }
    app.take_lines();
    assert_eq!(app.fingers.len(), 1, "the thumb is down");

    // The phone's home button: the thumb never lifts as far as the game knows.
    app.go_to_background();
    assert!(app.backgrounded);
    assert!(app.fingers.is_empty());
    app.go_to_background();
    app.come_back();
    assert!(!app.backgrounded);
    assert!(app.last_frame.is_none(), "the time away isn't a frame");
    for _ in 0..30 {
        app.touch_frame();
    }
    assert!(
        app.take_lines().iter().any(|line| line == "ended\tCancel"),
        "scripts hear the thumb let go of"
    );
    let still = app.character_body();
    for _ in 0..10 {
        app.touch_frame();
    }
    let after = app.character_body();
    assert!(
        (after.x - still.x).hypot(after.z - still.z) < 0.2,
        "the stick is let go of, so the character stops: {still:?} -> {after:?}"
    );
}

#[test]
fn the_safe_area_comes_from_the_phone_host() {
    let (mut app, _copy) = open("character", None);
    app.safe_area = Some(Box::new(|| Some([90.0, 0.0, 90.0, 40.0])));
    app.update_safe_area();
    assert_eq!(app.input.touch.safe_area(), [90.0, 0.0, 90.0, 40.0]);
    // A host with no answer this time keeps the last one.
    app.safe_area = Some(Box::new(|| None));
    app.update_safe_area();
    assert_eq!(app.input.touch.safe_area(), [90.0, 0.0, 90.0, 40.0]);
}
