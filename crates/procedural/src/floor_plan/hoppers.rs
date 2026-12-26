//! Downspout heads and straps (Paul's gutter pieces, 2026-12-25): a
//! hopper head where a downspout's straight run down the wall starts,
//! catching what comes down from the gutter's outlet or out of a parapet's
//! scupper, and the straps holding the pipe to the wall.
//!
//! A roof asks for one style for all its downspouts: `DownspoutHead`
//! (None, or the built-in Plain head) or a head model
//! (`DownspoutHeadModel`), and a strap model (`DownspoutStrapModel`) in
//! place of the plain bands. A model is set up as a wall piece: Y up, its
//! front (-Z) facing out of the wall, its back face on +Z against it, and
//! is drawn at its own size. A head's outlet is the middle of its bottom,
//! where the pipe goes on down.

use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::*;
use crate::building::Swept;

/// The built-in head, in units (1 unit is 0.35 m): across the wall and
/// out from it at the top (a little over 25 cm by 15 cm), and how tall.
const PLAIN_TOP: (f32, f32) = (0.7, 0.45);
const PLAIN_TALL: f32 = 0.75;
/// Its foot, where the pipe goes on down out of it.
const PLAIN_FOOT: (f32, f32) = (0.3, 0.24);
/// How tall its rim band is at the top, and how far it stands out.
const PLAIN_BAND: (f32, f32) = (0.2, 0.03);
/// How thick its sheet is.
const PLAIN_SHEET: f32 = 0.04;
/// How deep it holds water inside (its floor under the rim).
const PLAIN_DEPTH: f32 = 0.4;
/// A head's size (across, tall, out) while its model isn't loaded.
const FALLBACK: Vec3 = Vec3::new(0.85, 0.9, 0.6);
/// How far a pipe runs into a head, top and bottom, so no gap shows.
pub(super) const INTO: f32 = 0.1;
/// How far a pipe reaches up over a head model's spigot foot.
const ONTO: f32 = 0.02;

/// A model drawn for a downspout piece, and its own size once known
/// (`make_plan_item` reads it from the loaded model).
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub model: String,
    pub size: Option<Vec3>,
    /// A head's outlet (the middle of its lowest part): across its front
    /// from its middle, and out from its back. Its pipe on down the wall
    /// hangs from it. `None` while it isn't known.
    pub outlet: Option<Vec2>,
}

impl Piece {
    fn of(instance: &axcenity_core::Instance, name: &str) -> Option<Piece> {
        Some(Piece {
            model: path(instance, name)?,
            size: None,
            outlet: None,
        })
    }

    /// Its size and outlet, from its model's `size` and its corners
    /// (`points`) fitted to a box of 1 round its middle, as a loaded
    /// model's `hull_points` are.
    pub fn measure(&mut self, size: Vec3, points: &[[f32; 3]]) {
        self.size = Some(size);
        self.outlet = outlet_of(points, size);
    }

    /// Its size, or `fallback` while it isn't known.
    fn size_or(&self, fallback: Vec3) -> Vec3 {
        self.size
            .filter(|size| size.min_element() > 1e-4)
            .unwrap_or(fallback)
    }
}

/// A head model's outlet: the middle of its corners (fitted to a box of 1
/// round its middle) in the lowest `OUTLET_BAND` of its height, across
/// from its box's middle and out from its back (its box's +Z face), at
/// the model's `size`.
fn outlet_of(points: &[[f32; 3]], size: Vec3) -> Option<Vec2> {
    let band = -0.5 + OUTLET_BAND;
    let (sum, count) = points
        .iter()
        .filter(|p| p[1] <= band)
        .fold((Vec2::ZERO, 0), |(sum, count), p| {
            (sum + Vec2::new(p[0], p[2]), count + 1)
        });
    if count == 0 {
        return None;
    }
    let middle = sum / count as f32;
    let outlet = Vec2::new(middle.x * size.x, (0.5 - middle.y) * size.z);
    (outlet.y > 0.0 && outlet.y < size.z && outlet.x.abs() < size.x / 2.0).then_some(outlet)
}

