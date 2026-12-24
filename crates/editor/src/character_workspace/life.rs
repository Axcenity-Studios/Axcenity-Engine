//! The preview's life (Paul, 2026-12-24: the character "seems a little too
//! static"; make it feel alive, as a living character in a life simulation
//! game does, natural and not forced). The preview's FaceControls
//! ([`PREVIEW_FACE`](super::PREVIEW_FACE)) is on whenever the character is
//! alive, with the engine's character life (`anim` `face_life.rs`): varied
//! blinks, the face never quite still, glances, the head after the eyes,
//! breathing. Here the studio adds what only it knows:
//!
//! - **Where the eyes look**: at the pointer while it moves over the
//!   viewport, else at the camera (the person), glancing away now and
//!   then and coming back (the engine's GlanceAway).
//! - **Small reactions to changes**: wearing something, new hair, a body
//!   change or a roll of Randomize gets a glance at it and a brief, faint
//!   expression (pleased, or a little surprised), at most every few
//!   seconds and never over an expression the Expressions page shows.
//! - **How alive** ([`Life`]): Natural, Subtle or Hold still, a menu in the
//!   bar under the viewport, kept with the person's favourites. Hold still
//!   is for posing and pictures: no blinks, glances or breathing, and the
//!   body's motion pauses where it is (its Animator's `Speed` 0; the face
//!   still eases into an expression the page shows). Picking a motion
//!   while held lets go of the hold, back to the life before it. (Paul's
//!   PC, 2026-12-24: with only the face held, the Idle's head sway went
//!   on.)
//!
//! All of it is editor state: never in the description, an undo step or
//! a saved character. The workspace starts still (so pictures, tests and
//! the round trip see the plain character); the interactive studio wakes
//! it on its first frame with the person's choice.

use axcenity_core::face::ExpressionPlay;
use axcenity_core::{InstanceId, Value, Vector3};
use axcenity_locale::tr;
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui::{Pos2, Rect};

use super::CharacterWorkspace;

/// How alive the preview is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Life {
    /// Blinks, glances, breathing and small movements as a person's.
    Natural,
    /// The same, quieter.
    Subtle,
    /// Nothing moves by itself, the body's motion paused: for posing and
    /// pictures.
    #[default]
    Still,
}

impl Life {
    pub const ALL: [Life; 3] = [Life::Natural, Life::Subtle, Life::Still];

    pub fn label(self) -> &'static str {
        match self {
            Life::Natural => tr("Natural"),
            Life::Subtle => tr("Subtle"),
            Life::Still => tr("Hold still"),
        }
    }

    /// What it does, for its menu row.
    pub fn about(self) -> &'static str {
        match self {
            Life::Natural => tr(
                "The character blinks, breathes, glances at you and the pointer and reacts to changes",
            ),
            Life::Subtle => tr("The same, quieter"),
            Life::Still => tr(
                "Nothing moves by itself: the face and body pause where they are, for posing and pictures",
            ),
        }
    }

    /// Its name in the favourites file.
    pub fn key(self) -> &'static str {
        match self {
            Life::Natural => "natural",
            Life::Subtle => "subtle",
            Life::Still => "still",
        }
    }

    pub fn from_key(key: &str) -> Option<Life> {
        Life::ALL.into_iter().find(|life| life.key() == key)
    }

    /// The FaceControls' Liveliness and IdleMotion.
    fn amounts(self) -> (f64, f64) {
        match self {
            Life::Natural => (0.7, 0.5),
            Life::Subtle => (0.35, 0.3),
            Life::Still => (0.0, 0.0),
        }
    }
}

/// What the preview reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum React {
    /// Something worn (clothes, shoes, a variant or colour of one).
    Clothes,
    /// New hair.
    Hair,
    /// The body changed (a slider let go, a body picked, a preset).
    Body,
    /// Randomize: a little surprised.
    Surprise,
}

/// The eyes follow the pointer this many seconds after it last moved, then
/// go back to the camera.
const POINTER_FOR: f64 = 2.0;
/// A reaction lasts this long (the glance and the expression's hold).
const REACTION_FOR: f64 = 1.2;
/// The least time between reactions.
const REACTION_GAP: f64 = 3.0;
/// The order the studio's own reaction expressions are set with, far
/// above the page's, so they're told apart (priority -1 keeps them under).
const REACTION_PRIORITY: i32 = -1;

