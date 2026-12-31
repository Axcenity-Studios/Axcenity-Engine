//! Built-in road vehicles (Insert ▸ Vehicle): our own designs, at their
//! real sizes, modelled from reference photographs of the kind of
//! vehicle (no maker's shape, name or badge). Each is built in metres in
//! its own space (X across to its right, Y up from the ground, its front
//! toward -Z, its origin on the ground under the middle of its wheelbase)
//! and handed over in units ([`crate::street_kit::m`]): a body welded to
//! the chassis, one wheel to copy to each corner, the seats and where
//! the driver's hands and feet go. The editor writes the meshes into the
//! project and wires them to a VehicleSeat and VehicleWheels, so a built-in
//! vehicle is the same ordinary Instances as an imported one after Make
//! Drivable.
//!
//! A body is a loft ([`shell`]): stations round its plan from the nose
//! to the tail, each a section from the middle of its underside round its
//! side to the middle of its roof, mirrored for its left. Which panel a
//! cell of that grid belongs to (a door, the hood, a window, a lamp) is
//! read from where it is, so panels are split by real gaps with dark
//! returns behind them, glass sits in its openings, and lamps have lenses
//! over housings.

use axcenity_assets::{AlphaMode, ClearCoat, ModelMaterial};
use axcenity_core::Color3;
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::{Fixture, KitLight, Part};

pub mod bus;
pub mod cabin;
pub mod cage;
pub mod crossover;
pub mod hatchback;
pub mod panel_line;
pub mod place;
pub mod proportions;
pub mod quad_cage;
pub mod sedan;
pub mod shell;
pub mod trim;
pub mod wheel;

/// What a vehicle's surface is made of. Each is one material of its
/// model; [`Look::Paint`] is named `Paint` so a SurfaceAppearance can
/// repaint it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Look {
    /// The body colour: metallic paint under a clear coat.
    Paint,
    /// Gloss black: window surrounds, pillars, grille.
    GlossBlack,
    /// Textured black plastic: bumper intakes, mirror arms, wipers.
    BlackPlastic,
    /// The underside and inner wheel arches.
    Underbody,
    /// The dark returns inside panel gaps.
    Seam,
    /// A strip of paint along a panel's edge, drawn with the paint's own
    /// material (named `Paint`, so the same SurfaceAppearance repaints it)
    /// but keeping its texture coordinates: the panel line's map
    /// ([`panel_line`]) darkens it toward the gap and bends its
    /// normals as the edge rolls in. The map's smaller copies fade the line
    /// with distance, where the gap is thinner than a pixel.
    PaintLine,
    /// [`Look::PaintLine`] on a livery panel (named `Livery`).
    LiveryLine,
    /// See-through glass, slightly green.
    Glass,
    /// A car's side glass: tinted a little darker than the windscreen and
    /// more opaque, so from outside it reads as glass with the sky in it,
    /// not an open hole.
    SideGlass,
    /// Privacy-dark rear glass.
    TintedGlass,
    /// A headlamp's clear lens.
    HeadLens,
    /// A tail lamp's red lens.
    TailLens,
    /// Inside a lamp: silvered reflectors.
    LampChrome,
    /// The white strip of a daytime running lamp.
    RunningLamp,
    /// A tail lamp's own glow, behind its lens.
    TailGlow,
    /// An indicator's amber lens.
    AmberLens,
    /// A truck wheel's painted steel rim and hub.
    WheelSteel,
    /// A livery band's paint: named `Livery`, so a SurfaceAppearance can
    /// recolour it.
    Livery,
    /// The blue mat on a wheelchair space's floor.
    WheelchairMat,
    /// The yellow edge on each step's nose.
    StepEdge,
    /// Inside a bus: the light grey lining of its walls and ceiling.
    Lining,
    /// A moulded seat's plastic shell.
    SeatShell,
    /// A moulded seat's fabric insert.
    SeatInsert,
    /// Brushed stainless steel: poles, rails, trim strips.
    BrushedSteel,
    /// A hanging strap's grey loop.
    Strap,
    /// A message sign's amber lights.
    SignAmber,
    /// A lit red sign's face (a "stop requested" sign).
    SignRed,
    /// A mirror's glass.
    Mirror,
    /// A roller sun blind's dark mesh, seen through.
    Blind,
    /// Bright metal trim.
    Chrome,
    /// Tyre rubber.
    Tyre,
    /// A wheel's painted alloy.
    Alloy,
    /// Brake discs.
    BrakeDisc,
    /// Brake calipers.
    Caliper,
    /// Inside: the dashboard's soft-touch top and door tops.
    DashSoft,
    /// Inside: hard dark plastic lower down.
    InteriorPlastic,
    /// Inside: seat fabric or leather.
    Upholstery,
    /// Inside: the headliner's light felt.
    Headliner,
    /// Inside: carpet.
    Carpet,
    /// Inside: screens and instruments, faintly lit.
    Screen,
    /// A number plate's white face.
    Plate,
    /// Inside a headlamp: the dark housing round its reflectors.
    LampHousing,
    /// Inside a tail lamp: its dark red back.
    TailHousing,
    /// Inside: satin black switches, stalks and buttons.
    Switch,
    /// Inside: seat belt webbing.
    Belt,
    /// Inside: the instruments' lit rings, marks and needles.
    GaugeLight,
}

