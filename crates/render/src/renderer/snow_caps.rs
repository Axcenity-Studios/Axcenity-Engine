//! The sides of the snow that lies on an item (`docs/rendering/weather.md`,
//! Snow on what stands in it).
//!
//! Snow with a thickness lifts every corner of a solid item that faces up
//! (shader.wgsl's `item_vertex`, lighting.wgsl's `snow_cap`). A face is
//! lifted whole, but where two faces meet at a hard edge each has its own
//! corners there, with its own normal: the top of a crate rises and its
//! sides stay, which would leave a slit all round, open to what's behind.
//!
//! So every mesh gets a skirt: for each edge whose two faces don't share
//! their corners, two more triangles between the one face's pair of
//! corners and the other's. They use the mesh's own corners, so they add
//! nothing but indices, and while nothing is lifted they have no area and
//! aren't drawn. When one face rises they open into the wall of snow
//! between it and the other.
//!
//! The skirt's indices follow the mesh's own in the same buffer
//! ([`GpuMesh::cap_index_count`](super::types::GpuMesh)), and only the
//! passes that lift corners draw them, and only while snow lies: shadows,
//! ray tracing and the triangle counts never see them.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use glam::{Vec2, Vec3};
use rustc_hash::FxHashMap;

use crate::mesh::Vertex;

/// A mesh with more skirt than this many times its own indices gets none:
/// every edge of a faceted mesh is hard, and a skirt three times the mesh
/// is the most a closed one can need.
const MOST: usize = 4;

/// Two corners count as facing the same way from this cosine up, and need
/// no skirt between them: they rise together.
const SAME_WAY: f32 = 0.9995;

/// How finely corners' places are told apart: to 1/16384 of a unit, a
/// hair of the unit box a model is fitted to.
const PLACE_GRAIN: f32 = 16384.0;

/// A corner's place, to [`PLACE_GRAIN`]: split corners are copies of one
/// position, or nearly. Until 2026-12-18 places were told apart exactly,
/// and where a model's faces met at corners a last bit apart (two faces'
/// corners worked out by different sums, as a modeller's export leaves
/// them) its edge got no skirt and no way out: the slab of snow on a car's
/// roof stood loose over it, a sheet floating in the air seen from the side
/// (Paul, 2026-12-18: "the snow accumulation still looks weird").
fn place(vertex: &Vertex) -> [u32; 3] {
    // -0.0 and 0.0 round to the same place.
    vertex
        .position
        .map(|value| (value * PLACE_GRAIN).round() as i32 as u32)
}

/// A mesh's skirt made on a worker: its indices with the skirt's after
/// them, for the mesh at `key` as it was at `version`.
pub(super) struct MadeSkirt {
    pub(super) key: u64,
    pub(super) version: u64,
    pub(super) indices: Vec<u32>,
    /// Its corners' ledge widths ([`ledges`]), empty for a mesh with
    /// foliage data or no face up.
    pub(super) ledges: Vec<u32>,
}

/// Skirts made away from the frame (a renderer whose frames are shown):
/// a mesh goes up at once without its skirt, which follows a few frames
/// later. Snow is all it's for, so nothing else waits on it; made in the
/// frame, a mesh of 190,000 triangles held its frame up 30 ms.
pub(super) struct Skirts {
    send: Sender<MadeSkirt>,
    made: Receiver<MadeSkirt>,
}

impl Default for Skirts {
    fn default() -> Self {
        let (send, made) = mpsc::channel();
        Self { send, made }
    }
}

impl Skirts {
    /// Makes `source`'s skirt on rayon's pool. A mesh that needs none
    /// sends nothing.
    pub(super) fn request(&self, source: Arc<dyn crate::MeshSource>) {
        let send = self.send.clone();
        rayon::spawn(move || {
            let Some(vertices) = super::gpu::custom_vertices(source.as_ref()) else {
                return;
            };
            let indices = source.indices();
            let skirt = skirt(&vertices, indices);
            let ledges = if source.foliage().is_empty() {
                ledges(&vertices, indices, Vec3::from(source.native_size()))
            } else {
                Vec::new()
            };
            if skirt.is_empty() && ledges.is_empty() {
                return;
            }
            let mut all = Vec::with_capacity(indices.len() + skirt.len());
            all.extend_from_slice(indices);
            all.extend_from_slice(&skirt);
            let _ = send.send(MadeSkirt {
                key: source.key(),
                version: source.version(),
                indices: all,
                ledges,
            });
        });
    }

    /// The skirts made since last asked.
    pub(super) fn made(&self) -> Vec<MadeSkirt> {
        self.made.try_iter().collect()
    }
}

/// One edge's corner pairs, each kept once in the order first met. Most
/// edges have one or two, held without an allocation.
#[derive(Default)]
struct Pairs {
    inline: [(u32, u32); 2],
    len: u8,
    more: Vec<(u32, u32)>,
}

impl Pairs {
    fn add(&mut self, pair: (u32, u32)) {
        if self.iter().any(|&seen| seen == pair) {
            return;
        }
        if usize::from(self.len) < self.inline.len() {
            self.inline[usize::from(self.len)] = pair;
            self.len += 1;
        } else {
            self.more.push(pair);
        }
    }

    fn iter(&self) -> impl Iterator<Item = &(u32, u32)> {
        self.inline[..usize::from(self.len)]
            .iter()
            .chain(self.more.iter())
    }
}

