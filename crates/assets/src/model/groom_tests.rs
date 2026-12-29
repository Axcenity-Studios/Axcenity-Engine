use super::*;
use crate::{ModelMaterial, ModelShading};

/// A groom file of `strands` (each its points), every point 0.1 mm wide,
/// each strand a clump of its own.
fn groom_file(strands: &[Vec<[f32; 3]>]) -> Vec<u8> {
    let clumps: Vec<u16> = (0..strands.len()).map(|index| index as u16).collect();
    clumped_groom_file(strands, &clumps)
}

/// A groom file of `strands`, each in the clump `clumps` gives it.
fn clumped_groom_file(strands: &[Vec<[f32; 3]>], clumps: &[u16]) -> Vec<u8> {
    let points: Vec<[f32; 3]> = strands.iter().flatten().copied().collect();
    let mut bytes = MAGIC.to_vec();
    for value in [1, 0, strands.len() as u32, points.len() as u32, 0] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([0u8; 24]);
    let mut first = 0u32;
    for strand in strands {
        bytes.extend(first.to_le_bytes());
        first += strand.len() as u32;
    }
    bytes.extend(first.to_le_bytes());
    for value in points.iter().flatten() {
        bytes.extend(value.to_le_bytes());
    }
    for _ in &points {
        bytes.extend(1.0e-4f32.to_le_bytes());
    }
    for _ in strands {
        bytes.extend(u32::MAX.to_le_bytes());
        bytes.extend([0u8; 8]);
    }
    for &clump in clumps {
        bytes.extend(clump.to_le_bytes());
        bytes.extend(0u16.to_le_bytes());
        bytes.extend(0.05f32.to_le_bytes());
    }
    bytes
}

/// The same strands in a version 2 file: places as 16-bit steps between
/// the bounds, widths as 8-bit shares of the widest (0.1 mm), no roots.
fn small_groom_file(strands: &[Vec<[f32; 3]>]) -> Vec<u8> {
    let points: Vec<[f32; 3]> = strands.iter().flatten().copied().collect();
    let low = [0, 1, 2].map(|k| points.iter().map(|p| p[k]).fold(f32::INFINITY, f32::min));
    let high = [0, 1, 2].map(|k| {
        points
            .iter()
            .map(|p| p[k])
            .fold(f32::NEG_INFINITY, f32::max)
    });
    let mut bytes = MAGIC.to_vec();
    for value in [2, 0, strands.len() as u32, points.len() as u32, 0] {
        bytes.extend(value.to_le_bytes());
    }
    for value in low.iter().chain(&high).chain(&[1.0e-4]) {
        bytes.extend(value.to_le_bytes());
    }
    let mut first = 0u32;
    for strand in strands {
        bytes.extend(first.to_le_bytes());
        first += strand.len() as u32;
    }
    bytes.extend(first.to_le_bytes());
    for point in &points {
        for k in 0..3 {
            let span = (high[k] - low[k]).max(f32::MIN_POSITIVE);
            let step = ((point[k] - low[k]) / span * 65535.0).round() as u16;
            bytes.extend(step.to_le_bytes());
        }
    }
    bytes.extend(std::iter::repeat_n(255u8, points.len()));
    for index in 0..strands.len() {
        bytes.extend((index as u16).to_le_bytes());
        bytes.extend(0u16.to_le_bytes());
        bytes.extend(0.05f32.to_le_bytes());
    }
    bytes
}

fn two_strands() -> Vec<Vec<[f32; 3]>> {
    vec![
        vec![[0.0, 1.0, 0.0], [0.0, 0.9, 0.05], [0.0, 0.8, 0.1]],
        vec![[0.1, 1.0, 0.0], [0.1, 0.9, 0.05]],
    ]
}

