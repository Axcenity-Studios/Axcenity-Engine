//! Bay and bow windows (a **PlanBay**, building gap list item 8): a bay
//! pushes out of an outside wall `Offset` along its `Wall`, `Width` wide
//! where it leaves the wall and `Depth` out from the wall's face, with a
//! window in each of its faces and a roof of its own.
//!
//! `Shape` is **Angled** (a front and two sides turned `SideAngle` from
//! the wall, 45° by default), **Box** (square sides) or **Bow** (`Lights`
//! flat faces round a shallow curve). `Base` **Ground** runs its walls
//! down to the ground with the house's foundation and plinth, its floor
//! carrying on the room's; **Brackets** hangs it off the wall at its
//! windows' sill on brackets, a seat board inside and a soffit under it.
//! `Roof` is a **Hip** sloping up to the wall under the house's eaves
//! (`RoofPitch`; the house's roofing, or `RoofCovering` with
//! `MatchHouseRoof` off), **Flat**, or **None** (its walls run up to the
//! wall's top, for a bay with another over it on the level above).
//!
//! The bay's faces are short walls of the plan's own build, so they take
//! its cladding, outside finish, foundation, heads and sills and windows
//! as any wall does: [`faces`] lays them out on a plan of their own (the
//! house's wall and the bay's faces, each window an opening in its face)
//! and [`bay_blocks`] makes them with the wall and opening makers. The
//! house's wall is opened between the faces' inside ([`Bay::host_hole`],
//! one of the wall's [`Plan::holes`]).

use super::roofing::Covering;
use super::roofs::Roof;
use super::*;

/// How a bay's faces stand (`PlanBayShape`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BayShape {
    /// A front and two sides turned from the wall.
    #[default]
    Angled,
    /// A front and two square sides.
    Box,
    /// Flat faces round a shallow curve.
    Bow,
}

impl BayShape {
    pub const ALL: [BayShape; 3] = [BayShape::Angled, BayShape::Box, BayShape::Bow];

    pub fn name(self) -> &'static str {
        match self {
            BayShape::Angled => "Angled",
            BayShape::Box => "Box",
            BayShape::Bow => "Bow",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> BayShape {
        match value {
            Some(Value::EnumItem(item)) => BayShape::ALL
                .into_iter()
                .find(|shape| shape.name() == item.item)
                .unwrap_or_default(),
            _ => BayShape::default(),
        }
    }
}

/// What a bay stands on (`PlanBayBase`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BayBase {
    /// Its walls run down to the ground, its floor the room's.
    #[default]
    Ground,
    /// Hung off the wall at its windows' sill, on brackets.
    Brackets,
    /// Hung off the wall at its windows' sill with nothing under it.
    None,
}

impl BayBase {
    pub const ALL: [BayBase; 3] = [BayBase::Ground, BayBase::Brackets, BayBase::None];

    pub fn name(self) -> &'static str {
        match self {
            BayBase::Ground => "Ground",
            BayBase::Brackets => "Brackets",
            BayBase::None => "None",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> BayBase {
        match value {
            Some(Value::EnumItem(item)) => BayBase::ALL
                .into_iter()
                .find(|base| base.name() == item.item)
                .unwrap_or_default(),
            _ => BayBase::default(),
        }
    }
}

/// What a bay's face under its sill shows (`PlanBayPanels`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BayPanels {
    /// Plain on a brick or stone wall, a moulding frame on each face
    /// elsewhere.
    #[default]
    Auto,
    /// Plain: the wall's own finish.
    None,
    /// A moulding frame on each face, the wall's finish inside it.
    Moulding,
    /// Painted wood panels: a board in the trim's colour on each face with
    /// a moulding frame round it.
    Painted,
}

impl BayPanels {
    pub const ALL: [BayPanels; 4] = [
        BayPanels::Auto,
        BayPanels::None,
        BayPanels::Moulding,
        BayPanels::Painted,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BayPanels::Auto => "Auto",
            BayPanels::None => "None",
            BayPanels::Moulding => "Moulding",
            BayPanels::Painted => "Painted",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> BayPanels {
        match value {
            Some(Value::EnumItem(item)) => BayPanels::ALL
                .into_iter()
                .find(|panels| panels.name() == item.item)
                .unwrap_or_default(),
            _ => BayPanels::default(),
        }
    }
}

/// A bay's roof (`PlanBayRoof`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BayRoof {
    /// Sloping up from its faces to the wall.
    #[default]
    Hip,
    /// A hip whose slopes flare out at their foot (bell-cast).
    Bell,
    Flat,
    /// None: its walls run up to the wall's top.
    None,
}

impl BayRoof {
    pub const ALL: [BayRoof; 4] = [BayRoof::Hip, BayRoof::Bell, BayRoof::Flat, BayRoof::None];

    pub fn name(self) -> &'static str {
        match self {
            BayRoof::Hip => "Hip",
            BayRoof::Bell => "Bell",
            BayRoof::Flat => "Flat",
            BayRoof::None => "None",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> BayRoof {
        match value {
            Some(Value::EnumItem(item)) => BayRoof::ALL
                .into_iter()
                .find(|roof| roof.name() == item.item)
                .unwrap_or_default(),
            _ => BayRoof::default(),
        }
    }
}

/// A PlanBay, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Bay {
    pub id: InstanceId,
    pub wall: Option<InstanceId>,
    pub shape: BayShape,
    /// Units along its wall from the wall's Start to its middle.
    pub offset: f32,
    /// Units across where it leaves the wall's face, outside its faces.
    pub width: f32,
    /// Units out from the wall's face to its front's outside.
    pub depth: f32,
    /// An angled bay's sides' turn from the wall, radians.
    pub side_angle: f32,
    /// A bow's faces.
    pub lights: usize,
    pub base: BayBase,
    pub panels: BayPanels,
    pub roof: BayRoof,
    /// Its hip's slope, radians.
    pub pitch: f32,
    /// Its own roofing; `None` for the house's.
    pub covering: Option<Covering>,
    /// A bracketed bay's face under its windows' sill, units.
    pub knee: f32,
    /// Its windows' sill over the floor, and their height.
    pub sill: f32,
    pub window_height: f32,
    /// Its lights' kind when it doesn't take the house's windows'.
    pub window: WindowType,
    /// Its lights made as the house's windows are (the nearest one's
    /// kind, panes, glass and sash colour).
    pub match_windows: bool,
    /// Out on the wall's other side.
    pub flip: bool,
}

