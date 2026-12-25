//! Head pose: the turn, size and place of the face, found by fitting
//! Google's average face (the "canonical face", shipped in the models
//! bundle) to the tracked points.

use glam::{DMat3, DQuat, DVec3, Quat, Vec3};

use crate::Error;

/// Google's average face: its first 468 points, in centimetres, x to the
/// face's left on screen (the viewer's right), y up, z out of the face,
/// and how much each point counts when fitting the head (the points that
/// barely move with expressions, such as the forehead and nose bridge,
/// count; the mouth and eyes don't).
#[derive(Clone, Debug)]
pub struct CanonicalFace {
    pub points: Vec<Vec3>,
    pub weights: Vec<(usize, f32)>,
}

/// Where the head is: its turn, size against the average face and centre,
/// in the space of the tracked points (pixels, x right, y up, z towards
/// the camera).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadPose {
    pub rotation: Quat,
    pub scale: f32,
    pub translation: Vec3,
}

impl HeadPose {
    /// A point of the average face placed on the tracked head.
    pub fn place(&self, canonical: Vec3) -> Vec3 {
        self.rotation * (canonical * self.scale) + self.translation
    }

    /// A tracked point taken back into the average face's space, so that
    /// head turns and moves no longer show and only the face's own
    /// movement is left.
    pub fn unplace(&self, tracked: Vec3) -> Vec3 {
        self.rotation.inverse() * (tracked - self.translation) / self.scale
    }
}

impl CanonicalFace {
    /// Reads Google's `geometry_pipeline_metadata_landmarks.binarypb`.
    pub fn parse(bytes: &[u8]) -> Result<CanonicalFace, Error> {
        let bad = |what: &str| Error::Model(format!("the face geometry file {what}"));
        let mut mesh = None;
        let mut weights = Vec::new();
        for field in Fields(bytes) {
            match field.map_err(|_| bad("is damaged"))? {
                (1, Value::Bytes(b)) => mesh = Some(b),
                (2, Value::Bytes(b)) => {
                    let (mut id, mut weight) = (None, None);
                    for f in Fields(b) {
                        match f.map_err(|_| bad("is damaged"))? {
                            (1, Value::Varint(v)) => id = Some(v as usize),
                            (2, Value::Fixed32(v)) => weight = Some(f32::from_bits(v)),
                            _ => {}
                        }
                    }
                    if let (Some(id), Some(weight)) = (id, weight) {
                        weights.push((id, weight));
                    }
                }
                _ => {}
            }
        }
        let mesh = mesh.ok_or_else(|| bad("has no face"))?;
        let mut floats = Vec::new();
        for f in Fields(mesh) {
            match f.map_err(|_| bad("is damaged"))? {
                (3, Value::Bytes(packed)) => floats.extend(
                    packed
                        .chunks_exact(4)
                        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])),
                ),
                (3, Value::Fixed32(v)) => floats.push(f32::from_bits(v)),
                _ => {}
            }
        }
        // Five values a point: position, then texture place.
        let points: Vec<Vec3> = floats
            .chunks_exact(5)
            .map(|v| Vec3::new(v[0], v[1], v[2]))
            .collect();
        if points.len() < 468
            || weights.is_empty()
            || weights.iter().any(|&(i, _)| i >= points.len())
        {
            return Err(bad("isn't the one expected"));
        }
        Ok(CanonicalFace { points, weights })
    }

    /// Fits the average face to `tracked` (at least its first 468 points,
    /// in the space [`HeadPose`] describes) by weighted least squares:
    /// Horn's closed-form fit of turn, size and place.
    pub fn fit(&self, tracked: &[Vec3]) -> Option<HeadPose> {
        fit_similarity(
            self.weights
                .iter()
                .filter(|&&(i, _)| i < tracked.len())
                .map(|&(i, w)| (self.points[i], tracked[i], w)),
        )
    }
}

