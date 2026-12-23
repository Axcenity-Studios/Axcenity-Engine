//! Sculpt layers: an object's shape as a base and named layers of moves
//! on top, each turned up or down by its own amount and shown or hidden,
//! so a stroke's work can be dialled in, dialled back or taken away.
//!
//! [`SculptLayers`] keeps the base positions and, for each layer, one move
//! per vertex. The object's mesh is the shape they make together
//! ([`SculptLayers::shape`]); strokes change only the mesh, and
//! [`SculptLayers::take_in`] puts what changed since into the picked layer
//! (or the base when none is picked). They hold only while the mesh keeps
//! its vertices: an operation that makes new ones (Voxel Remesh, Subdivide,
//! Live detail, another detail level) leaves them behind, with the shape
//! as it was.
//!
//! It also keeps a shape to go back to (Keep Shape), which the Restore
//! brush pulls toward when no layer is picked; with a layer picked it
//! pulls toward the shape without that layer, taking the layer away where
//! it brushes.

use glam::Vec3;

use crate::half_edge::EditMesh;

/// Layers an object can have.
pub const MAX_SCULPT_LAYERS: usize = 16;

/// A picked layer whose amount is nearer 0 than this can't take strokes
/// (they would have to move it without end).
pub const MIN_SCULPT_AMOUNT: f32 = 0.05;

/// The file's first bytes, then a version.
const MAGIC: &[u8; 4] = b"AXSL";
const VERSION: u32 = 1;

/// One layer of moves.
#[derive(Clone, Debug, PartialEq)]
pub struct SculptLayer {
    pub name: String,
    /// How much of its moves it adds: 1 as sculpted, 0 none, -1 the other
    /// way, 2 twice.
    pub amount: f32,
    pub shown: bool,
    /// Each vertex's move.
    moves: Vec<Vec3>,
}

impl SculptLayer {
    /// What it adds to the shape now.
    fn weight(&self) -> f32 {
        if self.shown { self.amount } else { 0.0 }
    }

    /// True if strokes can go into it.
    pub fn takes_strokes(&self) -> bool {
        self.shown && self.amount.abs() >= MIN_SCULPT_AMOUNT
    }
}

/// What the Restore brush pulls back toward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreTo {
    /// The shape without the picked layer (the layer's start).
    WithoutLayer(usize),
    /// The kept shape.
    Kept,
}

/// An object's base shape, its sculpt layers and its kept shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SculptLayers {
    base: Vec<Vec3>,
    layers: Vec<SculptLayer>,
    /// The layer strokes go into; `None` the base.
    active: Option<usize>,
    /// The shape Keep Shape kept.
    kept: Option<Vec<Vec3>>,
}

impl SculptLayers {
    /// `mesh` as the base, with no layers yet.
    pub fn new(mesh: &EditMesh) -> SculptLayers {
        SculptLayers {
            base: mesh.positions().to_vec(),
            ..SculptLayers::default()
        }
    }

    /// True if `mesh` still has the vertices these were made for.
    pub fn fits(&self, mesh: &EditMesh) -> bool {
        self.base.len() == mesh.vertex_count()
            && self
                .kept
                .as_ref()
                .is_none_or(|kept| kept.len() == self.base.len())
    }

