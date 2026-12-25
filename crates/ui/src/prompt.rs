//! The ProximityPrompt's default UI (Phase 44): a box over each prompt
//! that shows, with the key or button that uses it in a round cap, the
//! hold ring round the cap, and "ActionText · ObjectText".
//!
//! Its look is a template, a `PromptStyle` (the prompt's own, or the
//! game's first): its `Size` scales the whole prompt, `Placement` and
//! `Offset` say where it shows (over its part, or on the screen under the
//! middle or near the bottom, stacked), and its colours, background and
//! ObjectText what it looks like. With no PromptStyle it's the standard
//! look, a small dark box.
//!
//! CSS still wins over the template: `ProximityPrompt` rules style the box
//! and its text (`background-color`, `color`, `font-size`, `padding`,
//! `border-radius`, `opacity` and the rest), `ProximityPrompt::key` the
//! cap and its letter, and `ProximityPrompt::ring` the ring, whose `color`
//! is the part held so far, `background-color` the rest, and `width` its
//! thickness. Every prompt shares these rules: prompts have no `Id` or
//! `Class`.

use super::*;
use crate::hud_look as hud;
use crate::style::{PseudoElement, resolve_part_styles};
use crate::widget::{paint_part, px, with_defaults};

/// One prompt that shows, as the host's script runtime found it.
#[derive(Clone, Debug, PartialEq)]
pub struct PromptView {
    pub prompt: InstanceId,
    /// Where it is in the world; the box is drawn centred over it.
    pub position: [f32; 3],
    /// How far the hold is, 0 to 1.
    pub progress: f32,
    /// The key or button that uses it, such as `E` or `X`.
    pub key: String,
}

/// How many pieces the ring is drawn in.
const RING_PIECES: usize = 48;

// The standard look's sizes, in pixels at Size 1.
/// The text's size.
const FONT: f32 = 13.0;
/// The key cap's height (a circle, or a pill for a longer name), and
/// its letter's size: smaller for a longer name such as Shift.
const KEY: f32 = 22.0;
const KEY_FONT: f32 = 12.0;
const LONG_KEY_FONT: f32 = 9.0;
/// The ring's thickness, and the gap between it and the cap.
const RING: f32 = 2.0;
const RING_GAP: f32 = 2.0;
/// The box's padding (top, right, bottom, left), and the gap between the
/// cap and the text.
const PADDING: [f32; 4] = [4.0, 10.0, 4.0, 4.0];
const TEXT_GAP: f32 = 7.0;
/// Pixels between prompts stacked on the screen, and how far under the
/// screen's middle (BelowCenter) or above its bottom, clear of the hotbar
/// (Bottom), they start.
const STACK_GAP: f32 = 6.0;
const BELOW_CENTER: f32 = 48.0;
const ABOVE_BOTTOM: f32 = 120.0;

/// Where a PromptStyle shows its prompts (`PromptPlacement`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// Over its part.
    OnObject,
    /// On the screen, just under its middle, stacked downwards.
    BelowCenter,
    /// On the screen, near its bottom, stacked upwards.
    Bottom,
}

/// A PromptStyle's settings, or the standard look's.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    size: f32,
    placement: Placement,
    offset: [f32; 2],
    background: bool,
    background_color: Color3,
    background_transparency: f32,
    radius: f32,
    object_text: bool,
    text: Color3,
    key: Color3,
    key_text: Color3,
    ring: Color3,
}

impl Default for Look {
    /// The standard look, as a new PromptStyle has it.
    fn default() -> Look {
        Look {
            size: 1.0,
            placement: Placement::OnObject,
            offset: [0.0, 0.0],
            background: true,
            background_color: Color3::new(0.06, 0.06, 0.07),
            background_transparency: 0.1,
            radius: 8.0,
            object_text: true,
            text: Color3::new(0.925, 0.925, 0.937),
            key: Color3::new(1.0, 1.0, 1.0),
            key_text: Color3::new(0.067, 0.067, 0.078),
            ring: Color3::new(0.54, 0.635, 1.0),
        }
    }
}

impl Look {
    /// The look `prompt` is drawn with: its own PromptStyle's, else the
    /// game's first PromptStyle's, else the standard one.
    fn of(world: &World, prompt: InstanceId) -> Look {
        let is_style = |id: InstanceId| {
            world
                .get(id)
                .is_some_and(|style| style.class() == ClassName::PromptStyle)
        };
        let own = world
            .get(prompt)
            .and_then(|p| p.property("PromptStyle"))
            .and_then(Value::as_instance)
            .filter(|&id| is_style(id));
        own.or_else(|| world.all_of(ClassName::PromptStyle).next())
            .and_then(|id| world.get(id))
            .map(Look::from_style)
            .unwrap_or_default()
    }

