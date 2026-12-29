//! The Roof step's trim and flashing rows (Paul 2026-12-25: "adjust the
//! trim and flashing in general like changing the color and material to
//! wood vinyl metal etc"): one row for the whole roof's trim, and under
//! Set parts apart a row each for the fascia, rakes, soffit, gutters,
//! flashing and ridge caps. Each row is a few tiles (paint, vinyl, metal,
//! copper, wood and a few architectural materials, then More for the whole
//! material picker), a colour and a reset. What's picked is the roof's
//! `Trim` property (`procedural` `floor_plan/roof_trim.rs`), so a drawn
//! roof copies it with the rest of its settings.

use axcenity_core::{Color3, Material};
use axcenity_procedural::floor_plan::{Roof, RoofTrim, TrimLook, TrimPart};

use super::architectural_materials;
use super::material_picker::PickedMaterial;
use super::quick_tiles::{self, Clicked, QuickTile};
use super::*;
use crate::widgets::Tip;

/// The kinds of trim a row's first tiles offer, each a built-in material
/// and, where it has one, its own colour.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Painted,
    Vinyl,
    Metal,
    Copper,
    Wood,
}

impl Kind {
    const ALL: [Kind; 5] = [
        Kind::Painted,
        Kind::Vinyl,
        Kind::Metal,
        Kind::Copper,
        Kind::Wood,
    ];

    fn name(self) -> &'static str {
        match self {
            Kind::Painted => "Painted",
            Kind::Vinyl => "Vinyl",
            Kind::Metal => "Metal",
            Kind::Copper => "Copper",
            Kind::Wood => "Wood",
        }
    }

    fn hover(self) -> &'static str {
        match self {
            Kind::Painted => "Satin paint over wood or aluminium, in the colour beside the row.",
            Kind::Vinyl => {
                "Smooth vinyl, a little glossier than paint, in the colour beside the row."
            }
            Kind::Metal => "Bare sheet metal: galvanised steel or mill-finish aluminium.",
            Kind::Copper => {
                "Copper sheet, as gutters and flashing are made on older and grander houses."
            }
            Kind::Wood => "Natural wood boards, such as cedar, oiled rather than painted.",
        }
    }

    fn material(self) -> Material {
        match self {
            Kind::Painted => Material::Plastic,
            Kind::Vinyl => Material::SmoothPlastic,
            Kind::Metal | Kind::Copper => Material::Metal,
            Kind::Wood => Material::Wood,
        }
    }

    /// The colour picking it sets, or `None` to keep the row's colour.
    fn color(self) -> Option<Color3> {
        match self {
            Kind::Painted | Kind::Vinyl => None,
            Kind::Metal => Some(Color3::new(0.74, 0.75, 0.77)),
            Kind::Copper => Some(COPPER),
            Kind::Wood => Some(Color3::new(0.72, 0.52, 0.36)),
        }
    }

    /// Which kind `look` is, if it's one of these.
    fn of(look: &TrimLook) -> Option<Kind> {
        if look.variant.is_some() {
            return None;
        }
        match look.material {
            Material::Plastic => Some(Kind::Painted),
            Material::SmoothPlastic => Some(Kind::Vinyl),
            Material::Metal if look.color == COPPER => Some(Kind::Copper),
            Material::Metal => Some(Kind::Metal),
            Material::Wood => Some(Kind::Wood),
            _ => None,
        }
    }
}

const COPPER: Color3 = Color3 {
    r: 0.72,
    g: 0.45,
    b: 0.2,
};

/// The architectural materials a row offers after the kinds.
const BASICS: [&str; 3] = ["stained_oak", "dark_walnut", "matte_black_metal"];

/// What a row's tile picks.
#[derive(Clone, Debug, PartialEq)]
enum Pick {
    Kind(Kind),
    File(String),
}

/// What a row asked for.
enum Ask {
    Look(TrimLook),
    /// The colour, mid-drag or picked.
    Color(Color3),
    Reset,
}

