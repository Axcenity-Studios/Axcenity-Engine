//! The signs a RoadSign can be, after the MUTCD's sign book: each plate's
//! shape, its size in inches (the conventional road size), and its face,
//! drawn in the book's colours with the wording it really carries.
//!
//! Faces are drawn once for each sign, text and direction and kept, so a
//! street of the same signs shares one picture.

mod transit;
pub(crate) use transit::{
    Badge, BoardRow, arrival_board, bus_stop_flag, headsign, station_pylon,
};

use super::canvas::{
    Canvas, Rgb, UvMap, circle, curve, cut_at, inset, mirrored, moved, rect, regular, rounded,
    scaled, text_width,
};
use axcenity_assets::Image;
use glam::Vec2;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_4, FRAC_PI_8, PI};
use std::sync::{Arc, Mutex};

// The sheeting colours (sRGB), near the FHWA's colour boxes.
pub(crate) const RED: Rgb = [0.72, 0.07, 0.11];
pub(crate) const WHITE: Rgb = [0.95, 0.95, 0.93];
pub(crate) const BLACK: Rgb = [0.035, 0.035, 0.04];
pub(crate) const YELLOW: Rgb = [0.99, 0.77, 0.0];
pub(crate) const ORANGE: Rgb = [0.97, 0.43, 0.06];
pub(crate) const GREEN: Rgb = [0.0, 0.40, 0.25];
pub(crate) const BLUE: Rgb = [0.0, 0.23, 0.52];
/// Fluorescent yellow-green, for school and pedestrian signs.
pub(crate) const YELLOW_GREEN: Rgb = [0.77, 0.92, 0.06];

/// Pixels an inch a face is drawn at (a 30 inch sign is about 500 across).
const PIXELS_AN_INCH: f32 = 16.0;

/// What a RoadSign shows: its `Sign` (`Enum.RoadSignKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Stop,
    Yield,
    SpeedLimit,
    DoNotEnter,
    OneWay,
    NoLeftTurn,
    NoRightTurn,
    NoUTurn,
    NoParking,
    RoadClosed,
    Regulatory,
    Turn,
    Curve,
    Chevron,
    StopAhead,
    SignalAhead,
    PedestrianCrossing,
    SchoolCrossing,
    RailroadAhead,
    Warning,
    RoadWorkAhead,
    Workers,
    RoadClosedAhead,
    OneLaneRoadAhead,
    BePreparedToStop,
    Detour,
    WorkZone,
    StreetName,
    Interstate,
    USRoute,
    StateRoute,
    Guide,
    Crossbuck,
}

impl Kind {
    /// Every kind, in `Enum.RoadSignKind`'s order.
    pub const ALL: [Kind; 33] = [
        Kind::Stop,
        Kind::Yield,
        Kind::SpeedLimit,
        Kind::DoNotEnter,
        Kind::OneWay,
        Kind::NoLeftTurn,
        Kind::NoRightTurn,
        Kind::NoUTurn,
        Kind::NoParking,
        Kind::RoadClosed,
        Kind::Regulatory,
        Kind::Turn,
        Kind::Curve,
        Kind::Chevron,
        Kind::StopAhead,
        Kind::SignalAhead,
        Kind::PedestrianCrossing,
        Kind::SchoolCrossing,
        Kind::RailroadAhead,
        Kind::Warning,
        Kind::RoadWorkAhead,
        Kind::Workers,
        Kind::RoadClosedAhead,
        Kind::OneLaneRoadAhead,
        Kind::BePreparedToStop,
        Kind::Detour,
        Kind::WorkZone,
        Kind::StreetName,
        Kind::Interstate,
        Kind::USRoute,
        Kind::StateRoute,
        Kind::Guide,
        Kind::Crossbuck,
    ];

    /// The kind named `name` (an `Enum.RoadSignKind` item); a stop sign
    /// for a name it doesn't know.
    pub fn named(name: &str) -> Kind {
        Kind::ALL
            .into_iter()
            .find(|kind| format!("{kind:?}") == name)
            .unwrap_or(Kind::Stop)
    }

    /// What the face says when its `Text` is empty: the sign's usual
    /// wording.
    fn default_text(self) -> &'static str {
        match self {
            Kind::SpeedLimit => "25",
            Kind::Regulatory => "KEEP|RIGHT",
            Kind::Warning => "SLOW",
            Kind::WorkZone => "ROAD|WORK|1000 FT",
            Kind::StreetName => "Main St",
            Kind::Interstate => "95",
            Kind::USRoute => "1",
            Kind::StateRoute => "7",
            Kind::Guide => "EXIT 12",
            _ => "",
        }
    }

    /// The family its colours come from, for a plaque under it.
    fn family(self) -> Family {
        match self {
            Kind::Stop
            | Kind::Yield
            | Kind::SpeedLimit
            | Kind::DoNotEnter
            | Kind::OneWay
            | Kind::NoLeftTurn
            | Kind::NoRightTurn
            | Kind::NoUTurn
            | Kind::NoParking
            | Kind::RoadClosed
            | Kind::Regulatory
            | Kind::Crossbuck => Family::Regulatory,
            Kind::PedestrianCrossing | Kind::SchoolCrossing => Family::School,
            Kind::RoadWorkAhead
            | Kind::Workers
            | Kind::RoadClosedAhead
            | Kind::OneLaneRoadAhead
            | Kind::BePreparedToStop
            | Kind::Detour
            | Kind::WorkZone => Family::WorkZone,
            Kind::StreetName
            | Kind::Interstate
            | Kind::USRoute
            | Kind::StateRoute
            | Kind::Guide => Family::Guide,
            _ => Family::Warning,
        }
    }
}

/// A sign family's ground and legend colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Regulatory,
    Warning,
    School,
    WorkZone,
    Guide,
}

impl Family {
    fn colors(self) -> (Rgb, Rgb) {
        match self {
            Family::Regulatory => (WHITE, BLACK),
            Family::Warning => (YELLOW, BLACK),
            Family::School => (YELLOW_GREEN, BLACK),
            Family::WorkZone => (ORANGE, BLACK),
            Family::Guide => (GREEN, WHITE),
        }
    }
}

/// The small plate under a sign (`Plaque`, `Enum.RoadSignPlaque`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plaque {
    None,
    /// R1-3P, under a stop sign.
    AllWay,
    /// W16-9P, under a warning sign.
    Ahead,
    /// The sign's own `PlaqueText`, in its family's colours.
    Text,
}

