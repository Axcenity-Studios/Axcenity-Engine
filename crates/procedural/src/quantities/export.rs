//! A takeoff written out: as CSV for a spreadsheet (one table after
//! another, each with a title and a header row, a blank line between) or
//! as JSON for other programs. Figures are in a real-world unit: metres
//! for any metric choice, feet or inches for those, or world units.

use axcenity_core::units::LengthUnit;
use serde_json::{Value as Json, json};

use super::Quantities;

/// The units a takeoff is written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// World units in one of the length unit.
    per: f64,
    /// The length unit's short name: `m`, `ft`, `in` or `u`.
    pub name: &'static str,
}

impl Measure {
    /// What `unit` writes: millimetres and centimetres write metres (as
    /// plans give areas), feet and inches write feet.
    pub fn of(unit: LengthUnit) -> Measure {
        let (unit, name) = match unit {
            LengthUnit::Units => (LengthUnit::Units, "u"),
            LengthUnit::Millimetres | LengthUnit::Centimetres | LengthUnit::Metres => {
                (LengthUnit::Metres, "m")
            }
            LengthUnit::Inches => (LengthUnit::Inches, "in"),
            LengthUnit::Feet | LengthUnit::FeetAndInches => (LengthUnit::Feet, "ft"),
        };
        Measure {
            per: unit.in_units(),
            name,
        }
    }

    pub fn length(self, units: f64) -> f64 {
        round(units / self.per)
    }

    pub fn area(self, square_units: f64) -> f64 {
        round(square_units / (self.per * self.per))
    }

    pub fn volume(self, cubic_units: f64) -> f64 {
        round(cubic_units / (self.per * self.per * self.per))
    }
}

