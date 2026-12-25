//! The toolbar's look, a quiet ribbon: icon
//! buttons with their name underneath, in groups with a small caption
//! ("Tools", "Parts"). When the density is compact, buttons are icons only
//! (their name is in the tooltip) and groups have no caption. Most buttons
//! show a small coloured picture of what they make or do
//! ([`RibbonButton::picture`], drawn in `app/ribbon_pictures`) instead of
//! a font icon.

use eframe::egui::{self, Color32, FontFamily, FontId};

use crate::theme::{self, Density, type_scale};
use crate::widgets::Tip;

/// How tall a ribbon button is, in points, for each density.
pub fn button_height(density: Density) -> f32 {
    match density {
        Density::Comfortable => 52.0,
        Density::Compact => 28.0,
    }
}

/// The room a button's picture is drawn in, in points, for each density:
/// over the name when comfortable, the whole button when compact.
pub fn picture_size(density: Density) -> egui::Vec2 {
    match density {
        Density::Comfortable => egui::vec2(34.0, 28.0),
        Density::Compact => egui::vec2(22.0, 20.0),
    }
}

/// Draws a button's picture into the rect it's given.
pub type Picture<'a> = Box<dyn FnOnce(&egui::Painter, egui::Rect) + 'a>;
const MIN_BUTTON_WIDTH: f32 = 40.0;
const ICON_SIZE: f32 = theme::size::ICON_LARGE;
const CAPTION_HEIGHT: f32 = 13.0;
const CAPTION_BELOW: f32 = 3.0;

/// An icon with its name under it. Use it with `ui.add` or
/// `ui.add_enabled`, which greys it out and still shows the disabled hover text.
pub struct RibbonButton<'a> {
    icon: &'a str,
    label: &'a str,
    selected: bool,
    color: Option<Color32>,
    family: FontFamily,
    dropdown: bool,
    picture: Option<Picture<'a>>,
    /// A switch (a panel shown) rather than a picked tool.
    switch: bool,
}

impl<'a> RibbonButton<'a> {
    pub fn new(icon: &'a str, label: &'a str) -> Self {
        Self {
            icon,
            label,
            selected: false,
            color: None,
            family: FontFamily::Proportional,
            dropdown: false,
            picture: None,
            switch: false,
        }
    }

    /// Shows its selection quietly, as a switch that's on (a panel that's
    /// open), not as the solid tile of the tool that's picked.
    pub fn switch(mut self) -> Self {
        self.switch = true;
        self
    }

    /// A picture in place of the icon: `draw` fills the rect it gets
    /// ([`picture_size`]) with a drawing of what the button makes or does.
    /// The icon is still what the tab editor and menus show.
    pub fn picture(mut self, draw: impl FnOnce(&egui::Painter, egui::Rect) + 'a) -> Self {
        self.picture = Some(Box::new(draw));
        self
    }

    /// Drawn with `picture` when there is one; otherwise as it was.
    pub fn picture_if(mut self, picture: Option<Picture<'a>>) -> Self {
        if picture.is_some() {
            self.picture = picture;
        }
        self
    }

    /// Highlighted with the accent, like the tool that's picked.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The icon's colour, for buttons whose colour means something (Play's
    /// green, Stop's red). Others stay neutral.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Draws the icon from this font family, such as [`crate::theme::filled`].
    pub fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }

    /// Marked with a small caret, for a button that opens a menu.
    pub fn dropdown(mut self) -> Self {
        self.dropdown = true;
        self
    }
}

/// How wide a button is with a name `label_width` wide.
fn width_for(density: Density, label_width: f32, picture: bool) -> f32 {
    if density == Density::Compact {
        return button_height(density);
    }
    let picture = if picture {
        picture_size(density).x + 4.0
    } else {
        0.0
    };
    (label_width + 6.0).max(MIN_BUTTON_WIDTH).max(picture)
}