impl Plaque {
    pub fn named(name: &str) -> Plaque {
        match name {
            "AllWay" => Plaque::AllWay,
            "Ahead" => Plaque::Ahead,
            "Text" => Plaque::Text,
            _ => Plaque::None,
        }
    }
}

/// Everything a sign's plates are drawn from.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub kind: Kind,
    /// Its `Text`: a speed, a street, a route number or the lines of a
    /// sign that says what you write (split at `|` or a new line).
    pub text: String,
    /// The second street, on a street name sign's upper blade.
    pub cross_street: String,
    /// Which way its arrow, curve or figure points: right unless `left`.
    pub left: bool,
    pub plaque: Plaque,
    pub plaque_text: String,
    /// Pedestrian and school signs in fluorescent yellow-green (true) or
    /// yellow, the older sign with its crosswalk lines.
    pub fluorescent: bool,
}

/// A plate's shape and face.
pub(crate) struct Face {
    /// Its edge, inches round its middle, anticlockwise, corners rounded.
    pub outline: Vec<Vec2>,
    /// How big it is, inches.
    pub size: Vec2,
    pub image: Arc<Image>,
    pub uv: UvMap,
    /// Where it's bolted to its post, inches round its middle.
    pub bolts: Vec<Vec2>,
    /// Printed on both sides (a street name blade).
    pub two_faced: bool,
}

/// One plate where it hangs on its sign.
pub(crate) struct Plate {
    pub face: Arc<Face>,
    /// Its middle, inches from the top of the sign, on the post's line.
    pub at: Vec2,
    /// Turned this far (radians) round its middle in its own plane.
    pub turn: f32,
    /// Turned a quarter round the post (the cross street's blade).
    pub quarter: bool,
    /// Inches in front of the plates behind it.
    pub forward: f32,
}

/// A whole sign's plates.
pub(crate) struct Stack {
    pub plates: Vec<Plate>,
    /// Inches below the sign's top the post ends (negative).
    pub post_top: f32,
    /// The plates stand on the post's top in brackets (street names), not
    /// bolted to its face; each bracket's middle, inches from the top.
    pub brackets: Option<Vec<f32>>,
}

/// The plates `spec` makes, faces drawn (or found already drawn).
pub(crate) fn stack(spec: &Spec) -> Stack {
    match spec.kind {
        Kind::StreetName => street_names(spec),
        Kind::Crossbuck => crossbuck(),
        _ => {
            let main = face(spec);
            let main_width = main.size.x;
            let mut plates = Vec::new();
            let h = main.size.y;
            let top_bolt = main.bolts.iter().map(|b| b.y).fold(f32::MIN, f32::max);
            let post_top = -h / 2.0 + top_bolt + 1.5;
            plates.push(Plate {
                face: main,
                at: Vec2::new(0.0, -h / 2.0),
                turn: 0.0,
                quarter: false,
                forward: 0.0,
            });
            if let Some(plaque) = plaque(spec, main_width) {
                let ph = plaque.size.y;
                plates.push(Plate {
                    face: plaque,
                    at: Vec2::new(0.0, -h - 1.0 - ph / 2.0),
                    turn: 0.0,
                    quarter: false,
                    forward: 0.0,
                });
            }
            Stack {
                plates,
                post_top: post_top.min(-0.5),
                brackets: None,
            }
        }
    }
}

/// `text`'s lines (split at `|` or a new line, trimmed, empty ones left
/// out), or `default`'s when it has none; in capitals when `caps`.
fn lines_of(text: &str, default: &str, caps: bool) -> Vec<String> {
    let split = |text: &str| -> Vec<String> {
        text.split(['|', '\n'])
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| {
                if caps {
                    line.to_uppercase()
                } else {
                    line.to_owned()
                }
            })
            .collect()
    };
    let lines = split(text);
    if lines.is_empty() {
        split(default)
    } else {
        lines
    }
}

/// Faces already drawn, by what they show.
fn drawn() -> &'static Mutex<HashMap<String, Arc<Face>>> {
    static DRAWN: std::sync::OnceLock<Mutex<HashMap<String, Arc<Face>>>> =
        std::sync::OnceLock::new();
    DRAWN.get_or_init(Default::default)
}

/// The face keyed `key`, drawn by `draw` the first time.
fn kept(key: String, draw: impl FnOnce() -> Drawn) -> Arc<Face> {
    // Drawn again with words once the font is here.
    let key = format!("{}|{key}", super::canvas::has_font());
    if let Some(face) = drawn().lock().ok().and_then(|d| d.get(&key).cloned()) {
        return face;
    }
    let made = draw();
    let face = Arc::new(Face {
        size: made.size,
        image: Arc::new(made.canvas.image()),
        uv: made.canvas.uv_map(),
        outline: made.outline,
        bolts: made.bolts,
        two_faced: made.two_faced,
    });
    if let Ok(mut d) = drawn().lock() {
        // A few hundred faces at most; past that, start again.
        if d.len() > 256 {
            d.clear();
        }
        d.insert(key, face.clone());
    }
    face
}

/// A face as drawn, before it's kept.
struct Drawn {
    outline: Vec<Vec2>,
    size: Vec2,
    canvas: Canvas,
    bolts: Vec<Vec2>,
    two_faced: bool,
}

impl Drawn {
    fn new(outline: Vec<Vec2>, size: Vec2, canvas: Canvas, bolts: Vec<Vec2>) -> Drawn {
        Drawn {
            outline,
            size,
            canvas,
            bolts,
            two_faced: false,
        }
    }
}

/// A blank face `size` inches, all `ground`.
fn canvas(size: Vec2, ground: Rgb) -> Canvas {
    let longest = (size.x.max(size.y) * PIXELS_AN_INCH).clamp(256.0, 1024.0) as u32;
    Canvas::new(size, longest, ground)
}

/// Bolts on the post's line `inset` inches in from the top and bottom of a
/// plate `h` tall.
fn bolts(h: f32, inset: f32) -> Vec<Vec2> {
    vec![
        Vec2::new(0.0, h / 2.0 - inset),
        Vec2::new(0.0, -h / 2.0 + inset),
    ]
}

