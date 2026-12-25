//! The editor's own controls, drawn from the theme's tokens (see
//! `theme.rs`): buttons by role, icon buttons, a segmented control, section
//! labels, badges, sidebar items and a search field. Screens build from these
//! instead of styling egui's widgets one by one, so they all look and move alike.

use eframe::egui::{self, Color32, FontId, Rect, RichText, Sense, Stroke, vec2};

use crate::theme::{self, Palette, icons, type_scale};

/// What a button is for, which decides how loud it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The one main action of a screen or dialog: filled with the accent.
    Primary,
    /// Other actions: a quiet fill and a thin outline.
    Secondary,
    /// Actions that shouldn't draw the eye until hovered: no fill.
    Ghost,
    /// Something that can't be undone: filled red.
    Danger,
}

/// A text button (with an optional icon in front) in the look of its role.
/// Use with `ui.add` or `ui.add_enabled`.
pub fn button(
    role: Role,
    icon: Option<&str>,
    label: &str,
    palette: &Palette,
) -> egui::Button<'static> {
    let text = match icon {
        Some(icon) => theme::with_icon(icon, label),
        None => label.to_owned(),
    };
    let text = RichText::new(text).family(theme::medium_family());
    match role {
        Role::Primary => egui::Button::new(text.color(palette.on_accent))
            .fill(palette.accent_solid)
            .stroke(Stroke::NONE),
        Role::Danger => egui::Button::new(text.color(Color32::WHITE))
            .fill(if palette.dark {
                theme::mix(palette.error, Color32::BLACK, 0.35)
            } else {
                palette.error
            })
            .stroke(Stroke::NONE),
        Role::Secondary => egui::Button::new(text),
        Role::Ghost => egui::Button::new(text).frame(false),
    }
    .corner_radius(theme::radius::CONTROL)
    .min_size(vec2(0.0, theme::size::BUTTON_HEIGHT))
}

/// A button that opens a menu, for toolbars: the same height, corners and
/// look as [`button`]'s Secondary role, with a caret after the label, so a
/// row of menus and buttons (Model Studio's New, Open and Save) lines up.
/// Inside a menu it opens a submenu instead, as egui's `menu_button` does.
pub fn menu_button<R>(
    ui: &mut egui::Ui,
    icon: Option<&str>,
    label: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    use egui::containers::menu;
    let palette = theme::palette(ui.ctx());
    let text = format!("{label}  {}", icons::CARET_DOWN);
    let (response, inner) = if menu::is_in_menu(ui) {
        menu::SubMenuButton::new(theme::menu_entry(ui.ctx(), icon, label)).ui(ui, add_contents)
    } else {
        menu::MenuButton::from_button(button(Role::Secondary, icon, &text, &palette))
            .ui(ui, add_contents)
    };
    egui::InnerResponse::new(inner.map(|inner| inner.inner), response)
}

/// A menu row that is one of several choices, such as a View Mode or a
/// layout: highlighted and ticked at its right while it's the one in use,
/// so which one that is shows without hovering.
pub fn menu_choice<'a>(chosen: bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    let button = egui::Button::selectable(chosen, atoms);
    if chosen {
        button.right_text(icons::CHECK)
    } else {
        button
    }
}

/// The name of a row in an inspector (Properties, the Material tab), with
/// an optional icon button after it, such as ↺. The name stays where every
/// other row's name is. When `changed` (the value differs from its default
/// or its base) a thin accent bar marks the row in the gutter at its left:
/// the one way every inspector shows a changed value. `name` adds the label.
pub fn row_name<R>(
    ui: &mut egui::Ui,
    changed: bool,
    name: impl FnOnce(&mut egui::Ui) -> R,
    after: impl FnOnce(&mut egui::Ui),
) -> R {
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let label = name(ui);
        after(ui);
        label
    });
    if changed {
        changed_bar(ui, row.response.rect);
    }
    row.inner
}

/// The changed-value mark beside a row whose content is `row`: a 2-point
/// accent bar in the gutter, 4 points left of it so it doesn't read as a
/// text cursor.
pub fn changed_bar(ui: &egui::Ui, row: Rect) {
    let palette = theme::palette(ui.ctx());
    let bar = Rect::from_min_max(
        egui::pos2(row.left() - 6.0, row.top() + 2.0),
        egui::pos2(row.left() - 4.0, row.bottom() - 2.0),
    );
    // The gutter is outside the row's own clip: paint on its layer, clipped
    // only to the panel's sides.
    let mut painter = ui.ctx().layer_painter(ui.layer_id());
    painter.set_clip_rect(ui.clip_rect().expand2(vec2(8.0, 0.0)));
    painter.rect_filled(bar, theme::radius::NONE, palette.accent);
}

/// The ↺ after a changed row's name: sets the value back. `tooltip` says to
/// what. Returns whether it was clicked.
pub fn reset_button(ui: &mut egui::Ui, tooltip: &str) -> bool {
    icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, tooltip, false).clicked()
}

/// A setting's name in a tool's or a page's form, the way Properties
/// draws a row's name: while `value` differs from `default` (what the
/// setting starts with) the row gets the changed bar and a ↺ after the
/// name, which sets `value` back (Paul 2026-12-25: "for each setting ... a
/// reset option ... to have it go back to normal"). `default_text`, when
/// given, says on hover what it goes back to. The response is the name's,
/// for its hover text, marked changed when ↺ was clicked.
pub fn name_with_reset<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    default: &T,
    default_text: Option<&str>,
) -> egui::Response {
    let changed = value != default;
    let palette = theme::palette(ui.ctx());
    let mut reset = false;
    let mut label = row_name(
        ui,
        changed,
        |ui| ui.add(egui::Label::new(RichText::new(name).color(palette.text_secondary)).truncate()),
        |ui| {
            if changed {
                let tooltip = match default_text {
                    Some(text) => axcenity_locale::tr_args(
                        "Changed. Click to set it back to how it starts, {default}.",
                        &[("default", &text)],
                    ),
                    None => axcenity_locale::tr("Changed. Click to set it back to how it starts.")
                        .to_owned(),
                };
                reset = reset_button(ui, &tooltip);
            }
        },
    );
    if reset {
        *value = default.clone();
        label.mark_changed();
    }
    label
}

/// [`name_with_reset`] for a number, saying its starting value on hover.
pub fn number_name_with_reset<N>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut N,
    default: N,
) -> egui::Response
where
    N: PartialEq + Clone + egui::emath::Numeric,
{
    let text = {
        let text = format!("{:.3}", default.to_f64());
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    name_with_reset(ui, name, value, &default, Some(&text))
}

/// A square button with only an icon, which fades in a background when
/// hovered and keeps one while `selected`. `tooltip` names it for the mouse
/// and for screen readers.
pub fn icon_button(ui: &mut egui::Ui, icon: &str, tooltip: &str, selected: bool) -> egui::Response {
    named_icon_button(ui, icon, tooltip, tooltip, selected)
}

/// An [`icon_button`] whose `name` (for screen readers and the command
/// palette) is shorter than its `tooltip`, which explains it.
pub fn named_icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    name: &str,
    tooltip: &str,
    selected: bool,
) -> egui::Response {
    let size = ui.spacing().interact_size.y;
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, name)
    });
    if ui.is_rect_visible(rect) {
        let palette = theme::palette(ui.ctx());
        paint_hover(ui, rect, &response, selected, theme::radius::CONTROL);
        let color = if !ui.is_enabled() {
            palette.text_muted
        } else if selected {
            palette.accent_text
        } else if response.hovered() {
            palette.text_strong
        } else {
            palette.text_secondary
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            FontId::proportional(theme::size::ICON_MEDIUM),
            color,
        );
    }
    response.tip(tooltip)
}

/// Names a custom-drawn control for screen readers (V26): its role, its
/// label and, for things that can be picked, whether it's selected. Rows,
/// cards, chips and swatches painted by hand call this after allocating.
pub fn describe(
    response: &egui::Response,
    kind: egui::WidgetType,
    selected: Option<bool>,
    label: impl ToString,
) {
    let enabled = response.enabled();
    response.widget_info(|| match selected {
        Some(selected) => egui::WidgetInfo::selected(kind, enabled, selected, label.to_string()),
        None => egui::WidgetInfo::labeled(kind, enabled, label.to_string()),
    });
}