/// The preview's life between frames.
#[derive(Clone, Debug)]
pub struct Living {
    /// Seconds the preview has run (the studio's own clock).
    clock: f64,
    /// Where the pointer points over the character, and when it last moved.
    pointer: Option<(Vec3, f64)>,
    /// The reaction going on: where it looks and when it ends.
    reaction: Option<(Vec3, f64)>,
    /// When the last reaction started.
    reacted: Option<f64>,
    /// The person's choice was read (the studio's first frame).
    woken: bool,
    /// The person chose Hold still: the body's motion pauses too. (The
    /// workspace's own still start, for tests and pictures, doesn't.)
    held: bool,
    /// The life before Hold still, to go back to.
    unheld: Life,
}

impl Default for Living {
    fn default() -> Self {
        Self {
            clock: 0.0,
            pointer: None,
            reaction: None,
            reacted: None,
            woken: cfg!(test),
            held: false,
            unheld: Life::Natural,
        }
    }
}

impl CharacterWorkspace {
    /// How alive the preview is now.
    pub fn life(&self) -> Life {
        self.life
    }

    /// Sets how alive the preview is; `keep` writes it to the favourites
    /// file (the person picked it).
    pub(super) fn set_life(&mut self, life: Life, keep: bool) {
        if life == Life::Still && self.life != Life::Still {
            self.living.unheld = self.life;
        }
        self.life = life;
        self.living.held = life == Life::Still;
        if keep {
            super::presets::write_life(&self.folder, life.key());
        }
        if life == Life::Still {
            self.living.reaction = None;
            self.end_reaction();
        }
        self.sync_preview_face(false);
        self.hold_body();
    }

    /// Whether the person holds the preview still (body and all).
    #[cfg(test)]
    pub(super) fn held(&self) -> bool {
        self.living.held
    }

    /// A motion was picked while held: back to the life before the hold.
    pub(super) fn let_go(&mut self) {
        if self.living.held {
            self.set_life(self.living.unheld, true);
        }
    }

    /// Pauses the body's motion while held, outside the face preview
    /// (whose own Idle switch says whether the body moves), and lets it go
    /// on otherwise.
    fn hold_body(&mut self) {
        let paused = self.living.held && self.face_view.is_none();
        self.pause_previews(paused);
    }

    /// The studio's first frame: the preview comes alive with the person's
    /// choice (Natural until they pick another). Tests that drive the
    /// studio's frame keep the still character they were written for
    /// (`Living::default` is woken in a test build); `life_tests.rs` wakes
    /// it with [`wake_for_test`](Self::wake_for_test).
    pub(super) fn wake(&mut self) {
        if std::mem::replace(&mut self.living.woken, true) {
            return;
        }
        let life = super::presets::read_life(&self.folder)
            .and_then(|key| Life::from_key(&key))
            .unwrap_or(Life::Natural);
        self.set_life(life, false);
    }

    /// Wakes the preview as the studio's first frame does, in a test.
    #[cfg(test)]
    pub(super) fn wake_for_test(&mut self) {
        self.living.woken = false;
        self.wake();
    }

    /// The pointer is at `point` over the viewport `rect` (by this frame's
    /// camera), or not over it.
    pub(super) fn point_at(&mut self, point: Option<Pos2>, rect: Rect) {
        let Some(point) = point else {
            return;
        };
        let Some(head) = self.head() else {
            return;
        };
        let camera = self.orbit.camera();
        let view = axcenity_scene::CameraView::new(camera, rect.width() / rect.height().max(1.0));
        let screen = Vec2::new(
            (point.x - rect.center().x) / (rect.width() * 0.5),
            (rect.center().y - point.y) / (rect.height() * 0.5),
        );
        let ray = view.ray(screen);
        // The point as far off as the face is: what the person points at
        // there.
        let at = ray.origin + ray.direction * camera.position.distance(head);
        let moved = self
            .living
            .pointer
            .is_none_or(|(was, _)| was.distance(at) > 0.005);
        if moved {
            self.living.pointer = Some((at, self.living.clock));
        }
    }

