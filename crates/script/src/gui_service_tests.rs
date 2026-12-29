//! `GuiService` (the game UI settings), the `UI/…` settings and slots that
//! keep them, `AccessibleName`, and reduced motion for UI tweens.

use std::path::PathBuf;

use axcenity_core::{ClassName, InstanceId, UiSettings, Value, World};

use super::*;

fn save_folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-script-ui-settings-{test}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn add(world: &mut World, class: ClassName, parent: InstanceId, name: &str) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A Part `Block` and a ScreenGui `Hud` with a Frame `Menu` holding a
/// TextButton `Play`.
fn level() -> (World, InstanceId, InstanceId, InstanceId) {
    let mut world = World::new();
    let workspace = world.workspace();
    let block = add(&mut world, ClassName::Part, workspace, "Block");
    let hud = add(&mut world, ClassName::ScreenGui, workspace, "Hud");
    let menu = add(&mut world, ClassName::Frame, hud, "Menu");
    let play = add(&mut world, ClassName::TextButton, menu, "Play");
    (world, block, menu, play)
}

fn run(runtime: &mut ScriptRuntime, world: &mut World, class: ClassName, source: &str) {
    let parent = match class {
        ClassName::LocalScript => world.starter_player_scripts(),
        _ => world.server_script_service(),
    };
    let script = add(world, class, parent, "Settings");
    runtime.start_script(world, script, "scripts/Settings.lua", source);
}

fn output(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text,
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

#[test]
fn gui_service_reads_and_sets_the_game_ui_settings_on_both_sides() {
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local GuiService = game:GetService("GuiService")
        print(GuiService.TextScale, GuiService.HighContrast, GuiService.ReducedMotion)
        GuiService.TextScale = 1.2
        GuiService.HighContrast = true
        game.GuiService.ReducedMotion = true
        print(GuiService.TextScale, GuiService.HighContrast, GuiService.ReducedMotion, GuiService)
        "#,
    );
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"print(game:GetService("GuiService").TextScale)"#,
    );
    assert_eq!(
        output(&mut runtime),
        ["1\tfalse\tfalse", "1.2\ttrue\ttrue\tGuiService", "1.2"]
    );
    assert_eq!(
        world.ui_settings(),
        UiSettings {
            text_scale: 1.2,
            high_contrast: true,
            reduced_motion: true,
            ..UiSettings::default()
        }
    );
}

#[test]
fn a_wrong_game_ui_setting_is_an_error_and_changes_nothing() {
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local GuiService = game:GetService("GuiService")
        print(pcall(function() GuiService.TextScale = 10 end))
        print(pcall(function() GuiService.TextScale = "big" end))
        print(pcall(function() GuiService.HighContrast = 1 end))
        print(pcall(function() game.SaveService:SetSetting("UI/Colours", true) end))
        print(pcall(function() game.SaveService:SetSetting("UI/TextScale", 0.1) end))
        "#,
    );
    let output = output(&mut runtime);
    assert!(
        output[0].ends_with("GuiService.TextScale must be a number from 0.5 to 3, not 10"),
        "{}",
        output[0]
    );
    assert!(output[1].ends_with("not a string"), "{}", output[1]);
    assert!(
        output[2].ends_with("GuiService.HighContrast must be true or false, not 1"),
        "{}",
        output[2]
    );
    assert!(
        output[3].ends_with(
            "\"UI/Colours\" isn't a game UI setting; the UI/ settings are UI/TextScale, \
             UI/HighContrast, UI/ReducedMotion, UI/Captions, UI/CaptionSounds"
        ),
        "{}",
        output[3]
    );
    assert!(
        output[4].ends_with("UI/TextScale must be a number from 0.5 to 3"),
        "{}",
        output[4]
    );
    assert_eq!(world.ui_settings(), UiSettings::default());
}