/// How wide a [`RibbonButton`] named `label` is, with or without a
/// picture and a dropdown caret, before it's drawn: for a group fitting
/// its buttons into the room it has ([`room`]).
pub fn button_width(ui: &egui::Ui, label: &str, picture: bool, dropdown: bool) -> f32 {
    let caption = if dropdown {
        format!("{label} {}", theme::icons::CARET_DOWN)
    } else {
        label.to_string()
    };
    let width = ui
        .painter()
        .layout_no_wrap(
            caption,
            FontId::proportional(type_scale::CAPTION),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    width_for(theme::density(ui.ctx()), width, picture)
}

// `Widget` is egui's trait for things `ui.add` can draw. Implementing it is
// what lets `ui.add_enabled(false, RibbonButton::new(..))` work.
impl egui::Widget for RibbonButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let density = theme::density(ui.ctx());
        let palette = theme::palette(ui.ctx());
        let compact = density == Density::Compact;
        let caption = if self.dropdown && !compact {
            format!("{} {}", self.label, theme::icons::CARET_DOWN)
        } else {
            self.label.to_string()
        };
        let label = ui.painter().layout_no_wrap(
            caption,
            FontId::proportional(type_scale::CAPTION),
            // Replaced by the real colour when it's painted.
            Color32::PLACEHOLDER,
        );
        let height = button_height(density);
        let width = width_for(density, label.size().x, self.picture.is_some());
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        // For screen readers.
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                self.selected,
                self.label,
            )
        });

        if ui.is_rect_visible(rect) {
            let enabled = ui.is_enabled();
            let hovered = response.hovered() && enabled;
            let painter = ui.painter();
            let hover = theme::ease(ui.ctx(), response.id.with("hover"), hovered);
            // A picked tool with a picture is a solid accent tile, as its
            // picture is metal that reads on it.
            let tile = self.selected && self.picture.is_some() && !self.switch;
            let fill = if tile {
                theme::mix(palette.accent_solid, palette.app_bg, 0.3)
            } else if self.selected {
                palette.accent_soft
            } else if response.is_pointer_button_down_on() {
                palette.control_active
            } else {
                palette.control_hover.gamma_multiply(hover)
            };
            painter.rect_filled(rect, theme::radius::CONTROL, fill);
            if tile {
                painter.rect_stroke(
                    rect,
                    theme::radius::CONTROL,
                    egui::Stroke::new(1.0_f32, palette.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if response.has_focus() {
                painter.rect_stroke(
                    rect,
                    theme::radius::CONTROL,
                    egui::Stroke::new(1.0_f32, palette.accent),
                    egui::StrokeKind::Inside,
                );
            }
            let text_color = if !enabled {
                palette.text_muted
            } else if tile {
                palette.on_accent
            } else if self.selected {
                palette.accent_text
            } else if hovered {
                palette.text_strong
            } else {
                ink(&palette, palette.text_secondary)
            };
            let icon_color = match self.color {
                Some(color) if enabled => ink(&palette, color),
                Some(color) => color.gamma_multiply(0.4),
                None if self.selected => palette.accent,
                None => text_color,
            };
            let icon_center = if compact {
                rect.center()
            } else {
                let room = picture_size(density);
                egui::pos2(rect.center().x, rect.top() + 2.0 + room.y / 2.0)
            };
            match self.picture {
                Some(draw) => {
                    let mut painter = painter.clone();
                    // Greyed out, but still clear what it is: a disabled ui
                    // already fades everything to about half, which left
                    // the metal too dim on the dark ribbon, so set it.
                    if !enabled {
                        painter.set_opacity(0.6);
                    }
                    draw(
                        &painter,
                        egui::Rect::from_center_size(icon_center, picture_size(density)),
                    );
                }
                None => {
                    painter.text(
                        icon_center,
                        egui::Align2::CENTER_CENTER,
                        self.icon,
                        FontId::new(ICON_SIZE, self.family),
                        icon_color,
                    );
                }
            }
            if compact && self.dropdown {
                painter.text(
                    rect.right_bottom() - egui::vec2(3.0, 2.0),
                    egui::Align2::RIGHT_BOTTOM,
                    theme::icons::CARET_DOWN,
                    FontId::proportional(theme::size::ICON_TINY),
                    text_color,
                );
            }
            if !compact {
                let at = egui::pos2(
                    rect.center().x - label.size().x / 2.0,
                    rect.bottom() - 4.0 - label.size().y,
                );
                painter.galley(at, label, text_color);
            }
        }
        if compact {
            // The name is only in the tooltip, so say it there first.
            response.tip(self.label)
        } else {
            response
        }
    }
}

/// A tick box with a small picture and its name beside it, as the
/// Snapping group's switches are: a click on any of the three flips it.
pub fn picture_switch(
    ui: &mut egui::Ui,
    on: &mut bool,
    label: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    let size = match theme::density(ui.ctx()) {
        Density::Comfortable => egui::vec2(18.0, 16.0),
        Density::Compact => egui::vec2(18.0, 16.0),
    };
    ui.horizontal(|ui| {
        // Close together, so the box reads as this name's.
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().icon_spacing = 0.0;
        let mut response = ui.checkbox(on, "");
        let (rect, picture) = ui.allocate_exact_size(size, egui::Sense::click());
        if ui.is_rect_visible(rect) {
            draw(&ui.painter_at(rect.expand(1.0)), rect);
        }
        let name = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
        if picture.clicked() || name.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response | picture | name
    })
    .inner
}

/// A button with a small picture inside it before its name, the picture
/// sized like [`picture_switch`]'s, for a button among the switches and in
/// the tool panels. The picture is part of the button: it lights up and
/// takes the click with the name.
pub fn picture_button(
    ui: &mut egui::Ui,
    label: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    picture_control(ui, None, label, draw)
}

/// A choice in a tool panel's row: a picture of what it does and its name
/// in one selectable label, lit as one piece when `selected`.
pub fn picture_choice(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    picture_control(ui, Some(selected), label, draw)
}

/// [`picture_button`] (`selected` `None`: always framed, as a button) or
/// [`picture_choice`] (framed only when picked or under the mouse, as a
/// selectable label).
fn picture_control(
    ui: &mut egui::Ui,
    selected: Option<bool>,
    label: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    let picture = egui::vec2(18.0, 16.0);
    let gap = 3.0;
    let padding = ui.spacing().button_padding;
    let galley = egui::WidgetText::from(label).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let size = egui::vec2(
        padding.x * 2.0 + picture.x + gap + galley.size().x,
        (padding.y * 2.0 + galley.size().y.max(picture.y)).max(ui.spacing().interact_size.y),
    );
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| match selected {
        Some(on) => {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, on, label)
        }
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label),
    });
    if response.clicked() {
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let (visuals, framed, fill) = match selected {
            Some(on) => {
                let visuals = ui.style().interact_selectable(&response, on);
                let framed = on
                    || response.hovered()
                    || response.has_focus()
                    || response.is_pointer_button_down_on();
                (visuals, framed, visuals.bg_fill)
            }
            None => {
                let visuals = *ui.style().interact(&response);
                (visuals, true, visuals.weak_bg_fill)
            }
        };
        let painter = ui.painter();
        if framed {
            painter.rect(
                rect.expand(visuals.expansion),
                visuals.corner_radius,
                fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            );
        }
        let at = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + padding.x, rect.center().y - picture.y / 2.0),
            picture,
        );
        draw(&ui.painter_at(at.expand(1.0)), at);
        let text = egui::pos2(at.max.x + gap, rect.center().y - galley.size().y / 2.0);
        painter.galley(text, galley, visuals.text_color());
    }
    response
}

