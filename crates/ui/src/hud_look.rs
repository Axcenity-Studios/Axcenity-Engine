//! The Axcenity look of the default HUD (hotbar, ability bar, leaderboard,
//! chat, dialogue box, quest tracker and prompts): the defaults each part
//! falls back on where a project's CSS leaves a property out. The colours
//! match the template game menu's (`templates/shared/menu.css`), so a game
//! looks of a piece before it's restyled.

/// A HUD panel: near-black, barely see-through (the UI blends in linear
/// light, so a lower alpha greys over a bright sky).
pub(crate) const SURFACE: &str = "rgba(15, 15, 17, 0.94)";
/// A HUD panel's hairline edge.
pub(crate) const EDGE: &str = "1px solid rgba(255, 255, 255, 0.09)";
/// Body text.
pub(crate) const TEXT: &str = "#ececef";
/// Secondary text: slot numbers, hints.
pub(crate) const WEAK: &str = "#9a9aa3";
/// Placeholder text.
pub(crate) const MUTED: &str = "#6b6b73";
/// The Axcenity accent: the Tool in hand, the chat bar's edge.
pub(crate) const ACCENT: &str = "#4562e6";
/// The accent for text and edges on dark: names, headers.
pub(crate) const ACCENT_TEXT: &str = "#8aa2ff";
/// An edge in the accent.
pub(crate) const ACCENT_EDGE: &str = "1px solid #8aa2ff";
/// A field to type in.
pub(crate) const FIELD: &str = "rgba(24, 24, 27, 0.97)";
/// A panel's corners.
pub(crate) const RADIUS: f32 = 10.0;
/// The HUD's typeface, the menu's.
pub(crate) const FONT: &str = "Inter";