impl Look {
    pub const ALL: [Look; 46] = [
        Look::Paint,
        Look::GlossBlack,
        Look::BlackPlastic,
        Look::Underbody,
        Look::Seam,
        Look::PaintLine,
        Look::LiveryLine,
        Look::Glass,
        Look::SideGlass,
        Look::TintedGlass,
        Look::HeadLens,
        Look::TailLens,
        Look::LampChrome,
        Look::RunningLamp,
        Look::TailGlow,
        Look::AmberLens,
        Look::WheelSteel,
        Look::Livery,
        Look::WheelchairMat,
        Look::StepEdge,
        Look::Lining,
        Look::SeatShell,
        Look::SeatInsert,
        Look::BrushedSteel,
        Look::Strap,
        Look::SignAmber,
        Look::SignRed,
        Look::Mirror,
        Look::Blind,
        Look::Chrome,
        Look::Tyre,
        Look::Alloy,
        Look::BrakeDisc,
        Look::Caliper,
        Look::DashSoft,
        Look::InteriorPlastic,
        Look::Upholstery,
        Look::Headliner,
        Look::Carpet,
        Look::Screen,
        Look::Plate,
        Look::LampHousing,
        Look::TailHousing,
        Look::Switch,
        Look::Belt,
        Look::GaugeLight,
    ];

