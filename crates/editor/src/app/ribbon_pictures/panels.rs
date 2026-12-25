//! The pictures inside the tool panels over the Scene view: which axes
//! the Move handles follow, what the Rotate rings turn around, which faces
//! a resize moves, where Edit Pivot puts the pivot, what the Material
//! dropper covers, and what the Angular tool's Extend and Close loop make.
//! Each is small (18 x 16 points beside its name), so it shows one thing:
//! the part in metal, what the choice changes in the accent or the axes'
//! colours.

use super::tools::Frame;
use super::*;

/// A picture in a tool panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PanelPicture {
    /// Move along the world's axes: a turned part, its arrows straight.
    AxesGlobal,
    /// Move along each part's own axes: the arrows turned with the part.
    AxesLocal,
    /// Move along the last selected part's axes: both parts' arrows
    /// turned as the last one (in the accent) is.
    AxesLast,
    /// Turn round the middle of the selection: one ring round two parts.
    PivotCenter,
    /// Turn each part round its own middle: a ring round each.
    PivotLocal,
    /// Turn round the last selected part: one ring round it.
    PivotLast,
    /// Resize moves the dragged face only.
    ResizeNormal,
    /// Resize moves both opposite faces.
    ResizeBoth,
    /// Edit Pivot: the pivot to the part's middle.
    PlaceCenter,
    /// The pivot to the middle of its bottom face.
    PlaceBottom,
    /// The pivot to the middle of its top face.
    PlaceTop,
    /// The Material dropper covers the whole part.
    WholeObject,
    /// It covers only the face clicked.
    OneFace,
    /// Both sides of one floor plan wall: an L of walls, one painted.
    Wall,
    /// A room's side of the walls round it: two walls over a floor,
    /// painted inside.
    Room,
    /// The parts touching the clicked one in its material: three blocks
    /// together painted, one apart not.
    Joined,
    /// Every surface in the material: four blocks apart, all painted.
    Everywhere,
    /// The next click picks a material up: an eyedropper.
    PickUp,
    /// Angular: place the copies round the bend.
    Extend,
    /// Angular: bend the other way.
    Flip,
    /// Angular: as many copies as close the ring.
    CloseLoop,
}

impl PanelPicture {
    #[cfg(test)]
    pub(crate) const ALL: [PanelPicture; 21] = [
        PanelPicture::AxesGlobal,
        PanelPicture::AxesLocal,
        PanelPicture::AxesLast,
        PanelPicture::PivotCenter,
        PanelPicture::PivotLocal,
        PanelPicture::PivotLast,
        PanelPicture::ResizeNormal,
        PanelPicture::ResizeBoth,
        PanelPicture::PlaceCenter,
        PanelPicture::PlaceBottom,
        PanelPicture::PlaceTop,
        PanelPicture::WholeObject,
        PanelPicture::OneFace,
        PanelPicture::Wall,
        PanelPicture::Room,
        PanelPicture::Joined,
        PanelPicture::Everywhere,
        PanelPicture::PickUp,
        PanelPicture::Extend,
        PanelPicture::Flip,
        PanelPicture::CloseLoop,
    ];
}

/// `picture`, fitted into `rect`.
pub(crate) fn draw_panel(painter: &Painter, rect: Rect, picture: PanelPicture) {
    use PanelPicture as P;
    let look = look(painter);
    match picture {
        P::AxesGlobal => axes(painter, rect, &look, false),
        P::AxesLocal => axes(painter, rect, &look, true),
        P::AxesLast => axes_last(painter, rect, &look),
        P::PivotCenter | P::PivotLocal | P::PivotLast => pivots(painter, rect, &look, picture),
        P::ResizeNormal => resize(painter, rect, &look, false),
        P::ResizeBoth => resize(painter, rect, &look, true),
        P::PlaceCenter => place(painter, rect, &look, 1.0),
        P::PlaceBottom => place(painter, rect, &look, 0.0),
        P::PlaceTop => place(painter, rect, &look, 2.0),
        P::WholeObject => covered(painter, rect, &look, true),
        P::OneFace => covered(painter, rect, &look, false),
        P::Wall | P::Room | P::Joined | P::Everywhere => reached(painter, rect, &look, picture),
        P::PickUp => dropper(painter, rect, &look),
        P::Extend => extend(painter, rect, &look),
        P::Flip => flip(painter, rect, &look),
        P::CloseLoop => close_loop(painter, rect, &look),
    }
}

