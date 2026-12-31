//! Which lamps get a layer of the shadow maps (2026-12-31).
//!
//! The maps hold only a few lamps (Medium 2 spot and 1 point, High 4 and 2,
//! Ultra 8 and 4). Until 2026-12-31 they went to the lamps nearest the
//! camera whose reach touched the view, handed out again each frame: a lamp
//! upstairs or in the next room, nearer than the lamp in plain sight, took
//! the layer, and as the camera moved and the order changed, lamps swapped
//! layers, their shadows appearing and vanishing at once and their layers
//! drawn again.
//!
//! Now each lamp that casts shadows and reaches the view is scored by the
//! light it puts on what's seen ([`score`]), and the layers are kept:
//!
//! - A lamp keeps its layer, the same one, for as long as it reaches the
//!   view, so its kept shadow view (`lamp_shadows.rs`) stays good.
//! - A free layer goes to the best scored lamp without one.
//! - With every layer held, the best lamp without one takes the weakest
//!   holder's only once it has scored [`BETTER_BY`] times as much for
//!   [`BETTER_FOR`] seconds: the holder's shadow fades out over [`FADE`]
//!   seconds, then the newcomer's fades in over as long.
//! - A light the player carries or drives (a torch, headlights) always
//!   keeps its layer.
//!
//! A frame whose time doesn't move on from the last (a still picture, a
//! test) chooses afresh by score, with no fades.

use rustc_hash::FxHashMap;

/// How many times the weakest holder's score a lamp must score to take
/// its layer.
pub(super) const BETTER_BY: f32 = 1.5;
/// For how long, in seconds.
pub(super) const BETTER_FOR: f32 = 0.5;
/// Seconds a shadow takes to fade out of a layer, or into it.
pub(super) const FADE: f32 = 0.25;
/// A frame further than this after the last (seconds), or at the same
/// time or before it, chooses afresh.
const GAP: f32 = 1.0;

/// A lamp that could hold a layer this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Candidate {
    /// Which lamp it is from frame to frame.
    pub id: u64,
    /// The light it puts on what's seen ([`score`]).
    pub score: f32,
    pub carried: bool,
}

/// A layer's lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Holder {
    id: u64,
    /// How much of its shadow shows, from 0 to 1.
    fade: f32,
    /// Fading out, to give its layer to another.
    leaving: bool,
}

/// The layers of one shadow map (a spot or a point map), kept between
/// frames.
#[derive(Clone, Debug, Default)]
pub(super) struct Layers {
    holders: Vec<Holder>,
    /// Since when each lamp without a layer has scored well enough to take
    /// one.
    better_since: FxHashMap<u64, f32>,
}

/// Both maps' layers, and the time of the frame they were last chosen for.
#[derive(Clone, Debug, Default)]
pub(super) struct LampSlots {
    pub(super) spot: Layers,
    pub(super) point: Layers,
    pub(super) time: Option<f32>,
}

/// Whether the layers go to the nearest lamps afresh each frame, as until
/// 2026-12-31: `AXCENITY_NEAREST_LAMP_SHADOWS` asks for it, to compare.
pub(super) fn nearest_first() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("AXCENITY_NEAREST_LAMP_SHADOWS").is_some())
}

impl LampSlots {
    /// How far on from the last frame `time` is, in seconds, or `None` to
    /// choose afresh; and keeps `time`.
    pub(super) fn step(&mut self, time: f32) -> Option<f32> {
        if nearest_first() {
            return None;
        }
        let step = self
            .time
            .map(|last| time - last)
            .filter(|&step| step > 0.0 && step <= GAP);
        self.time = Some(time);
        step
    }
}

/// Which lamp `light` is, for one with no ID ([`crate::Light::id`]): by
/// where it is and how far it reaches, so a lamp that stays put is the
/// same lamp from frame to frame.
pub(super) fn id_by_place(light: &crate::Light) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = rustc_hash::FxHasher::default();
    (
        light.position.to_array().map(f32::to_bits),
        light.range.to_bits(),
    )
        .hash(&mut hasher);
    hasher.finish() | 1
}

