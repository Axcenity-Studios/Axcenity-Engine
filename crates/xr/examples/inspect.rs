//! Axcenity XR take inspector: how well a recorded take kept two-handed
//! moments (claps, interlaced fingers, a two-handed grip).
//!
//! ```text
//! cargo run --release -p axcenity-xr --example xr-inspect -- <file.xrtake>
//! ```
//!
//! Reports how much of each hand the headset saw (overall, and while the
//! hands were within 30 cm of each other), the stretches gap filling blends
//! over, the wearer's and the engine human's hand sizes, and, over the
//! frames with the hands close, how the solved human's hands come out three
//! ways (spacing at body scale, at hand scale, and hands fitted by all their
//! joints): how close the hands come, and how far each group of joints
//! (wrist, knuckles, middle joints, tips, joints touching the other hand)
//! lands from where it was tracked. Then the take is solved frame after
//! frame, as a saved take is, and the moments where a solved hand jumps
//! more than the tracked one did are listed, with and without the hands
//! kept apart, so a glitch can be put down to the tracking or the solver.

use std::path::Path;

use axcenity_anim::HumanoidMap;
use axcenity_assets::{ModelFormat, Pick, XrTakeFile, load_models};
use axcenity_xr::frame::unpack_all;
use axcenity_xr::{
    ALL_JOINTS, Calibration, Hand, HandJoint, HandSide, Solver, TrackedFrame, file_settings,
    hand_scale, hands, prepare, standing_eye_height, wrist_targets,
};
use glam::Vec3;

fn main() {
    let Some(file) = std::env::args().nth(1) else {
        eprintln!("usage: xr-inspect <file.xrtake>");
        std::process::exit(2);
    };
    if let Err(why) = inspect(Path::new(&file)) {
        eprintln!("xr-inspect: {why}");
        std::process::exit(1);
    }
}

