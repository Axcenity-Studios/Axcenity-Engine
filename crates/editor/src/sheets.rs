//! Drawing sheets: a page of lines, filled shapes and text measured in
//! millimetres on the paper, written out as PDF ([`pdf`]) or SVG
//! ([`svg`]). A floor plan's printed drawing is laid out onto one by
//! `app/plan_print.rs` (`docs/editor/floor-plans.md`, Printing a
//! drawing). Nothing here knows about worlds or egui.
//!
//! The page's origin is its top left corner and y runs down the page, as
//! the Floor Plan panel's drawing does on screen; the writers turn that
//! into each format's own way up.

use axcenity_render::glam::Vec2;

pub(crate) mod font;
pub(crate) mod pdf;
pub(crate) mod svg;

#[cfg(test)]
mod tests;

/// Line widths in millimetres by what a line shows, so every sheet
/// reads the same way: heavy for what's cut through and the sheet's
/// frame, medium for what's seen beyond the cut, fine for dimensions,
/// leaders, hidden lines and hatching.
pub(crate) mod pen {
    /// Walls and slabs where they're cut, a section's cut line.
    pub(crate) const CUT: f32 = 0.6;
    /// The sheet's border and the title block's outline.
    pub(crate) const BORDER: f32 = 0.5;
    /// Edges seen beyond the cut: door leaves, stairs, railings, an
    /// elevation's outlines.
    pub(crate) const SEEN: f32 = 0.3;
    /// Lighter edges seen beyond: a window's glass, a tag's outline,
    /// table rules.
    pub(crate) const SEEN_LIGHT: f32 = 0.25;
    /// Dimension lines, leaders, hidden lines (dashed), door swings,
    /// level lines.
    pub(crate) const FINE: f32 = 0.15;
    /// Extension lines and hatching, the lightest drawn.
    pub(crate) const FINEST: f32 = 0.13;
}

/// The smallest text on a sheet, in millimetres: smaller won't read
/// once printed or copied.
pub(crate) const MIN_TEXT: f32 = 2.5;

/// Millimetres kept clear round text when lines behind it are broken:
/// a line running along the text (a dimension line under its figure)
/// keeps a hair's gap, a line crossing it (a section or leader line) a
/// clear 1.5 mm, as the rulebook's extension gaps.
const TEXT_CLEAR: f32 = 0.6;
const CROSSING_CLEAR: f32 = 1.5;

/// One sheet of paper and what's drawn on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Page {
    /// Width and height, in millimetres.
    pub size: Vec2,
    /// Drawn in order: later items cover earlier ones.
    pub items: Vec<Item>,
}

/// Something drawn on a page. Greys run from 0 (black) to 1 (white).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    /// A filled shape.
    Fill {
        points: Vec<Vec2>,
        grey: f32,
    },
    /// A line through `points`, `width` millimetres wide, dashed `dash`
    /// (on, off) when set.
    Stroke {
        points: Vec<Vec2>,
        closed: bool,
        width: f32,
        grey: f32,
        dash: Option<[f32; 2]>,
    },
    Text(Text),
}

/// A line of text standing on its baseline at `at`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Text {
    pub at: Vec2,
    pub text: String,
    /// The font's size in millimetres (an em).
    pub size: f32,
    pub align: Align,
    /// Turned about `at`, in radians, clockwise on the page.
    pub angle: f32,
    pub bold: bool,
    pub grey: f32,
}

/// Which end of a line of text stands at its point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    Left,
    Centre,
    Right,
}

impl Page {
    /// An empty page `width` by `height` millimetres.
    pub(crate) fn new(width: f32, height: f32) -> Page {
        Page {
            size: Vec2::new(width, height),
            items: Vec::new(),
        }
    }

    pub(crate) fn fill(&mut self, points: Vec<Vec2>, grey: f32) {
        if points.len() >= 3 {
            self.items.push(Item::Fill { points, grey });
        }
    }

    /// A solid line from `a` to `b`.
    pub(crate) fn line(&mut self, a: Vec2, b: Vec2, width: f32, grey: f32) {
        self.polyline(vec![a, b], false, width, grey, None);
    }

