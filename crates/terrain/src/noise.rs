//! Seeded 2D gradient noise and the fractal sums built from it.
//!
//! Hand-written rather than a crate so the numbers never change under us:
//! saved terrains are made again from their seed (see `generate.rs`).

/// A 64-bit mix (SplitMix64's finalizer): every input bit changes about
/// half the output bits, so nearby inputs give unrelated outputs.
pub fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A small, fast random number generator (SplitMix64), the same sequence
/// for the same seed on every machine.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.0)
    }

    /// From 0 up to (not including) 1.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The 16 directions around the circle a [`Noise`] gradient points in:
/// `(cos, sin)` of `n × τ/16`, as exact bits (engineering audit EA05-18).
/// They were worked out with `f32::cos` and `sin`, whose last bit depends
/// on the platform's maths library, so a Windows server and a Linux player
/// could put a plant on a rule's threshold on one side only. These are
/// the bits glibc gave, which every terrain and foliage made so far used
/// on Linux, so nothing generated there changes.
const GRADIENTS: [(f32, f32); 16] = [
    (f32::from_bits(0x3f800000), f32::from_bits(0x00000000)), // 1.000000, 0.000000
    (f32::from_bits(0x3f6c835e), f32::from_bits(0x3ec3ef16)), // 0.923880, 0.382683
    (f32::from_bits(0x3f3504f3), f32::from_bits(0x3f3504f3)), // 0.707107, 0.707107
    (f32::from_bits(0x3ec3ef15), f32::from_bits(0x3f6c835e)), // 0.382683, 0.923880
    (f32::from_bits(0xb33bbd2e), f32::from_bits(0x3f800000)), // -0.000000, 1.000000
    (f32::from_bits(0xbec3ef18), f32::from_bits(0x3f6c835e)), // -0.382684, 0.923880
    (f32::from_bits(0xbf3504f3), f32::from_bits(0x3f3504f3)), // -0.707107, 0.707107
    (f32::from_bits(0xbf6c8360), f32::from_bits(0x3ec3ef10)), // -0.923880, 0.382683
    (f32::from_bits(0xbf800000), f32::from_bits(0xb3bbbd2e)), // -1.000000, -0.000000
    (f32::from_bits(0xbf6c835e), f32::from_bits(0xbec3ef15)), // -0.923880, -0.382683
    (f32::from_bits(0xbf3504f1), f32::from_bits(0xbf3504f5)), // -0.707107, -0.707107
    (f32::from_bits(0xbec3ef0b), f32::from_bits(0xbf6c8361)), // -0.382683, -0.923880
    (f32::from_bits(0x324cde2e), f32::from_bits(0xbf800000)), // 0.000000, -1.000000
    (f32::from_bits(0x3ec3ef1b), f32::from_bits(0xbf6c835d)), // 0.382684, -0.923879
    (f32::from_bits(0x3f3504f7), f32::from_bits(0xbf3504ef)), // 0.707107, -0.707107
    (f32::from_bits(0x3f6c835f), f32::from_bits(0xbec3ef15)), // 0.923880, -0.382683
];

/// Gradient (Perlin-style) noise in 2D, between about -1 and 1, smooth
/// everywhere and 0 at whole-number points.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    seed: u64,
}

impl Noise {
    pub fn new(seed: u64) -> Self {
        Self { seed: mix(seed) }
    }

    /// The same noise moved somewhere unrelated, for a second independent layer.
    pub fn offset(self, salt: u64) -> Self {
        Self {
            seed: mix(self.seed ^ mix(salt)),
        }
    }

    fn gradient(&self, ix: i32, iz: i32) -> (f32, f32) {
        let hash = mix(self.seed ^ ((ix as u32 as u64) << 32 | iz as u32 as u64));
        GRADIENTS[(hash >> 60) as usize]
    }

    pub fn get(&self, x: f32, z: f32) -> f32 {
        let (x0, z0) = (x.floor(), z.floor());
        let (fx, fz) = (x - x0, z - z0);
        let (ix, iz) = (x0 as i32, z0 as i32);
        let corner = |dx: i32, dz: i32| {
            let (gx, gz) = self.gradient(ix + dx, iz + dz);
            gx * (fx - dx as f32) + gz * (fz - dz as f32)
        };
        let (u, v) = (fade(fx), fade(fz));
        let top = lerp(corner(0, 0), corner(1, 0), u);
        let bottom = lerp(corner(0, 1), corner(1, 1), u);
        // Scaled so the result reaches about ±1.
        lerp(top, bottom, v) * std::f32::consts::SQRT_2
    }

