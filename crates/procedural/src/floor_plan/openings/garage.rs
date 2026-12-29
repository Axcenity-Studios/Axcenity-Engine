//! A sectional garage door (`Operation` Sectional; the building list's
//! door and window styles, group 6): a door of hinged horizontal
//! sections that rides up tracks on each side and turns back under the
//! ceiling, as most garage doors do. Each section is a steel panel of its
//! `GarageStyle` (`PlanGarageStyle`: short raised panels, long ones, or
//! flush), and with `GarageWindows` the top section is a row of lights.
//!
//! The door hangs inside the opening, behind the wall's inside face, a
//! little wider and taller than the hole, as a real one covers its jambs
//! and head. Opening it (`Opening::opened`) moves every section the same
//! way along its track: up the side, round a curve over the head and back
//! level, the door's outside face turning up. Each section keeps its own
//! shape and only moves and turns, so the door rig moves its parts as it
//! swings a leaf's, the same parts at every step.

use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use axcenity_mesh_edit::profile::{Body, Edge};
use glam::{Mat3, Quat};

use super::solids::{extruded, joined, mapped, rectangle, solid_box};
use super::*;
use crate::building::Swept;

/// How a sectional garage door's sections look (`GarageStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GarageStyle {
    /// A row of short raised panels on each section, about 2 ft wide.
    #[default]
    ShortPanel,
    /// Long raised panels, about 4 ft wide.
    LongPanel,
    /// Flat sections with a fine groove along each.
    Flush,
}

impl GarageStyle {
    pub const ALL: [GarageStyle; 3] = [
        GarageStyle::ShortPanel,
        GarageStyle::LongPanel,
        GarageStyle::Flush,
    ];

    /// Its name, as `PlanGarageStyle` has it.
    pub fn name(self) -> &'static str {
        match self {
            GarageStyle::ShortPanel => "ShortPanel",
            GarageStyle::LongPanel => "LongPanel",
            GarageStyle::Flush => "Flush",
        }
    }

    /// What the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            GarageStyle::ShortPanel => "Short panels",
            GarageStyle::LongPanel => "Long panels",
            GarageStyle::Flush => "Flush",
        }
    }

    /// What its card's tip says.
    pub fn tip(self) -> &'static str {
        match self {
            GarageStyle::ShortPanel => "A row of short raised panels across each section",
            GarageStyle::LongPanel => "Long raised panels, about twice as wide",
            GarageStyle::Flush => "Flat sections with a fine groove along each",
        }
    }

    pub(crate) fn of(value: Option<&Value>) -> GarageStyle {
        match value {
            Some(Value::EnumItem(item)) => GarageStyle::ALL
                .into_iter()
                .find(|style| style.name() == item.item)
                .unwrap_or_default(),
            _ => GarageStyle::default(),
        }
    }

    /// Units wide each of its panels aims to be, if it has panels.
    fn panel_width(self) -> Option<f32> {
        match self {
            GarageStyle::ShortPanel => Some(1.85),
            GarageStyle::LongPanel => Some(3.7),
            GarageStyle::Flush => None,
        }
    }
}