/// The skirt of the mesh with these corners and `indices` (three a
/// triangle): three indices a triangle again, to draw after its own.
///
/// Each corner's place is numbered once and each edge found by its two
/// places' numbers in one `u64`, so a mesh of 190,000 triangles takes a few
/// milliseconds: keyed by the places themselves in a SipHash map with a
/// list allocated per edge, it took 380 ms, in the frame that first drew
/// the mesh (2026-11-27, a hitch each time a near level of detail came in).
pub(super) fn skirt(vertices: &[Vertex], indices: &[u32]) -> Vec<u32> {
    if indices
        .iter()
        .any(|&index| index as usize >= vertices.len())
    {
        return Vec::new();
    }
    let places: Vec<[u32; 3]> = vertices.iter().map(place).collect();
    let mut numbers: FxHashMap<[u32; 3], u32> =
        FxHashMap::with_capacity_and_hasher(vertices.len(), Default::default());
    let number: Vec<u32> = places
        .iter()
        .map(|place| {
            let next = numbers.len() as u32;
            *numbers.entry(*place).or_insert(next)
        })
        .collect();
    // Each edge's corner pairs, by its two ends' places, in the order the
    // edges are first met. The pair is kept in the places' order, so two
    // faces' pairs line up end to end.
    let mut edge_of: FxHashMap<u64, u32> =
        FxHashMap::with_capacity_and_hasher(indices.len(), Default::default());
    let mut edges: Vec<Pairs> = Vec::with_capacity(indices.len() / 2);
    for triangle in indices.chunks_exact(3) {
        for corner in 0..3 {
            let (a, b) = (triangle[corner], triangle[(corner + 1) % 3]);
            let (number_a, number_b) = (number[a as usize], number[b as usize]);
            if number_a == number_b {
                continue;
            }
            let (low, high, pair) = if places[a as usize] < places[b as usize] {
                (number_a, number_b, (a, b))
            } else {
                (number_b, number_a, (b, a))
            };
            let key = (u64::from(low) << 32) | u64::from(high);
            let next = edges.len() as u32;
            let edge = *edge_of.entry(key).or_insert(next);
            if edge == next {
                edges.push(Pairs::default());
            }
            edges[edge as usize].add(pair);
        }
    }
    let normal = |index: u32| Vec3::from(vertices[index as usize].normal).normalize_or_zero();
    let position = |index: u32| Vec3::from(vertices[index as usize].position);
    let most = indices.len() * MOST;
    let mut skirt = Vec::new();
    // In the order the mesh's own indices first meet each edge, so the same
    // mesh always gets the same skirt.
    for pairs in &edges {
        for (first, second) in pairs.iter().zip(pairs.iter().skip(1)) {
            let ((a1, b1), (a2, b2)) = (*first, *second);
            let (n1, n2) = (normal(a1) + normal(b1), normal(a2) + normal(b2));
            let together =
                normal(a1).dot(normal(a2)) > SAME_WAY && normal(b1).dot(normal(b2)) > SAME_WAY;
            if together {
                continue;
            }
            // Wound to face out from the face that stays, whichever of the
            // two rises (the same winding serves both).
            let along = position(b1) - position(a1);
            let quad = if n1.cross(along).dot(n2) >= 0.0 {
                [a1, b1, b2, a1, b2, a2]
            } else {
                [a1, b2, b1, a1, a2, b2]
            };
            for corners in quad.chunks_exact(3) {
                // Where the two faces do share a corner, half the quad is
                // a triangle of no area whatever rises.
                if corners[0] != corners[1] && corners[1] != corners[2] && corners[0] != corners[2]
                {
                    skirt.extend_from_slice(corners);
                }
            }
            if skirt.len() > most {
                return Vec::new();
            }
        }
    }
    skirt
}

/// A face counts as one snow can lie on from this height of its normal up:
/// lighting.wgsl's `SNOW_CAP_SLOPE.x`.
const LEDGE_UP: f32 = 0.45;

/// The most the snow's top is drawn in from a ledge's edge, as a share of
/// the ledge's narrower width: lighting.wgsl's `SNOW_CAP_LEAN.y`.
const LEAN_WIDTH: f32 = 0.2;

/// How much of the room a corner on a ledge's edge has before the next
/// corner inward it may be drawn in by: a corner drawn in past it folded
/// the snow's top back over itself, and on porch steps whose edges were
/// rounded the top's edge stood out past the slab's side as a thin sheet
/// (Paul, 2026-12-15: "a strange plane on top of the snow itself").
const LEAN_ROOM: f32 = 0.8;

/// A corner that lies on no face snow can lie on: as wide as can be both
/// ways, no way out, and no edge to round (`corner_ledge` in shader.wgsl).
const NO_LEDGE: u32 = WIDEST | (WIDEST << 8) | (32 << 16) | (32 << 22) | (FAR_IN << 28);

/// A ledge's width is kept in 8 bits, as its logarithm: from
/// 2^-10 units (`WIDTH_OCTAVES` octaves, half each side of 1) in steps of
/// 5.6% up, the top code being "as wide as can be". Must match
/// shader.wgsl's `corner_ledge`. (10 bits until 2026-12-18; the width only
/// limits how deep the slab is, so the 1.4% steps bought nothing.)
const WIDTH_OCTAVES: f32 = 20.0;
const WIDEST: u32 = 255;

/// The snow on a ledge made of many faces is rounded over its edge as a
/// cushion: its rim rises a share of the slab's depth and the top swells
/// to the whole depth over a band in from the edge (shader.wgsl's
/// `item_vertex`, lighting.wgsl's `SNOW_PILLOW`). Each corner's word keeps
/// how far in from the nearest outer edge it is, in 4 bits: 0 on the edge,
/// 1 to 14 up to [`INWARD_MOST`] of the ledge's narrower width, and
/// [`FAR_IN`] past that or on a ledge too coarse to round (a crate's top,
/// all edge: its slab keeps its whole depth to the rim).
///
/// Until 2026-12-18 the snow on a finely made model (a car, every face a
/// hand wide) rose as a block its whole depth to the rim, the rim drawn in
/// no further than its next corner, a hand: on Paul's Overgrown Street the
/// car under the ivy carried a slab as tall as its doors, its sides sheer
/// and lumpy (Paul: "the snow accumulation still looks weird in some
/// areas").
const INWARD_MOST: f32 = 0.3;
const FAR_IN: u32 = 15;

/// How far in from the edge, as a share of the ledge's narrower width, the
/// snow may round over (lighting.wgsl's `SNOW_PILLOW.x`).
const PILLOW_REACH: f32 = 0.25;

/// A ledge is rounded only if every edge of its faces within
/// [`PILLOW_REACH`] of its outer edge is shorter than this share of that
/// reach: a band crossed by one long face would be one ramp, the whole
/// top a wedge (a porch step's bevelled lip and its one-face tread).
const PILLOW_FINE: f32 = 0.6;

/// A width's code (`WIDTH_OCTAVES`).
fn width_code(width: f32) -> u32 {
    if width.is_nan() || width >= 1000.0 {
        return WIDEST;
    }
    let octaves = width.max(1e-3).log2() + WIDTH_OCTAVES * 0.5;
    ((octaves / WIDTH_OCTAVES * (WIDEST - 1) as f32).round() as u32).min(WIDEST - 1)
}