/// The light a lamp puts on what's seen, for which lamps get layers: how
/// bright it is, times how much of the screen its reach covers (`share`,
/// 0 to 1), times how near the camera it is for its range, doubled while
/// it's itself in view, and a tenth of that when it's in a room the camera
/// isn't in (it lights the view only through the room's openings).
pub(super) fn score(
    brightness: f32,
    share: f32,
    distance: f32,
    range: f32,
    in_view: bool,
    other_room: bool,
) -> f32 {
    let near = range * range / (range * range + 4.0 * distance * distance);
    let seen = if in_view { 2.0 } else { 1.0 };
    let room = if other_room { 0.1 } else { 1.0 };
    brightness.max(0.0) * share.clamp(0.0, 1.0) * near * seen * room
}

/// Chooses which of `candidates` hold `layers`'s `count` layers this frame,
/// `step` seconds on from the last (`None`: afresh). Gives each layer, in
/// order, its candidate's index and how much of its shadow shows.
pub(super) fn choose(
    layers: &mut Layers,
    candidates: &[Candidate],
    count: usize,
    step: Option<f32>,
) -> Vec<(usize, f32)> {
    // The best first: carried lights, then by score.
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&candidates[a], &candidates[b]);
        b.carried.cmp(&a.carried).then(b.score.total_cmp(&a.score))
    });
    let index_of = |id: u64| candidates.iter().position(|c| c.id == id);
    let Some(step) = step else {
        layers.better_since.clear();
        layers.holders = (order.iter().take(count))
            .map(|&k| Holder {
                id: candidates[k].id,
                fade: 1.0,
                leaving: false,
            })
            .collect();
        return order.iter().take(count).map(|&k| (k, 1.0)).collect();
    };
    let fading = step / FADE;
    // Those out of view, or gone, give their layers up at once, and those
    // that have faded out, theirs: the best without one take them, in the
    // same places, so the others keep theirs.
    let mut slots: Vec<Option<Holder>> = (layers.holders.iter().enumerate())
        .map(|(k, &holder)| {
            let mut holder = holder;
            if holder.leaving {
                holder.fade -= fading;
            } else {
                holder.fade = (holder.fade + fading).min(1.0);
            }
            let gone = index_of(holder.id).is_none() || k >= count;
            (!gone && !(holder.leaving && holder.fade <= 0.0)).then_some(holder)
        })
        .collect();
    while slots.len() < count {
        slots.push(None);
    }
    let held = |slots: &[Option<Holder>], id: u64| slots.iter().flatten().any(|h| h.id == id);
    let mut waiting = order.iter().map(|&k| &candidates[k]);
    for k in 0..slots.len() {
        if slots[k].is_some() {
            continue;
        }
        if let Some(candidate) = waiting.by_ref().find(|c| !held(&slots, c.id)) {
            slots[k] = Some(Holder {
                id: candidate.id,
                fade: 0.0,
                leaving: false,
            });
        }
    }
    // Layers left free: the last held moves into each.
    while let Some(free) = slots.iter().position(Option::is_none) {
        slots.swap_remove(free);
    }
    layers.holders = slots.into_iter().flatten().collect();
    let held = |layers: &Layers, id: u64| layers.holders.iter().any(|h| h.id == id);
    // Every layer held, none leaving: the best without one may take the
    // weakest holder's.
    let best = order
        .iter()
        .map(|&k| &candidates[k])
        .find(|candidate| !held(layers, candidate.id));
    let leaving = layers.holders.iter().any(|h| h.leaving);
    let weakest = (layers.holders.iter_mut())
        .filter(|holder| !holder.leaving)
        .filter_map(|holder| {
            let candidate = candidates[index_of(holder.id)?];
            (!candidate.carried).then_some((holder, candidate.score))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b));
    let mut keep = None;
    if let (Some(best), Some((weakest, weakest_score)), false) = (best, weakest, leaving) {
        if best.carried || best.score > weakest_score * BETTER_BY {
            let since = *layers.better_since.entry(best.id).or_insert(0.0);
            let waited = since + step;
            if best.carried || waited >= BETTER_FOR {
                weakest.leaving = true;
            } else {
                keep = Some((best.id, waited));
            }
        }
    }
    // Only the one waiting its turn keeps counting.
    layers.better_since.clear();
    if let Some((id, waited)) = keep {
        layers.better_since.insert(id, waited);
    }
    (layers.holders.iter())
        .filter_map(|holder| Some((index_of(holder.id)?, holder.fade.clamp(0.0, 1.0))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(id: u64, score: f32) -> Candidate {
        Candidate {
            id,
            score,
            carried: false,
        }
    }

    #[test]
    fn a_lamp_keeps_its_layer_until_a_far_better_one_has_waited_then_fades_over() {
        let mut layers = Layers::default();
        let frame = 1.0 / 60.0;
        // Afresh: the best two of three.
        let lamps = [lamp(1, 5.0), lamp(2, 3.0), lamp(3, 1.0)];
        let held = choose(&mut layers, &lamps, 2, None);
        assert_eq!(held, vec![(0, 1.0), (1, 1.0)]);
        // A little better than the weakest holder: no swap, however long.
        let lamps = [lamp(1, 5.0), lamp(2, 3.0), lamp(3, 4.0)];
        for _ in 0..120 {
            let held = choose(&mut layers, &lamps, 2, Some(frame));
            assert_eq!(held, vec![(0, 1.0), (1, 1.0)]);
        }
        // Far better: still no swap for half a second.
        let lamps = [lamp(1, 5.0), lamp(2, 3.0), lamp(3, 9.0)];
        let mut frames = 0;
        let mut fades = Vec::new();
        loop {
            frames += 1;
            let held = choose(&mut layers, &lamps, 2, Some(frame));
            if let Some(&(_, fade)) = held.iter().find(|(k, _)| *k == 1) {
                fades.push(fade);
            }
            if held.iter().any(|(k, _)| *k == 2) {
                break;
            }
            assert!(frames < 120, "{held:?}");
        }
        let waited = frames as f32 * frame;
        assert!(
            waited >= BETTER_FOR + FADE - 0.05,
            "{waited} s: it waited, then the old shadow faded out"
        );
        // The old shadow faded out, not off at once.
        assert!(fades.iter().any(|&f| f > 0.3 && f < 0.7), "{fades:?}");
        // And the new one fades in.
        let held = choose(&mut layers, &lamps, 2, Some(frame));
        let new = held.iter().find(|(k, _)| *k == 2).unwrap().1;
        assert!(new < 0.5, "{held:?}");
        // The first lamp kept its layer, the first, throughout.
        assert_eq!(held[0], (0, 1.0));
    }

    #[test]
    fn a_carried_light_always_holds_a_layer() {
        let mut layers = Layers::default();
        let torch = Candidate {
            id: 9,
            score: 0.01,
            carried: true,
        };
        let held = choose(&mut layers, &[lamp(1, 5.0), torch], 1, None);
        assert_eq!(held, vec![(1, 1.0)]);
        for _ in 0..60 {
            let held = choose(&mut layers, &[lamp(1, 50.0), torch], 1, Some(0.016));
            assert_eq!(held, vec![(1, 1.0)]);
        }
    }

    #[test]
    fn a_lamp_in_plain_sight_scores_above_a_nearer_one_in_another_room() {
        let in_sight = score(1.0, 0.6, 6.0, 14.0, true, false);
        let upstairs = score(1.0, 1.0, 3.0, 14.0, false, true);
        assert!(in_sight > upstairs * 3.0, "{in_sight} {upstairs}");
    }
}
