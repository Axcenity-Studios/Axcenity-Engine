//! The Paint Surfaces brush (scene paint stage 2): with it on, dragging in
//! the Scene view paints the chosen layer onto the selected parts, Shift
//! paints their own look back, and `[` / `]` change its size. The section
//! in Properties holds its settings, the layer row and Fill / Clear.
//!
//! A layer is chosen by its look (a PaintLayer's Material, MaterialVariant,
//! ColorMap and Color), not by a particular PaintLayer, so one brush paints
//! moss over several walls at once: a part that has no layer of that look
//! gets one (and a SurfacePaint) at its first dab. The paint itself is
//! `core::surface_paint` (`docs/rendering/surface-paint.md`).
//!
//! Where a stroke's dabs go is `editor-tools`' `BrushStroke`, which Model
//! Studio's brushes share: Freehand, Spray (scattered dabs) and Line, with
//! Steady trailing the brush on a string. Each dab is a point on the view,
//! found on the selected parts under it.

use axcenity_core::spline;
use axcenity_core::surface_paint::{Dab, MAX_PAINT_LAYERS, PaintMask};
use axcenity_core::{ClassName, InstanceId, Material, Value, World};
use axcenity_editor_kit::numeric;
use axcenity_editor_tools::brush_stroke::{
    BrushStroke, StrokeDab, StrokeGuide, StrokeKind, StrokeStyle,
};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::paint_frame;
use axcenity_render::glam::Vec3;
use axcenity_scene::{Ray, pick_surface};
use eframe::egui;

use crate::theme::{self, icons};

/// The brush's size range, in units from its middle to its edge.
pub const RADIUS_RANGE: (f32, f32) = (0.1, 32.0);
/// How much `[` and `]` change the size.
pub const RADIUS_STEP: f32 = 1.25;
/// The distance between dabs along a stroke, as a share of the radius.
pub const SPACING: f32 = 0.25;
/// The stroke kinds the brush offers (a dragged stamp has nothing to
/// stamp here: the brush is round).
pub const STROKE_KINDS: [StrokeKind; 3] =
    [StrokeKind::Freehand, StrokeKind::Spray, StrokeKind::Line];
/// Each dab moves the paint this share of the Strength toward full, so a
/// stroke over the same place builds up rather than covering at once.
const DAB_SHARE: f32 = 0.35;
/// While the mouse is held still, a dab this often (seconds).
pub const HOLD_EVERY: f32 = 0.08;
/// The properties that tell one layer's look from another's.
const LOOK_KEYS: [&str; 4] = ["Material", "MaterialVariant", "ColorMap", "Color"];

/// A paint layer's look: a PaintLayer's properties, so one like it can be
/// found or made in any part.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// What the layer row calls it (the PaintLayer's name).
    pub name: String,
    pub properties: Vec<(&'static str, Value)>,
}

impl Look {
    /// The look of the PaintLayer `instance`.
    pub fn of(instance: &axcenity_core::Instance) -> Look {
        let properties = ClassName::PaintLayer
            .default_properties()
            .into_iter()
            .filter_map(|(name, _)| Some((name, instance.property(name)?.clone())))
            .collect();
        Look {
            name: instance.name().to_owned(),
            properties,
        }
    }