/// The turn, size and place that best take each `from` onto its `to`,
/// weighted.
pub fn fit_similarity(pairs: impl Iterator<Item = (Vec3, Vec3, f32)>) -> Option<HeadPose> {
    let pairs: Vec<(DVec3, DVec3, f64)> = pairs
        .map(|(a, b, w)| (a.as_dvec3(), b.as_dvec3(), w as f64))
        .filter(|p| p.2 > 0.0)
        .collect();
    let total: f64 = pairs.iter().map(|p| p.2).sum();
    if pairs.len() < 3 || total <= 0.0 {
        return None;
    }
    let ca = pairs.iter().map(|p| p.0 * p.2).sum::<DVec3>() / total;
    let cb = pairs.iter().map(|p| p.1 * p.2).sum::<DVec3>() / total;
    // Cross-covariance S[i][j] = Σ w a_i b_j.
    let mut s = [[0.0f64; 3]; 3];
    let mut spread_a = 0.0;
    for &(a, b, w) in &pairs {
        let (a, b) = (a - ca, b - cb);
        spread_a += w * a.length_squared();
        for (i, ai) in a.to_array().into_iter().enumerate() {
            for (j, bj) in b.to_array().into_iter().enumerate() {
                s[i][j] += w * ai * bj;
            }
        }
    }
    if spread_a <= 0.0 {
        return None;
    }
    let [[sxx, sxy, sxz], [syx, syy, syz], [szx, szy, szz]] = s;
    // Horn (1987): the best turn is the eigenvector of N with the largest
    // eigenvalue, read as a quaternion (w, x, y, z).
    let n = [
        [sxx + syy + szz, syz - szy, szx - sxz, sxy - syx],
        [syz - szy, sxx - syy - szz, sxy + syx, szx + sxz],
        [szx - sxz, sxy + syx, -sxx + syy - szz, syz + szy],
        [sxy - syx, szx + sxz, syz + szy, -sxx - syy + szz],
    ];
    let q = largest_eigenvector(n)?;
    let rotation = DQuat::from_xyzw(q[1], q[2], q[3], q[0]).normalize();
    let r = DMat3::from_quat(rotation);
    let turned: f64 = pairs
        .iter()
        .map(|&(a, b, w)| w * (b - cb).dot(r * (a - ca)))
        .sum();
    let scale = turned / spread_a;
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    let translation = cb - r * (ca * scale);
    Some(HeadPose {
        rotation: rotation.as_quat(),
        scale: scale as f32,
        translation: translation.as_vec3(),
    })
}

/// The eigenvector of a symmetric 4 × 4 matrix with the largest
/// eigenvalue, by Jacobi rotations.
fn largest_eigenvector(mut a: [[f64; 4]; 4]) -> Option<[f64; 4]> {
    let mut v = [[0.0f64; 4]; 4];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..64 {
        let off: f64 = (0..4)
            .flat_map(|i| (0..4).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-24 {
            break;
        }
        for p in 0..4 {
            for q in p + 1..4 {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut() {
                    let (akp, akq) = (row[p], row[q]);
                    row[p] = c * akp - s * akq;
                    row[q] = s * akp + c * akq;
                }
                let (row_p, row_q) = (a[p], a[q]);
                for (k, (apk, aqk)) in row_p.into_iter().zip(row_q).enumerate() {
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let (vkp, vkq) = (row[p], row[q]);
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let best = (0..4).max_by(|&i, &j| a[i][i].total_cmp(&a[j][j]))?;
    let out = [v[0][best], v[1][best], v[2][best], v[3][best]];
    out.iter().all(|x| x.is_finite()).then_some(out)
}

/// The protobuf wire format, just enough to read Google's geometry file.
enum Value<'a> {
    Varint(u64),
    Fixed32(u32),
    Bytes(&'a [u8]),
}

struct Fields<'a>(&'a [u8]);

impl<'a> Iterator for Fields<'a> {
    type Item = Result<(u64, Value<'a>), ()>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() {
            return None;
        }
        let item = (|| {
            let key = varint(&mut self.0)?;
            let value = match key & 7 {
                0 => Value::Varint(varint(&mut self.0)?),
                1 => {
                    let (_, rest) = self.0.split_at_checked(8).ok_or(())?;
                    self.0 = rest;
                    Value::Varint(0)
                }
                2 => {
                    let len = usize::try_from(varint(&mut self.0)?).map_err(|_| ())?;
                    let (b, rest) = self.0.split_at_checked(len).ok_or(())?;
                    self.0 = rest;
                    Value::Bytes(b)
                }
                5 => {
                    let (b, rest) = self.0.split_at_checked(4).ok_or(())?;
                    self.0 = rest;
                    Value::Fixed32(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                }
                _ => return Err(()),
            };
            Ok((key >> 3, value))
        })();
        if item.is_err() {
            self.0 = &[];
        }
        Some(item)
    }
}

fn varint(bytes: &mut &[u8]) -> Result<u64, ()> {
    let mut out = 0u64;
    for shift in (0..64).step_by(7) {
        let (&b, rest) = bytes.split_first().ok_or(())?;
        *bytes = rest;
        out |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok(out);
        }
    }
    Err(())
}