/// Units thick a section is: about 2 in.
const SECTION: f32 = 0.15;
/// Units tall a section aims to be: about 21 in, so a 7 ft door has four.
const SECTION_HEIGHT: f32 = 1.55;
/// Units the door reaches past the hole on each side and over its head.
const OVERLAP: f32 = 0.12;
/// Units the door stands off the wall's inside face (past its casing).
const STAND_OFF: f32 = 0.03;
/// Units round the tracks' curve over the head (about 15 in).
const CURVE: f32 = 1.1;
/// Units further than its height the door rises when open, so its
/// bottom section is round the curve, clear of the head.
const LIFT_PAST: f32 = 0.5;
/// A raised panel: units it stands proud of the section, the bevel's run
/// in from its edge, and the margins round it (along between panels, up
/// above and below).
const EMBOSS: f32 = 0.03;
const PANEL_BEVEL: f32 = 0.06;
const PANEL_GAP: f32 = 0.22;
const PANEL_MARGIN: f32 = 0.26;
/// Units the joint between sections is set back from their outside, and
/// tall on each.
const JOINT: f32 = 0.025;
/// A flush section's groove: units deep and wide.
const GROOVE: (f32, f32) = (0.012, 0.03);
/// A window light in the top section: its frame's width round the glass
/// and how proud it stands.
const LIGHT_FRAME: f32 = 0.08;
const LIGHT_PROUD: f32 = 0.025;
/// A track is a steel channel the rollers run in: units between its two
/// flanges, how wide each flange is towards the door, and the steel's
/// thickness.
const TRACK: f32 = 0.18;
const FLANGE: f32 = 0.1;
const TRACK_STEEL: f32 = 0.025;
/// Units the tracks' middle line lies in from the sections' outside
/// face: just behind their inside face, where the rollers' stems are.
const TRACK_BEHIND: f32 = SECTION + 0.02;
/// Units between a door's edge and its track's flanges.
const TRACK_GAP: f32 = 0.02;
/// A roller: its wheel's radius and width, and its stem's radius.
const ROLLER: f32 = 0.055;
const ROLLER_WIDE: f32 = 0.035;
const STEM: f32 = 0.012;
/// A hinge between two sections, on their inside: units along the
/// joint, across it (up the door) and thick; an end hinge (which holds a
/// roller's stem) is `END_HINGE` along, and a door has a middle hinge for
/// about every `HINGE_EVERY` units of its width.
const HINGE: (f32, f32, f32) = (0.2, 0.32, 0.02);
const END_HINGE: f32 = 0.12;
const HINGE_EVERY: f32 = 2.6;
/// The strips the level tracks hang from the ceiling by: units along the
/// wall and across.
const HANGER: (f32, f32) = (0.025, 0.1);
/// The cable drums at the spring shaft's ends: their radius and width;
/// the lift cables' thickness.
const DRUM: f32 = 0.15;
const DRUM_WIDE: f32 = 0.1;
const CABLE: f32 = 0.012;
/// Units out from the wall's inside face the lift cables run.
const CABLE_FROM_WALL: f32 = 0.04;
/// The torsion spring's wire: its radius, and units along the shaft
/// each turn of its coil takes.
const COIL_WIRE: f32 = 0.022;
const COIL_PITCH: f32 = 0.05;
/// Pieces the tracks' curve is made of.
const CURVE_STEPS: usize = 8;
/// Units the horizontal tracks run back past the door's own height.
const TRACK_PAST: f32 = 0.8;
/// The torsion shaft over the door: its radius, and its spring's coil's.
const TUBE: f32 = 0.045;
const SPRING: f32 = 0.09;
/// Units from the tube's middle to its bearing plates' top and foot.
const PLATE: f32 = 0.14;
/// The bottom seal: units tall and its lift handle's size.
const SEAL: f32 = 0.05;
const LIFT_HANDLE: (f32, f32, f32) = (0.5, 0.12, 0.06);

/// Where a sectional door is: its wall frame and the hole's span along
/// it, its foot and head, and how far open it is.
pub(super) struct Sectional<'a> {
    pub on_wall: &'a Frame,
    pub inner: (f32, f32),
    /// Where its seal rests (on the threshold), and its head.
    pub bottom: f32,
    pub head: f32,
    /// The wall's inside face (past its casing), across it, and the
    /// ceiling's height, which the tracks keep under.
    pub face: f32,
    pub ceiling: f32,
    pub style: GarageStyle,
    pub windows: bool,
    pub look: &'a Look,
    pub glass: &'a Look,
    pub opened: f32,
}

/// A point on the door's track: up the wall and across it (towards the
/// inside), and the way the track runs there, as (up, across).
struct OnTrack {
    up: f32,
    across: f32,
    along: Vec2,
}

