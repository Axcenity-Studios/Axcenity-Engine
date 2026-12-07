//! Hands: each finger's Curl and Spread, worked out from where the hand's
//! bones are at rest, so they mean the same on any skeleton whatever way
//! its bones' own axes point, and on either hand.
//!
//! A hand's frame comes from its rest pose: the way the fingers point
//! (from the wrist to the knuckles), across the knuckles (from the little
//! finger to the index) and the palm's side. Curling turns each bone of a
//! finger about the line across that finger, toward the palm; spreading
//! turns its first bone about the palm's normal. Both are kept in each
//! bone's parent's space, so they follow the hand wherever it's turned.
//!
//! A finger's state is the angle each of its bones is curled (degrees)
//! and its spread (degrees). Its Curl is how far those angles are of a
//! full fist's; moving Curl adds the same share of a fist to each bone,
//! so a bone turned by hand keeps its difference.

use axcenity_anim::ik;
use axcenity_anim::{Digit, HumanBone, HumanoidMap, Segment, Side};
use axcenity_assets::{BoneTransform, Rig};
use axcenity_render::glam::{Mat4, Quat, Vec3};
use eframe::egui;

use crate::theme::icons;

/// How far each bone of a finger turns for a fist (degrees), from the
/// hand out.
pub const FIST: [f32; 3] = [85.0, 100.0, 70.0];
/// The same for the thumb.
pub const THUMB_FIST: [f32; 3] = [35.0, 45.0, 70.0];
/// How far a finger spreads at Spread 1 (degrees).
pub const SPREAD: f32 = 20.0;
/// How far the thumb spreads at Spread 1 (degrees).
pub const THUMB_SPREAD: f32 = 35.0;
/// The Curl slider's range: a little bent back, to a fist.
pub const CURL_RANGE: std::ops::RangeInclusive<f32> = -0.15..=1.0;
/// The Spread slider's range.
pub const SPREAD_RANGE: std::ops::RangeInclusive<f32> = -1.0..=1.0;

/// One finger's bones and the axes it curls and spreads about.
#[derive(Clone, Debug, PartialEq)]
pub struct FingerRig {
    pub digit: Digit,
    /// Its bones from the hand out (a finger may lack its last ones).
    pub bones: [Option<usize>; 3],
    /// Each bone's curl axis, in its parent's space at rest.
    curl: [Vec3; 3],
    /// The first bone's spread axis, in its parent's space at rest.
    spread: Vec3,
}

impl FingerRig {
    /// A fist's angle for each of its bones.
    pub fn fist(&self) -> [f32; 3] {
        match self.digit {
            Digit::Thumb => THUMB_FIST,
            _ => FIST,
        }
    }

    /// How far Spread 1 turns it.
    pub fn spread_range(&self) -> f32 {
        match self.digit {
            Digit::Thumb => THUMB_SPREAD,
            _ => SPREAD,
        }
    }

    /// Which way Spread turns it, so positive always spreads the hand open:
    /// the thumb, index and middle toward the thumb's side, the ring and
    /// little fingers toward the other.
    pub fn spread_sign(&self) -> f32 {
        match self.digit {
            Digit::Ring | Digit::Little => -1.0,
            _ => 1.0,
        }
    }
}

/// A finger's state: each bone's curl and its spread, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FingerPose {
    pub angles: [f32; 3],
    pub spread: f32,
}

impl FingerPose {
    /// `curl` (0 straight, 1 a fist) and `spread` (-1 to 1) on `finger`.
    pub fn of(finger: &FingerRig, curl: f32, spread: f32) -> Self {
        let fist = finger.fist();
        Self {
            angles: [fist[0] * curl, fist[1] * curl, fist[2] * curl],
            spread: spread * finger.spread_range() * finger.spread_sign(),
        }
    }

    /// Its Curl: how far it is of a fist, over its bones.
    pub fn curl(&self, finger: &FingerRig) -> f32 {
        let fist = finger.fist();
        let (mut got, mut full) = (0.0, 0.0);
        for (index, bone) in finger.bones.iter().enumerate() {
            if bone.is_some() {
                got += self.angles[index];
                full += fist[index];
            }
        }
        if full > 0.0 { got / full } else { 0.0 }
    }

    /// Its Spread, -1 to 1.
    pub fn spread_amount(&self, finger: &FingerRig) -> f32 {
        self.spread / finger.spread_range() * finger.spread_sign()
    }

    /// The same with Curl moved to `curl`: each bone gets that much more
    /// (or less) of a fist, keeping what was turned by hand.
    pub fn with_curl(mut self, finger: &FingerRig, curl: f32) -> Self {
        let by = curl - self.curl(finger);
        let fist = finger.fist();
        for (angle, full) in self.angles.iter_mut().zip(fist) {
            *angle += by * full;
        }
        self
    }