    /// The material's name in the model.
    pub fn name(self) -> &'static str {
        match self {
            Look::Paint => "Paint",
            Look::GlossBlack => "GlossBlack",
            Look::BlackPlastic => "BlackPlastic",
            Look::Underbody => "Underbody",
            Look::Seam => "Seam",
            Look::PaintLine => "Paint",
            Look::LiveryLine => "Livery",
            Look::Glass => "Glass",
            Look::SideGlass => "SideGlass",
            Look::TintedGlass => "TintedGlass",
            Look::HeadLens => "HeadLens",
            Look::TailLens => "TailLens",
            Look::LampChrome => "LampChrome",
            Look::RunningLamp => "RunningLamp",
            Look::TailGlow => "TailGlow",
            Look::AmberLens => "AmberLens",
            Look::WheelSteel => "WheelSteel",
            Look::Livery => "Livery",
            Look::WheelchairMat => "WheelchairMat",
            Look::StepEdge => "StepEdge",
            Look::Lining => "Lining",
            Look::SeatShell => "SeatShell",
            Look::SeatInsert => "SeatInsert",
            Look::BrushedSteel => "BrushedSteel",
            Look::Strap => "Strap",
            Look::SignAmber => "SignAmber",
            Look::SignRed => "SignRed",
            Look::Mirror => "Mirror",
            Look::Blind => "Blind",
            Look::Chrome => "Chrome",
            Look::Tyre => "Tyre",
            Look::Alloy => "Alloy",
            Look::BrakeDisc => "BrakeDisc",
            Look::Caliper => "Caliper",
            Look::DashSoft => "DashSoft",
            Look::InteriorPlastic => "InteriorPlastic",
            Look::Upholstery => "Upholstery",
            Look::Headliner => "Headliner",
            Look::Carpet => "Carpet",
            Look::Screen => "Screen",
            Look::Plate => "Plate",
            Look::LampHousing => "LampHousing",
            Look::TailHousing => "TailHousing",
            Look::Switch => "Switch",
            Look::Belt => "Belt",
            Look::GaugeLight => "GaugeLight",
        }
    }

    /// How it's drawn, the body painted `paint` and the cabin trimmed in
    /// `upholstery` (both sRGB).
    pub fn material(self, paint: Color3, upholstery: Color3) -> ModelMaterial {
        let lin = |c: Color3| [c.r, c.g, c.b].map(axcenity_assets::srgb_to_linear);
        let rgb = |r: f32, g: f32, b: f32| lin(Color3::new(r, g, b));
        let solid = |color: [f32; 3], metalness: f32, roughness: f32| ModelMaterial {
            name: self.name().to_owned(),
            base_color: [color[0], color[1], color[2], 1.0],
            metalness,
            roughness,
            ..ModelMaterial::default()
        };
        let see_through = |color: [f32; 3], opacity: f32, roughness: f32| ModelMaterial {
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            base_color: [color[0], color[1], color[2], opacity],
            ..solid(color, 0.0, roughness)
        };
        let glowing = |color: [f32; 3], glow: f32, roughness: f32| ModelMaterial {
            emissive: color.map(|c| c * glow),
            ..solid(color, 0.0, roughness)
        };
        match self {
            Look::Paint => ModelMaterial {
                // At 0.04 the sun's glint on a tight curve (the rear
                // bumper's corner) blooms into a glowing ball.
                clear_coat: Some(ClearCoat {
                    strength: 1.0,
                    roughness: PAINT_COAT_ROUGHNESS as f32,
                }),
                ..solid(lin(paint), 0.45, 0.38)
            },
            Look::GlossBlack => ModelMaterial {
                clear_coat: Some(ClearCoat {
                    strength: 1.0,
                    roughness: 0.03,
                }),
                ..solid(rgb(0.02, 0.02, 0.022), 0.0, 0.25)
            },
            Look::BlackPlastic => solid(rgb(0.045, 0.045, 0.048), 0.0, 0.72),
            Look::Underbody => solid(rgb(0.05, 0.05, 0.05), 0.0, 0.9),
            Look::Seam => solid(rgb(0.09, 0.09, 0.095), 0.0, 0.9),
            Look::PaintLine => Look::Paint.material(paint, upholstery),
            Look::LiveryLine => Look::Livery.material(paint, upholstery),
            Look::Glass => see_through(rgb(0.09, 0.115, 0.115), 0.45, 0.02),
            Look::SideGlass => see_through(rgb(0.035, 0.05, 0.055), 0.7, 0.02),
            Look::TintedGlass => see_through(rgb(0.012, 0.014, 0.016), 0.95, 0.02),
            Look::HeadLens => see_through(rgb(0.85, 0.88, 0.9), 0.06, 0.01),
            Look::TailLens => see_through(rgb(0.55, 0.03, 0.04), 0.3, 0.02),
            Look::LampChrome => solid(rgb(0.86, 0.87, 0.88), 1.0, 0.12),
            Look::RunningLamp => glowing(rgb(0.96, 0.97, 1.0), 3.0, 0.3),
            Look::TailGlow => glowing(rgb(0.6, 0.02, 0.02), 0.6, 0.4),
            Look::AmberLens => see_through(rgb(0.85, 0.42, 0.04), 0.7, 0.04),
            Look::WheelSteel => solid(rgb(0.7, 0.71, 0.72), 0.55, 0.34),
            Look::WheelchairMat => solid(rgb(0.05, 0.17, 0.5), 0.0, 0.85),
            Look::StepEdge => solid(rgb(0.85, 0.62, 0.04), 0.0, 0.6),
            Look::Lining => solid(rgb(0.6, 0.61, 0.62), 0.0, 0.55),
            Look::SeatShell => solid(rgb(0.5, 0.52, 0.55), 0.0, 0.4),
            Look::SeatInsert => solid(rgb(0.1, 0.19, 0.34), 0.0, 0.85),
            Look::BrushedSteel => solid(rgb(0.56, 0.57, 0.58), 1.0, 0.27),
            Look::Strap => solid(rgb(0.27, 0.28, 0.29), 0.0, 0.55),
            Look::SignAmber => glowing(rgb(1.0, 0.5, 0.06), 3.0, 0.4),
            Look::SignRed => glowing(rgb(0.8, 0.28, 0.3), 1.1, 0.4),
            Look::Mirror => solid(rgb(0.92, 0.93, 0.94), 1.0, 0.03),
            Look::Blind => see_through(rgb(0.05, 0.055, 0.06), 0.8, 0.8),
            Look::Livery => ModelMaterial {
                clear_coat: Some(ClearCoat {
                    strength: 1.0,
                    roughness: 0.04,
                }),
                // White in the file, like Paint: its SurfaceAppearance's
                // Color is the colour drawn.
                ..solid(lin(paint), 0.0, 0.35)
            },
            Look::Chrome => solid(rgb(0.9, 0.9, 0.91), 1.0, 0.08),
            Look::Tyre => solid(rgb(0.035, 0.035, 0.037), 0.0, 0.88),
            Look::Alloy => ModelMaterial {
                clear_coat: Some(ClearCoat {
                    strength: 0.8,
                    roughness: 0.06,
                }),
                ..solid(rgb(0.62, 0.63, 0.65), 1.0, 0.32)
            },
            Look::BrakeDisc => solid(rgb(0.45, 0.44, 0.43), 1.0, 0.5),
            Look::Caliper => solid(rgb(0.12, 0.12, 0.13), 0.3, 0.55),
            Look::DashSoft => solid(rgb(0.075, 0.075, 0.08), 0.0, 0.7),
            Look::InteriorPlastic => solid(rgb(0.25, 0.245, 0.235), 0.0, 0.55),
            Look::Upholstery => solid(lin(upholstery), 0.0, 0.8),
            Look::Headliner => solid(rgb(0.62, 0.6, 0.57), 0.0, 0.95),
            Look::Carpet => solid(rgb(0.12, 0.12, 0.12), 0.0, 1.0),
            Look::Screen => glowing(rgb(0.05, 0.09, 0.15), 2.2, 0.1),
            Look::Plate => solid(rgb(0.9, 0.9, 0.88), 0.0, 0.5),
            Look::LampHousing => solid(rgb(0.34, 0.35, 0.36), 0.9, 0.22),
            Look::TailHousing => solid(rgb(0.16, 0.012, 0.014), 0.0, 0.3),
            Look::Switch => solid(rgb(0.035, 0.035, 0.037), 0.0, 0.45),
            Look::Belt => solid(rgb(0.05, 0.05, 0.052), 0.0, 0.85),
            Look::GaugeLight => glowing(rgb(0.92, 0.95, 1.0), 1.6, 0.3),
        }
    }
}

