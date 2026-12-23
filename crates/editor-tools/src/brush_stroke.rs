//! Brush strokes on the view: where a stroke's dabs go, shared by the
//! brushes that paint or sculpt by dragging the mouse.
//!
//! A [`BrushStroke`] turns the mouse's path into dabs, each with the way
//! the stroke was going there (for a stamp that follows it) and a turn,
//! size and strength of its own (Spray's scatter). How depends on its
//! [`StrokeStyle`]:
//!
//! - **Freehand**: a dab each spacing along the path.
//! - **Spray**: the same, each dab scattered round the path at random,
//!   turned at random, and a little smaller and weaker.
//! - **Drag a stamp**: one dab where the press was, as big as the drag is
//!   long and turned the way it goes, put on when the button comes up.
//! - **Line**: dabs along a straight line from the press to the release.
//!
//! **Steady** (Freehand and Spray) keeps the brush on a string behind the
//! mouse: it moves only when the mouse is further from it than the
//! string's length, so shaky hands draw smooth lines.
//!
//! Everything is in points on the view; the caller turns a dab into a
//! dab on the surface. The scatter is seeded, so a stroke made twice
//! gives the same dabs.

use axcenity_locale::tr_key;
use eframe::egui::{Pos2, Vec2};

/// How a stroke lays its dabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeKind {
    #[default]
    Freehand,
    Spray,
    Drag,
    Line,
}

impl StrokeKind {
    pub const ALL: [StrokeKind; 4] = [
        StrokeKind::Freehand,
        StrokeKind::Spray,
        StrokeKind::Drag,
        StrokeKind::Line,
    ];

    /// Its name (English: draw it with `tr`).
    pub fn label(self) -> &'static str {
        match self {
            StrokeKind::Freehand => tr_key("Freehand"),
            StrokeKind::Spray => tr_key("Spray"),
            StrokeKind::Drag => tr_key("Drag a stamp"),
            StrokeKind::Line => tr_key("Line"),
        }
    }

    /// What it does, for its hover (English: draw it with `tr`).
    pub fn tip(self) -> &'static str {
        match self {
            StrokeKind::Freehand => tr_key("Dabs follow the mouse as you drag"),
            StrokeKind::Spray => {
                tr_key("Dabs scatter round the mouse, each turned and sized a little differently")
            }
            StrokeKind::Drag => {
                tr_key("Press where the stamp goes, drag to size and turn it, let go to put it on")
            }
            StrokeKind::Line => {
                tr_key("Press at one end, let go at the other: a straight line of dabs")
            }
        }
    }

    /// True if the stroke puts its dabs on only when the button comes up.
    pub fn on_release(self) -> bool {
        matches!(self, StrokeKind::Drag | StrokeKind::Line)
    }
}

/// A stroke's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeStyle {
    pub kind: StrokeKind,
    /// Freehand and Spray: the brush trails the mouse on a string.
    pub steady: bool,
    /// The string's length, in points.
    pub steady_length: f32,
    /// Spray: how far from the path dabs may land, as a share of the
    /// radius (0 to 2).
    pub scatter: f32,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            kind: StrokeKind::Freehand,
            steady: false,
            steady_length: 40.0,
            scatter: 0.6,
        }
    }
}

/// One dab of a stroke, on the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeDab {
    pub at: Pos2,
    /// The way the stroke goes here, in radians anticlockwise from the
    /// view's right (0 before it has moved).
    pub heading: f32,
    /// A random turn of this dab's own, in radians (0 to a full turn).
    pub spin: f32,
    /// Times the brush's radius.
    pub size: f32,
    /// Times the brush's strength.
    pub strength: f32,
}

/// What to draw for the stroke under way, besides the brush's circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrokeGuide {
    /// Nothing more.
    None,
    /// Steady's string, from the brush to the mouse.
    String { brush: Pos2, mouse: Pos2 },
    /// The line a Line stroke will lay.
    Line { from: Pos2, to: Pos2 },
    /// Where a dragged stamp will go: its middle, radius and turn
    /// (radians anticlockwise; 0 points right).
    Stamp {
        center: Pos2,
        radius: f32,
        heading: f32,
    },
}

