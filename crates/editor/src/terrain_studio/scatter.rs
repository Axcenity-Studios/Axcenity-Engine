//! The Scatter section (procedural worlds PW1): the terrain's ScatterRules,
//! which place plants and props over the ground by themselves and follow
//! it as it's sculpted. Rules are added from presets, edited here or in
//! Properties, and baked into painted foliage (`docs/terrain.md`).

use super::grass::FOREST_GRASS;
use super::*;
use axcenity_core::Vector2;
use axcenity_locale::{tr, tr_args};

/// A ScatterRule to start from. Heights are fractions of the terrain's
/// height range, so they suit any size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulePreset {
    pub name: &'static str,
    /// The rule's `Models`; empty for one you fill from Assets.
    pub models: &'static str,
    pub spacing: f64,
    /// For trees: about how many units across their crowns were, on
    /// average, when `spacing` was set for them (0 for anything else). A
    /// rule made from it is spaced in proportion to the crowns of the
    /// trees it names as they are now (`spacing_for`), so a species grown
    /// bigger is planted farther apart.
    pub crown: f64,
    pub density: f64,
    /// Degrees: only steeper ground than this (cliff pieces).
    pub min_slope: f64,
    pub max_slope: f64,
    /// Below this fraction of the height range (the tree line), if any.
    pub below: Option<f64>,
    pub avoid: f64,
    pub clumping: f64,
    pub clump_size: f64,
    /// 0 to 1: how far each spot strays from an even grid (`Randomness`).
    pub randomness: f64,
    pub scale: (f32, f32),
    pub collide: bool,
    pub seed: f64,
    /// 0 to 1: how far what it places leans with the slope.
    pub lean: f64,
    /// Units it sinks into the ground.
    pub sink: f64,
    /// Whether it may stand under water (`Underwater`).
    pub underwater: bool,
    /// Whether it floats on water, and only there (`Floats`).
    pub floats: bool,
    /// Units from a water's edge it keeps within (`ShoreWidth`), 0 for
    /// anywhere.
    pub shore: f64,
    /// Units round what the rules before it placed that it keeps within
    /// (`GatherRadius`), 0 for anywhere.
    pub gather: f64,
    /// The rule before it (by name) `avoid` keeps clear of (`AvoidRule`),
    /// empty for all of them.
    pub avoid_rule: &'static str,
    /// The rule before it (by name) `gather` keeps round (`GatherRule`),
    /// empty for all of them.
    pub gather_rule: &'static str,
}

impl RulePreset {
    /// The properties a new rule from this preset gets on a terrain
    /// `height` units tall.
    pub fn properties(&self, height: f32) -> Vec<(&'static str, Value)> {
        self.properties_spaced(height, &crate::app::built_in_crown)
    }

    /// [`properties`](Self::properties), with `crown` how many units across
    /// the crown of the model an entry of `Models` names is, if it knows.
    pub fn properties_spaced(
        &self,
        height: f32,
        crown: &dyn Fn(&str) -> Option<f32>,
    ) -> Vec<(&'static str, Value)> {
        let mut properties = vec![
            ("Models", Value::String(self.models.to_owned())),
            ("Spacing", Value::Number(self.spacing_for(crown))),
            ("Density", Value::Number(self.density)),
            ("MinSlope", Value::Number(self.min_slope)),
            ("MaxSlope", Value::Number(self.max_slope)),
            ("AvoidRadius", Value::Number(self.avoid)),
            ("Clumping", Value::Number(self.clumping)),
            ("ClumpSize", Value::Number(self.clump_size)),
            ("Randomness", Value::Number(self.randomness)),
            (
                "ScaleRange",
                Value::Vector2(Vector2::new(self.scale.0, self.scale.1)),
            ),
            ("CanCollide", Value::Bool(self.collide)),
            ("Seed", Value::Number(self.seed)),
            ("AlignToSlope", Value::Number(self.lean)),
            ("SinkDepth", Value::Number(self.sink)),
            ("Underwater", Value::Bool(self.underwater)),
            ("Floats", Value::Bool(self.floats)),
            ("ShoreWidth", Value::Number(self.shore)),
            ("GatherRadius", Value::Number(self.gather)),
        ];
        for (name, rule) in [
            ("AvoidRule", self.avoid_rule),
            ("GatherRule", self.gather_rule),
        ] {
            if !rule.is_empty() {
                properties.push((name, Value::String(rule.to_owned())));
            }
        }
        if let Some(below) = self.below {
            properties.push((
                "MaxHeight",
                Value::Number((below * f64::from(height)).round()),
            ));
        }
        properties
    }

    /// Its spacing for the trees it names, whose crowns are as many units
    /// across as `crown` says: in proportion to the average of them, as
    /// [`crown`](Self::crown) was to its spacing (from half to four times
    /// it, to the nearest half unit). Anything else keeps its spacing.
    pub fn spacing_for(&self, crown: &dyn Fn(&str) -> Option<f32>) -> f64 {
        let crowns: Vec<f64> = self
            .models
            .split(';')
            .filter_map(crown)
            .map(f64::from)
            .collect();
        if self.crown <= 0.0 || crowns.is_empty() {
            return self.spacing;
        }
        let average = crowns.iter().sum::<f64>() / crowns.len() as f64;
        let spacing = self.spacing * average / self.crown;
        (spacing.clamp(self.spacing * 0.5, self.spacing * 4.0) * 2.0).round() / 2.0
    }
}

