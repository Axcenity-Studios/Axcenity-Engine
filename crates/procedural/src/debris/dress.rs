//! Dressing a scanned rock or log for an environment: its own maps, with
//! the environment's cover (moss, snow, sand, ash) baked over them where
//! it would settle, in the scan's own texture layout. The scan keeps its
//! shape and photographed surface; only the cover is ours, so one scan
//! serves every environment.

use glam::{Vec2, Vec3};

use super::bake::{
    Baked, Look1, Photo, Picture, cover_top, encode_color, moss_at, to_linear, triplanar,
};
use super::looks::MapSet;
use super::recipe::Environment;
use super::rock::smoothstep;

/// A scanned model's surface, in units (1 unit = 0.35 m): the corners'
/// places, normals and texture places (0 to 1, down the texture), and its
/// triangles.
#[derive(Clone, Copy, Debug)]
pub struct ScanSurface<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub indices: &'a [u32],
}

/// A scan's own maps: colour (sRGB), OpenGL normal and ORM (occlusion,
/// roughness, metalness), all one size.
#[derive(Clone, Copy, Debug)]
pub struct ScanMaps<'a> {
    pub color: &'a Picture,
    pub normal: &'a Picture,
    pub orm: &'a Picture,
}

/// How a scan is dressed: for `environment`, with `cover` of its cover (0.5
/// the environment's own amount) and `seed` for where the patches fall.
#[derive(Clone, Copy, Debug)]
pub struct Dressing {
    pub environment: Environment,
    pub cover: f32,
    pub seed: u64,
    /// A log or stump rather than a rock: graded as weathered wood, its
    /// broken ends lighter.
    pub wood: bool,
}

/// One texel of the scan's texture: where on the surface it shows.
#[derive(Clone, Copy, Default)]
struct Texel {
    position: Vec3,
    normal: Vec3,
    tangent: Vec3,
    bitangent: Vec3,
    filled: bool,
}

