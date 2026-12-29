//! A line's signs: a pylon and a board for each platform at each station
//! it calls at, one set where lines share a station, and boards saying
//! where trains go from that platform.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, Vector3, World};

use super::{board_rows, gather};
use crate::Generators;
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A double-track railway along X from `a` to `b` units with a station
/// named `name` `at` along it, platforms both sides.
fn railway(world: &mut World, a: f32, b: f32, name: &str, at: f64) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [a, b] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 0.0)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (key, value) in PathPreset::DoubleTrack.properties() {
        set(world, path, key, value);
    }
    let both = EnumItem {
        enum_name: "TerrainPathPlatforms".to_owned(),
        item: "Both".to_owned(),
    };
    set(world, path, "Platforms", Value::EnumItem(both));
    set(world, path, "PlatformAt", Value::Number(at));
    set(world, path, "StationName", Value::String(name.to_owned()));
    path
}

const COPPER: Color3 = Color3::new(0.72, 0.42, 0.2);
const TEAL: Color3 = Color3::new(0.1, 0.5, 0.5);

fn line(world: &mut World, name: &str, badge: &str, stops: &[f32]) -> InstanceId {
    coloured_line(world, name, badge, COPPER, stops)
}

fn coloured_line(
    world: &mut World,
    name: &str,
    badge: &str,
    color: Color3,
    stops: &[f32],
) -> InstanceId {
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(world, line, "LineName", Value::String(name.to_owned()));
    set(world, line, "Badge", Value::String(badge.to_owned()));
    set(world, line, "LineColor", Value::Color3(color));
    for &x in stops {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 20.0)),
        );
    }
    line
}

/// Two stations on one railway: Elm Park at 200 units and Harbor Point at
/// 1800 (two railways meeting end to end).
fn two_stations(world: &mut World) {
    railway(world, 0.0, 1000.0, "Elm Park", 0.2);
    railway(world, 1000.0, 2000.0, "Harbor Point", 0.8);
}

fn made(world: &World, line: InstanceId, name: &str) -> Vec<InstanceId> {
    axcenity_core::spline::made_children(world, line)
        .into_iter()
        .filter(|&id| world.get(id).unwrap().name() == name)
        .collect()
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_line_puts_up_a_pylon_and_a_board_on_each_platform_at_its_stations() {
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let pylons = made(&world, copper, "StationPylon");
    let boards = made(&world, copper, "ArrivalBoard");
    assert_eq!(pylons.len(), 2);
    assert_eq!(boards.len(), 4);
    assert_eq!(made(&world, copper, "ArrivalBoardScreen").len(), 4);
    // The stops stay the line's own.
    assert_eq!(super::stops_of(&world, copper).len(), 2);
    // Elm Park's platforms run 100 m round 200 units: its pylon stands
    // just short of them, beside the tracks.
    let first = position(&world, pylons[0]);
    let start = 200.0 - 50.0 / 0.35;
    assert!(
        first.x < start && first.x > start - 10.0,
        "pylon at {first:?}, platforms from {start}"
    );
    assert!(first.z.abs() > 5.0 / 0.35, "{first:?}");
    // Each board's middle is over its platform, above head height.
    for board in boards {
        let p = position(&world, board);
        assert!(p.y > 2.0 / 0.35, "{p:?}");
        assert!(p.z.abs() > 1.65 / 0.35, "{p:?}");
    }
    // Nothing changed, nothing made again.
    let again = made(&world, copper, "StationPylon");
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, copper, "StationPylon"), again);
}

#[test]
fn lines_sharing_a_station_share_its_signs() {
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    let teal = coloured_line(&mut world, "Teal Line", "T", TEAL, &[1790.0, 210.0]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, copper, "StationPylon").len(), 2);
    assert!(made(&world, teal, "StationPylon").is_empty());
    assert!(made(&world, teal, "ArrivalBoard").is_empty());
    // Deleting the first line hands the station to the next.
    world.destroy(copper).unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, teal, "StationPylon").len(), 2);
}