#[test]
fn a_groom_file_reads_back_its_strands() {
    let groom = read(&groom_file(&two_strands())).unwrap();
    assert_eq!(groom.strand_count(), 2);
    assert_eq!(groom.first, vec![0, 3, 5]);
    assert_eq!(groom.strand(1).0, &[[0.1, 1.0, 0.0], [0.1, 0.9, 0.05]]);
    assert_eq!(groom.widths, vec![1.0e-4; 5]);
    assert_eq!(groom.clumps, vec![0, 1]);
    assert_eq!(groom.melanin, vec![0.05; 2]);
}

/// Version 2 holds the same strands in about half the bytes, each place
/// within a step of its bounds (here 0.1 m / 65535, under 2 micrometres).
#[test]
fn a_small_groom_file_reads_back_its_strands_within_a_step() {
    let strands = two_strands();
    let small = small_groom_file(&strands);
    assert!(
        small.len() * 2 < groom_file(&strands).len() + 160,
        "{} bytes",
        small.len()
    );
    let groom = read(&small).unwrap();
    assert_eq!(groom.first, vec![0, 3, 5]);
    for (read, wanted) in groom.points.iter().zip(strands.iter().flatten()) {
        for k in 0..3 {
            assert!(
                (read[k] - wanted[k]).abs() < 2.0e-6,
                "{read:?} for {wanted:?}"
            );
        }
    }
    assert!(
        groom
            .widths
            .iter()
            .all(|&width| (width - 1.0e-4).abs() < 1.0e-9)
    );
    assert_eq!(groom.clumps, vec![0, 1]);
    assert_eq!(groom.melanin, vec![0.05; 2]);
    // Cut short, or one byte too many, it is refused as version 1 is.
    assert_eq!(read(&small[..small.len() - 1]), Err(GroomError::WrongSize));
    let mut longer = small.clone();
    longer.push(0);
    assert_eq!(read(&longer), Err(GroomError::WrongSize));
}

#[test]
fn a_broken_groom_file_is_refused() {
    let good = groom_file(&two_strands());
    assert_eq!(read(b"not a groom"), Err(GroomError::NotAGroom));
    assert_eq!(read(&good[..good.len() - 1]), Err(GroomError::WrongSize));
    let mut longer = good.clone();
    longer.push(0);
    assert_eq!(read(&longer), Err(GroomError::WrongSize));
    let mut version = good.clone();
    version[8] = 9;
    assert_eq!(read(&version), Err(GroomError::Version(9)));
    // A strand that ends before it starts.
    let mut broken = good.clone();
    let second_first = 8 + 4 * 6 + 24 + 4;
    broken[second_first..second_first + 4].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(read(&broken), Err(GroomError::Broken));
    // Counts too big to hold don't allocate before failing.
    let mut huge = good;
    huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(read(&huge), Err(GroomError::TooBig));
}

#[test]
fn a_strand_corner_code_holds_its_side_width_and_place() {
    let code = strand_code(-1.0, 4.2e-5, 0.25);
    assert!(code <= -STRAND_CODE);
    let (width, along) = decode_strand(code).unwrap();
    assert!((width - 4.2e-5).abs() < 1.0e-6);
    assert!((along - 0.25).abs() < 1.0e-3);
    let (_, tip) = decode_strand(strand_code(1.0, 1.0e-4, 1.0)).unwrap();
    assert!(tip < 1.0);
    assert_eq!(decode_strand(1.0), None);
    assert_eq!(decode_strand(-1.0), None);
}

/// A hairstyle: one hair primitive, a quad over the strands' roots.
fn hairstyle() -> Model {
    let material = ModelMaterial {
        shading: ModelShading::Hair,
        ..ModelMaterial::default()
    };
    let positions = vec![
        [-0.1, 1.0, -0.1],
        [0.2, 1.0, -0.1],
        [0.2, 1.0, 0.2],
        [-0.1, 0.6, 0.2],
    ];
    let mut shell = Primitive::new(
        positions,
        vec![[0.0, 1.0, 0.0]; 4],
        vec![[0.1, 0.1], [0.2, 0.1], [0.2, 0.2], [0.1, 0.2]],
        vec![0, 1, 2, 0, 2, 3],
        material,
    );
    shell.joints = vec![[0, 0, 0, 0], [1, 0, 0, 0], [2, 0, 0, 0], [3, 0, 0, 0]];
    shell.weights = vec![[1.0, 0.0, 0.0, 0.0]; 4];
    Model::from_primitives(vec![shell]).unwrap()
}