    /// A built-in material's look, as a new PaintLayer has it.
    pub fn built_in(material: Material) -> Look {
        let mut properties = ClassName::PaintLayer.default_properties();
        for (name, value) in &mut properties {
            if *name == "Material" {
                *value = Value::Material(material);
            }
        }
        Look {
            name: material.as_str().to_owned(),
            properties,
        }
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.properties
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    /// Whether the PaintLayer `instance` looks like this.
    pub fn matches(&self, instance: &axcenity_core::Instance) -> bool {
        LOOK_KEYS
            .iter()
            .all(|key| instance.property(key) == self.get(key))
    }
}

/// What the brush paints.
#[derive(Clone, Debug, PartialEq)]
pub enum BrushLayer {
    /// The part's own look, which takes the paint off.
    OwnLook,
    Look(Look),
}

/// A stroke under way: the world before it (one undo step), where it last
/// dabbed and how long it's been held there.
pub struct Stroke {
    pub before: World,
    /// Where the dabs go, on the view: none until the first dab is on.
    pub path: Option<BrushStroke>,
    /// The brush's radius on the view, in points, where it last was over
    /// a part.
    pub radius: f32,
    /// Seconds since the last dab, for dabs while held still.
    pub held: f32,
    pub erase: bool,
    pub changed: bool,
}

/// The brush's settings, kept while the editor is open.
pub struct SurfaceBrush {
    /// On: dragging in the Scene view paints.
    pub painting: bool,
    pub radius: f32,
    /// 0 to 1: how fast a stroke covers.
    pub strength: f32,
    /// 0 to 1: how soft its edge is.
    pub softness: f32,
    pub layer: BrushLayer,
    /// How a stroke lays its dabs (Freehand, Spray, Line; Steady).
    pub stroke_style: StrokeStyle,
    pub stroke: Option<Stroke>,
}

impl Default for SurfaceBrush {
    fn default() -> Self {
        Self {
            painting: false,
            radius: 1.0,
            strength: 0.5,
            softness: 0.5,
            layer: BrushLayer::OwnLook,
            stroke_style: StrokeStyle::default(),
            stroke: None,
        }
    }
}

/// Whether the brush can paint `id`: a part (not a terrain) you can see,
/// or a floor plan wall (all the pieces it's made of share its paint).
pub fn paintable(world: &World, id: InstanceId) -> bool {
    world.get(id).is_some_and(|instance| {
        paint_frame::paints(instance.class())
            && instance
                .property("Transparency")
                .and_then(Value::as_number)
                .is_none_or(|transparency| transparency < 1.0)
    })
}

/// The parts the brush paints for `selection`: the selected parts, and the
/// part a selected SurfacePaint or PaintLayer is in.
pub fn parts(world: &World, selection: &[InstanceId]) -> Vec<InstanceId> {
    let mut parts = Vec::new();
    for &id in selection {
        let mut at = Some(id);
        // A PaintLayer is in a SurfacePaint, which is in the part.
        for _ in 0..3 {
            let Some(here) = at else { break };
            if paintable(world, here) {
                if !parts.contains(&here) {
                    parts.push(here);
                }
                break;
            }
            let class = world.get(here).map(|instance| instance.class());
            if !matches!(class, Some(ClassName::SurfacePaint | ClassName::PaintLayer)) {
                break;
            }
            at = world.get(here).and_then(|instance| instance.parent());
        }
    }
    parts
}

/// The first SurfacePaint in `part`.
pub fn paint_of(world: &World, part: InstanceId) -> Option<InstanceId> {
    paint_frame::surface_paint_in(world, part)
}

/// The PaintLayers in the SurfacePaint `paint`, in order (layer 1 first).
fn layers_in(world: &World, paint: InstanceId) -> Vec<InstanceId> {
    world.get(paint).map_or_else(Vec::new, |instance| {
        instance
            .children()
            .iter()
            .copied()
            .filter(|&child| {
                world
                    .get(child)
                    .is_some_and(|layer| layer.class() == ClassName::PaintLayer)
            })
            .take(MAX_PAINT_LAYERS)
            .collect()
    })
}

/// The looks of the layers in `parts`, each once, in the order met.
pub fn looks(world: &World, parts: &[InstanceId]) -> Vec<Look> {
    let mut looks: Vec<Look> = Vec::new();
    for &part in parts {
        let Some(paint) = paint_of(world, part) else {
            continue;
        };
        for layer in layers_in(world, paint) {
            let Some(instance) = world.get(layer) else {
                continue;
            };
            if !looks.iter().any(|look| look.matches(instance)) {
                looks.push(Look::of(instance));
            }
        }
    }
    looks
}

/// The SurfacePaint in `part` and the number of its layer that looks like
/// `look`, making either when it's missing. `None` when the part is gone
/// or already has the most layers.
pub fn layer_for(world: &mut World, part: InstanceId, look: &Look) -> Option<(InstanceId, usize)> {
    world.get(part)?;
    let paint = match paint_of(world, part) {
        Some(paint) => paint,
        None => {
            let paint = world.create(ClassName::SurfacePaint).ok()?;
            let _ = world.set_name(paint, "SurfacePaint");
            world.set_parent(paint, Some(part)).ok()?;
            paint
        }
    };
    let layers = layers_in(world, paint);
    if let Some(index) = layers.iter().position(|&layer| {
        world
            .get(layer)
            .is_some_and(|instance| look.matches(instance))
    }) {
        return Some((paint, index + 1));
    }
    if layers.len() >= MAX_PAINT_LAYERS {
        return None;
    }
    let layer = world.create(ClassName::PaintLayer).ok()?;
    let _ = world.set_name(layer, look.name.clone());
    for (name, value) in &look.properties {
        let _ = world.set_property(layer, name, value.clone());
    }
    world.set_parent(layer, Some(paint)).ok()?;
    Some((paint, layers.len() + 1))
}

fn save(world: &mut World, paint: InstanceId, mask: &PaintMask) {
    let _ = world.set_property(paint, "Data", Value::String(mask.encode()));
}

/// One dab of `brush` on `part` at `point`, on a surface facing `normal`
/// (both in the world), `size` times its radius and `strength` times its
/// strength (a sprayed dab's own). `erase` (Shift) paints the own look
/// whatever the brush's layer. Returns whether anything changed.
pub fn dab(
    world: &mut World,
    part: InstanceId,
    (point, normal): (Vec3, Vec3),
    (size, strength): (f32, f32),
    brush: &SurfaceBrush,
    erase: bool,
) -> bool {
    let target = match (&brush.layer, erase) {
        (BrushLayer::Look(look), false) => layer_for(world, part, look),
        // The own look: only a part with paint has anything to take off.
        _ => paint_of(world, part).map(|paint| (paint, 0)),
    };
    let (Some((paint, layer)), Some(frame)) = (target, paint_frame::frame_of(world, part)) else {
        return false;
    };
    let mut mask = paint_frame::mask_of(world, paint);
    let dab = Dab {
        center: frame.to_local(point).to_array(),
        normal: frame
            .direction_to_local(normal)
            .normalize_or(Vec3::Y)
            .to_array(),
        radius: brush.radius * size,
        strength: brush.strength * strength * DAB_SHARE,
        hardness: 1.0 - brush.softness,
        layer,
        erase: false,
    };
    let bounds = (!frame.model).then(|| frame.bounds());
    if !mask.dab(&dab, bounds.as_ref()) {
        return false;
    }
    save(world, paint, &mask);
    true
}

/// Covers every side of `parts` with the brush's layer (Fill), or takes
/// all their paint off (the own look). Returns whether anything changed.
pub fn fill(world: &mut World, parts: &[InstanceId], layer: &BrushLayer) -> bool {
    let mut changed = false;
    for &part in parts {
        let target = match layer {
            BrushLayer::Look(look) => layer_for(world, part, look),
            BrushLayer::OwnLook => paint_of(world, part).map(|paint| (paint, 0)),
        };
        let (Some((paint, index)), Some(frame)) = (target, paint_frame::frame_of(world, part))
        else {
            continue;
        };
        let mut mask = paint_frame::mask_of(world, paint);
        if frame.model {
            mask.slice_for_model();
        }
        let here = if index == 0 {
            mask.clear(0)
        } else {
            mask.fill_all(&frame.bounds(), index, 1.0, false)
        };
        if here {
            save(world, paint, &mask);
            changed = true;
        }
    }
    changed
}

/// Takes the brush's layer off `parts` (all their paint for the own look).
/// Returns whether anything changed.
pub fn clear(world: &mut World, parts: &[InstanceId], layer: &BrushLayer) -> bool {
    let mut changed = false;
    for &part in parts {
        let Some(paint) = paint_of(world, part) else {
            continue;
        };
        let index = match layer {
            BrushLayer::OwnLook => Some(0),
            BrushLayer::Look(look) => layers_in(world, paint)
                .iter()
                .position(|&id| world.get(id).is_some_and(|instance| look.matches(instance)))
                .map(|index| index + 1),
        };
        let Some(index) = index else {
            continue;
        };
        let mut mask = paint_frame::mask_of(world, paint);
        if mask.clear(index) {
            save(world, paint, &mask);
            changed = true;
        }
    }
    changed
}

/// Where the brush is over: the point on one of `parts` as it's drawn,
/// the way the surface faces there, and the part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub part: InstanceId,
    pub point: Vec3,
    pub normal: Vec3,
}