    fn from_style(style: &Instance) -> Look {
        let standard = Look::default();
        let number = |name, or: f32| match style.property(name) {
            Some(Value::Number(n)) if n.is_finite() => *n as f32,
            _ => or,
        };
        let flag = |name, or: bool| match style.property(name) {
            Some(Value::Bool(on)) => *on,
            _ => or,
        };
        let color = |name, or: Color3| match style.property(name) {
            Some(Value::Color3(c)) => *c,
            _ => or,
        };
        let placement = match style.property("Placement") {
            Some(Value::EnumItem(item)) if item.item == "BelowCenter" => Placement::BelowCenter,
            Some(Value::EnumItem(item)) if item.item == "Bottom" => Placement::Bottom,
            _ => Placement::OnObject,
        };
        let offset = match style.property("Offset") {
            Some(Value::Vector2(v)) if v.x.is_finite() && v.y.is_finite() => [v.x, v.y],
            _ => standard.offset,
        };
        Look {
            size: number("Size", standard.size).clamp(0.25, 4.0),
            placement,
            offset,
            background: flag("ShowBackground", standard.background),
            background_color: color("BackgroundColor", standard.background_color),
            background_transparency: number(
                "BackgroundTransparency",
                standard.background_transparency,
            )
            .clamp(0.0, 1.0),
            radius: number("CornerRadius", standard.radius).max(0.0),
            object_text: flag("ShowObjectText", standard.object_text),
            text: color("TextColor", standard.text),
            key: color("KeyColor", standard.key),
            key_text: color("KeyTextColor", standard.key_text),
            ring: color("RingColor", standard.ring),
        }
    }
}

/// `color` as CSS, `alpha` opaque.
fn rgba(color: Color3, alpha: f32) -> String {
    let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round();
    format!(
        "rgba({}, {}, {}, {})",
        channel(color.r),
        channel(color.g),
        channel(color.b),
        alpha.clamp(0.0, 1.0)
    )
}

/// Where one prompt's box goes: centred on a point, or with its top or
/// bottom edge's middle at one (prompts stacked on the screen).
#[derive(Clone, Copy, Debug)]
enum Anchor {
    Middle([f32; 2]),
    Top([f32; 2]),
    Bottom([f32; 2]),
}

/// The pixel `point` is at in a `width` × `height` view from `camera`, or
/// `None` behind it.
fn project(camera: &Camera, width: u32, height: u32, point: Vec3) -> Option<[f32; 2]> {
    if width == 0 || height == 0 {
        return None;
    }
    let aspect = width as f32 / height as f32;
    let view = rh::view::look_at_mat4(camera.position, camera.look_at, Vec3::Y);
    let tan_half = (camera.fov_y_degrees.to_radians() * 0.5).tan();
    let seen = view.transform_point3(point);
    if seen.z >= -0.05 {
        return None;
    }
    let depth = -seen.z;
    let x = seen.x / (depth * tan_half * aspect);
    let y = seen.y / (depth * tan_half);
    (x.is_finite() && y.is_finite()).then_some([
        (x + 1.0) * 0.5 * width as f32,
        (1.0 - y) * 0.5 * height as f32,
    ])
}

/// What the prompt says: `ActionText · ObjectText`, or `ActionText` alone
/// when there's no ObjectText (or its PromptStyle hides it).
pub fn prompt_text(world: &World, prompt: InstanceId) -> String {
    said(world, prompt, Look::of(world, prompt).object_text)
}

fn said(world: &World, prompt: InstanceId, with_object: bool) -> String {
    let text = |name| {
        world
            .get(prompt)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned()
    };
    let action = text("ActionText");
    let object = if with_object {
        text("ObjectText")
    } else {
        String::new()
    };
    match (action.is_empty(), object.is_empty()) {
        (_, true) => action,
        (true, false) => object,
        (false, false) => format!("{action} · {object}"),
    }
}

