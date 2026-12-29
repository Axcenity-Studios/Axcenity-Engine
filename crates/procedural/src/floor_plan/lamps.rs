//! Lamps on a floor plan that really shine: a wall lantern or an
//! up-and-down sconce on a wall outside (a **PlanFixture** of `Kind`
//! WallLantern or WallSconce, the door's porch light shapes), and a light
//! on a room's ceiling (a **PlanCeilingLight**: a Flush drum with a frosted
//! diffuser, or a Pendant's bowl shade on its rod, an Edison bulb inside).
//!
//! Each shines a real light, warm white (2700 K) unless its `Temperature`
//! says otherwise, as bright as its kind's usual bulb times `Brightness`.
//! `Switch` says when: DuskToDawn (as the sun says, as a porch light on a
//! dusk-to-dawn sensor does), always On, or Off. A lamp that's off shines
//! nothing and its diffuser, lens or filament stops glowing; it's made
//! again when that changes. Modeled in centimetres at real sizes (a flush
//! light 33 cm across, a pendant's shade 38 cm).

use glam::{DQuat, DVec3};

use super::door_details::{cylinder_lights, lantern_light, lit_cylinder, lit_lantern};
use super::fixture_shapes::*;
use super::*;

/// When a lamp's light is on (`Switch`, `PlanLightSwitch`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightSwitch {
    /// From dusk to dawn, as the sun says.
    #[default]
    DuskToDawn,
    On,
    Off,
}

impl LightSwitch {
    pub const ALL: [LightSwitch; 3] = [LightSwitch::DuskToDawn, LightSwitch::On, LightSwitch::Off];

    pub fn name(self) -> &'static str {
        match self {
            LightSwitch::DuskToDawn => "DuskToDawn",
            LightSwitch::On => "On",
            LightSwitch::Off => "Off",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> LightSwitch {
        match value {
            Some(Value::EnumItem(item)) => LightSwitch::ALL
                .into_iter()
                .find(|switch| switch.name() == item.item)
                .unwrap_or_default(),
            _ => LightSwitch::default(),
        }
    }
}

/// A lamp's light: when it's on, how bright and how warm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub switch: LightSwitch,
    /// Times its kind's usual bulb.
    pub brightness: f32,
    /// Its colour temperature, kelvin.
    pub kelvin: f32,
    /// Whether it's on now: its switch, and for DuskToDawn whether the
    /// sun is down.
    pub lit: bool,
}

impl Default for Lamp {
    fn default() -> Lamp {
        Lamp {
            switch: LightSwitch::DuskToDawn,
            brightness: 1.0,
            kelvin: axcenity_core::LAMP_KELVIN as f32,
            lit: false,
        }
    }
}

impl Lamp {
    /// A PlanFixture's or PlanCeilingLight's lamp, `dusk` saying whether
    /// the sun is down.
    pub(super) fn of(item: &axcenity_core::Instance, dusk: bool) -> Lamp {
        let switch = LightSwitch::of(item.property("Switch"));
        let number = |name: &str, default: f64| match item.property(name) {
            Some(Value::Number(n)) if n.is_finite() => *n as f32,
            _ => default as f32,
        };
        Lamp {
            switch,
            brightness: number("Brightness", 1.0).clamp(0.0, 20.0),
            kelvin: number("Temperature", axcenity_core::LAMP_KELVIN).clamp(1000.0, 20000.0),
            lit: match switch {
                LightSwitch::DuskToDawn => dusk,
                LightSwitch::On => true,
                LightSwitch::Off => false,
            },
        }
    }

    /// How its glass glows.
    pub(super) fn glow(&self) -> Glow {
        if self.lit {
            Glow::On(self.kelvin)
        } else {
            Glow::Off
        }
    }

    /// `light` (one of its kind's at its usual brightness and 2700 K) as
    /// this lamp shines it. None when it's off.
    fn shine(&self, light: DoorLight) -> Option<DoorLight> {
        let times = f64::from(self.brightness);
        (self.lit && times > 0.0).then_some(DoorLight {
            brightness: light.brightness * times,
            lumens: light.lumens * times,
            kelvin: f64::from(self.kelvin),
            ..light
        })
    }
}

/// How a lamp's glass looks: glowing a warm white at a colour temperature
/// (kelvin), or off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Glow {
    On(f32),
    Off,
}

