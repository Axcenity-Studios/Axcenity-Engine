//! Captions on screen: the words of what the player hears
//! (`core::sound::captions`), one box a line at the bottom middle, the
//! nearest sound's first, over the hotbar and clear of the touch controls.
//! Text scale makes them bigger; higher contrast draws them as all text is.

use axcenity_render::{TextAlign, UiDrawItem, UiRectangle, UiText, VerticalAlign};

use crate::hud_look as look;

/// Pixels from the screen's bottom to the lowest caption's: clear of the
/// hotbar (16 pixels up, 64 high) with room between.
const BOTTOM: f32 = 104.0;
/// Text size, points, before text scale.
const FONT_SIZE: f32 = 22.0;
/// Space inside each box and between boxes, pixels.
const PAD: [f32; 2] = [14.0, 6.0];
const GAP: f32 = 6.0;
/// The widest a caption is, as a share of the screen and in pixels.
const MOST_SHARE: f32 = 0.6;
const MOST_WIDE: f32 = 960.0;

/// Whether two boxes (left, top, width, height) overlap.
fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Draw items for `lines` (nearest first) on a `width` × `height` screen,
/// text `scale` times its size, kept clear of the boxes in `avoid` (the
/// touch controls shown): moved up above any they'd cover.
pub fn caption_items(
    lines: &[String],
    scale: f32,
    avoid: &[[f32; 4]],
    width: u32,
    height: u32,
) -> Vec<UiDrawItem> {
    let mut out = Vec::new();
    if lines.is_empty() || width == 0 || height == 0 {
        return out;
    }
    let (width, height) = (width as f32, height as f32);
    let font = FONT_SIZE * scale.max(0.1);
    let line_height = font * 1.3;
    let most = (width * MOST_SHARE)
        .min(MOST_WIDE * scale.max(1.0))
        .min(width - 16.0);
    // Each box's size: its text in lines as wide as fit (about half a
    // point a character, at most `most`).
    let boxes: Vec<[f32; 2]> = lines
        .iter()
        .map(|line| {
            let natural = line.chars().count() as f32 * font * 0.52;
            let inner = natural.min(most - PAD[0] * 2.0).max(font);
            let rows = (natural / inner).ceil().max(1.0);
            [inner + PAD[0] * 2.0, rows * line_height + PAD[1] * 2.0]
        })
        .collect();
    let total = boxes.iter().map(|b| b[1]).sum::<f32>() + GAP * (boxes.len() - 1) as f32;
    let widest = boxes.iter().map(|b| b[0]).fold(0.0, f32::max);
    // The whole stack, its bottom BOTTOM up, raised over what it'd cover.
    let mut top = height - BOTTOM - total;
    for _ in 0..avoid.len() + 1 {
        let stack = [(width - widest) * 0.5, top, widest, total];
        match avoid
            .iter()
            .filter(|a| overlaps(stack, **a))
            .map(|a| a[1])
            .reduce(f32::min)
        {
            Some(above) => top = above - GAP - total,
            None => break,
        }
    }
    let top = top.max(8.0);
    let mut y = top;
    for (line, size) in lines.iter().zip(&boxes) {
        let x = (width - size[0]) * 0.5;
        out.push(UiDrawItem::Rectangle(UiRectangle {
            position: [x, y],
            size: *size,
            color: [0.0, 0.0, 0.0, 0.72],
            color_end: [0.0, 0.0, 0.0, 0.72],
            border_radius: look::RADIUS * 0.6,
            ..Default::default()
        }));
        out.push(UiDrawItem::Text(UiText {
            position: [x + PAD[0], y + PAD[1]],
            size: [size[0] - PAD[0] * 2.0, size[1] - PAD[1] * 2.0],
            text: line.clone(),
            font_size: font,
            font_family: look::FONT.to_owned(),
            color: [1.0, 1.0, 1.0, 1.0],
            align: TextAlign::Center,
            vertical_align: VerticalAlign::Middle,
            weight: 500,
            line_height: Some(line_height),
            wrap: true,
            ..UiText::default()
        }));
        y += size[1] + GAP;
    }
    out
}

#[cfg(test)]
#[path = "captions_tests.rs"]
mod tests;
