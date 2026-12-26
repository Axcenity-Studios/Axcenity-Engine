//! A hairstyle's strands: the groom file (`*.groom`,
//! `docs/development/character-studio/architecture.md` section 11, ADR-0037)
//! read, and grown onto the hairstyle's model as drawable strands
//! (`docs/rendering/hair.md`, "Strands").
//!
//! A strand is drawn as a ribbon: two corners at each of its points, at the
//! same place, which the renderer's vertex shader moves apart across the
//! strand as the camera sees it, at least about a pixel wide
//! (`strand_expand` in shader.wgsl). What the shader needs is in the
//! corners' tangent: its direction is the strand's (root to tip), and its
//! `w` says it is a strand corner ([`STRAND_CODE`]) and which side of the
//! ribbon it is, how wide the strand is and how far along it the corner is
//! ([`strand_code`]).
//!
//! The strands follow the body as the hairstyle's own mesh (its shell or
//! cards) does: each point takes the joints and weights of the shell's
//! corner nearest it, and moves with that corner's blend shapes
//! ([`Primitive::anchors`]). The shell's corners are put first in the
//! strands' primitive for that, with its triangles: the shell is drawn
//! under the strands, covering the scalp between them and giving the hair
//! its body (strands alone read as thin and see-through, the PC pictures
//! of 2026-12-24). The shell itself is drawn farther off, and is what
//! everything but drawing reads.

use glam::Vec3;
use std::collections::HashMap;

use super::{ModelShading, Primitive, new_key};
use crate::Model;

/// [`Primitive::anchors`] for a corner that moves with its own blend
/// shapes (or none).
pub const NO_ANCHOR: u32 = u32::MAX;

/// The file's first bytes.
const MAGIC: &[u8; 8] = b"AXGROOM\0";
/// The newest version this reads. Version 1 stores every point's place
/// and width as floats, and each strand's root; version 2 (2026-12-26),
/// about half the size, each place as three 16-bit steps between the
/// file's bounds (under 0.02 mm for the longest hair), each width as an
/// 8-bit share of the widest, and no roots (nothing reads them: strands are
/// bound to their hairstyle's own model, [`attach`]).
pub const GROOM_VERSION: u32 = 2;
/// The most strands and points a file may hold (a dense hero groom is
/// about 100,000 strands of 30 points).
const MOST_STRANDS: usize = 1 << 21;
const MOST_POINTS: usize = 1 << 25;

/// A strand corner's tangent `w` is this or more (ordinary corners' is 1 or
/// -1). Must match `STRAND_CODE` in shader.wgsl.
pub const STRAND_CODE: f32 = 2.0;
/// A strand's width in a corner's code: in millionths of its model's height.
const WIDTH_STEPS: f32 = 1.0e6;

/// How the two farther copies draw a hairstyle: one lock of hair for each
/// of the grower's clumps (the strands it gathers toward one lead strand,
/// [`clump_locks`]), drawn along the lead strand as wide as `fill` of the
/// clump's spread at the roots and tapering to a point, over the
/// hairstyle's own mesh darkened by `under` (0 to 1) so the locks part
/// with shadow between them. The renderer draws fine strand lines along
/// each lock and frays its tip (`lock_fibres` in hair.wgsl). A head from
/// about 145 to 370 pixels across draws the nearer copy, where a single
/// hair is a few hundredths of a pixel and 22,000 of them only blended
/// into the mesh (PC pictures, 2026-12-24); the farther copy, down to
/// about 60 pixels, draws every other one of the same locks (so one hands
/// over to the next without the hair changing), `far_fill` of the spread
/// wide. (Single strands drawn 25 times as wide, about 2 mm, read as
/// fibres, not locks: they lay wherever the file's random order put them,
/// not along the clumps.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LockStyle {
    pub fill: f32,
    pub far_fill: f32,
    pub under: f32,
}

/// The lock styles to compare (`use_lock_style`, the character capture
/// tool's `AXCENITY_CAPTURE_LOCKS`): locks most of a clump wide over a
/// lightly darkened mesh (the default), narrower ones with more shadow
/// between them, and locks as wide as their clumps.
pub const LOCK_STYLES: [LockStyle; 3] = [
    LockStyle {
        fill: 0.8,
        far_fill: 1.1,
        under: 0.12,
    },
    LockStyle {
        fill: 0.6,
        far_fill: 0.85,
        under: 0.3,
    },
    LockStyle {
        fill: 1.0,
        far_fill: 1.4,
        under: 0.12,
    },
];