#[test]
fn the_ui_settings_are_save_settings_kept_in_a_slot_and_restored_on_load() {
    let folder = save_folder("slot");
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    runtime.set_save_folder(Some(folder.clone()));
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local GuiService = game:GetService("GuiService")
        local SaveService = game:GetService("SaveService")
        GuiService.TextScale = 1.5
        SaveService:SetSetting("UI/HighContrast", true)
        SaveService:SetSetting("Volume", 0.25)
        print(SaveService:GetSetting("UI/TextScale"), GuiService.HighContrast)
        SaveService:SaveSlot(1)
        GuiService.TextScale = 1
        GuiService.HighContrast = false
        SaveService:SetSetting("UI/ReducedMotion", true)
        SaveService:SetSetting("UI/ReducedMotion", nil)
        print(GuiService.TextScale, GuiService.HighContrast, GuiService.ReducedMotion)
        SaveService:LoadSlot(1)
        print(GuiService.TextScale, GuiService.HighContrast, SaveService:GetSetting("Volume"))
        "#,
    );
    assert_eq!(
        output(&mut runtime),
        ["1.5\ttrue", "1\tfalse\tfalse", "1.5\ttrue\t0.25"]
    );
    let slot = std::fs::read_to_string(folder.join("slot-1.json")).unwrap();
    for line in [
        "\"UI/TextScale\": 1.5",
        "\"UI/HighContrast\": true",
        "\"UI/ReducedMotion\": false",
        "\"Volume\": 0.25",
        "\"version\": 2",
    ] {
        assert!(slot.contains(line), "{line} in {slot}");
    }

    // A new game loads the slot and starts with the player's settings.
    let (mut fresh, ..) = level();
    let mut runtime = ScriptRuntime::new();
    runtime.set_save_folder(Some(folder.clone()));
    run(
        &mut runtime,
        &mut fresh,
        ClassName::Script,
        r#"game.SaveService:LoadSlot(1)"#,
    );
    assert_eq!(output(&mut runtime), Vec::<String>::new());
    assert_eq!(fresh.ui_settings().text_scale, 1.5);
    assert!(fresh.ui_settings().high_contrast);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_script_reads_each_controls_accessible_name_which_defaults_to_its_name() {
    let (mut world, _, menu, play) = level();
    world
        .set_property(play, "AccessibleName", Value::String("Start game".into()))
        .unwrap();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local menu = world.Hud.Menu
        print(menu.AccessibleName, menu.Play.AccessibleName)
        menu.AccessibleName = "Main menu"
        menu.Play.AccessibleName = ""
        print(menu.AccessibleName, menu.Play.AccessibleName)
        print(pcall(function() return world.Block.AccessibleName end))
        "#,
    );
    let output = output(&mut runtime);
    assert_eq!(output[..2], ["Menu\tStart game", "Main menu\tPlay"]);
    assert!(output[2].starts_with("false"), "{}", output[2]);
    assert_eq!(
        world.get(menu).unwrap().property("AccessibleName"),
        Some(&Value::String("Main menu".into()))
    );
}

