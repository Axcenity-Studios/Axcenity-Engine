//! Picking a road's painted lines and changing them from the bar
//! (`app/lane_lines.rs`): one undo step each, kept as LineMarkings.

use std::sync::Arc;

use axcenity_core::{ClassName, TerrainData, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::lane_lines::{self, LineName, LineStyle};
use axcenity_render::glam::Vec3;

use super::*;
use crate::layout::Pane;
use crate::viewport::lane_lines::LaneAction;

/// An editor with a Road drawn 120 units along X over flat ground, through
/// three points, and selected.
fn a_road() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    let _ = app.world.set_property(
        terrain,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    app.world
        .set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.2).unwrap()));
    app.history.seal();
    let points = [
        Vec3::new(-60.0, 20.0, 0.0),
        Vec3::new(0.0, 20.0, 0.0),
        Vec3::new(60.0, 20.0, 0.0),
    ];
    let road = app.draw_road(PathPreset::Road, &points).unwrap();
    app.history.seal();
    app.refresh_lane_lines();
    (app, road)
}

fn markings(app: &EditorApp, road: InstanceId) -> String {
    match app.world.get(road).unwrap().property("LineMarkings") {
        Some(Value::String(text)) => text.clone(),
        other => panic!("LineMarkings is {other:?}"),
    }
}

/// Where line `name` is in what the viewport is given.
fn line(app: &EditorApp, name: LineName) -> usize {
    let view = app.lane_lines.view().expect("the road's lines are shown");
    view.shapes
        .iter()
        .position(|shape| shape.line.name == name)
        .unwrap_or_else(|| panic!("the road has no {}", name.name()))
}

/// `name`'s stretches as the road paints it now.
fn stretches(app: &mut EditorApp, name: LineName) -> Vec<(f64, f64, LineStyle)> {
    app.refresh_lane_lines();
    let k = line(app, name);
    app.lane_lines.view().unwrap().stretches[k]
        .iter()
        .map(|(a, b, look)| (*a, *b, look.style))
        .collect()
}

#[test]
fn a_picked_stretch_becomes_no_passing_in_one_undo_step() {
    let (mut app, road) = a_road();
    let own = stretches(&mut app, LineName::Center)[0].2;
    let center = line(&app, LineName::Center);
    app.lane_line_action(LaneAction::Pick {
        line: center,
        at: 0.5,
        add: false,
    });
    // The whole line is picked; its ends are dragged in to a quarter and
    // three quarters along.
    app.lane_line_action(LaneAction::MoveEnd {
        pick: 0,
        end: 0,
        at: 0.25,
    });
    app.lane_line_action(LaneAction::MoveEnd {
        pick: 0,
        end: 1,
        at: 0.75,
    });
    assert_eq!(markings(&app, road), "", "picking changes nothing yet");
    app.lane_line_action(LaneAction::Style(LineStyle::DoubleSolid));
    assert_eq!(app.history.undo_label(), Some("Change Lane Line"));
    let now = stretches(&mut app, LineName::Center);
    assert_eq!(now.len(), 3, "{now:?}");
    assert_eq!(now[0].2, own);
    assert_eq!(now[1].2, LineStyle::DoubleSolid);
    assert!(
        (now[1].0 - 0.25).abs() < 0.01 && (now[1].1 - 0.75).abs() < 0.01,
        "{now:?}"
    );
    assert_eq!(now[2].2, own);
    // The road's own pieces are laid again with it.
    app.generate_frame();
    app.undo();
    assert_eq!(markings(&app, road), "");
}

