//! The built-in wear decals: twenty kinds of cracks, holes and patches,
//! road paint, rubber and oil, and dirt and debris, each a projected decal
//! with a colour picture, a normal map, a roughness map and a height map.
//!
//! Each is made at random from a seed (`WearDecal::generate`), painted onto
//! the engine's own ground photos (`Grounds`, which the caller decodes), so
//! every seed is a different look and the same seed always the same one.
//! The rest is plain data about them (names, files, real sizes, how each
//! lies), so the editor's Insert menu and Scatter palette and the road
//! generator place them the same way. The editor writes their files into a
//! project (`app/wear_decals.rs`). Behavior: `docs/rendering/decals.md`.

// The drawing loops go pixel by pixel through several layers of the same
// size at once (colour, depth, a noise field), so they index by pixel.
mod bank;
#[allow(clippy::needless_range_loop)]
mod canvas;
#[allow(clippy::needless_range_loop)]
mod cracks;
#[allow(clippy::needless_range_loop)]
mod curb_foot;
mod leaf_cards;
#[allow(clippy::needless_range_loop)]
mod litter;
#[allow(clippy::needless_range_loop)]
mod markings;
#[allow(clippy::needless_range_loop)]
mod repairs;
mod shapes;
mod symbols;

use axcenity_core::{Color3, Value, Vector3};
use glam::{Mat3, Quat, Vec3};

pub use bank::{BankLevel, WearMesh};
use canvas::Canvas;
pub use canvas::{GroundKind, GroundPacking, GroundPhoto, Grounds, WearMaps};
pub use curb_foot::{CURB_FOOT_COLOR, CURB_FOOT_NORMAL, CURB_FOOT_ROUGHNESS, curb_foot_maps};
pub use leaf_cards::{LEAF_CARD_COLOR, LEAF_CARD_NORMAL, leaf_card_maps};

use crate::orientation_from_rotation;
use crate::rng::Rng;

/// Where a project keeps the wear decals' maps.
pub const WEAR_DECAL_FOLDER: &str = "assets/decals";

/// Units in a metre (1 unit = 0.35 m).
const UNITS_A_METRE: f32 = 1.0 / 0.35;

/// One of the built-in wear decals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WearDecal {
    AsphaltCracks,
    LengthwiseCracks,
    AlligatorCracks,
    SealedCracks,
    ConcreteCracks,
    OpenPothole,
    SealedPatch,
    ColdPatch,
    TrenchPatch,
    CrumbledEdge,
    WhiteLine,
    YellowLine,
    Crosswalk,
    GhostLine,
    PaintWear,
    SkidMarks,
    WheelRuts,
    BendSkids,
    Burnout,
    OilStain,
    GravelDrift,
    GravelFan,
    DownspoutStain,
    VehicleDebris,
    CurbGravel,
    CurbLeaves,
    CurbLitter,
    DirtTrail,
    ThroughArrow,
    LeftArrow,
    RightArrow,
    ThroughLeftArrow,
    ThroughRightArrow,
    OnlyWord,
    StopWord,
    SchoolWord,
    RailroadCrossing,
    Sharrow,
    YieldTeeth,
    LaneDiamond,
    LeftRightArrow,
    UTurnArrow,
    MergeLeftArrow,
    MergeRightArrow,
}

/// The kinds of wear decal, as Insert ▸ Decals groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WearGroup {
    Cracks,
    HolesAndPatches,
    PaintAndRubber,
    DirtAndDebris,
    PavementMarkings,
}

impl WearGroup {
    pub const ALL: [WearGroup; 5] = [
        WearGroup::Cracks,
        WearGroup::HolesAndPatches,
        WearGroup::PaintAndRubber,
        WearGroup::DirtAndDebris,
        WearGroup::PavementMarkings,
    ];

    /// Its heading in a menu.
    pub fn label(self) -> &'static str {
        match self {
            WearGroup::Cracks => "Cracks",
            WearGroup::HolesAndPatches => "Holes and patches",
            WearGroup::PaintAndRubber => "Paint, rubber and oil",
            WearGroup::DirtAndDebris => "Dirt and debris",
            WearGroup::PavementMarkings => "Pavement markings",
        }
    }
}

/// The four maps of a wear decal, as paths in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WearDecalFiles {
    /// sRGB colour, with where it shows in alpha (`Texture`).
    pub color: String,
    /// OpenGL normal map (`NormalMap`).
    pub normal: String,
    /// Roughness in red (`RoughnessMap`).
    pub roughness: String,
    /// Height in red, light at the surface (`HeightMap`).
    pub height: String,
    /// The bank of dirt heaped against the curb, a model (a MeshPart's
    /// `MeshId`, [`WearDecal::props`]), for those that have one.
    pub bank: Option<String>,
}

impl WearDecalFiles {
    /// The paths, in the order color, normal, roughness, height.
    pub fn all(&self) -> [&str; 4] {
        [&self.color, &self.normal, &self.roughness, &self.height]
    }
}

impl WearDecal {
    pub const ALL: [WearDecal; 44] = [
        WearDecal::AsphaltCracks,
        WearDecal::LengthwiseCracks,
        WearDecal::AlligatorCracks,
        WearDecal::SealedCracks,
        WearDecal::ConcreteCracks,
        WearDecal::OpenPothole,
        WearDecal::SealedPatch,
        WearDecal::ColdPatch,
        WearDecal::TrenchPatch,
        WearDecal::CrumbledEdge,
        WearDecal::WhiteLine,
        WearDecal::YellowLine,
        WearDecal::Crosswalk,
        WearDecal::GhostLine,
        WearDecal::PaintWear,
        WearDecal::SkidMarks,
        WearDecal::WheelRuts,
        WearDecal::BendSkids,
        WearDecal::Burnout,
        WearDecal::OilStain,
        WearDecal::GravelDrift,
        WearDecal::GravelFan,
        WearDecal::DownspoutStain,
        WearDecal::VehicleDebris,
        WearDecal::CurbGravel,
        WearDecal::CurbLeaves,
        WearDecal::CurbLitter,
        WearDecal::DirtTrail,
        WearDecal::ThroughArrow,
        WearDecal::LeftArrow,
        WearDecal::RightArrow,
        WearDecal::ThroughLeftArrow,
        WearDecal::ThroughRightArrow,
        WearDecal::OnlyWord,
        WearDecal::StopWord,
        WearDecal::SchoolWord,
        WearDecal::RailroadCrossing,
        WearDecal::Sharrow,
        WearDecal::YieldTeeth,
        WearDecal::LaneDiamond,
        WearDecal::LeftRightArrow,
        WearDecal::UTurnArrow,
        WearDecal::MergeLeftArrow,
        WearDecal::MergeRightArrow,
    ];

