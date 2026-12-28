//! A wall's two sides, each with its own finish (Paul's "inside and
//! outside walls"): brick, siding, stone, stucco, shingles, concrete,
//! metal, cut stone, ledgestone, block, painted or limewashed brick or
//! adobe on the outside; drywall, wallpaper, wainscoting, brick, paneling,
//! tile or plaster on the inside.
//!
//! A finish is set for the whole plan (FloorPlan `OutsideFinish` and
//! `InsideFinish`), for a room's side of its walls (PlanRoom `WallFinish`)
//! or for one wall (PlanWall `OutsideFinish` and `InsideFinish`); the
//! nearest one wins: the wall's own, then its room's, then the plan's.
//! Which side of a wall is outside comes from the plan's outlines: the
//! faces round the outside of the building are outside, every face round
//! a space the walls close is inside (a wall between two rooms has two
//! inside sides).
//!
//! Each finish is a skin of its own thickness laid into the wall's face
//! (as the cladding is, `cladding.rs`), cut round doors and windows, drawn
//! with the finish's material file at its real size. The files come with
//! the editor, which writes them into the project the first time a finish
//! is used ([`Finish::material_file`]); until one is there a skin is drawn
//! with the finish's nearest built-in material.

mod relief;

pub(crate) use relief::relief_drawn_within;
pub use relief::{Relief, Units};
pub(in crate::floor_plan) use relief::{face_finish, relief_block, sloped_top};

use super::cladding::{
    Layer, TOP_LIP, end_cap, foot_strip, open_ends, skin, skin_ends, wall_faces,
};
use super::finish::{Face, faces};
use super::*;
use crate::building::{TILE_SIZE, TexturePlace};

/// Units a finish stands proud of the wall's face, covering it.
const PROUD: f32 = 0.01;

/// How high wainscoting reaches, to its chair rail's top: 0.91 m (36 in),
/// painted drywall above it. `assets/finishes/bake.py` draws its panels to
/// here, and the chair rail (`relief.rs` `CHAIR_RAIL`) caps it.
pub const WAINSCOT_HEIGHT: f32 = 2.6;

/// A finish on one side of a wall (`PlanWallFinish`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Finish {
    /// The next one up's: a wall's room's or plan's, a room's plan's. On
    /// a FloorPlan it's [`Finish::Plain`].
    #[default]
    Default,
    /// None: the wall's own material shows (and the plan's Cladding, on
    /// the outside, if it's on).
    Plain,
    // Outside finishes (Paul's outside sheet).
    Brick,
    LapSiding,
    BoardAndBatten,
    Fieldstone,
    Stucco,
    WoodShingles,
    Concrete,
    MetalCladding,
    // More outside finishes (the building gap list, 2026-12-25).
    Ashlar,
    Ledgestone,
    ConcreteBlock,
    PaintedBrick,
    LimewashedBrick,
    Adobe,
    // The gap list's wooden outside walls.
    HalfTimber,
    Shiplap,
    TongueAndGroove,
    FishScaleShingles,
    Logs,
    // Inside finishes (Paul's inside sheet).
    Drywall,
    FloralWallpaper,
    GeometricWallpaper,
    Wainscoting,
    OldBrick,
    WoodPaneling,
    SubwayTile,
    VenetianPlaster,
}

impl Finish {
    pub const ALL: [Finish; 29] = [
        Finish::Default,
        Finish::Plain,
        Finish::Brick,
        Finish::LapSiding,
        Finish::BoardAndBatten,
        Finish::Fieldstone,
        Finish::Stucco,
        Finish::WoodShingles,
        Finish::Concrete,
        Finish::MetalCladding,
        Finish::Ashlar,
        Finish::Ledgestone,
        Finish::ConcreteBlock,
        Finish::PaintedBrick,
        Finish::LimewashedBrick,
        Finish::Adobe,
        Finish::HalfTimber,
        Finish::Shiplap,
        Finish::TongueAndGroove,
        Finish::FishScaleShingles,
        Finish::Logs,
        Finish::Drywall,
        Finish::FloralWallpaper,
        Finish::GeometricWallpaper,
        Finish::Wainscoting,
        Finish::OldBrick,
        Finish::WoodPaneling,
        Finish::SubwayTile,
        Finish::VenetianPlaster,
    ];

