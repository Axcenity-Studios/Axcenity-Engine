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
