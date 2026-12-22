//! The Body page's measurements in real units, and keeping a height (Paul,
//! 2026-12-22, from Humanoit's measuring tools; `docs/editor/character-studio.md`).
//!
//! - **What is measured** is the preview's body as drawn at rest, with its
//!   identity and its body sliders (`anim`'s `measure_body`): its height
//!   from the soles to the crown, and its arms, legs, hands and feet. The
//!   last measurement is kept for the body's model and sliders, so it is
//!   worked out again only when one of them changes.
//! - **A typed height** ("180 cm", "5'11\"") sets the base's height
//!   parameter (the one that drives `BodyHeight`) to whatever value makes
//!   the body that tall, found by halving (`height_for`).
//! - **Keeping a height**: while it's on, an edit that leaves the height
//!   parameter alone (a leg length, a head size, a body type, a preset
//!   without a height) is followed at once by the height parameter that
//!   brings the body back to the kept height, inside the same undo step,
//!   so one undo takes back both. An edit that changes the height
//!   parameter itself (its slider, a typed height, a preset that sets it)
//!   keeps the new height instead. Where the slider's range can't reach
//!   the kept height the slider stops at its end and the status line says
//!   so.

use std::sync::Mutex;

use axcenity_anim::{BodyShape, Measures, height_for, measure_body};
use axcenity_avatar::{AttributeDriver, BaseManifest, Parameter};

use super::{CharacterWorkspace, value_of};

/// Within this of the kept height (metres), the body is left as it is.
const CLOSE_ENOUGH: f32 = 0.0005;

/// The last measurement: the body's model, its sliders, and what they
/// measured.
#[derive(Default)]
pub struct Measured(Mutex<Option<(u64, BodyShape, Measures)>>);

/// The base's height parameter: the one whose value drives `BodyHeight`,
/// with that driver.
pub(super) fn height_parameter(base: &BaseManifest) -> Option<(&Parameter, &AttributeDriver)> {
    base.parameters.iter().find_map(|parameter| {
        parameter
            .attributes
            .iter()
            .find(|driver| driver.attribute == "BodyHeight")
            .map(|driver| (parameter, driver))
    })
}

/// The parameter value that gives `attribute` through `driver` (its
/// `span` read backwards), kept to the parameter's range.
fn value_for(parameter: &Parameter, driver: &AttributeDriver, attribute: f32) -> f32 {
    let to = driver.to.unwrap_or(driver.from);
    let share = if (to[1] - to[0]).abs() > f32::EPSILON {
        (attribute - to[0]) / (to[1] - to[0])
    } else {
        0.0
    };
    let value = driver.from[0] + share * (driver.from[1] - driver.from[0]);
    let [low, high] = parameter.range;
    value.clamp(low.min(high), low.max(high))
}

impl CharacterWorkspace {
    /// The body as shown, measured: `None` before it is drawn, or for a
    /// body without a humanoid skeleton.
    pub fn measures(&self) -> Option<Measures> {
        let (body, model, _, _) = self.body_now()?;
        let shape = self.body_shape(body);
        let mut kept = self
            .measured
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((key, held, measures)) = *kept
            && key == model.key()
            && held == shape
        {
            return Some(measures);
        }
        let measures = measure_body(&model, Some(&shape))?;
        *kept = Some((model.key(), shape, measures));
        Some(measures)
    }

    /// The body sliders on the preview's body MeshPart (all 1 when none
    /// is set).
    fn body_shape(&self, body: axcenity_core::InstanceId) -> BodyShape {
        BodyShape::read(&self.world, body).unwrap_or_else(|| BodyShape::from_values(|_| None))
    }

    /// The height being kept, in metres (`None`: not kept).
    pub fn kept_height(&self) -> Option<f32> {
        self.keep_height
    }

    /// Starts or stops keeping the body's height as it is now.
    pub fn keep_height(&mut self, on: bool) {
        self.keep_height = if on {
            self.measures().map(|measures| measures.height)
        } else {
            None
        };
    }

    /// Sets the height parameter so the body stands `metres` tall (one
    /// undo step), and keeps that height if one is kept.
    pub fn set_height(&mut self, metres: f32) {
        let Some((id, value, reached)) = self.height_value(metres) else {
            self.notice = Some("This body has no height to set.".to_owned());
            return;
        };
        self.set_value(&id, value, false, super::intent::Gesture::Commit);
        if self.keep_height.is_some() {
            self.keep_height = self.measures().map(|measures| measures.height);
        }
        if !reached {
            self.notice = Some(out_of_reach(metres));
        }
    }

    /// The height parameter's ID and the value of it that makes the body
    /// `metres` tall, and whether that value reaches it (`false`: the
    /// slider's end is as near as it goes).
    fn height_value(&self, metres: f32) -> Option<(String, f32, bool)> {
        let library = self.library();
        let base = library.base(&self.description.base)?;
        let (parameter, driver) = height_parameter(base)?;
        let (body, model, _, _) = self.body_now()?;
        let shape = self.body_shape(body);
        let to = driver.to.unwrap_or(driver.from);
        let attribute = height_for(&model, &shape, metres, to)?;
        let value = value_for(parameter, driver, attribute);
        let reached = measure_body(
            &model,
            Some(&shape.with(
                "BodyHeight",
                axcenity_avatar::span(value, driver.from, driver.to),
            )),
        )
        .is_some_and(|measures| (measures.height - metres).abs() < 2.0 * CLOSE_ENOUGH);
        Some((parameter.id.clone(), value, reached))
    }

    /// The height parameter's value in the description shown (`None`: the
    /// base has none).
    pub(super) fn height_setting(&self) -> Option<f32> {
        let library = self.library();
        let base = library.base(&self.description.base)?;
        let (parameter, _) = height_parameter(base)?;
        Some(value_of(&self.description, Some(base), &parameter.id))
    }

    /// After an edit: while a height is kept, brings the body back to it
    /// when the edit left the height parameter alone (`height_before` is
    /// that parameter's value before the edit), or keeps the new height
    /// when the edit changed it. The change goes into the edit's own undo
    /// step (the description is changed in place: the step's start is
    /// what undo goes back to).
    pub(super) fn hold_height(&mut self, height_before: Option<f32>) {
        let Some(kept) = self.keep_height else {
            return;
        };
        if self.comparison.instead().is_some() {
            return;
        }
        if self.height_setting() != height_before {
            self.keep_height = self.measures().map(|measures| measures.height);
            return;
        }
        let Some(now) = self.measures() else {
            return;
        };
        if (now.height - kept).abs() < CLOSE_ENOUGH {
            return;
        }
        let Some((id, value, reached)) = self.height_value(kept) else {
            return;
        };
        self.description.parameters.insert(id, value);
        self.refresh();
        if !reached {
            self.notice = Some(out_of_reach(kept));
        }
    }
}

/// What the status line says when the height slider can't reach `metres`.
fn out_of_reach(metres: f32) -> String {
    axcenity_locale::tr_args(
        "The Height slider stops before {height}: it is at its end.",
        &[("height", &axcenity_anim::centimetres(metres))],
    )
}
