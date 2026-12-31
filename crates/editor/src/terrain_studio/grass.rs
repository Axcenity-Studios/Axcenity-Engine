//! The Grass section (foliage plan G1): the terrain's GrassLayers, wild
//! grass drawn on the graphics card with weeds, flowers and dead brush
//! among it. Layers are added from presets and edited in Properties
//! (`docs/terrain.md`).
//!
//! The Grass brush's settings are here too: its grass types (one painted
//! GrassLayer each, made from a preset the first time it's picked), the
//! brush, what Shift erases and the wind the grass sways in.

use super::*;
use axcenity_locale::{tr, tr_args, tr_key};

/// A GrassLayer to start from: its name and the properties it changes
/// from a new GrassLayer's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassPreset {
    pub name: &'static str,
    pub hint: &'static str,
    pub numbers: &'static [(&'static str, f64)],
    pub colors: &'static [(&'static str, [f32; 3])],
}

impl GrassPreset {
    /// The properties a new layer from this preset gets.
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let numbers = self
            .numbers
            .iter()
            .map(|&(name, value)| (name, Value::Number(value)));
        let colors = self
            .colors
            .iter()
            .map(|&(name, [r, g, b])| (name, Value::Color3(Color3::new(r, g, b))));
        numbers.chain(colors).collect()
    }
}

pub const GRASS_PRESETS: [GrassPreset; 8] = [
    GrassPreset {
        name: "Wild Meadow",
        hint: tr_key("Knee-high grass in patches, with weeds, flowers and seed heads among it"),
        numbers: &[("Weeds", 0.1), ("Flowers", 0.06), ("SeedHeads", 0.06)],
        colors: &[],
    },
    GrassPreset {
        name: "Lawn",
        hint: tr_key("Short, even and thick, with a few weeds"),
        numbers: &[
            // Mown: grown as a lawn (`Lawn`), fine blades cut to about
            // 8 cm. Until 2026-12-31 it was a field's tufts, only short:
            // from the editor's view leafy rows like a crop, the ground
            // showing between them.
            ("BladeHeight", 0.22),
            ("Density", 30.0),
            ("Clumping", 0.1),
            ("Lean", 0.2),
            ("Dryness", 0.05),
            ("ColorVariation", 0.3),
            ("Weeds", 0.05),
            ("Flowers", 0.0),
            ("SeedHeads", 0.0),
            ("DeadBrush", 0.0),
            ("Lawn", 1.0),
        ],
        // A watered lawn's green in photos of mown lawns, deeper and less
        // yellow than a meadow's.
        colors: &[
            ("RootColor", [0.14, 0.26, 0.07]),
            ("TipColor", [0.31, 0.49, 0.15]),
        ],
    },
    GrassPreset {
        name: "Tall Grass",
        hint: tr_key("Waist-high tussocks gone to seed"),
        numbers: &[
            ("BladeHeight", 2.6),
            ("Density", 9.0),
            ("Clumping", 0.55),
            ("Curvature", 0.7),
            ("SeedHeads", 0.12),
            ("Weeds", 0.05),
            ("Flowers", 0.02),
        ],
        colors: &[],
    },
    GrassPreset {
        name: "Dry Steppe",
        hint: tr_key("Sparse, sun-bleached tussocks with dead brush between"),
        numbers: &[
            ("BladeHeight", 1.1),
            ("Density", 8.0),
            ("Clumping", 0.65),
            ("Dryness", 0.7),
            ("DeadBrush", 0.12),
            ("SeedHeads", 0.08),
            ("Weeds", 0.04),
            ("Flowers", 0.01),
        ],
        colors: &[("TipColor", [0.5, 0.5, 0.24])],
    },
    GrassPreset {
        name: "Weedy Field",
        hint: tr_key("Rough ground taken over by docks, clover and wildflowers"),
        numbers: &[
            ("Weeds", 0.35),
            ("Flowers", 0.12),
            ("SeedHeads", 0.12),
            ("DeadBrush", 0.06),
        ],
        colors: &[],
    },
    GrassPreset {
        name: "Wildflowers",
        hint: tr_key("A flowering meadow: drifts of blossom over soft grass"),
        numbers: &[
            ("BladeHeight", 1.0),
            ("Density", 14.0),
            ("Flowers", 0.9),
            ("Weeds", 0.08),
            ("SeedHeads", 0.06),
            ("Dryness", 0.08),
            ("DeadBrush", 0.02),
        ],
        colors: &[("FlowerColor", [0.72, 0.36, 0.62])],
    },
    GrassPreset {
        name: "Reeds",
        hint: tr_key("Tall, stiff, dark stems in dense clumps, for the edges of water"),
        numbers: &[
            ("BladeHeight", 3.2),
            ("BladeWidth", 0.06),
            ("Density", 10.0),
            ("Clumping", 0.75),
            ("ClumpSize", 4.0),
            ("Lean", 0.15),
            ("Curvature", 0.2),
            ("WindResponse", 0.7),
            ("SeedHeads", 0.22),
            ("Weeds", 0.0),
            ("Flowers", 0.0),
            ("Dryness", 0.2),
        ],
        colors: &[
            ("RootColor", [0.14, 0.18, 0.08]),
            ("TipColor", [0.36, 0.42, 0.18]),
        ],
    },
    // Plain field grass about ankle-high (0.6 units, ~21 cm), with no
    // flowers: what the Paint brush grows on a grass layer unless told
    // otherwise (`PaintedBlades::ShortGrass`; a yard shouldn't turn into
    // a wildflower field). Not named "Grass": that's the new terrain's
    // first ground layer. Dryness and ColorVariation keep a short, even
    // grass from reading blotchy (the foliage thread, 2026-12-30).
    GrassPreset {
        name: "Short Grass",
        hint: tr_key("Plain grass about ankle-high, with no flowers"),
        numbers: &[
            ("BladeHeight", 0.6),
            ("Density", 18.0),
            ("Clumping", 0.3),
            ("Lean", 0.35),
            ("Dryness", 0.1),
            ("ColorVariation", 0.4),
            ("Weeds", 0.03),
            ("Flowers", 0.0),
            ("SeedHeads", 0.02),
            ("DeadBrush", 0.01),
        ],
        colors: &[],
    },
];