#[test]
fn strands_grow_on_the_hair_and_keep_its_mesh_for_far_away() {
    let mut model = hairstyle();
    let shell_triangles = model.primitives[0].indices.clone();
    let groom = read(&groom_file(&two_strands())).unwrap();
    assert!(attach(&mut model, &groom));
    // The hair itself is as it was: everything but drawing reads it.
    let hair = &model.primitives[0];
    assert_eq!(hair.indices, shell_triangles);
    assert!(!is_strands(hair));
    assert_eq!(hair.strands.len(), 3);
    let strands = &hair.strands[0];
    // The shell's 4 corners, then 2 a point. The shell's own triangles
    // first (drawn under the strands), then 2 a segment.
    assert_eq!(strands.positions.len(), 4 + 2 * 5);
    let shell_count = shell_triangles.len();
    assert_eq!(strands.indices[..shell_count], shell_triangles[..]);
    assert_eq!(strands.indices.len(), shell_count + 6 * 3);
    assert!(
        strands.indices[shell_count..]
            .iter()
            .all(|&corner| corner >= 4)
    );
    assert_eq!(strands.anchors[..4], [NO_ANCHOR; 4]);
    assert!(is_strands(strands) && strands.lods.is_empty());
    // The first strand's root is nearest the shell's first corner, whose
    // colour (nudged inside a texel), joints and normal (pointing out) it
    // takes.
    assert_eq!(strands.anchors[4], 0);
    assert!((strands.uvs[4][0] - 0.1).abs() < 1.0e-4 && (strands.uvs[4][1] - 0.1).abs() < 1.0e-4);
    assert_ne!(strands.uvs[4], strands.uvs[10], "each strand has its own");
    assert_eq!(
        strands.uvs[4], strands.uvs[9],
        "a strand's corners share theirs"
    );
    assert_eq!(strands.joints[4], [0, 0, 0, 0]);
    assert!(strands.normals[4][1] > 0.0);
    // Both corners of a point are at the point, on either side.
    assert_eq!(strands.positions[4], strands.positions[5]);
    let (left, right) = (strands.tangents[4][3], strands.tangents[5][3]);
    assert!(left <= -STRAND_CODE && right >= STRAND_CODE);
    // The strand runs down, root to tip.
    assert!(strands.tangents[4][1] < 0.0);
    let (_, tip) = decode_strand(strands.tangents[8][3]).unwrap();
    assert!(tip > 0.99);
    // Farther: each strand, a clump of one, drawn as a lock of its own;
    // then every other one as a wider lock.
    let (full_width, _) = decode_strand(strands.tangents[4][3]).unwrap();
    let style = LOCK_STYLES[0];
    let far = LONE_LOCK_WIDEN * style.far_fill / style.fill;
    for (level, points, widen) in [(1, 5, LONE_LOCK_WIDEN), (2, 3, far)] {
        let locks = &hair.strands[level];
        assert!(is_strands(locks));
        assert_eq!(locks.positions.len(), 4 + 2 * points);
        let (width, _) = decode_strand(locks.tangents[4][3]).unwrap();
        assert!((width / full_width - widen).abs() < 0.01 * widen, "{width}");
    }
    // Grown once only.
    assert!(!attach(&mut model, &groom));
}

#[test]
fn strand_corners_move_with_their_anchors_blend_shapes() {
    let mut model = hairstyle();
    attach(&mut model, &read(&groom_file(&two_strands())).unwrap());
    let strands = &model.primitives[0].strands[0];
    let mut moved = strands.positions.clone();
    // A blend shape lifts the shell's first corner.
    moved[0][1] += 0.05;
    anchor_moves(strands, &mut moved);
    assert!((moved[4][1] - strands.positions[4][1] - 0.05).abs() < 1.0e-6);
    // A corner anchored elsewhere stays.
    let elsewhere = (4..moved.len())
        .find(|&corner| strands.anchors[corner] != 0)
        .unwrap();
    assert_eq!(moved[elsewhere], strands.positions[elsewhere]);
}

