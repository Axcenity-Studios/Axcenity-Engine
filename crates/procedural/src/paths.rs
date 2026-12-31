//! Roads and paths on the terrain (procedural worlds PW4). A `TerrainPath`
//! inside a Spline says how wide the road is and what it does to the
//! ground: scatter rules keep off its strip, live, while it's there
//! ([`keep_offs`], read by [`terrain_scatter`](crate::terrain_scatter)),
//! and [`apply_path`] flattens and paints the ground under it (the editor's
//! Apply, an undo step, since heights and paint are saved).
//!
//! So a road doesn't end in a clean line, Apply can lay a second layer (a
//! gravel or dust shoulder) from the road's edge out over its `Falloff`,
//! break the paint's outer edge up with noise (`EdgeNoise`), and take the
//! painted foliage off the strip, thinning it over `ClearFalloff` past it;
//! scatter rules thin out over the same distance, live.
//!
//! Distances are seen from above: a strip is every point within half the
//! path's width of the curve, however the curve climbs.

use axcenity_core::spline::{Elevation, SplineCurve};
use axcenity_core::{
    ClassName, Color3, Instance, InstanceId, SampleRect, TerrainData, Value, World,
};
use axcenity_terrain::Placement;
use axcenity_terrain::brush::{Operation, PaintMode, paint_sample};
use axcenity_terrain::noise::{Noise, mix, smoothstep};
use glam::{Vec2, Vec3};

use crate::bikeways::BikeLane;
use crate::elevation::{Held, Shape, held_for, nearest_on, skirt};
use crate::streetscape::{GrateShape, VergeSurface};
use crate::strip_furniture::StreetTree;
use crate::terrain_scatter::fnv;
use crate::v3;

pub mod wheel_tracks;

/// Units between the points a keep-off strip is followed by.
const KEEP_OFF_SPACING: f32 = 2.0;
/// With a shoulder layer, the road's own layer blends into it over this
/// share of the falloff, so the shoulder shows beside the road.
const ROAD_EDGE: f32 = 0.25;
/// The seed of the noise that breaks a path's painted edge up. It's by
/// world position, so two paths (or two stretches of one) differ anyway.
const EDGE_NOISE_SEED: u64 = 0x0ED6_E5EE_D000_0001;

/// A TerrainPath's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PathSettings {
    pub width: f32,
    pub falloff: f32,
    pub flatten: bool,
    /// The TerrainLayer it paints, by name; empty for none.
    pub layer: String,
    /// The TerrainLayer its shoulders are painted with, from each edge out
    /// over `falloff`, by name; empty for none.
    pub shoulder_layer: String,
    /// 0 to 1: how much noise breaks the paint's outer edge up. The
    /// distance the paint reaches past the road's edge is `falloff` times
    /// 1 - `edge_noise` to 1 + `edge_noise`, from place to place.
    pub edge_noise: f32,
    /// Units across the edge noise's patches.
    pub noise_scale: f32,
    pub clear_scatter: bool,
    pub clear_margin: f32,
    /// Units past the cleared strip over which scatter thins out, from
    /// none at the strip to all of it.
    pub clear_falloff: f32,
    /// Route's steepest climb, in degrees.
    pub max_grade: f32,
    /// What it lays on the ground (`roads.rs`), and a material file drawn
    /// on it instead ("" for none).
    pub surface: Surface,
    pub surface_variant: String,
    /// The paint down its middle, and that paint's colour.
    pub center_line: Line,
    pub center_color: Color3,
    /// Lanes each way: white dashes between lanes going the same way.
    pub lanes_each_way: u32,
    /// Solid white lines along its edges.
    pub edge_lines: bool,
    /// A concrete curb and gutter along each edge, `curb_height` tall.
    pub curbs: bool,
    pub curb_height: f32,
    /// Units of sidewalk behind each curb (or each edge), 0 for none.
    pub sidewalk: f32,
    /// A roundabout's ring (`Roundabout`): every road meeting it gives
    /// way to it ([`junctions`](crate::junctions)) at a dashed line.
    pub roundabout: bool,
    /// Manhole covers down its lanes, on a paved road with curbs
    /// (`Manholes`, [`manholes`](crate::manholes)).
    pub manholes: bool,
    /// Storm drains in its curbs, on a paved road with curbs
    /// (`StormDrains`, [`storm_drains`](crate::storm_drains)).
    pub storm_drains: bool,
    /// Units of planting strip between the curb (or the edge) and the
    /// sidewalk, and what it is ([`streetscape`](crate::streetscape));
    /// only with a sidewalk.
    pub verge: f32,
    pub verge_surface: VergeSurface,
    /// Units between the street trees in the planting strip, 0 for none
    /// ([`strip_furniture`](crate::strip_furniture)), the shape of their
    /// grates in a paver strip, their kind, and whether a paver strip
    /// holds benches.
    pub tree_grates: f32,
    pub grate_shape: GrateShape,
    pub street_tree: StreetTree,
    pub strip_benches: bool,
    /// A boardwalk's edges ([`Railing`]), units between their posts, and
    /// units between its boards.
    pub railing: Railing,
    pub railing_posts: f32,
    pub plank_gap: f32,
    /// Whether a path people walk lays steps where it's steep
    /// ([`hill_steps`](crate::hill_steps)).
    pub hill_steps: bool,
    /// Curb ramps with tactile pads at its curbed corners.
    pub curb_ramps: bool,
    /// Bike lanes along each edge ([`bikeways`](crate::bikeways)), and
    /// whether they're painted green.
    pub bike_lanes: BikeLane,
    pub bike_lane_green: bool,
    /// Whether the bike lanes carry on through junctions, dotted (and
    /// dashed green with `bike_lane_green`).
    pub bike_lane_junctions: bool,
    /// What stands in a buffered bike lane's buffer.
    pub bike_separator: crate::bikeways::Separator,
    /// A parking lane along each curb
    /// ([`parking_lanes`](crate::parking_lanes)).
    pub parking_lanes: bool,
    /// Zebra crossings across it where it meets a bigger road
    /// ([`junctions`](crate::junctions)).
    pub crosswalks: bool,
    /// Stop lines across its lanes where it stops at a junction (with a
    /// centre line).
    pub stop_lines: bool,
    /// 0 to 1: the share of places along it that get a wear decal
    /// ([`roads`](crate::roads), `wear_decals::wear_along`).
    pub wear: f32,
    /// 0 to 1: how much of its wear on asphalt is tyres' (worn wheel
    /// paths, skid marks), so they get `wear` × this.
    pub tire_wear: f32,
    /// Units the middle sinks below the edges when Apply flattens it
    /// (with wheel tracks, the ruts below the strip between them).
    pub dip: f32,
    /// Two ruts worn where the wheels run, with the ground's own turf
    /// left between them (`WheelTracks`, [`wheel_tracks`]): only
    /// on a road that lays nothing, only its paint.
    /// What holds a painted path's edges (`path_edging`).
    pub edging: Edging,
    pub wheel_tracks: bool,
    /// Percent its surface falls from the crown down to each edge, so rain
    /// runs off ([`roads`](crate::roads) `Crown`). 2 by default.
    pub camber: f32,
    /// A concrete barrier down its middle (`MedianBarrier`,
    /// [`road_props`](crate::road_props)): the centre line is then painted
    /// each side of it, and the lanes between it and the edges.
    pub median: bool,
    /// Its heights follow the ground beside it, smoothed ([`road_line`]),
    /// instead of its Spline's.
    pub follow_ground: bool,
    /// A railway's (Surface Track, [`rail`](crate::rail)) tracks side by
    /// side, units between their middles, what its ties are and how
    /// rusty its rails are, 0 (in daily use) to 1 (long out of use).
    pub tracks: u32,
    pub track_spacing: f32,
    pub ties: crate::rail::Ties,
    pub rail_rust: f32,
    /// The speed (km/h) a railway is laid for: how much its curves are
    /// canted ([`rail::cant`](crate::rail::cant)) and how tight they may
    /// be. Whether a buffer stop ends each end of its track.
    pub line_speed: f32,
    pub buffer_stops: bool,
    /// A station on a railway (`rail/platforms.rs`): which sides its
    /// platforms stand on, how long they are (units), where their middle
    /// is (0 to 1 of the way along) and the name its boards show.
    pub platforms: crate::rail::Platforms,
    pub platform_length: f32,
    pub platform_at: f32,
    pub station_name: String,
    /// The canopy over its platforms' middle.
    pub platform_canopy: crate::rail::Canopy,
    /// Whether its station is on the surface, underground or elevated
    /// (a metro's).
    pub station_style: crate::rail::StationStyle,
    /// With retaining walls ([`road_props::wall_sides`](crate::road_props::wall_sides)),
    /// each side's (right, then left) wall's back, units from the line:
    /// past it Apply holds the ground up where it's higher than the road,
    /// for the wall to keep back. Not read from the path by
    /// [`of`](Self::of): who applies the road sets it.
    pub walls: [Option<f32>; 2],
    /// On a raised or sunk stretch, each side's (right, then left) units
    /// from the line Apply keeps the ground level before its sloped sides
    /// start, so barriers and poles stand on it
    /// ([`road_props::shelf_sides`](crate::road_props::shelf_sides)); the
    /// span where less. Not read from the path by [`of`](Self::of): who
    /// applies the road sets it.
    pub shelf: [f32; 2],
    /// Whether it lays box culverts through its fill (`Culverts`), so
    /// Apply opens their mouths.
    pub culverts: bool,
    /// The terrain layer (its place among the terrain's layers) Apply
    /// paints round its culverts' walls, where their soil meets the
    /// ground, or `None` to leave the paint: the culverts' soil is drawn
    /// in that layer's maps. Not read from the path by [`of`](Self::of):
    /// who applies the road sets it
    /// ([`structures::CULVERT_SOIL_LAYER`](crate::structures::CULVERT_SOIL_LAYER)
    /// if the terrain has it).
    pub soil_layer: Option<usize>,
    /// What other roads pave beside it where they meet it, which Apply
    /// keeps at road level rather than raising to its curbs' top
    /// ([`junctions::paved_beside`](crate::junctions::paved_beside)). Not
    /// read from the path by [`of`](Self::of): who applies the road sets
    /// it.
    pub beside: PavedBeside,
    /// Its `LineMarkings`: changes to its painted lines, line by line and
    /// stretch by stretch ([`lane_lines`](crate::lane_lines)).
    pub line_marks: Vec<crate::lane_lines::LineMark>,
    /// Where each of its Spline's points lies along it, as a share of its
    /// length, for placing `line_marks`. Not read by [`of`](Self::of):
    /// the road sets it ([`lane_lines::point_fractions`](crate::lane_lines::point_fractions));
    /// empty reads as one stretch.
    pub points: Vec<f64>,
}

/// What other roads pave beside a road where they meet it, seen from
/// above (X, Z): their paved widths, and the corners rounded between it
/// and them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PavedBeside {
    /// Each road's line and half its width.
    pub roads: Vec<(Vec<Vec2>, f32)>,
    /// Each corner rounded between it and them.
    pub corners: Vec<PavedCorner>,
    /// The bigger roads it meets, whose surface its Apply leaves to them
    /// (their own Apply lays the ground there at their height, which this
    /// road's own height near its end would otherwise pull to a step), and
    /// whose slope it bends to near them ([`grade`](Self::grade)).
    pub bigger: Vec<Bigger>,
    /// The smaller roads that come out of it (each stretch of one's line
    /// outside this road's surface, and how far out its Apply levels the
    /// ground, [`PathSettings::level_span`]), and the corners they lay:
    /// their Apply lays the ground across their own strip and over the
    /// corners, bent to this road's slope, and this road's Apply leaves it
    /// to them, so applying either road again changes neither.
    pub smaller: Vec<(Vec<Vec2>, f32)>,
    pub smaller_corners: Vec<PavedCorner>,
    /// The tracks it crosses at a level crossing, each one's line, half
    /// its bed's flat top (which its Apply leaves to the track's own) and
    /// how far either side its sidewalks' ramps down to the panels reach
    /// (where its Apply keeps the ground under them low)
    /// ([`rail_crossings::crossing_beside`](crate::rail_crossings::crossing_beside)).
    pub tracks: Vec<(Vec<Vec2>, f32, f32)>,
}

/// Units lower Apply lays the ground under a curbed side road's surface,
/// curbs and sidewalks near a bigger road ([`PavedBeside::near_bigger`]).
pub const JUNCTION_SINK: f32 = 0.15;

/// Units either side of its middle that keep their height: further than
/// the ground's cells its height is read from there.
const SINK_CLEAR: f32 = 3.0;

/// A corner rounded between two roads, seen from above (X, Z). Its
/// surface is beyond the arc from the middle, between its ends, out to
/// where the two roads' edges meet; its curb and sidewalk wrap inside the
/// arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PavedCorner {
    /// The middle of its arc.
    pub middle: Vec2,
    pub radius: f32,
    /// Where the arc starts and ends.
    pub from: Vec2,
    pub to: Vec2,
    /// How far from the middle the two roads' edges meet.
    pub reach: f32,
    /// How far inside the arc its curb and sidewalk reach (0 without
    /// curbs).
    pub behind: f32,
}

