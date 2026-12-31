//! The Water step (LE4, and the 2026-12-29 review: rivers, lakes and the
//! coast in one place): an **Add water** card with the four ways to add it
//! (fill the low ground to a level, paint a pond or lake, draw a river,
//! shape a coast), a **Water already there** card saying what the terrain
//! holds with its level and how to take it away, then the look of all its
//! water (the renderer's waves, foam and reflections, `docs/terrain.md`)
//! and how it acts on what's in it (density, drag, buoyancy, swimming and
//! wave physics, advanced physics AP1e, `docs/architecture/water.md`),
//! each folded under a plain title.

use super::*;
use axcenity_core::water::presets::water_preset;
use axcenity_locale::{tr, tr_args};

/// What a terrain's water covers, looked at again every half second (a big
/// terrain has millions of samples).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WaterCover {
    /// The share of the ground under the flood's level, 0 to 1 (0 with the
    /// flood off).
    pub flooded: f32,
    /// The share of the samples with painted water (ponds, lakes, rivers).
    pub painted: f32,
}

/// What `terrain` holds: the share of its ground under `level` (the flood,
/// if on) and the share with painted water.
pub(crate) fn water_cover(world: &World, terrain: InstanceId, level: Option<f32>) -> WaterCover {
    let (Some(placement), Some(data)) = (
        world.get(terrain).and_then(axcenity_terrain::Placement::of),
        world.terrain(terrain),
    ) else {
        return WaterCover::default();
    };
    let heights = data.heights();
    let count = heights.len().max(1) as f32;
    let flooded = level.map_or(0.0, |level| {
        heights
            .iter()
            .filter(|&&height| placement.world_y(height) < level)
            .count() as f32
            / count
    });
    let painted = data
        .water()
        .iter()
        .filter(|&&level| level != axcenity_core::NO_WATER)
        .count() as f32
        / count;
    WaterCover { flooded, painted }
}

/// A share as a percentage for the panel: "under 1%" for a little, never
/// "0%" for some.
/// Fill the low ground's preview: how much goes under water and what
/// that was made goes with it, with Fill it and Cancel. When it's most of
/// the terrain (a flat one goes under whole), making a sea along one side
/// with the Coast tool comes first, and Fill it is "Fill it anyway": true
/// when that was clicked.
fn fill_preview_card(
    ui: &mut egui::Ui,
    preview: FillPreview,
    actions: &mut Vec<TerrainAction>,
) -> bool {
    let palette = theme::palette(ui.ctx());
    let most = preview.share > MOST_GROUND_SHOWN;
    let mut coast = false;
    card(ui, |ui| {
        ui.label(
            egui::RichText::new(tr("Fill the low ground"))
                .family(theme::medium_family())
                .color(palette.text_strong),
        );
        ui.label(tr_args(
            "This puts {share} of the terrain under water, up to Y {level}. The Scene View shows it now.",
            &[
                ("share", &share_label(preview.share)),
                ("level", &format!("{:.1}", preview.level)),
            ],
        ));
        let drowns = preview.drowns;
        let made = match (drowns.water > 0, drowns.pieces) {
            (false, 0) => None,
            (true, 0) => Some(tr("It covers the ponds and rivers you painted too.").to_owned()),
            (false, n) => Some(tr_args(
                "It covers {count} trees, rocks or other pieces standing there too.",
                &[("count", &n.to_string())],
            )),
            (true, n) => Some(tr_args(
                "It covers the ponds and rivers you painted, and {count} trees, rocks or other pieces, too.",
                &[("count", &n.to_string())],
            )),
        };
        if let Some(made) = made {
            ui.label(egui::RichText::new(made).color(palette.warning));
        }
        if most {
            hint(
                ui,
                tr(
                    "That's most of the land. For a sea along one side, draw its coast: that side is lowered and filled. For a lake in one place, use Paint a pond or lake.",
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if most
                && ui
                    .add(widgets::button(
                        Role::Primary,
                        Some(TerrainTool::Coast.icon()),
                        tr("Make a sea along one side"),
                        &palette,
                    ))
                    .clicked()
            {
                coast = true;
            }
            let (role, icon, keep) = if most {
                (Role::Secondary, None, tr("Fill it anyway"))
            } else {
                (Role::Primary, Some(icons::CHECK), tr("Fill it"))
            };
            if ui
                .add(widgets::button(role, icon, keep, &palette))
                .clicked()
            {
                actions.push(TerrainAction::KeepFill);
            }
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    None,
                    tr("Cancel"),
                    &palette,
                ))
                .clicked()
            {
                actions.push(TerrainAction::CancelFill);
            }
        });
    });
    coast
}