/// Tooltips that keyboard users see too (V25): `response.tip(text)` is
/// `on_hover_text`, and when the control was reached with Tab or the arrow
/// keys it also shows the tooltip after the same delay as a hover.
pub trait Tip {
    fn tip(self, text: impl Into<egui::WidgetText>) -> Self;
}

impl Tip for egui::Response {
    fn tip(self, text: impl Into<egui::WidgetText>) -> Self {
        if focused_by_keys(&self) {
            self.show_tooltip_text(text);
            self
        } else {
            self.on_hover_text(text)
        }
    }
}

/// Whether `response` has keyboard focus that the keys gave it, held for
/// at least the tooltip delay, with the pointer still since.
pub fn focused_by_keys(response: &egui::Response) -> bool {
    let ctx = &response.ctx;
    let id = egui::Id::new("axcenity-last-focus-key");
    let (now, pressed, since_pointer) = ctx.input(|i| {
        let pressed = i.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Tab
                        | egui::Key::ArrowUp
                        | egui::Key::ArrowDown
                        | egui::Key::ArrowLeft
                        | egui::Key::ArrowRight,
                    pressed: true,
                    ..
                }
            )
        });
        let since_pointer = i
            .pointer
            .time_since_last_movement()
            .min(i.pointer.time_since_last_click());
        (i.time, pressed, since_pointer)
    });
    if pressed {
        ctx.data_mut(|d| d.insert_temp(id, now));
    }
    if !response.has_focus() || !response.enabled() {
        return false;
    }
    let Some(key_time) = ctx.data(|d| d.get_temp::<f64>(id)) else {
        return false;
    };
    let since_key = (now - key_time) as f32;
    // The pointer moved or clicked after the key: hover rules again.
    if since_pointer < since_key {
        return false;
    }
    let delay = ctx.global_style().interaction.tooltip_delay;
    if since_key < delay {
        ctx.request_repaint_after_secs(delay - since_key);
        return false;
    }
    true
}

/// Paints `rect`'s background for a row or item: the selection colour while
/// `selected`, otherwise a hover fill that fades in and out, and a focus
/// ring when it has keyboard focus.
pub fn paint_hover(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    selected: bool,
    radius: u8,
) {
    let palette = theme::palette(ui.ctx());
    let hovered = response.hovered() && ui.is_enabled();
    let t = theme::ease(ui.ctx(), response.id.with("hover"), hovered || selected);
    if t > 0.0 {
        let fill = if selected {
            palette.accent_soft
        } else {
            palette.control_hover
        };
        ui.painter()
            .rect_filled(rect, radius, fill.gamma_multiply(t));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            palette.focus_stroke(),
            egui::StrokeKind::Inside,
        );
    }
}

/// A row of mutually exclusive choices, like Dark | Light | System. Returns
/// true when the choice changed.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, Option<&str>, &str)],
) -> bool {
    segmented_at(ui, value, options).0
}

/// [`segmented`], also returning where each option was drawn, in order.
pub fn segmented_at<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, Option<&str>, &str)],
) -> (bool, Vec<egui::Rect>) {
    segmented_tips(ui, value, options, &[])
}

/// [`segmented_at`], with `tips[k]` shown on hovering option `k` (an
/// option past the end of `tips` has none).
pub fn segmented_tips<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, Option<&str>, &str)],
    tips: &[&str],
) -> (bool, Vec<egui::Rect>) {
    let palette = theme::palette(ui.ctx());
    let mut changed = false;
    let mut rects = Vec::with_capacity(options.len());
    egui::Frame::new()
        .fill(palette.inset)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(theme::radius::CARD)
        .inner_margin(egui::Margin::same(theme::space::XXS as i8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                for (k, &(option, icon, label)) in options.iter().enumerate() {
                    let selected = *value == option;
                    let text = match icon {
                        Some(icon) => theme::with_icon(icon, label),
                        None => label.to_owned(),
                    };
                    let color = if selected {
                        palette.text_strong
                    } else {
                        palette.text_secondary
                    };
                    let galley = ui.painter().layout_no_wrap(
                        text,
                        FontId::new(type_scale::BODY, theme::medium_family()),
                        color,
                    );
                    let height = ui.spacing().interact_size.y - 2.0;
                    let size = vec2(galley.size().x + 20.0, height);
                    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
                    if let Some(tip) = tips.get(k) {
                        response = response.tip(*tip);
                    }
                    rects.push(rect);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::RadioButton,
                            ui.is_enabled(),
                            selected,
                            label,
                        )
                    });
                    let t = theme::ease(ui.ctx(), response.id.with("on"), selected);
                    if t > 0.0 {
                        ui.painter().rect_filled(
                            rect,
                            theme::radius::CONTROL,
                            palette.control_active.gamma_multiply(t),
                        );
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(rect, theme::radius::CONTROL, palette.control);
                    }
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            rect,
                            theme::radius::CONTROL,
                            palette.focus_stroke(),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.painter()
                        .galley(rect.center() - galley.size() / 2.0, galley, color);
                    if response.clicked() && !selected {
                        *value = option;
                        changed = true;
                    }
                }
            });
        });
    (changed, rects)
}

/// `text` as a micro-label: uppercase, tracked-out JetBrains Mono.
pub fn micro(text: &str, color: Color32) -> RichText {
    RichText::new(text.to_uppercase())
        .family(egui::FontFamily::Monospace)
        .size(type_scale::CAPTION)
        .extra_letter_spacing(theme::MICRO_TRACKING)
        .color(color)
}

/// A quiet label that leads a group of controls, like "APPEARANCE".
pub fn section_label(ui: &mut egui::Ui, text: &str) {
    let palette = theme::palette(ui.ctx());
    ui.label(micro(text, palette.text_weak));
}

/// A soft pool of light under the pointer, inside `rect`, `strength` from 0
/// to 1 (a hover's fade). Off with Reduce motion. The last position is kept
/// so the pool fades where it was when the pointer leaves.
pub fn spotlight(ui: &egui::Ui, rect: Rect, id: egui::Id, strength: f32) {
    const RADIUS: f32 = 170.0;
    const SEGMENTS: u32 = 40;
    if strength <= 0.0 || ui.ctx().global_style().animation_time <= 0.0 {
        return;
    }
    let id = id.with("spotlight");
    let ctx = ui.ctx();
    if ui.rect_contains_pointer(rect)
        && let Some(pointer) = ctx.pointer_latest_pos()
    {
        ctx.data_mut(|data| data.insert_temp(id, pointer));
    }
    let Some(center) = ctx.data(|data| data.get_temp::<egui::Pos2>(id)) else {
        return;
    };
    let palette = theme::palette(ctx);
    let alpha = if palette.dark { 0.09 } else { 0.06 };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, palette.text_strong.gamma_multiply(alpha * strength));
    for segment in 0..=SEGMENTS {
        let angle = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            center + RADIUS * egui::Vec2::angled(angle),
            Color32::TRANSPARENT,
        );
    }
    for segment in 0..SEGMENTS {
        mesh.add_triangle(0, segment + 1, segment + 2);
    }
    // Shrunk so the pool stays inside a card's rounded corners.
    ui.painter().with_clip_rect(rect.shrink(2.0)).add(mesh);
}

