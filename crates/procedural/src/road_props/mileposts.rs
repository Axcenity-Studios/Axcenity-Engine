//! Mileposts: the MUTCD's reference location signs along a road's right
//! edge (D10-1 to D10-3, and D10-1a to D10-3a for tenths of a mile). A
//! green plate with a white border reads MILE over the mile's digits
//! stacked one under another, bolted to a galvanized U-channel post set
//! in a patch of gravel. Sizes are the MUTCD's (Table 2H-1): 10 inches
//! wide with 6 inch numerals on a conventional road, 12 inches wide with
//! 10 inch numerals on a divided highway, 9 or 12 inches a line, the
//! plate's foot 4 feet over the edge of the road.
//!
//! Every plate along a road shares one picture, [`atlas`]: MILE, each
//! digit and each tenth drawn once, and each plate a stack of strips cut
//! from it, so a road's mileposts are a few meshes however many there
//! are. Distances are millimetres ([`MM`]) and inches ([`INCH`]).

use std::sync::{Arc, OnceLock};

use axcenity_assets::{Image, ModelMaterial};
use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3, Vec2};

use super::guardrails::{clod, grass_blade, smooth_up};
use super::steel::{self, GALVANIZED_MATERIAL, MM};
use super::{
    PropSettings, StreetLight, add, barrier_anchor, barrier_depth, base, piece, point_at, put,
    right_of, side_cuts,
};
use crate::junctions::Cuts;
use crate::paths::{PathSettings, SURFACE_RISE};
use crate::roads::{Piece, kept};
use crate::signs::canvas::{self, Canvas, UvMap};
use crate::signs::faces::{GREEN, WHITE};

/// Which mileposts a TerrainPath stands along its right edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mileposts {
    #[default]
    None,
    /// One at each whole mile.
    Miles,
    /// One every tenth of a mile, each showing its tenth after a point
    /// (a whole mile shows .0).
    Tenths,
}

/// Units in an inch.
pub(super) const INCH: f64 = 25.4 * MM;
/// Units in a mile.
pub(super) const MILE: f64 = 1609.344 / 0.35;
/// The highest mile a plate shows (three digits).
pub(super) const LAST_MILE: f64 = 999.0;
/// How far (units, 50 feet) a milepost may move to keep clear of a
/// junction, a bridge or a gantry before it's left out.
const SHIFT: f64 = 43.0;
/// Units out from a barrier's road side, or from where edge posts stand,
/// to a milepost.
const BEHIND_BARRIER: f64 = 1.2;
const PAST_EDGE_POSTS: f64 = 1.6;
/// The plate's foot, millimetres over the edge of the road (4 feet), and
/// the least it stands over the ground at its post.
const PLATE_FOOT: f64 = 1219.0;
const PLATE_OVER_GROUND: f64 = 900.0;
/// The aluminium plate's thickness (0.08 inch), millimetres.
const PLATE: f64 = 2.0;
/// The U-channel post (3 lb/ft): its web's width and thickness, its
/// flanges' depth and its lips' reach, millimetres.
const WEB: [f64; 2] = [64.0, 4.0];
const FLANGE: f64 = 32.0;
const LIP: f64 = 13.0;
/// The bolt heads' radius and how proud of the plate they stand, mm.
const BOLT: [f64; 2] = [9.0, 5.0];
/// The gravel patch round the post's foot, units across its middle.
const GRAVEL: f64 = 0.8;
/// The most mileposts a road stands.
const MOST: usize = 400;
/// How brightly the plates' sheeting shines back at headlights.
const SHEETING: f32 = 1.0;

const STEEL_TINT: Color3 = Color3::new(0.74, 0.75, 0.76);
const GRAVEL_GREY: Color3 = Color3::new(0.53, 0.5, 0.46);
const DRY_GRASS: Color3 = Color3::new(0.56, 0.52, 0.33);

/// A plate's size: a conventional road's, or a freeway's and an
/// expressway's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Size {
    Conventional,
    Freeway,
}

impl Size {
    /// Inches across the plate.
    fn width(self) -> f32 {
        match self {
            Size::Conventional => 10.0,
            Size::Freeway => 12.0,
        }
    }