/// A band `width` wide, `margin` in from the edge of `base` (a sharp
/// convex outline whose corners the plate rounds to `radius`).
fn border(c: &mut Canvas, base: &[Vec2], radius: f32, margin: f32, width: f32, color: Rgb) {
    let outer = rounded(&inset(base, margin), (radius - margin).max(0.0));
    let inner = rounded(
        &inset(base, margin + width),
        (radius - margin - width).max(0.0),
    );
    c.fill(&[outer], &[inner], color);
}

/// A rectangle `size` round the middle.
fn rect_of(size: Vec2) -> Vec<Vec2> {
    rect(-size / 2.0, size / 2.0)
}

/// A rectangular sign `size` inches in `ground`, corners `radius`, with a
/// `legend` border, ready for its legend.
fn panel(size: Vec2, radius: f32, ground: Rgb, legend: Rgb) -> (Vec<Vec2>, Canvas) {
    let base = rect_of(size);
    let mut c = canvas(size, ground);
    let (margin, width) = border_widths(size.x.min(size.y));
    border(&mut c, &base, radius, margin, width, legend);
    (rounded(&base, radius), c)
}

/// A border's margin and width for a sign this many inches across (its
/// shorter side): the sign book's 3/8 in and 5/8 in on a 24 in sign.
fn border_widths(across: f32) -> (f32, f32) {
    let k = (across / 24.0).clamp(0.4, 2.0);
    (0.375 * k, 0.625 * k)
}

/// A diamond warning sign `side` inches on a side, in `ground`, black
/// border: its outline and canvas, and how far its corners are from its
/// middle.
fn diamond(side: f32, ground: Rgb) -> (Vec<Vec2>, Canvas, f32) {
    let d = side * std::f32::consts::SQRT_2 / 2.0;
    let base = regular(Vec2::ZERO, 4, d, PI / 2.0);
    let size = Vec2::splat(2.0 * d);
    let mut c = canvas(size, ground);
    let radius = side / 16.0;
    let (margin, width) = border_widths(side);
    border(&mut c, &base, radius, margin, width, BLACK);
    (rounded(&base, radius), c, d)
}

/// Writes `lines` across a diamond whose corners are `d` from its middle,
/// each line as wide as the diamond allows there.
fn diamond_lines(c: &mut Canvas, lines: &[String], d: f32, cap: f32, gap: f32, color: Rgb) {
    let count = lines.len() as f32;
    let tall = count * cap + (count - 1.0).max(0.0) * gap;
    let mut foot = tall / 2.0 - cap;
    for line in lines {
        let far = foot.abs().max((foot + cap).abs());
        let widest = (2.0 * (d - far) - 0.25 * d).max(cap);
        c.text(line, Vec2::new(0.0, foot), cap, widest, color);
        foot -= cap + gap;
    }
}

/// An arrow along `path` (inches), its shaft `width` wide, its head
/// `head` long and `spread` across at the path's end.
fn arrow(c: &mut Canvas, path: &[Vec2], width: f32, head: f32, spread: f32, color: Rgb) {
    let n = path.len();
    if n < 2 {
        return;
    }
    let tip = path[n - 1];
    let along = (tip - path[n - 2]).normalize_or_zero();
    let back = tip - along * head;
    let mut shaft = path[..n - 1].to_vec();
    shaft.push(back + along * 0.2);
    c.stroke(&shaft, width, false, color);
    let side = along.perp() * (spread / 2.0);
    c.fill(&[vec![tip, back - side, back + side]], &[], color);
}

/// A walking figure `scale` times a 22 inch one, its middle at `at`,
/// facing right (left when `left`).
pub(crate) fn walker(c: &mut Canvas, at: Vec2, scale: f32, left: bool, color: Rgb) {
    let place = |p: Vec2| {
        let p = if left { Vec2::new(-p.x, p.y) } else { p };
        at + p * scale
    };
    let line = |c: &mut Canvas, points: &[(f32, f32)], width: f32| {
        let points: Vec<Vec2> = points
            .iter()
            .map(|&(x, y)| place(Vec2::new(x, y)))
            .collect();
        c.stroke(&points, width * scale, true, color);
    };
    c.fill(
        &[circle(place(Vec2::new(1.4, 8.8)), 2.3 * scale)],
        &[],
        color,
    );
    line(c, &[(0.8, 5.6), (-0.4, -1.4)], 3.8);
    line(c, &[(-0.4, -1.6), (-2.6, -5.6), (-5.4, -10.4)], 2.8);
    line(c, &[(-0.4, -1.6), (2.4, -5.8), (3.6, -10.6)], 2.8);
    line(c, &[(0.4, 4.8), (-2.6, 1.8), (-4.6, -1.0)], 2.2);
    line(c, &[(0.8, 4.8), (3.6, 2.0), (5.0, -1.2)], 2.2);
}

/// A red ring with the prohibition slash (upper left to lower right),
/// `r` inches round the middle.
fn prohibited(c: &mut Canvas, r: f32) {
    let w = r * 0.22;
    c.fill(&[circle(Vec2::ZERO, r)], &[circle(Vec2::ZERO, r - w)], RED);
    let along = Vec2::new(1.0, -1.0).normalize();
    let side = along.perp() * (w / 2.0);
    let reach = along * (r - w * 0.5);
    c.fill(
        &[vec![
            -reach - side,
            reach - side,
            reach + side,
            -reach + side,
        ]],
        &[],
        RED,
    );
}

/// The main plate.
fn face(spec: &Spec) -> Arc<Face> {
    let caps = !matches!(spec.kind, Kind::StreetName);
    let text = lines_of(&spec.text, spec.kind.default_text(), caps).join("|");
    let key = format!(
        "{:?}|{}|{}|{}",
        spec.kind, spec.left, spec.fluorescent, text
    );
    let lines: Vec<String> = text.split('|').map(str::to_owned).collect();
    let (left, fluorescent) = (spec.left, spec.fluorescent);
    kept(key, || draw(spec.kind, &lines, left, fluorescent))
}

