//! Elevations and sections of a floor plan's building, for its printed
//! sheets (`plan_print.rs`): the parts its generators made, seen straight
//! on from each side or cut through the middle, as flat shaded faces with
//! their edges drawn far to near, so nearer faces hide what's behind them
//! (hidden lines, the painter's way). A section keeps what's beyond its
//! cut and draws the cut's edges heavy. Everything here is in plan units
//! on the view: x to the right, y down the page.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, World};
use axcenity_mesh_edit::Surface;
use axcenity_procedural::floor_plan::Plan;
use axcenity_render::glam::{Vec2, Vec3};

/// How far under the building's highest point a roof's slopes can stop
/// and it's still their ridge: under the ridge and hip caps.
const CAP_HEIGHT: f32 = 1.0;

/// Which kind of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Elevation,
    Section,
}

/// Something drawn in a view, in the order it's drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Draw {
    /// A face's triangle, filled with `grey`.
    Face { points: [Vec2; 3], grey: f32 },
    /// An edge where the surface folds or ends.
    Edge { a: Vec2, b: Vec2 },
}

/// One elevation or section.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct View {
    pub kind: Kind,
    /// "North Elevation", "Section A-A".
    pub title: String,
    /// A section's letter.
    pub letter: Option<char>,
    pub draws: Vec<Draw>,
    /// Where a section cuts through things: drawn heavy.
    pub cuts: Vec<[Vec2; 2]>,
    /// The ground's height on the view (y, down the page).
    pub ground: f32,
    /// Each level's floor: its name and height on the view.
    pub levels: Vec<(String, f32)>,
    /// The top of the building, "Ridge" when a sloped roof meets there,
    /// and its height on the view.
    pub top: Option<(String, f32)>,
    /// A section's cut through solid things (walls, floors), as closed
    /// outlines to fill grey under the heavy [`View::cuts`].
    pub cut_areas: Vec<Vec<Vec2>>,
    /// Left and right of what's drawn.
    pub low: Vec2,
    pub high: Vec2,
}

/// Where a section cuts the building, on the plan: from `a` to `b`, seen
/// toward `look`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CutLine {
    pub letter: char,
    pub a: Vec2,
    pub b: Vec2,
    pub look: Vec2,
}

/// A triangle of the building in the world.
#[derive(Clone, Copy, Debug)]
struct Tri {
    p: [Vec3; 3],
    /// Its colour's lightness, 0 to 1.
    light: f32,
    glass: bool,
}

