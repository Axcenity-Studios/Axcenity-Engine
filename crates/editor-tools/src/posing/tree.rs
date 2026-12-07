//! The bone tree in the drawer: named bones, folding and their rows.

use std::collections::HashSet;

use super::regions::{Region, body_order, regions};
use super::*;

/// The rig's named bones in order, parents first, each with its depth
/// (unnamed bones are left out and don't count).
pub fn bone_rows(rig: &Rig) -> Vec<(usize, usize)> {
    let mut depths: Vec<Option<usize>> = Vec::with_capacity(rig.bones.len());
    let mut rows = Vec::new();
    for (index, bone) in rig.bones.iter().enumerate() {
        // The depth of the nearest named bone above, if any.
        let mut above = bone.parent;
        let mut parent_depth = None;
        while let Some(parent) = above {
            if let Some(depth) = depths[parent] {
                parent_depth = Some(depth);
                break;
            }
            above = rig.bones[parent].parent;
        }
        if bone.name.is_empty() {
            depths.push(None);
            continue;
        }
        let depth = parent_depth.map_or(0, |depth| depth + 1);
        depths.push(Some(depth));
        rows.push((index, depth));
    }
    rows
}

/// How many levels of a bone tree show when it's first seen.
pub(super) const OPEN_LEVELS: usize = 3;
/// The width of a bone row's ▸/▾, so leaves line up with branches.
const FOLD_WIDTH: f32 = 16.0;

/// Which bones are folded in each model's bone tree (by `MeshId`), kept
/// while the editor runs. A tree first opens with [`OPEN_LEVELS`] levels
/// showing.
#[derive(Default)]
pub struct Folds {
    models: HashMap<String, HashSet<usize>>,
    /// Show a humanoid's bones as the rig's tree instead of by region.
    as_tree: bool,
    /// The regions unfolded in each model's grouped list (all folded to
    /// begin with).
    open: HashMap<String, HashSet<Region>>,
}

/// One shown row of a humanoid's bones grouped by region.
#[derive(Clone, Debug, PartialEq)]
pub enum RegionRow {
    /// A region's header: whether it's unfolded, its bones and how many
    /// keys they have.
    Header {
        region: Region,
        open: bool,
        bones: Vec<usize>,
        keys: usize,
    },
    /// A bone of an unfolded region.
    Bone(TreeRow),
}

/// One shown row of a bone tree.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    pub bone: usize,
    pub depth: usize,
    /// For a bone with bones under it, whether they're folded away.
    pub folded: Option<bool>,
    /// It's folded and a bone under it has keys.
    pub hidden_keys: bool,
}

/// The nearest named bone above each bone of `rig`.
pub(super) fn named_parents(rig: &Rig) -> Vec<Option<usize>> {
    rig.bones
        .iter()
        .map(|bone| {
            let mut above = bone.parent;
            while let Some(parent) = above {
                if !rig.bones[parent].name.is_empty() {
                    return Some(parent);
                }
                above = rig.bones[parent].parent;
            }
            None
        })
        .collect()
}

/// The named bones of `rig` that have named bones under them.
fn branches(rig: &Rig) -> HashSet<usize> {
    let parents = named_parents(rig);
    bone_rows(rig)
        .into_iter()
        .filter_map(|(bone, _)| parents[bone])
        .collect()
}

impl Folds {
    /// `model`'s folded bones, starting with everything below
    /// [`OPEN_LEVELS`] folded.
    fn folded(&mut self, model: &str, rig: &Rig) -> &mut HashSet<usize> {
        self.models.entry(model.to_owned()).or_insert_with(|| {
            let branches = branches(rig);
            bone_rows(rig)
                .into_iter()
                .filter(|(bone, depth)| *depth + 1 >= OPEN_LEVELS && branches.contains(bone))
                .map(|(bone, _)| bone)
                .collect()
        })
    }

