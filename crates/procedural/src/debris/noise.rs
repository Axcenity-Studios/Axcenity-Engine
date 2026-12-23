//! Seeded 3D gradient noise (Perlin's improved scheme, written from the
//! published description), the same on every platform: what roughens a
//! rock's surface, cuts its cracks and lays its strata, and breaks up where
//! moss or snow covers it.

use glam::Vec3;

/// Noise at `p`, roughly -1 to 1, smooth everywhere, a different field for
/// each `seed`. A feature is about one unit across.
pub fn noise(p: Vec3, seed: u64) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let (x, y, z) = (cell.x as i64, cell.y as i64, cell.z as i64);
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v, w) = (fade(f.x), fade(f.y), fade(f.z));
    let g = |dx: i64, dy: i64, dz: i64| {
        let offset = f - Vec3::new(dx as f32, dy as f32, dz as f32);
        gradient(hash(x + dx, y + dy, z + dz, seed)).dot(offset)
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(g(0, 0, 0), g(1, 0, 0), u);
    let x10 = lerp(g(0, 1, 0), g(1, 1, 0), u);
    let x01 = lerp(g(0, 0, 1), g(1, 0, 1), u);
    let x11 = lerp(g(0, 1, 1), g(1, 1, 1), u);
    // Scaled so the field reaches about ±1.
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w) * 1.6
}

/// `octaves` of [`noise`], each twice as fine and half as strong as the
/// one before, roughly -1 to 1.
pub fn fbm(p: Vec3, seed: u64, octaves: u32) -> f32 {
    let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 1.0, 0.0);
    for octave in 0..octaves {
        sum += amplitude * noise(p * frequency, seed.wrapping_add(u64::from(octave) * 0x9E37));
        total += amplitude;
        amplitude *= 0.5;
        frequency *= 2.03;
    }
    if total > 0.0 { sum / total } else { 0.0 }
}

/// One of twelve directions to the edges of a cube, picked by `hash`.
fn gradient(hash: u64) -> Vec3 {
    const DIRECTIONS: [Vec3; 12] = [
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(-1.0, 1.0, 0.0),
        Vec3::new(1.0, -1.0, 0.0),
        Vec3::new(-1.0, -1.0, 0.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::new(-1.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, -1.0),
        Vec3::new(-1.0, 0.0, -1.0),
        Vec3::new(0.0, 1.0, 1.0),
        Vec3::new(0.0, -1.0, 1.0),
        Vec3::new(0.0, 1.0, -1.0),
        Vec3::new(0.0, -1.0, -1.0),
    ];
    DIRECTIONS[(hash % 12) as usize]
}

/// SplitMix64 of a lattice corner and the seed.
fn hash(x: i64, y: i64, z: i64, seed: u64) -> u64 {
    let mut h = seed ^ 0x2545_F491_4F6C_DD1D;
    for k in [x, y, z] {
        h = mix(h ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    }
    h
}

pub(super) fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_bounded_and_seeded() {
        let mut most: f32 = 0.0;
        for i in 0..2000 {
            let p = Vec3::new(
                i as f32 * 0.173,
                (i % 37) as f32 * 0.31,
                (i % 11) as f32 * 0.7,
            );
            let n = noise(p, 7);
            most = most.max(n.abs());
            // Smooth: a tiny step changes it a tiny amount.
            assert!((noise(p + Vec3::splat(1e-3), 7) - n).abs() < 0.02);
        }
        assert!(most > 0.5 && most < 1.6, "{most}");
        let p = Vec3::new(0.4, 1.3, 2.2);
        assert_ne!(noise(p, 1), noise(p, 2));
        assert_eq!(noise(p, 1), noise(p, 1));
        // Zero on lattice corners, as gradient noise is.
        assert_eq!(noise(Vec3::new(3.0, -2.0, 5.0), 9), 0.0);
    }
}
