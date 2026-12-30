//! The editor's measuring grid: lines on a surface, hidden by what's in
//! front of them, and nothing at all when the list has none.

use super::*;
use crate::GridPlane;

const SIZE: u32 = 128;

fn block(size: Vec3, position: Vec3) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: [0.8; 3],
            roughness: 1.0,
            ..Material::default()
        },
        ..big_block()
    }
}

fn floor_list(with_cover: bool) -> DrawList {
    let mut items = vec![block(
        Vec3::new(200.0, 1.0, 200.0),
        Vec3::new(0.0, -0.5, 0.0),
    )];
    if with_cover {
        items.push(block(Vec3::new(40.0, 1.0, 40.0), Vec3::new(0.0, 5.0, 0.0)));
    }
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 20.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 70.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.6;
    list.shadows.enabled = false;
    list
}

fn grid() -> GridPlane {
    GridPlane {
        height: 0.002,
        min: [-100.0, -100.0],
        max: [100.0, 100.0],
        spacing: 1.0,
        major_every: 10.0,
        fade_distance: 0.0,
        color: [0.0; 3],
        strength: 1.0,
        tint: None,
        cuts: [[0.0; 4]; crate::GRID_CUTS],
        on_terrain: false,
    }
}

fn pixels(device: &wgpu::Device, queue: &wgpu::Queue, list: &DrawList) -> Vec<u8> {
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(x, y)| x.iter().zip(y.iter()).any(|(p, q)| p.abs_diff(*q) > 8))
        .count()
}

#[test]
fn a_grid_draws_lines_on_the_surface_it_lies_on() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let plain = floor_list(false);
    let mut with_grid = plain.clone();
    with_grid.grid = Some(grid());
    let (without, with) = (
        pixels(&device, &queue, &plain),
        pixels(&device, &queue, &with_grid),
    );
    let total = (SIZE * SIZE) as usize;
    let changed = differing(&without, &with);
    assert!(changed > total / 50, "only {changed} pixels show lines");
    assert!(changed < total / 2, "{changed} pixels changed: not lines");
}

#[test]
fn a_part_in_front_of_the_grid_hides_it() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let plain = floor_list(true);
    let mut with_grid = plain.clone();
    with_grid.grid = Some(grid());
    // The cover fills the view from this close, so no line shows.
    assert_eq!(
        differing(
            &pixels(&device, &queue, &plain),
            &pixels(&device, &queue, &with_grid)
        ),
        0
    );
}

#[test]
fn a_grid_stops_at_its_edges() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let plain = floor_list(false);
    let mut with_grid = plain.clone();
    with_grid.grid = Some(GridPlane {
        min: [100.0, 100.0],
        max: [110.0, 110.0],
        ..grid()
    });
    assert_eq!(
        differing(
            &pixels(&device, &queue, &plain),
            &pixels(&device, &queue, &with_grid)
        ),
        0
    );
}

#[test]
fn a_grid_leaves_out_its_cuts() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let plain = floor_list(false);
    let mut cut_away = plain.clone();
    let mut cuts = [[0.0; 4]; crate::GRID_CUTS];
    cuts[2] = [-100.0, -100.0, 100.0, 100.0];
    cut_away.grid = Some(GridPlane { cuts, ..grid() });
    assert_eq!(
        differing(
            &pixels(&device, &queue, &plain),
            &pixels(&device, &queue, &cut_away)
        ),
        0
    );
}

/// A low view down the grid's middle, at a person's eye height, with a
/// slab `thick` units thick lying on the floor all over it if `thick` is
/// above 0.
fn low_view(thick: f32) -> DrawList {
    let mut items = vec![block(
        Vec3::new(400.0, 1.0, 400.0),
        Vec3::new(0.0, -0.5, 0.0),
    )];
    if thick > 0.0 {
        items.push(block(
            Vec3::new(400.0, thick, 400.0),
            Vec3::new(0.0, thick / 2.0, 0.0),
        ));
    }
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 1.7, 0.0),
        look_at: Vec3::new(0.0, 0.0, 60.0),
        fov_y_degrees: 70.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.6;
    list.shadows.enabled = false;
    list
}

#[test]
fn seen_low_a_grid_shows_on_its_surface_but_not_over_a_road_lying_on_it() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let with_grid = |mut list: DrawList| {
        list.grid = Some(grid());
        list
    };
    // On its own surface the lines win, from near to far.
    let plain = low_view(0.0);
    let total = (SIZE * SIZE) as usize;
    let changed = differing(
        &pixels(&device, &queue, &plain),
        &pixels(&device, &queue, &with_grid(plain.clone())),
    );
    assert!(changed > total / 100, "only {changed} pixels show lines");
    // A road's asphalt stands 0.06 over its ground: no line shows on it.
    // A pull toward the camera that grew with the slope drew them there.
    let road = low_view(0.06);
    assert_eq!(
        differing(
            &pixels(&device, &queue, &road),
            &pixels(&device, &queue, &with_grid(road.clone()))
        ),
        0
    );
}