/// Past this share of the terrain under water, Fill the low ground's preview
/// suggests painting a lake instead (`app/terrain/rivers.rs` `MOST_GROUND`).
const MOST_GROUND_SHOWN: f32 = 0.35;

fn share_label(share: f32) -> String {
    if share > 0.0 && share < 0.01 {
        tr("under 1%").to_owned()
    } else {
        format!("{:.0}%", share * 100.0)
    }
}

impl TerrainStudio {
    /// The Water step's panel below the held tool's settings.
    pub(super) fn water_step(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let Some(instance) = world.get(terrain) else {
            return;
        };
        let flood =
            (instance.property("Water").and_then(Value::as_bool) == Some(true)).then(|| {
                instance
                    .property("WaterLevel")
                    .and_then(Value::as_number)
                    .unwrap_or(0.0) as f32
            });
        let cover = self.cover(cx, terrain, flood);
        // A new terrain has its flood on at a level under all of its ground:
        // that's no water yet, so Fill the low ground isn't greyed and the
        // card doesn't say 0% is under water (2026-12-29 beginner's pass).
        let flood = flood.filter(|_| cover.flooded > 0.0);
        // While a water tool is held its options are the panel, as in the
        // other steps: the ways to add water come back when it's put down
        // (coordinator 17:10Z).
        let previewed = self
            .fill_preview
            .filter(|preview| preview.terrain == terrain);
        if let Some(preview) = previewed {
            // Fill the low ground waits to be kept: the flood shows, but
            // isn't the terrain's yet.
            if fill_preview_card(ui, preview, actions) {
                actions.push(TerrainAction::CancelFill);
                self.pick(Some(TerrainTool::Coast));
            }
        } else {
            if self.tool.is_none() {
                self.add_water_card(ui, flood.is_some(), terrain, actions);
            }
            self.water_there_card(ui, world, terrain, flood, cover, actions);
        }
        let used = flood.is_some() || cover.painted > 0.0;
        section_open(ui, tr("How the water looks"), false, |ui| {
            if !used {
                hint(
                    ui,
                    tr("For the water you add: its color, how clear it is and its waves."),
                );
            }
            self.water_look(ui, world, terrain, actions);
        });
        section_open(ui, tr("How the water acts"), false, |ui| {
            self.water_physics(ui, world, terrain, actions);
        });
    }

    /// `terrain`'s [`WaterCover`], kept for half a second.
    fn cover(&mut self, cx: &StudioContext, terrain: InstanceId, flood: Option<f32>) -> WaterCover {
        if let Some((id, at, level, cover)) = self.water_cover
            && id == terrain
            && level == flood
            && (cx.time - at).abs() < 0.5
        {
            return cover;
        }
        let cover = water_cover(cx.world, terrain, flood);
        self.water_cover = Some((terrain, cx.time, flood, cover));
        cover
    }

