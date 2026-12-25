//! Each painted line along a road, one by one: what its kind paints
//! (`CenterLine`, `LanesEachWay`, `EdgeLines`), changed line by line and
//! stretch by stretch by its `LineMarkings`.
//!
//! A road's lines are named by where they are: `Center` down the middle
//! (each side of a median barrier, with one), `LaneR1`, `LaneR2`... between
//! the lanes right of the middle counting out from it (right as the road
//! runs from its Spline's first point) and `LaneL1`... left of it, and
//! `EdgeR` and `EdgeL` along its edges. Every line a road has room for is
//! there, painted or not, so a stretch of one the kind leaves bare can be
//! painted.
//!
//! `LineMarkings` is a list of changes, `;` between them, each
//! `Line [from-to]: [Style] [Colour] [Wear N]`, for example
//! `Center 1.5-3: DoubleSolid; EdgeL: None; LaneR1: Solid White Wear 0.4`.
//! Without `from-to` it changes the whole line; `to` may be `end`, the
//! road's end wherever its last point is. `from` and `to` are places
//! along the road's Spline: the whole number is the point a stretch starts
//! after (0 the first) and the rest how far along that stretch, by length
//! (1.5 is half way from the second point to the third), so a change stays
//! between the same points when the road is reshaped or a point moved.
//! What a change leaves out keeps what the line had there. A later change
//! wins over an earlier one where they overlap.
//!
//! The styles ([`LineStyle`]): `None`; `Dashed` (passing allowed);
//! `Solid`; `DoubleSolid` (no passing); `SolidDashed` (a solid line left
//! of a dashed one: traffic on the right, the dashed side, may pass) and
//! `DashedSolid` (the other way round). Colours are `Yellow`, `White` or
//! `#RRGGBB`; `Wear` 0 to 1 fades the paint towards the asphalt, and from
//! about 0.35 on worn paint decals chip it (as a road's own Wear does).

use axcenity_core::spline::SplineCurve;
use axcenity_core::{Color3, InstanceId, World};

use crate::paths::{GUTTER, Line, PathSettings, Surface};
/// White road paint, as the road lays it.
pub use crate::roads::WHITE_PAINT;
use crate::roads::{EDGE_LINE_IN, LINE_WIDTH, MEDIAN_LINE, bike_layout};

/// Road yellow, `CenterLineColor`'s default.
pub const YELLOW_PAINT: Color3 = Color3::new(0.93, 0.74, 0.12);
/// Units between the middles of a double line's two lines.
pub(crate) const DOUBLE_GAP: f64 = 0.7;

/// How a painted line is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineStyle {
    /// Not painted.
    #[default]
    None,
    /// Dashes: passing allowed, or a lane change.
    Dashed,
    /// One solid line.
    Solid,
    /// Two solid lines: no passing either way.
    DoubleSolid,
    /// A solid line left of a dashed one: traffic right of it (on the
    /// dashed side) may pass, traffic left of it may not.
    SolidDashed,
    /// A dashed line left of a solid one: traffic left of it may pass.
    DashedSolid,
}

impl LineStyle {
    pub const NAMES: [&'static str; 6] = [
        "None",
        "Dashed",
        "Solid",
        "DoubleSolid",
        "SolidDashed",
        "DashedSolid",
    ];