/// Three decimals, and no `-0`.
fn round(value: f64) -> f64 {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// `quantities` as CSV, in `unit`.
pub fn csv(quantities: &Quantities, unit: LengthUnit) -> String {
    let m = Measure::of(unit);
    let (l, a, v) = (
        format!("({})", m.name),
        format!("({}2)", m.name),
        format!("({}3)", m.name),
    );
    let mut out = Table::default();

    out.title("Walls by material");
    out.row([
        "Material".to_owned(),
        "Walls".to_owned(),
        format!("Length {l}"),
        format!("Gross area {a}"),
        format!("Openings {a}"),
        format!("Net area {a}"),
        format!("Volume {v}"),
    ]);
    for total in quantities.wall_totals() {
        out.row([
            total.material,
            total.walls.to_string(),
            num(m.length(total.length)),
            num(m.area(total.gross_area)),
            num(m.area(total.openings_area)),
            num(m.area(total.net_area)),
            num(m.volume(total.volume)),
        ]);
    }

    let phased = quantities.has_phases();
    if phased {
        out.title("By renovation phase");
        out.row([
            "Phase".to_owned(),
            "Walls".to_owned(),
            format!("Wall length {l}"),
            format!("Wall net area {a}"),
            format!("Wall volume {v}"),
            "Doors".to_owned(),
            "Windows".to_owned(),
            "Openings".to_owned(),
            format!("Floor area {a}"),
            "Stairs".to_owned(),
            "Parts".to_owned(),
            format!("Part volume {v}"),
        ]);
        for total in quantities.phase_totals() {
            out.row([
                total.phase.name().to_owned(),
                total.walls.to_string(),
                num(m.length(total.wall_length)),
                num(m.area(total.wall_area)),
                num(m.volume(total.wall_volume)),
                total.doors.to_string(),
                total.windows.to_string(),
                total.openings.to_string(),
                num(m.area(total.floor_area)),
                total.stairs.to_string(),
                total.parts.to_string(),
                num(m.volume(total.part_volume)),
            ]);
        }
    }

    out.title("Walls");
    out.row([
        "Plan".to_owned(),
        "Wall".to_owned(),
        "Material".to_owned(),
        format!("Length {l}"),
        format!("Height {l}"),
        format!("Thickness {l}"),
        format!("Gross area {a}"),
        format!("Openings {a}"),
        format!("Net area {a}"),
        format!("Volume {v}"),
    ]);
    for plan in &quantities.plans {
        for wall in &plan.walls {
            out.row([
                plan.name.clone(),
                wall.name.clone(),
                wall.material.clone(),
                num(m.length(wall.length)),
                num(m.length(wall.height)),
                num(m.length(wall.thickness)),
                num(m.area(wall.gross_area)),
                num(m.area(wall.openings_area)),
                num(m.area(wall.net_area)),
                num(m.volume(wall.volume)),
            ]);
        }
    }

    out.title("Rooms");
    out.row([
        "Plan".to_owned(),
        "Room".to_owned(),
        "Floor material".to_owned(),
        format!("Floor area {a}"),
        format!("Ceiling area {a}"),
        format!("Perimeter {l}"),
        format!("Paint {a}"),
        format!("Baseboard {l}"),
        format!("Crown {l}"),
    ]);
    for plan in &quantities.plans {
        for room in &plan.rooms {
            out.row([
                plan.name.clone(),
                room.name.clone(),
                room.floor_material.clone(),
                num(m.area(room.floor_area)),
                num(m.area(room.ceiling_area)),
                num(m.length(room.perimeter)),
                num(m.area(room.paint_area)),
                num(m.length(room.baseboard)),
                num(m.length(room.crown)),
            ]);
        }
    }

    out.title("Door and window schedule");
    out.row([
        "Kind".to_owned(),
        "Type".to_owned(),
        "Count".to_owned(),
        format!("Width {l}"),
        format!("Height {l}"),
        format!("Sill {l}"),
        "Leaves".to_owned(),
        "Operation".to_owned(),
        "Marks".to_owned(),
    ]);
    for row in quantities.schedule() {
        out.row([
            row.kind.name().to_owned(),
            row.preset,
            row.count.to_string(),
            num(m.length(row.width)),
            num(m.length(row.height)),
            num(m.length(row.sill)),
            row.leaves.to_string(),
            row.operation,
            row.marks.join("; "),
        ]);
    }

    out.title("Stairs");
    out.row([
        "Plan".to_owned(),
        "Stair".to_owned(),
        "Shape".to_owned(),
        "Risers".to_owned(),
        format!("Riser {l}"),
        "Treads".to_owned(),
        "Landings".to_owned(),
        format!("Width {l}"),
        format!("Rise {l}"),
        format!("Handrail {l}"),
    ]);
    for plan in &quantities.plans {
        for stair in &plan.stairs {
            out.row([
                plan.name.clone(),
                stair.name.clone(),
                stair.shape.name().to_owned(),
                stair.risers.to_string(),
                num(m.length(stair.riser)),
                stair.treads.to_string(),
                stair.landings.to_string(),
                num(m.length(stair.width)),
                num(m.length(stair.rise)),
                num(m.length(stair.handrail)),
            ]);
        }
    }

    out.title("Trims and railings");
    out.row([
        "Plan".to_owned(),
        format!("Baseboard {l}"),
        format!("Crown {l}"),
        format!("Handrail {l}"),
        "Posts".to_owned(),
        "Balusters".to_owned(),
    ]);
    for plan in &quantities.plans {
        let (baseboard, crown, handrail) = plan.trims();
        out.row([
            plan.name.clone(),
            num(m.length(baseboard)),
            num(m.length(crown)),
            num(m.length(handrail)),
            plan.railings
                .iter()
                .map(|r| r.posts)
                .sum::<usize>()
                .to_string(),
            plan.railings
                .iter()
                .map(|r| r.balusters)
                .sum::<usize>()
                .to_string(),
        ]);
    }

    out.title("Parts");
    let header = [
        "Class".to_owned(),
        "Material".to_owned(),
        "Count".to_owned(),
        format!("Volume {v}"),
        format!("Box volume of meshes {v}"),
    ];
    // With phases marked, alike parts in two phases are two rows: say which.
    if phased {
        let [class, material, count, volume, boxed] = header;
        out.row([class, material, "Phase".to_owned(), count, volume, boxed]);
    } else {
        out.row(header);
    }
    for part in &quantities.parts {
        let cells = [
            part.class.clone(),
            part.material.clone(),
            part.count.to_string(),
            num(m.volume(part.volume)),
            num(m.volume(part.boxed_volume)),
        ];
        if phased {
            let [class, material, count, volume, boxed] = cells;
            let phase = part.phase.name().to_owned();
            out.row([class, material, phase, count, volume, boxed]);
        } else {
            out.row(cells);
        }
    }
    out.text
}

/// `quantities` as JSON, in `unit` (pretty-printed).
pub fn json(quantities: &Quantities, unit: LengthUnit) -> String {
    serde_json::to_string_pretty(&json_value(quantities, unit)).unwrap_or_default()
}

/// `quantities` as a JSON value, in `unit`: what [`json`] writes.
pub fn json_value(quantities: &Quantities, unit: LengthUnit) -> Json {
    let m = Measure::of(unit);
    let plans: Vec<Json> = quantities
        .plans
        .iter()
        .map(|plan| {
            let (baseboard, crown, handrail) = plan.trims();
            json!({
                "name": plan.name,
                "walls": plan.walls.iter().map(|w| json!({
                    "name": w.name,
                    "material": w.material,
                    "length": m.length(w.length),
                    "height": m.length(w.height),
                    "thickness": m.length(w.thickness),
                    "grossArea": m.area(w.gross_area),
                    "openingsArea": m.area(w.openings_area),
                    "netArea": m.area(w.net_area),
                    "volume": m.volume(w.volume),
                    "phase": w.phase.name(),
                })).collect::<Vec<_>>(),
                "rooms": plan.rooms.iter().map(|r| json!({
                    "name": r.name,
                    "floorMaterial": r.floor_material,
                    "floorArea": m.area(r.floor_area),
                    "ceilingArea": m.area(r.ceiling_area),
                    "perimeter": m.length(r.perimeter),
                    "paintArea": m.area(r.paint_area),
                    "baseboard": m.length(r.baseboard),
                    "crown": m.length(r.crown),
                    "phase": r.phase.name(),
                })).collect::<Vec<_>>(),
                "openings": plan.openings.iter().map(|o| json!({
                    "name": o.name,
                    "kind": o.kind.name(),
                    "type": o.preset,
                    "wall": o.wall,
                    "width": m.length(o.width),
                    "height": m.length(o.height),
                    "sill": m.length(o.sill),
                    "leaves": o.leaves,
                    "operation": o.operation,
                    "phase": o.phase.name(),
                })).collect::<Vec<_>>(),
                "stairs": plan.stairs.iter().map(|s| json!({
                    "name": s.name,
                    "shape": s.shape.name(),
                    "risers": s.risers,
                    "riser": m.length(s.riser),
                    "treads": s.treads,
                    "landings": s.landings,
                    "width": m.length(s.width),
                    "rise": m.length(s.rise),
                    "handrail": m.length(s.handrail),
                    "phase": s.phase.name(),
                })).collect::<Vec<_>>(),
                "railings": plan.railings.iter().map(|r| json!({
                    "name": r.name,
                    "handrail": m.length(r.handrail),
                    "posts": r.posts,
                    "balusters": r.balusters,
                    "phase": r.phase.name(),
                })).collect::<Vec<_>>(),
                "trims": {
                    "baseboard": m.length(baseboard),
                    "crown": m.length(crown),
                    "handrail": m.length(handrail),
                },
            })
        })
        .collect();
    json!({
        "format": 1,
        "unit": m.name,
        "plans": plans,
        "wallTotals": quantities.wall_totals().iter().map(|t| json!({
            "material": t.material,
            "walls": t.walls,
            "length": m.length(t.length),
            "grossArea": m.area(t.gross_area),
            "openingsArea": m.area(t.openings_area),
            "netArea": m.area(t.net_area),
            "volume": m.volume(t.volume),
        })).collect::<Vec<_>>(),
        "schedule": quantities.schedule().iter().map(|row| json!({
            "kind": row.kind.name(),
            "type": row.preset,
            "count": row.count,
            "width": m.length(row.width),
            "height": m.length(row.height),
            "sill": m.length(row.sill),
            "leaves": row.leaves,
            "operation": row.operation,
            "marks": row.marks,
        })).collect::<Vec<_>>(),
        "parts": quantities.parts.iter().map(|p| json!({
            "class": p.class,
            "material": p.material,
            "count": p.count,
            "volume": m.volume(p.volume),
            "boxedVolume": m.volume(p.boxed_volume),
            "phase": p.phase.name(),
        })).collect::<Vec<_>>(),
        "phaseTotals": quantities.phase_totals().iter().map(|t| json!({
            "phase": t.phase.name(),
            "walls": t.walls,
            "wallLength": m.length(t.wall_length),
            "wallNetArea": m.area(t.wall_area),
            "wallVolume": m.volume(t.wall_volume),
            "doors": t.doors,
            "windows": t.windows,
            "openings": t.openings,
            "floorArea": m.area(t.floor_area),
            "stairs": t.stairs,
            "parts": t.parts,
            "partVolume": m.volume(t.part_volume),
        })).collect::<Vec<_>>(),
    })
}

fn num(value: f64) -> String {
    value.to_string()
}

/// CSV being written: tables one after another.
#[derive(Default)]
struct Table {
    text: String,
}

impl Table {
    /// A blank line after the table before (if any), then `title` alone.
    fn title(&mut self, title: &str) {
        if !self.text.is_empty() {
            self.text.push_str("\r\n");
        }
        self.text.push_str(&field(title));
        self.text.push_str("\r\n");
    }

    fn row<const N: usize>(&mut self, cells: [String; N]) {
        let line: Vec<String> = cells.iter().map(|cell| field(cell)).collect();
        self.text.push_str(&line.join(","));
        self.text.push_str("\r\n");
    }
}

/// One CSV field: quoted when it holds a comma, quote or line break
/// (quotes doubled), and with a `'` before a leading `=`, `+`, `-` or `@`
/// that isn't a number, so a spreadsheet never runs a name as a formula.
fn field(text: &str) -> String {
    let mut text = text.to_owned();
    if text.starts_with(['=', '+', '-', '@']) && text.parse::<f64>().is_err() {
        text.insert(0, '\'');
    }
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}