/// An item in a sidebar: an icon and a title, highlighted while it's the
/// page shown, with an optional count at the right.
pub fn nav_item(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    count: Option<usize>,
    selected: bool,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
    });
    let hovered = response.hovered();
    let t = theme::ease(ui.ctx(), response.id.with("hover"), hovered || selected);
    if t > 0.0 {
        let fill = if selected {
            palette.control_active
        } else {
            palette.control_hover
        };
        ui.painter()
            .rect_filled(rect, theme::radius::CONTROL, fill.gamma_multiply(t));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::radius::CONTROL,
            palette.focus_stroke(),
            egui::StrokeKind::Inside,
        );
    }
    let color = if selected || hovered {
        palette.text_strong
    } else {
        palette.text_secondary
    };
    let icon_color = if selected { palette.accent } else { color };
    ui.painter().text(
        rect.left_center() + vec2(18.0, 0.0),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(theme::size::ICON_MEDIUM),
        icon_color,
    );
    ui.painter().text(
        rect.left_center() + vec2(34.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(type_scale::BODY, theme::medium_family()),
        color,
    );
    if let Some(count) = count {
        ui.painter().text(
            rect.right_center() - vec2(10.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(type_scale::SMALL),
            palette.text_weak,
        );
    }
    response
}

/// The hover of a navigation icon at `at`: a soft accent glow behind it
/// (faint while `selected`), and the icon drawn toward the pointer and a
/// little larger, as if it floats over the bar. Returns where to draw the
/// icon and how far it has lifted (0 to 1). Reduce motion keeps the glow
/// and leaves the icon still.
fn icon_hover(
    ui: &egui::Ui,
    id: egui::Id,
    at: egui::Pos2,
    hovered: bool,
    selected: bool,
) -> (egui::Pos2, f32) {
    const PULL: f32 = 2.5;
    let palette = theme::palette(ui.ctx());
    let lift = theme::ease(ui.ctx(), id.with("icon lift"), hovered);
    let glow = (lift + if selected { 0.35 } else { 0.0 }).min(1.0);
    if glow > 0.0 {
        let alpha = if palette.dark { 0.26 } else { 0.18 };
        soft_pool(
            ui.painter(),
            at,
            20.0 + 4.0 * lift,
            palette.accent.gamma_multiply(alpha * glow),
        );
    }
    if lift <= 0.0 || ui.ctx().global_style().animation_time <= 0.0 {
        return (at, 0.0);
    }
    let toward =
        ui.ctx()
            .pointer_latest_pos()
            .filter(|_| hovered)
            .map_or(egui::Vec2::ZERO, |pointer| {
                let offset = (pointer - at) / 16.0;
                offset * (1.0 / offset.length().max(1.0))
            });
    (at + toward * PULL * lift, lift)
}

/// A sidebar page item that folds without a hard cut. Icons stay centred
/// until labels have room (`open` past ~0.55); then the icon slides left
/// and the title fades in, so nothing is clipped mid-slide.
pub fn nav_rail(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    count: Option<usize>,
    selected: bool,
    open: f32,
) -> egui::Response {
    let open = open.clamp(0.0, 1.0);
    // Labels only once the rail is wide enough (matches start/nav.rs).
    let label = smoothstep(0.55, 0.90, open);
    let palette = theme::palette(ui.ctx());
    let width = ui.available_width();
    let height = 34.0 - 4.0 * label;
    let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
    });
    let chip = Rect::from_center_size(row.center(), vec2(36.0_f32.min(width), height));
    let highlight = Rect {
        min: egui::pos2(
            chip.min.x + (row.min.x - chip.min.x) * label,
            chip.min.y + (row.min.y - chip.min.y) * label,
        ),
        max: egui::pos2(
            chip.max.x + (row.max.x - chip.max.x) * label,
            chip.max.y + (row.max.y - chip.max.y) * label,
        ),
    };
    let hovered = response.hovered();
    let t = theme::ease(ui.ctx(), response.id.with("hover"), hovered || selected);
    if t > 0.0 {
        let fill = if selected {
            palette.control_active
        } else {
            palette.control_hover
        };
        ui.painter()
            .rect_filled(highlight, theme::radius::CONTROL, fill.gamma_multiply(t));
    }
    if selected {
        // An accent bar on the selected item's left edge, so where you are
        // reads at a glance, folded or open.
        let bar = Rect::from_min_size(
            egui::pos2(highlight.left(), highlight.top() + 7.0),
            vec2(3.0, (highlight.height() - 14.0).max(8.0)),
        );
        ui.painter()
            .rect_filled(bar, theme::radius::NONE, palette.accent);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            highlight,
            theme::radius::CONTROL,
            palette.focus_stroke(),
            egui::StrokeKind::Inside,
        );
    }
    let color = if selected || hovered {
        palette.text_strong
    } else {
        palette.text_secondary
    };
    let icon_color = if selected { palette.accent } else { color };
    let icon_open = row.left_center() + vec2(18.0, 0.0);
    let icon_folded = row.center();
    let icon_pos = egui::pos2(
        icon_folded.x + (icon_open.x - icon_folded.x) * label,
        icon_folded.y + (icon_open.y - icon_folded.y) * label,
    );
    let icon_size = theme::size::ICON_MEDIUM + 2.0 * (1.0 - label);
    let (icon_pos, lift) = icon_hover(ui, response.id, icon_pos, hovered, selected);
    ui.painter().text(
        icon_pos,
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(icon_size + 1.5 * lift),
        icon_color,
    );
    if label > 0.01 {
        ui.painter().text(
            row.left_center() + vec2(34.0, 0.0),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::new(type_scale::BODY, theme::medium_family()),
            color.gamma_multiply(label),
        );
        if let Some(count) = count {
            ui.painter().text(
                row.right_center() - vec2(10.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                count.to_string(),
                FontId::proportional(type_scale::SMALL),
                palette.text_weak.gamma_multiply(label),
            );
        }
    }
    response
}

/// Hermite smoothstep from 0 to 1 between `edge0` and `edge1`.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A soft radial pool as a triangle fan: glows, spotlights and the start
/// screen's background light.
pub fn soft_pool(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    const SEGMENTS: u32 = 48;
    if color.a() == 0 || radius <= 0.0 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for segment in 0..=SEGMENTS {
        let angle = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            center + radius * egui::Vec2::angled(angle),
            Color32::TRANSPARENT,
        );
    }
    for segment in 0..SEGMENTS {
        mesh.add_triangle(0, segment + 1, segment + 2);
    }
    painter.add(mesh);
}

/// A tab in a top bar: an icon, the name if `shown`, and an optional count,
/// with an accent line along the bar's bottom edge (`bar_bottom`) while
/// it's the page shown. `title` names it for screen readers.
pub fn nav_tab(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    shown: Option<&str>,
    count: Option<usize>,
    selected: bool,
    bar_bottom: f32,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let font = FontId::new(type_scale::BODY, theme::medium_family());
    let name = shown.map(|text| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
    });
    let count_text = count.filter(|_| shown.is_some()).map(|count| {
        ui.painter().layout_no_wrap(
            count.to_string(),
            FontId::proportional(type_scale::SMALL),
            Color32::WHITE,
        )
    });
    let icon_width = theme::size::ICON_MEDIUM + 2.0;
    let mut width = 12.0 + icon_width + 12.0;
    if let Some(name) = &name {
        width += 6.0 + name.size().x;
    }
    if let Some(count) = &count_text {
        width += 6.0 + count.size().x + 10.0;
    }
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
    });
    let hovered = response.hovered();
    let t = theme::ease(ui.ctx(), response.id.with("hover"), hovered);
    if t > 0.0 {
        ui.painter().rect_filled(
            rect,
            theme::radius::CONTROL,
            palette.control_hover.gamma_multiply(t),
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::radius::CONTROL,
            palette.focus_stroke(),
            egui::StrokeKind::Inside,
        );
    }
    let on = theme::ease(ui.ctx(), response.id.with("on"), selected);
    if on > 0.0 {
        let line = Rect::from_min_max(
            egui::pos2(rect.left() + 6.0, bar_bottom - 2.0),
            egui::pos2(rect.right() - 6.0, bar_bottom),
        );
        ui.painter()
            .rect_filled(line, theme::radius::NONE, palette.accent.gamma_multiply(on));
    }
    let color = if selected || hovered {
        palette.text_strong
    } else {
        palette.text_secondary
    };
    let mut x = rect.left() + 12.0;
    let (icon_pos, lift) = icon_hover(
        ui,
        response.id,
        egui::pos2(x + icon_width / 2.0, rect.center().y),
        hovered,
        selected,
    );
    ui.painter().text(
        icon_pos,
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(theme::size::ICON_MEDIUM + 1.5 * lift),
        if selected { palette.accent } else { color },
    );
    x += icon_width;
    if let Some(name) = name {
        x += 6.0;
        let at = egui::pos2(x, rect.center().y - name.size().y / 2.0);
        x += name.size().x;
        ui.painter()
            .galley_with_override_text_color(at, name, color);
    }
    if let Some(count) = count_text {
        x += 6.0;
        let pill = Rect::from_min_size(
            egui::pos2(x, rect.center().y - 8.0),
            vec2(count.size().x + 10.0, 16.0),
        );
        ui.painter()
            .rect_filled(pill, theme::radius::CARD, palette.inset);
        ui.painter().galley_with_override_text_color(
            pill.center() - count.size() / 2.0,
            count,
            palette.text_weak,
        );
    }
    response
}

/// The room [`search_field`] adds around its text, left and right together.
pub const SEARCH_FIELD_MARGINS: f32 = 48.0;