/// Units thick: a bay's faces (a framed wall), at most the plan's.
const FACE: f32 = 0.35;
/// Units of face either side of a window at a corner of the bay: half
/// the post between two lights.
const POST: f32 = 0.02;
/// Units: how far a bow's ends come square out of the wall before it
/// curves.
const BOW_RETURN: f32 = 0.4;
/// Units up a hip from the eave's corner its cap starts.
const HIP_CAP_BACK: f32 = 0.3;
/// Units round: a bell's rolled hip seam.
const ROLL: f32 = 0.09;
/// Units: the widest sash a face's light is made in before it's split
/// into units (about 1.1 m), and the post between two units.
const WIDEST_SASH: f32 = 3.2;
const MULLION: f32 = 0.2;
/// Units: the moulding round its base's panels, wide and proud, and how
/// far in from the face's corners and the sill they sit.
const MOULD: f32 = 0.1;
const MOULD_PROUD: f32 = 0.05;
const PANEL_IN: f32 = 0.3;
/// How proud a painted panel's board stands of its face, under its
/// frame's moulding.
const PANEL_BOARD: f32 = 0.035;
/// Units of face over its windows' heads, under its ceiling.
const HEAD_GAP: f32 = 0.3;
/// Units of face over its ceiling: the band its roof sits on.
const BAND: f32 = 0.7;
/// Units its sill stands out past its faces, and how deep it is.
const SILL_OUT: f32 = 0.2;
const SILL_DEEP: f32 = 0.18;
/// Units its roof reaches out past its faces.
const OVERHANG: f32 = 0.35;
/// The flattest its hip gets to stay under the wall's top, radians.
const FLATTEST: f32 = 0.17;
/// Units its hip's top keeps under the wall's top (the house's eaves).
const UNDER_EAVES: f32 = 0.2;
/// Units deep and proud of its faces: the flat head board over a bay
/// with no roof, up against the house's soffit.
const HEAD: f32 = 0.3;
const HEAD_PROUD: f32 = 0.06;
/// Units deep: the board round its eaves.
const FASCIA: f32 = 0.25;
/// Units under the house's fascia's top its soffit is, at least (as in
/// `roof_edges`).
const SOFFIT_DROP: f32 = 0.68;
/// Units thick: the house's soffit board (as in `roof_edges`).
const SOFFIT: f32 = 0.07;
/// Units thick: its roof slab.
const ROOF: f32 = 0.25;
/// Units: the narrowest window worth making in a face.
const NARROWEST: f32 = 0.8;
/// Units: the narrowest front an angled bay keeps.
const FRONT: f32 = 1.0;

/// How high a bay's parts stand over the plan's ground, units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heights {
    /// Its faces' foot: under the floor (on the ground) or under its knee.
    pub bottom: f32,
    pub sill: f32,
    pub head: f32,
    /// Its ceiling's underside, and the hole's top in the house's wall.
    pub ceiling: f32,
    /// Its faces' top, where its roof sits.
    pub top: f32,
    /// Its hip's slope, radians: its own, flattened to stay under the
    /// wall's top.
    pub pitch: f32,
}

impl Bay {
    /// Its faces' outsides on its own ground, `x` along the wall from its
    /// middle and `y` out from the wall's face: from the wall round to it
    /// again.
    pub fn outline(&self) -> Vec<Vec2> {
        let (w, d) = (self.width, self.depth);
        match self.shape {
            BayShape::Angled | BayShape::Box => {
                let run = match self.shape {
                    BayShape::Box => 0.0,
                    _ => (d / self.side_angle.tan().max(0.05)).min((w - FRONT).max(0.0) / 2.0),
                };
                vec![
                    Vec2::new(-w / 2.0, 0.0),
                    Vec2::new(-w / 2.0 + run, d),
                    Vec2::new(w / 2.0 - run, d),
                    Vec2::new(w / 2.0, 0.0),
                ]
            }
            BayShape::Bow => {
                // Short returns square to the wall, so its end lights
                // start at the house's wall, then a circle through their
                // ends and the front's middle: no deeper than half round.
                let back = BOW_RETURN.min(d / 3.0);
                let d = (d - back).min(w / 2.0).max(0.05);
                let radius = (w * w / 4.0 + d * d) / (2.0 * d);
                let center = Vec2::new(0.0, back + d - radius);
                let half = (w / 2.0 / radius).clamp(-1.0, 1.0).asin();
                let n = self.lights.max(2);
                let step = 2.0 * half / n as f32;
                let mut points = vec![Vec2::new(-w / 2.0, 0.0)];
                points.extend((0..=n).map(|k| {
                    let angle = -half + step * k as f32;
                    center + Vec2::new(angle.sin(), angle.cos()) * radius
                }));
                points.push(Vec2::new(w / 2.0, 0.0));
                points
            }
        }
    }

    /// Its faces' thickness on `plan`.
    pub fn face(&self, plan: &Plan) -> f32 {
        FACE.min(plan.settings.wall_thickness)
    }

    /// How high its parts stand, against the wall `host` of `plan`.
    pub fn heights(&self, plan: &Plan, host: &Wall) -> Heights {
        let wall_top = host.top_at(self.offset);
        let eaves = under_eaves(plan, wall_top);
        let sill = self.sill.max(0.0);
        let head = (sill + self.window_height.max(0.5)).min(eaves - 0.4);
        let ceiling = head + HEAD_GAP;
        let bottom = match self.base {
            BayBase::Ground => f32::NEG_INFINITY,
            BayBase::Brackets | BayBase::None => (sill - self.knee).max(0.0),
        };
        let run = self.depth + OVERHANG;
        let top = match self.roof {
            // Up to the house's eaves, its head board against them.
            BayRoof::None => eaves.max(ceiling + 0.2),
            // Its hip's top stays under the eaves, flattening it down to
            // FLATTEST where it must.
            BayRoof::Hip | BayRoof::Bell => {
                let rise = run * FLATTEST.tan() + ROOF * 2.0;
                (ceiling + BAND)
                    .min(eaves - UNDER_EAVES - rise)
                    .max(ceiling + 0.2)
            }
            BayRoof::Flat => (ceiling + BAND).min(eaves - 0.6).max(ceiling + 0.2),
        };
        let room = (eaves - UNDER_EAVES - top - ROOF * 2.0).max(0.0);
        let mut pitch = self.pitch;
        for _ in 0..4 {
            let rise = rise_of(&profile(self.roof, pitch, run), run);
            if rise <= room || pitch <= FLATTEST {
                break;
            }
            pitch = (pitch * room / rise).max(FLATTEST);
        }
        Heights {
            bottom,
            sill,
            head,
            ceiling,
            top,
            pitch,
        }
    }

