//! The texture memory budget (`EffectiveGraphics::texture_budget`). When
//! textures take more GPU memory than it allows, the least recently drawn
//! surface textures lose their largest mip levels until everything fits,
//! and get them back once there's room. UI images, terrain and the white
//! texture count toward the budget but keep their size. Levels no view can
//! read (`texture_need.rs`) are left out whatever the budget, and counted
//! as not wanted.
//!
//! A cooked texture may hold only its smaller levels in memory, its larger
//! ones left in its cooked file (`TextureSource::levels_left_out`): it goes
//! up without them, and when a view wants them they're read back on a
//! thread ([`LevelReads`]) and the texture goes up again with them.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::Arc;

use crate::draw_list::{DrawList, TextureSource};

use super::gpu::{shrink_texture, texture_bytes, upload_texture};
use super::lighting::material_textures;
use super::texture_jobs::TextureJobs;
use super::{ScenePipeline, Texels};

/// Levels read back from a texture's file: the first one's number, then
/// each, largest first.
type ReadLevels = (u32, Vec<Vec<u8>>);

/// Textures' left-out levels being read back from their files, one texture
/// at a time on a thread, and those read and not uploaded yet.
pub(super) struct LevelReads {
    jobs: TextureJobs<Option<ReadLevels>, u32>,
    read: HashMap<u64, ReadLevels>,
    /// Textures whose levels couldn't be read: they stay as they are.
    failed: HashSet<u64>,
}

impl Default for LevelReads {
    fn default() -> Self {
        Self {
            jobs: TextureJobs::with_argument("texture levels from files", |texture, from| {
                texture.read_left_out(from).map(|levels| (from, levels))
            }),
            read: HashMap::new(),
            failed: HashSet::new(),
        }
    }
}

impl LevelReads {
    /// `source`'s left-out levels from `from` on, if they've been read;
    /// otherwise they're asked for and this is `None` until they come.
    /// `None` too, and never asked again, if they can't be read.
    fn take(&mut self, source: &Arc<dyn TextureSource>, from: u32) -> Option<ReadLevels> {
        for (key, done) in self.jobs.done() {
            match done {
                Some(read) => {
                    self.read.insert(key, read);
                }
                None => {
                    self.failed.insert(key);
                }
            }
        }
        let key = source.key();
        if self.failed.contains(&key) {
            return None;
        }
        match self.read.remove(&key) {
            // Read from as far up as wanted now, or further.
            Some(read) if read.0 <= from => return Some(read),
            _ => {}
        }
        if !self.jobs.waits_for(key) {
            self.jobs.start_with(source, from);
        }
        None
    }

    /// Whether `key`'s levels couldn't be read.
    fn failed(&self, key: u64) -> bool {
        self.failed.contains(&key)
    }

    /// How many textures' levels are being read.
    pub(super) fn waiting(&self) -> usize {
        self.jobs.waiting()
    }

    /// Forgets what was read for textures `held` says are gone.
    fn retain(&mut self, held: impl Fn(u64) -> bool) {
        self.read.retain(|key, _| held(*key));
        self.failed.retain(|key| held(*key));
    }
}

/// A surface texture as the budget sees it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Budgeted {
    pub(super) last_drawn: u64,
    /// Its size before the budget left any levels out (`GpuTexture::base`).
    pub(super) base: (u32, u32, u32),
    pub(super) texels: Texels,
    /// Levels left out whatever the budget: those no view reads.
    pub(super) unneeded: u32,
}