#[test]
fn strands_laid_under_the_shell_are_lifted_onto_it_past_their_roots() {
    // A flat shell, and a strand laid 5 mm under it (as the grower lays
    // them), rooted at its left.
    let material = ModelMaterial {
        shading: ModelShading::Hair,
        ..ModelMaterial::default()
    };
    let shell = Primitive::new(
        vec![
            [-0.05, 1.0, -0.05],
            [0.15, 1.0, -0.05],
            [0.15, 1.0, 0.05],
            [-0.05, 1.0, 0.05],
        ],
        vec![[0.0, 1.0, 0.0]; 4],
        vec![[0.1, 0.1]; 4],
        vec![0, 1, 2, 0, 2, 3],
        material,
    );
    let mut model = Model::from_primitives(vec![shell]).unwrap();
    let strand: Vec<[f32; 3]> = (0..11).map(|k| [0.01 * k as f32, 0.995, 0.0]).collect();
    let groom = read(&groom_file(&[strand])).unwrap();
    assert!(attach(&mut model, &groom));
    let hair = &model.primitives[0];
    let shell_height = hair.positions[0][1];
    let strands = &hair.strands[0];
    let height = |point: usize| strands.positions[4 + 2 * point][1];
    // The root stays where it grew; past the rise (15 mm) every point lies
    // just over the shell (0.5 mm), and the shell itself hasn't moved.
    assert!(height(0) < shell_height);
    for point in 2..11 {
        let over = height(point) - shell_height;
        assert!(over > 0.0, "point {point} is {over} over the shell");
        assert!(over < (height(10) - height(0)).abs(), "and not far over");
    }
    assert_eq!(strands.positions[..4], hair.positions[..]);
}

#[test]
fn farther_copies_draw_a_lock_a_clump_and_loose_hairs() {
    let material = ModelMaterial {
        shading: ModelShading::Hair,
        ..ModelMaterial::default()
    };
    let shell = Primitive::new(
        vec![
            [-0.5, 1.0, -0.5],
            [0.5, 1.0, -0.5],
            [0.5, 1.0, 0.5],
            [-0.5, 1.0, 0.5],
        ],
        vec![[0.0, 1.0, 0.0]; 4],
        vec![[0.1, 0.1]; 4],
        vec![0, 1, 2, 0, 2, 3],
        material,
    );
    let mut model = Model::from_primitives(vec![shell]).unwrap();
    // 300 strands a third of a millimetre apart, in clumps of 24 (the last
    // of 12): 13 clumps.
    let place = |k: usize| k as f32 / 3000.0 - 0.05;
    let strands: Vec<Vec<[f32; 3]>> = (0..300)
        .map(|k| vec![[place(k), 1.0, 0.0], [place(k), 0.99, 0.01]])
        .collect();
    let clumps: Vec<u16> = (0..300).map(|k| (k / 24) as u16).collect();
    assert!(attach(
        &mut model,
        &read(&clumped_groom_file(&strands, &clumps)).unwrap()
    ));
    let hair = &model.primitives[0];
    let width_of = |level: usize, strand: usize| {
        decode_strand(hair.strands[level].tangents[4 + 4 * strand][3])
            .unwrap()
            .0
    };
    let full = width_of(0, 0);
    // A lock a clump (13), then every other one (7); and 1% as strays and
    // 2% as loose hairs (9) at both.
    let style = LOCK_STYLES[0];
    assert_eq!(hair.strands[0].positions.len(), 4 + 4 * 300);
    assert_eq!(hair.strands[1].positions.len(), 4 + 4 * (13 + 9));
    assert_eq!(hair.strands[2].positions.len(), 4 + 4 * (7 + 9));
    // The first clump's lock follows its middle strand (the 12th, rooted
    // nearest the middle of its roots), as wide as `fill` of twice their
    // spread about it.
    assert_eq!(
        hair.strands[1].positions[4],
        hair.strands[0].positions[4 + 4 * 11]
    );
    let spread = ((0..24).map(|k| (place(k) - place(11)).powi(2)).sum::<f32>() / 24.0).sqrt();
    let widen = 2.0 * spread / 1.0e-4;
    let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.01;
    assert!(
        near(width_of(1, 0), full * widen * style.fill),
        "{}",
        width_of(1, 0) / full
    );
    assert!(near(width_of(1, 13), full * STRAY_WIDEN));
    assert!(near(width_of(2, 0), full * widen * style.far_fill));
    assert!(near(width_of(2, 7), full * STRAY_WIDEN));
    // The same locks as the nearer copy's, so they hand over: its first
    // and third as the farther copy's first and second.
    let level =
        |level: usize, lock: usize| &hair.strands[level].positions[4 + 4 * lock..8 + 4 * lock];
    assert_eq!(level(2, 0), level(1, 0));
    assert_eq!(level(2, 1), level(1, 2));
    // Its tip narrower than its root, past the strand's own taper.
    let tip = decode_strand(hair.strands[1].tangents[4 + 2][3]).unwrap().0;
    assert!(tip < width_of(1, 0) * 0.5, "{tip}");
    // The mesh under the locks is marked darker; not under every strand.
    assert_eq!(hair.strands[0].tangents[0][3].abs(), 1.0);
    assert!((hair.strands[1].tangents[0][3].abs() - under_code(style.under)).abs() < 1e-6);
}

