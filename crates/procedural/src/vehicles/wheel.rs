//! A road wheel: the tyre (its sidewalls bulging out from the rim, its
//! tread squared off with shoulders, four grooves round it and a sipe
//! between each block), the alloy rim (its barrel, a lip and ten spokes in
//! five pairs curving in to the hub), the lug nuts and the brake disc
//! seen between the spokes. Built on its own axle along X, its outer face
//! toward +X, its middle at the origin.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shell::push;
use super::{Look, Mesh};

/// A shape turned round the X axis: `outline` is (x, radius) points in
/// order, `sides` round, each corner's radius changed by `bump(x, r,
/// angle)` (a tyre's tread blocks). Normals follow the outline, broken
/// into hard edges where it turns sharply. Faces out when the outline
/// runs with the solid on its right going round anticlockwise seen from
/// +X... in practice: from the inner face, out round the tread, to the
/// outer face.
pub fn revolve(outline: &[DVec2], sides: usize, bump: impl Fn(f64, f64, f64) -> f64) -> Body {
    let mut body = Body::default();
    let n = outline.len();
    if n < 2 {
        return body;
    }
    // Split the outline into smooth runs at sharp turns.
    let dir = |k: usize| (outline[k + 1] - outline[k]).normalize_or_zero();
    let mut runs: Vec<Vec<(DVec2, DVec2)>> = Vec::new();
    let mut run: Vec<(DVec2, DVec2)> = Vec::new();
    for (k, &point) in outline.iter().enumerate().take(n) {
        let before = (k > 0).then(|| dir(k - 1));
        let after = (k + 1 < n).then(|| dir(k));
        let normal_of = |d: DVec2| DVec2::new(-d.y, d.x);
        match (before, after) {
            (Some(b), Some(a)) if b.dot(a) < 0.7 => {
                run.push((point, normal_of(b)));
                runs.push(std::mem::take(&mut run));
                run.push((point, normal_of(a)));
            }
            (Some(b), Some(a)) => run.push((point, normal_of((a + b).normalize_or_zero()))),
            (Some(b), None) => run.push((point, normal_of(b))),
            (None, Some(a)) => run.push((point, normal_of(a))),
            (None, None) => {}
        }
    }
    runs.push(run);
    for run in runs {
        let base = body.positions.len() as u32;
        for s in 0..=sides {
            let angle = s as f64 / sides as f64 * std::f64::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            for &(p, nrm) in &run {
                let r = (p.y + bump(p.x, p.y, angle)).max(0.0);
                let at = DVec3::new(p.x, r * cos, r * sin);
                let normal = DVec3::new(nrm.x, nrm.y * cos, nrm.y * sin);
                push(
                    &mut body,
                    at,
                    normal,
                    [p.x * 4.0, angle / std::f64::consts::TAU],
                );
            }
        }
        let m = run.len() as u32;
        for s in 0..sides as u32 {
            for k in 0..m - 1 {
                let a = base + s * m + k;
                let b = a + 1;
                let c = a + m + 1;
                let d = a + m;
                body.indices.extend([a, c, b, a, d, c]);
            }
        }
    }
    body
}

/// A box swept along `points`, `width` across (square to `up` and the
/// way it runs) and `depth` along `up`, its ends capped: a spoke.
pub fn beam(points: &[DVec3], width: &dyn Fn(f64) -> f64, depth: f64, up: DVec3) -> Body {
    let mut body = Body::default();
    let n = points.len();
    if n < 2 {
        return body;
    }
    let frames: Vec<(DVec3, DVec3, DVec3)> = (0..n)
        .map(|k| {
            let t = if k + 1 < n {
                points[k + 1] - points[k]
            } else {
                points[k] - points[k - 1]
            }
            .normalize_or_zero();
            let side = t.cross(up).normalize_or_zero();
            let u = side.cross(t).normalize_or_zero();
            (t, side, u)
        })
        .collect();
    // Four faces, each its own strip so its edges stay crisp.
    let corner = |k: usize, sx: f64, sy: f64| {
        let (_, side, u) = frames[k];
        let w = width(k as f64 / (n - 1) as f64) / 2.0;
        points[k] + side * (sx * w) + u * (sy * depth / 2.0)
    };
    let faces = [
        ((1.0, 1.0), (-1.0, 1.0)),
        ((-1.0, 1.0), (-1.0, -1.0)),
        ((-1.0, -1.0), (1.0, -1.0)),
        ((1.0, -1.0), (1.0, 1.0)),
    ];
    for ((ax, ay), (bx, by)) in faces {
        let base = body.positions.len() as u32;
        for (k, &(_, side, u)) in frames.iter().enumerate().take(n) {
            let (p, q) = (corner(k, ax, ay), corner(k, bx, by));
            let normal = (side * (ax + bx) + u * (ay + by)).normalize_or_zero();
            push(&mut body, p, normal, [0.0, k as f64]);
            push(&mut body, q, normal, [1.0, k as f64]);
        }
        for k in 0..n as u32 - 1 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            body.indices.extend([a, d, c, a, c, b]);
        }
    }
    for (k, t) in [(0usize, -1.0f64), (n - 1, 1.0)] {
        let (dir, _, _) = frames[k];
        let base = body.positions.len() as u32;
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            push(&mut body, corner(k, sx, sy), dir * t, [sx, sy]);
        }
        if t > 0.0 {
            body.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            body.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    body
}