fn draw(kind: Kind, lines: &[String], left: bool, fluorescent: bool) -> Drawn {
    let school = if fluorescent { YELLOW_GREEN } else { YELLOW };
    let flip = |points: Vec<Vec2>| if left { mirrored(&points) } else { points };
    match kind {
        Kind::Stop => {
            // R1-1: 30 in octagon, white border, 10 in STOP.
            let r = 15.0 / (FRAC_PI_8).cos();
            let base = regular(Vec2::ZERO, 8, r, FRAC_PI_8);
            let radius = 1.875;
            let mut c = canvas(Vec2::splat(30.0), RED);
            border(&mut c, &base, radius, 0.5, 0.75, WHITE);
            c.text("STOP", Vec2::new(0.0, -5.0), 10.0, 24.0, WHITE);
            Drawn::new(
                rounded(&base, radius),
                Vec2::splat(30.0),
                c,
                bolts(30.0, 1.5),
            )
        }
        Kind::Yield => {
            // R1-2: 36 in triangle point down, red band, YIELD in red.
            let h = 36.0 * 3f32.sqrt() / 2.0;
            let base = vec![
                Vec2::new(-18.0, h / 2.0),
                Vec2::new(0.0, -h / 2.0),
                Vec2::new(18.0, h / 2.0),
            ];
            let radius = 2.25;
            let mut c = canvas(Vec2::new(36.0, h), WHITE);
            border(&mut c, &base, radius, 0.0, 4.5, RED);
            c.text("YIELD", Vec2::new(0.0, h / 2.0 - 10.6), 4.6, 12.5, RED);
            Drawn::new(
                rounded(&base, radius),
                Vec2::new(36.0, h),
                c,
                vec![
                    Vec2::new(0.0, h / 2.0 - 2.25),
                    Vec2::new(0.0, -h / 2.0 + 6.0),
                ],
            )
        }
        Kind::SpeedLimit => {
            // R2-1: 24 x 30, SPEED LIMIT 4 in, the number 10 in.
            let size = Vec2::new(24.0, 30.0);
            let (outline, mut c) = panel(size, 1.5, WHITE, BLACK);
            c.text("SPEED", Vec2::new(0.0, 8.5), 4.0, 19.0, BLACK);
            c.text("LIMIT", Vec2::new(0.0, 2.5), 4.0, 19.0, BLACK);
            c.text(&lines[0], Vec2::new(0.0, -11.0), 10.0, 19.0, BLACK);
            Drawn::new(outline, size, c, bolts(30.0, 1.25))
        }
        Kind::DoNotEnter => {
            // R5-1: 30 in square, red disc, white bar.
            let size = Vec2::splat(30.0);
            let mut c = canvas(size, WHITE);
            c.fill(&[circle(Vec2::ZERO, 14.4)], &[], RED);
            c.fill(&[rounded(&rect_of(Vec2::new(22.5, 4.5)), 0.4)], &[], WHITE);
            c.text("DO NOT", Vec2::new(0.0, 4.4), 4.0, 18.0, WHITE);
            c.text("ENTER", Vec2::new(0.0, -8.4), 4.0, 18.0, WHITE);
            Drawn::new(rounded(&rect_of(size), 1.875), size, c, bolts(30.0, 0.9))
        }
        Kind::OneWay => {
            // R6-1: 36 x 12, black, a white arrow with ONE WAY in it.
            let size = Vec2::new(36.0, 12.0);
            let mut c = canvas(size, BLACK);
            let (margin, width) = border_widths(12.0);
            border(&mut c, &rect_of(size), 0.75, margin, width, WHITE);
            let shaft = [
                Vec2::new(-15.0, -2.9),
                Vec2::new(8.0, -2.9),
                Vec2::new(8.0, -4.6),
                Vec2::new(15.8, 0.0),
                Vec2::new(8.0, 4.6),
                Vec2::new(8.0, 2.9),
                Vec2::new(-15.0, 2.9),
            ];
            c.fill(&[flip(shaft.to_vec())], &[], WHITE);
            let x = if left { 3.0 } else { -3.0 };
            c.text("ONE WAY", Vec2::new(x, -1.75), 3.5, 21.0, BLACK);
            Drawn::new(
                rounded(&rect_of(size), 0.75),
                size,
                c,
                vec![Vec2::new(-12.0, 0.0), Vec2::new(12.0, 0.0)],
            )
        }
        Kind::NoLeftTurn | Kind::NoRightTurn | Kind::NoUTurn => {
            // R3-2, R3-1, R3-4: 24 in square, black arrow, red ring.
            let size = Vec2::splat(24.0);
            let (outline, mut c) = panel(size, 1.5, WHITE, BLACK);
            let path: Vec<Vec2> = match kind {
                Kind::NoUTurn => {
                    let mut path = vec![Vec2::new(4.0, -7.5), Vec2::new(4.0, 1.0)];
                    path.extend((1..12).map(|i| {
                        let a = PI * i as f32 / 12.0;
                        Vec2::new(0.25, 1.0) + Vec2::new(a.cos(), a.sin()) * 3.75
                    }));
                    path.extend([Vec2::new(-3.5, 1.0), Vec2::new(-3.5, -6.5)]);
                    path
                }
                _ => vec![
                    Vec2::new(3.0, -8.0),
                    Vec2::new(3.0, 1.5),
                    Vec2::new(-6.5, 1.5),
                ],
            };
            let right = kind == Kind::NoRightTurn;
            let path = if right { mirrored(&path) } else { path };
            arrow(&mut c, &path, 2.6, 4.2, 7.0, BLACK);
            prohibited(&mut c, 10.25);
            Drawn::new(outline, size, c, bolts(24.0, 1.25))
        }
        Kind::NoParking => {
            // R8-3: 24 in square, P under a red ring.
            let size = Vec2::splat(24.0);
            let (outline, mut c) = panel(size, 1.5, WHITE, BLACK);
            c.text("P", Vec2::new(0.0, -6.5), 13.0, 12.0, BLACK);
            prohibited(&mut c, 10.25);
            Drawn::new(outline, size, c, bolts(24.0, 1.25))
        }
        Kind::RoadClosed => {
            // R11-2: 48 x 30.
            let size = Vec2::new(48.0, 30.0);
            let (outline, mut c) = panel(size, 1.875, WHITE, BLACK);
            c.lines(&["ROAD", "CLOSED"], (0.0, 0.0), 7.0, 4.5, 42.0, BLACK);
            Drawn::new(outline, size, c, bolts(30.0, 1.5))
        }
        Kind::Regulatory => {
            let size = Vec2::new(24.0, 30.0);
            let (outline, mut c) = panel(size, 1.5, WHITE, BLACK);
            let lines: Vec<&str> = lines.iter().map(String::as_str).take(5).collect();
            let cap = if lines.len() > 3 { 3.0 } else { 4.0 };
            c.lines(&lines, (0.0, 0.0), cap, cap * 0.6, 20.0, BLACK);
            Drawn::new(outline, size, c, bolts(30.0, 1.25))
        }
        Kind::Turn | Kind::Curve => {
            // W1-1, W1-2: 30 in diamond.
            let (outline, mut c, d) = diamond(30.0, YELLOW);
            let path = if kind == Kind::Turn {
                vec![
                    Vec2::new(-4.5, -11.0),
                    Vec2::new(-4.5, 3.5),
                    Vec2::new(10.5, 3.5),
                ]
            } else {
                curve(
                    Vec2::new(-4.5, -12.0),
                    Vec2::new(-4.5, 4.0),
                    Vec2::new(7.5, 9.0),
                    16,
                )
            };
            arrow(&mut c, &flip(path), 3.4, 5.5, 9.5, BLACK);
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 3.5))
        }
        Kind::Chevron => {
            // W1-8: 18 x 24.
            let size = Vec2::new(18.0, 24.0);
            let (outline, mut c) = panel(size, 1.125, YELLOW, BLACK);
            let chevron = vec![
                Vec2::new(-5.5, 9.5),
                Vec2::new(0.5, 9.5),
                Vec2::new(6.5, 0.0),
                Vec2::new(0.5, -9.5),
                Vec2::new(-5.5, -9.5),
                Vec2::new(0.5, 0.0),
            ];
            c.fill(&[flip(chevron)], &[], BLACK);
            Drawn::new(outline, size, c, bolts(24.0, 1.25))
        }
        Kind::StopAhead => {
            // W3-1: an arrow up to a red octagon.
            let (outline, mut c, d) = diamond(30.0, YELLOW);
            arrow(
                &mut c,
                &[Vec2::new(0.0, -13.0), Vec2::new(0.0, -0.5)],
                3.4,
                5.0,
                9.0,
                BLACK,
            );
            let r = 5.8 / FRAC_PI_8.cos();
            let octagon = moved(&regular(Vec2::ZERO, 8, r, FRAC_PI_8), Vec2::new(0.0, 6.5));
            c.fill(&[rounded(&octagon, 0.4)], &[], WHITE);
            c.fill(&[rounded(&inset(&octagon, 0.45), 0.3)], &[], RED);
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 3.5))
        }
        Kind::SignalAhead => {
            // W3-3: a signal head, red over yellow over green.
            let (outline, mut c, d) = diamond(30.0, YELLOW);
            c.fill(&[rounded(&rect_of(Vec2::new(8.0, 19.5)), 1.2)], &[], BLACK);
            for (y, color) in [(5.8, RED), (0.0, YELLOW), (-5.8, [0.0, 0.62, 0.38])] {
                c.fill(&[circle(Vec2::new(0.0, y), 2.4)], &[], color);
            }
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 3.5))
        }
        Kind::PedestrianCrossing => {
            // W11-2: a person walking; yellow, it's the older sign, the
            // walker on a crosswalk's lines.
            let (outline, mut c, d) = diamond(30.0, school);
            if fluorescent {
                walker(&mut c, Vec2::new(0.0, -0.2), 1.0, left, BLACK);
            } else {
                walker(&mut c, Vec2::new(0.0, 1.2), 0.92, left, BLACK);
                for (y, half) in [(-10.4, 8.0), (-12.6, 6.0)] {
                    c.fill(
                        &[rect(Vec2::new(-half, y - 0.45), Vec2::new(half, y + 0.45))],
                        &[],
                        BLACK,
                    );
                }
            }
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 3.5))
        }
        Kind::SchoolCrossing => {
            // S1-1: 36 in pentagon, two children walking.
            let size = Vec2::splat(36.0);
            let base = vec![
                Vec2::new(-18.0, -18.0),
                Vec2::new(18.0, -18.0),
                Vec2::new(18.0, 2.0),
                Vec2::new(0.0, 18.0),
                Vec2::new(-18.0, 2.0),
            ];
            let mut c = canvas(size, school);
            let (margin, width) = border_widths(36.0);
            border(&mut c, &base, 2.25, margin, width, BLACK);
            walker(&mut c, Vec2::new(-4.5, -2.5), 0.85, left, BLACK);
            walker(&mut c, Vec2::new(5.5, -5.0), 0.65, left, BLACK);
            Drawn::new(rounded(&base, 2.25), size, c, bolts(36.0, 3.0))
        }
        Kind::RailroadAhead => {
            // W10-1: 36 in disc, an X and R R.
            let size = Vec2::splat(36.0);
            let mut c = canvas(size, YELLOW);
            c.fill(
                &[circle(Vec2::ZERO, 17.6)],
                &[circle(Vec2::ZERO, 16.6)],
                BLACK,
            );
            let reach = 11.5 * FRAC_PI_4.cos();
            for s in [1.0, -1.0] {
                c.stroke(
                    &[Vec2::new(-reach, s * reach), Vec2::new(reach, -s * reach)],
                    3.4,
                    false,
                    BLACK,
                );
            }
            for x in [-9.5, 9.5] {
                c.text("R", Vec2::new(x, -3.5), 7.0, 6.0, BLACK);
            }
            Drawn::new(circle(Vec2::ZERO, 18.0), size, c, bolts(36.0, 3.0))
        }
        Kind::Warning => {
            let (outline, mut c, d) = diamond(30.0, YELLOW);
            let cap = if lines.len() > 2 { 3.5 } else { 5.0 };
            diamond_lines(&mut c, lines, d, cap, cap * 0.6, BLACK);
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 3.5))
        }
        Kind::RoadWorkAhead
        | Kind::RoadClosedAhead
        | Kind::OneLaneRoadAhead
        | Kind::BePreparedToStop
        | Kind::WorkZone => {
            // W20-1, W20-3, W20-4, W3-4: 48 in orange diamonds.
            let words: Vec<String> = match kind {
                Kind::RoadWorkAhead => vec!["ROAD".into(), "WORK".into(), "AHEAD".into()],
                Kind::RoadClosedAhead => vec!["ROAD".into(), "CLOSED".into(), "AHEAD".into()],
                Kind::OneLaneRoadAhead => {
                    vec!["ONE LANE".into(), "ROAD".into(), "AHEAD".into()]
                }
                Kind::BePreparedToStop => vec!["BE".into(), "PREPARED".into(), "TO STOP".into()],
                _ => lines.to_vec(),
            };
            let (outline, mut c, d) = diamond(48.0, ORANGE);
            let cap = if words.len() > 3 { 4.5 } else { 6.0 };
            diamond_lines(&mut c, &words, d, cap, cap * 0.5, BLACK);
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 5.0))
        }
        Kind::Workers => {
            // W21-1a: a worker digging.
            let (outline, mut c, d) = diamond(48.0, ORANGE);
            let line = |c: &mut Canvas, points: &[(f32, f32)], width: f32| {
                let points: Vec<Vec2> = points.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
                c.stroke(&flip(points), width, true, BLACK);
            };
            c.fill(&[flip(circle(Vec2::new(-4.0, 9.0), 2.8))], &[], BLACK);
            line(&mut c, &[(-4.2, 5.2), (-1.0, -3.5)], 4.6);
            line(&mut c, &[(-1.0, -3.5), (-4.5, -8.5), (-5.5, -14.0)], 3.2);
            line(&mut c, &[(-1.0, -3.5), (2.5, -8.5), (2.5, -14.0)], 3.2);
            line(&mut c, &[(-3.6, 4.2), (0.8, 1.4), (4.4, -2.4)], 2.4);
            line(&mut c, &[(-1.6, 6.4), (8.4, -9.8)], 1.3);
            let blade = vec![
                Vec2::new(7.4, -8.4),
                Vec2::new(10.4, -10.4),
                Vec2::new(10.0, -13.6),
                Vec2::new(6.2, -11.2),
            ];
            c.fill(&[flip(blade)], &[], BLACK);
            let pile = vec![
                Vec2::new(8.0, -14.5),
                Vec2::new(12.0, -10.5),
                Vec2::new(14.5, -9.8),
                Vec2::new(18.5, -14.5),
            ];
            c.fill(&[flip(pile)], &[], BLACK);
            Drawn::new(outline, Vec2::splat(2.0 * d), c, bolts(2.0 * d, 5.0))
        }
        Kind::Detour => {
            // M4-10: 48 x 18, DETOUR beside an arrow.
            let size = Vec2::new(48.0, 18.0);
            let (outline, mut c) = panel(size, 1.125, ORANGE, BLACK);
            arrow(
                &mut c,
                &flip(vec![Vec2::new(9.0, 0.0), Vec2::new(21.0, 0.0)]),
                3.2,
                5.5,
                9.5,
                BLACK,
            );
            let x = if left { 6.0 } else { -6.0 };
            c.text("DETOUR", Vec2::new(x, -3.0), 6.0, 25.0, BLACK);
            Drawn::new(
                outline,
                size,
                c,
                vec![Vec2::new(-15.0, 0.0), Vec2::new(15.0, 0.0)],
            )
        }
        Kind::Interstate => {
            // M1-1: 24 in shield (30 wide for three figures).
            let wide = if lines[0].chars().count() > 2 {
                30.0
            } else {
                24.0
            };
            let w = wide / 2.0;
            let mut outline = curve(
                Vec2::new(-w, 10.0),
                Vec2::new(-w * 0.5, 13.2),
                Vec2::new(0.0, 10.6),
                10,
            );
            outline.extend(
                curve(
                    Vec2::new(0.0, 10.6),
                    Vec2::new(w * 0.5, 13.2),
                    Vec2::new(w, 10.0),
                    10,
                )
                .into_iter()
                .skip(1),
            );
            outline.extend(
                curve(
                    Vec2::new(w, 10.0),
                    Vec2::new(w * 1.08, -2.0),
                    Vec2::new(0.0, -12.2),
                    16,
                )
                .into_iter()
                .skip(1),
            );
            outline.extend(
                curve(
                    Vec2::new(0.0, -12.2),
                    Vec2::new(-w * 1.08, -2.0),
                    Vec2::new(-w, 10.0),
                    16,
                )
                .into_iter()
                .skip(1),
            );
            outline.pop();
            let outline = super::canvas::anticlockwise(outline);
            let size = Vec2::new(wide + 1.0, 26.0);
            let mut c = canvas(size, WHITE);
            let middle = Vec2::new(0.0, -0.4);
            let inner = scaled(&outline, middle, 1.0 - 1.1 / w);
            c.fill(&[cut_at(&inner, 5.2, true)], &[], RED);
            c.fill(&[cut_at(&inner, 4.5, false)], &[], BLUE);
            c.text("INTERSTATE", Vec2::new(0.0, 6.6), 1.9, wide * 0.6, WHITE);
            c.text(&lines[0], Vec2::new(0.0, -5.6), 7.8, wide * 0.6, WHITE);
            Drawn::new(outline, size, c, bolts(24.0, 2.2))
        }
        Kind::USRoute | Kind::StateRoute => {
            // M1-4, M1-5: 24 in black square, the route in white.
            let wide = if lines[0].chars().count() > 2 {
                30.0
            } else {
                24.0
            };
            let size = Vec2::new(wide, 24.0);
            let mut c = canvas(size, BLACK);
            let w = wide / 2.0 - 1.5;
            if kind == Kind::USRoute {
                c.fill(&[us_shield(w)], &[], WHITE);
            } else {
                c.fill(
                    &[rounded(&rect_of(Vec2::new(2.0 * w, 21.0)), 4.0)],
                    &[],
                    WHITE,
                );
            }
            c.text(&lines[0], Vec2::new(0.0, -4.5), 9.0, 2.0 * w - 3.0, BLACK);
            Drawn::new(rounded(&rect_of(size), 1.5), size, c, bolts(24.0, 1.25))
        }
        Kind::Guide => {
            let lines: Vec<&str> = lines.iter().map(String::as_str).take(4).collect();
            let cap = 6.0;
            let widest = lines.iter().map(|l| text_width(l, cap)).fold(0.0, f32::max);
            let n = lines.len() as f32;
            let size = Vec2::new(
                (widest + 2.0 * cap).clamp(24.0, 120.0),
                (n * cap + (n - 1.0) * cap * 0.75 + 2.0 * cap).max(18.0),
            );
            let (outline, mut c) = panel(size, 1.5, GREEN, WHITE);
            c.lines(
                &lines,
                (0.0, 0.0),
                cap,
                cap * 0.75,
                size.x - 1.5 * cap,
                WHITE,
            );
            Drawn::new(outline, size, c, bolts(size.y, 1.5))
        }
        // Drawn by their own stacks.
        Kind::StreetName | Kind::Crossbuck => draw(Kind::Stop, lines, left, fluorescent),
    }
}