impl PavedCorner {
    /// Whether `at` is between the arc's ends, seen from its middle, and
    /// how far from the middle it is.
    fn sector(&self, at: Vec2) -> Option<f32> {
        let (from, to, v) = (
            self.from - self.middle,
            self.to - self.middle,
            at - self.middle,
        );
        let turn = from.perp_dot(to);
        let between = from.perp_dot(v) * turn >= 0.0 && v.perp_dot(to) * turn >= 0.0;
        between.then(|| v.length())
    }

    /// Whether `at` is on its surface.
    fn covers(&self, at: Vec2) -> bool {
        self.sector(at)
            .is_some_and(|away| away > self.radius && away <= self.reach + 0.5)
    }

    /// Whether `at` is anywhere it lays: its surface, and the curb,
    /// sidewalk and ground inside its arc that the curb return wraps.
    fn holds(&self, at: Vec2) -> bool {
        self.sector(at).is_some_and(|away| away <= self.reach + 0.5)
    }

    /// Whether `at` is under its curb or sidewalk.
    pub fn under_walk(&self, at: Vec2) -> bool {
        self.behind > 0.0
            && self.sector(at).is_some_and(|away| {
                away <= self.radius + 0.01 && away >= self.radius - self.behind - 0.01
            })
    }
}

/// A bigger road a road meets, seen from the smaller one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bigger {
    /// Its line ([`road_line`], every
    /// [`SPACING`](crate::roads::SPACING)), round to its first point again
    /// for a ring.
    pub line: Vec<Vec3>,
    /// Half its width.
    pub half: f32,
    /// How far out its Apply levels the ground
    /// ([`PathSettings::level_span`]): past its own strip and corners, the
    /// smaller road leaves that to it.
    pub span: f32,
    /// Units from its line the smaller road's height blends back to its
    /// own ([`junctions::meet_majors`](crate::junctions::meet_majors)).
    pub reach: f32,
    /// `line` in blocks, for [`Bigger::nearest`].
    pub blocks: crate::plan_index::LineBlocks,
}

impl Bigger {
    /// [`nearest_on`] its line, without measuring every segment.
    pub fn nearest(&self, at: Vec2) -> Option<(f32, f32, usize, f32)> {
        crate::plan_index::nearest_on(&self.line, &self.blocks, at)
    }

    /// Whether it brings a smaller road at `at` none of the way to its
    /// height (`weight` 0): beyond its reach, told without finding its
    /// nearest point.
    fn out_of_reach(&self, at: Vec2) -> bool {
        self.reach > self.half && self.blocks.all_farther_than(at, self.reach)
    }

    /// How much of the way to its height a smaller road is brought
    /// `away` units from its line, as
    /// [`junctions::meet_majors`](crate::junctions::meet_majors) brings
    /// it: all of it on its surface, easing to none at its reach.
    pub fn weight(&self, away: f32) -> f32 {
        if away <= self.half {
            1.0
        } else {
            1.0 - smoothstep(self.half, self.reach, away)
        }
    }
}

impl PavedBeside {
    /// Whether world `at` (X, Z) is on another road's surface (or gutter)
    /// or a corner's.
    pub fn covers(&self, at: Vec2) -> bool {
        let on_road = self
            .roads
            .iter()
            .any(|(line, half)| on_line(line, *half, at));
        on_road || self.corners.iter().any(|corner| corner.covers(at))
    }

    /// Whether world `at` (X, Z) is on the bed of a track this road
    /// crosses at a level crossing, which the track's own Apply lays.
    pub fn on_tracks(&self, at: Vec2) -> bool {
        self.tracks
            .iter()
            .any(|(line, half, _)| on_line(line, *half, at))
    }

    /// Whether world `at` (X, Z) is where this road's sidewalks ramp down
    /// to a level crossing's panels.
    pub fn by_track_ramps(&self, at: Vec2) -> bool {
        self.tracks
            .iter()
            .any(|(line, _, ramps)| on_line(line, *ramps, at))
    }

    /// Whether world `at` (X, Z) is where a smaller road coming out of it
    /// lays the ground (outside this road's own surface, `half` of it).
    pub fn left_to_smaller(&self, at: Vec2, away: f32, half: f32) -> bool {
        away > half
            && (self
                .smaller
                .iter()
                .any(|(line, span)| on_band(line, *span, at))
                || self.smaller_corners.iter().any(|corner| corner.holds(at)))
    }

    /// Whether world `at` (X, Z) is a bigger road's to lay, which this
    /// road's Apply leaves to it: on its surface (or gutter), or within
    /// how far out it levels the ground but off this road's own strip
    /// (`own`, this road's line outside the bigger roads' surfaces from
    /// [`own_strip`](Self::own_strip), out to `span`) and corners. Without
    /// that, the ground in a circle round this road's end, which stops in
    /// the bigger road's middle, took this road's height: over the bigger
    /// road's curbs either side of the mouth and its sidewalk across the
    /// way (0.37 units over one at a curbed junction on rolling ground).
    pub fn under_bigger(&self, at: Vec2, own: &[Vec<Vec2>], span: f32) -> bool {
        self.bigger.iter().any(|bigger| {
            bigger.nearest(at).is_some_and(|(away, ..)| {
                away <= bigger.half
                    || (away <= bigger.span
                        && !own.iter().any(|stretch| on_band(stretch, span, at))
                        && !self.corners.iter().any(|corner| corner.holds(at)))
            })
        })
    }

    /// Whether world `at` (X, Z) is near enough a bigger road this one
    /// comes out of for its height to read the ground that road shapes:
    /// within twice how far that road's height blends into this one.
    pub fn near_bigger(&self, at: Vec2) -> bool {
        self.bigger.iter().any(|bigger| {
            bigger
                .nearest(at)
                .is_some_and(|(away, ..)| away <= 2.0 * bigger.reach)
        })
    }

    /// The stretches of `line` (X, Z) outside the bigger roads' surfaces,
    /// each with its first point inside one, so it reaches their edge.
    pub fn own_strip(&self, line: &[Vec2]) -> Vec<Vec<Vec2>> {
        strips_outside(line, |p| {
            self.bigger.iter().any(|bigger| {
                bigger
                    .nearest(p)
                    .is_some_and(|(away, ..)| away <= bigger.half)
            })
        })
    }

    /// Most times its share of a point's height on its line a point beside
    /// it keeps of its own height before it met the bigger roads.
    const MOST_OWN: f32 = 4.0;

    /// Units to raise the road at world `at` (X, Z), whose own line's
    /// nearest point is `on_line` at height `line_y`, so it follows the
    /// slope of a bigger road it comes out of. Its line is brought to the
    /// bigger road's height where it is, all the way inside it and less
    /// further out ([`junctions::meet_majors`](crate::junctions::meet_majors));
    /// each point beside it is brought the same way to the bigger road's
    /// height where that point is, from the line's own height before it
    /// was. Without it, a mouth onto a road on a slope was level across,
    /// a step either side of where the line meets it (0.7 units at a
    /// corner 16 out on an 8% slope).
    pub fn grade(&self, at: Vec2, on_line: Vec2, line_y: f32) -> f32 {
        self.bigger
            .iter()
            .filter_map(|bigger| {
                if bigger.out_of_reach(at) && bigger.out_of_reach(on_line) {
                    return None;
                }
                let (away, there, ..) = bigger.nearest(at)?;
                let (line_away, line_there, ..) = bigger.nearest(on_line)?;
                let (weight, line_weight) = (bigger.weight(away), bigger.weight(line_away));
                if weight == 0.0 && line_weight == 0.0 {
                    return None;
                }
                // How far the line's height before it met the bigger road
                // stood from its height now (`line_weight` times its step
                // over the bigger road's, over what's left of it), as much
                // of it as is left at `at`: its share there over its share
                // on the line, held to [`Self::MOST_OWN`]. Where several
                // bigger roads blend into the line one alone can't take its
                // height apart (a mouth's corner fell hundreds of units at a
                // five-way crossing), and just past a bigger road's edge its
                // line is all but at its height, so what's left is a float's
                // rounding and dividing by it lifted the ground 1.7 units
                // through a T's asphalt.
                let left = 1.0 - weight;
                let share = if left <= 0.0 {
                    0.0
                } else if line_weight < 1.0 {
                    (left / (1.0 - line_weight)).min(Self::MOST_OWN)
                } else {
                    Self::MOST_OWN
                };
                let own = line_weight * (line_y - line_there) * share;
                Some(own + (there - line_y) * weight)
            })
            .sum()
    }
}

/// The stretches of `line` whose points aren't `inside`, each with the
/// point inside next to it on either end, so it reaches the edge.
pub(crate) fn strips_outside(line: &[Vec2], inside: impl Fn(Vec2) -> bool) -> Vec<Vec<Vec2>> {
    let out: Vec<bool> = line.iter().map(|&p| !inside(p)).collect();
    let keep =
        |i: usize| out[i] || (i > 0 && out[i - 1]) || out.get(i + 1).copied().unwrap_or(false);
    let mut strips: Vec<Vec<Vec2>> = Vec::new();
    let mut open = false;
    for (i, &p) in line.iter().enumerate() {
        // A stretch goes on while it's outside, or steps in or out.
        let joined = i > 0 && (out[i] || out[i - 1]);
        if keep(i) {
            if open && joined {
                strips.last_mut().unwrap().push(p);
            } else {
                strips.push(vec![p]);
            }
            open = true;
        } else {
            open = false;
        }
    }
    strips.retain(|strip| strip.len() > 1);
    strips
}

/// Whether `at` is within `half` of `line` (X, Z) across it: beside its
/// stretches, or round a bend between two, but not round its ends.
fn on_band(line: &[Vec2], half: f32, at: Vec2) -> bool {
    let beside = line.windows(2).any(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let ab = b - a;
        let t = (at - a).dot(ab) / ab.length_squared().max(1e-9);
        (0.0..=1.0).contains(&t) && (a + ab * t).distance(at) <= half
    });
    beside
        || line.len() > 2
            && line[1..line.len() - 1]
                .iter()
                .any(|&bend| bend.distance(at) <= half)
}

/// Whether `at` is within `half` of `line` (X, Z), seen from above.
pub(crate) fn on_line(line: &[Vec2], half: f32, at: Vec2) -> bool {
    line.windows(2).any(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let ab = b - a;
        let t = ((at - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (a + ab * t).distance(at) <= half
    })
}

/// What a TerrainPath lays on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    /// Nothing: the ground's own paint is the path.
    #[default]
    None,
    Asphalt,
    Concrete,
    /// Stone setts in rows across the road (a photographed set the editor
    /// writes into the project, like the asphalt).
    Cobblestone,
    /// Wooden boards laid across it, each its own piece with a gap
    /// between: a boardwalk.
    Planks,
    /// Railway track: steel rails on ties in a bed of crushed stone
    /// ballast ([`rail`](crate::rail)), one track or more side by side.
    Track,
}

/// The paint down a TerrainPath's middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Line {
    #[default]
    None,
    Dashed,
    Solid,
    DoubleSolid,
}

/// Units of a sidewalk `walk` deep behind its curb that a curb ramp may
/// slope down over (its run takes at most
/// [`RAMP_MOST`](crate::streetscape::RAMP_MOST) of the walk), and a little
/// more: Apply keeps the ground low under it.
pub fn ramp_reach(walk: f32) -> f32 {
    (walk * crate::streetscape::RAMP_MOST as f32 + 0.1).min(walk)
}

/// Units across a curb's top (about 15 cm).
pub const CURB_WIDTH: f32 = 0.45;
/// Units of concrete gutter pan in front of a curb, inside the road's
/// width: about 450 mm, the wide end of a street's 300 to 450 mm pan, so
/// a catch basin's grate fits in it.
pub const GUTTER: f32 = 1.3;
/// Units the gutter pan's edge at the curb sinks below its lip at the
/// surface, so water runs to the curb: 35 mm over its 450 mm, about 1 in
/// 12 as a pan is laid. It's deeper than [`SURFACE_RISE`], so Apply sinks
/// the ground under the pan to keep it out of sight.
pub const GUTTER_FALL: f32 = 0.1;
/// Units above a road's line Apply lays the ground under its gutter pans
/// and the solid pieces behind its curbs: well under the pan's foot at
/// the curb, as the ground between a terrain's samples (2 units apart in
/// an ordinary one) is drawn straight from the one under the surface (at
/// the line) to the next, and at the pan's foot, 1.3 units from the
/// surface's edge, it can still be a third of the way up to it. A curb
/// ramp comes down to the pan there, and shows any ground above it.
pub const UNDER_PAN: f32 = SURFACE_RISE - GUTTER_FALL - 0.1;
/// Units a mulch planting strip's top lies under the curb's
/// ([`streetscape::verge_sink`](crate::streetscape)).
pub const MULCH_SINK: f32 = 0.08;
/// Units a road's surface stands above its line (and the ground Apply
/// lays under it), so the two never draw on top of each other.
pub const SURFACE_RISE: f32 = 0.06;
/// Units beside the strip and its falloff where [`road_line`] reads the
/// ground, so what Apply changes doesn't change the line: past the
/// diagonal of an ordinary terrain's 2-unit cell, as the ground at a spot
/// is read from its cell's corners.
const GROUND_READ: f32 = 3.0;