/// A corner's word: how wide its ledge is across X (the low 8 bits) and Z
/// (the next 8), the way out of the ledge at the corner across X and Z (6
/// bits each: -31 to 31 over 31, plus 32), and how far in from the edge it
/// is (the top 4 bits, [`INWARD_MOST`]).
fn ledge_word(width: [f32; 2], out: Vec2, inward: u32) -> u32 {
    let way = |v: f32| (v.clamp(-1.0, 1.0) * 31.0).round() as i32 + 32;
    width_code(width[0])
        | (width_code(width[1]) << 8)
        | ((way(out.x) as u32) << 16)
        | ((way(out.y) as u32) << 22)
        | (inward.min(FAR_IN) << 28)
}

/// A corner's place ([`place`]).
type Place = [u32; 3];

/// An edge of a ledge: the ledge, how long it is, and how many of the
/// ledge's faces have it.
struct Edge {
    ledge: u32,
    length: f32,
    faces: u32,
}

/// How far in from its ledge's outer edge each place of a ledge that is
/// rounded over lies ([`INWARD_MOST`]'s code), and the way to that edge
/// across the ground (a unit long; nothing on the edge itself). A place on
/// a ledge that isn't rounded isn't in it.
///
/// The outer edge is the ledge's rim where the thing falls away (the way
/// out at a place there points away from the ledge's middle) or where
/// nothing joins it at all (an open sheet's edge, where the snow tapers to
/// nothing); not where a wall stands up from it, where snow lies deep.
/// The distance is along the ledge's edges, from the nearest such place.
fn rounded_over(
    edges: &FxHashMap<(Place, Place), Edge>,
    ledge_at: &FxHashMap<Place, (u32, Vec3)>,
    out_at: &FxHashMap<Place, Vec2>,
    width_of: &FxHashMap<u32, [f32; 2]>,
) -> FxHashMap<Place, (u32, Vec2)> {
    let narrow = |ledge: u32| width_of[&ledge][0].min(width_of[&ledge][1]);
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let mut next_to: FxHashMap<Place, Vec<(Place, f32)>> = FxHashMap::default();
    let mut on_rim: FxHashMap<Place, ()> = FxHashMap::default();
    for (&(a, b), edge) in edges {
        next_to.entry(a).or_default().push((b, edge.length));
        next_to.entry(b).or_default().push((a, edge.length));
        if edge.faces == 1 {
            on_rim.insert(a, ());
            on_rim.insert(b, ());
        }
    }
    let spot = |at: &Place| ledge_at[at].1;
    let level = |v: Vec3| Vec2::new(v.x, v.z);
    // Where the thing falls away (or nothing joins): a place on the rim
    // whose way out points away from a neighbour on the ledge.
    let falls_away = |at: &Place| match out_at.get(at) {
        None => true,
        Some(&out) => next_to[at]
            .iter()
            .any(|(other, _)| out.dot(level(spot(other) - spot(at))) < -1e-6),
    };
    // Nearest edge place by the ledge's own edges (Dijkstra): its distance
    // and the edge place it's nearest.
    let mut nearest: FxHashMap<Place, (f32, Place)> = FxHashMap::default();
    let mut heap = BinaryHeap::new();
    for at in on_rim.keys() {
        if ledge_at.contains_key(at) && falls_away(at) {
            nearest.insert(*at, (0.0, *at));
            heap.push(Reverse((0u32, *at)));
        }
    }
    while let Some(Reverse((bits, at))) = heap.pop() {
        let (far, from) = nearest[&at];
        if bits != far.to_bits() {
            continue;
        }
        for &(other, length) in &next_to[&at] {
            let reach = far + length;
            if nearest.get(&other).is_none_or(|&(known, _)| reach < known) {
                nearest.insert(other, (reach, from));
                heap.push(Reverse((reach.to_bits(), other)));
            }
        }
    }
    // A ledge is rounded if it has an outer edge and is made finely enough
    // near it (`PILLOW_FINE`): each edge measured across X and Z by the
    // ledge's width each way, as a model stretched to its size is.
    let mut coarse: FxHashMap<u32, bool> = FxHashMap::default();
    for (&(a, b), edge) in edges {
        let reach = PILLOW_REACH * narrow(edge.ledge);
        let near_edge = [a, b]
            .iter()
            .any(|at| nearest.get(at).is_some_and(|&(far, _)| far < reach));
        let [x, z] = width_of[&edge.ledge];
        let run = spot(&b) - spot(&a);
        let share = Vec2::new(run.x / x, run.z / z).length();
        let flag = coarse.entry(edge.ledge).or_insert(false);
        if near_edge && share > PILLOW_FINE * PILLOW_REACH {
            *flag = true;
        }
    }
    ledge_at
        .iter()
        .filter_map(|(at, &(ledge, here))| {
            let (far, from) = *nearest.get(at)?;
            if coarse.get(&ledge).copied().unwrap_or(true) {
                return None;
            }
            if far <= 0.0 {
                return Some((*at, (0, Vec2::ZERO)));
            }
            let share = far / narrow(ledge);
            let to_edge = level(spot(&from) - here).normalize_or_zero();
            let code = if share > INWARD_MOST || to_edge == Vec2::ZERO {
                FAR_IN
            } else {
                ((share / INWARD_MOST * (FAR_IN - 1) as f32).ceil() as u32).clamp(1, FAR_IN - 1)
            };
            Some((*at, (code, to_edge)))
        })
        .collect()
}

