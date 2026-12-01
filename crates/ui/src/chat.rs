//! The default chat window (Phase 67): the last few messages at the
//! bottom left of the screen, each "Name: text" (a system message has no
//! name), and, while the player types after pressing `/`, an input bar
//! under them with the line being typed (a placeholder before anything is).
//!
//! It's styled like the leaderboard: `TextChatService` rules style the
//! window (`background-color`, `color`, `font-size`, `padding`, `border`,
//! `border-radius`, `width`, `gap` above the input bar, and `margin-left`
//! and `margin-bottom` from the screen's edges), `TextChatService::key` the
//! names and `TextChatService::input` the input bar (`height` too). What the
//! CSS leaves out comes from the HUD's look (`hud_look`). With
//! `TextChatService.ChatEnabled` off it isn't drawn.

use super::*;
use crate::hud_look as look;
use crate::prompt::{text_item, text_width};
use crate::style::{PseudoElement, resolve_part_styles};
use crate::widget::{paint_part, px, with_defaults};

/// The window shows this many of the newest messages.
pub const CHAT_SHOWN: usize = 8;

fn pixels(styles: &ResolvedStyles, name: &str, default: f32) -> f32 {
    css_length_property(styles, name)
        .unwrap_or(default)
        .max(0.0)
}

/// Whether `TextChatService.ChatEnabled` is on.
pub fn chat_enabled(world: &World) -> bool {
    world
        .get(world.text_chat_service())
        .and_then(|service| service.property("ChatEnabled"))
        .and_then(Value::as_bool)
        != Some(false)
}

/// The draw items for the chat window in a `width` × `height` view, over
/// the rest of the UI: `lines` (who said each, `None` for a system
/// message, and what), the newest last, and `typing`, the line being typed
/// while the chat is open. Nothing while `ChatEnabled` is off, or with no
/// messages and the chat closed.
pub fn chat_items(
    world: &World,
    lines: &[(Option<String>, String)],
    typing: Option<&str>,
    stylesheets: &[Stylesheet],
    width: u32,
    height: u32,
) -> Vec<UiDrawItem> {
    let mut out = Vec::new();
    if !chat_enabled(world) || (lines.is_empty() && typing.is_none()) || width == 0 || height == 0 {
        return out;
    }
    let service = world.text_chat_service();
    let scale = world.ui_settings().text_scale as f32;
    let pseudo = PseudoClasses::default();
    let window_styles = with_defaults(
        resolve_styles(world, service, stylesheets, pseudo),
        &[
            ("background-color", look::SURFACE.to_owned()),
            ("color", look::TEXT.to_owned()),
            ("border", look::EDGE.to_owned()),
            ("border-radius", px(look::RADIUS)),
            ("font-family", look::FONT.to_owned()),
        ],
    );
    let name_styles = with_defaults(
        resolve_part_styles(world, service, stylesheets, pseudo, PseudoElement::Key),
        &[
            ("font-weight", "700".to_owned()),
            ("color", look::ACCENT_TEXT.to_owned()),
            ("font-family", look::FONT.to_owned()),
        ],
    );
    let opacity = css_number(&window_styles, "opacity")
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let padding = box_pixels(&window_styles, [8.0, 12.0, 8.0, 12.0]);
    let font_size = pixels(&window_styles, "font-size", 14.0).max(1.0) * scale;
    let left = pixels(&window_styles, "margin-left", 16.0);
    let mut bottom = height as f32 - pixels(&window_styles, "margin-bottom", 16.0);
    let window_width = pixels(&window_styles, "width", 380.0)
        .min(width as f32 - left * 2.0)
        .max(0.0);
    let line_height = font_size * 1.5;

    // The input bar, at the bottom while the player types.
    if let Some(typing) = typing {
        let input_styles = with_defaults(
            resolve_part_styles(world, service, stylesheets, pseudo, PseudoElement::Input),
            &[
                ("background-color", look::FIELD.to_owned()),
                ("color", "#ffffff".to_owned()),
                ("border", look::ACCENT_EDGE.to_owned()),
                ("border-radius", px(look::RADIUS)),
                ("font-family", look::FONT.to_owned()),
            ],
        );
        let input_padding = box_pixels(&input_styles, [0.0, 12.0, 0.0, 12.0]);
        let bar_height = pixels(&input_styles, "height", line_height + 14.0).max(1.0);
        let bar = UiRect {
            x: left,
            y: bottom - bar_height,
            width: window_width,
            height: bar_height,
        };
        paint_part(bar, &input_styles, opacity, &mut out);
        bottom = bar.y - pixels(&window_styles, "gap", 8.0);
        let inner = UiRect {
            x: bar.x + input_padding[3],
            y: bar.y + input_padding[0],
            width: (bar.width - input_padding[1] - input_padding[3]).max(0.0),
            height: (bar.height - input_padding[0] - input_padding[2]).max(0.0),
        };
        out.extend(input_text(typing, inner, font_size, &input_styles, opacity));
    }

    let shown = &lines[lines.len().saturating_sub(CHAT_SHOWN)..];
    if shown.is_empty() {
        return out;
    }
    let inner_height = shown.len() as f32 * line_height;
    let rect = UiRect {
        x: left,
        y: bottom - inner_height - padding[0] - padding[2],
        width: window_width,
        height: inner_height + padding[0] + padding[2],
    };
    paint_part(rect, &window_styles, opacity, &mut out);
    let inner_width = (rect.width - padding[1] - padding[3]).max(0.0);
    let x = rect.x + padding[3];
    let mut y = rect.y + padding[0];
    for (from, text) in shown {
        let mut at = x;
        if let Some(from) = from {
            let name = format!("{from}:");
            let name_width = text_width(&name, font_size) * 0.92 + font_size * 0.3;
            out.push(text_item(
                name,
                UiRect {
                    x: at,
                    y,
                    width: name_width.min(inner_width),
                    height: line_height,
                },
                font_size,
                &name_styles,
                opacity,
                TextAlign::Left,
            ));
            at += name_width;
        }
        out.push(text_item(
            text.clone(),
            UiRect {
                x: at,
                y,
                width: (x + inner_width - at).max(0.0),
                height: line_height,
            },
            font_size,
            &window_styles,
            opacity,
            TextAlign::Left,
        ));
        y += line_height;
    }
    out
}

