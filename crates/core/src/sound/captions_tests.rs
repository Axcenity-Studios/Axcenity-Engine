//! What's captioned: heard where the sound carries, as the player's
//! settings allow, the nearest two, each up long enough to read.

use super::*;
use crate::{EnumItem, UiSettings, Value, Vector3, World};

/// A playing Sound saying `caption`, on a part at `x` units (spatial,
/// heard out to 100 units) or, with `x` `None`, everywhere.
fn sound(world: &mut World, caption: &str, x: Option<f32>) -> InstanceId {
    let workspace = world.workspace();
    let sound = world.create(ClassName::Sound).unwrap();
    for (key, value) in [
        ("Caption", Value::String(caption.to_owned())),
        ("Playing", Value::Bool(true)),
        ("RollOffMaxDistance", Value::Number(100.0)),
    ] {
        world.set_property(sound, key, value).unwrap();
    }
    match x {
        Some(x) => {
            let part = world.create(ClassName::Part).unwrap();
            world
                .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
                .unwrap();
            world.set_parent(part, Some(workspace)).unwrap();
            world
                .set_property(sound, "Spatial", Value::Bool(true))
                .unwrap();
            world.set_parent(sound, Some(part)).unwrap();
        }
        None => world.set_parent(sound, Some(workspace)).unwrap(),
    }
    sound
}

fn texts(heard: &[Heard]) -> Vec<&str> {
    heard.iter().map(|h| h.text.as_str()).collect()
}

const HERE: Vector3 = Vector3 {
    x: 0.0,
    y: 0.0,
    z: 0.0,
};

#[test]
fn a_sound_is_captioned_where_it_can_be_heard_the_nearest_first() {
    let mut world = World::new();
    sound(&mut world, "Mill Street.", Some(60.0));
    sound(&mut world, "A Teal Line train is arriving.", Some(20.0));
    sound(&mut world, "Too far off.", Some(300.0));
    sound(&mut world, "Everywhere.", None);
    let silent = sound(&mut world, "Not playing.", Some(5.0));
    world
        .set_property(silent, "Playing", Value::Bool(false))
        .unwrap();
    let heard = heard(&world, HERE, &UiSettings::default(), |_| None);
    assert_eq!(
        texts(&heard),
        [
            "Everywhere.",
            "A Teal Line train is arriving.",
            "Mill Street."
        ]
    );
}

#[test]
fn sound_effects_show_only_when_the_player_asks_and_nothing_with_captions_off() {
    let mut world = World::new();
    sound(&mut world, "The next stop is Elm Park.", Some(10.0));
    let creak = sound(&mut world, "[door creaks]", Some(12.0));
    let effect = Value::EnumItem(EnumItem {
        enum_name: "CaptionKind".to_owned(),
        item: "SoundEffect".to_owned(),
    });
    world.set_property(creak, "CaptionKind", effect).unwrap();
    let mut settings = UiSettings::default();
    assert_eq!(
        texts(&heard(&world, HERE, &settings, |_| None)),
        ["The next stop is Elm Park."]
    );
    settings.caption_sounds = true;
    assert_eq!(heard(&world, HERE, &settings, |_| None).len(), 2);
    settings.captions = false;
    assert!(heard(&world, HERE, &settings, |_| None).is_empty());
}

#[test]
fn a_spoken_line_shows_its_own_words() {
    let mut world = World::new();
    let voice = sound(&mut world, "", Some(8.0));
    let face = world.create(ClassName::FaceControls).unwrap();
    world.set_parent(face, Some(world.workspace())).unwrap();
    world.face_mut(face).unwrap().lip_sync = Some(crate::face::LipSyncPlay {
        path: "hello.lipsync.json".to_owned(),
        time: 0.0,
        speed: 1.0,
        sound: Some(voice),
        heard: true,
        weight: 1.0,
        target_weight: 1.0,
        fade: 0.1,
    });
    let line = |path: &str| (path == "hello.lipsync.json").then(|| "Hello there.".to_owned());
    let heard = heard(&world, HERE, &UiSettings::default(), line);
    assert_eq!(texts(&heard), ["Hello there."]);
}

#[test]
fn two_show_at_once_and_each_stays_up_long_enough_to_read() {
    let mut world = World::new();
    let a = sound(
        &mut world,
        "Mill Street. Doors open on the left.",
        Some(10.0),
    );
    let b = sound(&mut world, "Please stand clear.", Some(20.0));
    sound(&mut world, "A third, farther off.", Some(30.0));
    let mut captions = Captions::default();
    let settings = UiSettings::default();
    captions.update(&heard(&world, HERE, &settings, |_| None), 0.0);
    assert_eq!(
        captions.lines(),
        [
            "Mill Street. Doors open on the left.",
            "Please stand clear."
        ]
    );
    // The sounds stop at once: their words stay until they've been read.
    for id in [a, b] {
        world
            .set_property(id, "Playing", Value::Bool(false))
            .unwrap();
    }
    captions.update(&heard(&world, HERE, &settings, |_| None), 0.5);
    assert_eq!(captions.lines().len(), 2);
    assert!(captions.lines().contains(&"Please stand clear.".to_owned()));
    // "Please stand clear." (19 characters) has had its 1.5 s; the longer
    // line stays, and the third takes the free place.
    captions.update(&heard(&world, HERE, &settings, |_| None), 1.6);
    assert_eq!(
        captions.lines(),
        [
            "Mill Street. Doors open on the left.",
            "A third, farther off."
        ]
    );
    captions.update(&heard(&world, HERE, &settings, |_| None), 2.5);
    assert_eq!(captions.lines(), ["A third, farther off."]);
}

#[test]
fn a_sound_with_new_words_shows_them_from_then() {
    let mut world = World::new();
    let speaker = sound(&mut world, "The next stop is Mill Street.", Some(5.0));
    let mut captions = Captions::default();
    let settings = UiSettings::default();
    captions.update(&heard(&world, HERE, &settings, |_| None), 0.0);
    world
        .set_property(speaker, "Caption", Value::String("Mill Street.".into()))
        .unwrap();
    captions.update(&heard(&world, HERE, &settings, |_| None), 0.2);
    assert_eq!(captions.lines(), ["Mill Street."]);
}

#[test]
fn the_same_words_from_two_sounds_show_once() {
    let mut world = World::new();
    sound(&mut world, "Mill Street.", Some(40.0));
    let near = sound(&mut world, "Mill Street.", Some(10.0));
    let heard = heard(&world, HERE, &UiSettings::default(), |_| None);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].sound, near);
}