    /// The four ways to add water, each a button with one line under it (in
    /// a short panel, a row of buttons with the line on hover).
    fn add_water_card(
        &mut self,
        ui: &mut egui::Ui,
        flooded: bool,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        let held = self.tool;
        let mut picked = None;
        let roomy = roomy(ui);
        card(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("Add water"))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            );
            let mut rows = |ui: &mut egui::Ui| {
                let row = |ui: &mut egui::Ui,
                           on: bool,
                           enabled: bool,
                           icon: &str,
                           label: &str,
                           about: &str| {
                    let role = if on { Role::Primary } else { Role::Secondary };
                    let response =
                        ui.add_enabled(enabled, widgets::button(role, Some(icon), label, &palette));
                    if roomy {
                        hint(ui, about);
                        response
                    } else {
                        response.on_hover_text(about)
                    }
                };
                // The bright button only while it's the thing to do
                // first: once the low ground is under water it's plain
                // (and greyed), so it doesn't look like the next step.
                if row(
                ui,
                !flooded && held.is_none(),
                !flooded,
                icons::WAVES,
                tr("Fill the low ground"),
                tr("A sea or a lake: all the ground below a level goes under water. Set the level below."),
            )
            .on_disabled_hover_text(tr("The low ground is filled: change its level under Water already there."))
            .clicked()
            {
                actions.push(TerrainAction::FillLowGround(terrain));
            }
                if row(
                ui,
                held == Some(TerrainTool::Water),
                true,
                TerrainTool::Water.icon(),
                tr("Paint a pond or lake"),
                tr("Water at a level of its own, where you paint it: above the sea, or with none."),
            )
            .clicked()
            {
                picked = Some(TerrainTool::Water);
            }
                if row(
                    ui,
                    held == Some(TerrainTool::River),
                    true,
                    TerrainTool::River.icon(),
                    tr("Draw a river"),
                    tr("Click along its course: it's dug in, with water running downhill."),
                )
                .clicked()
                {
                    picked = Some(TerrainTool::River);
                }
                if row(
                ui,
                held == Some(TerrainTool::Coast),
                true,
                TerrainTool::Coast.icon(),
                tr("Shape a coast"),
                if flooded {
                    tr("Make the sea's or lake's edge a beach, a cliff or a quay.")
                } else {
                    tr("Make a sea along one side: click where it meets the land, and that side is lowered and filled, with a beach, a cliff or a quay along it.")
                },
            )
            .clicked()
            {
                picked = Some(TerrainTool::Coast);
            }
            };
            if roomy {
                rows(ui);
            } else {
                ui.horizontal_wrapped(rows);
            }
        });
        if let Some(tool) = picked {
            // A second click puts the tool down.
            self.pick((held != Some(tool)).then_some(tool));
        }
    }

    /// What water the terrain holds, with the flood's level and a way to
    /// take each kind away.
    fn water_there_card(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        flood: Option<f32>,
        cover: WaterCover,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        let Some(instance) = world.get(terrain) else {
            return;
        };
        card(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("Water already there"))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            );
            if flood.is_none() && cover.painted == 0.0 {
                hint(ui, tr("None yet."));
                return;
            }
            if let Some(level) = flood {
                ui.label(tr_args(
                    "The low ground is under water up to Y {level}: {share} of the terrain.",
                    &[
                        ("level", &format!("{level:.1}")),
                        ("share", &share_label(cover.flooded)),
                    ],
                ));
                // The level slides over the terrain's height range.
                let (bottom, top) = match (instance.property("Position"), instance.property("Size"))
                {
                    (Some(Value::Vector3(position)), Some(Value::Vector3(size))) => {
                        (position.y as f64, position.y as f64 + size.y as f64)
                    }
                    _ => (-64.0, 64.0),
                };
                egui::Grid::new(("terrain water level", terrain))
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        if let Some(start) = field_property(ui, tr("Level"), instance, "WaterLevel") {
                            actions.push(TerrainAction::SetTerrain(terrain, "WaterLevel", start));
                        }
                        let mut level = f64::from(level);
                        if numeric::slider(ui, "level", &mut level, bottom..=top, "Y")
                            .on_hover_text(tr("The world height of the water's surface at rest. Higher floods more of the land."))
                            .changed()
                        {
                            actions.push(TerrainAction::SetTerrain(terrain, "WaterLevel", Value::Number(level)));
                        }
                        ui.end_row();
                    });
                if ui
                    .add(widgets::button(Role::Secondary, Some(icons::TRASH), tr("Drain it"), &palette))
                    .on_hover_text(tr("Take the sea or lake away; the ground stays as it is. Undo fills it again."))
                    .clicked()
                {
                    actions.push(TerrainAction::SetTerrain(terrain, "Water", Value::Bool(false)));
                }
            }
            if cover.painted > 0.0 {
                ui.add_space(4.0);
                ui.label(tr_args(
                    "Ponds, lakes and rivers painted on: {share} of the terrain.",
                    &[("share", &share_label(cover.painted))],
                ));
                hint(
                    ui,
                    tr("Hold Shift with Paint a pond or lake to take some away."),
                );
                if ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::TRASH),
                        tr("Remove all painted water"),
                        &palette,
                    ))
                    .on_hover_text(tr("Rivers' beds stay dug. Undo puts the water back."))
                    .clicked()
                {
                    actions.push(TerrainAction::ClearPaintedWater(terrain));
                }
            }
        });
    }
    /// The look of all the terrain's water, flooded or painted: its color,
    /// silt, clarity and waves.
    fn water_look(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let Some(instance) = world.get(terrain) else {
            return;
        };
        let number = |name: &str, otherwise: f64| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .unwrap_or(otherwise)
        };
        let mut set = |name: &'static str, value: Value| {
            actions.push(TerrainAction::SetTerrain(terrain, name, value));
        };
        egui::Grid::new(("terrain water look", terrain))
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                if let Some(start) = field_property(ui, tr("Color"), instance, "WaterColor") { set("WaterColor", start); }
                let color = instance
                    .property("WaterColor")
                    .and_then(Value::as_color3)
                    .unwrap_or(Color3::new(0.02, 0.16, 0.22));
                let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                let mut rgb = [byte(color.r), byte(color.g), byte(color.b)];
                if crate::color_palette::edit_srgb(ui, &mut rgb)
                    .on_hover_text(tr("The color deep water shows."))
                    .changed()
                {
                    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
                    set("WaterColor", Value::Color3(Color3::new(r, g, b)));
                }
                ui.end_row();
                if let Some(start) = field_property(ui, tr("Silt color"), instance, "TurbidityColor") { set("TurbidityColor", start); }
                let held = instance
                    .property("TurbidityColor")
                    .and_then(Value::as_color3)
                    .unwrap_or(Color3::new(0.42, 0.36, 0.26));
                let mut rgb = [byte(held.r), byte(held.g), byte(held.b)];
                if crate::color_palette::edit_srgb(ui, &mut rgb)
                    .on_hover_text(tr("The color of what the water holds (silt, clay or algae), which Turbidity shows."))
                    .changed()
                {
                    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
                    set("TurbidityColor", Value::Color3(Color3::new(r, g, b)));
                }
                ui.end_row();
                for (name, label, otherwise, range, suffix, tip) in [
                    ("WaterClarity", "Clarity", 4.0, 0.1..=64.0, " units", tr("How far light crosses the water before what's under it fades. Bigger is clearer.")),
                    ("WaterTurbidity", "Turbidity", 0.0, 0.0..=1.0, "", tr("How much silt, clay or algae the water holds: it clouds sooner and takes the silt color. 0 is clear; 0.2 a muddy river; 1 thick mud.")),
                    ("DepthTint", "Depth tint", 0.0, 0.0..=1.0, "", tr("How much what's under the water takes on the water's color as it gets deeper: amber in peat water, cyan in the sea. 0 only darkens it.")),
                    ("Disturbance", "Disturbance", 0.0, 0.0..=1.0, "", tr("Small rings now and then on calm water: insects landing, bubbles rising, drips from plants. 0 for none.")),
                    ("WaveHeight", "Wave height", 0.25, 0.0..=4.0, " units", tr("How high the biggest wave rises above the surface at rest. With more variety the waves share it more evenly, and they calm where the water is shallow.")),
                    ("WaveLength", "Wave length", 12.0, 1.0..=128.0, " units", tr("From one crest of the biggest wave to the next.")),
                    ("WaveSpeed", "Wave speed", 1.0, 0.0..=3.0, "×", tr("1 rolls like real waves of that length; 0 stills them.")),
                    ("WaveDirection", "Wave direction", 0.0, -180.0..=180.0, "°", tr("0 rolls toward +X, 90 toward +Z.")),
                    ("WaveVariation", "Wave variety", 0.6, 0.0..=1.0, "", tr("How much the waves differ from place to place. 0 makes every crest alike; more gathers them into drifting patches of rougher and calmer water, with bent crests.")),
                    ("SwellHeight", "Swell height", 0.0, 0.0..=4.0, " units", tr("A long, low swell under the waves, sent by a storm far off: it comes in sets. 0 for none (a pond, a lake, a river); 0.5 to 2 for a sea.")),
                    ("SwellLength", "Swell length", 160.0, 20.0..=600.0, " units", tr("From one crest of the swell to the next: far longer than the waves.")),
                    ("SwellDirection", "Swell direction", 0.0, -180.0..=180.0, "°", tr("Which way the swell rolls; it needn't be the wind's way.")),
                ] {
                    if let Some(start) = field_property(ui, label, instance, name) { set(name, start); }
                    let mut value = number(name, otherwise);
                    if numeric::slider(ui, name, &mut value, range, suffix)
                        .on_hover_text(tip)
                        .changed()
                    {
                        set(name, Value::Number(value));
                    }
                    ui.end_row();
                }
            });
    }

    /// How the terrain's water acts on what's in it: density, drag,
    /// buoyancy, swimming and wave physics.
    fn water_physics(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let Some(instance) = world.get(terrain) else {
            return;
        };
        let number = |name: &str, otherwise: f64| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .unwrap_or(otherwise)
        };
        let mut set = |name: &'static str, value: Value| {
            actions.push(TerrainAction::SetTerrain(terrain, name, value));
        };
        egui::Grid::new(("terrain water physics", terrain))
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                // How it acts on what's in it (advanced physics AP1).
                for (name, label, otherwise, range, tip) in [
                    ("FluidDensity", "Density", 1.0, 0.1..=10.0, tr("How heavy the water is, in parts' Density units: 1 is fresh water, where Wood floats, Plastic hovers and Metal sinks.")),
                    ("FluidDrag", "Drag", 1.0, 0.0..=5.0, tr("How hard the water slows what moves in it. 1 is water's own; more is like mud.")),
                ] {
                    if let Some(start) = field_property(ui, label, instance, name) { set(name, start); }
                    let mut value = number(name, otherwise);
                    if numeric::slider(ui, name, &mut value, range, "")
                        .on_hover_text(tip)
                        .changed()
                    {
                        set(name, Value::Number(value));
                    }
                    ui.end_row();
                }
            });
        let flag = |name: &str, otherwise: bool| {
            instance
                .property(name)
                .and_then(Value::as_bool)
                .unwrap_or(otherwise)
        };
        for (name, label, otherwise, tip) in [
            (
                "Buoyancy",
                tr("Holds things up"),
                true,
                tr(
                    "Parts float, sink or drift in it by their density. Off, it's water to look at and swim in.",
                ),
            ),
            (
                "Swimmable",
                tr("Characters swim in it"),
                true,
                tr(
                    "Characters swim where it's over their chest. Off, they wade through it however deep.",
                ),
            ),
            (
                "WavePhysics",
                tr("Waves move what floats"),
                false,
                tr(
                    "What floats rides the waves that are drawn, and swimmers bob with them. Off, everything floats on the surface at rest.",
                ),
            ),
        ] {
            let mut on = flag(name, otherwise);
            if ui.checkbox(&mut on, label).on_hover_text(tip).changed() {
                set(name, Value::Bool(on));
            }
        }
    }
}