/// Triangles in metres, grouped by what they're made of.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub bodies: Vec<(Look, Body)>,
}

impl Mesh {
    /// `body` added in `look`, joined to what's already in that look.
    pub fn add(&mut self, look: Look, body: Body) {
        if body.indices.is_empty() {
            return;
        }
        if let Some((_, have)) = self.bodies.iter_mut().find(|(l, _)| *l == look) {
            crate::street_kit::shapes::add(have, body);
        } else {
            self.bodies.push((look, body));
        }
    }

    pub fn extend(&mut self, other: Mesh) {
        for (look, body) in other.bodies {
            self.add(look, body);
        }
    }

    /// Its triangles, mirrored across X = 0 too (for a part built on the
    /// right-hand side only).
    pub fn mirrored_too(mut self) -> Mesh {
        let copies: Vec<_> = self
            .bodies
            .iter()
            .map(|(look, body)| (*look, mirror(body)))
            .collect();
        for (look, body) in copies {
            self.add(look, body);
        }
        self
    }

    /// The triangle count.
    pub fn triangles(&self) -> usize {
        self.bodies.iter().map(|(_, b)| b.indices.len() / 3).sum()
    }

    /// Its parts in units, as a kit Fixture, painted and trimmed.
    pub fn fixture(&self, name: &'static str, paint: Color3, upholstery: Color3) -> Fixture {
        let mut fixture = Fixture::default();
        for (look, body) in &self.bodies {
            let mut part = Part::finished(name, units(body), look.material(paint, upholstery));
            part.collides = !body.pieces.is_empty();
            fixture.parts.push(part);
        }
        fixture
    }
}