impl Sectional<'_> {
    /// Its sections' span along the wall, and their foot and top.
    fn span(&self) -> ((f32, f32), (f32, f32)) {
        (
            (self.inner.0 - OVERLAP, self.inner.1 + OVERLAP),
            (self.bottom + SEAL, self.head + OVERLAP),
        )
    }

    /// Where the door's outside face is across the wall.
    fn front(&self) -> f32 {
        self.face + STAND_OFF
    }

    /// Units round the tracks' curve: `CURVE`, or less where the
    /// ceiling is low over the door.
    fn curve(&self) -> f32 {
        let (_, (_, top)) = self.span();
        CURVE.min(self.ceiling - top - TRACK_STEEL * 2.0).max(0.3)
    }

    /// The point `s` along the track from the door's foot.
    fn track(&self, s: f32) -> OnTrack {
        let (_, (foot, top)) = self.span();
        let (rise, curve) = (top - foot, self.curve());
        let front = self.front();
        if s <= rise {
            return OnTrack {
                up: foot + s,
                across: front,
                along: Vec2::new(1.0, 0.0),
            };
        }
        let round = curve * FRAC_PI_2;
        let past = s - rise;
        if past <= round {
            let a = past / curve;
            return OnTrack {
                up: top + curve * a.sin(),
                across: front + curve * (1.0 - a.cos()),
                along: Vec2::new(a.cos(), a.sin()),
            };
        }
        OnTrack {
            up: top + curve,
            across: front + curve + (past - round),
            along: Vec2::new(0.0, 1.0),
        }
    }

    /// The world direction `up` and `across` the wall.
    fn direction(&self, up: f32, across: f32) -> Vec3 {
        let n = self.on_wall.z * across;
        Vec3::new(n.x, up, n.y)
    }

    /// The world point `along` the wall, `up` and `across` it.
    fn point(&self, along: f32, up: f32, across: f32) -> Vec3 {
        let p = self.on_wall.origin + self.on_wall.x * along + self.on_wall.z * across;
        Vec3::new(p.x, up, p.y)
    }

    /// The wall's direction in the world.
    fn along(&self) -> Vec3 {
        Vec3::new(self.on_wall.x.x, 0.0, self.on_wall.x.y)
    }

    /// A turn whose X runs along the wall and whose Y is `up` (square to
    /// it); its Z is X crossed with Y.
    fn turned(&self, up: Vec3) -> Quat {
        let x = self.along();
        Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)))
    }

    /// How many sections, and each one's height.
    fn sections(&self) -> (usize, f32) {
        let (_, (foot, top)) = self.span();
        let count = ((top - foot) / SECTION_HEIGHT).round().clamp(3.0, 8.0) as usize;
        (count, (top - foot) / count as f32)
    }

    /// The door's blocks: its sections (each one solid, the top one's
    /// lights glass boxes in it), its bottom seal and lift handle, then
    /// its tracks and torsion spring, which stay put. The same blocks
    /// however far open it is.
    pub(super) fn blocks(&self, out: &mut Vec<Block>) {
        let ((left, right), (foot, top)) = self.span();
        let width = right - left;
        let (count, tall) = self.sections();
        let travel = (top - foot + LIFT_PAST) * self.opened.clamp(0.0, 1.0);
        let middle = (left + right) / 2.0;
        // Which way the sections' Z points: inside (1) or out (-1). Their
        // solids are made with their outside towards -Z, so mirrored when
        // Z points out.
        let inside = self
            .along()
            .cross(Vec3::Y)
            .dot(self.direction(0.0, 1.0))
            .signum();
        let solid = |lit| {
            solid_look(
                section_body(width, tall, self.style, lit, inside),
                self.look,
            )
        };
        let plain = solid(false);
        let lit = self.windows.then(|| solid(true));
        let rubber = part(Material::Rubber, Color3::new(0.07, 0.07, 0.07), 0.0);
        let handle = part(Material::Metal, Color3::new(0.25, 0.25, 0.27), 0.0);
        for i in 0..count {
            let s = travel + tall * i as f32;
            let (a, b) = (self.track(s), self.track(s + tall));
            let up = self
                .direction(b.up - a.up, b.across - a.across)
                .normalize_or(Vec3::Y);
            let rotation = self.turned(up);
            // Its middle: halfway along its stretch of track, and half its
            // thickness in from its outside face, towards the curve's
            // middle.
            let thick = self
                .direction(-a.along.y - b.along.y, a.along.x + b.along.x)
                .normalize_or(self.direction(0.0, 1.0));
            let at = (self.point(middle, a.up, a.across) + self.point(middle, b.up, b.across))
                / 2.0
                + thick * (SECTION / 2.0);
            let top_section = i + 1 == count;
            match (&lit, top_section) {
                (Some(lit), true) => {
                    out.push(solid_block("Leaf", lit, at, rotation));
                    for (x0, x1, y0, y1) in lights(width, tall, self.style) {
                        let local = Vec3::new((x0 + x1 - width) / 2.0, (y0 + y1 - tall) / 2.0, 0.0);
                        out.push(Block {
                            name: "Glass",
                            center: at + rotation * local,
                            rotation,
                            size: Vec3::new(x1 - x0, y1 - y0, GLASS),
                            look: self.glass.clone(),
                        });
                    }
                }
                _ => out.push(solid_block("Leaf", &plain, at, rotation)),
            }
            // Under the bottom section, its rubber seal; on its outside, a
            // lift handle.
            if i == 0 {
                out.push(Block {
                    name: "Seal",
                    center: at + rotation * Vec3::new(0.0, -(tall + SEAL) / 2.0, 0.0),
                    rotation,
                    size: Vec3::new(width, SEAL, SECTION * 0.8),
                    look: rubber.clone(),
                });
                let (w, h, d) = LIFT_HANDLE;
                let out_by = -inside * (SECTION / 2.0 + d / 2.0);
                out.push(Block {
                    name: "Handle",
                    center: at + rotation * Vec3::new(0.0, -tall * 0.2, out_by),
                    rotation,
                    size: Vec3::new(w, h, d),
                    look: handle.clone(),
                });
            }
        }
        self.riding(travel, (count, tall), out);
        self.hardware((left, right), (foot, top), out);
    }

    /// The way into the door from `on`, square to its track, as a world
    /// direction (towards the curve's middle).
    fn inward(&self, on: &OnTrack) -> Vec3 {
        self.direction(-on.along.y, on.along.x)
    }

    /// The world point `along` the wall on the tracks' middle line at
    /// `s` along them, and the track's direction there.
    fn on_line(&self, along: f32, s: f32) -> (Vec3, Vec3) {
        let on = self.track(s);
        (
            self.point(along, on.up, on.across) + self.inward(&on) * TRACK_BEHIND,
            self.direction(on.along.x, on.along.y),
        )
    }

    /// Each side's track channel along the wall, from the door's edge out:
    /// its flanges' span and its web's middle, left then right.
    fn channels(&self) -> [((f32, f32), f32); 2] {
        let ((left, right), _) = self.span();
        let web = FLANGE - TRACK_STEEL / 2.0;
        [
            (
                (left - TRACK_GAP - FLANGE, left - TRACK_GAP),
                left - TRACK_GAP - web,
            ),
            (
                (right + TRACK_GAP, right + TRACK_GAP + FLANGE),
                right + TRACK_GAP + web,
            ),
        ]
    }

    /// What rides with the sections: a hinge on their inside across each
    /// joint (at each end one that holds a roller's stem, and middle ones
    /// between), a bracket at each end of the bottom and top edges, a
    /// roller on a stem in each side's track at every joint and edge, and
    /// the lift cables from the drums down to the bottom brackets.
    fn riding(&self, travel: f32, (count, tall): (usize, f32), out: &mut Vec<Block>) {
        let ((left, right), _) = self.span();
        let width = right - left;
        let steel = part(Material::Metal, Color3::new(0.62, 0.63, 0.64), 0.0);
        let nylon = part(Material::SmoothPlastic, Color3::new(0.9, 0.9, 0.86), 0.0);
        let cable = part(Material::Metal, Color3::new(0.42, 0.42, 0.43), 0.0);
        let (hinge_wide, hinge_tall, hinge_thick) = HINGE;
        let middles = (width / HINGE_EVERY).floor().max(1.0) as usize;
        let wheel = round_solid(ROLLER_WIDE, ROLLER, &nylon);
        let channels = self.channels();
        // A stem from the wheel, between the flanges, to the end hinge.
        let stem_length = FLANGE - TRACK_STEEL + TRACK_GAP + END_HINGE * 0.6;
        let stem = round_solid(stem_length, STEM, &steel);
        let along_turn = turn(self.on_wall.x);
        for j in 0..=count {
            let s = travel + tall * j as f32;
            let on = self.track(s);
            let rotation = self.turned(self.direction(on.along.x, on.along.y));
            let inward = self.inward(&on);
            let on_face = |along: f32, thick: f32| {
                self.point(along, on.up, on.across) + inward * (SECTION + thick / 2.0)
            };
            // Over a joint, or (at the bottom and top edges) up or down
            // from it onto the one section there.
            let (edge, tall_here) = match j {
                0 => (hinge_tall / 2.0, hinge_tall),
                j if j == count => (-hinge_tall / 2.0, hinge_tall),
                _ => (0.0, hinge_tall),
            };
            let up = rotation * Vec3::Y * edge;
            for at in [left + END_HINGE / 2.0, right - END_HINGE / 2.0] {
                out.push(Block {
                    name: if j == 0 || j == count {
                        "Bracket"
                    } else {
                        "Hinge"
                    },
                    center: on_face(at, hinge_thick * 2.0) + up,
                    rotation,
                    size: Vec3::new(END_HINGE, tall_here, hinge_thick * 2.0),
                    look: steel.clone(),
                });
            }
            if j > 0 && j < count {
                for k in 1..=middles {
                    let at = left + width * k as f32 / (middles + 1) as f32;
                    out.push(Block {
                        name: "Hinge",
                        center: on_face(at, hinge_thick),
                        rotation,
                        size: Vec3::new(hinge_wide, hinge_tall, hinge_thick),
                        look: steel.clone(),
                    });
                }
            }
            for (side, ((outer, inner), _)) in channels.iter().enumerate() {
                // The wheel inside the channel against its web, the stem
                // from it to the door.
                let (wheel_at, stem_at) = if side == 0 {
                    let wheel = outer + TRACK_STEEL + 0.004 + ROLLER_WIDE / 2.0;
                    (
                        wheel,
                        inner + TRACK_GAP + END_HINGE * 0.6 - stem_length / 2.0,
                    )
                } else {
                    let wheel = inner - TRACK_STEEL - 0.004 - ROLLER_WIDE / 2.0;
                    (
                        wheel,
                        outer - TRACK_GAP - END_HINGE * 0.6 + stem_length / 2.0,
                    )
                };
                let (line, _) = self.on_line(wheel_at, s);
                out.push(solid_block("Roller", &wheel, line, along_turn));
                let (line, _) = self.on_line(stem_at, s);
                out.push(solid_block("Roller", &stem, line, along_turn));
            }
        }
        // The lift cables: off each drum's wall side, down in the gap
        // between the door's edge and its track to a pin on the bottom
        // bracket.
        let (shaft_up, _) = self.shaft();
        let foot = self.track(travel + 0.08);
        for along in [left - TRACK_GAP / 2.0, right + TRACK_GAP / 2.0] {
            let top = self.point(along, shaft_up, self.face + CABLE_FROM_WALL);
            let pin = self.point(along, foot.up, foot.across) + self.inward(&foot) * 0.03;
            let run = top - pin;
            out.push(Block {
                name: "Cable",
                center: (top + pin) / 2.0,
                rotation: self.turned(run.normalize_or(Vec3::Y)),
                size: Vec3::new(CABLE, run.length().max(0.01), CABLE),
                look: cable.clone(),
            });
        }
    }

    /// The spring shaft's height and its distance out from the wall.
    fn shaft(&self) -> (f32, f32) {
        let (_, (_, top)) = self.span();
        (
            top + self.curve() - SPRING,
            self.face + CABLE_FROM_WALL + DRUM,
        )
    }

    /// One straight piece of a track's channel, `length` long with its
    /// middle `at` (on the tracks' middle line) running `towards`: its
    /// web on the side away from the door, and a flange each side of the
    /// rollers.
    fn channel(
        &self,
        ((outer, inner), web): ((f32, f32), f32),
        (at, towards): (Vec3, Vec3),
        length: f32,
        look: &Look,
        out: &mut Vec<Block>,
    ) {
        let rotation = self.turned(towards);
        let middle = (outer + inner) / 2.0;
        let x = self.along();
        out.push(Block {
            name: "Track",
            center: at + x * (web - middle),
            rotation,
            size: Vec3::new(TRACK_STEEL, length, TRACK),
            look: look.clone(),
        });
        for side in [-1.0, 1.0] {
            out.push(Block {
                name: "Track",
                center: at + rotation * Vec3::Z * (side * (TRACK - TRACK_STEEL) / 2.0),
                rotation,
                size: Vec3::new(FLANGE, length, TRACK_STEEL),
                look: look.clone(),
            });
        }
    }

    /// The tracks up each side, round the curve and back level (each a
    /// channel the rollers run in), hung from the ceiling at the back by
    /// strips and a crossbar; the torsion spring's shaft over the head on
    /// three bearing plates, its spring's coil and a cable drum at each
    /// end.
    fn hardware(&self, (left, right): (f32, f32), (foot, top): (f32, f32), out: &mut Vec<Block>) {
        let steel = part(Material::Metal, Color3::new(0.62, 0.63, 0.64), 0.0);
        let curve = self.curve();
        let behind = curve - TRACK_BEHIND;
        let level = top + behind;
        let reach = (top - foot) + TRACK_PAST;
        for channel in self.channels() {
            let middle = (channel.0.0 + channel.0.1) / 2.0;
            let front = self.front() + TRACK_BEHIND;
            // Up the jamb from the floor.
            let up = (self.bottom, top);
            self.channel(
                channel,
                (self.point(middle, (up.0 + up.1) / 2.0, front), Vec3::Y),
                up.1 - up.0,
                &steel,
                out,
            );
            // Round the curve, in short straight pieces.
            for k in 0..CURVE_STEPS {
                let angle = |k: usize| FRAC_PI_2 * k as f32 / CURVE_STEPS as f32;
                let on = |a: f32| {
                    (
                        top + behind * a.sin(),
                        self.front() + curve - behind * a.cos(),
                    )
                };
                let ((u0, w0), (u1, w1)) = (on(angle(k)), on(angle(k + 1)));
                let mid = (angle(k) + angle(k + 1)) / 2.0;
                let length = Vec2::new(u1 - u0, w1 - w0).length() + 0.005;
                let at = self.point(middle, (u0 + u1) / 2.0, (w0 + w1) / 2.0);
                let towards = self.direction(mid.cos(), mid.sin()).normalize();
                self.channel(channel, (at, towards), length, &steel, out);
            }
            // Back level under the ceiling.
            let back = self.front() + curve;
            self.channel(
                channel,
                (
                    self.point(middle, level, back + reach / 2.0),
                    self.direction(0.0, 1.0),
                ),
                reach,
                &steel,
                out,
            );
            // Hung from the ceiling at its far end and halfway along.
            let (web, (hanger_wide, hanger_deep)) = (channel.1, HANGER);
            let from = level + TRACK / 2.0;
            let to = self.ceiling.max(from + 0.01);
            for at in [back + reach - 0.15, back + reach / 2.0] {
                out.extend(self.on_wall.block(
                    "Hanger",
                    (web - hanger_wide / 2.0, web + hanger_wide / 2.0),
                    (from, to),
                    (at - hanger_deep / 2.0, at + hanger_deep / 2.0),
                    &steel,
                ));
            }
        }
        // A crossbar under the ceiling joining the far hangers.
        let [(left_channel, _), (right_channel, _)] = self.channels();
        let far = self.front() + curve + reach - 0.15;
        let bar = self.ceiling.max(level + TRACK / 2.0 + 0.06);
        out.extend(self.on_wall.block(
            "Hanger",
            (left_channel.0, right_channel.1),
            (bar - 0.05, bar),
            (far - HANGER.1 / 2.0, far + HANGER.1 / 2.0),
            &steel,
        ));
        // The torsion spring over the head, against the wall: its shaft
        // the door's width and past it to the drums, the spring's coil on
        // it near the middle, clear of the sections as they turn up round
        // the curve.
        let (up, across) = self.shaft();
        let middle = (left + right) / 2.0;
        let dark = part(Material::Metal, Color3::new(0.16, 0.16, 0.17), 0.0);
        let ends = (left_channel.0 - DRUM_WIDE, right_channel.1 + DRUM_WIDE);
        let shaft = round_solid(ends.1 - ends.0, TUBE, &steel);
        let along_turn = turn(self.on_wall.x);
        out.push(solid_block(
            "Spring",
            &shaft,
            self.point((ends.0 + ends.1) / 2.0, up, across),
            along_turn,
        ));
        // Its bearing plates, at its ends and by the spring, on the wall.
        let middle_plate = middle - 0.06;
        for at in [left_channel.0 - 0.02, middle_plate, right_channel.1 + 0.02] {
            out.extend(self.on_wall.block(
                "Spring",
                (at - 0.04, at + 0.04),
                (up - PLATE, up + PLATE),
                (self.face, across + TUBE),
                &steel,
            ));
        }
        // The coil, wound round the shaft from the middle plate out.
        let coil = (middle - 0.92, middle - 0.12);
        out.push(coil_block(self, coil, (up, across), &dark));
        // Its winding cones at each end of it.
        let cone = round_solid(0.05, SPRING + 0.012, &dark);
        for at in [coil.0 - 0.025, coil.1 + 0.025] {
            out.push(solid_block(
                "Spring",
                &cone,
                self.point(at, up, across),
                along_turn,
            ));
        }
        // The cable drums, over the tracks at the shaft's ends.
        let drum = round_solid(DRUM_WIDE, DRUM, &steel);
        for (outer, inner) in [left_channel, right_channel] {
            out.push(solid_block(
                "Drum",
                &drum,
                self.point((outer + inner) / 2.0, up, across),
                along_turn,
            ));
        }
    }
}

