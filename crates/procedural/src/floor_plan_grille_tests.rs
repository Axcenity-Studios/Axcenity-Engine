//! Window grilles and leaded and stained glass (`Grille`,
//! `StainedPattern`, the building list's group 6): each divides its glass
//! within its light, stained glass is coloured pieces in lead, and a
//! pattern opens and swings with its sash or leaf.

use axcenity_core::{EnumItem, Material, Value, World};
use glam::Vec3;

use crate::building::{Block, Look, Swept};
use crate::floor_plan::{Layout, Plan, opening_blocks};
use crate::floor_plan_tests::{floor_plan, opening, square};

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

fn grille(name: &str) -> (&'static str, Value) {
    ("Grille", item("PlanGrille", name))
}

fn pattern(name: &str) -> (&'static str, Value) {
    ("StainedPattern", item("PlanStainedPattern", name))
}

/// What a `kind` ("Window" or "Door") 10 along the first wall of a square
/// house (at z 0, the house on its +z side) makes, set as `properties`
/// say: a window 3.2 by 4.6 from 2.5 up, a door 2.95 by 6.
fn blocks(kind: &str, properties: &[(&str, Value)]) -> Vec<Block> {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let id = opening(&mut world, plan, walls[0], kind);
    let size = if kind == "Window" {
        [3.2, 4.6, 2.5]
    } else {
        [2.95, 6.0, 0.0]
    };
    for (name, value) in [
        ("Width", Value::Number(size[0])),
        ("Height", Value::Number(size[1])),
        ("Sill", Value::Number(size[2])),
        ("Offset", Value::Number(10.0)),
    ]
    .iter()
    .chain(properties)
    {
        world.set_property(id, name, value.clone()).unwrap();
    }
    let plan = Plan::of(&world, plan).unwrap();
    let opening = plan.openings.iter().find(|o| o.id == id).unwrap();
    opening_blocks(&plan, &Layout::of(&plan), opening)
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

fn swept(block: &Block) -> Option<&Swept> {
    match &block.look {
        Look::Swept(swept) => Some(swept),
        _ => None,
    }
}

/// Where `block`'s solid's points are, on the plan.
fn points(block: &Block) -> Vec<Vec3> {
    swept(block)
        .unwrap()
        .body
        .positions
        .iter()
        .map(|&p| block.center + block.rotation * Vec3::from(p))
        .collect()
}

fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p), high.max(p)),
    )
}

#[test]
fn a_window_saved_before_grilles_keeps_its_grid_of_panes() {
    let panes = [
        ("PanesAcross", Value::Number(2.0)),
        ("PanesUp", Value::Number(3.0)),
    ];
    let before = blocks("Window", &panes);
    let grid = blocks(
        "Window",
        &[panes[0].clone(), panes[1].clone(), grille("Grid")],
    );
    assert_eq!(before, grid);
    assert_eq!(named(&before, "Glass").len(), 6);
    assert!(named(&before, "Bar").iter().all(|b| swept(b).is_none()));
}

#[test]
fn every_grille_divides_a_windows_glass_within_its_light() {
    let light = |made: &[Block]| {
        let glass: Vec<Vec3> = named(made, "Glass")
            .iter()
            .flat_map(|g| match swept(g) {
                Some(_) => points(g),
                None => vec![g.center - g.size / 2.0, g.center + g.size / 2.0],
            })
            .collect();
        bounds(&glass)
    };
    let (low, high) = light(&blocks("Window", &[]));
    for name in ["Prairie", "Diamond", "Leaded", "Stained"] {
        let made = blocks("Window", &[grille(name)]);
        let bars = named(&made, "Bar");
        assert_eq!(bars.len(), 1, "{name}: one solid of bars");
        let body = &swept(bars[0]).expect("a solid").body;
        assert!(body.volume() > 0.0, "{name}: its bars face out");
        let (bar_low, bar_high) = bounds(&points(bars[0]));
        // Within the light (reaching at most half a bar into its frame),
        // across it no deeper than the grid's bars.
        assert!(
            bar_low.x > low.x - 0.07 && bar_high.x < high.x + 0.07,
            "{name}"
        );
        assert!(
            bar_low.y > low.y - 0.07 && bar_high.y < high.y + 0.07,
            "{name}"
        );
        assert!(bar_high.z - bar_low.z < 0.22, "{name}");
        // The glass fills the light as before.
        let (glass_low, glass_high) = light(&made);
        assert!(
            (glass_low - low).abs().max_element() < 0.05
                && (glass_high - high).abs().max_element() < 0.05,
            "{name}: {glass_low} {glass_high} against {low} {high}"
        );
    }
    // Leaded quarries are small: many more bars than wooden diamonds'.
    let size = |name| {
        let made = blocks("Window", &[grille(name)]);
        swept(named(&made, "Bar")[0]).unwrap().body.positions.len()
    };
    assert!(size("Leaded") > size("Diamond") * 2);
    assert!(size("Diamond") > size("Prairie"));
}