/// Tree Studio's broadleaves, mixed: an oak, a maple or a birch at each
/// spot, at their own size, spaced for their crowns to meet rather than
/// pass through each other: 16 units apart for crowns 24 across on average
/// (as they were until the Maple grew to its real 20 m, 2026-12-29), and
/// farther in proportion as they grow (`crown`). Filling nearly
/// every spot, so each strays anywhere in its cell (Randomness 1), or the
/// grid shows as rows of trunks (showcase shoot, 2026-12-21). A species' recipe
/// and model are grown into the project's `assets/trees/` when a rule
/// names them and they aren't there (`EditorApp::write_built_in_files`).
pub const FOREST_TREES: RulePreset = RulePreset {
    name: "Forest Trees",
    models: "assets/trees/Oak.glb; assets/trees/Maple.glb; assets/trees/Birch.glb",
    spacing: 16.0,
    crown: 24.0,
    density: 0.8,
    min_slope: 0.0,
    max_slope: 30.0,
    below: Some(0.6),
    avoid: 0.0,
    clumping: 0.5,
    clump_size: 80.0,
    randomness: 1.0,
    scale: (0.7, 1.15),
    collide: true,
    seed: 11.0,
    lean: 0.0,
    sink: 0.6,
    underwater: false,
    floats: false,
    shore: 0.0,
    gather: 0.0,
    avoid_rule: "",
    gather_rule: "",
};
/// Tree Studio's conifers, a pine or a spruce at each spot (35 to 40 units
/// tall, about 20 across), for mountains and the north.
pub const CONIFERS: RulePreset = RulePreset {
    name: "Conifers",
    models: "assets/trees/Pine.glb; assets/trees/Spruce.glb",
    spacing: 13.0,
    crown: 26.0,
    seed: 17.0,
    ..FOREST_TREES
};
/// Tree Studio's Bush (about 6.5 units across), small and in drifts,
/// keeping clear of the trees.
pub const UNDERGROWTH: RulePreset = RulePreset {
    name: "Undergrowth",
    models: "assets/trees/Bush.glb",
    spacing: 7.0,
    crown: 7.0,
    density: 1.0,
    min_slope: 0.0,
    max_slope: 35.0,
    below: Some(0.65),
    avoid: 6.0,
    clumping: 0.4,
    clump_size: 48.0,
    randomness: 1.0,
    scale: (0.35, 0.75),
    collide: false,
    seed: 23.0,
    lean: 0.3,
    sink: 0.2,
    underwater: false,
    floats: false,
    shore: 0.0,
    gather: 0.0,
    avoid_rule: "",
    gather_rule: "",
};
/// Rock faces on steep ground (PW7): upright slabs leaning a little with
/// the slope and sunk into it, so slopes too steep for plants read as
/// cliffs. Beside a hole cut with the Holes tool they frame a cave mouth.
pub const CLIFF_ROCKS: RulePreset = RulePreset {
    name: "Cliff Rocks",
    models: "prop:Cliff",
    spacing: 7.0,
    crown: 0.0,
    density: 1.2,
    min_slope: 38.0,
    max_slope: 90.0,
    below: None,
    avoid: 0.0,
    clumping: 0.0,
    clump_size: 48.0,
    randomness: 0.8,
    scale: (0.8, 1.5),
    collide: true,
    seed: 61.0,
    lean: 0.35,
    sink: 2.5,
    underwater: false,
    floats: false,
    shore: 0.0,
    gather: 0.0,
    avoid_rule: "",
    gather_rule: "",
};
/// Boulders on gentle and middling slopes, in groups, leaning with them.
pub const BOULDERS: RulePreset = RulePreset {
    name: "Boulders",
    models: "prop:Rock",
    spacing: 10.0,
    crown: 0.0,
    density: 0.25,
    min_slope: 8.0,
    max_slope: 40.0,
    below: None,
    avoid: 3.0,
    clumping: 0.6,
    clump_size: 40.0,
    randomness: 1.0,
    scale: (0.6, 1.6),
    collide: true,
    seed: 67.0,
    lean: 0.8,
    sink: 0.6,
    underwater: false,
    floats: false,
    shore: 0.0,
    gather: 0.0,
    avoid_rule: "",
    gather_rule: "",
};
/// A deciduous wood's floor (`assets/plants/`, `assets/debris/`): drifts of
/// fallen oak leaves lying to the ground, cushions of moss, ferns in
/// patches, wood sorrel and oak seedlings, and the Rocks and wood
/// generator's forest sticks and stones. The plants' models are written
/// into the project when a rule names them (`write_built_in_files`).
pub const LEAF_DRIFTS: RulePreset = RulePreset {
    name: "Leaf Drifts",
    models: "assets/plants/LeafLitter.glb; assets/plants/LeafLitterWide.glb",
    spacing: 3.0,
    crown: 0.0,
    // Nearly every cell gets a drift, and they overlap: a blanket over
    // the litter texture rather than heaps with bare ground between.
    density: 9.0,
    min_slope: 0.0,
    max_slope: 40.0,
    below: None,
    avoid: 0.0,
    clumping: 0.1,
    clump_size: 20.0,
    randomness: 1.0,
    scale: (0.8, 1.3),
    collide: false,
    seed: 71.0,
    lean: 1.0,
    sink: 0.0,
    underwater: false,
    floats: false,
    shore: 0.0,
    gather: 0.0,
    avoid_rule: "",
    gather_rule: "",
};
pub const MOSS_PATCHES: RulePreset = RulePreset {
    name: "Moss Patches",
    models: "assets/plants/MossPatch.glb; assets/plants/MossPatchLarge.glb",
    spacing: 6.0,
    density: 0.8,
    clumping: 0.6,
    clump_size: 25.0,
    scale: (0.7, 1.4),
    seed: 73.0,
    ..LEAF_DRIFTS
};
pub const FERNS: RulePreset = RulePreset {
    name: "Ferns",
    models: "assets/plants/Fern.glb; assets/plants/FernSmall.glb",
    spacing: 3.5,
    density: 3.0,
    max_slope: 45.0,
    avoid: 1.5,
    clumping: 0.7,
    clump_size: 30.0,
    scale: (0.7, 1.3),
    seed: 79.0,
    lean: 0.3,
    sink: 0.1,
    ..LEAF_DRIFTS
};
/// Wood sorrel in clumps, with an oak seedling now and then (an entry
/// named twice comes up twice as often).
pub const FLOOR_PLANTS: RulePreset = RulePreset {
    name: "Wood Sorrel and Seedlings",
    models: "assets/plants/WoodSorrel.glb; assets/plants/WoodSorrel.glb; \
             assets/plants/OakSeedling.glb",
    spacing: 4.0,
    density: 1.8,
    avoid: 1.0,
    clumping: 0.8,
    clump_size: 12.0,
    scale: (0.8, 1.3),
    seed: 83.0,
    lean: 0.5,
    sink: 0.03,
    ..LEAF_DRIFTS
};
/// The Rocks and wood generator's forest pieces: sticks most often, a
/// branch, stones and pebbles, now and then a rock.
pub const FOREST_DEBRIS: RulePreset = RulePreset {
    name: "Sticks and Stones",
    // Twigs three times over: a broadleaf floor is strewn with them, the
    // sticks and branches fewer.
    models: "assets/plants/Twigs.glb; assets/plants/Twigs.glb; assets/plants/Twigs.glb; \
             assets/debris/ForestStick.glb; assets/debris/ForestStick2.glb; \
             assets/debris/ForestBranch.glb; assets/debris/ForestStone.glb; \
             assets/debris/ForestPebble.glb",
    spacing: 3.5,
    density: 3.5,
    clumping: 0.4,
    scale: (0.7, 1.3),
    seed: 97.0,
    sink: 0.02,
    ..LEAF_DRIFTS
};

