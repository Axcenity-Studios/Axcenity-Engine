use axcenity_core::Value;
use axcenity_procedural::PathPreset;
use axcenity_procedural::road_weeds::KINDS;
use axcenity_render::glam::Vec3;

use super::*;

#[test]
fn a_weedy_street_writes_its_weeds_models_into_the_project_and_the_road_panel_sets_it() {
    let folder = crate::app::tests::copy_of_example("part", "weedy-road");
    let mut app = EditorApp::new(Some(&folder));
    app.toggle_road_tool(PathPreset::Street);
    app.road_options.weeds = 0.6;
    let points = [Vec3::new(-60.0, 0.0, 40.0), Vec3::new(60.0, 0.0, 40.0)];
    let path = app.draw_road(PathPreset::Street, &points).unwrap();
    // The road panel's Weeds is the road's.
    assert_eq!(
        app.world.get(path).unwrap().property("Weeds"),
        Some(&Value::Number(0.6))
    );
    app.generate_frame();
    let meshes: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| {
            let part = app.world.get(id)?;
            (part.name() == axcenity_procedural::road_weeds::PIECE)
                .then(|| part.property("MeshId")?.as_str().map(str::to_owned))?
        })
        .collect();
    assert!(meshes.len() > 20, "{}", meshes.len());
    for mesh in &meshes {
        assert!(KINDS.iter().any(|weed| weed.model == mesh), "{mesh}");
        assert!(folder.join(mesh).is_file(), "{mesh}");
    }
}
