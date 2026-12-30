//! Transport ▸ Planes ▸ Parked airliner: an Airliner put on the ground
//! the camera looks at, side on, its doors toward the camera, and the
//! camera stepped back so the whole plane shows. Its tip says it's
//! parked and can't be flown yet.

use axcenity_core::{ClassName, Value};
use axcenity_procedural::air::{AIRLINER_LENGTH, AIRLINER_SPAN};
use axcenity_render::glam::Vec3;

use super::*;

#[test]
fn an_airliner_goes_in_side_on_its_doors_toward_the_camera() {
    let mut app = EditorApp::new(None);
    app.act(Action::Insert {
        what: Insertable::Airliner,
        near: None,
    });
    let plane = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::Airliner)[0];
    let vector = |name: &str| {
        let v = app
            .world
            .get(plane)
            .unwrap()
            .property(name)
            .and_then(Value::as_vector3)
            .unwrap();
        Vec3::new(v.x, v.y, v.z)
    };
    let (at, turn) = (vector("Position"), vector("Orientation"));
    // Its left (-X, its doors) toward the camera, across the ground.
    let left = axcenity_procedural::rotation_from_orientation(turn) * Vec3::NEG_X;
    let eye = app.viewport.render_camera().position;
    let toward = (eye - at).with_y(0.0).normalize();
    assert!(left.dot(toward) > 0.99, "{left} vs {toward}");
    // The camera stepped back out of it: farther than half its span and
    // length from its middle.
    let reach = 0.5 * (AIRLINER_SPAN.hypot(AIRLINER_LENGTH) / 0.35) as f32;
    assert!(eye.distance(at) > reach, "{} vs {reach}", eye.distance(at));
    // It's made: one part, with the stairs and its FrontDoor spot.
    app.generate_frame();
    let part = app.world.get(plane).unwrap().children()[0];
    assert!(
        app.world
            .get(part)
            .unwrap()
            .children()
            .iter()
            .any(|&c| app.world.get(c).unwrap().name() == "FrontDoor")
    );
}

#[test]
fn the_airliners_tip_says_it_is_parked_and_cant_be_flown_yet() {
    let hint = crate::explorer::insert_hint(Insertable::Airliner);
    assert!(hint.contains("can't be flown yet"), "{hint}");
}