    /// Inches each line (MILE, a digit, a tenth) takes up the plate.
    fn line(self) -> f32 {
        match self {
            Size::Conventional => 9.0,
            Size::Freeway => 12.0,
        }
    }

    /// Inches tall its numerals are.
    fn numeral(self) -> f32 {
        match self {
            Size::Conventional => 6.0,
            Size::Freeway => 10.0,
        }
    }

    /// The name of the piece its faces are laid as, which says which
    /// picture they show ([`dress`]).
    fn faces(self) -> &'static str {
        match self {
            Size::Conventional => "MilepostFaces",
            Size::Freeway => "MilepostFacesLarge",
        }
    }
}

/// Inches between a plate's edge and its border, the border's width and
/// the plate's corners' radius.
const MARGIN: f32 = 0.25;
const BORDER: f32 = 0.5;
const CORNER: f32 = 1.5;
/// MILE's letters, inches tall.
const LETTERS: f32 = 4.0;
/// Inches of picture round each line in the atlas, so its neighbours
/// never bleed into it.
const GUTTER: f32 = 0.75;
/// Lines across and down the atlas, and its pixels along its longer
/// side.
const COLUMNS: usize = 8;
const ROWS: usize = 4;
const ATLAS_PIXELS: u32 = 2048;

/// One line of a plate, as drawn in the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// MILE, under the plate's rounded top.
    Mile,
    /// A digit with more under it.
    Digit(u8),
    /// The last digit, over the plate's rounded foot.
    LastDigit(u8),
    /// A point and a tenth, over the plate's foot.
    Tenth(u8),
}

impl Line {
    fn index(self) -> usize {
        match self {
            Line::Mile => 0,
            Line::Digit(d) => 1 + usize::from(d),
            Line::LastDigit(d) => 11 + usize::from(d),
            Line::Tenth(d) => 21 + usize::from(d),
        }
    }

    /// Whether it's the plate's last line.
    fn last(self) -> bool {
        matches!(self, Line::LastDigit(_) | Line::Tenth(_))
    }
}

/// The lines a plate for `tenths` tenths of a mile shows: MILE, then the
/// whole miles' digits, then (`with_tenth`) the tenth.
pub(super) fn lines(tenths: u32, with_tenth: bool) -> Vec<Line> {
    let mut out = vec![Line::Mile];
    let digits: Vec<u8> = (tenths / 10)
        .to_string()
        .bytes()
        .map(|b| b - b'0')
        .collect();
    for (k, &d) in digits.iter().enumerate() {
        if k + 1 == digits.len() && !with_tenth {
            out.push(Line::LastDigit(d));
        } else {
            out.push(Line::Digit(d));
        }
    }
    if with_tenth {
        out.push(Line::Tenth((tenths % 10) as u8));
    }
    out
}

/// The atlas's size in inches and where line `index`'s middle is on it.
fn atlas_layout(size: Size) -> (Vec2, impl Fn(usize) -> Vec2) {
    let pitch = Vec2::new(size.width(), size.line()) + Vec2::splat(2.0 * GUTTER);
    let whole = pitch * Vec2::new(COLUMNS as f32, ROWS as f32);
    let middle = move |index: usize| {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        Vec2::new(
            -whole.x / 2.0 + (column as f32 + 0.5) * pitch.x,
            whole.y / 2.0 - (row as f32 + 0.5) * pitch.y,
        )
    };
    (whole, middle)
}

/// The picture every plate of `size` is cut from, and where its inches
/// are on it: drawn once (once the sign font is there).
pub(super) fn atlas(size: Size) -> (Arc<Image>, UvMap) {
    static CONVENTIONAL: OnceLock<(Arc<Image>, UvMap)> = OnceLock::new();
    static FREEWAY: OnceLock<(Arc<Image>, UvMap)> = OnceLock::new();
    let cache = match size {
        Size::Conventional => &CONVENTIONAL,
        Size::Freeway => &FREEWAY,
    };
    if let Some(done) = cache.get() {
        return done.clone();
    }
    let drawn = draw_atlas(size);
    // On the web the font arrives late: drawn again until it's there.
    if canvas::has_font() {
        cache.get_or_init(|| drawn).clone()
    } else {
        drawn
    }
}