/// What along `ray` the brush is over: the nearest of `parts` (the others
/// are seen through, so only what's selected is painted).
pub fn spot(
    world: &World,
    assets: &axcenity_assets::Assets,
    ray: Ray,
    parts: &[InstanceId],
) -> Option<Spot> {
    // A floor plan wall is drawn as the pieces it's made of.
    let owner = |id: InstanceId| {
        if parts.contains(&id) {
            return Some(id);
        }
        let parent = world.get(id)?.parent()?;
        (parts.contains(&parent) && spline::is_generated(world, id)).then_some(parent)
    };
    let hit = pick_surface(world, assets, ray, |id, _| owner(id).is_some())?;
    owner(hit.part).map(|part| Spot {
        part,
        point: ray.at(hit.distance),
        normal: hit.normal,
    })
}

/// What an Alt+click at `at` on the view picks up (shared rule 17): any
/// part you can paint, selected or not, and the look on top where it was
/// clicked. `None` when nothing paintable is there.
pub fn pick_at(
    world: &World,
    assets: &axcenity_assets::Assets,
    (camera, view): (axcenity_render::Camera, axcenity_render::View),
    rect: egui::Rect,
    at: egui::Pos2,
) -> Option<BrushLayer> {
    let screen = axcenity_editor_kit::screen::Screen::with_view(camera, view, rect);
    let ray = screen.ray(at);
    // A floor plan wall is drawn as the pieces it's made of.
    let owner = |id: InstanceId| {
        if paintable(world, id) {
            return Some(id);
        }
        let parent = world.get(id)?.parent()?;
        (paintable(world, parent) && spline::is_generated(world, id)).then_some(parent)
    };
    let hit = pick_surface(world, assets, ray, |id, _| owner(id).is_some())?;
    let part = owner(hit.part)?;
    Some(look_at(world, part, ray.at(hit.distance), hit.normal))
}

