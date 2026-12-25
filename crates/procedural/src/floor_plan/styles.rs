//! Style presets (world building, building list item 6): a whole house's
//! look in one pick. Each style is the settings it gives a FloorPlan (its
//! walls, trim, cladding and plinth), its PlanRoofs (shape, pitch,
//! covering, eaves), its windows (how they open, their panes and glass),
//! its doors' leaves, its porches (deck and posts) and its rooms (floors
//! and trims). Its trims, door leaves, floors and porches are drawn with
//! the editor's architectural materials ([`LIBRARY_FOLDER`]), which the
//! editor writes into the project when the style is set. The editor's
//! floor plan panel sets them on a plan and every level above it, as one
//! undo step; sizes and places stay as they are.

use axcenity_core::EnumItem;

use super::*;

/// One style: its name, what it looks like, and the settings it gives
/// each kind of piece.
pub struct Style {
    pub name: &'static str,
    pub tip: &'static str,
    plan: fn() -> Vec<(&'static str, Value)>,
    roof: fn() -> Vec<(&'static str, Value)>,
    window: fn() -> Vec<(&'static str, Value)>,
    door: fn() -> Vec<(&'static str, Value)>,
    porch: fn() -> Vec<(&'static str, Value)>,
    room: fn() -> Vec<(&'static str, Value)>,
}

/// Where a project keeps the editor's architectural materials' files
/// (each `<name>.material.json`), which styles name by path.
pub const LIBRARY_FOLDER: &str = "assets/materials/architecture";

impl Style {
    /// What it sets on a FloorPlan.
    pub fn plan(&self) -> Vec<(&'static str, Value)> {
        (self.plan)()
    }

    /// What it sets on a PlanRoof.
    pub fn roof(&self) -> Vec<(&'static str, Value)> {
        (self.roof)()
    }

    /// What it sets on a window (a PlanOpening whose Kind is Window).
    pub fn window(&self) -> Vec<(&'static str, Value)> {
        (self.window)()
    }

    /// What it sets on a door (a PlanOpening whose Kind is Door): its
    /// leaves' look only, never its size or how it opens.
    pub fn door(&self) -> Vec<(&'static str, Value)> {
        (self.door)()
    }

    /// What it sets on a PlanPorch: its deck's and posts' look.
    pub fn porch(&self) -> Vec<(&'static str, Value)> {
        (self.porch)()
    }

    /// What it sets on a PlanRoom.
    pub fn room(&self) -> Vec<(&'static str, Value)> {
        (self.room)()
    }

    /// The architectural material files it names (each a project path in
    /// [`LIBRARY_FOLDER`]), once each.
    pub fn material_files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        let all = [
            self.plan(),
            self.roof(),
            self.window(),
            self.door(),
            self.porch(),
            self.room(),
        ];
        for (_, value) in all.into_iter().flatten() {
            if let Value::String(path) = value
                && path.starts_with(LIBRARY_FOLDER)
                && !files.contains(&path)
            {
                files.push(path);
            }
        }
        files
    }

    /// What it sets on `class`, nothing for a class it doesn't touch.
    /// A door takes only its leaves' look; a plain opening keeps its own.
    pub fn settings_for(
        &self,
        class: ClassName,
        kind: Option<OpeningKind>,
    ) -> Vec<(&'static str, Value)> {
        match class {
            ClassName::FloorPlan => self.plan(),
            ClassName::PlanRoof => self.roof(),
            ClassName::PlanRoom => self.room(),
            ClassName::PlanPorch => self.porch(),
            ClassName::PlanOpening if kind == Some(OpeningKind::Window) => self.window(),
            ClassName::PlanOpening if kind == Some(OpeningKind::Door) => self.door(),
            _ => Vec::new(),
        }
    }

    /// What it sets on `instance`, by its class (and a PlanOpening's
    /// Kind).
    pub fn settings_of(&self, instance: &axcenity_core::Instance) -> Vec<(&'static str, Value)> {
        let kind = (instance.class() == ClassName::PlanOpening)
            .then(|| OpeningKind::of(instance.property("Kind")));
        self.settings_for(instance.class(), kind)
    }
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn rgb(r: f32, g: f32, b: f32) -> Value {
    Value::Color3(Color3::new(r, g, b))
}

fn number(n: f64) -> Value {
    Value::Number(n)
}

/// The architectural material called `name` (as its file is named), or
/// "" for none.
fn library(name: Option<&str>) -> Value {
    Value::String(name.map_or(String::new(), |name| {
        format!("{LIBRARY_FOLDER}/{name}.material.json")
    }))
}

/// White: a material file drawn as pictured.
fn as_pictured() -> Value {
    rgb(1.0, 1.0, 1.0)
}

/// The walls' own look and the cladding's (its built-in material, colour,
/// thickness and the architectural material drawn over it, if any):
/// `None` for no cladding. The
/// trims are drawn with `trim_file` if there's one, else painted `trim`
/// (which the fascia and corner boards are painted either way).
fn walls(
    wall: (Material, Value),
    (trim, trim_file): (Value, Option<&str>),
    cladding: Option<(Material, Value, f64, Option<&str>)>,
    plinth: Option<(f64, Material, Value)>,
) -> Vec<(&'static str, Value)> {
    let mut out = vec![
        ("WallMaterial", Value::Material(wall.0)),
        ("WallMaterialVariant", Value::String(String::new())),
        ("WallColor", wall.1),
        ("TrimColor", trim),
        ("TrimMaterialVariant", library(trim_file)),
        ("Cladding", Value::Bool(cladding.is_some())),
        ("Foundation", Value::Bool(true)),
    ];
    if let Some((material, color, thickness, file)) = cladding {
        out.extend([
            ("CladdingMaterial", Value::Material(material)),
            ("CladdingMaterialVariant", library(file)),
            ("CladdingColor", color),
            ("CladdingThickness", number(thickness)),
        ]);
    }
    match plinth {
        Some((height, material, color)) => out.extend([
            ("PlinthHeight", number(height)),
            ("PlinthMaterial", Value::Material(material)),
            ("PlinthColor", color),
        ]),
        None => out.push(("PlinthHeight", number(0.0))),
    }
    out
}

fn roof(
    shape: &str,
    pitch: f64,
    (material, color): (Material, Value),
    eaves: &str,
    gutters: bool,
    covering: &str,
) -> Vec<(&'static str, Value)> {
    vec![
        ("Shape", item("PlanRoofShape", shape)),
        ("Pitch", number(pitch)),
        ("Material", Value::Material(material)),
        ("MaterialVariant", Value::String(String::new())),
        ("Color", color),
        ("Eaves", item("PlanRoofEaves", eaves)),
        ("Fascia", Value::Bool(true)),
        ("Gutters", Value::Bool(gutters)),
        ("RidgeCaps", Value::Bool(true)),
        ("ValleyFlashing", Value::Bool(true)),
        // Roofing materials:
        ("Covering", item("PlanRoofCovering", covering)),
    ]
}

/// A window's settings; its head is `head` (a PlanOpeningHead), its sill
/// by its wall.
fn window(
    kind: &str,
    leaves: f64,
    panes: (f64, f64),
    glass: &str,
    head: &str,
) -> Vec<(&'static str, Value)> {
    vec![
        ("WindowType", item("PlanWindowType", kind)),
        ("Leaves", number(leaves)),
        ("PanesAcross", number(panes.0)),
        ("PanesUp", number(panes.1)),
        ("Glass", item("PlanGlass", glass)),
        ("Stool", Value::Bool(true)),
        ("HeadStyle", item("PlanOpeningHead", head)),
        ("SillStyle", item("PlanOpeningSill", "Auto")),
    ]
}

/// A room's floor: an architectural material over a built-in one (which
/// still sets how it sounds underfoot), and its trims.
fn room(
    (material, file): (Material, &str),
    baseboard: bool,
    crown: bool,
) -> Vec<(&'static str, Value)> {
    vec![
        ("FloorMaterial", Value::Material(material)),
        ("FloorMaterialVariant", library(Some(file))),
        ("FloorColor", as_pictured()),
        ("Baseboard", Value::Bool(baseboard)),
        ("Crown", Value::Bool(crown)),
    ]
}

/// A door's leaves: an architectural material, or painted `color`.
fn door(leaf: Result<&str, Value>) -> Vec<(&'static str, Value)> {
    match leaf {
        Ok(file) => vec![
            ("LeafMaterialVariant", library(Some(file))),
            ("LeafColor", as_pictured()),
        ],
        Err(color) => vec![("LeafMaterialVariant", library(None)), ("LeafColor", color)],
    }
}

/// A porch's deck and posts, each an architectural material over a
/// built-in one, drawn as pictured.
fn porch(
    (deck, deck_file): (Material, &str),
    (post, post_file): (Material, &str),
) -> Vec<(&'static str, Value)> {
    vec![
        ("DeckMaterial", Value::Material(deck)),
        ("DeckMaterialVariant", library(Some(deck_file))),
        ("DeckColor", as_pictured()),
        ("PostMaterial", Value::Material(post)),
        ("PostMaterialVariant", library(Some(post_file))),
        ("PostColor", as_pictured()),
    ]
}

/// Every style, in the order the panel lists them.
pub const STYLES: &[Style] = &[
    Style {
        name: "Brick Cottage",
        tip: "Red brick on a stone plinth, white painted trim, a steep slate gable roof boxed under its eaves, double-hung windows two over two, a green front door, light oak floors and a deck of boards.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.9, 0.88, 0.84)),
                (rgb(0.93, 0.92, 0.9), Some("Painted wood")),
                Some((Material::Brick, rgb(0.56, 0.3, 0.24), 0.3, None)),
                Some((1.5, Material::Granite, rgb(0.45, 0.44, 0.42))),
            )
        },
        roof: || {
            roof(
                "Gable",
                40.0,
                (Material::Slate, rgb(0.3, 0.3, 0.33)),
                "Boxed",
                true,
                "Slate",
            )
        },
        window: || window("DoubleHung", 1.0, (2.0, 1.0), "Clear", "Auto"),
        door: || door(Err(rgb(0.16, 0.28, 0.22))),
        porch: || {
            porch(
                (Material::WoodPlanks, "Deck boards"),
                (Material::Wood, "Painted wood"),
            )
        },
        room: || room((Material::WoodPlanks, "Light oak planks"), true, true),
    },
    Style {
        name: "Farmhouse",
        tip: "White painted lap siding on a concrete footing, dark trim, a steep standing seam gable roof with its rafter tails showing, plain double-hung windows, a barn red front door, light oak floors and a deck of boards.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.92, 0.91, 0.88)),
                (rgb(0.18, 0.18, 0.2), None),
                Some((
                    Material::WoodPlanks,
                    rgb(0.97, 0.97, 0.96),
                    0.2,
                    Some("Painted lap siding"),
                )),
                Some((1.0, Material::Concrete, rgb(0.6, 0.6, 0.58))),
            )
        },
        roof: || {
            roof(
                "Gable",
                45.0,
                (Material::Metal, rgb(0.26, 0.27, 0.29)),
                "Open",
                true,
                "StandingSeam",
            )
        },
        window: || window("DoubleHung", 1.0, (1.0, 1.0), "Clear", "Auto"),
        door: || door(Err(rgb(0.45, 0.13, 0.1))),
        porch: || {
            porch(
                (Material::WoodPlanks, "Deck boards"),
                (Material::Wood, "Painted wood"),
            )
        },
        room: || room((Material::WoodPlanks, "Light oak planks"), true, true),
    },
    Style {
        name: "Modern Farmhouse",
        tip: "White painted board and batten siding, black metal window frames and fascia, a black standing seam gable roof boxed under its eaves, big casement windows, an oak front door, light oak floors and a concrete porch on oak posts.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.95, 0.95, 0.94)),
                (rgb(0.1, 0.1, 0.11), Some("Matte black metal")),
                Some((
                    Material::WoodPlanks,
                    as_pictured(),
                    0.2,
                    Some("Painted board and batten"),
                )),
                Some((0.8, Material::Concrete, rgb(0.6, 0.6, 0.58))),
            )
        },
        roof: || {
            roof(
                "Gable",
                40.0,
                (Material::Metal, rgb(0.11, 0.11, 0.12)),
                "Boxed",
                true,
                "StandingSeam",
            )
        },
        window: || window("Casement", 2.0, (1.0, 1.0), "Clear", "Auto"),
        door: || door(Ok("Stained oak")),
        porch: || {
            porch(
                (Material::Concrete, "Poured concrete"),
                (Material::Wood, "Stained oak"),
            )
        },
        room: || room((Material::WoodPlanks, "Light oak planks"), true, false),
    },
    Style {
        name: "Modern",
        tip: "Smooth white walls, black metal frames, a flat gravel roof, big fixed windows of tinted glass, no trims, a walnut front door, polished concrete floors and a concrete porch on black posts.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.95, 0.95, 0.94)),
                (rgb(0.14, 0.14, 0.15), Some("Matte black metal")),
                None,
                Some((0.6, Material::Concrete, rgb(0.42, 0.42, 0.42))),
            )
        },
        roof: || {
            roof(
                "Flat",
                0.0,
                (Material::Concrete, rgb(0.5, 0.5, 0.5)),
                "Plain",
                false,
                "Gravel",
            )
        },
        window: || window("Fixed", 1.0, (1.0, 1.0), "Tinted", "Auto"),
        door: || door(Ok("Dark walnut")),
        porch: || {
            porch(
                (Material::Concrete, "Poured concrete"),
                (Material::Metal, "Matte black metal"),
            )
        },
        room: || room((Material::Concrete, "Polished concrete"), false, false),
    },
    Style {
        name: "Stone Lodge",
        tip: "Rough stone walls, oak trim, a hipped cedar shake roof with its rafter tails showing, casement windows in pairs, a walnut front door, dark walnut floors and a deck of boards on oak posts.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.86, 0.8, 0.7)),
                (rgb(0.36, 0.25, 0.16), Some("Stained oak")),
                Some((Material::Slate, rgb(0.52, 0.5, 0.46), 0.4, None)),
                None,
            )
        },
        roof: || {
            roof(
                "Hip",
                30.0,
                (Material::Wood, rgb(0.4, 0.3, 0.22)),
                "Open",
                true,
                "CedarShakes",
            )
        },
        window: || window("Casement", 2.0, (1.0, 2.0), "Clear", "Auto"),
        door: || door(Ok("Dark walnut")),
        porch: || {
            porch(
                (Material::WoodPlanks, "Deck boards"),
                (Material::Wood, "Stained oak"),
            )
        },
        room: || room((Material::Wood, "Dark walnut planks"), true, true),
    },
    Style {
        name: "Classic",
        tip: "Pale grey-blue painted lap siding on a brick plinth, white painted trim, a hipped shingle roof boxed under its eaves, double-hung windows three over three, a crown over each, a black front door, herringbone parquet floors and a brick porch.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.9, 0.88, 0.84)),
                (rgb(0.95, 0.95, 0.94), Some("Painted wood")),
                Some((
                    Material::WoodPlanks,
                    rgb(0.7, 0.77, 0.82),
                    0.2,
                    Some("Painted lap siding"),
                )),
                Some((1.5, Material::Brick, rgb(0.52, 0.28, 0.22))),
            )
        },
        roof: || {
            roof(
                "Hip",
                30.0,
                (Material::Slate, rgb(0.28, 0.29, 0.32)),
                "Boxed",
                true,
                "AsphaltShingles",
            )
        },
        window: || window("DoubleHung", 1.0, (3.0, 1.0), "Clear", "Crown"),
        door: || door(Err(rgb(0.08, 0.08, 0.09))),
        porch: || {
            porch(
                (Material::Brick, "Brick pavers"),
                (Material::Wood, "Painted wood"),
            )
        },
        room: || room((Material::WoodPlanks, "Herringbone parquet"), true, true),
    },
];