/// A wheel of tyre radius `radius` and width `width` on a rim of radius
/// `rim` (all metres).
pub fn wheel(radius: f64, width: f64, rim: f64) -> Mesh {
    let mut mesh = Mesh::default();
    let v = DVec2::new;
    let half = width / 2.0;
    mesh.add(Look::Tyre, tyre(radius, width, rim));
    // The rim's barrel (seen inside the spokes) and its outer lip.
    let lip = half - 0.004;
    let barrel = [
        v(lip + 0.004, rim + 0.012),
        v(lip + 0.006, rim - 0.004),
        v(lip - 0.004, rim - 0.016),
        v(lip - 0.03, rim - 0.022),
        v(-half + 0.03, rim - 0.024),
        v(-half + 0.004, rim - 0.01),
        v(-half + 0.006, rim + 0.008),
    ];
    mesh.add(Look::Alloy, revolve(&barrel, 96, |_, _, _| 0.0));
    // The hub: a dished centre with the cap.
    let face = lip - 0.045;
    let hub = [
        v(face - 0.03, 0.0),
        v(face - 0.03, 0.06),
        v(face - 0.012, 0.075),
        v(face, 0.072),
        v(face + 0.006, 0.05),
        v(face + 0.008, 0.032),
        v(face + 0.004, 0.0),
    ];
    mesh.add(Look::Alloy, revolve(&hub, 48, |_, _, _| 0.0));
    // Ten spokes in five pairs, curving out from the hub to the lip.
    let mut spokes = Body::default();
    for pair in 0..5 {
        for side in [-1.0, 1.0] {
            let angle = pair as f64 / 5.0 * std::f64::consts::TAU + side * 0.2;
            let (sin, cos) = angle.sin_cos();
            let out = DVec3::new(0.0, cos, sin);
            let across = DVec3::new(0.0, -sin, cos);
            let points: Vec<DVec3> = (0..=8)
                .map(|k| {
                    let t = k as f64 / 8.0;
                    let r = 0.062 + (rim - 0.075) * t;
                    // The spoke's face dishes in toward the hub.
                    let x = face + 0.002 + (lip - 0.012 - face) * t.powf(0.7);
                    // The pair splays apart toward the rim.
                    let splay = side * 0.012 * t * t;
                    DVec3::new(x, 0.0, 0.0) + out * r + across * splay
                })
                .collect();
            crate::street_kit::shapes::add(
                &mut spokes,
                beam(&points, &|t| 0.052 - 0.02 * t, 0.03, DVec3::X),
            );
        }
    }
    mesh.add(Look::Alloy, spokes);
    // Five lug nuts.
    for k in 0..5 {
        let angle = (k as f64 + 0.5) / 5.0 * std::f64::consts::TAU;
        let at = DVec3::new(face + 0.006, 0.05 * angle.cos(), 0.05 * angle.sin());
        let nut = [
            v(0.0, 0.0),
            v(0.0, 0.0095),
            v(0.012, 0.0095),
            v(0.016, 0.006),
            v(0.017, 0.0),
        ];
        let mut body = revolve(&nut, 6, |_, _, _| 0.0);
        for p in &mut body.positions {
            *p = [p[0] + at.x as f32, p[1] + at.y as f32, p[2] + at.z as f32];
        }
        mesh.add(Look::Chrome, body);
    }
    // The brake disc behind.
    let disc = [
        v(-0.05, 0.08),
        v(-0.05, rim - 0.055),
        v(-0.02, rim - 0.055),
        v(-0.02, 0.08),
    ];
    mesh.add(Look::BrakeDisc, revolve(&disc, 64, |_, _, _| 0.0));
    mesh
}