/// The lights of a top section `width` by `tall` in `style`: each one's
/// span along it and up it, from its left and its foot, one to each of
/// its panels' places (a short panel's for a flush door), in its middle
/// three fifths.
fn lights(width: f32, tall: f32, style: GarageStyle) -> Vec<(f32, f32, f32, f32)> {
    let aim = style
        .panel_width()
        .or(GarageStyle::ShortPanel.panel_width())
        .unwrap_or(1.85);
    let count = (width / aim).round().max(1.0) as usize;
    columns(width, count)
        .into_iter()
        .map(|(x0, x1)| {
            (
                x0 + LIGHT_FRAME,
                x1 - LIGHT_FRAME,
                tall * 0.2 + LIGHT_FRAME,
                tall * 0.8 - LIGHT_FRAME,
            )
        })
        .collect()
}

/// `count` panels across `width`, `PANEL_GAP` between them and at each
/// end: each one's span from the left edge.
fn columns(width: f32, count: usize) -> Vec<(f32, f32)> {
    let each = (width - PANEL_GAP * (count as f32 + 1.0)) / count as f32;
    (0..count)
        .map(|i| {
            let x0 = PANEL_GAP + (each + PANEL_GAP) * i as f32;
            (x0, x0 + each)
        })
        .collect()
}

