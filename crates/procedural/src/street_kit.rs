//! The street kit: realistic roadside hardware at real sizes (a unit is
//! 0.35 m) that a road lays along itself and that can stand on its own.
//! Utility poles with their crossarms, insulators, transformers and guy
//! wires, and the lines that sag between them, come first
//! ([`poles`], [`wires`]).
//!
//! Each piece is built in its own space: Y up, its front toward -Z, its
//! origin at the middle of its foot on the ground. A road carries it out
//! to where it stands with a [`Place`]; [`KIT`] lists every piece that can
//! be made on its own (the editor's Insert ▸ Street kit), so other road
//! hardware joins the same list.

pub mod cabinets;
pub mod curbside;
pub mod hydrants;
pub mod parking;
pub mod poles;
pub mod railroad;
pub mod rural;
pub mod shapes;
pub mod standing;
pub mod stencil;
pub mod transit;
pub mod wires;

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;

pub use shapes::Place;

use crate::road_props;
use crate::roads::Piece;

/// Units in `metres` metres: the kit is measured in metres, as the real
/// hardware is.
pub const fn m(metres: f64) -> f64 {
    metres / 0.35
}

/// One part of a kit piece: what it's made of and its triangles, before
/// it's a MeshPart.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: &'static str,
    pub body: Body,
    pub material: Material,
    pub color: Color3,
    pub collides: bool,
    /// A finish of its own in place of its material and colour, such as a
    /// sign's printed sheeting (laid along a road, a part draws in its
    /// material and colour only).
    pub finish: Option<axcenity_assets::ModelMaterial>,
    /// A project material file it's drawn in (a road piece's
    /// `MaterialVariant`, such as galvanized steel's maps), or empty. A
    /// StreetFixture makes such parts a MeshPart of their own with it.
    pub variant: String,
}

impl Part {
    /// How it's drawn: its material in its colour, a wire's thickness
    /// marked so the renderer keeps it smooth far away
    /// ([`wires::radius_of`]).
    pub fn look(&self) -> axcenity_assets::ModelMaterial {
        if let Some(finish) = &self.finish {
            return finish.clone();
        }
        axcenity_assets::ModelMaterial {
            wire_radius: wires::radius_of(self.name),
            ..crate::sketch::material_look(self.material, self.color)
        }
    }

    pub fn new(name: &'static str, body: Body, material: Material, color: Color3) -> Part {
        Part {
            name,
            body,
            material,
            color,
            collides: false,
            finish: None,
            variant: String::new(),
        }
    }

    /// A part drawn in `finish` (a sign's sheeting), never joined to another.
    pub fn finished(
        name: &'static str,
        body: Body,
        finish: axcenity_assets::ModelMaterial,
    ) -> Part {
        Part {
            finish: Some(finish),
            ..Part::new(
                name,
                body,
                Material::SmoothPlastic,
                Color3::new(1.0, 1.0, 1.0),
            )
        }
    }

    pub fn colliding(self) -> Part {
        Part {
            collides: true,
            ..self
        }
    }

    pub(crate) fn into_piece(self) -> Piece {
        Piece {
            name: self.name,
            body: self.body,
            material: self.material,
            color: self.color,
            variant: self.variant,
            collides: self.collides,
            shadow: true,
            retroreflection: 0.0,
        }
    }
}

/// `part` added to `parts`, joined to the part of the same name if there
/// is one (so a whole road's insulators are one mesh).
pub fn put(parts: &mut Vec<Part>, part: Part) {
    if part.body.indices.is_empty() {
        return;
    }
    if let Some(have) = parts.iter_mut().find(|p| {
        p.finish.is_none()
            && part.finish.is_none()
            && p.name == part.name
            && p.material == part.material
            && p.color == part.color
            && p.variant == part.variant
    }) {
        shapes::add(&mut have.body, part.body);
    } else {
        parts.push(part);
    }
}

/// A kit piece placed on its own: its parts in its own space, and the
/// points lines are strung from (for a pole), each named for the line.
#[derive(Clone, Debug, Default)]
pub struct Fixture {
    pub parts: Vec<Part>,
    pub points: Vec<(String, glam::DVec3)>,
    /// The lights it shines, in its own space.
    pub lights: Vec<KitLight>,
}