/// A tool panel's heading: the tool's ribbon picture, then its name in
/// the heading type, then `note` faintly beside it.
pub fn picture_heading(
    ui: &mut egui::Ui,
    title: &str,
    note: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect),
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 16.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            draw(&ui.painter_at(rect.expand(1.0)), rect);
        }
        ui.label(
            egui::RichText::new(title)
                .family(theme::heading_family())
                .color(theme::palette(ui.ctx()).text_strong),
        );
        ui.weak(note);
    });
}

/// A small button with a coloured icon and its name beside it, for the
/// Play, Run and Stop pinned at the right of the ribbon's tab row. Greyed
/// out by `ui.add_enabled` like [`RibbonButton`].
pub struct PinnedButton<'a> {
    icon: &'a str,
    label: &'a str,
    color: Color32,
}

impl<'a> PinnedButton<'a> {
    pub fn new(icon: &'a str, label: &'a str, color: Color32) -> Self {
        Self { icon, label, color }
    }
}

impl egui::Widget for PinnedButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let palette = theme::palette(ui.ctx());
        let compact = theme::density(ui.ctx()) == Density::Compact;
        let icon = ui.painter().layout_no_wrap(
            self.icon.to_owned(),
            FontId::new(theme::size::ICON_MEDIUM, theme::filled()),
            Color32::PLACEHOLDER,
        );
        let label = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            FontId::new(type_scale::BODY, theme::medium_family()),
            Color32::PLACEHOLDER,
        );
        // Match the primary ribbon navigation tabs (26pt tall, BODY medium
        // label, 8pt horizontal padding). Compact shows the icon only.
        let width = if compact {
            26.0
        } else {
            icon.size().x + 5.0 + label.size().x + 16.0
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), self.label)
        });
        if ui.is_rect_visible(rect) {
            let enabled = ui.is_enabled();
            let hover = theme::ease(
                ui.ctx(),
                response.id.with("hover"),
                response.hovered() && enabled,
            );
            let fill = if response.is_pointer_button_down_on() && enabled {
                palette.control_active
            } else {
                palette.control_hover.gamma_multiply(hover)
            };
            let painter = ui.painter();
            painter.rect_filled(rect, theme::radius::CONTROL, fill);
            if response.has_focus() {
                painter.rect_stroke(
                    rect,
                    theme::radius::CONTROL,
                    egui::Stroke::new(1.0_f32, palette.accent),
                    egui::StrokeKind::Inside,
                );
            }
            let (icon_color, text_color) = if enabled {
                let text = theme::mix(palette.text_weak, palette.text_strong, hover);
                (ink(&palette, self.color), text)
            } else {
                (self.color.gamma_multiply(0.35), palette.text_muted)
            };
            if compact {
                painter.galley(rect.center() - icon.size() / 2.0, icon, icon_color);
            } else {
                let left = rect.left() + 8.0;
                let middle = rect.center().y - 1.0;
                let icon_width = icon.size().x;
                painter.galley(
                    egui::pos2(left, middle - icon.size().y / 2.0),
                    icon,
                    icon_color,
                );
                painter.galley(
                    egui::pos2(left + icon_width + 5.0, middle - label.size().y / 2.0),
                    label,
                    text_color,
                );
            }
        }
        if compact {
            response.tip(self.label)
        } else {
            response
        }
    }
}

