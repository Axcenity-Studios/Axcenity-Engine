//! The right column folded to a strip of tabs (layout A, Paul 2026-12-29:
//! "Explorer + Properties column collapsible to a tab strip"; coordinator:
//! off by default, a tab slides its panel out over the Scene and back when
//! done, and selecting something never opens it).
//!
//! Folding takes the column's tabs out of the dock, keeping the dock as it
//! was, and lists them in [`Folded::panes`]; the editor draws them as a
//! strip down the right (`app/fold.rs`). They still count as open
//! ([`Layout::is_open`]), so nothing opens a second copy beside them.
//! Unfolding puts the dock back as it was, less the tabs closed since and
//! plus the ones opened since.

use egui_dock::{DockState, NodeIndex};
use serde::{Deserialize, Serialize};

use super::{Layout, Pane};

/// The folded column.
#[derive(Clone, Serialize, Deserialize)]
pub struct Folded {
    /// The dock as it was when the column was folded.
    pub before: DockState<Pane>,
    /// The column's tabs, top to bottom, as the strip shows them.
    pub panes: Vec<Pane>,
}

/// Whether `node` is `top` or under it in the tree (egui_dock numbers a
/// node's children `2n + 1` and `2n + 2`).
fn under(mut node: NodeIndex, top: NodeIndex) -> bool {
    loop {
        if node == top {
            return true;
        }
        match node.parent() {
            Some(parent) if parent.0 >= top.0 => node = parent,
            _ => return false,
        }
    }
}

/// The tabs of the column right of the documents (the Scene) in `dock`'s
/// main window, top to bottom: the split nearest the Scene with it on the
/// left gives the column on its right. Empty when nothing is right of it.
pub fn right_column(dock: &DockState<Pane>) -> Vec<Pane> {
    let tree = dock.main_surface();
    let scene = [Pane::Scene, Pane::Welcome]
        .iter()
        .find_map(|pane| tree.find_tab(pane))
        .or_else(|| tree.find_tab_from(|pane| pane.is_document()))
        .map(|(node, _)| node);
    let Some(mut node) = scene else {
        return Vec::new();
    };
    let column = loop {
        let Some(parent) = node.parent() else {
            return Vec::new();
        };
        if tree[parent].is_horizontal() && node == parent.left() {
            break parent.right();
        }
        node = parent;
    };
    dock.iter_leaves()
        .filter(|(path, _)| path.surface.is_main() && under(path.node, column))
        .flat_map(|(_, leaf)| leaf.tabs.iter().copied())
        .filter(|pane| !pane.is_document())
        .collect()
}

impl Layout {
    /// Whether the right column is folded to a strip.
    pub fn is_folded(&self) -> bool {
        self.folded.is_some()
    }

    /// The folded column's tabs, as the strip shows them.
    pub fn folded_panes(&self) -> &[Pane] {
        self.folded.as_ref().map_or(&[], |folded| &folded.panes)
    }

    /// Whether `pane` is one of the folded column's tabs.
    pub fn is_folded_pane(&self, pane: Pane) -> bool {
        self.folded_panes().contains(&pane)
    }

    /// The folded tab slid out over the Scene, if one is.
    pub fn slid(&self) -> Option<Pane> {
        self.slid
    }

    /// Slides `pane` out (one of the folded tabs), or puts it back.
    pub fn slide(&mut self, pane: Option<Pane>) {
        self.slid = pane.filter(|&pane| self.is_folded_pane(pane));
    }

    /// Folds the right column to a strip. Returns false when there's no
    /// column right of the Scene, or it's folded already.
    pub fn fold(&mut self) -> bool {
        if self.dock_borrowed {
            self.pending_fold = Some(true);
            return false;
        }
        if self.folded.is_some() {
            return false;
        }
        let panes = right_column(&self.dock);
        if panes.is_empty() {
            return false;
        }
        self.remember_homes();
        let before = self.dock.clone();
        self.dock.retain_tabs(|pane| !panes.contains(pane));
        self.folded = Some(Folded { before, panes });
        self.slid = None;
        true
    }

    /// Puts the right column back as it was before it folded.
    pub fn unfold(&mut self) {
        if self.dock_borrowed {
            self.pending_fold = Some(false);
            return;
        }
        let Some(folded) = self.folded.take() else {
            return;
        };
        self.slid = None;
        let live: Vec<Pane> = self.dock.iter_all_tabs().map(|(_, pane)| *pane).collect();
        let mut dock = folded.before;
        // Closed while folded: gone. A Welcome page and the Scene stand in
        // for each other (`close_scene`).
        dock.retain_tabs(|pane| {
            folded.panes.contains(pane)
                || live.contains(pane)
                || (matches!(pane, Pane::Scene | Pane::Welcome)
                    && live
                        .iter()
                        .any(|p| matches!(p, Pane::Scene | Pane::Welcome)))
        });
        let missing: Vec<Pane> = live
            .iter()
            .copied()
            .filter(|pane| {
                dock.find_tab(pane).is_none() && !matches!(pane, Pane::Scene | Pane::Welcome)
            })
            .collect();
        if dock.find_main_surface_tab(&Pane::Scene).is_none()
            && dock.find_main_surface_tab(&Pane::Welcome).is_none()
        {
            // Nothing to put the documents beside: keep the dock as it is
            // and open the column's tabs where they start.
            for pane in folded.panes {
                self.open(pane);
            }
            return;
        }
        self.dock = dock;
        // Opened while folded: where they start.
        for pane in missing {
            self.open(pane);
        }
    }