fn draw_atlas(size: Size) -> (Arc<Image>, UvMap) {
    let (whole, middle) = atlas_layout(size);
    let mut c = Canvas::new(whole, ATLAS_PIXELS, GREEN);
    let (w, h) = (size.width(), size.line());
    let widest = w - 2.0 * (MARGIN + BORDER) - 0.6;
    let mut cells = vec![Line::Mile];
    for d in 0..10 {
        cells.extend([Line::Digit(d), Line::LastDigit(d), Line::Tenth(d)]);
    }
    for line in cells {
        let m = middle(line.index());
        let (top, foot) = (m.y + h / 2.0, m.y - h / 2.0);
        // The border: round the top on MILE, round the foot on the last
        // line and down both sides between, cut where the line's gutter
        // ends so it never reaches a neighbour.
        let ring = |edge: f32| {
            let half = w / 2.0 - edge;
            let radius = CORNER - edge;
            match line {
                Line::Mile => canvas::cut_at(
                    &canvas::rounded(
                        &canvas::rect(
                            Vec2::new(m.x - half, foot - GUTTER - 4.0),
                            Vec2::new(m.x + half, top - edge),
                        ),
                        radius,
                    ),
                    foot - GUTTER,
                    true,
                ),
                _ if line.last() => canvas::cut_at(
                    &canvas::rounded(
                        &canvas::rect(
                            Vec2::new(m.x - half, foot + edge),
                            Vec2::new(m.x + half, top + GUTTER + 4.0),
                        ),
                        radius,
                    ),
                    top + GUTTER,
                    false,
                ),
                _ => canvas::rect(
                    Vec2::new(m.x - half, foot - GUTTER),
                    Vec2::new(m.x + half, top + GUTTER),
                ),
            }
        };
        c.fill(&[ring(MARGIN)], &[ring(MARGIN + BORDER)], WHITE);
        let (text, cap) = match line {
            Line::Mile => ("MILE".to_owned(), LETTERS),
            Line::Digit(d) | Line::LastDigit(d) => (d.to_string(), size.numeral()),
            Line::Tenth(d) => (format!(".{d}"), size.numeral()),
        };
        // MILE sits a little low, clear of the bolt over it; the last
        // line a little high, clear of the one under it.
        let lift = match line {
            Line::Mile => -0.3,
            _ if line.last() => 0.3,
            _ => 0.0,
        };
        let foot_of_text = Vec2::new(m.x, m.y - cap / 2.0 + lift);
        c.text(&text, foot_of_text, cap, widest, WHITE);
    }
    (Arc::new(c.image()), c.uv_map())
}

/// Gives the faces of mileposts (pieces [`Size::faces`] names) their
/// picture: sheeting, not steel. Leaves every other piece's look alone.
pub(crate) fn dress(name: &str, look: &mut ModelMaterial) {
    let size = match name {
        "MilepostFaces" => Size::Conventional,
        "MilepostFacesLarge" => Size::Freeway,
        _ => return,
    };
    let (image, _) = atlas(size);
    look.base_color = [1.0; 4];
    look.base_color_texture = Some(image);
    look.metalness = 0.0;
    look.roughness = 0.42;
}

/// Along the line, the mile each milepost shows, in tenths: from
/// `start` miles at the line's start, every whole mile or tenth.
pub(super) fn spots(kind: Mileposts, start: f64, length: f64) -> Vec<(f64, u32)> {
    let step = match kind {
        Mileposts::None => return Vec::new(),
        Mileposts::Miles => 10,
        Mileposts::Tenths => 1,
    };
    let start = start.clamp(0.0, LAST_MILE);
    let first = ((start * 10.0 - 1e-6) / f64::from(step)).ceil().max(0.0) as u32 * step;
    let mut out = Vec::new();
    let mut tenths = first;
    while f64::from(tenths) <= LAST_MILE * 10.0 + 9.0 && out.len() < MOST {
        let along = (f64::from(tenths) / 10.0 - start) * MILE;
        if along > length {
            break;
        }
        out.push((along, tenths));
        tenths += step;
    }
    out
}