/// The draw items for every prompt in `prompts`, seen from `camera` in a
/// `width` × `height` view, to go over the rest of the UI.
pub fn prompt_items(
    world: &World,
    prompts: &[PromptView],
    stylesheets: &[Stylesheet],
    camera: &Camera,
    width: u32,
    height: u32,
) -> Vec<UiDrawItem> {
    let mut items = Vec::new();
    let (w, h) = (width as f32, height as f32);
    // Where the next prompt stacked on the screen goes, under the middle
    // and over the bottom.
    let mut below = None;
    let mut above = None;
    for prompt in prompts {
        if !world.contains(prompt.prompt) {
            continue;
        }
        let look = Look::of(world, prompt.prompt);
        let scale = look.size * world.ui_settings().text_scale as f32;
        let offset = [look.offset[0] * scale, look.offset[1] * scale];
        let gap = STACK_GAP * scale;
        let anchor = match look.placement {
            Placement::OnObject => {
                let point = Vec3::from_array(prompt.position);
                let Some([x, y]) = project(camera, width, height, point) else {
                    continue;
                };
                Anchor::Middle([x + offset[0], y + offset[1]])
            }
            Placement::BelowCenter => {
                let y = below.unwrap_or(h * 0.5 + BELOW_CENTER * scale);
                Anchor::Top([w * 0.5 + offset[0], y + offset[1]])
            }
            Placement::Bottom => {
                let y = above.unwrap_or(h - ABOVE_BOTTOM * scale);
                Anchor::Bottom([w * 0.5 + offset[0], y + offset[1]])
            }
        };
        let tall = paint_prompt(world, prompt, stylesheets, &look, anchor, w, &mut items);
        match anchor {
            Anchor::Top([_, y]) => below = Some(y - offset[1] + tall + gap),
            Anchor::Bottom([_, y]) => above = Some(y - offset[1] - tall - gap),
            Anchor::Middle(_) => {}
        }
    }
    items
}

/// A text item `text`, in `rect`, from `styles`.
pub(crate) fn text_item(
    text: String,
    rect: UiRect,
    font_size: f32,
    styles: &ResolvedStyles,
    opacity: f32,
    align: TextAlign,
) -> UiDrawItem {
    let (color, alpha) = css_color(styles, "color").unwrap_or((Color3::new(1.0, 1.0, 1.0), 1.0));
    UiDrawItem::Text(UiText {
        position: [rect.x, rect.y],
        size: [rect.width, rect.height],
        text,
        font_size,
        font_family: css_property(styles, "font-family")
            .map(|family| font_family_name(&family))
            .unwrap_or_else(|| "Montserrat".to_owned()),
        color: [color.r, color.g, color.b, alpha * opacity],
        align,
        vertical_align: VerticalAlign::Middle,
        weight: css_font_weight(styles),
        wrap: false,
        ..UiText::default()
    })
}

/// About how wide `text` is at `font_size`: a little wider than tooltips
/// reckon, since the prompt's text is bolder and never wraps.
pub(crate) fn text_width(text: &str, font_size: f32) -> f32 {
    text.chars().count() as f32 * font_size * 0.6
}