/// A stroke under way.
#[derive(Clone, Debug)]
pub struct BrushStroke {
    style: StrokeStyle,
    /// Where the button went down.
    start: Pos2,
    /// Where the mouse is.
    mouse: Pos2,
    /// Where the brush is (behind the mouse with Steady).
    brush: Pos2,
    /// How far the brush has gone since the last dab.
    travelled: f32,
    heading: f32,
    seed: u64,
}

impl BrushStroke {
    /// A stroke starting at `at` with a brush `radius` points across, and
    /// the dabs it puts on there (Freehand and Spray put the first one on
    /// at once).
    pub fn begin(style: StrokeStyle, at: Pos2, radius: f32) -> (BrushStroke, Vec<StrokeDab>) {
        let mut stroke = BrushStroke {
            style,
            start: at,
            mouse: at,
            brush: at,
            travelled: 0.0,
            heading: 0.0,
            seed: 0x9e37_79b9_7f4a_7c15 ^ ((at.x.to_bits() as u64) << 32 | at.y.to_bits() as u64),
        };
        let dabs = if style.kind.on_release() {
            Vec::new()
        } else {
            vec![stroke.dab_at(at, 0.0, radius)]
        };
        (stroke, dabs)
    }

    pub fn style(&self) -> StrokeStyle {
        self.style
    }

    /// Where the brush is: behind the mouse with Steady, else on it.
    pub fn brush(&self) -> Pos2 {
        self.brush
    }

    /// The mouse moved to `at`: the dabs the brush lays on the way, one
    /// each `step` points (spacing times radius, at least 1), for a brush
    /// `radius` points across.
    pub fn move_to(&mut self, at: Pos2, step: f32, radius: f32) -> Vec<StrokeDab> {
        self.mouse = at;
        if self.style.kind.on_release() {
            let along = at - self.start;
            if along.length() > 0.5 {
                self.heading = heading_of(along);
            }
            return Vec::new();
        }
        let target = if self.style.steady {
            let from = at - self.brush;
            let length = self.style.steady_length.max(0.0);
            let reach = from.length();
            if reach <= length {
                return Vec::new();
            }
            self.brush + from * ((reach - length) / reach)
        } else {
            at
        };
        self.lay_to(target, step, radius)
    }

    /// The button came up: Drag's stamp or Line's dabs (`radius` is the
    /// brush's, in points; Drag's size is the drag's length over it).
    pub fn finish(&mut self, step: f32, radius: f32) -> Vec<StrokeDab> {
        match self.style.kind {
            StrokeKind::Drag => {
                let along = self.mouse - self.start;
                let length = along.length();
                // A click with no drag stamps at the brush's own size.
                let size = if length < 2.0 {
                    1.0
                } else {
                    length / radius.max(1.0)
                };
                let heading = if length < 2.0 { 0.0 } else { heading_of(along) };
                vec![StrokeDab {
                    at: self.start,
                    heading,
                    spin: self.random() * std::f32::consts::TAU,
                    size,
                    strength: 1.0,
                }]
            }
            StrokeKind::Line => {
                let along = self.mouse - self.start;
                let heading = heading_of(along);
                let length = along.length();
                let step = step.max(1.0);
                let count = (length / step).floor() as usize;
                (0..=count)
                    .map(|k| {
                        let t = if length > 0.0 {
                            k as f32 * step / length
                        } else {
                            0.0
                        };
                        let at = self.start + along * t;
                        StrokeDab {
                            at,
                            heading,
                            spin: self.random() * std::f32::consts::TAU,
                            size: 1.0,
                            strength: 1.0,
                        }
                    })
                    .collect()
            }
            StrokeKind::Freehand | StrokeKind::Spray => Vec::new(),
        }
    }

