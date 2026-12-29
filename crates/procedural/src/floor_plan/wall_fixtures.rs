//! Fixtures on a house's walls outside (a **PlanFixture**, `Kind`
//! `PlanFixtureKind`): an electric meter on its socket box with the
//! conduit down into the ground, a frost-free hose tap, a louvred dryer
//! vent and an air conditioner's outdoor unit on its pad, its pipes
//! running to the wall and in, with a disconnect box on the wall beside
//! it.
//!
//! Each stands on the outside face of its `Wall` (`Flip`: the other
//! side), past its cladding, `Offset` along it, its middle `Height` over
//! the ground under it (0 for its kind's own: a meter at 1.5 m, a tap and
//! a vent at 45 cm; an air conditioner stands on the ground 30 cm out
//! from the wall, its pipes going in at 60 cm). Like the details by a
//! door ([`super::door_details`]) each is modeled in centimetres at its
//! real size ([`super::fixture_shapes`]) and turned onto the wall.
//! `Color` paints a meter's box, a vent's hood and an air conditioner's
//! casing; the tap is brass with a red wheel.

use axcenity_mesh_edit::profile::{self, Body, Extrusion};
use glam::{DMat3, DQuat, DVec2, DVec3};

use super::fixture_shapes::*;
use super::*;

/// What a PlanFixture is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FixtureKind {
    #[default]
    ElectricMeter,
    HoseTap,
    DryerVent,
    AirConditioner,
    /// A coach lantern (a door's porch lantern) shining a real light.
    WallLantern,
    /// An up-and-down cylinder sconce shining real beams up and down.
    WallSconce,
}

impl FixtureKind {
    pub const ALL: [FixtureKind; 6] = [
        FixtureKind::ElectricMeter,
        FixtureKind::HoseTap,
        FixtureKind::DryerVent,
        FixtureKind::AirConditioner,
        FixtureKind::WallLantern,
        FixtureKind::WallSconce,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FixtureKind::ElectricMeter => "ElectricMeter",
            FixtureKind::HoseTap => "HoseTap",
            FixtureKind::DryerVent => "DryerVent",
            FixtureKind::AirConditioner => "AirConditioner",
            FixtureKind::WallLantern => "WallLantern",
            FixtureKind::WallSconce => "WallSconce",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> FixtureKind {
        match value {
            Some(Value::EnumItem(item)) => FixtureKind::ALL
                .into_iter()
                .find(|kind| kind.name() == item.item)
                .unwrap_or_default(),
            _ => FixtureKind::default(),
        }
    }

    /// Metres its middle stands over the ground when its Height is 0 (an
    /// air conditioner's: where its pipes go into the wall).
    pub fn usual_height(self) -> f32 {
        match self {
            // Utilities want a meter's middle 4 to 6 ft up.
            FixtureKind::ElectricMeter => 1.5,
            FixtureKind::HoseTap | FixtureKind::DryerVent => 0.45,
            FixtureKind::AirConditioner => 0.6,
            // A lamp's middle about 5 ft 9 in up, over a person's eyes.
            FixtureKind::WallLantern | FixtureKind::WallSconce => 1.75,
        }
    }

    /// Whether it's a lamp, shining a light.
    pub fn is_lamp(self) -> bool {
        matches!(self, FixtureKind::WallLantern | FixtureKind::WallSconce)
    }
}

/// One PlanFixture, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct WallFixture {
    pub id: InstanceId,
    pub wall: Option<InstanceId>,
    pub kind: FixtureKind,
    /// Units along its wall from the wall's Start to its middle.
    pub offset: f32,
    /// Units its middle stands over the ground; 0 for its kind's own.
    pub height: f32,
    pub color: Color3,
    /// On the wall's other side.
    pub flip: bool,
    /// A lamp's light (a WallLantern's or WallSconce's).
    pub lamp: Lamp,
}

/// The brass of a hose tap: a satin yellow brass.
const BRASS: Color3 = Color3::new(0.8, 0.65, 0.34);
/// The red cast wheel of a hose tap.
const WHEEL_RED: Color3 = Color3::new(0.55, 0.09, 0.07);
/// Galvanized or stainless steel.
const STEEL: Color3 = Color3::new(0.78, 0.79, 0.8);
/// A whip connector's zinc grey.
fn steel_grey() -> Look {
    part(Material::Metal, Color3::new(0.6, 0.61, 0.62), 0.0)
}