    /// Where it is along `host` (its middle, kept on the wall) and how
    /// wide (kept inside it).
    fn along(&self, host: &Wall) -> (f32, f32) {
        let length = host.length();
        let width = self.width.min(length - 2.0 * host.thickness).max(0.0);
        let half = width / 2.0 + host.thickness;
        let middle = if length > 2.0 * half {
            self.offset.clamp(half, length - half)
        } else {
            length / 2.0
        };
        (middle, width)
    }

    /// Itself with its width kept inside `host`.
    fn fitted(&self, host: &Wall) -> Bay {
        let (offset, width) = self.along(host);
        Bay {
            offset,
            width,
            ..self.clone()
        }
    }

    /// The hole it opens in its wall (`index` on `plan`): between its
    /// faces' insides, from the floor (or its seat) up to its ceiling.
    pub fn host_hole(&self, plan: &Plan, index: usize) -> Option<Hole> {
        let host = &plan.walls[index];
        if self.wall != Some(host.id) {
            return None;
        }
        let bay = self.fitted(host);
        if bay.width < 1.0 || bay.depth < 0.2 {
            return None;
        }
        let inner = inset(&bay.outline(), bay.face(plan), 0.0);
        let (a, b) = (inner.first()?.x, inner.last()?.x);
        let heights = bay.heights(plan, host);
        let sill = match bay.base {
            BayBase::Ground => 0.0,
            BayBase::Brackets | BayBase::None => heights.sill,
        };
        let (from, to) = (bay.offset + a.min(b), bay.offset + a.max(b));
        (to - from > 0.3 && heights.ceiling > sill + 0.3).then(|| Hole {
            from,
            to,
            sill,
            top: heights.ceiling,
            trim: 0.0,
            shape: OpeningTop::Flat,
            rise: 0.0,
            free: None,
            surround: Default::default(),
            drive_through: false,
            passage: false,
        })
    }
}

/// The height under the house's eaves over a wall `wall_top` high: its
/// first roof's soffit (or its flat roof's slab), else the wall's top.
fn under_eaves(plan: &Plan, wall_top: f32) -> f32 {
    match plan.roofs.first() {
        Some(roof) => {
            let base = if roof.base > 0.0 { roof.base } else { wall_top };
            match roof.shape {
                super::roofs::RoofShape::Flat => base,
                _ => base - (roof.overhang.max(0.0) * roof.pitch.tan()).max(SOFFIT_DROP) - SOFFIT,
            }
        }
        None => wall_top,
    }
}

/// A hip's slope `run` units in from its eaves: each stage's start (in
/// units in) and the slope's rise per unit from there. A bell's foot
/// flares out flatter, steepening up to the wall.
fn profile(roof: BayRoof, pitch: f32, run: f32) -> Vec<(f32, f32)> {
    match roof {
        BayRoof::Bell => vec![
            (0.0, (pitch * 0.2).tan()),
            (run * 0.12, (pitch * 0.42).tan()),
            (run * 0.3, (pitch * 0.72).tan()),
            (run * 0.52, (pitch * 1.1).min(1.25).tan()),
        ],
        _ => vec![(0.0, pitch.tan())],
    }
}

/// How high `profile` has risen `t` units in.
fn rise_of(profile: &[(f32, f32)], t: f32) -> f32 {
    let mut rise = 0.0;
    for (k, &(start, slope)) in profile.iter().enumerate() {
        let end = profile.get(k + 1).map_or(f32::INFINITY, |next| next.0);
        if t <= start {
            break;
        }
        rise += (t.min(end) - start) * slope;
    }
    rise
}

/// `chain` (a line of corners, bulging out to +y) moved in by `by` (out
/// for a negative one), its corners mitred and its ends carried on to
/// `y = ends_at`.
pub fn inset(chain: &[Vec2], by: f32, ends_at: f32) -> Vec<Vec2> {
    let lines: Vec<(Vec2, Vec2)> = chain
        .windows(2)
        .filter_map(|pair| {
            let e = (pair[1] - pair[0]).try_normalize()?;
            // In: the right of the way along it.
            Some((pair[0] + Vec2::new(e.y, -e.x) * by, e))
        })
        .collect();
    let (Some(&first), Some(&last)) = (lines.first(), lines.last()) else {
        return chain.to_vec();
    };
    let to_y = |(p, e): (Vec2, Vec2)| {
        if e.y.abs() < 1e-5 {
            p
        } else {
            p + e * ((ends_at - p.y) / e.y)
        }
    };
    let mut out = vec![to_y(first)];
    for pair in lines.windows(2) {
        let ((p, e), (q, f)) = (pair[0], pair[1]);
        let across = e.perp_dot(f);
        out.push(if across.abs() < 1e-5 {
            q
        } else {
            p + e * ((q - p).perp_dot(f) / across)
        });
    }
    out.push(to_y(last));
    out
}

/// A bay laid out on its plan.
pub struct Faces {
    /// The bay, kept on its wall.
    pub bay: Bay,
    pub heights: Heights,
    /// Its own plan: the house's wall first, then its faces, each window
    /// an opening in its face; its parts on it stand `lift` higher.
    pub plan: Plan,
    pub lift: f32,
    /// Its own ground's middle on the wall's face, along the wall and out.
    origin: Vec2,
    x: Vec2,
    y: Vec2,
}

impl Faces {
    /// A point of its own ground on the plan.
    pub fn at(&self, p: Vec2) -> Vec2 {
        self.origin + self.x * p.x + self.y * p.y
    }

    /// `points` on the plan, anticlockwise.
    fn ring(&self, points: &[Vec2]) -> Vec<Vec2> {
        let mut ring: Vec<Vec2> = points.iter().map(|&p| self.at(p)).collect();
        if area(&ring) < 0.0 {
            ring.reverse();
        }
        ring
    }
}