impl EditorApp {
    /// The roof's trim and flashing rows: the whole roof's, then each
    /// part's under Set parts apart.
    pub(super) fn roof_trim_rows(&mut self, ui: &mut egui::Ui, roof: &Roof) {
        let Some(paint) = self.plan_trim_color(roof.id) else {
            return;
        };
        let mut trim = roof.trim.clone();
        let mut asked = None;
        ui.add_space(4.0);
        if let Some(ask) = self.trim_row(ui, roof, TrimPart::Trim, paint) {
            asked = Some((TrimPart::Trim, ask));
        }
        let header = egui::CollapsingHeader::new("Set parts apart")
            .id_salt(("roof trim parts", roof.id))
            .default_open(TrimPart::ALL[1..].iter().any(|&p| trim.get(p).is_some()))
            .show(ui, |ui| {
                let mut asked = None;
                for part in TrimPart::ALL.into_iter().skip(1) {
                    ui.add_space(2.0);
                    if let Some(ask) = self.trim_row(ui, roof, part, paint) {
                        asked = Some((part, ask));
                    }
                }
                asked
            });
        header.header_response.tip("Make the fascia, rakes, soffit, gutters, flashing or ridge caps of their own material and colour. A part not set apart is as the whole roof's.");
        if let Some(Some(ask)) = header.body_returned {
            asked = Some(ask);
        }
        let Some((part, ask)) = asked else {
            return;
        };
        let shown = shown_look(&trim, part, roof, paint);
        let (look, label, done) = match ask {
            Ask::Look(look) => {
                let label = format!("{} {}", look_name(Some(&look)), part_name(part));
                (Some(look), label, true)
            }
            Ask::Color(color) => {
                let look = TrimLook { color, ..shown };
                let label = format!("{} Color", part_name(part));
                let done = !ui.ctx().input(|i| i.pointer.any_down());
                (Some(look), label, done)
            }
            Ask::Reset => (None, format!("Reset {}", part_name(part)), true),
        };
        trim.set(part, look);
        if let Some(file) = trim.get(part).and_then(|look| look.variant.clone()) {
            self.install_library_file(&file);
        }
        self.set_roof_trim(roof.id, &trim, label, done);
    }