/// A taiga's trees: mostly pines, whose tall, thin trunks bare below
/// their crowns the target's wide view looks between, and a spruce for
/// every three of them, further apart than Conifers so light gets down to
/// the floor (the engine shots, 2026-12-24: spruces close together, low
/// branches and all, read as one dark wall). The pines are the taiga's
/// own, with darker, greyer bark (`TaigaPine`, `built_in::TREE_VARIANTS`),
/// and so are the spruces (`TaigaSpruce`).
pub const TAIGA_TREES: RulePreset = RulePreset {
    name: "Taiga Trees",
    models: "assets/trees/TaigaPine.glb; assets/trees/TaigaPine.glb; \
             assets/trees/TaigaPine.glb; assets/trees/TaigaSpruce.glb",
    // Trunks all through the wide view, not in a few far groves with bare
    // floor between (the round 9 shots).
    spacing: 13.0,
    clumping: 0.15,
    ..CONIFERS
};
/// A taiga's young trees, 4 to 8 m tall in the gaps between the old ones:
/// mostly spruces, which grow up in a taiga's shade, leafy from the ground
/// up, so a forest of trees at their real heights isn't open under its
/// crowns like a park (the forest review, 2026-12-31). Their leaf cards in
/// the sun's shadow maps keep the forest under main's cost before the
/// trees grew to their real heights: a 105 m square of Taiga Forest casts
/// 83% of what it did near and 90% far off, the old trees alone 61%.
pub const YOUNG_TAIGA_TREES: RulePreset = RulePreset {
    name: "Young Taiga Trees",
    models: "assets/trees/TaigaPine.glb; assets/trees/TaigaSpruce.glb; \
             assets/trees/TaigaSpruce.glb; assets/trees/TaigaSpruce.glb",
    spacing: 9.0,
    density: 0.8,
    avoid: 5.0,
    avoid_rule: "Taiga Trees",
    clumping: 0.4,
    scale: (0.3, 0.55),
    seed: 29.0,
    ..TAIGA_TREES
};
/// A taiga's floor (the Taiga Forest biome, `assets/plants/`): young
/// spruces coming up between the old ones, bilberry in drifts, fallen
/// cones, and sticks and stones.
pub const SPRUCE_SAPLINGS: RulePreset = RulePreset {
    name: "Spruce Saplings",
    models: "assets/plants/SpruceSeedling.glb",
    // Many in the wide view (Paul's target, 2026-12-24; more after the
    // round 5, 7 and 8 shots), knee to waist high (0.5 to 1 m: ankle high
    // in the round 9 shots), so fewer.
    spacing: 5.0,
    density: 3.0,
    // In the gaps between the trees, old and young, where light reaches
    // the floor.
    avoid: 4.0,
    clumping: 0.35,
    clump_size: 30.0,
    scale: (1.1, 2.2),
    seed: 101.0,
    lean: 0.1,
    sink: 0.02,
    ..LEAF_DRIFTS
};
pub const BILBERRY: RulePreset = RulePreset {
    name: "Bilberry",
    models: "assets/plants/Bilberry.glb",
    spacing: 2.5,
    density: 12.0,
    avoid: 1.0,
    clumping: 0.55,
    clump_size: 25.0,
    scale: (0.7, 1.4),
    seed: 103.0,
    lean: 0.5,
    sink: 0.02,
    ..LEAF_DRIFTS
};
/// Fallen cones, thick under the trees (the engine shots, 2026-12-24,
/// showed hardly any against Paul's target).
pub const PINE_CONES: RulePreset = RulePreset {
    name: "Pine Cones",
    models: "assets/plants/PineCones.glb",
    // Spread over the whole floor, not in clusters with bare floor
    // between (the round 4 engine shots), and cone-sized from above.
    // Fewer since they're bigger and rounder (the round 5 shots: flat
    // little ovals beside the target's cones), and a third fewer again,
    // old and new ones of different sizes (the round 9 shots: too many,
    // all alike); then thicker under the crowns, as gathered round the
    // trees they were half as many as before in the round 10 shots.
    spacing: 2.0,
    density: 16.0,
    clumping: 0.25,
    clump_size: 20.0,
    scale: (0.6, 1.4),
    // Fallen from the crowns, so under them, thinning out in the gaps.
    gather: 9.0,
    gather_rule: "Taiga Trees",
    seed: 107.0,
    sink: 0.01,
    ..LEAF_DRIFTS
};
pub const TAIGA_MOSS: RulePreset = RulePreset {
    name: "Moss Carpet",
    // Long drifts thinning out into tufts at their edges, turned every
    // way, overlapping into irregular carpets (Paul's notes, 2026-12-24:
    // no round, stamped pads).
    // Mostly small, raised, pale cushions, a drift among them (the round
    // 7 shots: big drifts read as flat green stains in the wide view;
    // round 8: the olive moss read dark beside the target's pale mounds).
    models: "assets/plants/MossCushion.glb; assets/plants/MossCushion.glb; \
             assets/plants/MossDrift.glb",
    // Spread over the floor (the round 9 wide view: in a few patches).
    spacing: 3.0,
    density: 14.0,
    clumping: 0.25,
    clump_size: 16.0,
    scale: (0.5, 1.1),
    seed: 109.0,
    ..MOSS_PATCHES
};
/// Moss gathered round the foot of the trunks, where the floor stays damp
/// and shaded (the round 10 shots against Paul's target: moss lay only in
/// even patches, none at the trunks).
pub const TRUNK_MOSS: RulePreset = RulePreset {
    name: "Trunk Moss",
    models: "assets/plants/MossCushion.glb; assets/plants/MossDrift.glb",
    spacing: 1.5,
    density: 30.0,
    gather: 3.0,
    gather_rule: "Taiga Trees",
    clumping: 0.3,
    clump_size: 8.0,
    scale: (0.8, 1.5),
    seed: 211.0,
    ..TAIGA_MOSS
};
/// A pine floor's deep, loose layer of fallen needles, over the needle
/// ground texture: overlapping patches 1.4 m across, thinning out to
/// their edges, nearly everywhere.
pub const NEEDLE_CARPET: RulePreset = RulePreset {
    name: "Needle Carpet",
    models: "assets/plants/NeedleCarpet.glb",
    spacing: 2.0,
    density: 24.0,
    // In drifts with darker soil between (the round 8 shots: one even
    // layer of needles).
    clumping: 0.45,
    clump_size: 10.0,
    scale: (1.1, 1.6),
    seed: 167.0,
    lean: 0.9,
    sink: 0.0,
    ..LEAF_DRIFTS
};
/// A pine floor's fallen wood and stones: twigs and sticks several times
/// as thick on the ground as under broadleaves, in patches (Paul's target
/// image, 2026-12-24), stones and pebbles between them (more stones after
/// the round 7 shots, more thin branches in place of logs after round 8). Logs are a rule of
/// their own, so this one's density doesn't multiply them.
pub const TAIGA_STICKS: RulePreset = RulePreset {
    name: "Fallen Sticks",
    // Twigs and short sticks only: with the long branches in it too, they
    // crossed in piles all over the wide view (the round 9 shots); those
    // are [`TAIGA_BRANCHES`], fewer and apart.
    models: "assets/plants/Twigs.glb; assets/plants/Twigs.glb; assets/plants/Twigs.glb; \
             assets/debris/ForestStick.glb; assets/debris/ForestStick2.glb; \
             assets/debris/ForestStone.glb; assets/debris/ForestStone.glb; \
             assets/debris/ForestPebble.glb; assets/debris/ForestPebble.glb; \
             assets/debris/ForestPebble.glb",
    // Closer spacing than the broadleaf debris', so the density can
    // reach this.
    spacing: 2.0,
    density: 22.0,
    clumping: 0.4,
    clump_size: 18.0,
    seed: 173.0,
    ..FOREST_DEBRIS
};
/// Now and then a fallen, mossy log (Paul likes them; in the engine shots
/// of 2026-12-24 they stood out everywhere when they were a share of the
/// sticks, and again in the round 8 wide view at 0.25).
pub const TAIGA_LOGS: RulePreset = RulePreset {
    name: "Fallen Logs",
    models: "assets/debris/ForestLog.glb",
    spacing: 10.0,
    density: 0.08,
    clumping: 0.0,
    // Not through a standing trunk.
    avoid: 3.0,
    avoid_rule: "Taiga Trees",
    seed: 181.0,
    ..FOREST_DEBRIS
};