/// What the snow needs to know of the ledge each corner lies on, in the
/// mesh's own units, a word a corner ([`ledge_word`]): how wide the ledge is
/// across X and across Z, and which way is out of it at the corner. A ledge
/// is a run of faces that face up far enough to hold snow (from
/// [`LEDGE_UP`]), joined where they share a corner's place; its width each
/// way is the span of its corners, or four times its area over the length
/// of its rim if that's less: a pot's rim is a ring as wide across as the
/// pot, but the snow lies on a rim a finger wide. Every corner at a place a
/// ledge has a corner gets the ledge's word, whichever face it's a corner
/// of; a corner that faces up on no such face (a bevel whose normals are
/// bent up) gets a ledge of no width, so nothing rises on it; corners that
/// don't face up get [`NO_LEDGE`]. Empty for a mesh with no face up.
///
/// Until 2026-12-14 only the corners of the faces themselves got a ledge,
/// though the shader lifts a corner by its own normal: a picket's bevelled
/// top, its corners' normals bent up, rose by the whole depth of the snow,
/// a white sliver five times the picket's width on every picket of Paul's
/// Overgrown Street ("Snow does not stack up to a foot on a small
/// surface"), and a pot's rim took a slab as for the pot's whole width.
///
/// The snow on an item rises no more than a share of how narrow what it
/// lies on is (shader.wgsl's `item_vertex`): a house drawn as one model is
/// as wide as the house, but its windowsills are a hand wide, and the snow
/// on them stood as tall as on its roof (Paul, 2026-12-07: "Snow
/// accumulation on windowsills also does not look right and for the most
/// part should be very minimal").
///
/// The way out at a corner is the level part of the normals of the faces
/// that meet there and don't face up (a box's sides at its top's edge),
/// added up and made a unit long; none in the middle of a ledge. The snow's
/// top is drawn in from its ledge's edge against it, so a slab's sides lean
/// in as a heap's do and don't stand as a cut block's (Paul, 2026-12-14:
/// "snow accumulation looks too rigid and sharp not like realistic snow
/// with softer edges").
///
/// A corner's way out is as long as the share of that drawing in it has
/// room for before the ledge's next corner inward ([`LEAN_ROOM`]): on a
/// rounded edge the first ring in is a finger's width away, and drawn in
/// past it the snow's top folded back over itself.
pub(super) fn ledges(vertices: &[Vertex], indices: &[u32], native: Vec3) -> Vec<u32> {
    if indices
        .iter()
        .any(|&index| index as usize >= vertices.len())
    {
        return Vec::new();
    }
    let position = |index: u32| Vec3::from(vertices[index as usize].position);
    // Which way a face looks as the mesh was made (`native`: its size
    // before it was fitted into the unit box), not as squashed into it.
    let native = Vec3::select(native.cmpgt(Vec3::splat(1e-6)), native, Vec3::ONE);
    let made = |index: u32| position(index) * native;
    let facing = |&[a, b, c]: &[u32; 3]| {
        (made(b) - made(a))
            .cross(made(c) - made(a))
            .normalize_or_zero()
    };
    let all = || indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]);
    let triangles: Vec<[u32; 3]> = all().filter(|t| facing(t).y >= LEDGE_UP).collect();
    if triangles.is_empty() {
        return Vec::new();
    }
    // Faces up joined where they share a corner's place: each place's
    // first face, and a forest of faces (`parent`) merged through it.
    let mut parent: Vec<u32> = (0..triangles.len() as u32).collect();
    fn root(parent: &mut [u32], mut at: u32) -> u32 {
        while parent[at as usize] != at {
            let up = parent[parent[at as usize] as usize];
            parent[at as usize] = up;
            at = up;
        }
        at
    }
    let mut first_at: FxHashMap<[u32; 3], u32> =
        FxHashMap::with_capacity_and_hasher(triangles.len() * 2, Default::default());
    for (face, corners) in triangles.iter().enumerate() {
        for &corner in corners {
            let here = *first_at
                .entry(place(&vertices[corner as usize]))
                .or_insert(face as u32);
            let (a, b) = (root(&mut parent, here), root(&mut parent, face as u32));
            if a != b {
                parent[a.max(b) as usize] = a.min(b);
            }
        }
    }
    // The way out at each place a ledge has a corner: the other faces there.
    let mut out_at: FxHashMap<[u32; 3], Vec2> = FxHashMap::default();
    for corners in all() {
        let normal = facing(&corners);
        if normal.y >= LEDGE_UP {
            continue;
        }
        for (i, &corner) in corners.iter().enumerate() {
            let at = place(&vertices[corner as usize]);
            if first_at.contains_key(&at) {
                // By the angle the face has at the corner, so a side cut
                // into two triangles counts as one face whichever way.
                let here = position(corner);
                let angle = (position(corners[(i + 1) % 3]) - here)
                    .angle_between(position(corners[(i + 2) % 3]) - here);
                *out_at.entry(at).or_default() += Vec2::new(normal.x, normal.z) * angle;
            }
        }
    }
    // Each ledge's span across X and Z, its area, and its rim: the edges
    // only one of its faces has (an edge by its two places, so corners
    // split along it still share it).
    let mut low: FxHashMap<u32, [f32; 2]> = FxHashMap::default();
    let mut high: FxHashMap<u32, [f32; 2]> = FxHashMap::default();
    let mut area: FxHashMap<u32, f32> = FxHashMap::default();
    let mut edges: FxHashMap<(Place, Place), Edge> = FxHashMap::default();
    for (face, corners) in triangles.iter().enumerate() {
        let ledge = root(&mut parent, face as u32);
        let [a, b, c] = corners.map(position);
        *area.entry(ledge).or_default() += (b - a).cross(c - a).length() * 0.5;
        for (i, &corner) in corners.iter().enumerate() {
            let p = position(corner);
            let l = low.entry(ledge).or_insert([f32::INFINITY; 2]);
            *l = [l[0].min(p.x), l[1].min(p.z)];
            let h = high.entry(ledge).or_insert([f32::NEG_INFINITY; 2]);
            *h = [h[0].max(p.x), h[1].max(p.z)];
            let next = corners[(i + 1) % 3];
            let (from, to) = (
                place(&vertices[corner as usize]),
                place(&vertices[next as usize]),
            );
            edges
                .entry(if from <= to { (from, to) } else { (to, from) })
                .or_insert(Edge {
                    ledge,
                    length: (position(next) - p).length(),
                    faces: 0,
                })
                .faces += 1;
        }
    }
    let mut rim: FxHashMap<u32, f32> = FxHashMap::default();
    for edge in edges.values() {
        if edge.faces == 1 {
            *rim.entry(edge.ledge).or_default() += edge.length;
        }
    }
    // How far in each corner on a ledge's edge can be drawn before it
    // passes the next corner of the ledge inward, across the ground: on a
    // rounded edge (a bevel of a few segments) the first ring in is a
    // finger's width from the edge ([`LEAN_ROOM`]).
    let mut room_at: FxHashMap<[u32; 3], f32> = FxHashMap::default();
    for corners in &triangles {
        for (i, &from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % 3];
            for (edge, inner) in [(from, to), (to, from)] {
                let at = place(&vertices[edge as usize]);
                let Some(out) = out_at.get(&at) else {
                    continue;
                };
                if out_at.contains_key(&place(&vertices[inner as usize])) {
                    continue;
                }
                let apart = position(inner) - position(edge);
                let room = Vec2::new(apart.x, apart.z)
                    .dot(-out.normalize_or_zero())
                    .max(0.0);
                let least = room_at.entry(at).or_insert(f32::INFINITY);
                *least = least.min(room);
            }
        }
    }
    // Each ledge's widths, and each of its places' ledge and spot.
    let mut width_of: FxHashMap<u32, [f32; 2]> = FxHashMap::default();
    let mut ledge_at: FxHashMap<Place, (u32, Vec3)> =
        FxHashMap::with_capacity_and_hasher(first_at.len(), Default::default());
    for (face, corners) in triangles.iter().enumerate() {
        let ledge = root(&mut parent, face as u32);
        width_of.entry(ledge).or_insert_with(|| {
            let (l, h) = (low[&ledge], high[&ledge]);
            let across = rim
                .get(&ledge)
                .map_or(f32::INFINITY, |&rim| 4.0 * area[&ledge] / rim.max(1e-6));
            [
                (h[0] - l[0]).min(across).max(1e-3),
                (h[1] - l[1]).min(across).max(1e-3),
            ]
        });
        for &corner in corners {
            ledge_at.insert(place(&vertices[corner as usize]), (ledge, position(corner)));
        }
    }
    let narrow = |ledge: u32| {
        let width = width_of[&ledge];
        width[0].min(width[1])
    };
    let inward = rounded_over(&edges, &ledge_at, &out_at, &width_of);
    let mut word_at: FxHashMap<[u32; 3], u32> =
        FxHashMap::with_capacity_and_hasher(first_at.len(), Default::default());
    for (&at, &(ledge, _)) in &ledge_at {
        let width = width_of[&ledge];
        // The way out, as long as the share of the most the snow is drawn
        // in ([`LEAN_WIDTH`] of the narrower width) that the corner has
        // room for; on a rounded ledge's band, the way to its edge.
        let room = room_at.get(&at).map_or(1.0, |&room| {
            (LEAN_ROOM * room / (LEAN_WIDTH * narrow(ledge))).min(1.0)
        });
        let (code, out) = match inward.get(&at) {
            Some(&(code, to_edge)) if (1..FAR_IN).contains(&code) => (code, to_edge),
            found => (
                found.map_or(FAR_IN, |&(code, _)| code),
                out_at
                    .get(&at)
                    .map_or(Vec2::ZERO, |out| out.normalize_or_zero() * room),
            ),
        };
        word_at.insert(at, ledge_word(width, out, code));
    }
    // A corner the shader would lift (its own normal faces up) on no ledge
    // has no room for snow.
    let no_room = ledge_word([0.0; 2], Vec2::ZERO, FAR_IN);
    vertices
        .iter()
        .map(|vertex| match word_at.get(&place(vertex)) {
            Some(&word) => word,
            None if vertex.normal[1] >= LEDGE_UP => no_room,
            None => NO_LEDGE,
        })
        .collect()
}