fn inspect(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let file = XrTakeFile::from_bytes(&bytes).map_err(|err| err.to_string())?;
    let frames = unpack_all(&file.raw.layout, &file.raw.values)
        .ok_or_else(|| format!("unknown raw layout {}", file.raw.layout))?;
    let seconds = frames.last().map_or(0.0, |frame| frame.time);
    println!(
        "{}: {} frames, {seconds:.1} s, layout {}, recorded by {} ({}) onto {}",
        path.display(),
        frames.len(),
        file.raw.layout,
        file.recorded.runtime,
        file.recorded.system,
        file.recorded.target
    );
    let near: Vec<bool> = frames.iter().map(hands_near).collect();
    let near_count = near.iter().filter(|n| **n).count();
    println!(
        "Hands within 30 cm of each other: {near_count} frames ({:.0} %)",
        percent(near_count, frames.len())
    );
    for side in HandSide::BOTH {
        let s = side.index();
        let report = |only_near: bool| {
            let chosen: Vec<&TrackedFrame> = frames
                .iter()
                .zip(&near)
                .filter(|(_, near)| !only_near || **near)
                .map(|(frame, _)| frame)
                .collect();
            let n = chosen.len();
            let there = chosen.iter().filter(|f| f.hands[s].is_some()).count();
            let wrist = chosen
                .iter()
                .filter(|f| f.hands[s].is_some_and(|h| h.is_tracked(HandJoint::Wrist)))
                .count();
            let whole = chosen
                .iter()
                .filter(|f| f.hands[s].is_some_and(|h| h.tracked == ALL_JOINTS))
                .count();
            let joints: u32 = chosen
                .iter()
                .filter_map(|f| f.hands[s])
                .map(|h| h.tracked.count_ones())
                .sum();
            let old_ok = chosen
                .iter()
                .filter(|f| f.hands[s].is_some_and(|h| h.trusted(ALL_JOINTS)))
                .count();
            let new_ok = chosen.iter().filter(|f| hands::counts(f, side)).count();
            format!(
                "there {:.0} %, wrist seen {:.0} %, every joint seen {:.0} %, joints seen a frame {:.1}/26, kept: old rule {:.0} %, new rule {:.0} %",
                percent(there, n),
                percent(wrist, n),
                percent(whole, n),
                joints as f32 / there.max(1) as f32,
                percent(old_ok, n),
                percent(new_ok, n)
            )
        };
        println!("{} hand, all frames:   {}", side.name(), report(false));
        println!("{} hand, hands close:  {}", side.name(), report(true));
    }
    let (_, gaps) = prepare(&frames, &[], &[]);
    let lost: f64 = gaps.iter().map(|gap| gap.seconds()).sum();
    println!(
        "Stretches blended over now: {} ({lost:.1} s); while hands close: {}",
        gaps.len(),
        gaps.iter()
            .filter(|gap| frames
                .iter()
                .zip(&near)
                .any(|(f, n)| *n && f.time >= gap.from && f.time <= gap.to))
            .count()
    );

    let solver = human()?;
    let wearer = hands::wearer_hand_length(&frames);
    let character = solver.hand_length(HandSide::Left);
    let eye = standing_eye_height(&frames);
    println!(
        "Hand length: wearer {} m, engine human {} m; standing eye height {} m",
        show(wearer),
        show(character),
        show(eye)
    );
    let Some(eye) = eye else {
        return Ok(());
    };
    let Some(mut calibration) = frames
        .iter()
        .find_map(|frame| Calibration::standing_at(frame, &solver, eye))
    else {
        return Ok(());
    };
    let new_scale = hand_scale(&solver, &frames).unwrap_or(calibration.scale);
    println!(
        "Scale: body {:.3}, hands {new_scale:.3}; file's settings: {:?}",
        calibration.scale,
        file_settings(&file).map(|s| (s.calibration.scale, s.calibration.hand_scale))
    );

    proportions(&solver, &frames, new_scale);
    calibration.hand_scale = new_scale;
    glitches(&solver, &frames, &near, &calibration);

    // How the hands come out where they meet, three ways: spacing at body
    // scale with the wrist placed exactly (before), spacing at hand scale
    // with the wrist placed exactly (first fix), and spacing at hand scale
    // with each hand placed by all its joints (now).
    let mut wrist_only = solver.clone();
    wrist_only.set_hand_fit(false);
    let modes: [(&str, f32, &Solver); 3] = [
        (
            "before (body scale, wrist only)",
            calibration.scale,
            &wrist_only,
        ),
        ("first fix (hand scale, wrist only)", new_scale, &wrist_only),
        ("now (hand scale, fitted by joints)", new_scale, &solver),
    ];
    let pairs = [
        solver.hand_joint_bones(HandSide::Left),
        solver.hand_joint_bones(HandSide::Right),
    ];
    let mut close = 0usize;
    let mut stats = [Stats::default(); 3];
    for (frame, near) in frames.iter().zip(&near) {
        let (Some(l), Some(r)) = (frame.hands[0], frame.hands[1]) else {
            continue;
        };
        if !*near {
            continue;
        }
        close += 1;
        let hands = [l, r];
        let wearer = closest(&joint_points(&l, &pairs[0]), &joint_points(&r, &pairs[1]));
        // Where every joint should be: the wrist where it's aimed, the rest
        // at the tracked offsets from it at hand scale.
        calibration.hand_scale = new_scale;
        let wrists = wrist_targets(&frame.hands, &calibration);
        for (stat, (_, scale, mode)) in stats.iter_mut().zip(modes) {
            calibration.hand_scale = scale;
            let mut pose = mode.rest_pose();
            mode.solve(frame, &calibration, &mut pose);
            let world = mode.rig().world(&pose);
            let at = |bone: usize| world[bone].w_axis.truncate();
            let solved: [Vec<Vec3>; 2] =
                [0, 1].map(|s| pairs[s].iter().map(|(_, bone)| at(*bone)).collect());
            let apart = closest(&solved[0], &solved[1]);
            stat.apart += apart;
            stat.off += (apart - wearer * new_scale).abs();
            if wearer < 0.02 {
                stat.touching += 1;
                if apart > 0.03 {
                    stat.parted += 1;
                }
            }
            for s in 0..2 {
                let hand = &hands[s];
                let other = &hands[1 - s];
                let Some(wrist) = wrists[s] else { continue };
                let from = hand.position(HandJoint::Wrist);
                for (i, (joint, bone)) in pairs[s].iter().enumerate() {
                    let target =
                        wrist + calibration.turn * ((hand.position(*joint) - from) * new_scale);
                    let error = at(*bone).distance(target);
                    stat.groups[group(*joint)].add(error);
                    let gap = other
                        .joints
                        .iter()
                        .map(|p| p.position.distance(hand.position(*joint)))
                        .fold(f32::INFINITY, f32::min);
                    if gap < 0.03 {
                        stat.contact.add(error);
                    }
                    if i == 0 && error > 0.01 && scale == new_scale {
                        stat.short += 1;
                    }
                }
            }
        }
    }
    if close == 0 {
        println!("The hands never came within 30 cm with both tracked.");
        return Ok(());
    }
    let n = close as f32;
    println!("Over {close} frames with the hands within 30 cm:");
    println!(
        "  hands' closest joints on the wearer x hand scale: {:.3} m",
        {
            let mut sum = 0.0;
            for (frame, near) in frames.iter().zip(&near) {
                if let (true, Some(l), Some(r)) = (*near, frame.hands[0], frame.hands[1]) {
                    sum += closest(&joint_points(&l, &pairs[0]), &joint_points(&r, &pairs[1]));
                }
            }
            sum / n * new_scale
        }
    );
    for (stat, (name, _, _)) in stats.iter().zip(modes) {
        println!("  {name}:");
        println!(
            "    closest joints {:.3} m (off by {:.3} m); touching on the wearer {}, apart > 3 cm here {}",
            stat.apart / n,
            stat.off / n,
            stat.touching,
            stat.parted
        );
        println!(
            "    joint off its tracked place (mean / 90th pct, mm): wrist {}, knuckles {}, middle joints {}, tips {}; joints within 3 cm of the other hand {}",
            stat.groups[0].show(),
            stat.groups[1].show(),
            stat.groups[2].show(),
            stat.groups[3].show(),
            stat.contact.show()
        );
        println!("    wrists more than 1 cm from where aimed: {}", stat.short);
    }
    Ok(())
}