/// Fallen branches on a taiga floor: one here and there, lying apart (no
/// clumps, so on a loose grid 8 units apart at most one a cell).
pub const TAIGA_BRANCHES: RulePreset = RulePreset {
    name: "Fallen Branches",
    models: "assets/debris/ForestBranch.glb; assets/debris/ForestBranch2.glb",
    spacing: 8.0,
    density: 0.5,
    clumping: 0.0,
    seed: 205.0,
    ..FOREST_DEBRIS
};
/// Flakes of pine bark under the conifers, the odd one face down.
pub const BARK_CHIPS: RulePreset = RulePreset {
    name: "Bark Chips",
    models: "assets/plants/BarkChips.glb",
    spacing: 2.5,
    density: 16.0,
    // Shed by the trunks, so round them (a little further out since the
    // round 10 shots, where they were half as many as before).
    gather: 8.0,
    gather_rule: "Taiga Trees",
    clumping: 0.5,
    clump_size: 18.0,
    scale: (0.8, 1.3),
    seed: 171.0,
    lean: 0.9,
    sink: 0.01,
    ..LEAF_DRIFTS
};
/// Stones half buried in the moss, as in Paul's target.
pub const MOSS_STONES: RulePreset = RulePreset {
    name: "Stones in the Moss",
    models: "assets/debris/ForestStone.glb; assets/debris/ForestPebble.glb",
    spacing: 3.0,
    density: 3.0,
    clumping: 0.0,
    scale: (0.6, 1.1),
    seed: 201.0,
    sink: 0.08,
    gather: 0.6,
    gather_rule: "Moss Carpet",
    ..FOREST_DEBRIS
};
pub const TAIGA_FERNS: RulePreset = RulePreset {
    name: "Ferns",
    models: "assets/plants/FernSmall.glb",
    // More after the round 8 shots, where none stood in the close view.
    density: 4.0,
    seed: 113.0,
    ..FERNS
};