    /// What to draw for the stroke now (`radius` is the brush's, in
    /// points).
    pub fn guide(&self, radius: f32) -> StrokeGuide {
        match self.style.kind {
            StrokeKind::Drag => {
                let length = (self.mouse - self.start).length();
                StrokeGuide::Stamp {
                    center: self.start,
                    radius: if length < 2.0 { radius } else { length },
                    heading: self.heading,
                }
            }
            StrokeKind::Line => StrokeGuide::Line {
                from: self.start,
                to: self.mouse,
            },
            _ if self.style.steady => StrokeGuide::String {
                brush: self.brush,
                mouse: self.mouse,
            },
            _ => StrokeGuide::None,
        }
    }

    /// Dabs from the brush toward `target`, one each `step`.
    fn lay_to(&mut self, target: Pos2, step: f32, radius: f32) -> Vec<StrokeDab> {
        let step = step.max(1.0);
        let from = self.brush;
        let along = target - from;
        let distance = along.length();
        if distance <= 0.0 {
            return Vec::new();
        }
        self.heading = heading_of(along);
        let mut dabs = Vec::new();
        let mut at = step - self.travelled;
        while at <= distance {
            let point = from + along * (at / distance);
            let heading = self.heading;
            dabs.push(self.dab_at(point, heading, radius));
            at += step;
        }
        self.travelled = (self.travelled + distance) % step;
        self.brush = target;
        dabs
    }

    /// A dab at `at` going `heading`, scattered for Spray (up to its
    /// scatter times `radius` away).
    fn dab_at(&mut self, at: Pos2, heading: f32, radius: f32) -> StrokeDab {
        let spin = self.random() * std::f32::consts::TAU;
        if self.style.kind != StrokeKind::Spray {
            return StrokeDab {
                at,
                heading,
                spin,
                size: 1.0,
                strength: 1.0,
            };
        }
        // Anywhere in a disc round the path, evenly.
        let (angle, reach) = (self.random() * std::f32::consts::TAU, self.random().sqrt());
        let scatter = self.style.scatter.clamp(0.0, 2.0);
        StrokeDab {
            at: at + Vec2::angled(angle) * (reach * scatter * radius),
            heading,
            spin,
            size: 0.6 + 0.4 * self.random(),
            strength: 0.5 + 0.5 * self.random(),
        }
    }