#[test]
fn reduced_motion_ends_a_ui_tween_at_once_and_leaves_a_part_tween_alone() {
    let (mut world, block, menu, _) = level();
    let mut settings = world.ui_settings();
    settings.reduced_motion = true;
    world.set_ui_settings(settings);
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local TweenService = game:GetService("TweenService")
        local info = TweenInfo.new(1, Enum.EasingStyle.Quad, Enum.EasingDirection.Out)
        local move = TweenService:Create(world.Block, info, {Position = Vector3.new(10, 0, 0)})
        local fade = TweenService:Create(world.Hud.Menu, info, {BackgroundTransparency = 1})
        local pulse = TweenService:Create(world.Hud.Menu.Play, TweenInfo.new(0.5, Enum.EasingStyle.Linear, Enum.EasingDirection.Out, -1, true), {Rotation = 20})
        fade.Completed:Connect(function(state) print("faded", state) end)
        pulse.Completed:Connect(function(state) print("pulsed", state) end)
        move:Play()
        fade:Play()
        pulse:Play()
        "#,
    );
    runtime.step(&mut world, 0.1);
    let number = |world: &World, id: InstanceId, name: &str| {
        world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_number)
            .unwrap()
    };
    assert_eq!(number(&world, menu, "BackgroundTransparency"), 1.0);
    let position = world.get(block).unwrap().property("Position").cloned();
    let Some(Value::Vector3(position)) = position else {
        panic!("{position:?}");
    };
    assert!(
        position.x > 0.0 && position.x < 10.0,
        "the part still moves: {position:?}"
    );
    runtime.step(&mut world, 0.0);
    assert_eq!(
        output(&mut runtime),
        [
            "faded\tEnum.PlaybackState.Completed",
            "pulsed\tEnum.PlaybackState.Completed"
        ]
    );
    // A forever tween that goes there and back ends where it started.
    let play = world
        .find_first_child(menu, "Play")
        .expect("the button is there");
    assert_eq!(number(&world, play, "Rotation"), 0.0);
}

/// `GuiService.MenuIsOpen`: while a LocalScript's game menu is open the
/// cursor is free whatever `MouseBehavior` asks, the character stands
/// still, and the game's scripts hear input as processed. `LeaveGame`
/// is a request the host takes once.
#[test]
fn an_open_game_menu_frees_the_cursor_holds_the_character_and_processes_input() {
    use axcenity_core::input::{InputEvent, InputKind};
    use axcenity_core::{KeyCode, MouseBehavior};
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local GuiService = game:GetService("GuiService")
        local InputService = game:GetService("InputService")
        InputService.MouseBehavior = Enum.MouseBehavior.LockCenter
        InputService.MouseIconEnabled = false
        print("closed", GuiService.MenuIsOpen)
        InputService.InputBegan:Connect(function(input, processed)
            print(input.KeyCode.Name, processed)
            if input.KeyCode == Enum.KeyCode.M then
                GuiService.MenuIsOpen = not GuiService.MenuIsOpen
            elseif input.KeyCode == Enum.KeyCode.Q then
                GuiService:LeaveGame()
            end
        end)
        "#,
    );
    // A press and its release.
    let press = |key| [true, false].map(|pressed| InputEvent::new(InputKind::Key { key, pressed }));
    assert!(!runtime.menu_open());
    assert_eq!(runtime.mouse(), (MouseBehavior::LockCenter, false));
    runtime.input_events(&mut world, &press(KeyCode::M));
    assert!(runtime.menu_open());
    assert_eq!(runtime.mouse(), (MouseBehavior::Default, true));
    assert!(runtime.movement_locked(&world));
    runtime.input_events(&mut world, &press(KeyCode::W));
    assert!(!runtime.take_leave_request());
    runtime.input_events(&mut world, &press(KeyCode::Q));
    assert!(runtime.take_leave_request());
    assert!(!runtime.take_leave_request(), "taken once");
    runtime.input_events(&mut world, &press(KeyCode::M));
    assert!(!runtime.menu_open());
    assert_eq!(runtime.mouse(), (MouseBehavior::LockCenter, false));
    assert!(!runtime.movement_locked(&world));
    assert_eq!(
        output(&mut runtime),
        ["closed\tfalse", "M\tfalse", "W\ttrue", "Q\ttrue", "M\ttrue",]
    );
}

#[test]
fn the_game_menu_belongs_to_local_scripts() {
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local GuiService = game:GetService("GuiService")
        print(pcall(function() GuiService.MenuIsOpen = true end))
        print(pcall(function() GuiService:LeaveGame() end))
        "#,
    );
    let lines = output(&mut runtime);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("false\t")
            && lines[0].contains("MenuIsOpen only works in a ClientScript")
    );
    assert!(
        lines[1].starts_with("false\t")
            && lines[1].contains("LeaveGame only works in a ClientScript")
    );
    assert!(!runtime.menu_open());
    assert!(!runtime.take_leave_request());
}