#[test]
fn each_platform_board_says_where_its_trains_go() {
    let mut world = World::new();
    two_stations(&mut world);
    railway(&mut world, 2000.0, 3000.0, "Mill Street", 0.5);
    line(&mut world, "Copper Line", "C", &[210.0, 1790.0, 2500.0]);
    let (lines, rails, stations) = gather(&world);
    let rows_at = |name: &str| {
        let station = stations.iter().find(|s| s.name == name).unwrap();
        let (_, piece, _) = &rails[station.railway];
        let alongs = super::alongs_of(&piece.line);
        let rail = (
            piece.line.as_slice(),
            alongs.as_slice(),
            piece.middles.as_slice(),
        );
        [1.0, -1.0].map(|side| {
            board_rows(station, &lines, rail, side)
                .into_iter()
                .map(|r| {
                    format!(
                        "{} {} {}",
                        r.row.badge.letters, r.row.destination, r.row.when
                    )
                })
                .collect::<Vec<_>>()
        })
    };
    // In the middle, one platform for each way.
    let [a, b] = rows_at("Harbor Point");
    let mut both = [a.clone(), b.clone()].concat();
    both.sort();
    assert_eq!(
        both,
        ["C Elm Park every 6 min", "C Mill Street every 6 min"],
        "{a:?} {b:?}"
    );
    assert_eq!(a.len(), 1);
    // At the end of the line its trains come in and leave again from one
    // platform; the other has none.
    let [a, b] = rows_at("Elm Park");
    let mut both = [a.clone(), b.clone()].concat();
    both.sort();
    assert_eq!(both, ["C Mill Street every 6 min"], "{a:?} {b:?}");
}

/// The picture `part`'s model shows on its face (a pylon's or a screen's).
fn picture(
    world: &World,
    assets: &Assets,
    part: InstanceId,
) -> std::sync::Arc<axcenity_assets::Image> {
    let Some(Value::String(mesh)) = world.get(part).unwrap().property("MeshId") else {
        panic!("no model");
    };
    let model = assets.model_blocking(mesh).unwrap();
    model
        .primitives
        .iter()
        .find_map(|p| p.material.base_color_texture.clone())
        .unwrap()
}

#[test]
fn each_line_keeps_its_own_colour_on_the_signs() {
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    coloured_line(&mut world, "Teal Line", "T", TEAL, &[1790.0, 210.0]);
    let (lines, _, _) = gather(&world);
    let colors: Vec<[f32; 3]> = lines.iter().map(|l| l.badge().color).collect();
    assert_eq!(
        colors,
        [[COPPER.r, COPPER.g, COPPER.b], [TEAL.r, TEAL.g, TEAL.b]]
    );
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    // The pylon in the world shows the face drawn with both colours.
    let pylon = made(&world, copper, "StationPylon")[0];
    let badges: Vec<_> = lines.iter().map(|l| l.badge()).collect();
    let face = crate::signs::faces::station_pylon("Elm Park", &badges);
    assert!(std::sync::Arc::ptr_eq(
        &picture(&world, &assets, pylon),
        &face.image
    ));
}