/// The building's four elevations and two sections, and where the
/// sections cut it on the plan. `root` is its bottom FloorPlan; `north`
/// is north on the plan; `levels` names each level.
pub(crate) fn views(
    world: &World,
    assets: &Assets,
    root: InstanceId,
    north: Vec2,
    levels: &[(InstanceId, String)],
    elevations: bool,
    sections: bool,
) -> (Vec<View>, Vec<CutLine>) {
    let Some(plan) = Plan::of(world, root) else {
        return (Vec::new(), Vec::new());
    };
    let tris = building_triangles(world, assets, root);
    if tris.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let ground = plan.to_world(Vec2::ZERO, 0.0).y;
    let floors: Vec<(String, f32)> = levels
        .iter()
        .filter_map(|(id, name)| {
            let level = Plan::of(world, *id)?;
            Some((name.clone(), level.to_world(Vec2::ZERO, 0.0).y))
        })
        .collect();
    // The plan's own axes in the world.
    let origin = plan.to_world(Vec2::ZERO, 0.0);
    let x_axis = (plan.to_world(Vec2::X, 0.0) - origin).normalize_or_zero();
    let z_axis = (plan.to_world(Vec2::Y, 0.0) - origin).normalize_or_zero();
    // The building's extent along them, for the sections' cuts.
    let (mut low, mut high) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for tri in &tris {
        for p in tri.p {
            let on = plan.to_plan(p);
            low = low.min(on);
            high = high.max(on);
        }
    }
    let mut out = Vec::new();
    if elevations {
        // Each face outward (plan +X, -X, +Z, -Z), named by the compass.
        let mut faces: Vec<(Vec2, Vec3)> = vec![
            (Vec2::NEG_Y, -z_axis),
            (Vec2::X, x_axis),
            (Vec2::Y, z_axis),
            (Vec2::NEG_X, -x_axis),
        ];
        // North first, then clockwise.
        faces.sort_by(|a, b| compass(north, a.0).total_cmp(&compass(north, b.0)));
        for (on_plan, outward) in faces {
            let title = format!("{} Elevation", compass_name(compass(north, on_plan)));
            out.push(project(
                &tris,
                -outward,
                None,
                Kind::Elevation,
                title,
                None,
                ground,
                &floors,
            ));
        }
    }
    let mut cuts = Vec::new();
    if sections {
        let middle = (low + high) / 2.0;
        // A-A runs along the building's longer side, B-B across it.
        let long_x = high.x - low.x >= high.y - low.y;
        let pairs = [('A', long_x), ('B', !long_x)];
        for (letter, along_x) in pairs {
            let (a, b, look, look_world, at) = if along_x {
                let z = clear_of_walls(&plan, middle.y, low.y, high.y, true);
                (
                    Vec2::new(low.x - 3.0, z),
                    Vec2::new(high.x + 3.0, z),
                    Vec2::NEG_Y,
                    -z_axis,
                    plan.to_world(Vec2::new(middle.x, z), 0.0),
                )
            } else {
                let x = clear_of_walls(&plan, middle.x, low.x, high.x, false);
                (
                    Vec2::new(x, high.y + 3.0),
                    Vec2::new(x, low.y - 3.0),
                    Vec2::NEG_X,
                    -x_axis,
                    plan.to_world(Vec2::new(x, middle.y), 0.0),
                )
            };
            out.push(project(
                &tris,
                look_world,
                Some(at.dot(look_world)),
                Kind::Section,
                format!("Section {letter}-{letter}"),
                Some(letter),
                ground,
                &floors,
            ));
            cuts.push(CutLine { letter, a, b, look });
        }
    }
    (out, cuts)
}

/// Where near `middle` (between `low` and `high`) a cut across the plan
/// misses the walls running along it, so it cuts walls across, not down
/// their length: a z for a cut along x (`along_x`), else an x.
fn clear_of_walls(plan: &Plan, middle: f32, low: f32, high: f32, along_x: bool) -> f32 {
    let clear = |at: f32| {
        plan.walls.iter().all(|wall| {
            let d = wall.end - wall.start;
            let runs_along = if along_x {
                d.y.abs() < d.x.abs() * 0.3
            } else {
                d.x.abs() < d.y.abs() * 0.3
            };
            if !runs_along {
                return true;
            }
            let (a, b) = if along_x {
                (wall.start.y, wall.end.y)
            } else {
                (wall.start.x, wall.end.x)
            };
            let line = (a + b) / 2.0;
            (at - line).abs() > wall.thickness / 2.0 + 0.8
        })
    };
    let span = (high - low) / 2.0;
    let mut step = 0.0;
    while step < span - 1.0 {
        for at in [middle + step, middle - step] {
            if clear(at) {
                return at;
            }
        }
        step += 0.25;
    }
    middle + 0.37
}

/// Degrees clockwise from north of a direction on the plan.
fn compass(north: Vec2, direction: Vec2) -> f32 {
    // On the page y runs down, so clockwise is the way atan2 turns.
    let angle = direction.y.atan2(direction.x) - north.y.atan2(north.x);
    angle.to_degrees().rem_euclid(360.0)
}

fn compass_name(degrees: f32) -> &'static str {
    match ((degrees + 45.0) / 90.0).floor() as i32 % 4 {
        0 => "North",
        1 => "East",
        2 => "South",
        _ => "West",
    }
}