/// Grey PVC conduit.
const PVC: Color3 = Color3::new(0.6, 0.62, 0.63);
/// Near black: a meter's base, a unit's fan, the inside of a vent.
const DARK: Color3 = Color3::new(0.07, 0.07, 0.075);
/// Copper pipe.
const COPPER: Color3 = Color3::new(0.72, 0.42, 0.26);
/// Centimetres an air conditioner's outdoor unit stands out from the
/// wall (makers ask for 12 in round it).
const AC_CLEAR: f32 = 30.0;
/// An outdoor unit's casing: square, cm.
const AC_SIDE: f32 = 72.0;
/// Its height over its pad, cm.
const AC_TALL: f32 = 74.0;
/// Its pad's top over the ground, cm.
const PAD_TOP: f32 = 4.0;

/// Where `fixture` goes: the wall's outside face there (its origin on
/// the face at the fixture's middle along the wall), its middle's height
/// and the ground's under it, units.
fn place(plan: &Plan, layout: &Layout, fixture: &WallFixture) -> Option<(Face, f32, f32)> {
    let index = fixture.wall.and_then(|id| plan.wall_index(id))?;
    let wall = &plan.walls[index];
    let d = wall.direction();
    let length = wall.length();
    if length < 0.5 {
        return None;
    }
    let along = fixture.offset.clamp(0.0, length);
    let middle = wall.start + d * along;
    // Out: away from the space it closes, as an opening's outside is.
    let reach = d.perp() * (wall.thickness / 2.0 + 0.25);
    let spaces = layout.spaces(plan);
    let closed = |point: Vec2| spaces.iter().any(|space| inside(space, point));
    let inside_side = match (closed(middle + reach), closed(middle - reach)) {
        (false, true) => -1.0,
        _ => 1.0,
    } * if fixture.flip { -1.0 } else { 1.0 };
    let out = -d.perp() * inside_side;
    let outside = super::foundation::is_outside(plan, layout, index) && !fixture.flip;
    let skin = if outside {
        super::cladding::outside_reach(plan, index)
    } else {
        0.0
    };
    let foot = middle + out * (wall.thickness / 2.0 + skin + 0.002);
    // A level above has no ground of its own by it: its floor.
    let ground = if plan.ground < -0.01 {
        0.0
    } else {
        plan.ground_at(foot)
    };
    let face = Face {
        origin: foot,
        x: -d * inside_side,
        out,
    };
    let height = if fixture.height > 0.0 {
        fixture.height
    } else {
        fixture.kind.usual_height() * M
    };
    // Kept on the wall, under its top.
    let y = (ground + height).min(wall.top_at(along) - 0.3).max(ground);
    Some((face, y, ground))
}

/// The pieces `fixture` is made of, on the plan.
pub fn fixture_blocks(plan: &Plan, layout: &Layout, fixture: &WallFixture) -> Vec<Block> {
    let Some((face, y, ground)) = place(plan, layout, fixture) else {
        return Vec::new();
    };
    let paint = part(Material::SmoothPlastic, fixture.color, 0.0);
    // Centimetres from the ground up to its middle.
    let up = (y - ground) / CM;
    let mut out = Vec::new();
    match fixture.kind {
        FixtureKind::ElectricMeter => {
            electric_meter(&Piece { face, u: 0.0, y }, &paint, up, &mut out)
        }
        FixtureKind::HoseTap => hose_tap(&Piece { face, u: 0.0, y }, &mut out),
        FixtureKind::DryerVent => dryer_vent(&Piece { face, u: 0.0, y }, &paint, &mut out),
        FixtureKind::AirConditioner => air_conditioner(
            &Piece {
                face,
                u: 0.0,
                y: ground,
            },
            &paint,
            up,
            &mut out,
        ),
        FixtureKind::WallLantern | FixtureKind::WallSconce => {
            super::lamps::wall_lamp_blocks(&Piece { face, u: 0.0, y }, fixture, &mut out)
        }
    }
    out
}

/// The lights `fixture` shines, on the plan, if it's a lamp that's on.
pub fn fixture_lights(plan: &Plan, layout: &Layout, fixture: &WallFixture) -> Vec<DoorLight> {
    if !fixture.kind.is_lamp() {
        return Vec::new();
    }
    let Some((face, y, _)) = place(plan, layout, fixture) else {
        return Vec::new();
    };
    super::lamps::wall_lamp_lights(&Piece { face, u: 0.0, y }, fixture)
}

/// `section` turned round the axis out of the wall (its heights cm out),
/// moved `by` cm.
fn out_turned(section: &[(f32, f32)], by: [f32; 3]) -> Option<Body> {
    turned(section).map(|body| placed(body, flat(), by))
}

/// `section` turned round the Y axis, moved `by` cm.
fn up_turned(section: &[(f32, f32)], by: [f32; 3]) -> Option<Body> {
    turned(section).map(|body| moved(body, by))
}

