//! Axcenity XR take inspector: how well a recorded take kept two-handed
//! moments (claps, interlaced fingers, a two-handed grip).
//!
//! ```text
//! cargo run --release -p axcenity-xr --example xr-inspect -- <file.xrtake>
//! ```
//!
//! Reports how much of each hand the headset saw (overall, and while the
//! hands were within 30 cm of each other), the stretches gap filling would
//! blend over under the old rule (any hand not seen) and the current one
//! (a hand beside the other keeps the runtime's estimate), the wearer's and
//! the engine human's hand lengths, and how close the hands came on the
//! wearer and on the solved human, with the space between the hands scaled
//! by height (the old way) and by hand size (the current way).

use std::path::Path;

use axcenity_anim::{Digit, HumanBone, HumanoidMap, Segment, Side};
use axcenity_assets::{BoneTransform, ModelFormat, Pick, XrTakeFile, load_models};
use axcenity_xr::frame::unpack_all;
use axcenity_xr::{
    ALL_JOINTS, Calibration, HandSide, Solver, TrackedFrame, file_settings, hand_scale, hands,
    prepare, standing_eye_height,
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
                .filter(|f| f.hands[s].is_some_and(|h| h.is_tracked(axcenity_xr::HandJoint::Wrist)))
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

    // How close the hands come, wearer vs solved human.
    let mut rows: Vec<Row> = Vec::new();
    for (frame, near) in frames.iter().zip(&near) {
        let (Some(l), Some(r)) = (frame.hands[0], frame.hands[1]) else {
            continue;
        };
        if !*near {
            continue;
        }
        let wearer = closest(&tracked_points(&l), &tracked_points(&r));
        let mut solved = [0.0f32; 2];
        for (i, scale) in [calibration.scale, new_scale].into_iter().enumerate() {
            calibration.hand_scale = scale;
            let mut pose = solver.rest_pose();
            solver.solve(frame, &calibration, &mut pose);
            let [a, b] = solved_points(&solver, &pose);
            solved[i] = closest(&a, &b);
        }
        rows.push((wearer, solved));
    }
    if rows.is_empty() {
        println!("The hands never came within 30 cm with both tracked.");
        return Ok(());
    }
    let mean = |f: &dyn Fn(&Row) -> f32| rows.iter().map(f).sum::<f32>() / rows.len() as f32;
    println!(
        "Closest joints between the hands over {} close frames (mean):",
        rows.len()
    );
    println!(
        "  wearer x hand scale (what the human should show): {:.3} m",
        mean(&|r| r.0 * new_scale)
    );
    println!(
        "  solved, spacing at body scale (old):             {:.3} m, off by {:.3} m",
        mean(&|r| r.1[0]),
        mean(&|r| (r.1[0] - r.0 * new_scale).abs())
    );
    println!(
        "  solved, spacing at hand scale (now):             {:.3} m, off by {:.3} m",
        mean(&|r| r.1[1]),
        mean(&|r| (r.1[1] - r.0 * new_scale).abs())
    );
    let touching = rows.iter().filter(|r| r.0 < 0.02).count();
    println!(
        "  frames touching on the wearer (< 2 cm): {touching}; of those, solved apart > 3 cm: old {}, now {}",
        rows.iter().filter(|r| r.0 < 0.02 && r.1[0] > 0.03).count(),
        rows.iter().filter(|r| r.0 < 0.02 && r.1[1] > 0.03).count()
    );
    Ok(())
}

/// One close frame: how close the hands came on the wearer, and on the
/// solved human at body scale and at hand scale.
type Row = (f32, [f32; 2]);

fn hands_near(frame: &TrackedFrame) -> bool {
    match (&frame.hands[0], &frame.hands[1]) {
        (Some(l), Some(r)) => closest(&tracked_points(l), &tracked_points(r)) < 0.30,
        _ => false,
    }
}

fn tracked_points(hand: &axcenity_xr::Hand) -> Vec<Vec3> {
    // The wrist and every finger joint from the knuckles out.
    hand.joints[1..].iter().map(|pose| pose.position).collect()
}

fn solved_points(solver: &Solver, pose: &[BoneTransform]) -> [Vec<Vec3>; 2] {
    let rig = solver.rig();
    let world = rig.world(pose);
    let map = HumanoidMap::detect(&rig.bones);
    [
        (Side::Left, HumanBone::LeftHand),
        (Side::Right, HumanBone::RightHand),
    ]
    .map(|(side, hand)| {
        let mut bones: Vec<usize> = map.get(hand).into_iter().collect();
        for digit in Digit::ALL {
            for segment in Segment::ALL {
                if let Some(bone) = map.get(HumanBone::Finger(side, digit, segment)) {
                    bones.push(bone);
                    bones.extend(rig.bones.iter().position(|b| b.parent == Some(bone)));
                }
            }
        }
        bones.sort_unstable();
        bones.dedup();
        bones.iter().map(|&b| world[b].w_axis.truncate()).collect()
    })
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