    /// The next of the stroke's random numbers, 0 to 1 (SplitMix64).
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The way `along` goes, in radians anticlockwise from the view's right
/// (the view's y runs down).
fn heading_of(along: Vec2) -> f32 {
    (-along.y).atan2(along.x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;
    use std::f32::consts::FRAC_PI_2;

    fn style(kind: StrokeKind) -> StrokeStyle {
        StrokeStyle {
            kind,
            ..StrokeStyle::default()
        }
    }

    #[test]
    fn freehand_lays_a_dab_each_step_along_the_way() {
        let (mut stroke, first) =
            BrushStroke::begin(style(StrokeKind::Freehand), pos2(0.0, 0.0), 10.0);
        assert_eq!(first.len(), 1);
        let dabs = stroke.move_to(pos2(50.0, 0.0), 10.0, 10.0);
        let xs: Vec<f32> = dabs.iter().map(|d| d.at.x.round()).collect();
        assert_eq!(xs, vec![10.0, 20.0, 30.0, 40.0, 50.0]);
        // Rightward is heading 0; the stamp's random turn varies.
        assert!(dabs.iter().all(|d| d.heading.abs() < 1e-5 && d.size == 1.0));
        // A short move carries over to the next.
        assert!(stroke.move_to(pos2(55.0, 0.0), 10.0, 10.0).is_empty());
        let next = stroke.move_to(pos2(61.0, 0.0), 10.0, 10.0);
        assert!((next[0].at.x - 60.0).abs() < 1e-3);
        assert!(stroke.finish(10.0, 10.0).is_empty());
    }

    #[test]
    fn going_up_the_view_heads_a_quarter_turn() {
        let (mut stroke, _) =
            BrushStroke::begin(style(StrokeKind::Freehand), pos2(0.0, 100.0), 10.0);
        let dabs = stroke.move_to(pos2(0.0, 50.0), 10.0, 10.0);
        assert!((dabs[0].heading - FRAC_PI_2).abs() < 1e-5);
    }

    #[test]
    fn steady_holds_the_brush_back_on_a_string() {
        let mut steady = style(StrokeKind::Freehand);
        steady.steady = true;
        steady.steady_length = 30.0;
        let (mut stroke, _) = BrushStroke::begin(steady, pos2(0.0, 0.0), 10.0);
        // Within the string: the brush stays.
        assert!(stroke.move_to(pos2(25.0, 0.0), 5.0, 10.0).is_empty());
        assert_eq!(stroke.brush(), pos2(0.0, 0.0));
        // Past it: the brush follows, the string's length behind.
        let dabs = stroke.move_to(pos2(50.0, 0.0), 5.0, 10.0);
        assert_eq!(stroke.brush(), pos2(20.0, 0.0));
        assert_eq!(dabs.len(), 4);
        // A jiggle sideways moves the brush far less than the mouse.
        stroke.move_to(pos2(50.0, 10.0), 5.0, 10.0);
        assert!(stroke.brush().y < 1.0);
        assert!(matches!(stroke.guide(10.0), StrokeGuide::String { .. }));
    }

    #[test]
    fn spray_scatters_dabs_round_the_path_the_same_way_each_time() {
        let mut spray = style(StrokeKind::Spray);
        spray.scatter = 1.0;
        let run = || {
            let (mut stroke, mut dabs) = BrushStroke::begin(spray, pos2(0.0, 0.0), 20.0);
            dabs.extend(stroke.move_to(pos2(200.0, 0.0), 10.0, 20.0));
            dabs
        };
        let dabs = run();
        assert_eq!(dabs, run());
        assert!(dabs.iter().all(|d| d.at.y.abs() <= 20.0 + 1e-3));
        assert!(dabs.iter().any(|d| d.at.y.abs() > 2.0), "nothing scattered");
        assert!(dabs.iter().all(|d| (0.6..=1.0).contains(&d.size)));
        assert!(dabs.iter().all(|d| (0.5..=1.0).contains(&d.strength)));
    }

    #[test]
    fn dragging_a_stamp_sizes_and_turns_one_dab_on_release() {
        let (mut stroke, first) =
            BrushStroke::begin(style(StrokeKind::Drag), pos2(100.0, 100.0), 10.0);
        assert!(first.is_empty());
        assert!(stroke.move_to(pos2(100.0, 60.0), 5.0, 10.0).is_empty());
        let guide = stroke.guide(10.0);
        assert!(matches!(guide, StrokeGuide::Stamp { radius, .. } if (radius - 40.0).abs() < 1e-4));
        let dabs = stroke.finish(5.0, 10.0);
        assert_eq!(dabs.len(), 1);
        assert_eq!(dabs[0].at, pos2(100.0, 100.0));
        assert!((dabs[0].size - 4.0).abs() < 1e-4);
        assert!((dabs[0].heading - FRAC_PI_2).abs() < 1e-5);
        // A click without a drag stamps at the brush's own size.
        let (mut click, _) = BrushStroke::begin(style(StrokeKind::Drag), pos2(5.0, 5.0), 10.0);
        assert_eq!(click.finish(5.0, 10.0)[0].size, 1.0);
    }

    #[test]
    fn a_line_lays_dabs_from_press_to_release() {
        let (mut stroke, first) = BrushStroke::begin(style(StrokeKind::Line), pos2(0.0, 0.0), 10.0);
        assert!(first.is_empty());
        assert!(stroke.move_to(pos2(15.0, 7.0), 5.0, 10.0).is_empty());
        stroke.move_to(pos2(30.0, 0.0), 5.0, 10.0);
        let dabs = stroke.finish(10.0, 10.0);
        let xs: Vec<f32> = dabs.iter().map(|d| d.at.x.round()).collect();
        assert_eq!(xs, vec![0.0, 10.0, 20.0, 30.0]);
        assert!(dabs.iter().all(|d| d.at.y == 0.0));
    }
}
