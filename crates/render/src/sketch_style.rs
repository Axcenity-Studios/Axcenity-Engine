//! The Sketch view's colors: the paper, the pen's ink, and the clay every
//! surface is drawn in, which follows the paper so the drawing reads the
//! same on any of them ([`DebugView::Sketch`](crate::DebugView::Sketch)).

/// The paper and ink of the Sketch view, both sRGB (0 to 1). The clay the
/// surfaces are shaded in and the see-through items' glass are worked out
/// from them ([`clay`](Self::clay), [`glass`](Self::glass)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SketchStyle {
    pub paper: [f32; 3],
    pub ink: [f32; 3],
}

impl SketchStyle {
    /// Bright white paper and graphite: the view's first look.
    pub const WHITE: Self = Self {
        paper: [0.965, 0.96, 0.945],
        ink: [0.13, 0.13, 0.15],
    };
    /// A softer, warm paper and brown-grey pencil: easier on the eyes than
    /// white.
    pub const WARM: Self = Self {
        paper: [0.89, 0.86, 0.79],
        ink: [0.19, 0.16, 0.13],
    };
    /// Mid grey card and near-black ink; the surfaces are lighter than it.
    pub const GREY: Self = Self {
        paper: [0.56, 0.56, 0.55],
        ink: [0.08, 0.08, 0.09],
    };
    /// A blueprint: deep blue paper and white lines.
    pub const BLUEPRINT: Self = Self {
        paper: [0.09, 0.24, 0.47],
        ink: [0.93, 0.96, 1.0],
    };
    /// Charcoal paper and light lines.
    pub const DARK: Self = Self {
        paper: [0.15, 0.15, 0.16],
        ink: [0.90, 0.89, 0.86],
    };

    /// The surfaces' color, sRGB, where they're fully lit: on light paper
    /// a little darker than it, toward the ink, so the clay stands off the
    /// paper the way the first white look did; on darker paper lighter
    /// than it, toward white, so shading shows on it.
    pub fn clay(&self) -> [f32; 3] {
        let paper = luminance(self.paper);
        if paper > LIGHT_PAPER {
            mix(self.paper, self.ink, 0.08)
        } else {
            mix(self.paper, [1.0; 3], 0.16 + 0.4 * paper)
        }
    }

    /// The see-through items' color, sRGB: the clay, a little blue-grey.
    pub fn glass(&self) -> [f32; 3] {
        let clay = self.clay();
        [clay[0] * 0.80, clay[1] * 0.88, clay[2] * 0.93]
    }

    /// How far apart the ink and the darker or lighter of the clay and the
    /// paper are, as a contrast ratio (1 to 21, from their relative
    /// luminance): above about 4.5, lines read on both.
    pub fn ink_contrast(&self) -> f32 {
        let ink = luminance(self.ink);
        // The clay in shade is about two thirds as bright as lit.
        let shaded = luminance(self.clay()) * 0.62;
        [luminance(self.paper), luminance(self.clay()), shaded]
            .into_iter()
            .map(|ground| contrast(ink, ground))
            .fold(f32::INFINITY, f32::min)
    }
}

impl Default for SketchStyle {
    /// The warm paper: Paul found the white one blinding.
    fn default() -> Self {
        Self::WARM
    }
}

/// Paper brighter than this (relative luminance) is light: its clay is
/// drawn darker than it.
const LIGHT_PAPER: f32 = 0.5;

fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * share)
}

/// The relative luminance of an sRGB color (as the web's contrast rules
/// measure it).
pub fn luminance(color: [f32; 3]) -> f32 {
    let [r, g, b] = color.map(|channel| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(&str, SketchStyle); 5] = [
        ("white", SketchStyle::WHITE),
        ("warm", SketchStyle::WARM),
        ("grey", SketchStyle::GREY),
        ("blueprint", SketchStyle::BLUEPRINT),
        ("dark", SketchStyle::DARK),
    ];

    #[test]
    fn every_papers_lines_read_on_the_paper_and_the_clay_lit_or_shaded() {
        for (name, style) in ALL {
            let contrast = style.ink_contrast();
            assert!(contrast > 4.5, "{name}: ink contrast only {contrast:.1}");
        }
    }

    #[test]
    fn the_clay_stands_off_every_paper() {
        for (name, style) in ALL {
            let ratio = contrast(luminance(style.clay()), luminance(style.paper));
            assert!(
                ratio > 1.08,
                "{name}: clay and paper too alike ({ratio:.2})"
            );
        }
    }

    #[test]
    fn the_white_paper_keeps_the_first_looks_clay() {
        // The shader's clay used to be 0.86 linear, lit by about 0.9.
        let clay = SketchStyle::WHITE.clay();
        let lit = luminance(clay);
        assert!((0.74..0.82).contains(&lit), "white clay {clay:?} ({lit})");
    }

    #[test]
    fn the_warm_paper_is_the_default_and_softer_than_white() {
        assert_eq!(SketchStyle::default(), SketchStyle::WARM);
        assert!(luminance(SketchStyle::WARM.paper) < luminance(SketchStyle::WHITE.paper) - 0.1);
    }
}
