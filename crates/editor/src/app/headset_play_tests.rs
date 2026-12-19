//! Play in a VR headset, as far as it goes with no headset to play in:
//! the wait for one, what it answers, and letting go of the wait. The
//! tests answer for the headset themselves (`look_for_headset`); a game
//! in a real one is checked by hand (`docs/research/vr-play/README.md`).

use super::*;
use crate::app::tests::{drawn_texts, example};
use crate::output::OutputKind;

fn frame(app: &mut EditorApp, ctx: &egui::Context) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1440.0, 900.0),
        )),
        ..Default::default()
    };
    crate::theme::run(ctx, input, |ui| app.frame(ui, None))
}

fn says(output: &egui::FullOutput, text: &str) -> bool {
    drawn_texts(output)
        .iter()
        .any(|(drawn, _)| drawn.contains(text))
}

/// Whether the Scene View shows the wait for the headset (the Console
/// says a line much like its heading).
fn waits(output: &egui::FullOutput) -> bool {
    says(output, "Play starts in the headset when it answers")
}

/// The headset's runtime answering that there is no headset.
fn answer_none(app: &EditorApp) {
    let start = app.headset_start.as_ref().expect("a headset looked for");
    let answers = start.answers.as_ref().expect("tests answer for it");
    answers
        .send(Err(anyhow::anyhow!("no OpenXR runtime is set up")))
        .unwrap();
}

fn errors(app: &EditorApp) -> Vec<&str> {
    app.output
        .lines()
        .iter()
        .filter(|line| line.kind == OutputKind::Error)
        .map(|line| line.text.as_str())
        .collect()
}

#[test]
fn play_in_the_headset_waits_for_it_and_says_so_when_there_is_none() {
    if !PlayWindow::Headset.offered() {
        return;
    }
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    frame(&mut app, &ctx);

    app.play_in(PlayWindow::Headset);
    // Play starts when the headset answers, not before.
    assert!(!app.playing());
    assert!(app.headset_waited_for() && app.headset_shown());
    // The Mocap view can't take the headset meanwhile.
    assert!(app.animation.headset_lent());
    let output = frame(&mut app, &ctx);
    assert!(says(&output, "Looking for the VR headset") && waits(&output));
    assert!(says(&output, "Play Here") && says(&output, "Cancel"));
    assert!(!app.playing());

    answer_none(&app);
    let output = frame(&mut app, &ctx);
    assert!(!app.playing() && !app.headset_shown());
    assert!(!waits(&output));
    let errors = errors(&app);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("Play in the VR headset didn't start: no OpenXR runtime is set up"));
    assert!(errors[0].contains("Play ▸ Scene View plays without it"));
    assert!(!app.animation.headset_lent());
    // The Play menu's pick stays, for the next Play with the headset on.
    assert_eq!(app.play_window, PlayWindow::Headset);
}

#[test]
fn cancel_and_stop_let_go_of_the_wait_and_a_late_answer_says_nothing() {
    if !PlayWindow::Headset.offered() {
        return;
    }
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    frame(&mut app, &ctx);

    app.play_in(PlayWindow::Headset);
    app.cancel_headset();
    assert!(!app.headset_shown());
    let output = frame(&mut app, &ctx);
    assert!(!waits(&output));
    // Asked for again before the first look answered: the same look.
    app.play();
    assert!(app.headset_waited_for() && !app.playing());
    app.stop();
    assert!(!app.headset_shown());

    // The look answers after nobody waits for it.
    answer_none(&app);
    frame(&mut app, &ctx);
    assert!(app.headset_start.is_none());
    assert!(errors(&app).is_empty(), "{:?}", errors(&app));
    assert!(!app.animation.headset_lent());
    assert!(!app.playing());
}

#[test]
fn play_here_plays_in_the_scene_view_this_once_instead_of_waiting() {
    if !PlayWindow::Headset.offered() {
        return;
    }
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    frame(&mut app, &ctx);

    app.play_in(PlayWindow::Headset);
    frame(&mut app, &ctx);
    app.play_here_once();
    assert!(app.playing());
    assert!(!app.headset_shown() && !app.in_headset());
    assert_eq!(app.play_window, PlayWindow::Headset);
    let output = frame(&mut app, &ctx);
    assert!(!waits(&output));

    // A headset that answers now is let go, and the game plays on here.
    answer_none(&app);
    frame(&mut app, &ctx);
    assert!(app.playing() && !app.in_headset());
    assert!(errors(&app).is_empty(), "{:?}", errors(&app));
    app.stop();
}