    /// The rows of `model`'s tree that show, parents first. `keys` is each
    /// bone's key count, for the dot on a folded bone.
    pub fn rows(&mut self, model: &str, rig: &Rig, keys: &[usize]) -> Vec<TreeRow> {
        let folded = self.folded(model, rig).clone();
        let parents = named_parents(rig);
        let rows = bone_rows(rig);
        let branches = branches(rig);
        // Keys at or under each bone, children before parents.
        let mut under = vec![0; rig.bones.len()];
        for &(bone, _) in rows.iter().rev() {
            under[bone] += keys.get(bone).copied().unwrap_or(0);
            if let Some(parent) = parents[bone] {
                under[parent] += under[bone];
            }
        }
        let mut hidden = vec![false; rig.bones.len()];
        let mut shown = Vec::new();
        for (bone, depth) in rows {
            hidden[bone] = parents[bone].is_some_and(|p| hidden[p] || folded.contains(&p));
            if hidden[bone] {
                continue;
            }
            let fold = branches.contains(&bone).then(|| folded.contains(&bone));
            let own = keys.get(bone).copied().unwrap_or(0);
            shown.push(TreeRow {
                bone,
                depth,
                folded: fold,
                hidden_keys: fold == Some(true) && under[bone] > own,
            });
        }
        shown
    }

    /// `model`'s bones grouped by body region, or `None` when they show as
    /// a tree (the rig isn't a humanoid, or the tree was picked). `keys` is
    /// each bone's key count.
    pub fn region_rows(
        &mut self,
        model: &str,
        rig: &Rig,
        keys: &[usize],
    ) -> Option<Vec<RegionRow>> {
        if self.as_tree {
            return None;
        }
        let regions = regions(rig)?;
        let order = body_order(rig);
        let open = self.open.entry(model.to_owned()).or_default();
        let mut rows = Vec::new();
        for region in Region::ALL {
            let mut bones: Vec<usize> = (0..rig.bones.len())
                .filter(|&bone| regions[bone] == Some(region))
                .collect();
            bones.sort_by_key(|&bone| order[bone]);
            if bones.is_empty() {
                continue;
            }
            let shown = open.contains(&region);
            rows.push(RegionRow::Header {
                region,
                open: shown,
                keys: bones
                    .iter()
                    .map(|&b| keys.get(b).copied().unwrap_or(0))
                    .sum(),
                bones: bones.clone(),
            });
            if shown {
                rows.extend(bones.into_iter().map(|bone| {
                    RegionRow::Bone(TreeRow {
                        bone,
                        depth: 1,
                        folded: None,
                        hidden_keys: false,
                    })
                }));
            }
        }
        Some(rows)
    }

    /// The drawer's rows of `model`'s bones: grouped by region for a
    /// humanoid (unless the tree was picked), or else the tree.
    pub fn drawer_rows(&mut self, model: &str, rig: &Rig, keys: &[usize]) -> Vec<RegionRow> {
        self.region_rows(model, rig, keys).unwrap_or_else(|| {
            self.rows(model, rig, keys)
                .into_iter()
                .map(RegionRow::Bone)
                .collect()
        })
    }

    /// Folds or unfolds `region` in `model`'s grouped list.
    pub fn toggle_region(&mut self, model: &str, region: Region) {
        let open = self.open.entry(model.to_owned()).or_default();
        if !open.remove(&region) {
            open.insert(region);
        }
    }

    /// Unfolds `region` in `model`'s grouped list.
    pub fn open_region(&mut self, model: &str, region: Region) {
        self.open
            .entry(model.to_owned())
            .or_default()
            .insert(region);
    }

    /// Folds or unfolds `bone` in `model`'s tree.
    pub fn toggle(&mut self, model: &str, rig: &Rig, bone: usize) {
        let folded = self.folded(model, rig);
        if !folded.remove(&bone) {
            folded.insert(bone);
        }
    }

    /// Folds every bone, leaving only the roots showing.
    pub fn collapse_all(&mut self, model: &str, rig: &Rig) {
        *self.folded(model, rig) = branches(rig);
    }