/// `v` turned `yaw` radians round the up axis.
fn turn(v: Vec3, yaw: f32) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
}

/// The eight corners of a box `half` across each way round `centre`,
/// turned `yaw`, numbered as [`corners`] numbers them.
fn turned_corners(centre: Vec3, half: Vec3, yaw: f32) -> [Vec3; 8] {
    corners(-half, half).map(|c| centre + turn(c, yaw))
}

/// A box round `centre`, turned `yaw` radians, in `color`. Its sides
/// nearly edge-on to the eye are left out: at this size they're slivers,
/// and a sliver's feathered edge spikes out past the picture.
fn turned_box(scene: &mut Scene, centre: Vec3, half: Vec3, yaw: f32, color: Color32) {
    let c = turned_corners(centre, half, yaw);
    let eye = Vec3::new(0.78, 0.8, 1.0).normalize();
    for (face, normal) in [
        ([0, 1, 3, 2], -Vec3::Z),
        ([4, 5, 7, 6], Vec3::Z),
        ([0, 1, 5, 4], -Vec3::Y),
        ([2, 3, 7, 6], Vec3::Y),
        ([0, 2, 6, 4], -Vec3::X),
        ([1, 3, 7, 5], Vec3::X),
    ] {
        if turn(normal, yaw).dot(eye) < 0.2 {
            continue;
        }
        scene.face(face.map(|i| c[i]).to_vec(), centre, color);
    }
}

/// An arrow from `from` along `along`, over the parts.
fn arrow_over(scene: &mut Scene, from: Vec3, along: Vec3, color: Color32) {
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    scene.arrow(vec![from, from + along], Stroke::new(1.5, color));
    scene.layer = layer;
}

/// Global or Local: a part turned a little, with the X (red) and Z (blue)
/// arrows on its top either straight along the world or turned with it.
fn axes(painter: &Painter, rect: Rect, look: &Look, local: bool) {
    let mut scene = metal_scene(look);
    let yaw = -0.5;
    turned_box(
        &mut scene,
        Vec3::new(0.0, 0.7, 0.0),
        Vec3::splat(0.7),
        yaw,
        look.body,
    );
    let top = Vec3::new(0.0, 1.4, 0.0);
    let turned = if local { yaw } else { 0.0 };
    arrow_over(&mut scene, top, turn(Vec3::X * 2.0, turned), AXIS_X);
    arrow_over(&mut scene, top, turn(Vec3::Z * 2.0, turned), AXIS_Z);
    arrow_over(&mut scene, top, Vec3::Y * 1.5, AXIS_Y);
    scene.paint(painter, rect);
}

/// Last: a square part and a turned one tinted in the accent (the last
/// selected); both parts' arrows turned as the accent one is.
fn axes_last(painter: &Painter, rect: Rect, look: &Look) {
    let mut scene = metal_scene(look);
    let yaw = -0.5;
    let half = Vec3::splat(0.55);
    let first = Vec3::new(-1.3, 0.55, -0.4);
    let last = Vec3::new(1.1, 0.55, 0.6);
    turned_box(&mut scene, first, half, 0.0, look.body);
    let tint = crate::theme::mix(look.body, look.accent, 0.55);
    turned_box(&mut scene, last, half, yaw, tint);
    for centre in [first, last] {
        let top = centre + Vec3::Y * 0.55;
        arrow_over(&mut scene, top, turn(Vec3::X * 1.3, yaw), AXIS_X);
        arrow_over(&mut scene, top, turn(Vec3::Z * 1.3, yaw), AXIS_Z);
    }
    scene.paint(painter, rect);
}

/// A ring on the ground's level round `centre`, `radius` across, cut into
/// short lines so the parts hide its back and it crosses their fronts,
/// with an arrowhead at its end.
fn ring(scene: &mut Scene, centre: Vec3, radius: f32, stroke: Stroke) {
    let points = arc(centre, radius, 0.5, 0.5 + std::f32::consts::TAU * 0.86, 28);
    let n = points.len();
    for k in 0..n - 1 {
        let piece = vec![points[k], points[k + 1]];
        if k == n - 2 {
            scene.arrow(piece, stroke);
        } else {
            scene.line(piece, stroke);
        }
    }
}

