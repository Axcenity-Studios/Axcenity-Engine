//! The player switch on the Play bar: with two or more players, one
//! button per player beside Play, a click away on every tab.

use super::*;
use crate::app::tests::{drawn_texts, example};
use crate::play::PlayView;

fn frame(app: &mut EditorApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        events,
        ..Default::default()
    };
    crate::theme::run(ctx, input, |ui| app.frame(ui, None))
}

/// Where `text` is drawn in the Play bar's row at the top, if it is.
fn on_the_play_bar(output: &egui::FullOutput, text: &str) -> Option<egui::Pos2> {
    drawn_texts(output)
        .into_iter()
        .find(|(drawn, at)| drawn == text && at.y < 70.0 && at.x > 800.0)
        .map(|(_, at)| at)
}

fn click(app: &mut EditorApp, ctx: &egui::Context, at: egui::Pos2) {
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for events in [
        vec![egui::Event::PointerMoved(at)],
        vec![press(true)],
        vec![press(false)],
    ] {
        frame(app, ctx, events);
    }
}

#[test]
fn two_players_switch_on_the_play_bar_and_one_shows_no_switch() {
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("part")));
    app.play_settings.clients = 2;
    app.play();
    assert!(app.playing());
    frame(&mut app, &ctx, Vec::new());
    let output = frame(&mut app, &ctx, Vec::new());
    let second = on_the_play_bar(&output, "Player2").expect("Player2 is on the Play bar");
    assert!(on_the_play_bar(&output, "Player").is_some(), "and Player");
    assert!(
        on_the_play_bar(&output, "Server").is_none(),
        "the server stays in the Test tab's list"
    );
    assert_eq!(app.play.as_ref().unwrap().view(), PlayView::Client(0));
    click(&mut app, &ctx, second);
    assert_eq!(
        app.play.as_ref().unwrap().view(),
        PlayView::Client(1),
        "one click shows Player2's game"
    );
    app.stop();

    app.play_settings.clients = 1;
    app.play();
    frame(&mut app, &ctx, Vec::new());
    let output = frame(&mut app, &ctx, Vec::new());
    assert!(
        on_the_play_bar(&output, "Player").is_none(),
        "one player has nothing to switch"
    );
    app.stop();
}