impl Glow {
    /// `warm` (a colour at 2700 K) as it is at this glow's temperature,
    /// its brightest channel kept.
    fn tinted(kelvin: f32, warm: Color3) -> Color3 {
        let tint = axcenity_core::photometry::temperature_tint(f64::from(kelvin));
        let warmest = axcenity_core::photometry::temperature_tint(axcenity_core::LAMP_KELVIN);
        let [r, g, b] = [0, 1, 2].map(|i| (tint[i] / warmest[i]) as f32);
        let (r, g, b) = (warm.r * r, warm.g * g, warm.b * b);
        let top = r.max(g).max(b).max(1e-3);
        let k = warm.r.max(warm.g).max(warm.b) / top;
        Color3::new(r * k, g * k, b * k)
    }

    /// A frosted lens or diffuser: glowing, or a milky white.
    pub fn lens(&self) -> Look {
        match *self {
            Glow::On(kelvin) => part(Material::Neon, Glow::tinted(kelvin, WARM), 0.0),
            Glow::Off => part(Material::SmoothPlastic, FROSTED, 0.0),
        }
    }

    /// A bulb's filament: glowing, or a dull amber wire.
    pub fn filament(&self) -> Look {
        match *self {
            Glow::On(kelvin) => part(Material::Neon, Glow::tinted(kelvin, FILAMENT), 0.0),
            Glow::Off => part(Material::Metal, Color3::new(0.32, 0.25, 0.16), 0.0),
        }
    }
}

/// The warm white glow of a frosted lens at 2700 K.
const WARM: Color3 = Color3::new(1.0, 0.78, 0.5);
/// A glowing filament's orange at 2700 K.
const FILAMENT: Color3 = Color3::new(1.0, 0.6, 0.24);
/// A frosted diffuser that's off.
const FROSTED: Color3 = Color3::new(0.93, 0.92, 0.9);

/// The lantern or sconce `fixture` is (a WallLantern or WallSconce), its
/// middle anchored `at`.
pub(super) fn wall_lamp_blocks(at: &Piece, fixture: &WallFixture, out: &mut Vec<Block>) {
    let paint = part(Material::Plastic, fixture.color, 0.0);
    let glow = fixture.lamp.glow();
    match fixture.kind {
        FixtureKind::WallLantern => {
            let from = out.len();
            lit_lantern(at, &paint, &glow, out);
            out[from..].iter_mut().for_each(|block| grown(at, block));
        }
        FixtureKind::WallSconce => lit_cylinder(at, &paint, &glow, out),
        _ => {}
    }
}

/// The lights the lantern or sconce `fixture` anchored `at` shines: none
/// when it's off.
pub(super) fn wall_lamp_lights(at: &Piece, fixture: &WallFixture) -> Vec<DoorLight> {
    let lights = match fixture.kind {
        FixtureKind::WallLantern => {
            let light = lantern_light(at);
            let anchor = at.face.at(at.u, at.y, 0.0);
            let big = f64::from(WALL_LANTERN_SCALE);
            vec![DoorLight {
                at: anchor + (light.at - anchor) * WALL_LANTERN_SCALE,
                shadow_start: light.shadow_start * big,
                source_radius: light.source_radius * big,
                ..light
            }]
        }
        FixtureKind::WallSconce => cylinder_lights(at).to_vec(),
        _ => Vec::new(),
    };
    lights
        .into_iter()
        .filter_map(|light| fixture.lamp.shine(light))
        .collect()
}

/// How much bigger a wall lantern is than a door's porch lantern: its
/// cage about 25 cm square (a porch lantern's 16), as the big lanterns
/// either side of a garage or front door are.
const WALL_LANTERN_SCALE: f32 = 1.55;

/// `block`, one of a porch lantern's anchored `at`, grown
/// [`WALL_LANTERN_SCALE`] times round the anchor.
fn grown(at: &Piece, block: &mut Block) {
    let k = WALL_LANTERN_SCALE;
    let anchor = at.face.at(at.u, at.y, 0.0);
    block.center = anchor + (block.center - anchor) * k;
    block.size *= k;
    if let Look::Swept(swept) = &mut block.look {
        // A solid's corners lie round its block's centre, unturned.
        let swept = std::sync::Arc::make_mut(swept);
        let scale = |p: &mut [f32; 3]| *p = p.map(|v| v * k);
        swept.body.positions.iter_mut().for_each(scale);
        swept.body.pieces.iter_mut().flatten().for_each(scale);
        swept.path.iter_mut().for_each(|p| *p *= k);
    }
}

