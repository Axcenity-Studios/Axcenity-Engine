use glam::Vec3;

/// Where a frame is seen from.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: Vec3,
    /// The point at the center of the view.
    pub look_at: Vec3,
    /// The vertical field of view.
    pub fov_y_degrees: f32,
}

/// How a frame's picture sits around its [`Camera`]: which way is up, and
/// how the picture is framed around the line of sight. The default is the
/// desktop's: no roll, and a picture centred on that line
/// ([`Projection::Symmetric`]). A headset's eye needs both (cross-platform
/// expansion AXP1-E): the head tilts, and each eye's picture is off-centre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    /// The camera's up direction, turning the picture around the line of
    /// sight. `None` (or a direction along the line of sight, which has no
    /// turn) keeps the world's up, +Y.
    pub up: Option<Vec3>,
    pub projection: Projection,
}

/// How the picture is framed around the line of sight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Projection {
    /// Centred, [`Camera::fov_y_degrees`] tall and as wide as the target's
    /// aspect ratio.
    #[default]
    Symmetric,
    /// Each edge's angle from the line of sight in radians, as OpenXR
    /// reports an eye's field of view (`XrFovf`): `left` and `down` are
    /// usually negative, `right` and `up` positive. The camera's field of
    /// view and the target's aspect ratio are not used.
    Angles {
        left: f32,
        right: f32,
        up: f32,
        down: f32,
    },
}

impl View {
    /// The up direction to build the view matrix with: [`View::up`] when
    /// it's a direction that isn't along `forward`, else +Y.
    pub fn up_for(&self, forward: Vec3) -> Vec3 {
        match self.up {
            Some(up) if up.is_finite() && up.cross(forward).length_squared() > 1e-8 => up,
            _ => Vec3::Y,
        }
    }

    /// The vertical field of view of the picture: `fov_y_degrees` when
    /// symmetric, else that of [`View::half_extent`]'s centred picture.
    pub fn fov_y_degrees(&self, fov_y_degrees: f32) -> f32 {
        match self.projection {
            Projection::Symmetric => fov_y_degrees,
            Projection::Angles { .. } => {
                let (vertical, _) = self.half_extent(fov_y_degrees, 1.0);
                (2.0 * vertical.atan()).to_degrees()
            }
        }
    }

    /// The picture's half extents as tangents, `(vertical, aspect)`: the
    /// tangent of half `fov_y_degrees` and `aspect` when symmetric (exactly
    /// what a desktop frame always used), and for [`Projection::Angles`] the
    /// smallest centred picture holding the off-centre one (its larger edge
    /// tangent up or down, and its larger left or right over that). Shadow
    /// cascades, the level of detail and ray traced shadows' pixel size work
    /// from these.
    pub fn half_extent(&self, fov_y_degrees: f32, aspect: f32) -> (f32, f32) {
        match self.projection {
            Projection::Symmetric => ((fov_y_degrees.to_radians() * 0.5).tan(), aspect),
            Projection::Angles {
                left,
                right,
                up,
                down,
            } => {
                let vertical = up.tan().abs().max(down.tan().abs()).max(1e-4);
                let horizontal = left.tan().abs().max(right.tan().abs());
                (vertical, horizontal / vertical)
            }
        }
    }
}

impl Camera {
    /// The steepest a camera can look up or down and still be drawn with
    /// [`straight_verticals`](Self::straight_verticals), in degrees.
    pub const STRAIGHT_VERTICALS_STEEPEST: f32 = 65.0;

    /// Two-point perspective, as an architect's camera shifts its lens
    /// rather than tilting: this camera turned level, looking the same way
    /// round, and the projection that moves its picture up or down so the
    /// middle of the view is still exactly where this camera looks.
    /// Upright lines stay upright on screen. `aspect` is the picture's
    /// width over its height. `None` when the camera is already level, or
    /// looks steeper than [`STRAIGHT_VERTICALS_STEEPEST`](Self::STRAIGHT_VERTICALS_STEEPEST)
    /// (down at a floor plan, say), where it's drawn as it is.
    pub fn straight_verticals(&self, aspect: f32) -> Option<(Camera, Projection)> {
        let forward = self.look_at - self.position;
        let level = Vec3::new(forward.x, 0.0, forward.z);
        let across = level.length();
        if !forward.is_finite() || across <= 1e-6 || forward.y.abs() <= 1e-6 * across {
            return None;
        }
        let pitch = forward.y.atan2(across);
        if pitch.abs().to_degrees() > Self::STRAIGHT_VERTICALS_STEEPEST {
            return None;
        }
        // One unit in front of the level camera, the middle of the picture
        // is `shift` up: where the tilted camera's line of sight crosses.
        let shift = forward.y / across;
        let half = (self.fov_y_degrees.to_radians() * 0.5).tan();
        let wide = (half * aspect.max(1e-4)).atan();
        let camera = Camera {
            look_at: self.position + level / across * forward.length(),
            ..*self
        };
        Some((
            camera,
            Projection::Angles {
                left: -wide,
                right: wide,
                up: (shift + half).atan(),
                down: (shift - half).atan(),
            },
        ))
    }
}

#[cfg(test)]
mod straight_verticals_tests {
    use super::*;

    fn camera(look_at: Vec3) -> Camera {
        Camera {
            position: Vec3::new(0.0, 10.0, 0.0),
            look_at,
            fov_y_degrees: 60.0,
        }
    }

    #[test]
    fn a_camera_looking_down_is_levelled_with_its_picture_moved_down() {
        let tilted = camera(Vec3::new(0.0, 0.0, -20.0));
        let (level, projection) = tilted.straight_verticals(16.0 / 9.0).unwrap();
        assert_eq!(level.position, tilted.position);
        assert!((level.look_at.y - tilted.position.y).abs() < 1e-5);
        assert!(level.look_at.z < 0.0 && level.look_at.x.abs() < 1e-5);
        let Projection::Angles {
            left,
            right,
            up,
            down,
        } = projection
        else {
            panic!("not off-centre: {projection:?}");
        };
        // The middle of the picture is where the tilted camera looked:
        // 10 down over 20 along, so half a unit down at one unit out.
        let middle = (up.tan() + down.tan()) / 2.0;
        assert!((middle + 0.5).abs() < 1e-5, "{middle}");
        // As tall as the camera's view, as wide as the picture.
        let half = 30f32.to_radians().tan();
        assert!(((up.tan() - down.tan()) / 2.0 - half).abs() < 1e-5);
        assert!((right.tan() - half * 16.0 / 9.0).abs() < 1e-5);
        assert_eq!(left, -right);
    }

    #[test]
    fn level_and_steep_cameras_are_drawn_as_they_are() {
        assert!(
            camera(Vec3::new(0.0, 10.0, -20.0))
                .straight_verticals(1.5)
                .is_none()
        );
        // Nearly straight down at a plan.
        assert!(
            camera(Vec3::new(0.0, 0.0, -1.0))
                .straight_verticals(1.5)
                .is_none()
        );
        assert!(
            camera(Vec3::new(0.0, 10.0, 0.0))
                .straight_verticals(1.5)
                .is_none()
        );
        // Looking up is moved up.
        let (_, projection) = camera(Vec3::new(0.0, 20.0, -20.0))
            .straight_verticals(1.5)
            .unwrap();
        let Projection::Angles { up, down, .. } = projection else {
            panic!();
        };
        assert!(up.tan() + down.tan() > 0.0);
    }
}