    pub fn from_name(name: &str) -> Option<LineStyle> {
        Some(match name {
            "None" => LineStyle::None,
            "Dashed" => LineStyle::Dashed,
            "Solid" => LineStyle::Solid,
            "DoubleSolid" => LineStyle::DoubleSolid,
            "SolidDashed" => LineStyle::SolidDashed,
            "DashedSolid" => LineStyle::DashedSolid,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    /// The kind's centre line (`CenterLine`) as a style.
    pub fn of_line(line: Line) -> LineStyle {
        match line {
            Line::None => LineStyle::None,
            Line::Dashed => LineStyle::Dashed,
            Line::Solid => LineStyle::Solid,
            Line::DoubleSolid => LineStyle::DoubleSolid,
        }
    }

    /// The lines it paints, as (units from its middle, dashed), left first.
    pub fn strokes(self) -> Vec<(f64, bool)> {
        let half = DOUBLE_GAP / 2.0;
        match self {
            LineStyle::None => Vec::new(),
            LineStyle::Dashed => vec![(0.0, true)],
            LineStyle::Solid => vec![(0.0, false)],
            LineStyle::DoubleSolid => vec![(-half, false), (half, false)],
            LineStyle::SolidDashed => vec![(-half, false), (half, true)],
            LineStyle::DashedSolid => vec![(-half, true), (half, false)],
        }
    }

    /// Each side of a median barrier, a centre line is one line: dashed
    /// where this is, solid where it isn't, as (left side's, right side's)
    /// dashed. None when it isn't painted.
    fn by_median(self) -> Option<(bool, bool)> {
        match self {
            LineStyle::None => None,
            LineStyle::Dashed => Some((true, true)),
            LineStyle::Solid | LineStyle::DoubleSolid => Some((false, false)),
            LineStyle::SolidDashed => Some((false, true)),
            LineStyle::DashedSolid => Some((true, false)),
        }
    }
}

/// Which of a road's painted lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineName {
    /// Down the middle (each side of a median barrier).
    Center,
    /// Between two lanes going the same way, `number` out from the middle
    /// (1 the nearest), left or right of it.
    Lane { left: bool, number: u32 },
    /// Along an edge.
    Edge { left: bool },
}

impl LineName {
    /// Its name in `LineMarkings`: Center, LaneR1, LaneL2, EdgeR, EdgeL.
    pub fn name(self) -> String {
        let side = |left: bool| if left { 'L' } else { 'R' };
        match self {
            LineName::Center => "Center".to_owned(),
            LineName::Lane { left, number } => format!("Lane{}{number}", side(left)),
            LineName::Edge { left } => format!("Edge{}", side(left)),
        }
    }

    pub fn from_name(name: &str) -> Option<LineName> {
        let side = |c: &str| match c {
            "L" => Some(true),
            "R" => Some(false),
            _ => None,
        };
        if name == "Center" {
            return Some(LineName::Center);
        }
        if let Some(rest) = name.strip_prefix("Edge") {
            return side(rest).map(|left| LineName::Edge { left });
        }
        let rest = name.strip_prefix("Lane")?;
        let left = side(rest.get(..1)?)?;
        let number: u32 = rest.get(1..)?.parse().ok()?;
        (number >= 1).then_some(LineName::Lane { left, number })
    }

    /// Whether it's left of the road's middle (the centre line isn't).
    pub fn left(self) -> bool {
        match self {
            LineName::Center => false,
            LineName::Lane { left, .. } | LineName::Edge { left } => left,
        }
    }
}

/// How a stretch of line is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub style: LineStyle,
    pub color: Color3,
    /// 0 (fresh) to 1 (nearly gone).
    pub wear: f32,
}

/// One change in `LineMarkings`: to `line`, between `from` and `to`
/// (places along the Spline, see the module's docs; `None` for its start
/// and its end), what it sets (`None` leaves what was there).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineMark {
    pub line: Option<LineName>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub style: Option<LineStyle>,
    pub color: Option<Color3>,
    pub wear: Option<f32>,
}

impl LineMark {
    /// A change to the whole of `line`.
    pub fn whole(line: LineName) -> LineMark {
        LineMark {
            line: Some(line),
            ..LineMark::default()
        }
    }

    /// The stretch it covers, as places along the Spline (`segments`
    /// stretches long).
    fn span(&self, segments: usize) -> (f64, f64) {
        let (a, b) = (self.from.unwrap_or(0.0), self.to.unwrap_or(segments as f64));
        (a.min(b), a.max(b))
    }

    /// Whether it covers the whole line.
    pub fn is_whole(&self) -> bool {
        self.from.is_none() && self.to.is_none()
    }
}