/// A text field with a magnifying glass in front and a clear button once
/// something is typed. `width` is the text's; the field is
/// [`SEARCH_FIELD_MARGINS`] wider.
pub fn search_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    search_field_sized(ui, text, hint, width, 0.0)
}

/// [`search_field`] at least `height` tall, to line up with the buttons,
/// menus and switches beside it in a toolbar.
pub fn search_field_sized(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    height: f32,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).color(palette.text_muted))
            .desired_width(width)
            .min_size(vec2(0.0, height))
            .vertical_align(egui::Align::Center)
            .margin(egui::Margin {
                left: 26,
                right: 22,
                top: 4,
                bottom: 4,
            }),
    );
    ui.painter().text(
        response.rect.left_center() + vec2(13.0, 0.0),
        egui::Align2::CENTER_CENTER,
        icons::MAGNIFYING_GLASS,
        FontId::proportional(theme::size::ICON_SMALL),
        palette.text_weak,
    );
    if !text.is_empty() {
        let clear = Rect::from_center_size(
            response.rect.right_center() - vec2(12.0, 0.0),
            vec2(16.0, 16.0),
        );
        let cleared = ui
            .interact(clear, response.id.with("clear"), Sense::click())
            .tip("Clear");
        let color = if cleared.hovered() {
            palette.text_strong
        } else {
            palette.text_weak
        };
        ui.painter().text(
            clear.center(),
            egui::Align2::CENTER_CENTER,
            icons::X,
            FontId::proportional(theme::size::ICON_SMALL),
            color,
        );
        if cleared.clicked() {
            text.clear();
        }
    }
    response
}

/// `text` laid out on at most `rows` lines of `max_width`, ending in "…"
/// if it doesn't fit, for names and paths in fixed-size cards and rows.
pub fn elided(
    ui: &egui::Ui,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
    max_width: f32,
    rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.into(), font, color, max_width);
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: rows,
        break_anywhere: rows == 1,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// A name laid out like [`elided`] on at most `rows` centred lines, but
/// broken between its words, counting the humps of `CamelCase`, `_`, `-`,
/// `.` and digits as word ends: `HumanoidParts` is `Humanoid` over `Parts`,
/// never `HumanoidPar` over `ts`. Only the last line ends in "…", and only
/// a word too long for a line of its own is cut. Draw it with its origin
/// at the middle of where it goes (`halign` is centre).
pub fn elided_name(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
    rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), color)
            .size()
            .x
    };
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut words = name_words(text).into_iter().peekable();
    while let Some(word) = words.next() {
        if lines.len() + 1 >= rows.max(1) {
            // The last line takes the rest, cut with "…" below.
            line.push_str(word);
            continue;
        }
        let joined = format!("{line}{word}");
        if line.is_empty() && width(word) > max_width {
            // Too long for a line of its own: it and the rest go last.
            line = joined;
            line.extend(words.by_ref());
            break;
        }
        if line.is_empty() || width(joined.trim_end()) <= max_width {
            line = joined;
        } else {
            lines.push(std::mem::take(&mut line).trim_end().to_owned());
            line.push_str(word);
        }
    }
    lines.push(line);
    let mut job = egui::text::LayoutJob::simple(lines.join("\n"), font, color, max_width);
    job.halign = egui::Align::Center;
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: rows,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// `text` cut into the pieces [`elided_name`] may break between, each
/// keeping what follows it (a space, `_`, `-` or `.`), so they join back
/// into `text`.
fn name_words(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut words = Vec::new();
    let mut start = 0;
    for k in 1..chars.len() {
        let (at, here) = chars[k];
        let before = chars[k - 1].1;
        let after = chars.get(k + 1).map(|&(_, c)| c);
        let breaks = matches!(before, ' ' | '_' | '-' | '.')
            // lowerUpper, letter→digit and digit→letter.
            || (before.is_lowercase() && here.is_uppercase())
            || (before.is_alphabetic() && here.is_ascii_digit())
            || (before.is_ascii_digit() && here.is_alphabetic())
            // The end of a run of capitals: "HTTPServer" is "HTTP", "Server".
            || (before.is_uppercase()
                && here.is_uppercase()
                && after.is_some_and(char::is_lowercase));
        if breaks && !matches!(here, ' ' | '_' | '-' | '.') {
            words.push(&text[start..at]);
            start = at;
        }
    }
    if start < text.len() {
        words.push(&text[start..]);
    }
    words
}

/// The open/close arrow of a collapsible section: a chevron that turns
/// down as the section opens (egui animates `openness` from 0 to 1). Use
/// with `CollapsingHeader::icon`.
pub fn chevron(ui: &mut egui::Ui, openness: f32, response: &egui::Response) {
    let palette = theme::palette(ui.ctx());
    let color = if response.hovered() {
        palette.text_strong
    } else {
        palette.text_weak
    };
    let center = response.rect.center();
    let angle = openness * std::f32::consts::FRAC_PI_2;
    let rotate = |x: f32, y: f32| {
        let (sin, cos) = angle.sin_cos();
        center + vec2(x * cos - y * sin, x * sin + y * cos)
    };
    let points = vec![rotate(-1.5, -3.5), rotate(2.0, 0.0), rotate(-1.5, 3.5)];
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(1.5_f32, color)));
}

/// A thin line across the available width, in the border colour.
pub fn divider(ui: &mut egui::Ui) {
    let palette = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, palette.border),
    );
}

/// The logo's A (`assets/branding/mark-white-small.png`, white on
/// transparent) in `color`, fitted into `rect`.
pub fn paint_mark(
    painter: &egui::Painter,
    rect: Rect,
    texture: &egui::TextureHandle,
    color: Color32,
) {
    let side = rect.width().min(rect.height());
    let dest = Rect::from_center_size(rect.center(), vec2(side, side));
    painter.image(
        texture.id(),
        dest,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        color,
    );
}

/// The square `rect`'s picture of the mark.
fn mark_square(rect: Rect) -> Rect {
    let side = rect.width().min(rect.height());
    Rect::from_center_size(rect.center(), vec2(side, side))
}

/// The mark cutting in diagonally from its top-left corner, `t` from 0 to 1.
pub fn paint_mark_cut(
    painter: &egui::Painter,
    rect: Rect,
    texture: &egui::TextureHandle,
    color: Color32,
    t: f32,
) {
    if t >= 1.0 {
        paint_mark(painter, rect, texture, color);
        return;
    }
    if t <= 0.0 {
        return;
    }
    // The edge is the line x + y = reach, in the picture's 0 to 1 square.
    let reach = t * 2.0;
    let corners: Vec<(f32, f32)> = if reach <= 1.0 {
        vec![(0.0, 0.0), (reach, 0.0), (0.0, reach)]
    } else {
        vec![
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, reach - 1.0),
            (reach - 1.0, 1.0),
            (0.0, 1.0),
        ]
    };
    let dest = mark_square(rect);
    let mut mesh = egui::Mesh::with_texture(texture.id());
    for (u, v) in &corners {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: dest.min + vec2(u * dest.width(), v * dest.height()),
            uv: egui::pos2(*u, *v),
            color,
        });
    }
    for i in 1..corners.len() as u32 - 1 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(mesh);
}

/// The logo loader: the mark in `base` with a band of `band` crossing it
/// from left to right, `position` from 0 (not arrived) to 1 (gone past).
pub fn paint_mark_sweep(
    painter: &egui::Painter,
    rect: Rect,
    texture: &egui::TextureHandle,
    (base, band): (Color32, Color32),
    position: f32,
) {
    const STRIPS: u32 = 28;
    // The band is 30% of a gradient three times the mark's width, so it is
    // off the mark at both ends. The band leans a little, top ahead.
    let color = |u: f32, lean: f32| {
        let along = (1.0 - position) * 2.0 / 3.0 + (u + lean) / 3.0;
        theme::mix(
            base,
            band,
            (1.0 - (along - 0.5).abs() / 0.15).clamp(0.0, 1.0),
        )
    };
    let dest = mark_square(rect);
    let mut mesh = egui::Mesh::with_texture(texture.id());
    for strip in 0..=STRIPS {
        let u = strip as f32 / STRIPS as f32;
        let x = dest.left() + u * dest.width();
        for (v, y, lean) in [(0.0, dest.top(), 0.09), (1.0, dest.bottom(), -0.09)] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: egui::pos2(x, y),
                uv: egui::pos2(u, v),
                color: color(u, lean),
            });
        }
    }
    for strip in 0..STRIPS {
        let i = strip * 2;
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    painter.add(mesh);
}