/// Every shipped hairstyle's strand file grows its strands from their own
/// places on the scalp, and its clumps make locks a few millimetres wide:
/// about 5 pixels at Paul's game camera (a head about 170 pixels across,
/// some 0.9 pixels a millimetre) and 11 at 400. Until 2026-12-24 the
/// grower put each root on the skin's nearest corner: short02's 24,000
/// strands started from 470 places, its clumps held 2 to 567 strands, and
/// most locks were drawn a third of a millimetre wide, under a pixel.
#[test]
fn shipped_strand_files_have_their_own_roots_and_locks_a_few_millimetres_wide() {
    let hair =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human/hair");
    let mut checked = 0;
    for entry in std::fs::read_dir(&hair).unwrap() {
        let folder = entry.unwrap().path();
        if !folder.is_dir() {
            continue;
        }
        let Some(file) = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "groom"))
        else {
            continue;
        };
        let groom = read(&std::fs::read(&file).unwrap()).unwrap();
        let count = groom.strand_count();
        let roots: std::collections::HashSet<[i32; 3]> = (0..count)
            .map(|strand| {
                let root = groom.strand(strand).0[0];
                root.map(|value| (value * 1.0e5).round() as i32)
            })
            .collect();
        assert!(
            roots.len() * 10 >= count * 9,
            "{}: {} roots for {count} strands",
            file.display(),
            roots.len()
        );
        let mut widths: Vec<f32> = clump_locks(&groom, LOCK_STYLES[0].fill)
            .iter()
            .map(|&(strand, widen)| groom.strand(strand).1[0] * widen)
            .collect();
        widths.sort_by(f32::total_cmp);
        let middle = widths[widths.len() / 2];
        // Facial hair (`beards.py`, its folder's item in the `beard` slot)
        // is coarser and closer: its locks are narrower.
        let facial = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.to_string_lossy().ends_with(".item.json"))
            .is_some_and(|path| {
                std::fs::read_to_string(path)
                    .unwrap()
                    .contains(r#""slot": "beard""#)
            });
        let wide = if facial { 0.001..0.006 } else { 0.003..0.009 };
        assert!(
            wide.contains(&middle),
            "{}: locks {middle} m wide in the middle",
            file.display()
        );
        checked += 1;
    }
    assert!(checked >= 2, "found {checked} strand files");
}