/// The look showing most at `point` (facing `normal`, both in the world)
/// on `part`: a painted layer's, or the part's own Material and Color as a
/// layer to paint elsewhere. A part with neither gives its own look.
pub fn look_at(world: &World, part: InstanceId, point: Vec3, normal: Vec3) -> BrushLayer {
    if let (Some(paint), Some(frame)) = (paint_of(world, part), paint_frame::frame_of(world, part))
    {
        let shares = paint_frame::mask_of(world, paint).shares_at(
            frame.to_local(point).to_array(),
            frame
                .direction_to_local(normal)
                .normalize_or(Vec3::Y)
                .to_array(),
        );
        let layers = layers_in(world, paint);
        let top = (1..shares.len())
            .filter(|&index| index <= layers.len())
            .max_by(|&a, &b| shares[a].total_cmp(&shares[b]));
        if let Some(index) = top
            && shares[index] > shares[0]
            && let Some(layer) = world.get(layers[index - 1])
        {
            return BrushLayer::Look(Look::of(layer));
        }
    }
    let Some(instance) = world.get(part) else {
        return BrushLayer::OwnLook;
    };
    let Some(Value::Material(material)) = instance.property("Material").cloned() else {
        return BrushLayer::OwnLook;
    };
    let mut look = Look::built_in(material);
    for (name, value) in &mut look.properties {
        if matches!(*name, "Color" | "MaterialVariant")
            && let Some(own) = instance.property(name)
        {
            *value = own.clone();
        }
    }
    BrushLayer::Look(look)
}

/// What the section asks for, done by the app (they change the world).
#[derive(Clone, Debug, PartialEq)]
pub enum BrushAction {
    /// Adds a layer of this built-in material to the parts and picks it.
    AddLayer(Material),
    Fill,
    Clear,
}

/// What the brush says it does, for its button's hover and the hint.
pub fn hint() -> &'static str {
    tr(
        "Drag on a selected part to paint. Shift+drag paints its own look back; Alt+click picks up a look. [ and ] change the size.",
    )
}

