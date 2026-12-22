//! Limb locks in the Mocap view: hold a leg, an arm or the spine in the
//! shape it has now relative to the hips, as a grip lock holds a hand.

use axcenity_locale::tr;
use axcenity_xr::{BodyShape, Limb, LimbLock, TrackedFrame};

/// Each limb's lock, and the locks made while recording.
#[derive(Clone, Debug, Default)]
pub(in crate::animation) struct LimbLocks {
    /// Locked limbs and the body shape each holds.
    held: Vec<(Limb, BodyShape)>,
    /// Locks closed while recording, in take seconds.
    spans: Vec<LimbLock>,
    /// When each held limb's lock started, in take seconds (recording).
    open: Vec<(Limb, f64)>,
}

impl LimbLocks {
    pub(in crate::animation) fn is_locked(&self, limb: Limb) -> bool {
        self.held.iter().any(|(held, _)| *held == limb)
    }

    /// Locks `limb` in the body's shape in `frame`, or unlocks it. `at` is
    /// the take's time when recording.
    pub(in crate::animation) fn toggle(
        &mut self,
        limb: Limb,
        frame: Option<&TrackedFrame>,
        at: Option<f64>,
    ) -> Result<bool, String> {
        if let Some(i) = self.held.iter().position(|(held, _)| *held == limb) {
            let (_, shape) = self.held.remove(i);
            self.close(limb, shape, at);
            return Ok(false);
        }
        let body = frame.and_then(|frame| frame.body).ok_or(tr(
            "The headset isn't tracking your body, so there's nothing to lock.",
        ))?;
        self.held.push((limb, BodyShape::of(&body)));
        if let Some(at) = at {
            self.open.push((limb, at));
        }
        Ok(true)
    }

    fn close(&mut self, limb: Limb, shape: BodyShape, at: Option<f64>) {
        let Some(i) = self.open.iter().position(|(open, _)| *open == limb) else {
            return;
        };
        let (_, from) = self.open.remove(i);
        if let Some(to) = at
            && to > from
        {
            self.spans.push(LimbLock {
                limb,
                from,
                to,
                shape,
            });
        }
    }

    /// `frame` with the locked limbs held, for the live preview.
    pub(in crate::animation) fn apply(&self, frame: &mut TrackedFrame) {
        if let Some(body) = &mut frame.body {
            for (limb, shape) in &self.held {
                *body = shape.lock(body, *limb);
            }
        }
    }

    pub(in crate::animation) fn start_recording(&mut self) {
        self.spans.clear();
        self.open = self.held.iter().map(|(limb, _)| (*limb, 0.0)).collect();
    }

    pub(in crate::animation) fn finish(&mut self, end: f64) -> Vec<LimbLock> {
        for (limb, shape) in self.held.clone() {
            self.close(limb, shape, Some(end));
        }
        self.open.clear();
        std::mem::take(&mut self.spans)
    }

    pub(in crate::animation) fn cancel(&mut self) {
        self.spans.clear();
        self.open.clear();
    }
}