/// `maps` with `dressing`'s cover baked over them, for `surface`.
/// `photo` hands out the cover's photographs, as for [`super::bake`].
pub fn dress(
    surface: &ScanSurface,
    maps: &ScanMaps,
    dressing: &Dressing,
    photo: &(dyn Fn(MapSet) -> Option<Photo> + Sync),
) -> Baked {
    let (width, height) = (maps.color.width, maps.color.height);
    let texels = rasterize(surface, width, height);
    let look = dressing.environment.look();
    let cover_photo = look.cover.maps.and_then(photo);
    let scale = size_of(surface);
    let count = (width * height) as usize;
    let mut out = Baked {
        width,
        height,
        color: maps.color.pixels.clone(),
        normal: resized(maps.normal, width, height),
        orm: resized(maps.orm, width, height),
    };
    let tint = Vec3::from(look.cover.tint);
    let ends = dressing.wood.then(|| long_axis(surface));
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 16);
    let rows = (height as usize).div_ceil(threads) * width as usize;
    std::thread::scope(|scope| {
        let chunks = out
            .color
            .chunks_mut(rows)
            .zip(out.normal.chunks_mut(rows))
            .zip(out.orm.chunks_mut(rows))
            .enumerate();
        for (chunk, ((color, normal), orm)) in chunks {
            let texels = &texels;
            let look = &look;
            let cover_photo = cover_photo.as_ref();
            scope.spawn(move || {
                for k in 0..color.len() {
                    let index = chunk * rows + k;
                    if index >= count {
                        break;
                    }
                    let texel = texels[index];
                    if !texel.filled {
                        // Between the islands too, so far copies don't bleed.
                        let c = Vec3::from(color[k].map(|v| to_linear(v as f32 / 255.0)));
                        color[k] = encode_color(grade(c, dressing.environment, dressing.wood));
                        continue;
                    }
                    let decode = |c: [u8; 3]| Vec3::from(c.map(|v| v as f32 / 255.0));
                    let base_color = decode(color[k]).to_array().map(to_linear);
                    let base_color = Vec3::from(base_color);
                    let tn = decode(normal[k]) * 2.0 - Vec3::ONE;
                    let world =
                        (texel.tangent * tn.x + texel.bitangent * tn.y + texel.normal * tn.z)
                            .normalize_or(texel.normal);
                    let [ao, rough, _] = orm[k].map(|v| v as f32 / 255.0);
                    // The scan's own shading kept in its colour, so cracks
                    // and the undersides of ledges stay dark in sunlight.
                    let base_color =
                        grade(base_color, dressing.environment, dressing.wood) * (0.7 + 0.3 * ao);
                    // A log's broken or sawn ends: the dry, light tan wood
                    // inside, its grain still showing.
                    let base_color = match ends {
                        Some((middle, axis, half)) => {
                            let facing = smoothstep(0.55, 0.8, texel.normal.dot(axis).abs());
                            let out = smoothstep(
                                0.6,
                                0.85,
                                (texel.position - middle).dot(axis).abs() / half,
                            );
                            let w = facing * out;
                            let grain = (0.5 + 2.0 * base_color.dot(Vec3::new(0.3, 0.59, 0.11)))
                                .clamp(0.5, 1.4);
                            base_color.lerp(Vec3::new(0.34, 0.23, 0.12) * grain, w * 0.75)
                        }
                        None => base_color,
                    };
                    let Some((w, cover)) = cover_at(
                        look,
                        cover_photo,
                        dressing,
                        scale,
                        texel.position,
                        texel.normal,
                        world.y,
                        ao,
                        base_color,
                    ) else {
                        color[k] = encode_color(base_color);
                        continue;
                    };
                    let mixed = base_color.lerp(cover.color * tint * (0.6 + 0.4 * ao), w);
                    color[k] = encode_color(mixed);
                    // Over the cover, its own surface instead of the
                    // scan's bumps.
                    let on_cover = (texel.normal + cover.lean).normalize_or(texel.normal);
                    let n = world.lerp(on_cover, w).normalize_or(world);
                    let tangent_space = Vec3::new(
                        n.dot(texel.tangent),
                        n.dot(texel.bitangent),
                        n.dot(texel.normal),
                    )
                    .normalize_or(Vec3::Z);
                    normal[k] = ((tangent_space * 0.5 + Vec3::splat(0.5)) * 255.0)
                        .round()
                        .to_array()
                        .map(|c| c.clamp(0.0, 255.0) as u8);
                    let ao = ao + (ao.max(cover.occlusion) - ao) * w;
                    let rough = rough + (cover.roughness - rough) * w;
                    orm[k] = [ao, rough, 0.0].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8);
                }
            });
        }
    });
    out
}

/// How much of the cover lies at a surface point, 0 to 1, and the cover's
/// own look there: `up` is how far the (bumped) surface faces up, `ao`
/// the scan's occlusion and `base_color` its graded stone or wood. None
/// where there's none.
#[allow(clippy::too_many_arguments)]
fn cover_at(
    look: &super::looks::Look,
    cover_photo: Option<&Photo>,
    dressing: &Dressing,
    scale: f32,
    position: Vec3,
    normal: Vec3,
    up: f32,
    ao: f32,
    base_color: Vec3,
) -> Option<(f32, Look1)> {
    let w = cover_top(
        &look.cover,
        dressing.cover,
        position,
        up,
        ao,
        dressing.seed,
        scale,
    );
    if w <= 0.0 {
        return None;
    }
    let cover: Look1 = if look.cover.maps == Some(MapSet::Moss) {
        moss_at(position, dressing.seed)
    } else if let Some(cover) = cover_photo {
        triplanar(cover, position, normal, cover.tile)
    } else {
        Look1 {
            color: Vec3::splat(1.0),
            lean: Vec3::ZERO,
            height: 0.5,
            roughness: 0.95,
            occlusion: 1.0,
        }
    };
    // The cover fills the scan's low places first: its darker, more
    // shaded texels.
    let low = 1.0 - (base_color.dot(Vec3::new(0.3, 0.59, 0.11)) * 2.5).min(1.0);
    let soft = look.cover.softness;
    let edge = 0.06 + 0.5 * soft;
    let b = (w * 2.0 - 1.0) + (cover.height - (1.0 - low)) * (1.0 - soft * 0.7) * 0.6;
    let w = smoothstep(-edge, edge, b);
    (w > 0.0).then_some((w, cover))
}

