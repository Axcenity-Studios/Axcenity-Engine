//! The on-screen touch controls' layout: what a phone or tablet player
//! moves, looks and presses with when a game has no keyboard, mouse or
//! controller (`ui::touch_controls` draws and runs them).
//!
//! A layout is a list of [`TouchControl`]s: a movement stick and buttons,
//! each bound to an action of the input map by name. Every game starts with
//! [`TouchLayout::default_for`] its input map; a game's maker changes or
//! replaces those in the project's `touch_controls.json`, and the player
//! moves, resizes and hides them in their own copy ([`TouchEdits`], kept
//! per game on their device). A finger anywhere else on the screen turns
//! the camera, as the mouse does.
//!
//! Where a control sits is measured from one corner of the screen in
//! *short sides* (the screen's shorter edge is 1), and so is its size, so
//! a layout looks the same on a 16:9 tablet and a 20:9 phone, upright or
//! turned.

use std::collections::BTreeMap;

use crate::input::InputMap;

/// The controller number the touch controls' stick and buttons are
/// pressed on ([`crate::input::InputKind::PadButton`]). It's past the four
/// controllers `Enum.UserInputType.Gamepad1`..`Gamepad4` name, so scripts
/// never count it as a connected controller.
pub const TOUCH_PAD: u8 = 255;

/// The corner of the screen a control is placed from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Corner {
    TopLeft,
    TopRight,
    #[default]
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    /// Its name in `touch_controls.json`: `top-left`, `bottom-right`...
    pub fn name(self) -> &'static str {
        match self {
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
            Corner::BottomLeft => "bottom-left",
            Corner::BottomRight => "bottom-right",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|corner| corner.name() == name)
    }

    fn right(self) -> bool {
        matches!(self, Corner::TopRight | Corner::BottomRight)
    }

    fn bottom(self) -> bool {
        matches!(self, Corner::BottomLeft | Corner::BottomRight)
    }
}

/// What a control is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchKind {
    /// A thumbstick: pushes an axis action (`Move`) as a controller's left
    /// stick does. A finger landing anywhere near it takes it.
    Stick,
    /// A round button: holds its action while a finger is on it.
    #[default]
    Button,
}

impl TouchKind {
    pub fn name(self) -> &'static str {
        match self {
            TouchKind::Stick => "stick",
            TouchKind::Button => "button",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [TouchKind::Stick, TouchKind::Button]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

/// When a control is on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchShow {
    #[default]
    Always,
    /// While the player character holds a Tool (fire, aim, drop).
    Tool,
    /// While a ProximityPrompt shows (interact).
    Prompt,
}

impl TouchShow {
    pub fn name(self) -> &'static str {
        match self {
            TouchShow::Always => "always",
            TouchShow::Tool => "tool",
            TouchShow::Prompt => "prompt",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [TouchShow::Always, TouchShow::Tool, TouchShow::Prompt]
            .into_iter()
            .find(|show| show.name() == name)
    }
}

/// One on-screen control.
#[derive(Clone, Debug, PartialEq)]
pub struct TouchControl {
    /// What it's called: the key a game's file and a player's edits use.
    pub name: String,
    pub kind: TouchKind,
    /// The input map action it holds or pushes (`Jump`, `Move`...), or a
    /// `ContextActionService` action bound with a touch button.
    pub action: String,
    /// The text on a button (a stick has none).
    pub label: String,
    pub corner: Corner,
    /// From `corner` to the control's middle, in short sides: right and
    /// down from a left or top corner, left and up from a right or bottom
    /// one, so both are positive on screen.
    pub offset: [f32; 2],
    /// Its width across, in short sides.
    pub size: f32,
    pub show: TouchShow,
    /// A button that stays held after a tap until the next (Run).
    pub toggle: bool,
    /// False when hidden (by the game's file or the player).
    pub visible: bool,
}

impl TouchControl {
    fn button(name: &str, label: &str, corner: Corner, offset: [f32; 2], size: f32) -> Self {
        Self {
            name: name.to_owned(),
            kind: TouchKind::Button,
            action: name.to_owned(),
            label: label.to_owned(),
            corner,
            offset,
            size,
            show: TouchShow::Always,
            toggle: false,
            visible: true,
        }
    }

