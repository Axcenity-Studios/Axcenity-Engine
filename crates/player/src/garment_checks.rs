//! Checks a content item must pass in motion and on the feet
//! (`docs/development/character-studio/asset-quality.md` §3 "Stability in
//! motion" and "Footwear", §4 "Motion"), as helpers a content track calls
//! on its own items, and the tests that hold the shipped items to them.
//!
//! - [`motion`]: a clip played on a character, consecutive frames sampled
//!   as a game poses them (`character_capture`'s stage). No **popping**:
//!   a garment corner's jolt (the change in its frame-to-frame step, its
//!   second difference) is no more than [`LEVER`] times the most any skin
//!   corner within [`NEAR`] of it jolts that frame, plus [`POP`]. Cloth
//!   that moves with the body jolts as the body near it does, however hard
//!   the clip moves it (a clip's keys turn a limb faster or slower from one
//!   frame to the next, and cloth standing off the skin, a sole, the
//!   bridge between the legs, swings a little wider than the skin); a pop
//!   (a shape weight that jumps, a twist that wraps round) is a jolt no
//!   skin near it has.
//!   No **tearing**: corners made at one place (a seam
//!   split for its normals or texture) stay within [`TEAR`]. And no hair
//!   corner goes more than [`HAIR_INSIDE`] inside the head. No **holes**:
//!   skin a worn item hides stays under the cloth in every frame (the fit
//!   gate's `holes`).
//! - [`footwear`]: a shoe on a character in a pose: no covered foot corner
//!   through the sole or the upper (a corner the shoe covers at rest, whose
//!   ray out along its normal meets the shoe then, meets no shoe in the
//!   pose: it is outside), and at rest the sole's tread flat on the floor
//!   within [`SOLE_FLAT`].
//!
//! A content specialist checks an item with these on a stage of their own
//! library: `motion(&stage.assets, &description, "Walk", 2..44)` and
//! `footwear(&stage.assets, &description, stance)`, then asserts the
//! report's [`MotionReport::problems`] or [`FootReport::problems`] is
//! empty.

use std::collections::HashMap;
use std::ops::Range;

use axcenity_assets::Assets;
use axcenity_avatar::fit::Surface;
use axcenity_avatar::{Description, WornItem};
use axcenity_render::glam::Vec3;

use super::character_capture::{Stage, Stance, repository_library, stage_world};
use super::fit_gate_tests::{
    Posed, benchmarks, eyewear_fit, hem_corners, hidden_triangles, holes, undressed, worn, worn_in,
};

/// How much more a garment corner may jolt in a frame (its second
/// difference, metres, at 60 frames a second) than the skin near it does,
/// times [`LEVER`]. A pop moves a corner by its whole size in a frame.
pub(crate) const POP: f32 = 0.002;
/// How much wider than the skin near it cloth may swing in a turn: cloth
/// standing a few centimetres off the skin is a little farther from the
/// joint than the skin is.
pub(crate) const LEVER: f32 = 1.25;
/// How near the skin that sets a garment corner's allowance is: about the
/// reach of the bones that move a piece of cloth.
pub(crate) const NEAR: f32 = 0.10;
/// The most corners made at one place may come apart (a split seam, at
/// rest one point): skinned by the same weights they never do.
pub(crate) const TEAR: f32 = 0.0002;
/// The deepest a hair corner may be inside the head (§4 "Motion").
pub(crate) const HAIR_INSIDE: f32 = 0.001;
/// How far from the head's skin a hair corner is looked for: far enough
/// to find one deep inside the head (about 20 cm across).
const HEAD_REACH: f32 = 0.15;
/// How far from flat the sole's tread may be at rest, and from the floor.
pub(crate) const SOLE_FLAT: f32 = 0.002;
/// The deepest a foot corner may be outside its shoe (as the fit gate's
/// poke-through, §3 "Poke-through").
pub(crate) const FOOT_OUT: f32 = 0.001;

/// What one garment did over a clip.
#[derive(Clone, Debug, Default)]
pub(crate) struct GarmentMotion {
    pub name: String,
    /// The most a corner jolted past what the skin near it allows (m), and
    /// the frame it was at.
    pub pop_most: f32,
    pub pop_frame: u32,
    /// Where that corner was then (the file's space), to find it.
    pub pop_at: Vec3,
    /// The farthest corners made at one place came apart (m).
    pub tear_most: f32,
}

/// What a clip did to a character's garments and hair.
#[derive(Clone, Debug, Default)]
pub(crate) struct MotionReport {
    pub character: String,
    pub clip: String,
    pub frames: usize,
    pub garments: Vec<GarmentMotion>,
    /// Hair corners more than [`HAIR_INSIDE`] inside the head (summed over
    /// the frames), and the deepest (m, positive inside).
    pub hair_inside: usize,
    pub hair_deepest: f32,
    /// Hidden skin out from under the cloth (the fit gate's holes, summed
    /// over the frames), and the farthest (m).
    pub holes: usize,
    pub hole_most: f32,
}

/// A limit an item broke: what (a garment's name and the check, `hair`),
/// in which clip or pose, by how much (metres), and a line to read.
#[derive(Clone, Debug)]
pub(crate) struct Problem {
    pub what: String,
    pub case: String,
    pub amount: f32,
    pub line: String,
}

/// A recorded open defect of a draft item: `what` in `case` may break its
/// limit by up to `most` metres. Lower these as items improve; never
/// raise one to pass an item, and never record a `production` item.
pub(crate) struct Record {
    pub what: &'static str,
    pub case: &'static str,
    pub most: f32,
}

/// The problems no record allows, one line each.
pub(crate) fn unrecorded(problems: &[Problem], records: &[Record]) -> Vec<String> {
    problems
        .iter()
        .filter(|p| {
            !records
                .iter()
                .any(|r| r.what == p.what && r.case == p.case && p.amount <= r.most + 1e-5)
        })
        .map(|p| p.line.clone())
        .collect()
}

/// Records no longer earned: one whose defect no problem shows any more
/// (remove it), or that the worst problem it allows is now more than
/// [`SLACK`] under (lower it). Records are ceilings that follow the item
/// down, and a check that stopped finding a recorded defect is caught.
pub(crate) fn stale(problems: &[Problem], records: &[Record]) -> Vec<String> {
    records
        .iter()
        .filter_map(|r| {
            let worst = problems
                .iter()
                .filter(|p| p.what == r.what && p.case == r.case)
                .map(|p| p.amount)
                .reduce(f32::max);
            match worst {
                None => Some(format!(
                    "{} in {}: recorded {:.2} mm, now none: remove the record",
                    r.what,
                    r.case,
                    r.most * 1000.0
                )),
                Some(worst) if worst < r.most - SLACK => Some(format!(
                    "{} in {}: recorded {:.2} mm, now {:.2} mm: lower the record",
                    r.what,
                    r.case,
                    r.most * 1000.0,
                    worst * 1000.0
                )),
                Some(_) => None,
            }
        })
        .collect()
}

/// How far under its record a defect may fall before the record must come
/// down to it.
pub(crate) const SLACK: f32 = 0.001;