/// Every triangle of every part under `root` (its levels and roofs too),
/// in the world, with its colour's lightness.
fn building_triangles(world: &World, assets: &Assets, root: InstanceId) -> Vec<Tri> {
    let mut tris = Vec::new();
    for id in world.descendants(root) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        if !instance.class().is_base_part() {
            continue;
        }
        let Ok((source, _)) = axcenity_mesh_edit::group_source_with(world, assets, id, |_| None)
        else {
            continue;
        };
        if !source.drawn {
            continue;
        }
        let place = |p: Vec3| source.position + source.rotation * p;
        for triangle in &source.mesh.triangles {
            let [a, b, c] = triangle.corners.map(|i| {
                source
                    .mesh
                    .positions
                    .get(i as usize)
                    .copied()
                    .map_or(Vec3::ZERO, place)
            });
            let (light, glass) = match triangle.surface {
                Surface::Outer(look) => source.looks.get(look as usize).map_or((0.8, false), |l| {
                    let [r, g, b, alpha] = l.material.base_color;
                    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                    (luminance.clamp(0.0, 1.0).powf(1.0 / 2.2), alpha < 0.6)
                }),
                Surface::Interior => (0.8, false),
            };
            tris.push(Tri {
                p: [a, b, c],
                light,
                glass,
            });
        }
    }
    tris
}