    /// The name a placed decal gets, such as `AsphaltCracks`.
    pub fn name(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => "AsphaltCracks",
            WearDecal::LengthwiseCracks => "LengthwiseCracks",
            WearDecal::AlligatorCracks => "AlligatorCracks",
            WearDecal::SealedCracks => "SealedCracks",
            WearDecal::ConcreteCracks => "ConcreteCracks",
            WearDecal::OpenPothole => "OpenPothole",
            WearDecal::SealedPatch => "SealedPatch",
            WearDecal::ColdPatch => "ColdPatch",
            WearDecal::TrenchPatch => "TrenchPatch",
            WearDecal::CrumbledEdge => "CrumbledEdge",
            WearDecal::WhiteLine => "WhiteLine",
            WearDecal::YellowLine => "YellowLine",
            WearDecal::Crosswalk => "Crosswalk",
            WearDecal::GhostLine => "GhostLine",
            WearDecal::PaintWear => "PaintWear",
            WearDecal::SkidMarks => "SkidMarks",
            WearDecal::WheelRuts => "WheelRuts",
            WearDecal::BendSkids => "BendSkids",
            WearDecal::Burnout => "Burnout",
            WearDecal::OilStain => "OilStain",
            WearDecal::GravelDrift => "GravelDrift",
            WearDecal::GravelFan => "GravelFan",
            WearDecal::DownspoutStain => "DownspoutStain",
            WearDecal::VehicleDebris => "VehicleDebris",
            WearDecal::CurbGravel => "CurbGravel",
            WearDecal::CurbLeaves => "CurbLeaves",
            WearDecal::CurbLitter => "CurbLitter",
            WearDecal::DirtTrail => "DirtTrail",
            WearDecal::ThroughArrow => "ThroughArrow",
            WearDecal::LeftArrow => "LeftArrow",
            WearDecal::RightArrow => "RightArrow",
            WearDecal::ThroughLeftArrow => "ThroughLeftArrow",
            WearDecal::ThroughRightArrow => "ThroughRightArrow",
            WearDecal::OnlyWord => "OnlyWord",
            WearDecal::StopWord => "StopWord",
            WearDecal::SchoolWord => "SchoolWord",
            WearDecal::RailroadCrossing => "RailroadCrossing",
            WearDecal::Sharrow => "Sharrow",
            WearDecal::YieldTeeth => "YieldTeeth",
            WearDecal::LaneDiamond => "LaneDiamond",
            WearDecal::LeftRightArrow => "LeftRightArrow",
            WearDecal::UTurnArrow => "UTurnArrow",
            WearDecal::MergeLeftArrow => "MergeLeftArrow",
            WearDecal::MergeRightArrow => "MergeRightArrow",
        }
    }

    /// Its group in a menu.
    pub fn group(self) -> WearGroup {
        match self {
            WearDecal::AsphaltCracks
            | WearDecal::LengthwiseCracks
            | WearDecal::AlligatorCracks
            | WearDecal::SealedCracks
            | WearDecal::ConcreteCracks => WearGroup::Cracks,
            WearDecal::OpenPothole
            | WearDecal::SealedPatch
            | WearDecal::ColdPatch
            | WearDecal::TrenchPatch
            | WearDecal::CrumbledEdge => WearGroup::HolesAndPatches,
            WearDecal::WhiteLine
            | WearDecal::YellowLine
            | WearDecal::Crosswalk
            | WearDecal::GhostLine
            | WearDecal::PaintWear
            | WearDecal::SkidMarks
            | WearDecal::WheelRuts
            | WearDecal::BendSkids
            | WearDecal::Burnout
            | WearDecal::OilStain => WearGroup::PaintAndRubber,
            WearDecal::GravelDrift
            | WearDecal::GravelFan
            | WearDecal::DownspoutStain
            | WearDecal::VehicleDebris
            | WearDecal::CurbGravel
            | WearDecal::CurbLeaves
            | WearDecal::CurbLitter
            | WearDecal::DirtTrail => WearGroup::DirtAndDebris,
            WearDecal::ThroughArrow
            | WearDecal::LeftArrow
            | WearDecal::RightArrow
            | WearDecal::ThroughLeftArrow
            | WearDecal::ThroughRightArrow
            | WearDecal::OnlyWord
            | WearDecal::StopWord
            | WearDecal::SchoolWord
            | WearDecal::RailroadCrossing
            | WearDecal::Sharrow
            | WearDecal::YieldTeeth
            | WearDecal::LaneDiamond
            | WearDecal::LeftRightArrow
            | WearDecal::UTurnArrow
            | WearDecal::MergeLeftArrow
            | WearDecal::MergeRightArrow => WearGroup::PavementMarkings,
        }
    }

    /// Its name in a menu.
    pub fn label(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => "Asphalt cracks",
            WearDecal::LengthwiseCracks => "Lengthwise cracks",
            WearDecal::AlligatorCracks => "Alligator cracking",
            WearDecal::SealedCracks => "Tar-sealed cracks",
            WearDecal::ConcreteCracks => "Concrete joints and cracks",
            WearDecal::OpenPothole => "Open pothole",
            WearDecal::SealedPatch => "Sealed pothole patch",
            WearDecal::ColdPatch => "Cold patch",
            WearDecal::TrenchPatch => "Utility trench patch",
            WearDecal::CrumbledEdge => "Crumbled road edge",
            WearDecal::WhiteLine => "Worn white line",
            WearDecal::YellowLine => "Peeling yellow line",
            WearDecal::Crosswalk => "Faded crosswalk",
            WearDecal::GhostLine => "Ghost of an old line",
            WearDecal::PaintWear => "Worn paint",
            WearDecal::SkidMarks => "Skid marks",
            WearDecal::WheelRuts => "Worn wheel paths",
            WearDecal::BendSkids => "Skids round a bend",
            WearDecal::Burnout => "Burnout marks",
            WearDecal::OilStain => "Oil stain",
            WearDecal::GravelDrift => "Gravel and sand drift",
            WearDecal::GravelFan => "Gravel spill from a dirt road",
            WearDecal::DownspoutStain => "Washout under a downspout",
            WearDecal::VehicleDebris => "Tire shreds and debris",
            WearDecal::CurbGravel => "Gravel along a curb",
            WearDecal::CurbLeaves => "Dirt and leaves along a curb",
            WearDecal::CurbLitter => "Litter and runoff along a curb",
            WearDecal::DirtTrail => "Worn dirt trail",
            WearDecal::ThroughArrow => "Lane arrow: straight on",
            WearDecal::LeftArrow => "Lane arrow: left turn",
            WearDecal::RightArrow => "Lane arrow: right turn",
            WearDecal::ThroughLeftArrow => "Lane arrow: straight or left",
            WearDecal::ThroughRightArrow => "Lane arrow: straight or right",
            WearDecal::OnlyWord => "ONLY",
            WearDecal::StopWord => "STOP",
            WearDecal::SchoolWord => "SCHOOL",
            WearDecal::RailroadCrossing => "Railroad crossing ahead",
            WearDecal::Sharrow => "Shared lane bicycle",
            WearDecal::YieldTeeth => "Yield line",
            WearDecal::LaneDiamond => "Lane diamond",
            WearDecal::LeftRightArrow => "Lane arrow: left or right",
            WearDecal::UTurnArrow => "Lane arrow: U-turn",
            WearDecal::MergeLeftArrow => "Lane ends: merge left",
            WearDecal::MergeRightArrow => "Lane ends: merge right",
        }
    }

    /// What it is and how it lies, for a menu item's tip.
    pub fn description(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => {
                "Long, wandering cracks through asphalt with branches, 3 m across: deep, \
                 with broken-out edges and loose grit in them."
            }
            WearDecal::LengthwiseCracks => {
                "A crack running along a road, 4 m long: down a wheel path, along the joint \
                 between lanes or in from the edge, with short branches off it."
            }
            WearDecal::AlligatorCracks => {
                "A patch of alligator cracking 3 m across, broken into small blocks, some \
                 gone down to the gravel; often worn into a wheel rut."
            }
            WearDecal::SealedCracks => {
                "Cracks sealed over with glossy black tar bands, 3 m across, reopening here \
                 and there."
            }
            WearDecal::ConcreteCracks => {
                "A concrete slab 3 m across with its joints, chipped edges, cracks running \
                 off the joints and, now and then, a broken corner."
            }
            WearDecal::OpenPothole => {
                "An unpatched pothole about 1.5 m across and 11 cm deep, with broken chunks \
                 in it, gravel under them and often a puddle."
            }
            WearDecal::SealedPatch => {
                "A pothole filled with newer asphalt and sealed round its edge with tar, \
                 about 1.8 m long."
            }
            WearDecal::ColdPatch => {
                "A lumpy cold-patch repair about 1.6 m across, raised a little and crumbling \
                 at its edges."
            }
            WearDecal::TrenchPatch => {
                "A saw-cut utility trench filled with concrete, 3 m long, with saw overcuts \
                 at its corners and its own cracks."
            }
            WearDecal::WhiteLine => {
                "A 4 m white lane line worn off the asphalt's grains and chipped at its \
                 edges. Set its Color to tint it."
            }
            WearDecal::YellowLine => {
                "A 4 m yellow center line, single or double, cracked and peeling off the \
                 road."
            }
            WearDecal::Crosswalk => "Crosswalk bars over 3 m of road, faded where the wheels run.",
            WearDecal::SkidMarks => {
                "Heavy skid marks 6 m long along the decal's width, two tires 1.55 m apart, \
                 swerving, with their tread."
            }
            WearDecal::CrumbledEdge => {
                "A road's edge crumbling away, 3 m of it, its top edge at the edge: the fine \
                 stuff gone so its stones stand out, pieces broken off and cracks along it."
            }
            WearDecal::PaintWear => {
                "Wear over a painted line, 4 m of it: the paint faded and dirty, chipped \
                 through to the asphalt where wheels cross it. Lay it over a road's line."
            }
            WearDecal::GhostLine => {
                "An old lane line taken off when the road was re-striped, 4 m of it: \
                 ground off as a pale, rough, sunken scar with flecks of old paint, or \
                 painted out in black with the old line showing through."
            }
            WearDecal::BendSkids => {
                "Tyres sliding wide round a bend, 2.6 m of two broad scuffed bands 1.55 m \
                 apart, striped at a slant, the outer one darker, fading at both ends \
                 so they chain round a curve."
            }
            WearDecal::WheelRuts => {
                "A lane's two wheel paths worn darker and smoother by traffic, 6 m long \
                 and 1.7 m apart, sunk into shallow ruts, with oil drips down the middle."
            }
            WearDecal::Burnout => "Overlapping burnout loops of tire rubber, 4 m across.",
            WearDecal::OilStain => {
                "An oil leak about 1.8 m across, dark and soaked in, with a rainbow sheen \
                 where it's fresh and drips round it."
            }
            WearDecal::GravelDrift => {
                "Sand and gravel washed or blown onto the road in a drift 2.5 m across."
            }
            WearDecal::GravelFan => {
                "Gravel and dirt carried onto the asphalt where a dirt road meets it, \
                 5 m across: thick at its top edge, fanning out and thinning, drawn \
                 furthest down the wheel tracks."
            }
            WearDecal::DownspoutStain => {
                "The ground where a downspout pours out, its top edge against the \
                 wall, 1.4 m across: a splashed-out hollow, a washed channel of bare \
                 stones, a fan of pale silt, damp ground green with algae."
            }
            WearDecal::VehicleDebris => {
                "Debris from a crash or a truck, 2.5 m across: shreds of tire tread, \
                 broken glass and plastic, grit."
            }
            WearDecal::CurbGravel => {
                "Grit and gravel swept against a curb, 3 m long, thinning to single stones \
                 away from it. Its top edge goes against the curb."
            }
            WearDecal::CurbLeaves => {
                "Dirt washed against a curb with fallen leaves and twigs in it, 3 m long. \
                 Its top edge goes against the curb."
            }
            WearDecal::CurbLitter => {
                "Street litter against a curb, 3 m long: cans, paper, card, leaves, and the \
                 stains of storm runoff. Its top edge goes against the curb."
            }
            WearDecal::DirtTrail => {
                "A worn dirt trail 4 m long and about 1.5 m wide, trodden lower in the \
                 middle, its edges breaking up into the ground."
            }
            WearDecal::ThroughArrow => {
                "A through arrow 3 m long for a lane coming up to a junction, in worn white paint, pointing the way its traffic goes."
            }
            WearDecal::LeftArrow => {
                "A left-turn arrow for a turn lane, 2.4 m long, its shaft bending to a head straight across the lane, in worn white paint."
            }
            WearDecal::RightArrow => {
                "A right-turn arrow for a turn lane, 2.4 m long, its shaft bending to a head straight across the lane, in worn white paint."
            }
            WearDecal::ThroughLeftArrow => {
                "A through arrow 3 m long with a left turn off its shaft, for a lane that may go either way, in worn white paint."
            }
            WearDecal::ThroughRightArrow => {
                "A through arrow 3 m long with a right turn off its shaft, for a lane that may go either way, in worn white paint."
            }
            WearDecal::OnlyWord => {
                "The word ONLY across a lane in 2.4 m tall, narrow letters, read by drivers coming up to it, worn where the wheels run. Lay it behind a turn arrow."
            }
            WearDecal::StopWord => {
                "The word STOP across a lane in 2.4 m tall, narrow letters, read by drivers coming up to it, worn where the wheels run. Lay it before a stop line."
            }
            WearDecal::SchoolWord => {
                "The word SCHOOL across a lane in 2.4 m tall, narrow letters, read by drivers coming up to it, worn where the wheels run."
            }
            WearDecal::RailroadCrossing => {
                "A big X across a lane with an R either side of it, 6 m long, warning of a railroad crossing ahead, worn where the wheels run."
            }
            WearDecal::Sharrow => {
                "A shared-lane marking 3 m long: a bicycle lying along the lane with two chevrons ahead of it, where cyclists ride with the traffic."
            }
            WearDecal::YieldTeeth => {
                "A row of white triangles across a lane, pointing back at the traffic coming up to it, where it must give way."
            }
            WearDecal::LaneDiamond => {
                "A long white diamond outline in a lane kept for buses or cars with passengers, 3.9 m long."
            }
            WearDecal::LeftRightArrow => {
                "A lane arrow whose shaft splits into a left and a right turn, for a lane at a T junction that may turn either way, in worn white paint."
            }
            WearDecal::UTurnArrow => {
                "A U-turn arrow 2.4 m long, its shaft bending right round to the left to a head pointing back, in worn white paint."
            }
            WearDecal::MergeLeftArrow => {
                "A long curved arrow 4.2 m long sweeping to the left, where this lane ends and its traffic merges into the lane on its left."
            }
            WearDecal::MergeRightArrow => {
                "A long curved arrow 4.2 m long sweeping to the right, where this lane ends and its traffic merges into the lane on its right."
            }
        }
    }

    /// Its maps' paths in the project for the look `seed`, such as
    /// `assets/decals/AsphaltCracks-0000002a_color.png`.
    pub fn files(self, seed: u32) -> WearDecalFiles {
        let stem = format!("{}-{seed:08x}", self.name());
        let path = |suffix: &str| format!("{WEAR_DECAL_FOLDER}/{stem}_{suffix}");
        WearDecalFiles {
            color: path("color.png"),
            normal: path("normal.jpg"),
            roughness: path("roughness.jpg"),
            // Lossless: a JPEG's 8-pixel blocks stepped the edges of
            // cracks and holes in the parallax.
            height: path("height.png"),
            bank: self.bank_field().map(|field| {
                path(if field == bank::PATCH {
                    "raised.glb"
                } else if field == bank::STONES {
                    "stones.glb"
                } else {
                    "bank.glb"
                })
            }),
        }
    }

    /// The decal and look whose colour picture is at `path` (as
    /// [`files`](Self::files) names it), if any.
    pub fn from_picture(path: &str) -> Option<(WearDecal, u32)> {
        let stem = path
            .strip_prefix(WEAR_DECAL_FOLDER)?
            .strip_prefix('/')?
            .strip_suffix("_color.png")?;
        let (name, seed) = stem.rsplit_once('-')?;
        let decal = WearDecal::ALL
            .into_iter()
            .find(|decal| decal.name() == name)?;
        if seed.len() != 8 {
            return None;
        }
        Some((decal, u32::from_str_radix(seed, 16).ok()?))
    }

    /// Its real width and height in metres.
    fn metres(self) -> [f32; 2] {
        match self {
            WearDecal::AsphaltCracks
            | WearDecal::AlligatorCracks
            | WearDecal::SealedCracks
            | WearDecal::ConcreteCracks
            | WearDecal::Crosswalk => [3.0, 3.0],
            WearDecal::LengthwiseCracks => [4.0, 0.8],
            WearDecal::OpenPothole => [1.5, 1.2],
            WearDecal::SealedPatch => [1.8, 1.4],
            WearDecal::ColdPatch => [1.6, 1.3],
            WearDecal::TrenchPatch => [3.0, 1.4],
            WearDecal::CrumbledEdge => [3.0, 0.6],
            WearDecal::WhiteLine => [4.0, 0.3],
            WearDecal::YellowLine => [4.0, 0.45],
            WearDecal::SkidMarks => [6.0, 2.4],
            WearDecal::WheelRuts => [6.0, 2.8],
            WearDecal::GhostLine => [4.0, 0.6],
            WearDecal::PaintWear => [4.0, 0.5],
            WearDecal::BendSkids => [2.6, 2.6],
            WearDecal::Burnout => [4.0, 4.0],
            WearDecal::OilStain => [1.8, 1.8],
            WearDecal::GravelDrift | WearDecal::VehicleDebris => [2.5, 2.5],
            WearDecal::GravelFan => [5.0, 4.0],
            WearDecal::DownspoutStain => [1.4, 1.2],
            WearDecal::CurbGravel | WearDecal::CurbLeaves => [3.0, 0.75],
            WearDecal::CurbLitter => [3.0, 0.9],
            WearDecal::DirtTrail => [4.0, 2.0],
            WearDecal::ThroughArrow => [3.0, 1.1],
            WearDecal::LeftArrow => [2.4, 1.9],
            WearDecal::RightArrow => [2.4, 1.9],
            WearDecal::ThroughLeftArrow => [3.0, 2.1],
            WearDecal::ThroughRightArrow => [3.0, 2.1],
            WearDecal::OnlyWord => symbols::word_metres(4),
            WearDecal::StopWord => symbols::word_metres(4),
            WearDecal::SchoolWord => symbols::word_metres(6),
            WearDecal::RailroadCrossing => [6.0, 3.0],
            WearDecal::Sharrow => [3.0, 1.0],
            WearDecal::YieldTeeth => [0.8, 3.8],
            WearDecal::LaneDiamond => [3.9, 1.1],
            WearDecal::LeftRightArrow => [2.4, 3.1],
            WearDecal::UTurnArrow => [2.4, 1.7],
            WearDecal::MergeLeftArrow | WearDecal::MergeRightArrow => [4.2, 1.7],
        }
    }

    /// Its real width and height in units: the picture's width runs along
    /// a road, a track or a curb, for those that lie along one.
    pub fn size(self) -> [f32; 2] {
        self.metres().map(|m| m * UNITS_A_METRE)
    }

    /// Metres its height map's darkest point lies below the surface.
    fn depth_metres(self) -> f32 {
        match self {
            WearDecal::AsphaltCracks => 0.045,
            WearDecal::LengthwiseCracks => 0.035,
            WearDecal::AlligatorCracks => 0.04,
            WearDecal::SealedCracks => 0.02,
            WearDecal::ConcreteCracks => 0.035,
            WearDecal::OpenPothole => 0.08,
            WearDecal::SealedPatch => 0.02,
            WearDecal::ColdPatch => 0.02,
            WearDecal::TrenchPatch => 0.03,
            WearDecal::CrumbledEdge => 0.03,
            WearDecal::WhiteLine | WearDecal::YellowLine | WearDecal::Crosswalk => 0.006,
            WearDecal::GhostLine => 0.003,
            WearDecal::PaintWear => 0.002,
            WearDecal::SkidMarks | WearDecal::BendSkids | WearDecal::Burnout => 0.0,
            WearDecal::WheelRuts => 0.015,
            WearDecal::OilStain => 0.004,
            WearDecal::GravelDrift | WearDecal::GravelFan => 0.01,
            WearDecal::DownspoutStain => 0.035,
            WearDecal::VehicleDebris => 0.008,
            WearDecal::CurbGravel | WearDecal::CurbLeaves | WearDecal::CurbLitter => 0.012,
            WearDecal::DirtTrail => 0.07,
            WearDecal::ThroughArrow
            | WearDecal::LeftArrow
            | WearDecal::RightArrow
            | WearDecal::ThroughLeftArrow
            | WearDecal::ThroughRightArrow
            | WearDecal::OnlyWord
            | WearDecal::StopWord
            | WearDecal::SchoolWord
            | WearDecal::RailroadCrossing
            | WearDecal::Sharrow
            | WearDecal::YieldTeeth
            | WearDecal::LaneDiamond
            | WearDecal::LeftRightArrow
            | WearDecal::UTurnArrow
            | WearDecal::MergeLeftArrow
            | WearDecal::MergeRightArrow => 0.006,
        }
    }

    /// Units its height map's darkest point lies below the surface (its
    /// `Depth`): how deep a crack, a pothole or a trail's middle is.
    pub fn depth(self) -> f32 {
        self.depth_metres() * UNITS_A_METRE
    }

    /// Whether its picture's top edge goes against a curb (the box's +Y):
    /// what gathers along one.
    pub fn against_curb(self) -> bool {
        matches!(
            self,
            WearDecal::CurbGravel
                | WearDecal::CurbLeaves
                | WearDecal::CurbLitter
                | WearDecal::CrumbledEdge
        )
    }

    /// Whether it heaps a real mesh up off the ground under its 3D pieces
    /// ([`WearMaps::bank`]): a bank of dirt against the curb, or a repair
    /// standing proud of the road.
    pub fn has_bank(self) -> bool {
        self.bank_field().is_some()
    }

    /// The kind of mesh it heaps, if any.
    fn bank_field(self) -> Option<bank::Field> {
        match self {
            WearDecal::CurbLeaves => Some(bank::CURB_BANK),
            WearDecal::SealedCracks
            | WearDecal::SealedPatch
            | WearDecal::ColdPatch
            | WearDecal::TrenchPatch => Some(bank::PATCH),
            WearDecal::GravelFan | WearDecal::GravelDrift => Some(bank::STONES),
            _ => None,
        }
    }

    /// Whether curled 3D leaves lie on its bank, cut out of one shared
    /// picture ([`leaf_card_maps`]).
    pub fn has_leaf_cards(self) -> bool {
        self == WearDecal::CurbLeaves
    }

    /// Whether it darkens the foot of the curb behind it with a damp band
    /// ([`curb_foot`]).
    pub fn has_curb_foot(self) -> bool {
        self == WearDecal::CurbLeaves
    }

    /// Whether its width is meant to run along a road or a path (so it
    /// shouldn't be turned at random): lines, crosswalks, tracks, curbs
    /// and trails.
    pub fn runs_along(self) -> bool {
        matches!(
            self,
            WearDecal::LengthwiseCracks
                | WearDecal::WhiteLine
                | WearDecal::YellowLine
                | WearDecal::Crosswalk
                | WearDecal::GhostLine
                | WearDecal::PaintWear
                | WearDecal::CrumbledEdge
                | WearDecal::SkidMarks
                | WearDecal::WheelRuts
                | WearDecal::BendSkids
                | WearDecal::CurbGravel
                | WearDecal::CurbLeaves
                | WearDecal::CurbLitter
                | WearDecal::DirtTrail
        ) || self.group() == WearGroup::PavementMarkings
    }

    /// How deep its box is, in units: 35% of its longer side, from 1 to 4
    /// (as the Scatter pane's decals), deep enough to follow a bumpy road
    /// without reaching a curb's top.
    pub fn box_depth(self) -> f32 {
        let [width, height] = self.size();
        (width.max(height) * 0.35).clamp(1.0, 4.0)
    }

    /// The 3D pieces laid over it, where a flat picture can't stand up off
    /// the ground: the bank of silt heaped against the curb (its look's
    /// own mesh, [`WearDecalFiles::bank`]) and fallen leaves on it (the
    /// ground plants' leaf litter and twigs, `assets/plants/`). The decal
    /// does the stain and the flat leaves, these the height. Empty for
    /// most kinds. The same `seed` and `scale` give the same pieces.
    pub fn props(self, seed: u32, scale: f32) -> Vec<WearProp> {
        let [length, depth] = self.size().map(|side| side * scale);
        let mut props = Vec::new();
        if let (Some(bank), Some(field)) = (self.files(seed).bank, self.bank_field()) {
            // Its box: the picture's width, out from the top edge (the
            // curb's), from under the ground to its highest point.
            let reach = depth * field.reach;
            props.push(WearProp {
                model: bank,
                along: 0.0,
                toward_top: depth / 2.0 - reach / 2.0,
                turn: 0.0,
                scale,
                rise: (field.top - field.sink) / 2.0 / (field.top + field.sink),
            });
        }
        if self != WearDecal::CurbLeaves {
            return props;
        }
        let mut rng = Rng::new(u64::from(seed) ^ 0x1eaf, 0);
        // Drifts at their own size (real leaves, 5 to 12 cm), overlapping
        // into a heap along the curb (the top edge): each drift's far side
        // tucks in under the curb, its near side spills onto the road.
        let mut along = -length / 2.0 + LITTER_ACROSS * 0.4 * scale;
        while along < length / 2.0 - LITTER_ACROSS * 0.4 * scale {
            // Fewer and smaller towards the ends, as the pile tapers.
            let end = 1.0 - along.abs() / (length / 2.0);
            let taper = (end / 0.35).clamp(0.0, 1.0);
            if rng.unit() < 0.25 + 0.6 * taper {
                let size = scale * rng.range(0.85, 1.15) * (0.55 + 0.45 * taper);
                let half = LITTER_ACROSS * size / 2.0;
                // How far it reaches out from the curb.
                let reach = depth * rng.range(0.35, 0.75) * (0.6 + 0.4 * taper);
                props.push(WearProp {
                    model: LEAF_LITTER.to_owned(),
                    along: along + rng.range(-0.15, 0.15) * LITTER_ACROSS,
                    toward_top: depth / 2.0 - reach + half,
                    turn: rng.range(0.0, std::f32::consts::TAU),
                    scale: size,
                    rise: LITTER_RISE,
                });
            }
            along += LITTER_ACROSS * rng.range(0.28, 0.45) * scale;
        }
        for _ in 0..1 + rng.below(2) {
            props.push(WearProp {
                model: TWIGS.to_owned(),
                along: rng.range(-0.4, 0.4) * length,
                toward_top: rng.range(0.0, 0.35) * depth,
                turn: rng.range(0.0, std::f32::consts::TAU),
                scale: scale * rng.range(0.6, 0.9),
                rise: LITTER_RISE,
            });
        }
        props
    }

    /// The size in units of its look's own mesh (the bank or the raised
    /// repair, [`WearDecalFiles::bank`]) at `scale`, for one that has one:
    /// the same for every look (the picture's width, its field's reach of
    /// its height, from its sink under the ground to its top), so it can be
    /// placed without reading the file.
    pub fn mesh_size(self, scale: f32) -> Option<[f32; 3]> {
        let field = self.bank_field()?;
        let [length, depth] = self.size().map(|side| side * scale);
        Some([
            length,
            (field.top + field.sink) * UNITS_A_METRE * scale,
            depth * field.reach,
        ])
    }

    /// The ProjectedDecal properties that make its look `seed`, but for
    /// where it is (`Position`, `Orientation`): its maps, size and depth.
    /// `scale` multiplies its real size.
    pub fn properties(self, seed: u32, scale: f32) -> Vec<(&'static str, Value)> {
        let files = self.files(seed);
        let [width, height] = self.size().map(|side| side * scale);
        let string = |path: String| Value::String(path);
        vec![
            ("Texture", string(files.color)),
            ("NormalMap", string(files.normal)),
            ("RoughnessMap", string(files.roughness)),
            ("HeightMap", string(files.height)),
            ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
            (
                "Size",
                Value::Vector3(Vector3::new(width, height, self.box_depth())),
            ),
            ("Depth", Value::Number(f64::from(self.depth() * scale))),
        ]
    }

    /// Its look `seed`'s four maps, made from `grounds`' photos. The same
    /// seed always gives the same maps.
    pub fn generate(self, seed: u32, grounds: &Grounds) -> WearMaps {
        let [w, h] = self.metres();
        let index = WearDecal::ALL
            .iter()
            .position(|&decal| decal == self)
            .unwrap_or(0);
        let mut canvas = Canvas::new(
            w,
            h,
            METRES_A_PIXEL,
            u64::from(seed) ^ ((index as u64) << 40),
        );
        let depth = self.depth_metres().max(0.002);
        match self {
            WearDecal::AsphaltCracks => cracks::asphalt_cracks(&mut canvas, grounds, depth),
            WearDecal::LengthwiseCracks => cracks::lengthwise_cracks(&mut canvas, grounds, depth),
            WearDecal::AlligatorCracks => cracks::alligator_cracks(&mut canvas, grounds, depth),
            WearDecal::SealedCracks => cracks::sealed_cracks(&mut canvas, grounds, depth),
            WearDecal::ConcreteCracks => cracks::concrete_cracks(&mut canvas, grounds, depth),
            WearDecal::OpenPothole => repairs::open_pothole(&mut canvas, grounds, depth),
            WearDecal::SealedPatch => repairs::sealed_patch(&mut canvas, grounds, depth),
            WearDecal::ColdPatch => repairs::cold_patch(&mut canvas, grounds, depth),
            WearDecal::TrenchPatch => repairs::trench_patch(&mut canvas, grounds, depth),
            WearDecal::CrumbledEdge => repairs::crumbled_edge(&mut canvas, grounds, depth),
            WearDecal::WhiteLine => markings::lane_line(&mut canvas, grounds, depth, false),
            WearDecal::YellowLine => markings::lane_line(&mut canvas, grounds, depth, true),
            WearDecal::Crosswalk => markings::crosswalk(&mut canvas, grounds, depth),
            WearDecal::GhostLine => {
                markings::ghost_line(&mut canvas, grounds, depth, ghost_dashed(seed))
            }
            WearDecal::PaintWear => markings::paint_wear(&mut canvas, grounds, depth),
            WearDecal::SkidMarks => markings::skid_marks(&mut canvas, grounds),
            WearDecal::WheelRuts => markings::wheel_ruts(&mut canvas, grounds, depth),
            WearDecal::BendSkids => markings::bend_skids(&mut canvas, grounds),
            WearDecal::Burnout => markings::burnout(&mut canvas, grounds),
            WearDecal::OilStain => markings::oil_stain(&mut canvas, grounds),
            WearDecal::GravelDrift => litter::gravel_drift(&mut canvas, grounds),
            WearDecal::GravelFan => litter::gravel_fan(&mut canvas, grounds),
            WearDecal::DownspoutStain => litter::downspout_stain(&mut canvas, grounds, depth),
            WearDecal::VehicleDebris => litter::vehicle_debris(&mut canvas, grounds),
            WearDecal::CurbGravel => litter::curb_gravel(&mut canvas, grounds),
            WearDecal::CurbLeaves => litter::curb_leaves(&mut canvas, grounds),
            WearDecal::CurbLitter => litter::curb_litter(&mut canvas, grounds),
            WearDecal::DirtTrail => litter::dirt_trail(&mut canvas, grounds, depth),
            marking => {
                let (w, h) = (canvas.width_m(), canvas.height_m());
                let (parts, across) = match marking {
                    WearDecal::ThroughArrow => (symbols::through_arrow(w, h), false),
                    WearDecal::LeftArrow => (symbols::turn_arrow(w, h, false), false),
                    WearDecal::RightArrow => (symbols::turn_arrow(w, h, true), false),
                    WearDecal::ThroughLeftArrow => {
                        (symbols::through_turn_arrow(w, h, false), false)
                    }
                    WearDecal::ThroughRightArrow => {
                        (symbols::through_turn_arrow(w, h, true), false)
                    }
                    WearDecal::OnlyWord => (symbols::word("ONLY", symbols::MARGIN, h), true),
                    WearDecal::StopWord => (symbols::word("STOP", symbols::MARGIN, h), true),
                    WearDecal::SchoolWord => (symbols::word("SCHOOL", symbols::MARGIN, h), true),
                    WearDecal::RailroadCrossing => (symbols::railroad(w, h), true),
                    WearDecal::Sharrow => (symbols::sharrow(w, h), false),
                    WearDecal::YieldTeeth => (symbols::yield_teeth(w, h), true),
                    WearDecal::LaneDiamond => (symbols::diamond(w, h), false),
                    WearDecal::LeftRightArrow => (symbols::left_right_arrow(w, h), false),
                    WearDecal::UTurnArrow => (symbols::u_turn_arrow(w, h), false),
                    WearDecal::MergeLeftArrow => (symbols::merge_arrow(w, h, false), false),
                    WearDecal::MergeRightArrow => (symbols::merge_arrow(w, h, true), false),
                    _ => (Vec::new(), false),
                };
                symbols::paint_symbol(
                    &mut canvas,
                    grounds,
                    depth,
                    &parts,
                    across,
                    marking_wear(seed),
                );
            }
        }
        let bank = if self.has_leaf_cards() {
            // Curled 3D leaves on the bank, the ground shaded under them.
            let reach = canvas.height_m() * bank::REACH;
            let cards = leaf_cards::place(&canvas, reach, u64::from(seed) ^ 0x1eaf_ca5d);
            leaf_cards::shade_under(&mut canvas, &cards);
            canvas.fade_border(0.04, canvas.mpp * 3.0);
            bank::levels(&canvas, &cards, bank::CURB_BANK)
        } else if self.bank_field() == Some(bank::STONES) {
            // Loose stones lying on it.
            canvas.fade_border(0.04, 0.04);
            bank::pebble_levels(&canvas, bank::STONES)
        } else if let Some(field) = self.bank_field() {
            // A repair standing proud of the road.
            canvas.fade_border(0.04, 0.04);
            bank::levels(&canvas, &[], field)
        } else {
            // One against a curb reaches right to it.
            let top = if self.against_curb() {
                canvas.mpp * 3.0
            } else {
                0.04
            };
            canvas.fade_border(0.04, top);
            Vec::new()
        };
        WearMaps {
            bank,
            ..canvas.finish()
        }
    }
}

