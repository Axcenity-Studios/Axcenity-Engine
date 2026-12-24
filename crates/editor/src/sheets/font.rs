//! The one typeface a sheet is lettered in: Inter Regular (SIL Open Font
//! License, which lets a document embed it), the editor's own text face.
//! Its glyph numbers and widths place text in a PDF, and its widths line
//! text up on a page before it's written.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, GlyphId};

/// The font file, as embedded in every PDF.
pub(crate) const BYTES: &[u8] = include_bytes!("../../../../assets/fonts/Inter-Regular.ttf");

/// Its name in a PDF.
pub(crate) const NAME: &str = "Inter-Regular";

/// Bold text is drawn with an outline round each letter, so it runs a
/// little wider than regular.
const BOLD_WIDER: f32 = 1.04;

pub(crate) fn face() -> &'static FontRef<'static> {
    static FACE: OnceLock<FontRef<'static>> = OnceLock::new();
    FACE.get_or_init(|| FontRef::try_from_slice(BYTES).expect("Inter-Regular.ttf is a font"))
}

/// The glyph `c` is drawn with (0, the empty box, when the font has none).
pub(crate) fn glyph(c: char) -> GlyphId {
    face().glyph_id(c)
}

/// How far `glyph` moves the pen, in thousandths of an em.
pub(crate) fn advance(glyph: GlyphId) -> f32 {
    let face = face();
    face.h_advance_unscaled(glyph) / face.units_per_em().unwrap_or(1000.0) * 1000.0
}

/// How wide `text` is set at `size` (an em, in any unit), in that unit.
pub(crate) fn width(text: &str, size: f32, bold: bool) -> f32 {
    let thousandths: f32 = text.chars().map(|c| advance(glyph(c))).sum();
    let wide = if bold { BOLD_WIDER } else { 1.0 };
    thousandths / 1000.0 * size * wide
}

/// The font's height above and below the baseline, in thousandths of an
/// em (descent is negative).
pub(crate) fn ascent_descent() -> (f32, f32) {
    let face = face();
    let per = face.units_per_em().unwrap_or(1000.0);
    (
        face.ascent_unscaled() / per * 1000.0,
        face.descent_unscaled() / per * 1000.0,
    )
}

/// The longest start of `text` (whole words where it can) that fits in
/// `room` at `size`, ending in "…" when cut.
pub(crate) fn fitted(text: &str, size: f32, bold: bool, room: f32) -> String {
    if width(text, size, bold) <= room {
        return text.to_owned();
    }
    let mut cut: String = String::new();
    for c in text.chars() {
        let next = format!("{cut}{c}…");
        if width(&next, size, bold) > room {
            break;
        }
        cut.push(c);
    }
    format!("{}…", cut.trim_end())
}