    /// The same with Spread set to `spread` (-1 to 1).
    pub fn with_spread(mut self, finger: &FingerRig, spread: f32) -> Self {
        self.spread = spread * finger.spread_range() * finger.spread_sign();
        self
    }
}

/// A whole hand's fingers' states, thumb first: what a hand preset, the
/// hand-pose library and Mirror carry. The same numbers mean the same
/// pose on either hand of any skeleton.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandPose {
    pub fingers: [FingerPose; 5],
}

/// A hand's bones and fingers.
#[derive(Clone, Debug, PartialEq)]
pub struct HandRig {
    pub side: Side,
    pub hand: usize,
    /// Thumb to little finger; `None` for a finger the skeleton hasn't got.
    pub fingers: [Option<FingerRig>; 5],
}

/// The hands of `rig` that have fingers, left first.
pub fn hands(rig: &Rig) -> Vec<HandRig> {
    let map = HumanoidMap::detect(&rig.bones);
    let rest = rig.world(&[]);
    let joint = |bone: usize| rest[bone].w_axis.truncate();
    let turn = |bone: Option<usize>| {
        bone.map_or(Quat::IDENTITY, |bone| {
            rest[bone].to_scale_rotation_translation().1.normalize()
        })
    };
    let mut out = Vec::new();
    for side in [Side::Left, Side::Right] {
        let Some(hand) = map.get(HumanBone::hand(side)) else {
            continue;
        };
        let bones =
            |digit| Segment::ALL.map(|segment| map.get(HumanBone::Finger(side, digit, segment)));
        let knuckles: Vec<Vec3> = [Digit::Index, Digit::Middle, Digit::Ring, Digit::Little]
            .into_iter()
            .filter_map(|digit| bones(digit)[0])
            .map(joint)
            .collect();
        if knuckles.is_empty() {
            continue;
        }
        let wrist = joint(hand);
        let middle = knuckles.iter().copied().sum::<Vec3>() / knuckles.len() as f32;
        let along = (middle - wrist).normalize_or_zero();
        // Across the knuckles, from the little finger toward the index.
        let first = knuckles[0];
        let last = knuckles[knuckles.len() - 1];
        let mut across = (first - last).normalize_or_zero();
        if across == Vec3::ZERO {
            // One finger: across the hand from it toward the thumb.
            let thumb = bones(Digit::Thumb)[0].map(joint).unwrap_or(first);
            across = (thumb - middle).normalize_or_zero();
        }
        // Each side's palm faces the way the fingers curl: with the hand's
        // own way and the index's side, the cross product picks a side
        // that mirrors between hands.
        let sign = match side {
            Side::Left => 1.0,
            Side::Right => -1.0,
        };
        let palm = (along.cross(across) * sign).normalize_or_zero();
        if palm == Vec3::ZERO {
            continue;
        }
        let fingers = Digit::ALL.map(|digit| {
            let bones = bones(digit);
            let first = bones[0]?;
            let next = bones[1].or(bones[2]).map(joint);
            let mut points = match next {
                Some(next) => next - joint(first),
                None => joint(first) - wrist,
            }
            .normalize_or_zero();
            if points == Vec3::ZERO {
                points = along;
            }
            let mut curl_axis = points.cross(palm).normalize_or_zero();
            if curl_axis == Vec3::ZERO {
                curl_axis = across;
            }
            // Square to the curl axis, so a finger's curl and spread read
            // back apart exactly (the thumb's would mix otherwise).
            let spread_axis = points.cross(across).normalize_or(palm);
            let spread_axis =
                (spread_axis - curl_axis * spread_axis.dot(curl_axis)).normalize_or(palm);
            let local = |bone: Option<usize>, axis: Vec3| {
                let parent = bone.and_then(|bone| rig.bones[bone].parent);
                turn(parent).inverse() * axis
            };
            Some(FingerRig {
                digit,
                bones,
                curl: bones.map(|bone| local(bone, curl_axis)),
                spread: local(Some(first), spread_axis),
            })
        });
        out.push(HandRig {
            side,
            hand,
            fingers,
        });
    }
    out
}

/// The signed angle (degrees) `turn` makes about `axis`, its twist.
fn twist(turn: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(turn.x, turn.y, turn.z).dot(axis.normalize_or_zero());
    let mut angle = 2.0 * along.atan2(turn.w);
    if angle > std::f32::consts::PI {
        angle -= std::f32::consts::TAU;
    } else if angle < -std::f32::consts::PI {
        angle += std::f32::consts::TAU;
    }
    angle.to_degrees()
}