/// A SpotLight a kit piece shines, as a road's streetlights do: from `at`
/// along `toward`, `angle` degrees wide, reaching `range` units with
/// `lumens` (`brightness` in artistic light units), in `color`; a
/// PointLight shining all round instead with `point` (a lantern's).
#[derive(Clone, Debug, PartialEq)]
pub struct KitLight {
    pub at: glam::DVec3,
    pub toward: glam::DVec3,
    pub angle: f64,
    pub range: f64,
    pub lumens: f64,
    pub brightness: f64,
    pub color: Color3,
    pub point: bool,
}

/// One row of the kit: a piece's name (the file it's written to and the
/// menu's entry), the group it's listed under, a line on what it is, and
/// how it's made.
pub struct KitPiece {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub build: fn() -> Fixture,
}

/// Every piece of the street kit that can be placed on its own, in the
/// order the menu lists them.
pub const KIT: &[KitPiece] = &[
    KitPiece {
        name: "WoodUtilityPole",
        group: "Utilities",
        about: "A 12 m wooden power pole with a crossarm, three insulators, a neutral, a secondary rack and two phone cables",
        build: || poles::fixture(poles::PoleKind::Wood, false),
    },
    KitPiece {
        name: "WoodUtilityPoleTransformer",
        group: "Utilities",
        about: "The wooden power pole with a transformer and its fused cutout",
        build: || poles::fixture(poles::PoleKind::Wood, true),
    },
    KitPiece {
        name: "ConcreteUtilityPole",
        group: "Utilities",
        about: "An 11 m spun concrete power pole with a steel crossarm and polymer insulators",
        build: || poles::fixture(poles::PoleKind::Concrete, false),
    },
    KitPiece {
        name: "ConcreteUtilityPoleTransformer",
        group: "Utilities",
        about: "The concrete power pole with a transformer and its fused cutout",
        build: || poles::fixture(poles::PoleKind::Concrete, true),
    },
    KitPiece {
        name: "PadMountTransformer",
        group: "Utility boxes",
        about: "A green three-phase pad-mounted transformer, 1.7 m wide and 1.35 m tall, with two front doors, a warning label and its number plate, on a concrete pad",
        build: cabinets::pad_mount,
    },
    KitPiece {
        name: "TelecomPedestal",
        group: "Utility boxes",
        about: "A green telecom pedestal 0.95 m tall with a hipped cap, its cover bolted onto a base staked in the ground",
        build: cabinets::pedestal,
    },
    KitPiece {
        name: "SpliceBox",
        group: "Utility boxes",
        about: "A low green splice box, 0.45 m square, with a lipped lid and two lift handles",
        build: cabinets::splice_box,
    },
    KitPiece {
        name: "FiberHandhole",
        group: "Utility boxes",
        about: "A fiber handhole flush in the ground: a chequered polymer concrete lid, 0.76 by 0.43 m, in a concrete frame",
        build: cabinets::handhole,
    },
    KitPiece {
        name: "FireHydrant",
        group: "Hydrants and lids",
        about: "A red dry-barrel fire hydrant, 0.9 m tall, with two hose nozzles, a pumper nozzle toward the street and a pentagon operating nut",
        build: hydrants::hydrant,
    },
    KitPiece {
        name: "HydrantMarker",
        group: "Hydrants and lids",
        about: "The blue raised pavement marker set in the road across from a hydrant, 100 mm square, its reflectors facing the traffic",
        build: hydrants::hydrant_marker,
    },
    KitPiece {
        name: "ValveLid",
        group: "Hydrants and lids",
        about: "A round cast-iron valve box lid, 0.22 m across, flush with the ground",
        build: hydrants::valve_lid,
    },
    KitPiece {
        name: "CurbPaintFireLane",
        group: "Hydrants and lids",
        about: "2.4 m of curb face painted red with FIRE LANE stencilled in white, to stand against a 150 mm curb",
        build: stencil::fire_lane,
    },
    KitPiece {
        name: "CurbPaintNoParking",
        group: "Hydrants and lids",
        about: "2.4 m of curb face painted red with NO PARKING stencilled in white, to stand against a 150 mm curb",
        build: stencil::no_parking,
    },
    KitPiece {
        name: "BusShelter",
        group: "Transit stop",
        about: "A three-bay glass and steel bus shelter, 4.5 m long and 1.5 m deep, with an arched glass roof, a bench inside and a lit map case at one end",
        build: transit::bus_shelter,
    },
    KitPiece {
        name: "BusStopSign",
        group: "Transit stop",
        about: "A bus stop sign: a 0.45 by 0.6 m blue flag 3 m up on its pole, with a timetable case facing the street",
        build: transit::bus_stop_sign,
    },
    KitPiece {
        name: "ArrivalSign",
        group: "Transit stop",
        about: "A solar-powered arrival sign: an amber LED screen 0.95 m wide on a 3.4 m pole, its solar panel at the top",
        build: transit::arrival_sign,
    },
    KitPiece {
        name: "BusStopPad",
        group: "Transit stop",
        about: "The 6 by 3 m concrete pad a bus stop stands on, saw-cut into 1.5 m squares",
        build: transit::bus_stop_pad,
    },
    KitPiece {
        name: "LitterBin",
        group: "Transit stop",
        about: "A round litter bin 0.6 m across and 0.95 m tall, dark steel slats round a black liner, its lid open in the middle",
        build: transit::litter_bin,
    },
    KitPiece {
        name: "WheelStop",
        group: "Parking",
        about: "A precast concrete wheel stop, 1.83 m long and 0.13 m tall, pinned down",
        build: parking::wheel_stop,
    },
    KitPiece {
        name: "CartCorral",
        group: "Parking",
        about: "A shopping cart corral of galvanized tube, 3.6 m long and 1 m tall, flared open at the front",
        build: parking::cart_corral,
    },
    KitPiece {
        name: "PayStation",
        group: "Parking",
        about: "A parking pay station 1.65 m tall with its screen, keypad, card and coin slots, the blue P and a small solar panel",
        build: parking::pay_station,
    },
    KitPiece {
        name: "EvCharger",
        group: "Parking",
        about: "An EV charging pedestal 1.5 m tall on its pad, a connector holstered each side, the cables hanging in loops",
        build: parking::ev_charger,
    },
    KitPiece {
        name: "LotLight",
        group: "Parking",
        about: "A parking lot light: two LED shoebox heads on arms at the top of a 7.5 m pole on a concrete base",
        build: parking::lot_light,
    },
    KitPiece {
        name: "SpeedHump",
        group: "Parking",
        about: "A speed hump across a 3.6 m lane, 3.7 m long and 80 mm high, with yellow triangles and a white dashed crest",
        build: parking::speed_hump,
    },
    KitPiece {
        name: "SpeedTable",
        group: "Parking",
        about: "A speed table across a 3.6 m lane, 6.7 m long with a flat top 80 mm up",
        build: parking::speed_table,
    },
    KitPiece {
        name: "ClearanceBar",
        group: "Parking",
        about: "A yellow overhead clearance bar across a 4 m drive, its board hung on chains at 2.1 m",
        build: parking::clearance_bar,
    },
    KitPiece {
        name: "PipeGuard",
        group: "Parking",
        about: "A yellow steel pipe guard, 168 mm across and 1.07 m tall, set in the ground",
        build: parking::pipe_guard,
    },
    KitPiece {
        name: "RailCrossing",
        group: "Railroad crossing",
        about: "A grade crossing for a two-lane road: track on wood ties in ballast through three 2.44 m spans of concrete panels level with the rails, rubber flangeways and asphalt ramps up to it",
        build: railroad::rail_crossing,
    },
    KitPiece {
        name: "CrossingSignal",
        group: "Railroad crossing",
        about: "A railroad crossing's flashing-light signal: crossbuck, bell, two pairs of red lamps and its gate raised",
        build: railroad::crossing_signal_gate_up,
    },
    KitPiece {
        name: "CrossingSignalGateDown",
        group: "Railroad crossing",
        about: "The flashing-light signal with its striped gate down across the road and its lamps lit, as when a train comes",
        build: railroad::crossing_signal_gate_down,
    },
    KitPiece {
        name: "RelayBungalow",
        group: "Railroad crossing",
        about: "The steel relay house beside the line, 2.44 by 1.83 m and 2.5 m tall on its pad, with its door, air conditioner and conduits",
        build: railroad::relay_bungalow,
    },
    KitPiece {
        name: "BikeRack",
        group: "Curbside",
        about: "An inverted-U bike rack of 60 mm galvanized pipe, 0.9 m tall and 0.75 m wide, bolted down on two flanges: a bike leans on each side",
        build: curbside::bike_rack,
    },
    KitPiece {
        name: "ParkingMeter",
        group: "Curbside",
        about: "A single-space parking meter on a 60 mm post: a tall narrow head with its display behind a clear window in its hood, coin plate, instructions card and the coin vault's raised door and lock, 1.5 m tall",
        build: curbside::parking_meter,
    },
    KitPiece {
        name: "DoubleParkingMeter",
        group: "Curbside",
        about: "Two blue parking meters side by side on one post, one for each of two spaces",
        build: curbside::double_parking_meter,
    },
    KitPiece {
        name: "RemovableBollard",
        group: "Curbside",
        about: "A removable 114 mm steel bollard in safety yellow, 0.9 m tall, padlocked in a sleeve set flush in the ground with its lid laid back",
        build: curbside::removable_bollard,
    },
    KitPiece {
        name: "RuralMailbox",
        group: "Curbside",
        about: "A black rural mailbox of the standard size with its red flag, on a board on a weathered 4x4 post, its bottom 1.07 m up",
        build: curbside::rural_mailbox,
    },
    KitPiece {
        name: "GalvanizedRuralMailbox",
        group: "Curbside",
        about: "The same rural mailbox in bare galvanized steel, as many are left",
        build: curbside::galvanized_rural_mailbox,
    },
    KitPiece {
        name: "NewspaperBox",
        group: "Curbside",
        about: "A blue steel newspaper box, 1.2 m tall: the paper behind glass in a hinged door with a pull handle, a painted panel and the coin mechanism on top",
        build: curbside::newspaper_box,
    },
    KitPiece {
        name: "NewspaperBoxes",
        group: "Curbside",
        about: "Three newspaper boxes side by side, red, blue and yellow, as they stand at a corner",
        build: curbside::newspaper_boxes,
    },
    KitPiece {
        name: "FarmGate",
        group: "Rural access",
        about: "A 12 ft galvanized tube farm gate, six bars and 50 in tall, hung on two hinge pins in a wooden post and chained shut round the other",
        build: rural::farm_gate,
    },
    KitPiece {
        name: "WideFarmGate",
        group: "Rural access",
        about: "The same tube gate 16 ft across, wide enough for a tractor",
        build: rural::wide_farm_gate,
    },
    KitPiece {
        name: "CattleGuard",
        group: "Rural access",
        about: "A 16 ft cattle guard laid across a road where a fence crosses it: rusted pipe rails over a dark pit in a channel frame, a yellow wing at each end for the fence to tie into",
        build: rural::cattle_guard,
    },
    KitPiece {
        name: "StreetLightCobraHead",
        group: "Streetlights",
        about: "A highway's cobra-head streetlight: a tapered galvanized pole 9.1 m tall on a base cover and a round concrete footing, its trussed arm reaching 2.1 m over the road to a light grey lamp head; its light shines down and across",
        build: road_props::cobra_head_streetlight,
    },
    KitPiece {
        name: "StreetLightCobraHeadPlate",
        group: "Streetlights",
        about: "The cobra-head streetlight on its bare base plate, the anchor bolts and nuts showing",
        build: road_props::cobra_head_streetlight_on_plate,
    },
    KitPiece {
        name: "StreetLightHighMast",
        group: "Streetlights",
        about: "A high mast: a 16-sided galvanized mast 30 m tall with a ring of six floodlights at its head, lighting an interchange or a wide road",
        build: road_props::high_mast_streetlight,
    },
    KitPiece {
        name: "StreetLightLantern",
        group: "Streetlights",
        about: "A town street's or a park's lantern: a short black post with a glowing lantern on top, shining all round",
        build: road_props::lantern_streetlight,
    },
];

impl Fixture {
    /// Its parts as one model, each part a primitive in its material's
    /// look, with the colliding parts' pieces to collide as and simpler
    /// copies to draw far away (as a road's pieces have). `None` when
    /// it has no triangles.
    pub fn model(&self) -> Option<axcenity_assets::Model> {
        let primitives: Vec<_> = self
            .parts
            .iter()
            .filter(|part| !part.body.indices.is_empty())
            .map(|part| {
                axcenity_assets::Primitive::new(
                    part.body.positions.clone(),
                    part.body.normals.clone(),
                    part.body.uvs.clone(),
                    part.body.indices.clone(),
                    part.look(),
                )
            })
            .collect();
        if primitives.is_empty() {
            return None;
        }
        let pieces = self
            .parts
            .iter()
            .filter(|part| part.collides)
            .flat_map(|part| part.body.pieces.iter().cloned())
            .collect();
        axcenity_assets::Model::from_primitives_with_copies(primitives, pieces).ok()
    }
}

/// The kit piece named `name`, made.
pub fn make(name: &str) -> Option<Fixture> {
    KIT.iter()
        .find(|piece| piece.name == name)
        .map(|piece| (piece.build)())
}