impl TerrainStudio {
    /// Under the Coast tool's options, when the terrain's water has the
    /// Pond look its lakes or rivers gave it, a line saying so and a
    /// button for the sea's look; under the Lake brush's and the River
    /// tool's, the same the other way round. A terrain's flood, lakes and
    /// rivers share one look, set by whichever came first, so a coast
    /// after a lake was a green-brown sea with no word why (2026-12-30
    /// review).
    pub(super) fn water_look_hint(
        &self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        tool: TerrainTool,
        actions: &mut Vec<TerrainAction>,
    ) {
        let (has, offer, text, button) = match tool {
            TerrainTool::Coast => (
                "Pond",
                "Coastal Sea",
                tr(
                    "The sea has the Pond look your lake or river gave the water: a terrain's lakes and sea share one look.",
                ),
                tr("Use the sea look"),
            ),
            TerrainTool::Water | TerrainTool::River => (
                "Coastal Sea",
                "Pond",
                tr(
                    "This water has the Coastal Sea look your coast gave it: a terrain's lakes and sea share one look.",
                ),
                tr("Use the pond look"),
            ),
            _ => return,
        };
        let Some(instance) = world.get(terrain) else {
            return;
        };
        let matches = water_preset(has).is_some_and(|preset| preset.look_matches(instance));
        if !matches {
            return;
        }
        ui.add_space(theme::space::S);
        ui.horizontal_wrapped(|ui| {
            ui.label(text);
            if ui.button(button).clicked() {
                actions.push(TerrainAction::WaterLook(terrain, offer));
            }
        });
    }