/// The mileposts along `open` (a road's line, `length` long), from
/// `props`' first mile at its start: on its right edge, back to back so
/// both ways read them, or on each edge across from one another on a
/// divided road. Each moves up to 50 feet to keep clear of what `cuts`
/// and `gaps` leave out and of `lights`, or is left out. Gives
/// MilepostPosts, MilepostPlates, the faces, MilepostBolts and the
/// gravel and dry grass at each foot.
#[allow(clippy::too_many_arguments)]
pub(super) fn mileposts(
    path: &PathSettings,
    props: &PropSettings,
    open: &[DVec3],
    length: f64,
    cuts: &Cuts,
    gaps: &[(f64, f64)],
    lights: &[StreetLight],
    ground: &dyn Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let spots = spots(props.mileposts, props.milepost_start, length);
    if spots.is_empty() || open.len() < 2 {
        return;
    }
    let size = if path.median {
        Size::Freeway
    } else {
        Size::Conventional
    };
    let with_tenth = props.mileposts == Mileposts::Tenths;
    let mut made = Made::default();
    let sides: &[usize] = if path.median { &[0, 1] } else { &[0] };
    for &side in sides {
        let mut gone = side_cuts(cuts, side);
        gone.extend_from_slice(gaps);
        let stretches = kept(length, &[&gone]);
        let out_x = if props.barrier_on(side) {
            barrier_anchor(path) + barrier_depth(props.barrier) + BEHIND_BARRIER
        } else {
            barrier_anchor(path) + PAST_EDGE_POSTS
        };
        let sign = if side == 1 { -1.0 } else { 1.0 };
        let foot_at = |along: f64| {
            let (p, way) = point_at(open, along);
            (p, way, p + right_of(way) * sign * out_x)
        };
        let clear = |along: f64| {
            let inside = stretches
                .iter()
                .any(|&(a, b)| along >= a + 1.0 && along <= b - 1.0);
            let (_, _, foot) = foot_at(along);
            inside
                && lights.iter().all(|light| {
                    let d = light.foot - foot;
                    DVec2::new(d.x, d.z).length() > 1.5
                })
        };
        for &(along, tenths) in &spots {
            // The nearest clear place, no more than 50 feet off.
            let Some(at) = (0..=SHIFT as i32)
                .flat_map(|k| [f64::from(k), -f64::from(k)])
                .map(|d| along + d)
                .find(|&a| a >= 0.0 && a <= length && clear(a))
            else {
                continue;
            };
            let (p, way, foot) = foot_at(at);
            let ground_y = ground(DVec2::new(foot.x, foot.z)).unwrap_or(p.y + base(path, out_x));
            let foot = DVec3::new(foot.x, ground_y, foot.z);
            // Read by the traffic on this side: facing back along it.
            let flat_way = DVec3::new(way.x, 0.0, way.z).normalize_or_zero();
            let facing = -flat_way * sign;
            let right = right_of(way) * sign;
            let plate_foot = (p.y + f64::from(SURFACE_RISE) + PLATE_FOOT * MM)
                .max(ground_y + PLATE_OVER_GROUND * MM);
            let lines = lines(tenths, with_tenth);
            let back_to_back = !path.median;
            milepost(
                &mut made,
                size,
                &lines,
                Stand {
                    foot,
                    facing,
                    right,
                    plate_foot,
                    back_to_back,
                },
                ground,
            );
        }
    }
    let mut posts = piece(
        "MilepostPosts",
        made.posts,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    posts.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, posts);
    let mut plates = piece(
        "MilepostPlates",
        made.plates,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    plates.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, plates);
    let mut faces = piece(
        size.faces(),
        made.faces,
        Material::SmoothPlastic,
        Color3::new(1.0, 1.0, 1.0),
        false,
    );
    faces.retroreflection = SHEETING;
    put(out, faces);
    let mut bolts = piece(
        "MilepostBolts",
        made.bolts,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    bolts.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, bolts);
    put(
        out,
        piece(
            "MilepostGravel",
            made.gravel,
            Material::Granite,
            GRAVEL_GREY,
            false,
        ),
    );
    let mut grass = piece(
        "MilepostGrass",
        made.grass,
        Material::Fabric,
        DRY_GRASS,
        false,
    );
    grass.shadow = false;
    put(out, grass);
}