/// The `LineMarkings` text's changes, leaving out any it can't read.
pub fn parse(text: &str) -> Vec<LineMark> {
    text.split(';').filter_map(parse_one).collect()
}

fn parse_one(entry: &str) -> Option<LineMark> {
    let (head, body) = entry.split_once(':')?;
    let mut head = head.split_whitespace();
    let line = LineName::from_name(head.next()?)?;
    let mut mark = LineMark::whole(line);
    if let Some(span) = head.next() {
        let (a, b) = span.split_once('-')?;
        let place = |s: &str| {
            s.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
        };
        mark.from = Some(place(a)?);
        // `end` is the road's end, wherever its last point is.
        mark.to = if b.trim().eq_ignore_ascii_case("end") {
            None
        } else {
            Some(place(b)?)
        };
    }
    let mut words = body.split_whitespace();
    while let Some(word) = words.next() {
        if let Some(style) = LineStyle::from_name(word) {
            mark.style = Some(style);
        } else if word.eq_ignore_ascii_case("wear") {
            let wear: f32 = words.next()?.parse().ok()?;
            mark.wear = Some(if wear.is_finite() {
                wear.clamp(0.0, 1.0)
            } else {
                0.0
            });
        } else if let Some(color) = color_from_name(word) {
            mark.color = Some(color);
        }
    }
    Some(mark)
}

/// `marks` as `LineMarkings` text.
pub fn write(marks: &[LineMark]) -> String {
    let mut out = Vec::new();
    for mark in marks {
        let Some(line) = mark.line else { continue };
        let mut entry = line.name();
        if !mark.is_whole() {
            let a = tidy(mark.from.unwrap_or(0.0));
            let b = mark.to.map_or_else(|| "end".to_owned(), tidy);
            entry += &format!(" {a}-{b}");
        }
        entry.push(':');
        if let Some(style) = mark.style {
            entry += " ";
            entry += style.name();
        }
        if let Some(color) = mark.color {
            entry += " ";
            entry += &color_name(color);
        }
        if let Some(wear) = mark.wear {
            entry += &format!(" Wear {}", tidy(f64::from(wear)));
        }
        out.push(entry);
    }
    out.join("; ")
}

/// `value` with at most four decimals, no trailing zeros.
fn tidy(value: f64) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

fn color_from_name(word: &str) -> Option<Color3> {
    if word.eq_ignore_ascii_case("yellow") {
        return Some(YELLOW_PAINT);
    }
    if word.eq_ignore_ascii_case("white") {
        return Some(WHITE_PAINT);
    }
    let hex = word.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some(Color3::new(
        f32::from(byte(0)?) / 255.0,
        f32::from(byte(2)?) / 255.0,
        f32::from(byte(4)?) / 255.0,
    ))
}

fn color_name(color: Color3) -> String {
    if color == YELLOW_PAINT {
        return "Yellow".to_owned();
    }
    if color == WHITE_PAINT {
        return "White".to_owned();
    }
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

/// One of a road's lines, as its kind paints it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadLine {
    pub name: LineName,
    /// Units right of the road's line (left below 0).
    pub middle: f64,
    /// How its kind paints it (`None` where it doesn't).
    pub look: Look,
    /// An edge line, which stops where the road's edge is cut away too.
    pub edge: bool,
    /// With a median barrier, the centre line is painted this far each
    /// side of the middle instead of down it.
    pub median: Option<f64>,
}

impl RoadLine {
    /// Each line it paints with `look`, as (units right of the road's
    /// line, dashed), left first.
    pub fn strokes(&self, style: LineStyle) -> Vec<(f64, bool)> {
        match self.median {
            Some(inner) => style
                .by_median()
                .map(|(left, right)| {
                    vec![(self.middle - inner, left), (self.middle + inner, right)]
                })
                .unwrap_or_default(),
            None => style
                .strokes()
                .into_iter()
                .map(|(at, dashed)| (self.middle + at, dashed))
                .collect(),
        }
    }
}