/// How many times as wide as its strand the lock of a clump of one is
/// drawn (about 2 mm), and the least and most any lock is.
const LONE_LOCK_WIDEN: f32 = 25.0;
const LOCK_WIDEN_RANGE: (f32, f32) = (4.0, 200.0);

static LOCK_STYLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Has every groom attached from now on grow lock style `style` (an index
/// into [`LOCK_STYLES`], clamped).
pub fn use_lock_style(style: usize) {
    LOCK_STYLE.store(
        style.min(LOCK_STYLES.len() - 1),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// How much narrower a lock is at its tip than at its root, past the
/// strand's own taper: a lock comes to a point, where one as wide at its
/// tip drew short hair's locks as flat flakes.
const LOCK_TAPER: f32 = 0.7;
/// The share of the strands both copies also draw as stray hairs, each
/// [`STRAY_WIDEN`] times as wide (about half a millimetre): fine lines that
/// break the outline and lie across the locks. They are the strands that
/// stand furthest out of the hairstyle's mesh at their tips, never a lock
/// ([`strays`]): flyaways, which show at the outline. (Taken from the end
/// of the file's random order instead, most lay flat inside the outline.)
const STRAY_SHARE: f32 = 0.01;
const STRAY_WIDEN: f32 = 6.0;
/// The share of the strands both copies also draw as loose hairs as wide
/// as the strays, taken through the file's random order from the strands
/// that are neither a lock nor a stray: single hairs over and between the
/// locks.
const LOOSE_SHARE: f32 = 0.02;

/// The cells corners are found nearest in (metres).
const CELL: f32 = 0.006;

/// A groom file's strands, in the file's units (metres), its model's rest
/// pose and glTF axes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groom {
    /// Each strand's first point, and after the last, the point count.
    pub first: Vec<u32>,
    pub points: Vec<[f32; 3]>,
    /// Each point's width.
    pub widths: Vec<f32>,
    /// Each strand's clump.
    pub clumps: Vec<u16>,
    /// Each strand's melanin, added to its material's.
    pub melanin: Vec<f32>,
}

impl Groom {
    /// How many strands it has.
    pub fn strand_count(&self) -> usize {
        self.first.len().saturating_sub(1)
    }

    /// Strand `index`'s points and widths.
    pub fn strand(&self, index: usize) -> (&[[f32; 3]], &[f32]) {
        let (start, end) = (self.first[index] as usize, self.first[index + 1] as usize);
        (&self.points[start..end], &self.widths[start..end])
    }
}

/// Why a groom file can't be read.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum GroomError {
    #[error("not a groom file")]
    NotAGroom,
    #[error("groom file version {0} (this engine reads 1 to {GROOM_VERSION})")]
    Version(u32),
    #[error("the groom file is cut short or holds more than it says")]
    WrongSize,
    #[error("the groom file holds too many strands or points")]
    TooBig,
    #[error("the groom file's strands don't add up")]
    Broken,
}

/// A little-endian reader that fails rather than reading past the end.
struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Input<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], GroomError> {
        let end = self.at.checked_add(count).ok_or(GroomError::WrongSize)?;
        let taken = self.bytes.get(self.at..end).ok_or(GroomError::WrongSize)?;
        self.at = end;
        Ok(taken)
    }

    fn u32(&mut self) -> Result<u32, GroomError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn f32(&mut self) -> Result<f32, GroomError> {
        self.u32().map(f32::from_bits)
    }

    fn u16(&mut self) -> Result<u16, GroomError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }
}