/// What the input bar shows: the line being typed with a caret, its end
/// when it's too long to fit, or, before anything's typed, a placeholder
/// and how to send.
fn input_text(
    typing: &str,
    inner: UiRect,
    font_size: f32,
    styles: &ResolvedStyles,
    opacity: f32,
) -> Vec<UiDrawItem> {
    if typing.is_empty() {
        let quiet = |color: &str| {
            let mut quiet = styles.clone();
            quiet.values.insert("color".to_owned(), color.to_owned());
            quiet
        };
        let hint_size = (font_size * 0.85).max(1.0);
        let hint = "Enter to send";
        let hint_width = text_width(hint, hint_size).min(inner.width * 0.5);
        return vec![
            text_item(
                PLACEHOLDER.to_owned(),
                UiRect {
                    width: (inner.width - hint_width).max(0.0),
                    ..inner
                },
                font_size,
                &quiet(look::MUTED),
                opacity,
                TextAlign::Left,
            ),
            text_item(
                hint.to_owned(),
                UiRect {
                    x: inner.x + inner.width - hint_width,
                    width: hint_width,
                    ..inner
                },
                hint_size,
                &quiet(look::WEAK),
                opacity,
                TextAlign::Right,
            ),
        ];
    }
    // Keep the end of a long line in view, as a text field does.
    let fits = (inner.width / (font_size * 0.6)).floor().max(1.0) as usize;
    let line = format!("{typing}|");
    let count = line.chars().count();
    let line = if count > fits {
        line.chars().skip(count - fits).collect()
    } else {
        line
    };
    vec![text_item(
        line,
        inner,
        font_size,
        styles,
        opacity,
        TextAlign::Left,
    )]
}

/// What the input bar shows before anything's typed.
pub const PLACEHOLDER: &str = "Say something...";