/// The flowering meadow, for the Meadow biome.
pub const WILDFLOWERS: GrassPreset = GRASS_PRESETS[5];

/// The mown lawn, grown as a lawn (`Lawn` 1).
pub const LAWN: GrassPreset = GRASS_PRESETS[1];

/// The grass blades the Paint brush grows where it paints a grass layer
/// (`app/terrain/grass_blades.rs`), picked by picture beside the brush.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaintedBlades {
    /// Only the ground's colour.
    None,
    Lawn,
    #[default]
    ShortGrass,
    WildMeadow,
}

impl PaintedBlades {
    pub const ALL: [Self; 4] = [Self::None, Self::Lawn, Self::ShortGrass, Self::WildMeadow];

    /// The grass type it paints, `None` for none.
    pub fn preset(self) -> Option<&'static GrassPreset> {
        let named = |name: &str| GRASS_PRESETS.iter().find(|preset| preset.name == name);
        match self {
            Self::None => None,
            Self::Lawn => named("Lawn"),
            Self::ShortGrass => named("Short Grass"),
            Self::WildMeadow => named("Wild Meadow"),
        }
    }

    /// Its name under its picture: the grass type's own (as grass type
    /// names are everywhere, they aren't translated: they name layers).
    pub fn label(self) -> String {
        match self.preset() {
            Some(preset) => preset.name.to_owned(),
            None => tr("None").to_owned(),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::None => tr_key("Paint only the ground's colour, with no grass blades"),
            _ => self.preset().map_or("", |preset| preset.hint),
        }
    }

    /// Where it's kept between uses (egui's memory, saved with the window).
    const MEMORY: &'static str = "terrain paint grass blades";

    /// The kind last used, if one was kept.
    pub fn remembered(ctx: &egui::Context) -> Option<Self> {
        let index =
            ctx.data_mut(|data| data.get_persisted::<usize>(egui::Id::new(Self::MEMORY)))?;
        Self::ALL.get(index).copied()
    }

    pub fn remember(self, ctx: &egui::Context) {
        let index = Self::ALL.iter().position(|&kind| kind == self).unwrap_or(0);
        ctx.data_mut(|data| data.insert_persisted(egui::Id::new(Self::MEMORY), index));
    }
}

