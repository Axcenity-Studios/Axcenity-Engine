//! The on-screen touch controls (`core::touch`'s layout): a movement stick
//! and buttons drawn over the game, which fingers hold and push, and the
//! player's edit mode, where they're dragged, pinched or sized, hidden and
//! made more or less see-through.
//!
//! A host keeps one [`TouchControls`], tells it the screen
//! ([`TouchControls::set_screen`], [`TouchControls::set_safe_area`]) and
//! what's on it ([`TouchControls::set_context`]), and hands it each finger
//! the game's GUI didn't take ([`TouchControls::touch`]). A finger that
//! lands on a control is that control's until it lifts; any other finger
//! turns the camera, as the mouse does ([`TouchControls::take_look`]).
//! Each frame the host reads what's held ([`TouchControls::held`]) and
//! presses it for the game, and draws [`TouchControls::items`] over the
//! rest of the UI.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_core::UserInputState;
use axcenity_core::touch::{
    OPACITY_RANGE, TouchControl, TouchEdits, TouchKind, TouchLayout, TouchShow, clamp_opacity,
    clamp_size, short_side,
};
use axcenity_render::{TextAlign, UiDrawItem, UiRectangle, UiText, VerticalAlign};

use crate::UiRect;

/// What's on screen this frame, which decides what shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchContext {
    /// The controls are drawn and take fingers: the device has a touch
    /// screen, the game hasn't turned them off, and no menu, cutscene or
    /// typing holds the game.
    pub shown: bool,
    /// The player character holds a Tool.
    pub tool: bool,
    /// A ProximityPrompt shows.
    pub prompt: bool,
}

/// How far from a stick's middle a finger may land and still take it, in
/// the stick's radii: thumbs rarely land dead on.
const STICK_REACH: f32 = 1.5;
/// The same for a button.
const BUTTON_REACH: f32 = 1.1;
/// The stick's knob, as a share of the stick's width.
const KNOB: f32 = 0.42;

/// A HUD surface, near-black (sRGB), as `hud_look::SURFACE`.
const SURFACE: [f32; 3] = [15.0 / 255.0, 15.0 / 255.0, 17.0 / 255.0];
const EDGE: [f32; 3] = [1.0, 1.0, 1.0];
const TEXT: [f32; 3] = [236.0 / 255.0, 236.0 / 255.0, 239.0 / 255.0];
/// The Axcenity accent, `hud_look::ACCENT`.
const ACCENT: [f32; 3] = [69.0 / 255.0, 98.0 / 255.0, 230.0 / 255.0];
const ACCENT_TEXT: [f32; 3] = [138.0 / 255.0, 162.0 / 255.0, 1.0];
const FONT: &str = "Inter";

fn rgba(rgb: [f32; 3], alpha: f32) -> [f32; 4] {
    [rgb[0], rgb[1], rgb[2], alpha.clamp(0.0, 1.0)]
}

/// The edit mode's toolbar buttons, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditButton {
    Smaller,
    Bigger,
    /// Hides the chosen control, or shows it again.
    Hide,
    Fainter,
    Bolder,
    /// Back to the game's own layout.
    Reset,
    /// Keeps the edits and leaves edit mode.
    Done,
}

impl EditButton {
    const ALL: [EditButton; 7] = [
        EditButton::Smaller,
        EditButton::Bigger,
        EditButton::Hide,
        EditButton::Fainter,
        EditButton::Bolder,
        EditButton::Reset,
        EditButton::Done,
    ];

    fn label(self, hidden: bool) -> &'static str {
        match self {
            EditButton::Smaller => "Smaller",
            EditButton::Bigger => "Bigger",
            EditButton::Hide if hidden => "Show",
            EditButton::Hide => "Hide",
            EditButton::Fainter => "Fainter",
            EditButton::Bolder => "Bolder",
            EditButton::Reset => "Reset",
            EditButton::Done => "Done",
        }
    }
}