/// A plate of `sides` (outlines, holes and all, see
/// [`profile::arrange`]) lying on the wall from `z0` to `z1` cm out, its
/// front edge rounded `fillet`, moved `by` cm.
fn wall_plate(sides: Vec<Vec<DVec2>>, z0: f32, z1: f32, fillet: f32, by: [f32; 3]) -> Option<Body> {
    profile::extrude(
        &profile::arrange(sides),
        &Extrusion {
            bottom: f64::from(z0),
            top: f64::from(z1),
            top_edge: if fillet > 0.0 {
                profile::Edge::Fillet(f64::from(fillet))
            } else {
                profile::Edge::Sharp
            },
            ..Extrusion::default()
        },
    )
    .ok()
    .map(|body| placed(body, flat(), by))
}

fn add(at: &Piece, name: &'static str, body: Option<Body>, look: &Look, out: &mut Vec<Block>) {
    let Some(mut block) = body.and_then(|body| at.solid(name, body, DQuat::IDENTITY, look)) else {
        return;
    };
    // Brass out of doors is satin, not polished: drawn dull in its own
    // colour, not in the built-in Metal's look (a grey steel's, which
    // turned it olive in the sun).
    if let Look::Swept(swept) = &mut block.look
        && swept.material == Material::Metal
        && swept.color == BRASS
    {
        std::sync::Arc::make_mut(swept).dull = true;
    }
    out.push(block);
}