/// The meshes a road's mileposts are gathered into.
#[derive(Default)]
pub(super) struct Made {
    pub(super) posts: Body,
    pub(super) plates: Body,
    pub(super) faces: Body,
    pub(super) bolts: Body,
    pub(super) gravel: Body,
    pub(super) grass: Body,
}

/// Where one milepost stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    /// Its post's foot, on the ground: the front of its web.
    pub(super) foot: DVec3,
    /// Flat, toward whoever reads its front plate.
    pub(super) facing: DVec3,
    /// Flat, the reader's right.
    pub(super) right: DVec3,
    /// How high its plate's foot is.
    pub(super) plate_foot: f64,
    /// A second plate on the post's back, for the other way's traffic.
    pub(super) back_to_back: bool,
}

/// One milepost showing `lines`, standing as `stand` says, its gravel on
/// the ground as `ground` reads it.
pub(super) fn milepost(
    made: &mut Made,
    size: Size,
    lines: &[Line],
    stand: Stand,
    ground: &dyn Fn(DVec2) -> Option<f64>,
) {
    let Stand {
        foot,
        facing,
        right,
        plate_foot,
        back_to_back,
    } = stand;
    let tall = lines.len() as f64 * f64::from(size.line()) * INCH;
    let top = plate_foot + tall;
    // The post: a U-channel, its web against the plate, its flanges and
    // their lips reaching back.
    let back = -facing;
    let from = |x: f64, d: f64| foot + right * (x * MM) + back * (d * MM);
    let post_from = foot.y - 0.15;
    let post_to = top - INCH;
    let upright = |at: DVec3, half: [f64; 2]| {
        steel::bar(
            DVec3::new(at.x, post_from, at.z),
            DVec3::new(at.x, post_to, at.z),
            right,
            half.map(|h| h * MM),
            half.map(|h| h * MM),
            0.0,
            0.15,
        )
    };
    let [web, web_thick] = WEB;
    add(
        &mut made.posts,
        upright(from(0.0, web_thick / 2.0), [web / 2.0, web_thick / 2.0]),
    );
    for s in [-1.0, 1.0] {
        let x = s * (web / 2.0 - web_thick / 2.0);
        add(
            &mut made.posts,
            upright(from(x, FLANGE / 2.0), [web_thick / 2.0, FLANGE / 2.0]),
        );
        let x = s * (web / 2.0 + LIP / 2.0 - web_thick / 2.0);
        add(
            &mut made.posts,
            upright(
                from(x, FLANGE - web_thick / 2.0),
                [LIP / 2.0, web_thick / 2.0],
            ),
        );
    }
    // The plate on the front, and one on the back facing the other way.
    let mut plates = vec![(foot, facing, right)];
    if back_to_back {
        plates.push((foot + back * (FLANGE * MM), back, -right));
    }
    for (behind, out, across) in plates {
        let face_at = DVec3::new(behind.x, plate_foot, behind.z) + out * (PLATE * MM);
        plate(made, size, lines, face_at, out, across, !back_to_back);
        // Its two bolts, an inch in from its top and its foot.
        for y in [INCH, tall - INCH] {
            add(
                &mut made.bolts,
                steel::bolt_head(
                    face_at + DVec3::Y * y,
                    out,
                    BOLT[0] * MM,
                    BOLT[1] * MM,
                    [0.5, 0.4],
                ),
            );
        }
    }
    gravel(made, foot, right, ground);
}