/// One section's solid, `width` by `tall`, centred, its outside towards
/// -Z when `inside` is 1 (+Z when -1): a steel slab with its style's
/// panels, or (`lit`) its lights' frames round openings for the glass.
fn section_body(width: f32, tall: f32, style: GarageStyle, lit: bool, inside: f32) -> Body {
    let (x, y) = ((-width / 2.0, width / 2.0), (-tall / 2.0, tall / 2.0));
    let back = (-SECTION / 2.0, SECTION / 2.0);
    let outside = -SECTION / 2.0;
    // A slab `x` by `y` of the section, its edges at the section's top
    // and foot set back from its outside where it meets the next one, so
    // the joint shows as a fine dark line.
    let slab = |x: (f32, f32), y: (f32, f32)| -> Vec<Body> {
        let (foot, head) = (
            if y.0 <= -tall / 2.0 + 1e-4 {
                y.0 + JOINT
            } else {
                y.0
            },
            if y.1 >= tall / 2.0 - 1e-4 {
                y.1 - JOINT
            } else {
                y.1
            },
        );
        let mut slab: Vec<Body> = solid_box(x, (foot, head), back).into_iter().collect();
        let set_back = (back.0 + JOINT, back.1);
        if foot > y.0 {
            slab.extend(solid_box(x, (y.0, foot), set_back));
        }
        if head < y.1 {
            slab.extend(solid_box(x, (head, y.1), set_back));
        }
        slab
    };
    let mut parts: Vec<Body> = Vec::new();
    if lit {
        // Rails over and under the lights, stiles between them, and a
        // frame proud round each light.
        let spans = lights(width, tall, style);
        let (low, high) = (y.0 + spans[0].2, y.0 + spans[0].3);
        parts.extend(slab(x, (y.0, low)));
        parts.extend(slab(x, (high, y.1)));
        let mut at = x.0;
        for &(x0, x1, _, _) in &spans {
            let (x0, x1) = (x.0 + x0, x.0 + x1);
            parts.extend(solid_box((at, x0), (low, high), back));
            at = x1;
            let ring = [
                (
                    (x0 - LIGHT_FRAME, x1 + LIGHT_FRAME),
                    (low - LIGHT_FRAME, low),
                ),
                (
                    (x0 - LIGHT_FRAME, x1 + LIGHT_FRAME),
                    (high, high + LIGHT_FRAME),
                ),
                ((x0 - LIGHT_FRAME, x0), (low, high)),
                ((x1, x1 + LIGHT_FRAME), (low, high)),
            ];
            for (rx, ry) in ring {
                parts.extend(solid_box(rx, ry, (outside - LIGHT_PROUD, outside)));
            }
        }
        parts.extend(solid_box((at, x.1), (low, high), back));
    } else {
        match style.panel_width() {
            Some(aim) => {
                parts.extend(slab(x, y));
                let count = (width / aim).round().max(1.0) as usize;
                let panel_y = (y.0 + PANEL_MARGIN, y.1 - PANEL_MARGIN);
                let taper = f64::from(PANEL_BEVEL / EMBOSS).atan().to_degrees();
                for (x0, x1) in columns(width, count) {
                    let outline = rectangle((x.0 + x0, x.0 + x1), panel_y);
                    parts.extend(extruded(
                        &outline,
                        outside,
                        -1.0,
                        EMBOSS,
                        taper,
                        Edge::Sharp,
                    ));
                }
            }
            None => {
                // Flush: the slab in two, a fine groove between, so its
                // halves read as boards.
                let (depth, wide) = GROOVE;
                let mid = (y.0 + y.1) / 2.0;
                parts.extend(slab(x, (y.0, mid - wide / 2.0)));
                parts.extend(slab(x, (mid + wide / 2.0, y.1)));
                parts.extend(solid_box(
                    x,
                    (mid - wide / 2.0, mid + wide / 2.0),
                    (back.0 + depth, back.1),
                ));
            }
        }
    }
    let body = joined(parts);
    if inside < 0.0 {
        mapped(
            body,
            |p| DVec3::new(p.x, p.y, -p.z),
            |n| DVec3::new(n.x, n.y, -n.z),
            true,
        )
    } else {
        body
    }
}