/// How many of each texture's largest levels to leave out so that `fixed`
/// bytes (textures the budget doesn't shrink) and theirs fit in `budget`.
/// The least recently drawn lose levels first and, among those drawn as
/// recently, the largest. Each keeps its smallest level, so everything may
/// still not fit.
pub(super) fn levels_to_drop(textures: &[Budgeted], fixed: u64, budget: u64) -> Vec<u32> {
    let mut dropped: Vec<u32> = textures.iter().map(|texture| texture.unneeded).collect();
    let mut total = fixed
        + textures
            .iter()
            .map(|texture| texture_bytes(texture.texels, texture.base, texture.unneeded))
            .sum::<u64>();
    // A max-heap: the oldest first (so `Reverse`), then the most bytes.
    let mut next: BinaryHeap<(Reverse<u64>, u64, usize)> = textures
        .iter()
        .enumerate()
        .filter(|(_, texture)| texture.texels.max_dropped(texture.base) > texture.unneeded)
        .map(|(index, texture)| {
            let bytes = texture_bytes(texture.texels, texture.base, texture.unneeded);
            (Reverse(texture.last_drawn), bytes, index)
        })
        .collect();
    while total > budget
        && let Some((age, bytes, index)) = next.pop()
    {
        dropped[index] += 1;
        let Budgeted { base, texels, .. } = textures[index];
        let smaller = texture_bytes(texels, base, dropped[index]);
        total -= bytes - smaller;
        if dropped[index] < texels.max_dropped(base) {
            next.push((age, smaller, index));
        }
    }
    dropped
}

impl ScenePipeline {
    /// The bytes textures would take with no level left out for the budget
    /// (only those no view reads): what's held, plus what the shrunk ones
    /// lack.
    pub(super) fn texture_bytes_wanted(&self) -> u64 {
        let lacking: u64 = self
            .textures
            .iter()
            .filter_map(|(key, cached)| Some((key, cached.gpu.as_ref()?)))
            .filter(|(_, gpu)| gpu.dropped > 0)
            .map(|(key, gpu)| {
                let unneeded = self.texture_needs.applied(*key).min(gpu.dropped);
                texture_bytes(gpu.texels, gpu.base, unneeded).saturating_sub(gpu.bytes.bytes())
            })
            .sum();
        self.texture_bytes.total() + lacking
    }

    /// How many surface textures are held without the levels no view
    /// reads, and those levels' bytes.
    pub(super) fn textures_at_need(&self) -> (u32, u64) {
        self.textures
            .iter()
            .filter_map(|(key, cached)| Some((key, cached.gpu.as_ref()?)))
            .map(|(key, gpu)| (self.texture_needs.applied(*key).min(gpu.dropped), gpu))
            .filter(|(unneeded, _)| *unneeded > 0)
            .fold((0, 0), |(count, bytes), (unneeded, gpu)| {
                let whole = texture_bytes(gpu.texels, gpu.base, 0);
                let at_need = texture_bytes(gpu.texels, gpu.base, unneeded);
                (count + 1, bytes + whole.saturating_sub(at_need))
            })
    }