#[cfg(test)]
mod tests {

    /// The skirt as it was first written (2026-11), kept to check the faster
    /// one gives exactly the same.
    /// The skirt of the mesh with these corners and `indices` (three a
    /// triangle): three indices a triangle again, to draw after its own.
    fn reference_skirt(vertices: &[Vertex], indices: &[u32]) -> Vec<u32> {
        // Each edge's corner pairs, by where its two ends are. The pair is
        // kept in the key's order, so two faces' pairs line up end to end.
        type Edge = ([u32; 3], [u32; 3]);
        let mut edges: std::collections::HashMap<Edge, Vec<(u32, u32)>> =
            std::collections::HashMap::with_capacity(indices.len());
        for triangle in indices.chunks_exact(3) {
            for corner in 0..3 {
                let (a, b) = (triangle[corner], triangle[(corner + 1) % 3]);
                let (Some(at_a), Some(at_b)) = (vertices.get(a as usize), vertices.get(b as usize))
                else {
                    return Vec::new();
                };
                let (place_a, place_b) = (place(at_a), place(at_b));
                if place_a == place_b {
                    continue;
                }
                let (key, pair) = if place_a < place_b {
                    ((place_a, place_b), (a, b))
                } else {
                    ((place_b, place_a), (b, a))
                };
                let pairs = edges.entry(key).or_default();
                if !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
        let normal = |index: u32| Vec3::from(vertices[index as usize].normal).normalize_or_zero();
        let position = |index: u32| Vec3::from(vertices[index as usize].position);
        let most = indices.len() * MOST;
        let mut skirt = Vec::new();
        // In the order of the mesh's own indices, so the same mesh always
        // gets the same skirt (a map's order changes from run to run).
        let mut seen = std::collections::HashSet::new();
        for triangle in indices.chunks_exact(3) {
            for corner in 0..3 {
                let (a, b) = (triangle[corner], triangle[(corner + 1) % 3]);
                let (place_a, place_b) =
                    (place(&vertices[a as usize]), place(&vertices[b as usize]));
                let key = if place_a < place_b {
                    (place_a, place_b)
                } else {
                    (place_b, place_a)
                };
                if place_a == place_b || !seen.insert(key) {
                    continue;
                }
                let pairs = &edges[&key];
                for (first, second) in pairs.iter().zip(pairs.iter().skip(1)) {
                    let ((a1, b1), (a2, b2)) = (*first, *second);
                    let (n1, n2) = (normal(a1) + normal(b1), normal(a2) + normal(b2));
                    let together = normal(a1).dot(normal(a2)) > SAME_WAY
                        && normal(b1).dot(normal(b2)) > SAME_WAY;
                    if together {
                        continue;
                    }
                    // Wound to face out from the face that stays, whichever
                    // of the two rises (the same winding serves both).
                    let along = position(b1) - position(a1);
                    let quad = if n1.cross(along).dot(n2) >= 0.0 {
                        [a1, b1, b2, a1, b2, a2]
                    } else {
                        [a1, b2, b1, a1, a2, b2]
                    };
                    for corners in quad.chunks_exact(3) {
                        // Where the two faces do share a corner, half the
                        // quad is a triangle of no area whatever rises.
                        if corners[0] != corners[1]
                            && corners[1] != corners[2]
                            && corners[0] != corners[2]
                        {
                            skirt.extend_from_slice(corners);
                        }
                    }
                    if skirt.len() > most {
                        return Vec::new();
                    }
                }
            }
        }
        skirt
    }

    #[test]
    fn the_skirt_is_exactly_what_it_was() {
        // A cube, a mesh of random faceted triangles sharing places, and a
        // grid with some corners split and some normals bent.
        let mut cases = vec![cube()];
        let mut state = 0x9e37_79b9_u32;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let grid = 12;
        let mut vertices = Vec::new();
        for z in 0..grid {
            for x in 0..grid {
                let tilt = (next() % 5) as f32 * 0.2;
                vertices.push(vertex(
                    [x as f32, (next() % 3) as f32 * 0.1, z as f32],
                    [tilt, 1.0, 0.0],
                ));
                if next() % 3 == 0 {
                    vertices.push(vertex([x as f32, 0.0, z as f32], [0.0, 0.0, 1.0]));
                }
            }
        }
        let mut indices = Vec::new();
        for _ in 0..600 {
            let pick = |n: u32| n % vertices.len() as u32;
            let (a, b, c) = (pick(next()), pick(next()), pick(next()));
            indices.extend_from_slice(&[a, b, c]);
        }
        cases.push((vertices, indices));
        for (vertices, indices) in &cases {
            let reference = reference_skirt(vertices, indices);
            assert!(!reference.is_empty(), "each case has a skirt to compare");
            assert_eq!(skirt(vertices, indices), reference);
        }
    }

    use super::*;
    use crate::mesh::NO_TANGENT;

    fn vertex(position: [f32; 3], normal: [f32; 3]) -> Vertex {
        Vertex {
            position,
            normal,
            uv: [0.0; 2],
            tangent: NO_TANGENT,
        }
    }

    /// A unit cube with its own four corners a face, as the built-in block
    /// has: 24 corners, 12 triangles.
    fn cube() -> (Vec<Vertex>, Vec<u32>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (normal, u, v) in [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ] {
            let first = vertices.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let at = (normal + u * su + v * sv) * 0.5;
                vertices.push(vertex(at.to_array(), normal.to_array()));
            }
            indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
        (vertices, indices)
    }

    #[test]
    fn a_cube_gets_a_quad_along_each_of_its_twelve_edges() {
        let (vertices, indices) = cube();
        let skirt = skirt(&vertices, &indices);
        assert_eq!(skirt.len(), 12 * 6);
        // Nothing lifted, every skirt triangle has no area.
        for triangle in skirt.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(vertices[triangle[i] as usize].position));
            assert!((b - a).cross(c - a).length() < 1e-6);
        }
        // The same again: it doesn't depend on a map's order.
        assert_eq!(skirt, super::skirt(&vertices, &indices));
    }