/// Units past a road's [`span`](PathSettings::span) Apply keeps the
/// ground level (at the sidewalk's or the edge's height) before it falls
/// off: a little over the diagonal of an ordinary terrain's 2-unit cell,
/// so no cell has a corner under the road and another on the ground
/// rising or falling beside it.
pub const LEVEL_MARGIN: f32 = 3.0;
/// Units the line's heights are smoothed over with `FollowGround`.
const GROUND_SMOOTHING: f32 = 24.0;

impl PathSettings {
    /// A TerrainPath's settings, or `None` for another class or one that's
    /// switched off.
    pub fn of(instance: &Instance) -> Option<PathSettings> {
        if instance.class() != ClassName::TerrainPath
            || instance.property("Enabled") != Some(&Value::Bool(true))
        {
            return None;
        }
        let number = |name, default: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let on = |name| instance.property(name) == Some(&Value::Bool(true));
        let text = |name| {
            instance
                .property(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let item = |name| match instance.property(name) {
            Some(Value::EnumItem(item)) => item.item.as_str(),
            _ => "",
        };
        Some(PathSettings {
            width: number("Width", 8.0).max(0.0),
            falloff: number("Falloff", 4.0).max(0.0),
            flatten: on("Flatten"),
            layer: text("Layer"),
            shoulder_layer: text("ShoulderLayer"),
            edge_noise: number("EdgeNoise", 0.5).clamp(0.0, 1.0),
            noise_scale: number("NoiseScale", 10.0).max(0.5),
            clear_scatter: on("ClearScatter"),
            clear_margin: number("ClearMargin", 1.0).max(0.0),
            clear_falloff: number("ClearFalloff", 4.0).max(0.0),
            max_grade: number("MaxGrade", 8.0).clamp(0.5, 60.0),
            surface: match item("Surface") {
                "Asphalt" => Surface::Asphalt,
                "Concrete" => Surface::Concrete,
                "Cobblestone" => Surface::Cobblestone,
                "Planks" => Surface::Planks,
                "Track" => Surface::Track,
                _ => Surface::None,
            },
            surface_variant: text("SurfaceMaterialVariant"),
            center_line: match item("CenterLine") {
                "Dashed" => Line::Dashed,
                "Solid" => Line::Solid,
                "DoubleSolid" => Line::DoubleSolid,
                _ => Line::None,
            },
            center_color: instance
                .property("CenterLineColor")
                .and_then(Value::as_color3)
                .unwrap_or(Color3::new(0.93, 0.74, 0.12)),
            lanes_each_way: number("LanesEachWay", 1.0).round().clamp(1.0, 8.0) as u32,
            edge_lines: on("EdgeLines"),
            curbs: on("Curbs"),
            curb_height: number("CurbHeight", 0.45).clamp(0.05, 4.0),
            sidewalk: number("SidewalkWidth", 0.0).clamp(0.0, 100.0),
            roundabout: on("Roundabout"),
            manholes: on("Manholes"),
            storm_drains: on("StormDrains"),
            wheel_tracks: on("WheelTracks"),
            verge: number("Verge", 0.0).clamp(0.0, 100.0),
            verge_surface: VergeSurface::from_name(item("VergeSurface")),
            tree_grates: number("TreeGrateSpacing", 0.0).clamp(0.0, 1000.0),
            grate_shape: GrateShape::from_name(item("TreeGrateShape")),
            street_tree: StreetTree::from_name(item("StreetTree")),
            strip_benches: instance.property("StripBenches") != Some(&Value::Bool(false)),
            railing: Railing::from_name(item("BoardwalkRailing")),
            railing_posts: number("RailingPostSpacing", 5.0).clamp(2.0, 60.0),
            plank_gap: number("PlankGap", 0.05).clamp(0.0, 0.3),
            hill_steps: instance.property("HillSteps") == Some(&Value::Bool(true)),
            edging: Edging::from_name(item("PathEdging")),
            curb_ramps: instance.property("CurbRamps") != Some(&Value::Bool(false)),
            bike_lanes: BikeLane::from_name(item("BikeLanes")),
            bike_lane_green: on("BikeLaneGreen"),
            bike_lane_junctions: instance.property("BikeLaneJunctions")
                != Some(&Value::Bool(false)),
            bike_separator: crate::bikeways::Separator::from_name(item("BikeLaneSeparator")),
            parking_lanes: on("ParkingLanes"),
            crosswalks: on("Crosswalks"),
            stop_lines: instance.property("StopLines") != Some(&Value::Bool(false)),
            wear: number("Wear", 0.0).clamp(0.0, 1.0),
            tire_wear: number("TireWear", 0.5).clamp(0.0, 1.0),
            dip: number("Dip", 0.0).clamp(0.0, 20.0),
            camber: number("Camber", 2.0).clamp(0.0, 8.0),
            follow_ground: on("FollowGround"),
            tracks: number("Tracks", 1.0).round().clamp(1.0, 4.0) as u32,
            track_spacing: number("TrackSpacing", crate::rail::TRACK_SPACING as f32)
                .clamp(crate::rail::TIGHTEST_SPACING as f32, 100.0),
            ties: crate::rail::Ties::from_name(item("Ties")),
            rail_rust: number("RailRust", 0.0).clamp(0.0, 1.0),
            line_speed: number("LineSpeed", crate::rail::LINE_SPEED as f32).clamp(0.0, 400.0),
            buffer_stops: instance.property("BufferStops") != Some(&Value::Bool(false)),
            platforms: crate::rail::Platforms::from_name(item("Platforms")),
            platform_length: number("PlatformLength", crate::rail::PLATFORM_LENGTH as f32)
                .clamp(crate::rail::SHORTEST_PLATFORM as f32, 2000.0),
            platform_at: number("PlatformAt", 0.5).clamp(0.0, 1.0),
            station_name: text("StationName"),
            platform_canopy: crate::rail::Canopy::from_name(item("PlatformCanopy")),
            station_style: crate::rail::StationStyle::from_name(item("StationStyle")),
            median: on("MedianBarrier"),
            walls: [None; 2],
            shelf: [0.0; 2],
            culverts: matches!(
                instance.property("Culverts"),
                Some(Value::EnumItem(item)) if item.item == "Box"
            ),
            soil_layer: None,
            beside: PavedBeside::default(),
            line_marks: crate::lane_lines::parse(&text("LineMarkings")),
            points: Vec::new(),
        })
    }
}

/// What stands along a boardwalk's edges (only on a [`Surface::Planks`]
/// path): nothing, low posts over an edge board, or a railing.
/// What holds a painted path's edges crisp against the ground beside it
/// (`PathEdging`, [`crate::path_edging`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edging {
    /// The paint's own ragged edge.
    #[default]
    None,
    /// A thin weathering steel strip.
    Steel,
    /// A treated timber board on edge.
    Timber,
    /// A row of precast concrete edgings.
    Concrete,
}

impl Edging {
    pub const NAMES: [&'static str; 4] = ["None", "Steel", "Timber", "Concrete"];

    pub fn from_name(name: &str) -> Edging {
        match name {
            "Steel" => Edging::Steel,
            "Timber" => Edging::Timber,
            "Concrete" => Edging::Concrete,
            _ => Edging::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Edging::None => "None",
            Edging::Steel => "Steel",
            Edging::Timber => "Timber",
            Edging::Concrete => "Concrete",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Railing {
    /// Bare edges.
    #[default]
    None,
    /// Posts 600 mm high along each edge over a board on edge (a wheel
    /// stop), as on a boardwalk through a marsh.
    Posts,
    /// A guard 1.07 m high: posts, a flat cap rail on them, two rails
    /// between and the edge board.
    Railing,
}

impl Railing {
    pub const NAMES: [&'static str; 3] = ["None", "Posts", "Railing"];

    pub fn from_name(name: &str) -> Railing {
        match name {
            "Posts" => Railing::Posts,
            "Railing" => Railing::Railing,
            _ => Railing::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Railing::None => "None",
            Railing::Posts => "Posts",
            Railing::Railing => "Railing",
        }
    }
}

impl PathSettings {
    /// Units from its line to the outside of what it lays on the ground:
    /// half its width, then its curb and sidewalk.
    pub fn span(&self) -> f32 {
        let curb = if self.curbs { CURB_WIDTH } else { 0.0 };
        self.width / 2.0 + curb + self.walk_width()
    }

    /// Units from the curve Apply keeps the ground level out to: its
    /// [`span`](Self::span), and for a road that lays anything,
    /// [`LEVEL_MARGIN`] more, so the terrain's cells that cross the road's
    /// edge don't rise up through it.
    pub fn level_span(&self) -> f32 {
        self.span() + if self.builds() { LEVEL_MARGIN } else { 0.0 }
    }

    /// Units from the curve Apply keeps the ground low out to behind a
    /// curb (under the gutter pan's height, [`UNDER_PAN`]): the curb, and
    /// as much of the sidewalk behind it as a curb ramp may slope down
    /// over ([`ramp_reach`]), so no terrain cell stands up in front of
    /// the curb or through a ramp. Past that it's a hair under the
    /// sidewalk's top, inside its slab, so the ground comes up to the
    /// sidewalk's back edge. It was low under the whole sidewalk, and the
    /// terrain's cells (2 units on a new terrain) sloped back up behind it
    /// from there, leaving the slab's back standing out of the grass as a
    /// dark edge (2026-12-30).
    pub fn low_behind_curb(&self) -> f32 {
        let curb = self.width / 2.0 + CURB_WIDTH;
        let solid = self.solid_behind_curb();
        if solid <= curb {
            return solid;
        }
        curb + ramp_reach(solid - curb)
    }

    /// Units from the curve to where the solid pieces behind a curb end
    /// (all of them reach down under the ground): the curb, then a
    /// paved or mulched planting strip and the sidewalk behind it. A
    /// grass strip is the ground itself, so only the curb counts.
    fn solid_behind_curb(&self) -> f32 {
        let curb = self.width / 2.0 + CURB_WIDTH;
        if self.sidewalk <= 0.0 {
            return curb;
        }
        let paved_verge =
            self.verge <= 0.0 || crate::streetscape::verge_look(self.verge_surface).is_some();
        if paved_verge {
            curb + self.verge + self.sidewalk
        } else {
            curb
        }
    }

    /// Units behind each curb (or edge) to the sidewalk's back: its
    /// planting strip and its sidewalk, 0 without a sidewalk.
    pub fn walk_width(&self) -> f32 {
        if self.sidewalk > 0.0 {
            self.verge + self.sidewalk
        } else {
            0.0
        }
    }

    /// Whether it lays anything on the ground ([`roads`](crate::roads)).
    pub fn builds(&self) -> bool {
        self.surface != Surface::None || self.curbs || self.sidewalk > 0.0
    }

    /// Whether Apply wears it into two ruts ([`wheel_tracks`]): asked for,
    /// on a road that lays nothing.
    pub fn has_wheel_tracks(&self) -> bool {
        self.wheel_tracks && !self.builds()
    }

    /// Units above its line the ground goes `away` units from it when
    /// Apply flattens: level under its surface, sunk by `Dip` towards the
    /// middle, a little below the gutter pan in front of each curb and on
    /// under the solid pieces behind it ([`Self::solid_behind_curb`]: were
    /// it up at their top there, the terrain's cells crossing the curb's
    /// face would stand up in front of it in wedges), and up at the curbs'
    /// top past them, so a grass strip or the ground meets them.
    pub fn ground_offset(&self, away: f32) -> f32 {
        let half = self.width / 2.0;
        if self.curbs && away > half && away < self.low_behind_curb() - 0.01 {
            return UNDER_PAN;
        }
        if self.curbs && away > half {
            // Under a mulch planting strip, below the mulch.
            let verge = half + CURB_WIDTH;
            if self.sidewalk > 0.0
                && self.verge_surface == VergeSurface::Mulch
                && away > verge
                && away < verge + self.verge
            {
                return SURFACE_RISE + self.curb_height - MULCH_SINK - 0.02;
            }
            // A hair under the curb's top, so it shows its edge.
            return SURFACE_RISE + self.curb_height - 0.04;
        }
        if self.curbs && away > half - GUTTER.min(half) {
            // Under the gutter pan, a little below its foot at the curb.
            return UNDER_PAN;
        }
        if self.has_wheel_tracks() {
            return -(self.dip + wheel_tracks::RUT_SINK) * wheel_tracks::rut(away);
        }
        if self.dip > 0.0 && half > 0.0 {
            return -self.dip * (1.0 - smoothstep(0.0, half, away));
        }
        0.0
    }

    /// The most units from the curve its paint reaches: its span, then
    /// the falloff at its widest (where the edge noise is strongest).
    pub fn paint_reach(&self) -> f32 {
        self.span() + self.falloff * (1.0 + self.edge_noise)
    }

    /// How far the paint reaches past the road's edge at world `at` (X,
    /// Z), as a share of the falloff: 1 without edge noise, else from
    /// 1 - `edge_noise` to 1 + `edge_noise`, changing smoothly from place
    /// to place.
    pub fn edge_reach(&self, at: Vec2) -> f32 {
        if self.ragged() <= 0.0 {
            return 1.0;
        }
        let scale = self.noise_scale.max(0.5);
        // Fractal noise stays mostly within ±0.6.
        let n = (Noise::new(EDGE_NOISE_SEED).fbm(at.x / scale, at.y / scale, 3, 0.5, 2.0) / 0.6)
            .clamp(-1.0, 1.0);
        1.0 + n * self.ragged()
    }

    /// How ragged the paint's outer edge is: `edge_noise`, or none where
    /// edging holds the edge ([`crate::path_edging::edged`]).
    pub fn ragged(&self) -> f32 {
        if crate::path_edging::edged(self) {
            0.0
        } else {
            self.edge_noise
        }
    }

    /// How much of each layer Apply paints `away` units from the curve at
    /// world `at` (X, Z), each 0 to 1: the path's own `Layer`, then its
    /// `ShoulderLayer`. Both are full on the road (within half its width).
    /// Past its edge the shoulder fades out over the falloff (times
    /// [`edge_reach`](Self::edge_reach), so its outer edge is ragged). The
    /// road's own layer does the same without a shoulder; with one
    /// (`shoulder`), it blends into it over the first quarter of that, so
    /// the shoulder shows beside it. With wheel tracks, the road's layer
    /// is worn in as [`wheel_tracks::worn`] says and the shoulder isn't
    /// painted.
    pub fn paint_amounts(&self, away: f32, at: Vec2, shoulder: bool) -> (f32, f32) {
        if self.has_wheel_tracks() {
            return (wheel_tracks::worn(away, at), 0.0);
        }
        let half = self.span();
        if away <= half {
            return (1.0, 1.0);
        }
        // Edging holds the path's own layer in: it fades out just past
        // the edging, not over the whole falloff, so the grass comes up
        // to it (but doesn't lean over it).
        if crate::path_edging::edged(self) {
            let fade = smoothstep(half, half + crate::path_edging::PAINT_PAST, away);
            return (1.0 - fade, 0.0);
        }
        let band = self.falloff * self.edge_reach(at);
        let fade = |band: f32| 1.0 - smoothstep(half, half + band, away);
        if shoulder {
            (fade(band * ROAD_EDGE), fade(band))
        } else {
            (fade(band), 0.0)
        }
    }

    /// 0 to 1: how much of the scatter `away` units from the curve is
    /// kept: none within half the width and the clear margin, then more
    /// and more over the clear falloff, and all of it past that.
    pub fn scatter_kept(&self, away: f32) -> f32 {
        let reach = self.span() + self.clear_margin;
        if away <= reach {
            0.0
        } else {
            smoothstep(reach, reach + self.clear_falloff, away)
        }
    }
}

/// A number from 0 up to (not including) 1 for a spot (X and Z, in any
/// units), the same on every device: what a spot's chance of being kept
/// in a thinning strip is rolled against.
pub(crate) fn spot_roll(at: Vec2) -> f32 {
    let hash = mix(0x7A11_0FF5_0000_0000
        ^ u64::from(at.x.to_bits())
        ^ u64::from(at.y.to_bits()).rotate_left(32));
    (hash >> 40) as f32 / (1u64 << 24) as f32
}

/// A strip scatter rules keep off: within `reach` units of `line`, seen
/// from above (world X and Z), thinning out over `fade` units past that.
#[derive(Clone, Debug, PartialEq)]
pub struct KeepOff {
    pub line: Vec<Vec2>,
    pub reach: f32,
    /// Units past `reach` over which rules place fewer and fewer.
    pub fade: f32,
    /// The strip's box.
    pub min: Vec2,
    pub max: Vec2,
    /// Of the line and reach, to tell when the strip changed.
    pub hash: u64,
}

impl KeepOff {
    /// The strip within `reach` units of `line`, or `None` without points.
    pub fn new(line: Vec<Vec2>, reach: f32) -> Option<KeepOff> {
        Self::with_fade(line, reach, 0.0)
    }

    /// [`new`](Self::new), thinning out over `fade` units past `reach`.
    pub fn with_fade(line: Vec<Vec2>, reach: f32, fade: f32) -> Option<KeepOff> {
        if line.is_empty() {
            return None;
        }
        let fade = fade.max(0.0);
        let (min, max) = line
            .iter()
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(min, max), &p| {
                (min.min(p), max.max(p))
            });
        let mut bytes = Vec::with_capacity(line.len() * 8 + 4);
        for p in &line {
            bytes.extend(p.x.to_bits().to_le_bytes());
            bytes.extend(p.y.to_bits().to_le_bytes());
        }
        bytes.extend(reach.to_bits().to_le_bytes());
        // Left out without a fade, so a strip that doesn't thin keeps the
        // hash it always had.
        if fade > 0.0 {
            bytes.extend(fade.to_bits().to_le_bytes());
        }
        Some(KeepOff {
            hash: fnv(&bytes),
            min: min - Vec2::splat(reach + fade),
            max: max + Vec2::splat(reach + fade),
            line,
            reach,
            fade,
        })
    }

    /// How far world `at` (X, Z) is from the line, squared.
    fn distance_squared(&self, at: Vec2) -> f32 {
        if self.line.len() == 1 {
            return self.line[0].distance_squared(at);
        }
        self.line
            .windows(2)
            .map(|pair| segment_distance_squared(pair[0], pair[1], at))
            .fold(f32::INFINITY, f32::min)
    }

    /// Whether a rule's spot at world `at` (X, Z) is left out: always
    /// inside the strip, and past it over the fade more and more are kept
    /// (each spot by a number of its own, so the same ones on every
    /// device).
    pub fn clears(&self, at: Vec2) -> bool {
        if at.x < self.min.x || at.y < self.min.y || at.x > self.max.x || at.y > self.max.y {
            return false;
        }
        let away = self.distance_squared(at).sqrt();
        if away <= self.reach {
            return true;
        }
        if self.fade <= 0.0 || away >= self.reach + self.fade {
            return false;
        }
        spot_roll(at) >= smoothstep(self.reach, self.reach + self.fade, away)
    }

    /// Whether world `at` (X, Z) is inside the strip (not its fade).
    pub fn covers(&self, at: Vec2) -> bool {
        if at.x < self.min.x || at.y < self.min.y || at.x > self.max.x || at.y > self.max.y {
            return false;
        }
        let reach = self.reach * self.reach;
        if self.line.len() == 1 {
            return self.line[0].distance_squared(at) <= reach;
        }
        self.line
            .windows(2)
            .any(|pair| segment_distance_squared(pair[0], pair[1], at) <= reach)
    }

    /// Whether the strip's box overlaps the box from `min` to `max`.
    pub fn overlaps(&self, min: Vec2, max: Vec2) -> bool {
        self.min.x <= max.x && self.min.y <= max.y && self.max.x >= min.x && self.max.y >= min.y
    }
}

fn segment_distance_squared(a: Vec2, b: Vec2, at: Vec2) -> f32 {
    let along = b - a;
    let t = if along.length_squared() > 1e-12 {
        ((at - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + along * t).distance_squared(at)
}

/// The points the TerrainPath `path`'s road runs through, about `spacing`
/// units apart along its Spline's curve. With `FollowGround` each point's
/// height is the ground's beside the road (on both sides, just past its
/// span and falloff, where Apply doesn't change it), or where another
/// road's Apply shapes that, the ground under it; smoothed along the road
/// over [`GROUND_SMOOTHING`] units; elsewhere, and off any terrain,
/// it's the curve's. Stretches off the ground (each point's `Elevation`,
/// [`elevation`](crate::elevation)) are at the curve's height, easing to
/// it along a ramp from the ground. `None` without a curve or when it's
/// off.
pub fn road_line(world: &World, path: InstanceId, spacing: f32) -> Option<Vec<Vec3>> {
    road_line_held(world, path, spacing).map(|(line, _)| line)
}

/// What holds the road of `settings` on the Spline `spline` up from each
/// of its points, in the order its curve passes them: each point's
/// `Elevation`, an `Automatic` one as its height over the ground makes it
/// ([`elevation::automatic`](crate::elevation::automatic)), the ground
/// under it read as [`ground_under_points`] reads it.
pub fn point_elevations(
    world: &World,
    settings: &PathSettings,
    spline: InstanceId,
) -> Vec<Elevation> {
    let points = control_points(world, spline);
    if points.iter().all(|(_, e, _)| *e != Elevation::Automatic) {
        return points.into_iter().map(|(_, e, _)| e).collect();
    }
    let under = under_points(world, settings, &points);
    points
        .iter()
        .zip(under)
        .map(|(&(_, elevation, p), under)| crate::elevation::automatic(elevation, p.y, under))
        .collect()
}

/// The ground under each point of the Spline `spline` (with the point,
/// in the order its curve passes them) for a road of `settings`, as its
/// `Automatic` height reads it: on both sides of the point, just past the
/// road's span and falloff, where its own Apply doesn't change it (as
/// [`road_line`] reads it), or the top of a block the point is on. Page
/// Up and Page Down raise a placed point over this.
pub fn ground_under_points(
    world: &World,
    settings: &PathSettings,
    spline: InstanceId,
) -> Vec<(InstanceId, Option<f32>)> {
    let points = control_points(world, spline);
    let under = under_points(world, settings, &points);
    points.iter().map(|&(id, _, _)| id).zip(under).collect()
}

/// The Spline `spline`'s points, each with its `Elevation` and where it is.
fn control_points(world: &World, spline: InstanceId) -> Vec<(InstanceId, Elevation, Vec3)> {
    use axcenity_core::spline::ControlPoint;
    let Some(instance) = world.get(spline) else {
        return Vec::new();
    };
    instance
        .children()
        .iter()
        .filter(|&&child| {
            world
                .get(child)
                .is_some_and(|c| c.class() == ClassName::SplinePoint)
        })
        .filter_map(|&child| {
            let point = ControlPoint::of(world, child)?;
            Some((child, Elevation::of(world, child), v3(point.position)))
        })
        .collect()
}

/// The top of a block under `at` that the path lies on ([`Tops::at`]
/// under `up_to`), `along` the way it runs there. A railway lies only on
/// a block that holds its whole bed: one as wide as the track at least,
/// its top level under both of the bed's edges. A train can't climb a
/// step, so a small block under the ballast (the sample scenes' red
/// Block) is buried, not ridden over in a hump. A road lies on any block
/// it crosses.
///
/// [`Tops::at`]: crate::part_tops::Tops::at
fn block_top(
    tops: &crate::part_tops::Tops,
    settings: &PathSettings,
    at: Vec2,
    along: Vec2,
    up_to: f32,
) -> Option<f32> {
    let top = tops.at(at, up_to)?;
    if settings.surface != Surface::Track {
        return Some(top);
    }
    let right = Vec2::new(-along.y, along.x) * (settings.width / 2.0);
    [right, -right]
        .into_iter()
        .all(|out| {
            tops.at(at + out, up_to)
                .is_some_and(|edge| (edge - top).abs() <= BED_LEVEL)
        })
        .then_some(top)
}

/// How much a block's top may differ under a railway's bed, units: a
/// few centimetres.
const BED_LEVEL: f32 = 0.2;

/// The way `line` runs at its point `i`, seen from above.
fn along_at(line: &[Vec3], i: usize) -> Vec2 {
    let before = line[i.saturating_sub(1)];
    let after = line[(i + 1).min(line.len() - 1)];
    Vec2::new(after.x - before.x, after.z - before.z).normalize_or_zero()
}

/// The ground under each of `points` ([`ground_under_points`]).
fn under_points(
    world: &World,
    settings: &PathSettings,
    points: &[(InstanceId, Elevation, Vec3)],
) -> Vec<Option<f32>> {
    let terrains = ground(world);
    let tops = crate::part_tops::Tops::of(world);
    let read = settings.level_span() + settings.falloff + GROUND_READ;
    let line: Vec<Vec3> = points.iter().map(|point| point.2).collect();
    (0..points.len())
        .map(|i| {
            let p = points[i].2;
            let at = Vec2::new(p.x, p.z);
            let terrain = ground_at(&terrains, at);
            let top = block_top(
                &tops,
                settings,
                at,
                along_at(&line, i),
                p.y + crate::part_tops::TOP_REACH,
            )
            .filter(|&top| terrain.is_none_or(|g| top > g));
            top.or_else(|| {
                let before = points[i.saturating_sub(1)].2;
                let after = points[(i + 1).min(points.len() - 1)].2;
                let along = Vec2::new(after.x - before.x, after.z - before.z).normalize_or_zero();
                let right = Vec2::new(-along.y, along.x);
                let sides: Vec<f32> = [right, -right]
                    .into_iter()
                    .filter_map(|out| ground_at(&terrains, at + out * read))
                    .collect();
                if sides.is_empty() {
                    terrain
                } else {
                    Some(sides.iter().sum::<f32>() / sides.len() as f32)
                }
            })
        })
        .collect()
}

/// Units past a road's level shelf that raised earth over it stops
/// short, for the abutment the bridge over it then stands on (about 3 m).
const FILL_CLEAR: f32 = 3.0 / axcenity_core::units::METRES_PER_UNIT as f32;

/// Turns raised earth (`Embankment`) over another road into a bridge: the
/// points of `line` (the road `path`'s) more than
/// [`MEET_HEIGHT`](crate::elevation::MEET_HEIGHT) over another road and
/// within its level shelf and [`FILL_CLEAR`] of it, so the earth stops
/// short of it on each side and a span carries the road over, rather than
/// the fill burying it. Other roads' heights are their curves' (the
/// ground under a road on the ground), not their built lines, so reading
/// them never reads this road back.
fn bridged_over_roads(world: &World, path: InstanceId, line: &[Vec3], held: &mut [Held]) {
    let filled = |h: &Held| h.elevation == Elevation::Embankment && h.lift > 0.0;
    if !held.iter().any(filled) {
        return;
    }
    let terrains = ground(world);
    let mut below: Vec<(Vec<Vec3>, f32)> = Vec::new();
    for other in world.all_below(world.workspace(), |class| class == ClassName::TerrainPath) {
        let Some(settings) = world.get(other).and_then(PathSettings::of) else {
            continue;
        };
        if other == path || settings.surface == Surface::None || settings.width <= 0.0 {
            continue;
        }
        let Some(spline) = spline_of(world, other) else {
            continue;
        };
        let Some(curve) = SplineCurve::of(world, spline) else {
            continue;
        };
        let on_ground = Elevation::of_points(world, spline)
            .iter()
            .all(|&e| e == Elevation::Ground);
        let points: Vec<Vec3> = curve_points(&curve, 4.0)
            .into_iter()
            .map(|p| {
                let g = on_ground
                    .then(|| ground_at(&terrains, Vec2::new(p.x, p.z)))
                    .flatten();
                Vec3::new(p.x, g.unwrap_or(p.y), p.z)
            })
            .collect();
        below.push((points, settings.level_span() + FILL_CLEAR));
    }
    for (p, h) in line.iter().zip(held.iter_mut()) {
        if !filled(h) {
            continue;
        }
        let at = Vec2::new(p.x, p.z);
        let over = below.iter().any(|(points, keep)| {
            points.windows(2).any(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let (a2, b2) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
                let ab = b2 - a2;
                let t = ((at - a2).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let y = a.y + (b.y - a.y) * t;
                (a2 + ab * t).distance(at) < *keep && y < p.y - crate::elevation::MEET_HEIGHT
            })
        });
        if over {
            h.elevation = Elevation::Bridge;
        }
    }
}

/// How far a level crossing must bring a road's point up off the ground
/// for Apply to bank the ground up under it, units.
const BANKED_OVER: f32 = 0.02;

/// [`road_line`], with what holds each point up.
pub fn road_line_held(
    world: &World,
    path: InstanceId,
    spacing: f32,
) -> Option<(Vec<Vec3>, Vec<Held>)> {
    let settings = PathSettings::of(world.get(path)?)?;
    let spline = spline_of(world, path)?;
    let curve = SplineCurve::of(world, spline)?;
    let mut line = curve_points(&curve, spacing);
    let points = point_elevations(world, &settings, spline);
    let mut held = held_for(&points, &curve, line.len());
    let drawn = Elevation::of_points(world, spline);
    crate::elevation::graded(&drawn, &curve, &mut held);
    bridged_over_roads(world, path, &line, &mut held);
    if settings.follow_ground && line.len() > 1 {
        let terrains = ground(world);
        // The blocks it may lie on, and which points lie on one: a block's
        // top under the drawn point (or just over it) that's over the
        // terrain there.
        let tops = crate::part_tops::Tops::of(world);
        let on_top: Vec<Option<f32>> = line
            .iter()
            .zip(&held)
            .enumerate()
            .map(|(i, (p, held))| {
                if tops.is_empty() || held.lift > 0.0 {
                    return None;
                }
                let at = Vec2::new(p.x, p.z);
                let up_to = p.y + crate::part_tops::TOP_REACH;
                let top = block_top(&tops, &settings, at, along_at(&line, i), up_to)?;
                let terrain = ground_at(&terrains, at);
                terrain.is_none_or(|g| top > g).then_some(top)
            })
            .collect();
        for (held, top) in held.iter_mut().zip(&on_top) {
            held.on_part = top.is_some();
        }
        let read = settings.level_span() + settings.falloff + GROUND_READ;
        let shelf = crate::road_props::shelf_sides(world.get(path)?);
        let mut others = shaped_by_others(world, path);
        if settings.surface != Surface::Track {
            // A track it crosses at a level crossing levels only its own
            // bed under the road ([`rail_crossings::crossing_beside`]), so
            // beside the road the ground is read at its sides as
            // elsewhere. Read under the road it was the road's own fill,
            // which held the road up there and steepened its ramps to the
            // rails each Apply (to 11%).
            let plan: Vec<glam::DVec2> = line
                .iter()
                .map(|p| glam::DVec2::new(f64::from(p.x), f64::from(p.z)))
                .collect();
            others.retain(|other| {
                let theirs: Vec<glam::DVec2> = other.plan.iter().map(|p| p.as_dvec2()).collect();
                !other.track
                    || !crate::rail_crossings::crosses(&plan, &theirs)
                        .iter()
                        .any(|cross| cross.sin() >= crate::rail_crossings::ROAD_SHALLOWEST)
            });
        }
        // Each side's ground, and whether another road's Apply shapes
        // either (so it would move this road when that one is applied).
        let mut shaped = vec![false; line.len()];
        let mut beside: Vec<[Option<f32>; 2]> = vec![[None, None]; line.len()];
        for i in 0..line.len() {
            if held[i].lift > 0.0 {
                continue;
            }
            let here = line[i];
            let before = line[i.saturating_sub(1)];
            let after = line[(i + 1).min(line.len() - 1)];
            let along = Vec2::new(after.x - before.x, after.z - before.z).normalize_or_zero();
            let right = Vec2::new(-along.y, along.x);
            let at = Vec2::new(here.x, here.z);
            for (side, out) in [right, -right].into_iter().enumerate() {
                let spot = at + out * read;
                shaped[i] |= others.iter().any(|other| other.shapes(spot));
                beside[i][side] = ground_at(&terrains, spot);
            }
        }
        let heights: Vec<Option<f32>> = (0..line.len())
            .map(|i| {
                if held[i].lift >= 1.0 {
                    // At the curve's own height: no need of the ground.
                    return None;
                }
                if let Some(top) = on_top[i] {
                    // On a block's top.
                    return Some(top);
                }
                if held[i].lift <= 0.0 && shaped[i] {
                    // Beside it another road shapes the ground: the ground
                    // under it instead, which its own Apply lays at its
                    // height (and a smaller road's leaves alone,
                    // [`PavedBeside::under_bigger`]), so it keeps that.
                    let at = Vec2::new(line[i].x, line[i].z);
                    return ground_at(&terrains, at).map(|g| g - settings.ground_offset(0.0));
                }
                if held[i].lift <= 0.0 {
                    let sides: Vec<f32> = beside[i].iter().flatten().copied().collect();
                    return if sides.is_empty() {
                        ground_at(&terrains, Vec2::new(line[i].x, line[i].z))
                    } else {
                        Some(sides.iter().sum::<f32>() / sides.len() as f32)
                    };
                }
                let here = line[i];
                let before = line[i.saturating_sub(1)];
                let after = line[(i + 1).min(line.len() - 1)];
                let along = Vec2::new(after.x - before.x, after.z - before.z).normalize_or_zero();
                let right = Vec2::new(-along.y, along.x);
                let at = Vec2::new(here.x, here.z);
                let sides: Vec<f32> = [(right, shelf[0]), (-right, shelf[1])]
                    .into_iter()
                    .filter_map(|(out, shelf)| {
                        ramp_ground(
                            &terrains,
                            at,
                            out,
                            here.y,
                            held[i].lift,
                            shelf,
                            settings.falloff,
                        )
                    })
                    .collect();
                if sides.is_empty() {
                    ground_at(&terrains, at)
                } else {
                    Some(sides.iter().sum::<f32>() / sides.len() as f32)
                }
            })
            .collect();
        let grounded = smoothed(&line, &heights);
        for (((point, ground), held), top) in line.iter_mut().zip(&grounded).zip(&held).zip(&on_top)
        {
            // Off the ground (or part way up a ramp), towards the curve's.
            point.y = ground.y + (point.y - ground.y) * held.lift;
            // On a block, right on its top: smoothing would lift it off a
            // flat block near its edge, or sink it in. Off the block it
            // eases down to the terrain, which Apply then brings up to it.
            if let Some(top) = top {
                point.y = *top;
            }
        }
    }
    // An Automatic road's grade (`elevation::graded`) where it runs over a
    // block's top lies on the block: nothing holds it up there and Apply
    // leaves the terrain under the block alone.
    if drawn.contains(&Elevation::Automatic) {
        let tops = crate::part_tops::Tops::of(world);
        let terrains = ground(world);
        if !tops.is_empty() {
            for (i, (p, held)) in line.iter().zip(held.iter_mut()).enumerate() {
                if held.on_ground() || held.lift < 1.0 {
                    continue;
                }
                let at = Vec2::new(p.x, p.z);
                let up_to = p.y + crate::part_tops::TOP_REACH;
                let top = block_top(&tops, &settings, at, along_at(&line, i), up_to);
                let terrain = ground_at(&terrains, at);
                held.on_part |= top.is_some_and(|top| {
                    p.y - top < crate::part_tops::TOP_REACH && terrain.is_none_or(|g| top > g)
                });
            }
        }
    }
    // Where it meets a bigger paved road, it comes to that road's height.
    crate::junctions::meet_majors(world, path, &mut line, spacing, |major| {
        road_line(world, major, spacing)
    });
    // Where it crosses a track that runs through at the same level, it
    // comes to that track's height.
    if settings.surface == Surface::Track {
        crate::rail_crossings::meet_through(world, path, &mut line, |through| {
            road_line(world, through, spacing)
        });
    } else {
        // Where it crosses a track, it comes to the rails' tops, and the
        // ground's banked up under it there.
        let before: Vec<f32> = line.iter().map(|p| p.y).collect();
        crate::rail_crossings::meet_tracks(world, &settings, &mut line, |track| {
            road_line(world, track, spacing)
        });
        for ((p, was), held) in line.iter().zip(before).zip(held.iter_mut()) {
            held.banked = if held.on_ground() && p.y > was + BANKED_OVER {
                p.y - was
            } else {
                0.0
            };
        }
    }
    Some((line, held))
}

/// Another TerrainPath's line seen from above, and how far either side of
/// it its Apply sets the ground's height.
struct Shaped {
    plan: Vec<Vec2>,
    /// Whether it's a track.
    track: bool,
    reach: f32,
    low: Vec2,
    high: Vec2,
}

impl Shaped {
    /// Whether its Apply may change the ground at `spot`.
    fn shapes(&self, spot: Vec2) -> bool {
        if spot.cmplt(self.low - self.reach).any() || spot.cmpgt(self.high + self.reach).any() {
            return false;
        }
        on_line(&self.plan, self.reach, spot)
    }
}

/// Every TerrainPath but `path` whose Apply levels the ground: where it
/// does, the ground isn't the land's own any more, and a road that read it
/// would move when the other was applied (a side road levelling its
/// corridor lowered the road it joins by up to a unit, leaving the ground
/// standing over its asphalt; road check scene, 2026-12-24).
fn shaped_by_others(world: &World, path: InstanceId) -> Vec<Shaped> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter(|&other| other != path)
        .filter_map(|other| {
            let settings = PathSettings::of(world.get(other)?)?;
            if !settings.flatten {
                return None;
            }
            let curve = SplineCurve::of(world, spline_of(world, other)?)?;
            let plan: Vec<Vec2> = curve_points(&curve, 2.0)
                .into_iter()
                .map(|p| Vec2::new(p.x, p.z))
                .collect();
            let low = plan.iter().copied().reduce(Vec2::min)?;
            let high = plan.iter().copied().reduce(Vec2::max)?;
            Some(Shaped {
                plan,
                track: settings.surface == Surface::Track,
                // What it levels and falls off over, and a cell's diagonal.
                reach: settings.level_span() + settings.falloff + GROUND_READ,
                low,
                high,
            })
        })
        .collect()
}

/// The ground beside a point of a road part way up a ramp (`lift`, 0 to
/// 1, of the way from the ground to the curve's height `curve_y`), at
/// world `at`, read out along `out` past where Apply's sloped sides could
/// reach: they start at `shelf` units out and run [`SKIRT_RUN`] across for
/// each unit the road stands off the ground. The first spot far enough
/// out for the ground found there, so reading again after Apply finds the
/// same unchanged ground (inside the slope the ground is nearer the road,
/// and the spot isn't far enough out for it).
///
/// [`SKIRT_RUN`]: crate::elevation::SKIRT_RUN
fn ramp_ground(
    terrains: &[(Placement, std::sync::Arc<TerrainData>)],
    at: Vec2,
    out: Vec2,
    curve_y: f32,
    lift: f32,
    shelf: f32,
    falloff: f32,
) -> Option<f32> {
    use crate::elevation::{LONGEST_SKIRT, SKIRT_RUN};
    let start = shelf + falloff + GROUND_READ;
    let mut last = None;
    let mut away = start;
    while away <= start + LONGEST_SKIRT {
        if let Some(ground) = ground_at(terrains, at + out * away) {
            let stands = (curve_y - ground).abs() * lift;
            if away >= start + stands * SKIRT_RUN {
                return Some(ground);
            }
            last = Some(ground);
        }
        away += RAMP_READ_STEP;
    }
    last
}

/// Units between the spots [`ramp_ground`] tries.
const RAMP_READ_STEP: f32 = 1.0;

/// `curve`'s points about `spacing` units apart, at most 4000 however long
/// it is: a road's line, before its heights follow the ground.
pub(crate) fn curve_points(curve: &SplineCurve, spacing: f32) -> Vec<Vec3> {
    let spacing = spacing.max(curve.length() / 4000.0).max(0.05);
    curve.polyline(spacing).into_iter().map(v3).collect()
}

/// The Workspace's terrains, with where they are.
pub(crate) fn ground(world: &World) -> Vec<(Placement, std::sync::Arc<TerrainData>)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Terrain)
        .into_iter()
        .filter_map(|id| Some((Placement::of(world.get(id)?)?, world.terrain(id)?.clone())))
        .collect()
}

/// The highest ground of `terrains` at world `at` (X, Z), if any.
pub(crate) fn ground_at(
    terrains: &[(Placement, std::sync::Arc<TerrainData>)],
    at: Vec2,
) -> Option<f32> {
    terrains
        .iter()
        .filter_map(|(placement, data)| solid_ground_y(placement, data, at.x, at.y))
        .reduce(f32::max)
}

/// The corners (world X, Z, in order round it) of the holed cell of any
/// of `terrains` round world `at` (X, Z), if there's one.
pub(crate) fn holed_cell_at(
    terrains: &[(Placement, std::sync::Arc<TerrainData>)],
    at: Vec2,
) -> Option<[Vec2; 4]> {
    terrains.iter().find_map(|(placement, data)| {
        let grid = placement.to_grid(data, at.x, at.y);
        let (size_x, size_z) = data.size();
        let over = grid.x >= 0.0
            && grid.y >= 0.0
            && grid.x < (size_x - 1) as f32
            && grid.y < (size_z - 1) as f32;
        let (x, z) = (grid.x.floor(), grid.y.floor());
        (over && data.is_hole(x as usize, z as usize)).then(|| {
            [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                .map(|(a, b)| placement.to_world_xz(data, Vec2::new(x + a, z + b)))
        })
    })
}

/// The highest of `terrains`' cell corners round world `at` (X, Z), if
/// it's over any: a reading Apply can't change by lowering the ground to
/// it or above, as it can a reading between the corners.
pub(crate) fn cell_top_at(
    terrains: &[(Placement, std::sync::Arc<TerrainData>)],
    at: Vec2,
) -> Option<f32> {
    terrains
        .iter()
        .filter_map(|(placement, data)| cell_top_y(placement, data, at.x, at.y))
        .reduce(f32::max)
}

/// The highest corner of `data`'s cell (placed by `placement`) round
/// world (`x`, `z`), if it's over the terrain, holes or not.
pub(crate) fn cell_top_y(placement: &Placement, data: &TerrainData, x: f32, z: f32) -> Option<f32> {
    let grid = placement.to_grid(data, x, z);
    let (size_x, size_z) = data.size();
    if grid.x < 0.0 || grid.y < 0.0 || grid.x > (size_x - 1) as f32 || grid.y > (size_z - 1) as f32
    {
        return None;
    }
    let (cx, cz) = (
        (grid.x.floor() as usize).min(size_x - 2),
        (grid.y.floor() as usize).min(size_z - 2),
    );
    let highest = [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .map(|&(dx, dz)| data.heights()[(cz + dz) * size_x + cx + dx])
        .fold(f32::NEG_INFINITY, f32::max);
    Some(placement.world_y(highest))
}

/// The ground's height on `data` (placed by `placement`) at world (`x`,
/// `z`), if it's over the terrain, holes or not: a road reads the hill
/// its tunnel's mouth is holed in as still there, so the hole changes
/// nothing about the road or what Apply does next time.
pub(crate) fn solid_ground_y(
    placement: &Placement,
    data: &TerrainData,
    x: f32,
    z: f32,
) -> Option<f32> {
    let grid = placement.to_grid(data, x, z);
    let (size_x, size_z) = data.size();
    let inside = grid.x >= 0.0
        && grid.y >= 0.0
        && grid.x <= (size_x - 1) as f32
        && grid.y <= (size_z - 1) as f32;
    inside.then(|| placement.world_y(data.height_at(grid.x, grid.y)))
}

/// `line` with each point's height `heights`' (where it has one),
/// averaged with its neighbours' within half [`GROUND_SMOOTHING`] units
/// along it, nearer ones counting more.
fn smoothed(line: &[Vec3], heights: &[Option<f32>]) -> Vec<Vec3> {
    let mut along = Vec::with_capacity(line.len());
    let mut total = 0.0;
    for (i, p) in line.iter().enumerate() {
        if i > 0 {
            total += line[i - 1].distance(*p);
        }
        along.push(total);
    }
    let reach = GROUND_SMOOTHING / 2.0;
    let mut out = line.to_vec();
    let mut start = 0;
    for i in 0..line.len() {
        while along[i] - along[start] > reach {
            start += 1;
        }
        let (mut sum, mut weights) = (0.0, 0.0);
        for j in start..line.len() {
            let gap = (along[j] - along[i]).abs();
            if along[j] - along[i] > reach {
                break;
            }
            let Some(height) = heights[j] else {
                continue;
            };
            let weight = 1.0 - gap / (reach + 1e-3);
            sum += height * weight;
            weights += weight;
        }
        if weights > 0.0 {
            out[i].y = sum / weights;
        }
    }
    out
}

/// The Spline a TerrainPath is in, if its parent is one.
pub fn spline_of(world: &World, path: InstanceId) -> Option<InstanceId> {
    let parent = world.get(path)?.parent()?;
    (world.get(parent)?.class() == ClassName::Spline).then_some(parent)
}

/// The strips scatter rules keep off: every TerrainPath in a Spline that's
/// on and has `ClearScatter`, in tree order, `Width / 2 + ClearMargin`
/// units either side of its curve, thinning out over `ClearFalloff` past
/// that.
pub fn keep_offs(world: &World) -> Vec<KeepOff> {
    world
        .all_below(world.root(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter_map(|path| {
            let settings = PathSettings::of(world.get(path)?)?;
            if !settings.clear_scatter {
                return None;
            }
            let curve = SplineCurve::of(world, spline_of(world, path)?)?;
            let line = curve
                .polyline(KEEP_OFF_SPACING)
                .into_iter()
                .map(|p| Vec2::new(p.x, p.z))
                .collect();
            KeepOff::with_fade(
                line,
                settings.span() + settings.clear_margin,
                settings.clear_falloff,
            )
        })
        .collect()
}

/// What [`apply_path`] changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Terrain samples flattened or painted, and cells holed.
    pub samples: usize,
    /// Painted foliage taken away.
    pub foliage: usize,
}

impl Applied {
    /// Whether anything changed.
    pub fn any(&self) -> bool {
        self.samples > 0 || self.foliage > 0
    }
}

/// Flattens and paints `data` under `curve` as `path` says, and clears its
/// painted foliage:
///
/// - **Heights** (with `Flatten`): within half its width the ground is put
///   at the height of the curve's nearest point, blending back into the
///   ground over its `Falloff`. Never ragged, so the road stays level.
/// - **Paint**: `layer` (the path's `Layer`) and `shoulder` (its
///   `ShoulderLayer`), each the layer's place among the terrain's layers
///   or `None` to paint nothing, by [`PathSettings::paint_amounts`]: the
///   shoulder first, then the road's layer over it.
/// - **Painted foliage** (with `ClearScatter`): taken away within half the
///   width and `ClearMargin`, and thinned over `ClearFalloff` past that
///   ([`PathSettings::scatter_kept`]; which go is by each one's place, so
///   applying again takes no more).
pub fn apply_path(
    data: &mut TerrainData,
    placement: &Placement,
    curve: &SplineCurve,
    path: &PathSettings,
    layer: Option<usize>,
    shoulder: Option<usize>,
) -> Applied {
    let cell = placement.cell_size(data).min_element().max(1e-3);
    let line: Vec<Vec3> = curve
        .polyline((cell / 2.0).max(0.25))
        .into_iter()
        .map(v3)
        .collect();
    apply_line(data, placement, &line, path, layer, shoulder)
}

/// [`apply_path`] along `line` (the points the road runs through, as
/// [`road_line`] gives them) instead of a curve. Flattening puts the
/// ground at the line's height plus [`PathSettings::ground_offset`] out
/// to its [`span`](PathSettings::span), so a trail's middle sinks and a
/// verge meets the curbs' top.
pub fn apply_line(
    data: &mut TerrainData,
    placement: &Placement,
    line: &[Vec3],
    path: &PathSettings,
    layer: Option<usize>,
    shoulder: Option<usize>,
) -> Applied {
    apply_line_held(data, placement, line, &[], path, layer, shoulder)
}

/// How far from `line` [`apply_line_held`] changes the ground, with what
/// holds each point up (`held`) and the ground under each as it was before
/// the road (`under`): its strip, falloff and paint, and the sloped sides
/// of raised earth or a cutting out to where they meet the ground (as far
/// out as the most the road stands off it). For putting back all of it
/// once the road changes (`ground_back::lay_back_within`).
pub fn laid_reach(line: &[Vec3], held: &[Held], under: &[Option<f32>], path: &PathSettings) -> f32 {
    let reach = (path.level_span() + path.falloff).max(path.paint_reach());
    let shapes = crate::elevation::shapes(line, held, under, crate::elevation::Clearance::of(path));
    let skirts = line
        .iter()
        .zip(&shapes)
        .zip(under)
        .filter(|((_, shape), _)| **shape == Shape::Skirted)
        .filter_map(|((p, _), under)| Some((p.y - (*under)?).abs()))
        .fold(0.0_f32, f32::max);
    if skirts <= 0.0 {
        return reach;
    }
    let skirt_reach =
        (skirts * crate::elevation::SKIRT_RUN + 1.0).min(crate::elevation::LONGEST_SKIRT);
    let shelf = path.shelf[0].max(path.shelf[1]).max(path.span());
    reach.max(shelf + skirt_reach)
}

/// [`apply_line`] with what holds each point of `line` up (as
/// [`road_line_held`] gives it; empty for all on the ground). On an
/// embankment, and up the ramps to a bridge or down into a tunnel, the
/// ground is filled and cut to the road out to its span, then slopes
/// back to the ground ([`elevation::skirt`](crate::elevation)); under a
/// bridge or over a tunnel it's left alone and isn't painted.
pub fn apply_line_held(
    data: &mut TerrainData,
    placement: &Placement,
    line: &[Vec3],
    held: &[Held],
    path: &PathSettings,
    layer: Option<usize>,
    shoulder: Option<usize>,
) -> Applied {
    let paints = layer.is_some() || shoulder.is_some();
    let clears = path.clear_scatter && !data.foliage().is_empty();
    if !path.flatten && !paints && !clears {
        return Applied::default();
    }
    let line = line.to_vec();
    let mut applied = Applied::default();
    if clears {
        applied.foliage = clear_foliage(data, placement, &line, path);
    }
    if !path.flatten && !paints {
        return applied;
    }
    let half = path.level_span();
    // The ground under each point of the line, and how Apply shapes it
    // there.
    let under: Vec<Option<f32>> = line
        .iter()
        .map(|p| solid_ground_y(placement, data, p.x, p.z))
        .collect();
    let shapes =
        crate::elevation::shapes(&line, held, &under, crate::elevation::Clearance::of(path));
    // Box culverts through the fill: their aprons' ground lowered and
    // their mouths holed, read before anything here changes.
    let culverts = crate::structures::culverts_of(data, placement, path, &line, held);
    // Sloped sides reach as far out as the most the road stands off the
    // ground.
    let skirts = line
        .iter()
        .zip(&shapes)
        .filter(|(_, shape)| **shape == Shape::Skirted)
        .filter_map(|(p, _)| Some((p.y - solid_ground_y(placement, data, p.x, p.z)?).abs()))
        .fold(0.0_f32, f32::max);
    let skirt_reach =
        (skirts * crate::elevation::SKIRT_RUN + 1.0).min(crate::elevation::LONGEST_SKIRT);
    let level_reach = half + path.falloff;
    // Under its sidewalks where they ramp down to a level crossing's
    // panels, no higher than its gutter's, or it stood through the ramps.
    let offset_at = |at: Vec2, away: f32| {
        let offset = path.ground_offset(away);
        if away > path.width / 2.0 && path.beside.by_track_ramps(at) {
            offset.min(UNDER_PAN)
        } else {
            offset
        }
    };
    // Its own surface, which a smaller road coming out of it leaves to it:
    // a track's bed's flat top, where a road crosses it at a level
    // crossing ([`rail_crossings::crossing_beside`]).
    let own_half = if path.surface == Surface::Track {
        crate::rail::bed_crest(path) as f32
    } else {
        path.width / 2.0
    };
    // This road's own strip, where it comes out of a bigger road.
    let own_strip = if path.beside.bigger.is_empty() {
        Vec::new()
    } else {
        let flat: Vec<Vec2> = line.iter().map(|p| Vec2::new(p.x, p.z)).collect();
        path.beside.own_strip(&flat)
    };
    let reach = if paints {
        level_reach.max(path.paint_reach())
    } else {
        level_reach
    };
    let base_reach = reach;
    let reach = if skirts > 0.0 {
        let shelf = path.shelf[0].max(path.shelf[1]).max(path.span());
        reach.max(shelf + skirt_reach)
    } else {
        reach
    };
    // Out to each culvert's aprons, which can lie past the slopes' reach
    // once an earlier Apply has filled under the road.
    let reach = culverts
        .iter()
        .map(|c| c.reach() as f32)
        .fold(reach, f32::max);
    let Some(rect) = rect_around(data, placement, &line, reach) else {
        return applied;
    };
    let (size_x, _) = data.size();
    let step = f64::from(placement.cell_size(data).max_element());
    let paint = |layer| Operation::Paint {
        layer,
        mode: PaintMode::Blend,
        locked: [false; axcenity_core::MAX_TERRAIN_LAYERS],
    };
    let (road, verge) = (layer.map(paint), shoulder.map(paint));
    // Worked out first, so the heights aren't borrowed while reading.
    let mut set = Vec::new();
    // Wheel tracks' grass mown short between and beside the ruts: only
    // where it's to be shorter than it is, so applying again changes
    // nothing and a terrain no road mows keeps none.
    let mut mow = Vec::new();
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let Some((away, y, segment, t)) = nearest_on(&line, at) else {
                continue;
            };
            if away > reach {
                continue;
            }
            // Bent to a bigger road's slope near where it comes out of it,
            // as its pieces are.
            let y = if path.beside.bigger.is_empty() {
                y
            } else {
                let (a, b) = (line[segment], line[(segment + 1).min(line.len() - 1)]);
                let on_line = Vec2::new(a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t);
                y + path.beside.grade(at, on_line, y)
            };
            let shape = shapes[if t < 0.5 {
                segment
            } else {
                (segment + 1).min(line.len() - 1)
            }];
            if shape == Shape::Left || path.beside.on_tracks(at) {
                // (A track it crosses lays its own bed's ground.)
                continue;
            }
            let index = z * size_x + x;
            let was = (data.heights()[index], data.paint()[index]);
            let mut height = was.0;
            // Behind a retaining wall, ground higher than the road stays.
            let walled = wall_behind(path, &line, segment, at, away)
                .is_some_and(|_| placement.world_y(height) > y);
            if let Some(low) = crate::structures::lower_culverts(&culverts, at.x, at.y, step) {
                if path.flatten {
                    height = height.min(placement.height_of(low));
                }
            } else if walled {
                // Left for the wall to hold back.
            } else if shape == Shape::Skirted {
                if path.flatten {
                    // Level out past what stands beside the road, then
                    // sloping.
                    // Raised earth's sides start at the road's own span:
                    // the level margin is for the ground's cells.
                    let span = path.span();
                    let shelf = path.shelf[side_of(&line, segment, at)].max(span);
                    let edge = y + offset_at(at, away.min(span));
                    let ground = placement.world_y(height);
                    height = placement.height_of(skirt(edge, away - shelf, ground));
                }
            } else if away > level_reach {
                // Only paint reaches out here.
            } else if path.beside.under_bigger(at, &own_strip, half) {
                // A bigger road's own Apply lays the ground under it.
            } else if path.beside.left_to_smaller(at, away, own_half) {
                // So does a smaller road's, bent to this one's slope.
            } else if path.flatten {
                let amount = if away <= half {
                    1.0
                } else {
                    1.0 - smoothstep(half, level_reach, away)
                };
                // Where another road or a junction's corner is paved, at
                // road level (under its gutter pan too) rather than this
                // road's curbs' top or verge.
                let offset = if away > path.width / 2.0
                    && (path.beside.covers(at)
                        || path
                            .beside
                            .corners
                            .iter()
                            .any(|corner| corner.under_walk(at)))
                {
                    // (Under a corner's curb and sidewalk too, which reach
                    // down: by how far this is from the side road, it was
                    // the verge's height, over them.)
                    UNDER_PAN
                } else {
                    offset_at(at, away.min(half))
                };
                // Near a bigger road, a little lower under its surface,
                // curbs and sidewalks (they reach down 0.8 units): its
                // height there reads the ground other roads shape, and
                // moves a little once its own Apply has laid it (up to 0.1
                // at a curbed junction on rolling ground), which shouldn't
                // stand over them. Not round its middle, where it reads the
                // ground under itself ([`road_line`]).
                let offset = if path.curbs
                    && away > SINK_CLEAR
                    && away < path.solid_behind_curb() - 0.01
                    && path.beside.near_bigger(at)
                {
                    offset - JUNCTION_SINK
                } else {
                    offset
                };
                let target = y + offset;
                height += (placement.height_of(target) - height) * amount;
            }
            // Beside a culvert's wing walls the ground is graded down to
            // their sloping tops (but not again by a rounding's worth, so
            // the next Apply changes nothing).
            if path.flatten
                && let Some(cap) = crate::structures::cap_culverts(&culverts, at.x, at.y)
                && placement.world_y(height) > cap + 0.001
            {
                height = placement.height_of(cap);
            }
            if paints && path.has_wheel_tracks() {
                let cut = (wheel_tracks::mown(away) * 255.0).round() as u8;
                if cut > data.mown().get(index).copied().unwrap_or(0) {
                    mow.push((index, cut));
                }
            }
            let mut weights = was.1;
            if paints {
                let (road_amount, verge_amount) = path.paint_amounts(away, at, verge.is_some());
                if let Some(operation) = &verge
                    && verge_amount > 0.0
                {
                    weights = paint_sample(weights, operation, verge_amount);
                }
                if let Some(operation) = &road
                    && road_amount > 0.0
                {
                    weights = if path.has_wheel_tracks() {
                        paint_up_to(weights, operation, road_amount)
                    } else {
                        paint_sample(weights, operation, road_amount)
                    };
                }
            }
            // Round a culvert's walls (over the road's paint), the layer its
            // soil is drawn in.
            if path.flatten
                && let Some(soil) = path.soil_layer
                && crate::structures::culvert_soil_at(&culverts, at.x, at.y)
            {
                weights = paint_sample(weights, &paint(soil), 1.0);
            }
            // Without edge noise every sample within reach counts, as it
            // always did; with it, only those the ragged edge reaches.
            let counts = path.ragged() <= 0.0 && away <= base_reach;
            if counts || away <= level_reach || (height, weights) != was {
                set.push((index, height, weights));
            }
        }
    }
    if !set.is_empty() {
        let (heights, paints) = data.both_mut_in(rect);
        for &(index, height, weights) in &set {
            heights[index] = height;
            paints[index] = weights;
        }
        data.clamp_heights_in(rect);
    }
    if !mow.is_empty() {
        let mown = data.mown_mut_in(rect);
        for &(index, cut) in &mow {
            mown[index] = cut;
        }
    }
    applied.samples = set.len().max(mow.len());
    if path.flatten {
        // A tunnel's mouth is holed, so the hill doesn't close it.
        applied.samples += crate::structures::hole_portals(data, placement, path, &line, held);
        applied.samples += crate::structures::hole_culverts(data, placement, &culverts);
    }
    applied
}

/// `weights` with `operation`'s layer brought up to `share` (0 to 1) of
/// the sample, the rest taken from the others as painting does, and left
/// as they are where it has that much already: so applying wheel tracks
/// again doesn't wear the grass between them away.
fn paint_up_to(
    weights: axcenity_core::PaintWeights,
    operation: &Operation,
    share: f32,
) -> axcenity_core::PaintWeights {
    let Operation::Paint { layer, .. } = operation else {
        return paint_sample(weights, operation, share);
    };
    let have = f32::from(weights[(*layer).min(weights.len() - 1)]) / 255.0;
    // Within a step of the bytes the weights are kept in.
    if have >= share - 1.5 / 255.0 {
        return weights;
    }
    paint_sample(weights, operation, (share - have) / (1.0 - have))
}

/// The back of the retaining wall on the side of `line` that world `at`
/// is on (nearest its stretch from point `segment`), if `at` is `away`
/// units out, behind it.
fn wall_behind(
    path: &PathSettings,
    line: &[Vec3],
    segment: usize,
    at: Vec2,
    away: f32,
) -> Option<f32> {
    if path.walls.iter().all(Option::is_none) || line.len() < 2 {
        return None;
    }
    path.walls[side_of(line, segment, at)].filter(|&back| away >= back)
}

/// Which side of `line` (0 right, 1 left) world `at` is on, by its stretch
/// from point `segment`.
fn side_of(line: &[Vec3], segment: usize, at: Vec2) -> usize {
    if line.len() < 2 {
        return 0;
    }
    let a = line[segment.min(line.len() - 2)];
    let b = line[segment.min(line.len() - 2) + 1];
    let way = Vec2::new(b.x - a.x, b.z - a.z);
    // The road's right is (-Z, X) of its way, as its pieces' profiles are.
    let right = Vec2::new(-way.y, way.x);
    if (at - Vec2::new(a.x, a.z)).dot(right) >= 0.0 {
        0
    } else {
        1
    }
}

/// Takes `data`'s painted foliage off `path`'s strip along `line`, thinning
/// it over the clear falloff. Returns how many it took.
fn clear_foliage(
    data: &mut TerrainData,
    placement: &Placement,
    line: &[Vec3],
    path: &PathSettings,
) -> usize {
    if line.is_empty() {
        return 0;
    }
    let reach = path.span() + path.clear_margin + path.clear_falloff;
    let (min, max) = line
        .iter()
        .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(min, max), p| {
            let p = Vec2::new(p.x, p.z);
            (min.min(p), max.max(p))
        });
    let (min, max) = (min - Vec2::splat(reach), max + Vec2::splat(reach));
    let gone: Vec<bool> = data
        .foliage()
        .iter()
        .map(|instance| {
            let spot = Vec2::new(instance.x, instance.z);
            let at = placement.to_world_xz(data, spot);
            if at.x < min.x || at.y < min.y || at.x > max.x || at.y > max.y {
                return false;
            }
            let Some((away, ..)) = nearest_on(line, at) else {
                return false;
            };
            // By its place in the terrain's samples, which a moved or
            // resized Terrain keeps.
            away < reach && spot_roll(spot) >= path.scatter_kept(away)
        })
        .collect();
    let taken = gone.iter().filter(|&&gone| gone).count();
    if taken > 0 {
        let mut index = 0;
        data.foliage_mut().retain(|_| {
            let keep = !gone[index];
            index += 1;
            keep
        });
    }
    taken
}

/// The samples of `data` within `reach` units of `line`'s box, or `None`
/// when that's off the terrain.
pub(crate) fn rect_around(
    data: &TerrainData,
    placement: &Placement,
    line: &[Vec3],
    reach: f32,
) -> Option<SampleRect> {
    if line.is_empty() {
        return None;
    }
    let (min, max) = line
        .iter()
        .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(min, max), p| {
            let p = Vec2::new(p.x, p.z);
            (min.min(p), max.max(p))
        });
    let (size_x, size_z) = data.size();
    let low = placement
        .to_grid(data, min.x - reach, min.y - reach)
        .floor();
    let high = placement.to_grid(data, max.x + reach, max.y + reach).ceil();
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z);
    let rect = SampleRect::new(
        clamp_x(low.x),
        clamp_z(low.y),
        clamp_x(high.x + 1.0),
        clamp_z(high.y + 1.0),
    );
    (!rect.is_empty()).then_some(rect)
}

/// A kind of road or path a TerrainPath can be set up as in one click:
/// the editor's presets (Properties and the Draw Road tool).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathPreset {
    /// A two-lane country road: asphalt, a dashed centre line, white edge
    /// lines and a gravel shoulder.
    Road,
    /// A town street: asphalt, a double centre line, curbs and gutters, and
    /// a sidewalk each side.
    Street,
    /// A divided highway: two lanes each way either side of a concrete
    /// median barrier, edge lines and gravel shoulders.
    Highway,
    /// An old town street of stone setts, with curbs and a sidewalk each
    /// side and no paint.
    CobblestoneStreet,
    /// A narrow concrete lane behind buildings, one car wide, with no
    /// markings.
    Alley,
    /// An unpaved gravel road wide enough for a car, with no markings: a
    /// back road, a drive or an alley, painted on the ground.
    GravelRoad,
    /// An unpaved dirt road wide enough for a car, with no markings, worn
    /// a little lower in the middle: a farm track or a lane.
    DirtRoad,
    /// A concrete path in a park or a yard.
    ConcretePath,
    /// A walk of wooden boards laid across it: a beach or a marsh path, or
    /// a pier's deck.
    Boardwalk,
    /// A gravel footpath, painted on the ground.
    Footpath,
    /// A worn dirt trail, sunk a little in the middle, with grass closing
    /// in at its edges.
    Trail,
    /// A main line railway: one standard gauge track of continuous welded
    /// rail on concrete ties in a deep bed of granite ballast.
    Railway,
    /// A branch line: one track on wood ties, its rails clipped down on
    /// steel tie plates.
    BranchLine,
    /// A siding or a little-used spur: wood ties in a shallower, weedy
    /// bed, its rails brown with rust.
    Siding,
    /// Two main line tracks side by side, 4.1 m between their middles,
    /// in one ballast bed.
    DoubleTrack,
}

impl PathPreset {
    pub const ALL: [PathPreset; 15] = [
        PathPreset::Road,
        PathPreset::Street,
        PathPreset::Highway,
        PathPreset::CobblestoneStreet,
        PathPreset::Alley,
        PathPreset::GravelRoad,
        PathPreset::DirtRoad,
        PathPreset::ConcretePath,
        PathPreset::Boardwalk,
        PathPreset::Footpath,
        PathPreset::Trail,
        PathPreset::Railway,
        PathPreset::BranchLine,
        PathPreset::Siding,
        PathPreset::DoubleTrack,
    ];