/// Reads a groom file. Its roots' body triangles and its guides aren't
/// kept: the strands are bound to their hairstyle's own model when it's
/// loaded ([`attach`]), and nothing simulates guides yet.
pub fn read(bytes: &[u8]) -> Result<Groom, GroomError> {
    let mut input = Input { bytes, at: 0 };
    if input.take(MAGIC.len()).ok() != Some(MAGIC.as_slice()) {
        return Err(GroomError::NotAGroom);
    }
    let version = input.u32()?;
    if !(1..=GROOM_VERSION).contains(&version) {
        return Err(GroomError::Version(version));
    }
    let _flags = input.u32()?;
    let strands = input.u32()? as usize;
    let points = input.u32()? as usize;
    let guides = input.u32()? as usize;
    if strands > MOST_STRANDS || points > MOST_POINTS || guides > strands {
        return Err(GroomError::TooBig);
    }
    // Bounds (min, max): version 1's follow from the points; version 2's
    // places are steps between them, its widths shares of the widest.
    let low = [input.f32()?, input.f32()?, input.f32()?];
    let high = [input.f32()?, input.f32()?, input.f32()?];
    let widest = if version >= 2 { input.f32()? } else { 0.0 };
    // Everything after the header, so a short file fails before reading it.
    let rest = if version >= 2 {
        4 * (strands + 1) + 7 * points + 8 * strands + 4 * guides
    } else {
        4 * (strands + 1) + 16 * points + 12 * strands + 8 * strands + 4 * guides
    };
    if bytes.len() - input.at != rest {
        return Err(GroomError::WrongSize);
    }
    let first = (0..=strands)
        .map(|_| input.u32())
        .collect::<Result<Vec<_>, _>>()?;
    let joined = first.first() == Some(&0)
        && first.last().copied() == Some(points as u32)
        && first.windows(2).all(|pair| pair[0] < pair[1]);
    if !joined {
        return Err(GroomError::Broken);
    }
    let (positions, widths) = if version >= 2 {
        let step = |k: usize| (high[k] - low[k]) / 65535.0;
        let positions = (0..points)
            .map(|_| {
                Ok([
                    low[0] + f32::from(input.u16()?) * step(0),
                    low[1] + f32::from(input.u16()?) * step(1),
                    low[2] + f32::from(input.u16()?) * step(2),
                ])
            })
            .collect::<Result<Vec<_>, GroomError>>()?;
        let widths = input
            .take(points)?
            .iter()
            .map(|&share| f32::from(share) / 255.0 * widest)
            .collect::<Vec<_>>();
        (positions, widths)
    } else {
        let positions = (0..points)
            .map(|_| Ok([input.f32()?, input.f32()?, input.f32()?]))
            .collect::<Result<Vec<_>, GroomError>>()?;
        let widths = (0..points)
            .map(|_| input.f32())
            .collect::<Result<Vec<_>, _>>()?;
        (positions, widths)
    };
    if !positions
        .iter()
        .flatten()
        .chain(&widths)
        .all(|value| value.is_finite())
    {
        return Err(GroomError::Broken);
    }
    if version == 1 {
        // Roots: a body triangle and where in it (not used, above).
        input.take(12 * strands)?;
    }
    let mut clumps = Vec::with_capacity(strands);
    let mut melanin = Vec::with_capacity(strands);
    for _ in 0..strands {
        clumps.push(input.u16()?);
        let _reserved = input.u16()?;
        let value = input.f32()?;
        melanin.push(if value.is_finite() { value } else { 0.0 });
    }
    Ok(Groom {
        first,
        points: positions,
        widths: widths.into_iter().map(|width| width.max(0.0)).collect(),
        clumps,
        melanin,
    })
}

/// A strand corner's tangent `w`: [`STRAND_CODE`] and up, its sign the side
/// of the ribbon it is on, holding the strand's width (a share of its
/// model's height, in [`WIDTH_STEPS`]) and how far along the strand the
/// corner is (0 at the root, under 1 at the tip). Must match `strand_code`
/// in shader.wgsl.
pub fn strand_code(side: f32, width: f32, along: f32) -> f32 {
    let steps = (width * WIDTH_STEPS).round().clamp(0.0, 100_000.0);
    side.signum() * (STRAND_CODE + 2.0 * steps + along.clamp(0.0, 0.999))
}

/// The width (a share of its model's height) and how far along its strand
/// a corner is, from its tangent `w` ([`strand_code`]), or `None` for a
/// corner that isn't a strand's.
pub fn decode_strand(w: f32) -> Option<(f32, f32)> {
    let size = w.abs();
    if size < STRAND_CODE {
        return None;
    }
    let rest = size - STRAND_CODE;
    let steps = (rest * 0.5).floor();
    Some((steps / WIDTH_STEPS, rest - 2.0 * steps))
}

/// Whether `primitive` is a hairstyle's strands (one of another's
/// [`Primitive::strands`], made by [`attach`]).
pub fn is_strands(primitive: &Primitive) -> bool {
    !primitive.anchors.is_empty()
}

