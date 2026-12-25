//! Style presets (world building, building list item 6): a whole house's
//! look in one pick. Each style is the settings it gives a FloorPlan (its
//! walls, trim, cladding and plinth), its PlanRoofs (shape, pitch,
//! covering, eaves), its windows (how they open, their panes and glass)
//! and its rooms (floors and trims). The editor's floor plan panel sets
//! them on a plan and every level above it, as one undo step; sizes and
//! places stay as they are.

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
    room: fn() -> Vec<(&'static str, Value)>,
}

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

    /// What it sets on a PlanRoom.
    pub fn room(&self) -> Vec<(&'static str, Value)> {
        (self.room)()
    }

    /// What it sets on `class`, nothing for a class it doesn't touch.
    /// Windows only: a door or a plain opening keeps its own.
    pub fn settings_for(
        &self,
        class: ClassName,
        kind: Option<OpeningKind>,
    ) -> Vec<(&'static str, Value)> {
        match class {
            ClassName::FloorPlan => self.plan(),
            ClassName::PlanRoof => self.roof(),
            ClassName::PlanRoom => self.room(),
            ClassName::PlanOpening if kind == Some(OpeningKind::Window) => self.window(),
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

/// The walls' own look and the cladding's: `None` for no cladding.
fn walls(
    wall: (Material, Value),
    trim: Value,
    cladding: Option<(Material, Value, f64)>,
    plinth: Option<(f64, Material, Value)>,
) -> Vec<(&'static str, Value)> {
    let mut out = vec![
        ("WallMaterial", Value::Material(wall.0)),
        ("WallMaterialVariant", Value::String(String::new())),
        ("WallColor", wall.1),
        ("TrimColor", trim),
        ("Cladding", Value::Bool(cladding.is_some())),
        ("Foundation", Value::Bool(true)),
    ];
    if let Some((material, color, thickness)) = cladding {
        out.extend([
            ("CladdingMaterial", Value::Material(material)),
            ("CladdingMaterialVariant", Value::String(String::new())),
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

fn room(floor: (Material, Value), trims: bool) -> Vec<(&'static str, Value)> {
    vec![
        ("FloorMaterial", Value::Material(floor.0)),
        ("FloorMaterialVariant", Value::String(String::new())),
        ("FloorColor", floor.1),
        ("Baseboard", Value::Bool(trims)),
        ("Crown", Value::Bool(trims)),
    ]
}

/// Every style, in the order the panel lists them.
pub const STYLES: &[Style] = &[
    Style {
        name: "Brick Cottage",
        tip: "Red brick on a stone plinth, white trim, a steep slate gable roof boxed under its eaves, double-hung windows two over two.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.9, 0.88, 0.84)),
                rgb(0.93, 0.92, 0.9),
                Some((Material::Brick, rgb(0.56, 0.3, 0.24), 0.3)),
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
        room: || room((Material::WoodPlanks, rgb(0.6, 0.45, 0.32)), true),
    },
    Style {
        name: "Farmhouse",
        tip: "White board siding on a concrete footing, dark trim, a steep standing seam gable roof with its rafter tails showing, plain double-hung windows.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.92, 0.91, 0.88)),
                rgb(0.18, 0.18, 0.2),
                Some((Material::WoodPlanks, rgb(0.92, 0.92, 0.9), 0.2)),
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
        room: || room((Material::WoodPlanks, rgb(0.66, 0.52, 0.38)), true),
    },
    Style {
        name: "Modern",
        tip: "Smooth white walls, dark frames, a flat gravel roof, big fixed windows of tinted glass, no trims.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.95, 0.95, 0.94)),
                rgb(0.14, 0.14, 0.15),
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
        room: || room((Material::Concrete, rgb(0.7, 0.7, 0.68)), false),
    },
    Style {
        name: "Stone Lodge",
        tip: "Rough stone walls, brown wood trim, a hipped cedar shake roof with its rafter tails showing, casement windows in pairs.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.86, 0.8, 0.7)),
                rgb(0.36, 0.25, 0.16),
                Some((Material::Slate, rgb(0.52, 0.5, 0.46), 0.4)),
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
        room: || room((Material::Wood, rgb(0.5, 0.36, 0.24)), true),
    },
    Style {
        name: "Classic",
        tip: "Pale grey-blue siding on a brick plinth, white trim, a hipped shingle roof boxed under its eaves, double-hung windows three over three, a crown over each.",
        plan: || {
            walls(
                (Material::Plastic, rgb(0.9, 0.88, 0.84)),
                rgb(0.95, 0.95, 0.94),
                Some((Material::WoodPlanks, rgb(0.66, 0.72, 0.76), 0.2)),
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
        room: || room((Material::WoodPlanks, rgb(0.6, 0.45, 0.32)), true),
    },
];