/// What a finger is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Claim {
    /// Holding control number `n` of the layout.
    Control(usize),
    /// Turning the camera.
    Look,
    /// In edit mode: dragging control `n`, held `grab` pixels from its middle.
    Drag { control: usize, grab: [f32; 2] },
    /// In edit mode: a second finger pinching control `n`.
    Pinch { control: usize },
    /// In edit mode: on a toolbar button, which acts if the finger lifts there.
    Tool(EditButton),
    /// In edit mode: on nothing.
    Nothing,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    claim: Claim,
    at: [f32; 2],
}

/// The player's edit mode.
#[derive(Clone, Debug, Default)]
struct Editing {
    /// The control chosen for the toolbar's buttons.
    selected: Option<usize>,
    /// A pinch's start: the fingers' distance and the control's size then.
    pinch: Option<(f32, f32)>,
}

/// What the controls hold this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TouchHeld {
    /// Each stick's action and where it's pushed, right and up positive,
    /// at most 1 long.
    pub sticks: Vec<(String, [f32; 2])>,
    /// The actions held by a finger on a button or a toggle that's on.
    pub actions: BTreeSet<String>,
}

/// The touch controls on one screen.
#[derive(Clone, Debug)]
pub struct TouchControls {
    /// The game's own layout, before the player's edits.
    game: TouchLayout,
    /// What's drawn: the game's with the player's edits.
    layout: TouchLayout,
    size: [f32; 2],
    /// Left, top, right and bottom insets the phone keeps for its notch
    /// and home bar, in pixels.
    safe: [f32; 4],
    context: TouchContext,
    fingers: BTreeMap<u64, Finger>,
    /// Toggle buttons that are on, by control name.
    toggled: BTreeSet<String>,
    look: [f32; 2],
    editing: Option<Editing>,
    /// Set when the player leaves edit mode with Done: what to keep.
    saved: Option<TouchEdits>,
}

impl Default for TouchControls {
    fn default() -> Self {
        Self::new(TouchLayout::default(), &TouchEdits::default())
    }
}

impl TouchControls {
    /// The game's `layout` with a player's `edits` on top.
    pub fn new(layout: TouchLayout, edits: &TouchEdits) -> Self {
        Self {
            layout: layout.with_edits(edits),
            game: layout,
            size: [1280.0, 720.0],
            safe: [0.0; 4],
            context: TouchContext::default(),
            fingers: BTreeMap::new(),
            toggled: BTreeSet::new(),
            look: [0.0, 0.0],
            editing: None,
            saved: None,
        }
    }

    /// The layout drawn, with the player's edits.
    pub fn layout(&self) -> &TouchLayout {
        &self.layout
    }

    /// The game's own layout.
    pub fn game_layout(&self) -> &TouchLayout {
        &self.game
    }

    /// Swaps in a new game layout (a script added a touch button), keeping
    /// the player's edits. Every finger lets go.
    pub fn set_game_layout(&mut self, layout: TouchLayout) {
        if layout == self.game {
            return;
        }
        let edits = self.layout.edits_from(&self.game);
        self.layout = layout.with_edits(&edits);
        self.game = layout;
        self.fingers.clear();
        self.toggled
            .retain(|name| self.layout.control(name).is_some());
        if let Some(editing) = &mut self.editing {
            *editing = Editing::default();
        }
    }

    /// The screen's size in pixels.
    pub fn set_screen(&mut self, width: f32, height: f32) {
        self.size = [width.max(1.0), height.max(1.0)];
    }

    /// The part of the screen the phone keeps for its notch, rounded
    /// corners and home bar: left, top, right and bottom insets in pixels.
    /// The controls stay inside it. Android and iOS hosts call this on
    /// start and whenever the window changes size.
    pub fn set_safe_area(&mut self, insets: [f32; 4]) {
        self.safe = insets.map(|inset| {
            if inset.is_finite() {
                inset.max(0.0)
            } else {
                0.0
            }
        });
    }

    /// The insets [`Self::set_safe_area`] last set.
    pub fn safe_area(&self) -> [f32; 4] {
        self.safe
    }