#[test]
fn boards_count_down_to_the_next_train_in_a_game_and_say_how_often_while_editing() {
    let mut world = World::new();
    two_stations(&mut world);
    railway(&mut world, 2000.0, 3000.0, "Mill Street", 0.5);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0, 2500.0]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let screens = made(&world, copper, "ArrivalBoardScreen");
    let mesh = |world: &World, id| world.get(id).unwrap().property("MeshId").cloned();
    let editing: Vec<_> = screens.iter().map(|&id| mesh(&world, id)).collect();
    let now = 1_798_000_000.0;
    generators.run_transit(&mut world, now, false);
    assert_eq!(
        screens
            .iter()
            .map(|&id| mesh(&world, id))
            .collect::<Vec<_>>(),
        editing
    );
    generators.run_transit(&mut world, now, true);
    let playing: Vec<_> = screens.iter().map(|&id| mesh(&world, id)).collect();
    assert_ne!(playing, editing);
    // What a board shows is the line's timetable: the one its trains run.
    let (lines, rails, stations) = gather(&world);
    let table =
        super::LineTimetable::new(lines[0].route.route.as_ref().unwrap(), &lines[0].settings)
            .unwrap();
    let station = stations.iter().find(|s| s.name == "Harbor Point").unwrap();
    let (_, piece, _) = &rails[station.railway];
    let alongs = super::alongs_of(&piece.line);
    let rail = (
        piece.line.as_slice(),
        alongs.as_slice(),
        piece.middles.as_slice(),
    );
    let mut faces = Vec::new();
    for side in [1.0, -1.0] {
        let rows: Vec<crate::signs::faces::BoardRow> = board_rows(station, &lines, rail, side)
            .into_iter()
            .map(|r| {
                let (_, leg, stop) = r.timing.unwrap();
                crate::signs::faces::BoardRow {
                    when: super::when_words(table.next_at(leg, stop, now).unwrap()),
                    ..r.row
                }
            })
            .collect();
        assert!(
            rows.iter()
                .all(|r| r.when == "Arriving" || r.when.ends_with(" min"))
        );
        faces.push(crate::signs::faces::arrival_board(&rows).image.clone());
    }
    let shown: Vec<_> = screens
        .iter()
        .map(|&id| picture(&world, &assets, id))
        .collect();
    for face in &faces {
        assert!(shown.iter().any(|s| std::sync::Arc::ptr_eq(s, face)));
    }
    // A minute on, the countdown has moved; back to editing, it says how
    // often again.
    generators.run_transit(&mut world, now + 60.0, true);
    generators.run_transit(&mut world, now + 60.0, false);
    assert_eq!(
        screens
            .iter()
            .map(|&id| mesh(&world, id))
            .collect::<Vec<_>>(),
        editing
    );
}

#[test]
fn a_platform_speaker_chimes_and_says_each_train_half_a_minute_before_it_comes() {
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let speakers: Vec<InstanceId> = made(&world, copper, "ArrivalBoardScreen")
        .into_iter()
        .filter_map(|screen| world.find_first_child(screen, "PlatformSpeaker"))
        .collect();
    assert_eq!(speakers.len(), 4, "one speaker for each platform's board");
    for &id in &speakers {
        let spatial = world.get(id).unwrap().property("Spatial").cloned();
        assert_eq!(spatial, Some(Value::Bool(true)), "heard from the board");
    }
    let playing = |world: &World| {
        speakers
            .iter()
            .filter(|&&id| world.get(id).unwrap().property("Playing") == Some(&Value::Bool(true)))
            .count()
    };
    // Edited, nothing is said.
    let start = 1_798_000_000.0;
    generators.run_transit(&mut world, start, false);
    generators.run_transit(&mut world, start + 0.5, false);
    assert_eq!(playing(&world), 0);
    // A game: each platform a train stops at says so once a round.
    let (lines, _, _) = gather(&world);
    let table =
        super::LineTimetable::new(lines[0].route.route.as_ref().unwrap(), &lines[0].settings)
            .unwrap();
    let mut t = start;
    while t < start + table.headway {
        generators.run_transit(&mut world, t, true);
        t += 0.25;
    }
    assert!(playing(&world) >= 2, "{} speakers played", playing(&world));
    let chime = super::announce::chime_file(super::announce::Chime::Attention);
    for &id in &speakers {
        if world.get(id).unwrap().property("Playing") == Some(&Value::Bool(true)) {
            assert_eq!(
                world.get(id).unwrap().property("SoundId"),
                Some(&Value::String(chime.to_owned()))
            );
            let caption = world.get(id).unwrap().property("Caption").cloned();
            assert!(
                matches!(&caption, Some(Value::String(words)) if words.ends_with("is arriving.")),
                "the words show as its caption: {caption:?}"
            );
        }
    }
    assert!(
        assets
            .read_file(chime)
            .is_ok_and(|b| b.starts_with(b"RIFF"))
    );
    let said = generators.boards.said();
    assert!(
        said.iter()
            .any(|s| s == "A Copper Line train to Harbor Point is arriving."),
        "{said:?}"
    );
}