/// Grows `groom`'s strands onto `model`, a hairstyle: its first hair
/// primitive gets them ([`Primitive::strands`]), drawn in its place up
/// close: all of them, then a share of them drawn wider. False (and
/// nothing changed) if the model has no hair primitive without strands,
/// or the groom no strands.
pub fn attach(model: &mut Model, groom: &Groom) -> bool {
    let Some(index) = model.primitives.iter().position(|primitive| {
        primitive.material.shading == ModelShading::Hair
            && !primitive.positions.is_empty()
            && primitive.strands.is_empty()
    }) else {
        return false;
    };
    if groom.strand_count() == 0 {
        return false;
    }
    let to_fitted = super::fit_matrix(model);
    let from_fitted = to_fitted.inverse();
    // How much a file metre stretches along each axis when fitted.
    let stretch = to_fitted.transform_vector3(Vec3::ONE);
    let height = if model.size[1] > 0.0 {
        model.size[1]
    } else {
        1.0
    };
    let shell = &model.primitives[index];
    let places: Vec<Vec3> = shell
        .positions
        .iter()
        .map(|&position| from_fitted.transform_point3(Vec3::from(position)))
        .collect();
    let nearest = Nearest::new(&places);
    // The middle of the roots (about the head's): which way is out.
    let roots = (0..groom.strand_count()).map(|strand| Vec3::from(groom.strand(strand).0[0]));
    let middle = to_fitted.transform_point3(roots.sum::<Vec3>() / groom.strand_count() as f32);
    let grow = |picks: &[(usize, f32)], under: f32| {
        strands_primitive(
            shell,
            groom,
            (picks, under),
            (&nearest, middle),
            (to_fitted, stretch, height),
        )
    };
    let all = groom.strand_count();
    let share = |share: f32| (all as f32 * share).round() as usize;
    let style = LOCK_STYLES[LOCK_STYLE.load(std::sync::atomic::Ordering::Relaxed)];
    let locks = clump_locks(groom, style.fill);
    let far_locks: Vec<(usize, f32)> = locks
        .iter()
        .step_by(2)
        .map(|&(strand, widen)| {
            let wider = widen * style.far_fill / style.fill;
            (strand, wider.clamp(LOCK_WIDEN_RANGE.0, LOCK_WIDEN_RANGE.1))
        })
        .collect();
    let mut taken = vec![false; all];
    for &(strand, _) in &locks {
        taken[strand] = true;
    }
    let mut hairs = strays(
        groom,
        shell,
        &nearest,
        (0..all).filter(|&strand| !taken[strand]),
        share(STRAY_SHARE),
    );
    for &strand in &hairs {
        taken[strand] = true;
    }
    hairs.extend(
        (0..all)
            .filter(|&strand| !taken[strand])
            .take(share(LOOSE_SHARE)),
    );
    hairs.sort_unstable();
    let hairs: Vec<(usize, f32)> = hairs
        .into_iter()
        .map(|strand| (strand, STRAY_WIDEN))
        .collect();
    let strands = vec![
        grow(
            &(0..all).map(|strand| (strand, 1.0)).collect::<Vec<_>>(),
            0.0,
        ),
        grow(&[locks, hairs.clone()].concat(), style.under),
        grow(&[far_locks, hairs].concat(), style.under),
    ];
    model.primitives[index].strands = strands;
    true
}