/// The mark and the name "Axcenity", in the theme's colours. The mark cuts
/// in (`cut`, 0 to 1) and the name wipes in from the left (`wipe`, 0 to 1).
pub fn wordmark(
    ui: &mut egui::Ui,
    mark: &egui::TextureHandle,
    size: f32,
    cut: f32,
    wipe: f32,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        "Axcenity".to_owned(),
        FontId::new(size, theme::display_family()),
        palette.text_strong,
    );
    let mark_side = size * 1.25;
    let gap = size * 0.5;
    let (rect, response) = ui.allocate_exact_size(
        vec2(
            mark_side + gap + galley.size().x,
            mark_side.max(galley.size().y),
        ),
        Sense::hover(),
    );
    paint_mark_cut(
        ui.painter(),
        Rect::from_min_size(rect.left_top(), vec2(mark_side, mark_side)),
        mark,
        palette.text_strong,
        cut,
    );
    let name_left = rect.left() + mark_side + gap;
    let mut wiped = rect;
    wiped.set_right(name_left + galley.size().x * wipe);
    ui.painter().with_clip_rect(wiped).galley(
        egui::pos2(name_left, rect.center().y - galley.size().y / 2.0),
        galley,
        palette.text_strong,
    );
    response
}

/// How a tool window is sized.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sizing {
    /// Opens at this size (height 0: as tall as its content) and the user
    /// can drag its edges.
    Resizable(egui::Vec2),
    /// As big as its content, for short forms.
    Fit(f32),
    /// Always this size, for windows that lay out their own columns.
    Fixed(egui::Vec2),
}

/// The open tool windows, back to front, each with the frame it was last
/// drawn in: which one Escape closes. egui keeps its own order, but it
/// keeps closed windows in it too.
#[derive(Clone, Default)]
struct ToolWindowStack(Vec<(egui::LayerId, u64)>);

impl ToolWindowStack {
    /// Notes `layer` drawn in `pass`, on top if it's new or `raised` (egui
    /// put it in front, as a click does), or takes it out once it's closed.
    fn raise(&mut self, layer: egui::LayerId, raised: bool, pass: u64, open: bool) {
        let at = self.0.iter().position(|(entry, _)| *entry == layer);
        if !open {
            self.forget(layer);
            return;
        }
        match at {
            Some(at) if !raised => self.0[at].1 = pass,
            Some(at) => {
                self.0.remove(at);
                self.0.push((layer, pass));
            }
            None => self.0.push((layer, pass)),
        }
    }

    fn forget(&mut self, layer: egui::LayerId) {
        self.0.retain(|(entry, _)| *entry != layer);
    }

    /// The front window drawn this frame or the last one (a window closed
    /// by its own code, not through `show`, stops counting after a frame).
    fn top(&self, pass: u64) -> Option<egui::LayerId> {
        self.0
            .iter()
            .rev()
            .find(|(_, drawn)| *drawn + 1 >= pass)
            .map(|(layer, _)| *layer)
    }
}

/// One of the editor's tool windows (Settings, Input, Find in Scripts…),
/// so they all open, look and close the same way: an icon and a title in
/// the heading font, no collapse arrow, centred and kept on the screen the
/// first time, and Escape closes the window on top unless a text field, a
/// menu or a question box wants that Escape. Build with `tool_window`.
#[must_use]
pub struct ToolWindow {
    id: egui::Id,
    title: String,
    sizing: Sizing,
    min_width: Option<f32>,
    /// Where it first opens, by which of its corners or edges, instead
    /// of the screen's middle.
    placed: Option<(egui::Align2, egui::Pos2)>,
}

/// A tool window titled `title` with `icon` in front. Its id comes from the
/// title (as egui's own windows do), so give `id` when the title changes.
pub fn tool_window(icon: &str, title: &str) -> ToolWindow {
    ToolWindow {
        id: egui::Id::new(title),
        title: theme::with_icon(icon, title),
        sizing: Sizing::Resizable(vec2(420.0, 0.0)),
        min_width: None,
        placed: None,
    }
}

impl ToolWindow {
    pub fn id(mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id = egui::Id::new(id);
        self
    }

    /// Opens `size` big (a height of 0 fits the content); the user can
    /// resize it.
    pub fn size(mut self, size: egui::Vec2) -> Self {
        self.sizing = Sizing::Resizable(size);
        self
    }

    /// As big as its content, `width` wide, and not resizable.
    pub fn fit(mut self, width: f32) -> Self {
        self.sizing = Sizing::Fit(width);
        self
    }

    /// Always exactly `size`.
    pub fn fixed(mut self, size: egui::Vec2) -> Self {
        self.sizing = Sizing::Fixed(size);
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    /// Opens the first time with its `pivot` (a corner or edge) at `at`,
    /// for a window that mustn't cover the middle of the screen.
    pub fn placed(mut self, pivot: egui::Align2, at: egui::Pos2) -> Self {
        self.placed = Some((pivot, at));
        self
    }

    /// Shows the window while `open`; the × and Escape clear it. Returns
    /// what `add` returned, if the window was drawn.
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        open: &mut bool,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<R> {
        if !*open {
            let layer = egui::LayerId::new(egui::Order::Middle, self.id);
            ctx.data_mut(|data| {
                data.get_temp_mut_or_default::<ToolWindowStack>(egui::Id::NULL)
                    .forget(layer)
            });
            return None;
        }
        // Asked before drawing: a menu that Escape closes this frame still
        // had it. A text field's focus is already gone (egui drops it on
        // Escape before the frame starts), so that's from last frame.
        let typing = self.id.with("typing");
        let escape_is_taken = ctx.data(|data| data.get_temp(typing).unwrap_or(false))
            || ctx.egui_wants_keyboard_input()
            || ctx.any_popup_open()
            || egui::Popup::is_any_open(ctx)
            || ctx.memory(|memory| memory.top_modal_layer().is_some());
        let screen = ctx.content_rect().shrink(theme::space::XL);
        let clamp = |size: egui::Vec2| size.min(screen.size()).max(vec2(160.0, 0.0));
        let mut window = egui::Window::new(self.title)
            .id(self.id)
            .open(open)
            .collapsible(false)
            .constrain(true)
            .pivot(
                self.placed
                    .map_or(egui::Align2::CENTER_CENTER, |(pivot, _)| pivot),
            )
            .default_pos(self.placed.map_or(screen.center(), |(_, at)| at));
        window = match self.sizing {
            Sizing::Resizable(size) => {
                let size = clamp(size);
                let window = window.resizable(true).default_width(size.x);
                if size.y > 0.0 {
                    window.default_height(size.y)
                } else {
                    window
                }
            }
            Sizing::Fit(width) => window
                .resizable(false)
                .default_width(clamp(vec2(width, 0.0)).x),
            Sizing::Fixed(size) => window.resizable(false).fixed_size(clamp(size)),
        };
        if let Some(width) = self.min_width {
            window = window.min_width(width);
        }
        let layer = egui::LayerId::new(egui::Order::Middle, self.id);
        let shown = window.show(ctx, add);
        let pass = theme::frame_number(ctx);
        let raised = ctx.top_layer_id() == Some(layer);
        let on_top = ctx.data_mut(|data| {
            let stack = data.get_temp_mut_or_default::<ToolWindowStack>(egui::Id::NULL);
            stack.raise(layer, raised, pass, shown.is_some() && *open);
            stack.top(pass) == Some(layer)
        });
        let shown = shown?;
        let typing_now = ctx.egui_wants_keyboard_input();
        ctx.data_mut(|data| data.insert_temp(typing, typing_now));
        if on_top
            && !escape_is_taken
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            *open = false;
        }
        if !*open {
            ctx.data_mut(|data| {
                data.get_temp_mut_or_default::<ToolWindowStack>(egui::Id::NULL)
                    .forget(layer)
            });
        }
        shown.inner
    }
}

/// Collaborate: `who` is editing the document shown, so it's read-only
/// here. Every document tab says it the same way.
pub fn locked_banner(ui: &mut egui::Ui, who: &str) {
    let warning = ui.visuals().warn_fg_color;
    ui.add(
        egui::Label::new(
            egui::RichText::new(theme::with_icon(
                icons::LOCK,
                &format!(
                    "{who} is editing this file. It's read-only here until they save or close it."
                ),
            ))
            .color(warning),
        )
        .wrap(),
    );
}