/// The row of [`PaintedBlades`] pictures, `picked` marked; true when the
/// pick changed.
pub fn blades_choice(ui: &mut egui::Ui, picked: &mut PaintedBlades) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for kind in PaintedBlades::ALL {
            let response = blades_picture(ui, kind, *picked == kind).on_hover_text(tr(kind.hint()));
            if response.clicked() && *picked != kind {
                *picked = kind;
                changed = true;
            }
        }
    });
    changed
}

/// One kind's button: a little drawing of its blades over the ground (as
/// tall as each other as the grass is, flowers where it has them), its
/// name under it.
fn blades_picture(ui: &mut egui::Ui, kind: PaintedBlades, picked: bool) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let font = egui::TextStyle::Small.resolve(ui.style());
    let name = ui
        .painter()
        .layout_no_wrap(kind.label(), font, palette.text_strong);
    let picture = egui::vec2(44.0, 26.0);
    let width = picture.x.max(name.size().x) + 4.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, picture.y + name.size().y + 7.0),
        egui::Sense::click(),
    );
    let painter = ui.painter_at(rect);
    let back = if picked {
        palette.accent_soft
    } else if response.hovered() {
        palette.control_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 4.0, back);
    if picked {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.5, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    let art = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 3.0 + picture.y / 2.0),
        picture,
    );
    painter.rect_filled(art, 3.0, egui::Color32::from_rgb(150, 182, 205));
    let ground = egui::Rect::from_min_max(egui::pos2(art.left(), art.bottom() - 7.0), art.max);
    painter.rect_filled(
        ground,
        egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: 3,
            se: 3,
        },
        egui::Color32::from_rgb(112, 96, 62),
    );
    if let Some(preset) = kind.preset() {
        let number = |name: &str, or: f64| {
            preset
                .numbers
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(or, |&(_, v)| v) as f32
        };
        // Blade heights to scale: Wild Meadow's 1.4 reaches near the top.
        let tall = (number("BladeHeight", 1.4) / 1.4 * (art.height() - 9.0))
            .clamp(3.0, art.height() - 4.0);
        let count = (number("Density", 12.0) * 1.1).clamp(10.0, 30.0) as usize;
        let tip = preset_color(preset);
        let root = egui::Color32::from_rgb(52, 70, 28);
        let foot = ground.top() + 3.0;
        for i in 0..count {
            // A fixed scatter, so the pictures don't flicker.
            let along = (i as f32 + 0.5) / count as f32;
            let wobble = ((i * 7919) % 13) as f32 / 13.0;
            let x = art.left() + 2.0 + along * (art.width() - 4.0);
            let height = tall * (0.65 + 0.35 * wobble);
            let lean = (wobble - 0.5) * tall * 0.35;
            let top = egui::pos2(x + lean, foot - height);
            painter.line_segment([egui::pos2(x, foot), top], egui::Stroke::new(1.4, root));
            painter.line_segment(
                [egui::pos2(x + lean * 0.5, foot - height * 0.5), top],
                egui::Stroke::new(1.2, tip),
            );
        }
        if number("Flowers", 0.04) > 0.0 {
            let colors = [
                egui::Color32::from_rgb(250, 214, 64),
                egui::Color32::WHITE,
                egui::Color32::from_rgb(190, 120, 220),
            ];
            for (i, color) in colors.into_iter().cycle().take(5).enumerate() {
                let x = art.left() + 7.0 + i as f32 * (art.width() - 14.0) / 4.0;
                let y = foot - tall * (0.75 + 0.2 * ((i * 5) % 3) as f32 / 2.0);
                painter.circle_filled(egui::pos2(x, y), 1.8, color);
            }
        }
    }
    painter.galley(
        egui::pos2(rect.center().x - name.size().x / 2.0, art.bottom() + 3.0),
        name,
        palette.text_strong,
    );
    response
}