    /// The Lake brush's and River tool's "Bank plants" row: whether
    /// the next water planted on `terrain` adds `BANK_SET`'s rules, and if
    /// it can't, why.
    pub(super) fn plant_banks_row(
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        plant: &mut bool,
    ) {
        let start = TerrainStudio::default();
        let planting = bank_planting(world, terrain);
        field_reset(ui, tr("Bank plants"), plant, start.plant_banks).on_hover_text(tr(
            "Reeds, sedge tufts and stones along the water's edge, in clumps with open stretches between, so it isn't one clean line. They're scatter rules on the terrain: they follow all its water, and you can change or delete them like any other.",
        ));
        let text = match &planting {
            BankPlanting::Adds => {
                tr("Plant reeds, tufts and stones (adds 3 scatter rules)").to_owned()
            }
            BankPlanting::Planted(rule) => tr_args("Planted by {rule}", &[("rule", rule)]),
            BankPlanting::Sea => tr("Not by a sea: its plants would line the beach too").to_owned(),
        };
        let open = planting == BankPlanting::Adds;
        to_edge(ui, |ui| {
            ui.add_enabled(open, egui::Checkbox::new(plant, text))
        });
        ui.end_row();
    }
}

/// Whether water painted or dug on a terrain plants its banks.
#[derive(Clone, Debug, PartialEq)]
pub enum BankPlanting {
    /// It adds `BANK_SET`'s rules (with "Bank plants" on).
    Adds,
    /// One of its scatter rules, named, already keeps to the water's edge.
    Planted(String),
    /// Its water has the Coastal Sea look: the rules line all its water,
    /// and reeds don't grow on a beach.
    Sea,
}

/// Whether the next water painted or dug on `terrain` would plant its
/// banks (`app/terrain/water_edge.rs`).
pub fn bank_planting(world: &World, terrain: InstanceId) -> BankPlanting {
    let by_water = world.descendants_iter(terrain).find_map(|id| {
        let rule = world.get(id)?;
        let shore = rule.property("ShoreWidth").and_then(Value::as_number)?;
        (rule.class() == ClassName::ScatterRule && shore > 0.0).then(|| rule.name().to_owned())
    });
    if let Some(name) = by_water {
        return BankPlanting::Planted(name);
    }
    let sea = world.get(terrain).is_some_and(|instance| {
        water_preset("Coastal Sea").is_some_and(|preset| preset.look_matches(instance))
    });
    if sea {
        BankPlanting::Sea
    } else {
        BankPlanting::Adds
    }
}
