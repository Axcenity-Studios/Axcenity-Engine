use super::*;

fn wall() -> Bounds {
    // A wall 8 long (X), 3 high, 0.4 thick, its middle at the origin.
    Bounds {
        min: [-4.0, -1.5, -0.2],
        max: [4.0, 1.5, 0.2],
    }
}

fn dab(center: [f32; 3], normal: [f32; 3], layer: usize) -> Dab {
    Dab {
        center,
        normal,
        radius: 0.5,
        strength: 1.0,
        hardness: 0.5,
        layer,
        erase: false,
    }
}

#[test]
fn a_dab_paints_its_layer_at_its_middle_and_fades_to_its_edge() {
    let mut mask = PaintMask::default();
    assert!(mask.dab(&dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 2), Some(&wall())));
    let middle = mask.shares_at([0.0, 0.0, 0.2], [0.0, 0.0, 1.0]);
    assert!(middle[2] > 0.99, "{middle:?}");
    assert!(middle[0] < 0.01);
    let edge = mask.shares_at([0.4, 0.0, 0.2], [0.0, 0.0, 1.0]);
    assert!(edge[2] > 0.0 && edge[2] < 0.6, "{edge:?}");
    let outside = mask.shares_at([0.7, 0.0, 0.2], [0.0, 0.0, 1.0]);
    assert_eq!(outside[0], 1.0, "past the radius is the part's own look");
}

#[test]
fn painting_one_side_of_a_wall_leaves_the_other_side_bare() {
    let mut mask = PaintMask::default();
    mask.dab(&dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1), Some(&wall()));
    let back = mask.shares_at([0.0, 0.0, -0.2], [0.0, 0.0, -1.0]);
    assert_eq!(back[0], 1.0, "{back:?}");
}

#[test]
fn a_dab_at_an_edge_goes_round_onto_the_next_side() {
    let mut mask = PaintMask::default();
    // On the front, 0.1 from the wall's end.
    mask.dab(&dab([3.9, 0.0, 0.2], [0.0, 0.0, 1.0], 1), Some(&wall()));
    let end = mask.shares_at([4.0, 0.0, 0.1], [1.0, 0.0, 0.0]);
    assert!(end[1] > 0.5, "the end face is painted too: {end:?}");
    // Not past the wall's own end on the front's grid.
    let past = mask.texel(Face::PosZ, (4.2 * DEFAULT_DETAIL) as i32, 0);
    assert_eq!(past, [0; MAX_PAINT_LAYERS]);
}

#[test]
fn painting_a_layer_takes_the_others_off_and_the_shares_add_up() {
    let mut mask = PaintMask::default();
    let front = [0.0, 0.0, 1.0];
    mask.dab(&dab([0.0, 0.0, 0.2], front, 1), Some(&wall()));
    let mut half = dab([0.0, 0.0, 0.2], front, 3);
    half.strength = 0.5;
    mask.dab(&half, Some(&wall()));
    let shares = mask.shares_at([0.0, 0.0, 0.2], front);
    assert!((shares[1] - 0.5).abs() < 0.02, "{shares:?}");
    assert!((shares[3] - 0.5).abs() < 0.02, "{shares:?}");
    let total: f32 = shares.iter().sum();
    assert!((total - 1.0).abs() < 1e-3);
    // Painting the part's own look takes everything off.
    mask.dab(&dab([0.0, 0.0, 0.2], front, 0), Some(&wall()));
    assert!(mask.is_empty() || mask.shares_at([0.0, 0.0, 0.2], front)[0] > 0.99);
}

#[test]
fn many_light_dabs_still_reach_the_layer() {
    let mut mask = PaintMask::default();
    let mut light = dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1);
    light.strength = 0.02;
    for _ in 0..400 {
        mask.dab(&light, Some(&wall()));
    }
    assert!(mask.shares_at([0.0, 0.0, 0.2], [0.0, 0.0, 1.0])[1] > 0.98);
}

#[test]
fn erasing_takes_only_that_layer_off_and_empty_tiles_go() {
    let mut mask = PaintMask::default();
    mask.dab(&dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1), Some(&wall()));
    let mut erase = dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1);
    erase.erase = true;
    erase.radius = 1.0;
    erase.hardness = 1.0;
    mask.dab(&erase, Some(&wall()));
    assert!(mask.is_empty(), "every tile emptied is dropped");
}

#[test]
fn a_model_without_a_box_is_painted_by_distance_across_the_sides_it_faces() {
    let mut mask = PaintMask::default();
    // A surface facing up and a little sideways, on a rock at y = 2.
    let normal = [0.0, 0.94, 0.34];
    mask.dab(&dab([1.0, 2.0, 0.5], normal, 1), None);
    let top = mask.shares_at([1.0, 2.3, 0.5], [0.0, 1.0, 0.0]);
    assert!(top[1] > 0.99, "depth doesn't matter without a box: {top:?}");
    let side = mask.shares_at([1.0, 2.0, 0.5], [1.0, 0.0, 0.0]);
    assert_eq!(side[0], 1.0, "a side it doesn't face isn't painted");
}

#[test]
fn fill_covers_a_face_and_clear_takes_a_layer_off() {
    let mut mask = PaintMask::default();
    let (min, max) = wall().rect(Face::PosZ);
    assert!(mask.fill(Face::PosZ, min, max, 2, 1.0, false));
    assert!(mask.shares_at([-3.9, -1.4, 0.2], [0.0, 0.0, 1.0])[2] > 0.99);
    assert!(mask.shares_at([3.9, 1.4, 0.2], [0.0, 0.0, 1.0])[2] > 0.99);
    assert_eq!(mask.used_layers(), 0b10);
    assert!(mask.clear(2));
    assert!(mask.is_empty());
}