/// An electric meter: a grey socket box 28 by 40 cm with a drip lip over
/// it, the round glass meter (18 cm across, standing 26 cm off the wall)
/// in a steel ring on the box's hub, its works set back under the clear
/// cover (a grey register, its white face with the display in a black
/// bezel, a printed nameplate and the optical port), and a 2 in conduit from the
/// box's foot down into the ground `up` cm below the meter's middle,
/// strapped to the wall.
fn electric_meter(at: &Piece, paint: &Look, up: f32, out: &mut Vec<Block>) {
    let steel = part(Material::Metal, STEEL, 0.0);
    let dark = part(Material::Plastic, DARK, 0.0);
    add(
        at,
        "MeterSocket",
        wall_plate(
            vec![rounded(28.0, 40.0, 1.5)],
            0.0,
            10.0,
            0.8,
            [0.0, -4.0, 0.0],
        ),
        paint,
        out,
    );
    out.push(at.cube("MeterSocket", [0.0, 16.4, 5.6], [29.6, 1.2, 11.4], paint));
    let hub = [
        (0.0, 11.4),
        (10.0, 11.4),
        (10.4, 11.0),
        (10.4, 9.8),
        (0.0, 9.8),
    ];
    add(at, "MeterSocket", out_turned(&hub, [0.0; 3]), paint, out);
    let ring = [
        (0.0, 13.6),
        (9.4, 13.6),
        (9.8, 13.2),
        (9.8, 11.8),
        (9.4, 11.3),
        (0.0, 11.3),
    ];
    add(at, "MeterRing", out_turned(&ring, [0.0; 3]), &steel, out);
    let base = [(0.0, 15.2), (9.0, 15.2), (9.0, 13.5), (0.0, 13.5)];
    add(at, "MeterBase", out_turned(&base, [0.0; 3]), &dark, out);
    // The works, set back under the clear cover: a short grey register
    // whose flat white face carries the display in a black bezel (six
    // sharp digits), the nameplate with its printed lines and barcode, and
    // the optical port.
    let works = part(Material::Plastic, Color3::new(0.62, 0.63, 0.62), 0.0);
    let register = [(0.0, 19.4), (7.4, 19.4), (7.4, 15.1), (0.0, 15.1)];
    add(
        at,
        "MeterWorks",
        out_turned(&register, [0.0; 3]),
        &works,
        out,
    );
    let face = part(Material::SmoothPlastic, Color3::new(0.92, 0.92, 0.9), 0.0);
    let plate = [
        (0.0, 19.7),
        (7.1, 19.7),
        (7.3, 19.5),
        (7.3, 19.3),
        (0.0, 19.3),
    ];
    add(at, "MeterWorks", out_turned(&plate, [0.0; 3]), &face, out);
    let bezel = part(Material::SmoothPlastic, Color3::new(0.05, 0.05, 0.055), 0.0);
    out.push(at.cube("MeterWorks", [0.0, 3.1, 19.75], [7.2, 2.8, 0.1], &bezel));
    let lcd = part(Material::SmoothPlastic, Color3::new(0.5, 0.56, 0.47), 0.0);
    out.push(at.cube("MeterWorks", [0.0, 3.1, 19.82], [6.2, 1.9, 0.06], &lcd));
    let ink = part(Material::SmoothPlastic, Color3::new(0.08, 0.09, 0.08), 0.0);
    for k in 0..6 {
        let x = -2.25 + 0.9 * k as f32;
        out.push(at.cube("MeterWorks", [x, 3.1, 19.86], [0.62, 1.15, 0.03], &ink));
        // The digit's lit segments are the LCD showing through two gaps.
        for y in [2.85, 3.35] {
            out.push(at.cube("MeterWorks", [x, y, 19.88], [0.34, 0.18, 0.03], &lcd));
        }
    }
    let label = part(Material::SmoothPlastic, Color3::new(0.97, 0.97, 0.95), 0.0);
    out.push(at.cube("MeterWorks", [0.0, -2.6, 19.72], [9.0, 3.6, 0.06], &label));
    for (k, w) in [7.6, 6.0, 6.8].into_iter().enumerate() {
        let y = -1.4 - 0.55 * k as f32;
        out.push(at.cube(
            "MeterWorks",
            [-0.6 - (7.6 - w) / 2.0, y, 19.76],
            [w, 0.22, 0.03],
            &ink,
        ));
    }
    for k in 0..14 {
        let w = if k % 3 == 0 { 0.22 } else { 0.11 };
        let x = -0.2 + 0.3 * k as f32 - 2.0;
        out.push(at.cube("MeterWorks", [x, -3.6, 19.76], [w, 1.0, 0.03], &ink));
    }
    let port = [
        (0.0, 20.2),
        (1.0, 20.2),
        (1.1, 20.0),
        (1.1, 19.6),
        (0.0, 19.6),
    ];
    add(
        at,
        "MeterWorks",
        out_turned(&port, [4.4, -0.4, 0.0]),
        &dark,
        out,
    );
    // The clear cover, domed, standing well proud of the works.
    let cover = [
        (0.0, 26.4),
        (3.0, 26.2),
        (5.6, 25.6),
        (7.3, 24.7),
        (8.2, 23.6),
        (8.5, 22.4),
        (8.5, 14.8),
        (0.0, 14.8),
    ];
    let glass = part(Material::Glass, Color3::new(0.93, 0.95, 0.96), 0.88);
    add(at, "MeterGlass", out_turned(&cover, [0.0; 3]), &glass, out);
    // The conduit down from the box's foot into the ground.
    let z = 4.6;
    let low = -(up + 8.0);
    if low < -30.0 {
        let pvc = part(Material::SmoothPlastic, PVC, 0.0);
        let coupling = [(0.0, -23.6), (3.3, -23.6), (3.3, -28.4), (0.0, -28.4)];
        add(
            at,
            "MeterConduit",
            up_turned(&coupling, [0.0, 0.0, z]),
            &pvc,
            out,
        );
        let pipe = [(0.0, -28.0), (2.65, -28.0), (2.65, low), (0.0, low)];
        add(
            at,
            "MeterConduit",
            up_turned(&pipe, [0.0, 0.0, z]),
            &pvc,
            out,
        );
        // Straps about every 75 cm down it, above the ground.
        let mut y = -40.0;
        while y > -up + 10.0 {
            out.push(at.cube("MeterConduit", [0.0, y, 3.9], [6.6, 1.8, 7.4], &steel));
            out.push(at.cube("MeterConduit", [0.0, y, 0.25], [10.4, 1.8, 0.5], &steel));
            y -= 75.0;
        }
    }
}