    /// Its name, as the editor shows it (in English; the editor translates).
    pub fn name(self) -> &'static str {
        match self {
            PathPreset::Road => "Road",
            PathPreset::Street => "Street",
            PathPreset::Highway => "Highway",
            PathPreset::CobblestoneStreet => "Cobblestone Street",
            PathPreset::Alley => "Alley",
            PathPreset::GravelRoad => "Gravel Road",
            PathPreset::DirtRoad => "Dirt Road",
            PathPreset::ConcretePath => "Concrete Path",
            PathPreset::Boardwalk => "Boardwalk",
            PathPreset::Footpath => "Footpath",
            PathPreset::Trail => "Trail",
            PathPreset::Railway => "Railway",
            PathPreset::BranchLine => "Branch Line",
            PathPreset::Siding => "Siding",
            PathPreset::DoubleTrack => "Double Track",
        }
    }

    /// The terrain layers (by name) it paints, which the editor adds to a
    /// terrain that hasn't got them.
    pub fn layers(self) -> &'static [&'static str] {
        match self {
            PathPreset::Road | PathPreset::Highway | PathPreset::GravelRoad => &["Gravel"],
            // A park path's grey gravel, its stones big enough to see
            // (until 2026-12-30 a footpath painted the Gravel layer, which
            // reads as warm sand on a path).
            PathPreset::Footpath => &["Path Gravel"],
            PathPreset::DirtRoad | PathPreset::Trail => &["Dirt"],
            PathPreset::Street
            | PathPreset::CobblestoneStreet
            | PathPreset::Alley
            | PathPreset::ConcretePath
            | PathPreset::Boardwalk => &[],
            // Gravel spread past the ballast's toe, where it's been
            // trodden and blown out of the bed.
            PathPreset::Railway
            | PathPreset::BranchLine
            | PathPreset::Siding
            | PathPreset::DoubleTrack => &["Gravel"],
        }
    }

    /// What it lays on the ground ([`Surface::None`] when it's painted into
    /// the ground).
    pub fn surface(self) -> Surface {
        match self {
            PathPreset::Road | PathPreset::Street | PathPreset::Highway => Surface::Asphalt,
            PathPreset::CobblestoneStreet => Surface::Cobblestone,
            PathPreset::Alley | PathPreset::ConcretePath => Surface::Concrete,
            PathPreset::Boardwalk => Surface::Planks,
            PathPreset::Railway
            | PathPreset::BranchLine
            | PathPreset::Siding
            | PathPreset::DoubleTrack => Surface::Track,
            PathPreset::GravelRoad
            | PathPreset::DirtRoad
            | PathPreset::Footpath
            | PathPreset::Trail => Surface::None,
        }
    }

    /// Whether it lays asphalt (so the editor writes the asphalt material
    /// into the project for it).
    pub fn asphalt(self) -> bool {
        self.surface() == Surface::Asphalt
    }

    /// Whether it lays a surface (asphalt, concrete, stone or boards)
    /// rather than being painted into the ground. A railway's track isn't
    /// paved: it has no lanes, curbs or crossings.
    pub fn paved(self) -> bool {
        !matches!(self.surface(), Surface::None | Surface::Track)
    }

    /// Whether it's a railway (it lays track).
    pub fn rail(self) -> bool {
        self.surface() == Surface::Track
    }

    /// Every TerrainPath setting it sets, so switching from one preset to
    /// another leaves nothing of the first behind (`Enabled`, `MaxGrade`
    /// aside, and `SurfaceMaterialVariant`, which the editor fills in).
    /// Sizes are real ones: a unit is 0.35 m.
    pub fn properties(self) -> Vec<(&'static str, Value)> {
        let surface = |item: &str| enum_value("TerrainPathSurface", item);
        let line = |item: &str| enum_value("TerrainPathLine", item);
        let text = |s: &str| Value::String(s.to_owned());
        // Width, falloff, layer, shoulder, edge noise, noise scale.
        let (width, falloff, layer, shoulder, noise, scale) = match self {
            PathPreset::Road => (20.0, 6.0, "", "Gravel", 0.5, 10.0),
            PathPreset::Street => (22.0, 3.0, "", "", 0.0, 10.0),
            // Two lanes each way of 3.8 m beside the barrier.
            PathPreset::Highway => (50.0, 8.0, "", "Gravel", 0.5, 12.0),
            PathPreset::CobblestoneStreet => (18.0, 3.0, "", "", 0.0, 10.0),
            PathPreset::Alley => (11.0, 2.0, "", "", 0.0, 10.0),
            PathPreset::GravelRoad => (16.0, 3.0, "Gravel", "", 0.4, 8.0),
            PathPreset::DirtRoad => (14.0, 3.0, "Dirt", "", 0.6, 6.0),
            PathPreset::ConcretePath => (6.0, 1.5, "", "", 0.0, 10.0),
            PathPreset::Boardwalk => (7.0, 1.5, "", "", 0.0, 10.0),
            PathPreset::Footpath => (4.0, 2.0, "Path Gravel", "", 0.4, 6.0),
            PathPreset::Trail => (3.0, 2.5, "Dirt", "", 0.8, 5.0),
            // The ballast bed's foot each side (rail::bed), and gravel
            // past it.
            PathPreset::Railway | PathPreset::BranchLine => (14.0, 3.0, "", "Gravel", 0.4, 8.0),
            PathPreset::Siding => (12.0, 2.5, "", "Gravel", 0.6, 6.0),
            PathPreset::DoubleTrack => (26.0, 3.0, "", "Gravel", 0.4, 8.0),
        };
        let paved = match self.surface() {
            Surface::None => "None",
            Surface::Asphalt => "Asphalt",
            Surface::Concrete => "Concrete",
            Surface::Cobblestone => "Cobblestone",
            Surface::Planks => "Planks",
            Surface::Track => "Track",
        };
        // Centre line, edge lines, curbs, sidewalk, dip.
        let (center, edges, curbs, sidewalk, dip) = match self {
            PathPreset::Road => ("Dashed", true, false, 0.0, 0.0),
            PathPreset::Street => ("DoubleSolid", false, true, 5.0, 0.0),
            // Painted each side of the median barrier.
            PathPreset::Highway => ("Solid", true, false, 0.0, 0.0),
            PathPreset::CobblestoneStreet => ("None", false, true, 4.0, 0.0),
            PathPreset::Alley => ("None", false, false, 0.0, 0.0),
            PathPreset::GravelRoad => ("None", false, false, 0.0, 0.04),
            PathPreset::DirtRoad => ("None", false, false, 0.0, 0.12),
            PathPreset::ConcretePath | PathPreset::Boardwalk => ("None", false, false, 0.0, 0.0),
            PathPreset::Footpath => ("None", false, false, 0.0, 0.05),
            PathPreset::Trail => ("None", false, false, 0.0, 0.25),
            PathPreset::Railway
            | PathPreset::BranchLine
            | PathPreset::Siding
            | PathPreset::DoubleTrack => ("None", false, false, 0.0, 0.0),
        };
        // Clear margin and falloff: plants close in on a trail.
        let (margin, clear_falloff) = match self {
            PathPreset::Road => (1.0, 4.0),
            PathPreset::Highway => (2.0, 5.0),
            PathPreset::Street | PathPreset::CobblestoneStreet => (0.5, 2.0),
            PathPreset::GravelRoad | PathPreset::DirtRoad => (0.5, 3.0),
            PathPreset::Alley
            | PathPreset::ConcretePath
            | PathPreset::Boardwalk
            | PathPreset::Footpath => (0.3, 2.0),
            PathPreset::Trail => (0.0, 3.0),
            // Lineside is kept clear of trees and brush; a siding less so.
            PathPreset::Railway | PathPreset::BranchLine | PathPreset::DoubleTrack => (2.0, 5.0),
            PathPreset::Siding => (0.5, 3.0),
        };
        let lanes = if self == PathPreset::Highway {
            2.0
        } else {
            1.0
        };
        // A railway's tracks, its ties and how rusty its rails are.
        let tracks = if self == PathPreset::DoubleTrack {
            2.0
        } else {
            1.0
        };
        let ties = match self {
            PathPreset::BranchLine | PathPreset::Siding => crate::rail::Ties::Wood,
            _ => crate::rail::Ties::Concrete,
        };
        let rust = if self == PathPreset::Siding { 0.8 } else { 0.0 };
        // The speed it's laid for (km/h): its curves' cant and how tight
        // they may be ([`rail::cant`](crate::rail::cant)).
        let speed = match self {
            PathPreset::DoubleTrack => 120.0,
            PathPreset::BranchLine => 60.0,
            PathPreset::Siding => 20.0,
            _ => crate::rail::LINE_SPEED,
        };
        vec![
            ("Width", Value::Number(width)),
            ("Falloff", Value::Number(falloff)),
            ("Flatten", Value::Bool(true)),
            ("Layer", text(layer)),
            ("ShoulderLayer", text(shoulder)),
            ("EdgeNoise", Value::Number(noise)),
            ("NoiseScale", Value::Number(scale)),
            ("ClearScatter", Value::Bool(true)),
            ("ClearMargin", Value::Number(margin)),
            ("ClearFalloff", Value::Number(clear_falloff)),
            ("Surface", surface(paved)),
            ("CenterLine", line(center)),
            (
                "CenterLineColor",
                Value::Color3(Color3::new(0.93, 0.74, 0.12)),
            ),
            ("LanesEachWay", Value::Number(lanes)),
            ("EdgeLines", Value::Bool(edges)),
            ("Curbs", Value::Bool(curbs)),
            ("CurbHeight", Value::Number(0.45)),
            ("SidewalkWidth", Value::Number(sidewalk)),
            ("Crosswalks", Value::Bool(self == PathPreset::Street)),
            ("Dip", Value::Number(dip)),
            ("FollowGround", Value::Bool(true)),
            ("MedianBarrier", Value::Bool(self == PathPreset::Highway)),
            ("Tracks", Value::Number(tracks)),
            ("TrackSpacing", Value::Number(crate::rail::TRACK_SPACING)),
            ("Ties", enum_value("TerrainPathTies", ties.name())),
            ("RailRust", Value::Number(rust)),
            ("LineSpeed", Value::Number(speed)),
            ("BufferStops", Value::Bool(true)),
            // A new footpath's gravel is held by timber edging.
            (
                "PathEdging",
                enum_value(
                    "TerrainPathEdging",
                    if self == PathPreset::Footpath {
                        "Timber"
                    } else {
                        "None"
                    },
                ),
            ),
            // New paths people walk lay steps where they're steep.
            (
                "HillSteps",
                Value::Bool(matches!(
                    self,
                    PathPreset::Footpath | PathPreset::Trail | PathPreset::ConcretePath
                )),
            ),
        ]
    }

    /// How wide it is from one outer edge to the other (units): the road,
    /// its curbs and its sidewalks, as the Draw Road tool shows it.
    pub fn overall_width(self) -> f32 {
        let number = |name: &str| {
            self.properties()
                .into_iter()
                .find(|(n, _)| *n == name)
                .and_then(|(_, value)| value.as_number())
                .unwrap_or(0.0) as f32
        };
        let curbs = self.properties().contains(&("Curbs", Value::Bool(true)));
        number("Width") + 2.0 * (number("SidewalkWidth") + if curbs { CURB_WIDTH } else { 0.0 })
    }

    /// The preset `path` is set up as, if every setting a preset sets
    /// matches one. A road with parking lanes is wider than its preset by
    /// both lanes (the editor's switch widens it), and still that kind.
    pub fn of(path: &Instance) -> Option<PathPreset> {
        let parking = path.property("ParkingLanes") == Some(&Value::Bool(true));
        let widened = |value: &Value| {
            let (Some(have), Some(set)) = (
                path.property("Width").and_then(Value::as_number),
                value.as_number(),
            ) else {
                return false;
            };
            (have - set - 2.0 * crate::parking_lanes::PARKING_LANE).abs() < 0.06
        };
        Self::ALL.into_iter().find(|preset| {
            preset.properties().iter().all(|(name, value)| {
                path.property(name) == Some(value)
                    || (parking && *name == "Width" && widened(value))
            })
        })
    }
}

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}