#[test]
fn removing_a_layer_moves_the_later_ones_down() {
    let mut mask = PaintMask::default();
    let front = [0.0, 0.0, 1.0];
    mask.dab(&dab([-2.0, 0.0, 0.2], front, 1), Some(&wall()));
    mask.dab(&dab([2.0, 0.0, 0.2], front, 3), Some(&wall()));
    mask.remove_layer(1);
    assert_eq!(mask.shares_at([-2.0, 0.0, 0.2], front)[0], 1.0);
    assert!(mask.shares_at([2.0, 0.0, 0.2], front)[2] > 0.99);
}

#[test]
fn a_mask_comes_back_from_its_text_exactly() {
    let mut mask = PaintMask::new(24.0);
    mask.dab(&dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1), Some(&wall()));
    mask.dab(&dab([1.0, 1.0, 0.2], [0.0, 0.0, 1.0], 7), Some(&wall()));
    mask.dab(&dab([-3.0, 1.5, 0.0], [0.0, 1.0, 0.0], 4), Some(&wall()));
    let text = mask.encode();
    assert!(text.starts_with("SP1:"));
    assert_eq!(PaintMask::decode(&text, 24.0), Some(mask.clone()));
    // Packing keeps a dab's tiles small.
    assert!(text.len() < 12_000, "{} bytes", text.len());
    assert_eq!(PaintMask::decode("", 16.0), Some(PaintMask::new(16.0)));
    assert_eq!(PaintMask::decode("not paint", 16.0), None);
    assert_eq!(PaintMask::decode("SP1:%%%", 16.0), None);
}

#[test]
fn changing_the_detail_keeps_the_paint_where_it_was() {
    let mut mask = PaintMask::default();
    mask.dab(&dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1), Some(&wall()));
    let finer = PaintMask::decode(&mask.encode(), 32.0).unwrap();
    assert_eq!(finer.detail(), 32.0);
    assert!(finer.shares_at([0.0, 0.0, 0.2], [0.0, 0.0, 1.0])[1] > 0.99);
    assert_eq!(finer.shares_at([0.8, 0.0, 0.2], [0.0, 0.0, 1.0])[0], 1.0);
    let coarser = mask.with_detail(4.0);
    assert!(coarser.shares_at([0.0, 0.0, 0.2], [0.0, 0.0, 1.0])[1] > 0.99);
}

#[test]
fn packing_round_trips_runs_and_literals() {
    let mut bytes = vec![0u8; 1000];
    bytes.extend((0..300).map(|i| (i % 7) as u8));
    bytes.extend([9, 9, 1, 9, 9, 9]);
    assert_eq!(unpack(&pack(&bytes)).unwrap(), bytes);
    for len in 0..6 {
        let data: Vec<u8> = (0..len).map(|i| i as u8 * 40).collect();
        assert_eq!(base64_decode(&base64_encode(&data)).unwrap(), data);
    }
}

#[test]
fn a_models_paint_is_sliced_so_surfaces_behind_each_other_keep_their_own() {
    // A statue's nose at Z 0 and, three units behind, the wall of a niche
    // facing the same way: one grid a side would paint both.
    let mut mask = PaintMask::default();
    let mut nose = dab([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 1);
    nose.radius = 0.3;
    for _ in 0..4 {
        assert!(mask.dab(&nose, None));
    }
    assert!(mask.is_sliced(), "a model's first paint slices it");
    assert!(mask.shares_at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0])[1] > 0.9);
    assert_eq!(mask.shares_at([0.0, 0.0, -3.0], [0.0, 0.0, 1.0])[1], 0.0);
    // Close behind, within the dab's reach, it's painted too.
    assert!(mask.shares_at([0.0, 0.0, -0.2], [0.0, 0.0, 1.0])[1] > 0.9);
    // The slices are kept in the text.
    let text = mask.encode();
    assert!(text.starts_with("SP2:"), "{text}");
    let again = PaintMask::decode(&text, DEFAULT_DETAIL).unwrap();
    assert_eq!(again, mask);
    // At another detail too.
    let coarse = PaintMask::decode(&text, 8.0).unwrap();
    assert!(coarse.is_sliced());
    assert_eq!(coarse.shares_at([0.0, 0.0, -3.0], [0.0, 0.0, 1.0])[1], 0.0);
    // Filling covers every slice through the box.
    let mut filled = PaintMask::default();
    filled.dab(&nose, None);
    let model = Bounds {
        min: [-1.0, -1.0, -4.0],
        max: [1.0, 1.0, 1.0],
    };
    assert!(filled.fill_all(&model, 2, 1.0, false));
    for z in [0.5, -1.2, -3.7] {
        assert_eq!(
            filled.shares_at([0.5, 0.5, z], [0.0, 0.0, 1.0])[2],
            1.0,
            "{z}"
        );
    }
}

#[test]
fn a_part_painted_with_its_box_keeps_one_grid_a_side() {
    let mut mask = PaintMask::default();
    mask.dab(&dab([0.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1), Some(&wall()));
    assert!(!mask.is_sliced());
    assert!(mask.encode().starts_with("SP1:"));
    // A model painted before slices keeps its one grid.
    mask.dab(&dab([1.0, 0.0, 0.2], [0.0, 0.0, 1.0], 1), None);
    assert!(!mask.is_sliced());
}