/// The scan's corners moved out where moss lies thick, as cushions that
/// thin to nothing at the moss's edge, and their normals turned to match:
/// (positions, normals), one for each of `surface`'s corners. Other covers,
/// and scans with no moss, come back as they are. `maps` gives the scan's
/// colour and occlusion under each corner.
pub fn mossed_scan(
    surface: &ScanSurface,
    maps: &ScanMaps,
    dressing: &Dressing,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let positions = surface.positions.to_vec();
    let normals = surface.normals.to_vec();
    let look = dressing.environment.look();
    if look.cover.maps != Some(MapSet::Moss) || dressing.cover <= 0.0 {
        return (positions, normals);
    }
    let scale = size_of(surface);
    // Up to about 5 cm on a big boulder, 2 cm on a small stone.
    let thick = (scale * 0.03).clamp(0.05, 0.15) * (dressing.cover * 2.0).min(1.0);
    let at = |picture: &Picture, uv: [f32; 2]| {
        let x = ((uv[0].rem_euclid(1.0) * picture.width as f32) as u32).min(picture.width - 1);
        let y = ((uv[1].rem_euclid(1.0) * picture.height as f32) as u32).min(picture.height - 1);
        Vec3::from(picture.pixels[(y * picture.width + x) as usize].map(|v| v as f32 / 255.0))
    };
    // Corners split along texture seams share one place: work each place
    // out once so the seams stay closed.
    let key = |p: [f32; 3]| p.map(|c| (c * 4096.0).round() as i32);
    let mut places: std::collections::HashMap<[i32; 3], usize> = std::collections::HashMap::new();
    let mut corner_place = Vec::with_capacity(positions.len());
    let mut lift: Vec<f32> = Vec::new();
    let mut place_normal: Vec<Vec3> = Vec::new();
    for (i, p) in positions.iter().enumerate() {
        let next = places.len();
        let slot = *places.entry(key(*p)).or_insert(next);
        if slot == next {
            lift.push(f32::MIN);
            place_normal.push(Vec3::ZERO);
        }
        place_normal[slot] += Vec3::from(normals[i]);
        corner_place.push(slot);
    }
    for (i, p) in positions.iter().enumerate() {
        let slot = corner_place[i];
        let n = place_normal[slot].normalize_or(Vec3::Y);
        let p = Vec3::from(*p);
        let ao = at(maps.orm, surface.uvs[i]).x;
        let base = at(maps.color, surface.uvs[i]).to_array().map(to_linear);
        let base = grade(Vec3::from(base), dressing.environment, dressing.wood) * (0.7 + 0.3 * ao);
        let share =
            cover_at(&look, None, dressing, scale, p, n, n.y, ao, base).map_or(0.0, |(w, _)| w);
        // Broad cushions with smaller clumps on them (the moss colour's
        // own cushions, so the bumps and the colour agree).
        let cushion = 0.5 + 0.5 * super::noise::fbm(p * 2.5, dressing.seed ^ 0x3055, 2);
        let clump = moss_at(p, dressing.seed).height;
        let up = thick * smoothstep(0.3, 0.9, share) * (0.35 + 0.4 * cushion + 0.25 * clump);
        lift[slot] = lift[slot].max(up);
    }
    let moved: Vec<Vec3> = positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let slot = corner_place[i];
            Vec3::from(*p) + place_normal[slot].normalize_or(Vec3::Y) * lift[slot].max(0.0)
        })
        .collect();
    // Normals from the faces, before and after, so each corner keeps the
    // scan's own normal and only turns by what the moss changed.
    let face_normals = |points: &dyn Fn(usize) -> Vec3| {
        let mut sum = vec![Vec3::ZERO; places.len()];
        for tri in surface.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
            let n = (points(b) - points(a)).cross(points(c) - points(a));
            for i in [a, b, c] {
                sum[corner_place[i]] += n;
            }
        }
        sum
    };
    let before = face_normals(&|i| Vec3::from(positions[i]));
    let after = face_normals(&|i| moved[i]);
    let normals = normals
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let slot = corner_place[i];
            let turn = after[slot].normalize_or(Vec3::Y) - before[slot].normalize_or(Vec3::Y);
            (Vec3::from(*n) + turn)
                .normalize_or(Vec3::from(*n))
                .to_array()
        })
        .collect();
    (moved.iter().map(|p| p.to_array()).collect(), normals)
}