/// A swamp's water and mud edge (the Swamp biome): cattails standing in
/// its pools and on the mud, sedge tufts on the banks, films of duckweed
/// floating on the water, moss, and a few thin dead trees.
pub const SWAMP_TREES: RulePreset = RulePreset {
    name: "Swamp Trees",
    // A few thin dead trunks standing far apart, no big willows: the
    // target's swamp is open, its water winding between low grassy banks.
    models: "assets/trees/DeadTree.glb",
    // Several about the swamp, not in a few clumps: with the forest's
    // big clumps (0.5 over 80 units) most of a 160-unit swamp fell in a
    // gap, and it had three whatever the density (the round 8 shots).
    spacing: 24.0,
    // Snags, as sparse as they are whatever their size.
    crown: 0.0,
    density: 0.08,
    clumping: 0.0,
    scale: (0.55, 0.9),
    seed: 127.0,
    ..FOREST_TREES
};
pub const CATTAILS: RulePreset = RulePreset {
    name: "Cattails",
    models: "assets/plants/Cattails.glb",
    // In clumps along the water's edge, not a bed (the engine shots,
    // 2026-12-24: reeds hid the water).
    spacing: 3.0,
    // The swamp's only tall reeds, now that its grass is low (the
    // engine shots, 2026-12-24), in more, smaller clumps after the round
    // 7 shots, where few stood in the wide view.
    density: 10.0,
    max_slope: 15.0,
    clumping: 0.7,
    clump_size: 14.0,
    scale: (0.8, 1.2),
    seed: 131.0,
    lean: 0.0,
    sink: 0.05,
    underwater: true,
    // In the shallows and on the bank, round the water's edge.
    shore: 3.0,
    ..LEAF_DRIFTS
};
pub const SEDGES: RulePreset = RulePreset {
    name: "Sedges",
    models: "assets/plants/SedgeTuft.glb",
    spacing: 2.5,
    density: 16.0,
    max_slope: 25.0,
    clumping: 0.3,
    clump_size: 12.0,
    scale: (0.8, 1.6),
    seed: 137.0,
    lean: 0.2,
    sink: 0.03,
    // Thick beds along the banks, thinning a couple of metres back.
    shore: 6.0,
    ..LEAF_DRIFTS
};
pub const DUCKWEED: RulePreset = RulePreset {
    name: "Duckweed",
    models: "assets/plants/Duckweed.glb",
    spacing: 2.0,
    // Bigger rafts after the round 8 shots, and all along the banks after
    // the round 9 ones (a few small rafts); then smaller and broken up
    // again after the round 10 ones, where they joined into wide, pale
    // sheets on the open water.
    density: 24.0,
    max_slope: 30.0,
    clumping: 0.45,
    clump_size: 6.0,
    scale: (0.6, 1.1),
    seed: 139.0,
    floats: true,
    // Drifted against the banks and the reeds, hugging them (Paul's
    // notes, 2026-12-24).
    shore: 4.0,
    ..LEAF_DRIFTS
};
/// Sticks and branches on the margins and in the water (logs and stumps
/// are rules of their own, small and few: a full-sized log filled the
/// wide view in the engine shots of 2026-12-24).
pub const SWAMP_DEBRIS: RulePreset = RulePreset {
    name: "Fallen Wood",
    models: "assets/plants/Twigs.glb; assets/plants/Twigs.glb; \
             assets/debris/ForestBranch.glb",
    spacing: 6.0,
    density: 2.5,
    underwater: true,
    shore: 5.0,
    seed: 149.0,
    ..FOREST_DEBRIS
};

/// A few old stumps at the water's edge, far apart (as a quarter of the
/// fallen wood there were forty on a 160-unit swamp, and along the far
/// banks they read as a row of cut-off trunks: the round 7 shots; at 0.08
/// round 8 had three).
pub const SWAMP_STUMPS: RulePreset = RulePreset {
    name: "Old Stumps",
    models: "assets/debris/ForestStump.glb",
    spacing: 20.0,
    density: 0.2,
    clumping: 0.0,
    scale: (0.7, 1.0),
    underwater: true,
    shore: 4.0,
    seed: 199.0,
    ..FOREST_DEBRIS
};

/// Now and then a small mossy log lying half sunk at the bank (Paul liked
/// the mossy log, 2026-12-24 05:02Z; full-sized ones filled the swamp's
/// wide view, so these are small and few).
pub const SWAMP_LOGS: RulePreset = RulePreset {
    name: "Sunken Logs",
    models: "assets/debris/ForestLog.glb",
    // A handful on a 160-unit swamp (with its wider water, fewer cells
    // fell on a bank and the round 8 project had none).
    spacing: 16.0,
    density: 0.12,
    clumping: 0.0,
    scale: (0.45, 0.65),
    seed: 197.0,
    lean: 1.0,
    // About half its thickness, at these sizes.
    sink: 0.35,
    underwater: true,
    shore: 4.0,
    ..FOREST_DEBRIS
};
/// Old, dark leaves blown onto a swamp's muddy banks, thinning out away
/// from the water (Paul's target: wet mud with old leaves, not bare
/// grit).
pub const SWAMP_LEAVES: RulePreset = RulePreset {
    name: "Old Leaves",
    models: "assets/plants/LeafLitter.glb",
    spacing: 2.5,
    density: 8.0,
    clumping: 0.4,
    clump_size: 12.0,
    scale: (0.7, 1.2),
    seed: 193.0,
    shore: 5.0,
    ..LEAF_DRIFTS
};

/// Sand dunes (the Desert Dunes biome): dry grass in sparse, scattered
/// tufts, and a few pebbles and stones (no sticks: dark ones read as
/// litter in the engine shots of 2026-12-24, which Paul's target hasn't).
pub const DUNE_GRASS: RulePreset = RulePreset {
    name: "Dune Grass",
    models: "assets/plants/DuneGrass.glb",
    spacing: 6.0,
    density: 0.6,
    max_slope: 35.0,
    clumping: 0.7,
    clump_size: 30.0,
    scale: (0.6, 1.3),
    seed: 151.0,
    lean: 0.3,
    sink: 0.05,
    ..LEAF_DRIFTS
};
/// A few tufts far apart that stay drawn out to 400 units, so the dunes
/// beyond the near ones aren't bare sand (Paul's notes on the engine
/// shots, 2026-12-24: a handful of tiny, low tufts across the midground
/// ridges, the horizon left clear). Painted models are drawn out to 120
/// units for each unit of their size, so the dune grass's own tufts are
/// gone some 200 units out; these are the same tuft, the same size, with
/// a longer draw distance in their file (`axcenity_draw_distance`).
pub const DUNE_SCRUB: RulePreset = RulePreset {
    name: "Dune Scrub",
    models: "assets/plants/DuneScrub.glb",
    // Scattered loosely in patches, so the ridges have the target's
    // rhythm: at 0.12 the round 6 shots showed only a few specks, and
    // at 0.3 the round 8 crest view a dozen; bigger too.
    spacing: 12.0,
    density: 0.8,
    scale: (1.0, 1.8),
    clumping: 0.45,
    clump_size: 60.0,
    seed: 191.0,
    ..DUNE_GRASS
};
pub const DESERT_STONES: RulePreset = RulePreset {
    name: "Desert Stones",
    models: "assets/debris/DesertPebble.glb; assets/debris/DesertPebble2.glb; \
             assets/debris/DesertStone.glb",
    spacing: 4.0,
    density: 0.3,
    // A few here and there, not in a few heaps (the round 9 close view
    // had none).
    clumping: 0.2,
    seed: 157.0,
    sink: 0.03,
    ..FOREST_DEBRIS
};
/// Tiny pebbles at the foot of the dune grass and stones (Paul's notes, 2026-12-24: anchor the scrub in the sand), none
/// out on the open sand.
pub const DESERT_LITTER: RulePreset = RulePreset {
    name: "Pebbles round the Scrub",
    models: "assets/debris/DesertPebble.glb; assets/debris/DesertPebble2.glb; \
             assets/debris/DesertPebble3.glb",
    spacing: 1.0,
    // Half what it was, leaving room in the terrain's foliage for more
    // scrub (pebbles were 16,000 of the dunes' 25,600).
    density: 10.0,
    clumping: 0.0,
    scale: (0.3, 0.6),
    seed: 179.0,
    avoid: 0.5,
    gather: 1.8,
    ..DESERT_STONES
};