/// Where the height of the tallest ribbon tab seen is kept, per density:
/// every tab keeps it, so the panels under the ribbon don't jump when tabs
/// change.
pub fn tallest_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::new(("ribbon tallest", format!("{:?}", theme::density(ctx))))
}

/// Where [`separately`] notes which ribbon is being drawn.
fn scope_id() -> egui::Id {
    egui::Id::new("ribbon row scope")
}

/// Draws `add` as a ribbon of its own (the tab editor's preview): its
/// groups' rows line up among themselves, and neither change the real
/// ribbon's row heights nor take theirs.
pub fn separately<R>(
    ui: &mut egui::Ui,
    scope: egui::Id,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let before = ui.data(|data| data.get_temp::<egui::Id>(scope_id()));
    ui.data_mut(|data| data.insert_temp(scope_id(), scope));
    let result = add(ui);
    ui.data_mut(|data| match before {
        Some(before) => {
            data.insert_temp(scope_id(), before);
        }
        None => data.remove::<egui::Id>(scope_id()),
    });
    result
}

/// The tallest ribbon row drawn: in the frame before (which this frame's
/// groups grow to) and so far in this one.
#[derive(Clone, Copy, Default)]
struct RowHeights {
    frame: u64,
    last: f32,
    this: f32,
}

/// A group of ribbon buttons (or other controls) with `caption` centred
/// under them, or no caption when the density is compact. Every group's row
/// is as tall as the tallest one (Snapping's two rows of switches, say), so
/// all captions sit on one line at the bottom of the ribbon.
pub fn group(ui: &mut egui::Ui, caption: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    group_tinted(ui, caption, None, add_contents);
}