/// `body` as a shared solid drawn as `look` (a part's look: its
/// material, colour and finish), centred on its bounds, and that centre.
/// Blocks sharing the solid share one model.
fn solid_look(body: Body, look: &Look) -> (Look, Vec3, Vec3) {
    let (material, color, variant) = match look {
        Look::Part {
            material,
            color,
            variant,
            ..
        } => (*material, *color, variant.clone()),
        _ => (Material::Metal, Color3::new(0.9, 0.9, 0.9), None),
    };
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let c = (low + high) / 2.0;
    let c64 = c.as_dvec3();
    let body = mapped(body, |p| p - c64, |n| n, false);
    let look = Look::Swept(Arc::new(Swept {
        body,
        path: Vec::new(),
        closed: false,
        material,
        color,
        variant,
        transparency: 0.0,
        wire: None,
        // Painted or galvanized steel shows its own colour, not a mirror
        // of the room (bare Metal's look made a white door's inside read
        // brick-brown).
        dull: material == Material::Metal,
    }));
    (look, c, (high - low).max(Vec3::splat(0.01)))
}

/// A block of a solid `solid_look` made: its middle `at` the solid's
/// own origin, turned by `rotation`.
fn solid_block(
    name: &'static str,
    (look, c, size): &(Look, Vec3, Vec3),
    at: Vec3,
    rotation: Quat,
) -> Block {
    Block {
        name,
        center: at + rotation * *c,
        rotation,
        size: *size,
        look: look.clone(),
    }
}