/// The plaque under a sign `under` inches wide, or none: no wider than
/// the sign (18 in at the least).
fn plaque(spec: &Spec, under: f32) -> Option<Arc<Face>> {
    let widest = under.max(18.0);
    let (ground, legend) = match spec.kind.family() {
        Family::School if !spec.fluorescent => (YELLOW, BLACK),
        family => family.colors(),
    };
    match spec.plaque {
        Plaque::None => None,
        Plaque::AllWay => Some(kept("plaque|AllWay".into(), || {
            // R1-3P: 18 x 6, red, white ALL WAY.
            let size = Vec2::new(18.0, 6.0);
            let (outline, mut c) = panel(size, 0.6, RED, WHITE);
            c.text("ALL WAY", Vec2::new(0.0, -1.5), 3.0, 15.0, WHITE);
            Drawn::new(outline, size, c, bolts(6.0, 1.0))
        })),
        Plaque::Ahead => Some(kept(format!("plaque|Ahead|{ground:?}"), || {
            // W16-9P: 24 x 12.
            let size = Vec2::new(24.0, 12.0);
            let (outline, mut c) = panel(size, 0.75, ground, legend);
            c.text("AHEAD", Vec2::new(0.0, -2.5), 5.0, 20.0, legend);
            Drawn::new(outline, size, c, bolts(12.0, 1.0))
        })),
        Plaque::Text => {
            let lines = lines_of(&spec.plaque_text, "500 FT", true);
            let key = format!("plaque|{ground:?}|{widest}|{}", lines.join("|"));
            Some(kept(key, || {
                let lines: Vec<&str> = lines.iter().map(String::as_str).take(3).collect();
                let cap = 4.0;
                let wide = lines.iter().map(|l| text_width(l, cap)).fold(0.0, f32::max);
                let n = lines.len() as f32;
                let size = Vec2::new(
                    (((wide + 2.5 * cap) / 6.0).ceil() * 6.0).clamp(18.0, widest),
                    n * cap + (n - 1.0) * cap * 0.6 + 2.0 * cap,
                );
                let (outline, mut c) = panel(size, 0.75, ground, legend);
                c.lines(
                    &lines,
                    (0.0, 0.0),
                    cap,
                    cap * 0.6,
                    size.x - 2.0 * cap,
                    legend,
                );
                Drawn::new(outline, size, c, bolts(size.y, 1.0))
            }))
        }
    }
}