    fn shown(mut self, show: TouchShow) -> Self {
        self.show = show;
        self
    }

    /// Its middle, in pixels from the top left of a `width` × `height`
    /// screen whose usable part is inside `safe` (left, top, right,
    /// bottom insets in pixels).
    pub fn centre(&self, width: f32, height: f32, safe: [f32; 4]) -> [f32; 2] {
        let short = short_side(width, height, safe);
        let [dx, dy] = [self.offset[0] * short, self.offset[1] * short];
        let x = if self.corner.right() {
            width - safe[2] - dx
        } else {
            safe[0] + dx
        };
        let y = if self.corner.bottom() {
            height - safe[3] - dy
        } else {
            safe[1] + dy
        };
        [x, y]
    }

    /// Its width across, in pixels, on that screen.
    pub fn diameter(&self, width: f32, height: f32, safe: [f32; 4]) -> f32 {
        self.size * short_side(width, height, safe)
    }

    /// Places its middle at `centre` (pixels), measured from the nearest
    /// corner of the screen, so it stays near the edge it was put by.
    pub fn place_at(&mut self, centre: [f32; 2], width: f32, height: f32, safe: [f32; 4]) {
        let short = short_side(width, height, safe);
        let inner = [width - safe[0] - safe[2], height - safe[1] - safe[3]];
        let [x, y] = [
            (centre[0] - safe[0]).clamp(0.0, inner[0].max(0.0)),
            (centre[1] - safe[1]).clamp(0.0, inner[1].max(0.0)),
        ];
        let right = x > inner[0] * 0.5;
        let bottom = y > inner[1] * 0.5;
        self.corner = match (right, bottom) {
            (false, false) => Corner::TopLeft,
            (true, false) => Corner::TopRight,
            (false, true) => Corner::BottomLeft,
            (true, true) => Corner::BottomRight,
        };
        let dx = if right { inner[0] - x } else { x };
        let dy = if bottom { inner[1] - y } else { y };
        self.offset = [dx / short, dy / short];
    }
}

/// The shorter edge of the usable part of the screen, in pixels (at
/// least 1).
pub fn short_side(width: f32, height: f32, safe: [f32; 4]) -> f32 {
    (width - safe[0] - safe[2])
        .min(height - safe[1] - safe[3])
        .max(1.0)
}

/// The smallest and largest a control may be, in short sides.
pub const SIZE_RANGE: (f32, f32) = (0.08, 0.6);
/// The most and least see-through the controls may be (1 is solid).
pub const OPACITY_RANGE: (f32, f32) = (0.15, 1.0);

/// A game's touch controls.
#[derive(Clone, Debug, PartialEq)]
pub struct TouchLayout {
    pub controls: Vec<TouchControl>,
    /// How solid the controls are drawn, from 0.15 to 1.
    pub opacity: f32,
}

impl Default for TouchLayout {
    fn default() -> Self {
        Self::default_for(&InputMap::default())
    }
}

impl TouchLayout {
    /// The layout every game starts with: a movement stick at the bottom
    /// left, and at the bottom right Jump with Crouch and Run (a toggle)
    /// beside it, Interact while a prompt shows, and Primary (fire),
    /// Secondary (aim) and Drop while a Tool is in hand. Controls whose
    /// action `map` doesn't have are left out.
    pub fn default_for(map: &InputMap) -> Self {
        use Corner::{BottomLeft, BottomRight};
        let mut stick = TouchControl::button("Move", "", BottomLeft, [0.32, 0.32], 0.34);
        stick.kind = TouchKind::Stick;
        let mut run = TouchControl::button("Run", "Run", BottomRight, [0.17, 0.53], 0.13);
        run.toggle = true;
        let controls = vec![
            stick,
            TouchControl::button("Jump", "Jump", BottomRight, [0.17, 0.2], 0.22),
            TouchControl::button("Crouch", "Crouch", BottomRight, [0.43, 0.11], 0.13),
            run,
            TouchControl::button("Interact", "Use", BottomRight, [0.43, 0.36], 0.15)
                .shown(TouchShow::Prompt),
            TouchControl::button("Primary", "Fire", BottomRight, [0.38, 0.62], 0.17)
                .shown(TouchShow::Tool),
            TouchControl::button("Secondary", "Aim", BottomRight, [0.63, 0.2], 0.13)
                .shown(TouchShow::Tool),
            TouchControl::button("Drop", "Drop", BottomRight, [0.63, 0.45], 0.1)
                .shown(TouchShow::Tool),
        ];
        Self {
            controls: controls
                .into_iter()
                .filter(|control| map.action(&control.action).is_some())
                .collect(),
            opacity: 0.6,
        }
    }