#[test]
fn shift_picks_more_lines_and_delete_takes_them_off_but_keeps_the_road() {
    let (mut app, road) = a_road();
    let view = app.lane_lines.view().unwrap();
    let names: Vec<LineName> = view.shapes.iter().map(|s| s.line.name).collect();
    assert!(
        names.len() >= 2,
        "a Road has a centre line and edge lines: {names:?}"
    );
    let (first, second) = (line(&app, names[0]), line(&app, names[1]));
    app.lane_line_action(LaneAction::Pick {
        line: first,
        at: 0.4,
        add: false,
    });
    app.lane_line_action(LaneAction::Pick {
        line: second,
        at: 0.4,
        add: true,
    });
    app.delete_selected();
    assert!(
        app.world.get(road).is_some(),
        "Delete took the lines, not the road"
    );
    for name in &names[..2] {
        let now = stretches(&mut app, *name);
        assert_eq!(now.len(), 1, "{now:?}");
        assert_eq!(now[0].2, LineStyle::None);
    }
    let marks = lane_lines::parse(&markings(&app, road));
    assert!(marks.iter().all(|m| m.is_whole()), "{marks:?}");
    // Shift-clicking a picked one again takes it back.
    app.lane_line_action(LaneAction::Pick {
        line: second,
        at: 0.4,
        add: true,
    });
    assert_eq!(app.lane_lines.view().unwrap().picked.len(), 1);
    // Escape lets go of the rest, and Delete is the road's again.
    assert!(app.lane_lines.drop_picks());
    assert!(!app.delete_lane_lines());
}

#[test]
fn split_here_and_back_to_the_roads_own() {
    let (mut app, road) = a_road();
    let own = stretches(&mut app, LineName::Center)[0].2;
    let center = line(&app, LineName::Center);
    app.lane_line_action(LaneAction::Pick {
        line: center,
        at: 0.6,
        add: false,
    });
    app.lane_line_action(LaneAction::Split);
    app.lane_line_action(LaneAction::Style(LineStyle::Solid));
    app.lane_line_action(LaneAction::Color(lane_lines::WHITE_PAINT));
    let now = stretches(&mut app, LineName::Center);
    assert_eq!(now.len(), 2, "{now:?}");
    assert!((now[0].1 - 0.6).abs() < 0.01, "{now:?}");
    assert_eq!((now[0].2, now[1].2), (own, LineStyle::Solid));
    assert!(
        markings(&app, road).contains("-end"),
        "{}",
        markings(&app, road)
    );
    app.lane_line_action(LaneAction::Reset);
    assert_eq!(markings(&app, road), "");
    assert_eq!(stretches(&mut app, LineName::Center).len(), 1);
    // A wear slider's drag is one step.
    app.lane_line_action(LaneAction::Wear(0.2));
    app.lane_line_action(LaneAction::Wear(0.5));
    app.lane_line_action(LaneAction::Wear(0.7));
    app.undo();
    assert_eq!(markings(&app, road), "");
}

#[test]
fn picks_go_when_the_road_is_no_longer_selected() {
    let (mut app, _road) = a_road();
    let center = line(&app, LineName::Center);
    app.lane_line_action(LaneAction::Pick {
        line: center,
        at: 0.5,
        add: false,
    });
    app.select_from_viewport(None);
    app.refresh_lane_lines();
    assert!(app.lane_lines.view().is_none());
    assert!(!app.lane_lines.has_picks());
}

#[test]
fn the_lane_lines_menu_is_a_tool_menu_whose_tab_fits_a_narrow_column() {
    assert!(Pane::LaneLines.is_tool_menu());
    let (mut app, _road) = a_road();
    let center = line(&app, LineName::Center);
    app.lane_line_action(LaneAction::Pick {
        line: center,
        at: 0.5,
        add: false,
    });
    for (size, more) in [
        (egui::vec2(260.0, 900.0), true),
        (egui::vec2(900.0, 260.0), false),
    ] {
        app.lane_lines.more = more;
        let ctx = crate::theme::test_context();
        let mut fit = None;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| {
                let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                    let room = ui.max_rect();
                    app.lane_lines_pane(ui);
                    fit = Some((ui.min_rect(), room));
                });
            });
        }
        let (used, room) = fit.unwrap();
        assert!(
            used.width() <= room.width() + 0.5 && used.height() <= room.height() + 0.5,
            "at {size:?} (more {more}) drew {:?} in {:?}",
            used.size(),
            room.size()
        );
    }
}
