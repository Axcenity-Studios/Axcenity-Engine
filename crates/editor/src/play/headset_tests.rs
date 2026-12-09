//! What Play in a VR headset tells the game, with no headset: the scripts
//! of the device shown hear of it, and the turn stick is read apart from
//! the mouse.

use axcenity_core::input::InputKind;
use axcenity_core::{ClassName, KeyCode, World};
use axcenity_project::{LoadingScreen, ScriptFile};
use axcenity_script::{BreakpointRules, XrMoveMode, XrSettings};

use super::super::*;
use crate::play::multi::{Play, PlaySettings, PlayView};

fn said(output: &Output, text: &str) -> bool {
    output.lines().iter().any(|line| line.text == text)
}

#[test]
fn only_the_shown_devices_scripts_hear_of_the_headset_and_how_its_wearer_moves() {
    let mut world = World::new();
    let local = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(local, Some(world.starter_player_scripts()))
        .unwrap();
    let client = ScriptFile {
        instance: local,
        path: "scripts/headset.client.lua".to_owned(),
        source: "local me = game.Players.LocalPlayer\n\
                 local settings = game:GetService('UserGameSettings')\n\
                 local was\n\
                 while true do\n\
                     if settings.XRActive ~= was then\n\
                         was = settings.XRActive\n\
                         print(me.Name, 'in a headset:', was, settings.XRMoveMode.Name)\n\
                     end\n\
                     task.wait()\n\
                 end"
        .to_owned(),
    };
    let mut output = Output::default();
    let mut play = Play::start(
        &world,
        &[client],
        &Breakpoints::new(),
        &BreakpointRules::new(),
        &mut output,
        Assets::default(),
        CameraState::default(),
        &LoadingScreen::default(),
        &InputMap::default(),
        None,
        &GraphicsSettings::default(),
        &Capabilities::default(),
        PlayLevels::default(),
        PlaySettings {
            clients: 2,
            ..PlaySettings::default()
        },
    )
    .unwrap();
    let frames = |play: &mut Play, output: &mut Output| {
        for _ in 0..90 {
            play.frame(
                1.0 / 60.0,
                &[],
                MoveInput::default(),
                CameraState::default(),
                output,
            )
            .unwrap();
        }
    };
    frames(&mut play, &mut output);
    let lines = |output: &Output| -> Vec<String> {
        output.lines().iter().map(|l| l.text.clone()).collect()
    };
    assert!(
        said(&output, "Player\tin a headset:\tfalse\tTeleport"),
        "{:#?}",
        lines(&output)
    );
    // The other device's lines end with whose they are.
    let other =
        |output: &Output, text: &str| lines(output).iter().any(|line| line.starts_with(text));
    assert!(
        other(&output, "Player2\tin a headset:\tfalse\tTeleport"),
        "{:#?}",
        lines(&output)
    );

    // The device the Scene View shows is the one played in the headset.
    play.set_view(PlayView::Client(0));
    let smooth = XrSettings {
        mode: XrMoveMode::Smooth,
        ..XrSettings::default()
    };
    play.set_headset(smooth, true);
    frames(&mut play, &mut output);
    assert!(
        said(&output, "Player\tin a headset:\ttrue\tSmooth"),
        "{:#?}",
        lines(&output)
    );
    assert!(
        !lines(&output)
            .iter()
            .any(|line| line.starts_with("Player2\tin a headset:\ttrue"))
    );

    // Stop, Play Here or the headset going: the game plays on without.
    play.set_headset(smooth, false);
    frames(&mut play, &mut output);
    assert!(said(&output, "Player\tin a headset:\tfalse\tSmooth"));
}

#[test]
fn no_wearer_is_standing_while_the_server_is_shown_or_a_script_holds_the_camera() {
    let world = World::new();
    let mut output = Output::default();
    let mut play = Play::start(
        &world,
        &[],
        &Breakpoints::new(),
        &BreakpointRules::new(),
        &mut output,
        Assets::default(),
        CameraState::default(),
        &LoadingScreen::default(),
        &InputMap::default(),
        None,
        &GraphicsSettings::default(),
        &Capabilities::default(),
        PlayLevels::default(),
        PlaySettings {
            clients: 2,
            ..PlaySettings::default()
        },
    )
    .unwrap();
    for _ in 0..30 {
        play.frame(
            1.0 / 60.0,
            &[],
            MoveInput::default(),
            CameraState::default(),
            &mut output,
        )
        .unwrap();
    }
    // A player's character: the wearer stands where it does, and its own
    // parts are the ones the headset doesn't draw.
    play.set_view(PlayView::Client(0));
    assert!(play.wearer_standing().is_some());
    assert!(!play.wearer_parts().is_empty());
    // The server's view has no character of the wearer's.
    play.set_view(PlayView::Server);
    assert!(play.wearer_standing().is_none());
}

#[test]
fn the_turn_stick_is_read_without_the_mouse() {
    let map = InputMap::default();
    let mut keys = GameKeys::default();
    assert_eq!(keys.look_sticks(&map), [0.0, 0.0]);
    keys.follow(&[
        InputEvent::new(InputKind::PadStick {
            pad: 0,
            stick: KeyCode::Thumbstick2,
            position: [1.0, 0.0],
        }),
        // The mouse turns the camera on a monitor, never a headset.
        InputEvent::new(InputKind::MouseMove {
            position: [10.0, 10.0],
            delta: [40.0, 0.0],
        }),
    ]);
    assert_eq!(keys.look_sticks(&map), [1.0, 0.0]);
    keys.follow(&[InputEvent::new(InputKind::PadStick {
        pad: 0,
        stick: KeyCode::Thumbstick2,
        position: [0.0, 0.0],
    })]);
    assert_eq!(keys.look_sticks(&map), [0.0, 0.0]);
}