    /// Shrinks or restores the surface textures to fit the texture budget,
    /// and returns the keys of those it replaced (so the materials and
    /// sprite bindings holding the old ones are remade). Call after this
    /// frame's textures are noted: shrinking copies the smaller levels on
    /// the GPU, but restoring uploads the texture again, so only those
    /// drawn in `list` are restored.
    pub(super) fn fit_texture_budget(&mut self, list: &DrawList) -> HashSet<u64> {
        let budget = self.graphics.texture_budget;
        let view = self.need_view(list);
        self.texture_needs.update(list, &view);
        let held = &self.textures;
        self.texture_needs
            .retain(|key| held.get(&key).is_some_and(|cached| cached.gpu.is_some()));
        self.level_reads
            .retain(|key| held.get(&key).is_some_and(|cached| cached.gpu.is_some()));
        // Exact textures (data, not pictures) are never shrunk: their
        // bytes are fixed.
        let keys: Vec<u64> = self
            .textures
            .iter()
            .filter(|(key, cached)| cached.gpu.is_some() && !self.exact_textures.contains(key))
            .map(|(key, _)| *key)
            .collect();
        let frame = self.frame;
        let unneeded: Vec<u32> = keys
            .iter()
            .map(|key| {
                let gpu = self.textures[key].gpu.as_ref().expect("filtered");
                self.texture_needs
                    .levels(*key, (gpu.base, gpu.texels), frame)
            })
            .collect();
        let gpu = |key: &u64| self.textures[key].gpu.as_ref().expect("filtered");
        let textures: Vec<Budgeted> = keys
            .iter()
            .zip(&unneeded)
            .map(|(key, &unneeded)| Budgeted {
                last_drawn: self.textures[key].last_drawn,
                base: gpu(key).base,
                texels: gpu(key).texels,
                unneeded,
            })
            .collect();
        let at_need = |texture: &Budgeted| texture.unneeded == 0;
        let shrunk = keys.iter().any(|key| gpu(key).dropped > 0);
        if self.texture_bytes.total() <= budget && !shrunk && textures.iter().all(at_need) {
            return HashSet::new();
        }
        let held: u64 = keys.iter().map(|key| gpu(key).bytes.bytes()).sum();
        let fixed = self.texture_bytes.total().saturating_sub(held);
        let targets = levels_to_drop(&textures, fixed, budget);

        let mut changed = HashSet::new();
        let mut restore = HashMap::new();
        let mut encoder = None;
        for (key, target) in keys.into_iter().zip(targets) {
            let cached = self.textures.get_mut(&key).expect("listed above");
            let gpu = cached.gpu.as_mut().expect("filtered");
            if target > gpu.dropped {
                let encoder = encoder.get_or_insert_with(|| {
                    self.device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("texture budget"),
                        })
                });
                let smaller = shrink_texture(
                    &self.device,
                    encoder,
                    &self.texture_bytes,
                    gpu,
                    target - gpu.dropped,
                );
                *gpu = smaller;
                changed.insert(key);
            } else if target < gpu.dropped
                && cached.last_drawn == self.frame
                && !self.level_reads.failed(key)
            {
                // A texture whose file couldn't be read again stays as it
                // is (else the list would be walked for it every frame).
                restore.insert(key, target);
            }
        }
        if let Some(encoder) = encoder {
            crate::gpu_lock::submit(&self.queue, [encoder.finish()]);
        }
        // Walking the list costs about as much as a look at it, so it's
        // walked only while a texture waits to be restored: with textures
        // held at their need, nearly every frame has none.
        for source in surface_textures(list) {
            if restore.is_empty() {
                break;
            }
            let key = source.key();
            let Some(target) = restore.remove(&key) else {
                continue;
            };
            let cached = self.textures.get_mut(&key).expect("listed above");
            // Levels in the texture's file are read back first; until then
            // it stays as it is.
            let left_out = source.levels_left_out();
            let gpu = cached.gpu.as_ref().expect("restored");
            let (width, height) = source.size();
            let levels = 32 - width.max(height).max(1).leading_zeros();
            let first = levels.saturating_sub(gpu.base.2) + target;
            let read = if first < left_out && gpu.texels != Texels::Rgba8 {
                if self.level_reads.failed(key) {
                    continue;
                }
                match self.level_reads.take(source, first) {
                    Some(read) => Some(read),
                    None => continue,
                }
            } else {
                None
            };
            let read = read
                .as_ref()
                .map_or((0, &[][..]), |(from, levels)| (*from, &levels[..]));
            // Freed first, so the old and new copies are never both held.
            cached.gpu = None;
            cached.gpu = upload_texture(
                &self.device,
                &self.queue,
                &self.texture_bytes,
                source.as_ref(),
                (
                    self.graphics.texture_quality.skipped_levels(),
                    self.capabilities.max_texture_size,
                ),
                target,
                Some(read),
            );
            changed.insert(key);
        }
        changed
    }
}