/// A plate showing `lines`, its face's foot-middle at `at` facing `out`,
/// `across` the reader's right: its face cut from the atlas, its edge
/// and (`with_back`, unless another plate backs onto it) its bare back.
fn plate(
    made: &mut Made,
    size: Size,
    lines: &[Line],
    at: DVec3,
    out: DVec3,
    across: DVec3,
    with_back: bool,
) {
    let (_, middle) = atlas_layout(size);
    let (_, uv) = atlas(size);
    let (w, h) = (f64::from(size.width()), f64::from(size.line()));
    let tall = lines.len() as f64 * h;
    let world = |p: DVec2| at + across * (p.x * INCH) + DVec3::Y * (p.y * INCH);
    for (k, &line) in lines.iter().enumerate() {
        let (y1, y0) = (tall - k as f64 * h, tall - (k + 1) as f64 * h);
        let outline = strip(w, y0, y1, line == Line::Mile, line.last());
        let centre = middle(line.index());
        let mid = (y0 + y1) / 2.0;
        let points: Vec<DVec3> = outline.iter().map(|&p| world(p)).collect();
        let uvs: Vec<[f32; 2]> = outline
            .iter()
            .map(|p| uv.at(centre + Vec2::new(p.x as f32, (p.y - mid) as f32)))
            .collect();
        fan(&mut made.faces, &points, out, &uvs);
    }
    // The edge all round, and the bare aluminium behind.
    let whole = strip(w, 0.0, tall, true, true);
    let thick = -out * (PLATE * MM);
    let n = whole.len();
    for k in 0..n {
        let (a, b) = (world(whole[k]), world(whole[(k + 1) % n]));
        let mid = (whole[k] + whole[(k + 1) % n]) / 2.0 - DVec2::new(0.0, tall / 2.0);
        let normal = (across * mid.x + DVec3::Y * mid.y).normalize_or_zero();
        let quad = [a, b, b + thick, a + thick];
        steel::face(&mut made.plates, &quad, normal, &[[0.0, 0.0]; 4]);
    }
    if with_back {
        let points: Vec<DVec3> = whole.iter().map(|&p| world(p) + thick).collect();
        let uvs: Vec<[f64; 2]> = whole.iter().map(|p| [p.x * INCH, p.y * INCH]).collect();
        steel::face(&mut made.plates, &points, -out, &uvs);
    }
}

/// A line's outline on its plate, inches (X across from the middle, Y
/// up from the plate's foot), from `y0` up to `y1` and `w` across,
/// anticlockwise: its top corners rounded on the plate's first line and
/// its foot's on its last.
fn strip(w: f64, y0: f64, y1: f64, round_top: bool, round_foot: bool) -> Vec<DVec2> {
    let r = f64::from(CORNER);
    let half = w / 2.0;
    let corner = |centre: DVec2, from: f64| {
        (0..=4).map(move |k| {
            let a = from + std::f64::consts::FRAC_PI_2 * f64::from(k) / 4.0;
            centre + DVec2::new(a.cos(), a.sin()) * r
        })
    };
    let mut out = Vec::new();
    if round_foot {
        out.extend(corner(DVec2::new(-half + r, y0 + r), std::f64::consts::PI));
        out.extend(corner(
            DVec2::new(half - r, y0 + r),
            1.5 * std::f64::consts::PI,
        ));
    } else {
        out.extend([DVec2::new(-half, y0), DVec2::new(half, y0)]);
    }
    if round_top {
        out.extend(corner(DVec2::new(half - r, y1 - r), 0.0));
        out.extend(corner(
            DVec2::new(-half + r, y1 - r),
            std::f64::consts::FRAC_PI_2,
        ));
    } else {
        out.extend([DVec2::new(half, y1), DVec2::new(-half, y1)]);
    }
    out
}

/// A flat convex polygon `points` facing `normal`, as a fan, its texture
/// coordinates `uvs` as they are.
fn fan(body: &mut Body, points: &[DVec3], normal: DVec3, uvs: &[[f32; 2]]) {
    let base = body.positions.len() as u32;
    for (p, &t) in points.iter().zip(uvs) {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push(t);
    }
    let turning = (1..points.len() - 1)
        .map(|k| (points[k] - points[0]).cross(points[k + 1] - points[0]))
        .sum::<DVec3>()
        .dot(normal);
    for k in 1..points.len() as u32 - 1 {
        if turning > 0.0 {
            body.indices.extend([base, base + k, base + k + 1]);
        } else {
            body.indices.extend([base, base + k + 1, base + k]);
        }
    }
}