/// No models yet: select it and click models or props in Assets.
pub const YOUR_MODELS: RulePreset = RulePreset {
    name: "Scatter Rule",
    models: "",
    spacing: 8.0,
    crown: 0.0,
    density: 1.0,
    min_slope: 0.0,
    max_slope: 35.0,
    below: None,
    avoid: 0.0,
    clumping: 0.0,
    clump_size: 48.0,
    randomness: 0.8,
    scale: (0.85, 1.15),
    collide: false,
    seed: 1.0,
    lean: 0.0,
    sink: 0.0,
    underwater: false,
    floats: false,
    shore: 0.0,
    gather: 0.0,
    avoid_rule: "",
    gather_rule: "",
};

/// The single rules the Add menu offers.
pub const RULE_PRESETS: [RulePreset; 6] = [
    FOREST_TREES,
    CONIFERS,
    UNDERGROWTH,
    CLIFF_ROCKS,
    BOULDERS,
    YOUR_MODELS,
];

/// A forest in one click: trees, then bushes keeping clear of them (and
/// [`FOREST_GRASS`] on the ground: grass is a GrassLayer, drawn on the
/// graphics card, not a rule).
pub const FOREST_SET: [RulePreset; 2] = [FOREST_TREES, UNDERGROWTH];

/// A deciduous forest, trees to floor: the Forest set, then what lies and
/// grows under it, each kept clear of the trunks.
pub const DECIDUOUS_FLOOR_SET: [RulePreset; 7] = [
    FOREST_TREES,
    UNDERGROWTH,
    FERNS,
    FLOOR_PLANTS,
    MOSS_PATCHES,
    LEAF_DRIFTS,
    FOREST_DEBRIS,
];

/// A taiga, trees to floor: conifers, young trees, then spruce seedlings,
/// bilberry, moss, ferns, cones, bark chips, fallen sticks, and last the needle carpet
/// (last, so nothing keeps clear of it).
pub const TAIGA_FLOOR_SET: [RulePreset; 14] = [
    TAIGA_TREES,
    YOUNG_TAIGA_TREES,
    SPRUCE_SAPLINGS,
    BILBERRY,
    TAIGA_MOSS,
    MOSS_STONES,
    TAIGA_FERNS,
    PINE_CONES,
    BARK_CHIPS,
    TAIGA_STICKS,
    TAIGA_BRANCHES,
    TAIGA_LOGS,
    TRUNK_MOSS,
    NEEDLE_CARPET,
];

/// A swamp: a few trees, then cattails, sedges, duckweed, moss, fallen
/// wood, a few stumps and small sunken logs, and old leaves on the banks.
pub const SWAMP_SET: [RulePreset; 9] = [
    SWAMP_TREES,
    CATTAILS,
    SEDGES,
    DUCKWEED,
    MOSS_PATCHES,
    SWAMP_DEBRIS,
    SWAMP_STUMPS,
    SWAMP_LOGS,
    SWAMP_LEAVES,
];

/// Sand dunes: tufts of dry grass and stones, with pebbles at their feet,
/// and last the scrub drawn far off (after the pebbles, which would
/// gather round it too and fill the terrain's foliage budget with specks
/// no one sees from that far).
/// A lake's or river's banks (2026-12-30 review: the waterline was one
/// clean curve all round, "a hard, polished rim"): clumps of reeds standing
/// in the shallows and on the mud, sedge tufts along the edge leaning out
/// over it, and water-worn stones half sunk at it, all within 3 to 3.5
/// units of the water (`ShoreWidth`; the bank shots: at 2, on a terrain
/// sampled 2 units apart, few were left, as a spot's distance is to the
/// nearest sample across the waterline) so they break the line rather
/// than ring the lake, and in clumps so stretches stay open. Planted with
/// the first water painted or river dug on a terrain
/// (`TerrainStudio::plant_banks`).
pub const BANK_REEDS: RulePreset = RulePreset {
    name: "Bank Reeds",
    models: "assets/plants/Cattails.glb",
    spacing: 2.5,
    density: 12.0,
    max_slope: 25.0,
    clumping: 0.6,
    clump_size: 9.0,
    scale: (0.7, 1.1),
    seed: 211.0,
    lean: 0.0,
    sink: 0.05,
    underwater: true,
    shore: 3.0,
    ..LEAF_DRIFTS
};
pub const BANK_SEDGES: RulePreset = RulePreset {
    name: "Bank Sedges",
    models: "assets/plants/SedgeTuft.glb",
    spacing: 1.0,
    density: 80.0,
    max_slope: 35.0,
    clumping: 0.35,
    clump_size: 6.0,
    scale: (0.8, 1.5),
    seed: 213.0,
    // Leaning with the bank, so out over the water.
    lean: 0.8,
    sink: 0.03,
    underwater: false,
    shore: 3.5,
    ..LEAF_DRIFTS
};
pub const BANK_STONES: RulePreset = RulePreset {
    name: "Bank Stones",
    // The Rocks and wood generator's water-worn stones, the small ones
    // twice: more of them along the waterline, half in the water, breaking
    // its line between the big ones (2026-12-30).
    models: "assets/debris/RiverbedStone.glb; assets/debris/RiverbedStone2.glb; \
             assets/debris/RiverbedRock.glb; assets/debris/RiverbedPebble.glb; \
             assets/debris/RiverbedPebble.glb",
    spacing: 2.0,
    density: 26.0,
    max_slope: 40.0,
    clumping: 0.3,
    clump_size: 6.0,
    scale: (1.0, 2.0),
    seed: 217.0,
    lean: 0.9,
    sink: 0.1,
    underwater: true,
    shore: 3.0,
    ..FOREST_DEBRIS
};
/// The banks' rules, as the first water on a terrain plants them.
pub const BANK_SET: [RulePreset; 3] = [BANK_STONES, BANK_SEDGES, BANK_REEDS];
pub const DUNE_SET: [RulePreset; 4] = [DUNE_GRASS, DESERT_STONES, DESERT_LITTER, DUNE_SCRUB];