/// A swamp's banks (the Swamp biome): low, dense marsh grass between the
/// water's channels, olive with dry, browning tips, the reeds and cattails
/// left to clumps at the water's edge (the engine shots against Paul's
/// target, 2026-12-24: tall reeds over everything hid the banks). It
/// doesn't grow in the water.
pub const MARSH_GRASS: GrassPreset = GrassPreset {
    name: "Marsh Grass",
    hint: tr_key("Low, dense marsh grass for a swamp's banks"),
    numbers: &[
        // Knee high (about 60 cm), thick on the banks, in tussocks with
        // mud between, half of them tan with dead blades (the round 7
        // shots: an even olive lawn beside Paul's tan and olive clumps;
        // round 8: still dark and low).
        ("BladeHeight", 1.7),
        ("BladeWidth", 0.045),
        ("Density", 22.0),
        ("Clumping", 0.72),
        ("ClumpSize", 9.0),
        ("Lean", 0.3),
        ("Curvature", 0.45),
        ("WindResponse", 0.8),
        ("SeedHeads", 0.08),
        ("Weeds", 0.03),
        ("Flowers", 0.0),
        ("Dryness", 0.55),
        ("ColorVariation", 0.6),
        ("Brightness", 1.15),
    ],
    colors: &[
        ("RootColor", [0.15, 0.16, 0.07]),
        ("TipColor", [0.46, 0.45, 0.22]),
        // Wet dead grass, as the reeds': its thatch lies on the mud, so
        // not pale (cream thatch read as blocks under the reeds).
        ("DryColor", [0.38, 0.31, 0.18]),
    ],
};

/// The grass a forest's floor gets with its trees and bushes (the Forest
/// rules and the Lowland Forest biome): thinner, patchier and drier than a
/// meadow, with weeds and dead brush.
pub const FOREST_GRASS: GrassPreset = GrassPreset {
    name: "Forest Grass",
    hint: tr_key(
        "Patchy, half-shaded grass with weeds, ferny docks and dead brush between the trees",
    ),
    numbers: &[
        // Less clumped (2026-12-29: at Clumping 0.65 a third of the floor
        // was bare, so a new project's Lowland Forest was tufts standing
        // on dirt). Finer, greener and with more seed heads over it (later
        // that day: beside photos of a summer meadow it was grey-olive
        // tufts with a fifth of its blades straw). Taller blades (1.4)
        // looked better but cost 0.3 to 0.6 ms on the PC's Ultra bench
        // (2026-12-30), so they stay 1.1.
        ("BladeHeight", 1.1),
        ("BladeWidth", 0.038),
        ("Density", 7.0),
        ("Clumping", 0.35),
        ("ClumpSize", 6.0),
        ("Dryness", 0.15),
        ("Saturation", 1.0),
        ("ColorVariation", 0.6),
        ("Weeds", 0.12),
        ("Flowers", 0.03),
        ("SeedHeads", 0.06),
        ("DeadBrush", 0.06),
    ],
    colors: &[],
};

/// A deciduous wood's floor (the Deciduous Forest biome): under a closed
/// canopy little grass grows, so only scattered tufts and a few weeds
/// stand out of the leaf litter.
pub const WOODLAND_GRASS: GrassPreset = GrassPreset {
    name: "Woodland Grass",
    hint: tr_key("A few shaded tufts and weeds standing out of the leaf litter"),
    numbers: &[
        ("BladeHeight", 0.9),
        ("Density", 2.5),
        ("Clumping", 0.85),
        ("ClumpSize", 4.0),
        ("Dryness", 0.3),
        ("ColorVariation", 0.6),
        ("Weeds", 0.2),
        ("Flowers", 0.0),
        ("SeedHeads", 0.04),
        ("DeadBrush", 0.1),
    ],
    colors: &[],
};

/// Short, wiry turf above the trees (the Alpine biome).
pub const ALPINE_GRASS: GrassPreset = GrassPreset {
    name: "Alpine Grass",
    hint: tr_key("Short, wiry turf with a few mountain flowers"),
    numbers: &[
        ("BladeHeight", 0.6),
        ("Density", 14.0),
        ("Clumping", 0.5),
        ("Dryness", 0.3),
        ("Flowers", 0.05),
        ("SeedHeads", 0.02),
        ("Weeds", 0.04),
        ("DeadBrush", 0.02),
        ("MaxSlope", 45.0),
    ],
    colors: &[("FlowerColor", [0.42, 0.42, 0.78])],
};

/// Low, sparse, frost-browned tussocks (the Tundra world).
pub const TUNDRA_GRASS: GrassPreset = GrassPreset {
    name: "Tundra Grass",
    hint: tr_key("Low, sparse tussocks, browned by frost"),
    numbers: &[
        ("BladeHeight", 0.45),
        ("Density", 6.0),
        ("Clumping", 0.7),
        ("Dryness", 0.55),
        ("DeadBrush", 0.08),
        ("Weeds", 0.02),
        ("Flowers", 0.0),
    ],
    colors: &[("TipColor", [0.5, 0.48, 0.3])],
};