    pub(crate) fn polyline(
        &mut self,
        points: Vec<Vec2>,
        closed: bool,
        width: f32,
        grey: f32,
        dash: Option<[f32; 2]>,
    ) {
        if points.len() >= 2 {
            self.items.push(Item::Stroke {
                points,
                closed,
                width,
                grey,
                dash,
            });
        }
    }

    /// A rectangle's outline from `low` (top left) to `high`.
    pub(crate) fn frame(&mut self, low: Vec2, high: Vec2, width: f32) {
        self.polyline(rectangle(low, high), true, width, 0.0, None);
    }

    /// Black text, unturned.
    pub(crate) fn text(&mut self, at: Vec2, text: impl Into<String>, size: f32, align: Align) {
        self.push_text(Text {
            at,
            text: text.into(),
            size,
            align,
            angle: 0.0,
            bold: false,
            grey: 0.0,
        });
    }

    /// Black bold text, unturned.
    pub(crate) fn bold(&mut self, at: Vec2, text: impl Into<String>, size: f32, align: Align) {
        self.push_text(Text {
            at,
            text: text.into(),
            size,
            align,
            angle: 0.0,
            bold: true,
            grey: 0.0,
        });
    }

    pub(crate) fn push_text(&mut self, text: Text) {
        if !text.text.trim().is_empty() {
            self.items.push(Item::Text(text));
        }
    }

    /// Breaks every open line where it runs behind text, keeping
    /// [`TEXT_CLEAR`] or [`CROSSING_CLEAR`] round each line of text, as drafting masks
    /// dimension, section and leader lines under their labels. Closed
    /// outlines (walls, tags, frames) stay whole. Call it once the page
    /// is drawn.
    pub(crate) fn break_lines_behind_text(&mut self) {
        let boxes: Vec<TextBox> = self
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text(text) => Some(TextBox::of(text)),
                _ => None,
            })
            .collect();
        if boxes.is_empty() {
            return;
        }
        let items = std::mem::take(&mut self.items);
        for item in items {
            let Item::Stroke {
                points,
                closed: false,
                width,
                grey,
                dash,
            } = item
            else {
                self.items.push(item);
                continue;
            };
            let mut run: Vec<Vec2> = vec![points[0]];
            let flush = |run: &mut Vec<Vec2>, items: &mut Vec<Item>| {
                if run.len() >= 2 {
                    items.push(Item::Stroke {
                        points: std::mem::take(run),
                        closed: false,
                        width,
                        grey,
                        dash,
                    });
                }
                run.clear();
            };
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                // The parts of a..b behind text, as fractions along it.
                let mut hidden: Vec<(f32, f32)> =
                    boxes.iter().filter_map(|t| t.covers(a, b)).collect();
                hidden.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut at = 0.0;
                for (from, to) in hidden {
                    if to <= at {
                        continue;
                    }
                    if from > at {
                        if run.is_empty() {
                            run.push(a.lerp(b, at));
                        }
                        run.push(a.lerp(b, from));
                    }
                    flush(&mut run, &mut self.items);
                    at = to;
                }
                if at < 1.0 {
                    if run.is_empty() {
                        run.push(a.lerp(b, at));
                    }
                    run.push(b);
                }
            }
            flush(&mut run, &mut self.items);
        }
    }

    /// Every point drawn and every text's corners, for checks.
    #[cfg(test)]
    pub(crate) fn extent(&self) -> Option<(Vec2, Vec2)> {
        let mut points: Vec<Vec2> = Vec::new();
        for item in &self.items {
            match item {
                Item::Fill { points: p, .. } | Item::Stroke { points: p, .. } => {
                    points.extend(p.iter().copied());
                }
                Item::Text(t) => {
                    let width = font::width(&t.text, t.size, t.bold);
                    let start = match t.align {
                        Align::Left => 0.0,
                        Align::Centre => -width / 2.0,
                        Align::Right => -width,
                    };
                    let (sin, cos) = t.angle.sin_cos();
                    let along = Vec2::new(cos, sin);
                    let up = Vec2::new(sin, -cos) * t.size * 0.75;
                    let a = t.at + along * start;
                    let b = t.at + along * (start + width);
                    points.extend([a, b, a + up, b + up]);
                }
            }
        }
        let first = *points.first()?;
        Some(
            points
                .iter()
                .fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p))),
        )
    }
}