/// A round bar `length` long and `radius` across, running along X and
/// centred on its own origin, as a shared solid drawn as `look`.
fn round_solid(length: f32, radius: f32, look: &Look) -> (Look, Vec3, Vec3) {
    let circle: Vec<DVec2> = (0..20)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / 20.0;
            DVec2::new(f64::from(radius) * t.cos(), f64::from(radius) * t.sin())
        })
        .collect();
    let length = f64::from(length);
    // Pushed out along Z, then turned so it runs along X.
    let body = extruded(&circle, 0.0, 1.0, 1.0, 0.0, Edge::Sharp).unwrap_or_default();
    let body = mapped(
        body,
        |p| DVec3::new((p.z - 0.5) * length, p.y, -p.x),
        |n| DVec3::new(n.z, n.y, -n.x),
        false,
    );
    solid_look(body, look)
}

/// The torsion spring's coil: wire wound round the shaft at `(up,
/// across)` over `along`, `COIL_PITCH` a turn.
fn coil_block(door: &Sectional, along: (f32, f32), (up, across): (f32, f32), look: &Look) -> Block {
    let length = f64::from(along.1 - along.0);
    let turns = (length / f64::from(COIL_PITCH)).round().max(1.0);
    let steps = (turns * 12.0) as usize;
    let radius = f64::from(SPRING - COIL_WIRE);
    let path: Vec<DVec3> = (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let a = std::f64::consts::TAU * turns * t;
            DVec3::new((t - 0.5) * length, radius * a.cos(), radius * a.sin())
        })
        .collect();
    let body =
        crate::floor_plan::fixture_shapes::tube(COIL_WIRE, &path, 0.0, false).unwrap_or_default();
    let solid = solid_look(body, look);
    let at = door.point((along.0 + along.1) / 2.0, up, across);
    solid_block("Spring", &solid, at, turn(door.on_wall.x))
}