/// Center, Local or Last: two parts and the rings the Rotate tool turns
/// them on, with the accent's dot where each ring's middle is.
fn pivots(painter: &Painter, rect: Rect, look: &Look, picture: PanelPicture) {
    let mut scene = metal_scene(look);
    let half = Vec3::splat(0.55);
    let left = Vec3::new(-1.15, 0.55, 0.0);
    let right = Vec3::new(1.15, 0.55, 0.0);
    turned_box(&mut scene, left, half, 0.0, look.body);
    let last_tint = crate::theme::mix(look.body, look.accent, 0.55);
    let right_color = if picture == PanelPicture::PivotLast {
        last_tint
    } else {
        look.body
    };
    turned_box(&mut scene, right, half, 0.0, right_color);
    let stroke = Stroke::new(1.4, look.line);
    let middles = match picture {
        PanelPicture::PivotCenter => {
            ring(&mut scene, Vec3::new(0.0, 0.55, 0.0), 2.1, stroke);
            vec![Vec3::new(0.0, 0.55, 0.0)]
        }
        PanelPicture::PivotLocal => {
            ring(&mut scene, left, 0.95, stroke);
            ring(&mut scene, right, 0.95, stroke);
            vec![left, right]
        }
        _ => {
            ring(&mut scene, right, 2.5, stroke);
            vec![right]
        }
    };
    let at = scene.projector(rect);
    let dots: Vec<Pos2> = middles
        .into_iter()
        .map(|m| at(m + Vec3::Y * 0.56))
        .collect();
    scene.paint(painter, rect);
    for dot in dots {
        painter.circle(dot, 1.8, look.accent, look.edge);
    }
}

/// Normal or Both: a part, the dashed outline of the size it's pulled to,
/// and the accent's arrow out of one face, or out of both opposite ones.
fn resize(painter: &Painter, rect: Rect, look: &Look, both: bool) {
    let mut scene = metal_scene(look);
    let half = Vec3::new(0.8, 0.8, 0.8);
    metal(
        &mut scene,
        look,
        -half + Vec3::Y * 0.8,
        half + Vec3::Y * 0.8,
    );
    let reach = 1.0;
    let low = Vec3::new(if both { -0.8 - reach } else { -0.8 }, 0.0, -0.8);
    let high = Vec3::new(0.8 + reach, 1.6, 0.8);
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    box_edges(&mut scene, low, high, Stroke::new(1.0, look.line), true);
    scene.layer = layer;
    let middle = Vec3::new(0.0, 0.8, 0.0);
    arrow_over(
        &mut scene,
        middle + Vec3::X * 0.8,
        Vec3::X * (reach + 0.5),
        look.accent,
    );
    if both {
        arrow_over(
            &mut scene,
            middle - Vec3::X * 0.8,
            -Vec3::X * (reach + 0.5),
            look.accent,
        );
    }
    scene.paint(painter, rect);
}

/// Center, Bottom or Top: a part with a dashed line up its middle and
/// the accent's pivot on it, `height` up from the bottom (0 to 2).
fn place(painter: &Painter, rect: Rect, look: &Look, height: f32) {
    let mut scene = metal_scene(look);
    metal(
        &mut scene,
        look,
        Vec3::new(-1.0, 0.0, -1.0),
        Vec3::new(1.0, 2.0, 1.0),
    );
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    dashes(
        &mut scene,
        Vec3::new(0.0, -0.3, 0.0),
        Vec3::new(0.0, 2.3, 0.0),
        Stroke::new(1.0, look.line),
    );
    scene.layer = layer;
    let at = scene.projector(rect);
    let pivot = at(Vec3::new(0.0, height, 0.0));
    scene.paint(painter, rect);
    super::tools::crosshair(painter, look, pivot, 2.6);
}

/// Whole object or One face: a part with every face it shows in the
/// accent's material, or only its top.
fn covered(painter: &Painter, rect: Rect, look: &Look, whole: bool) {
    let mut scene = metal_scene(look);
    let painted = crate::theme::mix(look.body, look.accent, 0.7);
    if whole {
        tinted(
            &mut scene,
            look,
            Vec3::splat(-1.0),
            Vec3::splat(1.0),
            painted,
        );
    } else {
        metal(
            &mut scene,
            look,
            Vec3::splat(-1.0),
            Vec3::new(1.0, 0.7, 1.0),
        );
        // The top face only: a thin slab of the new material on it.
        tinted(
            &mut scene,
            look,
            Vec3::new(-1.0, 0.7, -1.0),
            Vec3::splat(1.0),
            painted,
        );
    }
    scene.paint(painter, rect);
}

