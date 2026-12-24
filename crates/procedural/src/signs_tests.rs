//! RoadSign: each sign of the catalog is made on each post, its faces
//! show the sign book's colours and the wording typed, faces are shared,
//! and the sign stands on its box's foot.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use glam::Vec2;
use std::sync::Arc;

use crate::Generators;
use crate::signs::faces::{self, Face, Kind, Plaque, Spec};
use crate::signs::{INCH, Post, SignSettings, sign_model};

fn spec(kind: Kind) -> Spec {
    Spec {
        kind,
        text: String::new(),
        cross_street: String::new(),
        left: false,
        plaque: Plaque::None,
        plaque_text: String::new(),
        fluorescent: true,
    }
}

fn settings(spec: Spec, post: Post) -> SignSettings {
    SignSettings {
        spec,
        post,
        reflectivity: 1.0,
        scale: 1.0,
        height: 8.3,
    }
}

/// The face's colour (sRGB bytes) at `at`, inches round its middle.
fn color(face: &Face, at: Vec2) -> [u8; 3] {
    let [u, v] = face.uv.at(at);
    let image = &face.image;
    let x = ((u * image.width as f32) as u32).min(image.width - 1);
    let y = ((v * image.height as f32) as u32).min(image.height - 1);
    let i = ((y * image.width + x) * 4) as usize;
    let rgba = image.rgba();
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn main_face(spec: &Spec) -> Arc<Face> {
    faces::stack(spec).plates[0].face.clone()
}

fn is(rgb: [u8; 3], want: crate::signs::canvas::Rgb) -> bool {
    rgb.iter()
        .zip(want)
        .all(|(&got, want)| (f32::from(got) / 255.0 - want).abs() < 0.08)
}

#[test]
fn every_sign_is_made_on_every_post() {
    for kind in Kind::ALL {
        for post in [
            Post::UChannel,
            Post::SquareTube,
            Post::RoundPipe,
            Post::Wood,
            Post::None,
        ] {
            let model = sign_model(&settings(spec(kind), post))
                .unwrap_or_else(|why| panic!("{kind:?} on {post:?}: {why}"));
            let top = model.center[1] + model.size[1] / 2.0;
            // The plates' top is the box's top (a shield's lobes reach a
            // little over its box).
            assert!(
                (top - 8.3).abs() < 3.0 * INCH,
                "{kind:?} on {post:?}: top {top}"
            );
            if post != Post::None {
                let bottom = model.center[1] - model.size[1] / 2.0;
                assert!(
                    bottom < 0.0,
                    "{kind:?} on {post:?}: the post's in the ground"
                );
            }
        }
    }
}

#[test]
fn a_stop_sign_is_a_red_octagon_with_a_white_border_and_white_letters() {
    let face = main_face(&spec(Kind::Stop));
    assert_eq!(face.size, Vec2::splat(30.0));
    assert_eq!(face.outline.len() % 8, 0, "eight rounded corners");
    assert!(is(color(&face, Vec2::new(0.0, 11.0)), faces::RED));
    assert!(is(color(&face, Vec2::new(0.0, 14.1)), faces::WHITE));
    // The middle of the T's stem, in the middle of STOP's letters.
    let stem = (0..180)
        .map(|i| -9.0 + i as f32 * 0.1)
        .any(|x| is(color(&face, Vec2::new(x, 0.0)), faces::WHITE));
    assert!(stem, "STOP is written across the middle");
}

#[test]
fn a_speed_limit_shows_the_speed_typed_and_signs_share_their_faces() {
    let mut fast = spec(Kind::SpeedLimit);
    fast.text = "55".into();
    let a = main_face(&fast);
    let b = main_face(&fast);
    assert!(Arc::ptr_eq(&a, &b), "the same sign is drawn once");
    let usual = main_face(&spec(Kind::SpeedLimit));
    assert!(!Arc::ptr_eq(&a, &usual));
    assert_ne!(a.image.rgba(), usual.image.rgba());
    // Black border, white ground.
    assert!(is(color(&a, Vec2::new(0.0, 14.3)), faces::BLACK));
    assert!(is(color(&a, Vec2::new(-10.0, 0.0)), faces::WHITE));
}

#[test]
fn work_zone_signs_are_orange_48_inch_diamonds() {
    for kind in [Kind::RoadWorkAhead, Kind::Workers, Kind::BePreparedToStop] {
        let face = main_face(&spec(kind));
        assert!((face.size.x - 48.0 * std::f32::consts::SQRT_2).abs() < 0.01);
        assert!(
            is(color(&face, Vec2::new(0.0, 28.0)), faces::ORANGE),
            "{kind:?}"
        );
    }
}

#[test]
fn a_plaque_hangs_under_its_sign() {
    let mut stop = spec(Kind::Stop);
    stop.plaque = Plaque::AllWay;
    let stack = faces::stack(&stop);
    assert_eq!(stack.plates.len(), 2);
    let (sign, plaque) = (&stack.plates[0], &stack.plates[1]);
    let gap = (sign.at.y - sign.face.size.y / 2.0) - (plaque.at.y + plaque.face.size.y / 2.0);
    assert!((gap - 1.0).abs() < 1e-4, "an inch between them: {gap}");
    assert!(is(
        color(&plaque.face, Vec2::ZERO + Vec2::new(-8.0, 2.4)),
        faces::RED
    ));
}

#[test]
fn street_name_blades_cross_on_the_posts_top_and_read_from_both_sides() {
    let mut names = spec(Kind::StreetName);
    names.text = "Elm St".into();
    names.cross_street = "Washington Ave".into();
    let stack = faces::stack(&names);
    assert_eq!(stack.plates.len(), 2);
    assert!(stack.plates.iter().all(|p| p.face.two_faced));
    assert!(stack.plates[0].quarter && !stack.plates[1].quarter);
    assert!(
        stack.plates[0].face.size.x > stack.plates[1].face.size.x,
        "a longer name, a longer blade"
    );
    let model = sign_model(&settings(names, Post::SquareTube)).unwrap();
    assert!(model.size[0] > 24.0 * INCH && model.size[2] > 24.0 * INCH);
}

#[test]
fn a_crossbuck_is_two_blades_crossed_square() {
    let stack = faces::stack(&spec(Kind::Crossbuck));
    let turns: Vec<f32> = stack.plates.iter().map(|p| p.turn).collect();
    assert!((turns[0] - turns[1]).abs() - std::f32::consts::FRAC_PI_2 < 1e-5);
    assert_ne!(
        stack.plates[0].face.image.rgba(),
        stack.plates[1].face.image.rgba(),
        "RAILROAD on one, CROSSING on the other"
    );
}

#[test]
fn a_road_sign_stands_on_its_boxs_foot() {
    let mut world = World::new();
    let id = world.create(ClassName::RoadSign).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(
            id,
            "Position",
            Value::Vector3(Vector3::new(10.0, 4.15, -3.0)),
        )
        .unwrap();
    world
        .set_property(
            id,
            "Sign",
            Value::EnumItem(EnumItem {
                enum_name: "RoadSignKind".into(),
                item: "Yield".into(),
            }),
        )
        .unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let children: Vec<InstanceId> = world.get(id).unwrap().children().to_vec();
    assert_eq!(children.len(), 1);
    let sign = world.get(children[0]).unwrap();
    assert_eq!(sign.name(), "Sign");
    let v = |name| crate::v3(sign.property(name).unwrap().as_vector3().unwrap());
    let (middle, size) = (v("Position"), v("Size"));
    let top = middle.y + size.y / 2.0;
    assert!(
        (top - 8.3).abs() < 0.05,
        "the sign's top at the box's: {top}"
    );
    assert!((middle.x - 10.0).abs() < 0.2 && (middle.z + 3.0).abs() < 0.3);
    let settings = SignSettings::of(world.get(id).unwrap());
    assert_eq!(settings.spec.kind, Kind::Yield);
    assert_eq!(settings.post, Post::UChannel);
}

/// Writes every face to `/tmp/signs` (raw RGBA beside its size), to look
/// at: `cargo test -p axcenity-procedural dump_sign_faces -- --ignored`.
#[test]
#[ignore]
fn dump_sign_faces() {
    let dir = std::path::Path::new("/tmp/signs");
    std::fs::create_dir_all(dir).unwrap();
    let mut specs: Vec<Spec> = Kind::ALL.into_iter().map(spec).collect();
    let mut extra = spec(Kind::StreetName);
    extra.cross_street = "Washington Ave".into();
    specs.push(extra);
    let mut plaque = spec(Kind::Stop);
    plaque.plaque = Plaque::AllWay;
    specs.push(plaque);
    let mut ahead = spec(Kind::Curve);
    ahead.plaque = Plaque::Text;
    ahead.plaque_text = "25 MPH".into();
    ahead.left = true;
    specs.push(ahead);
    let mut n = 0;
    for spec in &specs {
        for plate in faces::stack(spec).plates {
            let image = &plate.face.image;
            let name = format!("{n:02}-{:?}", spec.kind);
            std::fs::write(dir.join(format!("{name}.rgba")), image.rgba()).unwrap();
            let outline: Vec<String> = plate
                .face
                .outline
                .iter()
                .map(|&p| {
                    let [u, v] = plate.face.uv.at(p);
                    format!("{u} {v}")
                })
                .collect();
            std::fs::write(
                dir.join(format!("{name}.txt")),
                format!("{} {}\n{}", image.width, image.height, outline.join("\n")),
            )
            .unwrap();
            n += 1;
        }
    }
}

#[test]
fn a_pedestrian_sign_is_yellow_green_or_the_older_yellow() {
    let mut sign = spec(Kind::PedestrianCrossing);
    let ground = Vec2::new(0.0, 15.0);
    assert!(is(color(&main_face(&sign), ground), faces::YELLOW_GREEN));
    sign.fluorescent = false;
    let older = main_face(&sign);
    assert!(is(color(&older, ground), faces::YELLOW));
    // The crosswalk's lines under the walker.
    assert!(is(color(&older, Vec2::new(-7.0, -10.4)), faces::BLACK));
}
