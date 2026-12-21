use super::*;
use axcenity_render::{Material, Water};

/// A water surface `width` × `depth` units, its top at y 0.
fn sea(width: f32, depth: f32, length: f32) -> DrawItem {
    DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(water_surface()),
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(width, 10.0, depth),
            Default::default(),
            Vec3::new(0.0, -5.0, 0.0),
        ),
        material: Material {
            water: Some(Water {
                wave_length: length,
                ..Water::default()
            }),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

/// Each tile's corners on the water (x, z), and its spacing.
fn squares(items: &[DrawItem]) -> Vec<(Vec2, Vec2, f32)> {
    items
        .iter()
        .map(|item| {
            let low = item.transform.transform_point3(Vec3::new(-0.5, 0.5, -0.5));
            let high = item.transform.transform_point3(Vec3::new(0.5, 0.5, 0.5));
            let Shape::Mesh(mesh) = &item.shape else {
                panic!("a tile is a mesh");
            };
            let across = mesh.tangents()[0][3] - 2.0;
            let cell = (high.x - low.x) / across;
            assert!(low.y.abs() < 1e-4 && high.y.abs() < 1e-4, "on the top");
            (Vec2::new(low.x, low.z), Vec2::new(high.x, high.z), cell)
        })
        .collect()
}

#[test]
fn a_small_pool_keeps_its_one_grid() {
    // 10 units across is 0.16 a cell, finer than tiles of waves 12 long.
    let mut items = vec![sea(10.0, 8.0, 12.0)];
    tile_water(Vec3::new(0.0, 5.0, 0.0), &mut items);
    assert_eq!(items.len(), 1);
    let Shape::Mesh(mesh) = &items[0].shape else {
        panic!()
    };
    assert!(std::sync::Arc::ptr_eq(mesh, &water_surface()));
}

#[test]
fn a_sea_is_tiles_that_cover_it_once_finest_near_the_camera() {
    let (width, depth) = (6857.0, 4314.0);
    let eye = Vec3::new(120.0, 8.0, -300.0);
    let mut items = vec![sea(width, depth, 20.0)];
    tile_water(eye, &mut items);
    let tiles = squares(&items);
    assert!(
        tiles.len() > 20 && tiles.len() < 400,
        "{} tiles",
        tiles.len()
    );

    // Together they cover the sea (to within a cell past its far edges),
    // and none overlaps another.
    let area: f32 = tiles
        .iter()
        .map(|(low, high, _)| (high - low).x * (high - low).y)
        .sum();
    assert!(area >= width * depth * 0.999, "{area}");
    assert!(area <= width * depth * 1.02, "{area}");
    for (i, a) in tiles.iter().enumerate() {
        for b in &tiles[i + 1..] {
            let overlap = (a.1.min(b.1) - a.0.max(b.0)).max(Vec2::ZERO);
            assert!(overlap.min_element() < 1e-2, "{a:?} and {b:?} overlap");
        }
    }

    // Under the camera the spacing is the finest (1 unit for waves 20
    // long), far off it's coarse, and it never grows faster than the
    // distance allows.
    let under = tiles
        .iter()
        .find(|(low, high, _)| {
            low.x <= eye.x && eye.x <= high.x && low.y <= eye.z && eye.z <= high.y
        })
        .unwrap();
    assert!((under.2 - 1.0).abs() < 1e-4, "{}", under.2);
    for (low, high, cell) in &tiles {
        let nearest = Vec2::new(eye.x, eye.z).clamp(*low, *high);
        let distance = (Vec2::new(eye.x, eye.z) - nearest).length_squared() + eye.y * eye.y;
        assert!(
            distance.sqrt() <= TILE_REACH * cell + 1e-3,
            "a tile of {cell} at {}",
            distance.sqrt()
        );
    }
    assert!(tiles.iter().any(|t| t.2 >= 63.9));
}

#[test]
fn tiles_next_to_each_other_differ_by_one_level_at_most() {
    let mut items = vec![sea(3000.0, 3000.0, 20.0)];
    tile_water(Vec3::new(-400.0, 3.0, 250.0), &mut items);
    let tiles = squares(&items);
    for (i, a) in tiles.iter().enumerate() {
        for b in &tiles[i + 1..] {
            let touch = a.1.min(b.1) - a.0.max(b.0);
            let shared = touch.x.max(touch.y) > 1e-2 && touch.x.min(touch.y).abs() < 1e-2;
            if shared {
                let ratio = a.2.max(b.2) / a.2.min(b.2);
                assert!(ratio <= 2.0 + 1e-4, "{a:?} next to {b:?}");
            }
        }
    }
}

#[test]
fn from_high_up_the_water_below_is_coarser() {
    let near = {
        let mut items = vec![sea(6000.0, 6000.0, 20.0)];
        tile_water(Vec3::new(0.0, 5.0, 0.0), &mut items);
        squares(&items).iter().map(|t| t.2).fold(f32::MAX, f32::min)
    };
    let high = {
        let mut items = vec![sea(6000.0, 6000.0, 20.0)];
        tile_water(Vec3::new(0.0, 400.0, 0.0), &mut items);
        squares(&items).iter().map(|t| t.2).fold(f32::MAX, f32::min)
    };
    assert!((near - 1.0).abs() < 1e-4, "{near}");
    assert!(high >= 3.9, "{high}");
}

#[test]
fn the_finest_spacing_matches_what_floats_ride() {
    use axcenity_core::water::waves::drawn_cell;
    for length in [3.0, 12.0, 20.0, 60.0] {
        let finest = tile_cell(length);
        // A big surface is drawn at `finest` near the camera, and
        // `core::water` takes the same spacing for its waves.
        assert_eq!(drawn_cell(6000.0 / WATER_GRID as f32, length), finest);
        // A small one keeps its stretched grid on both sides.
        assert_eq!(drawn_cell(finest, length), finest);
    }
}