/// The terrain's painted grass types: each GrassLayer with a `PaintSlot`,
/// in order, with its slot (0-based).
pub fn painted_grass(world: &World, terrain: InstanceId) -> Vec<(InstanceId, usize)> {
    grass_layers(world, terrain)
        .into_iter()
        .filter_map(|id| Some((id, axcenity_scene::grass_paint_slot(world.get(id)?)?)))
        .collect()
}

/// A GrassLayer's tip colour, for its swatch (and the brush's ring).
pub fn swatch(world: &World, layer: InstanceId) -> egui::Color32 {
    tip_color(world, layer)
}

fn tip_color(world: &World, layer: InstanceId) -> egui::Color32 {
    let c = world
        .get(layer)
        .and_then(|l| l.property("TipColor"))
        .and_then(Value::as_color3)
        .unwrap_or(Color3::new(0.42, 0.52, 0.2));
    let byte = |c: f32| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    egui::Color32::from_rgb(byte(c.r), byte(c.g), byte(c.b))
}

/// A preset's tip colour, for its swatch before it has a layer.
fn preset_color(preset: &GrassPreset) -> egui::Color32 {
    let [r, g, b] = preset
        .colors
        .iter()
        .find(|(name, _)| *name == "TipColor")
        .map_or([0.42, 0.52, 0.2], |&(_, c)| c);
    let byte = |c: f32| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    egui::Color32::from_rgb(byte(r), byte(g), byte(b))
}

/// A grass type's button: a leaf in its colour, then its name.
fn type_button(
    ui: &mut egui::Ui,
    picked: bool,
    color: egui::Color32,
    name: &str,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        icons::PLANT,
        0.0,
        egui::TextFormat::simple(font.clone(), color),
    );
    job.append(
        name,
        6.0,
        egui::TextFormat::simple(font, palette.text_strong),
    );
    ui.add(egui::Button::selectable(picked, job))
}

/// Whether the terrain layer `name` is a grass layer, which grows grass
/// blades where it's painted (`app/terrain/grass_blades.rs`): named for
/// grass, a meadow or a lawn.
pub fn is_grass_layer(name: &str) -> bool {
    let name = name.to_lowercase();
    ["grass", "meadow", "lawn"]
        .iter()
        .any(|word| name.contains(word))
}

/// The terrain's GrassLayers, in order.
pub fn grass_layers(world: &World, terrain: InstanceId) -> Vec<InstanceId> {
    world
        .get(terrain)
        .map(|t| t.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| world.get(c).map(|i| i.class()) == Some(ClassName::GrassLayer))
        .collect()
}