/// The Paint Surfaces section in Properties, for the selected `parts`.
pub fn section(
    ui: &mut egui::Ui,
    world: &World,
    parts: &[InstanceId],
    brush: &mut SurfaceBrush,
) -> Option<BrushAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    ui.add_space(theme::space::M);
    egui::CollapsingHeader::new(
        egui::RichText::new(theme::with_icon(icons::PAINT_ROLLER, tr("Paint Surfaces")))
            .family(theme::heading_family())
            .color(palette.text_strong),
    )
    .id_salt("paint_surfaces")
    .default_open(true)
    .show(ui, |ui| {
        let label = if brush.painting {
            theme::with_icon(icons::PAINT_BRUSH, tr("Painting: click to stop"))
        } else {
            theme::with_icon(icons::PAINT_BRUSH, tr("Paint in the Scene"))
        };
        if ui
            .selectable_label(brush.painting, label)
            .on_hover_text(hint())
            .clicked()
        {
            brush.painting = !brush.painting;
        }
        if brush.painting {
            ui.label(
                egui::RichText::new(hint())
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak),
            );
        }

        // The layer row: the own look, then each layer's look.
        ui.add_space(theme::space::XS);
        ui.label(egui::RichText::new(tr("Paint with")).color(palette.text_weak));
        let looks = looks(world, parts);
        // A look the brush holds that no selected part has yet stays.
        let mut shown = looks.clone();
        if let BrushLayer::Look(look) = &brush.layer
            && !shown.iter().any(|other| other.properties == look.properties)
        {
            shown.push(look.clone());
        }
        ui.horizontal_wrapped(|ui| {
            let own = brush.layer == BrushLayer::OwnLook;
            if ui
                .selectable_label(own, theme::with_icon(icons::ERASER, tr("Own look")))
                .on_hover_text(tr("The part's own look: painting it takes the other layers off"))
                .clicked()
            {
                brush.layer = BrushLayer::OwnLook;
            }
            for look in shown {
                let chosen = matches!(&brush.layer, BrushLayer::Look(held) if held.properties == look.properties);
                let swatch = look_color(&look, palette.text);
                let text = egui::RichText::new(format!("● {}", look.name));
                let response = ui
                    .selectable_label(chosen, text.color(if chosen { palette.text_strong } else { swatch }));
                if response.clicked() {
                    brush.layer = BrushLayer::Look(look);
                }
            }
            ui.menu_button(theme::with_icon(icons::PLUS, tr("Layer")), |ui| {
                ui.label(
                    egui::RichText::new(tr("A new layer of a built-in material. Set a material file or your own maps on its PaintLayer in the Explorer."))
                        .size(theme::type_scale::SMALL)
                        .color(palette.text_weak),
                );
                for material in Material::ALL {
                    if ui.button(material.as_str()).clicked() {
                        action = Some(BrushAction::AddLayer(material));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(tr("Add a layer to paint with"));
        });

        ui.add_space(theme::space::XS);
        egui::Grid::new("paint_surfaces_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label(tr("Size"))
                    .on_hover_text(tr("Units from the brush's middle to its edge ([ and ])"));
                let size = numeric::Scrub {
                    range: [RADIUS_RANGE.0, RADIUS_RANGE.1],
                    unit: "",
                    default: None,
                    scale: numeric::Scale::Log,
                };
                numeric::scrub_with(ui, "brush.radius", &mut brush.radius, &size);
                ui.end_row();
                ui.label(tr("Strength"))
                    .on_hover_text(tr("How fast a stroke covers: low builds up gently"));
                numeric::slider(ui, "brush.strength", &mut brush.strength, 0.05..=1.0, "");
                ui.end_row();
                ui.label(tr("Softness"))
                    .on_hover_text(tr("How softly the paint fades at the brush's edge"));
                numeric::slider(ui, "brush.softness", &mut brush.softness, 0.0..=1.0, "");
                ui.end_row();
                stroke_rows(ui, &mut brush.stroke_style);
            });

        ui.horizontal_wrapped(|ui| {
            let what = match &brush.layer {
                BrushLayer::OwnLook => tr("Clear all paint").to_owned(),
                BrushLayer::Look(look) => tr_args("Fill with {name}", &[("name", &look.name)]),
            };
            if ui
                .button(what)
                .on_hover_text(tr("Cover every side of the selected parts at once"))
                .clicked()
            {
                action = Some(BrushAction::Fill);
            }
            if let BrushLayer::Look(look) = &brush.layer
                && ui
                    .button(tr_args("Take {name} off", &[("name", &look.name)]))
                    .on_hover_text(tr("Take this layer off the selected parts everywhere"))
                    .clicked()
            {
                action = Some(BrushAction::Clear);
            }
        });
    });
    action
}

/// The stroke's rows in the settings grid, worded as Model Studio's.
fn stroke_rows(ui: &mut egui::Ui, style: &mut StrokeStyle) {
    ui.label(tr("Stroke"));
    egui::ComboBox::from_id_salt("paint_surfaces_stroke")
        .selected_text(tr(style.kind.label()))
        .show_ui(ui, |ui| {
            for kind in STROKE_KINDS {
                ui.selectable_value(&mut style.kind, kind, tr(kind.label()))
                    .on_hover_text(tr(kind.tip()));
            }
        })
        .response
        .on_hover_text(tr(style.kind.tip()));
    ui.end_row();
    if style.kind == StrokeKind::Spray {
        ui.label(tr("Scatter"));
        numeric::slider(ui, "style.scatter", &mut style.scatter, 0.0..=2.0, "").on_hover_text(tr(
            "How far from the mouse dabs land, in brush widths (0 keeps them on the line)",
        ));
        ui.end_row();
    }
    if !style.kind.on_release() {
        ui.label(tr("Steady"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut style.steady, "").on_hover_text(tr(
                "The brush trails behind the mouse on a string, so lines come out smooth",
            ));
            // The shared slider fills what's left of the row, so the row
            // fits a narrow Properties column.
            ui.add_enabled_ui(style.steady, |ui| {
                numeric::slider(
                    ui,
                    "style.steady_length",
                    &mut style.steady_length,
                    5.0..=200.0,
                    "pt",
                )
                .on_hover_text(tr(
                    "How long the string is: longer is smoother but lags more",
                ));
            });
        });
        ui.end_row();
    }
}