/// A scan's stone or wood graded toward `environment`: a damp forest's
/// greyer and cooler, volcanic darker; desert left warm.
fn grade(color: Vec3, environment: Environment, wood: bool) -> Vec3 {
    if wood {
        // Dead wood weathers warm grey-brown, a little paler than fresh.
        let (keep, light) = match environment {
            Environment::Volcanic => (0.4, 0.5),
            Environment::Desert | Environment::Riverbed => (0.6, 1.25),
            _ => (0.7, 1.2),
        };
        let grey = Vec3::splat(color.dot(Vec3::new(0.3, 0.59, 0.11)));
        return grey.lerp(color, keep) * Vec3::new(1.05, 1.0, 0.92) * light;
    }
    let (keep, tint, light) = match environment {
        Environment::Desert => (1.0, Vec3::ONE, 1.0),
        Environment::Riverbed => (0.7, Vec3::new(0.98, 1.0, 1.02), 1.05),
        Environment::Volcanic => (0.35, Vec3::new(0.95, 0.97, 1.0), 0.45),
        Environment::Snow => (0.5, Vec3::new(0.94, 1.0, 1.08), 1.0),
        // Forest stone: a light, slightly warm grey.
        Environment::Forest | Environment::Mountain => (0.35, Vec3::new(1.02, 1.0, 0.96), 1.25),
    };
    let grey = Vec3::splat(color.dot(Vec3::new(0.3, 0.59, 0.11)));
    grey.lerp(color, keep) * tint * light
}

/// A scan's middle, the way it's longest (unit length) and its half length
/// that way: the main axis of its corners' spread.
fn long_axis(surface: &ScanSurface) -> (Vec3, Vec3, f32) {
    let count = surface.positions.len().max(1) as f32;
    let middle = surface
        .positions
        .iter()
        .map(|p| Vec3::from(*p))
        .sum::<Vec3>()
        / count;
    let spread = surface.positions.iter().fold(glam::Mat3::ZERO, |m, p| {
        let d = Vec3::from(*p) - middle;
        m + glam::Mat3::from_cols(d * d.x, d * d.y, d * d.z)
    });
    // Power iteration: the spread's strongest direction.
    let mut axis = Vec3::new(1.0, 0.1, 0.1).normalize();
    for _ in 0..32 {
        axis = (spread * axis).normalize_or(Vec3::X);
    }
    let half = surface
        .positions
        .iter()
        .map(|p| (Vec3::from(*p) - middle).dot(axis).abs())
        .fold(1e-3, f32::max);
    (middle, axis, half)
}

/// The scan's longest side, in units.
fn size_of(surface: &ScanSurface) -> f32 {
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    for p in surface.positions {
        low = low.min(Vec3::from(*p));
        high = high.max(Vec3::from(*p));
    }
    (high - low).max_element().max(1e-3)
}

/// `picture` at `width` by `height` (nearest), so every map lines up.
fn resized(picture: &Picture, width: u32, height: u32) -> Vec<[u8; 3]> {
    if picture.width == width && picture.height == height {
        return picture.pixels.clone();
    }
    let mut out = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let sy = (y * picture.height / height).min(picture.height - 1);
        for x in 0..width {
            let sx = (x * picture.width / width).min(picture.width - 1);
            out.push(picture.pixels[(sy * picture.width + sx) as usize]);
        }
    }
    out
}

