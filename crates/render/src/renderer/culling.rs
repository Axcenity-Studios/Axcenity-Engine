//! Frustum culling: what each view (the camera, a shadow cascade, a spot
//! light) can see.
//!
//! A view is a view-projection matrix. The box it maps to clip space is six
//! planes in world space, and a thing is culled when its bounding sphere is
//! wholly outside one of them.

use glam::{Mat4, Vec3, Vec4};

/// A sphere around something drawn: its center and radius, in world space.
pub(super) type Sphere = (Vec3, f32);

/// The space a view-projection matrix sees, as six planes facing inward.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frustum {
    /// Each plane's normal (`xyz`, one unit long) and offset (`w`): a point
    /// `p` is inside when `normal · p + offset >= 0`.
    planes: [Vec4; 6],
}

impl Frustum {
    /// What `view_proj` maps into wgpu's clip-space box: x and y from -1 to
    /// 1, depth from 0 to 1. Each plane is a sum of the matrix's rows (the
    /// Gribb and Hartmann method), so a perspective or an orthographic view
    /// works the same way.
    pub(super) fn of(view_proj: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|row| view_proj.row(row));
        let planes = [w + x, w - x, w + y, w - y, z, w - z].map(|plane| {
            let length = plane.truncate().length();
            if length > 0.0 { plane / length } else { plane }
        });
        Self { planes }
    }

    /// Its planes: unit normal and offset, inside where `normal · p + offset >= 0`.
    pub(super) fn planes(&self) -> [Vec4; 6] {
        self.planes
    }

    /// False only when `sphere` is wholly outside. A sphere that isn't a
    /// number (NaN) counts as touching, so nothing is culled by mistake.
    pub(super) fn touches(&self, (center, radius): Sphere) -> bool {
        !self
            .planes
            .iter()
            .any(|plane| plane.truncate().dot(center) + plane.w < -radius)
    }

    /// True only when `sphere` is wholly inside: whatever is in it touches
    /// the view. A sphere that isn't a number (NaN) never is.
    pub(super) fn holds(&self, (center, radius): Sphere) -> bool {
        self.planes
            .iter()
            .all(|plane| plane.truncate().dot(center) + plane.w >= radius)
    }
}

/// Every view a frame draws into: the camera, the sun's cascades, and the
/// lamps' shadow views, each limited to what its lamp can reach. What
/// touches none of them doesn't change the frame.
#[derive(Default)]
pub(super) struct Reach {
    pub(super) views: Vec<Frustum>,
    pub(super) lamps: Vec<(Sphere, Frustum)>,
}

impl Reach {
    pub(super) fn touches(&self, sphere: Sphere) -> bool {
        self.views.iter().any(|view| view.touches(sphere))
            || self
                .lamps
                .iter()
                .any(|(lamp, view)| spheres_touch(*lamp, sphere) && view.touches(sphere))
    }

    /// What the reach is to whatever lies inside `ball` (a group's ball,
    /// holding each of its items' own): touched whole, when one view holds
    /// all of the ball, or else only the views the ball touches can be
    /// touched, so an item is tested against those alone
    /// ([`Reach::touches_in`]). The ball is taken a hair larger, so a
    /// rounding error can only test an item against a view more.
    pub(super) fn within(&self, (center, radius): Sphere) -> ReachIn {
        let ball = (center, radius + radius.abs() * 1e-5 + 1e-4);
        if self.views.iter().any(|view| view.holds(ball))
            || self
                .lamps
                .iter()
                .any(|(lamp, view)| sphere_holds(*lamp, ball) && view.holds(ball))
        {
            return ReachIn::Whole;
        }
        let views = self.views.iter().map(|view| view.touches(ball));
        let lamps = self
            .lamps
            .iter()
            .map(|(lamp, view)| spheres_touch(*lamp, ball) && view.touches(ball));
        let mut mask = 0u64;
        for (index, touched) in views.chain(lamps).enumerate() {
            // Past 64 views every one is tested (`touches_in`).
            if touched && index < 64 {
                mask |= 1 << index;
            }
        }
        ReachIn::Views(mask)
    }

    /// [`Reach::touches`] for something inside the ball `within` was asked
    /// of: the same answer, testing only the views it left.
    pub(super) fn touches_in(&self, sphere: Sphere, within: ReachIn) -> bool {
        let mask = match within {
            ReachIn::Whole => return true,
            ReachIn::Views(mask) => mask,
        };
        let asked = |index: usize| index >= 64 || mask & (1 << index) != 0;
        let lamps = self.views.len();
        self.views
            .iter()
            .enumerate()
            .any(|(index, view)| asked(index) && view.touches(sphere))
            || self.lamps.iter().enumerate().any(|(index, (lamp, view))| {
                asked(lamps + index) && spheres_touch(*lamp, sphere) && view.touches(sphere)
            })
    }
}

/// What a [`Reach`] is to whatever lies inside a ball ([`Reach::within`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReachIn {
    /// One of its views holds the whole ball: everything inside touches it.
    Whole,
    /// Only these views (a bit each, the views then the lamps) touch the
    /// ball; past the 64th, every view counts as touching.
    Views(u64),
}

/// What a shadow view's casters must touch.
#[derive(Clone, Copy)]
pub(super) enum ShadowView {
    /// One of the sun's cascades.
    Sun(Frustum),
    /// A lamp's view, limited to what the lamp can reach.
    Lamp(Sphere, Frustum),
    /// Not drawn this frame: a far cascade keeping what it drew last.
    Skipped,
}