/// The space a line of text takes, with room round it: from its
/// baseline's start, along it and up.
struct TextBox {
    start: Vec2,
    along: Vec2,
    up: Vec2,
    length: f32,
    /// Below the baseline (negative) to above it.
    low: f32,
    high: f32,
}

impl TextBox {
    fn of(t: &Text) -> TextBox {
        let width = font::width(&t.text, t.size, t.bold);
        let start = match t.align {
            Align::Left => 0.0,
            Align::Centre => -width / 2.0,
            Align::Right => -width,
        };
        let (sin, cos) = t.angle.sin_cos();
        let along = Vec2::new(cos, sin);
        let up = Vec2::new(sin, -cos);
        TextBox {
            start: t.at + along * start,
            along,
            up,
            length: width,
            low: -t.size * 0.22,
            high: t.size * 0.74,
        }
    }

    /// The part of the line `a`..`b` inside the box and the clear round
    /// it, as fractions along it (Liang-Barsky clipping in the box's own
    /// frame).
    fn covers(&self, a: Vec2, b: Vec2) -> Option<(f32, f32)> {
        let local = |p: Vec2| {
            let d = p - self.start;
            Vec2::new(d.dot(self.along), d.dot(self.up))
        };
        let (p, q) = (local(a), local(b));
        let d = q - p;
        let crossing = d.length() > 1e-6 && (d.x / d.length()).abs() < 0.9;
        let clear = if crossing {
            CROSSING_CLEAR
        } else {
            TEXT_CLEAR
        };
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for (delta, low, high, at) in [
            (d.x, -clear, self.length + clear, p.x),
            (d.y, self.low - clear, self.high + clear, p.y),
        ] {
            if delta.abs() < 1e-9 {
                if at < low || at > high {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((low - at) / delta, (high - at) / delta);
            let (t0, t1) = if t0 < t1 { (t0, t1) } else { (t1, t0) };
            from = from.max(t0);
            to = to.min(t1);
            if from >= to {
                return None;
            }
        }
        Some((from, to))
    }
}

/// The four corners of the box from `low` to `high`.
pub(crate) fn rectangle(low: Vec2, high: Vec2) -> Vec<Vec2> {
    vec![
        low,
        Vec2::new(high.x, low.y),
        high,
        Vec2::new(low.x, high.y),
    ]
}

/// A paper size, always laid landscape.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub(crate) enum Paper {
    A4,
    #[default]
    A3,
    A2,
    A1,
    Letter,
    Tabloid,
    ArchD,
}

impl Paper {
    pub(crate) const ALL: [Paper; 7] = [
        Paper::A4,
        Paper::A3,
        Paper::A2,
        Paper::A1,
        Paper::Letter,
        Paper::Tabloid,
        Paper::ArchD,
    ];

    /// Width and height laid landscape, in millimetres.
    pub(crate) fn size(self) -> Vec2 {
        let (long, short) = match self {
            Paper::A4 => (297.0, 210.0),
            Paper::A3 => (420.0, 297.0),
            Paper::A2 => (594.0, 420.0),
            Paper::A1 => (841.0, 594.0),
            Paper::Letter => (279.4, 215.9),
            Paper::Tabloid => (431.8, 279.4),
            Paper::ArchD => (914.4, 609.6),
        };
        Vec2::new(long, short)
    }

    /// Its name on a menu and in a title block.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
            Paper::A1 => "A1",
            Paper::Letter => "Letter",
            Paper::Tabloid => "Tabloid (11 × 17 in)",
            Paper::ArchD => "Arch D (24 × 36 in)",
        }
    }
}
