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
