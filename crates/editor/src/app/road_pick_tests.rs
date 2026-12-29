//! Alt+click with the Draw Road tool picks up the road under the mouse.

use axcenity_core::Value;
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::road::RoadAction;

#[test]
fn alt_click_on_a_road_draws_the_next_one_like_it() {
    let mut app = EditorApp::new(None);
    let points = [Vec3::new(-40.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 0.0)];
    app.toggle_road_tool(PathPreset::Trail);
    let trail = app.draw_road(PathPreset::Trail, &points).unwrap();
    let _ = app.world.set_property(trail, "Width", Value::Number(5.5));
    let _ = app.world.set_property(
        trail,
        "SurfaceMaterialVariant",
        Value::String("Forest Floor".to_owned()),
    );
    // Drawing another kind, nothing drawn yet: Alt+click beside the road
    // picks nothing up, on it picks it up.
    app.toggle_road_tool(PathPreset::Street);
    app.road_action(RoadAction::Pick(Vec3::new(0.0, 0.0, 30.0)));
    assert_eq!(app.road_tool, Some(PathPreset::Street));
    app.road_action(RoadAction::Pick(Vec3::new(10.0, 0.0, 1.0)));
    assert_eq!(app.road_tool, Some(PathPreset::Trail));
    assert_eq!(app.road_options.kind, PathPreset::Trail);
    assert_eq!(app.road_options.width, 5.5);
    // The next road drawn has its options and its surface's look.
    let next = app
        .draw_road(
            PathPreset::Trail,
            &[Vec3::new(-40.0, 0.0, 60.0), Vec3::new(40.0, 0.0, 60.0)],
        )
        .unwrap();
    let property = |name: &str| app.world.get(next).unwrap().property(name).cloned();
    assert_eq!(property("Width"), Some(Value::Number(5.5)));
    assert_eq!(
        property("SurfaceMaterialVariant"),
        Some(Value::String("Forest Floor".to_owned()))
    );
}