impl HandRig {
    /// Every finger bone of the hand.
    pub fn bones(&self) -> Vec<usize> {
        self.fingers
            .iter()
            .flatten()
            .flat_map(|finger| finger.bones.iter().flatten().copied())
            .collect()
    }

    pub fn finger(&self, digit: Digit) -> Option<&FingerRig> {
        self.fingers.iter().flatten().find(|f| f.digit == digit)
    }

    /// The state of `finger` in `pose`, read back from its bones.
    pub fn read_finger(&self, rig: &Rig, pose: &[BoneTransform], finger: &FingerRig) -> FingerPose {
        let mut read = FingerPose::default();
        for (index, bone) in finger.bones.iter().enumerate() {
            let Some(bone) = *bone else {
                continue;
            };
            let rest = rig.bones[bone].rest.rotation;
            let now = pose.get(bone).map_or(rest, |b| b.rotation);
            let delta = (now * rest.inverse()).normalize();
            let curl = twist(delta, finger.curl[index]);
            read.angles[index] = curl;
            if index == 0 {
                let unbent =
                    delta * Quat::from_axis_angle(finger.curl[0], curl.to_radians()).inverse();
                read.spread = twist(unbent, finger.spread);
            }
        }
        read
    }

    /// Every finger's state in `pose`.
    pub fn read(&self, rig: &Rig, pose: &[BoneTransform]) -> HandPose {
        let mut hand = HandPose::default();
        for (slot, finger) in hand.fingers.iter_mut().zip(&self.fingers) {
            if let Some(finger) = finger {
                *slot = self.read_finger(rig, pose, finger);
            }
        }
        hand
    }

    /// Poses `finger`'s bones in `pose` to `state`, from their rest; their
    /// moves and sizes are kept. Returns the bones it set.
    pub fn set_finger(
        &self,
        rig: &Rig,
        pose: &mut Vec<BoneTransform>,
        finger: &FingerRig,
        state: FingerPose,
    ) -> Vec<usize> {
        if pose.len() < rig.bones.len() {
            let resting = &rig.bones[pose.len()..];
            pose.extend(resting.iter().map(|bone| bone.rest));
        }
        let mut set = Vec::new();
        for (index, bone) in finger.bones.iter().enumerate() {
            let Some(bone) = *bone else {
                continue;
            };
            let mut turn =
                Quat::from_axis_angle(finger.curl[index], state.angles[index].to_radians());
            if index == 0 {
                turn = Quat::from_axis_angle(finger.spread, state.spread.to_radians()) * turn;
            }
            pose[bone].rotation = (turn * rig.bones[bone].rest.rotation).normalize();
            set.push(bone);
        }
        set
    }

    /// Poses every finger to `hand`'s states. Returns the bones it set.
    pub fn set(&self, rig: &Rig, pose: &mut Vec<BoneTransform>, hand: &HandPose) -> Vec<usize> {
        let mut set = Vec::new();
        for (finger, state) in self.fingers.iter().zip(hand.fingers) {
            if let Some(finger) = finger {
                set.extend(self.set_finger(rig, pose, finger, state));
            }
        }
        set
    }
}

/// How far Close until touching moves a finger's Curl in one step.
const TOUCH_STEP: f32 = 0.01;
/// A finger's half thickness, as a share of its first bone's length.
const FINGER_RADIUS: f32 = 0.2;

/// What a hand can touch in the preview: whether the line from one point
/// to another (in the world) passes through it, and the rig's file space
/// into the world.
pub struct Contact<'a> {
    pub to_world: Mat4,
    pub touches: &'a dyn Fn(Vec3, Vec3) -> bool,
}

impl HandRig {
    /// Each finger's lines in `pose`, in the world: its bones from joint
    /// to joint, then to its tip (the bone after its last, or that last
    /// bone's length again past it).
    fn finger_lines(
        rig: &Rig,
        pose: &[BoneTransform],
        finger: &FingerRig,
        to_world: Mat4,
    ) -> Vec<(Vec3, Vec3)> {
        let joints = ik::joint_positions(rig, pose);
        let mut points: Vec<Vec3> = finger
            .bones
            .iter()
            .flatten()
            .filter_map(|&bone| joints.get(bone).copied())
            .collect();
        let last = finger.bones.iter().flatten().last().copied();
        let tip = last.and_then(|last| {
            rig.bones
                .iter()
                .position(|bone| bone.parent == Some(last))
                .and_then(|child| joints.get(child).copied())
        });
        match (tip, points.as_slice()) {
            (Some(tip), _) => points.push(tip),
            (None, [.., before, end]) => points.push(*end + (*end - *before) * 0.8),
            _ => {}
        }
        let points: Vec<Vec3> = points
            .into_iter()
            .map(|point| to_world.transform_point3(point))
            .collect();
        points.windows(2).map(|pair| (pair[0], pair[1])).collect()
    }