/// One lock for each clump of `groom`'s strands (`Groom::clumps`): its
/// lead, the strand rooted nearest the middle of the clump's roots (about
/// where the one the grower gathered the others toward is), and how many
/// times as wide as that strand's root the lock is drawn: `fill` of twice
/// the clump's spread at the roots (their distance from the lead's, root
/// mean square). By lead, in the file's order. The clumps need the
/// roots spread over the skin, as `hair_strands.py` grows them since
/// 2026-12-24: snapped to the skin's corners, most of a clump's strands
/// started at one point and its lock came out under a pixel wide.
fn clump_locks(groom: &Groom, fill: f32) -> Vec<(usize, f32)> {
    let mut clumps: HashMap<u16, Vec<usize>> = HashMap::new();
    for strand in 0..groom.strand_count() {
        let clump = groom.clumps.get(strand).copied().unwrap_or(strand as u16);
        clumps.entry(clump).or_default().push(strand);
    }
    let root = |strand: usize| Vec3::from(groom.strand(strand).0[0]);
    let mut locks: Vec<(usize, f32)> = clumps
        .values()
        .map(|members| {
            let middle =
                members.iter().map(|&strand| root(strand)).sum::<Vec3>() / members.len() as f32;
            let lead = members
                .iter()
                .copied()
                .min_by(|&a, &b| {
                    let (a, b) = (
                        root(a).distance_squared(middle),
                        root(b).distance_squared(middle),
                    );
                    a.total_cmp(&b)
                })
                .unwrap_or(members[0]);
            if members.len() < 2 {
                return (lead, LONE_LOCK_WIDEN);
            }
            let spread = (members
                .iter()
                .map(|&strand| root(strand).distance_squared(root(lead)))
                .sum::<f32>()
                / members.len() as f32)
                .sqrt();
            let width = groom.strand(lead).1[0].max(1e-7);
            let widen = 2.0 * spread * fill / width;
            (lead, widen.clamp(LOCK_WIDEN_RANGE.0, LOCK_WIDEN_RANGE.1))
        })
        .collect();
    locks.sort_unstable_by_key(|&(strand, _)| strand);
    locks
}