/// A transparency from 0 to 1 as a 0–100% scrub box, like every other
/// number in the inspector (inspector overhaul: no round-thumb slider).
/// `salt` tells it from the others in the same panel. Returns the new
/// value.
pub fn transparency_slider(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    value: f64,
) -> Option<f64> {
    let mut percent = (value * 100.0).clamp(0.0, 100.0);
    let spec = crate::numeric::Scrub {
        range: [0.0, 100.0],
        unit: "%",
        default: None,
        scale: crate::numeric::Scale::Linear,
    };
    crate::numeric::scrub_with(ui, salt, &mut percent, &spec)
        .changed()
        .then_some((percent / 100.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_break_between_words_and_camel_case_humps() {
        assert_eq!(name_words("HumanoidParts"), ["Humanoid", "Parts"]);
        assert_eq!(name_words("Shirt_CrewTee"), ["Shirt_", "Crew", "Tee"]);
        assert_eq!(
            name_words("HTTPServer2 rock-a"),
            ["HTTP", "Server", "2 ", "rock-", "a"]
        );
        assert_eq!(name_words("plain"), ["plain"]);
        assert!(name_words("").is_empty());
    }

    #[test]
    fn a_long_name_wraps_at_a_hump_not_mid_word() {
        let ctx = crate::theme::test_context();
        frame(&ctx, Vec::new(), |ui| {
            let font = FontId::proportional(11.0);
            let width = ui
                .painter()
                .layout_no_wrap("Humanoid".into(), font.clone(), Color32::WHITE)
                .size()
                .x
                + 4.0;
            let galley = elided_name(ui, "HumanoidParts", font, Color32::WHITE, width, 2);
            assert_eq!(galley.text(), "Humanoid\nParts");
            assert!(!galley.elided);
        });
    }

    /// Paul 2026-12-25: a setting outside Properties gets ↺ after its name
    /// while it differs from how it starts, and one click sets it back.
    #[test]
    fn a_changed_setting_shows_reset_and_a_click_sets_it_back() {
        let ctx = crate::theme::test_context();
        let mut value = 5.0_f32;
        let changed = std::cell::Cell::new(false);
        let draw_and_find = |ctx: &egui::Context, value: &mut f32, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 600.0))),
                events,
                ..Default::default()
            };
            let output = crate::theme::run(ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::Grid::new("form").show(ui, |ui| {
                        let response = number_name_with_reset(ui, "Strength", value, 3.0);
                        changed.set(changed.get() || response.changed());
                        ui.label("box");
                        ui.end_row();
                    });
                });
            });
            fn walk(shape: &egui::Shape, found: &mut Option<Rect>) {
                match shape {
                    egui::Shape::Text(text)
                        if text.galley.text() == icons::ARROW_COUNTER_CLOCKWISE =>
                    {
                        *found = Some(text.galley.rect.translate(text.pos.to_vec2()));
                    }
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                    _ => {}
                }
            }
            let mut found = None;
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut found);
            }
            found
        };
        draw_and_find(&ctx, &mut value, Vec::new());
        let reset = draw_and_find(&ctx, &mut value, Vec::new()).expect("↺ shows while changed");
        let at = reset.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw_and_find(
            &ctx,
            &mut value,
            vec![egui::Event::PointerMoved(at), press(true)],
        );
        draw_and_find(&ctx, &mut value, vec![press(false)]);
        assert_eq!(value, 3.0);
        assert!(changed.get(), "the name's response says it changed");
        draw_and_find(&ctx, &mut value, Vec::new());
        assert!(
            draw_and_find(&ctx, &mut value, Vec::new()).is_none(),
            "no ↺ once it's back to how it starts"
        );
    }

    /// Runs one frame of `draw` in a 400×600 window, with `events`.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, draw: impl FnMut(&mut egui::Ui)) {
        let mut draw = draw;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 600.0))),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| draw(ui));
        });
    }

    /// The showcase's session D shoot found menus ignoring a quick
    /// move-and-click (XTEST moving and clicking at once). egui takes one:
    /// the pointer moving onto an item and clicking it in the same frame
    /// clicks it, as does opening the menu that way.
    #[test]
    fn a_menu_item_moved_onto_and_clicked_in_one_frame_is_clicked() {
        use std::cell::Cell;
        let ctx = crate::theme::test_context();
        let move_and_click = |at: egui::Pos2| {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            vec![egui::Event::PointerMoved(at), button(true), button(false)]
        };
        let (menu, item) = (Cell::new(Rect::NOTHING), Cell::new(Rect::NOTHING));
        let clicked = Cell::new(false);
        let draw = |ui: &mut egui::Ui| {
            let opener = menu_button(ui, None, "File", |ui| {
                let _ = ui.button("Open");
                let save = ui.button("Save");
                item.set(save.rect);
                clicked.set(clicked.get() || save.clicked());
            });
            menu.set(opener.response.rect);
        };
        frame(&ctx, Vec::new(), draw);
        frame(&ctx, move_and_click(menu.get().center()), draw);
        frame(&ctx, Vec::new(), draw);
        assert!(item.get().is_positive(), "the menu opened");
        frame(&ctx, move_and_click(item.get().center()), draw);
        assert!(clicked.get());
    }

    /// V26: hand-drawn rows and swatches reach screen readers with a role,
    /// a label and whether they're selected.
    #[test]
    fn described_rows_and_swatches_have_a_role_and_label() {
        let ctx = crate::theme::test_context();
        ctx.enable_accesskit();
        let mut output = None;
        for _ in 0..2 {
            let input = egui::RawInput::default();
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let (_, row) = ui.allocate_exact_size(vec2(200.0, 24.0), Sense::click());
                    describe(
                        &row,
                        egui::WidgetType::SelectableLabel,
                        Some(true),
                        "Ground, Part",
                    );
                    let mut color = [255, 0, 0];
                    crate::color_palette::edit_srgb(ui, &mut color);
                });
            }));
        }
        let update = output.unwrap().platform_output.accesskit_update.unwrap();
        let nodes: Vec<_> = update.nodes.iter().map(|(_, node)| node).collect();
        let row = nodes
            .iter()
            .find(|node| node.label() == Some("Ground, Part"))
            .expect("the row is labelled");
        // egui passes "selected" on as toggled.
        assert_eq!(row.toggled(), Some(egui::accesskit::Toggled::True));
        assert!(
            nodes
                .iter()
                .any(|node| node.label() == Some("Color #FF0000")),
            "the colour button names its colour"
        );
    }

    /// V25: a control reached with Tab shows its tooltip after the hover
    /// delay, without the pointer; moving the pointer hands back to hover.
    #[test]
    fn a_control_focused_with_tab_shows_its_tooltip() {
        let ctx = crate::theme::test_context();
        let tooltip_open = |ctx: &egui::Context| {
            ctx.memory(|m| {
                m.areas()
                    .visible_layer_ids()
                    .iter()
                    .any(|layer| layer.order == egui::Order::Tooltip)
            })
        };
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let step = |ctx: &egui::Context, time: f64, events: Vec<egui::Event>| -> bool {
            let mut focused = false;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 600.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = crate::theme::run(ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let response = icon_button(ui, icons::GEAR, "Settings", false);
                    focused = response.has_focus();
                });
            });
            focused
        };
        step(&ctx, 0.0, Vec::new());
        step(&ctx, 0.1, vec![tab.clone()]);
        assert!(step(&ctx, 0.2, Vec::new()), "Tab focuses the button");
        assert!(!tooltip_open(&ctx), "not before the delay");
        for n in 0..8 {
            step(&ctx, 0.3 + f64::from(n) * 0.1, Vec::new());
        }
        assert!(tooltip_open(&ctx), "the focused button shows its tooltip");
        // The pointer moves somewhere empty: the keyboard tooltip goes.
        step(
            &ctx,
            1.2,
            vec![egui::Event::PointerMoved(egui::pos2(300.0, 500.0))],
        );
        step(&ctx, 1.3, Vec::new());
        assert!(!tooltip_open(&ctx), "pointer movement closes it");
    }

    fn click(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
        ]
    }

    /// The shared section (design system V19): a remembered one keeps its
    /// state under its id, so the same section folded for one Instance is
    /// folded for the next; a forced one ignores clicks.
    #[test]
    fn a_remembered_section_folds_on_a_click_and_stays_folded() {
        let ctx = theme::test_context();
        let id = egui::Id::new("test section");
        let header = std::cell::Cell::new(Rect::NOTHING);
        let open = std::cell::Cell::new(true);
        let mut draw = |ui: &mut egui::Ui| {
            let top = ui.cursor().top();
            open.set(
                section(icons::GEAR, "Behavior")
                    .id(id)
                    .remember()
                    .show(ui, |ui| {
                        ui.label("inside");
                    }),
            );
            header.set(Rect::from_min_size(
                egui::pos2(ui.max_rect().left(), top + 6.0),
                vec2(200.0, 20.0),
            ));
        };
        frame(&ctx, Vec::new(), &mut draw);
        assert!(open.get(), "open at first");
        for events in click(header.get().center()) {
            frame(&ctx, events, &mut draw);
        }
        frame(&ctx, Vec::new(), &mut draw);
        assert!(!open.get(), "folded by the click");
        assert_eq!(ctx.data(|d| d.get_temp::<bool>(id)), Some(false));
    }

    #[test]
    fn an_empty_state_says_how_to_fill_it_and_its_button_works() {
        let ctx = theme::test_context();
        let clicked = std::cell::Cell::new(false);
        let button_at = std::cell::Cell::new(egui::Pos2::ZERO);
        let mut draw = |ui: &mut egui::Ui| {
            if empty_state(
                ui,
                icons::TAG,
                "No tags",
                "Add one in Properties.",
                Some((icons::PLUS, "Add Tag")),
            ) {
                clicked.set(true);
            }
            // The button is the last thing drawn, just above the cursor.
            button_at.set(egui::pos2(
                ui.max_rect().center().x,
                ui.cursor().top() - 12.0,
            ));
        };
        frame(&ctx, Vec::new(), &mut draw);
        for events in click(button_at.get()) {
            frame(&ctx, events, &mut draw);
        }
        assert!(clicked.get());
    }

    #[test]
    fn a_segmented_control_switches_on_click_and_reports_the_change() {
        let ctx = theme::test_context();
        let options = [(0, None, "One"), (1, None, "Two")];
        // Draws one frame; returns whether it changed and where it started.
        fn frame(
            ctx: &egui::Context,
            value: &mut i32,
            options: &[(i32, Option<&str>, &str)],
            events: Vec<egui::Event>,
        ) -> (bool, egui::Pos2) {
            let mut out = (false, egui::Pos2::ZERO);
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = crate::theme::run(ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let start = ui.cursor().min;
                    out = (segmented(ui, value, options), start);
                });
            });
            out
        }
        let mut value = 0;
        let (changed, start) = frame(&ctx, &mut value, &options, Vec::new());
        assert!(!changed);
        // The second option is right of the first: click well inside it.
        let at = start + vec2(70.0, 12.0);
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let pressed = vec![egui::Event::PointerMoved(at), click(true)];
        assert!(!frame(&ctx, &mut value, &options, pressed).0);
        assert!(frame(&ctx, &mut value, &options, vec![click(false)]).0);
        assert_eq!(value, 1);
    }
}