/// The ScatterRules of `terrain`, in order (switched off ones too): its
/// own, and those inside its Biomes where each Biome stands.
pub fn scatter_rules(world: &World, terrain: InstanceId) -> Vec<InstanceId> {
    let children = |id: InstanceId| {
        world
            .get(id)
            .map(|t| t.children().to_vec())
            .unwrap_or_default()
    };
    let class = |id: InstanceId| world.get(id).map(|i| i.class());
    let mut rules = Vec::new();
    for child in children(terrain) {
        match class(child) {
            Some(ClassName::ScatterRule) => rules.push(child),
            Some(ClassName::Biome) => rules.extend(
                children(child)
                    .into_iter()
                    .filter(|&c| class(c) == Some(ClassName::ScatterRule)),
            ),
            _ => {}
        }
    }
    rules
}

/// What a rule's `Models` names, short: "Tree, Bush, Pine.glb".
fn models_summary(models: &str) -> String {
    let names: Vec<String> = models
        .split(';')
        .filter_map(axcenity_procedural::terrain_scatter::source)
        .map(|source| source.name().to_owned())
        .collect();
    names.join(", ")
}

impl TerrainStudio {
    /// The terrain's scatter rules: each switched on or off, picked to
    /// edit, moved or deleted; the selected one's main settings; Add and
    /// Bake.
    pub(super) fn scatter_section(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let palette = theme::palette(ui.ctx());
        let rules = scatter_rules(world, terrain);
        let placed = world
            .terrain(terrain)
            .map_or(0, |data| data.generated_count());
        sub_section(
            ui,
            tr("Scatter Rules"),
            tr("Rules place trees, rocks and props over the ground, and follow it as you sculpt."),
            |ui| {
                for (index, &rule) in rules.iter().enumerate() {
                    let Some(instance) = world.get(rule) else {
                        continue;
                    };
                    let selected = cx.selected == Some(rule);
                    ui.horizontal(|ui| {
                        let mut on =
                            instance.property("Enabled").and_then(Value::as_bool) == Some(true);
                        if crate::widgets::toggle(ui, &mut on)
                            .on_hover_text(tr("Switch this rule on or off"))
                            .changed()
                        {
                            actions.push(TerrainAction::SetLayer(rule, "Enabled", Value::Bool(on)));
                        }
                        let biome = instance
                            .parent()
                            .filter(|&p| p != terrain)
                            .and_then(|p| world.get(p))
                            .map(|b| b.name().to_owned());
                        let name = match biome {
                            Some(biome) => tr_args(
                                "{number}. {name} (in {biome})",
                                &[
                                    ("number", &(index + 1)),
                                    ("name", &instance.name()),
                                    ("biome", &biome),
                                ],
                            ),
                            None => format!("{}. {}", index + 1, instance.name()),
                        };
                        let row = ui.selectable_label(selected, name).on_hover_text(tr(
                            "Select it to change its settings, and to add models from Assets",
                        ));
                        if row.clicked() {
                            actions.push(TerrainAction::Select(rule));
                        }
                        row.context_menu(|ui| {
                            if ui.button(tr("Move up")).clicked() {
                                actions.push(TerrainAction::MoveLayer(rule, true));
                                ui.close();
                            }
                            if ui.button(tr("Move down")).clicked() {
                                actions.push(TerrainAction::MoveLayer(rule, false));
                                ui.close();
                            }
                            if ui.button(tr("Delete")).clicked() {
                                actions.push(TerrainAction::RemoveLayer(rule));
                                ui.close();
                            }
                        });
                    });
                    let models = instance
                        .property("Models")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let summary = models_summary(models);
                    ui.label(
                    egui::RichText::new(if summary.is_empty() {
                        tr("Nothing to place yet: select it and click models or props in Assets.")
                            .to_owned()
                    } else {
                        summary
                    })
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak),
                );
                    if selected {
                        card(ui, |ui| {
                            rule_settings(ui, world, terrain, rule, instance, actions)
                        });
                    }
                }
                if placed > 0 {
                    hint(
                        ui,
                        &tr_args("{placed} placed by rules.", &[("placed", &placed)]),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    let into = cx
                        .selected
                        .and_then(|id| super::biomes::biome_of(world, id))
                        .filter(|&b| world.get(b).and_then(|b| b.parent()) == Some(terrain))
                        .and_then(|b| world.get(b))
                        .map(|b| b.name().to_owned());
                    let add = match &into {
                        Some(biome) => tr_args("Add rule to {biome}", &[("biome", &biome)]),
                        None => tr("Add rule").to_owned(),
                    };
                    crate::widgets::menu_button(ui, Some(icons::PLUS), &add, |ui| {
                        if ui
                        .button(theme::with_icon(
                            icons::TREE,
                            tr("Forest (trees, undergrowth, grass)"),
                        ))
                        .on_hover_text(tr(
                            "Oaks, maples and birches from Tree Studio, bushes keeping clear of \
                             them, and Forest Grass on the ground",
                        ))
                        .clicked()
                    {
                        actions.push(TerrainAction::AddScatterRules(
                            FOREST_SET.to_vec(),
                            Some(FOREST_GRASS),
                            tr("Add Forest Rules").to_owned(),
                        ));
                        ui.close();
                    }
                        ui.separator();
                        for preset in RULE_PRESETS {
                            if ui.button(preset.name).clicked() {
                                actions.push(TerrainAction::AddScatterRules(
                                    vec![preset],
                                    None,
                                    format!("Add {}", preset.name),
                                ));
                                ui.close();
                            }
                        }
                    });
                    if ui
                    .add_enabled(
                        placed > 0,
                        egui::Button::new(theme::with_icon(icons::STAMP, tr("Bake"))),
                    )
                    .on_hover_text(tr(
                        "Turn what the rules placed into painted foliage you can brush and erase \
                         by hand. The rules are switched off, so they don't place it twice.",
                    ))
                    .clicked()
                {
                    actions.push(TerrainAction::BakeScatter);
                }
                });
            },
        );
    }
}

