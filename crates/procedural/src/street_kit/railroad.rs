//! A road's railroad crossing at its real size: the track through a
//! crossing of concrete panels with rubber flangeways and asphalt ramps
//! up to it, the flashing-light signal with its crossbuck, bell and gate
//! (raised, or lowered with its lamps lit), and the relay bungalow
//! beside the line. In the kit's own space (Y up, origin at the middle of
//! the foot on the ground). The track runs along X; the road crosses it
//! along Z, its traffic coming from -Z toward a signal's lamps.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec3, Vec3};

use super::shapes::{self, bar, bevel_box, lathe, mbox, surface, tube};
use super::stencil::{letters, text_length};
use super::{Fixture, Part, m, put};

/// Rail steel, its running face bright where wheels polish it.
const RAIL: Color3 = Color3::new(0.36, 0.3, 0.26);
const RAIL_HEAD: Color3 = Color3::new(0.62, 0.62, 0.6);
/// Weathered timber ties, brown where the creosote has faded, and the
/// tie plates and spikes on them.
const TIE: Color3 = Color3::new(0.42, 0.3, 0.2);
const PLATE: Color3 = Color3::new(0.3, 0.27, 0.24);
/// Light crushed granite ballast, and the odd stone a shade darker.
const BALLAST: Color3 = Color3::new(0.64, 0.62, 0.58);
const STONES: Color3 = Color3::new(0.52, 0.5, 0.47);
/// Precast crossing panels, dark with traffic, and their rubber.
const PANEL: Color3 = Color3::new(0.38, 0.38, 0.37);
const RUBBER: Color3 = Color3::new(0.06, 0.06, 0.06);
const ASPHALT: Color3 = Color3::new(0.36, 0.36, 0.35);
/// The signal's aluminium, its black backgrounds, red lenses dark and
/// lit, and the crossbuck's white and black.
const ALUMINIUM: Color3 = Color3::new(0.7, 0.71, 0.72);
const BLACK: Color3 = Color3::new(0.03, 0.03, 0.03);
const LENS_DARK: Color3 = Color3::new(0.35, 0.04, 0.03);
pub(crate) const LENS_LIT: Color3 = Color3::new(1.0, 0.08, 0.04);
const WHITE: Color3 = Color3::new(0.92, 0.92, 0.9);
const GATE_RED: Color3 = Color3::new(0.78, 0.08, 0.06);
const CONCRETE: Color3 = Color3::new(0.66, 0.65, 0.62);
/// The bungalow's galvanized siding and its door (Plastic: Metal reads
/// as polished steel).
const SIDING: Color3 = Color3::new(0.68, 0.69, 0.67);
const DOOR: Color3 = Color3::new(0.6, 0.61, 0.6);

fn fixture(parts: Vec<Part>) -> Fixture {
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A point given in metres, in units.
fn at(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z) / 0.35
}

/// Standard gauge between the rails' inner faces, and a 115 lb rail's
/// head, web and foot (metres).
const GAUGE: f64 = 1.435;
const HEAD: f64 = 0.074;
const RAIL_TALL: f64 = 0.168;
/// The rails' top above the foot of the piece: ballast, ties and plates
/// under them.
const TIE_TOP: f64 = 0.03;
const PLATE_THICK: f64 = 0.016;
const RAIL_TOP: f64 = TIE_TOP + PLATE_THICK + RAIL_TALL;

/// One rail centred on z, `length` long along X: its foot, web and head.
fn rail(z: f64, length: f64, steel: &mut Body, heads: &mut Body) {
    let (x0, x1) = (-length / 2.0, length / 2.0);
    let y0 = TIE_TOP + PLATE_THICK;
    shapes::add(
        steel,
        mbox(
            [x0, y0, z - 0.073],
            [x1, y0 + 0.02, z + 0.073],
            0.004,
            false,
        ),
    );
    shapes::add(
        steel,
        mbox(
            [x0, y0 + 0.02, z - 0.009],
            [x1, y0 + 0.12, z + 0.009],
            0.0,
            false,
        ),
    );
    shapes::add(
        steel,
        mbox(
            [x0, y0 + 0.12, z - HEAD / 2.0],
            [x1, RAIL_TOP - 0.006, z + HEAD / 2.0],
            0.006,
            false,
        ),
    );
    shapes::add(
        heads,
        mbox(
            [x0, RAIL_TOP - 0.006, z - HEAD / 2.0 + 0.008],
            [x1, RAIL_TOP, z + HEAD / 2.0 - 0.008],
            0.003,
            false,
        ),
    );
}