/// `Enum.X:GetEnumItems()` lists every choice in order, as a settings
/// menu's Dropdown shows them.
#[test]
fn enum_items_list_every_choice_in_order() {
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local names = {}
        for _, item in Enum.GraphicsQuality:GetEnumItems() do
            table.insert(names, item.Name)
        end
        print(table.concat(names, ","), Enum.GraphicsQuality:GetEnumItems()[2] == Enum.GraphicsQuality.Low)
        "#,
    );
    assert_eq!(
        output(&mut runtime),
        ["Automatic,Low,Medium,High,Ultra\ttrue"]
    );
}

/// The touch controls' script side: `InputService.TouchEnabled` and the
/// other devices come from the host, `GuiService.TouchControlsEnabled`
/// turns the engine's controls off, `EditTouchControls` is a request the
/// host takes once, and an action bound with `createTouchButton` gets a
/// button whose presses call its handler with a Touch InputObject.
#[test]
fn touch_controls_follow_the_device_and_scripts_add_buttons() {
    let (mut world, ..) = level();
    let mut runtime = ScriptRuntime::new();
    runtime.set_input_devices(crate::InputDevices {
        touch: true,
        keyboard: false,
        mouse: false,
    });
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local GuiService = game:GetService("GuiService")
        local InputService = game:GetService("InputService")
        local ActionService = game:GetService("ActionService")
        print(InputService.TouchEnabled, InputService.KeyboardEnabled, InputService.MouseEnabled)
        print(GuiService.TouchControlsEnabled)
        GuiService.TouchControlsEnabled = false
        GuiService:EditTouchControls()
        ActionService:BindAction("Reload", function(name, state, input)
            print(name, state.Name, input.UserInputType.Name)
        end, true, Enum.KeyCode.R)
        ActionService:BindAction("Wave", function() end, false, Enum.KeyCode.G)
        ActionService:BindAction("Dash", function() end, true, Enum.KeyCode.Q)
        ActionService:SetTitle("Dash", "Go!")
        print(pcall(function() GuiService.TouchControlsEnabled = "no" end))
        "#,
    );
    assert!(!runtime.touch_controls_enabled());
    assert!(runtime.take_touch_edit_request());
    assert!(!runtime.take_touch_edit_request(), "taken once");
    assert_eq!(
        runtime.touch_buttons(),
        [
            ("Reload".to_owned(), "Reload".to_owned()),
            ("Dash".to_owned(), "Go!".to_owned())
        ]
    );
    runtime.press_touch_button(&mut world, "Reload", true, [10.0, 20.0]);
    runtime.press_touch_button(&mut world, "Reload", false, [10.0, 20.0]);
    runtime.press_touch_button(&mut world, "Wave", true, [0.0, 0.0]);
    let lines = output(&mut runtime);
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[..2], ["true\tfalse\tfalse", "true"]);
    assert!(
        lines[2].starts_with("false\t")
            && lines[2].contains("TouchControlsEnabled must be true or false"),
        "{lines:?}"
    );
    assert_eq!(lines[3..], ["Reload\tBegin\tTouch", "Reload\tEnd\tTouch"]);
}

#[test]
fn captions_start_on_for_speech_and_a_settings_menu_can_change_them() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
        local GuiService = game:GetService("GuiService")
        print(GuiService.Captions, GuiService.CaptionSounds)
        GuiService.CaptionSounds = true
        GuiService.Captions = false
        print(pcall(function() GuiService.Captions = "off" end))
        "#,
    );
    let output = output(&mut runtime);
    assert_eq!(output[0], "true\tfalse");
    assert!(
        output[1].ends_with("GuiService.Captions must be true or false, not a string"),
        "{}",
        output[1]
    );
    let settings = world.ui_settings();
    assert!(!settings.captions && settings.caption_sounds);
}