    /// One part's row: its name and what it is now, its colour and reset,
    /// then its tiles (and the whole picker under them when More is open).
    fn trim_row(
        &mut self,
        ui: &mut egui::Ui,
        roof: &Roof,
        part: TrimPart,
        paint: Color3,
    ) -> Option<Ask> {
        let trim = &roof.trim;
        let own = trim.get(part);
        let shown = shown_look(trim, part, roof, paint);
        let mut ask = None;
        let ctx = ui.ctx().clone();
        // A part's tiles show once its Change is clicked, so the fold
        // stays a short list; the whole roof's always show.
        let shut_id = egui::Id::new(("roof trim part tiles", salt(part)));
        let mut tiles_shown =
            part == TrimPart::Trim || ctx.data(|d| d.get_temp::<bool>(shut_id).unwrap_or(false));
        ui.horizontal(|ui| {
            ui.label(part_name(part)).tip(part_tip(part));
            let now = match own {
                Some(look) => look_name(Some(look)),
                None if part == TrimPart::Trim || part == TrimPart::RidgeCaps => {
                    "As built".to_owned()
                }
                None if trim.get(TrimPart::Trim).is_some() => "As the whole roof".to_owned(),
                None => "As built".to_owned(),
            };
            ui.label(egui::RichText::new(now).strong());
            if own.is_some() {
                let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                let mut bytes = [shown.color.r, shown.color.g, shown.color.b].map(byte);
                if crate::color_palette::edit_srgb(ui, &mut bytes)
                    .tip("Its colour. A material file is tinted by it: white draws it as pictured.")
                    .changed()
                {
                    let [r, g, b] = bytes.map(|c| f32::from(c) / 255.0);
                    ask = Some(Ask::Color(Color3::new(r, g, b)));
                }
                let back = if part == TrimPart::Trim || part == TrimPart::RidgeCaps {
                    "Back to how it's built by default."
                } else {
                    "Back to the whole roof's trim."
                };
                if ui.small_button("↺").tip(back).clicked() {
                    ask = Some(Ask::Reset);
                }
            }
            if part != TrimPart::Trim {
                let (name, tip) = if tiles_shown {
                    ("Done", "Hide its materials.")
                } else {
                    ("Change…", "Show the materials to make it of.")
                };
                if ui.small_button(name).tip(tip).clicked() {
                    tiles_shown = !tiles_shown;
                    ctx.data_mut(|d| d.insert_temp(shut_id, tiles_shown));
                }
            }
        });
        if !tiles_shown {
            return ask;
        }
        let salt = salt(part);
        let open = quick_tiles::is_open(&ctx, salt);
        // Paint and vinyl keep the colour it's drawn in now, when that's
        // paint or vinyl; else the whole roof's paint, else the trim colour.
        let painted = |look: &TrimLook| {
            look.variant.is_none() && Kind::of(look).is_some_and(|k| k.color().is_none())
        };
        let whole = trim.get(TrimPart::Trim).filter(|look| painted(look));
        let paint_now = match whole {
            _ if painted(&shown) => shown.color,
            Some(look) if part != TrimPart::RidgeCaps => look.color,
            _ => paint,
        };
        let mut tiles: Vec<QuickTile<Pick>> = Kind::ALL
            .into_iter()
            .map(|kind| QuickTile {
                key: Pick::Kind(kind),
                name: kind.name().to_owned(),
                hover: kind.hover().to_owned(),
                picture: match kind {
                    Kind::Painted | Kind::Vinyl => quick_tiles::swatch(paint_now),
                    _ => quick_tiles::swatch(kind.color().unwrap_or(paint)),
                },
            })
            .collect();
        let mut files: Vec<String> = BASICS
            .iter()
            .filter_map(|stem| architectural_materials::entry(stem))
            .map(|entry| entry.material_file())
            .collect();
        if let Some(path) = own.and_then(|look| look.variant.clone())
            && !files.contains(&path)
        {
            files.insert(0, path);
        }
        for path in files {
            tiles.push(self.file_tile(&ctx, &path, Pick::File(path.clone())));
        }
        let current = own.map(|look| match (&look.variant, Kind::of(look)) {
            (Some(path), _) => Pick::File(path.clone()),
            (None, Some(kind)) => Pick::Kind(kind),
            // A built-in material from More: no tile of its own.
            (None, None) => Pick::File(String::new()),
        });
        match quick_tiles::tile_row(ui, &tiles, current.as_ref(), Some(open)) {
            Some(Clicked::Pick(Pick::Kind(kind))) => {
                let color = kind.color().unwrap_or(paint_now);
                ask = Some(Ask::Look(TrimLook {
                    material: kind.material(),
                    color,
                    variant: None,
                }));
            }
            Some(Clicked::Pick(Pick::File(path))) => ask = Some(Ask::Look(file_look(path))),
            Some(Clicked::More) => quick_tiles::set_open(&ctx, salt, !open),
            None => {}
        }
        if open {
            let picked = own.map(|look| match &look.variant {
                Some(path) => PickedMaterial::File(path.clone()),
                None => PickedMaterial::BuiltIn(look.material),
            });
            match self.material_picker(ui, salt, picked.as_ref(), 300.0) {
                Some(PickedMaterial::File(path)) => ask = Some(Ask::Look(file_look(path))),
                Some(PickedMaterial::BuiltIn(material)) => {
                    ask = Some(Ask::Look(TrimLook {
                        material,
                        color: shown.color,
                        variant: None,
                    }));
                }
                None => {}
            }
        }
        ask
    }