impl MotionReport {
    /// Each limit broken.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut add = |what: String, amount: f32, line: String| {
            out.push(Problem {
                what,
                case: self.clip.clone(),
                amount,
                line: format!("{} {} {line}", self.character, self.clip),
            });
        };
        for garment in &self.garments {
            if garment.pop_most > POP {
                add(
                    format!("{} pop", garment.name),
                    garment.pop_most,
                    format!(
                        "{}: a corner jolted {:.2} mm past the skin near it at frame {}",
                        garment.name,
                        garment.pop_most * 1000.0,
                        garment.pop_frame
                    ),
                );
            }
            if garment.tear_most > TEAR {
                add(
                    format!("{} tear", garment.name),
                    garment.tear_most,
                    format!(
                        "{}: a seam opened {:.2} mm",
                        garment.name,
                        garment.tear_most * 1000.0
                    ),
                );
            }
        }
        if self.holes > 0 {
            add(
                "holes".to_owned(),
                self.hole_most,
                format!(
                    "{} hidden skin corners out from under the cloth, the farthest {:.2} mm",
                    self.holes,
                    self.hole_most * 1000.0
                ),
            );
        }
        if self.hair_inside > 0 {
            add(
                "hair".to_owned(),
                self.hair_deepest,
                format!(
                    "{} hair corners inside the head, the deepest {:.2} mm",
                    self.hair_inside,
                    self.hair_deepest * 1000.0
                ),
            );
        }
        out
    }
}

/// For each corner of `mesh`, the skin corners within [`NEAR`] of it (as
/// both are now).
fn near_skin(skin: &Posed, mesh: &Posed) -> Vec<Vec<u32>> {
    let cell = |p: Vec3| (p / NEAR).floor().as_ivec3().to_array();
    let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (k, p) in skin.positions.iter().enumerate() {
        grid.entry(cell(*p)).or_default().push(k as u32);
    }
    mesh.positions
        .iter()
        .map(|p| {
            let [x, y, z] = cell(*p);
            let mut out = Vec::new();
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        for k in grid.get(&[x + dx, y + dy, z + dz]).into_iter().flatten() {
                            if skin.positions[*k as usize].distance(*p) <= NEAR {
                                out.push(*k);
                            }
                        }
                    }
                }
            }
            out
        })
        .collect()
}

/// Each point's jolt (the change in its step, its second difference) over
/// three frames.
fn jolts(before: &[Vec3], then: &[Vec3], now: &[Vec3]) -> Vec<f32> {
    before
        .iter()
        .zip(then)
        .zip(now)
        .map(|((a, b), c)| (*c - *b * 2.0 + *a).length())
        .collect()
}

/// Groups of corners made at one place (more than one each).
fn welds(mesh: &Posed) -> Vec<Vec<usize>> {
    let mut groups: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (k, p) in mesh.positions.iter().enumerate() {
        groups
            .entry((*p * 1e5).round().as_i64vec3().to_array())
            .or_default()
            .push(k);
    }
    groups.into_values().filter(|g| g.len() > 1).collect()
}

/// One frame of a garment against the skin under it, into `out`: each
/// corner's jolt over its last two places (`last`) and `now`, against
/// [`LEVER`] times the most the skin near it (`near`, by corner) jolted
/// (`skin_jolts`; none in the first two frames), and how far apart the
/// corners of each weld group are now.
fn step(
    out: &mut GarmentMotion,
    frame: u32,
    skin_jolts: Option<&[f32]>,
    near: &[Vec<u32>],
    last: &[Vec<Vec3>],
    now: &[Vec3],
    welds: &[Vec<usize>],
) {
    if let (Some(skin), [a, b]) = (skin_jolts, last) {
        let cloth = jolts(a, b, now);
        for (k, (jolt, near)) in cloth.iter().zip(near).enumerate() {
            // The skin's jolt only lowers what's past it, so the skin near
            // a corner is read only until it shows the corner can't be the
            // worst so far. (Read whole for every corner of a long
            // hairstyle against the face's dense skin within `NEAR`, it
            // took most of the checks' time: the idle ran 11 minutes, past
            // nextest's 4.)
            let room = jolt - out.pop_most;
            if room <= 0.0 {
                continue;
            }
            let mut skin_most = 0.0f32;
            for k in near {
                skin_most = skin_most.max(skin[*k as usize]);
                if LEVER * skin_most >= room {
                    break;
                }
            }
            let past = jolt - LEVER * skin_most;
            if past > out.pop_most {
                out.pop_most = past;
                out.pop_frame = frame;
                out.pop_at = now[k];
            }
        }
    }
    for group in welds {
        let a = now[group[0]];
        for k in &group[1..] {
            out.tear_most = out.tear_most.max(a.distance(now[*k]));
        }
    }
}

/// Plays `clip` (a starter clip, `Walk`, `Run`, `Idle`) on `description`
/// and samples `frames` (sixtieths of a second from its start, at least
/// 2): see the module's notes.
pub(crate) fn motion(
    assets: &Assets,
    description: &Description,
    clip: &'static str,
    frames: Range<u32>,
) -> MotionReport {
    let first = frames.start.max(2);
    let (mut world, mut animators) = stage_world(
        assets,
        description,
        Stance::Clip {
            name: clip,
            frames: first,
        },
        &[],
    )
    .unwrap();
    let mut report = MotionReport {
        character: description.name.clone(),
        clip: clip.to_owned(),
        ..MotionReport::default()
    };
    // The seams are found at rest, where corners made at one place are
    // still at one place (a seam already split in the first frame sampled
    // would be two places there, and never be seen to tear).
    let (rest_body, rest_garments) = worn(assets, description, Stance::Rest);
    // The skin the worn items hide, checked for holes in every frame.
    let (bare, _) = worn(assets, &undressed(description), Stance::Rest);
    let hidden = hidden_triangles(&bare, &rest_body);
    // Per garment: the skin near each corner, its welds and its last two
    // places; the skin's last two places.
    struct Track {
        near: Vec<Vec<u32>>,
        welds: Vec<Vec<usize>>,
        last: Vec<Vec<Vec3>>,
    }
    let mut tracks: Vec<Track> = Vec::new();
    let mut skin_last: Vec<Vec<Vec3>> = Vec::new();
    for frame in first..frames.end.max(first + 1) {
        let (body, garments, hair) = worn_in(&world, assets, &animators);
        if tracks.is_empty() {
            for garment in &garments {
                let rest = rest_garments
                    .iter()
                    .find(|g| {
                        g.name == garment.name && g.positions.len() == garment.positions.len()
                    })
                    .unwrap_or(garment);
                tracks.push(Track {
                    near: near_skin(&body, garment),
                    welds: welds(rest),
                    last: Vec::new(),
                });
                report.garments.push(GarmentMotion {
                    name: garment.name.clone(),
                    ..GarmentMotion::default()
                });
            }
        }
        let skin_jolts =
            (skin_last.len() == 2).then(|| jolts(&skin_last[0], &skin_last[1], &body.positions));
        for ((garment, track), out) in garments.iter().zip(&mut tracks).zip(&mut report.garments) {
            step(
                out,
                frame,
                skin_jolts.as_deref(),
                &track.near,
                &track.last,
                &garment.positions,
                &track.welds,
            );
            track.last.push(garment.positions.clone());
            if track.last.len() > 2 {
                track.last.remove(0);
            }
        }
        skin_last.push(body.positions.clone());
        if skin_last.len() > 2 {
            skin_last.remove(0);
        }
        if !hidden.is_empty() {
            let label = format!("{} {clip}@{frame}", description.name);
            let (count, most) = holes(&label, &body, &hidden, &garments);
            report.holes += count;
            if count > 0 {
                report.hole_most = report.hole_most.max(most);
            }
        }
        if !hair.is_empty() {
            let (count, deepest) = hair_in_head(&body, &hair);
            report.hair_inside += count;
            report.hair_deepest = report.hair_deepest.max(deepest);
        }
        report.frames += 1;
        animators.update(&mut world, assets, 1.0 / 60.0);
    }
    report
}