impl TerrainStudio {
    /// The Grass brush: which grass type it paints, the brush, what Shift
    /// erases, and the wind.
    pub(super) fn grass_brush_settings(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let painted = painted_grass(world, terrain);
        let picked = self
            .grass_type
            .filter(|id| painted.iter().any(|(p, _)| p == id))
            .or(painted.first().map(|&(id, _)| id));
        section(ui, tr("Grass Types"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for &(layer, _) in &painted {
                    let Some(instance) = world.get(layer) else {
                        continue;
                    };
                    let button = type_button(
                        ui,
                        picked == Some(layer),
                        tip_color(world, layer),
                        instance.name(),
                    )
                    .on_hover_text(tr("Paint with this grass. Right-click to change its look."));
                    if button.clicked() {
                        self.grass_type = Some(layer);
                    }
                    button.context_menu(|ui| {
                        if ui.button(tr("Change its look in Properties")).clicked() {
                            actions.push(TerrainAction::Select(layer));
                            ui.close();
                        }
                    });
                }
                // The presets not yet painted: picking one adds it.
                for preset in GRASS_PRESETS {
                    let taken = painted
                        .iter()
                        .any(|&(id, _)| world.get(id).is_some_and(|l| l.name() == preset.name));
                    if taken {
                        continue;
                    }
                    if type_button(ui, false, preset_color(&preset), preset.name)
                        .on_hover_text(tr(preset.hint))
                        .clicked()
                    {
                        actions.push(TerrainAction::PaintGrass(preset));
                    }
                }
            });
            if painted.is_empty() {
                hint(
                    ui,
                    tr("Pick a grass to paint with, or just start painting: Wild Meadow is first."),
                );
            }
        });
        let (mut erase_all, mut mode, mut leave) =
            (self.grass_erase_all, self.grass_mode, self.grass_leave);
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field_reset(ui, tr("Brush"), &mut mode, GrassMode::Paint).on_hover_text(tr(
                    "Paint the picked grass, or thin whatever grass grows there, also the \
                     grass a ground layer grows everywhere. Right-click grass in the Scene \
                     View to remove or thin it there.",
                ));
                widgets::segmented(
                    ui,
                    &mut mode,
                    &[
                        (GrassMode::Paint, None, tr("Paint")),
                        (GrassMode::Thin, None, tr("Thin")),
                    ],
                );
                ui.end_row();
                if mode == GrassMode::Thin {
                    field_number(ui, tr("Leave"), &mut leave, GRASS_THIN_LEAVE).on_hover_text(tr(
                        "How much of the grass a stroke leaves: 0% takes it all away. \
                            Hold Shift to bring grass back.",
                    ));
                    numeric::slider(ui, "grass.leave", &mut leave, 0.0..=90.0, "%");
                    ui.end_row();
                } else {
                    field_reset(
                        ui,
                        tr("Shift erases"),
                        &mut erase_all,
                        TerrainStudio::default().grass_erase_all,
                    )
                    .on_hover_text(tr(
                        "What holding Shift takes away: every grass, or only the picked type.",
                    ));
                    widgets::segmented(
                        ui,
                        &mut erase_all,
                        &[
                            (true, None, tr("All grass")),
                            (false, None, tr("This type")),
                        ],
                    );
                    ui.end_row();
                }
            }),
        );
        (self.grass_erase_all, self.grass_mode, self.grass_leave) = (erase_all, mode, leave);
        self.grass_wind(ui, world, actions);
    }

    /// The wind the grass sways in: how hard it blows, or a breeze to add
    /// when there's none.
    fn grass_wind(&mut self, ui: &mut egui::Ui, world: &World, actions: &mut Vec<TerrainAction>) {
        let wind = world
            .get(world.workspace())
            .and_then(|w| w.property("GlobalWind"))
            .and_then(Value::as_vector3)
            .map_or(0.0, |w| w.x.hypot(w.z));
        if wind < 0.01 {
            hint(
                ui,
                tr(
                    "There's no wind, so the grass stands still. Its sway comes from the \
                 Workspace's GlobalWind.",
                ),
            );
            let palette = theme::palette(ui.ctx());
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::WIND),
                    tr("Add a breeze"),
                    &palette,
                ))
                .on_hover_text(tr("Set a light breeze blowing, as an undo step."))
                .clicked()
            {
                actions.push(TerrainAction::Breeze);
            }
        } else {
            hint(
                ui,
                &tr_args(
                    "Swaying in a {wind} units a second wind (the Workspace's GlobalWind).",
                    &[("wind", &format!("{:.0}", wind))],
                ),
            );
        }
    }

    /// The terrain's grass layers: each switched on or off, picked to edit
    /// in Properties, or deleted; and Add grass.
    pub(super) fn grass_section(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let layers = grass_layers(world, terrain);
        section(ui, tr("Grass"), |ui| {
            if layers.is_empty() {
                hint(
                    ui,
                    tr(
                        "Wild grass over the ground, with weeds, flowers and dead brush, \
                     drawn on the graphics card. It sways in the wind and takes snow and \
                     rain. Add it here to cover the whole terrain, or pick the Grass tool \
                     to paint it where you want it.",
                    ),
                );
            }
            for &layer in &layers {
                let Some(instance) = world.get(layer) else {
                    continue;
                };
                ui.horizontal(|ui| {
                    let mut on =
                        instance.property("Enabled").and_then(Value::as_bool) != Some(false);
                    if crate::widgets::toggle(ui, &mut on)
                        .on_hover_text(tr("Show or hide this grass"))
                        .changed()
                    {
                        actions.push(TerrainAction::SetLayer(layer, "Enabled", Value::Bool(on)));
                    }
                    let painted = axcenity_scene::grass_paint_slot(instance).is_some();
                    let name = if painted {
                        tr_args("{name} (painted)", &[("name", &instance.name())])
                    } else {
                        instance.name().to_owned()
                    };
                    let row = ui
                        .selectable_label(cx.selected == Some(layer), name)
                        .on_hover_text(if painted {
                            tr("Grows where the Grass brush painted it. Select it to change its look in Properties")
                        } else {
                            tr("Grows over the whole terrain. Select it to change its look in Properties")
                        });
                    if row.clicked() {
                        actions.push(TerrainAction::Select(layer));
                    }
                    row.context_menu(|ui| {
                        if ui.button(tr("Delete")).clicked() {
                            actions.push(TerrainAction::RemoveLayer(layer));
                            ui.close();
                        }
                    });
                });
            }
            if let Some(layer) = cx.selected.filter(|selected| layers.contains(selected)) {
                grass_look(ui, world, layer, actions);
            }
            if self.tool != Some(TerrainTool::Grass)
                && ui
                    .button(theme::with_icon(icons::PAINT_BRUSH, tr("Paint grass")))
                    .on_hover_text(tr(
                        "Pick the Grass brush to paint any grass type where you want it",
                    ))
                    .clicked()
            {
                self.pick(Some(TerrainTool::Grass));
            }
            crate::widgets::menu_button(ui, Some(icons::PLANT), tr("Add grass everywhere"), |ui| {
                for preset in GRASS_PRESETS {
                    if ui
                        .button(preset.name)
                        .on_hover_text(tr(preset.hint))
                        .clicked()
                    {
                        actions.push(TerrainAction::AddGrass(preset));
                        ui.close();
                    }
                }
            });
        });
    }
}