    /// Folds or unfolds the right column.
    pub fn toggle_fold(&mut self) {
        if self.is_folded() {
            self.unfold();
        } else {
            self.fold();
        }
    }

    /// A pane shown while the column is folded: one of its tabs slides out,
    /// and one that would open beside Properties or the Explorer joins the
    /// strip and slides out. Returns whether it did.
    pub(super) fn open_folded(&mut self, pane: Pane) -> bool {
        let Some(folded) = self.folded.as_mut() else {
            return false;
        };
        if !folded.panes.contains(&pane) {
            let in_dock = self.dock.find_tab(&pane).is_some()
                || self.windows.iter().any(|window| window.holds(pane));
            let beside = matches!(
                super::neighbor_of(pane),
                Some(Pane::Properties | Pane::Explorer)
            );
            if in_dock || !beside {
                return false;
            }
            folded.panes.push(pane);
        }
        self.slid = Some(pane);
        true
    }

    /// Closes a folded tab: off the strip.
    pub(super) fn close_folded(&mut self, pane: Pane) -> bool {
        let Some(folded) = self.folded.as_mut() else {
            return false;
        };
        let before = folded.panes.len();
        folded.panes.retain(|&p| p != pane);
        if self.slid == Some(pane) {
            self.slid = None;
        }
        before != folded.panes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_takes_the_right_column_out_and_unfolding_puts_it_back() {
        let mut layout = Layout::default();
        assert_eq!(
            right_column(&layout.dock),
            [Pane::Explorer, Pane::Properties]
        );
        // The tree as it was (which panel had the focus aside).
        let dock = |layout: &Layout| {
            let mut json = serde_json::to_value(&layout.dock).unwrap();
            json["surfaces"][0]["Main"]["focused_node"] = serde_json::Value::Null;
            json.to_string()
        };
        let before = dock(&layout);
        assert!(layout.fold());
        assert!(layout.is_folded());
        assert!(layout.dock.find_tab(&Pane::Explorer).is_none());
        // Still open, so nothing opens a second one.
        assert!(layout.is_open(Pane::Properties));
        assert!(!layout.fold(), "folded already");

        // A tab of the strip slides out; one that would go beside
        // Properties joins the strip.
        layout.open(Pane::Properties);
        assert_eq!(layout.slid(), Some(Pane::Properties));
        layout.open(Pane::Roads);
        assert_eq!(
            layout.folded_panes(),
            [Pane::Explorer, Pane::Properties, Pane::Roads]
        );
        assert_eq!(layout.slid(), Some(Pane::Roads));
        assert!(layout.dock.find_tab(&Pane::Roads).is_none());
        // A panel that goes elsewhere opens as ever.
        layout.open(Pane::Console);
        assert!(layout.dock.find_tab(&Pane::Console).is_some());
        // Closed from the strip.
        layout.toggle(Pane::Roads);
        assert!(!layout.is_open(Pane::Roads));
        assert_eq!(layout.slid(), None);

        layout.unfold();
        assert!(!layout.is_folded());
        assert!(layout.dock.find_tab(&Pane::Explorer).is_some());
        assert!(layout.dock.find_tab(&Pane::Properties).is_some());
        assert!(layout.dock.find_tab(&Pane::Console).is_some(), "kept");
        layout.toggle(Pane::Console);
        assert_eq!(dock(&layout), before, "the column as it was");
    }

    #[test]
    fn a_folded_column_is_saved_and_comes_back_folded() {
        let mut layout = Layout::default();
        assert!(layout.fold());
        let loaded = Layout::from_text(&layout.to_text());
        assert!(loaded.is_folded());
        assert_eq!(loaded.folded_panes(), [Pane::Explorer, Pane::Properties]);
        let mut loaded = loaded;
        loaded.unfold();
        assert!(loaded.dock.find_tab(&Pane::Properties).is_some());
        // Reset Layout unfolds it.
        assert!(layout.fold() || layout.is_folded());
        layout.reset();
        assert!(!layout.is_folded());
    }

    #[test]
    fn a_layout_without_a_right_column_does_not_fold() {
        let mut layout = Layout::default();
        layout.toggle(Pane::Explorer);
        layout.toggle(Pane::Properties);
        assert!(right_column(&layout.dock).is_empty());
        assert!(!layout.fold());
    }
}