/// Every line `path` has room for, painted or not: the centre line, the
/// lines between lanes (right then left, from the middle out) and the
/// edge lines (right then left), as its kind paints them.
pub fn lines(path: &PathSettings) -> Vec<RoadLine> {
    // Rail track has no road paint.
    if matches!(path.surface, Surface::None | Surface::Track) {
        return Vec::new();
    }
    let half = f64::from(path.width) / 2.0;
    let usable = half - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    if usable <= LINE_WIDTH {
        return Vec::new();
    }
    let look = |style, color| Look {
        style,
        color,
        wear: 0.0,
    };
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let mut lines = vec![RoadLine {
        name: LineName::Center,
        middle: 0.0,
        look: look(LineStyle::of_line(path.center_line), path.center_color),
        edge: false,
        median: path.median.then_some(inner),
    }];
    let lanes = path.lanes_each_way.max(1);
    let edge = if path.edge_lines {
        usable - EDGE_LINE_IN
    } else {
        usable
    };
    // With bike lanes, the travel lanes share what's left inside them
    // (`bikeways` paints the bike lanes' own lines).
    let travel = bike_layout(path).map_or(edge, |b| b.travel);
    for k in 1..lanes {
        let at = inner + (travel - inner) * f64::from(k) / f64::from(lanes);
        for left in [false, true] {
            lines.push(RoadLine {
                name: LineName::Lane { left, number: k },
                middle: if left { -at } else { at },
                look: look(LineStyle::Dashed, WHITE_PAINT),
                edge: false,
                median: None,
            });
        }
    }
    let edge_at = usable - EDGE_LINE_IN;
    if edge_at > LINE_WIDTH {
        let style = if path.edge_lines {
            LineStyle::Solid
        } else {
            LineStyle::None
        };
        for left in [false, true] {
            lines.push(RoadLine {
                name: LineName::Edge { left },
                middle: if left { -edge_at } else { edge_at },
                look: look(style, WHITE_PAINT),
                edge: true,
                median: None,
            });
        }
    }
    lines
}

/// Where each of a road's Spline points lies along it, as a share of its
/// length (0 the first, 1 the last; one more than it has stretches).
pub fn point_fractions(world: &World, path: InstanceId) -> Vec<f64> {
    let Some(curve) = crate::paths::spline_of(world, path).and_then(|s| SplineCurve::of(world, s))
    else {
        return vec![0.0, 1.0];
    };
    let length = f64::from(curve.length());
    if length <= 0.0 {
        return vec![0.0, 1.0];
    }
    let starts: Vec<f64> = curve
        .stretch_starts()
        .into_iter()
        .map(|d| f64::from(d) / length)
        .collect();
    if starts.len() < 2 {
        vec![0.0, 1.0]
    } else {
        starts
    }
}

/// The share of the road's length at `place` (a point's number and how
/// far on to the next), with its points at `points` ([`point_fractions`]).
pub fn fraction_at(points: &[f64], place: f64) -> f64 {
    let segments = points.len().saturating_sub(1);
    if segments == 0 {
        return place.clamp(0.0, 1.0);
    }
    let place = place.clamp(0.0, segments as f64);
    let k = (place.floor() as usize).min(segments - 1);
    let along = place - k as f64;
    points[k] + (points[k + 1] - points[k]) * along
}