/// A solved hand moving more in a frame than its tracking did.
struct Glitch {
    time: f64,
    side: HandSide,
    what: String,
    solved: f32,
    tracked: f32,
    near: bool,
    /// The same frame's jump with the hands not kept apart.
    unparted: f32,
}

/// Solves `frames` one after another, the pose carried on, and lists where
/// a hand jumps: its wrist moving over 1 cm more than tracked in a frame,
/// or a finger joint (seen from its wrist) over 8 mm more.
fn glitches(solver: &Solver, frames: &[TrackedFrame], near: &[bool], calibration: &Calibration) {
    let mut apart = solver.clone();
    apart.set_keep_apart(true);
    let mut merging = solver.clone();
    merging.set_keep_apart(false);
    let pairs = [
        solver.hand_joint_bones(HandSide::Left),
        solver.hand_joint_bones(HandSide::Right),
    ];
    let hand_bone = |side: HandSide| pairs[side.index()][0].1;
    // Each joint seen from the wrist (in the wrist's own frame), and the
    // wrist itself, for one frame of one hand: solved, then tracked.
    let shape = |solver: &Solver, pose: &[axcenity_assets::BoneTransform], side: HandSide| {
        let world = solver.rig().world(pose);
        let wrist = world[hand_bone(side)];
        let inverse = wrist.inverse();
        let joints: Vec<Vec3> = pairs[side.index()]
            .iter()
            .map(|(_, bone)| inverse.transform_point3(world[*bone].w_axis.truncate()))
            .collect();
        (wrist.w_axis.truncate(), joints)
    };
    let tracked_shape = |hand: &Hand, side: HandSide| {
        let wrist = hand.joint(HandJoint::Wrist);
        let joints: Vec<Vec3> = pairs[side.index()]
            .iter()
            .map(|(joint, _)| {
                wrist.orientation.inverse()
                    * (hand.position(*joint) - wrist.position)
                    * calibration.hand_scale
            })
            .collect();
        (calibration.point(wrist.position), joints)
    };
    type Shape = (Vec3, Vec3, Vec<Vec3>, Vec<Vec3>, Vec<Vec3>);
    let mut pose = [apart.rest_pose(), merging.rest_pose()];
    let mut last: [Option<Shape>; 2] = [None, None];
    let mut found: Vec<Glitch> = Vec::new();
    for (frame, near) in frames.iter().zip(near) {
        apart.solve(frame, calibration, &mut pose[0]);
        merging.solve(frame, calibration, &mut pose[1]);
        for side in HandSide::BOTH {
            let s = side.index();
            let Some(hand) = frame.hands[s].filter(|_| hands::counts(frame, side)) else {
                last[s] = None;
                continue;
            };
            let (wrist, joints) = shape(&apart, &pose[0], side);
            let (_, unparted) = shape(&merging, &pose[1], side);
            let (tracked_wrist, tracked) = tracked_shape(&hand, side);
            let (wrist_was, tracked_wrist_was, joints_was, unparted_was, tracked_was) =
                match last[s].replace((
                    wrist,
                    tracked_wrist,
                    joints.clone(),
                    unparted.clone(),
                    tracked.clone(),
                )) {
                    Some(was) => was,
                    None => continue,
                };
            let moved = wrist.distance(wrist_was);
            let moved_tracked = tracked_wrist.distance(tracked_wrist_was);
            if moved - moved_tracked > 0.01 {
                found.push(Glitch {
                    time: frame.time,
                    side,
                    what: "wrist".to_owned(),
                    solved: moved,
                    tracked: moved_tracked,
                    near: *near,
                    unparted: f32::NAN,
                });
            }
            let mut worst: Option<Glitch> = None;
            for (i, (joint, _)) in pairs[s].iter().enumerate().skip(1) {
                let moved = joints[i].distance(joints_was[i]);
                let moved_tracked = tracked[i].distance(tracked_was[i]);
                if moved - moved_tracked > 0.008
                    && worst
                        .as_ref()
                        .is_none_or(|w| moved - w.tracked > w.solved - w.tracked)
                {
                    worst = Some(Glitch {
                        time: frame.time,
                        side,
                        what: format!("{joint:?}"),
                        solved: moved,
                        tracked: moved_tracked,
                        near: *near,
                        unparted: unparted[i].distance(unparted_was[i]),
                    });
                }
            }
            found.extend(worst);
        }
    }
    let count = |near: bool, wrist: bool| {
        found
            .iter()
            .filter(|g| g.near == near && (g.what == "wrist") == wrist)
            .count()
    };
    println!(
        "Jumps, solving frame after frame (a solved hand moving more than tracked: wrist > 1 cm, a finger joint from its wrist > 8 mm):"
    );
    println!(
        "  wrist: {} with the hands close, {} apart; fingers: {} close, {} apart",
        count(true, true),
        count(false, true),
        count(true, false),
        count(false, false)
    );
    let fingers_from_parting = found
        .iter()
        .filter(|g| g.what != "wrist" && g.unparted - g.tracked <= 0.008)
        .count();
    println!(
        "  finger jumps gone with the hands not kept apart (so the contact pass's): {fingers_from_parting}"
    );
    found.sort_by(|a, b| (b.solved - b.tracked).total_cmp(&(a.solved - a.tracked)));
    for glitch in found.iter().take(15) {
        println!(
            "  {:6.2} s {} {} moved {:.0} mm (tracked {:.0} mm, not kept apart {}), hands {}",
            glitch.time,
            glitch.side.name(),
            glitch.what,
            glitch.solved * 1000.0,
            glitch.tracked * 1000.0,
            if glitch.unparted.is_nan() {
                "-".to_owned()
            } else {
                format!("{:.0} mm", glitch.unparted * 1000.0)
            },
            if glitch.near { "close" } else { "apart" }
        );
    }
}