/// `body` mirrored across X = 0, its triangles turned to face out still.
pub fn mirror(body: &Body) -> Body {
    let flip = |p: &[f32; 3]| [-p[0], p[1], p[2]];
    let mut indices = body.indices.clone();
    for t in indices.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    Body {
        positions: body.positions.iter().map(flip).collect(),
        normals: body.normals.iter().map(flip).collect(),
        uvs: body.uvs.clone(),
        indices,
        pieces: body
            .pieces
            .iter()
            .map(|piece| piece.iter().map(flip).collect())
            .collect(),
    }
}

/// `body` in metres made units.
pub fn units(body: &Body) -> Body {
    let scale = |p: &[f32; 3]| p.map(|c| (f64::from(c) / 0.35) as f32);
    Body {
        positions: body.positions.iter().map(scale).collect(),
        normals: body.normals.clone(),
        uvs: body.uvs.clone(),
        indices: body.indices.clone(),
        pieces: body
            .pieces
            .iter()
            .map(|piece| piece.iter().map(scale).collect())
            .collect(),
    }
}

/// Where one wheel is, in metres: its middle, whether it steers and is
/// driven, and whether it's on the left (its outer face toward -X).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelSpot {
    pub name: &'static str,
    pub at: DVec3,
    pub steers: bool,
    pub driven: bool,
    pub left: bool,
}

/// A seat, in metres: where a sitter's hips go (the seat cushion's top
/// in the middle), whether it's the driver's, which way its sitter faces
/// (degrees about Y; 0 faces -Z, the front), and where they stand up to:
/// a place inside (a bus's aisle), or, with none, out beside their own
/// door on the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatSpot {
    pub name: String,
    pub at: DVec3,
    pub driver: bool,
    pub facing: f64,
    pub stand_at: Option<DVec3>,
}

/// An invisible stop across a doorway (metres, low and high corners),
/// welded to the body and colliding while the door named `door` (its
/// leaves' common start, "FrontDoor") is shut: a script turns it off as
/// the door opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doorway {
    pub name: &'static str,
    pub low: DVec3,
    pub high: DVec3,
}

/// A flat sign on the body for a script to show a route on (a bus's
/// headsigns): its name, its face's middle, its width and height
/// (metres), and which way it faces (degrees about Y; 0 faces -Z, the
/// front).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignSpot {
    pub name: &'static str,
    pub at: DVec3,
    pub size: (f64, f64),
    pub yaw: f64,
}

/// A built-in vehicle, made: its body (with its cabin), one wheel (the
/// right front, its axle along X, its outer face toward +X), the steering
/// How rough the paint's clear coat is, in the model and on the Body's
/// paint appearances alike: at 0.04 the sun's glint on a tight curve
/// (a bumper's corner beside the headlamp, the rear shoulder) bloomed
/// into a glowing ball that lit the paint round it.
pub const PAINT_COAT_ROUGHNESS: f64 = 0.075;