    /// Close until touching: each finger's Curl moved, in small steps,
    /// until it just touches what `contact` says it can (a held prop):
    /// curled from where it is until the next step would touch, or, if it
    /// already touches (inside the prop), opened until it doesn't. A
    /// finger counts as touching when its middle line or its palm side (a
    /// finger's half thickness in front of it, the way it curls) meets the
    /// prop. Spreads are kept; a finger that never meets it stays as it
    /// was. Returns the hand's new state.
    pub fn close_until_touching(
        &self,
        rig: &Rig,
        pose: &[BoneTransform],
        contact: &Contact,
    ) -> HandPose {
        let mut out = self.read(rig, pose);
        let mut posed = pose.to_vec();
        for (slot, finger) in self.fingers.iter().enumerate() {
            let Some(finger) = finger else {
                continue;
            };
            let start = out.fingers[slot];
            let mut lines_at = |curl: f32| {
                self.set_finger(rig, &mut posed, finger, start.with_curl(finger, curl));
                Self::finger_lines(rig, &posed, finger, contact.to_world)
            };
            let radius = lines_at(0.0)
                .first()
                .map_or(0.0, |(a, b)| a.distance(*b) * FINGER_RADIUS);
            let mut touching = |curl: f32| {
                let now = lines_at(curl);
                let next = lines_at(curl + TOUCH_STEP);
                now.iter().zip(&next).any(|(&(a, b), &(c, d))| {
                    let along = (b - a).normalize_or_zero();
                    let moved = (c + d - a - b) * 0.5;
                    let ahead = (moved - along * moved.dot(along)).normalize_or_zero() * radius;
                    (contact.touches)(a, b) || (contact.touches)(a + ahead, b + ahead)
                })
            };
            let from = start.curl(finger);
            let (low, high) = (*CURL_RANGE.start(), *CURL_RANGE.end());
            let mut curl = from;
            if touching(curl) {
                while curl - TOUCH_STEP >= low && touching(curl) {
                    curl -= TOUCH_STEP;
                }
            } else {
                while curl + TOUCH_STEP <= high && !touching(curl + TOUCH_STEP) {
                    curl += TOUCH_STEP;
                }
                // It never met anything: leave it be.
                if curl + TOUCH_STEP > high {
                    curl = from;
                }
            }
            out.fingers[slot] = start.with_curl(finger, curl);
        }
        out
    }
}

/// A named hand shape, by each finger's Curl and Spread (thumb first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    pub hover: &'static str,
    /// Curl, Spread for each finger, thumb first.
    pub fingers: [(f32, f32); 5],
}

/// The built-in hand shapes.
pub const PRESETS: [Preset; 7] = [
    Preset {
        name: "Flat",
        hover: "Every finger straight, together",
        fingers: [(0.0, 0.0); 5],
    },
    Preset {
        name: "Relaxed",
        hover: "A hand at rest: each finger a little more curled than the one before",
        fingers: [
            (0.15, 0.1),
            (0.18, 0.1),
            (0.25, 0.0),
            (0.3, 0.1),
            (0.36, 0.2),
        ],
    },
    Preset {
        name: "Spread",
        hover: "Fingers straight and spread wide",
        fingers: [(0.0, 1.0), (0.0, 1.0), (0.0, 0.3), (0.0, 1.0), (0.0, 1.0)],
    },
    Preset {
        name: "Fist",
        hover: "A closed fist, the thumb across the fingers",
        fingers: [(0.75, -0.4), (1.0, 0.0), (1.0, 0.0), (1.0, 0.0), (1.0, 0.0)],
    },
    Preset {
        name: "Point",
        hover: "The index straight, the others closed",
        fingers: [
            (0.6, -0.3),
            (0.0, 0.0),
            (0.95, 0.0),
            (0.95, 0.0),
            (0.95, 0.0),
        ],
    },
    Preset {
        name: "Pistol grip",
        hover: "A firing hand round a grip: the index straight along the frame (off the trigger), the others wrapped, the thumb down the side",
        fingers: [
            (0.45, -0.2),
            (0.08, 0.0),
            (0.82, 0.0),
            (0.86, 0.0),
            (0.9, 0.0),
        ],
    },
    Preset {
        name: "Support grip",
        hover: "A support hand wrapped round a firing hand: fingers wrapped tight, the thumb forward",
        fingers: [
            (0.2, -0.1),
            (0.78, 0.0),
            (0.8, 0.0),
            (0.82, 0.0),
            (0.85, 0.0),
        ],
    },
];