/// A section that folds (design system V19): a divider, then a header with
/// an icon and the chevron, then its contents while open. Built with
/// [`section`]; the open state is egui's, under the section's id, unless
/// [`Section::remember`] keeps it across every Instance shown.
pub struct Section<'a> {
    icon: &'a str,
    title: &'a str,
    salt: Salt<'a>,
    default_open: bool,
    forced: Option<bool>,
    remember: bool,
    hint: Option<&'a str>,
    /// Drawn at the header's right end, this many points wide (a preset's
    /// dropdown).
    extra: Option<(f32, HeaderExtra<'a>)>,
}

/// What [`Section::header_extra`] draws.
type HeaderExtra<'a> = Box<dyn FnOnce(&mut egui::Ui) + 'a>;

/// What a [`Section`]'s state is kept under: kept as given, so a section
/// moved onto it keeps the id it had.
#[derive(Clone, Copy)]
enum Salt<'a> {
    Text(&'a str),
    Id(egui::Id),
}

/// A [`Section`] headed `icon` and `title`, open at first, kept under its
/// title (where it's drawn).
pub fn section<'a>(icon: &'a str, title: &'a str) -> Section<'a> {
    Section {
        icon,
        title,
        salt: Salt::Text(title),
        default_open: true,
        forced: None,
        remember: false,
        hint: None,
        extra: None,
    }
}

impl<'a> Section<'a> {
    /// Keeps its open state under `salt` instead of its title, so the
    /// header can say more ("Advanced · 2 changed") without forgetting it.
    pub fn id_salt(mut self, salt: &'a str) -> Self {
        self.salt = Salt::Text(salt);
        self
    }

    /// Keeps its open state under `id`, as [`id_salt`](Self::id_salt).
    pub fn id(mut self, id: egui::Id) -> Self {
        self.salt = Salt::Id(id);
        self
    }

    /// Starts folded, or open, until clicked.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Open (or folded) whatever was clicked, such as while filtering.
    pub fn forced(mut self, open: Option<bool>) -> Self {
        self.forced = open;
        self
    }

    /// Keeps the open state in egui's memory under its id alone, so it
    /// stays as it was left from one Instance to the next.
    pub fn remember(mut self) -> Self {
        self.remember = true;
        self
    }

    /// What's in it, on hover over the header.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Draws `extra` at the header's right end, `width` points wide, such
    /// as a preset dropdown (inspector overhaul). A click on it doesn't
    /// fold the section.
    pub fn header_extra(mut self, width: f32, extra: impl FnOnce(&mut egui::Ui) + 'a) -> Self {
        self.extra = Some((width, Box::new(extra)));
        self
    }

    /// Draws it, `contents` inside while open. Returns whether it's open.
    pub fn show(self, ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) -> bool {
        let palette = theme::palette(ui.ctx());
        ui.add_space(4.0);
        divider(ui);
        let header = egui::RichText::new(theme::with_icon(self.icon, self.title))
            .family(theme::medium_family())
            .color(palette.text_secondary);
        let memory = match self.salt {
            Salt::Text(text) => egui::Id::new(text),
            Salt::Id(id) => id,
        };
        let remembered = self.remember.then(|| {
            ui.data(|d| d.get_temp::<bool>(memory))
                .unwrap_or(self.default_open)
        });
        let header = egui::CollapsingHeader::new(header);
        let header = match self.salt {
            Salt::Text(text) => header.id_salt(text),
            Salt::Id(id) => header.id_salt(id),
        };
        let response = header
            .default_open(self.default_open)
            .open(self.forced.or(remembered))
            .icon(chevron)
            .show_unindented(ui, contents);
        let mut open = response.openness > 0.0;
        if let Some(was) = remembered {
            open = was;
            // Drawn as it was this frame; the click shows next frame.
            if response.header_response.clicked() && self.forced.is_none() {
                ui.data_mut(|d| d.insert_temp(memory, !was));
            }
        }
        let header = response.header_response.rect;
        if let Some(hint) = self.hint {
            response.header_response.tip(hint);
        }
        if let Some((width, extra)) = self.extra {
            // The header row runs to the section's right edge, whatever the
            // header's own response covers.
            let right = ui.max_rect().right().min(ui.clip_rect().right() - 2.0);
            let rect = Rect::from_min_max(
                egui::pos2((right - width).max(header.left() + 80.0), header.top()),
                egui::pos2(right, header.bottom()),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            extra(&mut child);
        }
        open
    }
}

/// What a panel shows when there's nothing in it yet (design system V19):
/// an icon, a short title and a sentence on how to get something there,
/// centred, with a button when `action` names one. Returns whether the
/// button was clicked.
pub fn empty_state(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    sentence: &str,
    action: Option<(&'static str, &str)>,
) -> bool {
    let palette = theme::palette(ui.ctx());
    let mut clicked = false;
    ui.add_space(theme::space::L);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(icon).size(22.0).color(palette.text_muted));
        ui.add_space(theme::space::XXS);
        ui.label(
            RichText::new(title)
                .family(theme::medium_family())
                .color(palette.text_secondary),
        );
        ui.add(egui::Label::new(RichText::new(sentence).color(palette.text_weak)).wrap());
        if let Some((icon, label)) = action {
            ui.add_space(theme::space::S);
            clicked = ui
                .add(button(Role::Secondary, Some(icon), label, &palette))
                .clicked();
        }
    });
    clicked
}