/// wheel to turn with the steering, and where everything goes.
#[derive(Clone, Debug)]
pub struct Vehicle {
    /// The name it's inserted as ("Sedan").
    pub name: &'static str,
    /// A VehiclePreset's name.
    pub preset: &'static str,
    /// The driver's seat's settings after its preset's (a bus pulls away
    /// and stops gently, as a bus with standing passengers does).
    pub drive: Vec<(&'static str, f64)>,
    pub body: Mesh,
    pub wheel: Mesh,
    /// The wheel's radius and width, metres.
    pub wheel_radius: f64,
    pub wheel_width: f64,
    pub wheels: Vec<WheelSpot>,
    pub seats: Vec<SeatSpot>,
    pub steering_wheel: Mesh,
    /// The steering wheel's middle and the way its column points (toward
    /// the driver).
    pub steering_at: DVec3,
    pub steering_axis: DVec3,
    /// Its headlamps' beams, in metres.
    pub lights: Vec<KitLight>,
    /// Where someone getting out of the driver's door stands.
    pub exit: DVec3,
    /// The body's mass, kilograms.
    pub mass: f64,
    /// Its signs, each its own part welded on.
    pub signs: Vec<SignSpot>,
    /// Attributes the Model starts with (a bus's DoorsOpen, Kneel and
    /// PosedBy, for scripts that run it).
    pub attributes: Vec<(&'static str, axcenity_core::Value)>,
    /// Its door leaves, each its own part swung by a Mechanism.
    pub doors: Vec<DoorLeaf>,
    /// Its doorways' stops, each its own invisible part welded on.
    pub doorways: Vec<Doorway>,
    /// Scripts that come with it (the bus's, which works its doors and
    /// kneel from its attributes).
    pub scripts: Vec<VehicleScript>,
}

/// A door leaf: its own part (anchored, unwelded), swung open by a
/// Mechanism hinged round an upright line on the body.
#[derive(Clone, Debug)]
pub struct DoorLeaf {
    pub name: &'static str,
    pub mesh: Mesh,
    /// A point on the hinge line, metres.
    pub hinge: DVec3,
    /// Degrees it swings open, turning round +Y (positive turns +Z toward
    /// +X).
    pub swing: f64,
    /// Seconds to swing all the way.
    pub open_time: f64,
}

/// A Script that comes with a vehicle: written as `<name>.server.lua`
/// beside its model files, run from the Model.
#[derive(Clone, Debug)]
pub struct VehicleScript {
    pub name: &'static str,
    pub source: &'static str,
}

/// A built-in vehicle's row: its name, a line on it, and how it's made.
#[derive(Clone, Copy)]
pub struct VehicleKind {
    pub name: &'static str,
    pub about: &'static str,
    pub build: fn() -> Vehicle,
}

/// Every built-in vehicle, in the order Insert ▸ Vehicle lists them.
pub const KINDS: &[VehicleKind] = &[
    VehicleKind {
        name: "Sedan",
        about: "A four-door family sedan: 4.6 m long, five seats, front-wheel drive",
        build: sedan::sedan,
    },
    VehicleKind {
        name: "Hatchback",
        about: "A five-door hatchback: 4.4 m long, five seats, front-wheel drive",
        build: hatchback::hatchback,
    },
    VehicleKind {
        name: "City Bus",
        about: "A 12 m low-floor city bus: doors on the kerb side, rear-wheel drive",
        build: bus::city_bus,
    },
];

/// The built-in vehicle called `name`, made.
pub fn make(name: &str) -> Option<Vehicle> {
    KINDS
        .iter()
        .find(|kind| kind.name.eq_ignore_ascii_case(name))
        .map(|kind| (kind.build)())
}

/// The default paint and upholstery: a deep metallic blue, warm grey seats.
pub const PAINT: Color3 = Color3::new(0.11, 0.2, 0.34);
pub const UPHOLSTERY: Color3 = Color3::new(0.52, 0.49, 0.44);
/// The default livery band: a deep teal of our own.
pub const LIVERY: Color3 = Color3::new(0.0, 0.28, 0.27);