/// The `count` strands of `among` whose tips stand furthest out of
/// `shell` (along the normal of its corner nearest the tip, in the file's
/// units), in the file's order.
fn strays(
    groom: &Groom,
    shell: &Primitive,
    near: &Nearest,
    among: impl Iterator<Item = usize>,
    count: usize,
) -> Vec<usize> {
    let out_by = |strand: usize| {
        let (points, _) = groom.strand(strand);
        let tip = Vec3::from(points[points.len() - 1]);
        let corner = near.find(tip) as usize;
        let place = near.places[corner];
        let normal = shell
            .normals
            .get(corner)
            .map_or(Vec3::Y, |&normal| Vec3::from(normal));
        (tip - place).dot(normal)
    };
    let mut ranked: Vec<(f32, usize)> = among.map(|strand| (out_by(strand), strand)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut picked: Vec<usize> = ranked
        .iter()
        .take(count)
        .map(|&(_, strand)| strand)
        .collect();
    picked.sort_unstable();
    picked
}

/// The shell (its corners and triangles) and then the strands of `groom`
/// that `picks` names, as ribbons of two corners a point: each strand with
/// how many times as wide as the file says it's drawn. The
/// shell's corners are marked to be drawn `under` (0 to 1) darker
/// ([`under_code`]). `near` finds the shell's corner nearest a place in the file's
/// units, `middle` is the inside of the hair (fitted), and `fit` turns the
/// file's units into the model's fitted space (with how much it stretches
/// each axis and the model's height in the file's units).
/// A shell corner's tangent `w` size under strands drawn `under` (0 to 1)
/// darker: between 1.05 and 1.45, where other corners' is 1 and strands'
/// 2 or more (`under_layer` in hair.wgsl reads it).
pub fn under_code(under: f32) -> f32 {
    1.05 + 0.4 * under.clamp(0.0, 1.0)
}

/// Whether [`attach`] leaves the hairstyle's own mesh out of the strand
/// levels ([`draw_strands_alone`]).
static STRANDS_ALONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Has every groom attached from now on draw its strands without the
/// hairstyle's own mesh under them, to judge what the strands alone show
/// (the character capture tool's `AXCENITY_CAPTURE_STRANDS_ALONE`). Not
/// for games: the scalp shows between the strands.
pub fn draw_strands_alone(alone: bool) {
    STRANDS_ALONE.store(alone, std::sync::atomic::Ordering::Relaxed);
}

fn strands_primitive(
    shell: &Primitive,
    groom: &Groom,
    (picks, under): (&[(usize, f32)], f32),
    (near, middle): (&Nearest, Vec3),
    (to_fitted, stretch, height): (glam::Mat4, Vec3, f32),
) -> Primitive {
    let shell_count = shell.positions.len();
    let points: usize = picks
        .iter()
        .map(|&(strand, _)| (groom.first[strand + 1] - groom.first[strand]) as usize)
        .sum();
    let corners = shell_count + 2 * points;
    let mut out = Primitive::new(
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        shell.material.clone(),
    );
    out.key = new_key();
    out.material = shell.material.clone();
    out.positions.reserve(corners);
    out.positions.extend_from_slice(&shell.positions);
    out.normals.extend_from_slice(&shell.normals);
    out.normals.resize(shell_count, [0.0, 1.0, 0.0]);
    let has_uvs = shell.uvs.len() == shell_count;
    if has_uvs {
        out.uvs.extend_from_slice(&shell.uvs);
    }
    out.tangents.extend_from_slice(&shell.tangents);
    out.tangents.resize(shell_count, [1.0, 0.0, 0.0, 1.0]);
    if under > 0.0 {
        for tangent in &mut out.tangents {
            tangent[3] = tangent[3].signum() * under_code(under);
        }
    }
    let jointed = shell.joints.len() == shell_count && shell.weights.len() == shell_count;
    if jointed {
        out.joints.extend_from_slice(&shell.joints);
        out.weights.extend_from_slice(&shell.weights);
    }
    out.morphs = shell.morphs.clone();
    out.anchors = vec![NO_ANCHOR; shell_count];
    // The shell itself is drawn under the strands, as it is without them:
    // it covers the scalp between them and gives the hair its body from
    // further off, the strands its fibres up close.
    if !STRANDS_ALONE.load(std::sync::atomic::Ordering::Relaxed) {
        out.indices.extend_from_slice(&shell.indices);
    }

    for &(strand, widen) in picks {
        let (points, widths) = groom.strand(strand);
        let count = points.len();
        let first = out.positions.len() as u32;
        let root_anchor = near.find(Vec3::from(points[0]));
        // The root's colour on the shell, nudged a little from strand to
        // strand (well inside a texel) so each strand's corners share
        // texture coordinates no other strand has: the renderer's value
        // for the strand is made from them (`strand_value` in hair.wgsl).
        let [u, v] = shell
            .uvs
            .get(root_anchor as usize)
            .copied()
            .unwrap_or([0.5, 0.5]);
        let nudge = |salt: u32| (unit_hash(strand as u32, salt) - 0.5) * UV_NUDGE;
        let uv = [u + nudge(1), v + nudge(2)];
        let metre = stretch.length() / 3f32.sqrt();
        let (mut reach, mut last) = (0.0f32, None::<Vec3>);
        for (k, (&point, &width)) in points.iter().zip(widths).enumerate() {
            let place = Vec3::from(point);
            let anchor = near.find(place);
            // Along the strand, root to tip, as the fitted space bends it.
            let before = Vec3::from(points[k.saturating_sub(1)]);
            let after = Vec3::from(points[(k + 1).min(count - 1)]);
            let along = ((after - before) * stretch).normalize_or(Vec3::Y);
            let mut fitted = to_fitted.transform_point3(place);
            reach += last.map_or(0.0, |last| last.distance(fitted));
            last = Some(fitted);
            // Out from the inside of the hair, as the shell's normal there.
            let mut normal = Vec3::from(
                shell
                    .normals
                    .get(anchor as usize)
                    .copied()
                    .unwrap_or([0.0, 1.0, 0.0]),
            );
            if normal.dot(fitted - middle) < 0.0 {
                normal = -normal;
            }
            // Up out of the shell onto it, once past the rise from the
            // root (`lifted_out`).
            fitted += normal * lifted_out(shell, anchor, fitted, normal, reach, metre);
            let share = k as f32 / (count - 1).max(1) as f32;
            // A lock or a stray narrows toward its tip as a lock of hair
            // does; the strand itself is as the file says.
            let taper = if widen > 1.0 {
                1.0 - LOCK_TAPER * share
            } else {
                1.0
            };
            let width = width * widen * taper / height;
            for side in [-1.0, 1.0] {
                out.positions.push(fitted.to_array());
                out.normals.push(normal.to_array());
                if has_uvs {
                    out.uvs.push(uv);
                }
                out.tangents
                    .push([along.x, along.y, along.z, strand_code(side, width, share)]);
                if jointed {
                    out.joints.push(shell.joints[anchor as usize]);
                    out.weights.push(shell.weights[anchor as usize]);
                }
                out.anchors.push(anchor);
            }
        }
        for k in 0..count as u32 - 1 {
            let (a, b, c, d) = (
                first + 2 * k,
                first + 2 * k + 1,
                first + 2 * k + 2,
                first + 2 * k + 3,
            );
            out.indices.extend([a, b, c, b, d, c]);
        }
    }
    if !has_uvs {
        out.uvs.clear();
    }
    out
}

/// Metres (a groom file's units) a strand rises from its root to its
/// place in the hair (`RISE` in hair_strands.py, and a little more); how
/// far over the shell a strand is put, and the farthest one is moved.
const RISE: f32 = 0.015;
const OVER_SHELL: f32 = 0.0005;
const MOST_LIFT: f32 = 0.01;

/// How far out along `normal` (its anchor's, outward) a strand's point
/// `fitted`, `reach` along its strand, moves to lie just over the shell
/// at its `anchor` corner: the grower lays strands from on the shell to
/// 7 mm under it, where the shell drawn under them hides them, and the
/// shell sunk below them instead showed the scalp where they're sparse
/// (PC pictures, 2026-12-24). Eased in over the rise from the root, which
/// runs up from the scalp through the shell; never in, and at most
/// [`MOST_LIFT`] (a corner whose normal runs along its strands would
/// otherwise move it centimetres). `metre` is a file metre in the fitted
/// space.
fn lifted_out(
    shell: &Primitive,
    anchor: u32,
    fitted: Vec3,
    normal: Vec3,
    reach: f32,
    metre: f32,
) -> f32 {
    let Some(corner) = shell.positions.get(anchor as usize) else {
        return 0.0;
    };
    let under = (Vec3::from(*corner) - fitted).dot(normal) + OVER_SHELL * metre;
    let rise = (reach / (RISE * metre)).clamp(0.0, 1.0);
    let ease = rise * rise * (3.0 - 2.0 * rise);
    under.clamp(0.0, MOST_LIFT * metre) * ease
}

/// A strand corner moves as its anchor did: `positions` (the primitive's,
/// leaned toward its blend shapes) get each anchor's move added
/// ([`Primitive::anchors`]).
pub(crate) fn anchor_moves(primitive: &Primitive, positions: &mut [[f32; 3]]) {
    if primitive.anchors.is_empty() {
        return;
    }
    for (corner, &anchor) in primitive.anchors.iter().enumerate() {
        let anchor = anchor as usize;
        if anchor >= positions.len() || corner >= positions.len() || anchor == NO_ANCHOR as usize {
            continue;
        }
        let moved = Vec3::from(positions[anchor]) - Vec3::from(primitive.positions[anchor]);
        if moved != Vec3::ZERO {
            positions[corner] = (Vec3::from(positions[corner]) + moved).to_array();
        }
    }
}

/// How far a strand's texture coordinates are nudged from its root's (a
/// fifth of a texel of a 2048 texture).
const UV_NUDGE: f32 = 1.0e-4;

/// A value from 0 to 1 for `index` (and `salt`), the same every time.
fn unit_hash(index: u32, salt: u32) -> f32 {
    let mut h = index.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// The corner nearest a place, through a grid of cells.
struct Nearest<'a> {
    places: &'a [Vec3],
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl<'a> Nearest<'a> {
    fn new(places: &'a [Vec3]) -> Self {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (index, place) in places.iter().enumerate() {
            if place.is_finite() {
                cells.entry(cell_of(*place)).or_default().push(index as u32);
            }
        }
        Self { places, cells }
    }

    /// The nearest corner to `place` (0 when there are none).
    fn find(&self, place: Vec3) -> u32 {
        let middle = cell_of(place);
        let mut best = (f32::INFINITY, 0u32);
        // Rings of cells outward, until the next ring can't be nearer.
        for ring in 0..64i32 {
            if best.0.sqrt() < (ring - 1).max(0) as f32 * CELL {
                break;
            }
            for x in -ring..=ring {
                for y in -ring..=ring {
                    for z in -ring..=ring {
                        if x.abs().max(y.abs()).max(z.abs()) != ring {
                            continue;
                        }
                        let cell = [middle[0] + x, middle[1] + y, middle[2] + z];
                        for &index in self.cells.get(&cell).into_iter().flatten() {
                            let distance = self.places[index as usize].distance_squared(place);
                            if distance < best.0 {
                                best = (distance, index);
                            }
                        }
                    }
                }
            }
        }
        best.1
    }
}

fn cell_of(place: Vec3) -> [i32; 3] {
    (place / CELL).floor().as_ivec3().to_array()
}

#[cfg(test)]
#[path = "groom_tests.rs"]
mod tests;
