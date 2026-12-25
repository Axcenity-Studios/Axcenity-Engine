//! Photo match: the camera a photo was taken with, from lines drawn over
//! it. Two edges that run along the world's X axis (a wall's top and
//! bottom, say) meet at one vanishing point, two along Z at another; how
//! far apart those are gives the lens's focal length, and where they lie
//! gives the way the camera looked. A point on the ground drawn over the
//! photo is the world's origin, and the camera's height above it gives
//! the scale. The photo's middle is taken as where the lens's axis met it
//! (true unless the photo was cropped off centre or shot with a shift lens).
//!
//! Points on the photo are fractions of its width and height, from its top
//! left corner, so they don't change with the size it's drawn at.

use axcenity_render::glam::{Quat, Vec2, Vec3};

/// Where a photo's lines and origin were drawn, and what's known of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lines {
    /// Two edges along the world's X axis, each by its two ends.
    pub x: [[Vec2; 2]; 2],
    /// Two edges along the world's Z axis.
    pub z: [[Vec2; 2]; 2],
    /// A point on the ground that is the world's origin.
    pub origin: Vec2,
    /// How high the camera was above that point, in units.
    pub height: f32,
    /// The photo's width over its height.
    pub aspect: f32,
    /// Quarter turns of the world round the origin (0 to 3): which way
    /// round the axes go when the lines alone can't say.
    pub turn: u8,
}

impl Lines {
    /// Lines to start from on a photo `aspect` wide: X edges meeting off
    /// to the right, Z edges off to the left, the origin low in the middle.
    pub fn starting(aspect: f32, height: f32) -> Lines {
        let v = Vec2::new;
        Lines {
            x: [
                [v(0.52, 0.30), v(0.80, 0.37)],
                [v(0.52, 0.72), v(0.80, 0.63)],
            ],
            z: [
                [v(0.20, 0.37), v(0.48, 0.30)],
                [v(0.20, 0.63), v(0.48, 0.72)],
            ],
            origin: v(0.5, 0.74),
            height,
            aspect,
            turn: 0,
        }
    }
}

/// The camera a photo was taken with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    pub position: Vec3,
    /// The way it looked (unit length).
    pub forward: Vec3,
    /// Degrees from the photo's top edge to its bottom.
    pub field_of_view: f32,
    /// Degrees the lines say the camera was tilted sideways. The Scene
    /// view doesn't roll, so a match is drawn level; much roll means the
    /// lines are off or the photo isn't level.
    pub roll: f32,
}

/// Why a photo couldn't be matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A pair of edges is drawn parallel on the photo, so they never meet.
    Parallel,
    /// The two vanishing points are on the same side of the photo's middle
    /// (or too close to it): the edges can't be at right angles.
    NotSquare,
    /// The origin is on or above the horizon, where the ground isn't.
    OriginAboveHorizon,
    /// The camera's height is zero or less.
    NoHeight,
}

impl Problem {
    /// What to do about it, in a sentence (for `tr`).
    pub fn advice(self) -> &'static str {
        use axcenity_locale::tr_key;
        match self {
            Problem::Parallel => tr_key(
                "A pair of lines is parallel on the photo. Put each pair along edges that get closer together in the distance.",
            ),
            Problem::NotSquare => tr_key(
                "The red and blue lines must follow edges at right angles, such as two walls meeting at a corner.",
            ),
            Problem::OriginAboveHorizon => {
                tr_key("Put the origin on the ground, below where the lines meet the horizon.")
            }
            Problem::NoHeight => tr_key("The camera's height must be more than zero."),
        }
    }
}

/// `point` (a fraction of the photo) on the lens's image plane, in half
/// heights from the middle, up positive.
fn plane(point: Vec2, aspect: f32) -> Vec3 {
    Vec3::new((point.x - 0.5) * 2.0 * aspect, (0.5 - point.y) * 2.0, 1.0)
}

/// Where two edges drawn on the photo meet, on the image plane.
fn vanishing_point(edges: [[Vec2; 2]; 2], aspect: f32) -> Result<Vec2, Problem> {
    let line = |[a, b]: [Vec2; 2]| plane(a, aspect).cross(plane(b, aspect));
    let (first, second) = (line(edges[0]), line(edges[1]));
    let meet = first.cross(second);
    // Lines in homogeneous terms meet at infinity when parallel: how
    // nearly is measured against the lines' own sizes.
    let scale = first.length() * second.length();
    if meet.z.abs() <= 1e-4 * scale {
        return Err(Problem::Parallel);
    }
    Ok(Vec2::new(meet.x / meet.z, meet.y / meet.z))
}

/// The camera that took a photo with these lines drawn over it.
pub fn solve(lines: &Lines) -> Result<Match, Problem> {
    if lines.height <= 0.0 || !lines.height.is_finite() {
        return Err(Problem::NoHeight);
    }
    let aspect = lines.aspect.max(1e-3);
    let along_x = vanishing_point(lines.x, aspect)?;
    let along_z = vanishing_point(lines.z, aspect)?;
    // Directions at right angles meet the image plane at points whose
    // offsets from its middle multiply (dot) to minus the focal length
    // squared.
    let focal_squared = -along_x.dot(along_z);
    if focal_squared <= 1e-4 {
        return Err(Problem::NotSquare);
    }
    let focal = focal_squared.sqrt();
    // The axes in the camera's frame (x right, y up, looking down -z).
    // Each vanishing point gives its axis up to its sign: X is taken as
    // going right, and Z's sign as the one that makes up be up.
    let mut x = Vec3::new(along_x.x, along_x.y, -focal).normalize();
    if x.x < 0.0 {
        x = -x;
    }
    let z = Vec3::new(along_z.x, along_z.y, -focal).normalize();
    let mut z = (z - x * z.dot(x)).normalize();
    let mut y = z.cross(x);
    if y.y < 0.0 {
        z = -z;
        y = -y;
    }
    // The camera's axes in the world: the rows of [x y z], whose columns
    // are the world's axes in the camera's frame.
    let to_world = |v: Vec3| Vec3::new(x.dot(v), y.dot(v), z.dot(v));
    let forward = to_world(Vec3::NEG_Z).normalize();
    let up = to_world(Vec3::Y);
    // Drawn level, as the Scene view is: right along the ground, up
    // square to it and the way the camera looks.
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    if right == Vec3::ZERO {
        return Err(Problem::NotSquare);
    }
    let level_up = right.cross(forward);
    let roll = up.dot(right).atan2(up.dot(level_up)).to_degrees();
    // The ray through the origin, through the level camera.
    let through = plane(lines.origin, aspect);
    let ray = (right * through.x + level_up * through.y + forward * focal).normalize();
    if ray.y >= -1e-4 {
        return Err(Problem::OriginAboveHorizon);
    }
    let position = ray * (lines.height / ray.y);
    let turn = Quat::from_rotation_y(f32::from(lines.turn % 4) * std::f32::consts::FRAC_PI_2);
    Ok(Match {
        position: turn * position,
        forward: turn * forward,
        field_of_view: (2.0 * (1.0 / focal).atan()).to_degrees(),
        roll,
    })
}

#[cfg(test)]
#[path = "photo_match_tests.rs"]
mod tests;