/// A frost-free hose tap: a brass flange on the wall, a short body out to
/// its head, a hex packing nut and stem with a red cast wheel on it (five
/// openings between rim and hub), the spout angled down to its hose
/// thread, and a vacuum breaker standing on the head under its cream cap.
fn hose_tap(at: &Piece, out: &mut Vec<Block>) {
    let brass = part(Material::Metal, BRASS, 0.0);
    let red = part(Material::Plastic, WHEEL_RED, 0.0);
    let dark = part(Material::Plastic, DARK, 0.0);
    let flange = [(0.0, 1.2), (3.4, 1.2), (3.8, 0.8), (3.8, 0.0), (0.0, 0.0)];
    add(at, "HoseTap", out_turned(&flange, [0.0; 3]), &brass, out);
    let body = [(0.0, 6.0), (1.65, 6.0), (1.65, 0.8), (0.0, 0.8)];
    add(at, "HoseTap", out_turned(&body, [0.0; 3]), &brass, out);
    let head = [
        (0.0, 8.9),
        (2.0, 8.9),
        (2.3, 8.5),
        (2.3, 6.2),
        (1.9, 5.6),
        (0.0, 5.6),
    ];
    add(at, "HoseTap", out_turned(&head, [0.0; 3]), &brass, out);
    add(
        at,
        "HoseTap",
        wall_plate(vec![circle(1.75, 6)], 8.7, 10.2, 0.15, [0.0; 3]),
        &brass,
        out,
    );
    let stem = [(0.0, 11.6), (0.45, 11.6), (0.45, 10.0), (0.0, 10.0)];
    add(at, "HoseTap", out_turned(&stem, [0.0; 3]), &brass, out);
    // The wheel: a scalloped rim, five openings, a hub and its screw.
    let rim: Vec<DVec2> = (0..80)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 80.0;
            let r = 3.0 + 0.28 * (8.0 * a).cos();
            DVec2::new(r * a.cos(), r * a.sin())
        })
        .collect();
    let mut sides = vec![rim.clone()];
    for k in 0..5 {
        let middle = std::f64::consts::TAU * f64::from(k) / 5.0;
        let half = 24f64.to_radians();
        let mut hole = Vec::new();
        for i in 0..=6 {
            let a = middle - half + 2.0 * half * f64::from(i) / 6.0;
            hole.push(DVec2::new(2.3 * a.cos(), 2.3 * a.sin()));
        }
        for i in (0..=6).rev() {
            let a = middle - half * 0.8 + 1.6 * half * f64::from(i) / 6.0;
            hole.push(DVec2::new(1.45 * a.cos(), 1.45 * a.sin()));
        }
        sides.push(hole);
    }
    let wheel = wall_plate(sides, 10.9, 12.1, 0.25, [0.0; 3])
        .or_else(|| wall_plate(vec![rim], 10.9, 12.1, 0.25, [0.0; 3]));
    add(at, "HoseTapWheel", wheel, &red, out);
    let hub = [
        (0.0, 12.6),
        (0.9, 12.6),
        (1.1, 12.2),
        (1.1, 11.6),
        (0.0, 11.6),
    ];
    add(at, "HoseTapWheel", out_turned(&hub, [0.0; 3]), &red, out);
    let screw = [(0.0, 12.9), (0.5, 12.9), (0.5, 12.4), (0.0, 12.4)];
    add(at, "HoseTap", out_turned(&screw, [0.0; 3]), &brass, out);
    // The spout, down and out from under the head, threaded for a hose.
    let way = DVec3::new(0.0, -1.0, 0.55).normalize();
    let spin = DQuat::from_rotation_arc(DVec3::Y, way);
    let from = [0.0, -0.6, 7.4];
    let l = 5.6;
    let spout = [
        (0.0, l),
        (1.42, l),
        (1.28, l - 0.4),
        (1.42, l - 0.8),
        (1.28, l - 1.2),
        (1.42, l - 1.6),
        (1.28, l - 2.0),
        (1.5, l - 2.3),
        (1.5, l - 2.9),
        (1.25, l - 3.1),
        (1.25, 0.0),
        (0.0, 0.0),
    ];
    add(
        at,
        "HoseTap",
        turned(&spout).map(|b| placed(b, spin, from)),
        &brass,
        out,
    );
    let mouth = [
        (0.0, l + 0.05),
        (0.95, l + 0.05),
        (0.95, l - 0.5),
        (0.0, l - 0.5),
    ];
    add(
        at,
        "HoseTap",
        turned(&mouth).map(|b| placed(b, spin, from)),
        &dark,
        out,
    );
    // The vacuum breaker on top of the head.
    let breaker = [(0.0, 3.4), (1.0, 3.4), (1.0, 0.0), (0.0, 0.0)];
    add(
        at,
        "HoseTap",
        up_turned(&breaker, [0.0, 1.4, 7.3]),
        &brass,
        out,
    );
    let cream = part(Material::Plastic, Color3::new(0.86, 0.8, 0.64), 0.0);
    let cap = [(0.0, 5.0), (1.2, 5.0), (1.45, 4.7), (1.45, 3.2), (0.0, 3.2)];
    add(at, "HoseTap", up_turned(&cap, [0.0, 1.4, 7.3]), &cream, out);
}

/// Half a dryer vent's flap's width, cm: into the frame's sides (its
/// opening is 14.4 across) so no gap shows at their ends.
const FLAP_HALF: f64 = 7.3;