/// Metres a generated picture's pixel covers (2.5 mm): a 3 m decal is
/// 1200 pixels across.
const METRES_A_PIXEL: f32 = 0.0025;

/// The `Orientation` (degrees) of a decal lying on a surface facing
/// `normal`: its front (-Z, the way its picture faces) is `normal`, and
/// its box's X runs along `width_along` (flattened onto the surface). Its
/// top edge (+Y) is then `-normal × width_along`. Seen from the front the
/// picture's right-hand side is its -X.
pub fn orientation_on(normal: Vec3, width_along: Vec3) -> Vector3 {
    let normal = normal.normalize_or(Vec3::Y);
    let x = (width_along - normal * width_along.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let z = -normal;
    let y = z.cross(x);
    orientation_from_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, z)))
}

/// How many ages a pavement marking's looks come in, from fresh to
/// faded: a look's seed's last bits say which ([`marking_look`]).
pub const MARKING_AGES: u32 = 4;

/// Look `seed` of a pavement marking aged to match a road `wear` (its
/// `Wear`, 0 to 1) old: fresh at 0, faded and peeling at 1, so a road's
/// markings age with the rest of it.
pub fn marking_look(seed: u32, wear: f32) -> u32 {
    let age = (wear.clamp(0.0, 1.0) * (MARKING_AGES - 1) as f32).round() as u32;
    (seed & !(MARKING_AGES - 1)) | age
}

/// How worn (0 to 1) a pavement marking's look `seed` is.
pub fn marking_wear(seed: u32) -> f32 {
    (seed % MARKING_AGES) as f32 / (MARKING_AGES - 1) as f32
}

/// A pavement marking `kind` (a lane arrow, a word or another of
/// [`WearGroup::PavementMarkings`]) lying on a road whose surface faces
/// `up` at `middle` (the middle of the marking, on the surface), pointing
/// the way traffic drives, `toward`, and read by drivers going that way.
/// `seed` picks its look and `wear` (the road's `Wear`) its age. Its real
/// size; flat paint, never raised.
pub fn lane_arrow(
    kind: WearDecal,
    middle: Vec3,
    toward: Vec3,
    up: Vec3,
    seed: u32,
    wear: f32,
) -> PlacedWear {
    PlacedWear {
        decal: kind,
        seed: marking_look(seed, wear),
        position: middle,
        // The picture's +X (its tip, a word's tops) is the box's -X.
        orientation: orientation_on(up, -toward),
        scale: 1.0,
    }
}

/// Units between a lane arrow and the ONLY that goes with it, end to end:
/// four times the letters' height, the least the marking manual gives
/// between the lines of a message.
pub const ONLY_GAP: f32 = 4.0 * symbols::LETTER_TALL * UNITS_A_METRE;

/// A lane arrow `kind` at `middle` (as [`lane_arrow`]) with the word ONLY
/// before it, so a driver reads ONLY first and then the arrow, as the
/// marking manual's examples and real turn lanes have it: `[ONLY, arrow]`.
pub fn arrow_with_only(
    kind: WearDecal,
    middle: Vec3,
    toward: Vec3,
    up: Vec3,
    seed: u32,
    wear: f32,
) -> [PlacedWear; 2] {
    let toward = toward.normalize_or_zero();
    let long = |decal: WearDecal| decal.size()[0];
    let back = (long(kind) + long(WearDecal::OnlyWord)) / 2.0 + ONLY_GAP;
    [
        lane_arrow(
            WearDecal::OnlyWord,
            middle - toward * back,
            toward,
            up,
            seed.wrapping_add(MARKING_AGES),
            wear,
        ),
        lane_arrow(kind, middle, toward, up, seed, wear),
    ]
}

/// The ground plants' drift of fallen leaves (`assets/plants/`).
pub const LEAF_LITTER: &str = "assets/plants/LeafLitter.glb";
/// About how wide [`LEAF_LITTER`]'s drift is, in units (a metre).
const LITTER_ACROSS: f32 = 2.8;
/// Fallen twigs.
pub const TWIGS: &str = "assets/plants/Twigs.glb";

/// A 3D piece laid over a wear decal ([`WearDecal::props`]), in the
/// decal's own frame (units): `along` its width (its box's X), `toward_top`
/// toward its picture's top edge (+Y, against the curb), turned `turn`
/// radians about the surface's normal, `scale` times its model's own size,
/// its middle `rise` of its height above the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct WearProp {
    pub model: String,
    pub along: f32,
    pub toward_top: f32,
    pub turn: f32,
    pub scale: f32,
    pub rise: f32,
}

impl WearProp {
    /// What its part is called: `DirtBank`, `RaisedPatch`, or its
    /// model's name.
    pub fn name(&self) -> &str {
        if self.model.ends_with("_bank.glb") {
            return "DirtBank";
        }
        if self.model.ends_with("_raised.glb") {
            return "RaisedPatch";
        }
        if self.model.ends_with("_stones.glb") {
            return "LooseStones";
        }
        let file = self.model.rsplit('/').next().unwrap_or(&self.model);
        file.strip_suffix(".glb").unwrap_or(file)
    }
}

/// Leaf litter and twigs sit with their middle this share of their height
/// above the ground: sunk a little, so their edges meet it.
const LITTER_RISE: f32 = 0.4;

/// How far a decal with 3D pieces over it reaches above the ground, in
/// units (2 cm): it paints the ground and the pieces' feet, not the leaves
/// standing up off it, which would look pasted flat.
pub const ABOVE_PROPS: f32 = 0.06;

/// Its box this deep, all but [`ABOVE_PROPS`] of it under the ground,
/// for uneven ground below.
const UNDER_PROPS_BOX: f32 = 0.6;

/// Moves a wear decal's box (its `Position` and `Size` among `properties`,
/// lying on a surface facing `normal`) down, so its top is just above the
/// ground and it doesn't paint the 3D pieces over it.
pub fn keep_off_props(properties: &mut [(&'static str, Value)], normal: Vec3) {
    let normal = normal.normalize_or(Vec3::Y);
    for (name, value) in properties.iter_mut() {
        match (*name, value) {
            ("Size", Value::Vector3(size)) => size.z = UNDER_PROPS_BOX,
            ("Position", Value::Vector3(at)) => {
                let down = normal * (UNDER_PROPS_BOX / 2.0 - ABOVE_PROPS);
                *at = Vector3::new(at.x - down.x, at.y - down.y, at.z - down.z);
            }
            _ => {}
        }
    }
}

/// The MeshPart properties of a wear decal's 3D pieces ([`WearDecal::props`])
/// for a decal lying at `centre` on a surface facing `normal`, its width
/// along `width_along`. `size_of` gives a model's size in its file; a
/// piece whose model can't be read is left out.
pub fn prop_parts(
    props: &[WearProp],
    centre: Vec3,
    normal: Vec3,
    width_along: Vec3,
    size_of: impl Fn(&str) -> Option<[f32; 3]>,
) -> Vec<Vec<(&'static str, Value)>> {
    let normal = normal.normalize_or(Vec3::Y);
    let x = (width_along - normal * width_along.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    // The decal's picture's top edge (+Y of its box, whose +Z goes in).
    let top = (-normal).cross(x);
    props
        .iter()
        .filter_map(|prop| {
            let size = Vec3::from_array(size_of(&prop.model)?) * prop.scale;
            let (sin, cos) = prop.turn.sin_cos();
            let model_x = x * cos + top * sin;
            let rotation =
                Quat::from_mat3(&Mat3::from_cols(model_x, normal, model_x.cross(normal)));
            let middle =
                centre + x * prop.along + top * prop.toward_top + normal * (size.y * prop.rise);
            Some(vec![
                ("MeshId", Value::String(prop.model.clone())),
                ("Size", Value::Vector3(Vector3::new(size.x, size.y, size.z))),
                (
                    "Position",
                    Value::Vector3(Vector3::new(middle.x, middle.y, middle.z)),
                ),
                (
                    "Orientation",
                    Value::Vector3(orientation_from_rotation(rotation)),
                ),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                // Leaves a few centimetres high are finer than a shadow
                // map: their own shadows only blot them dark.
                ("CastShadow", Value::Bool(false)),
            ])
        })
        .collect()
}

/// The ProjectedDecal properties of the damp band up the curb's foot
/// behind `decal` (for one that has one, [`WearDecal::has_curb_foot`])
/// lying at `centre` on a surface facing `normal`, its width along
/// `width_along`, `scale` times its real size: it faces out of the curb's
/// face, along the decal's top edge, from just under the ground to about
/// 12 cm up (its own picture, [`curb_foot_maps`]).
pub fn curb_foot(
    decal: WearDecal,
    scale: f32,
    centre: Vec3,
    normal: Vec3,
    width_along: Vec3,
) -> Option<Vec<(&'static str, Value)>> {
    if !decal.has_curb_foot() {
        return None;
    }
    let normal = normal.normalize_or(Vec3::Y);
    let [width, height] = decal.size().map(|side| side * scale);
    let (middle, front) = curb_foot::placed(centre, normal, width_along, height / 2.0);
    let string = |path: &str| Value::String(path.to_owned());
    Some(vec![
        ("Texture", string(CURB_FOOT_COLOR)),
        ("NormalMap", string(CURB_FOOT_NORMAL)),
        ("RoughnessMap", string(CURB_FOOT_ROUGHNESS)),
        ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
        (
            "Size",
            Value::Vector3(Vector3::new(
                width,
                curb_foot::HIGH * UNITS_A_METRE,
                curb_foot::DEEP * UNITS_A_METRE,
            )),
        ),
        ("Depth", Value::Number(0.0)),
        (
            "Position",
            Value::Vector3(Vector3::new(middle.x, middle.y, middle.z)),
        ),
        (
            "Orientation",
            Value::Vector3(orientation_on(front, width_along)),
        ),
    ])
}

/// What wears a stretch of road or path ([`wear_along`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wear {
    /// On the road's surface: mostly asphalt cracks, with pothole patches,
    /// tyre marks along the way and oil stains.
    Asphalt,
    /// Along both edges, against the curbs: gravel and leaves, their top
    /// edge to the curb.
    Gutter,
    /// A worn dirt trail down the middle, as wide as the path.
    Trail,
}

/// One wear decal [`wear_along`] places.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedWear {
    pub decal: WearDecal,
    /// Which of its looks ([`WearDecal::generate`]).
    pub seed: u32,
    /// The middle of its box, on the line's surface.
    pub position: Vec3,
    /// Degrees, as the `Orientation` property.
    pub orientation: Vector3,
    /// Its size against its real size.
    pub scale: f32,
}

impl PlacedWear {
    /// Every ProjectedDecal property that makes it. One with 3D pieces
    /// ([`WearDecal::props`]) has its box moved down off them
    /// ([`keep_off_props`]).
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let mut properties = self.decal.properties(self.seed, self.scale);
        let at = self.position;
        properties.push(("Position", Value::Vector3(Vector3::new(at.x, at.y, at.z))));
        properties.push(("Orientation", Value::Vector3(self.orientation)));
        if !self.decal.props(self.seed, self.scale).is_empty() {
            keep_off_props(&mut properties, self.axes().1);
        }
        properties
    }

    /// The MeshPart properties of its 3D pieces ([`WearDecal::props`],
    /// [`prop_parts`]); none for most kinds. `size_of` gives a model's
    /// size in its file (such as `Assets::model_blocking(..).size`).
    pub fn prop_parts(
        &self,
        size_of: impl Fn(&str) -> Option<[f32; 3]>,
    ) -> Vec<Vec<(&'static str, Value)>> {
        let props = self.decal.props(self.seed, self.scale);
        let (width_along, normal) = self.axes();
        prop_parts(&props, self.position, normal, width_along, size_of)
    }

    /// The MeshPart properties of the pieces a road lays with it without
    /// reading any file: its look's own mesh (the bank or the raised
    /// repair, [`WearDecal::mesh_size`]), not the plants' leaf litter, whose
    /// size is in its file. Each with its part's name.
    pub fn road_parts(&self) -> Vec<(&'static str, Vec<(&'static str, Value)>)> {
        let props: Vec<WearProp> = self
            .decal
            .props(self.seed, self.scale)
            .into_iter()
            .filter(|prop| prop.model.starts_with("assets/decals/"))
            .collect();
        let size = self.decal.mesh_size(1.0);
        let (width_along, normal) = self.axes();
        let parts = prop_parts(&props, self.position, normal, width_along, |_| size);
        props
            .iter()
            .map(|prop| match prop.name() {
                "DirtBank" => "DirtBank",
                "LooseStones" => "LooseStones",
                _ => "RaisedPatch",
            })
            .zip(parts)
            .collect()
    }

    /// The ProjectedDecal properties of the damp band up the curb's foot
    /// behind it ([`curb_foot`]), for one that has one.
    pub fn curb_foot(&self) -> Option<Vec<(&'static str, Value)>> {
        let (width_along, normal) = self.axes();
        curb_foot(self.decal, self.scale, self.position, normal, width_along)
    }

    /// The way its width runs and the surface's normal, from its
    /// `Orientation` (its box's X, and its front, -Z).
    fn axes(&self) -> (Vec3, Vec3) {
        let o = self.orientation;
        let rotation = crate::rotation_from_orientation(Vec3::new(o.x, o.y, o.z));
        (rotation * Vec3::X, -(rotation * Vec3::Z))
    }
}