    pub fn control(&self, name: &str) -> Option<&TouchControl> {
        self.controls.iter().find(|control| control.name == name)
    }

    pub fn control_mut(&mut self, name: &str) -> Option<&mut TouchControl> {
        self.controls
            .iter_mut()
            .find(|control| control.name == name)
    }

    /// This layout with a player's `edits` on top. An edit for a control
    /// the layout doesn't have (the game removed it) is left out.
    pub fn with_edits(&self, edits: &TouchEdits) -> Self {
        let mut layout = self.clone();
        if let Some(opacity) = edits.opacity {
            layout.opacity = clamp_opacity(opacity);
        }
        for (name, edit) in &edits.controls {
            if let Some(control) = layout.control_mut(name) {
                control.corner = edit.corner;
                control.offset = edit.offset;
                control.size = clamp_size(edit.size);
                control.visible = edit.visible;
            }
        }
        layout
    }

    /// What a player changed to get from `game` (the game's layout) to
    /// this one: the controls that moved, were resized or hidden, and the
    /// opacity when it's another.
    pub fn edits_from(&self, game: &TouchLayout) -> TouchEdits {
        let mut edits = TouchEdits::default();
        if (self.opacity - game.opacity).abs() > 0.001 {
            edits.opacity = Some(self.opacity);
        }
        for control in &self.controls {
            let changed = game.control(&control.name).is_none_or(|own| {
                own.corner != control.corner
                    || own.offset != control.offset
                    || own.size != control.size
                    || own.visible != control.visible
            });
            if changed {
                edits.controls.insert(
                    control.name.clone(),
                    ControlEdit {
                        corner: control.corner,
                        offset: control.offset,
                        size: control.size,
                        visible: control.visible,
                    },
                );
            }
        }
        edits
    }
}

pub fn clamp_size(size: f32) -> f32 {
    if size.is_finite() {
        size.clamp(SIZE_RANGE.0, SIZE_RANGE.1)
    } else {
        SIZE_RANGE.0
    }
}

pub fn clamp_opacity(opacity: f32) -> f32 {
    if opacity.is_finite() {
        opacity.clamp(OPACITY_RANGE.0, OPACITY_RANGE.1)
    } else {
        OPACITY_RANGE.1
    }
}

/// A player's own changes to a game's touch controls.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TouchEdits {
    pub opacity: Option<f32>,
    /// By control name.
    pub controls: BTreeMap<String, ControlEdit>,
}

