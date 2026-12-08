//! Grip locks in the Mocap view: hold a hand (or some fingers) in the
//! shape it has now, so the take keeps it even when the headset can't see
//! the hand. Toggled from the panel, with `[` and `]`, or by pinching the
//! thumb and little finger of the other hand for half a second.

use axcenity_xr::hands::fingers;
use axcenity_xr::{GripLock, HandJoint, HandShape, HandSide, TrackedFrame};

/// How close the thumb and little fingertips come for a pinch (metres).
const PINCH: f32 = 0.02;
/// How far apart they go before another pinch counts.
const RELEASE: f32 = 0.04;
/// Seconds a pinch is held to toggle.
const PINCH_FOR: f64 = 0.5;

/// Each hand's grip lock, and the locks made while recording.
#[derive(Clone, Debug)]
pub(in crate::animation) struct HandLocks {
    /// The last shape captured for each hand (`[left, right]`, as the
    /// wearer's own hands).
    pub(in crate::animation) shapes: [Option<HandShape>; 2],
    /// Which fingers a lock holds ([`fingers`]).
    pub(in crate::animation) fingers: [u8; 2],
    pub(in crate::animation) locked: [bool; 2],
    /// Locks closed while recording, in take seconds.
    spans: Vec<GripLock>,
    /// When each hand's open lock started, in take seconds (recording).
    open: [Option<f64>; 2],
    /// When each hand started pinching; `None` when not.
    pinch: [Option<f64>; 2],
    /// The pinch already toggled: wait for the fingers to part.
    fired: [bool; 2],
}

impl Default for HandLocks {
    fn default() -> Self {
        Self {
            shapes: [None; 2],
            fingers: [fingers::ALL; 2],
            locked: [false; 2],
            spans: Vec::new(),
            open: [None; 2],
            pinch: [None; 2],
            fired: [false; 2],
        }
    }
}

impl HandLocks {
    /// Locks `side` (in the shape it has now if the headset sees it, else
    /// the last one captured), or unlocks it. `at` is the take's time when
    /// recording. Returns whether it's locked now.
    pub(in crate::animation) fn toggle(
        &mut self,
        side: HandSide,
        frame: Option<&TrackedFrame>,
        at: Option<f64>,
    ) -> Result<bool, String> {
        let s = side.index();
        if self.locked[s] {
            self.close(side, at);
            self.locked[s] = false;
            return Ok(false);
        }
        if let Some(hand) = frame.and_then(|frame| frame.hands[s])
            && hand.trusted(axcenity_xr::ALL_JOINTS)
        {
            self.shapes[s] = Some(HandShape::of(&hand));
        }
        if self.shapes[s].is_none() {
            return Err(format!(
                "Hold your {} hand in view to capture its grip first.",
                side.name().to_lowercase()
            ));
        }
        self.locked[s] = true;
        self.open[s] = at;
        Ok(true)
    }

    /// Changes which fingers `side`'s lock holds (a new lock from `at` if
    /// it's held while recording).
    pub(in crate::animation) fn set_fingers(&mut self, side: HandSide, mask: u8, at: Option<f64>) {
        let s = side.index();
        if self.fingers[s] == mask {
            return;
        }
        if self.locked[s] {
            self.close(side, at);
            self.open[s] = at;
        }
        self.fingers[s] = mask;
    }

    /// Ends `side`'s open lock at `at`, keeping it.
    fn close(&mut self, side: HandSide, at: Option<f64>) {
        let s = side.index();
        if let (Some(from), Some(to), Some(shape)) = (self.open[s].take(), at, self.shapes[s])
            && to > from
            && self.fingers[s] != 0
        {
            self.spans.push(GripLock {
                side,
                fingers: self.fingers[s],
                from,
                to,
                shape,
            });
        }
    }

    /// `frame` with the locked hands held, for the live preview.
    pub(in crate::animation) fn apply(&self, frame: &mut TrackedFrame) {
        for side in HandSide::BOTH {
            let s = side.index();
            if let (true, Some(shape), Some(hand)) =
                (self.locked[s], &self.shapes[s], &mut frame.hands[s])
            {
                *hand = shape.lock(hand, self.fingers[s]);
            }
        }
    }

    /// Recording starts: hands locked now are locked from the start.
    pub(in crate::animation) fn start_recording(&mut self) {
        self.spans.clear();
        for s in 0..2 {
            self.open[s] = self.locked[s].then_some(0.0);
        }
    }

    /// Recording ends at `end` (take seconds): the locks it made. Hands
    /// stay locked for the next recording.
    pub(in crate::animation) fn finish(&mut self, end: f64) -> Vec<GripLock> {
        for side in HandSide::BOTH {
            self.close(side, Some(end));
        }
        std::mem::take(&mut self.spans)
    }

    /// Recording stopped without a take: drop its locks.
    pub(in crate::animation) fn cancel(&mut self) {
        self.spans.clear();
        self.open = [None; 2];
    }

    /// Watches for the pinch gesture in `frame` (`now`, any clock in
    /// seconds): the hand whose lock should toggle, if one just fired. A
    /// hand pinches to toggle the *other* hand, the one holding the grip.
    pub(in crate::animation) fn gesture(
        &mut self,
        frame: &TrackedFrame,
        now: f64,
    ) -> Option<HandSide> {
        let mut fire = None;
        for side in HandSide::BOTH {
            let s = side.index();
            let gap = frame.hands[s]
                .filter(|hand| {
                    hand.is_tracked(HandJoint::ThumbTip) && hand.is_tracked(HandJoint::LittleTip)
                })
                .map(|hand| {
                    hand.position(HandJoint::ThumbTip)
                        .distance(hand.position(HandJoint::LittleTip))
                });
            match gap {
                Some(gap) if gap < PINCH && !self.locked[s] => {
                    let since = *self.pinch[s].get_or_insert(now);
                    if now - since >= PINCH_FOR && !self.fired[s] {
                        self.fired[s] = true;
                        fire = Some(side.other());
                    }
                }
                Some(gap) if gap < RELEASE => {}
                _ => {
                    self.pinch[s] = None;
                    self.fired[s] = false;
                }
            }
        }
        fire
    }

    /// How far into a pinch `side` is, 0 to 1, for feedback.
    pub(in crate::animation) fn pinching(&self, side: HandSide, now: f64) -> Option<f32> {
        let s = side.index();
        let since = self.pinch[s]?;
        (!self.fired[s]).then(|| ((now - since) / PINCH_FOR).clamp(0.0, 1.0) as f32)
    }
}