    /// The finishes with a look of their own (not Default or Plain).
    pub fn looks() -> impl Iterator<Item = Finish> {
        Finish::ALL.into_iter().skip(2)
    }

    /// Its name, as `PlanWallFinish` has it.
    pub fn name(self) -> &'static str {
        match self {
            Finish::Default => "Default",
            Finish::Plain => "Plain",
            Finish::Brick => "Brick",
            Finish::LapSiding => "LapSiding",
            Finish::BoardAndBatten => "BoardAndBatten",
            Finish::Fieldstone => "Fieldstone",
            Finish::Stucco => "Stucco",
            Finish::WoodShingles => "WoodShingles",
            Finish::Concrete => "Concrete",
            Finish::MetalCladding => "MetalCladding",
            Finish::Ashlar => "Ashlar",
            Finish::Ledgestone => "Ledgestone",
            Finish::ConcreteBlock => "ConcreteBlock",
            Finish::PaintedBrick => "PaintedBrick",
            Finish::LimewashedBrick => "LimewashedBrick",
            Finish::Adobe => "Adobe",
            Finish::HalfTimber => "HalfTimber",
            Finish::Shiplap => "Shiplap",
            Finish::TongueAndGroove => "TongueAndGroove",
            Finish::FishScaleShingles => "FishScaleShingles",
            Finish::Logs => "Logs",
            Finish::Drywall => "Drywall",
            Finish::FloralWallpaper => "FloralWallpaper",
            Finish::GeometricWallpaper => "GeometricWallpaper",
            Finish::Wainscoting => "Wainscoting",
            Finish::OldBrick => "OldBrick",
            Finish::WoodPaneling => "WoodPaneling",
            Finish::SubwayTile => "SubwayTile",
            Finish::VenetianPlaster => "VenetianPlaster",
        }
    }

    /// What the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Finish::Default => "Match house",
            Finish::Plain => "Plain wall",
            Finish::Brick => "Red brick",
            Finish::LapSiding => "Lap siding",
            Finish::BoardAndBatten => "Board and batten",
            Finish::Fieldstone => "Fieldstone",
            Finish::Stucco => "Stucco",
            Finish::WoodShingles => "Wood shingles",
            Finish::Concrete => "Architectural concrete",
            Finish::MetalCladding => "Ribbed metal",
            Finish::Ashlar => "Cut stone",
            Finish::Ledgestone => "Stacked ledgestone",
            Finish::ConcreteBlock => "Concrete block",
            Finish::PaintedBrick => "Painted brick",
            Finish::LimewashedBrick => "Limewashed brick",
            Finish::Adobe => "Adobe",
            Finish::HalfTimber => "Half-timber",
            Finish::Shiplap => "Shiplap",
            Finish::TongueAndGroove => "Tongue and groove",
            Finish::FishScaleShingles => "Fish-scale shingles",
            Finish::Logs => "Log wall",
            Finish::Drywall => "Painted drywall",
            Finish::FloralWallpaper => "Floral wallpaper",
            Finish::GeometricWallpaper => "Geometric wallpaper",
            Finish::Wainscoting => "Wainscoting",
            Finish::OldBrick => "Exposed old brick",
            Finish::WoodPaneling => "Wood paneling",
            Finish::SubwayTile => "Subway tile",
            Finish::VenetianPlaster => "Venetian plaster",
        }
    }

    /// One line on what it looks like, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Finish::Default => "Takes the room's or the house's finish.",
            Finish::Plain => "No finish: the wall's own material shows.",
            Finish::Brick => "Red clay brick in running bond.",
            Finish::LapSiding => "Horizontal clapboards, painted white: tint it any color.",
            Finish::BoardAndBatten => "Vertical wood boards with battens over the joints.",
            Finish::Fieldstone => "Irregular dry-stacked natural stone.",
            Finish::Stucco => "Textured render in warm cream.",
            Finish::WoodShingles => "Weathered cedar shingles in staggered courses.",
            Finish::Concrete => "Smooth form panels with tie holes.",
            Finish::MetalCladding => "Dark ribbed metal panels.",
            Finish::Ashlar => "Squared limestone blocks in level courses.",
            Finish::Ledgestone => "Thin split stones dry-stacked in rough courses.",
            Finish::ConcreteBlock => "Gray 16 by 8 inch blocks in running bond.",
            Finish::PaintedBrick => "Brick painted white: tint it any color.",
            Finish::LimewashedBrick => "Red brick under a worn chalky limewash.",
            Finish::Adobe => "Hand-smoothed earth plaster in warm earth orange.",
            Finish::HalfTimber => "Dark oak posts, rails and braces framing cream lime plaster.",
            Finish::Shiplap => {
                "Wide flat boards with a narrow shadow gap, painted white: tint it any color."
            }
            Finish::TongueAndGroove => "Upright cedar boards with V-grooves, clear-finished.",
            Finish::FishScaleShingles => {
                "Round-butt shingles in staggered courses, painted white: tint it any color."
            }
            Finish::Logs => "Round peeled logs of a few thicknesses, tightly joined.",
            Finish::Drywall => "Smooth painted wall, warm white: tint it any color.",
            Finish::FloralWallpaper => "Vintage roses and leaves on cream.",
            Finish::GeometricWallpaper => "Gold octagons on navy.",
            Finish::Wainscoting => "White raised panels to chair height, painted wall above.",
            Finish::OldBrick => "Aged red brick with whitewash and worn mortar.",
            Finish::WoodPaneling => "Warm pine tongue-and-groove boards, up and down.",
            Finish::SubwayTile => "Glossy white 3 by 6 tiles with gray grout.",
            Finish::VenetianPlaster => "Burnished mottled plaster in warm taupe.",
        }
    }

    /// Whether it's one of the outside sheet's (else the inside's).
    pub fn is_outside(self) -> bool {
        matches!(
            self,
            Finish::Brick
                | Finish::LapSiding
                | Finish::BoardAndBatten
                | Finish::Fieldstone
                | Finish::Stucco
                | Finish::WoodShingles
                | Finish::Concrete
                | Finish::MetalCladding
                | Finish::Ashlar
                | Finish::Ledgestone
                | Finish::ConcreteBlock
                | Finish::PaintedBrick
                | Finish::LimewashedBrick
                | Finish::Adobe
                | Finish::HalfTimber
                | Finish::Shiplap
                | Finish::TongueAndGroove
                | Finish::FishScaleShingles
                | Finish::Logs
        )
    }

    /// The stem of its maps' file names (`assets/finishes/<stem>_color.jpg`).
    pub fn stem(self) -> Option<&'static str> {
        Some(match self {
            Finish::Default | Finish::Plain => return None,
            Finish::Brick => "brick",
            Finish::LapSiding => "lap_siding",
            Finish::BoardAndBatten => "board_and_batten",
            Finish::Fieldstone => "fieldstone",
            Finish::Stucco => "stucco",
            Finish::WoodShingles => "wood_shingles",
            Finish::Concrete => "concrete",
            Finish::MetalCladding => "metal_cladding",
            Finish::Ashlar => "ashlar",
            Finish::Ledgestone => "ledgestone",
            Finish::ConcreteBlock => "concrete_block",
            Finish::PaintedBrick => "painted_brick",
            Finish::LimewashedBrick => "limewashed_brick",
            Finish::Adobe => "adobe",
            Finish::HalfTimber => "half_timber",
            Finish::Shiplap => "shiplap",
            Finish::TongueAndGroove => "tongue_and_groove",
            Finish::FishScaleShingles => "fish_scale_shingles",
            Finish::Logs => "logs",
            Finish::Drywall => "drywall",
            Finish::FloralWallpaper => "floral_wallpaper",
            Finish::GeometricWallpaper => "geometric_wallpaper",
            Finish::Wainscoting => "wainscoting",
            Finish::OldBrick => "old_brick",
            Finish::WoodPaneling => "wood_paneling",
            Finish::SubwayTile => "subway_tile",
            Finish::VenetianPlaster => "venetian_plaster",
        })
    }

    /// Where its material file goes in a project.
    pub fn material_file(self) -> Option<String> {
        self.stem()
            .map(|_| format!("assets/materials/finishes/{}.material.json", self.label()))
    }

    /// Where its map `kind` (`color`, `normal` or `rough_ao`) goes in a
    /// project.
    pub fn map_file(self, kind: &str) -> Option<String> {
        self.stem()
            .map(|stem| format!("assets/textures/finishes/{stem}_{kind}.jpg"))
    }

    /// The built-in material it sounds, weathers and breaks like, and is
    /// drawn with until its file is in the project.
    pub fn material(self) -> Material {
        match self {
            Finish::Default | Finish::Plain => Material::Plastic,
            Finish::Brick | Finish::OldBrick => Material::Brick,
            Finish::LapSiding | Finish::BoardAndBatten | Finish::WoodShingles => {
                Material::WoodPlanks
            }
            Finish::WoodPaneling | Finish::Wainscoting => Material::WoodPlanks,
            Finish::Fieldstone => Material::Slate,
            Finish::Stucco | Finish::Drywall | Finish::VenetianPlaster => Material::Plastic,
            Finish::FloralWallpaper | Finish::GeometricWallpaper => Material::Fabric,
            Finish::Concrete => Material::Concrete,
            Finish::MetalCladding => Material::Metal,
            Finish::Ashlar => Material::Granite,
            Finish::Ledgestone => Material::Slate,
            Finish::ConcreteBlock => Material::Concrete,
            Finish::PaintedBrick | Finish::LimewashedBrick => Material::Brick,
            Finish::Adobe => Material::Sand,
            Finish::HalfTimber | Finish::Logs => Material::Wood,
            Finish::Shiplap | Finish::TongueAndGroove | Finish::FishScaleShingles => {
                Material::WoodPlanks
            }
            Finish::SubwayTile => Material::Marble,
        }
    }

    /// Units of the wall's thickness it takes.
    pub fn thickness(self) -> f32 {
        match self {
            Finish::Default | Finish::Plain => 0.0,
            Finish::Brick | Finish::Fieldstone => 0.3,
            Finish::LapSiding | Finish::BoardAndBatten | Finish::WoodShingles => 0.15,
            Finish::Stucco | Finish::Concrete | Finish::MetalCladding => 0.1,
            Finish::OldBrick | Finish::WoodPaneling => 0.12,
            Finish::Wainscoting | Finish::SubwayTile => 0.06,
            Finish::Drywall | Finish::FloralWallpaper | Finish::GeometricWallpaper => 0.04,
            Finish::VenetianPlaster => 0.05,
            Finish::Ashlar | Finish::PaintedBrick | Finish::LimewashedBrick => 0.3,
            Finish::Ledgestone | Finish::ConcreteBlock => 0.25,
            Finish::Adobe => 0.15,
            Finish::HalfTimber => 0.2,
            Finish::Shiplap | Finish::TongueAndGroove | Finish::FishScaleShingles => 0.12,
            Finish::Logs => 0.3,
        }
    }

    pub fn of(value: Option<&Value>) -> Finish {
        match value {
            Some(Value::EnumItem(item)) => Finish::ALL
                .into_iter()
                .find(|finish| finish.name() == item.item)
                .unwrap_or_default(),
            _ => Finish::default(),
        }
    }
}