/// Where a player put one control, how big, and whether they hid it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlEdit {
    pub corner: Corner,
    pub offset: [f32; 2],
    pub size: f32,
    pub visible: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Action, Input};

    const W: f32 = 2400.0;
    const H: f32 = 1080.0;
    const SAFE: [f32; 4] = [0.0; 4];

    #[test]
    fn a_control_is_placed_from_its_corner_in_short_sides() {
        let layout = TouchLayout::default();
        let jump = layout.control("Jump").unwrap();
        let [x, y] = jump.centre(W, H, SAFE);
        assert!((x - (W - 0.17 * H)).abs() < 0.01, "{x}");
        assert!((y - (H - 0.2 * H)).abs() < 0.01, "{y}");
        assert!((jump.diameter(W, H, SAFE) - 0.22 * H).abs() < 0.01);
        // A notch on the left moves left-corner controls in from it.
        let stick = layout.control("Move").unwrap();
        let safe = [100.0, 0.0, 0.0, 40.0];
        let short = short_side(W, H, safe);
        assert_eq!(short, H - 40.0);
        let [x, y] = stick.centre(W, H, safe);
        assert!((x - (100.0 + 0.32 * short)).abs() < 0.01);
        assert!((y - (H - 40.0 - 0.32 * short)).abs() < 0.01);
    }

    #[test]
    fn a_dragged_control_is_measured_from_the_nearest_corner() {
        let mut layout = TouchLayout::default();
        let jump = layout.control_mut("Jump").unwrap();
        jump.place_at([300.0, 200.0], W, H, SAFE);
        assert_eq!(jump.corner, Corner::TopLeft);
        let [x, y] = jump.centre(W, H, SAFE);
        assert!((x - 300.0).abs() < 0.01 && (y - 200.0).abs() < 0.01);
        jump.place_at([2200.0, 900.0], W, H, SAFE);
        assert_eq!(jump.corner, Corner::BottomRight);
        let [x, y] = jump.centre(W, H, SAFE);
        assert!((x - 2200.0).abs() < 0.01 && (y - 900.0).abs() < 0.01);
        // Off screen is pulled back to its edge.
        jump.place_at([-50.0, 5000.0], W, H, SAFE);
        assert_eq!(jump.centre(W, H, SAFE), [0.0, H]);
    }

    #[test]
    fn the_defaults_leave_out_controls_for_actions_the_game_lacks() {
        let full = TouchLayout::default();
        let names: Vec<&str> = full.controls.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Move",
                "Jump",
                "Crouch",
                "Run",
                "Interact",
                "Primary",
                "Secondary",
                "Drop"
            ]
        );
        let map = InputMap {
            actions: vec![
                Action {
                    name: "Move".to_owned(),
                    axis: true,
                    inputs: vec![Input::parse("Thumbstick1").unwrap()],
                },
                Action {
                    name: "Jump".to_owned(),
                    axis: false,
                    inputs: vec![Input::parse("Space").unwrap()],
                },
            ],
            look: Default::default(),
        };
        let small = TouchLayout::default_for(&map);
        let names: Vec<&str> = small.controls.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Move", "Jump"]);
    }

    #[test]
    fn a_players_edits_round_trip_and_skip_controls_the_game_removed() {
        let game = TouchLayout::default();
        let mut mine = game.clone();
        mine.opacity = 0.9;
        mine.control_mut("Jump").unwrap().size = 0.3;
        mine.control_mut("Crouch").unwrap().visible = false;
        let edits = mine.edits_from(&game);
        assert_eq!(edits.opacity, Some(0.9));
        assert_eq!(
            edits
                .controls
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["Crouch", "Jump"]
        );
        assert_eq!(game.with_edits(&edits), mine);

        // A later version of the game without Crouch keeps the rest.
        let mut newer = game.clone();
        newer.controls.retain(|control| control.name != "Crouch");
        let applied = newer.with_edits(&edits);
        assert!(applied.control("Crouch").is_none());
        assert_eq!(applied.control("Jump").unwrap().size, 0.3);
        // Sizes and opacity out of range are pulled in.
        let mut wild = edits.clone();
        wild.opacity = Some(5.0);
        wild.controls.get_mut("Jump").unwrap().size = f32::NAN;
        let applied = game.with_edits(&wild);
        assert_eq!(applied.opacity, 1.0);
        assert_eq!(applied.control("Jump").unwrap().size, SIZE_RANGE.0);
    }
}