/// The view looking along `look` (level, one unit long), cut at depth
/// `cut` (along `look`) when it's a section.
#[allow(clippy::too_many_arguments)]
fn project(
    tris: &[Tri],
    look: Vec3,
    cut: Option<f32>,
    kind: Kind,
    title: String,
    letter: Option<char>,
    ground: f32,
    floors: &[(String, f32)],
) -> View {
    let up = Vec3::Y;
    let right = look.cross(up).normalize_or_zero();
    let on_view = |p: Vec3| Vec2::new(p.dot(right), -p.y);
    // A light from the upper left, a little toward the viewer.
    let light = (up * 0.7 - right * 0.5 - look * 0.6).normalize();
    let mut faces: Vec<([Vec3; 3], f32)> = Vec::new();
    let mut cuts: Vec<[Vec2; 2]> = Vec::new();
    // Nothing under the ground shows: foundations go into it.
    let under = ground - 0.01;
    for tri in tris {
        let normal = (tri.p[1] - tri.p[0]).cross(tri.p[2] - tri.p[0]);
        if normal.length_squared() < 1e-12 {
            continue;
        }
        let normal = normal.normalize();
        let mut pieces = vec![tri.p.to_vec()];
        if let Some(depth) = cut {
            if let Some(segment) = crossing(&tri.p, look, depth) {
                cuts.push(segment.map(on_view));
            }
            pieces = pieces
                .into_iter()
                .map(|piece| clip(&piece, |p| p.dot(look) - depth))
                .collect();
        }
        // Facing away: hidden.
        if normal.dot(look) >= -1e-4 {
            continue;
        }
        pieces = pieces
            .into_iter()
            .map(|piece| clip(&piece, |p| p.y - under))
            .collect();
        let shade = 0.78 + 0.22 * normal.dot(light).max(0.0);
        let grey = if tri.glass {
            0.84
        } else {
            (0.42 + 0.56 * tri.light) * shade
        }
        .clamp(0.3, 0.98);
        for piece in pieces {
            for i in 1..piece.len().saturating_sub(1) {
                faces.push(([piece[0], piece[i], piece[i + 1]], grey));
            }
        }
    }
    // Edges where the surface folds or ends: on one face seen, or on
    // two at an angle. Keyed by their ends, so parts that meet flush show
    // no seam.
    let key = |p: Vec3| {
        let q = (p * 1000.0).round();
        (q.x as i64, q.y as i64, q.z as i64)
    };
    type Key = ((i64, i64, i64), (i64, i64, i64));
    let edge_key = |a: Vec3, b: Vec3| -> Key {
        let (ka, kb) = (key(a), key(b));
        if ka <= kb { (ka, kb) } else { (kb, ka) }
    };
    // Only faces that show somewhere are drawn: the rest are wholly
    // behind others (inside walls, a roof's deck under its covering).
    let (shows, buffer) = visible(&faces, look, &on_view);
    let shown: Vec<(u32, [Vec3; 3], f32)> = faces
        .iter()
        .zip(&shows)
        .enumerate()
        .filter(|(_, (_, shows))| **shows)
        .map(|(index, ((corners, grey), _))| (index as u32, *corners, *grey))
        .collect();
    let planes = Planes::of(shown.iter().map(|(_, corners, grey)| (*corners, *grey)));
    // Each edge: its ends, the first face's normal, how many faces (two
    // for a fold) and whether a face it's on shows.
    let mut seen: std::collections::HashMap<Key, (Vec3, Vec3, Vec3, u32, bool)> =
        std::collections::HashMap::new();
    for ((corners, _), &shows) in faces.iter().zip(&shows) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or_zero();
        for i in 0..3 {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            seen.entry(edge_key(a, b))
                .and_modify(|(_, _, first, count, any)| {
                    *count += if first.dot(normal) > 0.94 { 1 } else { 2 };
                    *any |= shows;
                })
                .or_insert((a, b, normal, 1, shows));
        }
    }
    // Far to near, in pieces small enough that layers lying close
    // together (a roof's covering over its deck) sort the right way
    // round; a piece the depth buffer says is wholly under another face
    // is left out, so a deck can't show through its covering in
    // patches where the sort gets two close layers the wrong way round.
    let mut items: Vec<(f32, Draw)> = Vec::new();
    for (index, corners, grey) in &shown {
        for piece in split(*corners, look) {
            if !buffer.owns(piece.map(on_view), *index) {
                continue;
            }
            let depth = piece.iter().map(|p| p.dot(look)).sum::<f32>() / 3.0;
            items.push((
                depth,
                Draw::Face {
                    points: piece.map(on_view),
                    grey: *grey,
                },
            ));
        }
    }
    items.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut draws: Vec<Draw> = items.into_iter().map(|(_, draw)| draw).collect();
    // The edges over all of it, where the depth buffer says they show.
    for (a, b, _, count, shows) in seen.values() {
        if !*shows || *count == 2 || hidden_seam(&planes, *a, *b) {
            continue;
        }
        // Each stretch is tested on its own: an edge can run beside a
        // window's frame (a line) and on past it as a seam (none).
        let across = (on_view(*b) - on_view(*a))
            .try_normalize()
            .map_or(Vec2::ZERO, |d| d.perp() * buffer.cell * 2.5);
        let steps = ((on_view(*a).distance(on_view(*b)) / (buffer.cell * 3.0)).ceil() as usize)
            .clamp(1, 400);
        let mut run: Option<Vec3> = None;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let here = a.lerp(*b, t);
            let middle = a.lerp(*b, (step as f32 + 0.5) / steps as f32);
            let open = step < steps
                && buffer.shows(on_view(middle), middle.dot(look))
                && !shallow_step(&buffer, &faces, on_view(middle), across);
            match (open, run) {
                (true, None) => run = Some(here),
                (false, Some(start)) => {
                    draws.push(Draw::Edge {
                        a: on_view(start),
                        b: on_view(here),
                    });
                    run = None;
                }
                _ => {}
            }
        }
    }
    // The highest point of what shows: a ridge when a slope of the roof
    // comes up to it, otherwise the top of a flat roof (or of the walls).
    // Any slope, shown or not, within a cap's height under the top: seen
    // along a ridge or a hip, the slopes are edge on and the highest
    // thing shown is a cap, its plumb-cut end upright. A slope rises a
    // unit at least, so a coping's or a cap's narrow sloped faces don't
    // count.
    let top = shown
        .iter()
        .flat_map(|(_, corners, _)| corners.iter().map(move |p| (p.y, corners)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(height, _)| {
            let sloped = faces.iter().any(|(corners, _)| {
                let normal = (corners[1] - corners[0])
                    .cross(corners[2] - corners[0])
                    .normalize_or_zero();
                let (low, high) = corners
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
                height - high < CAP_HEIGHT
                    && high - low > 1.0
                    && normal.y.abs() > 0.1
                    && normal.y.abs() < 0.98
            });
            let name = if sloped { "Ridge" } else { "Top of Roof" };
            (name.to_owned(), -height)
        })
        .filter(|(_, height)| floors.iter().all(|(_, y)| (-y - height).abs() > 0.5));
    let (mut low, mut high) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for draw in &draws {
        if let Draw::Face { points, .. } = draw {
            for p in points {
                low = low.min(*p);
                high = high.max(*p);
            }
        }
    }
    if !low.is_finite() {
        low = Vec2::ZERO;
        high = Vec2::ONE;
    }
    let cut_areas = outlines(&cuts);
    View {
        kind,
        title,
        letter,
        draws,
        cuts,
        ground: -ground,
        levels: floors.iter().map(|(name, y)| (name.clone(), -*y)).collect(),
        top,
        cut_areas,
        low,
        high: high.max(Vec2::new(high.x, -ground)),
    }
}

