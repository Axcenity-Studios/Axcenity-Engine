//! Cloth (`Cloth`): flags, banners, curtains, capes and sheets hung by
//! their top edge between two Attachments. The settings physics simulates
//! one with, the grid of points it's made of, and where they hang at rest.
//!
//! Physics owns the simulation (`physics::cloths`, on rapier's soft
//! bodies) and writes each Cloth's points into the World as a
//! [`SoftShape`](crate::rope::SoftShape), a grid `columns` wide, after its
//! steps. The scene draws a Cloth from that, or from [`rest_points`] while
//! nothing simulates it (editing), so it looks the same just before and
//! just after Play starts.

use crate::{Instance, Value, Vector3};

/// The fewest and most points across a Cloth's top edge and down it.
pub const MIN_POINTS: usize = 2;
pub const MAX_ACROSS: usize = 48;
pub const MAX_DOWN: usize = 64;
/// The most points in one Cloth.
pub const MAX_POINTS: usize = 2500;
/// Points across a Cloth when `Resolution` is 0 (automatic): about two a
/// unit of its width, from 4 to this many.
pub const AUTO_ACROSS: usize = 16;
/// The shortest and longest a Cloth may hang, in units.
pub const MIN_HEIGHT: f32 = 0.1;
pub const MAX_HEIGHT: f32 = 500.0;

/// How a Cloth's top edge is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pinned {
    /// All along it, from Attachment0 to Attachment1: a curtain on its
    /// rail, a banner, a flag on its pole, a cape at its shoulders.
    Edge,
    /// Only at its two corners, so it sags between them: a sheet on two
    /// hooks, a hammock.
    Corners,
}

/// A Cloth's properties, read once and kept in range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClothSettings {
    pub enabled: bool,
    pub height: f32,
    pub pinned: Pinned,
    /// 0 for automatic, else points across.
    pub resolution: usize,
    pub thickness: f32,
    pub mass: f32,
    /// 0 to 1.
    pub stiffness: f32,
    pub bend_stiffness: f32,
    pub damping: f32,
    pub wind_affected: bool,
    pub can_collide: bool,
}

impl ClothSettings {
    /// `cloth`'s settings, with anything missing, not finite or out of
    /// range set back into range.
    pub fn of(cloth: &Instance) -> Self {
        let number = |name, default: f32| {
            cloth
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let flag = |name, default| {
            cloth
                .property(name)
                .and_then(Value::as_bool)
                .unwrap_or(default)
        };
        let pinned = match cloth.property("Pinned").and_then(Value::as_str) {
            Some(pinned) if pinned.eq_ignore_ascii_case("Corners") => Pinned::Corners,
            _ => Pinned::Edge,
        };
        let resolution = number("Resolution", 0.0).round();
        Self {
            enabled: flag("Enabled", true),
            height: number("Height", 4.0).clamp(MIN_HEIGHT, MAX_HEIGHT),
            pinned,
            resolution: if resolution >= MIN_POINTS as f32 {
                (resolution as usize).min(MAX_ACROSS)
            } else {
                0
            },
            thickness: number("Thickness", 0.05).clamp(0.005, 5.0),
            mass: number("Mass", 1.0).clamp(0.001, 1.0e6),
            stiffness: number("Stiffness", 1.0).clamp(0.0, 1.0),
            bend_stiffness: number("BendStiffness", 0.02).clamp(0.0, 1.0),
            damping: number("Damping", 0.1).clamp(0.0, 1.0),
            wind_affected: flag("WindAffected", true),
            can_collide: flag("CanCollide", true),
        }
    }

    /// The grid a Cloth `width` units across is simulated with: points
    /// across its top edge and down from it, spaced about evenly.
    pub fn grid(&self, width: f32) -> Grid {
        let across = if self.resolution >= MIN_POINTS {
            self.resolution
        } else {
            ((width * 2.0).ceil() as usize + 1).clamp(4, AUTO_ACROSS)
        };
        let spacing = width.max(1e-3) / (across - 1) as f32;
        let most_down = (MAX_POINTS / across).clamp(MIN_POINTS, MAX_DOWN);
        let down = ((self.height / spacing).round() as usize + 1).clamp(MIN_POINTS, most_down);
        Grid { across, down }
    }
}

/// A Cloth's points: `across` columns from Attachment0 to Attachment1,
/// each `down` points from the top edge down. Point `(i, j)` is at
/// `i * down + j`: column by column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub across: usize,
    pub down: usize,
}