/// The place (a point's number and how far on to the next) at `fraction`
/// of the road's length: [`fraction_at`] the other way.
pub fn place_at(points: &[f64], fraction: f64) -> f64 {
    let segments = points.len().saturating_sub(1);
    if segments == 0 {
        return fraction.clamp(0.0, 1.0);
    }
    let k = points[1..]
        .partition_point(|&end| end < fraction)
        .min(segments - 1);
    let long = points[k + 1] - points[k];
    let along = if long > 0.0 {
        ((fraction - points[k]) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    k as f64 + along
}

/// How `line` is painted along the road, as stretches (shares of its
/// length, in order, covering 0 to 1) and each one's look: its kind's,
/// with `marks` over it, a road with its points at `points`.
pub fn stretches(line: &RoadLine, marks: &[LineMark], points: &[f64]) -> Vec<(f64, f64, Look)> {
    let segments = points.len().saturating_sub(1).max(1);
    let mut out: Vec<(f64, f64, Look)> = vec![(0.0, 1.0, line.look)];
    for mark in marks.iter().filter(|m| m.line == Some(line.name)) {
        let (a, b) = mark.span(segments);
        let (a, b) = (fraction_at(points, a), fraction_at(points, b));
        if b - a <= 1e-9 {
            continue;
        }
        let mut next = Vec::with_capacity(out.len() + 2);
        for (from, to, look) in out {
            let (inside_from, inside_to) = (from.max(a), to.min(b));
            if inside_to <= inside_from {
                next.push((from, to, look));
                continue;
            }
            if inside_from > from {
                next.push((from, inside_from, look));
            }
            let changed = Look {
                style: mark.style.unwrap_or(look.style),
                color: mark.color.unwrap_or(look.color),
                wear: mark.wear.unwrap_or(look.wear),
            };
            next.push((inside_from, inside_to, changed));
            if inside_to < to {
                next.push((inside_to, to, look));
            }
        }
        out = next;
    }
    // Neighbours that look alike are one stretch.
    let mut merged: Vec<(f64, f64, Look)> = Vec::with_capacity(out.len());
    for (from, to, look) in out {
        match merged.last_mut() {
            Some(last) if last.2 == look => last.1 = to,
            _ => merged.push((from, to, look)),
        }
    }
    merged
}

/// `marks` with `mark` added last (so it wins), less any earlier change
/// to the same line it hides altogether: inside its stretch and setting
/// nothing it doesn't.
pub fn set(marks: &[LineMark], mark: LineMark) -> Vec<LineMark> {
    let segments = usize::MAX / 2;
    let (a, b) = mark.span(segments);
    let mut out: Vec<LineMark> = marks
        .iter()
        .filter(|old| {
            if old.line != mark.line {
                return true;
            }
            let (c, d) = old.span(segments);
            let inside = c >= a && d <= b;
            let hidden = (old.style.is_none() || mark.style.is_some())
                && (old.color.is_none() || mark.color.is_some())
                && (old.wear.is_none() || mark.wear.is_some());
            !(inside && hidden)
        })
        .cloned()
        .collect();
    out.push(mark);
    out
}

/// `marks` with `line` back to its kind's own between `from` and `to`
/// (places along the Spline; `None` for its start and its end): changes
/// inside that go, those across its ends are cut back to them.
pub fn reset(
    marks: &[LineMark],
    line: LineName,
    from: Option<f64>,
    to: Option<f64>,
) -> Vec<LineMark> {
    let segments = usize::MAX / 2;
    let (a, b) = LineMark {
        from,
        to,
        ..LineMark::default()
    }
    .span(segments);
    let mut out = Vec::new();
    for mark in marks {
        if mark.line != Some(line) {
            out.push(mark.clone());
            continue;
        }
        let (c, d) = mark.span(segments);
        if d <= a || c >= b {
            out.push(mark.clone());
            continue;
        }
        if c < a {
            out.push(LineMark {
                to: Some(a),
                from: Some(c),
                ..mark.clone()
            });
        }
        if d > b {
            out.push(LineMark {
                from: Some(b),
                to: mark.to,
                ..mark.clone()
            });
        }
    }
    out
}

/// What `marks` become when a point is added at `place` (a point's number
/// and how far on to the next): places past it move on by one, and those
/// in the stretch it divides go to the half they're in.
pub fn point_added(marks: &[LineMark], place: f64) -> Vec<LineMark> {
    let k = place.floor();
    let along = place - k;
    let moved = |p: f64| {
        if p < k {
            p
        } else if p >= k + 1.0 {
            p + 1.0
        } else {
            let f = p - k;
            if along <= 0.0 || along >= 1.0 {
                // On a point: nothing to divide.
                if along <= 0.0 { p + 1.0 } else { p }
            } else if f < along {
                k + f / along
            } else {
                k + 1.0 + (f - along) / (1.0 - along)
            }
        }
    };
    remap(marks, moved)
}

/// What `marks` become when point `index` is taken away from a road with
/// its points at `points` ([`point_fractions`] before): each place keeps
/// its share of the length, between the points either side.
pub fn point_removed(marks: &[LineMark], index: usize, points: &[f64]) -> Vec<LineMark> {
    if index >= points.len() {
        return marks.to_vec();
    }
    let mut after = points.to_vec();
    after.remove(index);
    if after.len() < 2 {
        return marks
            .iter()
            .map(|m| LineMark {
                from: None,
                to: None,
                ..m.clone()
            })
            .collect();
    }
    // Take away the new ends' offset so the first point is still 0 and
    // the last 1.
    let (start, end) = (after[0], after[after.len() - 1]);
    let span = (end - start).max(1e-12);
    let after: Vec<f64> = after.iter().map(|p| (p - start) / span).collect();
    remap(marks, |p| {
        let f = (fraction_at(points, p) - start) / span;
        place_at(&after, f.clamp(0.0, 1.0))
    })
}

/// The two roads' `marks` when one is cut in two at `place` (a point's
/// number and how far on to the next): the first keeps what's before it,
/// the second what's after, its places counted from the cut.
pub fn split(marks: &[LineMark], place: f64) -> [Vec<LineMark>; 2] {
    let k = place.floor().max(0.0);
    let along = place - k;
    // A place before the cut, on the first road: the same, but the
    // stretch the cut divides is shorter there.
    let first_half = |p: f64| {
        if p < k || along <= 0.0 {
            p.min(place)
        } else {
            k + ((p - k) / along).min(1.0)
        }
    };
    // A place after the cut, counted on the second road.
    let second_half = |p: f64| {
        if along <= 0.0 {
            (p - k).max(0.0)
        } else if p >= k + 1.0 {
            p - k
        } else {
            ((p - k - along) / (1.0 - along)).max(0.0)
        }
    };
    let mut halves = [Vec::new(), Vec::new()];
    for mark in marks {
        let starts_before = mark.from.is_none_or(|a| a < place);
        let ends_after = mark.to.is_none_or(|b| b > place);
        if starts_before {
            halves[0].push(LineMark {
                from: mark.from.map(first_half),
                to: mark.to.filter(|&b| b < place).map(first_half),
                ..mark.clone()
            });
        }
        if ends_after {
            halves[1].push(LineMark {
                from: mark.from.filter(|&a| a > place).map(second_half),
                to: mark.to.map(second_half),
                ..mark.clone()
            });
        }
    }
    halves
}

fn remap(marks: &[LineMark], moved: impl Fn(f64) -> f64) -> Vec<LineMark> {
    marks
        .iter()
        .map(|m| LineMark {
            from: m.from.map(&moved),
            to: m.to.map(&moved),
            ..m.clone()
        })
        .collect()
}

/// A line's paint faded by `wear` towards the asphalt it's on.
pub(crate) fn worn_color(color: Color3, wear: f32) -> Color3 {
    let fade = 0.45 * wear.clamp(0.0, 1.0);
    let under = Color3::new(0.27, 0.27, 0.28);
    let mix = |a: f32, b: f32| a + (b - a) * fade;
    Color3::new(
        mix(color.r, under.r),
        mix(color.g, under.g),
        mix(color.b, under.b),
    )
}

/// Each of `stretches`' lines (as [`stretches`] gives them for `line`),
/// as (units right of the road's line, dashed), placed so a line that
/// carries on from one stretch into the next keeps its place: where a
/// dashed line gains a solid one beside it, the dashed one stays and the
/// solid one starts beside it; where a double line ends, the solid one
/// that goes on stays where it was. A dashed line on its own lies on the
/// line's middle (it moves back between two dashes, where nothing shows).
pub fn placed_strokes(line: &RoadLine, stretches: &[(f64, f64, Look)]) -> Vec<Vec<(f64, bool)>> {
    if line.median.is_some() {
        return stretches
            .iter()
            .map(|(_, _, look)| line.strokes(look.style))
            .collect();
    }
    // A pair's lines from its middle, and the shift that puts one of them
    // at `at` (one of the same kind if it has one), the least shift first.
    let shift_to = |strokes: &[(f64, bool)], at: f64, dashed: bool| -> f64 {
        let fits = |kind: Option<bool>| {
            strokes
                .iter()
                .filter(|(_, d)| kind.is_none_or(|k| *d == k))
                .map(|(rel, _)| at - rel)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        };
        fits(Some(dashed)).or_else(|| fits(None)).unwrap_or(0.0)
    };
    let relative: Vec<Vec<(f64, bool)>> = stretches
        .iter()
        .map(|(_, _, look)| look.style.strokes())
        .collect();
    let mut placed: Vec<Vec<(f64, bool)>> = Vec::with_capacity(stretches.len());
    for (i, strokes) in relative.iter().enumerate() {
        let before = placed.last().filter(|b: &&Vec<(f64, bool)>| !b.is_empty());
        let here: Vec<(f64, bool)> = match strokes.as_slice() {
            [] => Vec::new(),
            [(_, true)] => vec![(0.0, true)],
            [(_, false)] => {
                // A solid line goes on where a solid line of the stretch
                // before was (the one nearer the middle).
                let at = before
                    .and_then(|b| {
                        b.iter()
                            .filter(|(_, d)| !d)
                            .map(|(at, _)| *at)
                            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                    })
                    .unwrap_or(0.0);
                vec![(at, false)]
            }
            pair => {
                let shift = match before {
                    // From a pair, the same places.
                    Some(b) if b.len() == 2 => b[0].0 - pair[0].0,
                    // From one line, that line goes on.
                    Some(b) => shift_to(pair, b[0].0, b[0].1),
                    // From nothing, beside the line that comes after: a
                    // dashed one's on the middle, a solid one too unless
                    // it follows on from this pair.
                    None => match relative.get(i + 1).map(Vec::as_slice) {
                        Some([(_, dashed)]) => shift_to(pair, 0.0, *dashed),
                        _ => 0.0,
                    },
                };
                pair.iter().map(|(rel, d)| (rel + shift, *d)).collect()
            }
        };
        placed.push(here);
    }
    placed
        .into_iter()
        .map(|strokes| {
            strokes
                .into_iter()
                .map(|(at, dashed)| (line.middle + at, dashed))
                .collect()
        })
        .collect()
}

/// The worn paint decals over `path`'s lines along `line` (its road's
/// line): each stretch of a painted line wears as its own `Wear` says, or
/// as the road's paint does (`road`, its Wear on asphalt), whichever is
/// more ([`wear_decals::paint_wear`](crate::wear_decals::paint_wear):
/// faded and chipped, from about 0.35 on, partly gone past 0.75).
pub(crate) fn paint_wear_decals(
    path: &PathSettings,
    line: &[glam::Vec3],
    road: f32,
    seed: u64,
) -> Vec<crate::wear_decals::PlacedWear> {
    let mut placed = Vec::new();
    let n = line.len();
    if n < 2 {
        return placed;
    }
    for (k, road_line) in lines(path).iter().enumerate() {
        let painted = stretches(road_line, &path.line_marks, &path.points);
        let strokes = placed_strokes(road_line, &painted);
        for (j, ((from, to, look), strokes)) in painted.iter().zip(strokes).enumerate() {
            let wear = look.wear.max(road);
            if strokes.is_empty() || wear <= 0.0 {
                continue;
            }
            let first = (from * (n - 1) as f64).floor() as usize;
            let last = ((to * (n - 1) as f64).ceil() as usize).min(n - 1);
            if last <= first {
                continue;
            }
            let middles: Vec<f32> = strokes.iter().map(|(at, _)| *at as f32).collect();
            let stretch_seed =
                seed ^ ((k as u64) << 32 | j as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            placed.extend(crate::wear_decals::paint_wear(
                &line[first..=last],
                &middles,
                wear,
                stretch_seed,
            ));
        }
    }
    placed
}

/// Shares of a road's length to units along it (seen from above, as its
/// cuts are measured): its line's points are evenly spaced along its
/// curve, so a share is a place among them.
pub(crate) struct Along {
    walked: Vec<f64>,
}

impl Along {
    pub(crate) fn new(line: &[glam::DVec3]) -> Along {
        let mut walked = Vec::with_capacity(line.len());
        let mut total = 0.0;
        walked.push(0.0);
        for pair in line.windows(2) {
            total += crate::roads::flat(pair[0], pair[1]);
            walked.push(total);
        }
        Along { walked }
    }

    /// Units along at `share` of the way.
    pub(crate) fn at(&self, share: f64) -> f64 {
        let n = self.walked.len();
        if n < 2 {
            return 0.0;
        }
        let place = share.clamp(0.0, 1.0) * (n - 1) as f64;
        let i = (place.floor() as usize).min(n - 2);
        let t = place - i as f64;
        self.walked[i] + (self.walked[i + 1] - self.walked[i]) * t
    }
}

/// The paint piece a stretch painted with `look` goes in: the road's own
/// yellow and white keep their pieces (CenterLine, WhiteLines); another
/// colour or worn paint takes one of [`OTHER_PAINT`] (`others` keeps which
/// look has which).
pub(crate) fn paint_name(
    path: &PathSettings,
    look: Look,
    others: &mut Vec<(Color3, f32)>,
) -> &'static str {
    if look.wear <= 0.0 && look.color == WHITE_PAINT {
        return "WhiteLines";
    }
    if look.wear <= 0.0 && look.color == path.center_color {
        return "CenterLine";
    }
    let key = (look.color, look.wear);
    let index = match others.iter().position(|k| *k == key) {
        Some(i) => i,
        None => {
            others.push(key);
            others.len() - 1
        }
    };
    OTHER_PAINT[index.min(OTHER_PAINT.len() - 1)]
}

/// Piece names for paint other than a road's own yellow and white
/// (another colour, or worn), one per colour and wear.
pub(crate) const OTHER_PAINT: [&str; 6] = [
    "LinePaint1",
    "LinePaint2",
    "LinePaint3",
    "LinePaint4",
    "LinePaint5",
    "LinePaint6",
];

/// One of a road's painted lines in the world, for picking and showing it:
/// its name and the points of its middle along the road, the `i`th of
/// `n` a share `i / (n - 1)` of the road's length along.
#[derive(Clone, Debug, PartialEq)]
pub struct LineShape {
    pub line: RoadLine,
    pub points: Vec<glam::Vec3>,
}

/// Every line the TerrainPath `path` has room for, painted or not, laid
/// along its road at its paint's height, about `spacing` units between
/// points; empty for a path that isn't a paved road.
pub fn shapes(world: &World, path: InstanceId, spacing: f32) -> Vec<LineShape> {
    let Some(settings) = world.get(path).and_then(PathSettings::of) else {
        return Vec::new();
    };
    let Some(line) = crate::paths::road_line(world, path, spacing) else {
        return Vec::new();
    };
    if line.len() < 2 {
        return Vec::new();
    }
    let top = crate::paths::SURFACE_RISE + 0.02;
    lines(&settings)
        .into_iter()
        .map(|road_line| {
            let points = (0..line.len())
                .map(|i| {
                    let before = line[i.saturating_sub(1)];
                    let after = line[(i + 1).min(line.len() - 1)];
                    let along =
                        glam::Vec2::new(after.x - before.x, after.z - before.z).normalize_or_zero();
                    // Right of the way it runs, seen from above (as the
                    // road's profile's X).
                    let right = glam::Vec3::new(-along.y, 0.0, along.x);
                    line[i] + right * road_line.middle as f32 + glam::Vec3::Y * top
                })
                .collect();
            LineShape {
                line: road_line,
                points,
            }
        })
        .collect()
}