    pub fn expand_all(&mut self, model: &str, rig: &Rig) {
        self.folded(model, rig).clear();
    }

    /// By region / Tree (for a humanoid), then Collapse all and Expand
    /// all, for the drawer's header.
    pub fn buttons(&mut self, ui: &mut egui::Ui, model: &str, rig: &Rig) {
        if regions(rig).is_some() {
            let (icon, hover) = if self.as_tree {
                (
                    icons::TREE_STRUCTURE,
                    "Showing the rig's tree: show the bones by body region",
                )
            } else {
                (
                    icons::PERSON,
                    "Showing the bones by body region: show the rig's tree",
                )
            };
            if ui.small_button(icon).on_hover_text(hover).clicked() {
                self.as_tree = !self.as_tree;
            }
            if !self.as_tree {
                return;
            }
        }
        if ui
            .small_button(icons::ARROWS_IN_LINE_VERTICAL)
            .on_hover_text("Collapse all")
            .clicked()
        {
            self.collapse_all(model, rig);
        }
        if ui
            .small_button(icons::ARROWS_OUT_LINE_VERTICAL)
            .on_hover_text("Expand all")
            .clicked()
        {
            self.expand_all(model, rig);
        }
    }
}

/// A ▸ (folded) or ▾ (open) that flips `folded` when clicked, or the room
/// for one when there's nothing to fold (`None`). Returns true if clicked.
pub fn fold_toggle(ui: &mut egui::Ui, folded: Option<bool>) -> bool {
    let Some(folded) = folded else {
        ui.add_space(FOLD_WIDTH);
        return false;
    };
    let icon = if folded {
        icons::CARET_RIGHT
    } else {
        icons::CARET_DOWN
    };
    ui.add_sized(
        [FOLD_WIDTH, ui.spacing().interact_size.y],
        egui::Button::new(icon).frame(false),
    )
    .on_hover_text(if folded { "Unfold" } else { "Fold" })
    .clicked()
}

/// One bone in the drawer: indented by its depth, with ▸/▾ if it has bones
/// under it, 🔒 if `locked`, `keys` (its key count) if it has any, and a
/// dot when it's folded over keys. Clicking an unlocked bone selects it.
/// Returns the row's response, and whether its ▸/▾ was clicked.
pub fn bone_row(
    ui: &mut egui::Ui,
    name: &str,
    row: &TreeRow,
    selected: bool,
    locked: bool,
    keys: usize,
) -> (egui::Response, bool) {
    ui.horizontal(|ui| {
        ui.add_space((row.depth as f32 * 8.0).min(64.0));
        let toggled = fold_toggle(ui, row.folded);
        let mut text = if locked {
            format!("{} {name}", icons::LOCK)
        } else {
            format!("{} {name}", icons::BONE)
        };
        if keys > 0 {
            text.push_str(&format!("  {} {keys}", icons::KEY));
        }
        if row.hidden_keys {
            text.push_str("  •");
        }
        let button = ui.add_enabled(!locked, egui::Button::selectable(selected, text).truncate());
        let button = if locked {
            button.on_disabled_hover_text(format!(
                "{name} is moved by the take, so it can't be keyed. Convert to keys (⋯) to edit it."
            ))
        } else if row.hidden_keys {
            button.on_hover_text(format!("{name}: a bone folded under it has keys"))
        } else {
            button.on_hover_text(format!("{name}: select it to turn it in the preview"))
        };
        (button, toggled)
    })
    .inner
}

/// A body region's header in the drawer: ▸/▾, its name, how many bones and
/// keys, highlighted when all its bones are selected. Clicking the name
/// selects its bones. Returns the name's response, and whether ▸/▾ was
/// clicked.
pub fn region_header(
    ui: &mut egui::Ui,
    region: Region,
    open: bool,
    bones: usize,
    keys: usize,
    selected: bool,
) -> (egui::Response, bool) {
    ui.horizontal(|ui| {
        let toggled = fold_toggle(ui, Some(!open));
        let mut text = format!("{}  ({bones})", region.label());
        if keys > 0 {
            text.push_str(&format!("  {} {keys}", icons::KEY));
        }
        let button = ui
            .add(egui::Button::selectable(selected, egui::RichText::new(text).strong()).truncate())
            .on_hover_text(format!(
                "Select the {} bones: turning one turns them all. Shift-click adds them.",
                region.label().to_lowercase()
            ));
        (button, toggled)
    })
    .inner
}