/// The share of a head model's height, from its foot, that its outlet is
/// found in.
const OUTLET_BAND: f32 = 0.08;

/// What a downspout has at the top of its run down the wall.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Head {
    /// The pipe runs straight on from the gutter's outlet.
    #[default]
    None,
    /// The built-in hopper head.
    Plain,
    /// A head model.
    Model(Piece),
}

/// A roof's downspout pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fittings {
    pub head: Head,
    /// A strap model in place of the plain bands.
    pub strap: Option<Piece>,
}

impl Fittings {
    /// What `roof` (a PlanRoof, or a PlanDownspout for its own) asks for.
    pub(super) fn of(item: &axcenity_core::Instance) -> Fittings {
        let head = match Piece::of(item, "DownspoutHeadModel") {
            Some(piece) => Head::Model(piece),
            None => match item.property("DownspoutHead") {
                Some(Value::EnumItem(e)) if e.item == "Plain" => Head::Plain,
                _ => Head::None,
            },
        };
        Fittings {
            head,
            strap: Piece::of(item, "DownspoutStrapModel"),
        }
    }

    /// The same with `own` (a PlanDownspout's own head, if it has one)
    /// in place of the roof's head.
    pub(super) fn with_own(&self, own: Option<&Head>) -> Fittings {
        let mut fittings = self.clone();
        if let Some(head) = own {
            fittings.head = head.clone();
        }
        fittings
    }

    /// The same, with a head always: a scupper needs one to spill into.
    pub(super) fn with_a_head(&self) -> Fittings {
        let mut fittings = self.clone();
        if fittings.head == Head::None {
            fittings.head = Head::Plain;
        }
        fittings
    }

    /// The models these draw, to read their sizes from.
    pub fn models_mut(&mut self) -> impl Iterator<Item = &mut Piece> {
        let head = match &mut self.head {
            Head::Model(piece) => Some(piece),
            _ => None,
        };
        head.into_iter().chain(self.strap.as_mut())
    }

    /// How tall the head is, if there is one.
    pub(super) fn head_height(&self) -> Option<f32> {
        match &self.head {
            Head::None => None,
            Head::Plain => Some(PLAIN_TALL),
            Head::Model(piece) => Some(piece.size_or(FALLBACK).y),
        }
    }
}

/// A downspout placed by hand's (a PlanDownspout's) own head, its
/// HeadModel over its Head; `None` where it takes its roof's (AsRoof).
pub(super) fn own_head(spout: &axcenity_core::Instance) -> Option<Head> {
    if let Some(piece) = Piece::of(spout, "HeadModel") {
        return Some(Head::Model(piece));
    }
    match spout.property("Head") {
        Some(Value::EnumItem(e)) if e.item == "None" => Some(Head::None),
        Some(Value::EnumItem(e)) if e.item == "Plain" => Some(Head::Plain),
        _ => None,
    }
}

/// The own head of the hand-placed downspout nearest `at` (where a
/// downspout comes down, on the plan) among `own` (each spout's point and
/// head), if one is near enough to be that downspout's.
pub(super) fn own_head_at(own: &[(Vec2, Head)], at: Vec2, reach: f32) -> Option<&Head> {
    own.iter()
        .filter(|(point, _)| point.distance(at) <= reach)
        .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)))
        .map(|(_, head)| head)
}

/// How far a head's back stands off the wall's face: a hair, so it isn't
/// in one plane with the face of a wall finish's bricks or courses there
/// (flicker; the roof sweep's same-plane check).
const OFF_FACE: f32 = 0.006;

