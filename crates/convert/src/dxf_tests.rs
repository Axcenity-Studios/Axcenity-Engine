//! DXF underlays: a floor plan's lines, arcs, polylines and placed blocks
//! read on their layers in the drawing's units, and broken files refused
//! with a plain reason instead of a crash.

use dxf::entities::{Arc, Circle, Entity, EntityType, Insert, Line, LwPolyline, Text};
use dxf::enums::{AcadVersion, Units};
use dxf::tables::Layer;
use dxf::{Block, Color, LwPolylineVertex, Point};

use super::*;

fn on(layer: &str, specific: EntityType) -> Entity {
    let mut entity = Entity::new(specific);
    entity.common.layer = layer.to_owned();
    entity
}

fn corner(x: f64, y: f64, bulge: f64) -> LwPolylineVertex {
    LwPolylineVertex {
        x,
        y,
        bulge,
        ..LwPolylineVertex::default()
    }
}

/// A 5 m by 4 m room in millimetres: its walls as one closed polyline on
/// WALLS, a door swing arc, a column circle, a chair block placed twice
/// on FURNITURE (once turned), and a room name that isn't a line.
fn floor_plan() -> Vec<u8> {
    let mut drawing = dxf::Drawing::new();
    drawing.header.version = AcadVersion::R2013;
    drawing.header.default_drawing_units = Units::Millimeters;
    for (name, color) in [("WALLS", 1), ("FURNITURE", 3), ("TEXT", 7)] {
        drawing.add_layer(Layer {
            name: name.to_owned(),
            color: Color::from_index(color),
            ..Layer::default()
        });
    }
    let mut walls = LwPolyline {
        vertices: vec![
            corner(0.0, 0.0, 0.0),
            corner(5000.0, 0.0, 0.0),
            corner(5000.0, 4000.0, 0.0),
            corner(0.0, 4000.0, 0.0),
        ],
        ..LwPolyline::default()
    };
    walls.set_is_closed(true);
    drawing.add_entity(on("WALLS", EntityType::LwPolyline(walls)));
    drawing.add_entity(on(
        "WALLS",
        EntityType::Arc(Arc::new(Point::new(1000.0, 0.0, 0.0), 900.0, 0.0, 90.0)),
    ));
    drawing.add_entity(on(
        "WALLS",
        EntityType::Circle(Circle::new(Point::new(2500.0, 2000.0, 0.0), 150.0)),
    ));
    let mut chair = Block {
        name: "CHAIR".to_owned(),
        base_point: Point::new(250.0, 250.0, 0.0),
        ..Block::default()
    };
    // A 500 mm square seat, drawn on layer 0 so it takes the INSERT's.
    for (a, b) in [
        ((0.0, 0.0), (500.0, 0.0)),
        ((500.0, 0.0), (500.0, 500.0)),
        ((500.0, 500.0), (0.0, 500.0)),
        ((0.0, 500.0), (0.0, 0.0)),
    ] {
        chair.entities.push(on(
            "0",
            EntityType::Line(Line::new(
                Point::new(a.0, a.1, 0.0),
                Point::new(b.0, b.1, 0.0),
            )),
        ));
    }
    drawing.add_block(chair);
    for (at, turn) in [((1000.0, 1000.0), 0.0), ((3000.0, 1000.0), 90.0)] {
        let insert = Insert {
            name: "CHAIR".to_owned(),
            location: Point::new(at.0, at.1, 0.0),
            rotation: turn,
            ..Insert::default()
        };
        drawing.add_entity(on("FURNITURE", EntityType::Insert(insert)));
    }
    let text = Text {
        value: "Living room".to_owned(),
        ..Text::default()
    };
    drawing.add_entity(on("TEXT", EntityType::Text(text)));
    let mut bytes = Vec::new();
    drawing.save(&mut bytes).unwrap();
    bytes
}

fn layer_of<'a>(drawing: &'a Drawing, polyline: &Polyline) -> &'a str {
    &drawing.layers[polyline.layer].name
}

#[test]
fn a_floor_plan_reads_as_lines_on_its_layers_in_its_units() {
    let drawing = read_bytes(&floor_plan()).unwrap();
    assert_eq!(drawing.metres_per_file_unit, Some(0.001));
    let names: Vec<&str> = drawing.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["WALLS", "FURNITURE"], "TEXT has no lines");
    assert_eq!(drawing.layers[0].color, Some([255, 0, 0]));

    let walls: Vec<&Polyline> = drawing
        .polylines
        .iter()
        .filter(|p| layer_of(&drawing, p) == "WALLS")
        .collect();
    assert_eq!(walls.len(), 3, "the walls, the door swing and the column");
    assert!(walls[0].closed);
    assert_eq!(
        walls[0].points,
        [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]]
    );
    // The door swing: a quarter circle of 900 from (1900, 0) to (1000, 900).
    let swing = &walls[1].points;
    let first = swing[0];
    let last = swing[swing.len() - 1];
    assert!((first[0] - 1900.0).abs() < 1e-6 && first[1].abs() < 1e-6);
    assert!((last[0] - 1000.0).abs() < 1e-6 && (last[1] - 900.0).abs() < 1e-6);
    assert!(swing.len() >= 10, "an arc is drawn smooth");
    assert!(walls[2].closed, "a circle is closed");

    assert_eq!(
        drawing.warnings,
        ["only lines are traced, so 1 texts were left out"]
    );
}