    /// Reacts to a change, if the preview is alive and hasn't just.
    pub(super) fn react(&mut self, to: React) {
        if self.life == Life::Still || self.face_view.is_some() {
            return;
        }
        let clock = self.living.clock;
        if self
            .living
            .reacted
            .is_some_and(|reacted| clock - reacted < REACTION_GAP)
        {
            return;
        }
        let Some(head) = self.head() else {
            return;
        };
        // The character faces -Z: in front of it is toward -Z.
        let (look, expression) = match to {
            React::Clothes => (head + Vec3::new(0.0, -0.75, -0.3), Some(("Proud", 0.35))),
            React::Hair => (head + Vec3::new(0.15, 0.3, -0.35), Some(("Happy", 0.3))),
            React::Body => (head + Vec3::new(0.0, -0.95, -0.25), None),
            React::Surprise => (self.orbit.camera().position, Some(("Surprised", 0.3))),
        };
        self.living.reacted = Some(clock);
        self.living.reaction = Some((look, clock + REACTION_FOR));
        self.sync_preview_face(false);
        // An expression the page shows is the person's: nothing goes over
        // it.
        let (Some((name, intensity)), None) = (expression, &self.expression) else {
            return;
        };
        let Some(face) = self.preview_face() else {
            return;
        };
        if let Some(state) = self.world.face_mut(face) {
            state
                .expressions
                .retain(|play| play.priority != REACTION_PRIORITY);
            let order = state.next_order;
            state.next_order += 1;
            state.expressions.push(ExpressionPlay {
                name: name.to_owned(),
                intensity,
                target_intensity: intensity,
                presence: 0.0,
                target_presence: 1.0,
                transition: Some(0.35),
                weight: 1.0,
                priority: REACTION_PRIORITY,
                asymmetry: 0.0,
                order,
            });
        }
    }

    /// Lets the reaction's expression go.
    fn end_reaction(&mut self) {
        let Some(face) = self.preview_face() else {
            return;
        };
        if let Some(state) = self.world.face_mut(face) {
            for play in &mut state.expressions {
                if play.priority == REACTION_PRIORITY {
                    play.target_presence = 0.0;
                    play.transition = Some(0.6);
                }
            }
        }
    }

    /// Before each step: the life's clock, the reaction's end and where
    /// the eyes look.
    pub(super) fn live(&mut self, seconds: f64) {
        self.living.clock += seconds;
        let clock = self.living.clock;
        // (A new body or a face preview opened or closed since.)
        self.hold_body();
        if self.living.reaction.is_some_and(|(_, ends)| clock >= ends) {
            self.living.reaction = None;
            self.end_reaction();
        }
        // A new or opened character is a new body: its face comes with it.
        if self.life != Life::Still && self.preview_face().is_none() {
            self.sync_preview_face(false);
        }
        let Some(face) = self.preview_face() else {
            return;
        };
        let alive = match &self.face_view {
            Some(view) => view.idle,
            None => self.life != Life::Still,
        };
        if !alive {
            return;
        }
        let pointer = self
            .living
            .pointer
            .filter(|(_, when)| clock - when < POINTER_FOR)
            .map(|(at, _)| at);
        let at = self
            .living
            .reaction
            .map(|(look, _)| look)
            .or(pointer)
            .unwrap_or_else(|| self.orbit.camera().position);
        let _ = self.world.set_property(
            face,
            "GazePosition",
            Value::Vector3(Vector3::new(at.x, at.y, at.z)),
        );
    }

    /// The preview's FaceControls, if it has one.
    pub(super) fn preview_face(&self) -> Option<InstanceId> {
        self.preview_face_controls()
    }

    /// The life's settings for the preview's FaceControls `face`: how
    /// alive (the face preview's Idle, or the studio's [`Life`]), and
    /// where the eyes look.
    pub(super) fn set_life_on(&mut self, face: InstanceId) {
        let (blink, (liveliness, idle)) = match &self.face_view {
            // The face preview holds the face still unless asked; asked,
            // it is as alive as Natural.
            Some(view) => (
                view.blink,
                if view.idle {
                    Life::Natural.amounts()
                } else {
                    (0.0, 0.0)
                },
            ),
            None => (self.life != Life::Still, self.life.amounts()),
        };
        let looks = liveliness > 0.0;
        for (property, value) in [
            ("BlinkEnabled", Value::Bool(blink)),
            ("IdleMotion", Value::Number(idle)),
            ("Liveliness", Value::Number(liveliness)),
            (
                "GazeMode",
                Value::String(if looks { "Position" } else { "Animation" }.into()),
            ),
        ] {
            let _ = self.world.set_property(face, property, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_life_has_a_key_that_reads_back() {
        for life in Life::ALL {
            assert_eq!(Life::from_key(life.key()), Some(life));
            assert!(!life.label().is_empty() && !life.about().is_empty());
        }
        assert_eq!(Life::from_key("lively"), None);
        assert_eq!(Life::Still.amounts(), (0.0, 0.0));
        assert!(Life::Natural.amounts().0 > Life::Subtle.amounts().0);
    }
}