/// Where `bay`'s faces go on `plan`, or `None` off any wall.
pub fn faces(plan: &Plan, layout: &Layout, bay: &Bay) -> Option<Faces> {
    let index = plan.wall_index(bay.wall?)?;
    let host = &plan.walls[index];
    let bay = bay.fitted(host);
    if bay.width < 1.0 || bay.depth < 0.2 {
        return None;
    }
    let d = host.direction();
    // Out: away from the space it closes, as an opening's outside is.
    let middle = host.start + d * bay.offset;
    let reach = d.perp() * (host.thickness / 2.0 + 0.25);
    let spaces = layout.spaces(plan);
    let closed = |point: Vec2| spaces.iter().any(|space| inside(space, point));
    let inside_side = match (closed(middle + reach), closed(middle - reach)) {
        (false, true) => -1.0,
        _ => 1.0,
    } * if bay.flip { -1.0 } else { 1.0 };
    let y = -d.perp() * inside_side;
    let half = host.thickness / 2.0;
    let origin = middle + y * half;
    let heights = bay.heights(plan, host);
    let t = bay.face(plan);
    let outline = bay.outline();
    // Its faces' middles, from the wall's middle round to it again.
    let middles = inset(&outline, t / 2.0, -half);
    let at = |p: Vec2| origin + d * p.x + y * p.y;
    let lift = match bay.base {
        BayBase::Ground => 0.0,
        BayBase::Brackets | BayBase::None => heights.bottom,
    };
    let mut own = plan.clone();
    own.openings.clear();
    own.rooms.clear();
    own.stairs.clear();
    own.roofs.clear();
    own.railings.clear();
    own.fences.clear();
    own.ramps.clear();
    own.columns.clear();
    own.beams.clear();
    own.skylights.clear();
    own.chimneys.clear();
    own.fixtures.clear();
    own.porches.clear();
    own.bays.clear();
    own.own_heads.clear();
    own.roof_vents.clear();
    own.wells_below.clear();
    own.guards_below.clear();
    own.openings_below.clear();
    own.bay_lights = true;
    if bay.base != BayBase::Ground {
        own.settings.foundation = None;
        own.settings.plinth = None;
        own.settings.floor_thickness = 0.0;
        own.grade = None;
        own.ground = 0.0;
    }
    let like = house_window(plan, host.id, middle);
    let mut house_wall = host.clone();
    house_wall.height -= lift;
    own.walls = vec![house_wall];
    let n = middles.len() - 1;
    let directions: Vec<Vec2> = middles
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).normalize_or_zero())
        .collect();
    let id = |k: u64| InstanceId::from_bits((0xBA_u64 << 56) ^ (bay.id.to_bits() << 8) ^ k);
    for k in 0..n {
        let face = Wall {
            id: id(k as u64 + 1),
            start: at(middles[k]),
            end: at(middles[k + 1]),
            height: heights.top - lift - if bay.roof == BayRoof::None { HEAD } else { 0.0 },
            thickness: t,
            rise: 0.0,
            outside_finish: host.outside_finish,
            inside_finish: host.inside_finish,
        };
        // Clear of the corners: past the house's wall at its ends, and
        // the mitre and a post where two faces meet.
        let clear = |j: Option<usize>| match j {
            None => {
                let sin = directions[k].y.abs().max(0.2);
                half / sin + t / 2.0 * (1.0 - sin * sin).sqrt() / sin + POST
            }
            Some(j) => {
                let turn = directions[j].angle_to(directions[k]).abs();
                t / 2.0 * (turn / 2.0).tan() + POST
            }
        };
        let (a, b) = (clear(k.checked_sub(1)), clear((k + 1 < n).then_some(k + 1)));
        let length = face.length();
        let width = length - a - b;
        if width >= NARROWEST && heights.head - heights.sill > 0.5 {
            // Sashes no wider than WIDEST_SASH: a wider face takes two or
            // three units mulled together.
            let kind = match like {
                Some(like) if bay.match_windows => like.window,
                _ => bay.window,
            };
            let units = if kind == WindowType::Fixed {
                1
            } else {
                ((width / WIDEST_SASH).ceil() as usize).clamp(1, 3)
            };
            let unit = (width - MULLION * (units - 1) as f32) / units as f32;
            for u in 0..units {
                own.openings.push(light(
                    id(0x80 + k as u64 * 8 + u as u64),
                    face.id,
                    (a + unit / 2.0 + (unit + MULLION) * u as f32, unit),
                    (heights.sill - lift, heights.head - heights.sill),
                    &bay,
                    like,
                ));
            }
        }
        own.walls.push(face);
    }
    Some(Faces {
        bay,
        heights,
        plan: own,
        lift,
        origin,
        x: d,
        y,
    })
}

/// A window `width` wide in the face `wall`, its middle `along` it.
fn light(
    id: InstanceId,
    wall: InstanceId,
    (along, width): (f32, f32),
    (sill, height): (f32, f32),
    bay: &Bay,
    like: Option<&Opening>,
) -> Opening {
    let mut light = Opening {
        id,
        wall: Some(wall),
        kind: OpeningKind::Window,
        offset: along,
        width,
        height,
        sill,
        leaves: 1,
        glazed: false,
        panes: (1, 1),
        hinge_right: false,
        open: 0.0,
        operation: DoorOperation::Hinged,
        opened: 0.0,
        swing: 90f32.to_radians(),
        interactive: false,
        opens_near: false,
        flip: false,
        leaf_color: Color3::new(0.95, 0.95, 0.93),
        leaf_variant: None,
        model: None,
        window: bay.window,
        glass: GlassKind::Clear,
        stool: true,
        fittings: Default::default(),
        details: Default::default(),
        top: OpeningTop::Flat,
        top_rise: 0.0,
        shape_points: String::new(),
        // The bay's own sill runs round under all its lights.
        head_style: super::openings::surrounds::Head::None,
        sill_style: super::openings::surrounds::Sill::None,
        canopy: Default::default(),
        dressing: Default::default(),
        door_style: Default::default(),
        grille: Default::default(),
        stained: Default::default(),
        garage_style: Default::default(),
        garage_windows: false,
        transom: 0,
        casing: Default::default(),
    };
    // Made as the house's windows are.
    if let Some(like) = like.filter(|_| bay.match_windows) {
        light.window = like.window;
        light.panes = like.panes;
        light.glass = like.glass;
        light.leaf_color = like.leaf_color;
        light.leaf_variant = like.leaf_variant.clone();
        light.grille = like.grille;
        light.stained = like.stained;
        light.dressing = like.dressing;
    }
    light
}

/// The house's window nearest the bay's middle `at`: on its own wall
/// first.
fn house_window(plan: &Plan, wall: InstanceId, at: Vec2) -> Option<&Opening> {
    let middle = |opening: &Opening| {
        let wall = plan.walls.get(plan.wall_index(opening.wall?)?)?;
        Some(wall.start + wall.direction() * opening.offset)
    };
    plan.openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Window && o.model.is_none())
        .filter_map(|o| Some((o, middle(o)?)))
        .min_by(|(a, p), (b, q)| {
            let rank = |o: &Opening, p: &Vec2| (o.wall != Some(wall), p.distance(at));
            let (ra, rb) = (rank(a, p), rank(b, q));
            ra.0.cmp(&rb.0).then(ra.1.total_cmp(&rb.1))
        })
        .map(|(o, _)| o)
}