    /// The `TrimColor` of the plan `roof` is on: what the trim is painted
    /// by default.
    fn plan_trim_color(&self, roof: InstanceId) -> Option<Color3> {
        let plan = self.world.get(roof)?.parent()?;
        match self.world.get(plan)?.property("TrimColor") {
            Some(Value::Color3(color)) => Some(*color),
            _ => Some(Color3::new(0.95, 0.95, 0.93)),
        }
    }

    /// Sets the roof's `Trim` to `trim` as one undo step named `label`;
    /// a colour dragged merges into one step until `done`.
    pub(super) fn set_roof_trim(
        &mut self,
        roof: InstanceId,
        trim: &RoofTrim,
        label: String,
        done: bool,
    ) {
        self.change_many(
            Field::Property("Trim"),
            label,
            vec![(
                roof,
                vec![Edit::Property("Trim", Value::String(trim.text()))],
            )],
        );
        if done {
            self.history.seal();
        }
        self.generate_frame();
    }
}

/// How `part` is drawn now, as a choice to start a change from: its own,
/// else the whole roof's, else paint in the trim colour (the flashing in
/// the roof's colour).
fn shown_look(trim: &RoofTrim, part: TrimPart, roof: &Roof, paint: Color3) -> TrimLook {
    trim.chosen(part).cloned().unwrap_or(TrimLook {
        material: Material::Plastic,
        color: match part {
            TrimPart::Flashing | TrimPart::RidgeCaps => roof.color,
            _ => paint,
        },
        variant: None,
    })
}

/// A material file's choice, drawn as pictured.
fn file_look(path: String) -> TrimLook {
    TrimLook {
        material: Material::Plastic,
        color: Color3::new(1.0, 1.0, 1.0),
        variant: Some(path),
    }
}

/// What a row says the part is made of.
fn look_name(look: Option<&TrimLook>) -> String {
    match look {
        None => "As built".to_owned(),
        Some(look) => match (&look.variant, Kind::of(look)) {
            (Some(path), _) => PickedMaterial::File(path.clone()).name(),
            (None, Some(kind)) => kind.name().to_owned(),
            (None, None) => PickedMaterial::BuiltIn(look.material).name(),
        },
    }
}

fn part_name(part: TrimPart) -> &'static str {
    match part {
        TrimPart::Trim => "Trim",
        TrimPart::Fascia => "Fascia",
        TrimPart::Rakes => "Rakes",
        TrimPart::Soffit => "Soffit",
        TrimPart::Gutters => "Gutters",
        TrimPart::Flashing => "Flashing",
        TrimPart::RidgeCaps => "Ridge caps",
    }
}

fn part_tip(part: TrimPart) -> &'static str {
    match part {
        TrimPart::Trim => {
            "What the whole roof's trim is made of: its fascia, rakes, soffit, gutters and flashing. As built, they're painted in the plan's TrimColor and the flashing is the roof's colour."
        }
        TrimPart::Fascia => "The boards along the eaves, behind the gutters.",
        TrimPart::Rakes => "The boards up the gable ends.",
        TrimPart::Soffit => {
            "Under the eaves: the soffit boards, the eave returns and open rafter tails."
        }
        TrimPart::Gutters => {
            "The gutters, their hangers and end caps, the downspouts and their straps."
        }
        TrimPart::Flashing => {
            "The sheet metal: valleys, a gambrel's or mansard's break, the drip edge over the fascia, a flat roof's coping and the flashing round skylights."
        }
        TrimPart::RidgeCaps => {
            "The caps along the ridges and hips. As built, they're the covering's own."
        }
    }
}

/// Keeps each part's More open apart from the others'.
fn salt(part: TrimPart) -> &'static str {
    match part {
        TrimPart::Trim => "roof trim",
        TrimPart::Fascia => "roof trim fascia",
        TrimPart::Rakes => "roof trim rakes",
        TrimPart::Soffit => "roof trim soffit",
        TrimPart::Gutters => "roof trim gutters",
        TrimPart::Flashing => "roof trim flashing",
        TrimPart::RidgeCaps => "roof trim ridge caps",
    }
}