impl Preset {
    /// This shape on `hand`.
    pub fn on(&self, hand: &HandRig) -> HandPose {
        let mut pose = HandPose::default();
        for ((slot, finger), (curl, spread)) in
            pose.fingers.iter_mut().zip(&hand.fingers).zip(self.fingers)
        {
            if let Some(finger) = finger {
                *slot = FingerPose::of(finger, curl, spread);
            }
        }
        pose
    }
}

/// A slider's number, to two places: shown that way only, so drawing a
/// slider never rounds (and so changes) what it shows.
fn two_places(value: f64, _: std::ops::RangeInclusive<usize>) -> String {
    format!("{value:.2}")
}

/// A finger's name in the Hands panel.
fn digit_name(digit: Digit) -> &'static str {
    match digit {
        Digit::Thumb => "Thumb",
        Digit::Index => "Index",
        Digit::Middle => "Middle",
        Digit::Ring => "Ring",
        Digit::Little => "Little",
    }
}

/// The side a hand's tab is named for.
fn side_name(side: Side) -> &'static str {
    match side {
        Side::Left => "Left hand",
        Side::Right => "Right hand",
    }
}

/// The Hands panel's own state: which hand it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandsPanel {
    pub side: Side,
    /// What the last Close until touching did, when it changed nothing.
    note: Option<&'static str>,
}

impl Default for HandsPanel {
    fn default() -> Self {
        Self {
            side: Side::Right,
            note: None,
        }
    }
}

impl HandsPanel {
    /// Forgets the last note, as another clip opens.
    pub fn clear_note(&mut self) {
        self.note = None;
    }