/// [`group`], with a short bar of a category colour under the caption
/// (cohesion pass CW2.2).
pub fn group_tinted(
    ui: &mut egui::Ui,
    caption: &str,
    hue: Option<theme::Hue>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let density = theme::density(ui.ctx());
    let palette = theme::palette(ui.ctx());
    let scope = ui.data(|data| data.get_temp::<egui::Id>(scope_id()));
    let id = egui::Id::new(("ribbon row heights", density as u8, scope));
    let frame = theme::frame_number(ui.ctx());
    let mut heights = ui.data(|data| data.get_temp::<RowHeights>(id).unwrap_or_default());
    if heights.frame != frame {
        heights = RowHeights {
            frame,
            last: heights.this,
            this: 0.0,
        };
    }
    let row_height = button_height(density).max(heights.last);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // The row at its own height (a minimum would feed back: a grid of
        // fields grows with the room it's given), then the space down to
        // the tallest row, so every caption sits on the same line.
        let row = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                add_contents(ui);
            })
            .response;
        // Measured by where the cursor is, which is what the caption follows.
        let used = ui.cursor().top() - ui.min_rect().top();
        heights.this = heights.this.max(used);
        ui.data_mut(|data| data.insert_temp(id, heights));
        ui.add_space((row_height - used).max(0.0));
        if density == Density::Compact {
            return;
        }
        // A little room under the caption, so it reads apart from the
        // ribbon's bottom edge.
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(row.rect.width(), CAPTION_HEIGHT + CAPTION_BELOW),
            egui::Sense::hover(),
        );
        let rect = rect.with_max_y(rect.max.y - CAPTION_BELOW);
        // Under the part of the group that shows: a group the ribbon has
        // scrolled half out of sight keeps its caption under what's left.
        let center_x = caption_x(rect.x_range(), ui.clip_rect().x_range());
        // The body text colour, so the captions read at a glance at 100 %;
        // the group's colour is only the short bar under it.
        ui.painter().text(
            egui::pos2(center_x, rect.center().y),
            egui::Align2::CENTER_CENTER,
            caption,
            FontId::proportional(type_scale::CAPTION),
            ink(&palette, palette.text),
        );
        if let Some(hue) = hue {
            // A short bar of the group's colour under its caption.
            let bar = egui::Rect::from_center_size(
                egui::pos2(center_x, rect.bottom() - 0.5),
                egui::vec2(14.0, 2.0),
            );
            ui.painter().rect_filled(
                bar,
                theme::radius::NONE,
                hue.ink(&palette).gamma_multiply(0.8),
            );
        }
    });
}

fn room_id() -> egui::Id {
    egui::Id::new("ribbon group room")
}

/// Tells the group about to be drawn how much room it has, in points,
/// when the ribbon is short of room, so it puts the buttons that don't fit
/// behind a More button ([`room`], [`more_button`]); `None` when it has
/// all it needs.
pub fn set_room(ui: &egui::Ui, room: Option<f32>) {
    ui.data_mut(|data| data.insert_temp(room_id(), room));
}

/// How much room the group being drawn has, when the ribbon is short of
/// it ([`set_room`]).
pub fn room(ui: &egui::Ui) -> Option<f32> {
    ui.data(|data| data.get_temp::<Option<f32>>(room_id()).flatten())
}

/// A group's More button: a chevron that opens `add_contents`, the
/// group's lesser buttons, in a menu under it.
pub fn more_button(ui: &mut egui::Ui, hidden: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let response = ui
        .add(RibbonButton::new(theme::icons::DOTS_THREE, axcenity_locale::tr("More")).dropdown())
        .tip(format!("More tools: {hidden}."));
    egui::Popup::menu(&response).show(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add_contents(ui);
        });
    });
}

/// Where a group's caption is centred: under the middle of the group, or,
/// when the ribbon is scrolled so only part of it shows (`visible`), under
/// the middle of that part.
fn caption_x(group: egui::Rangef, visible: egui::Rangef) -> f32 {
    let shown = group.intersection(visible);
    if shown.span() > 0.0 {
        shown.center()
    } else {
        group.center()
    }
}

/// A ribbon icon's or caption's colour, darkened by a fifth in the light
/// theme: the thin-stroke icons and small captions are delicate on a light
/// background and read as clearly as in the dark theme this way.
fn ink(palette: &theme::Palette, color: egui::Color32) -> egui::Color32 {
    if palette.dark {
        color
    } else {
        theme::mix(color, egui::Color32::BLACK, 0.2)
    }
}

#[cfg(test)]
mod caption_tests {
    use super::caption_x;
    use eframe::egui::Rangef;

    /// A group scrolled half out of the ribbon keeps its caption under the
    /// part that shows (Paul 2026-12-24: Measure on Build had none).
    #[test]
    fn a_caption_follows_the_part_of_its_group_that_shows() {
        let group = Rangef::new(1800.0, 2200.0);
        assert_eq!(caption_x(group, Rangef::new(0.0, 4000.0)), 2000.0);
        assert_eq!(caption_x(group, Rangef::new(0.0, 1920.0)), 1860.0);
        assert_eq!(caption_x(group, Rangef::new(0.0, 1000.0)), 2000.0);
    }
}