/// A grade crossing for a two-lane road: track 10.3 m along X on wood
/// ties in loose ballast spreading past their ends, three 2.44 m spans of concrete panels between and
/// beside the rails, level with their heads, with rubber flangeways, and
/// asphalt ramps 1.8 m long up to it from each side of the road.
pub fn rail_crossing() -> Fixture {
    let mut parts = Vec::new();
    let (span, panels) = (2.44, 3);
    let road = span * panels as f64;
    let length = road + 3.0;
    let rails = GAUGE / 2.0 + HEAD / 2.0;
    // Ballast: loose crushed stone filling between the ties to just under
    // their tops, spreading past their ends in a shoulder that slopes
    // into the ground with a soft, ragged edge, lumpy all over, and
    // stones strewn along that edge.
    let (crib, shoulder) = (1.35, 0.55);
    let reach = |x: f64| {
        crib + shoulder
            + 0.16 * (1.7 * x + 0.4).sin()
            + 0.09 * (4.3 * x + 1.0).sin()
            + 0.05 * (9.1 * x + 2.0).sin()
    };
    let lumps = |x: f64, z: f64| {
        0.007 * (7.1 * x + 3.3 * z).sin()
            + 0.005 * (13.7 * z - 5.9 * x).sin()
            + 0.004 * (23.0 * x + 17.0 * z).sin()
    };
    let bed_top = TIE_TOP - 0.012;
    let ballast = surface(18, 60, |u, v| {
        let x = (v - 0.5) * length;
        let edge = reach(x);
        let z = (u - 0.5) * 2.0 * edge;
        // Flat between the ties' ends, then easing down to the ground.
        let out = ((z.abs() - crib) / (edge - crib)).clamp(0.0, 1.0);
        let fall = 1.0 - out * out * (3.0 - 2.0 * out);
        let y = -0.012 + (bed_top + 0.012) * fall + lumps(x, z) * (0.4 + 0.6 * fall);
        at(x, y, z)
    });
    let mut stones = Body::default();
    for k in 0..60 {
        // Spots along both edges from a fixed sequence, so every bed is
        // the same.
        let t = (k as f64 * 0.618_034).fract();
        let x = (t - 0.5) * (length - 0.4);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let past = ((k as f64 * 0.414_214).fract() - 0.35) * 0.4;
        let z = side * (reach(x) + past);
        let size = 0.025 + 0.03 * (k as f64 * 0.302_776).fract();
        let sides = 5 + k % 3;
        shapes::add(
            &mut stones,
            lathe(
                at(x, -0.01, z),
                DVec3::Y,
                &[
                    (0.0, m(size)),
                    (m(size * 0.6), m(size * 0.8)),
                    (m(size), m(0.0)),
                ],
                sides,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("CrossingBallast", ballast, Material::Granite, BALLAST),
    );
    put(
        &mut parts,
        Part::new("CrossingBallastStones", stones, Material::Granite, STONES),
    );
    // Ties every 0.495 m under the whole length.
    let mut ties = Body::default();
    let mut plates = Body::default();
    let mut tie_x = -length / 2.0 + 0.2;
    while tie_x < length / 2.0 - 0.1 {
        shapes::add(
            &mut ties,
            mbox(
                [tie_x - 0.115, TIE_TOP - 0.178, -1.295],
                [tie_x + 0.115, TIE_TOP, 1.295],
                0.01,
                false,
            ),
        );
        for z in [-rails, rails] {
            shapes::add(
                &mut plates,
                mbox(
                    [tie_x - 0.09, TIE_TOP, z - 0.18],
                    [tie_x + 0.09, TIE_TOP + PLATE_THICK, z + 0.18],
                    0.003,
                    false,
                ),
            );
            // Spikes either side of the rail's foot.
            for side in [-1.0, 1.0] {
                shapes::add(
                    &mut plates,
                    mbox(
                        [tie_x - 0.04, TIE_TOP + PLATE_THICK, z + side * 0.1 - 0.008],
                        [
                            tie_x - 0.02,
                            TIE_TOP + PLATE_THICK + 0.012,
                            z + side * 0.1 + 0.008,
                        ],
                        0.0,
                        false,
                    ),
                );
            }
        }
        tie_x += 0.495;
    }
    let mut steel = Body::default();
    let mut heads = Body::default();
    for z in [-rails, rails] {
        rail(z, length, &mut steel, &mut heads);
    }
    // The rails' own collision: a box each.
    for z in [-rails, rails] {
        steel.pieces.extend(
            mbox(
                [-length / 2.0, TIE_TOP, z - 0.073],
                [length / 2.0, RAIL_TOP, z + 0.073],
                0.0,
                true,
            )
            .pieces,
        );
    }
    // Panels: one between the rails, one outside each, per span; their
    // tops level with the rail heads, on the ties.
    let flange = 0.065;
    let inner = GAUGE / 2.0 - flange;
    let outer0 = rails + HEAD / 2.0 + 0.02;
    let outer1 = outer0 + 0.8;
    let mut slabs = Body::default();
    let mut rubber = Body::default();
    let mut pins = Body::default();
    for k in 0..panels {
        let x0 = -road / 2.0 + span * k as f64 + 0.006;
        let x1 = x0 + span - 0.012;
        for (z0, z1) in [(-inner, inner), (outer0, outer1), (-outer1, -outer0)] {
            shapes::add(
                &mut slabs,
                mbox(
                    [x0, TIE_TOP + PLATE_THICK, z0],
                    [x1, RAIL_TOP, z1],
                    0.012,
                    true,
                ),
            );
            // Two lifting inserts in each.
            for x in [x0 + span * 0.3, x1 - span * 0.3] {
                shapes::add(
                    &mut pins,
                    lathe(
                        at(x, RAIL_TOP - 0.001, (z0 + z1) / 2.0),
                        DVec3::Y,
                        &[(0.0, m(0.03)), (m(0.0015), m(0.03))],
                        10,
                        false,
                    ),
                );
            }
        }
        // Rubber filling the flangeways but for the wheel flanges' slot,
        // and a strip outside each rail.
        for z in [-rails, rails] {
            let s = z.signum();
            let (g0, g1) = (z - s * (HEAD / 2.0 + flange), z - s * (HEAD / 2.0 + 0.05));
            shapes::add(
                &mut rubber,
                mbox(
                    [x0, RAIL_TOP - 0.06, g0.min(g1)],
                    [x1, RAIL_TOP - 0.045, g0.max(g1)],
                    0.0,
                    false,
                ),
            );
            let (o0, o1) = (z + s * (HEAD / 2.0), z + s * (HEAD / 2.0 + 0.02));
            shapes::add(
                &mut rubber,
                mbox(
                    [x0, RAIL_TOP - 0.03, o0.min(o1)],
                    [x1, RAIL_TOP - 0.002, o0.max(o1)],
                    0.0,
                    false,
                ),
            );
        }
    }
    // Asphalt ramps from the ground up to the panels on each side.
    let ramp = 1.8;
    let mut asphalt = Body::default();
    for side in [-1.0, 1.0] {
        let rise = |t: f64| RAIL_TOP * t * t * (3.0 - 2.0 * t);
        let mut sheet = surface(10, 1, |u, v| {
            // u from the panels out to the ramp's foot.
            let z = side * (outer1 + ramp * u);
            let x = (v - 0.5) * road * side;
            at(x, rise(1.0 - u) - 0.004, z)
        });
        let steps = 6;
        for k in 0..steps {
            let (t0, t1) = (k as f64 / steps as f64, (k + 1) as f64 / steps as f64);
            let (z0, z1) = (side * (outer1 + ramp * t0), side * (outer1 + ramp * t1));
            let (h0, h1) = (rise(1.0 - t0), rise(1.0 - t1));
            let corners = [
                (-road / 2.0, 0.0, z0),
                (road / 2.0, 0.0, z0),
                (-road / 2.0, 0.0, z1),
                (road / 2.0, 0.0, z1),
                (-road / 2.0, h0, z0),
                (road / 2.0, h0, z0),
                (-road / 2.0, h1, z1),
                (road / 2.0, h1, z1),
            ]
            .map(|(x, y, z)| {
                let p = at(x, y, z);
                [p.x as f32, p.y as f32, p.z as f32]
            });
            sheet.pieces.push(corners.to_vec());
        }
        shapes::add(&mut asphalt, sheet);
    }
    put(
        &mut parts,
        Part::new("CrossingTies", ties, Material::Wood, TIE),
    );
    put(
        &mut parts,
        Part::new("CrossingTiePlates", plates, Material::Metal, PLATE),
    );
    put(
        &mut parts,
        Part::new("CrossingRails", steel, Material::Metal, RAIL).colliding(),
    );
    put(
        &mut parts,
        Part::new("CrossingRailHeads", heads, Material::Metal, RAIL_HEAD),
    );
    put(
        &mut parts,
        Part::new("CrossingPanels", slabs, Material::Concrete, PANEL).colliding(),
    );
    put(
        &mut parts,
        Part::new("CrossingRubber", rubber, Material::Rubber, RUBBER),
    );
    put(
        &mut parts,
        Part::new("CrossingPanelInserts", pins, Material::Metal, PLATE),
    );
    put(
        &mut parts,
        Part::new("CrossingRamps", asphalt, Material::Concrete, ASPHALT).colliding(),
    );
    fixture(parts)
}

/// A 12-inch flashing lamp centred on `centre`, facing `toward` (±Z):
/// its black background 0.6 m across, the housing, the red lens and a
/// hood over it.
/// A lamp's lens lit: as [`lamp`]'s, 3 mm out in front of it, so it
/// covers the dark one when shown.
fn lit_lens(centre: DVec3, toward: f64, lit: &mut Body) {
    let out = DVec3::Z * toward;
    shapes::add(
        lit,
        lathe(
            (centre + out * 0.115) / 0.35,
            out,
            &[(0.0, m(0.15)), (m(0.012), m(0.14)), (m(0.02), m(0.0))],
            20,
            false,
        ),
    );
}

fn lamp(centre: DVec3, toward: f64, black: &mut Body, lenses: &mut Body) {
    let out = DVec3::Z * toward;
    shapes::add(
        black,
        lathe(
            centre / 0.35,
            out,
            &[(0.0, m(0.3)), (m(0.012), m(0.3))],
            24,
            false,
        ),
    );
    shapes::add(
        black,
        lathe(
            (centre + out * 0.012) / 0.35,
            out,
            &[(0.0, m(0.17)), (m(0.1), m(0.165))],
            20,
            false,
        ),
    );
    shapes::add(
        lenses,
        lathe(
            (centre + out * 0.112) / 0.35,
            out,
            &[(0.0, m(0.15)), (m(0.012), m(0.14)), (m(0.02), m(0.0))],
            20,
            false,
        ),
    );
    // The hood: a half ring round the lens's top, reaching out 0.22 m.
    let steps = 9;
    for k in 0..steps {
        let a = std::f64::consts::PI * (k as f64 + 0.5) / steps as f64;
        let p = centre + DVec3::new(a.cos() * 0.175, a.sin() * 0.175, 0.0);
        shapes::add(
            black,
            bar(
                (p + out * 0.1) / 0.35,
                (p + out * 0.32) / 0.35,
                m(0.065),
                m(0.006),
                DVec3::new(a.cos(), a.sin(), 0.0),
                0.0,
            ),
        );
    }
}

/// Whether a level crossing's crossbuck reads RAILROAD CROSSING (the
/// MUTCD's R15-1); false leaves its blades plain white boards.
const LETTERED_CROSSBUCK: bool = true;

/// The crossbuck's two printed blades, as pieces: RAILROAD, then
/// CROSSING (the stack's plates in turn).
pub const CROSSBUCK_BLADES: [&str; 2] = ["CrossbuckRailroad", "CrossbuckCrossing"];

fn crossbuck_stack() -> crate::signs::faces::Stack {
    use crate::signs::faces;
    faces::stack(&faces::Spec {
        kind: faces::Kind::Crossbuck,
        text: String::new(),
        cross_street: String::new(),
        left: false,
        plaque: faces::Plaque::None,
        plaque_text: String::new(),
        fluorescent: false,
    })
}

fn is_sheeting(finish: &axcenity_assets::ModelMaterial) -> bool {
    finish.base_color_texture.is_some() && finish.name == "RoadSignSheeting"
}

/// Gives a road's crossbuck blades (pieces [`CROSSBUCK_BLADES`] names)
/// their printed sheeting: laid along a road, a street kit part draws in
/// its material and colour only, so without this they were blank white.
/// Leaves every other piece's look alone, and the blades plain without
/// [`LETTERED_CROSSBUCK`].
pub(crate) fn dress(name: &str, look: &mut axcenity_assets::ModelMaterial) {
    let Some(blade) = CROSSBUCK_BLADES.iter().position(|&b| b == name) else {
        return;
    };
    if !LETTERED_CROSSBUCK {
        return;
    }
    let printed = crate::signs::plates_alone(&crossbuck_stack(), 1.0, Vec3::ZERO)
        .into_iter()
        .map(|(finish, _)| finish)
        .filter(is_sheeting)
        .nth(blade);
    if let Some(finish) = printed {
        *look = finish;
    }
}

/// The crossbuck (R15-1): the road signs' own two blades, 48 by 9 inches
/// (1.22 m by 0.23 m) crossed square at `centre` with RAILROAD and
/// CROSSING on retroreflective sheeting facing -Z, their aluminium backs
/// on the mast's front, and the bolt through their middle.
fn crossbuck(centre: DVec3, metal: &mut Body, parts: &mut Vec<Part>) {
    use crate::signs;
    let stack = crossbuck_stack();
    // Both blades cross at the same point below the stack's top.
    let middle = stack.plates.first().map_or(0.0, |plate| plate.at.y);
    let top = centre / 0.35 - DVec3::Y * f64::from(middle * signs::INCH);
    let mut blades = CROSSBUCK_BLADES.into_iter();
    for (finish, body) in signs::plates_alone(&stack, 1.0, top.as_vec3()) {
        let name = match blades.next() {
            Some(blade) if is_sheeting(&finish) => blade,
            _ => "CrossbuckBacks",
        };
        parts.push(Part::finished(name, body, finish));
    }
    // The bolt's head on the front blade and its washer.
    shapes::add(
        metal,
        lathe(
            centre / 0.35 - DVec3::Z * m(0.008),
            -DVec3::Z,
            &[(0.0, m(0.02)), (m(0.006), m(0.018)), (m(0.012), m(0.0))],
            12,
            true,
        ),
    );
}

/// The flashing-light signal: a 114 mm aluminium mast on its foundation,
/// the crossbuck at its top, a bell, two pairs of lamps on a crossarm
/// (one pair to each way along the road), and the gate mechanism with
/// its arm, 5.5 m across the road toward +X, raised or lowered.
fn crossing_signal(down: bool) -> Fixture {
    crossing_signal_reaching(down, 5.5)
}

/// The flashing-light signal, its gate's arm `reach` metres long (from its
/// pivot), raised or `down` across the road with its lamps lit: as a level
/// crossing stands one for the lanes coming in
/// ([`rail_crossings`](crate::rail_crossings)).
pub(crate) fn crossing_signal_reaching(down: bool, reach: f64) -> Fixture {
    let rig = signal_rig(down, reach);
    let mut parts = rig.parts;
    for part in rig.arm {
        put(&mut parts, part);
    }
    fixture(parts)
}

/// A level crossing's flashing-light signal in two: what stands still
/// (`parts`: the mast, its crossbuck, bell and lamps, dark) and its gate's
/// arm (`arm`: its stripes, counterweights and lamps, dark), which turns
/// about `pivot` (units, in the kit's space) round its Z, raised (along
/// +Y) to lowered (along +X); and the lamps lit, laid over the dark ones:
/// the mast's, each pair (`lit`: at -X, at +X, each facing both ways)
/// and the arm's (`arm_lit`: the two that flash in turn, then the steady
/// one at its tip).
pub(crate) struct SignalRig {
    pub parts: Vec<Part>,
    pub arm: Vec<Part>,
    pub lit: [Body; 2],
    pub arm_lit: [Body; 3],
    pub pivot: DVec3,
}

/// The signal of [`crossing_signal_reaching`] as a [`SignalRig`], its arm
/// raised.
pub(crate) fn crossing_signal_rig(reach: f64) -> SignalRig {
    signal_rig(false, reach)
}

fn signal_rig(down: bool, reach: f64) -> SignalRig {
    let mut parts = Vec::new();
    let mut lit = [Body::default(), Body::default()];
    let mut arm_lit = [Body::default(), Body::default(), Body::default()];
    let mut metal = Body::default();
    put(
        &mut parts,
        Part::new(
            "CrossingSignalFoundations",
            mbox([-0.35, -0.6, -0.35], [0.35, 0.15, 0.35], 0.02, true),
            Material::Concrete,
            CONCRETE,
        )
        .colliding(),
    );
    let mast_top = 4.6;
    shapes::add(
        &mut metal,
        lathe(
            at(0.0, 0.15, 0.0),
            DVec3::Y,
            &[
                (0.0, m(0.16)),
                (m(0.08), m(0.15)),
                (m(0.4), m(0.075)),
                (m(0.4), m(0.057)),
                (m(mast_top - 0.15), m(0.057)),
                (m(mast_top - 0.13), m(0.065)),
                (m(mast_top - 0.1), m(0.0)),
            ],
            16,
            true,
        ),
    );
    let mut black = Body::default();
    let mut lenses = Body::default();
    crossbuck(DVec3::new(0.0, 4.05, -0.07), &mut metal, &mut parts);
    // The bell on top.
    shapes::add(
        &mut black,
        lathe(
            at(0.0, mast_top - 0.05, 0.0),
            DVec3::Y,
            &[(0.0, m(0.11)), (m(0.08), m(0.1)), (m(0.16), m(0.0))],
            16,
            false,
        ),
    );
    // The crossarm and its lamps, a pair facing each way along the road.
    let arm_y = 3.0;
    shapes::add(
        &mut metal,
        lathe(
            at(-0.5, arm_y, 0.0),
            DVec3::X,
            &[(0.0, m(0.04)), (m(1.0), m(0.04))],
            12,
            false,
        ),
    );
    for toward in [-1.0, 1.0] {
        for (side, x) in [-0.4, 0.4].into_iter().enumerate() {
            let centre = DVec3::new(x, arm_y, toward * 0.06);
            lamp(centre, toward, &mut black, &mut lenses);
            lit_lens(centre, toward, &mut lit[side]);
        }
    }
    // The gate mechanism on the road side of the mast.
    shapes::add(
        &mut metal,
        mbox([0.06, 0.8, -0.2], [0.42, 1.75, 0.2], 0.03, true),
    );
    shapes::add(
        &mut metal,
        mbox([0.1, 1.75, -0.17], [0.38, 1.8, 0.17], 0.01, false),
    );
    // The arm on its pivot in front of the mechanism, toward -Z; its
    // counterweight arm the other way.
    let pivot = DVec3::new(0.3, 1.2, -0.3);
    shapes::add(
        &mut metal,
        lathe(
            (pivot + DVec3::Z * 0.1) / 0.35,
            -DVec3::Z,
            &[(0.0, m(0.06)), (m(0.12), m(0.06))],
            12,
            false,
        ),
    );
    let along = if down { DVec3::X } else { DVec3::Y };
    let across = if down { DVec3::Y } else { -DVec3::X };
    let mut red = Body::default();
    let mut arm_white = Body::default();
    let stripe = 0.4;
    // Its last stripe ends at the tip, `reach` from the pivot.
    let count = ((reach - 0.1) / stripe).ceil().max(1.0) as usize;
    for k in 0..count {
        let (a, b) = (
            pivot + along * (0.1 + k as f64 * stripe),
            pivot + along * (0.1 + (k + 1) as f64 * stripe).min(reach),
        );
        let taper = 1.0 - 0.4 * k as f64 / count as f64;
        let body = bar(
            a / 0.35,
            b / 0.35,
            m(0.07),
            m(0.12 * taper),
            across,
            m(0.006),
        );
        if k % 2 == 0 {
            shapes::add(&mut red, body);
        } else {
            shapes::add(&mut arm_white, body);
        }
    }
    let mut weights = Body::default();
    shapes::add(
        &mut weights,
        bar(
            pivot / 0.35,
            (pivot - along * 0.85) / 0.35,
            m(0.05),
            m(0.08),
            across,
            0.0,
        ),
    );
    for k in 0..3 {
        let c = pivot - along * (0.55 + k as f64 * 0.1);
        shapes::add(
            &mut weights,
            bar(
                (c - along * 0.04) / 0.35,
                (c + along * 0.04) / 0.35,
                m(0.12),
                m(0.3),
                across,
                m(0.01),
            ),
        );
    }
    // Three lamps along the arm's top, the one at its tip steady.
    let mut arm_lenses = Body::default();
    let mut arm_black = Body::default();
    for (k, t) in [1.6, 3.6, reach - 0.15].into_iter().enumerate() {
        let c = pivot + along * t + across * 0.08;
        shapes::add(
            &mut arm_black,
            lathe(
                c / 0.35,
                -DVec3::Z,
                &[(0.0, m(0.06)), (m(0.08), m(0.06))],
                12,
                false,
            ),
        );
        shapes::add(
            &mut arm_lenses,
            lathe(
                (c - DVec3::Z * 0.08) / 0.35,
                -DVec3::Z,
                &[(0.0, m(0.05)), (m(0.01), m(0.0))],
                12,
                false,
            ),
        );
        shapes::add(
            &mut arm_lit[k],
            lathe(
                (c - DVec3::Z * 0.083) / 0.35,
                -DVec3::Z,
                &[(0.0, m(0.05)), (m(0.01), m(0.0))],
                12,
                false,
            ),
        );
    }
    let lens = |body: Body| {
        if down {
            Part::new("CrossingLampsLit", body, Material::Neon, LENS_LIT)
        } else {
            Part::new("CrossingLamps", body, Material::SmoothPlastic, LENS_DARK)
        }
    };
    put(
        &mut parts,
        Part::new("CrossingSignals", metal, Material::Plastic, ALUMINIUM).colliding(),
    );
    put(
        &mut parts,
        Part::new("CrossingSignalBlack", black, Material::Plastic, BLACK),
    );
    put(&mut parts, lens(lenses));
    let mut arm = Vec::new();
    put(
        &mut arm,
        Part::new("CrossingGateLampBacks", arm_black, Material::Plastic, BLACK),
    );
    let arm_lens = if down {
        Part::new("CrossingGateLampsLit", arm_lenses, Material::Neon, LENS_LIT)
    } else {
        Part::new(
            "CrossingGateLamps",
            arm_lenses,
            Material::SmoothPlastic,
            LENS_DARK,
        )
    };
    put(&mut arm, arm_lens);
    put(
        &mut arm,
        Part::new("CrossingGateRed", red, Material::Plastic, GATE_RED),
    );
    put(
        &mut arm,
        Part::new("CrossingGateWhite", arm_white, Material::Plastic, WHITE),
    );
    put(
        &mut arm,
        Part::new(
            "CrossingGateWeights",
            weights,
            Material::Metal,
            Color3::new(0.3, 0.3, 0.3),
        ),
    );
    SignalRig {
        parts,
        arm,
        lit,
        arm_lit,
        pivot: pivot / 0.35,
    }
}

/// The flashing-light signal with its gate raised and its lamps dark.
pub fn crossing_signal_gate_up() -> Fixture {
    crossing_signal(false)
}

/// The flashing-light signal with its gate down across the road and its
/// lamps lit, as when a train comes.
pub fn crossing_signal_gate_down() -> Fixture {
    crossing_signal(true)
}

/// A relay bungalow, the steel house by the line for the crossing's
/// relays and batteries: 2.44 by 1.83 m and 2.5 m tall on its concrete
/// pad, ribbed galvanized siding, a door with its hasp toward -Z, an air
/// conditioner on the +X side, its roof sloping back, and conduits down
/// into the ground.
pub fn relay_bungalow() -> Fixture {
    let mut parts = Vec::new();
    let (w, d, tall) = (2.44, 1.83, 2.5);
    put(
        &mut parts,
        Part::new(
            "BungalowPads",
            mbox(
                [-w / 2.0 - 0.25, -0.15, -d / 2.0 - 0.3],
                [w / 2.0 + 0.25, 0.1, d / 2.0 + 0.25],
                0.01,
                true,
            ),
            Material::Concrete,
            CONCRETE,
        )
        .colliding(),
    );
    let y0 = 0.1;
    let mut walls = Body::default();
    shapes::add(
        &mut walls,
        mbox(
            [-w / 2.0, y0, -d / 2.0],
            [w / 2.0, tall, d / 2.0],
            0.01,
            true,
        ),
    );
    // Ribs every 0.15 m up every wall.
    let mut ribs = Body::default();
    let rib = |ribs: &mut Body, a: DVec3, b: DVec3, out: DVec3| {
        shapes::add(ribs, bar(a / 0.35, b / 0.35, m(0.03), m(0.012), out, 0.0));
    };
    let mut x = -w / 2.0 + 0.1;
    while x < w / 2.0 - 0.05 {
        for z in [-d / 2.0 - 0.006, d / 2.0 + 0.006] {
            if z < 0.0 && x.abs() < 0.55 {
                // The door is flat.
            } else {
                rib(
                    &mut ribs,
                    DVec3::new(x, y0, z),
                    DVec3::new(x, tall - 0.05, z),
                    DVec3::Z * z.signum(),
                );
            }
        }
        x += 0.15;
    }
    let mut z = -d / 2.0 + 0.1;
    while z < d / 2.0 - 0.05 {
        for x in [-w / 2.0 - 0.006, w / 2.0 + 0.006] {
            rib(
                &mut ribs,
                DVec3::new(x, y0, z),
                DVec3::new(x, tall - 0.05, z),
                DVec3::X * x.signum(),
            );
        }
        z += 0.15;
    }
    // The roof: a flat slab sloping to the back with a drip edge.
    let tilt = (0.06f64).atan2(d);
    let up = DVec3::new(0.0, tilt.cos(), tilt.sin());
    let back = DVec3::new(0.0, -tilt.sin(), tilt.cos());
    shapes::add(
        &mut walls,
        bevel_box(
            at(0.0, tall + 0.05, 0.0),
            [DVec3::X, up, back],
            [m(w / 2.0 + 0.08), m(0.04), m(d / 2.0 + 0.1)],
            m(0.008),
            true,
        ),
    );
    let mut door = Body::default();
    let z_front = -d / 2.0;
    shapes::add(
        &mut door,
        mbox(
            [-0.46, y0 + 0.05, z_front - 0.012],
            [0.46, 2.15, z_front],
            0.006,
            false,
        ),
    );
    let mut hardware = Body::default();
    for y in [0.5, 1.2, 1.9] {
        shapes::add(
            &mut hardware,
            lathe(
                at(-0.47, y - 0.06, z_front - 0.02),
                DVec3::Y,
                &[(0.0, m(0.015)), (m(0.12), m(0.015))],
                8,
                false,
            ),
        );
    }
    shapes::add(
        &mut hardware,
        mbox(
            [0.32, 1.0, z_front - 0.035],
            [0.36, 1.2, z_front - 0.012],
            0.005,
            false,
        ),
    );
    shapes::add(
        &mut hardware,
        mbox(
            [0.25, 1.28, z_front - 0.03],
            [0.4, 1.33, z_front - 0.012],
            0.004,
            false,
        ),
    );
    // The air conditioner on the +X side.
    let xs = w / 2.0;
    shapes::add(
        &mut door,
        mbox([xs, 1.2, -0.35], [xs + 0.42, 1.75, 0.35], 0.015, true),
    );
    let mut grille = Body::default();
    for k in 0..9 {
        let y = 1.26 + k as f64 * 0.05;
        shapes::add(
            &mut grille,
            mbox(
                [xs + 0.42, y, -0.3],
                [xs + 0.425, y + 0.025, 0.3],
                0.0,
                false,
            ),
        );
    }
    // Conduits from the wall's foot down into the pad.
    for z in [-0.4, 0.0, 0.4] {
        let points = [
            at(-w / 2.0 - 0.06, 0.6, z),
            at(-w / 2.0 - 0.06, 0.2, z),
            at(-w / 2.0 - 0.06, -0.2, z),
        ];
        shapes::add(&mut hardware, tube(&points, m(0.04), 10));
    }
    // Its number, white on black by the door.
    let mut plate = Body::default();
    shapes::add(
        &mut plate,
        mbox(
            [0.6, 1.8, z_front - 0.008],
            [0.9, 1.95, z_front],
            0.0,
            false,
        ),
    );
    let mut number = Body::default();
    let height = 0.09;
    let text = "214";
    let length = text_length(text) * height;
    shapes::add(
        &mut number,
        letters(
            text,
            m(height),
            at(0.75 + length / 2.0, 1.83, z_front - 0.008),
            -DVec3::X,
            DVec3::Y,
            m(0.001),
        ),
    );
    put(
        &mut parts,
        Part::new("Bungalows", walls, Material::Plastic, SIDING).colliding(),
    );
    put(
        &mut parts,
        Part::new("BungalowRibs", ribs, Material::Plastic, SIDING),
    );
    put(
        &mut parts,
        Part::new("BungalowDoors", door, Material::Plastic, DOOR),
    );
    put(
        &mut parts,
        Part::new(
            "BungalowHardware",
            hardware,
            Material::Metal,
            Color3::new(0.4, 0.4, 0.4),
        ),
    );
    put(
        &mut parts,
        Part::new("BungalowGrilles", grille, Material::Plastic, BLACK),
    );
    put(
        &mut parts,
        Part::new("BungalowPlates", plate, Material::Plastic, BLACK),
    );
    put(
        &mut parts,
        Part::new("BungalowNumbers", number, Material::SmoothPlastic, WHITE),
    );
    fixture(parts)
}