    /// What's on screen this frame. When the controls stop showing, every
    /// finger on them lets go (and toggles stay as they were).
    pub fn set_context(&mut self, context: TouchContext) {
        if !context.shown && self.editing.is_none() {
            self.fingers.clear();
        }
        self.context = context;
    }

    /// True while the controls are drawn and take fingers.
    pub fn shown(&self) -> bool {
        self.context.shown || self.editing.is_some()
    }

    fn appears(&self, control: &TouchControl) -> bool {
        control.visible
            && match control.show {
                TouchShow::Always => true,
                TouchShow::Tool => self.context.tool,
                TouchShow::Prompt => self.context.prompt,
            }
    }

    fn centre(&self, control: &TouchControl) -> [f32; 2] {
        control.centre(self.size[0], self.size[1], self.safe)
    }

    fn radius(&self, control: &TouchControl) -> f32 {
        control.diameter(self.size[0], self.size[1], self.safe) * 0.5
    }

    /// The control a finger landing at `at` takes: buttons before the
    /// stick (whose reach is wider), the last drawn first. `every` counts
    /// hidden ones and ones whose moment hasn't come (edit mode).
    fn control_at(&self, at: [f32; 2], every: bool) -> Option<usize> {
        let near = |index: usize, reach: f32| {
            let control = &self.layout.controls[index];
            let [cx, cy] = self.centre(control);
            (at[0] - cx).hypot(at[1] - cy) <= self.radius(control) * reach
        };
        let candidates: Vec<usize> = (0..self.layout.controls.len())
            .rev()
            .filter(|&index| every || self.appears(&self.layout.controls[index]))
            .collect();
        candidates
            .iter()
            .copied()
            .find(|&index| {
                self.layout.controls[index].kind == TouchKind::Button && near(index, BUTTON_REACH)
            })
            .or_else(|| {
                let reach = if every { 1.0 } else { STICK_REACH };
                candidates.iter().copied().find(|&index| {
                    self.layout.controls[index].kind == TouchKind::Stick && near(index, reach)
                })
            })
    }

    /// Follows finger `id`. True when the controls took it (a stick or
    /// button, or anything in edit mode): the game shouldn't use it, so
    /// the host marks it processed. A finger that turns the camera isn't
    /// taken.
    pub fn touch(&mut self, id: u64, state: UserInputState, at: [f32; 2]) -> bool {
        if self.editing.is_some() {
            self.edit_touch(id, state, at);
            return true;
        }
        match state {
            UserInputState::Begin => {
                if !self.context.shown {
                    return false;
                }
                let claim = match self.control_at(at, false) {
                    Some(index) => {
                        let control = &self.layout.controls[index];
                        if control.toggle && !self.toggled.remove(&control.name) {
                            self.toggled.insert(control.name.clone());
                        }
                        Claim::Control(index)
                    }
                    None => Claim::Look,
                };
                self.fingers.insert(id, Finger { claim, at });
                claim != Claim::Look
            }
            UserInputState::Change => match self.fingers.get_mut(&id) {
                Some(finger) => {
                    if finger.claim == Claim::Look {
                        self.look[0] += at[0] - finger.at[0];
                        self.look[1] += at[1] - finger.at[1];
                    }
                    finger.at = at;
                    finger.claim != Claim::Look
                }
                None => false,
            },
            _ => self
                .fingers
                .remove(&id)
                .is_some_and(|finger| finger.claim != Claim::Look),
        }
    }

    /// The camera fingers' movement since the last call, in pixels, right
    /// and down positive (as the mouse's).
    pub fn take_look(&mut self) -> [f32; 2] {
        std::mem::take(&mut self.look)
    }

