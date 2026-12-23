//! The game's Screens over the Scene View (production readiness P3.2):
//! hidden while editing, so a HUD isn't over the scene being built; shown in
//! Play, with Viewport > Game UI on, or while one of their elements is
//! selected.

use super::tests::copy_of_example;
use super::ui_designer_tests::{act, drop_in};
use super::*;
use crate::app::command_palette::Command;

fn select(app: &mut EditorApp, ids: &[InstanceId]) {
    app.selection = ids.to_vec();
    app.selected = ids.first().copied();
}

#[test]
fn the_games_screens_show_while_editing_only_when_asked_for_or_selected() {
    let folder = copy_of_example("touched", "game-ui-while-editing");
    let mut app = EditorApp::new(Some(&folder));
    act(&mut app, DesignerAction::NewScreenGui);
    let screen = app.selected.unwrap();
    let health = drop_in(&mut app, Insertable::Frame, screen, [20.0, 20.0]);
    let label = drop_in(&mut app, Insertable::TextLabel, health, [24.0, 24.0]);
    let part = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::Part)
        .expect("the example has a part");

    // Building the scene: the HUD stays out of the way.
    select(&mut app, &[]);
    assert!(!app.game_ui_shown(), "nothing selected");
    select(&mut app, &[part]);
    assert!(!app.game_ui_shown(), "a part selected");

    // The Screen, or anything in it, selected: it shows, to be edited.
    for id in [screen, health, label] {
        select(&mut app, &[id]);
        assert!(app.game_ui_shown(), "{id:?} is in the Screen");
    }
    select(&mut app, &[part, label]);
    assert!(app.game_ui_shown(), "one of several selected is in it");

    // Viewport > Game UI shows it with anything selected, and is kept.
    select(&mut app, &[part]);
    let ctx = egui::Context::default();
    app.run_command(&ctx, Command::GameUi);
    assert!(app.game_ui_shown());
    app.run_command(&ctx, Command::GameUi);
    assert!(!app.game_ui_shown());

    // Play always draws the game's UI.
    app.play();
    assert!(app.game_ui_shown());
    app.stop();
    assert!(!app.game_ui_shown());
}