#[test]
fn a_made_voice_line_is_read_after_the_chime_and_every_announcement_has_a_file_name() {
    let folder = std::env::temp_dir().join(format!("axcenity-voice-lines-{}", std::process::id()));
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    let words = super::announce::all_words(&world);
    let platform = "A Copper Line train to Harbor Point is arriving.".to_owned();
    assert!(words.contains(&platform), "{words:?}");
    assert!(
        words
            .iter()
            .any(|w| w.starts_with("This is a Copper Line train to"))
    );
    let file = super::announce::voice_file(&platform);
    assert!(
        file.starts_with("assets/voice/transit/a-copper-line-train-"),
        "{file}"
    );
    assert_eq!(file, super::announce::voice_file(&platform));
    let path = folder.join(&file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        super::announce::chime_wav(super::announce::Chime::Doors),
    )
    .unwrap();
    let assets = Assets::new(folder.clone());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let voices: Vec<InstanceId> = made(&world, copper, "ArrivalBoardScreen")
        .into_iter()
        .filter_map(|screen| world.find_first_child(screen, "PlatformVoice"))
        .collect();
    assert_eq!(voices.len(), 4);
    let (lines, _, _) = gather(&world);
    let table =
        super::LineTimetable::new(lines[0].route.route.as_ref().unwrap(), &lines[0].settings)
            .unwrap();
    let start = 1_798_000_000.0;
    let mut t = start;
    while t < start + table.headway + 5.0 {
        generators.run_transit(&mut world, t, true);
        t += 0.25;
    }
    let read: Vec<_> = voices
        .iter()
        .filter_map(|&id| {
            let voice = world.get(id).unwrap();
            (voice.property("Playing") == Some(&Value::Bool(true)))
                .then(|| voice.property("SoundId").cloned())
        })
        .collect();
    assert!(
        read.contains(&Some(Value::String(file.clone()))),
        "the Harbor Point platform reads its line: {read:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn stations_from_the_transit_panel_get_a_pylon_and_a_board_on_each_platform_that_names_a_train() {
    let mut world = World::new();
    // A railway with no platforms of its own, and two Stations on it, as
    // the Transit panel's clicks make.
    let track = railway(&mut world, 0.0, 2000.0, "", 0.5);
    let none = EnumItem {
        enum_name: "TerrainPathPlatforms".to_owned(),
        item: "None".to_owned(),
    };
    set(&mut world, track, "Platforms", Value::EnumItem(none));
    let elm = crate::rail::station::station_at(&mut world, track, 300.0, "Elm Park");
    let harbor = crate::rail::station::station_at(&mut world, track, 1500.0, "Harbor Point");
    let copper = line(&mut world, "Copper Line", "C", &[300.0, 1500.0]);
    let stops = world.get(copper).unwrap().children().to_vec();
    set(&mut world, stops[0], "Station", Value::Instance(Some(elm)));
    set(
        &mut world,
        stops[1],
        "Station",
        Value::Instance(Some(harbor)),
    );
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, copper, "StationPylon").len(), 2);
    assert_eq!(made(&world, copper, "ArrivalBoardScreen").len(), 4);
    let (lines, rails, stations) = gather(&world);
    let names: Vec<&str> = stations.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Elm Park", "Harbor Point"]);
    // Trains come in and go out again from one platform of each; the
    // other platform's board says where they are, not "No service".
    for station in &stations {
        let (_, piece, _) = &rails[station.railway];
        let alongs = super::alongs_of(&piece.line);
        let rail = (
            piece.line.as_slice(),
            alongs.as_slice(),
            piece.middles.as_slice(),
        );
        let boards = super::platform_rows(station, &lines, rail);
        assert_eq!(boards.len(), 2);
        for (side, rows) in &boards {
            assert!(
                rows.iter().any(|r| r.timing.is_some()),
                "{} {side}: {:?}",
                station.name,
                rows.iter().map(|r| &r.row.destination).collect::<Vec<_>>()
            );
        }
        let other = boards
            .iter()
            .flat_map(|(_, rows)| rows)
            .filter(|r| r.row.destination.ends_with(", other platform"))
            .count();
        assert_eq!(other, 1, "{}", station.name);
    }
}