/// D3-1: green street name blades, the cross street's on top turned a
/// quarter round, both printed both sides, in brackets on the post's top.
fn street_names(spec: &Spec) -> Stack {
    const H: f32 = 9.0;
    const GAP: f32 = 2.0;
    let blade = |name: &str| {
        let name = name.to_owned();
        kept(format!("street|{name}"), move || {
            let cap = 5.0;
            let wide = ((text_width(&name, cap) + 3.0 * cap) / 6.0).ceil() * 6.0;
            let size = Vec2::new(wide.clamp(24.0, 72.0), H);
            let (outline, mut c) = panel(size, 1.0, GREEN, WHITE);
            c.text(
                &name,
                Vec2::new(0.0, -cap / 2.0),
                cap,
                size.x - 2.0 * cap,
                WHITE,
            );
            Drawn {
                two_faced: true,
                ..Drawn::new(outline, size, c, Vec::new())
            }
        })
    };
    let names = lines_of(&spec.text, Kind::StreetName.default_text(), false);
    let cross = lines_of(&spec.cross_street, "", false);
    let mut plates = Vec::new();
    let mut brackets = Vec::new();
    let mut top = 0.0;
    if let Some(cross) = cross.first() {
        plates.push(Plate {
            face: blade(cross),
            at: Vec2::new(0.0, -H / 2.0),
            turn: 0.0,
            quarter: true,
            forward: 0.0,
        });
        brackets.push(-H - GAP / 2.0);
        top = -(H + GAP);
    }
    plates.push(Plate {
        face: blade(&names[0]),
        at: Vec2::new(0.0, top - H / 2.0),
        turn: 0.0,
        quarter: false,
        forward: 0.0,
    });
    brackets.push(top - H - GAP / 2.0);
    let post_top = top - H - GAP;
    Stack {
        plates,
        post_top,
        brackets: Some(brackets),
    }
}