#[test]
fn a_block_placed_twice_is_drawn_twice_where_placed_and_turned() {
    let drawing = read_bytes(&floor_plan()).unwrap();
    let chairs: Vec<&Polyline> = drawing
        .polylines
        .iter()
        .filter(|p| layer_of(&drawing, p) == "FURNITURE")
        .collect();
    assert_eq!(chairs.len(), 8, "four lines each, on the INSERT's layer");
    // The block's base point (its middle) lands on each insert point.
    let middle = |lines: &[&Polyline]| {
        let points: Vec<[f64; 2]> = lines.iter().flat_map(|p| p.points.clone()).collect();
        let x = points.iter().map(|p| p[0]).sum::<f64>() / points.len() as f64;
        let y = points.iter().map(|p| p[1]).sum::<f64>() / points.len() as f64;
        [x, y]
    };
    let [x, y] = middle(&chairs[..4]);
    assert!((x - 1000.0).abs() < 1e-6 && (y - 1000.0).abs() < 1e-6);
    let [x, y] = middle(&chairs[4..]);
    assert!((x - 3000.0).abs() < 1e-6 && (y - 1000.0).abs() < 1e-6);
    // Turned a quarter: its first line, along +x in the block, runs up.
    let first = &chairs[4].points;
    assert!((first[0][0] - first[1][0]).abs() < 1e-6, "{first:?}");
    assert!(first[1][1] > first[0][1]);
}

#[test]
fn a_bulged_polyline_segment_is_an_arc_through_its_ends() {
    // From (0, 0) to (10, 0) with bulge 1: a half circle, and a positive
    // bulge turns counter-clockwise, so it dips below the chord.
    let points = with_bulges(&[([0.0, 0.0], 1.0), ([10.0, 0.0], 0.0)], false);
    assert_eq!(points[0], [0.0, 0.0]);
    assert_eq!(points[points.len() - 1], [10.0, 0.0]);
    for p in &points {
        let from_middle = ((p[0] - 5.0).powi(2) + p[1].powi(2)).sqrt();
        assert!((from_middle - 5.0).abs() < 1e-9, "on the circle: {p:?}");
        assert!(
            p[1] <= 1e-9,
            "counter-clockwise from left to right goes below: {p:?}"
        );
    }
}

#[test]
fn broken_files_are_refused_with_a_plain_reason_and_never_crash() {
    let good = floor_plan();
    let mut tries: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"not a drawing at all".to_vec(),
        b"0\nSECTION\n2\nENTITIES\n0\nLINE\n10\nbanana\n".to_vec(),
        vec![0xFF; 4096],
    ];
    // Cut short at many places, and with bytes changed through it.
    for cut in (0..good.len()).step_by(good.len() / 40 + 1) {
        tries.push(good[..cut].to_vec());
    }
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for _ in 0..40 {
        let mut broken = good.clone();
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let at = (seed as usize) % broken.len();
            broken[at] = (seed >> 32) as u8;
        }
        tries.push(broken);
    }
    for bytes in &tries {
        // Anything but a panic is fine: a drawing, or a reason.
        if let Err(problem) = read_bytes(bytes) {
            let text = problem.to_string();
            assert!(!text.is_empty());
        }
    }
    assert!(matches!(
        read_bytes(b""),
        Err(ConvertError::Damaged("DXF") | ConvertError::NoLines)
    ));
}

#[test]
fn a_block_that_places_itself_stops_instead_of_running_forever() {
    let mut drawing = dxf::Drawing::new();
    let mut looped = Block {
        name: "LOOP".to_owned(),
        ..Block::default()
    };
    looped.entities.push(on(
        "0",
        EntityType::Line(Line::new(
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
        )),
    ));
    let again = Insert {
        name: "LOOP".to_owned(),
        ..Insert::default()
    };
    looped
        .entities
        .push(on("0", EntityType::Insert(again.clone())));
    drawing.add_block(looped);
    drawing.add_entity(on("0", EntityType::Insert(again)));
    let mut bytes = Vec::new();
    drawing.save(&mut bytes).unwrap();
    let read = read_bytes(&bytes).unwrap();
    assert_eq!(
        read.polylines.len(),
        1,
        "drawn once, not again inside itself"
    );
    assert!(read.warnings.iter().any(|w| w.contains("places itself")));
}
