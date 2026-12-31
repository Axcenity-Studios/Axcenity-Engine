//! The ground plants the biomes' scatter rules place (`assets/plants/`,
//! made by its `bake.py`): ferns, wood sorrel, oak seedlings, drifts of
//! fallen leaves, moss and twigs; sedges, dune grass, cattails and
//! duckweed; pine cones, bilberry and spruce seedlings; the edge weeds
//! (dandelion, plantain, clover, meadow grass) and a road's joint grass; the garden plants the
//! Place panel places (lavender, hostas, fountain grass, geraniums, and the
//! terracotta pot and square planter they and the topiary stand in). The editor embeds
//! them and writes one into the project's `assets/plants/` when a rule
//! names it and it isn't there; a project's own copy (repainted, say) is
//! kept.

use std::path::Path;

macro_rules! plants {
    ($($name:literal),* $(,)?) => {
        [$(
            (concat!("assets/plants/", $name, ".glb"),
             include_bytes!(concat!("../../../../../assets/plants/", $name, ".glb")).as_slice()),
        )*]
    };
}

/// Every built-in plant, by its path in a project.
pub(crate) const PLANT_BYTES: [(&str, &[u8]); 34] = plants!(
    "Fern",
    "FernSmall",
    "WoodSorrel",
    "OakSeedling",
    "LeafLitter",
    "LeafLitterWide",
    "MossPatch",
    "MossPatchLarge",
    "Twigs",
    "SedgeTuft",
    "DuneGrass",
    "DuneScrub",
    "Cattails",
    "Duckweed",
    "PineCones",
    "Bilberry",
    "SpruceSeedling",
    "MossDrift",
    "MossCushion",
    "NeedleCarpet",
    "BarkChips",
    "Dandelion",
    "Plantain",
    "CloverPatch",
    "MeadowGrass",
    "SowThistle",
    "JointGrass",
    "Lavender",
    "Hosta",
    "HostaVariegated",
    "FountainGrass",
    "Geranium",
    "TerracottaPot",
    "SquarePlanter",
);

/// The built-in plant a rule's `Models` entry names (such as
/// `assets/plants/Fern.glb`), if it's one: its path and bytes.
pub(crate) fn built_in_plant(entry: &str) -> Option<(&'static str, &'static [u8])> {
    let entry = entry.trim();
    PLANT_BYTES.iter().copied().find(|(path, _)| *path == entry)
}

/// Writes the built-in plant `entry` names into the project in `folder` if
/// it isn't there. True when it was written just now.
pub(crate) fn write_plant(folder: &Path, entry: &str) -> std::io::Result<bool> {
    let Some((path, bytes)) = built_in_plant(entry) else {
        return Ok(false);
    };
    let target = folder.join(path);
    if target.exists() {
        return Ok(false);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&target, bytes)?;
    Ok(true)
}