    /// What the controls hold now. Nothing in edit mode.
    pub fn held(&self) -> TouchHeld {
        let mut held = TouchHeld::default();
        if self.editing.is_some() {
            return held;
        }
        for control in &self.layout.controls {
            if control.kind == TouchKind::Stick {
                held.sticks.push((control.action.clone(), [0.0, 0.0]));
            }
        }
        for name in &self.toggled {
            if let Some(control) = self.layout.control(name)
                && self.context.shown
            {
                held.actions.insert(control.action.clone());
            }
        }
        for finger in self.fingers.values() {
            let Claim::Control(index) = finger.claim else {
                continue;
            };
            let control = &self.layout.controls[index];
            match control.kind {
                TouchKind::Button if !control.toggle => {
                    held.actions.insert(control.action.clone());
                }
                TouchKind::Button => {}
                TouchKind::Stick => {
                    let [cx, cy] = self.centre(control);
                    let reach = self.radius(control) * (1.0 - KNOB * 0.5);
                    let mut push = [(finger.at[0] - cx) / reach, (cy - finger.at[1]) / reach];
                    let length = push[0].hypot(push[1]);
                    if length > 1.0 {
                        push = [push[0] / length, push[1] / length];
                    }
                    if let Some(stick) = held
                        .sticks
                        .iter_mut()
                        .find(|(action, _)| *action == control.action)
                    {
                        stick.1 = push;
                    }
                }
            }
        }
        held
    }

    /// Lets go of everything and turns every toggle off.
    pub fn release_all(&mut self) {
        self.fingers.clear();
        self.toggled.clear();
        self.look = [0.0, 0.0];
    }