/// The Material dropper's wider reaches (`material_reach.rs`): what a
/// click covers in the accent-tinted metal, the rest plain.
fn reached(painter: &Painter, rect: Rect, look: &Look, picture: PanelPicture) {
    let mut scene = metal_scene(look);
    let painted = crate::theme::mix(look.body, look.accent, 0.7);
    let v = Vec3::new;
    match picture {
        PanelPicture::Wall => {
            metal(&mut scene, look, v(-1.0, -0.8, -1.0), v(-0.7, 0.8, 1.0));
            tinted(
                &mut scene,
                look,
                v(-0.7, -0.8, -1.0),
                v(1.0, 0.8, -0.7),
                painted,
            );
        }
        PanelPicture::Room => {
            metal(&mut scene, look, v(-1.0, -1.0, -1.0), v(1.0, -0.8, 1.0));
            metal(&mut scene, look, v(-1.0, -0.8, -1.0), v(1.0, 0.7, -0.8));
            metal(&mut scene, look, v(-1.0, -0.8, -0.8), v(-0.8, 0.7, 1.0));
            // Thin coats on the walls' room sides.
            tinted(
                &mut scene,
                look,
                v(-0.8, -0.8, -0.8),
                v(1.0, 0.7, -0.7),
                painted,
            );
            tinted(
                &mut scene,
                look,
                v(-0.8, -0.8, -0.7),
                v(-0.7, 0.7, 1.0),
                painted,
            );
        }
        PanelPicture::Joined => {
            tinted(
                &mut scene,
                look,
                v(-1.0, -1.0, -0.5),
                v(-0.1, -0.1, 0.5),
                painted,
            );
            tinted(
                &mut scene,
                look,
                v(-0.1, -1.0, -0.5),
                v(0.8, -0.1, 0.5),
                painted,
            );
            tinted(
                &mut scene,
                look,
                v(-0.1, -0.1, -0.5),
                v(0.8, 0.8, 0.5),
                painted,
            );
            metal(&mut scene, look, v(1.2, -1.0, -0.3), v(1.8, -0.4, 0.3));
        }
        _ => {
            for (x, z) in [(-1.0, -1.0), (0.4, -1.0), (-1.0, 0.4), (0.4, 0.4)] {
                tinted(
                    &mut scene,
                    look,
                    v(x, -1.0, z),
                    v(x + 0.6, -0.3, z + 0.6),
                    painted,
                );
            }
        }
    }
    scene.paint(painter, rect);
}

/// Pick up: an eyedropper, its bulb up right, a drop of the accent at its
/// tip.
fn dropper(painter: &Painter, rect: Rect, look: &Look) {
    let frame = Frame::new(rect);
    let tip = frame.at(0.14, 0.86);
    let collar = frame.at(0.62, 0.38);
    let along = (collar - tip).normalized();
    let across = along.rot90();
    let width = frame.len(0.09);
    // The glass, tapering to the tip.
    let glass = [
        tip + along * frame.len(0.06),
        collar + across * width,
        collar - across * width,
    ];
    painter.add(Shape::convex_polygon(
        vec![
            glass[0] + across * frame.len(0.025),
            glass[1],
            glass[2],
            glass[0] - across * frame.len(0.025),
        ],
        look.body,
        look.edge,
    ));
    // The material drawn up into it.
    painter.add(Shape::convex_polygon(
        vec![
            tip + along * frame.len(0.06) + across * frame.len(0.02),
            tip + along * frame.len(0.3) + across * frame.len(0.05),
            tip + along * frame.len(0.3) - across * frame.len(0.05),
            tip + along * frame.len(0.06) - across * frame.len(0.02),
        ],
        look.accent,
        Stroke::NONE,
    ));
    // The collar and the bulb.
    let collar_wide = width * 1.6;
    painter.add(Shape::convex_polygon(
        vec![
            collar + across * collar_wide,
            collar + across * collar_wide + along * frame.len(0.08),
            collar - across * collar_wide + along * frame.len(0.08),
            collar - across * collar_wide,
        ],
        crate::theme::mix(look.body, Color32::BLACK, 0.35),
        look.edge,
    ));
    let bulb = collar + along * frame.len(0.24);
    painter.circle(bulb, frame.len(0.16), look.body, look.edge);
    painter.circle_filled(
        bulb - across * frame.len(0.05) - along * frame.len(0.04),
        frame.len(0.04),
        WHITE.gamma_multiply(0.7),
    );
    // A drop falling off the tip.
    painter.circle(
        tip + vec2(-frame.len(0.02), frame.len(0.09)),
        frame.len(0.06),
        look.accent,
        look.edge,
    );
}