/// The cut's segments joined end to end into closed outlines; pieces
/// that don't close (a single sheet cut through, like a roof's
/// covering) are left out.
fn outlines(segments: &[[Vec2; 2]]) -> Vec<Vec<Vec2>> {
    const NEAR: f32 = 1e-3;
    let cell = |p: Vec2| ((p.x / NEAR).floor() as i64, (p.y / NEAR).floor() as i64);
    // Each end, by the grid cell it's in, to find the segments meeting it.
    let mut ends: std::collections::HashMap<(i64, i64), Vec<(usize, usize)>> =
        std::collections::HashMap::new();
    for (index, segment) in segments.iter().enumerate() {
        for (end, p) in segment.iter().enumerate() {
            ends.entry(cell(*p)).or_default().push((index, end));
        }
    }
    let meeting = |p: Vec2, used: &[bool]| -> Option<(usize, usize)> {
        let (cx, cy) = cell(p);
        for dy in -1..=1 {
            for dx in -1..=1 {
                for &(index, end) in ends.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                    if !used[index] && segments[index][end].distance(p) <= NEAR * 1.5 {
                        return Some((index, end));
                    }
                }
            }
        }
        None
    };
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let first = segments[start][0];
        let mut points = vec![first, segments[start][1]];
        let mut closed = false;
        while let Some((index, end)) = meeting(*points.last().unwrap_or(&first), &used) {
            used[index] = true;
            let next = segments[index][1 - end];
            if next.distance(first) <= NEAR * 1.5 {
                closed = true;
                break;
            }
            points.push(next);
            if points.len() > segments.len() + 1 {
                break;
            }
        }
        if !closed
            && points
                .last()
                .is_some_and(|p| p.distance(first) <= NEAR * 1.5)
        {
            points.pop();
            closed = true;
        }
        if closed && points.len() >= 3 {
            out.push(points);
        }
    }
    out
}

/// Plan units: no piece of a face or edge runs deeper into the view
/// than this when sorting.
const DEEPEST: f32 = 2.0;