/// A finish and the colour it's tinted (white leaves it as pictured).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub finish: Finish,
    pub tint: Color3,
}

impl Default for Side {
    fn default() -> Self {
        Side {
            finish: Finish::Default,
            tint: WHITE,
        }
    }
}

const WHITE: Color3 = Color3::new(1.0, 1.0, 1.0);

impl Side {
    /// The side `finish` and `tint` (two properties) of `instance` set.
    pub(super) fn of(instance: &axcenity_core::Instance, finish: &str, tint: &str) -> Side {
        Side {
            finish: Finish::of(instance.property(finish)),
            tint: color(instance, tint, WHITE),
        }
    }

    /// The first of `sides` that isn't Default; `None` for Plain or none.
    fn first(sides: &[Side]) -> Option<Side> {
        sides
            .iter()
            .find(|side| side.finish != Finish::Default)
            .filter(|side| side.finish != Finish::Plain)
            .copied()
    }

    /// The layer it lays on a wall.
    pub(super) fn layer(self) -> Layer {
        Layer {
            material: self.finish.material(),
            variant: self.finish.material_file(),
            color: self.tint,
            thickness: self.finish.thickness(),
        }
    }
}

/// The finish on the outside face of the wall at `index`, if it has one
/// (`None` leaves it to the plan's Cladding).
pub fn outside_finish(plan: &Plan, index: usize) -> Option<Side> {
    let wall = &plan.walls[index];
    Side::first(&[wall.outside_finish, plan.settings.outside_finish])
}