/// A colour for `look`'s swatch: its tint, or `plain` for an untinted
/// (white) one.
fn look_color(look: &Look, plain: egui::Color32) -> egui::Color32 {
    match look.get("Color") {
        Some(Value::Color3(color)) if (color.r, color.g, color.b) != (1.0, 1.0, 1.0) => {
            let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0) as u8;
            egui::Color32::from_rgb(channel(color.r), channel(color.g), channel(color.b))
        }
        _ => plain,
    }
}

/// Draws the brush's ring on the surface under the pointer, a hair off
/// it, with what it paints by the pointer, and returns where it is (if on
/// one of `parts`).
pub fn overlay(
    ctx: &egui::Context,
    rect: egui::Rect,
    (camera, view): (axcenity_render::Camera, axcenity_render::View),
    world: &World,
    assets: &axcenity_assets::Assets,
    parts: &[InstanceId],
    brush: &SurfaceBrush,
) -> Option<Spot> {
    let (pointer, shift) = ctx.input(|input| (input.pointer.hover_pos(), input.modifiers.shift));
    let pointer = pointer.filter(|pos| rect.contains(*pos))?;
    // Shift paints the own look back, held from a stroke's start.
    let erase = brush.stroke.as_ref().map_or(shift, |stroke| stroke.erase);
    let path = brush
        .stroke
        .as_ref()
        .and_then(|stroke| stroke.path.as_ref());
    // The ring is where the brush is: behind the mouse with Steady.
    let at = path.map_or(pointer, BrushStroke::brush);
    let spot = spot_at(world, assets, (camera, view), rect, at, parts)?;
    let screen = axcenity_editor_kit::screen::Screen::with_view(camera, view, rect);
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("surface_paint_brush"),
        ))
        .with_clip_rect(rect);
    let palette = theme::palette(ctx);
    let color = if erase || brush.layer == BrushLayer::OwnLook {
        egui::Color32::from_rgb(235, 120, 100)
    } else {
        palette.accent
    };
    let normal = spot.normal.normalize_or(Vec3::Y);
    let helper = if normal.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let first = normal.cross(helper).normalize();
    let second = normal.cross(first);
    let lift = normal * 0.02;
    const SEGMENTS: usize = 40;
    for (share, width) in [(1.0, 2.0), ((1.0 - brush.softness).max(0.05), 1.0)] {
        let ring: Vec<egui::Pos2> = (0..=SEGMENTS)
            .filter_map(|i| {
                let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
                screen.point(
                    spot.point
                        + lift
                        + (first * angle.cos() + second * angle.sin()) * brush.radius * share,
                )
            })
            .collect();
        if ring.len() >= 2 {
            painter.add(egui::Shape::line(ring, egui::Stroke::new(width, color)));
        }
    }
    // Steady's string to the mouse, or the line a Line stroke will lay.
    let guide = |from: egui::Pos2, to: egui::Pos2| {
        painter.line_segment([from, to], egui::Stroke::new(2.0, egui::Color32::WHITE));
        painter.line_segment([from, to], egui::Stroke::new(1.0, color));
    };
    let radius_points = brush.radius / screen.studs_per_point(spot.point).max(1e-6);
    match path.map(|path| path.guide(radius_points)) {
        Some(StrokeGuide::String { brush, mouse }) => {
            guide(brush, mouse);
            painter.circle_filled(mouse, 3.0, color);
        }
        Some(StrokeGuide::Line { from, to }) => {
            guide(from, to);
            painter.circle_stroke(to, radius_points, egui::Stroke::new(1.0, color));
        }
        _ => {}
    }
    let what = match (&brush.layer, erase) {
        (BrushLayer::Look(look), false) => look.name.clone(),
        _ => tr("Own look").to_owned(),
    };
    painter.text(
        pointer + egui::vec2(14.0, 14.0),
        egui::Align2::LEFT_TOP,
        what,
        egui::FontId::proportional(theme::type_scale::SMALL),
        color,
    );
    Some(spot)
}