/// A choice in a row of filters, such as a category in Assets (design
/// system V19): quiet text, filled while it's picked.
pub fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::new(theme::type_scale::SMALL + 0.5, theme::medium_family()),
        Color32::PLACEHOLDER,
    );
    let size = vec2(galley.size().x + 16.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
    });
    paint_hover(ui, rect, &response, false, theme::radius::CARD);
    if selected {
        ui.painter()
            .rect_filled(rect, rect.height() / 2.0, palette.control_active);
    }
    let color = if selected || response.hovered() {
        palette.text_strong
    } else {
        palette.text_weak
    };
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// What one tooltip card says about a block, a reporter or a graph node
/// (cohesion pass CW4.2): every visual scripting view shows these the same
/// way, through [`info_card`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InfoCard<'a> {
    pub title: &'a str,
    /// What it does.
    pub description: &'a str,
    /// What it's for, as an example; empty for none.
    pub example: &'a str,
    /// Each input's name and what it takes.
    pub inputs: &'a [(String, String)],
    /// What it gives back, for a value.
    pub output: Option<&'a str>,
    /// How to use it here, such as "Drag it onto the canvas."; empty for none.
    pub how: &'a str,
}

/// The widest an [`info_card`] grows.
pub const INFO_CARD_WIDTH: f32 = 340.0;

/// Draws `card` in a tooltip (or anywhere): the title, what it does, its
/// inputs and output, an example and how to use it here. Callers add
/// anything after it, such as the Lua it becomes.
pub fn info_card(ui: &mut egui::Ui, card: &InfoCard) {
    let palette = crate::theme::palette(ui.ctx());
    ui.set_max_width(INFO_CARD_WIDTH);
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.label(
        RichText::new(card.title)
            .strong()
            .size(crate::theme::type_scale::BODY)
            .color(palette.text_strong),
    );
    if !card.description.is_empty() {
        ui.label(card.description);
    }
    let small = |text: String| RichText::new(text).size(crate::theme::type_scale::SMALL);
    if !card.inputs.is_empty() {
        ui.label(small("Inputs".to_owned()).color(palette.text_weak).strong());
        for (name, what) in card.inputs {
            ui.label(small(format!("{name}: {what}")));
        }
    }
    if let Some(output) = card.output {
        ui.label(small(format!("Gives {output}")).color(palette.text_weak));
    }
    if !card.example.is_empty() {
        ui.label(small(format!("For example: {}", card.example)).italics());
    }
    if !card.how.is_empty() {
        ui.label(small(card.how.to_owned()).color(palette.text_weak));
    }
}

/// An on/off switch (the inspector overhaul, Paul 2026-12-24): a pill in
/// the accent colour with its knob at the right when on, a quiet inset with
/// its knob at the left when off. A click or Space flips `on`; the
/// response is `changed()` when it did. In place of a bare checkbox.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let height = (ui.spacing().interact_size.y - 4.0).clamp(12.0, 16.0);
    let size = vec2(height * 1.8, height);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, "")
    });
    if ui.is_rect_visible(rect) {
        let palette = theme::palette(ui.ctx());
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let hovered = response.hovered() || response.has_focus();
        let track = if *on {
            palette.accent
        } else if hovered {
            palette.control_hover
        } else {
            palette.control
        };
        let radius = rect.height() / 2.0;
        let painter = ui.painter();
        painter.rect(
            rect,
            radius,
            track,
            egui::Stroke::new(1.0, if *on { palette.accent } else { palette.border }),
            egui::StrokeKind::Inside,
        );
        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let knob = if *on {
            palette.on_accent
        } else {
            palette.text_secondary
        };
        painter.circle_filled(
            egui::pos2(knob_x, rect.center().y),
            radius - 3.0,
            if ui.is_enabled() {
                knob
            } else {
                knob.gamma_multiply(0.5)
            },
        );
    }
    response
}

#[cfg(test)]
mod toggle_tests {
    use super::*;

    /// A click on the switch flips it and says it changed; drawing it again
    /// changes nothing.
    #[test]
    fn a_click_flips_the_switch() {
        let ctx = theme::test_context();
        let mut on = false;
        let rect = std::cell::Cell::new(Rect::NOTHING);
        let frame = |events: Vec<egui::Event>, on: &mut bool| {
            let mut changed = false;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(200.0, 100.0))),
                events,
                ..Default::default()
            };
            theme::run(&ctx, input, |ui| {
                let response = toggle(ui, on);
                rect.set(response.rect);
                changed = response.changed();
            });
            changed
        };
        assert!(!frame(Vec::new(), &mut on));
        let at = rect.get().center();
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at), click(true)], &mut on);
        assert!(frame(vec![click(false)], &mut on));
        assert!(on);
        assert!(!frame(Vec::new(), &mut on));
        assert!(on);
    }
}

#[cfg(test)]
mod button_tests {
    use super::*;

    /// Every kind of button the editor draws, by name.
    fn kinds() -> Vec<(&'static str, Box<dyn Fn(&mut egui::Ui) -> egui::Response>)> {
        let palette = |ui: &egui::Ui| theme::palette(ui.ctx());
        vec![
            ("plain", Box::new(|ui| ui.button("Clear"))),
            (
                "selectable, off",
                Box::new(|ui| ui.add(egui::Button::selectable(false, "Demolish"))),
            ),
            (
                "selectable, on",
                Box::new(|ui| ui.add(egui::Button::selectable(true, "Existing"))),
            ),
            (
                "selectable label",
                Box::new(|ui| ui.selectable_label(false, "New")),
            ),
            ("small", Box::new(|ui| ui.small_button("Small"))),
            (
                "frameless",
                Box::new(|ui| ui.add(egui::Button::new("Ghost").frame(false))),
            ),
            (
                "menu choice",
                Box::new(|ui| ui.add(menu_choice(false, "Choice"))),
            ),
            (
                "secondary",
                Box::new(move |ui| {
                    ui.add(button(Role::Secondary, None, "Secondary", &palette(ui)))
                }),
            ),
            (
                "primary",
                Box::new(move |ui| ui.add(button(Role::Primary, None, "Primary", &palette(ui)))),
            ),
            (
                "ghost",
                Box::new(move |ui| ui.add(button(Role::Ghost, None, "Ghost", &palette(ui)))),
            ),
            (
                "icon",
                Box::new(|ui| icon_button(ui, icons::GEAR_SIX, "Settings", false)),
            ),
            ("chip", Box::new(|ui| chip(ui, "Chip", false))),
        ]
    }

    /// A button keeps its size whether the pointer is away, over it or
    /// pressing it: one that grew on hover made a row that just fit wrap
    /// under the pointer and unwrap again (Paul's Phases window,
    /// 2026-12-25; egui's idle frameless buttons dropped their outline's
    /// room, `vendor/README.md`).
    #[test]
    fn no_button_changes_size_when_hovered_or_pressed() {
        for high_contrast in [false, true] {
            for (name, draw) in kinds() {
                let ctx = theme::test_context();
                if high_contrast {
                    // Increase contrast thickens a pressed button's ring.
                    theme::apply(
                        &ctx,
                        &theme::Appearance {
                            increase_contrast: true,
                            ..Default::default()
                        },
                    );
                }
                let rect = std::cell::Cell::new(Rect::NOTHING);
                let frame = |events: Vec<egui::Event>| {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(300.0, 100.0),
                        )),
                        events,
                        ..Default::default()
                    };
                    theme::run(&ctx, input, |ui| {
                        ui.add_space(20.0);
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            rect.set(draw(ui).rect);
                        });
                    });
                    rect.get()
                };
                frame(Vec::new());
                let idle = frame(Vec::new());
                let at = idle.center();
                frame(vec![egui::Event::PointerMoved(at)]);
                let hovered = frame(Vec::new());
                let press = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                frame(vec![press(true)]);
                let pressed = frame(Vec::new());
                frame(vec![press(false), egui::Event::PointerGone]);
                let after = frame(Vec::new());
                let contrast = if high_contrast { ", high contrast" } else { "" };
                assert_eq!(hovered, idle, "{name}{contrast}: hovered");
                assert_eq!(pressed, idle, "{name}{contrast}: pressed");
                assert_eq!(after, idle, "{name}{contrast}: after");
            }
        }
    }
}