    /// Fractal noise: `octaves` layers, each `lacunarity` times finer and
    /// `persistence` times weaker than the one before, about -1 to 1.
    pub fn fbm(&self, x: f32, z: f32, octaves: u32, persistence: f32, lacunarity: f32) -> f32 {
        let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 1.0, 0.0);
        for octave in 0..octaves.max(1) {
            let layer = self.offset(octave as u64);
            sum += layer.get(x * frequency, z * frequency) * amplitude;
            total += amplitude;
            amplitude *= persistence;
            frequency *= lacunarity;
        }
        sum / total
    }

    /// Ridged fractal noise, 0 to about 1: sharp crests where the noise
    /// crosses 0, like mountain ridges. Each octave is weighted by the one
    /// before, so the detail gathers on the ridges.
    pub fn ridged(&self, x: f32, z: f32, octaves: u32, persistence: f32, lacunarity: f32) -> f32 {
        let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 1.0, 0.0);
        let mut weight = 1.0;
        for octave in 0..octaves.max(1) {
            let layer = self.offset(1000 + octave as u64);
            let ridge = 1.0 - layer.get(x * frequency, z * frequency).abs();
            let ridge = ridge * ridge * weight;
            weight = (ridge * 2.0).clamp(0.0, 1.0);
            sum += ridge * amplitude;
            total += amplitude;
            amplitude *= persistence;
            frequency *= lacunarity;
        }
        sum / total
    }
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 0 below `edge0`, 1 above `edge1`, and a smooth S between. Equal edges
/// make a step.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`fingerprint`] with the gradients `f32::cos` and `sin` gave on Linux
    /// (glibc) before EA05-18, and with the table since.
    const PINNED: u64 = 0x3056_7baf_ce69_e6e2;

    #[test]
    fn the_same_seed_gives_the_same_noise_and_another_seed_doesnt() {
        let a = Noise::new(7);
        let b = Noise::new(7);
        let c = Noise::new(8);
        let points = [(0.3, 0.7), (12.25, -3.5), (-100.1, 55.9)];
        for (x, z) in points {
            assert_eq!(a.fbm(x, z, 5, 0.5, 2.0), b.fbm(x, z, 5, 0.5, 2.0));
        }
        assert!(points.iter().any(|&(x, z)| a.get(x, z) != c.get(x, z)));
        let mut rng = Rng::new(3);
        let first = rng.next_u64();
        assert_eq!(Rng::new(3).next_u64(), first);
    }

    #[test]
    fn noise_stays_in_range_and_is_zero_on_the_grid() {
        let noise = Noise::new(42);
        assert_eq!(noise.get(3.0, -4.0), 0.0);
        let mut rng = Rng::new(1);
        for _ in 0..2000 {
            let (x, z) = (
                rng.next_f32() * 200.0 - 100.0,
                rng.next_f32() * 200.0 - 100.0,
            );
            let value = noise.fbm(x, z, 6, 0.5, 2.0);
            assert!((-1.05..=1.05).contains(&value), "{value}");
            let ridge = noise.ridged(x, z, 6, 0.5, 2.0);
            assert!((0.0..=1.0).contains(&ridge), "{ridge}");
        }
    }

    /// Every bit of 3 × 4,096 samples of plain, fractal and ridged noise,
    /// folded into one number.
    fn fingerprint() -> u64 {
        let noise = Noise::new(20261201);
        let mut rng = Rng::new(5);
        let mut hash = 0u64;
        for _ in 0..4096 {
            let (x, z) = (
                rng.next_f32() * 512.0 - 256.0,
                rng.next_f32() * 512.0 - 256.0,
            );
            for value in [
                noise.get(x, z),
                noise.fbm(x, z, 6, 0.5, 2.0),
                noise.ridged(x, z, 5, 0.5, 2.0),
            ] {
                hash = mix(hash ^ u64::from(value.to_bits()));
            }
        }
        hash
    }

    /// Engineering audit EA05-18: the same bits on every platform (no
    /// maths-library call is left in the noise), and the same bits as
    /// before the gradients were a table, so nothing generated changes.
    #[test]
    fn noise_is_the_same_bit_for_bit_everywhere() {
        assert_eq!(fingerprint(), PINNED, "{:#x}", fingerprint());
    }

    #[test]
    fn the_gradients_are_the_sixteen_directions_round_the_circle() {
        for (n, &(x, z)) in GRADIENTS.iter().enumerate() {
            let angle = n as f64 * std::f64::consts::TAU / 16.0;
            assert!((f64::from(x) - angle.cos()).abs() < 1e-6, "{n}");
            assert!((f64::from(z) - angle.sin()).abs() < 1e-6, "{n}");
        }
    }

    #[test]
    fn smoothstep_steps_when_its_edges_meet() {
        assert_eq!(smoothstep(1.0, 1.0, 0.5), 0.0);
        assert_eq!(smoothstep(1.0, 1.0, 1.5), 1.0);
        assert_eq!(smoothstep(0.0, 2.0, 1.0), 0.5);
    }
}