/// `tri` cut into four, again and again, until no piece runs deeper
/// than [`DEEPEST`] along `look`. Faces square to the view stay whole.
fn split(tri: [Vec3; 3], look: Vec3) -> Vec<[Vec3; 3]> {
    let mut out = Vec::new();
    let mut todo = vec![tri];
    while let Some([a, b, c]) = todo.pop() {
        let depths = [a.dot(look), b.dot(look), c.dot(look)];
        let deep = depths.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            - depths.iter().copied().fold(f32::INFINITY, f32::min);
        if deep <= DEEPEST || out.len() + todo.len() > 1024 {
            out.push([a, b, c]);
            continue;
        }
        let (ab, bc, ca) = ((a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0);
        todo.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
    }
    out
}

/// Which of `faces` show at all: the nearest at one or more points of a
/// fine grid over the view (a depth buffer), so faces wholly behind
/// others, or too small to see, are left out.
fn visible(
    faces: &[([Vec3; 3], f32)],
    look: Vec3,
    on_view: &impl Fn(Vec3) -> Vec2,
) -> (Vec<bool>, Buffer) {
    let flat: Vec<([Vec2; 3], [f32; 3])> = faces
        .iter()
        .map(|(c, _)| (c.map(on_view), c.map(|p| p.dot(look))))
        .collect();
    let (mut low, mut high) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for (points, _) in &flat {
        for p in points {
            low = low.min(*p);
            high = high.max(*p);
        }
    }
    let mut shows = vec![false; faces.len()];
    if !low.is_finite() {
        return (shows, Buffer::default());
    }
    // About 1600 points across the longer side: a hair at 1:50.
    let cell = ((high - low).max_element() / 1600.0).max(1e-3);
    let width = ((high.x - low.x) / cell).ceil() as usize + 1;
    let height = ((high.y - low.y) / cell).ceil() as usize + 1;
    let mut depth = vec![f32::INFINITY; width * height];
    let mut owner = vec![u32::MAX; width * height];
    for (index, (points, depths)) in flat.iter().enumerate() {
        let [a, b, c] = *points;
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-12 {
            continue;
        }
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        let x0 = ((lo.x - low.x) / cell).ceil().max(0.0) as usize;
        let y0 = ((lo.y - low.y) / cell).ceil().max(0.0) as usize;
        let x1 = (((hi.x - low.x) / cell).floor() as usize).min(width - 1);
        let y1 = (((hi.y - low.y) / cell).floor() as usize).min(height - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = low + Vec2::new(x as f32, y as f32) * cell;
                let wa = (b - p).perp_dot(c - p) / area;
                let wb = (c - p).perp_dot(a - p) / area;
                let wc = 1.0 - wa - wb;
                if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                    continue;
                }
                let d = wa * depths[0] + wb * depths[1] + wc * depths[2];
                let at = y * width + x;
                if d < depth[at] {
                    depth[at] = d;
                    owner[at] = index as u32;
                }
            }
        }
    }
    for &index in &owner {
        if let Some(shows) = shows.get_mut(index as usize) {
            *shows = true;
        }
    }
    (
        shows,
        Buffer {
            low,
            cell,
            width,
            height,
            depth,
            owner,
        },
    )
}

/// The nearest depth at each point of a grid over the view.
#[derive(Default)]
struct Buffer {
    low: Vec2,
    cell: f32,
    width: usize,
    height: usize,
    depth: Vec<f32>,
    /// Which face is nearest at each point (`u32::MAX`: none).
    owner: Vec<u32>,
}

impl Buffer {
    /// The face nearest at `at` on the view and its depth, if any.
    fn nearest(&self, at: Vec2) -> Option<(u32, f32)> {
        let x = ((at.x - self.low.x) / self.cell).round() as i64;
        let y = ((at.y - self.low.y) / self.cell).round() as i64;
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return None;
        }
        let at = y as usize * self.width + x as usize;
        (self.owner[at] != u32::MAX).then(|| (self.owner[at], self.depth[at]))
    }

    /// Whether face `index` is the nearest at one or more grid points
    /// inside the triangle `points` (on the view). A piece too small to
    /// hold a grid point counts as shown, so no gap opens.
    fn owns(&self, [a, b, c]: [Vec2; 3], index: u32) -> bool {
        if self.width == 0 {
            return true;
        }
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-12 {
            return true;
        }
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        let x0 = ((lo.x - self.low.x) / self.cell).ceil().max(0.0) as usize;
        let y0 = ((lo.y - self.low.y) / self.cell).ceil().max(0.0) as usize;
        let x1 =
            (((hi.x - self.low.x) / self.cell).floor().max(-1.0) as i64).min(self.width as i64 - 1);
        let y1 = (((hi.y - self.low.y) / self.cell).floor().max(-1.0) as i64)
            .min(self.height as i64 - 1);
        let mut any = false;
        for y in y0 as i64..=y1 {
            for x in x0 as i64..=x1 {
                let p = self.low + Vec2::new(x as f32, y as f32) * self.cell;
                let wa = (b - p).perp_dot(c - p) / area;
                let wb = (c - p).perp_dot(a - p) / area;
                if wa < -1e-4 || wb < -1e-4 || 1.0 - wa - wb < -1e-4 {
                    continue;
                }
                any = true;
                if self.owner[y as usize * self.width + x as usize] == index {
                    return true;
                }
            }
        }
        !any
    }

    /// Whether something `depth` deep at `at` on the view shows: nothing
    /// nearer at one or more grid points round it.
    fn shows(&self, at: Vec2, depth: f32) -> bool {
        if self.width == 0 {
            return true;
        }
        let x = ((at.x - self.low.x) / self.cell).round() as i64;
        let y = ((at.y - self.low.y) / self.cell).round() as i64;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
                    return true;
                }
                if self.depth[y as usize * self.width + x as usize] >= depth - 0.05 {
                    return true;
                }
            }
        }
        false
    }
}