    /// The panel for `rig` posed at `pose`: a tab per hand, the hand
    /// shapes, a Curl and Spread for the whole hand and for each finger,
    /// and Mirror to the other hand. Returns the finger bones it posed and
    /// their new transforms (empty when nothing changed), for the preview
    /// to pose and key as a drag would.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rig: &Rig,
        pose: &[BoneTransform],
        contact: Option<&Contact>,
    ) -> Vec<(usize, BoneTransform)> {
        let hands = hands(rig);
        if hands.is_empty() {
            return Vec::new();
        }
        if !hands.iter().any(|hand| hand.side == self.side) {
            self.side = hands[0].side;
        }
        ui.horizontal(|ui| {
            for hand in &hands {
                ui.selectable_value(&mut self.side, hand.side, side_name(hand.side));
            }
        });
        let Some(hand) = hands.iter().find(|hand| hand.side == self.side) else {
            return Vec::new();
        };
        let now = hand.read(rig, pose);
        let mut next = now;
        let mut mirror = false;
        ui.horizontal_wrapped(|ui| {
            for preset in &PRESETS {
                if ui.button(preset.name).on_hover_text(preset.hover).clicked() {
                    next = preset.on(hand);
                }
            }
        });
        // The whole hand: every finger but the thumb.
        let fingers: Vec<(usize, &FingerRig)> = hand
            .fingers
            .iter()
            .enumerate()
            .filter_map(|(index, finger)| Some((index, finger.as_ref()?)))
            .collect();
        let of_hand: Vec<&(usize, &FingerRig)> = fingers
            .iter()
            .filter(|(_, finger)| finger.digit != Digit::Thumb)
            .collect();
        if !of_hand.is_empty() {
            let count = of_hand.len() as f32;
            let mut curl = of_hand
                .iter()
                .map(|(index, finger)| now.fingers[*index].curl(finger))
                .sum::<f32>()
                / count;
            let mut spread = of_hand
                .iter()
                .map(|(index, finger)| now.fingers[*index].spread_amount(finger))
                .sum::<f32>()
                / count;
            egui::Grid::new("hand sliders")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.strong("Hand");
                    ui.end_row();
                    ui.label("Curl");
                    if ui
                        .add(egui::Slider::new(&mut curl, CURL_RANGE).custom_formatter(two_places))
                        .on_hover_text(
                            "Close every finger but the thumb, keeping their differences",
                        )
                        .changed()
                    {
                        for (index, finger) in &of_hand {
                            next.fingers[*index] = next.fingers[*index].with_curl(finger, curl);
                        }
                    }
                    ui.end_row();
                    ui.label("Spread");
                    if ui
                        .add(
                            egui::Slider::new(&mut spread, SPREAD_RANGE)
                                .custom_formatter(two_places),
                        )
                        .on_hover_text("Spread every finger but the thumb apart, or together")
                        .changed()
                    {
                        for (index, finger) in &of_hand {
                            next.fingers[*index] = next.fingers[*index].with_spread(finger, spread);
                        }
                    }
                    ui.end_row();
                });
        }
        ui.add_space(4.0);
        egui::Grid::new("finger sliders")
            .num_columns(3)
            .show(ui, |ui| {
                ui.weak("Finger");
                ui.weak("Curl");
                ui.weak("Spread");
                ui.end_row();
                for (index, finger) in &fingers {
                    ui.label(digit_name(finger.digit));
                    let state = now.fingers[*index];
                    let mut curl = state.curl(finger);
                    if ui
                        .add(egui::Slider::new(&mut curl, CURL_RANGE).custom_formatter(two_places))
                        .on_hover_text("0 straight, 1 a fist")
                        .changed()
                    {
                        next.fingers[*index] = next.fingers[*index].with_curl(finger, curl);
                    }
                    let mut spread = state.spread_amount(finger);
                    if ui
                        .add(
                            egui::Slider::new(&mut spread, SPREAD_RANGE)
                                .custom_formatter(two_places),
                        )
                        .on_hover_text("Apart from the fingers beside it, or together")
                        .changed()
                    {
                        next.fingers[*index] = next.fingers[*index].with_spread(finger, spread);
                    }
                    ui.end_row();
                }
            });
        let close = ui
            .add_enabled(
                contact.is_some(),
                egui::Button::new(format!("{} Close until touching", icons::HAND_GRABBING)),
            )
            .on_hover_text(
                "Curl each finger until it touches the held prop, or open one that's inside it",
            )
            .on_disabled_hover_text(
                "Works in a keyed clip whose preview shows the character holding something",
            )
            .clicked();
        if close && let Some(contact) = contact {
            next = hand.close_until_touching(rig, pose, contact);
            self.note = (next == now).then_some(
                "No finger reached the prop: bring the hand onto it, or open the hand first",
            );
        } else if next != now {
            self.note = None;
        }
        if let Some(note) = self.note {
            ui.label(egui::RichText::new(note).weak());
        }
        if hands.len() > 1 {
            let other = match self.side {
                Side::Left => Side::Right,
                Side::Right => Side::Left,
            };
            mirror = ui
                .button(format!(
                    "{} Mirror to {}",
                    icons::ARROWS_LEFT_RIGHT,
                    side_name(other).to_lowercase()
                ))
                .on_hover_text("Give the other hand this hand's shape")
                .clicked();
        }
        let mut posed = pose.to_vec();
        let mut set = Vec::new();
        if next != now {
            set.extend(hand.set(rig, &mut posed, &next));
        }
        if mirror && let Some(other) = hands.iter().find(|other| other.side != self.side) {
            set.extend(other.set(rig, &mut posed, &next));
        }
        set.into_iter().map(|bone| (bone, posed[bone])).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_anim::ik;
    use axcenity_assets::Bone;
    use axcenity_render::glam::Mat4;

    fn bone(name: &str, parent: Option<usize>, at: Vec3, turn: Quat) -> Bone {
        Bone {
            name: name.to_owned(),
            parent,
            rest: BoneTransform {
                translation: at,
                rotation: turn,
                scale: Vec3::ONE,
            },
        }
    }

    /// A body with two arms out sideways (facing +Z), each hand with five
    /// fingers of three bones. Bones are turned at rest in odd ways, as a
    /// real file's are, so nothing can lean on their own axes.
    fn rig() -> Rig {
        let mut bones = vec![bone("Hips", None, Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY)];
        bones.push(bone(
            "Spine",
            Some(0),
            Vec3::new(0.0, 0.3, 0.0),
            Quat::IDENTITY,
        ));
        bones.push(bone(
            "Head",
            Some(1),
            Vec3::new(0.0, 0.4, 0.0),
            Quat::IDENTITY,
        ));
        for (side, x) in [("Left", 1.0_f32), ("Right", -1.0)] {
            let odd = Quat::from_euler(axcenity_render::glam::EulerRot::XYZ, 0.7 * x, 0.3, -1.1);
            let upper = bones.len();
            bones.push(bone(
                &format!("{side}UpperArm"),
                Some(1),
                Vec3::new(0.15 * x, 0.2, 0.0),
                Quat::IDENTITY,
            ));
            bones.push(bone(
                &format!("{side}LowerArm"),
                Some(upper),
                Vec3::new(0.3 * x, 0.0, 0.0),
                Quat::IDENTITY,
            ));
            let hand = bones.len();
            bones.push(bone(
                &format!("{side}Hand"),
                Some(upper + 1),
                Vec3::new(0.25 * x, 0.0, 0.0),
                odd,
            ));
            let hand_turn = odd;
            for (index, (digit, z)) in [
                ("Thumb", 0.05_f32),
                ("Index", 0.03),
                ("Middle", 0.0),
                ("Ring", -0.03),
                ("Little", -0.06),
            ]
            .into_iter()
            .enumerate()
            {
                // Where each joint goes in the arm's space, turned back
                // into the hand's (odd) space.
                let (start, step) = if index == 0 {
                    (
                        Vec3::new(0.03 * x, -0.01, z),
                        Vec3::new(0.02 * x, 0.0, 0.02),
                    )
                } else {
                    (Vec3::new(0.09 * x, 0.0, z), Vec3::new(0.03 * x, 0.0, 0.0))
                };
                let mut parent = hand;
                let mut parent_turn = hand_turn;
                let mut at = start;
                for (s, segment) in ["Proximal", "Intermediate", "Distal"]
                    .into_iter()
                    .enumerate()
                {
                    let own = Quat::from_rotation_z(0.4 * s as f32 + 0.2 * index as f32);
                    let offset = if s == 0 { at } else { step };
                    bones.push(bone(
                        &format!("{side}{digit}{segment}"),
                        Some(parent),
                        parent_turn.inverse() * offset,
                        parent_turn.inverse() * hand_turn * own,
                    ));
                    parent = bones.len() - 1;
                    parent_turn = hand_turn * own;
                    at = step;
                }
            }
        }
        Rig {
            bones,
            joints: Vec::new(),
            fit: Mat4::IDENTITY,
        }
    }

    /// Close until touching over a flat surface just under the palms (the
    /// arms are level, palms down): the fingers curl down until their
    /// palm side meets it, and fingers curled into it open until they're
    /// out.
    #[test]
    fn close_until_touching_curls_onto_a_surface_and_opens_fingers_inside_it() {
        let rig = rig();
        let rest = rig.rest_pose();
        let joints = ik::joint_positions(&rig, &rest);
        let hand_y = joints[rig.bone("LeftHand").unwrap()].y;
        let surface = hand_y - 0.02;
        let touches = |a: Vec3, b: Vec3| a.y.min(b.y) < surface;
        let contact = Contact {
            to_world: Mat4::IDENTITY,
            touches: &touches,
        };
        let lowest = |pose: &[BoneTransform], finger: &FingerRig| {
            HandRig::finger_lines(&rig, pose, finger, Mat4::IDENTITY)
                .iter()
                .map(|(a, b)| a.y.min(b.y))
                .fold(f32::INFINITY, f32::min)
        };
        for hand in hands(&rig) {
            let closed = hand.close_until_touching(&rig, &rest, &contact);
            let mut pose = rest.clone();
            hand.set(&rig, &mut pose, &closed);
            for finger in hand.fingers.iter().flatten() {
                if finger.digit == Digit::Thumb {
                    continue;
                }
                let curl = closed.fingers[finger.digit as usize].curl(finger);
                assert!(
                    curl > 0.05,
                    "{:?} {:?} curled: {curl}",
                    hand.side,
                    finger.digit
                );
                let low = lowest(&pose, finger);
                assert!(
                    low >= surface && low < surface + 0.012,
                    "{:?} {:?} rests on it: {low} vs {surface}",
                    hand.side,
                    finger.digit
                );
            }
            // A fist goes through the surface: it opens back out of it.
            let fist = PRESETS.iter().find(|p| p.name == "Fist").unwrap().on(&hand);
            let mut inside = rest.clone();
            hand.set(&rig, &mut inside, &fist);
            let opened = hand.close_until_touching(&rig, &inside, &contact);
            hand.set(&rig, &mut inside, &opened);
            for finger in hand.fingers.iter().flatten() {
                if finger.digit == Digit::Thumb {
                    continue;
                }
                assert!(
                    lowest(&inside, finger) >= surface,
                    "{:?} {:?} is out",
                    hand.side,
                    finger.digit
                );
            }
        }
    }

    #[test]
    fn both_hands_are_found_with_five_fingers() {
        let rig = rig();
        let hands = hands(&rig);
        assert_eq!(hands.len(), 2);
        assert_eq!(hands[0].side, Side::Left);
        assert!(
            hands
                .iter()
                .all(|hand| hand.fingers.iter().all(Option::is_some))
        );
        assert_eq!(hands[0].bones().len(), 15);
    }

    #[test]
    fn curling_moves_each_fingertip_toward_the_palm_on_both_hands() {
        let rig = rig();
        let rest = rig.rest_pose();
        let before = ik::joint_positions(&rig, &rest);
        for hand in hands(&rig) {
            let mut pose = rest.clone();
            let index = hand.finger(Digit::Index).unwrap().clone();
            hand.set_finger(&rig, &mut pose, &index, FingerPose::of(&index, 0.5, 0.0));
            let after = ik::joint_positions(&rig, &pose);
            let tip = index.bones[2].unwrap();
            // The arms are level, palms down: a curled finger's tip drops.
            assert!(
                after[tip].y < before[tip].y - 0.01,
                "{:?}: {} -> {}",
                hand.side,
                before[tip].y,
                after[tip].y
            );
            // It stays in the plane of the finger (z barely moves).
            assert!(
                (after[tip].z - before[tip].z).abs() < 1e-3,
                "{:?}",
                hand.side
            );
        }
    }

    #[test]
    fn spreading_turns_the_index_toward_the_thumb_and_the_little_finger_away() {
        let rig = rig();
        let rest = rig.rest_pose();
        let before = ik::joint_positions(&rig, &rest);
        for hand in hands(&rig) {
            let mut pose = rest.clone();
            let spread = HandPose {
                fingers: hand
                    .fingers
                    .clone()
                    .map(|f| f.map_or(FingerPose::default(), |f| FingerPose::of(&f, 0.0, 1.0))),
            };
            hand.set(&rig, &mut pose, &spread);
            let after = ik::joint_positions(&rig, &pose);
            let tip = |digit| hand.finger(digit).unwrap().bones[2].unwrap();
            // The thumb's side is +Z on both hands.
            assert!(after[tip(Digit::Index)].z > before[tip(Digit::Index)].z + 0.005);
            assert!(after[tip(Digit::Little)].z < before[tip(Digit::Little)].z - 0.005);
        }
    }

    #[test]
    fn a_pose_reads_back_as_it_was_set_and_curl_keeps_hand_turned_differences() {
        let rig = rig();
        let hands = hands(&rig);
        let hand = &hands[1];
        let mut pose = rig.rest_pose();
        let set = Preset {
            name: "",
            hover: "",
            fingers: [(0.3, -0.5), (0.6, 0.4), (0.2, 0.0), (0.9, 0.7), (0.4, -0.2)],
        }
        .on(hand);
        hand.set(&rig, &mut pose, &set);
        let read = hand.read(&rig, &pose);
        for (a, b) in read.fingers.iter().zip(set.fingers) {
            for (x, y) in a.angles.iter().zip(b.angles) {
                assert!((x - y).abs() < 0.05, "{a:?} vs {b:?}");
            }
            assert!((a.spread - b.spread).abs() < 0.5, "{a:?} vs {b:?}");
        }
        let index = hand.finger(Digit::Index).unwrap();
        let mut tweaked = read.fingers[1];
        tweaked.angles[2] += 10.0;
        let more = tweaked.with_curl(index, 0.8);
        assert!((more.curl(index) - 0.8).abs() < 1e-4);
        let by = 0.8 - tweaked.curl(index);
        for ((after, before), full) in more.angles.iter().zip(tweaked.angles).zip(FIST) {
            assert!(
                (after - (before + by * full)).abs() < 1e-3,
                "the turned bone keeps its 10°"
            );
        }
    }

    #[test]
    fn mirroring_puts_the_same_shape_on_the_other_hand() {
        let rig = rig();
        let hands = hands(&rig);
        let mut pose = rig.rest_pose();
        let fist = PRESETS.iter().find(|p| p.name == "Pistol grip").unwrap();
        hands[1].set(&rig, &mut pose, &fist.on(&hands[1]));
        let right = hands[1].read(&rig, &pose);
        hands[0].set(&rig, &mut pose, &right);
        let joints = ik::joint_positions(&rig, &pose);
        // The two hands mirror across X.
        for (left, right) in hands[0].bones().into_iter().zip(hands[1].bones()) {
            let (l, r) = (joints[left], joints[right]);
            assert!(
                (l.x + r.x).abs() < 1e-3 && (l.y - r.y).abs() < 1e-3 && (l.z - r.z).abs() < 1e-3,
                "{l:?} {r:?}"
            );
        }
    }
}