/// A tyre `radius` round and `width` wide on a rim `rim` round: its
/// sidewalls bulging a little and its tread grooved, sipes across the
/// shoulders.
fn tyre(radius: f64, width: f64, rim: f64) -> Body {
    let v = DVec2::new;
    let half = width / 2.0;
    // The tyre, from the inner bead round the tread to the outer bead.
    let sidewall = radius - rim;
    let bulge = half + 0.012;
    let mut tyre = vec![
        v(-half + 0.012, rim + 0.004),
        v(-half - 0.002, rim + 0.012),
        v(-bulge, rim + sidewall * 0.35),
        v(-bulge + 0.002, rim + sidewall * 0.62),
        v(-half + 0.004, rim + sidewall * 0.86),
        v(-half + 0.016, radius - 0.008),
        v(-half + 0.03, radius - 0.001),
    ];
    // Across the tread, with four grooves.
    let grooves = [-0.068, -0.024, 0.024, 0.068].map(|g| g * width / 0.235);
    let tread_from = -half + 0.03;
    let mut x = tread_from;
    for g in grooves {
        tyre.push(v(g - 0.006, radius));
        tyre.push(v(g - 0.005, radius - 0.008));
        tyre.push(v(g + 0.005, radius - 0.008));
        tyre.push(v(g + 0.006, radius));
        x = g + 0.006;
    }
    let _ = x;
    for p in tyre.clone().iter().take(7).rev() {
        tyre.push(v(-p.x, p.y));
    }
    let blocks = 72.0;
    revolve(&tyre, 216, |x, r, angle| {
        // Sipes across the shoulders, between the tread blocks.
        if r > radius - 0.004 && x.abs() > grooves[3] - 0.002 && x.abs() < half - 0.01 {
            let phase = (angle * blocks / std::f64::consts::TAU + x * 6.0).fract();
            if phase < 0.12 {
                return -0.006;
            }
        }
        0.0
    })
}

/// A truck or bus wheel: the tyre on a deep steel rim, its disc set well
/// in behind the lip with ten hand holes round it, ten wheel nuts on the
/// disc and the hub standing out through it to a domed cap.
pub fn truck_wheel(radius: f64, width: f64, rim: f64) -> Mesh {
    let mut mesh = Mesh::default();
    let v = DVec2::new;
    let half = width / 2.0;
    mesh.add(Look::Tyre, tyre(radius, width, rim));
    // The rim: its outer lip, the barrel's inside sloping deep in to the
    // disc, and the inner lip.
    let lip = half - 0.004;
    let disc = lip - 0.11;
    let rim_body = [
        v(lip + 0.004, rim + 0.014),
        v(lip + 0.008, rim - 0.002),
        v(lip - 0.004, rim - 0.012),
        v(lip - 0.03, rim - 0.02),
        v(disc + 0.012, rim - 0.04),
        v(disc, rim - 0.05),
        // Down the disc's face to the hub.
        v(disc, 0.215),
        v(disc + 0.004, 0.2),
        v(disc + 0.004, 0.16),
        v(disc - 0.004, 0.15),
    ];
    mesh.add(Look::WheelSteel, revolve(&rim_body, 96, |_, _, _| 0.0));
    // The barrel's back, so no gap shows past the disc.
    let back = [
        v(disc - 0.004, 0.15),
        v(disc - 0.01, rim - 0.05),
        v(-half + 0.03, rim - 0.024),
        v(-half + 0.004, rim - 0.01),
        v(-half + 0.006, rim + 0.008),
    ];
    mesh.add(Look::WheelSteel, revolve(&back, 96, |_, _, _| 0.0));
    // Ten hand holes between the nuts and the barrel: dark ovals on the disc.
    let mut holes = Body::default();
    for k in 0..10 {
        let angle = (k as f64 + 0.5) / 10.0 * std::f64::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        let out = DVec3::new(0.0, cos, sin);
        let across = DVec3::new(0.0, -sin, cos);
        crate::street_kit::shapes::add(
            &mut holes,
            super::trim::blob(
                DVec3::new(disc + 0.0015, 0.0, 0.0) + out * 0.232,
                [out, across, DVec3::X],
                [0.026, 0.036, 0.001],
                2.2,
                16,
            ),
        );
    }
    mesh.add(Look::Tyre, holes);
    // The hub: a drum standing out through the disc to a domed cap.
    let hub = [
        v(disc - 0.004, 0.13),
        v(disc + 0.05, 0.13),
        v(disc + 0.058, 0.122),
        v(disc + 0.062, 0.09),
        v(disc + 0.075, 0.084),
        v(disc + 0.095, 0.06),
        v(disc + 0.104, 0.03),
        v(disc + 0.106, 0.0),
    ];
    mesh.add(Look::WheelSteel, revolve(&hub, 48, |_, _, _| 0.0));
    // Ten nuts on the disc round the hub.
    for k in 0..10 {
        let angle = k as f64 / 10.0 * std::f64::consts::TAU;
        let at = DVec3::new(disc + 0.004, 0.143 * angle.cos(), 0.143 * angle.sin());
        let nut = [
            v(0.0, 0.0),
            v(0.0, 0.016),
            v(0.022, 0.016),
            v(0.028, 0.01),
            v(0.03, 0.0),
        ];
        let mut body = revolve(&nut, 6, |_, _, _| 0.0);
        for p in &mut body.positions {
            *p = [p[0] + at.x as f32, p[1] + at.y as f32, p[2] + at.z as f32];
        }
        mesh.add(Look::Chrome, body);
    }
    mesh
}

/// `body` turned inside out (its triangles wound the other way and its
/// normals reversed), for an outline drawn the other way round.
pub fn flip(body: &mut Body) {
    for t in body.indices.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    for n in &mut body.normals {
        *n = n.map(|c| -c);
    }
}