/// The selected rule's main settings; the rest are in Properties.
fn rule_settings(
    ui: &mut egui::Ui,
    world: &World,
    terrain: InstanceId,
    rule: InstanceId,
    instance: &axcenity_core::Instance,
    actions: &mut Vec<TerrainAction>,
) {
    let number = |name: &str, otherwise: f64| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(otherwise)
    };
    let mut set = |name: &'static str, value: Value| {
        actions.push(TerrainAction::SetLayer(rule, name, value));
    };
    let top = world
        .get(terrain)
        .and_then(|t| t.property("Size"))
        .and_then(Value::as_vector3)
        .map_or(128.0, |size| f64::from(size.y));
    responsive::form(ui, ("scatter rule", rule), |ui| {
        for (name, label, otherwise, range, suffix, tip) in [
            (
                "Spacing",
                "Spacing",
                8.0,
                1.0..=64.0,
                " units",
                tr("About how far apart two of its spots are."),
            ),
            (
                "Density",
                "Density",
                1.0,
                0.0..=100.0,
                " /100 st²",
                tr("How many per 100 square units, at most one per Spacing square."),
            ),
            (
                "MaxSlope",
                "Max slope",
                35.0,
                0.0..=90.0,
                "°",
                tr("Nothing on ground steeper than this."),
            ),
            (
                "AvoidRadius",
                "Keep clear",
                0.0,
                0.0..=32.0,
                " units",
                tr("How far it keeps from what the rules above it placed."),
            ),
            (
                "Clumping",
                "Clumping",
                0.0,
                0.0..=1.0,
                "",
                tr("0 spreads it evenly; 1 gathers it into clumps."),
            ),
            (
                "Randomness",
                "Randomness",
                0.8,
                0.0..=1.0,
                "",
                tr("How far each one strays from an even grid: 1 leaves no rows to see."),
            ),
        ] {
            if let Some(start) = field_property(ui, label, instance, name) {
                set(name, start);
            }
            let mut value = number(name, otherwise);
            if numeric::slider(ui, name, &mut value, range, suffix)
                .on_hover_text(tip)
                .changed()
            {
                set(name, Value::Number(value));
            }
            ui.end_row();
        }
        for (property, start) in
            field_properties(ui, tr("Heights"), instance, &["MinHeight", "MaxHeight"])
        {
            set(property, start);
        }
        ui.horizontal(|ui| {
            let mut low = number("MinHeight", 0.0);
            let mut high = number("MaxHeight", 10000.0).min(top);
            if ui
                .add(
                    egui::DragValue::new(&mut low)
                        .range(0.0..=top)
                        .speed(0.5)
                        .max_decimals(1),
                )
                .on_hover_text(tr(
                    "Nothing lower than this many units above the terrain's bottom",
                ))
                .changed()
            {
                set("MinHeight", Value::Number(low));
            }
            ui.label(tr("to"));
            if ui
                .add(
                    egui::DragValue::new(&mut high)
                        .range(0.0..=top)
                        .speed(0.5)
                        .max_decimals(1),
                )
                .on_hover_text(tr("Nothing higher than this (the tree line)"))
                .changed()
            {
                set("MaxHeight", Value::Number(high));
            }
        });
        ui.end_row();
        if let Some(start) = field_property(ui, tr("On layer"), instance, "Layer") {
            set("Layer", start);
        }
        let current = instance
            .property("Layer")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let names: Vec<String> = axcenity_terrain::materials::layers(world, terrain)
            .into_iter()
            .filter_map(|layer| world.get(layer).map(|i| i.name().to_owned()))
            .collect();
        egui::ComboBox::from_id_salt(("scatter layer", rule))
            .selected_text(if current.is_empty() {
                tr("Any ground")
            } else {
                current.as_str()
            })
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(current.is_empty(), tr("Any ground"))
                    .clicked()
                {
                    set("Layer", Value::String(String::new()));
                }
                for name in &names {
                    if ui.selectable_label(*name == current, name).clicked() {
                        set("Layer", Value::String(name.clone()));
                    }
                }
            })
            .response
            .on_hover_text(tr("Only where this material layer covers the ground"));
        ui.end_row();
        // The rules above it, which its Keep clear and Gather round can
        // name one of (`AvoidRule`, `GatherRule`).
        let above: Vec<String> = scatter_rules(world, terrain)
            .into_iter()
            .take_while(|&other| other != rule)
            .filter_map(|other| world.get(other).map(|i| i.name().to_owned()))
            .collect();
        for (property, label, salt, tip) in [
            (
                "AvoidRule",
                tr("Keeps clear of"),
                "scatter avoid rule",
                tr(
                    "Which rule above it Keep clear measures from: saplings clear of the trees but not of the moss",
                ),
            ),
            (
                "GatherRule",
                tr("Gathers round"),
                "scatter gather rule",
                tr(
                    "Which rule above it Gather radius keeps round: cones and needles under the trees, not round the moss",
                ),
            ),
        ] {
            if let Some(start) = field_property(ui, label, instance, property) {
                set(property, start);
            }
            let current = instance
                .property(property)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            egui::ComboBox::from_id_salt((salt, rule))
                .selected_text(if current.is_empty() {
                    tr("Every rule above")
                } else {
                    current.as_str()
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(current.is_empty(), tr("Every rule above"))
                        .clicked()
                    {
                        set(property, Value::String(String::new()));
                    }
                    for name in &above {
                        if ui.selectable_label(*name == current, name).clicked() {
                            set(property, Value::String(name.clone()));
                        }
                    }
                })
                .response
                .on_hover_text(tip);
            ui.end_row();
        }
        field(ui, tr("Seed"));
        ui.horizontal(|ui| {
            let mut seed = number("Seed", 1.0);
            if ui
                .add(egui::DragValue::new(&mut seed).speed(1.0).max_decimals(0))
                .on_hover_text(tr("The same seed gives the same layout"))
                .changed()
            {
                set("Seed", Value::Number(seed.round()));
            }
            if ui
                .small_button(icons::DICE_FIVE)
                .on_hover_text(tr("A new random layout"))
                .clicked()
            {
                set("Seed", Value::Number(random_seed() as f64));
            }
        });
        ui.end_row();
        if let Some(start) = field_property(ui, tr("Solid"), instance, "CanCollide") {
            set("CanCollide", start);
        }
        let mut solid = instance.property("CanCollide").and_then(Value::as_bool) == Some(true);
        if ui
            .checkbox(&mut solid, tr("Parts and characters bump into them"))
            .changed()
        {
            set("CanCollide", Value::Bool(solid));
        }
        ui.end_row();
    });
}