/// Which way [`step_from`] goes through a bone tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoneStep {
    /// The named bone above.
    Parent,
    /// The first named bone under it.
    Child,
    /// The bone before it under the same parent (round to the last).
    Previous,
    /// The bone after it under the same parent (round to the first).
    Next,
}

/// The bone one `step` from `bone` in `rig`'s tree of named bones, among
/// those `posable` says can be picked; `None` when there's none that way.
pub fn step_from(
    rig: &Rig,
    bone: usize,
    step: BoneStep,
    posable: impl Fn(usize) -> bool,
) -> Option<usize> {
    let parents = named_parents(rig);
    let named = bone_rows(rig);
    match step {
        BoneStep::Parent => {
            let mut above = parents.get(bone).copied().flatten();
            while let Some(parent) = above {
                if posable(parent) {
                    return Some(parent);
                }
                above = parents[parent];
            }
            None
        }
        BoneStep::Child => named
            .iter()
            .map(|&(b, _)| b)
            .find(|&b| parents[b] == Some(bone) && posable(b)),
        BoneStep::Previous | BoneStep::Next => {
            let parent = parents.get(bone).copied().flatten();
            let siblings: Vec<usize> = named
                .iter()
                .map(|&(b, _)| b)
                .filter(|&b| parents[b] == parent && (b == bone || posable(b)))
                .collect();
            let at = siblings.iter().position(|&b| b == bone)?;
            let count = siblings.len();
            let to = match step {
                BoneStep::Next => (at + 1) % count,
                _ => (at + count - 1) % count,
            };
            (siblings[to] != bone).then_some(siblings[to])
        }
    }
}

/// The selected bone's place in the tree, for the inspector: each named
/// bone above it (click one to pick it), its own name, and a menu of the
/// bones under it. Returns a bone that was clicked.
pub fn bone_path(
    ui: &mut egui::Ui,
    rig: &Rig,
    bone: usize,
    posable: impl Fn(usize) -> bool,
) -> Option<usize> {
    let parents = named_parents(rig);
    let mut above = Vec::new();
    let mut at = parents.get(bone).copied().flatten();
    while let Some(parent) = at {
        above.push(parent);
        at = parents[parent];
    }
    above.reverse();
    let children: Vec<usize> = bone_rows(rig)
        .into_iter()
        .map(|(b, _)| b)
        .filter(|&b| parents[b] == Some(bone) && posable(b))
        .collect();
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // A long chain (a fingertip's) shows its last few, after "…".
        const SHOWN: usize = 4;
        if above.len() > SHOWN {
            ui.weak("…");
            ui.weak(icons::CARET_RIGHT);
        }
        for &parent in above.iter().skip(above.len().saturating_sub(SHOWN)) {
            let name = &rig.bones[parent].name;
            let button = ui.add_enabled(posable(parent), egui::Button::new(name).small());
            if button.on_hover_text(format!("Pick {name}")).clicked() {
                picked = Some(parent);
            }
            ui.weak(icons::CARET_RIGHT);
        }
        ui.label(egui::RichText::new(&rig.bones[bone].name).strong());
        if !children.is_empty() {
            ui.weak(icons::CARET_RIGHT);
            let text = match children.as_slice() {
                [only] => rig.bones[*only].name.clone(),
                many => format!("{} bones", many.len()),
            };
            ui.menu_button(text, |ui| {
                for &child in &children {
                    if ui.button(&rig.bones[child].name).clicked() {
                        picked = Some(child);
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("The bones under it: pick one");
        }
    });
    picked
}