/// The patch of gravel round a post's foot at `foot`, lying on the ground
/// as `ground` reads it: a low ragged mound with loose stones on it, and
/// dry grass coming up round its edge.
fn gravel(made: &mut Made, foot: DVec3, right: DVec3, ground: &dyn Fn(DVec2) -> Option<f64>) {
    const SIDES: usize = 12;
    const RINGS: usize = 3;
    let hash = |k: f64| {
        let seed = (foot.x * 12.9898 + foot.z * 78.233 + k * 37.719).sin() * 43_758.545;
        seed.fract().abs()
    };
    let along = DVec3::new(right.z, 0.0, -right.x);
    let ground_y = |p: DVec3| ground(DVec2::new(p.x, p.z)).unwrap_or(foot.y);
    let flat = |angle: f64, r: f64| foot + (right * angle.cos() + along * angle.sin()) * r;
    let phase = hash(1.0) * std::f64::consts::TAU;
    let reach = |angle: f64, k: usize| {
        GRAVEL * (0.9 + 0.12 * (3.0 * angle + phase).sin() + 0.12 * (hash(10.0 + k as f64) - 0.5))
    };
    let mut positions = vec![DVec3::new(foot.x, ground_y(foot) + 0.05, foot.z)];
    for ring in 1..=RINGS {
        let t = ring as f64 / RINGS as f64;
        for k in 0..SIDES {
            let angle = std::f64::consts::TAU * k as f64 / SIDES as f64;
            let p = flat(angle, t * reach(angle, k));
            let lump = 0.02 * (hash(100.0 + (ring * SIDES + k) as f64) - 0.5);
            let heap = 0.05 * (1.0 - t * t) + lump - 0.025 * t * t;
            positions.push(DVec3::new(p.x, ground_y(p) + heap, p.z));
        }
    }
    let index = |ring: usize, k: usize| {
        if ring == 0 {
            0
        } else {
            1 + (ring - 1) * SIDES + k % SIDES
        }
    };
    let mut triangles = Vec::new();
    for k in 0..SIDES {
        triangles.push([0, index(1, k), index(1, k + 1)]);
        for ring in 1..RINGS {
            let (a, b) = (index(ring, k), index(ring, k + 1));
            let (c, d) = (index(ring + 1, k + 1), index(ring + 1, k));
            triangles.push([a, d, c]);
            triangles.push([a, c, b]);
        }
    }
    add(&mut made.gravel, smooth_up(&positions, &mut triangles));
    for k in 0..10 {
        let angle = hash(200.0 + k as f64) * std::f64::consts::TAU;
        let r = 0.2 + 0.75 * hash(300.0 + k as f64);
        let p = flat(angle, r * GRAVEL);
        let size = 0.03 + 0.04 * hash(400.0 + k as f64);
        add(
            &mut made.gravel,
            clod(
                DVec3::new(p.x, ground_y(p) + 0.04 * (1.0 - r * r), p.z),
                size,
                hash(500.0 + k as f64),
            ),
        );
    }
    for k in 0..5 {
        let angle = (k as f64 + hash(600.0 + k as f64)) / 5.0 * std::f64::consts::TAU;
        let p = flat(angle, GRAVEL * (0.95 + 0.25 * hash(700.0 + k as f64)));
        let base = DVec3::new(p.x, ground_y(p) - 0.02, p.z);
        for blade in 0..5 {
            let turn =
                (blade as f64 + hash(800.0 + (k * 5 + blade) as f64)) / 5.0 * std::f64::consts::TAU;
            let lean = DVec3::new(turn.cos(), 0.0, turn.sin());
            let tall = 0.35 + 0.4 * hash(900.0 + (k * 5 + blade) as f64);
            add(&mut made.grass, grass_blade(base + lean * 0.04, lean, tall));
        }
    }
}