/// A face's corners and grey.
type Face = ([Vec3; 3], f32);

/// The faces seen, grouped by the plane they lie in.
struct Planes {
    /// Each face's corners and grey.
    groups: std::collections::HashMap<(i32, i32, i32, i32), Vec<Face>>,
}

impl Planes {
    fn key(normal: Vec3, offset: f32) -> (i32, i32, i32, i32) {
        let n = (normal * 200.0).round();
        (
            n.x as i32,
            n.y as i32,
            n.z as i32,
            (offset * 50.0).round() as i32,
        )
    }

    fn of(faces: impl IntoIterator<Item = ([Vec3; 3], f32)>) -> Planes {
        let mut groups: std::collections::HashMap<_, Vec<([Vec3; 3], f32)>> =
            std::collections::HashMap::new();
        for (corners, grey) in faces {
            let normal = (corners[1] - corners[0])
                .cross(corners[2] - corners[0])
                .normalize_or_zero();
            groups
                .entry(Planes::key(normal, normal.dot(corners[0])))
                .or_default()
                .push((corners, grey));
        }
        Planes { groups }
    }
}

/// Plan units (8 cm): a step between two faces facing the same way, in
/// the same grey, shallower than this draws no line ([`shallow_step`]):
/// a wall's pieces a hair proud of each other, a roof's layers seen
/// from under it in a section.
const SEAM_STEP: f32 = 0.08 / axcenity_core::units::METRES_PER_UNIT as f32;

/// True when the edge `a`-`b` runs across a flat surface: faces in its
/// plane lie on both sides of it, as where two pieces of one wall or a
/// roof's triangles meet without sharing corners.
fn hidden_seam(planes: &Planes, a: Vec3, b: Vec3) -> bool {
    let middle = (a + b) / 2.0;
    let along = (b - a).normalize_or_zero();
    // Either side, a little off the edge, covered by a face in its plane
    // (any group of planes near enough: rounding can split one).
    let (mut left, mut right) = (false, false);
    for faces in planes.groups.values() {
        let Some((first, _)) = faces.first() else {
            continue;
        };
        let normal = (first[1] - first[0])
            .cross(first[2] - first[0])
            .normalize_or_zero();
        if (normal.dot(middle) - normal.dot(first[0])).abs() > 0.01
            || normal.dot(along).abs() > 0.01
        {
            continue;
        }
        let across = normal.cross(along) * 0.02;
        let covered = |p: Vec3| faces.iter().any(|(f, _)| in_triangle(f, normal, p));
        left = left || covered(middle + across);
        right = right || covered(middle - across);
        if left && right {
            return true;
        }
    }
    false
}

/// True when what shows either side of `at` (on the view, by the depth
/// buffer, `across` each way) is one surface: faces turned the same way
/// in the same grey, less than [`SEAM_STEP`] apart in depth, as where a
/// wall's piece beside a window stands a hair proud of the piece over
/// it. A window's frame (another grey) or a pipe's side (turned another
/// way) keeps its line.
fn shallow_step(buffer: &Buffer, faces: &[([Vec3; 3], f32)], at: Vec2, across: Vec2) -> bool {
    let (Some((one, near)), Some((two, far))) =
        (buffer.nearest(at + across), buffer.nearest(at - across))
    else {
        return false;
    };
    let (Some(one), Some(two)) = (faces.get(one as usize), faces.get(two as usize)) else {
        return false;
    };
    let normal = |c: &[Vec3; 3]| (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero();
    (near - far).abs() < SEAM_STEP
        && (one.1 - two.1).abs() < 0.02
        && normal(&one.0).dot(normal(&two.0)) > 0.999
}

/// Whether `p`, on the triangle's plane, is inside it.
fn in_triangle(t: &[Vec3; 3], normal: Vec3, p: Vec3) -> bool {
    (0..3).all(|i| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        (b - a).cross(p - a).dot(normal) >= -1e-6
    })
}

