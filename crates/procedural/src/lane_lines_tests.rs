//! Each painted line on its own (`lane_lines`): the `LineMarkings` text,
//! stretches, what happens to them when points are added, taken away or
//! the road is cut in two, and the paint a road lays from them.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::Generators;
use crate::lane_lines::{
    LineMark, LineName, LineStyle, YELLOW_PAINT, lines, parse, point_added, point_removed, reset,
    set, split, stretches, write,
};
use crate::paths::PathSettings;

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Spline through `points` with a paved TerrainPath in it, 20 wide,
/// a dashed yellow centre line, two lanes each way and edge lines.
fn road(world: &mut World, points: &[(f32, f32, f32)]) -> (InstanceId, Vec<InstanceId>) {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let mut ids = Vec::new();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, y, z)))
            .unwrap();
        world.set_parent(point, Some(spline)).unwrap();
        ids.push(point);
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in [
        ("Width", Value::Number(28.0)),
        ("Surface", item("TerrainPathSurface", "Asphalt")),
        ("CenterLine", item("TerrainPathLine", "Dashed")),
        ("LanesEachWay", Value::Number(2.0)),
        ("EdgeLines", Value::Bool(true)),
        ("Camber", Value::Number(0.0)),
    ] {
        world.set_property(path, name, value).unwrap();
    }
    (path, ids)
}

fn marks(world: &mut World, path: InstanceId, text: &str) {
    world
        .set_property(path, "LineMarkings", Value::String(text.to_owned()))
        .unwrap();
}

/// Every corner of `path`'s pieces called `name`, in the world.
fn corners(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<Vec3> {
    let mut out = Vec::new();
    for &child in world.get(path).unwrap().children() {
        let part = world.get(child).unwrap();
        if part.name() != name {
            continue;
        }
        let Some(Value::String(mesh)) = part.property("MeshId") else {
            continue;
        };
        let model = assets.model_blocking(mesh).unwrap();
        let vector = |n: &str| {
            let v = part.property(n).and_then(Value::as_vector3).unwrap();
            Vec3::new(v.x, v.y, v.z)
        };
        let (at, size) = (vector("Position"), vector("Size"));
        for primitive in &model.primitives {
            out.extend(
                primitive
                    .positions
                    .iter()
                    .map(|&p| Vec3::from(p) * size + at),
            );
        }
    }
    out
}

/// The X span (lowest, highest) of the corners whose Z is within `width`
/// of `z`: a line along X `z` across.
fn span_at(points: &[Vec3], z: f32, width: f32) -> Option<(f32, f32)> {
    points
        .iter()
        .filter(|p| (p.z - z).abs() < width)
        .fold(None, |span, p| match span {
            None => Some((p.x, p.x)),
            Some((a, b)) => Some((p.x.min(a), p.x.max(b))),
        })
}

#[test]
fn line_markings_read_back_as_they_were_written() {
    let text = "Center 1.5-3: DoubleSolid; EdgeL: None; LaneR1: Solid White Wear 0.4; \
                LaneL2 0-0.25: SolidDashed #FF8000";
    let read = parse(text);
    assert_eq!(read.len(), 4, "{read:?}");
    assert_eq!(read[0].line, Some(LineName::Center));
    assert_eq!((read[0].from, read[0].to), (Some(1.5), Some(3.0)));
    assert_eq!(read[0].style, Some(LineStyle::DoubleSolid));
    assert!(read[1].is_whole());
    assert_eq!(read[1].line, Some(LineName::Edge { left: true }));
    assert_eq!(read[2].wear, Some(0.4));
    assert_eq!(
        read[3].line,
        Some(LineName::Lane {
            left: true,
            number: 2
        })
    );
    assert_eq!(parse(&write(&read)), read);
    // What it can't read is left out, the rest kept.
    let rough = parse("Middle: Solid; Center: Dashed; EdgeR 2: Solid; EdgeL: Yellow");
    assert_eq!(rough.len(), 2, "{rough:?}");
    assert_eq!(rough[1].color, Some(YELLOW_PAINT));
    assert_eq!(rough[1].style, None);
}

#[test]
fn a_road_has_every_line_it_has_room_for_painted_or_not() {
    let mut world = World::new();
    let (path, _) = road(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)]);
    world
        .set_property(path, "EdgeLines", Value::Bool(false))
        .unwrap();
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let names: Vec<String> = lines(&settings).iter().map(|l| l.name.name()).collect();
    assert_eq!(names, ["Center", "LaneR1", "LaneL1", "EdgeR", "EdgeL"]);
    let edge = lines(&settings)[3];
    assert_eq!(
        edge.look.style,
        LineStyle::None,
        "no edge lines: not painted"
    );
    assert!(edge.middle > 0.0, "right is right");
}