    #[test]
    fn a_lifted_top_is_joined_to_the_sides_by_walls_that_face_out() {
        let (mut vertices, indices) = cube();
        let skirt = skirt(&vertices, &indices);
        // The top face's own four corners rise, as snow lifts them.
        for vertex in &mut vertices {
            if vertex.normal[1] > 0.5 {
                vertex.position[1] += 0.25;
            }
        }
        let mut walls = 0.0;
        for triangle in skirt.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(vertices[triangle[i] as usize].position));
            let face = (b - a).cross(c - a);
            if face.length() < 1e-6 {
                continue;
            }
            let middle = (a + b + c) / 3.0;
            // A wall of the slab: upright, between the old top and the new,
            // facing away from the cube's middle.
            assert!(face.y.abs() < 1e-6, "{face}");
            assert!(middle.y > 0.5 && middle.y < 0.75, "{middle}");
            assert!(
                face.dot(Vec3::new(middle.x, 0.0, middle.z)) > 0.0,
                "{face} at {middle}"
            );
            walls += face.length() * 0.5;
        }
        // Four walls, each as wide as the cube and as high as the lift.
        assert!((walls - 4.0 * 0.25).abs() < 1e-5, "{walls}");
    }

    #[test]
    fn a_smooth_mesh_and_a_seam_of_like_normals_get_no_skirt() {
        // Two triangles sharing their edge's corners: nothing to join.
        let shared = vec![
            vertex([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            vertex([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            vertex([1.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            vertex([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ];
        assert!(skirt(&shared, &[0, 2, 1, 0, 3, 2]).is_empty());
        // The same split along the edge (a texture seam): the copies face
        // the same way, so they rise together.
        let mut seam = shared.clone();
        seam.push(vertex([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
        seam.push(vertex([1.0, 0.0, 1.0], [0.0, 1.0, 0.0]));
        assert!(skirt(&seam, &[0, 2, 1, 4, 3, 5]).is_empty());
        // An index past the corners gives no skirt, and no panic.
        assert!(skirt(&shared, &[0, 2, 9]).is_empty());
    }

    #[test]
    fn a_mesh_whose_every_edge_is_hard_still_gets_its_skirt() {
        // A faceted mesh needs three times its own indices at most.
        let (vertices, indices) = cube();
        assert!(skirt(&vertices, &indices).len() <= indices.len() * MOST);
    }

    /// [`cube`] stretched to `size` and moved to `at`, its corners and
    /// indices added to `vertices` and `indices`.
    fn add_box(vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>, size: Vec3, at: Vec3) {
        let (corners, own) = cube();
        let first = vertices.len() as u32;
        vertices.extend(corners.into_iter().map(|mut corner| {
            corner.position = (Vec3::from(corner.position) * size + at).to_array();
            corner
        }));
        indices.extend(own.into_iter().map(|index| index + first));
    }

    #[test]
    fn a_sill_on_a_house_is_as_narrow_as_it_is_and_the_roof_as_wide() {
        // One model: a house 4 wide and deep, and a sill 2 long and 0.3
        // deep standing out from its side, as a house drawn whole has.
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        add_box(
            &mut vertices,
            &mut indices,
            Vec3::new(4.0, 3.0, 4.0),
            Vec3::ZERO,
        );
        add_box(
            &mut vertices,
            &mut indices,
            Vec3::new(2.0, 0.2, 0.3),
            Vec3::new(0.0, 0.0, 2.15),
        );
        let words = ledges(&vertices, &indices, Vec3::ONE);
        assert_eq!(words.len(), vertices.len());
        // A word's widths, as the shader reads them, and its way out.
        let widths = |word: u32| {
            let width = |code: u32| {
                2f32.powf(code as f32 / (WIDEST - 1) as f32 * WIDTH_OCTAVES - WIDTH_OCTAVES * 0.5)
            };
            [width(word & 255), width((word >> 8) & 255)]
        };
        let way = |word: u32| {
            Vec2::new(
                ((word >> 16) & 63) as f32 - 32.0,
                ((word >> 22) & 63) as f32 - 32.0,
            ) / 31.0
        };
        let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.03;
        let top = |first: usize| &words[first + 8..first + 12];
        // The house's corners are the first 24, the sill's the next; each
        // box's top is its third face.
        for &w in top(0) {
            let [x, z] = widths(w);
            assert!(near(x, 4.0) && near(z, 4.0), "roof: {x} by {z}");
        }
        // The sill is 0.3 deep; along its length it counts as no wider
        // than four times its area over its rim (2.4 / 4.6).
        for &w in top(24) {
            let [x, z] = widths(w);
            assert!(near(x, 2.4 / 4.6) && near(z, 0.3), "sill: {x} by {z}");
        }
        // The way out at each of the roof's corners is away from its
        // middle, level, a unit long.
        for (&w, corner) in top(0).iter().zip(&vertices[8..12]) {
            let out = way(w);
            let from_middle = Vec2::new(corner.position[0], corner.position[2]).normalize();
            assert!((out.length() - 1.0).abs() < 0.06, "{out}");
            assert!(out.dot(from_middle) > 0.97, "{out} at {from_middle}");
        }
        // Its bottom holds no snow (the fourth face), nor the sides'
        // corners along it. (The sides' corners along the roof's edge
        // carry the roof's word, though they don't face up and don't rise.)
        assert!(words[12..16].iter().all(|&w| w == NO_LEDGE));
        for (&w, corner) in words[..24].iter().zip(&vertices[..24]) {
            if corner.position[1] < 0.0 {
                assert_eq!(w, NO_LEDGE);
            }
        }
        assert_eq!(way(NO_LEDGE), Vec2::ZERO);
        assert_eq!(NO_LEDGE & 0xffff, WIDEST | (WIDEST << 8));
        // A pot's rim: a ring 2 units across and 0.1 wide, flat on top.
        // The snow has the rim's width to lie on (twice it, by area over
        // rim), not the pot's.
        let mut ring = Vec::new();
        let mut faces = Vec::new();
        let corner = |i: usize, half: f32| {
            let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i % 4];
            vertex([x * half, 0.0, z * half], [0.0, 1.0, 0.0])
        };
        for i in 0..4 {
            let first = ring.len() as u32;
            ring.extend([
                corner(i, 1.0),
                corner(i + 1, 1.0),
                corner(i + 1, 0.9),
                corner(i, 0.9),
            ]);
            // Wound to face up.
            faces.extend([first, first + 2, first + 1, first, first + 3, first + 2]);
        }
        let rim = ledges(&ring, &faces, Vec3::ONE);
        assert_eq!(rim.len(), ring.len());
        for &w in &rim {
            let [x, z] = widths(w);
            assert!(near(x, 0.2) && near(z, 0.2), "rim: {x} by {z}");
        }
        // A bevel whose corners' normals are bent up, on a steep face that
        // joins no ledge: the shader would lift them, so they get a ledge
        // of no width. The flat top beside it keeps its own.
        let mut bevelled = vec![
            vertex([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            vertex([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            vertex([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ];
        bevelled.extend([
            vertex([5.0, 0.0, 0.0], [0.6, 0.8, 0.0]),
            vertex([5.0, 0.0, 1.0], [0.6, 0.8, 0.0]),
            vertex([5.1, -1.0, 0.0], [0.6, 0.8, 0.0]),
        ]);
        let words = ledges(&bevelled, &[0, 2, 1, 3, 4, 5], Vec3::ONE);
        assert!(widths(words[0])[0] > 0.2, "the flat top");
        for &w in &words[3..] {
            let [x, z] = widths(w);
            assert!(x < 0.002 && z < 0.002, "bevel: {x} by {z}");
        }
        // A mesh with no face up has no ledges; a broken one none either.
        let (walls, _) = cube();
        assert!(ledges(&walls, &[0, 1, 2], Vec3::ONE).is_empty());
        assert!(ledges(&walls, &[0, 1, 99], Vec3::ONE).is_empty());
    }

    #[test]
    fn a_fitted_models_faces_look_up_as_it_was_made() {
        // A slope 10 across at 30 degrees in a model 40 wide (a roof's
        // ridge tiles, say), fitted into the unit box: squashed there it
        // looks steep (about 76 degrees), but its size before fitting says
        // it was made gentle.
        let (w, h) = (40.0f32, 10.0 * 30f32.to_radians().tan());
        let fitted = |x: f32, y: f32, z: f32| [x / w, y / h - 0.5, z];
        let up = [0.0, 1.0, 0.0];
        let slope = vec![
            vertex(fitted(-10.0, 0.0, -0.5), up),
            vertex(fitted(0.0, h, -0.5), up),
            vertex(fitted(0.0, h, 0.5), up),
            vertex(fitted(-10.0, 0.0, 0.5), up),
        ];
        let faces = [0, 2, 1, 0, 3, 2];
        let width = |word: u32| {
            2f32.powf(
                (word & 255) as f32 / (WIDEST - 1) as f32 * WIDTH_OCTAVES - WIDTH_OCTAVES * 0.5,
            )
        };
        let squashed = ledges(&slope, &faces, Vec3::ONE);
        assert!(
            squashed.is_empty() || width(squashed[0]) < 0.002,
            "squashed, it's steep"
        );
        let made = ledges(&slope, &faces, Vec3::new(w, h, 1.0));
        assert_eq!(made.len(), slope.len());
        assert!(width(made[0]) > 0.2, "as made, it's a ledge");
    }

    /// The length of a ledge word's way out (as the shader reads it).
    fn way_out(word: u32) -> f32 {
        Vec2::new(
            ((word >> 16) & 63) as f32 - 32.0,
            ((word >> 22) & 63) as f32 - 32.0,
        )
        .length()
            / 31.0
    }

    /// A step 2 long (X), 1 deep (Z) and 0.5 high, its front top edge
    /// rounded by 0.05 in three segments and shaded smooth (a corner at
    /// each of the arc's 0, 30, 60 and 90 degrees, one normal a corner), as
    /// a bevel modifier leaves a porch step. Only the top, the rounded edge
    /// and the front: the profile from the top's back edge over the lip and
    /// down the front, drawn along X.
    fn rounded_step() -> (Vec<Vertex>, Vec<u32>) {
        let (top, front, radius) = (0.5_f32, 1.0_f32, 0.05_f32);
        let mut profile = vec![(top, 0.0, 0.0_f32)];
        for (at, normal_at) in [(0.0_f32, 7.5_f32), (30.0, 30.0), (60.0, 60.0), (90.0, 82.5)] {
            let (at, n) = (at.to_radians(), normal_at.to_radians());
            profile.push((
                top - radius + radius * at.cos(),
                front - radius + radius * at.sin(),
                n,
            ));
        }
        profile.push((0.0, front, 90f32.to_radians()));
        let mut vertices = Vec::new();
        for x in [-1.0_f32, 1.0] {
            for &(y, z, n) in &profile {
                vertices.push(vertex([x, y, z], [0.0, n.cos(), n.sin()]));
            }
        }
        let count = profile.len() as u32;
        let mut indices = Vec::new();
        for i in 0..count - 1 {
            let (a, b) = (i, i + 1);
            indices.extend([a, b, b + count, a, b + count, a + count]);
        }
        (vertices, indices)
    }

    #[test]
    fn the_snow_on_a_rounded_edge_is_drawn_in_no_further_than_its_next_corner() {
        // A box's top has nothing inside its rim: its corners are drawn in
        // the whole way.
        let (vertices, indices) = cube();
        let words = ledges(&vertices, &indices, Vec3::ONE);
        for &word in &words[8..12] {
            assert!((way_out(word) - 1.0).abs() < 0.05, "{}", way_out(word));
        }
        // The rounded step: the rim is the corner at 60 degrees (the last
        // face up is the one from 30 to 60), 0.018 in front of the corner
        // at 30. The most it's drawn in is 0.2 of the step's depth (1), so
        // it may go 0.8 of 0.018 over 0.2 of that: a way out 0.07 long.
        let (vertices, indices) = rounded_step();
        let words = ledges(&vertices, &indices, Vec3::ONE);
        let rim = words[3];
        assert!(
            (0.04..0.12).contains(&way_out(rim)),
            "the rim's way out: {}",
            way_out(rim)
        );
        // Inside it, no way out; the front's foot is on no ledge.
        assert_eq!(way_out(words[2]), 0.0);
        assert_eq!(words[5], NO_LEDGE);
    }

    /// A unit cube like [`cube`], each face a grid of `n` by `n` quads, as a
    /// finely made model's are; its top's corners come first.
    fn fine_cube(n: u32) -> (Vec<Vertex>, Vec<u32>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (normal, u, v) in [
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ] {
            let first = vertices.len() as u32;
            for j in 0..=n {
                for i in 0..=n {
                    let (su, sv) = (
                        i as f32 / n as f32 * 2.0 - 1.0,
                        j as f32 / n as f32 * 2.0 - 1.0,
                    );
                    let at = (normal + u * su + v * sv) * 0.5;
                    vertices.push(vertex(at.to_array(), normal.to_array()));
                }
            }
            for j in 0..n {
                for i in 0..n {
                    let a = first + j * (n + 1) + i;
                    indices.extend([a, a + 1, a + n + 2, a, a + n + 2, a + n + 1]);
                }
            }
        }
        (vertices, indices)
    }

    /// How far in from its ledge's outer edge a word says its corner is
    /// (`INWARD_MOST`'s code).
    fn inward(word: u32) -> u32 {
        word >> 28
    }

    #[test]
    fn corners_a_hair_apart_are_one_place_and_the_top_still_gets_its_skirt() {
        // An exported model's faces can meet at corners a last bit apart
        // (worked out by different sums); the top's slab stood loose over a
        // car's roof, with no skirt down to it and no way out.
        let (vertices, indices) = cube();
        let whole = skirt(&vertices, &indices).len();
        let mut apart = vertices.clone();
        for corner in &mut apart[8..12] {
            corner.position[1] += 3e-7;
            corner.position[0] *= 1.000_000_5;
        }
        assert_eq!(skirt(&apart, &indices).len(), whole);
        let words = ledges(&apart, &indices, Vec3::ONE);
        for &word in &words[8..12] {
            assert!((way_out(word) - 1.0).abs() < 0.05, "{}", way_out(word));
        }
    }

    #[test]
    fn a_finely_made_top_is_rounded_over_its_edge_and_a_box_top_is_not() {
        // A box's top is all edge: no rounding, its slab keeps its depth to
        // the rim and is drawn in as before.
        let (vertices, indices) = cube();
        let words = ledges(&vertices, &indices, Vec3::ONE);
        for &word in &words[8..12] {
            assert_eq!(inward(word), FAR_IN);
        }
        // The same box made of 20 by 20 quads a face: the rim is the edge
        // (0, with its way out), corners within 0.3 of the width in count
        // in from it, pointing to the nearest edge, and the middle is past
        // the band.
        let n = 20;
        let (vertices, indices) = fine_cube(n);
        let words = ledges(&vertices, &indices, Vec3::ONE);
        let row = n + 1;
        let at = |i: u32, j: u32| words[(j * row + i) as usize];
        let rim = at(0, n / 2);
        assert_eq!(inward(rim), 0);
        // Its way out is as long as the room to the next corner in allows
        // (`LEAN_ROOM`): 0.8 of 0.05 over 0.2 of the width.
        assert!((0.15..0.25).contains(&way_out(rim)), "{}", way_out(rim));
        assert_eq!(inward(at(n / 2, n / 2)), FAR_IN, "the middle");
        // Two quads in: 0.1 of the width.
        let two_in = at(2, n / 2);
        let code = inward(two_in);
        assert!((4..=6).contains(&code), "two quads in: {code}");
        let way = Vec2::new(
            ((two_in >> 16) & 63) as f32 - 32.0,
            ((two_in >> 22) & 63) as f32 - 32.0,
        ) / 31.0;
        let corner = vertices[(n / 2 * row + 2) as usize].position;
        let toward_edge = if corner[0].abs() > corner[2].abs() {
            Vec2::new(corner[0].signum(), 0.0)
        } else {
            Vec2::new(0.0, corner[2].signum())
        };
        assert!(way.dot(toward_edge) > 0.95, "{way} toward {toward_edge}");
        // Deeper in than the band counts nothing.
        assert_eq!(inward(at(8, n / 2)), FAR_IN);
    }

    #[test]
    fn a_sheets_open_edge_is_an_edge_with_no_way_out() {
        // A finely made sheet with nothing under its edges (a roof drawn as
        // one surface): its snow tapers to nothing there.
        let (vertices, indices) = fine_cube(10);
        let top = 11 * 11;
        let words = ledges(&vertices[..top], &indices[..10 * 10 * 6], Vec3::ONE);
        assert_eq!(inward(words[5]), 0);
        assert_eq!(way_out(words[5]), 0.0);
        assert_eq!(inward(words[5 * 11 + 5]), FAR_IN);
    }
}