/// Where the triangle crosses the plane `p·look = depth`, if it does.
fn crossing(p: &[Vec3; 3], look: Vec3, depth: f32) -> Option<[Vec3; 2]> {
    let d = p.map(|p| p.dot(look) - depth);
    let mut points = Vec::new();
    for i in 0..3 {
        let (a, b) = (i, (i + 1) % 3);
        if (d[a] < 0.0) != (d[b] < 0.0) {
            let t = d[a] / (d[a] - d[b]);
            points.push(p[a] + (p[b] - p[a]) * t);
        }
    }
    (points.len() == 2 && points[0].distance_squared(points[1]) > 1e-8)
        .then(|| [points[0], points[1]])
}

/// The part of the polygon `points` where `side` is zero or more.
fn clip(points: &[Vec3], side: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(points.len() + 2);
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            let t = sa / (sa - sb);
            out.push(a + (b - a) * t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_keeps_the_side_asked_for() {
        let square = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 2.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
        ];
        let kept = clip(&square, |p| p.x - 1.0);
        assert_eq!(kept.len(), 4);
        assert!(kept.iter().all(|p| p.x >= 1.0 - 1e-6));
        assert!(clip(&square, |p| p.x - 5.0).is_empty());
        let across = crossing(&[square[0], square[1], square[2]], Vec3::X, 1.0).unwrap();
        assert!(across.iter().all(|p| (p.x - 1.0).abs() < 1e-6));
    }

    #[test]
    fn compass_names_turn_with_north() {
        let up = Vec2::NEG_Y;
        assert_eq!(compass_name(compass(up, Vec2::NEG_Y)), "North");
        assert_eq!(compass_name(compass(up, Vec2::X)), "East");
        assert_eq!(compass_name(compass(up, Vec2::Y)), "South");
        assert_eq!(compass_name(compass(up, Vec2::NEG_X)), "West");
        // North to the right of the page: the face to the right is north.
        assert_eq!(compass_name(compass(Vec2::X, Vec2::X)), "North");
        assert_eq!(compass_name(compass(Vec2::X, Vec2::Y)), "East");
    }

    #[test]
    fn a_face_wholly_behind_another_is_left_out_and_seams_are_hidden() {
        let look = Vec3::NEG_Z;
        let on_view = |p: Vec3| Vec2::new(p.dot(look.cross(Vec3::Y)), -p.y);
        let quad = |z: f32, x0: f32, x1: f32| {
            [
                (
                    [
                        Vec3::new(x0, 0.0, z),
                        Vec3::new(x1, 0.0, z),
                        Vec3::new(x1, 1.0, z),
                    ],
                    0.5,
                ),
                (
                    [
                        Vec3::new(x0, 0.0, z),
                        Vec3::new(x1, 1.0, z),
                        Vec3::new(x0, 1.0, z),
                    ],
                    0.5,
                ),
            ]
        };
        // A near square over a smaller far one (seen looking toward -z).
        let mut faces = quad(0.0, 0.0, 2.0).to_vec();
        faces.extend(quad(-1.0, 0.5, 1.5));
        let (shows, buffer) = visible(&faces, look, &on_view);
        assert_eq!(shows, [true, true, false, false]);
        assert!(buffer.shows(Vec2::new(1.0, -0.5), 0.0));
        assert!(!buffer.shows(Vec2::new(1.0, -0.5), 1.0));
        // Two pieces of one wall side by side: the line between is a seam.
        let mut wall = quad(0.0, 0.0, 1.0).to_vec();
        wall.extend(quad(0.0, 1.0, 2.0));
        let planes = Planes::of(wall.iter().copied());
        assert!(hidden_seam(
            &planes,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0)
        ));
        assert!(!hidden_seam(
            &planes,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 1.0, 0.0)
        ));
    }
}