/// Which surface point each texel shows: every triangle drawn into the
/// texture by its texture places, with its tangent frame (as a renderer
/// works it out from the texture places).
fn rasterize(surface: &ScanSurface, width: u32, height: u32) -> Vec<Texel> {
    let mut texels = vec![Texel::default(); (width * height) as usize];
    let (w, h) = (width as f32, height as f32);
    for tri in surface.indices.chunks_exact(3) {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
        let p = [a, b, c].map(|i| Vec3::from(surface.positions[i]));
        let n = [a, b, c].map(|i| Vec3::from(surface.normals[i]));
        let t = [a, b, c].map(|i| Vec2::from(surface.uvs[i]));
        let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
        let (d1, d2) = (t[1] - t[0], t[2] - t[0]);
        let area = d1.x * d2.y - d2.x * d1.y;
        if area.abs() < 1e-12 {
            continue;
        }
        let r = 1.0 / area;
        // Along the texture's u, and down its v.
        let along_u = (e1 * d2.y - e2 * d1.y) * r;
        let along_v = (e2 * d1.x - e1 * d2.x) * r;
        let s = t.map(|uv| Vec2::new(uv.x * w, uv.y * h));
        let (x0, x1) = (
            s.iter()
                .map(|q| q.x)
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32,
            (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil() as u32).min(width - 1),
        );
        let (y0, y1) = (
            s.iter()
                .map(|q| q.y)
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32,
            (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil() as u32).min(height - 1),
        );
        let d = (s[1].y - s[2].y) * (s[0].x - s[2].x) + (s[2].x - s[1].x) * (s[0].y - s[2].y);
        if d.abs() < 1e-12 {
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let b0 =
                    ((s[1].y - s[2].y) * (q.x - s[2].x) + (s[2].x - s[1].x) * (q.y - s[2].y)) / d;
                let b1 =
                    ((s[2].y - s[0].y) * (q.x - s[2].x) + (s[0].x - s[2].x) * (q.y - s[2].y)) / d;
                let b2 = 1.0 - b0 - b1;
                // A little past each edge, so seams have no gaps.
                if b0 < -0.02 || b1 < -0.02 || b2 < -0.02 {
                    continue;
                }
                let index = (y * width + x) as usize;
                let inside = b0 >= 0.0 && b1 >= 0.0 && b2 >= 0.0;
                if texels[index].filled && !inside {
                    continue;
                }
                let normal = (n[0] * b0 + n[1] * b1 + n[2] * b2).normalize_or(Vec3::Y);
                let tangent = along_u
                    .reject_from_normalized(normal)
                    .normalize_or(normal.any_orthonormal_vector());
                // OpenGL maps: green up the texture, against v.
                let mut bitangent = normal.cross(tangent);
                if bitangent.dot(-along_v) < 0.0 {
                    bitangent = -bitangent;
                }
                texels[index] = Texel {
                    position: p[0] * b0 + p[1] * b1 + p[2] * b2,
                    normal,
                    tangent,
                    bitangent,
                    filled: true,
                };
            }
        }
    }
    texels
}

/// Bracket fungi and mushrooms for a scanned log or stump (`stump`: shelves
/// stack up its sides), as their own small piece: the mesh, in the
/// scan's units, and its maps. None where `environment` grows none or
/// `amount` (0.5 its own) is 0.
pub fn fungi_for_scan(
    surface: &ScanSurface,
    environment: Environment,
    amount: f32,
    seed: u64,
    stump: bool,
) -> Option<(super::DebrisMesh, Baked)> {
    let amount = environment.look().fungi * amount * 2.0;
    let points: Vec<(Vec3, Vec3)> = surface
        .positions
        .iter()
        .zip(surface.normals)
        .map(|(p, n)| (Vec3::from(*p), Vec3::from(*n)))
        .collect();
    let fungi = super::fungi::grow_on(&points, amount, seed, stump);
    if fungi.is_empty() {
        return None;
    }
    Some(super::fungi::piece(&fungi))
}
