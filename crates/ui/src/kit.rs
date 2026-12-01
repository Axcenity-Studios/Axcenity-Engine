//! The UI kit: ready-made component looks (`btn primary lg`, `card`,
//! `tabs`, `progress`…) and the theme presets they're drawn in.
//!
//! It's a built-in stylesheet (`kit/themes.css` and `kit/components.css`)
//! that cascades before the project's own, so a project's rules win ties.
//! It applies only inside an element with a **`Theme`** (ScreenGui,
//! BillboardGui, Frame, ScrollingFrame), so UIs without one look exactly as
//! they did and pay nothing for it. A Theme names a preset ([`THEMES`]) or a
//! project's own: `Theme = "Night Sky"` matches `.theme-night-sky`, and any
//! element with a Theme also matches `.themed`, which sets every variable
//! the components read, so a project's theme names only what it changes.

use std::sync::LazyLock;

use axcenity_core::{Color3, Instance, InstanceId, Value, World};

use crate::style::{KitIndex, StyleMap, parse_stylesheet};

/// The variable every themed element and its descendants have: the kit's
/// rules are matched where it's inherited.
pub(crate) const KIT_VARIABLE: &str = "--ax-kit";

/// A built-in theme preset: its name, as `Theme` takes it, and what it's like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitTheme {
    pub name: &'static str,
    pub about: &'static str,
}

/// The built-in themes, in the order pickers show them. The first is the
/// starting point every theme (a project's own too) changes.
pub const THEMES: &[KitTheme] = &[
    KitTheme {
        name: "Axcenity",
        about: "Charcoal and blue, like the editor",
    },
    KitTheme {
        name: "Daylight",
        about: "Bright and clean, white cards on soft grey",
    },
    KitTheme {
        name: "Midnight",
        about: "Deep navy with violet and neon touches",
    },
    KitTheme {
        name: "Ember",
        about: "Warm charcoal, fire orange, bold condensed type",
    },
    KitTheme {
        name: "Forest",
        about: "Moss and pine greens with golden accents",
    },
    KitTheme {
        name: "Ocean",
        about: "Deep teal water with coral highlights",
    },
    KitTheme {
        name: "Candy",
        about: "Pastel pinks, round and playful",
    },
    KitTheme {
        name: "Arcade",
        about: "Neon on black, square pixel corners",
    },
    KitTheme {
        name: "Parchment",
        about: "Old paper and ink, for fantasy and story games",
    },
    KitTheme {
        name: "Terminal",
        about: "Green phosphor on black, monospaced",
    },
    KitTheme {
        name: "Frost",
        about: "Icy blues and white, calm and airy",
    },
    KitTheme {
        name: "Royal",
        about: "Purple and gold, rich and regal",
    },
];

/// The tones a component takes as a class beside its own.
pub const TONES: &[&str] = &[
    "primary",
    "secondary",
    "accent",
    "neutral",
    "info",
    "success",
    "warning",
    "danger",
];

/// The kit's theme presets, as CSS (what [`THEMES`] are).
pub const THEMES_CSS: &str = include_str!("kit/themes.css");
/// The kit's components, as CSS.
pub const COMPONENTS_CSS: &str = include_str!("kit/components.css");

/// The kit's rules, parsed once: the themes, then the components.
pub(crate) fn index() -> &'static KitIndex {
    static KIT: LazyLock<KitIndex> = LazyLock::new(|| {
        let source = format!("{THEMES_CSS}\n{COMPONENTS_CSS}");
        KitIndex::new(parse_stylesheet("(UI kit)", &source).0)
    });
    &KIT
}

/// A theme's colours, sRGB, for a swatch in a picker: its page, text,
/// primary, secondary and accent. Read from the kit's own stylesheet, so a
/// theme changed in `themes.css` shows its new colours. `None` for a name
/// that isn't one of [`THEMES`].
pub fn swatch(theme: &str) -> Option<[Color3; 5]> {
    let selector = format!(".{}", theme_class(theme)?);
    let sets = crate::rule_sets(&index().sheet);
    let declarations = |selector: &str| {
        sets.iter()
            .find(|set| set.selector == selector)
            .and_then(|set| set.rules.iter().find(|(rest, _)| rest.is_empty()))
            .map(|(_, declarations)| declarations.clone())
    };
    let own = declarations(&selector)?;
    let base = declarations(".themed").unwrap_or_default();
    let color = |name: &str| {
        own.iter()
            .chain(&base)
            .find(|(property, _)| property == name)
            .and_then(|(_, value)| crate::parse_css_color(value))
            .map(|(color, _)| color)
    };
    Some([
        color("--ax-base-1")?,
        color("--ax-text")?,
        color("--ax-primary")?,
        color("--ax-secondary")?,
        color("--ax-accent")?,
    ])
}

/// The CSS class a Theme name matches: lower case, spaces as hyphens
/// (`"Night Sky"` is `theme-night-sky`). `None` for an empty one.
pub fn theme_class(theme: &str) -> Option<String> {
    let slug = theme
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    (!slug.is_empty()).then(|| format!("theme-{slug}"))
}

fn theme_of(instance: &Instance) -> &str {
    instance
        .property("Theme")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}

/// The class `instance`'s Theme gives it, if it has one.
pub(crate) fn theme_class_of(instance: &Instance) -> Option<String> {
    let theme = theme_of(instance);
    if theme.is_empty() {
        return None;
    }
    theme_class(theme)
}

/// Whether `instance` has the class `class` through its Theme: `themed`
/// for any Theme, and `theme-<name>` for its own.
pub(crate) fn theme_class_matches(instance: &Instance, class: &str) -> bool {
    if class != "themed" && !class.starts_with("theme-") {
        return false;
    }
    let theme = theme_of(instance);
    if theme.is_empty() {
        return false;
    }
    class == "themed" || theme_class(theme).is_some_and(|own| own == class)
}

/// Whether variables `inherited` from an element's ancestors mean it's in a
/// themed UI.
pub(crate) fn inside(inherited: &StyleMap) -> bool {
    inherited.contains_key(KIT_VARIABLE)
}

/// Whether the kit's rules are matched against `id`: it has a Theme, or an
/// ancestor had one (its `inherited` variables say so).
pub(crate) fn applies(world: &World, id: InstanceId, inherited: &StyleMap) -> bool {
    inside(inherited)
        || world
            .get(id)
            .is_some_and(|instance| !theme_of(instance).is_empty())
}

#[cfg(test)]
#[path = "kit_tests.rs"]
mod tests;
