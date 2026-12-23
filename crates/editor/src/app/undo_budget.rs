//! The undo memory budget (production readiness P3.1, audit EA03-2).
//!
//! Undo keeps copies of what each step changed: a whole world for a prefab
//! Apply or a Console command, a file's bytes for an imported package, a
//! whole model for each Model Studio step. Without a limit a long session
//! ends out of memory, losing unsaved work. So the world's history and the
//! Model Studio's, the two that keep big copies, are counted together
//! against Settings > Saving's **Undo memory** (512 MB to start): while
//! they're over it, the oldest step of the bigger one is let go, and the
//! Console says so once. The newest step of each always stays. The other
//! tabs' undo keeps small documents (tables, materials, graphs) or a
//! fixed number of steps (block scripts and Tree Studio, 100).

use super::*;

/// The editor setting's key.
pub(super) const UNDO_MEMORY_KEY: &str = "undo memory mb";
/// The undo budget it starts at, in megabytes.
pub(super) const DEFAULT_UNDO_MB: u32 = 512;
/// The choices Settings offers, in megabytes.
pub(super) const UNDO_MB_CHOICES: [u32; 5] = [256, 512, 1024, 2048, 4096];

impl EditorApp {
    /// About how many bytes the world's and the Model Studio's undo keep.
    pub(crate) fn undo_bytes(&self) -> usize {
        self.history.bytes() + self.studio_undo_bytes()
    }

    fn studio_undo_bytes(&self) -> usize {
        self.model_studio
            .doc
            .as_ref()
            .map_or(0, |doc| doc.undo_bytes())
    }

    /// The budget, in bytes.
    pub(crate) fn undo_budget(&self) -> usize {
        self.undo_memory_mb as usize * 1024 * 1024
    }

    /// Lets go of the oldest undo steps while undo keeps more than the
    /// budget (see the module docs). Called every frame. Returns how many
    /// steps went.
    pub(crate) fn keep_undo_in_budget(&mut self) -> usize {
        let budget = self.undo_budget();
        let mut dropped = 0;
        loop {
            let (world, studio) = (self.history.bytes(), self.studio_undo_bytes());
            if world + studio <= budget {
                break;
            }
            // The bigger one first; the other if it has only its newest.
            let order = if world >= studio {
                [true, false]
            } else {
                [false, true]
            };
            let went = order.into_iter().any(|world| {
                if world {
                    self.history.drop_oldest(&mut self.world)
                } else {
                    self.model_studio
                        .doc
                        .as_mut()
                        .is_some_and(|doc| doc.drop_oldest_step())
                }
            });
            if !went {
                break;
            }
            dropped += 1;
        }
        if dropped > 0 && !self.undo_budget_said {
            self.undo_budget_said = true;
            self.output.warning(format!(
                "Undo keeps at most {} MB, so the oldest steps can no longer be undone. \
                 Settings > Saving > Undo memory sets the limit.",
                self.undo_memory_mb
            ));
        }
        dropped
    }
}
