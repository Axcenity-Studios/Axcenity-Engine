//! The airliner's bare shape is at its real size, stands on its wheels
//! with its engines clear of the ground, and every part faces out.

use super::airliner::*;

fn bounds(fixture: &crate::street_kit::Fixture, name: Option<&str>) -> ([f32; 3], [f32; 3]) {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for part in &fixture.parts {
        if name.is_some_and(|n| n != part.name) {
            continue;
        }
        for p in &part.body.positions {
            for k in 0..3 {
                low[k] = low[k].min(p[k] * 0.35);
                high[k] = high[k].max(p[k] * 0.35);
            }
        }
    }
    (low, high)
}

#[test]
fn it_is_an_airliners_size_and_stands_on_its_wheels() {
    let plane = airliner();
    let (low, high) = bounds(&plane, None);
    let length = high[2] - low[2];
    let span = high[0] - low[0];
    assert!((length - AIRLINER_LENGTH as f32).abs() < 0.3, "{length}");
    assert!((span - AIRLINER_SPAN as f32).abs() < 0.3, "{span}");
    assert!(
        (high[1] - AIRLINER_HEIGHT as f32).abs() < 0.3,
        "{}",
        high[1]
    );
    // On its tyres, nothing else below them.
    assert!(low[1].abs() < 0.02, "{}", low[1]);
    let (engine_low, _) = bounds(&plane, Some("AirlinerEngines"));
    assert!(
        engine_low[1] > 0.4 && engine_low[1] < 0.9,
        "engines {}",
        engine_low[1]
    );
    let (body_low, _) = bounds(&plane, Some("Airliner"));
    assert!(body_low[1] > 1.2, "belly {}", body_low[1]);
}

#[test]
fn every_part_faces_out() {
    for part in airliner().parts {
        assert!(part.body.volume() > 0.0, "{}", part.name);
    }
}