/// A street name sign hung over the road on a signal's mast arm (D3-1
/// overhead): white words 10 in tall on green, 18 in high, as long as its
/// name needs (4 to 12 ft, in 6 in steps).
pub(crate) fn overhead_street_name(name: &str) -> Arc<Face> {
    const H: f32 = 18.0;
    let name = name.trim().to_owned();
    kept(format!("overhead street|{name}"), move || {
        let cap = 10.0;
        let wide = ((text_width(&name, cap) + 3.0 * cap) / 6.0).ceil() * 6.0;
        let size = Vec2::new(wide.clamp(48.0, 144.0), H);
        let (outline, mut c) = panel(size, 1.5, GREEN, WHITE);
        c.text(
            &name,
            Vec2::new(0.0, -cap / 2.0),
            cap,
            size.x - 2.0 * cap,
            WHITE,
        );
        Drawn::new(outline, size, c, Vec::new())
    })
}

/// A railway station's name board: white words 9 in tall on dark blue
/// with a white border, 20 in high, as long as its name needs (4 to 20
/// ft, in 6 in steps).
pub(crate) fn station_name(name: &str) -> Arc<Face> {
    const H: f32 = 20.0;
    const NAVY: Rgb = [0.06, 0.13, 0.27];
    let name = name.trim().to_owned();
    kept(format!("station name|{name}"), move || {
        let cap = 9.0;
        let wide = ((text_width(&name, cap) + 4.0 * cap) / 6.0).ceil() * 6.0;
        let size = Vec2::new(wide.clamp(48.0, 240.0), H);
        let (outline, mut c) = panel(size, 1.0, NAVY, WHITE);
        c.text(
            &name,
            Vec2::new(0.0, -cap / 2.0),
            cap,
            size.x - 3.0 * cap,
            WHITE,
        );
        Drawn::new(outline, size, c, Vec::new())
    })
}