/// What a PlanCeilingLight is (`Kind`, `PlanCeilingLightKind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CeilingKind {
    /// A drum against the ceiling: a frosted diffuser in a metal rim.
    #[default]
    Flush,
    /// A wide bowl shade hung on a rod, an Edison bulb inside.
    Pendant,
}

impl CeilingKind {
    pub const ALL: [CeilingKind; 2] = [CeilingKind::Flush, CeilingKind::Pendant];

    pub fn name(self) -> &'static str {
        match self {
            CeilingKind::Flush => "Flush",
            CeilingKind::Pendant => "Pendant",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> CeilingKind {
        match value {
            Some(Value::EnumItem(item)) => CeilingKind::ALL
                .into_iter()
                .find(|kind| kind.name() == item.item)
                .unwrap_or_default(),
            _ => CeilingKind::default(),
        }
    }
}

/// One PlanCeilingLight, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct CeilingLight {
    pub id: InstanceId,
    pub at: Vec2,
    pub kind: CeilingKind,
    /// Units a pendant's rod hangs from the ceiling to its shade's top.
    pub drop: f32,
    /// Units the ceiling stands over the floor; 0 for the plan's own.
    pub height: f32,
    pub color: Color3,
    pub lamp: Lamp,
}

/// A flush light's rim's outer radius and its depth under the ceiling, cm.
const FLUSH_R: f32 = 16.5;
const FLUSH_DEEP: f32 = 11.0;
/// A pendant's shade's radius at its lip and its height from its
/// collar's top to its lip, cm.
const SHADE_R: f32 = 19.0;
const SHADE_TALL: f32 = 18.0;
/// The radius of a pendant's brass band, and how far under its collar's
/// top its bowl starts, cm.
const BAND_R: f32 = 5.4;
const BOWL_TOP: f32 = 6.2;
/// How far under a pendant shade's top its bulb's middle is, cm.
const PENDANT_BULB: f32 = 13.5;
/// The shortest rod a pendant hangs on, cm.
const SHORTEST_CORD: f32 = 5.0;

/// Where the ceiling over `light` is, units over the plan's floor: its
/// own Height, or the underside of its room's ceiling (its walls' height
/// less a floor), or with none, its walls' top (the floor of the level
/// above, or the roof, starts there).
fn ceiling(plan: &Plan, layout: &Layout, light: &CeilingLight) -> f32 {
    if light.height > 0.0 {
        return light.height;
    }
    let top = plan.settings.wall_height;
    let ceiled = plan.rooms.iter().any(|room| {
        room.ceiling
            && layout
                .room(plan, room.point)
                .is_some_and(|outline| inside(&outline, light.at))
    });
    if ceiled {
        (top - plan.settings.floor_thickness).max(1.0)
    } else {
        top.max(1.0)
    }
}

/// The anchor of `light`'s pieces: its point, at the ceiling, with X and
/// Z the plan's own.
fn anchor(plan: &Plan, layout: &Layout, light: &CeilingLight) -> Piece {
    Piece {
        face: Face {
            origin: light.at,
            x: Vec2::X,
            out: Vec2::Y,
        },
        u: 0.0,
        y: ceiling(plan, layout, light),
    }
}

/// Centimetres a pendant's rod hangs, as long as fits under the ceiling
/// with a hand's breadth (30 cm) over the floor.
fn cord(plan: &Plan, layout: &Layout, light: &CeilingLight) -> f32 {
    let room = ceiling(plan, layout, light) / CM - SHADE_TALL - 30.0;
    (light.drop / CM).min(room).max(SHORTEST_CORD)
}

/// The pieces `light` is made of, on the plan.
pub fn ceiling_light_blocks(plan: &Plan, layout: &Layout, light: &CeilingLight) -> Vec<Block> {
    let at = anchor(plan, layout, light);
    let metal = part(Material::Metal, light.color, 0.0);
    let glow = light.lamp.glow();
    let mut out = Vec::new();
    match light.kind {
        CeilingKind::Flush => flush(&at, &metal, &glow, &mut out),
        CeilingKind::Pendant => pendant(&at, cord(plan, layout, light), &metal, &glow, &mut out),
    }
    out
}