/// The head against the wall's face at `face` (on the plan), `out` the way
/// out of the wall, its top at `top`: its blocks, drawn with `look` when
/// it's the built-in one. Its back is [`OFF_FACE`] out from `face`.
pub(super) fn head_blocks(
    fittings: &Fittings,
    face: Vec2,
    out: Vec2,
    top: f32,
    look: &Look,
) -> Vec<Block> {
    let face = face + out * OFF_FACE;
    match &fittings.head {
        Head::None => Vec::new(),
        Head::Plain => plain_head(face, out, top - PLAIN_TALL, look)
            .into_iter()
            .collect(),
        Head::Model(piece) => {
            let size = piece.size_or(FALLBACK);
            let middle = face + out * (size.z / 2.0);
            vec![Block {
                name: "DownspoutHead",
                center: Vec3::new(middle.x, top - size.y / 2.0, middle.y),
                rotation: turn(out.perp()),
                size,
                look: Look::Model(piece.model.clone()),
            }]
        }
    }
}

/// A strap `block` (a plain band round the pipe, its back on the wall's
/// face) as the strap model: at the model's own size (a strap is made at
/// its real size round a downspout), its back on the wall where the band's
/// is and its middle as high.
pub(super) fn strap_model(block: Block, strap: &Piece, farther: f32) -> Block {
    // Reaching `farther` out than its own size where the pipe stands
    // farther from the wall (under a head model's spigot).
    let own = strap.size_or(block.size) + Vec3::Z * farther.max(0.0);
    // The band's local -Z is out of the wall.
    let out = block.rotation * Vec3::NEG_Z;
    let face = block.center - out * (block.size.z / 2.0);
    Block {
        center: face + out * (own.z / 2.0),
        size: own,
        look: Look::Model(strap.model.clone()),
        ..block
    }
}

/// The built-in hopper head: a sheet-metal box against the wall at `face`,
/// open on top, a little band round its rim, its front and sides tapering
/// in to its foot, which stands at `bottom` over the pipe's top.
fn plain_head(face: Vec2, out: Vec2, bottom: f32, look: &Look) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        transparency,
        ..
    } = look
    else {
        return None;
    };
    let along = out.perp();
    let at = |x: f32, y: f32, z: f32| {
        let p = face + along * x + out * z;
        Vec3::new(p.x, bottom + y, p.y)
    };
    // A loop round the head at height `y`: `half` across, from `back` to
    // `front` out from the wall.
    let ring = |half: f32, back: f32, front: f32, y: f32| {
        [
            at(-half, y, back),
            at(half, y, back),
            at(half, y, front),
            at(-half, y, front),
        ]
    };
    let (top_half, top_out) = (PLAIN_TOP.0 / 2.0, PLAIN_TOP.1);
    let (band, proud) = PLAIN_BAND;
    let under_band = PLAIN_TALL - band;
    let foot = ring(PLAIN_FOOT.0 / 2.0, 0.0, PLAIN_FOOT.1, 0.0);
    let waist = ring(top_half - proud, 0.0, top_out - proud, under_band);
    let ledge = ring(top_half, 0.0, top_out, under_band);
    let rim = ring(top_half, 0.0, top_out, PLAIN_TALL);
    let s = PLAIN_SHEET;
    let inner = ring(top_half - s, s, top_out - s, PLAIN_TALL);
    let floor = ring(
        PLAIN_FOOT.0 / 2.0,
        s,
        PLAIN_FOOT.1 - s,
        PLAIN_TALL - PLAIN_DEPTH,
    );
    // Its middle line, up which "out" (and "in", inside) is measured.
    let axis = |p: Vec3| {
        let middle = face + out * (top_out / 2.0);
        Vec3::new(middle.x, p.y, middle.y)
    };
    let mut body = Body::default();
    let mut face_of = |points: [Vec3; 4], want: Vec3| {
        let mut points = points.to_vec();
        let mut n = (points[1] - points[0]).cross(points[2] - points[0]);
        if n.length_squared() < 1e-12 {
            n = (points[2] - points[0]).cross(points[3] - points[0]);
        }
        if n.length_squared() < 1e-12 {
            return;
        }
        if n.dot(want) < 0.0 {
            points.reverse();
            n = -n;
        }
        let n = n.normalize();
        let first = body.positions.len() as u32;
        for p in &points {
            body.positions.push(p.to_array());
            body.normals.push(n.to_array());
            body.uvs.push([0.0, 0.0]);
        }
        body.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    };
    // Each side between two loops, facing out (or in, `inward`).
    let mut between = |low: [Vec3; 4], high: [Vec3; 4], inward: bool| {
        for k in 0..4 {
            let m = (k + 1) % 4;
            let quad = [low[k], low[m], high[m], high[k]];
            let middle = quad.iter().copied().sum::<Vec3>() / 4.0;
            let mut want = middle - axis(middle);
            want.y = 0.0;
            if inward {
                want = -want;
            }
            face_of(quad, want);
        }
    };
    between(foot, waist, false);
    between(waist, ledge, false);
    between(ledge, rim, false);
    between(inner, floor, true);
    face_of(foot, Vec3::NEG_Y);
    face_of(floor, Vec3::Y);
    // The rim, between the outside's top and the inside's.
    for k in 0..4 {
        let m = (k + 1) % 4;
        face_of([rim[k], rim[m], inner[m], inner[k]], Vec3::Y);
    }
    // The ledge under the band faces down, and the waist's top is under it.
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), p| (low.min(Vec3::from(*p)), high.max(Vec3::from(*p))),
    );
    let center = (low + high) / 2.0;
    for p in &mut body.positions {
        *p = (Vec3::from(*p) - center).to_array();
    }
    let corners: Vec<[f32; 3]> = foot
        .iter()
        .chain(&rim)
        .map(|p| (*p - center).to_array())
        .collect();
    body.pieces = vec![corners];
    Some(Block {
        name: "DownspoutHead",
        center,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: vec![low - center, high - center],
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: *transparency,
            wire: None,
            dull: false,
        })),
    })
}