/// A louvred dryer vent: a 22.5 cm square flange on the wall, a raised
/// frame round a dark duct, and three curved flaps hung from rolls along
/// their tops, each lapping the one below, their feet out at the front.
fn dryer_vent(at: &Piece, paint: &Look, out: &mut Vec<Block>) {
    let dark = part(Material::Plastic, DARK, 0.0);
    add(
        at,
        "DryerVent",
        wall_plate(vec![rounded(22.5, 22.5, 1.2)], 0.0, 0.7, 0.25, [0.0; 3]),
        paint,
        out,
    );
    // The raised frame: four bars, top and bottom the whole width (a plate
    // with a hole through it triangulates badly at its rounded corners).
    for (c, size) in [
        ([0.0, 7.95, 2.45], [17.4, 1.5, 3.9]),
        ([0.0, -7.95, 2.45], [17.4, 1.5, 3.9]),
        ([7.95, 0.0, 2.45], [1.5, 14.4, 3.9]),
        ([-7.95, 0.0, 2.45], [1.5, 14.4, 3.9]),
    ] {
        out.push(at.cube("DryerVent", c, size, paint));
    }
    // The hood's back is its own plastic round the duct's dark mouth, so
    // no black shows between the flaps and the frame.
    out.push(at.cube("DryerVent", [0.0, 0.0, 0.75], [14.4, 14.4, 0.1], paint));
    add(
        at,
        "DryerVent",
        wall_plate(vec![circle(5.1, 48)], 0.8, 0.85, 0.0, [0.0; 3]),
        &dark,
        out,
    );
    // Extruded along X: an outline's X out of the wall, its Y up.
    let along_x = DQuat::from_mat3(&DMat3::from_cols(DVec3::Z, DVec3::X, DVec3::Y));
    for i in 0..3 {
        let top = 7.1 - 4.7 * i as f32;
        let foot = top - 5.0;
        let line: Vec<DVec2> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                let z = 1.4 + 2.6 * t.powf(0.85) + 0.5 * (std::f32::consts::PI * t).sin();
                DVec2::new(f64::from(z), f64::from(top + (foot - top) * t))
            })
            .collect();
        // A 3 mm blade either side of its middle line.
        let side = |sign: f64| -> Vec<DVec2> {
            (0..line.len())
                .map(|k| {
                    let a = line[k.saturating_sub(1)];
                    let b = line[(k + 1).min(line.len() - 1)];
                    let n = (b - a).perp().normalize_or_zero();
                    line[k] + n * 0.15 * sign
                })
                .collect()
        };
        let mut outline = side(1.0);
        outline.extend(side(-1.0).into_iter().rev());
        let blade = profile::extrude(
            &profile::arrange(vec![outline]),
            &Extrusion {
                bottom: -FLAP_HALF,
                top: FLAP_HALF,
                ..Extrusion::default()
            },
        )
        .ok()
        .map(|b| placed(b, along_x, [0.0; 3]));
        let roll = tube(
            0.7,
            &[
                DVec3::new(-FLAP_HALF, f64::from(top), 1.55),
                DVec3::new(FLAP_HALF, f64::from(top), 1.55),
            ],
            0.0,
            false,
        );
        let flap = merged(blade.into_iter().chain(roll));
        add(at, "VentLouvre", Some(flap), paint, out);
    }
}