/// A station clock's dial, 18 in across: black hour and minute marks and
/// hands on white, a black rim, showing ten past ten as clocks are shown.
/// Its outline is the dial's circle.
pub(crate) fn station_clock() -> Arc<Face> {
    kept("station clock".into(), || {
        const R: f32 = 9.0;
        let size = Vec2::splat(2.0 * R);
        let outline = circle(Vec2::ZERO, R);
        let mut c = canvas(size, WHITE);
        c.fill(
            &[circle(Vec2::ZERO, R)],
            &[circle(Vec2::ZERO, R - 0.6)],
            BLACK,
        );
        for k in 0..60 {
            let a = k as f32 / 60.0 * std::f32::consts::TAU;
            let along = Vec2::new(a.sin(), a.cos());
            let (from, width) = if k % 5 == 0 {
                (R - 2.6, 0.55)
            } else {
                (R - 1.4, 0.18)
            };
            c.stroke(&[along * from, along * (R - 0.9)], width, false, BLACK);
        }
        // Ten past ten: the hour hand a sixth past ten, the minute hand
        // at two.
        let hand = |turns: f32| {
            let a = turns * std::f32::consts::TAU;
            Vec2::new(a.sin(), a.cos())
        };
        let hour = hand((10.0 + 10.0 / 60.0) / 12.0);
        let minute = hand(10.0 / 60.0);
        c.stroke(&[-hour * 1.2, hour * (R * 0.52)], 0.9, false, BLACK);
        c.stroke(&[-minute * 1.6, minute * (R * 0.82)], 0.6, false, BLACK);
        c.fill(&[circle(Vec2::ZERO, 0.7)], &[], BLACK);
        Drawn::new(outline, size, c, Vec::new())
    })
}

/// A platform's hanging "Way out" sign, 40 by 12 in: white words and an
/// arrow on dark blue, the arrow pointing on (`ahead`) or back.
pub(crate) fn way_out(ahead: bool) -> Arc<Face> {
    const NAVY: Rgb = [0.06, 0.13, 0.27];
    kept(format!("way out|{ahead}"), move || {
        let size = Vec2::new(40.0, 12.0);
        let (outline, mut c) = panel(size, 1.0, NAVY, WHITE);
        let cap = 4.6;
        c.text("Way out", Vec2::new(-5.0, -cap / 2.0), cap, 26.0, WHITE);
        // The arrow, at the sign's right end.
        let x = 14.0;
        let dir = if ahead { 1.0 } else { -1.0 };
        let shaft = rect(Vec2::new(x - 0.8, -3.0), Vec2::new(x + 0.8, 3.0));
        let shaft = moved(&shaft, Vec2::new(0.0, -dir * 1.2));
        let head = super::canvas::anticlockwise(vec![
            Vec2::new(x - 3.0, dir * 0.6),
            Vec2::new(x + 3.0, dir * 0.6),
            Vec2::new(x, dir * 4.4),
        ]);
        c.fill(&[shaft, head], &[], WHITE);
        Drawn::new(outline, size, c, Vec::new())
    })
}

/// R15-1: two white blades, RAILROAD and CROSSING, crossed at a right
/// angle.
fn crossbuck() -> Stack {
    let blade = |word: &'static str| {
        kept(format!("crossbuck|{word}"), move || {
            let size = Vec2::new(48.0, 9.0);
            let (outline, mut c) = panel(size, 0.75, WHITE, BLACK);
            // Each half either side of the crossing, which is left bare:
            // RAIL ROAD and CROSS ING, as the sign book splits them.
            let (first, second) = word.split_at(if word == "CROSSING" { 5 } else { 4 });
            for (half, x) in [(first, -12.75), (second, 12.75)] {
                c.text(half, Vec2::new(x, -2.75), 5.5, 14.0, BLACK);
            }
            Drawn::new(outline, size, c, vec![Vec2::ZERO])
        })
    };
    // Each blade's corner furthest up, from the crossing.
    let reach = (24.0 + 4.5) * FRAC_PI_4.cos();
    let middle = Vec2::new(0.0, -reach);
    Stack {
        plates: vec![
            Plate {
                face: blade("RAILROAD"),
                at: middle,
                turn: -FRAC_PI_4,
                quarter: false,
                forward: 0.0,
            },
            Plate {
                face: blade("CROSSING"),
                at: middle,
                turn: FRAC_PI_4,
                quarter: false,
                forward: 0.12,
            },
        ],
        post_top: middle.y + 6.0,
        brackets: None,
    }
}

/// The US route shield (M1-4), `w` inches either side of its middle: its
/// top corners drawn out into points over scalloped shoulders, the top
/// dipping a little between them, the sides swelling down to the point.
fn us_shield(w: f32) -> Vec<Vec2> {
    let right = {
        let mut side = Vec::new();
        // From the top's middle out to the corner's point.
        side.extend(curve(
            Vec2::new(0.0, 9.6),
            Vec2::new(w * 0.45, 9.4),
            Vec2::new(w - 1.6, 10.1),
            8,
        ));
        side.push(Vec2::new(w, 11.0));
        // The scallop under the point, curving in.
        side.extend(curve(
            Vec2::new(w - 0.1, 9.4),
            Vec2::new(w - 1.6, 8.2),
            Vec2::new(w - 0.6, 5.8),
            8,
        ));
        // The side swelling out, then down to the point.
        side.extend(
            curve(
                Vec2::new(w - 0.6, 5.8),
                Vec2::new(w + 0.4, 2.0),
                Vec2::new(w - 0.6, -2.5),
                8,
            )
            .into_iter()
            .skip(1),
        );
        side.extend(
            curve(
                Vec2::new(w - 0.6, -2.5),
                Vec2::new(w * 0.7, -9.0),
                Vec2::new(0.0, -11.0),
                12,
            )
            .into_iter()
            .skip(1),
        );
        side
    };
    // The left side is the right mirrored, walked back up.
    let mut outline: Vec<Vec2> = right.iter().rev().copied().collect();
    outline.extend(right.iter().skip(1).map(|p| Vec2::new(-p.x, p.y)));
    outline.pop();
    super::canvas::anticlockwise(outline)
}