    /// True if there's nothing in them: no layers and no kept shape.
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty() && self.kept.is_none()
    }

    pub fn layers(&self) -> &[SculptLayer] {
        &self.layers
    }

    /// The layer strokes go into; `None` the base.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// Makes layer `layer` (or with `None` the base) the one strokes go
    /// into.
    pub fn set_active(&mut self, layer: Option<usize>) {
        self.active = layer.filter(|&k| k < self.layers.len());
    }

    /// The picked layer, if one is.
    pub fn active_layer(&self) -> Option<&SculptLayer> {
        self.layers.get(self.active?)
    }

    /// True if a shape is kept.
    pub fn has_kept(&self) -> bool {
        self.kept.is_some()
    }

    /// The vertices' count.
    pub fn vertex_count(&self) -> usize {
        self.base.len()
    }

    /// The shape the base and shown layers make.
    pub fn shape(&self) -> Vec<Vec3> {
        let mut shape = self.base.clone();
        for layer in &self.layers {
            let weight = layer.weight();
            if weight == 0.0 {
                continue;
            }
            for (p, m) in shape.iter_mut().zip(&layer.moves) {
                *p += *m * weight;
            }
        }
        shape
    }

    /// What changed in `positions` (the mesh as it is now) since the
    /// shape, put into the picked layer, or the base if none is picked or
    /// it can't take strokes. True if anything changed.
    pub fn take_in(&mut self, positions: &[Vec3]) -> bool {
        if positions.len() != self.base.len() {
            return false;
        }
        let shape = self.shape();
        let layer = self
            .active
            .and_then(|k| self.layers.get_mut(k))
            .filter(|layer| layer.takes_strokes());
        let mut changed = false;
        match layer {
            Some(layer) => {
                let share = 1.0 / layer.amount;
                for ((m, now), was) in layer.moves.iter_mut().zip(positions).zip(&shape) {
                    let d = *now - *was;
                    if d != Vec3::ZERO {
                        *m += d * share;
                        changed = true;
                    }
                }
            }
            None => {
                for ((b, now), was) in self.base.iter_mut().zip(positions).zip(&shape) {
                    let d = *now - *was;
                    if d != Vec3::ZERO {
                        *b += d;
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// A new empty layer named `name` at amount 1 on top, picked. Its
    /// place, or why not.
    pub fn add_layer(&mut self, name: String) -> Result<usize, String> {
        if self.layers.len() >= MAX_SCULPT_LAYERS {
            return Err(format!("{MAX_SCULPT_LAYERS} layers at most"));
        }
        self.layers.push(SculptLayer {
            name,
            amount: 1.0,
            shown: true,
            moves: vec![Vec3::ZERO; self.base.len()],
        });
        self.active = Some(self.layers.len() - 1);
        Ok(self.layers.len() - 1)
    }

    pub fn set_amount(&mut self, layer: usize, amount: f32) {
        if let Some(layer) = self.layers.get_mut(layer) {
            layer.amount = amount.clamp(-1.0, 2.0);
        }
    }

    pub fn set_shown(&mut self, layer: usize, shown: bool) {
        if let Some(layer) = self.layers.get_mut(layer) {
            layer.shown = shown;
        }
    }

    pub fn rename(&mut self, layer: usize, name: String) {
        if let Some(layer) = self.layers.get_mut(layer) {
            layer.name = name;
        }
    }

    /// Layer `layer` put into the one below it (or the base), as it adds
    /// now; the shape stays the same. The one below is picked, and keeps
    /// amount 1. Both must be shown.
    pub fn merge_down(&mut self, layer: usize) -> Result<(), String> {
        let Some(top) = self.layers.get(layer) else {
            return Err("There's no such layer".to_owned());
        };
        if !top.shown {
            return Err("Show the layer to merge it".to_owned());
        }
        let top = self.layers.remove(layer);
        match layer.checked_sub(1) {
            Some(below) => {
                let under = &mut self.layers[below];
                if !under.shown {
                    self.layers.insert(layer, top);
                    return Err("Show the layer below to merge into it".to_owned());
                }
                for (m, t) in under.moves.iter_mut().zip(&top.moves) {
                    *m = *m * under.amount + *t * top.amount;
                }
                under.amount = 1.0;
                self.active = Some(below);
            }
            None => {
                for (b, t) in self.base.iter_mut().zip(&top.moves) {
                    *b += *t * top.amount;
                }
                self.active = None;
            }
        }
        Ok(())
    }

    /// Takes layer `layer` away (and what it adds); the base is picked if
    /// it was.
    pub fn delete(&mut self, layer: usize) {
        if layer >= self.layers.len() {
            return;
        }
        self.layers.remove(layer);
        self.active = match self.active {
            Some(k) if k == layer => None,
            Some(k) if k > layer => Some(k - 1),
            other => other,
        };
    }

    /// Keeps `positions` (the mesh as it is now) as the shape the Restore
    /// brush pulls back to.
    pub fn keep(&mut self, positions: &[Vec3]) {
        if positions.len() == self.base.len() {
            self.kept = Some(positions.to_vec());
        }
    }

    /// Forgets the kept shape.
    pub fn forget_kept(&mut self) {
        self.kept = None;
    }

    /// What the Restore brush pulls toward: with a layer picked that can
    /// take strokes, the shape without it; otherwise the kept shape.
    pub fn restore_to(&self) -> Option<RestoreTo> {
        match self.active {
            Some(k) if self.layers[k].takes_strokes() => Some(RestoreTo::WithoutLayer(k)),
            _ => self.kept.is_some().then_some(RestoreTo::Kept),
        }
    }

    /// The positions [`restore_to`](Self::restore_to) names.
    pub fn restore_positions(&self) -> Option<Vec<Vec3>> {
        match self.restore_to()? {
            RestoreTo::WithoutLayer(k) => {
                let layer = &self.layers[k];
                let mut shape = self.shape();
                for (p, m) in shape.iter_mut().zip(&layer.moves) {
                    *p -= *m * layer.weight();
                }
                Some(shape)
            }
            RestoreTo::Kept => self.kept.clone(),
        }
    }

    /// About how many bytes they hold.
    pub fn memory_bytes(&self) -> usize {
        let vectors = self.base.len() * (1 + self.layers.len() + usize::from(self.kept.is_some()));
        vectors * std::mem::size_of::<Vec3>()
    }

    /// As bytes, for the sidecar folder: the magic, version, vertex
    /// count, picked layer (or `u32::MAX`), layer count, the base, whether
    /// a shape is kept and it, then for each layer its name's length and
    /// bytes, amount, shown and moves.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let word = |bytes: &mut Vec<u8>, n: u32| bytes.extend_from_slice(&n.to_le_bytes());
        let points = |bytes: &mut Vec<u8>, points: &[Vec3]| {
            for p in points {
                for x in p.to_array() {
                    bytes.extend_from_slice(&x.to_le_bytes());
                }
            }
        };
        bytes.extend_from_slice(MAGIC);
        word(&mut bytes, VERSION);
        word(&mut bytes, self.base.len() as u32);
        word(&mut bytes, self.active.map_or(u32::MAX, |k| k as u32));
        word(&mut bytes, self.layers.len() as u32);
        points(&mut bytes, &self.base);
        word(&mut bytes, u32::from(self.kept.is_some()));
        if let Some(kept) = &self.kept {
            points(&mut bytes, kept);
        }
        for layer in &self.layers {
            word(&mut bytes, layer.name.len() as u32);
            bytes.extend_from_slice(layer.name.as_bytes());
            bytes.extend_from_slice(&layer.amount.to_le_bytes());
            bytes.push(u8::from(layer.shown));
            points(&mut bytes, &layer.moves);
        }
        bytes
    }

    /// What [`to_bytes`](Self::to_bytes) wrote, if it reads.
    pub fn from_bytes(bytes: &[u8]) -> Option<SculptLayers> {
        let mut at: usize = 0;
        let mut take = |n: usize| -> Option<&[u8]> {
            let part = bytes.get(at..at.checked_add(n)?)?;
            at += n;
            Some(part)
        };
        if take(4)? != MAGIC {
            return None;
        }
        let word = |part: &[u8]| u32::from_le_bytes(part.try_into().expect("four bytes"));
        let read_points = |raw: &[u8]| -> Vec<Vec3> {
            raw.chunks_exact(12)
                .map(|p| {
                    let x = |k: usize| f32::from_le_bytes(p[k * 4..k * 4 + 4].try_into().unwrap());
                    Vec3::new(x(0), x(1), x(2))
                })
                .collect()
        };
        if word(take(4)?) > VERSION {
            return None;
        }
        let count = word(take(4)?) as usize;
        let active = word(take(4)?);
        let layer_count = word(take(4)?) as usize;
        if layer_count > MAX_SCULPT_LAYERS {
            return None;
        }
        let size = count.checked_mul(12)?;
        let base = read_points(take(size)?);
        let kept = match word(take(4)?) {
            0 => None,
            _ => Some(read_points(take(size)?)),
        };
        let mut layers = Vec::with_capacity(layer_count);
        for _ in 0..layer_count {
            let length = word(take(4)?) as usize;
            let name = String::from_utf8(take(length)?.to_vec()).ok()?;
            let amount = f32::from_le_bytes(take(4)?.try_into().ok()?);
            let shown = take(1)?[0] != 0;
            let moves = read_points(take(size)?);
            layers.push(SculptLayer {
                name,
                amount: if amount.is_finite() {
                    amount.clamp(-1.0, 2.0)
                } else {
                    1.0
                },
                shown,
                moves,
            });
        }
        let active = (active != u32::MAX)
            .then_some(active as usize)
            .filter(|&k| k < layers.len());
        Some(SculptLayers {
            base,
            layers,
            active,
            kept,
        })
    }
}