/// The picked grass layer's colours and reach, under the list: its
/// colours, how strong and bright they are (2026-12-04: grass stood out
/// brighter and greener than the rest of a scene, and its colours were
/// only in Properties), and how far it's drawn. Its other settings are in
/// Properties.
fn grass_look(
    ui: &mut egui::Ui,
    world: &World,
    layer: InstanceId,
    actions: &mut Vec<TerrainAction>,
) {
    let Some(instance) = world.get(layer) else {
        return;
    };
    let defaults = axcenity_render::GrassLook::default();
    let number = |name: &str, otherwise: f32| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .map_or(otherwise, |value| value as f32)
    };
    hint(ui, &tr_args("{name}'s look", &[("name", &instance.name())]));
    egui::Grid::new(("grass look", layer))
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            for (name, label, otherwise, tip) in [
                ("RootColor", tr("Root color"), defaults.root_color, tr("The color of blades at their foot.")),
                ("TipColor", tr("Tip color"), defaults.tip_color, tr("The color of blades at their tips.")),
                ("DryColor", tr("Dry color"), defaults.dry_color, tr("The color of dry and dead blades, and of dead brush.")),
            ] {
                field(ui, label);
                let color = instance
                    .property(name)
                    .and_then(Value::as_color3)
                    .map_or(otherwise, |c| [c.r, c.g, c.b]);
                let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                let mut rgb = color.map(byte);
                if crate::color_palette::edit_srgb(ui, &mut rgb)
                    .on_hover_text(tip)
                    .changed()
                {
                    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
                    actions.push(TerrainAction::SetLayer(
                        layer,
                        name,
                        Value::Color3(Color3::new(r, g, b)),
                    ));
                }
                ui.end_row();
            }
            for (name, label, otherwise, range, suffix, tip) in [
                ("Saturation", tr("Saturation"), defaults.saturation, 0.0..=2.0, "", tr("How strong its colors are: 1 as picked, 0 gray. A little under 1 sits grass with the rest of a scene.")),
                ("Brightness", tr("Brightness"), defaults.brightness, 0.0..=2.0, "", tr("How bright its colors are: 1 as picked.")),
                ("ColorVariation", tr("Variation"), defaults.color_variation, 0.0..=1.0, "", tr("How much tufts' color drifts from patch to patch.")),
                ("Dryness", tr("Dryness"), defaults.dryness, 0.0..=1.0, "", tr("How much of it has dried out, in patches: 0 green all over, 1 straw.")),
                ("MaxDistance", tr("Drawn to"), defaults.max_distance, 20.0..=600.0, " units", tr("How far from the camera it's drawn. It thins out gradually toward there, so farther costs more.")),
            ] {
                field(ui, label);
                let mut value = number(name, otherwise);
                if numeric::slider(ui, name, &mut value, range, suffix)
                    .on_hover_text(tip)
                    .changed()
                {
                    actions.push(TerrainAction::SetLayer(layer, name, Value::Number(f64::from(value))));
                }
                ui.end_row();
            }
        });
}