#[cfg(feature = "debug-views")]
#[test]
fn the_grid_shows_in_the_sketch_view_in_the_color_it_is_given() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let sketch = |list: &DrawList| {
        let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
        renderer.set_debug_view(Some(crate::DebugView::Sketch));
        renderer.set_sketch_style(crate::SketchStyle::BLUEPRINT);
        renderer.render(list).unwrap();
        renderer.read_pixels()
    };
    let plain = floor_list(false);
    let mut with_grid = plain.clone();
    // The editor gives it the paper's ink: white on Blueprint.
    with_grid.grid = Some(GridPlane {
        color: [1.0; 3],
        ..grid()
    });
    let (without, with) = (sketch(&plain), sketch(&with_grid));
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let folder = std::path::Path::new(&folder);
        std::fs::write(folder.join("sketch-grid-without.rgba"), &without).unwrap();
        std::fs::write(folder.join("sketch-grid-with.rgba"), &with).unwrap();
    }
    let total = (SIZE * SIZE) as usize;
    let changed = differing(&without, &with);
    // Seen from above, every metre's line is a few pixels apart.
    assert!(changed > total / 50, "only {changed} pixels show lines");
    // The lines are lighter than the blue clay, bar the axes' own colors.
    let sum = |p: &[u8]| p[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
    let lighter = without
        .chunks(4)
        .zip(with.chunks(4))
        .filter(|(a, b)| sum(b) > sum(a) + 24)
        .count();
    assert!(
        lighter * 10 > changed * 8,
        "{lighter} of {changed} lines are lighter"
    );
}

/// Hills 3 units high, 20 units across, in 1-unit cells.
struct Hills;

const HILL_CELLS: usize = 20;

impl MeshSource for Hills {
    fn key(&self) -> u64 {
        9002
    }
    fn positions(&self) -> &[[f32; 3]] {
        static AT: std::sync::OnceLock<Vec<[f32; 3]>> = std::sync::OnceLock::new();
        AT.get_or_init(|| {
            let mut at = Vec::new();
            for z in 0..=HILL_CELLS {
                for x in 0..=HILL_CELLS {
                    let (x, z) = (x as f32 - 10.0, z as f32 - 10.0);
                    at.push([x, 3.0 * (x / 3.0).sin() * (z / 4.0).cos(), z]);
                }
            }
            at
        })
    }
    fn normals(&self) -> &[[f32; 3]] {
        static UP: std::sync::OnceLock<Vec<[f32; 3]>> = std::sync::OnceLock::new();
        UP.get_or_init(|| vec![[0.0, 1.0, 0.0]; (HILL_CELLS + 1) * (HILL_CELLS + 1)])
    }
    fn uvs(&self) -> &[[f32; 2]] {
        static UV: std::sync::OnceLock<Vec<[f32; 2]>> = std::sync::OnceLock::new();
        UV.get_or_init(|| vec![[0.0, 0.0]; (HILL_CELLS + 1) * (HILL_CELLS + 1)])
    }
    fn indices(&self) -> &[u32] {
        static INDICES: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
        INDICES.get_or_init(|| {
            let row = (HILL_CELLS + 1) as u32;
            let mut out = Vec::new();
            for z in 0..HILL_CELLS as u32 {
                for x in 0..HILL_CELLS as u32 {
                    let a = z * row + x;
                    out.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
                }
            }
            out
        })
    }
}

/// Hilly terrain seen from above, with a block over all of it if `covered`.
fn terrain_list(covered: bool) -> DrawList {
    let layers = Arc::new(crate::TerrainLayers {
        id: 1,
        key: 1,
        layers: vec![crate::TerrainLayer {
            color: [0.3, 0.5, 0.2],
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-10.0, -10.0],
        grid_cell: [1.0, 1.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let hills = DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Hills)),
        transform: Mat4::IDENTITY,
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(10, [255, 0, 0, 0])),
                    Arc::new(Weights(11, [0; 4])),
                ],
                ground: None,
            }),
            ..Material::default()
        },
        ..block(Vec3::ONE, Vec3::ZERO)
    };
    let mut items = vec![hills];
    if covered {
        items.push(block(Vec3::new(40.0, 1.0, 40.0), Vec3::new(0.0, 6.0, 0.0)));
    }
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 14.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.6;
    list.shadows.enabled = false;
    list
}

/// The grid on terrain, its flat lines all cut away.
fn on_terrain(on_terrain: bool) -> GridPlane {
    let mut cuts = [[0.0; 4]; crate::GRID_CUTS];
    cuts[0] = [-100.0, -100.0, 100.0, 100.0];
    GridPlane {
        cuts,
        on_terrain,
        ..grid()
    }
}

#[test]
fn on_terrain_the_lines_lie_on_its_own_surface_and_hide_under_what_covers_it() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let shown = |list: &DrawList, grid: GridPlane| {
        let mut with_grid = list.clone();
        with_grid.grid = Some(grid);
        differing(
            &pixels(&device, &queue, list),
            &pixels(&device, &queue, &with_grid),
        )
    };
    let hills = terrain_list(false);
    let total = (SIZE * SIZE) as usize;
    // On the hills, above and below the flat grid's height alike.
    let changed = shown(&hills, on_terrain(true));
    assert!(changed > total / 50, "only {changed} pixels show lines");
    assert!(changed < total / 2, "{changed} pixels changed: not lines");
    // Not asked for, nothing.
    assert_eq!(shown(&hills, on_terrain(false)), 0);
    // A part over the terrain hides them.
    assert_eq!(shown(&terrain_list(true), on_terrain(true)), 0);
}