#[test]
fn stained_glass_is_coloured_pieces_in_dull_lead_each_pattern_its_own() {
    let mut palettes = Vec::new();
    for name in ["Border", "Lozenge", "Sunrise"] {
        let made = blocks("Window", &[grille("Stained"), pattern(name)]);
        let glass = named(&made, "Glass");
        // A solid for each colour of its pieces.
        assert!(glass.len() >= 4, "{name}: {}", glass.len());
        let mut colors: Vec<[u8; 3]> = glass
            .iter()
            .map(|g| {
                let c = swept(g).expect("stained pieces are solids").color;
                [c.r, c.g, c.b].map(|v| (v * 255.0) as u8)
            })
            .collect();
        colors.sort();
        let count = colors.len();
        colors.dedup();
        assert_eq!(colors.len(), count, "{name}: one solid a colour");
        for piece in &glass {
            assert!(swept(piece).unwrap().body.volume() > 0.0);
        }
        let came = swept(named(&made, "Bar")[0]).unwrap();
        assert!(came.material == Material::Metal && came.dull, "{name}");
        let pieces: usize = glass
            .iter()
            .map(|g| swept(g).unwrap().body.positions.len())
            .sum();
        palettes.push((colors, pieces));
    }
    // A sun's gold and sky only in the Sunrise; the Border's and the
    // Lozenge's pieces cut differently.
    assert!(palettes[2].0.len() > palettes[0].0.len());
    assert!(palettes[0].1 != palettes[1].1);
}

#[test]
fn a_casements_leaded_lights_swing_open_with_its_sash() {
    let casement = [
        ("WindowType", item("PlanWindowType", "Casement")),
        grille("Leaded"),
    ];
    let shut = blocks("Window", &casement);
    let mut open = casement.to_vec();
    open.push(("Open", Value::Number(40.0)));
    let open = blocks("Window", &open);
    let names = |made: &[Block]| made.iter().map(|b| b.name).collect::<Vec<_>>();
    assert_eq!(
        names(&shut),
        names(&open),
        "the same parts, so the rig moves them"
    );
    let sash = named(&open, "Sash")[0];
    let bars = named(&open, "Bar")[0];
    assert!(sash.rotation.angle_between(bars.rotation) < 2e-3);
    let (shut_low, shut_high) = bounds(&points(named(&shut, "Bar")[0]));
    let (low, high) = bounds(&points(bars));
    // Turned out of the wall's plane with its sash.
    assert!(high.z - low.z > (shut_high.z - shut_low.z) * 3.0);
}

#[test]
fn a_glazed_door_and_a_craftsmans_lights_take_their_grille() {
    let door = blocks("Door", &[("Glazed", Value::Bool(true)), grille("Diamond")]);
    assert_eq!(named(&door, "Bar").len(), 1);
    let craftsman = blocks(
        "Door",
        &[
            ("DoorStyle", item("PlanDoorStyle", "Craftsman")),
            grille("Stained"),
            pattern("Sunrise"),
        ],
    );
    assert!(named(&craftsman, "Glass").len() >= 4);
    // Ajar, the door keeps every part.
    let ajar = blocks(
        "Door",
        &[
            ("DoorStyle", item("PlanDoorStyle", "Craftsman")),
            grille("Stained"),
            pattern("Sunrise"),
            ("Open", Value::Number(50.0)),
        ],
    );
    assert_eq!(
        craftsman.iter().map(|b| b.name).collect::<Vec<_>>(),
        ajar.iter().map(|b| b.name).collect::<Vec<_>>()
    );
}