/// A box property's four sides (`padding`) in pixels, or `default`.
fn box_pixels(styles: &ResolvedStyles, default: [f32; 4]) -> [f32; 4] {
    css_box_values(styles, "padding").map_or(default, |sides| {
        sides.map(|side| match side {
            taffy::LengthPercentage::Length(pixels) => pixels.max(0.0),
            taffy::LengthPercentage::Percent(_) => 0.0,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(items: &[UiDrawItem]) -> Vec<String> {
        items
            .iter()
            .filter_map(|item| match item {
                UiDrawItem::Text(text) => Some(text.text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_chat_window_shows_the_newest_messages_and_the_line_being_typed() {
        let world = World::new();
        let lines: Vec<(Option<String>, String)> = (1..=10)
            .map(|n| (Some(format!("Player{n}")), format!("message {n}")))
            .chain([(None, "Welcome".to_owned())])
            .collect();
        let items = chat_items(&world, &lines, Some("hel"), &[], 800, 600);
        let shown = texts(&items);
        assert!(
            !shown.contains(&"message 3".to_owned()),
            "only the newest: {shown:?}"
        );
        assert!(shown.contains(&"Player10:".to_owned()), "{shown:?}");
        assert!(shown.contains(&"message 10".to_owned()));
        assert!(
            shown.contains(&"Welcome".to_owned()),
            "a system message has no name"
        );
        assert_eq!(
            shown.first().map(String::as_str),
            Some("hel|"),
            "the input bar comes first, under the window"
        );
        // Nothing to show while it's closed and empty, or turned off.
        assert!(chat_items(&world, &[], None, &[], 800, 600).is_empty());
        let mut off = World::new();
        off.set_property(off.text_chat_service(), "ChatEnabled", Value::Bool(false))
            .unwrap();
        assert!(chat_items(&off, &lines, Some("hel"), &[], 800, 600).is_empty());
    }

    #[test]
    fn the_chat_window_is_styled_by_text_chat_service_rules() {
        let world = World::new();
        let (sheet, warnings) = parse_stylesheet(
            "ui.css",
            "TextChatService { background-color: #102030; font-size: 20px; } \
             TextChatService::key { color: #ff0000; }",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        let lines = [(Some("Player".to_owned()), "hi".to_owned())];
        let items = chat_items(&world, &lines, None, &[sheet], 800, 600);
        let name = items.iter().find_map(|item| match item {
            UiDrawItem::Text(text) if text.text == "Player:" => Some(text),
            _ => None,
        });
        let name = name.expect("the name is drawn");
        assert_eq!(name.font_size, 20.0);
        assert!(
            (name.color[0] - 1.0).abs() < 1e-3 && name.color[1] < 1e-3,
            "{:?}",
            name.color
        );
    }

    #[test]
    fn the_input_bar_shows_a_placeholder_then_the_end_of_a_long_line() {
        let world = World::new();
        let empty = texts(&chat_items(&world, &[], Some(""), &[], 800, 600));
        assert_eq!(
            empty,
            [PLACEHOLDER, "Enter to send"],
            "only the bar, no window"
        );
        let long = "a".repeat(200) + "end";
        let shown = texts(&chat_items(&world, &[], Some(&long), &[], 800, 600));
        let line = &shown[0];
        assert!(line.ends_with("end|") && line.len() < long.len(), "{line}");
    }

    #[test]
    fn the_input_bar_is_styled_by_its_own_rule() {
        let world = World::new();
        let (sheet, warnings) = parse_stylesheet(
            "ui.css",
            "TextChatService::input { background-color: #00ff00; height: 50px; }",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        let items = chat_items(&world, &[], Some("hi"), &[sheet], 800, 600);
        let bar = items.iter().find_map(|item| match item {
            UiDrawItem::Rectangle(rect) => Some(rect),
            _ => None,
        });
        let bar = bar.expect("the bar is painted");
        assert_eq!(bar.size[1], 50.0);
        assert_eq!(bar.position[1], 600.0 - 16.0 - 50.0);
        assert!(
            bar.color[1] > 0.99 && bar.color[0] < 0.01,
            "{:?}",
            bar.color
        );
    }
}