/// What `bay` makes, on `plan`: its faces and windows, its floor or
/// seat, its ceiling and its roof.
pub fn bay_blocks(plan: &Plan, layout: &Layout, bay: &Bay) -> Vec<Block> {
    let Some(faces) = faces(plan, layout, bay) else {
        return Vec::new();
    };
    let own = &faces.plan;
    let own_layout = Layout::of(own);
    let mut out = Vec::new();
    for index in 1..own.walls.len() {
        out.extend(wall_blocks(own, &own_layout, index));
    }
    for opening in &own.openings {
        out.extend(opening_blocks(own, &own_layout, opening));
    }
    if faces.lift != 0.0 {
        for block in &mut out {
            block.center.y += faces.lift;
        }
    }
    let bay = &faces.bay;
    let heights = faces.heights;
    let t = bay.face(plan);
    let outline = bay.outline();
    let inner = faces.ring(&inset(&outline, t, 0.0));
    let trim = part(Material::Plastic, plan.settings.trim_color, 0.0);
    let white = part(Material::Plastic, Color3::new(0.95, 0.95, 0.93), 0.0);
    // A sill round under its lights, standing out past its faces.
    let middles = faces.ring(&inset(&outline, t / 2.0, 0.0));
    let ledge = faces.ring(&inset(&outline, -SILL_OUT, 0.0));
    out.extend(stairs::holed_slab(
        "BaySill",
        &ledge,
        (heights.sill - SILL_DEEP, SILL_DEEP),
        &[middles],
        &white,
    ));
    panels(&mut out, &faces, &trim);
    match bay.base {
        BayBase::Ground => {
            let thickness = plan.settings.floor_thickness.max(0.1);
            out.extend(
                stairs::holed_slab(
                    "Floor",
                    &inner,
                    (-thickness, thickness),
                    &[],
                    &floor_look(plan, layout, &faces),
                )
                .iter()
                .map(lined_up),
            );
        }
        BayBase::Brackets | BayBase::None => {
            let seat = 0.12;
            out.extend(stairs::holed_slab(
                "Seat",
                &inner,
                (heights.sill - seat, seat),
                &[],
                &white,
            ));
            // A soffit under its faces, a board's width out past them.
            let under = faces.ring(&inset(&outline, -0.06, 0.0));
            out.extend(stairs::holed_slab(
                "BaySoffit",
                &under,
                (heights.bottom - 0.12, 0.12),
                &[],
                &trim,
            ));
            if bay.base == BayBase::Brackets {
                brackets(&mut out, &faces, &trim);
            }
        }
    }
    out.extend(stairs::holed_slab(
        "Ceiling",
        &inner,
        (heights.ceiling, (heights.top - heights.ceiling).min(0.2)),
        &[],
        &white,
    ));
    match bay.roof {
        BayRoof::Hip | BayRoof::Bell => hip(&mut out, plan, &faces),
        BayRoof::Flat => flat(&mut out, plan, &faces, &trim),
        // A board over its faces' top, under the house's eaves.
        BayRoof::None => out.extend(stairs::holed_slab(
            "BayCap",
            &faces.ring(&inset(&bay.outline(), -HEAD_PROUD, 0.0)),
            (heights.top - HEAD, HEAD),
            &[],
            &trim,
        )),
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// The floor of the room it opens off, else boards.
fn floor_look(plan: &Plan, layout: &Layout, faces: &Faces) -> Look {
    let probe = faces.at(Vec2::new(0.0, -faces.plan.walls[0].thickness - 0.3));
    plan.rooms
        .iter()
        .find(|room| {
            layout
                .room(plan, room.point)
                .is_some_and(|outline| inside(&outline, probe))
        })
        .map(|room| {
            part(room.floor_material, room.floor_color, 0.0)
                .with_variant(room.floor_variant.as_deref())
        })
        .unwrap_or_else(|| part(Material::WoodPlanks, Color3::new(0.6, 0.45, 0.32), 0.0))
}

/// A bracket under each corner of a bracketed bay's front, from the
/// wall's face out under it.
fn brackets(out: &mut Vec<Block>, faces: &Faces, look: &Look) {
    let outline = faces.bay.outline();
    let foot = faces.heights.bottom - 0.12;
    let corners = &outline[1..outline.len() - 1];
    // Under the front's corners; a bow's two a quarter in from its ends.
    let picked: Vec<Vec2> = match faces.bay.shape {
        BayShape::Bow => [-0.25, 0.25]
            .map(|k| {
                let x = faces.bay.width * k;
                let y = outline
                    .windows(2)
                    .find(|pair| (pair[0].x - x) * (pair[1].x - x) <= 0.0)
                    .map_or(faces.bay.depth, |pair| {
                        let t = (x - pair[0].x) / (pair[1].x - pair[0].x);
                        pair[0].y + (pair[1].y - pair[0].y) * t
                    });
                Vec2::new(x, y)
            })
            .to_vec(),
        _ => corners.to_vec(),
    };
    for corner in picked {
        let reach = (corner.y - 0.15).max(0.3);
        let drop = (reach * 1.5).clamp(0.8, 2.4);
        let x = corner
            .x
            .clamp(-faces.bay.width / 2.0 + 0.3, faces.bay.width / 2.0 - 0.3);
        let wall = faces.at(Vec2::new(x, 0.0));
        let tip = faces.at(Vec2::new(x, reach));
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        // A triangle in the plane square to the wall.
        for (center, rotation, size) in triangle_wedges(
            lift(wall, foot),
            lift(tip, foot),
            lift(wall, foot - drop),
            0.25,
        ) {
            out.push(Block {
                name: "BayBracket",
                center,
                rotation,
                size,
                look: as_wedge(look),
            });
        }
    }
}

/// The lines `pieces` (short straight pieces, in any order and either
/// way round) join into, end to end: tiny pieces folded into their
/// neighbours' corner and straight runs merged.
fn chains(mut pieces: Vec<[Vec3; 2]>) -> Vec<Vec<Vec3>> {
    const SAME: f32 = 0.02;
    let mut lines = Vec::new();
    while let Some([a, b]) = pieces.pop() {
        let mut line = vec![a, b];
        loop {
            let last = line[line.len() - 1];
            let first = line[0];
            if let Some(j) = pieces
                .iter()
                .position(|p| p[0].distance(last) < SAME || p[1].distance(last) < SAME)
            {
                let [c, d] = pieces.swap_remove(j);
                line.push(if c.distance(last) < SAME { d } else { c });
            } else if let Some(j) = pieces
                .iter()
                .position(|p| p[0].distance(first) < SAME || p[1].distance(first) < SAME)
            {
                let [c, d] = pieces.swap_remove(j);
                line.insert(0, if c.distance(first) < SAME { d } else { c });
            } else {
                break;
            }
        }
        // Fold pieces shorter than SHORT into a corner at their middle,
        // keeping the line's ends where they are.
        const SHORT: f32 = 0.08;
        let mut i = 0;
        while i + 1 < line.len() && line.len() > 2 {
            if line[i].distance(line[i + 1]) < SHORT {
                if i == 0 {
                    line.remove(1);
                } else if i + 2 == line.len() {
                    line.remove(i);
                } else {
                    line[i] = (line[i] + line[i + 1]) / 2.0;
                    line.remove(i + 1);
                }
            } else {
                i += 1;
            }
        }
        // Drop corners that don't turn.
        let mut i = 1;
        while i + 1 < line.len() {
            let (p, q) = (line[i] - line[i - 1], line[i + 1] - line[i]);
            if p.normalize_or_zero().dot(q.normalize_or_zero()) > 0.9998 {
                line.remove(i);
            } else {
                i += 1;
            }
        }
        lines.push(line);
    }
    lines
}

/// The house's main roof as the bay's is covered: its own covering
/// if it has one. None with no roof on the house.
fn covering_roof(plan: &Plan, bay: &Bay) -> Option<Roof> {
    let main = plan.roofs.first()?;
    Some(match bay.covering {
        Some(covering) => Roof {
            covering,
            color: if covering == Covering::Plain {
                main.color
            } else {
                covering.color()
            },
            ..main.clone()
        },
        None => main.clone(),
    })
}

/// Whether a point lies in the house's wall face behind `faces`.
fn on_wall_of(faces: &Faces) -> impl Fn(Vec3) -> bool + '_ {
    move |p: Vec3| (Vec2::new(p.x, p.z) - faces.origin).dot(faces.y).abs() < 0.02
}

/// The hips of `slopes`: the lines two slopes off different eave edges
/// share, but not where they end on the wall; those from the eaves
/// (`eave` high) start a little up from them.
fn hips(
    slopes: &[RoofFace],
    eave: f32,
    on_wall: &dyn Fn(Vec3) -> bool,
) -> Vec<super::roof_faces::RoofLine> {
    let mut out: Vec<super::roof_faces::RoofLine> = Vec::new();
    for (i, f) in slopes.iter().enumerate() {
        for g in &slopes[i + 1..] {
            if f.edge == g.edge {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (f.corners[k], f.corners[(k + 1) % 3]);
                let shared = |p: Vec3| g.corners.iter().any(|q| q.distance(p) < 1e-3);
                if a.distance(b) > 0.01 && shared(a) && shared(b) && !(on_wall(a) && on_wall(b)) {
                    let (mut a, b) = if a.y <= b.y { (a, b) } else { (b, a) };
                    // A bell's flat foot goes uncapped: a cap on it
                    // reads as a box on the eave.
                    let run = Vec2::new(b.x - a.x, b.z - a.z).length();
                    if b.y - a.y > 1e-3 && (b.y - a.y) < run * 0.55 {
                        continue;
                    }
                    // Off the eave's corner: a cap's square end would
                    // stand out past the fascia there.
                    if (a.y - eave).abs() < 1e-3 {
                        a += (b - a).normalize_or_zero() * HIP_CAP_BACK.min(a.distance(b) / 2.0);
                    }
                    let kind = if (b.y - a.y).abs() < 1e-3 {
                        super::roof_faces::LineKind::Ridge
                    } else {
                        super::roof_faces::LineKind::Hip
                    };
                    out.push(super::roof_faces::RoofLine { a, b, kind });
                }
            }
        }
    }
    out
}

/// Moulding round a panel on each face under its sill (as a framed
/// knee is panelled), on faces wide and tall enough.
fn panels(out: &mut Vec<Block>, faces: &Faces, look: &Look) {
    let bay = &faces.bay;
    let heights = &faces.heights;
    // Its first face's wall (the house's is first), as all its faces are.
    let masonry = faces.plan.walls.len() > 1 && super::openings::surrounds::masonry(&faces.plan, 1);
    let painted = match bay.panels {
        BayPanels::None => return,
        BayPanels::Auto if masonry => return,
        BayPanels::Auto | BayPanels::Moulding => false,
        BayPanels::Painted => true,
    };
    let low = match bay.base {
        BayBase::Ground => faces
            .plan
            .settings
            .plinth
            .as_ref()
            .map_or(0.4, |(high, _)| *high + 0.2),
        BayBase::Brackets | BayBase::None => heights.bottom,
    } + PANEL_IN;
    let high = heights.sill - SILL_DEEP - PANEL_IN;
    if high - low < 0.6 {
        return;
    }
    let outline = bay.outline();
    let n = outline.len();
    let t = FACE;
    for k in 0..n - 1 {
        let (p, q) = (outline[k], outline[k + 1]);
        let e = (q - p).normalize_or_zero();
        // In from a corner by its mitre, past the face's next one.
        let corner = |j: Option<usize>| {
            j.map_or(0.0, |j: usize| {
                let other = (outline[j + 1] - outline[j]).normalize_or_zero();
                t * (other.angle_to(e).abs() / 2.0).tan()
            })
        };
        let from = PANEL_IN + corner(k.checked_sub(1));
        let to = p.distance(q) - PANEL_IN - corner((k + 2 < n).then_some(k + 1));
        if to - from < 0.8 {
            continue;
        }
        let (a, b) = (faces.at(p + e * from), faces.at(p + e * to));
        let along = Vec3::new(b.x - a.x, 0.0, b.y - a.y).normalize_or_zero();
        let out_of = {
            let o = faces.at(p + e.perp()) - faces.at(p);
            Vec3::new(o.x, 0.0, o.y).normalize_or_zero()
        };
        let face_at = |s: f32, y: f32| {
            let m = a + (b - a) * s;
            Vec3::new(m.x, y, m.y) + out_of * (MOULD_PROUD / 2.0)
        };
        let (width, tall) = (a.distance(b), high - low);
        // A painted panel: a board under its frame, a little less proud.
        if painted {
            out.push(oriented(
                "BayPanel",
                face_at(0.5, (low + high) / 2.0) - out_of * (MOULD_PROUD - PANEL_BOARD) / 2.0,
                (along, Vec3::Y),
                Vec3::new(width, tall, PANEL_BOARD),
                look,
            ));
        }
        for (center, (x, y), long) in [
            (face_at(0.5, low + MOULD / 2.0), (along, Vec3::Y), width),
            (face_at(0.5, high - MOULD / 2.0), (along, Vec3::Y), width),
        ] {
            out.push(oriented(
                "BayPanel",
                center,
                (x, y),
                Vec3::new(long, MOULD, MOULD_PROUD),
                look,
            ));
        }
        let inner = tall - 2.0 * MOULD;
        for s in [MOULD / 2.0 / width, 1.0 - MOULD / 2.0 / width] {
            out.push(oriented(
                "BayPanel",
                face_at(s, (low + high) / 2.0),
                (Vec3::Y, along),
                Vec3::new(inner, MOULD, MOULD_PROUD),
                look,
            ));
        }
    }
}

/// A slim roll along every hip of `slopes` (a bell's), in its roofing.
fn hip_rolls(
    out: &mut Vec<Block>,
    slopes: &[RoofFace],
    on_wall: &dyn Fn(Vec3) -> bool,
    look: &Look,
) {
    for (i, f) in slopes.iter().enumerate() {
        for g in &slopes[i + 1..] {
            if f.edge == g.edge {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (f.corners[k], f.corners[(k + 1) % 3]);
                let shared = |p: Vec3| g.corners.iter().any(|q| q.distance(p) < 1e-3);
                if a.distance(b) < 0.01 || !shared(a) || !shared(b) || (on_wall(a) && on_wall(b)) {
                    continue;
                }
                let along = (b - a).normalize_or_zero();
                let up = (f.normal + g.normal).normalize_or_zero();
                let up = (up - along * up.dot(along)).normalize_or_zero();
                out.push(oriented(
                    "HipRoll",
                    (a + b) / 2.0 + up * (ROLL / 2.0),
                    (along, up),
                    Vec3::new(a.distance(b) + ROLL, ROLL, ROLL),
                    look,
                ));
            }
        }
    }
}

/// Why a bay can't go where it is (`bay_misfit`), for the Bay Window
/// tool's orange ghost.
#[derive(Clone, Debug, PartialEq)]
pub enum BayMisfit {
    /// Its wall isn't on the plan.
    NoWall,
    /// Its wall has rooms on both sides (or none): no outside to stand
    /// out into.
    NotOutside,
    /// The wall is shorter than the bay: its width, and the room there.
    TooWide { width: f32, room: f32 },
    /// Its hole would cut into this opening or bay on the same wall.
    Overlaps(InstanceId),
    /// No room for windows under the house's eaves there.
    TooLow,
}

/// Why `bay` can't stand where it is on `plan`, if it can't: on an
/// outside wall long enough for it, clear of the wall's other openings
/// and bays, with room for its windows under the eaves.
pub fn bay_misfit(plan: &Plan, layout: &Layout, bay: &Bay) -> Option<BayMisfit> {
    let Some(index) = bay.wall.and_then(|wall| plan.wall_index(wall)) else {
        return Some(BayMisfit::NoWall);
    };
    let host = &plan.walls[index];
    let fitted = bay.fitted(host);
    if fitted.width < bay.width - 0.02 {
        return Some(BayMisfit::TooWide {
            width: bay.width,
            room: fitted.width,
        });
    }
    // Outside: a room on one side of the wall only.
    let d = host.direction();
    let middle = host.start + d * fitted.offset;
    let reach = d.perp() * (host.thickness / 2.0 + 0.25);
    let spaces = layout.spaces(plan);
    let closed = |point: Vec2| spaces.iter().any(|space| inside(space, point));
    if closed(middle + reach) == closed(middle - reach) {
        return Some(BayMisfit::NotOutside);
    }
    let heights = fitted.heights(plan, host);
    if heights.head - heights.sill < 1.0 {
        return Some(BayMisfit::TooLow);
    }
    let Some(hole) = bay.host_hole(plan, index) else {
        return Some(BayMisfit::TooLow);
    };
    let clashes = |from: f32, to: f32| hole.from < to - 0.02 && hole.to > from + 0.02;
    for opening in plan.openings.iter().filter(|o| o.wall == Some(host.id)) {
        if let Some(other) = plan.hole(opening)
            && clashes(other.from, other.to)
        {
            return Some(BayMisfit::Overlaps(opening.id));
        }
    }
    for other in plan
        .bays
        .iter()
        .filter(|b| b.id != bay.id && b.wall == Some(host.id))
    {
        if let Some(theirs) = other.host_hole(plan, index)
            && clashes(theirs.from, theirs.to)
        {
            return Some(BayMisfit::Overlaps(other.id));
        }
    }
    None
}

/// The roofing it's covered with: its own, else the house's main roof's.
fn roof_look(plan: &Plan, bay: &Bay) -> Look {
    let main = plan.roofs.first();
    match (bay.covering, main) {
        (Some(covering), Some(main)) => super::roofing::look(&Roof {
            covering,
            color: if covering == Covering::Plain {
                main.color
            } else {
                covering.color()
            },
            ..main.clone()
        }),
        (Some(covering), None) if covering != Covering::Plain => match covering.material_file() {
            Some(file) => {
                part(covering.acts_like(), covering.color(), 0.0).with_variant(Some(&file))
            }
            None => part(covering.acts_like(), covering.color(), 0.0),
        },
        (None, Some(main)) => super::roofing::look(main),
        _ => part(Material::Slate, Color3::new(0.32, 0.3, 0.32), 0.0),
    }
}

/// Its roof's edge: past its faces by the overhang, round to the wall's
/// face (the last edge, along the wall), anticlockwise, and which of its
/// edges lies on the wall.
fn roof_edge(faces: &Faces, overhang: f32) -> (Vec<Vec2>, usize) {
    let edge = faces.ring(&inset(&faces.bay.outline(), -overhang, 0.0));
    // The edge along the wall: both its ends on the wall's face.
    let n = edge.len();
    let on_wall = |p: Vec2| (p - faces.origin).dot(faces.y).abs() < 0.01;
    let wall = (0..n)
        .find(|&i| on_wall(edge[i]) && on_wall(edge[(i + 1) % n]))
        .unwrap_or(n - 1);
    (edge, wall)
}

/// A hip roof from its faces' tops up to the wall.
fn hip(out: &mut Vec<Block>, plan: &Plan, faces: &Faces) {
    let bay = &faces.bay;
    let look = roof_look(plan, bay);
    let (edge, wall) = roof_edge(faces, OVERHANG);
    let n = edge.len();
    let speeds: Vec<f32> = (0..n).map(|i| if i == wall { 0.0 } else { 1.0 }).collect();
    let run = bay.depth + OVERHANG;
    let profile = profile(bay.roof, faces.heights.pitch, run);
    let slope_at = |t: f32| {
        profile
            .iter()
            .rev()
            .find(|stage| stage.0 <= t + 1e-4)
            .map_or(profile[0].1, |stage| stage.1)
    };
    // Its underside passes over its faces' tops outside.
    let over = slope_at(OVERHANG);
    let eave_top =
        faces.heights.top + ROOF * (1.0 + over * over).sqrt() - rise_of(&profile, OVERHANG);
    let height = |t: f32| eave_top + rise_of(&profile, t);
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let mut tops = Vec::new();
    let mut slopes = Vec::new();
    let stages: Vec<(f32, Vec<f32>)> = profile.iter().map(|&(t, _)| (t, speeds.clone())).collect();
    for (corners, i) in super::roofs::slopes_staged(&edge, &stages) {
        if is_upright(&corners) {
            continue;
        }
        let tan = slope_at((corners[0].1 + corners[1].1 + corners[2].1) / 3.0);
        let top = corners.map(|(p, t)| lift(p, height(t)));
        let (a, b) = (edge[i], edge[(i + 1) % n]);
        let inward = (b - a).normalize_or_zero().perp();
        let up_slope = (Vec3::new(inward.x, 0.0, inward.y) + Vec3::Y * tan).normalize_or_zero();
        let normal = {
            let n = (top[1] - top[0]).cross(top[2] - top[0]).normalize_or_zero();
            if n.y < 0.0 { -n } else { n }
        };
        // Its eave line lifted straight up into its own plane (a bell's
        // upper stages start over the eaves), so its covering's seams
        // lie on it and line up across the stages.
        let onto = |p: Vec2| {
            let p = lift(p, eave_top);
            p + Vec3::Y * ((top[0] - p).dot(normal) / normal.y.max(1e-3))
        };
        slopes.push(RoofFace {
            corners: top,
            kind: FaceKind::Slope,
            edge: i,
            eave: [onto(a), onto(b)],
            up_slope,
            normal,
            climbed: 0.0,
        });
        tops.push(top);
    }
    let first = out.len();
    super::roof_slabs::mitred_slabs(out, &tops, ROOF, &look);
    super::roofing::lay_all(&mut out[first..], &slopes, ROOF);
    // Its covering's seams, eaves and hip caps, as the house's roof has.
    if let Some(roof) = covering_roof(plan, bay)
        && roof.covering != Covering::Plain
    {
        // A bell's curved hips take a slim rolled seam each, as copper
        // bells are folded, not a ridge cap's square-ended pieces.
        let hips = match bay.roof {
            BayRoof::Bell => Vec::new(),
            _ => hips(&slopes, eave_top, &on_wall_of(faces)),
        };
        out.extend(super::roofing::blocks(plan, &roof, &slopes, &hips));
    }
    if bay.roof == BayRoof::Bell {
        hip_rolls(out, &slopes, &on_wall_of(faces), &look);
    }
    // Flashing up the wall over its top, and a fascia round its eaves.
    let metal = part(Material::Metal, Color3::new(0.22, 0.23, 0.25), 0.0);
    let trim = part(Material::Plastic, plan.settings.trim_color, 0.0);
    let out_from = Vec3::new(faces.y.x, 0.0, faces.y.y);
    let on_wall = |p: Vec3| (Vec2::new(p.x, p.z) - faces.origin).dot(faces.y).abs() < 0.02;
    let mut pieces: Vec<[Vec3; 2]> = Vec::new();
    for face in &slopes {
        for k in 0..3 {
            let (a, b) = (face.corners[k], face.corners[(k + 1) % 3]);
            if on_wall(a) && on_wall(b) && a.distance(b) > 1e-4 {
                pieces.push([a, b]);
            }
        }
    }
    let (above, below): (f32, f32) = (0.4, 0.1);
    let mut k = 0;
    for line in chains(pieces) {
        let n = line.len();
        for i in 0..n - 1 {
            let (a, b) = (line[i], line[i + 1]);
            let along = (b - a).normalize_or_zero();
            let mut up = along.cross(out_from);
            if up.y < 0.0 {
                up = -up;
            }
            // Each end runs on under its neighbour far enough to close the
            // notch on the outside of the bend.
            // A free end at the eaves stops short of the fascia's face.
            let past = |next: Option<Vec3>, end: Vec3, away: Vec3| {
                next.map_or(if away.y < -0.05 { -below } else { 0.0 }, |next| {
                    let turn = away.angle_between((next - end).normalize_or_zero());
                    above.max(below) * (turn / 2.0).min(1.2).tan() + 0.01
                })
            };
            let from = a - along * past(i.checked_sub(1).map(|j| line[j]), a, -along);
            let to = b + along * past(line.get(i + 2).copied(), b, along);
            // Neighbours a hair apart in depth, so where they overlap
            // neither flickers through the other.
            let depth = 0.13 + 0.004 * (k % 2) as f32;
            k += 1;
            out.push(oriented(
                "Flashing",
                (from + to) / 2.0 + out_from * depth + up * (above - below) / 2.0,
                (along, up),
                Vec3::new(from.distance(to), above + below, 0.04),
                &metal,
            ));
        }
    }
    fascia(out, &edge, wall, eave_top, &trim);
    // A soffit from its faces out to the fascia's foot.
    let outside = faces.ring(&bay.outline());
    out.extend(stairs::holed_slab(
        "Soffit",
        &edge,
        (eave_top - FASCIA - 0.06, 0.06),
        &[outside],
        &trim,
    ));
}

/// A flat roof: a slab over its faces with a fascia round it.
fn flat(out: &mut Vec<Block>, plan: &Plan, faces: &Faces, trim: &Look) {
    let look = roof_look(plan, &faces.bay);
    let (edge, wall) = roof_edge(faces, OVERHANG * 0.6);
    let top = faces.heights.top;
    out.extend(stairs::holed_slab("Roof", &edge, (top, ROOF), &[], &look));
    fascia(out, &edge, wall, top + ROOF, trim);
}

/// Boards along `edge`'s eaves (all but the edge `wall`), their tops at
/// `top`.
fn fascia(out: &mut Vec<Block>, edge: &[Vec2], wall: usize, top: f32, look: &Look) {
    const DEEP: f32 = FASCIA;
    const THICK: f32 = 0.06;
    let n = edge.len();
    for i in (0..n).filter(|&i| i != wall) {
        let (a, b) = (edge[i], edge[(i + 1) % n]);
        let Some(along) = (b - a).try_normalize() else {
            continue;
        };
        // Out: the right of an anticlockwise edge.
        let away = Vec2::new(along.y, -along.x);
        let middle = (a + b) / 2.0 + away * THICK / 2.0;
        out.push(oriented(
            "Fascia",
            Vec3::new(middle.x, top - DEEP / 2.0, middle.y),
            (Vec3::new(along.x, 0.0, along.y), Vec3::Y),
            Vec3::new(a.distance(b) + THICK, DEEP, THICK),
            look,
        ));
    }
}

/// A box `size` big round `center`, its X along `x` and Y along `y`
/// (square to each other).
pub(super) fn oriented(
    name: &'static str,
    center: Vec3,
    (x, y): (Vec3, Vec3),
    size: Vec3,
    look: &Look,
) -> Block {
    let z = x.cross(y);
    Block {
        name,
        center,
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(x, y, z)),
        size,
        look: look.clone(),
    }
}