/// The asphalt's mix at `wear` (0 to 1): each decal and its weight. A
/// lightly used road has stains, the odd crack and its cracks sealed; an
/// aged one cracks, is patched and starts to craze; a deteriorated one is
/// left to crumble: crazed, potholed, cold-patched, its sealing given up.
fn asphalt_mix(wear: f32) -> [(WearDecal, f32); 12] {
    let ramp = |from: f32, to: f32| {
        let t = ((wear - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let neglect = ramp(0.75, 1.0);
    [
        // Fine cracks along it; the strong, branching ones mostly once
        // it's left to go.
        (WearDecal::LengthwiseCracks, 1.4 * ramp(0.1, 0.4)),
        (
            WearDecal::AsphaltCracks,
            0.6 * ramp(0.3, 0.6) + 1.6 * neglect,
        ),
        (WearDecal::AlligatorCracks, ramp(0.35, 0.7) + 1.5 * neglect),
        (
            WearDecal::SealedCracks,
            1.5 * ramp(0.1, 0.35) * (1.0 - 0.6 * neglect),
        ),
        (
            WearDecal::OpenPothole,
            0.5 * ramp(0.45, 0.7) + 1.2 * neglect,
        ),
        (WearDecal::SealedPatch, ramp(0.2, 0.5)),
        (WearDecal::ColdPatch, 0.6 * ramp(0.4, 0.7) + 1.0 * neglect),
        (WearDecal::TrenchPatch, 0.4 * ramp(0.15, 0.4)),
        (WearDecal::SkidMarks, 0.5),
        (WearDecal::OilStain, 1.2),
        (WearDecal::GravelDrift, 0.4 * ramp(0.3, 0.7)),
        (WearDecal::VehicleDebris, 0.2),
    ]
}

/// How old and worn a road looks, as one choice: each sets its
/// `Wear` and `TireWear` ([`Condition::wear`], [`Condition::tire_wear`]),
/// and its wear sets the mix of cracks, repairs and stains
/// ([`wear_along`], [`crack_lines`]), so a road's condition is read back
/// from its `Wear` ([`Condition::of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Condition {
    /// Fresh asphalt: barely a stain.
    #[default]
    New,
    /// A few years on: light wheel paths, stains, the odd crack, sealed.
    LightlyUsed,
    /// Cracked along its wheel paths, joints and edges, patched here and
    /// there, its wheel paths dark.
    Aged,
    /// Left to crumble: crazed, potholed and cold-patched.
    Deteriorated,
}

impl Condition {
    /// Every condition, newest first.
    pub const ALL: [Condition; 4] = [
        Condition::New,
        Condition::LightlyUsed,
        Condition::Aged,
        Condition::Deteriorated,
    ];

    /// Its `Wear` (0 to 1).
    pub fn wear(self) -> f64 {
        match self {
            Condition::New => 0.0,
            Condition::LightlyUsed => 0.25,
            Condition::Aged => 0.6,
            Condition::Deteriorated => 0.95,
        }
    }

    /// Its `TireWear` (0 to 1).
    pub fn tire_wear(self) -> f64 {
        match self {
            Condition::New => 0.5,
            Condition::LightlyUsed => 0.4,
            Condition::Aged => 0.6,
            Condition::Deteriorated => 0.8,
        }
    }

    /// The condition a road worn `wear` (0 to 1) is nearest.
    pub fn of(wear: f64) -> Condition {
        Condition::ALL
            .into_iter()
            .min_by(|a, b| (a.wear() - wear).abs().total_cmp(&(b.wear() - wear).abs()))
            .unwrap_or_default()
    }
}

/// What gathers against a curb, and its weight.
const GUTTER_MIX: [(WearDecal, f32); 3] = [
    (WearDecal::CurbGravel, 1.0),
    (WearDecal::CurbLeaves, 1.0),
    (WearDecal::CurbLitter, 0.6),
];

/// How many looks of each decal one road uses, so a long road writes a
/// handful of files, not one for each decal.
pub const LOOKS_A_ROAD: u32 = 4;

/// Look `k` (below [`LOOKS_A_ROAD`]) of `decal` for the road seeded
/// `seed`.
pub fn road_look(decal: WearDecal, seed: u64, k: u32) -> u32 {
    let index = WearDecal::ALL.iter().position(|&d| d == decal).unwrap_or(0) as u64;
    let mut rng = Rng::new(seed ^ 0x5EED_DECA_1000, index * 16 + u64::from(k));
    rng.next() as u32
}

/// One of `mix`'s decals, by weight.
fn pick(rng: &mut Rng, mix: &[(WearDecal, f32)]) -> WearDecal {
    let total: f32 = mix.iter().map(|(_, weight)| weight).sum();
    let mut left = rng.range(0.0, total);
    mix.iter()
        .find(|(_, weight)| {
            left -= weight;
            left < 0.0
        })
        .map_or(mix[0].0, |(decal, _)| *decal)
}

/// Units between the places [`Wear::Asphalt`] may put a decal.
const ASPHALT_STEP: f32 = 10.0;

/// A line's point `distance` units along it, and its direction there.
fn point_along(line: &[Vec3], lengths: &[f32], distance: f32) -> (Vec3, Vec3) {
    let i = lengths
        .partition_point(|&length| length <= distance)
        .clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let span = (lengths[i] - lengths[i - 1]).max(1e-6);
    let t = ((distance - lengths[i - 1]) / span).clamp(0.0, 1.0);
    (a.lerp(b, t), (b - a).normalize_or(Vec3::X))
}

/// Wear decals along `line` (a road's or path's middle, on its surface,
/// such as `paths::road_line`'s points), `width` units across. `amount`
/// (0 to 1) is how worn it is: the share of places that get a decal. The
/// same `seed` gives the same decals.
///
/// Each decal faces up off the line's slope. Mind the renderer's limits
/// (`docs/rendering/decals.md`): Medium draws only the nearest 128 within
/// 150 units, and a fully worn gutter puts about 35 decals on each 150
/// units of road.
pub fn wear_along(
    line: &[Vec3],
    width: f32,
    wear: Wear,
    amount: f32,
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    if line.len() < 2 || amount <= 0.0 || width.is_nan() || width <= 0.0 {
        return placed;
    }
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    // The surface's frame at a point: along the line, to its right and up
    // off its slope.
    let frame = |distance: f32| {
        let (at, along) = point_along(line, &lengths, distance);
        let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
        let up = right.cross(along).normalize_or(Vec3::Y);
        (at, along, right, up)
    };
    match wear {
        Wear::Asphalt => {
            let mix = asphalt_mix(amount);
            // A road left to crumble has more of it, closer together.
            let neglect = smooth01((amount - 0.75) / 0.25);
            let step = ASPHALT_STEP / (1.0 + 1.5 * neglect);
            let slots = (total / step).floor() as u64;
            for index in 0..slots {
                let mut rng = Rng::new(seed, index);
                if rng.unit() >= amount {
                    continue;
                }
                let decal = pick(&mut rng, &mix);
                let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
                let [w, h] = decal.size();
                // No wider than the road leaves room for.
                let scale = rng.range(0.8, 1.2).min(width * 0.9 / w.max(h)).max(0.1);
                let reach = (width - w.max(h) * scale).max(0.0) / 2.0;
                let distance = (index as f32 + rng.range(0.2, 0.8)) * step;
                let (at, along, right, up) = frame(distance);
                let across = if decal == WearDecal::SkidMarks {
                    // Down a lane, its tracks along the road.
                    ((width - h * scale).max(0.0) / 2.0).min(width / 4.0)
                        * if rng.unit() < 0.5 { -1.0 } else { 1.0 }
                } else {
                    rng.range(-reach, reach)
                };
                let width_along = if decal.runs_along() {
                    let turn = rng.range(-0.08, 0.08);
                    Quat::from_axis_angle(up, turn) * along
                } else {
                    Quat::from_axis_angle(up, rng.range(0.0, std::f32::consts::TAU)) * along
                };
                placed.push(PlacedWear {
                    decal,
                    seed: look,
                    position: at + right * across,
                    orientation: orientation_on(up, width_along),
                    scale,
                });
            }
        }
        Wear::Gutter => {
            for (side, sign) in [(0u64, 1.0f32), (1, -1.0)] {
                let mut distance = 0.0;
                let mut index = 0u64;
                loop {
                    let mut rng = Rng::new(seed ^ (side + 1).wrapping_mul(0x9E37_79B9), index);
                    index += 1;
                    let decal = pick(&mut rng, &GUTTER_MIX);
                    let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
                    let [w, h] = decal.size();
                    let scale = rng.range(0.85, 1.15);
                    let length = w * scale;
                    if distance + length > total {
                        break;
                    }
                    let start = distance;
                    // Each tapers off at its ends, so they overlap a
                    // little into longer piles, with bare curb between
                    // some.
                    distance += length * rng.range(0.65, 1.3);
                    if rng.unit() >= amount {
                        continue;
                    }
                    let (at, along, right, up) = frame(start + length / 2.0);
                    // Its top edge against this side's curb: +Y is
                    // `-up × X`, so X runs along the road on the right and
                    // back along it on the left.
                    let inside = (width / 2.0 - h * scale / 2.0).max(0.0);
                    placed.push(PlacedWear {
                        decal,
                        seed: look,
                        position: at + right * (sign * inside),
                        orientation: orientation_on(up, along * sign),
                        scale,
                    });
                }
            }
        }
        Wear::Trail => {
            let decal = WearDecal::DirtTrail;
            let [w, h] = decal.size();
            let scale = (width / h).clamp(0.25, 4.0);
            let length = w * scale;
            // Overlapping a little, so the trail has no gaps.
            let step = length * 0.8;
            let slots = ((total - length).max(0.0) / step).floor() as u64 + 1;
            for index in 0..slots {
                let mut rng = Rng::new(seed, index);
                if rng.unit() >= amount {
                    continue;
                }
                let (at, along, _, up) = frame((index as f32 * step + length / 2.0).min(total));
                let flip = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
                placed.push(PlacedWear {
                    decal,
                    seed: look,
                    position: at,
                    orientation: orientation_on(up, along * flip),
                    scale,
                });
            }
        }
    }
    placed
}

/// Metres across the circle a corner follows below which its cars' wheel
/// paths spread too far apart to wear in, and radians a lane's worn
/// wheel paths turn from one straight piece to the next round a curve.
const TIGHT_TURN: f32 = 20.0;
const RUT_TURN: f32 = 0.1;

/// How fast `line` (its points' distances along it `lengths`) turns at
/// `distance` along it seen from above, measured over `span` either
/// side: radians a unit, turning right above 0.
fn turn_rate(line: &[Vec3], lengths: &[f32], distance: f32, span: f32) -> f32 {
    let total = lengths.last().copied().unwrap_or(0.0);
    let (from, to) = ((distance - span).max(0.0), (distance + span).min(total));
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or(Vec3::X);
    let before = flat(point_along(line, lengths, from).1);
    let after = flat(point_along(line, lengths, to).1);
    let right = before.cross(Vec3::Y);
    after.dot(right).atan2(after.dot(before)) / (to - from).max(1e-3)
}

/// The worn wheel paths down each lane of a road through `line`, its
/// lanes' middles `lanes` units out from its centre (left below 0), each
/// `lane_width` units wide: [`WearDecal::WheelRuts`] down every lane
/// wide enough for a car's track, in worn stretches (longer and more of
/// them the more `amount`, 0 to 1, but never the whole lane) broken by
/// plain road, each piece a little apart from the last so the wear
/// comes and goes, and none round a corner too tight for them. The same
/// `seed` gives the same ruts.
pub fn wheel_paths(
    line: &[Vec3],
    lanes: &[f32],
    lane_width: f32,
    amount: f32,
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    let decal = WearDecal::WheelRuts;
    let [length, across] = decal.size();
    // A lane narrower than the ruts' own two paths has none.
    if line.len() < 2 || amount <= 0.0 || lane_width.is_nan() || lane_width < across * 0.8 {
        return placed;
    }
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    let span = 3.0 * UNITS_A_METRE;
    // Where the wheel paths are no more: round a corner tighter than this
    // (metres across the circle it follows) each car takes its own line.
    let tight = 1.0 / (TIGHT_TURN * UNITS_A_METRE);
    let (first, last) = (length / 2.0, (total - length / 2.0).max(length / 2.0));
    for (lane, &out) in lanes.iter().enumerate() {
        // Worn stretches come and go down the lane in runs, longer and
        // more of them the more it's worn, but always with plain road
        // between.
        let lane_seed = seed ^ (lane as u64 + 1).wrapping_mul(0x9E37_79B9);
        let mut worn = Rng::new(lane_seed, u64::MAX).unit() < 0.7 * amount;
        // Pieces in this worn run, which ends by this many at most.
        let (mut run, longest) = (0, 2 + (4.0 * amount).round() as u32);
        let mut distance = first;
        for index in 0.. {
            let mut rng = Rng::new(lane_seed, index);
            let flip = if worn {
                0.25 + 0.25 * (1.0 - amount)
            } else {
                0.1 + 0.5 * amount
            };
            if rng.unit() < flip || (worn && run >= longest) {
                worn = !worn;
            }
            run = if worn { run + 1 } else { 0 };
            let turn = turn_rate(line, &lengths, distance, span).abs();
            if worn && turn < tight {
                let (at, along) = point_along(line, &lengths, distance.min(total));
                let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                let up = right.cross(along).normalize_or(Vec3::Y);
                let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
                placed.push(PlacedWear {
                    decal,
                    seed: look,
                    position: at + right * out,
                    orientation: orientation_on(up, along),
                    scale: 1.0,
                });
            }
            if distance >= last {
                break;
            }
            // Each piece fades raggedly at its ends, and the next starts
            // anywhere from overlapping it to a little past it, so the
            // wear never runs as one even band; closer round a curve, as
            // each piece is straight.
            let apart = rng.range(0.45, 1.05) * length;
            let step = (RUT_TURN / turn.max(1e-4)).clamp(0.3 * length, apart.max(0.3 * length));
            distance = (distance + step).min(last);
        }
    }
    placed
}

/// Cracks that run along a road through `line` (its lanes' middles
/// `lanes` units out from its centre, each `lane_width` wide; its edges
/// `edge` units out each side; `joint` when lanes meet at its middle, a
/// paving joint there): broken, overlapping runs of
/// [`WearDecal::LengthwiseCracks`] down the outer wheel path of some
/// lanes, along the joint and in from both edges, more and longer the
/// more `wear` (0 to 1), each piece stepping a little to one side of the
/// last so they overlap in echelon rather than join in a line. Where
/// traffic has worn a road hard (`wear` with its `tires`, 0 to 1), its
/// wheel paths craze into [`WearDecal::AlligatorCracks`] (fatigue
/// cracking) here and there. None round a corner too tight for wheel
/// paths. The same `seed` gives the same cracks.
pub fn crack_lines(
    line: &[Vec3],
    (lanes, lane_width): (&[f32], f32),
    (edge, joint): (f32, bool),
    (wear, tires): (f32, f32),
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let wear = wear.clamp(0.0, 1.0);
    if line.len() < 2 || wear <= 0.0 {
        return placed;
    }
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    let span = 3.0 * UNITS_A_METRE;
    let tight = 1.0 / (TIGHT_TURN * UNITS_A_METRE);
    let path = markings::WHEEL_PATH * UNITS_A_METRE;
    // Where they run, out from the line, and how likely each is.
    let mut runs: Vec<(f32, f32)> = Vec::new();
    let inside = edge - 0.35 * UNITS_A_METRE;
    if edge > 0.0 {
        runs.push((inside, 0.8));
        runs.push((-inside, 0.8));
    }
    for &middle in lanes {
        // The wheel path nearer the edge carries more and drains worse;
        // one too near the edge's crack is that crack.
        let outer = middle + path * middle.signum();
        let apart = edge <= 0.0 || (inside - outer.abs()).abs() > 0.8 * UNITS_A_METRE;
        if apart && lane_width >= WearDecal::WheelRuts.size()[1] * 0.8 {
            runs.push((outer, 0.6));
        }
    }
    if joint {
        runs.push((0.0, 0.4));
    }
    let decal = WearDecal::LengthwiseCracks;
    let [length, _] = decal.size();
    for (k, &(out, likely)) in runs.iter().enumerate() {
        let mut rng = Rng::new(seed, k as u64);
        // None on a new road, a few once lightly used, most on an old one.
        if rng.unit() >= likely * (0.4 + 0.6 * wear) * smooth01((wear - 0.1) / 0.3) {
            continue;
        }
        let look_base = rng.below(LOOKS_A_ROAD as usize) as u32;
        let mut distance = rng.range(0.0, 3.0) * length + length / 2.0;
        let mut step_side = 0.0;
        while distance < total - length / 2.0 {
            // A run of a few pieces, then sound road.
            let pieces = 1 + rng.below(1 + (5.0 * wear).round() as usize);
            for _ in 0..pieces {
                if distance >= total - length / 2.0 {
                    break;
                }
                let turn = turn_rate(line, &lengths, distance, span).abs();
                if turn < tight {
                    let (at, along) = point_along(line, &lengths, distance);
                    let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                    let up = right.cross(along).normalize_or(Vec3::Y);
                    // Each a little to one side of the last: in echelon.
                    step_side = (step_side + rng.range(-0.12, 0.12) * UNITS_A_METRE)
                        .clamp(-0.2 * UNITS_A_METRE, 0.2 * UNITS_A_METRE);
                    let look = (look_base + rng.below(2) as u32) % LOOKS_A_ROAD;
                    let flip = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                    placed.push(PlacedWear {
                        decal,
                        seed: road_look(decal, seed, look),
                        position: at + right * (out + step_side),
                        orientation: orientation_on(up, along * flip),
                        scale: rng.range(0.85, 1.1),
                    });
                }
                distance += length * rng.range(0.7, 0.95);
            }
            distance += length * rng.range(1.0, 6.0) * (1.6 - wear);
        }
    }
    // Fatigue cracking, where many heavy wheels have flexed it longest.
    let fatigue = wear * wear * (0.3 + 0.7 * tires.clamp(0.0, 1.0));
    if fatigue > 0.05 && !lanes.is_empty() && lane_width >= WearDecal::WheelRuts.size()[1] * 0.8 {
        let alligator = WearDecal::AlligatorCracks;
        let [a_length, _] = alligator.size();
        let mut rng = Rng::new(seed, 0xfa71);
        // A road left to crumble crazes in long patches down its wheel
        // paths.
        let neglect = smooth01((wear - 0.75) / 0.25);
        let slots = (total / ((4.0 - 2.0 * neglect) * a_length)).floor() as usize;
        for _ in 0..slots {
            if rng.unit() >= fatigue * (0.6 + 0.3 * neglect) {
                continue;
            }
            let middle = lanes[rng.below(lanes.len())];
            let side = if rng.unit() < 0.7 {
                middle.signum()
            } else {
                -middle.signum()
            };
            let mut distance =
                rng.range(a_length / 2.0, (total - a_length / 2.0).max(a_length / 2.0));
            let pieces = 1 + rng.below(1 + (2.0 * neglect).round() as usize);
            for _ in 0..pieces {
                if distance > total - a_length / 2.0
                    || turn_rate(line, &lengths, distance, span).abs() >= tight
                {
                    break;
                }
                let (at, along) = point_along(line, &lengths, distance);
                let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                let up = right.cross(along).normalize_or(Vec3::Y);
                placed.push(PlacedWear {
                    decal: alligator,
                    seed: road_look(alligator, seed, rng.below(LOOKS_A_ROAD as usize) as u32),
                    position: at + right * (middle + side * path),
                    orientation: orientation_on(up, along),
                    scale: rng.range(0.6, 0.85),
                });
                distance += a_length * rng.range(0.5, 0.75);
            }
        }
    }
    // Its edges crumble where a road is left to go.
    let neglect = smooth01((wear - 0.7) / 0.3);
    if edge > 0.0 && neglect > 0.0 {
        let crumble = WearDecal::CrumbledEdge;
        let [c_length, c_height] = crumble.size();
        for (k, sign) in [(0u64, 1.0f32), (1, -1.0)] {
            let mut rng = Rng::new(seed, 0xed6e + k);
            let mut distance = c_length / 2.0 + rng.range(0.0, 2.0) * c_length;
            while distance < total - c_length / 2.0 {
                if rng.unit() < 0.75 * neglect
                    && turn_rate(line, &lengths, distance, span).abs() < tight
                {
                    let (at, along) = point_along(line, &lengths, distance);
                    let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                    let up = right.cross(along).normalize_or(Vec3::Y);
                    let scale = rng.range(0.85, 1.15);
                    // Its top edge at the asphalt's edge, as a curb's
                    // gravel lies ([`Wear::Gutter`]).
                    placed.push(PlacedWear {
                        decal: crumble,
                        seed: road_look(crumble, seed, rng.below(LOOKS_A_ROAD as usize) as u32),
                        position: at + right * (sign * (edge - c_height * scale / 2.0)),
                        orientation: orientation_on(up, along * sign),
                        scale,
                    });
                }
                distance += c_length * rng.range(0.7, 1.6);
            }
        }
    }
    placed
}

/// Wear over a road's painted lines `lines` (their middles, units out from
/// `line`): once a road is past lightly used (`wear`, 0 to 1), stretches
/// of [`WearDecal::PaintWear`] down them, faded and chipped, more the more
/// worn, and on a road left to crumble overlapping, so its paint is partly
/// gone. None round a corner too tight for a straight piece to follow.
/// The same `seed` gives the same wear.
pub fn paint_wear(line: &[Vec3], lines: &[f32], wear: f32, seed: u64) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let share = smooth01((wear - 0.35) / 0.4);
    if line.len() < 2 || share <= 0.0 {
        return placed;
    }
    let neglect = smooth01((wear - 0.75) / 0.25);
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    let span = 3.0 * UNITS_A_METRE;
    let tight = 1.0 / (TIGHT_TURN * UNITS_A_METRE);
    let decal = WearDecal::PaintWear;
    let [length, _] = decal.size();
    for (k, &out) in lines.iter().enumerate() {
        let mut rng = Rng::new(seed, k as u64);
        let mut distance = length / 2.0;
        while distance < total - length / 2.0 {
            let here = distance;
            distance += length * rng.range(0.85, 1.0);
            let layers = usize::from(rng.unit() < share) + usize::from(rng.unit() < neglect);
            for layer in 0..layers {
                let at_distance = (here + layer as f32 * length * 0.45).min(total - length / 2.0);
                if turn_rate(line, &lengths, at_distance, span).abs() >= tight {
                    continue;
                }
                let (at, along) = point_along(line, &lengths, at_distance);
                let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                let up = right.cross(along).normalize_or(Vec3::Y);
                let flip = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                placed.push(PlacedWear {
                    decal,
                    seed: road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32),
                    position: at + right * out,
                    orientation: orientation_on(up, along * flip),
                    scale: 1.0,
                });
            }
        }
    }
    placed
}