/// Paints `prompt` in `look`, where `anchor` puts it, and gives back how
/// tall its box is.
fn paint_prompt(
    world: &World,
    prompt: &PromptView,
    stylesheets: &[Stylesheet],
    look: &Look,
    anchor: Anchor,
    screen_width: f32,
    out: &mut Vec<UiDrawItem>,
) -> f32 {
    let id = prompt.prompt;
    let scale = look.size * world.ui_settings().text_scale as f32;
    let pseudo = PseudoClasses::default();
    let (background, edge) = if look.background {
        (
            rgba(look.background_color, 1.0 - look.background_transparency),
            hud::EDGE.to_owned(),
        )
    } else {
        ("transparent".to_owned(), "none".to_owned())
    };
    let styles = with_defaults(
        resolve_styles(world, id, stylesheets, pseudo),
        &[
            ("background-color", background),
            ("border", edge),
            ("border-radius", px(look.radius * scale)),
            ("color", rgba(look.text, 1.0)),
            ("font-family", hud::FONT.to_owned()),
            ("font-weight", "600".to_owned()),
        ],
    );
    let part = |element, defaults: &[(&str, String)]| {
        let styles = resolve_part_styles(world, id, stylesheets, pseudo, element);
        with_defaults(styles, defaults)
    };
    let opacity = css_number(&styles, "opacity")
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let font_size = css_length_property(&styles, "font-size")
        .map(|size| size.max(1.0) * world.ui_settings().text_scale as f32)
        .unwrap_or(FONT * scale);
    let padding = padding_pixels(&styles, PADDING.map(|side| side * scale), screen_width);

    // The key cap: a circle, or a pill for a longer name such as Shift.
    let key_styles = part(
        PseudoElement::Key,
        &[
            ("background-color", rgba(look.key, 1.0)),
            ("color", rgba(look.key_text, 1.0)),
            ("font-weight", "700".to_owned()),
            ("font-family", hud::FONT.to_owned()),
        ],
    );
    let key_font = css_length_property(&key_styles, "font-size")
        .map(|size| size.max(1.0) * world.ui_settings().text_scale as f32)
        .unwrap_or(if prompt.key.chars().count() > 2 {
            LONG_KEY_FONT * scale
        } else {
            KEY_FONT * scale
        });
    let key_height = css_length_property(&key_styles, "height")
        .unwrap_or(KEY * scale)
        .max(1.0);
    let key_width = css_length_property(&key_styles, "width")
        .unwrap_or_else(|| key_height.max(text_width(&prompt.key, key_font) + 10.0 * scale))
        .max(1.0);
    let key_styles = with_defaults(key_styles, &[("border-radius", px(key_height * 0.5))]);

    let ring_styles = part(
        PseudoElement::Ring,
        &[
            ("color", rgba(look.ring, 1.0)),
            ("background-color", "rgba(255, 255, 255, 0.25)".to_owned()),
        ],
    );
    let thickness = css_length_property(&ring_styles, "width")
        .unwrap_or(RING * scale)
        .max(0.0);
    // The ring sits just outside the cap.
    let ring_gap = RING_GAP * scale;
    let cap = [
        key_width + 2.0 * (ring_gap + thickness),
        key_height + 2.0 * (ring_gap + thickness),
    ];

    let label = said(world, id, look.object_text);
    let gap = if label.is_empty() {
        0.0
    } else {
        TEXT_GAP * scale
    };
    let label_width = text_width(&label, font_size);
    let inner_height = cap[1].max(font_size * 1.25);
    let size = [
        padding[3] + cap[0] + gap + label_width + padding[1],
        padding[0] + inner_height + padding[2],
    ];
    let (x, y) = match anchor {
        Anchor::Middle([x, y]) => (x - size[0] * 0.5, y - size[1] * 0.5),
        Anchor::Top([x, y]) => (x - size[0] * 0.5, y),
        Anchor::Bottom([x, y]) => (x - size[0] * 0.5, y - size[1]),
    };
    let rect = UiRect {
        x,
        y,
        width: size[0],
        height: size[1],
    };
    paint_part(rect, &styles, opacity, out);

    let cap_rect = UiRect {
        x: rect.x + padding[3],
        y: rect.y + padding[0] + (inner_height - cap[1]) * 0.5,
        width: cap[0],
        height: cap[1],
    };
    let middle = [
        cap_rect.x + cap_rect.width * 0.5,
        cap_rect.y + cap_rect.height * 0.5,
    ];
    paint_ring(
        middle,
        (cap[0].min(cap[1]) - thickness) * 0.5,
        thickness,
        prompt.progress,
        &ring_styles,
        opacity,
        out,
    );
    let key_rect = UiRect {
        x: middle[0] - key_width * 0.5,
        y: middle[1] - key_height * 0.5,
        width: key_width,
        height: key_height,
    };
    paint_part(key_rect, &key_styles, opacity, out);
    out.push(text_item(
        prompt.key.clone(),
        key_rect,
        key_font,
        &key_styles,
        opacity,
        TextAlign::Center,
    ));
    if !label.is_empty() {
        let label_rect = UiRect {
            x: cap_rect.x + cap_rect.width + gap,
            y: rect.y + padding[0],
            width: label_width,
            height: inner_height,
        };
        out.push(text_item(
            label,
            label_rect,
            font_size,
            &styles,
            opacity,
            TextAlign::Left,
        ));
    }
    size[1]
}

/// The hold ring round `middle`, `radius` to the middle of its line: the
/// whole ring in `background-color`, then `progress` of it from the top,
/// clockwise, in `color`.
fn paint_ring(
    middle: [f32; 2],
    radius: f32,
    thickness: f32,
    progress: f32,
    styles: &ResolvedStyles,
    opacity: f32,
    out: &mut Vec<UiDrawItem>,
) {
    if thickness <= 0.0 || radius <= 0.0 {
        return;
    }
    let piece = std::f32::consts::TAU / RING_PIECES as f32;
    // Each piece is a short straight line along the ring, a little longer
    // than its share so the pieces meet.
    let length = 2.0 * radius * (piece * 0.5).sin() + 0.5;
    let mut track = styles.clone();
    track.values.remove("border-radius");
    let mut fill = track.clone();
    if let Some(color) = css_property(styles, "color") {
        fill.values.insert("background-color".to_owned(), color);
    }
    let filled = (progress.clamp(0.0, 1.0) * RING_PIECES as f32).round() as usize;
    for (index, styles) in (0..RING_PIECES)
        .map(|index| (index, &track))
        .chain((0..filled).map(|index| (index, &fill)))
    {
        // From the top (-90°), clockwise on a screen whose y runs down.
        let angle = -std::f32::consts::FRAC_PI_2 + (index as f32 + 0.5) * piece;
        let centre = [
            middle[0] + radius * angle.cos(),
            middle[1] + radius * angle.sin(),
        ];
        let rect = UiRect {
            x: centre[0] - length * 0.5,
            y: centre[1] - thickness * 0.5,
            width: length,
            height: thickness,
        };
        let start = out.len();
        paint_part(rect, styles, opacity, out);
        // Along the ring: at right angles to the way out from the middle.
        let degrees = angle.to_degrees() + 90.0;
        for item in &mut out[start..] {
            if let UiDrawItem::Rectangle(rectangle) = item {
                rectangle.rotation_degrees += degrees;
            }
        }
    }
}