/// How a downspout's pipe goes round a head at the top of its run down
/// the wall (`path`, from the outlet, the run starting at its last point
/// but two, at `wall` on the plan with `face` the wall's face behind it):
/// the pipe from the outlet into the head's top and from its foot on down
/// (the first empty when the head is right at the outlet, as under a
/// scupper), the head's blocks and how high the run's straps may go.
pub(super) struct Fitted {
    pub above: Vec<Vec3>,
    pub below: Vec<Vec3>,
    pub head: Vec<Block>,
    pub straps_up_to: f32,
    /// How far the pipe below the head is moved on the plan from where it
    /// came down: to a head model's outlet.
    pub shift: Vec2,
}

/// Fit `fittings`' head into a downspout's `path` (`head` points from the
/// outlet, then the wall run's foot and the mouth), `run_top` being the
/// last head point, where the pipe starts down the wall.
pub(super) fn fit(
    fittings: &Fittings,
    path: &[Vec3],
    leads: usize,
    face: Vec2,
    out: Vec2,
    look: &Look,
) -> Fitted {
    let Some(tall) = fittings.head_height() else {
        let up_to = path.get(leads.saturating_sub(1)).map_or(0.0, |p| p.y) - 0.3;
        return Fitted {
            above: Vec::new(),
            below: path.to_vec(),
            head: Vec::new(),
            straps_up_to: up_to,
            shift: Vec2::ZERO,
        };
    };
    let run_top = path[leads - 1];
    // Under a gooseneck, its top a bend's room under where the pipe comes
    // back to the wall; right at the outlet under a scupper.
    let top = if leads > 1 {
        run_top.y - 0.35
    } else {
        run_top.y
    };
    let foot = top - tall;
    let lift = |y: f32| Vec3::new(run_top.x, y, run_top.z);
    let above = if leads > 1 {
        path[..leads]
            .iter()
            .copied()
            .chain([lift(top - INTO)])
            .collect()
    } else {
        Vec::new()
    };
    // Under a model's outlet: the pipe out of its foot hangs from it, its
    // top just over the spigot's foot (a spigot may be narrower than the
    // pipe, which would show through it).
    let (shift, into) = match &fittings.head {
        Head::Model(Piece {
            outlet: Some(outlet),
            ..
        }) => (
            out.perp() * outlet.x + out * (outlet.y - super::roof_edges::OFF_WALL),
            ONTO,
        ),
        _ => (Vec2::ZERO, INTO),
    };
    let moved = |p: Vec3| p + Vec3::new(shift.x, 0.0, shift.y);
    let below: Vec<Vec3> = [moved(lift(foot + into))]
        .into_iter()
        .chain(path[leads..].iter().copied().map(moved))
        .collect();
    Fitted {
        above,
        below,
        head: head_blocks(fittings, face, out, top, look),
        straps_up_to: foot - 0.3,
        shift,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look::Part {
            wedge: false,
            material: Material::Plastic,
            color: Color3::new(0.9, 0.9, 0.9),
            transparency: 0.0,
            place: None,
            variant: None,
        }
    }

    #[test]
    fn the_plain_head_stands_on_the_wall_open_on_top_over_its_pipe() {
        let out = Vec2::new(0.0, -1.0);
        let face = Vec2::new(3.0, 0.0);
        let blocks = head_blocks(
            &Fittings {
                head: Head::Plain,
                strap: None,
            },
            face,
            out,
            10.0,
            &look(),
        );
        let [head] = &blocks[..] else {
            panic!("{blocks:?}");
        };
        assert_eq!(head.name, "DownspoutHead");
        let Look::Swept(swept) = &head.look else {
            panic!("a model");
        };
        let points: Vec<Vec3> = swept
            .body
            .positions
            .iter()
            .map(|p| head.center + Vec3::from(*p))
            .collect();
        let top = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((top - 10.0).abs() < 1e-4 && (low - (10.0 - PLAIN_TALL)).abs() < 1e-4);
        // Its back a hair off the wall's face (z 0 here), nothing behind
        // it.
        let back = points.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        assert!((back.abs() - OFF_FACE).abs() < 1e-4, "{back}");
        // Closed: every edge used twice, once each way.
        let mut edges = std::collections::HashMap::new();
        let key = |p: Vec3| (p * 1e4).round().as_ivec3().to_array();
        for t in swept.body.indices.chunks(3) {
            for k in 0..3 {
                let (a, b) = (points[t[k] as usize], points[t[(k + 1) % 3] as usize]);
                *edges.entry((key(a), key(b))).or_insert(0) += 1;
            }
        }
        // Faces are separate quads, so check each quad's edges meet a
        // neighbour's going the other way.
        let open = edges
            .keys()
            .filter(|(a, b)| !edges.contains_key(&(*b, *a)))
            .count();
        // The quads' own diagonals are inside each face.
        assert!(open <= swept.body.indices.len() / 3, "{open}");
        // Open on top: the inside's floor is under the rim.
        let normals_up_inside = swept
            .body
            .normals
            .iter()
            .zip(&points)
            .any(|(n, p)| n[1] > 0.9 && (p.y - (10.0 - PLAIN_DEPTH)).abs() < 1e-4);
        assert!(normals_up_inside);
    }

    #[test]
    fn a_head_sits_in_the_pipe_with_the_pipe_going_into_it_top_and_bottom() {
        let out = Vec2::new(0.0, -1.0);
        let face = Vec2::ZERO;
        let wall = face + out * 0.16;
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        // From a gutter's outlet out past the fascia, a gooseneck back to
        // the wall at 20, then the run's foot and the mouth.
        let path = [
            lift(wall + out * 1.5, 22.0),
            lift(wall + out * 1.5, 21.0),
            lift(wall, 20.0),
            lift(wall, 1.0),
            lift(wall + out * 0.35, 0.6),
        ];
        let fittings = Fittings {
            head: Head::Plain,
            strap: None,
        };
        let fitted = fit(&fittings, &path, 3, face, out, &look());
        assert_eq!(fitted.head.len(), 1);
        let head = &fitted.head[0];
        let (top, foot) = (
            head.center.y + head.size.y / 2.0,
            head.center.y - head.size.y / 2.0,
        );
        assert!(top < 20.0 && top > 19.0, "{top}");
        let into_top = fitted.above.last().unwrap().y;
        let out_of_foot = fitted.below[0].y;
        assert!(into_top < top && into_top > foot, "{into_top}");
        assert!(out_of_foot > foot && out_of_foot < top, "{out_of_foot}");
        assert!(fitted.straps_up_to < foot);
        // Under a scupper the head is right at the outlet, no pipe above.
        let fitted = fit(&fittings, &path[2..], 1, face, out, &look());
        assert!(fitted.above.is_empty());
        let head = &fitted.head[0];
        assert!((head.center.y + head.size.y / 2.0 - 20.0).abs() < 1e-4);
        // No head: the pipe as it was.
        let fitted = fit(&Fittings::default(), &path, 3, face, out, &look());
        assert!(fitted.head.is_empty() && fitted.above.is_empty());
        assert_eq!(fitted.below, path.to_vec());
    }

    #[test]
    fn the_pipe_below_a_head_model_hangs_from_its_outlet() {
        // A head 0.8 across, 0.9 tall and 0.6 deep whose spigot (the
        // corners at its foot) stands 0.2 out from its back, which is at
        // z 0 in its file.
        // Fitted to a box of 1, as a loaded model's corners are.
        let (size, center) = (Vec3::new(0.8, 0.9, 0.6), Vec3::new(0.0, 0.0, -0.3));
        let fitted = |p: [f32; 3]| ((Vec3::from(p) - center) / size).to_array();
        let mut points = vec![[-0.4, 0.45, 0.0], [0.4, 0.45, -0.6], [0.4, -0.3, 0.0]];
        for (x, z) in [(-0.05, -0.15), (0.05, -0.15), (0.05, -0.25), (-0.05, -0.25)] {
            points.push([x, -0.45, z]);
        }
        let points: Vec<[f32; 3]> = points.into_iter().map(fitted).collect();
        let mut piece = Piece {
            model: "head.glb".into(),
            size: None,
            outlet: None,
        };
        piece.measure(size, &points);
        let outlet = piece.outlet.unwrap();
        assert!(
            outlet.x.abs() < 1e-4 && (outlet.y - 0.2).abs() < 1e-4,
            "{outlet}"
        );
        let out = Vec2::new(0.0, -1.0);
        let face = Vec2::ZERO;
        let wall = face + out * super::super::roof_edges::OFF_WALL;
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let path = [
            lift(wall + out * 1.5, 22.0),
            lift(wall, 20.0),
            lift(wall, 1.0),
            lift(wall + out * 0.35, 0.6),
        ];
        let fittings = Fittings {
            head: Head::Model(piece),
            strap: None,
        };
        let fitted = fit(&fittings, &path, 2, face, out, &look());
        // Out of the head's foot, the pipe runs 0.2 off the wall's face to
        // the ground and its mouth; the pipe into its top is where it was.
        assert!((fitted.shift - out * (0.2 - super::super::roof_edges::OFF_WALL)).length() < 1e-4);
        for p in &fitted.below[..2] {
            assert!((p.z + 0.2).abs() < 1e-4, "{p}");
        }
        assert!((fitted.above.last().unwrap().z - wall.y).abs() < 1e-4);
    }

    #[test]
    fn a_head_model_stands_its_own_size_with_its_back_on_the_wall() {
        let out = Vec2::new(1.0, 0.0);
        let fittings = Fittings {
            head: Head::Model(Piece {
                outlet: None,
                model: "assets/models/head.glb".into(),
                size: Some(Vec3::new(0.9, 0.9, 0.6)),
            }),
            strap: None,
        };
        let blocks = head_blocks(&fittings, Vec2::new(5.0, 2.0), out, 8.0, &look());
        let head = &blocks[0];
        assert!((head.size - Vec3::new(0.9, 0.9, 0.6)).length() < 1e-5);
        // Its back (+Z) faces into the wall (-out).
        let back = head.rotation * Vec3::Z;
        assert!((back - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5, "{back}");
        // Its back a hair off the wall's face.
        assert!(
            (head.center - Vec3::new(5.3 + OFF_FACE, 7.55, 2.0)).length() < 1e-4,
            "{}",
            head.center
        );
    }
}