/// The lights `light` shines, on the plan: none when it's off.
pub fn ceiling_lights(plan: &Plan, layout: &Layout, light: &CeilingLight) -> Vec<DoorLight> {
    let at = anchor(plan, layout, light);
    let shines = match light.kind {
        // Two bulbs' worth (1600 lm) from the diffuser's middle, nothing
        // of the drum shadowing it; a broad source, as a diffuser is.
        CeilingKind::Flush => DoorLight {
            at: at.face.at(0.0, at.y - 7.0 * CM, 0.0),
            toward: None,
            angle: 0.0,
            range: 26.0,
            brightness: 1.6,
            lumens: 1600.0,
            kelvin: 2700.0,
            shadow_start: f64::from((FLUSH_R + 2.0) * CM),
            source_radius: f64::from(9.0 * CM),
        },
        // One bright bulb (1000 lm, a 75 W one's) inside the shade,
        // which shadows it, so it throws a pool of light down on the
        // table and floor under it, and little up.
        CeilingKind::Pendant => {
            let drop = cord(plan, layout, light) + PENDANT_BULB;
            DoorLight {
                at: at.face.at(0.0, at.y - drop * CM, 0.0),
                toward: None,
                angle: 0.0,
                range: 22.0,
                brightness: 1.5,
                lumens: 1000.0,
                kelvin: 2700.0,
                // Past the bulb and its socket, short of the shade.
                shadow_start: f64::from(5.0 * CM),
                source_radius: f64::from(3.0 * CM),
            }
        }
    };
    light.lamp.shine(shines).into_iter().collect()
}

/// A body turned round the Y axis from `section` (radius, height cm under
/// the ceiling, so heights are negative), moved down `down` cm.
fn lathe(
    at: &Piece,
    name: &'static str,
    section: &[(f32, f32)],
    down: f32,
    look: &Look,
    out: &mut Vec<Block>,
) {
    if let Some(body) = turned(section) {
        out.extend(at.solid(name, moved(body, [0.0, -down, 0.0]), DQuat::IDENTITY, look));
    }
}

/// A flush drum light, 33 cm across and 11 cm deep: a round metal base
/// on the ceiling, a frosted diffuser bulging a little under it, and two
/// metal bands round the diffuser's side with a strip of it glowing
/// between them.
fn flush(at: &Piece, metal: &Look, glow: &Glow, out: &mut Vec<Block>) {
    let lens = glow.lens();
    // The base against the ceiling (a hair under it).
    lathe(
        at,
        "CeilingLightBase",
        &[
            (0.0, -0.1),
            (FLUSH_R - 0.4, -0.1),
            (FLUSH_R - 0.4, -2.0),
            (0.0, -2.0),
        ],
        0.0,
        metal,
        out,
    );
    // The diffuser: its side straight down inside the bands, then a low
    // dome to its middle.
    let side = FLUSH_R - 0.7;
    let mut section = vec![(0.0, -1.6), (side, -1.6), (side, -8.0)];
    section.extend((1..=12).map(|i| {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 12.0;
        (side * a.cos(), -8.0 - (FLUSH_DEEP - 8.0) * a.sin())
    }));
    lathe(at, "CeilingLightDiffuser", &section, 0.0, &lens, out);
    // The bands: one from the base down, one round the diffuser's foot.
    for (top, foot) in [(-1.6, -4.2), (-6.0, -8.6)] {
        lathe(
            at,
            "CeilingLightRim",
            &[
                (side - 0.2, top),
                (FLUSH_R, top),
                (FLUSH_R, foot),
                (side - 0.2, foot),
            ],
            0.0,
            metal,
            out,
        );
    }
}