/// An air conditioner's outdoor unit, its back `AC_CLEAR` cm out from the
/// wall on a concrete pad: a dark base pan, four corner posts, a coil
/// behind louvred guards on every side, a lid round the fan with its wire
/// guard, the fan under it, and a service panel on its right with the
/// brass valves under it. From the valves its pipes (a suction line in
/// black foam, a copper liquid line) run along the ground to the wall and
/// up into it at `entry` cm, through a sleeve; a disconnect box on the
/// wall beside it feeds its panel through a flexible conduit. `at` is on
/// the ground.
fn air_conditioner(at: &Piece, paint: &Look, entry: f32, out: &mut Vec<Block>) {
    let dark = part(Material::Plastic, DARK, 0.0);
    let base_dark = part(Material::Plastic, Color3::new(0.16, 0.16, 0.17), 0.0);
    let coil = part(Material::Plastic, Color3::new(0.2, 0.21, 0.2), 0.0);
    let half = AC_SIDE / 2.0;
    let c = AC_CLEAR + half;
    let concrete = part(Material::Concrete, Color3::new(0.66, 0.66, 0.64), 0.0);
    out.push(at.cube(
        "AcPad",
        [0.0, PAD_TOP - 4.0, c],
        [86.0, 8.0, 86.0],
        &concrete,
    ));
    out.push(at.cube(
        "AcCasing",
        [0.0, PAD_TOP + 3.5, c],
        [AC_SIDE, 7.0, AC_SIDE],
        &base_dark,
    ));
    let low = PAD_TOP + 7.0;
    let lid = PAD_TOP + AC_TALL;
    let post_h = lid - 2.5 - low;
    let post_y = low + post_h / 2.0;
    for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        out.push(at.cube(
            "AcCasing",
            [sx * (half - 2.5), post_y, c + sz * (half - 2.5)],
            [5.0, post_h, 5.0],
            paint,
        ));
    }
    let inset = half - 3.2;
    out.push(at.cube(
        "AcCoil",
        [0.0, post_y, c + inset],
        [62.0, post_h, 0.8],
        &coil,
    ));
    out.push(at.cube(
        "AcCoil",
        [0.0, post_y, c - inset],
        [62.0, post_h, 0.8],
        &coil,
    ));
    out.push(at.cube("AcCoil", [inset, post_y, c], [0.8, post_h, 62.0], &coil));
    out.push(at.cube("AcCoil", [-inset, post_y, c], [0.8, post_h, 62.0], &coil));
    // The louvred guards: slats tilted 40°, their outer edges down.
    let mut slats = Vec::new();
    for yaw in [0.0, 90.0, 180.0, 270.0_f64] {
        let face = DQuat::from_rotation_y(yaw.to_radians());
        let normal = face * DVec3::Z;
        let mut y = low + 2.0;
        while y < lid - 3.5 {
            let at_side =
                DVec3::new(0.0, f64::from(y), f64::from(c)) + normal * f64::from(half - 1.3);
            if let Some(slat) = cuboid([62.0, 1.5, 0.22]) {
                let turn = face * DQuat::from_rotation_x(40f64.to_radians());
                slats.push(placed(slat, turn, at_side.as_vec3().into()));
            }
            y += 2.2;
        }
    }
    add(at, "AcGuard", Some(merged(slats)), paint, out);
    // The lid round the fan, its wire guard and the fan under it.
    let top = profile::extrude(
        &profile::arrange(vec![square(74.0), circle(27.5, 64)]),
        &Extrusion {
            bottom: 0.0,
            top: 2.5,
            ..Extrusion::default()
        },
    )
    .ok()
    .map(|b| moved(b, [0.0, lid - 2.5, c]));
    add(at, "AcCasing", top, paint, out);
    let wire_y = lid + 0.9;
    let mut wires: Vec<Body> = [7.0, 11.0, 15.0, 19.0, 23.0, 27.0]
        .into_iter()
        .filter_map(|r| hoop(r, 0.28, wire_y))
        .collect();
    wires.extend(hoop(27.8, 0.5, lid + 0.4));
    for k in 0..16 {
        let a = std::f64::consts::TAU * f64::from(k) / 16.0;
        let way = DVec3::new(a.cos(), 0.0, a.sin());
        let y = f64::from(wire_y);
        wires.extend(tube(
            0.3,
            &[way * 4.5 + DVec3::Y * y, way * 28.0 + DVec3::Y * y],
            0.0,
            false,
        ));
    }
    let wires = merged(wires.into_iter().map(|b| moved(b, [0.0, 0.0, c])));
    add(at, "AcGrille", Some(wires), &dark, out);
    let cap = [
        (0.0, lid + 2.2),
        (5.5, lid + 1.8),
        (6.0, lid + 1.2),
        (6.0, lid + 0.4),
        (0.0, lid + 0.4),
    ];
    add(at, "AcGrille", up_turned(&cap, [0.0, 0.0, c]), &dark, out);
    let mut fan = Vec::new();
    let paddle = vec![
        DVec2::new(6.0, -3.0),
        DVec2::new(25.0, -7.0),
        DVec2::new(26.5, 0.0),
        DVec2::new(25.0, 7.0),
        DVec2::new(6.0, 3.0),
    ];
    for k in 0..3 {
        let blade = profile::extrude(
            &profile::arrange(vec![paddle.clone()]),
            &Extrusion {
                bottom: -0.2,
                top: 0.2,
                ..Extrusion::default()
            },
        );
        if let Ok(blade) = blade {
            let turn = DQuat::from_rotation_y(std::f64::consts::TAU * f64::from(k) / 3.0)
                * DQuat::from_rotation_x(22f64.to_radians());
            fan.push(placed(blade, turn, [0.0, lid - 6.0, c]));
        }
    }
    fan.extend(up_turned(
        &[
            (0.0, lid - 4.0),
            (6.0, lid - 4.0),
            (6.0, lid - 8.0),
            (0.0, lid - 8.0),
        ],
        [0.0, 0.0, c],
    ));
    fan.extend(up_turned(
        &[
            (0.0, lid - 8.0),
            (7.0, lid - 8.0),
            (7.0, lid - 18.0),
            (0.0, lid - 18.0),
        ],
        [0.0, 0.0, c],
    ));
    // Pale aluminium blades over the galvanized floor of the unit: in the
    // shade under the guard they read mid grey, as real ones do.
    let blades = part(Material::SmoothPlastic, Color3::new(0.66, 0.67, 0.68), 0.0);
    add(at, "AcFan", Some(merged(fan)), &blades, out);
    let floor = part(Material::Metal, Color3::new(0.58, 0.59, 0.58), 0.0);
    out.push(at.cube(
        "AcCasing",
        [0.0, low + 0.2, c],
        [AC_SIDE - 6.0, 0.4, AC_SIDE - 6.0],
        &floor,
    ));
    // The service panel on its right, near the wall, the valves under it.
    let panel_z = c - half + 15.5;
    out.push(at.cube(
        "AcCasing",
        [
            half + 0.6,
            low + 13.0 + (lid - 4.0 - low - 13.0) / 2.0,
            panel_z,
        ],
        [1.2, lid - 4.0 - low - 13.0, 26.0],
        paint,
    ));
    let brass = part(Material::Metal, BRASS, 0.0);
    out.push(at.cube(
        "AcValve",
        [half + 1.8, low + 3.5, c - half + 12.0],
        [3.6, 3.2, 3.2],
        &brass,
    ));
    out.push(at.cube(
        "AcValve",
        [half + 1.8, low + 8.5, c - half + 9.0],
        [3.6, 2.6, 2.6],
        &brass,
    ));
    // The pipes: out of the valves, along the ground to the wall, up it
    // and in.
    let entry = entry.max(low + 14.0);
    let foam = part(Material::Plastic, Color3::new(0.05, 0.05, 0.05), 0.0);
    let copper = part(Material::Metal, COPPER, 0.0);
    let line = |x: f32, y: f32, z: f32| -> Vec<DVec3> {
        [
            [half + 2.0, y, z],
            [x, y, z],
            [x, y, 5.8],
            [x, entry, 5.8],
            [x, entry, -1.5],
        ]
        .into_iter()
        .map(|p| DVec3::from(p.map(f64::from)))
        .collect()
    };
    let suction = tube(
        1.9,
        &line(half + 10.0, low + 3.5, c - half + 12.0),
        6.0,
        false,
    );
    add(at, "AcLines", suction, &foam, out);
    let liquid = tube(
        0.48,
        &line(half + 6.0, low + 8.5, c - half + 9.0),
        4.0,
        false,
    );
    add(at, "AcLines", liquid, &copper, out);
    let sleeve_x = half + 8.0;
    add(
        at,
        "AcLines",
        wall_plate(
            vec![rounded(13.0, 9.0, 1.0)],
            0.0,
            1.0,
            0.3,
            [sleeve_x, entry, 0.0],
        ),
        paint,
        out,
    );
    let collar = [(0.0, 3.0), (5.6, 3.0), (5.6, 0.8), (0.0, 0.8)];
    add(
        at,
        "AcLines",
        turned(&collar)
            .map(|b| placed(b, flat(), [sleeve_x, entry, 0.0]))
            .map(|b| {
                // Squashed to a flat oval round the two pipes.
                let mut b = b;
                for p in &mut b.positions {
                    p[1] = entry + (p[1] - entry) * 0.55;
                }
                b
            }),
        paint,
        out,
    );
    // The disconnect box on the wall and its conduit to the panel.
    let box_x = half + 26.0;
    let box_y = 115.0;
    add(
        at,
        "AcDisconnect",
        wall_plate(
            vec![rounded(17.0, 26.0, 0.8)],
            0.0,
            9.0,
            0.5,
            [box_x, box_y, 0.0],
        ),
        paint,
        out,
    );
    out.push(at.cube(
        "AcDisconnect",
        [box_x, box_y + 13.6, 4.8],
        [18.4, 1.2, 10.0],
        paint,
    ));
    out.push(at.cube(
        "AcDisconnect",
        [box_x, box_y - 7.0, 9.4],
        [4.0, 2.0, 1.0],
        &dark,
    ));
    let whip: Vec<DVec3> = [
        [box_x, box_y - 13.0, 4.5],
        [box_x, box_y - 26.0, 6.0],
        [box_x - 4.0, box_y - 42.0, 14.0],
        [half + 16.0, low + 36.0, panel_z],
        [half + 2.4, low + 36.0, panel_z],
    ]
    .into_iter()
    .map(|p| DVec3::from(p.map(f64::from)))
    .collect();
    add(at, "AcDisconnect", tube(1.1, &whip, 8.0, false), &dark, out);
    // Its connector: square into the service panel, so the conduit's cut
    // end never shows.
    let fitting = [
        [half + 3.4, low + 36.0, panel_z],
        [half + 0.6, low + 36.0, panel_z],
    ]
    .map(|p| DVec3::from(p.map(f64::from)));
    add(
        at,
        "AcDisconnect",
        tube(1.7, &fitting, 0.0, false),
        &steel_grey(),
        out,
    );
}