/// Hair corners more than [`HAIR_INSIDE`] inside the body's skin (over the
/// head: the skin above the neck's middle), and the deepest (positive
/// inside).
fn hair_in_head(body: &Posed, hair: &[Posed]) -> (usize, f32) {
    let top = body.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    // The head and the top of the neck: the top 15% of the body's height
    // above its lowest point is far more than a head.
    let low = body.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let from = top - 0.15 * (top - low);
    let head: Vec<[u32; 3]> = body
        .triangles
        .iter()
        .copied()
        .filter(|t| t.iter().all(|v| body.positions[*v as usize].y > from))
        .collect();
    let surface = Surface::new(body.positions.clone(), body.normals.clone(), head);
    let mut count = 0;
    let mut deepest = 0.0f32;
    for strand in hair {
        for p in &strand.positions {
            if p.y < from {
                continue;
            }
            let Some(hit) = surface.closest(*p, HEAD_REACH) else {
                continue;
            };
            let inside = -hit.signed(*p);
            if inside > HAIR_INSIDE && hit.is_over(*p) {
                count += 1;
            }
            deepest = deepest.max(inside.max(0.0) * f32::from(hit.is_over(*p)));
        }
    }
    (count, deepest)
}

/// What a shoe did on a character in a pose.
#[derive(Clone, Debug, Default)]
pub(crate) struct FootReport {
    pub character: String,
    pub pose: String,
    pub shoe: String,
    /// Foot corners the shoe covers at rest, and those outside it now (by
    /// more than [`FOOT_OUT`]), and the farthest (m).
    pub covered: usize,
    pub through: usize,
    pub through_most: f32,
    /// At rest: the tread's lowest and highest point above the floor (m;
    /// the floor is the file's `y = 0`, where the body stands).
    pub tread_low: f32,
    pub tread_high: f32,
}

impl FootReport {
    /// Each limit broken.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut add = |what: &str, amount: f32, line: String| {
            out.push(Problem {
                what: format!("{} {what}", self.shoe),
                case: self.pose.clone(),
                amount,
                line: format!("{} {} {} {line}", self.character, self.pose, self.shoe),
            });
        };
        if self.covered == 0 {
            add("cover", f32::INFINITY, "covers no foot corner".to_owned());
        }
        if self.through > 0 {
            add(
                "through",
                self.through_most,
                format!(
                    "{} foot corners out of the shoe, the farthest {:.2} mm",
                    self.through,
                    self.through_most * 1000.0
                ),
            );
        }
        let off = self.tread_low.abs().max(self.tread_high - self.tread_low);
        if self.pose == "rest" && off > SOLE_FLAT {
            add(
                "tread",
                off,
                format!(
                    "the tread from {:.2} to {:.2} mm above the floor",
                    self.tread_low * 1000.0,
                    self.tread_high * 1000.0
                ),
            );
        }
        out
    }
}

/// Which body corners the shoe covers, posed as `body` and `shoe` are: a
/// ray from the corner out along its normal meets the shoe within 4 cm,
/// away from its hems (the collar and the opening): one flag per corner,
/// false for a corner it doesn't cover.
fn foot_cover(body: &Posed, shoe: &Posed) -> Vec<bool> {
    let surface = Surface::new(
        shoe.positions.clone(),
        shoe.normals.clone(),
        shoe.triangles.clone(),
    );
    let hem = hem_corners(shoe);
    let mut drawn = vec![false; body.positions.len()];
    for t in &body.triangles {
        for v in t {
            drawn[*v as usize] = true;
        }
    }
    body.positions
        .iter()
        .zip(&body.normals)
        .enumerate()
        .map(|(k, (p, n))| {
            drawn[k]
                && *n != Vec3::ZERO
                && surface.cast(*p, *n, 0.04).is_some_and(|hit| {
                    let t = shoe.triangles[hit.triangle as usize];
                    !t.iter().any(|v| hem[*v as usize])
                })
        })
        .collect()
}