/// A pendant: a round canopy on the ceiling, a brass rod `cord` cm down
/// to the shade: a rounded collar, a brass band under it, and a wide
/// shallow metal bowl 38 cm across flaring out and down to its lip, white
/// inside; an Edison bulb on a socket hanging in the bowl, out of sight
/// from the side.
fn pendant(at: &Piece, cord: f32, metal: &Look, glow: &Glow, out: &mut Vec<Block>) {
    let black = part(Material::SmoothPlastic, Color3::new(0.03, 0.03, 0.03), 0.0);
    let liner = part(Material::SmoothPlastic, Color3::new(0.92, 0.91, 0.88), 0.0);
    let brass = part(Material::Metal, Color3::new(0.72, 0.56, 0.3), 0.0);
    let bulb_glass = part(Material::Glass, Color3::new(0.95, 0.93, 0.88), 0.0);
    // The canopy, a cup 12 cm across over the box in the ceiling.
    lathe(
        at,
        "PendantCanopy",
        &[
            (0.0, -0.1),
            (6.0, -0.1),
            (6.0, -1.0),
            (5.2, -3.0),
            (0.0, -3.0),
        ],
        0.0,
        metal,
        out,
    );
    // The rod, from the canopy into the collar.
    let rod = [
        DVec3::new(0.0, -2.5, 0.0),
        DVec3::new(0.0, -f64::from(cord) - 1.0, 0.0),
    ];
    if let Some(body) = tube(0.6, &rod, 0.0, false) {
        out.extend(at.solid("PendantRod", body, DQuat::IDENTITY, &brass));
    }
    // The collar, swelling round under the rod.
    lathe(
        at,
        "PendantShade",
        &[
            (0.0, 0.0),
            (3.0, 0.0),
            (5.3, -1.0),
            (6.0, -2.4),
            (5.6, -3.8),
            (5.0, -4.2),
            (0.0, -4.2),
        ],
        cord,
        metal,
        out,
    );
    // The brass band under it.
    lathe(
        at,
        "PendantBand",
        &[
            (0.0, -4.0),
            (BAND_R, -4.0),
            (BAND_R, -BOWL_TOP),
            (0.0, -BOWL_TOP),
        ],
        cord,
        &brass,
        out,
    );
    // The bowl, out from the band and down to its lip, and the white
    // liner just inside it.
    let curve = |i: usize, inset: f32| {
        let a = i as f32 / 16.0 * std::f32::consts::FRAC_PI_2;
        let r = BAND_R + (SHADE_R - BAND_R) * a.sin();
        let y = -BOWL_TOP - (SHADE_TALL - BOWL_TOP) * (1.0 - a.cos());
        (r - inset * a.sin(), y - inset * a.cos())
    };
    let mut bowl = vec![(0.0, -BOWL_TOP + 0.1), (BAND_R - 0.2, -BOWL_TOP + 0.1)];
    bowl.extend((1..=16).map(|i| curve(i, 0.0)));
    bowl.push((SHADE_R - 0.3, -SHADE_TALL));
    bowl.extend((1..=16).rev().map(|i| curve(i, 0.3)));
    bowl.push((0.0, -BOWL_TOP - 0.3));
    lathe(at, "PendantShade", &bowl, cord, metal, out);
    let mut inside = vec![(0.0, -BOWL_TOP - 0.32)];
    inside.extend((1..=16).map(|i| curve(i, 0.32)));
    inside.push((SHADE_R - 0.5, -SHADE_TALL + 0.02));
    inside.extend((1..=16).rev().map(|i| curve(i, 0.5)));
    inside.push((0.0, -BOWL_TOP - 0.5));
    lathe(at, "PendantLiner", &inside, cord, &liner, out);
    // The socket, down from the bowl's top, and the bulb on it: a ball
    // 6.4 cm across, its filament loops glowing.
    let socket_top = -BOWL_TOP - 0.4;
    lathe(
        at,
        "PendantSocket",
        &[
            (0.0, socket_top),
            (1.8, socket_top),
            (1.8, socket_top - 3.6),
            (1.3, socket_top - 4.2),
            (0.0, socket_top - 4.2),
        ],
        cord,
        &black,
        out,
    );
    let r = 3.2;
    let middle = -PENDANT_BULB;
    let neck = socket_top - 4.0;
    let mut glass: Vec<(f32, f32)> = vec![(0.0, neck), (1.2, neck), (1.2, neck - 1.0)];
    glass.extend((0..=16).map(|i| {
        let a = std::f32::consts::FRAC_PI_2 * 0.75 - std::f32::consts::PI * 0.875 * i as f32 / 16.0;
        (r * a.cos().max(0.0), middle + r * a.sin())
    }));
    glass.push((0.0, middle - r));
    lathe(at, "PendantBulb", &glass, cord, &bulb_glass, out);
    let filament = glow.filament();
    for k in 0..4 {
        let a = std::f64::consts::FRAC_PI_2 * f64::from(k) + 0.4;
        let (x, z) = (a.cos(), a.sin());
        let down = f64::from(cord);
        let wire = [
            DVec3::new(0.15 * x, f64::from(neck) - 1.4 - down, 0.15 * z),
            DVec3::new(1.2 * x, f64::from(middle) + 1.2 - down, 1.2 * z),
            DVec3::new(1.2 * x, f64::from(middle) - 1.4 - down, 1.2 * z),
        ];
        if let Some(body) = bar(0.22, &wire) {
            out.extend(at.solid("PendantFilament", body, DQuat::IDENTITY, &filament));
        }
    }
}