/// The finish on the inside face of the wall at `index` facing `room`
/// (`None` where no PlanRoom is in that space), if it has one.
pub fn inside_finish(plan: &Plan, index: usize, room: Option<&Room>) -> Option<Side> {
    let wall = &plan.walls[index];
    let room = room.map_or_else(Side::default, |room| room.wall_finish);
    Side::first(&[wall.inside_finish, room, plan.settings.inside_finish])
}

/// The PlanRoom in `space` (one of `spaces`), if any: the room whose
/// point is in it and in no smaller space.
pub(super) fn room_in<'a>(
    plan: &'a Plan,
    spaces: &[Vec<Vec2>],
    space: &[Vec2],
) -> Option<&'a Room> {
    plan.rooms
        .iter()
        .find(|room| smallest_round(spaces, room.point).is_some_and(|s| s == space))
}

/// Each space the walls close, with its PlanRoom and its outline at the
/// walls' faces (each wall's own thickness in from its middle line).
pub(super) fn rooms_and_faces<'a>(
    plan: &'a Plan,
    layout: &Layout,
) -> Vec<(Option<&'a Room>, Vec<Vec2>)> {
    let spaces = layout.spaces(plan);
    spaces
        .iter()
        .map(|space| {
            (
                room_in(plan, &spaces, space),
                wall_faces(plan, space, false),
            )
        })
        .collect()
}