#[cfg(test)]
mod humanoid_tests {
    use super::*;

    /// Every preset set on the default humanoid's hands reads back as set,
    /// thumb too.
    #[test]
    fn every_preset_reads_back_as_set_on_the_default_humanoid() {
        let project =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/humanoid");
        let model = axcenity_assets::Assets::new(project)
            .model_blocking("assets/models/Humanoid/Humanoid.glb")
            .unwrap();
        let rig = model.rig.as_ref().unwrap();
        let hands = hands(rig);
        assert_eq!(hands.len(), 2);
        for hand in &hands {
            for preset in &PRESETS {
                let set = preset.on(hand);
                let mut pose = rig.rest_pose();
                hand.set(rig, &mut pose, &set);
                let read = hand.read(rig, &pose);
                for (finger, (b, (curl, spread))) in hand
                    .fingers
                    .iter()
                    .zip(read.fingers.iter().zip(preset.fingers))
                {
                    let finger = finger.as_ref().unwrap();
                    assert!(
                        (b.curl(finger) - curl).abs() < 1e-3
                            && (b.spread_amount(finger) - spread).abs() < 1e-3,
                        "{} {:?}: {curl} {spread} read {b:?}",
                        preset.name,
                        finger.digit
                    );
                }
            }
        }
    }
}