#[test]
fn a_change_paints_its_stretch_and_leaves_the_rest_as_the_kind_paints_it() {
    let mut world = World::new();
    let (path, _) = road(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)]);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let center = lines(&settings)[0];
    let marks = parse("Center 0.25-0.75: DoubleSolid; Center 0.5-1: Wear 0.5");
    let points = [0.0, 1.0];
    let got = stretches(&center, &marks, &points);
    let styles: Vec<(f64, f64, LineStyle, f32)> = got
        .iter()
        .map(|(a, b, look)| (*a, *b, look.style, look.wear))
        .collect();
    assert_eq!(
        styles,
        [
            (0.0, 0.25, LineStyle::Dashed, 0.0),
            (0.25, 0.5, LineStyle::DoubleSolid, 0.0),
            (0.5, 0.75, LineStyle::DoubleSolid, 0.5),
            (0.75, 1.0, LineStyle::Dashed, 0.5),
        ]
    );
    // Setting the same stretch again hides the first change; resetting
    // the middle cuts what crosses it back.
    let again = set(
        &marks,
        LineMark {
            from: Some(0.2),
            to: Some(0.8),
            style: Some(LineStyle::Solid),
            ..LineMark::whole(LineName::Center)
        },
    );
    assert_eq!(again.len(), 2, "{again:?}");
    let back = reset(&again, LineName::Center, Some(0.4), Some(0.6));
    let spans: Vec<(Option<f64>, Option<f64>)> = back.iter().map(|m| (m.from, m.to)).collect();
    assert_eq!(
        spans,
        [
            (Some(0.6), Some(1.0)),
            (Some(0.2), Some(0.4)),
            (Some(0.6), Some(0.8))
        ]
    );
}

#[test]
fn stretches_keep_to_their_points_when_points_come_and_go_and_a_road_is_cut() {
    let marks = parse("Center 1.5-2.5: DoubleSolid; EdgeR: None; LaneR1 0.5-3: Solid");
    // A point added half way along the second stretch (place 1.5).
    let added = point_added(&marks, 1.5);
    assert_eq!((added[0].from, added[0].to), (Some(2.0), Some(3.5)));
    assert!(added[1].is_whole());
    assert_eq!((added[2].from, added[2].to), (Some(0.5), Some(4.0)));
    // Taking it away again puts them back, with the points where they were.
    let points = [0.0, 0.25, 0.375, 0.5, 0.75, 1.0];
    let removed = point_removed(&added, 2, &points);
    for (got, want) in removed.iter().zip(&marks) {
        let near = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-9,
            (None, None) => true,
            _ => false,
        };
        assert!(
            near(got.from, want.from) && near(got.to, want.to),
            "{got:?} {want:?}"
        );
    }
    // Cut at the third point (place 2): the first road keeps up to it,
    // the second counts from it.
    let [first, second] = split(&marks, 2.0);
    assert_eq!(first.len(), 3);
    assert_eq!((first[0].from, first[0].to), (Some(1.5), None));
    assert!(first[1].is_whole());
    assert_eq!((first[2].from, first[2].to), (Some(0.5), None));
    assert_eq!(second.len(), 3);
    assert_eq!((second[0].from, second[0].to), (None, Some(0.5)));
    assert!(second[1].is_whole());
    assert_eq!((second[2].from, second[2].to), (None, Some(1.0)));
    // Cut part way along a stretch, each half's share of it is its own.
    let [first, second] = split(&parse("Center 0.25-0.75: Solid"), 0.5);
    assert_eq!((first[0].from, first[0].to), (Some(0.5), None));
    assert_eq!((second[0].from, second[0].to), (None, Some(0.5)));
}