/// Extend: a part and its copies in the accent following it round a
/// bend, an arrow round them.
fn extend(painter: &Painter, rect: Rect, look: &Look) {
    let mut scene = metal_scene(look);
    let radius = 2.4;
    // Long along the bend, so each copy reads as following it.
    let half = Vec3::new(0.52, 0.4, 0.3);
    let step = 0.46;
    let stroke = Stroke::new(1.4, look.line);
    // Round a middle behind the part: the part in front on the left, the
    // copies carrying on to the right and back, each turned to the bend.
    let place = |k: usize| {
        let t = 2.2 - step * k as f32;
        let at = Vec3::new(t.cos() * radius, 0.4, t.sin() * radius);
        (at, t + std::f32::consts::FRAC_PI_2)
    };
    let (at, yaw) = place(0);
    turned_box(&mut scene, at, half, yaw, look.body);
    // The copies in the accent, and its arrow round the bend outside them.
    let tint = crate::theme::mix(look.body, look.accent, 0.6);
    for k in 1..4 {
        let (at, yaw) = place(k);
        turned_box(&mut scene, at, half, yaw, tint);
    }
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    let round: Vec<Vec3> = (0..=12)
        .map(|k| {
            let t = 2.2 - step * 3.2 * k as f32 / 12.0;
            Vec3::new(t.cos(), 0.0, t.sin()) * (radius + 0.75)
        })
        .collect();
    scene.arrow(round, stroke);
    scene.layer = layer;
    scene.paint(painter, rect);
}

/// Flip: the bend's arc, its arrow turned back the other way across the
/// dashed middle line.
fn flip(painter: &Painter, rect: Rect, look: &Look) {
    let frame = Frame::new(rect);
    let foot = frame.at(0.5, 0.94);
    // The middle line.
    for k in 0..3 {
        let t0 = k as f32 / 3.0 + 0.05;
        let t1 = t0 + 0.2;
        painter.line_segment(
            [
                foot.lerp(frame.at(0.5, 0.04), t0),
                foot.lerp(frame.at(0.5, 0.04), t1),
            ],
            Stroke::new(1.0, look.line.gamma_multiply(0.7)),
        );
    }
    let bend = |side: f32| -> Vec<Pos2> {
        (0..=12)
            .map(|k| {
                let t = k as f32 / 12.0;
                let x = 0.5 + side * 0.42 * (t * std::f32::consts::FRAC_PI_2).sin();
                let y = 0.9 - 0.76 * t;
                frame.at(x - side * 0.42 * t * t * 0.5, y)
            })
            .collect()
    };
    thin(
        painter,
        &bend(-1.0),
        look.line.gamma_multiply(0.55),
        1.4,
        true,
    );
    thin(painter, &bend(1.0), look.accent, 1.7, true);
}

/// Close loop: copies of a part all the way round a ring.
fn close_loop(painter: &Painter, rect: Rect, look: &Look) {
    let mut scene = metal_scene(look);
    let radius = 2.2;
    let half = Vec3::new(0.72, 0.4, 0.3);
    let tint = crate::theme::mix(look.body, look.accent, 0.55);
    for k in 0..8 {
        let t = std::f32::consts::TAU * k as f32 / 8.0;
        let at = Vec3::new(t.cos() * radius, 0.4, t.sin() * radius);
        let color = if k == 2 { tint } else { look.body };
        turned_box(&mut scene, at, half, t + std::f32::consts::FRAC_PI_2, color);
    }
    scene.paint(painter, rect);
}

/// A tool's own ribbon picture, for its panel's heading.
pub(crate) fn draw_tool_heading(painter: &Painter, rect: Rect, tool: crate::gizmo::Tool) {
    if crate::gizmo::Tool::BUILD.contains(&tool) {
        draw_part_tool(painter, rect, tool);
    } else {
        draw_tool(painter, rect, tool);
    }
}

/// The Edit Pivot panel's heading: its ribbon picture.
pub(crate) fn draw_pivot_heading(painter: &Painter, rect: Rect) {
    draw_edit_pivot(painter, rect);
}