impl Grid {
    pub fn len(&self) -> usize {
        self.across * self.down
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The point in column `i`, `j` down from the top.
    pub fn index(&self, i: usize, j: usize) -> usize {
        i * self.down + j
    }
}

/// Which way a Cloth hangs from its top edge `start` → `end`: straight
/// down, squared to the edge, or, along a pole that stands up (the edge
/// within about 25° of vertical), out the way `facing` points (Attachment0's
/// X axis), squared to the edge. Never along the edge.
pub fn hang_direction(start: Vector3, end: Vector3, facing: Vector3) -> Vector3 {
    let edge = normalized(sub(end, start)).unwrap_or(Vector3::new(1.0, 0.0, 0.0));
    let square = |v: Vector3| normalized(sub(v, scale(edge, dot(v, edge))));
    let down = Vector3::new(0.0, -1.0, 0.0);
    if dot(edge, down).abs() < 0.9
        && let Some(hang) = square(down)
    {
        return hang;
    }
    square(facing)
        .or_else(|| square(Vector3::new(1.0, 0.0, 0.0)))
        .or_else(|| square(Vector3::new(0.0, 0.0, 1.0)))
        .unwrap_or(down)
}

/// Where a Cloth's points are at rest, before anything moves it: flat,
/// from its top edge `start` → `end` out `hang` (see [`hang_direction`])
/// `height` units, in [`Grid`] order.
pub fn rest_points(
    start: Vector3,
    end: Vector3,
    hang: Vector3,
    height: f32,
    grid: Grid,
) -> Vec<Vector3> {
    let mut points = Vec::with_capacity(grid.len());
    for i in 0..grid.across {
        let across = i as f32 / (grid.across - 1).max(1) as f32;
        let top = add(start, scale(sub(end, start), across));
        for j in 0..grid.down {
            let down = j as f32 / (grid.down - 1).max(1) as f32;
            points.push(add(top, scale(hang, height * down)));
        }
    }
    points
}

fn normalized(v: Vector3) -> Option<Vector3> {
    let length = dot(v, v).sqrt();
    (length > 1e-5 && length.is_finite()).then(|| scale(v, 1.0 / length))
}

fn add(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn scale(v: Vector3, by: f32) -> Vector3 {
    Vector3::new(v.x * by, v.y * by, v.z * by)
}

fn dot(a: Vector3, b: Vector3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3::new(x, y, z)
    }

    fn gap(a: Vector3, b: Vector3) -> f32 {
        let d = sub(a, b);
        dot(d, d).sqrt()
    }

    #[test]
    fn a_cloth_hangs_down_from_a_level_edge_and_out_from_a_standing_pole() {
        let hang = hang_direction(v(0.0, 5.0, 0.0), v(4.0, 5.0, 0.0), v(0.0, 0.0, 1.0));
        assert!(gap(hang, v(0.0, -1.0, 0.0)) < 1e-5, "{hang:?}");
        // A sloping rail: still down, but square to the rail.
        let hang = hang_direction(v(0.0, 5.0, 0.0), v(4.0, 6.0, 0.0), v(1.0, 0.0, 0.0));
        assert!(hang.y < -0.9 && dot(hang, v(4.0, 1.0, 0.0)).abs() < 1e-4);
        // A flag pole: out the way Attachment0 faces.
        let hang = hang_direction(v(0.0, 10.0, 0.0), v(0.0, 7.0, 0.0), v(0.0, 0.0, -1.0));
        assert!(gap(hang, v(0.0, 0.0, -1.0)) < 1e-5, "{hang:?}");
    }

    #[test]
    fn the_grid_is_about_square_and_stays_in_range() {
        let mut settings = ClothSettings {
            enabled: true,
            height: 3.0,
            pinned: Pinned::Edge,
            resolution: 0,
            thickness: 0.05,
            mass: 1.0,
            stiffness: 1.0,
            bend_stiffness: 0.0,
            damping: 0.1,
            wind_affected: true,
            can_collide: true,
        };
        // 4 across: 9 points, 0.5 apart, and 7 down.
        assert_eq!(settings.grid(4.0), Grid { across: 9, down: 7 });
        // Wide: at most AUTO_ACROSS.
        assert_eq!(settings.grid(100.0).across, AUTO_ACROSS);
        settings.resolution = 48;
        settings.height = 400.0;
        let grid = settings.grid(1.0);
        assert!(
            grid.len() <= MAX_POINTS && grid.down >= MIN_POINTS,
            "{grid:?}"
        );
        let points = rest_points(
            v(0.0, 5.0, 0.0),
            v(1.0, 5.0, 0.0),
            v(0.0, -1.0, 0.0),
            2.0,
            Grid { across: 3, down: 2 },
        );
        assert_eq!(
            points[Grid { across: 3, down: 2 }.index(2, 1)],
            v(1.0, 3.0, 0.0)
        );
    }
}