impl ShadowView {
    pub(super) fn touches(&self, sphere: Sphere) -> bool {
        match self {
            ShadowView::Sun(view) => view.touches(sphere),
            ShadowView::Lamp(lamp, view) => spheres_touch(*lamp, sphere) && view.touches(sphere),
            ShadowView::Skipped => false,
        }
    }
}

/// Whether two spheres overlap.
pub(super) fn spheres_touch((a, a_radius): Sphere, (b, b_radius): Sphere) -> bool {
    a.distance(b) <= a_radius + b_radius
}

/// Whether sphere `outer` holds all of sphere `inner`.
fn sphere_holds((outer, outer_radius): Sphere, (inner, inner_radius): Sphere) -> bool {
    outer.distance(inner) + inner_radius <= outer_radius
}

/// The box a mesh's corners span, in its own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
}

impl Bounds {
    /// The 1×1×1 cube centered on the origin, which every built-in shape
    /// fits.
    pub(super) const UNIT: Self = Self {
        min: Vec3::splat(-0.5),
        max: Vec3::splat(0.5),
    };

    /// The box around `points`, or the unit cube if there are none.
    pub(super) fn around(points: impl IntoIterator<Item = Vec3>) -> Self {
        let mut points = points.into_iter();
        let Some(first) = points.next() else {
            return Self::UNIT;
        };
        let (min, max) = points.fold((first, first), |(min, max), point| {
            (min.min(point), max.max(point))
        });
        Self { min, max }
    }

    /// A sphere around the box once `transform` places it: centered on the
    /// box's center, out to its farthest corner. A stretched or sheared box
    /// is a slanted one, whose corners are its center plus or minus each of
    /// its three edge directions, so the farthest is one of four sums.
    pub(super) fn sphere(&self, transform: Mat4) -> Sphere {
        let center = transform.transform_point3((self.min + self.max) * 0.5);
        let half = (self.max - self.min) * 0.5;
        let a = transform.x_axis.truncate() * half.x;
        let b = transform.y_axis.truncate() * half.y;
        let c = transform.z_axis.truncate() * half.z;
        let radius = [a + b + c, a + b - c, a - b + c, a - b - c]
            .map(Vec3::length)
            .into_iter()
            .fold(0.0, f32::max);
        (center, radius)
    }
}

/// An item's bounds and whether the camera drew it, kept for the editor's
/// culling overlay (see [`crate::TextureRenderer::freeze_culling`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CullingBounds {
    pub center: Vec3,
    pub radius: f32,
    /// False when it was outside the view, so it was culled.
    pub drawn: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from `min` to `max`, as a view sees it.
    fn view_box(min: Vec3, max: Vec3) -> Frustum {
        Frustum {
            planes: [
                Vec4::new(1.0, 0.0, 0.0, -min.x),
                Vec4::new(-1.0, 0.0, 0.0, max.x),
                Vec4::new(0.0, 1.0, 0.0, -min.y),
                Vec4::new(0.0, -1.0, 0.0, max.y),
                Vec4::new(0.0, 0.0, 1.0, -min.z),
                Vec4::new(0.0, 0.0, -1.0, max.z),
            ],
        }
    }

    /// A small number generator, so the test needs no dependency.
    fn next(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32
    }

    #[test]
    fn holds_needs_the_whole_sphere_inside() {
        let view = view_box(Vec3::splat(-10.0), Vec3::splat(10.0));
        assert!(view.holds((Vec3::ZERO, 9.0)));
        assert!(!view.holds((Vec3::new(9.5, 0.0, 0.0), 1.0)));
        assert!(view.touches((Vec3::new(9.5, 0.0, 0.0), 1.0)));
        assert!(!view.holds((Vec3::new(0.0, 0.0, 20.0), 1.0)));
        assert!(!view.holds((Vec3::NAN, 1.0)));
    }

    /// Whatever lies inside a ball, `touches_in` with the ball's `within`
    /// answers just as `touches` does.
    #[test]
    fn touches_in_agrees_with_touches_inside_the_ball() {
        let reach = Reach {
            views: vec![
                view_box(Vec3::new(-20.0, -5.0, -40.0), Vec3::new(20.0, 5.0, 0.0)),
                view_box(Vec3::new(30.0, -10.0, -50.0), Vec3::new(50.0, 10.0, -10.0)),
            ],
            lamps: vec![(
                (Vec3::new(-10.0, 0.0, -10.0), 8.0),
                view_box(Vec3::new(-20.0, -10.0, -20.0), Vec3::new(0.0, 10.0, 0.0)),
            )],
        };
        let mut seed = 0x9e37_79b9;
        let mut wholes = 0;
        for _ in 0..400 {
            let center = Vec3::new(
                next(&mut seed) * 120.0 - 60.0,
                next(&mut seed) * 20.0 - 10.0,
                next(&mut seed) * 120.0 - 80.0,
            );
            let radius = next(&mut seed) * 12.0;
            let within = reach.within((center, radius));
            wholes += usize::from(within == ReachIn::Whole);
            for _ in 0..20 {
                let offset = Vec3::new(
                    next(&mut seed) * 2.0 - 1.0,
                    next(&mut seed) * 2.0 - 1.0,
                    next(&mut seed) * 2.0 - 1.0,
                )
                .clamp_length_max(1.0);
                let size = next(&mut seed);
                let inner = (
                    center + offset * radius * (1.0 - size),
                    radius * size * (1.0 - offset.length()).max(0.0),
                );
                assert_eq!(
                    reach.touches_in(inner, within),
                    reach.touches(inner),
                    "{inner:?} in {center:?} {radius}"
                );
            }
        }
        assert!(wholes > 0, "some balls lie wholly in a view");
    }
}