/// `block` (a skin piece on a face running `along`, its visible face its
/// +Z, whose texture starts at its top -X corner and runs down, as
/// `axcenity_mesh_edit::BLOCK_FACES` has it) with its texture placed so
/// every piece on a line of faces shares one: across from where `along`
/// crosses the plan's origin, down from the plan's ground.
pub(super) fn lined_up_on_face(mut block: Block, along: Vec2) -> Block {
    if let Look::Part { place, .. } = &mut block.look {
        let corner = block.center + block.rotation * (block.size * Vec3::new(-0.5, 0.5, -0.5));
        let u = Vec2::new(corner.x, corner.z).dot(along);
        *place = Some(TexturePlace {
            degrees: 0.0,
            offset: Vec2::new(u.rem_euclid(TILE_SIZE), (-corner.y).rem_euclid(TILE_SIZE)),
        });
    }
    block
}

/// The inside finishes on the faces of the wall at `index`: a skin on each
/// face round a space it closes, from the floor up to its top (or the
/// room's ceiling).
pub fn blocks(plan: &Plan, layout: &Layout, index: usize) -> Vec<Block> {
    let wall = &plan.walls[index];
    let any = plan.settings.inside_finish.finish != Finish::Default
        || wall.inside_finish.finish != Finish::Default
        || plan
            .rooms
            .iter()
            .any(|r| r.wall_finish.finish != Finish::Default);
    if !any {
        return Vec::new();
    }
    let mut out = Vec::new();
    let open = open_ends(plan, layout, index);
    for (room, inner) in rooms_and_faces(plan, layout) {
        let Some(side) = inside_finish(plan, index, room) else {
            continue;
        };
        let ceiling = room.is_some_and(|room| room.ceiling);
        // Under a ceiling, up to it; else just under the wall's own top
        // (`cladding::TOP_LIP`).
        let finish_top = |top: f32| {
            if ceiling {
                top.min(plan.settings.wall_height) - plan.settings.floor_thickness.max(0.0)
            } else {
                top - TOP_LIP
            }
        };
        // How high the finish on a face round the room reaches at a corner
        // of it (`skin_ends`).
        let cover = |face: &Face, corner: Vec2| {
            let i = face.wall?;
            inside_finish(plan, i, room)?;
            let wall = &plan.walls[i];
            Some(finish_top(
                wall.top_at((corner - wall.start).dot(wall.direction())),
            ))
        };
        let all = faces(plan, &inner, false);
        for (k, face) in all
            .iter()
            .enumerate()
            .filter(|(_, f)| f.wall == Some(index))
        {
            let along = |p: Vec2| (p - wall.start).dot(wall.direction());
            let top = finish_top(wall.top_at(along(face.a)).min(wall.top_at(along(face.b))));
            let ends = skin_ends(plan, layout, &all, k, PROUD, &cover);
            let d = (face.b - face.a).normalize_or_zero();
            // Each band up the face: wainscoting stops at its chair rail,
            // with painted drywall above it to the top.
            let bands = match side.finish {
                Finish::Wainscoting if top > WAINSCOT_HEIGHT => vec![
                    (side, 0.0, WAINSCOT_HEIGHT),
                    (
                        Side {
                            finish: Finish::Drywall,
                            ..side
                        },
                        WAINSCOT_HEIGHT,
                        top,
                    ),
                ],
                _ => vec![(side, 0.0, top)],
            };
            let last = bands.len() - 1;
            // Its half of the caps on its wall's ends inside the house that
            // show over lower walls (`cladding::open_ends`), in the top
            // band's finish, from the middle of the end to past this face's
            // skin.
            let (top_band, _, _) = bands[last];
            let top_layer = top_band.layer();
            let top_look = part(top_layer.material, top_layer.color, 0.0)
                .with_variant(top_layer.variant.as_deref());
            let side_at = (face.a - wall.start).dot(wall.direction().perp());
            let half = if side_at > 0.0 {
                (0.0, side_at + PROUD)
            } else {
                (side_at - PROUD, 0.0)
            };
            let caps: Vec<Block> = open
                .iter()
                .filter(|end| {
                    !end.outside
                        && [face.a, face.b]
                            .into_iter()
                            .any(|corner| (along(corner) - end.at).abs() <= end.reach + 2e-3)
                })
                .flat_map(|end| {
                    end_cap(
                        plan,
                        index,
                        end,
                        half,
                        ("Finish", finish_top(end.top + TOP_LIP)),
                        &top_look,
                    )
                })
                .map(|(block, along)| lined_up_on_face(block, along))
                .collect();
            out.extend(
                top_band
                    .finish
                    .relief()
                    .map(|r| relief_block(r, &caps, &top_look))
                    .into_iter()
                    .flatten(),
            );
            out.extend(caps);
            for corner in [face.a, face.b] {
                out.extend(
                    foot_strip(
                        plan,
                        layout,
                        index,
                        corner,
                        ("Finish", &finish_top),
                        &top_look,
                    )
                    .into_iter()
                    .map(|(block, along)| lined_up_on_face(block, along)),
                );
            }
            for (i, (band, low, high)) in bands.into_iter().enumerate() {
                let layer = band.layer();
                let look =
                    part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref());
                let depth = layer.thickness.min(wall.thickness / 2.0);
                let pieces: Vec<Block> = skin(
                    face,
                    "Finish",
                    (low, high),
                    (-depth, PROUD),
                    false,
                    ends,
                    &look,
                )
                .into_iter()
                .map(|block| lined_up_on_face(block, d))
                .collect();
                out.extend(
                    band.finish
                        .relief()
                        .map(|r| relief_block(r, &pieces, &look))
                        .into_iter()
                        .flatten(),
                );
                out.extend(pieces);
                // Up to a sloping top (a wall with a Rise) under no ceiling,
                // in the top band's look.
                if !ceiling && i == last {
                    let tops = (
                        wall.top_at(along(face.a)) - TOP_LIP,
                        wall.top_at(along(face.b)) - TOP_LIP,
                    );
                    out.extend(sloped_top(
                        "Finish",
                        face,
                        top,
                        tops,
                        (-depth, PROUD),
                        ends,
                        &look,
                    ));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finish_has_its_own_name_and_file() {
        let mut names: Vec<&str> = Finish::ALL.iter().map(|f| f.name()).collect();
        names.dedup();
        assert_eq!(names.len(), Finish::ALL.len());
        for finish in Finish::looks() {
            assert!(finish.stem().is_some(), "{finish:?}");
            assert!(finish.thickness() > 0.0);
            assert_eq!(
                Finish::of(Some(&Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanWallFinish".into(),
                    item: finish.name().into(),
                }))),
                finish
            );
        }
        assert_eq!(Finish::looks().filter(|f| f.is_outside()).count(), 19);
        assert_eq!(Finish::looks().filter(|f| !f.is_outside()).count(), 8);
    }

    #[test]
    fn the_nearest_finish_wins() {
        let brick = Side {
            finish: Finish::Brick,
            tint: WHITE,
        };
        let tile = Side {
            finish: Finish::SubwayTile,
            tint: WHITE,
        };
        assert_eq!(Side::first(&[Side::default(), brick]), Some(brick));
        assert_eq!(Side::first(&[tile, brick]), Some(tile));
        let plain = Side {
            finish: Finish::Plain,
            tint: WHITE,
        };
        assert_eq!(Side::first(&[plain, brick]), None);
        assert_eq!(Side::first(&[Side::default(), Side::default()]), None);
    }
}