#[test]
fn a_game_playing_can_be_sent_to_the_headset_and_plays_on_without_one() {
    if !PlayWindow::Headset.offered() {
        return;
    }
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    frame(&mut app, &ctx);

    app.play();
    assert!(app.playing());
    // The Play menu's VR Headset entry while the game plays.
    app.play_in(PlayWindow::Headset);
    assert!(app.playing() && app.headset_waited_for());
    let output = frame(&mut app, &ctx);
    assert!(says(&output, "Looking for the VR headset") && waits(&output));

    answer_none(&app);
    let output = frame(&mut app, &ctx);
    assert!(app.playing() && !app.headset_shown());
    assert!(!waits(&output));
    assert_eq!(errors(&app).len(), 1);
    app.stop();
}

/// A game without a menu of its own gets the built-in game menu in the
/// headset, for that Play only (`docs/research/vr-play/README.md`). With no
/// headset here, Play starts as it does once one has answered.
#[test]
fn a_game_without_a_menu_gets_the_built_in_one_in_the_headset_for_that_play() {
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    frame(&mut app, &ctx);
    let menu_in =
        |world: &axcenity_core::World| world.find_first_descendant(world.root(), "GameMenu");
    let built_in_sheet = |app: &EditorApp| {
        app.project
            .as_ref()
            .unwrap()
            .stylesheets
            .iter()
            .any(|sheet| sheet.path() == axcenity_project::BUILT_IN_MENU_CSS)
    };

    // In the Scene View the game plays as it is.
    app.play();
    assert!(menu_in(app.play.as_ref().unwrap().server().world()).is_none());
    assert!(!built_in_sheet(&app));
    app.stop();

    app.play_window = PlayWindow::Headset;
    app.start_session(None);
    assert!(app.playing());
    assert!(menu_in(app.play.as_ref().unwrap().server().world()).is_some());
    assert!(built_in_sheet(&app));
    // Its scripts start, and find their menu, with no error.
    crate::app::tests::play_for(&mut app, 2.0);
    assert!(app.playing());
    assert!(
        app.output
            .lines()
            .iter()
            .any(|line| line.text.contains("it gets the built-in game menu"))
    );
    assert!(errors(&app).is_empty(), "{:?}", errors(&app));

    app.stop();
    // The world being edited never had it, and its stylesheet went with
    // the game.
    assert!(menu_in(&app.world).is_none());
    assert!(!built_in_sheet(&app));
}

/// File ▸ Build Game's VR Headset entries: the project keeps what is
/// picked, for its built games (`docs/research/vr-play/README.md`, VR8).
#[test]
fn the_build_game_menus_vr_setting_is_kept_in_the_project() {
    use crate::app::command_palette::Command;
    use axcenity_project::VrSupport;
    let folder = crate::app::tests::copy_of_example("touched", "vr-setting");
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&folder));
    frame(&mut app, &ctx);
    let shown = |app: &EditorApp| app.project.as_ref().map(|project| project.vr);
    assert_eq!(shown(&app), Some(VrSupport::Off));

    app.run_command(&ctx, Command::BuiltGameVr(VrSupport::Required));
    assert_eq!(shown(&app), Some(VrSupport::Required));
    let said = &crate::app::tests::last_line(&app).text;
    assert!(said.contains("Required"), "{said}");
    assert!(errors(&app).is_empty(), "{:?}", errors(&app));
    // On disk at once (Build Game and the player read the manifest), and
    // there when the project is opened again.
    let kept = axcenity_project::read_manifest(&folder).unwrap().vr;
    assert_eq!(kept, VrSupport::Required);
    drop(app);
    let mut app = EditorApp::new(Some(&folder));
    frame(&mut app, &ctx);
    assert_eq!(shown(&app), Some(VrSupport::Required));

    app.run_command(&ctx, Command::BuiltGameVr(VrSupport::Off));
    assert_eq!(shown(&app), Some(VrSupport::Off));
    assert_eq!(
        axcenity_project::read_manifest(&folder).unwrap().vr,
        VrSupport::Off
    );
    let _ = std::fs::remove_dir_all(folder);
}