/// What the brush is over at `at`, a position in the Scene view's
/// `rect`, seen by `camera` through `view` (as the Scene view draws it).
pub fn spot_at(
    world: &World,
    assets: &axcenity_assets::Assets,
    (camera, view): (axcenity_render::Camera, axcenity_render::View),
    rect: egui::Rect,
    at: egui::Pos2,
    parts: &[InstanceId],
) -> Option<Spot> {
    let screen = axcenity_editor_kit::screen::Screen::with_view(camera, view, rect);
    spot(world, assets, screen.ray(at), parts)
}

/// The dabs a stroke lays this frame, on the view: from its path as the
/// mouse moves to `mouse` (or, with `released`, as the button comes up),
/// for a brush `radius` points across. Held still `seconds` after the
/// last frame, Freehand and Spray dab again where the brush is every
/// [`HOLD_EVERY`].
pub fn stroke_dabs(
    stroke: &mut Stroke,
    style: StrokeStyle,
    mouse: egui::Pos2,
    radius: f32,
    seconds: f32,
    released: bool,
) -> Vec<StrokeDab> {
    let step = (radius * SPACING).max(1.0);
    let Some(path) = &mut stroke.path else {
        let (path, dabs) = BrushStroke::begin(style, mouse, radius);
        stroke.path = Some(path);
        stroke.held = 0.0;
        return dabs;
    };
    if released {
        return path.finish(step, radius);
    }
    let dabs = path.move_to(mouse, step, radius);
    if !dabs.is_empty() || style.kind.on_release() {
        stroke.held = 0.0;
        return dabs;
    }
    stroke.held += seconds;
    if stroke.held < HOLD_EVERY {
        return Vec::new();
    }
    stroke.held = 0.0;
    vec![StrokeDab {
        at: path.brush(),
        heading: 0.0,
        spin: 0.0,
        size: 1.0,
        strength: 1.0,
    }]
}

#[cfg(test)]
#[path = "surface_brush_tests.rs"]
mod tests;