    /// Opens the edit mode, where the player drags, pinches, sizes and
    /// hides the controls, and shows every one of them.
    pub fn begin_editing(&mut self) {
        self.release_all();
        self.editing = Some(Editing::default());
    }

    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }

    /// The edits the player kept when they left edit mode with Done, once.
    pub fn take_saved(&mut self) -> Option<TouchEdits> {
        self.saved.take()
    }

    /// The edit mode's toolbar, along the top middle of the screen.
    fn toolbar(&self) -> Vec<(EditButton, UiRect)> {
        let short = short_side(self.size[0], self.size[1], self.safe);
        let height = (short * 0.085).clamp(36.0, 96.0);
        let width = height * 2.3;
        let gap = height * 0.18;
        let count = EditButton::ALL.len() as f32;
        let total = width * count + gap * (count - 1.0);
        let inner = self.size[0] - self.safe[0] - self.safe[2];
        let scale = (inner * 0.96 / total).min(1.0);
        let (width, height, gap) = (width * scale, height * scale, gap * scale);
        let left = self.safe[0] + (inner - (width * count + gap * (count - 1.0))) * 0.5;
        let top = self.safe[1] + height * 0.4;
        EditButton::ALL
            .iter()
            .enumerate()
            .map(|(n, &button)| {
                (
                    button,
                    UiRect {
                        x: left + n as f32 * (width + gap),
                        y: top,
                        width,
                        height,
                    },
                )
            })
            .collect()
    }

    fn edit_touch(&mut self, id: u64, state: UserInputState, at: [f32; 2]) {
        match state {
            UserInputState::Begin => {
                let tool = self
                    .toolbar()
                    .into_iter()
                    .find(|(_, rect)| rect.contains(at[0], at[1]))
                    .map(|(button, _)| button);
                let dragged = self.fingers.values().find_map(|finger| match finger.claim {
                    Claim::Drag { control, .. } => Some(control),
                    _ => None,
                });
                let claim = if let Some(button) = tool {
                    Claim::Tool(button)
                } else if let Some(control) = dragged {
                    // A second finger pinches the control being dragged.
                    let held = self
                        .fingers
                        .values()
                        .find(|finger| matches!(finger.claim, Claim::Drag { .. }))
                        .map(|finger| finger.at)
                        .unwrap_or(at);
                    let spread = (at[0] - held[0]).hypot(at[1] - held[1]).max(1.0);
                    let size = self.layout.controls[control].size;
                    if let Some(editing) = &mut self.editing {
                        editing.pinch = Some((spread, size));
                    }
                    Claim::Pinch { control }
                } else if let Some(control) = self.control_at(at, true) {
                    let [cx, cy] = self.centre(&self.layout.controls[control]);
                    if let Some(editing) = &mut self.editing {
                        editing.selected = Some(control);
                    }
                    Claim::Drag {
                        control,
                        grab: [at[0] - cx, at[1] - cy],
                    }
                } else {
                    if let Some(editing) = &mut self.editing {
                        editing.selected = None;
                    }
                    Claim::Nothing
                };
                self.fingers.insert(id, Finger { claim, at });
            }
            UserInputState::Change => {
                let Some(finger) = self.fingers.get_mut(&id) else {
                    return;
                };
                finger.at = at;
                let claim = finger.claim;
                let [width, height] = self.size;
                let safe = self.safe;
                match claim {
                    Claim::Drag { control, grab } => {
                        let centre = [at[0] - grab[0], at[1] - grab[1]];
                        self.layout.controls[control].place_at(centre, width, height, safe);
                    }
                    Claim::Pinch { control } => {
                        let other = self
                            .fingers
                            .iter()
                            .find(|(other, finger)| {
                                **other != id && matches!(finger.claim, Claim::Drag { .. })
                            })
                            .map(|(_, finger)| finger.at);
                        if let (Some(other), Some((start, size))) =
                            (other, self.editing.as_ref().and_then(|e| e.pinch))
                        {
                            let spread = (at[0] - other[0]).hypot(at[1] - other[1]);
                            self.layout.controls[control].size = clamp_size(size * spread / start);
                        }
                    }
                    _ => {}
                }
            }
            _ => {
                let Some(finger) = self.fingers.remove(&id) else {
                    return;
                };
                match finger.claim {
                    Claim::Tool(button) => {
                        let still_over = self
                            .toolbar()
                            .into_iter()
                            .any(|(other, rect)| other == button && rect.contains(at[0], at[1]));
                        if still_over {
                            self.press_edit_button(button);
                        }
                    }
                    Claim::Pinch { .. } => {
                        if let Some(editing) = &mut self.editing {
                            editing.pinch = None;
                        }
                    }
                    Claim::Drag { .. } => {
                        // The pinching finger carries on as a drag.
                        let pinching = self
                            .fingers
                            .iter_mut()
                            .find(|(_, finger)| matches!(finger.claim, Claim::Pinch { .. }));
                        if let Some((_, finger)) = pinching
                            && let Claim::Pinch { control } = finger.claim
                        {
                            let [cx, cy] = self.layout.controls[control].centre(
                                self.size[0],
                                self.size[1],
                                self.safe,
                            );
                            finger.claim = Claim::Drag {
                                control,
                                grab: [finger.at[0] - cx, finger.at[1] - cy],
                            };
                        }
                        if let Some(editing) = &mut self.editing {
                            editing.pinch = None;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// What a toolbar button does: to the chosen control (Smaller, Bigger,
    /// Hide), to all of them, or to edit mode.
    pub fn press_edit_button(&mut self, button: EditButton) {
        let selected = self.editing.as_ref().and_then(|editing| editing.selected);
        match button {
            EditButton::Smaller | EditButton::Bigger => {
                if let Some(index) = selected {
                    let factor = if button == EditButton::Bigger {
                        1.15
                    } else {
                        1.0 / 1.15
                    };
                    let control = &mut self.layout.controls[index];
                    control.size = clamp_size(control.size * factor);
                }
            }
            EditButton::Hide => {
                if let Some(index) = selected {
                    let control = &mut self.layout.controls[index];
                    control.visible = !control.visible;
                }
            }
            EditButton::Fainter | EditButton::Bolder => {
                let step = if button == EditButton::Bolder {
                    0.1
                } else {
                    -0.1
                };
                // Kept to hundredths, so a saved file reads 0.7, not 0.70000005.
                let opacity = ((self.layout.opacity + step) * 100.0).round() / 100.0;
                self.layout.opacity = clamp_opacity(opacity);
            }
            EditButton::Reset => {
                self.layout = self.game.clone();
                if let Some(editing) = &mut self.editing {
                    *editing = Editing::default();
                }
            }
            EditButton::Done => {
                self.saved = Some(self.layout.edits_from(&self.game));
                self.editing = None;
                self.fingers.clear();
            }
        }
    }

    /// The control chosen in edit mode, by name.
    pub fn selected(&self) -> Option<&str> {
        let index = self.editing.as_ref()?.selected?;
        Some(self.layout.controls[index].name.as_str())
    }

    /// The boxes (left, top, width, height in pixels) the controls shown
    /// cover, so what's drawn over the game (captions) can keep clear of
    /// them: none while they aren't shown, every control in edit mode.
    pub fn covered(&self) -> Vec<[f32; 4]> {
        if !self.shown() {
            return Vec::new();
        }
        let editing = self.editing.is_some();
        self.layout
            .controls
            .iter()
            .filter(|control| editing || self.appears(control))
            .map(|control| {
                let [x, y] = self.centre(control);
                let r = self.radius(control);
                [x - r, y - r, r * 2.0, r * 2.0]
            })
            .collect()
    }

    /// The controls' draw items, to go over the rest of the UI: nothing
    /// while they aren't shown. In edit mode every control is drawn (a
    /// hidden one faintly), each with its name, under the toolbar.
    pub fn items(&self) -> Vec<UiDrawItem> {
        let mut items = Vec::new();
        if !self.shown() {
            return items;
        }
        let editing = self.editing.as_ref();
        let opacity = self.layout.opacity;
        if editing.is_some() {
            items.push(UiDrawItem::Rectangle(UiRectangle {
                position: [0.0, 0.0],
                size: self.size,
                color: rgba(SURFACE, 0.45),
                color_end: rgba(SURFACE, 0.45),
                ..Default::default()
            }));
        }
        let held = self.held_controls();
        for (index, control) in self.layout.controls.iter().enumerate() {
            let shown = match editing {
                Some(_) => true,
                None => self.appears(control),
            };
            if !shown {
                continue;
            }
            let fade = if control.visible {
                opacity
            } else {
                opacity * 0.35
            };
            let selected = editing.is_some_and(|editing| editing.selected == Some(index));
            let pressed = held.get(&index).copied();
            let on = control.toggle && self.toggled.contains(&control.name);
            self.paint_control(control, fade, pressed, on, selected, &mut items);
            // In edit mode, its name under it where the button doesn't say it.
            if editing.is_some() && control.label != control.name {
                let [cx, cy] = self.centre(control);
                let radius = self.radius(control);
                let font = (radius * 0.28).clamp(11.0, 28.0);
                items.push(text(
                    &control.name,
                    [cx - radius * 2.0, cy + radius + font * 0.2],
                    [radius * 4.0, font * 1.5],
                    font,
                    rgba(if selected { ACCENT_TEXT } else { TEXT }, 0.95),
                ));
            }
        }
        if editing.is_some() {
            self.paint_toolbar(&mut items);
        }
        items
    }

    /// Each control a finger holds, with where a stick's finger is.
    fn held_controls(&self) -> BTreeMap<usize, [f32; 2]> {
        self.fingers
            .values()
            .filter_map(|finger| match finger.claim {
                Claim::Control(index) => Some((index, finger.at)),
                _ => None,
            })
            .collect()
    }

    fn paint_control(
        &self,
        control: &TouchControl,
        fade: f32,
        pressed: Option<[f32; 2]>,
        on: bool,
        selected: bool,
        items: &mut Vec<UiDrawItem>,
    ) {
        let [cx, cy] = self.centre(control);
        let radius = self.radius(control);
        let edge = if selected {
            rgba(ACCENT_TEXT, 1.0)
        } else if on {
            rgba(ACCENT_TEXT, fade)
        } else {
            rgba(EDGE, 0.4 * fade)
        };
        let lit = pressed.is_some() && control.kind == TouchKind::Button;
        let fill = if lit || on {
            rgba(ACCENT, 0.75 * fade)
        } else {
            rgba(SURFACE, 0.55 * fade)
        };
        items.push(circle(
            [cx, cy],
            radius,
            fill,
            edge,
            if selected { 3.0 } else { 2.0 },
        ));
        match control.kind {
            TouchKind::Stick => {
                let knob = radius * KNOB;
                let reach = radius - knob;
                let mut at = [cx, cy];
                if let Some([fx, fy]) = pressed {
                    let [dx, dy] = [fx - cx, fy - cy];
                    let length = dx.hypot(dy);
                    let scale = if length > reach { reach / length } else { 1.0 };
                    at = [cx + dx * scale, cy + dy * scale];
                }
                let knob_fill = if pressed.is_some() {
                    rgba(ACCENT, 0.85 * fade)
                } else {
                    rgba(EDGE, 0.3 * fade)
                };
                items.push(circle(at, knob, knob_fill, rgba(EDGE, 0.5 * fade), 1.5));
            }
            TouchKind::Button => {
                let font = (radius * 0.42).clamp(10.0, 40.0);
                items.push(text(
                    &control.label,
                    [cx - radius, cy - radius],
                    [radius * 2.0, radius * 2.0],
                    font,
                    rgba(TEXT, fade.max(0.5)),
                ));
            }
        }
    }

    fn paint_toolbar(&self, items: &mut Vec<UiDrawItem>) {
        let selected = self.editing.as_ref().and_then(|editing| editing.selected);
        let hidden = selected.is_some_and(|index| !self.layout.controls[index].visible);
        for (button, rect) in self.toolbar() {
            let needs_choice = matches!(
                button,
                EditButton::Smaller | EditButton::Bigger | EditButton::Hide
            );
            let usable = !needs_choice || selected.is_some();
            let at_limit = match button {
                EditButton::Fainter => self.layout.opacity <= OPACITY_RANGE.0 + 0.001,
                EditButton::Bolder => self.layout.opacity >= OPACITY_RANGE.1 - 0.001,
                _ => false,
            };
            let alpha = if usable && !at_limit { 1.0 } else { 0.4 };
            let fill = if button == EditButton::Done {
                rgba(ACCENT, alpha)
            } else {
                rgba(SURFACE, 0.94 * alpha)
            };
            items.push(UiDrawItem::Rectangle(UiRectangle {
                position: [rect.x, rect.y],
                size: [rect.width, rect.height],
                color: fill,
                color_end: fill,
                border_color: rgba(EDGE, 0.12),
                border_width: 1.0,
                border_radius: rect.height * 0.3,
                ..Default::default()
            }));
            items.push(text(
                button.label(hidden),
                [rect.x, rect.y],
                [rect.width, rect.height],
                rect.height * 0.36,
                rgba(TEXT, alpha),
            ));
        }
        let Some(&(_, first)) = self.toolbar().first() else {
            return;
        };
        let hint = if selected.is_some() {
            "Drag to move it. Pinch with a second finger, or use Smaller and Bigger, to size it."
        } else {
            "Touch a control to choose it, then drag it where you want it."
        };
        let font = first.height * 0.32;
        items.push(text(
            hint,
            [0.0, first.y + first.height + font * 0.5],
            [self.size[0], font * 1.6],
            font,
            rgba(TEXT, 0.9),
        ));
    }
}

fn circle(
    centre: [f32; 2],
    radius: f32,
    fill: [f32; 4],
    edge: [f32; 4],
    edge_width: f32,
) -> UiDrawItem {
    UiDrawItem::Rectangle(UiRectangle {
        position: [centre[0] - radius, centre[1] - radius],
        size: [radius * 2.0, radius * 2.0],
        color: fill,
        color_end: fill,
        border_color: edge,
        border_width: edge_width,
        border_radius: radius,
        ..Default::default()
    })
}

fn text(
    text: &str,
    position: [f32; 2],
    size: [f32; 2],
    font_size: f32,
    color: [f32; 4],
) -> UiDrawItem {
    UiDrawItem::Text(UiText {
        position,
        size,
        text: text.to_owned(),
        font_size,
        font_family: FONT.to_owned(),
        color,
        align: TextAlign::Center,
        vertical_align: VerticalAlign::Middle,
        weight: 600,
        ..UiText::default()
    })
}

#[cfg(test)]
#[path = "touch_controls_tests.rs"]
mod tests;