/// 0 at `t` 0 or below, easing to 1 at 1 and above.
fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `placed` (from [`wear_along`]) with only a `share` (0 to 1) of its
/// [`WearDecal::SkidMarks`] kept, the rest left out: a road's tyre wear
/// setting. The same `seed` keeps the same ones.
pub fn fewer_skids(placed: Vec<PlacedWear>, share: f32, seed: u64) -> Vec<PlacedWear> {
    placed
        .into_iter()
        .enumerate()
        .filter(|(index, wear)| {
            wear.decal != WearDecal::SkidMarks || Rng::new(seed, *index as u64).unit() < share
        })
        .map(|(_, wear)| wear)
        .collect()
}

/// Gravel carried onto asphalt where an unpaved road `width` units wide
/// runs onto it: at each of `edges`, a place on an asphalt road's edge
/// and the way onto that road there. Most edges (more the more
/// `amount`, 0 to 1) get a [`WearDecal::GravelFan`] lying on the asphalt
/// with its thick top edge along the road's edge, as wide as the way in
/// and a little more, and now and then a smaller drift kicked further
/// out. The same `seed` spills the same way.
pub fn gravel_fans(edges: &[(Vec3, Vec3)], width: f32, amount: f32, seed: u64) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    if amount <= 0.0 || width.is_nan() || width <= 0.0 {
        return placed;
    }
    let decal = WearDecal::GravelFan;
    let [across, deep] = decal.size();
    for (edge, &(at, onto)) in edges.iter().enumerate() {
        let mut rng = Rng::new(seed, edge as u64);
        if rng.unit() >= 0.5 + 0.5 * amount {
            continue;
        }
        let onto = Vec3::new(onto.x, 0.0, onto.z).normalize_or(Vec3::X);
        // Its top (right of its width) back up the unpaved road.
        let width_along = onto.cross(Vec3::Y);
        let scale = (width * rng.range(1.1, 1.4) / across).clamp(0.5, 1.6);
        let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
        // Its top edge fades over its first 12 cm: just back off the road.
        let centre = at + onto * (deep * scale / 2.0 - 0.1 * UNITS_A_METRE);
        placed.push(PlacedWear {
            decal,
            seed: look,
            position: centre,
            orientation: orientation_on(Vec3::Y, width_along),
            scale,
        });
        if rng.unit() < 0.3 + 0.4 * amount {
            let drift = WearDecal::GravelDrift;
            let side = rng.range(-0.3, 0.3) * across * scale;
            let further = deep * scale * rng.range(0.9, 1.4);
            let turn = Quat::from_axis_angle(Vec3::Y, rng.range(0.0, std::f32::consts::TAU));
            placed.push(PlacedWear {
                decal: drift,
                seed: road_look(drift, seed, rng.below(LOOKS_A_ROAD as usize) as u32),
                position: at + onto * further + width_along * side,
                orientation: orientation_on(Vec3::Y, turn * onto),
                scale: rng.range(0.6, 0.9),
            });
        }
    }
    placed
}

/// The ground washed out under downspouts: at each of `spouts`, where a
/// downspout's water reaches the ground (the far end of its splash
/// block, or under its mouth) and the way out from the wall there. Most
/// spouts (more the more `amount`, 0 to 1: how long it has poured) get a
/// [`WearDecal::DownspoutStain`] lying on the ground with its top edge
/// where the water lands, bigger the older. The same `seed` washes out the
/// same way.
pub fn downspout_stains(spouts: &[(Vec3, Vec3)], amount: f32, seed: u64) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    if amount <= 0.0 {
        return placed;
    }
    let decal = WearDecal::DownspoutStain;
    let deep = decal.size()[1];
    for (spout, &(at, out)) in spouts.iter().enumerate() {
        let mut rng = Rng::new(seed, spout as u64);
        if rng.unit() >= 0.4 + 0.6 * amount {
            continue;
        }
        let out = Vec3::new(out.x, 0.0, out.z).normalize_or(Vec3::X);
        let scale = rng.range(0.8, 1.1) * (0.7 + 0.4 * amount);
        let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
        // Its picture's mouth lies about 13 cm down from its top edge.
        let centre = at + out * (deep * scale / 2.0 - 0.13 * UNITS_A_METRE * scale);
        placed.push(PlacedWear {
            decal,
            seed: look,
            position: centre,
            orientation: orientation_on(Vec3::Y, out.cross(Vec3::Y)),
            scale,
        });
    }
    placed
}

/// Metres from one dash of an old dashed line to the next (a 3 m dash and
/// a 9 m gap), and how long its dash is.
const DASH_PERIOD: f32 = 12.0;
pub(super) const GHOST_DASH: f32 = 3.0;

/// Whether the ghost line look `seed` is of an old dashed line (two in
/// five): a dash with square ends, rather than a stretch of solid line.
pub fn ghost_dashed(seed: u32) -> bool {
    Rng::new(u64::from(seed), 0x6a57).unit() < 0.4
}

/// Metres a re-striped road's old line lay from one of its lines now,
/// at least and at most, and how long a stretch of it is left.
const GHOST_SHIFT: (f32, f32) = (0.4, 1.2);
const GHOST_RUN: (f32, f32) = (15.0, 60.0);

/// The ghosts of old lines on a road through `line` that was re-striped:
/// its painted lines' middles now `lines` units right of its line, `half`
/// units from its middle to where lines may lie. On a share of roads
/// (more the more `amount`, 0 to 1), an old line or two shifted a little
/// off one of them, for a stretch or a few, chained from
/// [`WearDecal::GhostLine`]s that follow the road round its curves and
/// none round a corner tighter than 20 m. The same `seed` gives the same
/// ghosts.
pub fn ghost_lines(
    line: &[Vec3],
    lines: &[f32],
    half: f32,
    amount: f32,
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    let decal = WearDecal::GhostLine;
    let [length, across] = decal.size();
    let mut rng = Rng::new(seed, 0);
    if line.len() < 2 || lines.is_empty() || amount <= 0.0 || rng.unit() >= 0.25 + 0.5 * amount {
        return placed;
    }
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    let span = 3.0 * UNITS_A_METRE;
    let tight = 1.0 / (TIGHT_TURN * UNITS_A_METRE);
    let olds = 1 + usize::from(rng.unit() < 0.35);
    for _ in 0..olds {
        // Shifted off a line it has now, inside the road and clear of its
        // lines.
        let from_line = lines[rng.below(lines.len())];
        let shift = rng.range(GHOST_SHIFT.0, GHOST_SHIFT.1) * UNITS_A_METRE;
        let out = from_line + if rng.unit() < 0.5 { -shift } else { shift };
        let clear = lines
            .iter()
            .all(|l| (l - out).abs() >= across / 2.0 + 0.1 * UNITS_A_METRE);
        if out.abs() > half - across || !clear {
            continue;
        }
        let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
        let dashed = ghost_dashed(look);
        let runs = 1 + rng.below(3);
        for _ in 0..runs {
            let run = rng.range(GHOST_RUN.0, GHOST_RUN.1) * UNITS_A_METRE;
            if total < length {
                break;
            }
            let start = rng.range(0.0, (total - run).max(0.0));
            let (first, last) = (
                start + length / 2.0,
                (start + run - length / 2.0).min(total - length / 2.0),
            );
            let mut distance = first;
            while distance <= last.max(first) {
                let turn = turn_rate(line, &lengths, distance, span).abs();
                if turn < tight {
                    let (at, along) = point_along(line, &lengths, distance);
                    let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                    let up = right.cross(along).normalize_or(Vec3::Y);
                    placed.push(PlacedWear {
                        decal,
                        seed: look,
                        position: at + right * out,
                        orientation: orientation_on(up, along),
                        scale: 1.0,
                    });
                }
                distance += if dashed {
                    // An old dashed line's dashes, each its own piece
                    // with square ends, the gaps between plain road.
                    DASH_PERIOD * UNITS_A_METRE
                } else {
                    // Overlapping (each fades at its ends), closer round
                    // a curve, as each piece is straight.
                    (RUT_TURN * 0.5 / turn.max(1e-4)).clamp(0.3 * length, 0.75 * length)
                };
            }
        }
    }
    placed
}

/// Metres behind a stop line that the first waiting car's engine drips,
/// and from one waiting car's to the next's.
const FIRST_CAR: f32 = 1.8;
const CAR_GAP: f32 = 6.5;