/// The footwear check of one shoe: `body_rest` and `shoe_rest` at rest,
/// `body` and `shoe` in the pose named `pose` (`rest` for rest itself).
fn foot_report(
    character: &str,
    pose: &str,
    body_rest: &Posed,
    shoe_rest: &Posed,
    body: &Posed,
    shoe: &Posed,
) -> FootReport {
    let covered = foot_cover(body_rest, shoe_rest);
    let still = foot_cover(body, shoe);
    let surface = Surface::new(
        shoe.positions.clone(),
        shoe.normals.clone(),
        shoe.triangles.clone(),
    );
    let mut report = FootReport {
        character: character.to_owned(),
        pose: pose.to_owned(),
        shoe: shoe.name.clone(),
        covered: covered.iter().filter(|c| **c).count(),
        ..FootReport::default()
    };
    for (k, p) in body.positions.iter().enumerate() {
        if !covered[k] || still[k] {
            continue;
        }
        // Out of the shoe: how far from it.
        let far = surface.closest(*p, 0.05).map_or(0.05, |hit| hit.distance);
        if far > FOOT_OUT {
            report.through += 1;
            report.through_most = report.through_most.max(far);
        }
    }
    // The tread: the shoe's faces that face the floor (within 25 degrees
    // of straight down) under the foot, at rest.
    let mut low = f32::MAX;
    let mut high = f32::MIN;
    let lowest = shoe_rest
        .positions
        .iter()
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    for t in &shoe_rest.triangles {
        let [a, b, c] = t.map(|v| shoe_rest.positions[v as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        // The tread is the bottom: faces down and within 1 cm of the
        // lowest point (not the inner floor above it, nor a toe cap's
        // underside that curves up).
        if n.y < -0.9 && [a, b, c].iter().all(|p| p.y < lowest + 0.01) {
            for p in [a, b, c] {
                low = low.min(p.y);
                high = high.max(p.y);
            }
        }
    }
    if low <= high {
        report.tread_low = low;
        report.tread_high = high;
    }
    report
}

/// The human cast (both frames) in MakeHuman's shirt and jeans with shoes,
/// as the fit gate dresses it, each with a hairstyle (a different one for
/// each body, in turn).
fn human_cast() -> Vec<Description> {
    let hair = [
        "makehuman/hair-afro01",
        "makehuman/hair-bob01",
        "makehuman/hair-bob02",
        "makehuman/hair-braid01",
        "makehuman/hair-long01",
        "makehuman/hair-ponytail01",
        "makehuman/hair-short01",
        "makehuman/hair-short02",
        "makehuman/hair-short03",
        "makehuman/hair-short04",
    ];
    benchmarks("human-")
        .into_iter()
        .filter(|d| d.name.contains("-cast-"))
        .enumerate()
        .map(|(k, mut d)| {
            let outfit = if d.name.contains("-feminine-") {
                [
                    "makehuman/female-casualsuit01-tshirt",
                    "makehuman/female-casualsuit01-jeans",
                    "makehuman/shoes04",
                ]
            } else {
                [
                    "makehuman/male-casualsuit01-shirt",
                    "makehuman/male-casualsuit01-jeans",
                    "makehuman/shoes01",
                ]
            };
            for id in outfit.into_iter().chain([hair[k % hair.len()]]) {
                if !d.items.iter().any(|worn| worn.id == id) {
                    d.items.push(WornItem::new(id));
                }
            }
            d
        })
        .collect()
}

/// A clip's frames for the checks: one stride of the walk and the run
/// from their start (the clip played alone holds its last frame at its
/// end: the walk, which is the library's jog, at frame 56, the run, its
/// sprint, at frame 40; ADR-0049), and a second of the idle.
fn frames_of(clip: &str) -> Range<u32> {
    match clip {
        "Idle" => 2..62,
        "Run" => 2..40,
        _ => 2..56,
    }
}

pub(super) fn check_motion(
    stage: &Stage,
    cast: &[Description],
    clip: &'static str,
    records: &[Record],
) {
    let mut problems = Vec::new();
    // The characters are played on several threads at once, each its own
    // world (one after another, the idle took 11 minutes in the cloud
    // container, past nextest's 4), and reported in the cast's order.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let share = cast.len().div_ceil(threads).max(1);
    let reports: Vec<MotionReport> = std::thread::scope(|scope| {
        let parts: Vec<_> = cast
            .chunks(share)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|description| {
                            motion(&stage.assets, description, clip, frames_of(clip))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().expect("a share of the cast"))
            .collect()
    });
    for (description, report) in cast.iter().zip(reports) {
        println!(
            "{} {clip}: {} frames; {}; hair inside {} (deepest {:.2} mm); holes {} ({:.2} mm)",
            report.character,
            report.frames,
            report
                .garments
                .iter()
                .map(|g| format!(
                    "{} pop {:.2} mm @{} at {:.3} tear {:.3} mm",
                    g.name,
                    g.pop_most * 1000.0,
                    g.pop_frame,
                    g.pop_at,
                    g.tear_most * 1000.0
                ))
                .collect::<Vec<_>>()
                .join(", "),
            report.hair_inside,
            report.hair_deepest * 1000.0,
            report.holes,
            report.hole_most * 1000.0
        );
        assert!(
            !report.garments.is_empty(),
            "{}: no garments",
            description.name
        );
        problems.extend(report.problems());
    }
    let left = unrecorded(&problems, records);
    assert!(left.is_empty(), "{left:#?}");
    let old = stale(&problems, records);
    assert!(old.is_empty(), "{old:#?}");
}

// What the motion and footwear checks still find (wave 4, CO9 part 2), as
// records of open defects of draft items (`co9-fit-2.md`, open issues):
// not accepted behaviour. Lower them as the items improve; never raise
// one. The underwear has none: it moves with the skin in every clip.

// What the motion checks find on the human base's draft
// items (MakeHuman's clothes and hair, first measured 2026-11-25 with the
// starter animations baked on its own skeleton), as records of open
// defects: each fails past its record, and when it is no longer found.
//
// "holes" is the fit gate's "hidden skin showing" over a clip's frames:
// skin the outfits' own files hide (MakeHuman's `delete_verts`, their
// cover maps) that their cloth doesn't cover, at the men's collar and at
// the ankles and insteps between the jeans and the shoes (the gate's
// record: 34.5 mm at rest, 48.6 mm in the stride). In 4K captures of the
// idle, the walk and the run from the front, three-quarter and back no
// gap shows there (2026-11-25). The ponytail swings 2 cm past the head
// in a stride.
//
// Measured again the same day when the collarbones were turned against
// the chest instead of the world (`mocap.SWUNG`, the motion review;
// ADR-0049, decision 5: a record follows the motion). The idle's holes
// 44.6 to 51.7 mm: the men's shirt, about nine hidden corners behind the
// right armpit (seven of the twelve men are past the old record), where
// the old bake squared the shoulders to the room while the chest stood
// turned in the library's stance. The run's 49.4 to 46.0 mm; the walk's
// is as it was.
//
// 2026-11-30: the body corners began moving the joints their shapes move
// (`Corner::bones`; an old body's hands had turned about joints outside
// them), so the old bodies' joints are where their skin is: the walk's
// holes 49.6 to 46.3 mm, and the run's 46.0 to 46.2 mm (the light elder
// man's shirt, behind the armpit).
//
// 2026-12-23: the corrective shapes' normals were corrected to turn as
// the shaped skin does. No corner moved, but holes are measured along
// the normals, so the walk's rose 46.3 to 48.2 mm (the light elder man).
//
// 2026-12-24: the jog (the Walk state) and the sprint (Run) were
// straightened (`posture.py`: the chest and upper chest keep at most
// about 10 degrees of forward bend past rest, the neck and collarbones
// their turn in the world). A record follows the motion (ADR-0049,
// decision 5). The holes are one corner each of the elder men's hidden
// skin under the left armpit, where the arm hangs over it: the light
// elder man's walk 48.2 to 51.9 mm (frame 10), his run 46.1 to 47.5 mm
// (frame 25); his idle already reaches 48.5 mm there. Seen from the
// side and the front at those frames, with the hidden skin left out as
// the game draws it, nothing shows (the before and after renders are
// in the pull request). The ponytail's swing past the head in a stride
// rose 20.9 to 21.8 mm in the walk and 16.3 to 16.4 mm in the run, with
// no jump to see at its worst frame. Letting the collarbones follow the
// chest instead put the run's holes back under the old record but
// raised the fit gate's walk frame (hidden skin 29.4 to 47.9 mm on 27
// bodies), so they keep their turn.
//
// 2026-12-25: the default shirt's back and sides were drawn in nearer
// the body (`garment_refit.py`): the elder men's armpit holes fell in the
// walk 52.0 to 44.8 mm and in the idle 51.7 to 48.6 mm (the run's stayed
// under its record).
//
// 2026-12-26: the walks' upper arms come in toward the body
// (`relaxed_arms.py`): the light elder man's deepest hidden corner, at
// his left side under the arm (frame 8), rose 44.8 to 45.9 mm. Drawn as
// the game draws it (hidden skin left out) beside the library's arms
// from the side, behind and below: the sleeve covers it either way and
// nothing opens.
//
// 2026-12-26: the Idle stands at ease (`relaxed_stand.py`), its arms in
// beside the thighs and kept clear of each body by the Animator
// (`arms_clear`), which turns an arm out at the shoulder where the
// hand would meet a wider body or its clothes. On the distinctive man
// that turn opens his right armpit's deepest hidden corner 48.6 to
// 48.8 mm (frame 28; 48.61 without the turn). Drawn as the game draws it
// (hidden skin left out), from beside and below the armpit, with and
// without the turn: nothing opens, the same cloth either way.
//
// 2026-12-29: with the takes' joints turned on their hinges (PRs 1837 and
// 1853), the light elder man's deepest hidden corner fell in the idle
// 48.8 to 47.7 mm and in the run 47.5 to 46.1 mm.
//
// 2026-12-30: the navy shirt eased 4 mm off the skin (PR 2031) left a
// patch under each armpit that its file hides 48 mm from any cloth as the
// light elder man's arm hangs in the idle (48.05 mm, past the record).
// That skin is drawn now (`skin_cover.py` `DRAWN_IN`): the idle's deepest
// hidden corner is the heavyset man's, 45.55 mm, and the walk's 46.0 to
// 43.85 mm.
const HUMAN_IDLE_RECORDS: [Record; 1] = [Record {
    what: "holes",
    case: "Idle",
    most: 0.0456,
}];
const HUMAN_WALK_RECORDS: [Record; 2] = [
    Record {
        what: "holes",
        case: "Walk",
        most: 0.0439,
    },
    Record {
        what: "HairPonytail01 pop",
        case: "Walk",
        most: 0.0218,
    },
];
const HUMAN_RUN_RECORDS: [Record; 2] = [
    Record {
        what: "holes",
        case: "Run",
        most: 0.0461,
    },
    Record {
        what: "HairPonytail01 pop",
        case: "Run",
        most: 0.0165,
    },
];

#[test]
fn human_garments_and_hair_stay_steady_in_the_idle() {
    let stage = Stage::new("motion-human-idle", &repository_library()).expect("the stage");
    check_motion(&stage, &human_cast(), "Idle", &HUMAN_IDLE_RECORDS);
}

#[test]
fn human_garments_and_hair_stay_steady_in_the_walk() {
    let stage = Stage::new("motion-human-walk", &repository_library()).expect("the stage");
    check_motion(&stage, &human_cast(), "Walk", &HUMAN_WALK_RECORDS);
}

#[test]
fn human_garments_and_hair_stay_steady_in_the_run() {
    let stage = Stage::new("motion-human-run", &repository_library()).expect("the stage");
    check_motion(&stage, &human_cast(), "Run", &HUMAN_RUN_RECORDS);
}

/// Bodies the round glasses' arms are known to go into, and how far at
/// most (metres): see the test below.
const ROUND_GLASSES_KNOWN: [(&str, f32); 2] = [
    ("human-feminine-cast-asymmetry", 0.0025),
    ("human-masculine-cast-asymmetry", 0.0025),
];

/// Bodies our longer cuts are known to go into, and how far at most
/// (metres): see the test below. MakeHuman's own long cut goes into every
/// body, up to 41 mm (the heavy muscular man's), its ponytail 2.5 to 2.8 mm.
const LONG_CUTS_KNOWN: [(&str, &str, f32); 16] = [
    (
        "human-blend-body-heavy-muscular",
        "axcenity/hair-long01-soft-hairline",
        0.011,
    ),
    (
        "human-blend-body-heavy-muscular",
        "axcenity/hair-long01-wavy",
        0.012,
    ),
    (
        "human-blend-body-heavy-muscular",
        "axcenity/hair-long01-wavy-shoulder",
        0.011,
    ),
    (
        "human-feminine-body-heavy-muscular",
        "axcenity/hair-long01-soft-hairline",
        0.0095,
    ),
    (
        "human-feminine-body-heavy-muscular",
        "axcenity/hair-long01-wavy",
        0.0095,
    ),
    (
        "human-feminine-body-heavy-muscular",
        "axcenity/hair-long01-wavy-shoulder",
        0.0095,
    ),
    (
        "human-masculine-body-heavy-muscular",
        "axcenity/hair-long01-soft-hairline",
        0.016,
    ),
    (
        "human-masculine-body-heavy-muscular",
        "axcenity/hair-long01-wavy",
        0.017,
    ),
    (
        "human-masculine-body-heavy-muscular",
        "axcenity/hair-long01-wavy-shoulder",
        0.016,
    ),
    // The wavy cuts' bigger waves (18 mm) touch the heavy soft bodies by
    // a corner each, about a millimetre.
    (
        "human-feminine-body-heavy-soft",
        "axcenity/hair-long01-wavy",
        0.0012,
    ),
    (
        "human-masculine-body-heavy-soft",
        "axcenity/hair-long01-wavy",
        0.0015,
    ),
    (
        "human-masculine-body-heavy-soft",
        "axcenity/hair-long01-wavy-shoulder",
        0.0015,
    ),
    (
        "human-blend-body-tallest",
        "axcenity/hair-ponytail01-bun",
        0.0014,
    ),
    (
        "human-feminine-body-tallest",
        "axcenity/hair-ponytail01-bun",
        0.0019,
    ),
    (
        "human-masculine-body-slight",
        "axcenity/hair-ponytail01-bun",
        0.0056,
    ),
    (
        "human-masculine-body-tallest",
        "axcenity/hair-ponytail01-bun",
        0.0011,
    ),
];

/// The pieces made for the site's avatar maker (the buzz cut, the short
/// cut combed back, the four longer cuts and the thin round metal glasses)
/// fit every benchmark body at rest, not only the gate's three of each body
/// type: no hair corner inside the head, and the glasses on the nose and
/// over the ears, but for the known few (`LONG_CUTS_KNOWN`,
/// `ROUND_GLASSES_KNOWN`), held to what they go in by now.
#[test]
fn the_avatar_makers_hairstyles_and_round_glasses_fit_every_body() {
    let stage = Stage::new("fit-new-pieces", &repository_library()).expect("the stage");
    let bodies = benchmarks("human-");
    assert!(bodies.len() >= 20, "{} bodies", bodies.len());
    let mut failing = Vec::new();
    for description in &bodies {
        for hair in [
            "axcenity/hair-short01-buzz",
            "axcenity/hair-short04-swept-back",
            "axcenity/hair-long01-soft-hairline",
            "axcenity/hair-long01-wavy",
            "axcenity/hair-long01-wavy-shoulder",
            "axcenity/hair-ponytail01-bun",
        ] {
            let mut worn_by = description.clone();
            worn_by.items.retain(|item| !item.id.contains("/hair-"));
            worn_by.items.push(WornItem::new(hair));
            // The library's hairstyles are posed as garments are (named
            // for their object, `HairShort01Buzz`).
            let (body, worn_now) = worn(&stage.assets, &worn_by, Stance::Rest);
            let strands: Vec<Posed> = worn_now
                .into_iter()
                .filter(|g| g.name.starts_with("Hair"))
                .collect();
            assert!(
                !strands.is_empty(),
                "{} in {hair}: no hair worn",
                description.name
            );
            let (inside, deepest) = hair_in_head(&body, &strands);
            // The three long cuts on the heavy muscular bodies (their necks
            // and shoulders swell further out than the cut's copies of the
            // body's shapes reach) and the bun on four bodies.
            let known = LONG_CUTS_KNOWN.iter().any(|(body, cut, most)| {
                *body == description.name && *cut == hair && deepest <= *most
            });
            if inside > 0 && !known {
                failing.push(format!(
                    "{} in {hair}: {inside} corners inside the head, {:.2} mm",
                    description.name,
                    deepest * 1000.0
                ));
            }
        }
        let mut worn_by = description.clone();
        worn_by
            .items
            .push(WornItem::new("axcenity/glasses-wire-round"));
        let (body, garments) = worn(&stage.assets, &worn_by, Stance::Rest);
        let glasses = garments
            .iter()
            .find(|g| g.name == "WireRound")
            .unwrap_or_else(|| panic!("{}: the glasses aren't worn", description.name));
        let label = format!("{} in the round glasses", description.name);
        let (count, worst) = eyewear_fit(&label, &body, glasses);
        // The two lopsided test faces (one ear 35% bigger and raised, the
        // other smaller and lowered) still take the arm by the bigger ear
        // up to 2.4 mm in (MakeHuman's round pair: 15 bodies, up to 4.9 mm).
        let known = ROUND_GLASSES_KNOWN
            .iter()
            .any(|(body, most)| *body == description.name && worst <= *most);
        if count > 0 && !known {
            failing.push(format!(
                "{label}: {count} corners, {:.2} mm",
                worst * 1000.0
            ));
        }
    }
    assert!(failing.is_empty(), "{failing:#?}");
}

/// The bobs' ends rest on the shoulders of every benchmark body
/// (`hair_ends.py`): on a heavier, more muscular or slighter body the neck
/// and the tops of the shoulders move, and the ends move with them as one
/// sheet rather than kinking out into a ruffle. Each such body is held
/// against its family's default body: neighbouring hair corners move alike
/// (`bend_between`, at most each cut's bend in `BOBS`), and no more of the
/// cut goes into the head than by now (MakeHuman's bob01 and bob02 tuck
/// their inner edges into the neck on every body, the default too). Before
/// `hair_ends.py` the blunt bob bent up to 10.9 on the heavy soft body.
#[test]
fn the_bobs_rest_on_every_bodys_shoulders() {
    let stage = Stage::new("fit-bobs", &repository_library()).expect("the stage");
    let bodies: Vec<Description> = benchmarks("human-")
        .into_iter()
        .filter(|d| d.name.contains("-body-"))
        .collect();
    assert!(bodies.len() >= 30, "{} bodies", bodies.len());
    // The bodies whose build differs from their default's: hair_ends.py
    // spreads the build's shapes (age and height are other shapes).
    let built = |name: &str| {
        ["-heavy", "-muscular", "-slight", "-slim"]
            .iter()
            .any(|kind| name.contains(kind))
    };
    let hair_on = |description: &Description, hair: &str| {
        let mut worn_by = description.clone();
        worn_by.items.retain(|item| !item.id.contains("/hair-"));
        worn_by.items.push(WornItem::new(hair));
        let (body, worn_now) = worn(&stage.assets, &worn_by, Stance::Rest);
        let strands: Vec<Posed> = worn_now
            .into_iter()
            .filter(|g| g.name.starts_with("Hair"))
            .collect();
        assert!(
            !strands.is_empty(),
            "{} in {hair}: no hair worn",
            description.name
        );
        (body, strands)
    };
    let mut failing = Vec::new();
    for (hair, most_bend, most_in) in BOBS {
        let mut defaults = HashMap::new();
        for description in bodies.iter().filter(|d| d.name.ends_with("-body-default")) {
            let family = description
                .name
                .trim_end_matches("-body-default")
                .to_owned();
            defaults.insert(family, hair_on(description, hair).1);
        }
        for description in bodies.iter().filter(|d| built(&d.name)) {
            let (body, strands) = hair_on(description, hair);
            let family = &description.name[..description.name.find("-body-").unwrap()];
            let bend = bend_between(&defaults[family], &strands);
            let (inside, deepest) = hair_in_head(&body, &strands);
            eprintln!(
                "{} in {hair}: bend {bend:.3}, {inside} corners in the head, {:.2} mm",
                description.name,
                deepest * 1000.0
            );
            if bend > most_bend {
                failing.push(format!("{} in {hair}: bends {bend:.3}", description.name));
            }
            if deepest > most_in {
                failing.push(format!(
                    "{} in {hair}: {inside} corners in the head, {:.2} mm",
                    description.name,
                    deepest * 1000.0
                ));
            }
        }
    }
    assert!(failing.is_empty(), "{failing:#?}");
}

/// How far a hairstyle worn on another body bends against its copy on the
/// default body: the most any two corners joined by an edge move apart
/// (or together) over the edge's length. A cut that moves as one sheet
/// bends little; ends that follow the shoulders while the hair above them
/// stays put bend a lot.
fn bend_between(default: &[Posed], other: &[Posed]) -> f32 {
    let mut most = 0.0f32;
    for (a, b) in default.iter().zip(other) {
        assert_eq!(a.positions.len(), b.positions.len(), "{}", a.name);
        let moved = |i: u32| b.positions[i as usize] - a.positions[i as usize];
        for t in &a.triangles {
            for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let length = a.positions[i as usize].distance(a.positions[j as usize]);
                if length < BOB_EDGE {
                    continue;
                }
                most = most.max((moved(i) - moved(j)).length() / length);
            }
        }
    }
    most
}

/// Edges shorter than this (metres) are left out of the bend: a tiny edge
/// turns a fraction of a millimetre into a big ratio.
const BOB_EDGE: f32 = 0.002;

/// The eight bobs `hair_ends.py` rests on the shoulders: the most each
/// bends between bodies (`bend_between`; before, 3.1 to 10.9 but for
/// bob02's 2.2), and how far at most (metres) it goes into the head.
const BOBS: [(&str, f32, f32); 8] = [
    ("makehuman/hair-bob01", 2.3, 0.0345),
    ("makehuman/hair-bob02", 2.55, 0.0605),
    ("makehuman/hair-bob-blunt", 1.1, 0.0071),
    ("makehuman/hair-bob-blunt-bangs", 1.35, 0.0035),
    ("makehuman/hair-bob-curled-under", 1.3, 0.005),
    ("makehuman/hair-bob-curled-under-bangs", 1.4, 0.0009),
    ("makehuman/hair-bob-inverted", 1.05, 0.0065),
    ("makehuman/hair-bob-inverted-bangs", 1.1, 0.0182),
];

/// The checks catch what they are for: a garment corner moved 1 cm for
/// one frame is a pop; corners made at one place moved apart are a tear;
/// a hair corner pushed into the head is inside it.
#[test]
fn the_motion_checks_catch_a_pop_a_tear_and_hair_in_the_head() {
    // A unit square of skin and a garment over it.
    let skin = Posed {
        name: "Body".to_owned(),
        positions: vec![
            Vec3::new(0.0, 1.6, 0.0),
            Vec3::new(0.08, 1.6, 0.0),
            Vec3::new(0.0, 1.68, 0.0),
            Vec3::new(0.08, 1.68, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
        ],
        normals: vec![Vec3::Z; 5],
        triangles: vec![[0, 1, 2], [1, 3, 2]],
    };
    let garment = Posed {
        name: "Cloth".to_owned(),
        positions: vec![Vec3::new(0.04, 1.64, 0.003), Vec3::new(0.04, 1.64, 0.003)],
        normals: vec![Vec3::Z; 2],
        triangles: vec![],
    };
    // The skin near the cloth: the square's four corners, not the far one
    // (1.64 m below it).
    assert_eq!(near_skin(&skin, &garment)[0].len(), 4);
    assert_eq!(welds(&garment), vec![vec![0, 1]]);
    // A corner that steps 1 cm out of line in one frame jolts 1 cm; one
    // moving steadily doesn't.
    let at = |x: f32| vec![Vec3::new(x, 0.0, 0.0)];
    assert!((jolts(&at(0.0), &at(0.01), &at(0.02))[0]).abs() < 1e-6);
    assert!((jolts(&at(0.0), &at(0.01), &at(0.03))[0] - 0.01).abs() < 1e-6);
    // Hair 2 mm inside the skin (behind it) over the head.
    let hair = Posed {
        positions: vec![Vec3::new(0.04, 1.64, -0.002), Vec3::new(0.04, 1.64, 0.004)],
        ..garment.clone()
    };
    let (count, deepest) = hair_in_head(&skin, &[hair]);
    assert_eq!(count, 1);
    assert!((deepest - 0.002).abs() < 1e-4, "{deepest}");
    // A report with a pop, a tear, hair in the head and holes names each.
    let report = MotionReport {
        character: "c".to_owned(),
        clip: "Walk".to_owned(),
        frames: 3,
        garments: vec![GarmentMotion {
            name: "Cloth".to_owned(),
            pop_most: 0.01,
            pop_frame: 2,
            pop_at: Vec3::ZERO,
            tear_most: 0.001,
        }],
        hair_inside: 1,
        hair_deepest: 0.002,
        holes: 2,
        hole_most: 0.004,
    };
    let problems = report.problems();
    assert_eq!(problems.len(), 4, "{problems:?}");
    assert!(
        problems
            .iter()
            .any(|p| p.what == "holes" && p.amount == 0.004)
    );
}

/// A garment that moves with the skin passes a frame; one corner thrown
/// 1 cm out of line for one frame is a pop; corners made at one place
/// coming 1 mm apart are a tear (`step`, the frame-by-frame core of
/// [`motion`]).
#[test]
fn a_frame_with_a_corner_thrown_out_of_line_is_a_pop_and_a_split_seam_a_tear() {
    // Skin and cloth both speeding up the same way: they jolt alike.
    let speeding = |k: f32| Vec3::new(0.01 * k + 0.002 * k * k, 0.0, 0.0);
    let skin_jolts = jolts(&[speeding(0.0)], &[speeding(1.0)], &[speeding(2.0)]);
    let near = vec![vec![0u32]; 3];
    // Three cloth corners; the last two made at one place.
    let cloth = |k: f32| {
        let at = speeding(k);
        vec![
            at + Vec3::Y * 0.01,
            at + Vec3::Z * 0.01,
            at + Vec3::Z * 0.01,
        ]
    };
    let welds = vec![vec![1usize, 2]];
    let mut steady = GarmentMotion::default();
    step(
        &mut steady,
        2,
        Some(&skin_jolts),
        &near,
        &[cloth(0.0), cloth(1.0)],
        &cloth(2.0),
        &welds,
    );
    assert!(steady.pop_most <= 1e-6, "{steady:?}");
    assert!(steady.tear_most <= 1e-6, "{steady:?}");
    // The first corner thrown 1 cm out of line in the middle frame: its
    // jolt over the next frame is 2 cm the skin doesn't have.
    let mut thrown = cloth(1.0);
    thrown[0] += Vec3::X * 0.01;
    let mut popped = GarmentMotion::default();
    step(
        &mut popped,
        2,
        Some(&skin_jolts),
        &near,
        &[cloth(0.0), thrown],
        &cloth(2.0),
        &welds,
    );
    assert!(popped.pop_most > POP, "{popped:?}");
    assert_eq!(popped.pop_frame, 2);
    // The welded corners 1 mm apart now.
    let mut split = cloth(2.0);
    split[2] += Vec3::Y * 0.001;
    let mut torn = GarmentMotion::default();
    step(
        &mut torn,
        2,
        Some(&skin_jolts),
        &near,
        &[cloth(0.0), cloth(1.0)],
        &split,
        &welds,
    );
    assert!(torn.tear_most > TEAR, "{torn:?}");
    let report = MotionReport {
        character: "c".to_owned(),
        clip: "Walk".to_owned(),
        frames: 3,
        garments: vec![
            GarmentMotion {
                name: "Popped".to_owned(),
                ..popped
            },
            GarmentMotion {
                name: "Torn".to_owned(),
                ..torn
            },
            GarmentMotion {
                name: "Steady".to_owned(),
                ..steady
            },
        ],
        ..MotionReport::default()
    };
    let what: Vec<String> = report.problems().into_iter().map(|p| p.what).collect();
    assert_eq!(what, ["Popped pop", "Torn tear"]);
}

/// A box shoe (outside faces out, 10 × 8 × 24 cm, its sole on the floor;
/// the bottom raised by `tilt` at its front) as one closed mesh.
fn box_shoe(tilt: f32) -> Posed {
    let (x, y, z) = (0.05, 0.08, 0.12);
    let mut positions = Vec::new();
    for k in 0..8 {
        let at = Vec3::new(
            if k & 1 == 0 { -x } else { x },
            if k & 2 == 0 { 0.0 } else { y },
            if k & 4 == 0 { -z } else { z },
        );
        // The front of the sole raised: a tread that isn't flat.
        let raised = if at.y == 0.0 && at.z > 0.0 { tilt } else { 0.0 };
        positions.push(at + Vec3::Y * raised);
    }
    // Each side's corners counter-clockwise seen from outside.
    let quads = [
        [0, 1, 5, 4], // bottom (-Y)
        [2, 6, 7, 3], // top (+Y)
        [0, 2, 3, 1], // back (-Z)
        [4, 5, 7, 6], // front (+Z)
        [0, 4, 6, 2], // left (-X)
        [1, 3, 7, 5], // right (+X)
    ];
    let triangles: Vec<[u32; 3]> = quads
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .collect();
    let normals = axcenity_avatar::fit::vertex_normals(&positions, &triangles);
    Posed {
        name: "Shoes_Box".to_owned(),
        positions,
        normals,
        triangles,
    }
}

/// A foot inside [`box_shoe`]: a sole patch 1 cm over the floor facing
/// down and an instep patch 2 cm under the box's top facing up, `drop`
/// lower.
fn box_foot(drop: f32) -> Posed {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut triangles = Vec::new();
    for (y, normal) in [(0.01, -Vec3::Y), (0.06, Vec3::Y)] {
        let first = positions.len() as u32;
        for i in 0..5 {
            for j in 0..9 {
                positions.push(Vec3::new(
                    -0.03 + 0.015 * i as f32,
                    y - drop,
                    -0.08 + 0.02 * j as f32,
                ));
                normals.push(normal);
            }
        }
        for i in 0..4u32 {
            for j in 0..8u32 {
                let a = first + i * 9 + j;
                triangles.push([a, a + 1, a + 9]);
                triangles.push([a + 1, a + 10, a + 9]);
            }
        }
    }
    Posed {
        name: "Body".to_owned(),
        positions,
        normals,
        triangles,
    }
}

/// The footwear check finds a foot pushed 5 mm through the sole, and a
/// tread 5 mm off flat at rest; a foot inside a flat shoe passes.
#[test]
fn the_footwear_check_finds_a_foot_through_the_sole_and_a_tread_off_flat() {
    let (foot, shoe) = (box_foot(0.0), box_shoe(0.0));
    let fits = foot_report("c", "rest", &foot, &shoe, &foot, &shoe);
    assert_eq!(fits.covered, foot.positions.len(), "{fits:?}");
    assert!(fits.problems().is_empty(), "{:?}", fits.problems());
    // The foot 1.5 cm lower in a pose: its sole 5 mm under the shoe's.
    let through = foot_report("c", "Walk@18", &foot, &shoe, &box_foot(0.015), &shoe);
    assert_eq!(through.through, 45, "{through:?}");
    assert!((through.through_most - 0.005).abs() < 1e-4, "{through:?}");
    let what: Vec<String> = through.problems().into_iter().map(|p| p.what).collect();
    assert_eq!(what, ["Shoes_Box through"]);
    // The tread's front 5 mm up at rest.
    let tilted = box_shoe(0.005);
    let tread = foot_report("c", "rest", &foot, &tilted, &foot, &tilted);
    assert!(
        (tread.tread_high - tread.tread_low - 0.005).abs() < 1e-4,
        "{tread:?}"
    );
    let what: Vec<String> = tread.problems().into_iter().map(|p| p.what).collect();
    assert_eq!(what, ["Shoes_Box tread"]);
}

/// A record whose defect is gone, or which is well over it, is stale.
#[test]
fn a_record_no_longer_earned_is_stale() {
    let problem = |amount| Problem {
        what: "Draft pop".to_owned(),
        case: "Walk".to_owned(),
        amount,
        line: String::new(),
    };
    let records = [Record {
        what: "Draft pop",
        case: "Walk",
        most: 0.005,
    }];
    assert!(stale(&[problem(0.0045)], &records).is_empty());
    assert_eq!(stale(&[problem(0.003)], &records).len(), 1);
    assert_eq!(stale(&[], &records).len(), 1);
}

/// How far into the skin or cloth beside it (the torso's and the thighs')
/// a hanging hand may press, metres: a hand may rest against the thigh, as
/// a relaxed one does, but not sink into it.
pub(crate) const HAND_INSIDE: f32 = 0.003;
/// How near the hips or thighs a hanging hand comes at least, metres: a
/// relaxed arm hangs beside them, not held out.
pub(crate) const HAND_BESIDE: f32 = 0.065;
/// How near a surface a hand's corner is measured against it, metres:
/// farther, the nearest corner may be round a curve and its normal say
/// nothing about in or out.
const HAND_NEAR: f32 = 0.03;

/// The deepest a hand of `description` goes into its hips, thighs or
/// waist (its skin, or cloth over them) through the starter Idle, metres
/// (0 when it never touches), and the second into it where it is deepest.
/// Hands and the trunk are told apart at rest (the A-pose): the hands hang
/// out past the hips there. Each hand corner is measured against the
/// nearest triangle of the trunk's skin or cloth: inside is behind it.
pub(crate) fn hands_inside(assets: &Assets, description: &Description) -> HandsBeside {
    let (rest_body, rest_garments) = worn(assets, description, Stance::Rest);
    let trunk = |p: Vec3| p.x.abs() < 0.24 && (0.55..1.3).contains(&p.y);
    let hand = |p: Vec3| p.x.abs() > 0.4 && p.y < 1.15;
    let hands: Vec<usize> = (0..rest_body.positions.len())
        .filter(|&k| hand(rest_body.positions[k]))
        .collect();
    assert!(
        !hands.is_empty(),
        "{}: no hands found at rest",
        description.name
    );
    let (mut world, mut animators) = stage_world(
        assets,
        description,
        Stance::Clip {
            name: "Idle",
            frames: 2,
        },
        &[],
    )
    .unwrap();
    let (mut deepest, mut when, mut nearest) = (0.0f32, 0.0, f32::MAX);
    for frame in 0..600 {
        if frame % 60 == 30 {
            let (body, garments, _) = worn_in(&world, assets, &animators);
            let at: Vec<Vec3> = hands.iter().map(|&k| body.positions[k]).collect();
            let (low, high) = at
                .iter()
                .fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let (low, high) = (low - Vec3::splat(HAND_NEAR), high + Vec3::splat(HAND_NEAR));
            // The trunk's triangles near the hands: the skin's, and each
            // garment's that were in the trunk at rest (not a sleeve).
            let mut near: Vec<[Vec3; 3]> = Vec::new();
            let mut gather = |mesh: &Posed, rest: &Posed| {
                for t in &mesh.triangles {
                    let corners = t.map(|v| mesh.positions[v as usize]);
                    if t.iter().all(|&v| trunk(rest.positions[v as usize]))
                        && corners
                            .iter()
                            .any(|p| p.cmpge(low).all() && p.cmple(high).all())
                    {
                        near.push(corners);
                    }
                }
            };
            gather(&body, &rest_body);
            for garment in &garments {
                if let Some(rest) = rest_garments.iter().find(|g| {
                    g.name == garment.name && g.positions.len() == garment.positions.len()
                }) {
                    gather(garment, rest);
                }
            }
            for p in &at {
                // The nearest triangle, and which side of it the corner is.
                let Some((distance, inside)) = near
                    .iter()
                    .map(|t| {
                        let q = closest_on_triangle(*p, t);
                        let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                        (q.distance(*p), -(*p - q).dot(normal))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                else {
                    continue;
                };
                if distance < HAND_NEAR && inside > deepest {
                    deepest = inside;
                    when = (2 + frame) as f32 / 60.0;
                }
                if inside <= 0.0 {
                    nearest = nearest.min(distance);
                }
            }
        }
        animators.update(&mut world, assets, 1.0 / 60.0);
    }
    HandsBeside {
        deepest,
        when,
        nearest,
    }
}

/// How a body's hands hung beside it through the starter Idle
/// ([`hands_inside`]), metres and seconds.
pub(crate) struct HandsBeside {
    /// The deepest a hand went into the hips or thighs (0 when never).
    pub deepest: f32,
    /// When it was deepest.
    pub when: f32,
    /// The nearest a hand outside came to them ([`f32::MAX`] when none
    /// came within [`HAND_NEAR`]).
    pub nearest: f32,
}

/// The point of triangle `t` nearest `p`.
fn closest_on_triangle(p: Vec3, t: &[Vec3; 3]) -> Vec3 {
    let [a, b, c] = *t;
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

/// The starter Idle's hands hang beside the hips, not in them, on every
/// body of the benchmarks from the narrowest to the widest hips and the
/// heaviest, in a suit jacket and trousers (2026-12-26: the Idle's arms
/// were brought in toward the thighs).
#[test]
fn the_idle_hands_clear_the_hips_on_every_body_in_a_jacket() {
    let stage = Stage::new("idle-hands-clear", &repository_library()).expect("the stage");
    let bodies: Vec<Description> = benchmarks("human-")
        .into_iter()
        .filter(|d| d.name.contains("-body-"))
        .map(|mut d| {
            for id in [
                "makehuman/male-elegantsuit01-jacket",
                "makehuman/male-elegantsuit01-trousers",
            ] {
                d.items.push(WornItem::new(id));
            }
            d
        })
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let share = bodies.len().div_ceil(threads).max(1);
    let found: Vec<HandsBeside> = std::thread::scope(|scope| {
        let parts: Vec<_> = bodies
            .chunks(share)
            .map(|part| {
                let assets = &stage.assets;
                scope.spawn(move || {
                    part.iter()
                        .map(|d| hands_inside(assets, d))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().expect("a share of the bodies"))
            .collect()
    });
    let mut problems = Vec::new();
    for (body, hands) in bodies.iter().zip(found) {
        let (deepest, nearest) = (hands.deepest * 1000.0, hands.nearest * 1000.0);
        println!(
            "{}: hands {deepest:.1} mm into the hips at most (at {:.2} s), {nearest:.1} mm off them at least",
            body.name, hands.when
        );
        if hands.deepest > HAND_INSIDE {
            problems.push(format!(
                "{}: {deepest:.1} mm in at {:.2} s",
                body.name, hands.when
            ));
        }
        // Brought in beside the thighs, not held out from them.
        if hands.deepest == 0.0 && hands.nearest > HAND_BESIDE {
            problems.push(format!("{}: never nearer than {nearest:.1} mm", body.name));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
