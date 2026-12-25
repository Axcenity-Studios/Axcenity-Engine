//! The Water section (LE4): floods the terrain's hollows up to a level, and
//! sets the look of that and the Water brush's painted water: the
//! renderer's waves, foam and reflections (`docs/terrain.md`); and how it
//! acts on what's in it, its density, drag, buoyancy, swimming and wave
//! physics (advanced physics AP1e, `docs/architecture/water.md`).

use super::*;
use axcenity_locale::tr;

impl TerrainStudio {
    /// The terrain's water: flooding on or off and its level, and the color
    /// and waves of all its water (flooded or painted).
    pub(super) fn water_section(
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
        let vector = |name: &str| match instance.property(name) {
            Some(Value::Vector3(v)) => Some(*v),
            _ => None,
        };
        let mut set = |name: &'static str, value: Value| {
            actions.push(TerrainAction::SetTerrain(terrain, name, value));
        };
        section(ui, tr("Water"), |ui| {
            let mut on = instance.property("Water").and_then(Value::as_bool) == Some(true);
            if ui
                .checkbox(&mut on, tr("Fill the hollows with water"))
                .on_hover_text(tr("Seas, lakes and rivers: ground below the water level is under water, with waves, foam and reflections."))
                .changed()
            {
                set("Water", Value::Bool(on));
            }
            let painted = world.terrain(terrain).is_some_and(|data| data.has_water());
            if !on && !painted && self.tool != Some(TerrainTool::Water) {
                return;
            }
            if !on {
                hint(ui, tr("Its look is the painted water's too."));
            }
            // The level slides over the terrain's height range.
            let (bottom, top) = match (vector("Position"), vector("Size")) {
                (Some(position), Some(size)) => {
                    (position.y as f64, position.y as f64 + size.y as f64)
                }
                _ => (-64.0, 64.0),
            };
            egui::Grid::new(("terrain water", terrain))
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    if on {
                        if let Some(start) = field_property(ui, tr("Level"), instance, "WaterLevel") { set("WaterLevel", start); }
                        let mut level = number("WaterLevel", 0.0);
                        if numeric::slider(ui, "level", &mut level, bottom..=top, "Y")
                            .on_hover_text(tr("The world height of the flood's surface at rest."))
                            .changed()
                        {
                            set("WaterLevel", Value::Number(level));
                        }
                        ui.end_row();
                    }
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
        });
    }
}