/// One way of solving, over the close frames.
#[derive(Clone, Copy, Default)]
struct Stats {
    apart: f32,
    off: f32,
    touching: usize,
    parted: usize,
    short: usize,
    /// Wrist, knuckles, middle joints, tips.
    groups: [Errors; 4],
    contact: Errors,
}

/// Errors in metres: a sum, a count and a coarse histogram in millimetres.
#[derive(Clone, Copy)]
struct Errors {
    sum: f32,
    count: usize,
    /// How many fell in each millimetre, the last for 99 mm and over.
    mm: [u32; 100],
}

impl Default for Errors {
    fn default() -> Self {
        Self {
            sum: 0.0,
            count: 0,
            mm: [0; 100],
        }
    }
}

impl Errors {
    fn add(&mut self, metres: f32) {
        self.sum += metres;
        self.count += 1;
        self.mm[((metres * 1000.0) as usize).min(99)] += 1;
    }

    fn show(&self) -> String {
        if self.count == 0 {
            return "-".to_owned();
        }
        let wanted = (self.count as f32 * 0.9).ceil() as u32;
        let mut seen = 0;
        let p90 = self
            .mm
            .iter()
            .position(|n| {
                seen += n;
                seen >= wanted
            })
            .unwrap_or(99);
        let p90 = if p90 == 99 {
            "99+".to_owned()
        } else {
            p90.to_string()
        };
        format!("{:.0}/{p90}", self.sum / self.count as f32 * 1000.0)
    }
}