/// Oil dripped where cars wait at a road's stop lines: each stop line's
/// middle and the way out of the junction along the road, sloping with
/// it, in `stops`; the road's lanes' middles `lanes` units out from its
/// centre (left below 0, so the lanes coming in to a stop line are the
/// ones above 0, on the left of the way out). A few [`WearDecal::OilStain`]s
/// under each waiting car's engine down each lane coming in, the first
/// car's nearly always, the cars queued behind more often the more
/// `amount` (0 to 1). The same `seed` drips the same way.
pub fn stop_drips(
    stops: &[(Vec3, Vec3)],
    lanes: &[f32],
    amount: f32,
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    if amount <= 0.0 {
        return placed;
    }
    let decal = WearDecal::OilStain;
    for (stop, &(point, out)) in stops.iter().enumerate() {
        let out = out.normalize_or(Vec3::Z);
        let across = out.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = across.cross(out).normalize_or(Vec3::Y);
        let stop_seed = seed ^ (stop as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for (lane, &middle) in lanes.iter().filter(|&&m| m > 0.0).enumerate() {
            let mut rng = Rng::new(stop_seed, lane as u64);
            let in_lane = point - across * middle;
            for car in 0..3 {
                let chance = if car == 0 {
                    0.35 + 0.65 * amount
                } else {
                    amount * 0.75f32.powi(car)
                };
                if rng.unit() >= chance {
                    break;
                }
                let back =
                    (FIRST_CAR + CAR_GAP * car as f32 + rng.range(-0.4, 0.4)) * UNITS_A_METRE;
                let drops = 1 + rng.below(2) + usize::from(rng.unit() < amount);
                for _ in 0..drops {
                    let at = in_lane
                        + out * (back + rng.range(-0.5, 0.5) * UNITS_A_METRE)
                        + across * (rng.range(-0.3, 0.3) * UNITS_A_METRE);
                    let turn = Quat::from_axis_angle(up, rng.range(0.0, std::f32::consts::TAU));
                    let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
                    placed.push(PlacedWear {
                        decal,
                        seed: look,
                        position: at,
                        orientation: orientation_on(up, turn * out),
                        scale: rng.range(0.55, 1.0) * if car == 0 { 1.0 } else { 0.85 },
                    });
                }
            }
        }
    }
    placed
}

/// Metres across the circle a road's bend follows below which it's sharp
/// enough for cars to slide wide round it, and metres either side of a
/// point over which its bend is measured.
const SHARP_BEND: f32 = 30.0;
const BEND_SPAN: f32 = 6.0;
/// Radians a bend's skids turn from one straight piece to the next.
const BEND_STEP: f32 = 0.05;
/// How long one car's slide is, at least and at most, in pieces.
const SLIDE: (f32, f32) = (1.0, 2.2);

/// Skids round the sharp bends of a road through `line`, its lanes'
/// middles `lanes` units out from its centre, each `lane_width` wide:
/// down some of a bend's lanes, a few cars' short slides somewhere from
/// a little before it to just after, each a short chain of
/// [`WearDecal::BendSkids`] on its own line, drifting out towards the
/// bend's outside through its middle, as a car does that took it too
/// fast; they cross and overlap, and most of the bend stays clean. More
/// of the bends have them, in more lanes and more slides, the more
/// `amount` (0 to 1). The same `seed` gives the same skids.
pub fn bend_skids(
    line: &[Vec3],
    lanes: &[f32],
    lane_width: f32,
    amount: f32,
    seed: u64,
) -> Vec<PlacedWear> {
    let mut placed = Vec::new();
    let amount = amount.clamp(0.0, 1.0);
    let decal = WearDecal::BendSkids;
    let [length, across] = decal.size();
    if line.len() < 3
        || amount <= 0.0
        || lanes.is_empty()
        || lane_width.is_nan()
        || lane_width < across * 0.6
    {
        return placed;
    }
    let mut lengths = Vec::with_capacity(line.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in line.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    let span = BEND_SPAN * UNITS_A_METRE;
    if total < 2.0 * span {
        return placed;
    }
    let turn_at = |distance: f32| turn_rate(line, &lengths, distance, span);
    let sharp = 1.0 / (SHARP_BEND * UNITS_A_METRE);
    // Each sharp stretch: where it starts and ends, and which way it turns.
    let mut bends: Vec<(f32, f32, f32)> = Vec::new();
    let step = UNITS_A_METRE;
    let samples = (total / step).floor() as usize;
    for k in 0..=samples {
        let distance = k as f32 * step;
        let turn = turn_at(distance);
        if turn.abs() < sharp {
            continue;
        }
        let way = turn.signum();
        match bends.last_mut() {
            Some((_, end, last)) if *last == way && distance - *end <= step * 1.5 => {
                *end = distance
            }
            _ => bends.push((distance, distance, way)),
        }
    }
    for (bend, &(start, end, way)) in bends.iter().enumerate() {
        let mut rng = Rng::new(seed, bend as u64);
        if rng.unit() >= 0.3 + 0.6 * amount {
            continue;
        }
        // From a little before the bend, where the car started to slide,
        // to just after it, where it caught it.
        let from = (start - 4.0 * UNITS_A_METRE).max(0.0);
        let to = (end + 2.0 * UNITS_A_METRE).min(total);
        let first = rng.below(lanes.len());
        for (lane, &middle) in lanes.iter().enumerate() {
            if lane != first && rng.unit() >= 0.15 + 0.3 * amount {
                continue;
            }
            // A few cars' short slides, each somewhere round the bend on
            // its own line, so they cross and overlap and most of the
            // bend stays clean.
            let slides = 1 + rng.below(2 + (2.0 * amount).round() as usize);
            for _ in 0..slides {
                let look = road_look(decal, seed, rng.below(LOOKS_A_ROAD as usize) as u32);
                let run = rng.range(SLIDE.0, SLIDE.1) * length;
                let start = rng.range(from, (to - run).max(from));
                let (first_at, last_at) = (
                    start + length / 2.0,
                    (start + run - length / 2.0).max(start + length / 2.0),
                );
                // Its own line, a little in or (more often) out.
                let shift = rng.range(-0.05, 0.2) * lane_width;
                let mut distance = first_at;
                loop {
                    let (at, along) = point_along(line, &lengths, distance.min(total));
                    let right = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
                    let up = right.cross(along).normalize_or(Vec3::Y);
                    // Out towards the bend's outside (left when it turns
                    // right), most through its middle.
                    let through = ((distance - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
                    let drift = 0.25 * lane_width * (std::f32::consts::PI * through).sin();
                    let outside = right * -way;
                    placed.push(PlacedWear {
                        decal,
                        seed: look,
                        position: at + right * middle + outside * (drift + shift),
                        // The picture's top (its darker, outer tyre) lies
                        // to the right of its width: turned to the
                        // outside.
                        orientation: orientation_on(up, along * -way),
                        scale: 1.0,
                    });
                    if distance >= last_at {
                        break;
                    }
                    // Each piece is straight, so the tighter the curve
                    // the closer they lie, turning no more than about 3
                    // degrees from one to the next.
                    let tight = turn_at(distance).abs().max(1e-4);
                    let step = (BEND_STEP / tight).clamp(0.15 * length, 0.6 * length);
                    distance = (distance + step).min(last_at);
                }
            }
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use axcenity_core::{ClassName, World};

    use super::*;

    #[test]
    fn every_wear_decal_has_its_own_name_files_and_a_real_size() {
        let mut names = std::collections::HashSet::new();
        for decal in WearDecal::ALL {
            assert!(names.insert(decal.name()), "{decal:?}");
            assert!(
                WearDecal::ALL
                    .iter()
                    .filter(|d| d.group() == decal.group())
                    .count()
                    >= 4
            );
            assert!(decal.description().len() > 40, "{decal:?}");
            let files = decal.files(0x2a);
            for path in files.all() {
                assert!(path.starts_with("assets/decals/"), "{path}");
                assert!(path.contains("-0000002a_"), "{path}");
            }
            assert_eq!(WearDecal::from_picture(&files.color), Some((decal, 0x2a)));
            assert_ne!(decal.files(1), decal.files(2));
            let [width, height] = decal.size();
            // Laid along the way it runs; a pavement marking's picture
            // runs the way traffic goes, so a word is wider across it.
            let marking = decal.group() == WearGroup::PavementMarkings;
            assert!(
                (width >= height || marking) && height > 0.5 && width > 0.5,
                "{decal:?}: {width} x {height}"
            );
            assert!(decal.box_depth() >= 1.0 && decal.box_depth() <= 4.0);
            // The renderer sinks a decal at most half its box.
            assert!(decal.depth() <= decal.box_depth() * 0.5, "{decal:?}");
        }
        // Lines, tracks, curbs and trails run along their width.
        assert!(WearDecal::CurbLitter.runs_along() && WearDecal::CurbLitter.against_curb());
        assert!(!WearDecal::OilStain.runs_along());
        assert_eq!(WearDecal::from_picture("assets/decals/Other.png"), None);
        assert_eq!(
            WearDecal::from_picture("assets/decals/OilStain-xyz_color.png"),
            None
        );
        assert_eq!(
            WearDecal::from_picture("assets/decals/OilStain_color.png"),
            None
        );
    }

    #[test]
    fn every_wear_decal_is_made_at_its_real_size_the_same_for_a_seed() {
        // Plain grey ground: the shapes don't need the photos.
        let grounds = Grounds::new(|_| None);
        std::thread::scope(|scope| {
            for decal in WearDecal::ALL {
                let grounds = &grounds;
                scope.spawn(move || {
                    let maps = decal.generate(7, grounds);
                    // 2.5 mm a pixel, but no more than 2048 pixels long.
                    let [w, h] = decal.metres();
                    let mpp = METRES_A_PIXEL.max(w.max(h) / 2048.0);
                    assert_eq!(maps.width, (w / mpp).round() as u32, "{decal:?}");
                    assert_eq!(maps.height, (h / mpp).round() as u32, "{decal:?}");
                    let n = (maps.width * maps.height) as usize;
                    assert_eq!(maps.color.len(), n);
                    assert_eq!(maps.normal.len(), n);
                    assert_eq!(maps.roughness.len(), n);
                    assert_eq!(maps.height_map.len(), n);
                    // It shows (worn wheel paths only as a faint
                    // darkening), and fades out before its edges.
                    let strong = match decal {
                        WearDecal::WheelRuts => 60,
                        // Faint: the rubber of an ordinary stop.
                        WearDecal::SkidMarks => 90,
                        _ => 150,
                    };
                    let shown = maps.color.iter().filter(|c| c[3] > strong).count();
                    assert!(shown > n / 500, "{decal:?}: {shown} of {n} shown");
                    let w = maps.width as usize;
                    for x in 0..w {
                        assert_eq!(maps.color[x][3], 0, "{decal:?}: its top edge at {x}");
                        assert_eq!(maps.color[n - w + x][3], 0, "{decal:?}: its bottom edge");
                    }
                    // What's sunk goes deep: cracks, holes and the trail
                    // reach most of their depth.
                    if decal.depth() >= 0.07 {
                        let deepest = maps.height_map.iter().min().copied().unwrap_or(255);
                        assert!(deepest < 90, "{decal:?}: deepest {deepest}");
                    }
                    if matches!(decal, WearDecal::AsphaltCracks | WearDecal::Burnout) {
                        assert_eq!(maps, decal.generate(7, grounds), "{decal:?}");
                        assert_ne!(maps, decal.generate(8, grounds), "{decal:?}");
                    }
                });
            }
        });
    }

    #[test]
    fn a_lane_arrow_points_the_way_traffic_drives_and_lies_flat_on_the_road() {
        let up = Vec3::new(0.0, 1.0, 0.05).normalize();
        for toward in [Vec3::Z, Vec3::new(1.0, 0.0, -1.0).normalize()] {
            let placed = lane_arrow(
                WearDecal::ThroughArrow,
                Vec3::new(3.0, 1.0, 2.0),
                toward,
                up,
                4,
                0.0,
            );
            let (width_along, normal) = placed.axes();
            // The picture's tip (its +X) is the box's -X.
            assert!((-width_along).dot(toward) > 0.99, "{width_along} {toward}");
            assert!(normal.dot(up) > 0.999, "{normal}");
            assert_eq!(placed.position, Vec3::new(3.0, 1.0, 2.0));
            assert_eq!(placed.scale, 1.0);
        }
        // Every marking is paint: in the one group, flat on the road (only
        // the paint's own thickness in its height), white where it shows,
        // and wholly inside its picture, nothing cut off at an edge.
        let grounds = Grounds::new(|_| None);
        let markings: Vec<WearDecal> = WearDecal::ALL
            .into_iter()
            .filter(|d| d.group() == WearGroup::PavementMarkings)
            .collect();
        assert_eq!(markings.len(), 16);
        std::thread::scope(|scope| {
            for &decal in &markings {
                let grounds = &grounds;
                scope.spawn(move || {
                    assert!(decal.depth_metres() < 0.01, "{decal:?}");
                    let maps = decal.generate(2, grounds);
                    let (w, h) = (maps.width as usize, maps.height as usize);
                    let painted: Vec<&[u8; 4]> = maps.color.iter().filter(|c| c[3] > 200).collect();
                    assert!(painted.len() > maps.color.len() / 50, "{decal:?}");
                    let bright = painted.iter().filter(|c| c[0] > 150 && c[2] > 140).count();
                    assert!(
                        bright * 2 > painted.len(),
                        "{decal:?}: {bright} of {}",
                        painted.len()
                    );
                    for y in 0..h {
                        for x in 0..w {
                            let edge = x < 3 || y < 3 || x >= w - 3 || y >= h - 3;
                            if edge {
                                assert_eq!(maps.color[y * w + x][3], 0, "{decal:?} at {x}, {y}");
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn a_pavement_marking_is_fresh_on_a_new_road_and_ages_with_its_wear() {
        assert_eq!(marking_look(21, 0.0), 20);
        assert_eq!(marking_wear(marking_look(21, 0.0)), 0.0);
        assert_eq!(marking_wear(marking_look(21, 1.0)), 1.0);
        assert_eq!(marking_wear(marking_look(21, 0.4)), 1.0 / 3.0);
        assert_eq!(
            lane_arrow(WearDecal::StopWord, Vec3::ZERO, Vec3::X, Vec3::Y, 9, 0.0).seed,
            8
        );
        let grounds = Grounds::new(|_| None);
        // How much of the word's paint is whole and white, fresh and faded.
        let whole = |wear: f32| {
            let maps = WearDecal::StopWord.generate(marking_look(40, wear), &grounds);
            let painted = maps.color.iter().filter(|c| c[3] > 10).count();
            let white = maps
                .color
                .iter()
                .filter(|c| c[3] > 240 && c[0] > 190 && c[2] > 180)
                .count();
            white as f32 / painted.max(1) as f32
        };
        let (fresh, faded) = (whole(0.0), whole(1.0));
        assert!(fresh > 0.8, "fresh {fresh}");
        assert!(faded < fresh - 0.2, "fresh {fresh}, faded {faded}");
    }

    #[test]
    fn a_driver_reads_only_before_the_arrow_it_goes_with() {
        let toward = Vec3::new(0.0, 0.0, -1.0);
        let middle = Vec3::new(4.0, 1.0, -30.0);
        let [only, arrow] = arrow_with_only(WearDecal::LeftArrow, middle, toward, Vec3::Y, 3, 0.5);
        assert_eq!(only.decal, WearDecal::OnlyWord);
        assert_eq!(arrow.position, middle);
        // ONLY comes first, back up the lane, the gap between their ends.
        let back = (arrow.position - only.position).dot(toward);
        let ends = (WearDecal::LeftArrow.size()[0] + WearDecal::OnlyWord.size()[0]) / 2.0;
        assert!((back - ends - ONLY_GAP).abs() < 1e-3, "{back}");
        assert_eq!(only.axes().0, arrow.axes().0);
        assert_eq!(marking_wear(only.seed), marking_wear(arrow.seed));
    }

    #[test]
    fn curb_leaves_bring_real_leaves_heaped_along_the_curb() {
        let decal = WearDecal::CurbLeaves;
        let props = decal.props(5, 1.0);
        let [length, depth] = decal.size();
        assert!(props.len() >= 5, "{props:?}");
        assert!(props.iter().any(|p| p.model == TWIGS));
        // Its own bank of silt first, under the leaves.
        assert_eq!(Some(&props[0].model), decal.files(5).bank.as_ref());
        assert_eq!(props[0].name(), "DirtBank");
        for prop in &props[1..] {
            assert!(
                [LEAF_LITTER, TWIGS].contains(&prop.model.as_str()),
                "{prop:?}"
            );
            assert!(prop.along.abs() <= length / 2.0, "{prop:?}");
            // Real leaves, near their own size.
            assert!(prop.scale > 0.5 && prop.scale < 1.2, "{prop:?}");
            if prop.model == LEAF_LITTER {
                // Its near edge out on the decal, its far side under the
                // curb (past the top edge), not out on the road.
                let near = prop.toward_top - LITTER_ACROSS * prop.scale / 2.0;
                assert!(near > -depth / 2.0 && near < depth / 2.0, "{prop:?}");
                assert!(prop.toward_top + LITTER_ACROSS * prop.scale / 2.0 > depth / 2.0);
            }
        }
        assert_eq!(props, decal.props(5, 1.0));
        assert_ne!(props, decal.props(6, 1.0));
        // Twice as big, twice the size.
        let bigger = decal.props(5, 2.0);
        assert!((bigger[1].scale - props[1].scale * 2.0).abs() < 1e-4);
        // Others bring none but their own mesh: a repair's raised fill or
        // loose stones.
        for other in WearDecal::ALL {
            if other != decal {
                assert!(
                    other
                        .props(5, 1.0)
                        .iter()
                        .all(|prop| matches!(prop.name(), "RaisedPatch" | "LooseStones")),
                    "{other:?}"
                );
            }
        }
    }

    #[test]
    fn curb_leaves_heap_a_real_bank_of_silt_against_the_curb_thinning_into_the_road() {
        let decal = WearDecal::CurbLeaves;
        let grounds = Grounds::new(|_| None);
        let maps = decal.generate(11, &grounds);
        assert_eq!(maps.bank.len(), 3);
        let [length, depth] = decal.size();
        let (top, sink) = (bank::TOP * UNITS_A_METRE, bank::SINK * UNITS_A_METRE);
        let reach = depth * bank::REACH;
        let box_top = bank::BOX_TOP * UNITS_A_METRE;
        let mut triangles = Vec::new();
        for (index, level) in maps.bank.iter().enumerate() {
            // The same box for every look: the width, out from the curb,
            // from under the ground to room for leaves over its top.
            let silt = &level.silt;
            let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            for &p in &silt.positions {
                min = min.min(Vec3::from(p));
                max = max.max(Vec3::from(p));
            }
            let close = |a: Vec3, b: Vec3| (a - b).abs().max_element() < 1e-3;
            assert!(
                close(min, Vec3::new(-length / 2.0, -sink, depth / 2.0 - reach)),
                "{min}"
            );
            assert!(
                close(max, Vec3::new(length / 2.0, box_top, depth / 2.0)),
                "{max}"
            );
            assert_eq!(silt.normals.len(), silt.positions.len());
            assert_eq!(silt.uvs.len(), silt.positions.len());
            // Every triangle faces up (but the one that only marks the
            // box's top, which has no area).
            for t in silt.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(silt.positions[i as usize]));
                let up = (b - a).cross(c - a);
                assert!(up.y > 0.0 || up.length() == 0.0);
            }
            triangles.push(silt.indices.len() / 3);
            // Curled leaves on it, inside its box: folded at the finest
            // level, flat cards at the next, none at the coarsest.
            let leaves = &level.leaves;
            assert_eq!(leaves.normals.len(), leaves.positions.len());
            assert_eq!(leaves.uvs.len(), leaves.positions.len());
            let per_leaf = [16, 2, 0][index];
            if per_leaf == 0 {
                assert!(leaves.indices.is_empty());
                continue;
            }
            let count = leaves.indices.len() / 3 / per_leaf;
            assert!(count >= 90, "{count} leaves");
            for &p in &leaves.positions {
                let p = Vec3::from(p);
                assert!(
                    p.cmpge(min - 1e-4).all() && p.cmple(max + 1e-4).all(),
                    "{p}"
                );
            }
            if index == 0 {
                // Standing up off the ground: their curled edges and tips.
                let high = leaves.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
                assert!(high > top * 0.8, "highest leaf {high}");
            }
            // Some stir in the wind, by their tips, their stalks held;
            // most lie still.
            assert_eq!(leaves.flutter.len(), leaves.positions.len());
            let corners = leaves.positions.len() / count;
            let loose: Vec<&[f32]> = leaves
                .flutter
                .chunks(corners)
                .filter(|card| card.iter().any(|&share| share > 0.0))
                .collect();
            let share = loose.len() as f32 / count as f32;
            assert!((0.1..0.45).contains(&share), "{share} of the leaves stir");
            let across = [5, 2, 0][index];
            for card in loose {
                assert_eq!(card[0], 0.0, "a stalk stays put");
                assert!(card[across - 1] > 0.4, "a tip stirs: {card:?}");
                assert!(card.iter().all(|share| (0.0..=1.0).contains(share)));
            }
        }
        // Each coarser level has fewer.
        assert!(
            triangles[0] > triangles[1] * 3 && triangles[1] > triangles[2] * 3,
            "{triangles:?}"
        );
        // Up off the road by the curb, thinning out to nothing (down under
        // the ground) toward the road.
        let finest = &maps.bank[0].silt;
        let share_up = |near: f32, far: f32| {
            let band: Vec<_> = finest
                .positions
                .iter()
                .filter(|p| p[2] <= depth / 2.0 - near && p[2] > depth / 2.0 - far)
                .collect();
            band.iter().filter(|p| p[1] > 0.0).count() as f32 / band.len() as f32
        };
        let curb = share_up(0.05, 0.25);
        let road = share_up(reach * 0.85, reach);
        assert!(curb > 0.5, "by the curb {curb}");
        assert_eq!(road, 0.0, "out on the road");
        // Clods and lumps: not one smooth ridge.
        let above: Vec<f32> = finest
            .positions
            .iter()
            .map(|p| p[1])
            .filter(|&y| y > 0.0)
            .collect();
        let mean = above.iter().sum::<f32>() / above.len() as f32;
        let spread =
            (above.iter().map(|y| (y - mean).powi(2)).sum::<f32>() / above.len() as f32).sqrt();
        assert!(spread > top * 0.15, "spread {spread} of {top}");
        // A file of it (the editor's tests load it, with its pictures).
        let glb = maps.bank_glb(&decal.files(11)).unwrap();
        assert_eq!(&glb[..4], b"glTF");
        // The leaves' shared picture: leaves cut out of a clear ground.
        let cards = leaf_card_maps();
        let shown = cards.color.iter().filter(|c| c[3] > 127).count() as f32;
        let share = shown / cards.color.len() as f32;
        assert!(share > 0.1 && share < 0.6, "{share}");
        // Other kinds heap none.
        let gravel = WearDecal::CurbGravel;
        assert!(gravel.generate(11, &grounds).bank.is_empty());
        assert_eq!(gravel.files(11).bank, None);
    }

    #[test]
    fn wheel_paths_follow_a_gentle_curve_closely_and_leave_a_tight_corner_bare() {
        // Along +X, then a right-hand quarter turn `radius` round, then on
        // along +Z.
        let turn = |radius: f32| -> Vec<Vec3> {
            let centre = Vec3::new(0.0, 0.0, radius);
            let mut line: Vec<Vec3> = (0..60)
                .map(|k| Vec3::new(k as f32 - 60.0, 0.0, 0.0))
                .collect();
            let steps = (radius * std::f32::consts::FRAC_PI_2).ceil() as usize;
            for k in 0..=steps {
                let angle = std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
                line.push(centre + Vec3::new(angle.sin(), 0.0, -angle.cos()) * radius);
            }
            line.extend((1..60).map(|k| Vec3::new(radius, 0.0, radius + k as f32)));
            line
        };
        let lanes = [-5.0, 5.0];
        // Round a 40 m curve, each straight piece turns only a little from
        // the last, so the chain follows it.
        let radius = 40.0 * UNITS_A_METRE;
        let placed = wheel_paths(&turn(radius), &lanes, 10.0, 1.0, 4);
        let centre = Vec3::new(0.0, 0.0, radius);
        let round: Vec<&PlacedWear> = placed
            .iter()
            .filter(|w| w.position.x > 1.0 && w.position.z < radius - 1.0)
            .collect();
        assert!(round.len() >= 4, "{}", round.len());
        for wear in &round {
            let (width_along, _) = wear.axes();
            let out = (wear.position - centre).normalize();
            assert!(
                width_along.dot(out).abs() < 0.05,
                "{} {width_along}",
                wear.position
            );
        }
        // Round a 10 m corner each car takes its own line: none there.
        let radius = 10.0 * UNITS_A_METRE;
        let centre = Vec3::new(0.0, 0.0, radius);
        let placed = wheel_paths(&turn(radius), &lanes, 10.0, 1.0, 4);
        assert!(!placed.is_empty());
        for wear in &placed {
            let out = wear.position - centre;
            assert!(
                out.x < 0.5 * radius || out.z > -0.5 * radius,
                "{}",
                wear.position
            );
        }
    }

    #[test]
    fn a_restriped_roads_old_lines_ghost_beside_its_lines_now() {
        let line = [Vec3::new(-150.0, 0.0, 0.0), Vec3::new(150.0, 0.0, 0.0)];
        let lines = [0.0, -6.0, 6.0];
        let seeds: Vec<Vec<PlacedWear>> = (0..40)
            .map(|seed| ghost_lines(&line, &lines, 9.0, 0.6, seed))
            .collect();
        // Some roads were re-striped, not all.
        let ghosted = seeds.iter().filter(|g| !g.is_empty()).count();
        assert!(ghosted > 10 && ghosted < 40, "{ghosted}");
        for wear in seeds.iter().flatten() {
            assert_eq!(wear.decal, WearDecal::GhostLine);
            let z = wear.position.z;
            // Off a line now by a little, never on one, inside the road.
            let nearest = lines.iter().map(|l| (l - z).abs()).fold(f32::MAX, f32::min);
            assert!(
                (0.3 * UNITS_A_METRE..=1.21 * UNITS_A_METRE).contains(&nearest),
                "{z}"
            );
            assert!(z.abs() <= 9.0 - 0.6 * UNITS_A_METRE + 1e-3, "{z}");
            assert!(wear.position.x.abs() <= 150.0);
            let (width_along, normal) = wear.axes();
            assert!(width_along.x.abs() > 0.99 && normal.y > 0.99);
        }
        // An old solid line runs on for a stretch: its pieces overlap.
        let one = seeds
            .iter()
            .find(|g| g.len() >= 3 && !ghost_dashed(g[0].seed))
            .expect("a long ghost");
        let mut xs: Vec<f32> = one
            .iter()
            .filter(|w| w.position.z == one[0].position.z)
            .map(|w| w.position.x)
            .collect();
        xs.sort_by(f32::total_cmp);
        assert!(xs.windows(2).any(|p| p[1] - p[0] < 4.0 * UNITS_A_METRE));
        // An old dashed line's square-ended dashes lie a dash and a gap
        // apart, plain road between them.
        let dashed = seeds
            .iter()
            .flatten()
            .filter(|w| ghost_dashed(w.seed))
            .collect::<Vec<_>>();
        assert!(!dashed.is_empty());
        let first = dashed[0];
        let mut xs: Vec<f32> = dashed
            .iter()
            .filter(|w| w.position.z == first.position.z && w.seed == first.seed)
            .map(|w| w.position.x)
            .collect();
        xs.sort_by(f32::total_cmp);
        for pair in xs.windows(2) {
            let gap = pair[1] - pair[0];
            assert!(
                !(1e-3..=(DASH_PERIOD - 0.01) * UNITS_A_METRE).contains(&gap),
                "{xs:?}"
            );
        }
        // The same seed, the same ghosts; unworn, none.
        assert_eq!(seeds[3], ghost_lines(&line, &lines, 9.0, 0.6, 3));
        assert!((0..40).all(|seed| ghost_lines(&line, &lines, 9.0, 0.0, seed).is_empty()));
    }

    #[test]
    fn a_roads_condition_sets_its_wear_and_its_mix_of_cracks_and_repairs() {
        // Each condition reads back from the wear it sets, older ones
        // more worn.
        for pair in Condition::ALL.windows(2) {
            assert!(pair[0].wear() < pair[1].wear());
        }
        for condition in Condition::ALL {
            assert_eq!(Condition::of(condition.wear()), condition);
        }
        assert_eq!(Condition::of(0.0), Condition::New);
        let weight = |condition: Condition, decal: WearDecal| {
            let mix = asphalt_mix(condition.wear() as f32);
            let total: f32 = mix.iter().map(|(_, w)| w).sum();
            mix.iter()
                .find(|(d, _)| *d == decal)
                .map_or(0.0, |(_, w)| w / total)
        };
        // New: no cracks or holes at all; lightly used: its cracks mostly
        // sealed; deteriorated: potholes and cold patches, sealing given
        // up.
        for decal in [
            WearDecal::AsphaltCracks,
            WearDecal::AlligatorCracks,
            WearDecal::OpenPothole,
            WearDecal::ColdPatch,
        ] {
            assert_eq!(weight(Condition::New, decal), 0.0, "{decal:?}");
        }
        let light = Condition::LightlyUsed;
        assert!(weight(light, WearDecal::SealedCracks) > weight(light, WearDecal::AsphaltCracks));
        assert_eq!(weight(light, WearDecal::OpenPothole), 0.0);
        let (aged, worst) = (Condition::Aged, Condition::Deteriorated);
        for decal in [
            WearDecal::OpenPothole,
            WearDecal::ColdPatch,
            WearDecal::AlligatorCracks,
        ] {
            assert!(
                weight(worst, decal) > 1.5 * weight(aged, decal),
                "{decal:?}"
            );
        }
        assert!(weight(worst, WearDecal::SealedCracks) < weight(aged, WearDecal::SealedCracks));
        // And there's more of it, closer together.
        let long = [Vec3::new(-400.0, 0.0, 0.0), Vec3::new(400.0, 0.0, 0.0)];
        let count = |condition: Condition| {
            wear_along(&long, 20.0, Wear::Asphalt, condition.wear() as f32, 5).len()
        };
        assert!(count(worst) as f32 > 1.8 * count(aged) as f32);
        // A new road gets no cracks along it either.
        let line = [Vec3::new(-150.0, 0.0, 0.0), Vec3::new(150.0, 0.0, 0.0)];
        let lanes = [-5.0, 5.0];
        assert!((0..20).all(|seed| {
            crack_lines(&line, (&lanes, 10.0), (10.0, true), (0.05, 0.5), seed).is_empty()
        }));
    }

    #[test]
    fn a_roads_paint_wears_and_its_edges_crumble_as_it_ages() {
        let line = [Vec3::new(-150.0, 0.0, 0.0), Vec3::new(150.0, 0.0, 0.0)];
        let lines = [0.0, -9.0, 9.0];
        let worn = |wear: f32| -> usize {
            (0..10)
                .map(|seed| paint_wear(&line, &lines, wear, seed).len())
                .sum()
        };
        // Lightly used, the paint's still good; aged, worn in stretches;
        // left to crumble, worn over and over.
        assert_eq!(worn(Condition::LightlyUsed.wear() as f32), 0);
        let (aged, worst) = (worn(0.6), worn(0.95));
        assert!(
            aged > 0 && worst as f32 > 1.5 * aged as f32,
            "{aged} {worst}"
        );
        for wear in paint_wear(&line, &lines, 0.95, 3) {
            assert_eq!(wear.decal, WearDecal::PaintWear);
            assert!(lines.iter().any(|l| (wear.position.z - l).abs() < 1e-3));
            let (width_along, _) = wear.axes();
            assert!(width_along.x.abs() > 0.99);
        }
        assert_eq!(
            paint_wear(&line, &lines, 0.95, 3),
            paint_wear(&line, &lines, 0.95, 3)
        );
        // Crumbled edges only on a road left to go, their top edge at its
        // edge.
        let lanes = [-5.0, 5.0];
        let crumbled = |wear: f32, seed: u64| -> Vec<PlacedWear> {
            crack_lines(&line, (&lanes, 10.0), (10.0, true), (wear, 0.6), seed)
                .into_iter()
                .filter(|w| w.decal == WearDecal::CrumbledEdge)
                .collect()
        };
        assert!((0..10).all(|seed| crumbled(0.6, seed).is_empty()));
        let edges: Vec<PlacedWear> = (0..10).flat_map(|seed| crumbled(0.95, seed)).collect();
        assert!(edges.len() > 20, "{}", edges.len());
        let [_, height] = WearDecal::CrumbledEdge.size();
        for wear in &edges {
            let rotation = crate::rotation_from_orientation(Vec3::new(
                wear.orientation.x,
                wear.orientation.y,
                wear.orientation.z,
            ));
            let top = wear.position + rotation * Vec3::Y * (height * wear.scale / 2.0);
            assert!((top.z.abs() - 10.0).abs() < 0.05, "{}", top);
        }
        // More fatigue cracking, in longer patches, left to crumble.
        let fatigue = |wear: f32| -> usize {
            (0..10)
                .map(|seed| {
                    crack_lines(&line, (&lanes, 10.0), (10.0, true), (wear, 0.8), seed)
                        .iter()
                        .filter(|w| w.decal == WearDecal::AlligatorCracks)
                        .count()
                })
                .sum()
        };
        assert!(fatigue(0.95) as f32 > 2.0 * fatigue(0.6) as f32);
    }

    #[test]
    fn a_roads_cracks_run_along_it_in_broken_overlapping_lines() {
        let line = [Vec3::new(-150.0, 0.0, 0.0), Vec3::new(150.0, 0.0, 0.0)];
        // Two 3.5 m lanes, one each way, 7 m of asphalt.
        let lanes = [-1.75 * UNITS_A_METRE, 1.75 * UNITS_A_METRE];
        let lane_width = 3.5 * UNITS_A_METRE;
        let edge = 3.5 * UNITS_A_METRE;
        let cracks = |wear: f32, tires: f32, seed: u64| {
            crack_lines(
                &line,
                (&lanes, lane_width),
                (edge, true),
                (wear, tires),
                seed,
            )
        };
        let lengthwise = |placed: &[PlacedWear]| {
            placed
                .iter()
                .filter(|w| w.decal == WearDecal::LengthwiseCracks)
                .count()
        };
        let worn: Vec<Vec<PlacedWear>> = (0..30).map(|seed| cracks(1.0, 0.5, seed)).collect();
        let light: usize = (0..30)
            .map(|seed| lengthwise(&cracks(0.2, 0.5, seed)))
            .sum();
        let many: usize = worn.iter().map(|placed| lengthwise(placed)).sum();
        assert!(light > 0 && many > 2 * light, "{light} {many}");
        let [length, _] = WearDecal::LengthwiseCracks.size();
        let inside = edge - 0.35 * UNITS_A_METRE;
        for placed in &worn {
            for wear in placed
                .iter()
                .filter(|w| w.decal == WearDecal::LengthwiseCracks)
            {
                // Along the road, on it, near a wheel path, the joint or
                // an edge.
                let (width_along, normal) = wear.axes();
                assert!(width_along.x.abs() > 0.99 && normal.y > 0.99);
                let z = wear.position.z;
                assert!(z.abs() <= edge, "{z}");
                let runs = [
                    0.0,
                    inside,
                    -inside,
                    lanes[0] - markings::WHEEL_PATH * UNITS_A_METRE,
                    lanes[1] + markings::WHEEL_PATH * UNITS_A_METRE,
                ];
                let nearest = runs.iter().map(|r| (r - z).abs()).fold(f32::MAX, f32::min);
                assert!(nearest <= 0.21 * UNITS_A_METRE, "{z}");
            }
            // In from the edge they break: runs of a few pieces, then
            // sound road. Pieces in a run overlap, each a little to one
            // side of the last.
            let mut along: Vec<(f32, f32)> = placed
                .iter()
                .filter(|w| {
                    w.decal == WearDecal::LengthwiseCracks
                        && (w.position.z - inside).abs() <= 0.21 * UNITS_A_METRE
                })
                .map(|w| (w.position.x, w.position.z))
                .collect();
            along.sort_by(|a, b| a.0.total_cmp(&b.0));
            let covered: f32 = along.len() as f32 * length;
            assert!(covered < 0.85 * 300.0, "{covered}");
            if along.len() >= 2 {
                assert!(along.windows(2).any(|p| p[1].0 - p[0].0 > 1.5 * length));
            }
        }
        let stepped = worn.iter().flatten().collect::<Vec<_>>();
        assert!(stepped.windows(2).any(|p| {
            p[0].decal == p[1].decal
                && (p[0].position.z - p[1].position.z).abs() > 1e-3
                && (p[0].position.z - p[1].position.z).abs() < 0.41 * UNITS_A_METRE
        }));
        // Fatigue cracking only where it's worn hard by much traffic, in
        // its wheel paths.
        let fatigue: Vec<&PlacedWear> = worn
            .iter()
            .flatten()
            .filter(|w| w.decal == WearDecal::AlligatorCracks)
            .collect();
        assert!(!fatigue.is_empty());
        for wear in fatigue {
            let off = lanes
                .iter()
                .map(|m| ((wear.position.z - m).abs() - markings::WHEEL_PATH * UNITS_A_METRE).abs())
                .fold(f32::MAX, f32::min);
            assert!(off < 1e-3, "{}", wear.position);
        }
        assert!((0..30).all(|seed| {
            cracks(0.3, 0.0, seed)
                .iter()
                .all(|w| w.decal == WearDecal::LengthwiseCracks)
        }));
        // The same seed, the same cracks; unworn, none.
        assert_eq!(worn[4], cracks(1.0, 0.5, 4));
        assert!((0..30).all(|seed| cracks(0.0, 1.0, seed).is_empty()));
    }

    #[test]
    fn a_dirt_road_spills_gravel_onto_the_asphalt_it_runs_onto() {
        // Onto a road's edge at the origin, the road towards +Z.
        let edges: Vec<(Vec3, Vec3)> = (0..30)
            .map(|k| (Vec3::new(k as f32 * 100.0, 0.0, 0.0), Vec3::Z))
            .collect();
        let placed = gravel_fans(&edges, 12.0, 0.6, 5);
        let fans: Vec<&PlacedWear> = placed
            .iter()
            .filter(|w| w.decal == WearDecal::GravelFan)
            .collect();
        assert!(fans.len() >= 20 && fans.len() <= 30, "{}", fans.len());
        for fan in &fans {
            let at = edges[(fan.position.x / 100.0).round() as usize].0;
            // On the asphalt, its top edge just back at the road's edge,
            // as wide as the way in and a little more.
            let [across, deep] = WearDecal::GravelFan.size();
            let near = fan.position.z - deep * fan.scale / 2.0;
            assert!(near < 0.0 && near > -0.15 * UNITS_A_METRE, "{near}");
            assert!((fan.position.x - at.x).abs() < 1e-3);
            assert!(across * fan.scale >= 12.0, "{}", fan.scale);
            let (width_along, normal) = fan.axes();
            let top = width_along.cross(Vec3::Y);
            assert!(normal.y > 0.99 && top.dot(-Vec3::Z) > 0.99, "{width_along}");
        }
        // Drifts kicked further, now and then, always onto the road.
        assert!(placed.iter().any(|w| w.decal == WearDecal::GravelDrift));
        assert!(placed.iter().all(|w| w.position.z > 0.0));
        assert_eq!(placed, gravel_fans(&edges, 12.0, 0.6, 5));
        assert!(gravel_fans(&edges, 12.0, 0.0, 5).is_empty());
    }

    #[test]
    fn gravel_spills_and_drifts_bring_real_loose_stones_over_the_ones_they_paint() {
        let grounds = Grounds::new(|_| None);
        for decal in [WearDecal::GravelFan, WearDecal::GravelDrift] {
            let maps = decal.generate(7, &grounds);
            assert_eq!(maps.bank.len(), 3, "{decal:?}");
            let [width, height] = decal.size();
            let finest = &maps.bank[0].silt;
            let stones = finest.indices.len() / 3;
            assert!(stones > 200, "{decal:?} {stones}");
            // Fewer triangles each level, the same box at all of them: the
            // picture, from just under the ground to 4 cm up.
            for level in &maps.bank {
                let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for p in &level.silt.positions {
                    low = low.min(Vec3::from_array(*p));
                    high = high.max(Vec3::from_array(*p));
                }
                assert!((high.x - low.x - width).abs() < 0.01, "{low} {high}");
                assert!((high.z - low.z - height).abs() < 0.01, "{low} {high}");
                assert!((high.y - bank::STONES.top * UNITS_A_METRE).abs() < 1e-4);
                assert!((low.y + bank::STONES.sink * UNITS_A_METRE).abs() < 1e-4);
                // Every stone faces up, its colour where its decal paints it.
                for (n, uv) in level.silt.normals.iter().zip(&level.silt.uvs) {
                    assert!(n[1] > 0.0, "{n:?}");
                    assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
                }
            }
            assert!(maps.bank[2].silt.indices.len() < maps.bank[0].silt.indices.len() / 4);
            let files = decal.files(7);
            assert!(
                files
                    .bank
                    .as_deref()
                    .is_some_and(|f| f.ends_with("_stones.glb"))
            );
            assert!(maps.bank_glb(&files).is_some());
            let props = decal.props(7, 1.0);
            assert_eq!(props.len(), 1);
            assert_eq!(props[0].name(), "LooseStones");
            assert_eq!(decal.mesh_size(1.0).map(|s| s[2]), Some(height));
        }
    }

    #[test]
    fn a_downspout_washes_out_the_ground_from_where_its_water_lands() {
        // Spouts along a wall, pouring out towards +X.
        let spouts: Vec<(Vec3, Vec3)> = (0..30)
            .map(|k| (Vec3::new(0.0, 2.0, k as f32 * 20.0), Vec3::X))
            .collect();
        let placed = downspout_stains(&spouts, 0.5, 9);
        assert!(placed.len() >= 15 && placed.len() <= 30, "{}", placed.len());
        let [_, deep] = WearDecal::DownspoutStain.size();
        for stain in &placed {
            assert_eq!(stain.decal, WearDecal::DownspoutStain);
            let at = spouts[(stain.position.z / 20.0).round() as usize].0;
            // Lying out from where the water lands, its top edge just
            // back towards the wall, at the ground's height there.
            let near = stain.position.x - deep * stain.scale / 2.0;
            assert!(near < 0.0 && near > -0.2 * UNITS_A_METRE, "{near}");
            assert!((stain.position.z - at.z).abs() < 1e-3 && stain.position.y == at.y);
            let (width_along, normal) = stain.axes();
            let top = width_along.cross(Vec3::Y);
            assert!(normal.y > 0.99 && top.dot(-Vec3::X) > 0.99, "{width_along}");
        }
        // Older, more of them and bigger.
        let old = downspout_stains(&spouts, 1.0, 9);
        assert_eq!(old.len(), spouts.len());
        let mean = |p: &[PlacedWear]| p.iter().map(|w| w.scale).sum::<f32>() / p.len() as f32;
        assert!(mean(&old) > mean(&placed));
        assert_eq!(placed, downspout_stains(&spouts, 0.5, 9));
        assert!(downspout_stains(&spouts, 0.0, 9).is_empty());
    }

    #[test]
    fn cars_waiting_at_a_stop_line_drip_oil_down_the_lanes_coming_in() {
        // A stop line across a road at the origin, its way out +Z: the
        // lane coming in is at +X (on the left of the way out).
        let stops = [(Vec3::ZERO, Vec3::Z)];
        let lanes = [-5.0, 5.0];
        let placed = stop_drips(&stops, &lanes, 0.8, 3);
        assert!(!placed.is_empty());
        for wear in &placed {
            assert_eq!(wear.decal, WearDecal::OilStain);
            let at = wear.position;
            assert!((at.x - 5.0).abs() <= 0.31 * UNITS_A_METRE, "{at}");
            // Behind the line, under one of up to three queued cars.
            let back = at.z / UNITS_A_METRE;
            assert!(
                back > FIRST_CAR - 1.0 && back < FIRST_CAR + 2.0 * CAR_GAP + 1.0,
                "{at}"
            );
            assert!(wear.scale <= 1.0);
        }
        // Nearly every stop line has its first car's drips; more queue
        // the more worn; the same seed, the same drips.
        let many: Vec<(Vec3, Vec3)> = (0..40)
            .map(|k| (Vec3::new(k as f32 * 100.0, 0.0, 0.0), Vec3::Z))
            .collect();
        let first = |amount: f32| {
            let drips = stop_drips(&many, &lanes, amount, 9);
            many.iter()
                .filter(|(point, _)| {
                    drips.iter().any(|w| {
                        (w.position.x - point.x - 5.0).abs() < 2.0
                            && w.position.z < 4.0 * UNITS_A_METRE
                    })
                })
                .count()
        };
        assert!(first(0.6) >= 30, "{}", first(0.6));
        let light = stop_drips(&many, &lanes, 0.2, 9).len();
        let heavy = stop_drips(&many, &lanes, 1.0, 9).len();
        assert!(heavy > light, "{light} {heavy}");
        assert_eq!(placed, stop_drips(&stops, &lanes, 0.8, 3));
        assert!(stop_drips(&stops, &lanes, 0.0, 3).is_empty());
    }

    #[test]
    fn cars_skid_wide_round_a_sharp_bend_but_not_down_a_straight() {
        // Along +X, then a right-hand quarter turn 20 m round (its middle
        // at +Z), then on along +Z.
        let radius = 20.0 * UNITS_A_METRE;
        let centre = Vec3::new(0.0, 0.0, radius);
        let mut line: Vec<Vec3> = (0..60)
            .map(|k| Vec3::new(k as f32 - 60.0, 0.0, 0.0))
            .collect();
        let steps = (radius * std::f32::consts::FRAC_PI_2).ceil() as usize;
        for k in 0..=steps {
            let angle = std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
            line.push(centre + Vec3::new(angle.sin(), 0.0, -angle.cos()) * radius);
        }
        line.extend((1..60).map(|k| Vec3::new(radius, 0.0, radius + k as f32)));
        let lanes = [-5.0, 5.0];
        let placed: Vec<PlacedWear> = (0..6)
            .flat_map(|seed| bend_skids(&line, &lanes, 10.0, 1.0, seed))
            .collect();
        assert!(!placed.is_empty());
        for wear in &placed {
            assert_eq!(wear.decal, WearDecal::BendSkids);
            // Round the bend, in a lane, drifted no further out than a
            // quarter lane.
            let out = wear.position - centre;
            let reach = out.length();
            assert!(
                reach > radius - 5.0 - 0.6 && reach < radius + 5.0 + 4.6,
                "{} {reach}",
                wear.position
            );
            assert!(
                out.x > -12.0 * UNITS_A_METRE && out.z < 12.0 * UNITS_A_METRE,
                "{}",
                wear.position
            );
            // The darker, outer tyre (the picture's top, right of its
            // width) towards the bend's outside.
            let (width_along, normal) = wear.axes();
            let top = width_along.cross(Vec3::Y);
            assert!(normal.y > 0.99);
            assert!(
                top.dot(out.normalize()) > 0.5,
                "{width_along} at {}",
                wear.position
            );
        }
        // Short slides, not a band round the whole bend: down each lane
        // most of it stays clean.
        let bend = radius * std::f32::consts::FRAC_PI_2 + 6.0 * UNITS_A_METRE;
        let [length, _] = WearDecal::BendSkids.size();
        for seed in 0..6 {
            let skids = bend_skids(&line, &lanes, 10.0, 1.0, seed);
            for middle in lanes {
                // Angles round the bend each piece covers, merged.
                let mut spans: Vec<(f32, f32)> = skids
                    .iter()
                    .filter(|w| ((w.position - centre).length() - (radius - middle)).abs() < 4.0)
                    .map(|w| {
                        let out = w.position - centre;
                        let r = out.length();
                        let angle = out.x.atan2(-out.z);
                        (angle - length / 2.0 / r, angle + length / 2.0 / r)
                    })
                    .collect();
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut covered = 0.0;
                let mut reach = f32::MIN;
                for (from, to) in spans {
                    covered += (to - from.max(reach)).max(0.0);
                    reach = reach.max(to);
                }
                assert!(
                    covered * (radius - middle) < 0.6 * bend,
                    "{seed} {middle} {covered}"
                );
            }
        }
        // Down a straight, no skids; the same seed, the same skids.
        let straight = [Vec3::new(-100.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)];
        assert!(bend_skids(&straight, &lanes, 10.0, 1.0, 1).is_empty());
        assert_eq!(
            bend_skids(&line, &lanes, 10.0, 1.0, 2),
            bend_skids(&line, &lanes, 10.0, 1.0, 2)
        );
        assert!(bend_skids(&line, &lanes, 10.0, 0.0, 2).is_empty());
    }

    #[test]
    fn wheel_paths_wear_down_each_lane_in_stretches_and_only_in_lanes_wide_enough() {
        let line = [Vec3::new(-100.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)];
        let lanes = [-5.0, 5.0];
        let placed = wheel_paths(&line, &lanes, 10.0, 0.6, 7);
        assert!(!placed.is_empty());
        for wear in &placed {
            assert_eq!(wear.decal, WearDecal::WheelRuts);
            assert!(lanes.iter().any(|z| (wear.position.z - z).abs() < 1e-3));
            assert!(wear.position.x.abs() <= 100.0);
            // Its width runs down the lane, at its real size (the paths
            // stay a car's track apart).
            assert_eq!(wear.scale, 1.0);
            let (width_along, normal) = wear.axes();
            assert!(
                width_along.x.abs() > 0.99 && normal.y > 0.99,
                "{width_along} {normal}"
            );
        }
        // More worn, more of it; the same seed, the same ruts.
        let light = wheel_paths(&line, &lanes, 10.0, 0.15, 7).len();
        let heavy = wheel_paths(&line, &lanes, 10.0, 1.0, 7).len();
        assert!(
            heavy > placed.len() && placed.len() > light,
            "{light} {} {heavy}",
            placed.len()
        );
        assert_eq!(placed, wheel_paths(&line, &lanes, 10.0, 0.6, 7));
        // Even fully worn, no lane is one band end to end: plain road
        // breaks it, and the pieces don't all sit evenly apart.
        let [length, _] = WearDecal::WheelRuts.size();
        for seed in 0..6 {
            let worn = wheel_paths(&line, &lanes, 10.0, 1.0, seed);
            for middle in lanes {
                let mut down: Vec<f32> = worn
                    .iter()
                    .filter(|w| (w.position.z - middle).abs() < 1e-3)
                    .map(|w| w.position.x)
                    .collect();
                down.sort_by(f32::total_cmp);
                let gaps: Vec<f32> = down.windows(2).map(|pair| pair[1] - pair[0]).collect();
                assert!(
                    down.len() < 200 / 3 && gaps.iter().any(|&gap| gap > 1.2 * length),
                    "{seed} {down:?}"
                );
                let spread = gaps.iter().copied().fold(0.0, f32::max)
                    - gaps.iter().copied().fold(f32::MAX, f32::min);
                assert!(spread > 0.2 * length, "{seed} {gaps:?}");
            }
        }
        // None unworn, none in a lane too narrow for a car's two wheels.
        assert!(wheel_paths(&line, &lanes, 10.0, 0.0, 7).is_empty());
        assert!(wheel_paths(&line, &lanes, 4.0, 1.0, 7).is_empty());
    }

    #[test]
    fn a_roads_tire_wear_keeps_only_its_share_of_skid_marks() {
        let line = [Vec3::new(-800.0, 0.0, 0.0), Vec3::new(800.0, 0.0, 0.0)];
        let all = wear_along(&line, 20.0, Wear::Asphalt, 1.0, 3);
        let skids = |placed: &[PlacedWear]| {
            placed
                .iter()
                .filter(|w| w.decal == WearDecal::SkidMarks)
                .count()
        };
        assert!(skids(&all) >= 4, "{}", skids(&all));
        let half = fewer_skids(all.clone(), 0.5, 9);
        assert!(skids(&half) < skids(&all) && skids(&half) > 0);
        // Only skids go; the same seed, the same ones.
        assert_eq!(half.len() + skids(&all) - skids(&half), all.len());
        assert_eq!(half, fewer_skids(all.clone(), 0.5, 9));
        assert_eq!(skids(&fewer_skids(all.clone(), 0.0, 9)), 0);
        assert_eq!(fewer_skids(all.clone(), 1.0, 9), all);
    }

    #[test]
    fn a_looks_own_mesh_is_the_size_its_kind_says_for_every_look() {
        // So a road can place it without reading the file.
        let grounds = Grounds::new(|_| None);
        for decal in WearDecal::ALL {
            let Some(size) = decal.mesh_size(1.0) else {
                assert!(decal.generate(5, &grounds).bank.is_empty(), "{decal:?}");
                continue;
            };
            for seed in [5, 9] {
                let maps = decal.generate(seed, &grounds);
                let Some(finest) = maps.bank.first() else {
                    continue;
                };
                let (min, max) = finest
                    .silt
                    .positions
                    .iter()
                    .chain(&finest.leaves.positions)
                    .fold(
                        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                        |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
                    );
                let got = max - min;
                assert!(
                    got.abs_diff_eq(Vec3::from_array(size), 1e-3),
                    "{decal:?} {seed}: {got} against {size:?}"
                );
            }
        }
    }

    #[test]
    fn patches_stand_a_few_millimetres_proud_of_the_road_with_a_real_edge() {
        let grounds = Grounds::new(|_| None);
        let (sink, top) = (
            bank::PATCH_SINK * UNITS_A_METRE,
            bank::PATCH_TOP * UNITS_A_METRE,
        );
        let mm = UNITS_A_METRE / 1000.0;
        for decal in [
            WearDecal::SealedPatch,
            WearDecal::ColdPatch,
            WearDecal::TrenchPatch,
        ] {
            for seed in [3, 8] {
                let maps = decal.generate(seed, &grounds);
                assert_eq!(maps.bank.len(), 3, "{decal:?}");
                let [w, h] = decal.size();
                // The same box for every look: the whole picture, from
                // under the road to the box's top.
                let finest = &maps.bank[0].silt;
                let (min, max) = finest.positions.iter().fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
                );
                assert!(
                    min.abs_diff_eq(Vec3::new(-w / 2.0, -sink, -h / 2.0), 1e-3),
                    "{min}"
                );
                assert!(
                    max.abs_diff_eq(Vec3::new(w / 2.0, top, h / 2.0), 1e-3),
                    "{max}"
                );
                assert_eq!(maps.bank[0].surface, "Patch");
                assert!(maps.bank[0].leaves.indices.is_empty());
                // Only the corners triangles use (a few kept for its box).
                let used: std::collections::HashSet<u32> = finest.indices.iter().copied().collect();
                assert_eq!(used.len(), finest.positions.len());
                // Mostly a few millimetres up (a cold patch's lumps more),
                // its edge going down under the road: a step, not a ramp.
                let up: Vec<f32> = finest
                    .positions
                    .iter()
                    .map(|p| p[1])
                    .filter(|&y| y > 0.0 && y < top - 1e-3)
                    .collect();
                assert!(up.len() > 2000, "{decal:?} {}", up.len());
                let mean = up.iter().sum::<f32>() / up.len() as f32;
                let (low, high) = match decal {
                    WearDecal::ColdPatch => (3.0, 15.0),
                    _ => (2.0, 8.0),
                };
                assert!(
                    mean > low * mm && mean < high * mm,
                    "{decal:?} {} mm",
                    mean / mm
                );
                let under = finest.positions.iter().filter(|p| p[1] < 0.0).count();
                assert!(under > 100, "{decal:?}: its edge goes under the road");
                // The silt's level ladder: each coarser one lighter.
                let triangles: Vec<usize> = maps
                    .bank
                    .iter()
                    .map(|level| level.silt.indices.len())
                    .collect();
                assert!(triangles[0] > triangles[1] * 3, "{triangles:?}");
                // It comes as a RaisedPatch at the decal's middle.
                let props = decal.props(seed, 1.0);
                assert_eq!(props.len(), 1);
                assert_eq!(props[0].name(), "RaisedPatch");
                assert_eq!(Some(&props[0].model), decal.files(seed).bank.as_ref());
                assert!(props[0].model.ends_with("_raised.glb"));
                assert_eq!((props[0].along, props[0].toward_top), (0.0, 0.0));
                let glb = maps.bank_glb(&decal.files(seed)).unwrap();
                assert_eq!(&glb[..4], b"glTF");
            }
        }
        // Tar-sealed cracks: bands of tar a millimetre or two proud, a thin
        // mesh only where the tar is.
        let maps = WearDecal::SealedCracks.generate(3, &grounds);
        let finest = &maps.bank[0].silt;
        let up: Vec<f32> = finest
            .positions
            .iter()
            .map(|p| p[1])
            .filter(|&y| y > 0.0 && y < top - 1e-3)
            .collect();
        let mean = up.iter().sum::<f32>() / up.len() as f32;
        assert!(mean > 0.5 * mm && mean < 3.5 * mm, "{} mm", mean / mm);
        let [w, h] = WearDecal::SealedCracks.size();
        let cells = (w / (0.01 * UNITS_A_METRE)) * (h / (0.01 * UNITS_A_METRE));
        let triangles = finest.indices.len() as f32 / 3.0;
        assert!(
            triangles < cells * 0.6,
            "{triangles} triangles of {cells} cells"
        );
        // A pothole's hole, cracks and lines stay flat pictures.
        for decal in [
            WearDecal::OpenPothole,
            WearDecal::AsphaltCracks,
            WearDecal::WhiteLine,
        ] {
            assert_eq!(decal.files(3).bank, None);
            assert!(decal.props(3, 1.0).is_empty());
        }
    }

    #[test]
    fn curb_leaves_darken_the_curbs_foot_with_a_damp_band_facing_out_of_it() {
        // On flat ground, its width along +X: the curb is toward +Z.
        let centre = Vec3::new(3.0, 1.0, 2.0);
        let decal = WearDecal::CurbLeaves;
        let foot = curb_foot(decal, 1.0, centre, Vec3::Y, Vec3::X).unwrap();
        let get = |name: &str| {
            foot.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        };
        let (Some(Value::Vector3(at)), Some(Value::Vector3(size)), Some(Value::Vector3(turn))) =
            (get("Position"), get("Size"), get("Orientation"))
        else {
            panic!("{foot:?}")
        };
        let [length, depth] = decal.size();
        // Along the decal's top edge, from just under the ground up.
        assert!((at.z - (centre.z + depth / 2.0)).abs() < 1e-4, "{at:?}");
        assert!((at.x - centre.x).abs() < 1e-4);
        let bottom = at.y - size.y / 2.0;
        assert!(
            bottom < centre.y && bottom > centre.y - 0.05,
            "{at:?} {size:?}"
        );
        assert!(at.y + size.y / 2.0 > centre.y + 0.3, "{at:?} {size:?}");
        assert!((size.x - length).abs() < 1e-4);
        // Facing out of the curb (-Z), upright (its picture's top up).
        let rotation = crate::rotation_from_orientation(Vec3::new(turn.x, turn.y, turn.z));
        assert!((-(rotation * Vec3::Z)).distance(Vec3::NEG_Z) < 1e-3);
        assert!((rotation * Vec3::Y).distance(Vec3::Y) < 1e-3);
        assert_eq!(get("Texture"), Some(Value::String(CURB_FOOT_COLOR.into())));
        // Darkest at the ground, clear at the top.
        let maps = curb_foot_maps();
        let w = maps.width as usize;
        let row = |y: usize| {
            maps.color[y * w..(y + 1) * w]
                .iter()
                .map(|c| f32::from(c[3]))
                .sum::<f32>()
                / w as f32
        };
        assert!(
            row(maps.height as usize - 3) > 150.0,
            "{}",
            row(maps.height as usize - 3)
        );
        assert!(row(1) < 10.0, "{}", row(1));
        // Others have none.
        assert!(curb_foot(WearDecal::CurbGravel, 1.0, centre, Vec3::Y, Vec3::X).is_none());
    }

    #[test]
    fn placed_curb_leaves_bring_their_pieces_and_keep_their_box_off_them() {
        // Lying on flat ground, its width along +X, so its top edge (the
        // curb) is toward +Z (+Y = -normal × X).
        let placed = PlacedWear {
            decal: WearDecal::CurbLeaves,
            seed: 4,
            position: Vec3::new(3.0, 1.0, 2.0),
            orientation: orientation_on(Vec3::Y, Vec3::X),
            scale: 1.0,
        };
        let parts = placed.prop_parts(|_| Some([2.8, 0.28, 2.8]));
        assert_eq!(parts.len(), WearDecal::CurbLeaves.props(4, 1.0).len());
        let leaves: Vec<Vector3> = parts
            .iter()
            .filter(|part| part.contains(&("MeshId", Value::String(LEAF_LITTER.into()))))
            .filter_map(|part| match part.iter().find(|(n, _)| *n == "Position") {
                Some((_, Value::Vector3(at))) => Some(*at),
                _ => None,
            })
            .collect();
        assert!(!leaves.is_empty());
        for at in &leaves {
            // On the ground, toward the curb.
            assert!(at.y > 1.0 && at.y < 1.2, "{at:?}");
            assert!(at.z > 2.0, "{at:?}");
        }
        let properties = placed.properties();
        let get = |name: &str| {
            properties
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        };
        let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) = (get("Position"), get("Size"))
        else {
            panic!("{properties:?}")
        };
        assert!(
            (at.y + size.z / 2.0 - (1.0 + ABOVE_PROPS)).abs() < 1e-4,
            "{at:?} {size:?}"
        );
        // Others are as before.
        let gravel = PlacedWear {
            decal: WearDecal::CurbGravel,
            ..placed
        };
        assert!(gravel.prop_parts(|_| Some([1.0; 3])).is_empty());
        assert!(
            gravel
                .properties()
                .contains(&("Position", Value::Vector3(Vector3::new(3.0, 1.0, 2.0))))
        );
    }

    #[test]
    fn the_asphalt_wear_lies_on_the_road_and_the_same_seed_gives_the_same_decals() {
        let line: Vec<Vec3> = (0..=20)
            .map(|i| Vec3::new(i as f32 * 10.0, 2.0, 0.0))
            .collect();
        let width = 20.0;
        let wear = wear_along(&line, width, Wear::Asphalt, 1.0, 7);
        // Every place taken: on a road left to crumble, one every 4 units.
        assert_eq!(wear.len(), 50);
        assert_eq!(wear, wear_along(&line, width, Wear::Asphalt, 1.0, 7));
        assert_ne!(wear, wear_along(&line, width, Wear::Asphalt, 1.0, 8));
        for placed in &wear {
            // Within the road: a track's height across it, anything
            // else turned any way, its longer side.
            let [w, h] = placed.decal.size();
            let across = if placed.decal.runs_along() {
                h
            } else {
                w.max(h)
            };
            let half = across * placed.scale / 2.0;
            assert!(
                placed.position.z.abs() + half <= width / 2.0 + 1e-3,
                "{placed:?}"
            );
            assert!((placed.position.y - 2.0).abs() < 1e-4);
            let rotation = crate::rotation_from_orientation(Vec3::new(
                placed.orientation.x,
                placed.orientation.y,
                placed.orientation.z,
            ));
            // Facing up off the road.
            assert!(
                (rotation * Vec3::NEG_Z).distance(Vec3::Y) < 1e-3,
                "{placed:?}"
            );
        }
        let half_worn = wear_along(&line, width, Wear::Asphalt, 0.5, 7).len();
        assert!((4..=16).contains(&half_worn), "{half_worn}");
        assert!(wear_along(&line, width, Wear::Asphalt, 0.0, 7).is_empty());
    }

    #[test]
    fn gutter_wear_lies_along_both_curbs_with_its_top_edge_against_them() {
        let line: Vec<Vec3> = (0..=10)
            .map(|i| Vec3::new(0.0, 0.0, i as f32 * -10.0))
            .collect();
        let width = 20.0;
        let wear = wear_along(&line, width, Wear::Gutter, 1.0, 3);
        let right = wear.iter().filter(|placed| placed.position.x > 0.0).count();
        let left = wear.iter().filter(|placed| placed.position.x < 0.0).count();
        assert!(right >= 8 && left >= 8, "{right} right, {left} left");
        for placed in &wear {
            assert!(placed.decal.against_curb());
            let rotation = crate::rotation_from_orientation(Vec3::new(
                placed.orientation.x,
                placed.orientation.y,
                placed.orientation.z,
            ));
            let top = rotation * Vec3::Y;
            let side = placed.position.x.signum();
            assert!((top - Vec3::X * side).length() < 1e-3, "{placed:?}");
            let [_, h] = placed.decal.size();
            assert!((placed.position.x.abs() + h * placed.scale / 2.0 - width / 2.0).abs() < 1e-3);
        }
    }

    #[test]
    fn a_trail_runs_down_the_middle_as_wide_as_the_path() {
        let line = [Vec3::ZERO, Vec3::new(60.0, 6.0, 0.0)];
        let wear = wear_along(&line, 6.0, Wear::Trail, 1.0, 1);
        assert!(wear.len() >= 3);
        for placed in &wear {
            assert_eq!(placed.decal, WearDecal::DirtTrail);
            assert!((placed.decal.size()[1] * placed.scale - 6.0).abs() < 1e-3);
            assert!(placed.position.z.abs() < 1e-4);
            let properties = placed.properties();
            assert!(properties.iter().any(|(name, _)| *name == "Position"));
        }
    }

    #[test]
    fn a_wear_decals_properties_make_a_projected_decal_of_it() {
        let mut world = World::new();
        let id = world.create(ClassName::ProjectedDecal).unwrap();
        for (name, value) in WearDecal::SealedPatch.properties(7, 2.0) {
            world.set_property(id, name, value).unwrap();
        }
        let decal = world.get(id).unwrap();
        assert_eq!(
            decal.property("HeightMap").and_then(Value::as_str),
            Some("assets/decals/SealedPatch-00000007_height.png")
        );
        let size = decal.property("Size").and_then(Value::as_vector3).unwrap();
        // 1.8 m, twice over.
        assert!((size.x - 3.6 / 0.35).abs() < 1e-3, "{size:?}");
        let depth = decal.property("Depth").and_then(Value::as_number).unwrap();
        assert!((depth - 0.04 / 0.35).abs() < 1e-4, "{depth}");
    }
}