#[test]
fn a_stretch_of_no_passing_is_painted_between_its_places_and_moves_with_its_points() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (path, points) = road(
        &mut world,
        &[(-60.0, 0.0, 0.0), (0.0, 0.0, 0.0), (60.0, 0.0, 0.0)],
    );
    // Half way along the first stretch to half way along the second.
    marks(&mut world, path, "Center 0.5-1.5: DoubleSolid");
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let paint = corners(&world, &assets, path, "CenterLine");
    // The double line's two lines are 0.35 each side of the middle (their
    // outer edges 0.525 out).
    let (a, b) = span_at(&paint, 0.525, 0.05).expect("a double line");
    assert!((a + 30.0).abs() < 0.6 && (b - 30.0).abs() < 0.6, "{a} {b}");
    let (a, b) = span_at(&paint, -0.525, 0.05).expect("both of its lines");
    assert!((a + 30.0).abs() < 0.6 && (b - 30.0).abs() < 0.6, "{a} {b}");
    // The dashes go on outside it (the first at the start, the last
    // 102.9 units on), none inside: every corner near the middle there
    // is a double line's inner edge.
    let single: Vec<&Vec3> = paint.iter().filter(|p| p.z.abs() < 0.2).collect();
    assert!(single.iter().any(|p| p.x < -52.0));
    assert!(single.iter().any(|p| p.x > 43.0));
    for p in single.iter().filter(|p| p.x > -29.0 && p.x < 29.0) {
        let double = paint
            .iter()
            .any(|q| (q.x - p.x).abs() < 1e-3 && q.z.abs() > 0.45 && q.z.signum() == p.z.signum());
        assert!(double, "a dash at {p}");
    }

    // Move the middle point on 20: the stretch keeps to its points' halves.
    world
        .set_property(
            points[1],
            "Position",
            Value::Vector3(Vector3::new(20.0, 0.0, 0.0)),
        )
        .unwrap();
    generators.update(&mut world, &assets);
    let paint = corners(&world, &assets, path, "CenterLine");
    let (a, b) = span_at(&paint, 0.525, 0.05).unwrap();
    assert!((a + 20.0).abs() < 0.6 && (b - 40.0).abs() < 0.6, "{a} {b}");
}

#[test]
fn lines_can_be_taken_away_added_and_painted_another_colour_or_worn() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (path, _) = road(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)]);
    world
        .set_property(path, "EdgeLines", Value::Bool(false))
        .unwrap();
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let edge = lines(&settings)[3].middle as f32;
    let lane = lines(&settings)[1].middle as f32;
    marks(
        &mut world,
        path,
        "EdgeR 0-0.5: Solid; Center: None; LaneR1: Solid #FF8000 Wear 0.6",
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        corners(&world, &assets, path, "CenterLine").is_empty(),
        "no centre line"
    );
    // The right edge line along the first half only, the left none.
    let white = corners(&world, &assets, path, "WhiteLines");
    let (a, b) = span_at(&white, edge, 0.2).expect("an edge line");
    assert!(a < -59.0 && (b - 0.0).abs() < 0.6, "{a} {b}");
    assert!(span_at(&white, -edge, 0.2).is_none());
    // The orange worn lane line is a piece of its own, in its colour
    // faded, with scuffs out of it: more than one sweep, not reaching
    // along the whole road as one.
    let part = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap())
        .find(|p| p.name() == "LinePaint1")
        .expect("worn orange paint");
    let Some(Value::String(mesh)) = part.property("MeshId") else {
        panic!("a model");
    };
    let model = assets.model_blocking(mesh).unwrap();
    let [r, g, b, _] = model.primitives[0].material.base_color;
    assert!(r > g && g > b, "{r} {g} {b}");
    assert!(r < 0.9, "faded: {r} {g} {b}");
    let orange = corners(&world, &assets, path, "LinePaint1");
    let (a, b) = span_at(&orange, lane, 0.2).unwrap();
    assert!(a < -55.0 && b > 55.0, "{a} {b}");
    // Each scuff leaves a gap of at least one step: some 1.4-unit cells
    // along the line have no corner in them.
    let empty = (3..83)
        .filter(|k| {
            let x = -60.0 + *k as f32 * 1.4;
            !orange
                .iter()
                .any(|p| (p.z - lane).abs() < 0.2 && p.x > x + 0.1 && p.x < x + 1.3)
        })
        .count();
    assert!(empty > 5, "scuffed: {empty} empty cells");
}
