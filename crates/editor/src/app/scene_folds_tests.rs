//! Folding the Scene View's bars into edge buttons (Paul 2026-12-30): each
//! bar's fold button folds it, its round button brings it back, and the
//! ray tracing bar keeps above a tool pill instead of under it.

use super::tests::example;
use super::*;
use crate::scene_folds;

const SIZE: egui::Vec2 = egui::vec2(1440.0, 900.0);

fn input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
        events,
        ..Default::default()
    }
}

fn press(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// The events of a click at `at`, a frame each.
fn click(at: egui::Pos2) -> [Vec<egui::Event>; 3] {
    [
        vec![egui::Event::PointerMoved(at)],
        vec![press(at, true)],
        vec![press(at, false)],
    ]
}

fn area(ctx: &egui::Context, id: egui::Id) -> Option<egui::Rect> {
    ctx.memory(|memory| memory.area_rect(id))
}

fn tab_id(name: &str) -> egui::Id {
    egui::Id::new(("folded scene bar", name))
}

const SCENE: egui::Rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1440.0, 900.0));

/// Draws the terrain's pill (three buttons) and returns whether its body
/// ran.
fn pill(ctx: &egui::Context, events: Vec<egui::Event>) -> bool {
    let mut ran = false;
    crate::theme::run(ctx, input(events), |ui| {
        ran = scene_pill::scene_pill(ui.ctx(), SCENE, "terrain", |ui| {
            for name in ["Raise", "Smooth", "Flatten"] {
                let _ = ui.button(name);
            }
        })
        .is_some();
    });
    ran
}

#[test]
fn a_tool_pill_folds_to_a_button_at_the_bottom_and_comes_back() {
    let ctx = crate::theme::test_context();
    // Twice: an area's first frame only measures it.
    assert!(pill(&ctx, Vec::new()));
    assert!(pill(&ctx, Vec::new()));
    let shown = area(&ctx, egui::Id::new(("scene pill", "terrain"))).unwrap();
    // The fold button is the pill's last: at its right end.
    let fold = egui::pos2(shown.right() - 10.0 - 9.0, shown.center().y);
    for events in click(fold) {
        pill(&ctx, events);
    }
    assert!(scene_folds::is_folded(&ctx, "pill:terrain"));
    assert!(!pill(&ctx, Vec::new()), "folded, its tools aren't drawn");
    let tab = area(&ctx, tab_id("pill:terrain")).expect("its round button");
    assert!(tab.width() < 40.0, "{tab:?}");
    assert!((tab.center().x - SCENE.center().x).abs() < 1.0, "{tab:?}");
    assert!(tab.bottom() < SCENE.bottom() && tab.bottom() > SCENE.bottom() - 20.0);
    // The ray tracing bar sits above it.
    assert!(crate::viewport::ray_badge::bottom(&ctx, SCENE) <= tab.top());
    for events in click(tab.center()) {
        pill(&ctx, events);
    }
    assert!(!scene_folds::is_folded(&ctx, "pill:terrain"));
    assert!(pill(&ctx, Vec::new()));
}

#[test]
fn the_ray_tracing_bar_stays_above_a_tool_pill() {
    let ctx = crate::theme::test_context();
    pill(&ctx, Vec::new());
    pill(&ctx, Vec::new());
    let shown = area(&ctx, egui::Id::new(("scene pill", "terrain"))).unwrap();
    let bottom = crate::viewport::ray_badge::bottom(&ctx, SCENE);
    assert!(bottom <= shown.top() - 6.0, "{bottom} {shown:?}");
    // With no pill drawn for a while, it goes back to the corner.
    for _ in 0..3 {
        crate::theme::run(&ctx, input(Vec::new()), |_| {});
    }
    assert_eq!(
        crate::viewport::ray_badge::bottom(&ctx, SCENE),
        SCENE.bottom() - 10.0
    );
}

#[test]
fn the_viewport_bar_folds_to_a_button_in_its_corner_and_is_remembered() {
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("part")));
    let draw = |app: &mut EditorApp, events: Vec<egui::Event>| {
        crate::theme::run(&ctx, input(events), |ui| {
            app.viewport_bar(
                ui.ctx(),
                SCENE,
                egui::Order::Middle,
                None,
                std::time::Duration::ZERO,
            );
        });
    };
    draw(&mut app, Vec::new());
    draw(&mut app, Vec::new());
    let bar = area(&ctx, egui::Id::new("viewport bar")).unwrap();
    let fold = egui::pos2(bar.right() - 8.0 - 9.0, bar.center().y);
    for events in click(fold) {
        draw(&mut app, events);
    }
    assert!(scene_folds::is_folded(&ctx, scene_folds::VIEWPORT_BAR));
    draw(&mut app, Vec::new());
    let tab = area(&ctx, tab_id(scene_folds::VIEWPORT_BAR)).expect("its round button");
    assert!(tab.left() < 20.0 && tab.top() < 20.0, "{tab:?}");

    // Kept between runs.
    let saved = scene_folds::to_text(&ctx);
    let again = crate::theme::test_context();
    scene_folds::read_text(&again, &saved);
    assert!(scene_folds::is_folded(&again, scene_folds::VIEWPORT_BAR));

    for events in click(tab.center()) {
        draw(&mut app, events);
    }
    assert!(!scene_folds::is_folded(&ctx, scene_folds::VIEWPORT_BAR));
}
