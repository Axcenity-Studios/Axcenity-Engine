//! Patterns (sketch modeling, stage 4): copies of a sketch's solid or
//! hole set out on its plane in a row, a grid or round a circle, as a CAD
//! program's rectangular and circular patterns.

use glam::{DQuat, DVec2, DVec3};

use super::Body;

/// The most copies one pattern makes, the first included.
pub const MOST_COPIES: u32 = 256;

/// How copies are set out on a sketch's plane. The first copy is always
/// the original, where it was drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// `count` copies in a line, each `step` on from the one before.
    Row { count: u32, step: DVec2 },
    /// `columns` copies along the plane's X by `rows` along its Y,
    /// `spacing` apart each way.
    Grid {
        columns: u32,
        rows: u32,
        spacing: DVec2,
    },
    /// `count` copies turned round `center` through `angle` degrees
    /// (anticlockwise from the plane's X toward its Y): a whole turn
    /// shares the circle out evenly, anything less puts a copy at each
    /// end.
    Circle {
        count: u32,
        center: DVec2,
        angle: f64,
    },
}

/// Where one copy goes: turned `turn` radians round `about`, then moved
/// `shift`, on the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub about: DVec2,
    pub turn: f64,
    pub shift: DVec2,
}

impl Place {
    /// Where the copy is: the original's own place.
    pub const SAME: Place = Place {
        about: DVec2::ZERO,
        turn: 0.0,
        shift: DVec2::ZERO,
    };

    /// Where the point `p` of the original lands in this copy.
    pub fn apply(&self, p: DVec2) -> DVec2 {
        self.about + DVec2::from_angle(self.turn).rotate(p - self.about) + self.shift
    }

    /// The same in a solid's own space (the plane's X is X, its Y is Z).
    fn rotation(&self) -> DQuat {
        // Plane X toward plane Y is X toward Z: a turn the other way
        // round Y.
        DQuat::from_rotation_y(-self.turn)
    }

    fn apply3(&self, p: DVec3) -> DVec3 {
        let about = DVec3::new(self.about.x, 0.0, self.about.y);
        let shift = DVec3::new(self.shift.x, 0.0, self.shift.y);
        about + self.rotation() * (p - about) + shift
    }
}

impl Pattern {
    /// Every copy's place, the original's first, at most
    /// [`MOST_COPIES`].
    pub fn places(&self) -> Vec<Place> {
        let most = MOST_COPIES as usize;
        let mut places = Vec::new();
        match *self {
            Pattern::Row { count, step } => {
                for k in 0..count.clamp(1, MOST_COPIES) {
                    places.push(Place {
                        shift: step * k as f64,
                        ..Place::SAME
                    });
                }
            }
            Pattern::Grid {
                columns,
                rows,
                spacing,
            } => {
                'rows: for row in 0..rows.max(1) {
                    for column in 0..columns.max(1) {
                        if places.len() == most {
                            break 'rows;
                        }
                        places.push(Place {
                            shift: DVec2::new(spacing.x * column as f64, spacing.y * row as f64),
                            ..Place::SAME
                        });
                    }
                }
            }
            Pattern::Circle {
                count,
                center,
                angle,
            } => {
                let count = count.clamp(1, MOST_COPIES);
                let angle = if angle.is_finite() { angle } else { 360.0 };
                let whole = (angle.abs() - 360.0).abs() < 1e-6;
                // A whole turn's last copy would sit on its first.
                let gaps = if whole || count == 1 {
                    count as f64
                } else {
                    (count - 1) as f64
                };
                for k in 0..count {
                    places.push(Place {
                        about: center,
                        turn: (angle * k as f64 / gaps).to_radians(),
                        shift: DVec2::ZERO,
                    });
                }
            }
        }
        if places.is_empty() {
            places.push(Place::SAME);
        }
        places
    }
}

impl Body {
    /// One body of a copy of this at each of `places`, in its own space
    /// (the plane's X is X, its Y is Z).
    pub fn patterned(&self, places: &[Place]) -> Body {
        self.patterned_in(places, DVec3::ZERO, DQuat::IDENTITY)
    }

    /// The same for a body in the world, whose plane is at `origin`
    /// turned by `turn`.
    pub fn patterned_in(&self, places: &[Place], origin: DVec3, turn: DQuat) -> Body {
        if places.len() <= 1 && places.first().is_none_or(|p| *p == Place::SAME) {
            return self.clone();
        }
        let back = turn.inverse();
        let to = |p: [f32; 3]| back * (DVec3::from(p.map(f64::from)) - origin);
        let from = |p: DVec3| (origin + turn * p).as_vec3().to_array();
        let mut out = Body::default();
        for place in places {
            let base = out.positions.len() as u32;
            let spin = turn * place.rotation() * back;
            out.positions
                .extend(self.positions.iter().map(|&p| from(place.apply3(to(p)))));
            out.normals.extend(
                self.normals
                    .iter()
                    .map(|&n| (spin * DVec3::from(n.map(f64::from))).as_vec3().to_array()),
            );
            out.uvs.extend_from_slice(&self.uvs);
            out.indices.extend(self.indices.iter().map(|i| base + i));
            out.pieces.extend(
                self.pieces
                    .iter()
                    .map(|piece| piece.iter().map(|&p| from(place.apply3(to(p)))).collect()),
            );
        }
        out
    }
}
