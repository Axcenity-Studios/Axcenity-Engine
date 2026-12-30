use super::*;

#[test]
fn the_stone_is_cut_by_near_vertical_fractures_into_slabs_and_repeats() {
    let maps = stone_maps(256, None);
    let size = maps.size;
    assert_eq!(maps.color.len(), size * size);
    assert_eq!(maps.normal.len(), size * size);
    assert_eq!(maps.orm.len(), size * size);
    // Dark, shaded fractures over a small share of it.
    let cracked = maps.orm.iter().filter(|p| p[0] < 200).count();
    assert!(
        cracked * 50 > size * size && cracked * 4 < size * size,
        "{cracked}"
    );
    // Running down it, not across: a pixel's crack goes on below it far
    // more often than beside it.
    let dark = |row: usize, col: usize| maps.orm[(row % size) * size + col % size][0] < 200;
    let (mut down, mut across) = (0, 0);
    for row in 0..size {
        for col in 0..size {
            if dark(row, col) {
                down += usize::from(dark(row + 1, col));
                across += usize::from(dark(row, col + 9));
            }
        }
    }
    assert!(down > across * 2, "{down} {across}");
    // Facing out on the whole, with its slabs and cracks tilting it.
    let blue: f32 = maps.normal.iter().map(|p| f32::from(p[2])).sum::<f32>() / (size * size) as f32;
    assert!(blue > 230.0, "{blue}");
    assert!(maps.normal.iter().any(|p| p[2] < 200));
    // Rough rock, no metal.
    assert!(maps.orm.iter().all(|p| p[1] > 200 && p[2] == 0));
    // The same every time.
    assert_eq!(stone_maps(256, None).color, maps.color);
}

#[test]
fn a_photographs_grain_is_kept_without_its_blotches() {
    // A photograph of two big blotches (left half dark), with a fine
    // checker over them.
    let (w, h) = (128, 128);
    let rgb: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            let blotch = if x < w / 2 { 60.0 } else { 180.0 };
            let fine = if (x + y) % 2 == 0 { 1.1 } else { 0.9 };
            [(blotch * fine) as u8; 3]
        })
        .collect();
    let photo = Photo {
        rgb: &rgb,
        width: w,
        height: h,
    };
    let maps = stone_maps(128, Some(&photo));
    // Against the stone without a photograph (its slabs differ in tint).
    let bare = stone_maps(128, None);
    let mean = |cols: std::ops::Range<usize>| {
        let (mut with, mut without) = (0.0, 0.0);
        for row in 0..128 {
            for col in cols.clone() {
                // (Away from the blotches' edge, which blurs.)
                with += f32::from(maps.color[row * 128 + col][0]);
                without += f32::from(bare.color[row * 128 + col][0]);
            }
        }
        with / without
    };
    let (left, right) = (mean(16..48), mean(80..112));
    assert!((left - right).abs() < 0.08, "{left} {right}");
    // The checker shows.
    let a = maps.color[40 * 128 + 30][0];
    let b = maps.color[40 * 128 + 31][0];
    assert!(a.abs_diff(b) > 6, "{a} {b}");
}
