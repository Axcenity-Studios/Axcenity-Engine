//! Window grilles and leaded and stained glass (`Grille`,
//! `StainedPattern`, the building list's group 6): each divides its glass
//! within its light, stained glass is coloured pieces in lead, and a
//! pattern opens and swings with its sash or leaf.

use axcenity_core::{EnumItem, Material, Value, World};
use glam::Vec3;

use crate::building::{Block, Look, Swept};
use crate::floor_plan::{LEADED_GLASS, Layout, Plan, STAINED_GLASS, opening_blocks};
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
        // Within the light, not reaching onto its frame, across it no
        // deeper than the grid's bars.
        assert!(
            bar_low.x > low.x - 1e-3 && bar_high.x < high.x + 1e-3,
            "{name}"
        );
        assert!(
            bar_low.y > low.y - 1e-3 && bar_high.y < high.y + 1e-3,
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
        // Its coloured pieces cathedral glass, its pale ones rippled
        // clear glass, each colour in shades.
        for piece in &glass {
            let variant = swept(piece).unwrap().variant.as_deref();
            assert!(
                [Some(STAINED_GLASS), Some(LEADED_GLASS)].contains(&variant),
                "{name}: {variant:?}"
            );
        }
        // Shades of one colour: the same once each is brought to its
        // brightest channel.
        let mut hues: Vec<[u8; 3]> = glass
            .iter()
            .map(|g| {
                let c = swept(g).unwrap().color;
                let top = c.r.max(c.g).max(c.b);
                [c.r, c.g, c.b].map(|v| (v / top * 20.0).round() as u8)
            })
            .collect();
        hues.sort();
        hues.dedup();
        assert!(hues.len() < glass.len(), "{name}: no colour in shades");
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

#[test]
fn a_leaded_lights_clear_quarries_are_rippled_glass_in_shades_and_frosted_stays_plain() {
    let made = blocks("Window", &[grille("Leaded")]);
    let glass = named(&made, "Glass");
    assert_eq!(glass.len(), 3, "three shades");
    for piece in &glass {
        let piece = swept(piece).unwrap();
        assert_eq!(piece.material, Material::Glass);
        assert_eq!(piece.variant.as_deref(), Some(LEADED_GLASS));
        assert!(piece.transparency > 0.5, "clear glass stays clear");
    }
    let frosted = blocks(
        "Window",
        &[grille("Leaded"), ("Glass", item("PlanGlass", "Frosted"))],
    );
    assert!(
        named(&frosted, "Glass")
            .iter()
            .all(|g| swept(g).unwrap().variant.is_none())
    );
}

#[test]
fn a_glass_doors_bars_stop_at_its_glass() {
    for name in ["Grid", "Prairie", "Diamond", "Leaded"] {
        let door = blocks(
            "Door",
            &[
                ("Glazed", Value::Bool(true)),
                ("PanesAcross", Value::Number(2.0)),
                ("PanesUp", Value::Number(3.0)),
                grille(name),
            ],
        );
        let corners = |b: &Block| match swept(b) {
            Some(_) => points(b),
            None => {
                let h = b.size / 2.0;
                (0..8)
                    .map(|i| {
                        let pick = |bit: i32, v: f32| if i & bit == 0 { -v } else { v };
                        b.center + b.rotation * Vec3::new(pick(1, h.x), pick(2, h.y), pick(4, h.z))
                    })
                    .collect()
            }
        };
        let glass: Vec<Vec3> = named(&door, "Glass")
            .iter()
            .flat_map(|g| corners(g))
            .collect();
        let bars: Vec<Vec3> = named(&door, "Bar")
            .iter()
            .flat_map(|b| corners(b))
            .collect();
        assert!(!bars.is_empty(), "{name}");
        let (low, high) = bounds(&glass);
        let (bar_low, bar_high) = bounds(&bars);
        // Along the wall (x) and up (y): the door is shut in the wall at z 0.
        assert!(
            bar_low.x > low.x - 1e-3 && bar_high.x < high.x + 1e-3,
            "{name}: bars {bar_low} {bar_high}, glass {low} {high}"
        );
        assert!(
            bar_low.y > low.y - 1e-3 && bar_high.y < high.y + 1e-3,
            "{name}: bars {bar_low} {bar_high}, glass {low} {high}"
        );
    }
}

#[test]
fn a_leaded_lights_cames_bind_its_edges_straight() {
    for properties in [
        vec![grille("Leaded")],
        vec![grille("Stained"), pattern("Lozenge")],
    ] {
        let made = blocks("Window", &properties);
        let glass: Vec<Vec3> = named(&made, "Glass")
            .iter()
            .flat_map(|g| points(g))
            .collect();
        let cames: Vec<Vec3> = named(&made, "Bar").iter().flat_map(|b| points(b)).collect();
        let (low, high) = bounds(&cames);
        let (glass_low, glass_high) = bounds(&glass);
        // The cames bound the glass, which stops a little short under them.
        assert!(
            (glass_low - low).truncate().abs().max_element() < 0.03
                && (glass_high - high).truncate().abs().max_element() < 0.03,
            "{properties:?}"
        );
        // A came along each edge, inside it: its inner face a came's
        // width (0.035) in, from the foot to the top.
        let came = 0.035;
        for (x, y) in [
            (low.x + came, low.y),
            (low.x + came, high.y),
            (high.x - came, low.y),
            (high.x - came, high.y),
        ] {
            assert!(
                cames
                    .iter()
                    .any(|p| (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 1e-3),
                "{properties:?}: no came along the side at {x} {y}"
            );
        }
    }
}

#[test]
fn every_piece_of_a_leaded_light_has_its_glass() {
    for properties in [
        vec![grille("Leaded")],
        vec![grille("Stained"), pattern("Lozenge")],
        vec![grille("Stained"), pattern("Border")],
    ] {
        let made = blocks("Window", &properties);
        let (mut glass, mut light) = (0.0, 0.0);
        for sash in named(&made, "Bar") {
            let (low, high) = bounds(&points(sash));
            light += (high.x - low.x) * (high.y - low.y);
        }
        // The glass's face towards the outside (-z), seen square on.
        for piece in named(&made, "Glass") {
            let at = points(piece);
            for triangle in swept(piece).unwrap().body.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| at[triangle[i] as usize]);
                let facing = (b - a).cross(c - a);
                if facing.z < 0.0 && facing.z.abs() > facing.length() * 0.9 {
                    glass += facing.length() / 2.0;
                }
            }
        }
        // Each piece stops only a quarter of a came short of the next.
        assert!(glass > light * 0.85, "{properties:?}: {glass} of {light}");
    }
}