fn group(joint: HandJoint) -> usize {
    use HandJoint::*;
    match joint {
        Wrist => 0,
        ThumbMetacarpal | IndexProximal | MiddleProximal | RingProximal | LittleProximal => 1,
        ThumbTip | IndexTip | MiddleTip | RingTip | LittleTip => 3,
        _ => 2,
    }
}

/// The wearer's hand next to the human's, at rest: the palm (wrist to the
/// middle knuckle, index to little knuckle) and the middle finger.
fn proportions(solver: &Solver, frames: &[TrackedFrame], hand_scale: f32) {
    use HandJoint::*;
    let measure = |at: &dyn Fn(HandJoint) -> Vec3| {
        [
            at(Wrist).distance(at(MiddleProximal)),
            at(IndexProximal).distance(at(LittleProximal)),
            at(MiddleProximal).distance(at(MiddleIntermediate))
                + at(MiddleIntermediate).distance(at(MiddleDistal))
                + at(MiddleDistal).distance(at(MiddleTip)),
            at(ThumbMetacarpal).distance(at(ThumbTip)),
        ]
    };
    let mut wearer: Vec<[f32; 4]> = frames
        .iter()
        .flat_map(|f| f.hands.iter().flatten())
        .filter(|h| h.tracked == ALL_JOINTS)
        .map(|h| measure(&|j| h.position(j)))
        .collect();
    let rest = solver.rest_pose();
    let world = solver.rig().world(&rest);
    let pairs = solver.hand_joint_bones(HandSide::Left);
    // A rig with no tip bones gives no length for the last segments (NaN).
    let rig = measure(&|j| {
        pairs
            .iter()
            .find(|(joint, _)| *joint == j)
            .map_or(Vec3::NAN, |(_, bone)| world[*bone].w_axis.truncate())
    });
    if wearer.is_empty() {
        return;
    }
    let median = |i: usize, all: &mut Vec<[f32; 4]>| {
        all.sort_by(|a, b| a[i].total_cmp(&b[i]));
        all[all.len() / 2][i]
    };
    let names = [
        "wrist to middle knuckle",
        "index to little knuckle",
        "middle finger",
        "thumb",
    ];
    for (i, name) in names.iter().enumerate() {
        let w = median(i, &mut wearer);
        println!(
            "  {name}: wearer {:.0} mm (x hand scale {:.0} mm), engine human {:.0} mm",
            w * 1000.0,
            w * hand_scale * 1000.0,
            rig[i] * 1000.0
        );
    }
}

fn joint_points(hand: &Hand, pairs: &[(HandJoint, usize)]) -> Vec<Vec3> {
    pairs
        .iter()
        .map(|(joint, _)| hand.position(*joint))
        .collect()
}

fn hands_near(frame: &TrackedFrame) -> bool {
    match (&frame.hands[0], &frame.hands[1]) {
        (Some(l), Some(r)) => closest(&all_points(l), &all_points(r)) < 0.30,
        _ => false,
    }
}

fn all_points(hand: &Hand) -> Vec<Vec3> {
    hand.joints.iter().map(|pose| pose.position).collect()
}

fn closest(a: &[Vec3], b: &[Vec3]) -> f32 {
    a.iter()
        .flat_map(|p| b.iter().map(move |q| p.distance(*q)))
        .fold(f32::INFINITY, f32::min)
}

fn percent(part: usize, of: usize) -> f64 {
    if of == 0 {
        0.0
    } else {
        100.0 * part as f64 / of as f64
    }
}

fn show(value: Option<f32>) -> String {
    value.map_or("?".to_owned(), |v| format!("{v:.3}"))
}

/// The engine's own human (CC0).
fn human() -> Result<Solver, String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human/Humanoid.glb");
    let bytes = std::fs::read(&file).map_err(|err| format!("{}: {err}", file.display()))?;
    let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
    let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks)
        .map_err(|err| err.to_string())?;
    let rig = models
        .first()
        .and_then(|model| model.rig.clone())
        .ok_or("the human has no rig")?;
    let rig = rig.as_ref().clone();
    let map = HumanoidMap::detect(&rig.bones);
    Solver::new(rig, map).map_err(|err| format!("{err:?}"))
}