/// The textures `list` draws on surfaces (its items' and its groups'),
/// sprites and decals: those the texture quality sizes and the budget can
/// shrink.
fn surface_textures(list: &DrawList) -> impl Iterator<Item = &Arc<dyn TextureSource>> {
    let chunked = list.chunks.iter().flat_map(|chunk| chunk.items.iter());
    let items = list
        .items
        .iter()
        .chain(chunked)
        .flat_map(|item| material_textures(item).into_iter().flatten());
    let decals = list
        .decals
        .iter()
        .filter_map(|decal| decal.texture.as_ref());
    let emitters = list
        .particle_emitters
        .iter()
        .filter_map(|emitter| emitter.look.texture.as_ref());
    let sprites = list
        .sprites
        .iter()
        .filter_map(|sprite| sprite.texture.as_ref());
    items.chain(sprites).chain(decals).chain(emitters)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    /// A 1024² texture with all 11 levels: about 5.3 MiB.
    fn big(last_drawn: u64) -> Budgeted {
        Budgeted {
            last_drawn,
            base: (1024, 1024, 11),
            texels: Texels::Rgba8,
            unneeded: 0,
        }
    }

    fn total(textures: &[Budgeted], dropped: &[u32]) -> u64 {
        textures
            .iter()
            .zip(dropped)
            .map(|(texture, &dropped)| texture_bytes(texture.texels, texture.base, dropped))
            .sum()
    }

    #[test]
    fn nothing_is_dropped_within_the_budget() {
        let textures = [big(5), big(5)];
        assert_eq!(levels_to_drop(&textures, 0, 11 * MIB), [0, 0]);
    }

    #[test]
    fn the_least_recently_drawn_lose_levels_first() {
        // Two drawn this frame, one 10 frames ago: only the old one shrinks
        // while that's enough.
        let textures = [big(10), big(0), big(10)];
        let budget = 2 * texture_bytes(Texels::Rgba8, big(0).base, 0) + 2 * MIB;
        let dropped = levels_to_drop(&textures, 0, budget);
        assert_eq!(dropped, [0, 1, 0]);
        assert!(total(&textures, &dropped) <= budget);
    }

    #[test]
    fn textures_drawn_as_recently_shrink_the_largest_first_and_fit() {
        let small = Budgeted {
            last_drawn: 3,
            base: (256, 256, 9),
            texels: Texels::Rgba8,
            unneeded: 0,
        };
        let textures = [big(3), small, big(3), big(3)];
        let budget = 4 * MIB;
        let dropped = levels_to_drop(&textures, 0, budget);
        assert!(total(&textures, &dropped) <= budget);
        assert_eq!(dropped[1], 0, "the small one is left alone: {dropped:?}");
        // Bytes the budget can't shrink leave less room for the rest.
        let dropped = levels_to_drop(&textures, 3 * MIB, budget);
        assert!(total(&textures, &dropped) + 3 * MIB <= budget);
    }

    #[test]
    fn levels_no_view_reads_go_whatever_the_budget() {
        let unread = Budgeted {
            unneeded: 3,
            ..big(5)
        };
        let textures = [unread, big(5)];
        assert_eq!(levels_to_drop(&textures, 0, u64::MAX), [3, 0]);
        // Past the budget, the rest goes from there.
        let budget = total(&textures, &[3, 0]) - MIB;
        let dropped = levels_to_drop(&textures, 0, budget);
        assert!(
            dropped[0] >= 3 && total(&textures, &dropped) <= budget,
            "{dropped:?}"
        );
    }

    #[test]
    fn each_texture_keeps_its_smallest_level() {
        let textures = [big(0), big(1)];
        assert_eq!(levels_to_drop(&textures, 10 * MIB, MIB), [10, 10]);
        assert_eq!(
            texture_bytes(Texels::Rgba8, big(0).base, 10),
            4,
            "one pixel each"
        );
    }

    #[test]
    fn a_bc7_texture_keeps_whole_blocks_and_takes_a_quarter() {
        let cooked = Budgeted {
            texels: Texels::Bc7,
            ..big(0)
        };
        // 1024 down to 4 wide: 8 levels can go, leaving 4×4, 2×2 and 1×1.
        assert_eq!(levels_to_drop(&[cooked], 0, 0), [8]);
        // A byte a pixel, but the 2×2 and 1×1 levels take a whole block.
        assert_eq!(
            texture_bytes(Texels::Bc7, cooked.base, 0) * 4,
            texture_bytes(Texels::Rgba8, cooked.base, 0) - (16 + 4) + 4 * (16 + 16),
        );
        assert_eq!(texture_bytes(Texels::Bc7, cooked.base, 8), 3 * 16);
    }
}
