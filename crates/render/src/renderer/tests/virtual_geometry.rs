//! Virtual geometry (VG2): a mesh with clusters is drawn by the camera as
//! the clusters fine enough for its size on screen, and looks as its full
//! mesh does.

use super::*;
use crate::clusters::{Cluster, ClusterGroup, ClusterMesh, ClusterNode, ErrorSphere, ORIGINAL};
use crate::renderer::lod::FADE_FRAMES;

/// Quads along each side of [`Grid`].
const SIDE: u32 = 16;
/// [`Grid`]'s triangles, and those of its simplest level.
const FULL: u64 = (SIDE * SIDE * 2) as u64;
const SIMPLEST: u64 = 2;

/// A square facing +Z across the unit cube, made of `SIDE` × `SIDE` quads,
/// in four clusters of four rows each, simplified to a cluster of its two
/// corner triangles: flat, so both levels look the same.
struct Grid {
    positions: Vec<[f32; 3]>,
    /// Across the square, 0 to 1, for a cut-out's texture.
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    clusters: Arc<ClusterMesh>,
    /// A simpler copy, drawn in its place far away while clusters are off.
    copy: Option<Arc<dyn MeshSource>>,
}

/// The grid's four corners as two triangles: its simpler copy.
struct Quad;

impl MeshSource for Quad {
    fn key(&self) -> u64 {
        7_701
    }
    fn positions(&self) -> &[[f32; 3]] {
        &[
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, 0.5, 0.5],
        ]
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[[0.0, 0.0, 1.0]; 4]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &[0, 1, 2, 0, 2, 3]
    }
}

impl Grid {
    fn new() -> Self {
        let corner = |x: u32, y: u32| y * (SIDE + 1) + x;
        let positions: Vec<[f32; 3]> = (0..=SIDE)
            .flat_map(|y| {
                (0..=SIDE).map(move |x| {
                    [
                        x as f32 / SIDE as f32 - 0.5,
                        y as f32 / SIDE as f32 - 0.5,
                        0.5,
                    ]
                })
            })
            .collect();
        let mut indices = Vec::new();
        for y in 0..SIDE {
            for x in 0..SIDE {
                let [a, b, c, d] = [
                    corner(x, y),
                    corner(x + 1, y),
                    corner(x + 1, y + 1),
                    corner(x, y + 1),
                ];
                indices.extend([a, b, c, a, c, d]);
            }
        }
        let sphere = |error| ErrorSphere {
            center: [0.0, 0.0, 0.5],
            radius: 0.71,
            error,
        };
        let rows = SIDE / 4;
        let mut clusters: Vec<Cluster> = (0..4)
            .map(|quarter| Cluster {
                first_index: quarter * rows * SIDE * 6,
                triangle_count: rows * SIDE * 2,
                vertex_count: (rows + 1) * (SIDE + 1),
                group: 0,
                refined: ORIGINAL,
                bounds: [0.0, (quarter as f32 + 0.5) / 4.0 - 0.5, 0.5, 0.52],
            })
            .collect();
        let mut cluster_indices = indices.clone();
        let [a, b, c, d] = [
            corner(0, 0),
            corner(SIDE, 0),
            corner(SIDE, SIDE),
            corner(0, SIDE),
        ];
        clusters.push(Cluster {
            first_index: cluster_indices.len() as u32,
            triangle_count: 2,
            vertex_count: 4,
            group: 1,
            refined: 0,
            bounds: [0.0, 0.0, 0.5, 0.71],
        });
        cluster_indices.extend([a, b, c, a, c, d]);
        // Replacing the full mesh with its corners is taken to be off by
        // 0.05: over a pixel up close, well under one far away.
        let clusters = ClusterMesh {
            clusters,
            groups: vec![
                ClusterGroup {
                    depth: 0,
                    simplified: sphere(0.05),
                },
                ClusterGroup {
                    depth: 1,
                    simplified: sphere(f32::MAX),
                },
            ],
            nodes: vec![
                ClusterNode {
                    bounds: sphere(0.05),
                    group: 0,
                    first_child: 0,
                    child_count: 0,
                },
                ClusterNode {
                    bounds: sphere(f32::MAX),
                    group: 1,
                    first_child: 0,
                    child_count: 0,
                },
            ],
            indices: cluster_indices,
            levels: 2,
            vertex_count: (SIDE + 1) * (SIDE + 1),
        };
        let uvs = positions.iter().map(|p| [p[0] + 0.5, 0.5 - p[1]]).collect();
        Self {
            positions,
            uvs,
            indices,
            clusters: Arc::new(clusters),
            copy: None,
        }
    }

    /// The grid with a simpler copy.
    fn with_copy() -> Self {
        Self {
            copy: Some(Arc::new(Quad)),
            ..Self::new()
        }
    }
}

impl MeshSource for Grid {
    fn key(&self) -> u64 {
        7_700
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        static NORMALS: [[f32; 3]; ((SIDE + 1) * (SIDE + 1)) as usize] =
            [[0.0, 0.0, 1.0]; ((SIDE + 1) * (SIDE + 1)) as usize];
        &NORMALS
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
    fn clusters(&self) -> Option<&Arc<ClusterMesh>> {
        Some(&self.clusters)
    }
    fn lod_count(&self) -> usize {
        usize::from(self.copy.is_some())
    }
    fn lod(&self, level: usize) -> Option<&Arc<dyn MeshSource>> {
        self.copy.as_ref().filter(|_| level == 1)
    }
}

/// A device that draws clusters (indirect draws from an instance), or
/// `None` where the GPU can't.
fn cluster_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = crate::adapters::instance();
    let adapter = pollster::block_on(crate::adapters::adapter(&instance, None)).ok()?;
    let mut descriptor = crate::adapters::small_gpu();
    crate::adapters::with_ray_queries(&adapter, &mut descriptor);
    if !descriptor
        .required_features
        .contains(wgpu::Features::INDIRECT_FIRST_INSTANCE)
    {
        return None;
    }
    pollster::block_on(adapter.request_device(&descriptor)).ok()
}

/// A glowing white item of the grid, `distance` units straight ahead, on
/// a black sky with shadows off.
fn grid_at(grid: &Arc<Grid>, distance: f32, id: u64) -> DrawList {
    let mut list = list_of(vec![DrawItem {
        shape: Shape::Mesh(grid.clone()),
        transform: Mat4::from_translation(Vec3::new(0.0, 0.0, -distance)),
        material: Material {
            base_color: [0.0; 3],
            emissive: [1.0; 3],
            ..Material::default()
        },
        id,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    list.shadows.enabled = false;
    list.sun.intensity = 0.0;
    list
}

/// A renderer of `size` square. One renderer draws both ways (clusters
/// turned on and off), as a software GPU makes each one's pipelines
/// slowly and with gigabytes of memory.
fn renderer(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    size: u32,
    occlusion: crate::AmbientOcclusion,
) -> TextureRenderer {
    let mut renderer = TextureRenderer::new(device, queue, size, size);
    renderer.set_graphics(&with_occlusion(occlusion));
    renderer
}

/// Draws `list` a few frames, as the background uploads may take one,
/// with clusters `on` or off, and gives the last frame's stats and picture.
fn settled(
    renderer: &mut TextureRenderer,
    list: &DrawList,
    on: bool,
) -> (crate::RenderStats, Vec<u8>) {
    renderer.scene.virtual_geometry.on = on;
    for _ in 0..=FADE_FRAMES {
        renderer.render(list).unwrap();
    }
    (renderer.stats(), renderer.read_pixels())
}

#[test]
fn a_near_item_draws_its_full_clusters_and_a_far_one_its_simplest() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::new());
    let size = 64;
    let mut renderer = renderer((&device, &queue), size, crate::AmbientOcclusion::Off);
    for (distance, triangles, clusters) in [(2.0, FULL, 4), (10.0, SIMPLEST, 1), (2.0, FULL, 4)] {
        let list = grid_at(&grid, distance, 1);
        let (stats, clustered) = settled(&mut renderer, &list, true);
        assert_eq!(stats.triangles, triangles, "at {distance}");
        assert_eq!(stats.cluster_items, 1, "at {distance}");
        assert_eq!(stats.clusters_drawn, clusters, "at {distance}");
        // The full mesh's four clusters lie one after another: one draw.
        assert_eq!(stats.cluster_draws, 1, "at {distance}");
        let (stats, plain) = settled(&mut renderer, &list, false);
        assert_eq!(stats.triangles, FULL, "the full mesh, at {distance}");
        assert_eq!(stats.cluster_items, 0);
        assert!(
            clustered.chunks(4).any(|pixel| pixel[0] == 255),
            "the square is drawn at {distance}"
        );
        assert_eq!(clustered, plain, "the same picture at {distance}");
    }
}

#[test]
fn clusters_drawn_in_the_prepass_keep_the_picture() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::new());
    let size = 64;
    let mut renderer = renderer((&device, &queue), size, crate::AmbientOcclusion::High);
    for distance in [2.0, 10.0] {
        let list = grid_at(&grid, distance, 1);
        let (stats, a) = settled(&mut renderer, &list, true);
        assert!(stats.prepass_draws > 0, "a prepass is drawn");
        assert_eq!(stats.cluster_items, 1);
        let (_, b) = settled(&mut renderer, &list, false);
        assert!(
            a.chunks(4).any(|pixel| pixel[0] == 255),
            "the square is drawn at {distance}"
        );
        let differing = a
            .chunks(4)
            .zip(b.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 2))
            .count();
        assert_eq!(differing, 0, "at {distance}");
    }
}

#[test]
fn a_moving_clustered_item_draws_its_motion_with_its_clusters() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::new());
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    // TAA keeps the prepass and the motion pass; nothing else that would
    // make more pipelines on a software GPU.
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Taa),
        motion_blur: Some(crate::MotionBlurQuality::Off),
        volumetric_fog: Some(false),
        ..with_occlusion(crate::AmbientOcclusion::Off)
    });
    let mut list = grid_at(&grid, 2.0, 1);
    for frame in 0..6 {
        list.items[0].transform = Mat4::from_translation(Vec3::new(frame as f32 * 0.05, 0.0, -2.0));
        renderer.render(&list).unwrap();
    }
    let stats = renderer.stats();
    assert_eq!(stats.cluster_items, 1);
    assert!(stats.motion_draws > 0, "its motion is drawn");
}

/// What the culling kept last frame: phase 1's clusters and phase 2's.
fn kept(renderer: &TextureRenderer, (device, queue): (&wgpu::Device, &wgpu::Queue)) -> (u32, u32) {
    let culling = renderer.scene.virtual_geometry.culling.as_ref();
    culling.map_or((0, 0), |culling| culling.kept(device, queue))
}

#[test]
fn clusters_behind_a_wall_are_culled_and_drawn_the_frame_it_moves_away() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::new());
    let mut renderer = renderer((&device, &queue), 64, crate::AmbientOcclusion::High);
    if !super::super::cluster_culling::available(&device) {
        eprintln!("skipped: no GPU here culls clusters");
        return;
    }
    // Off by default (`AXCENITY_CLUSTER_CULLING` turns it on).
    renderer.scene.virtual_geometry.culling =
        Some(super::super::cluster_culling::ClusterCulling::new(&device));
    // A black wall between the camera and the white grid, then moved off
    // to the side.
    let with_wall = |x: f32| {
        let mut list = grid_at(&grid, 2.5, 1);
        list.items.push(DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::new(3.0, 3.0, 0.1),
                glam::Quat::IDENTITY,
                Vec3::new(x, 0.0, -1.5),
            ),
            material: Material {
                base_color: [0.0; 3],
                ..Material::default()
            },
            id: 2,
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        });
        list
    };
    let (hidden, shown) = (with_wall(0.0), with_wall(20.0));
    let (stats, _) = settled(&mut renderer, &hidden, true);
    assert_eq!(
        stats.cluster_items, 1,
        "the grid is in view, behind the wall"
    );
    assert_eq!(
        kept(&renderer, (&device, &queue)),
        (0, 0),
        "every cluster hidden"
    );
    // The frame the wall moves, last frame's depth still hides the grid,
    // and this frame's shows it: phase 2 draws it.
    renderer.render(&shown).unwrap();
    assert_eq!(kept(&renderer, (&device, &queue)), (0, 4));
    let revealed = renderer.read_pixels();
    renderer.render(&shown).unwrap();
    assert_eq!(
        kept(&renderer, (&device, &queue)),
        (4, 0),
        "seen last frame"
    );
    // The same picture as with nothing culled.
    let culling = renderer.scene.virtual_geometry.culling.take();
    let (_, unculled) = settled(&mut renderer, &shown, true);
    renderer.scene.virtual_geometry.culling = culling;
    assert!(
        unculled.chunks(4).any(|pixel| pixel[0] == 255),
        "the grid shows"
    );
    assert_eq!(revealed, unculled, "nothing pops in");
}

#[test]
fn a_clustered_caster_casts_its_cut_with_the_same_shadow() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::new());
    let mut renderer = renderer((&device, &queue), 64, crate::AmbientOcclusion::Off);
    // The grid, lit by the sun behind the camera, casts its shadow on a
    // white wall behind it.
    let mut list = list_of(vec![
        DrawItem {
            shape: Shape::Mesh(grid.clone()),
            transform: Mat4::from_translation(Vec3::new(0.0, 0.0, -2.5)),
            id: 1,
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        },
        DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::new(5.0, 5.0, 0.1),
                glam::Quat::IDENTITY,
                Vec3::new(0.0, 0.0, -4.0),
            ),
            id: 2,
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        },
    ]);
    list.sun.direction = Vec3::new(0.3, 0.2, 1.0).normalize();
    let (stats, clustered) = settled(&mut renderer, &list, true);
    assert!(
        stats.shadow_clusters_drawn > 0,
        "the sun's views cut the grid"
    );
    let (stats, plain) = settled(&mut renderer, &list, false);
    assert_eq!(stats.shadow_clusters_drawn, 0);
    assert_eq!(clustered, plain, "the same shadow");
    list.shadows.enabled = false;
    let (_, unshadowed) = settled(&mut renderer, &list, true);
    assert_ne!(clustered, unshadowed, "the grid casts a shadow");
}

#[test]
fn a_far_item_draws_its_page_and_its_full_mesh_comes_once_a_cut_wants_it() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::with_copy());
    let mut renderer = renderer((&device, &queue), 128, crate::AmbientOcclusion::Off);
    let full_on_gpu = |renderer: &TextureRenderer| {
        (renderer.scene.custom_meshes.get(&7_700)).is_some_and(|cached| cached.gpu.is_some())
    };
    // Far away it's drawn at its copy's level: its page's coarse cluster
    // is enough, so the full mesh never goes up.
    let far = grid_at(&grid, 10.0, 1);
    let (stats, paged) = settled(&mut renderer, &far, true);
    assert_eq!(stats.cluster_page_items, 1);
    assert_eq!((stats.clusters_drawn, stats.triangles), (1, SIMPLEST));
    assert!(!full_on_gpu(&renderer), "only the page is on the GPU");
    let (_, copied) = settled(&mut renderer, &far, false);
    assert!(
        paged.chunks(4).any(|pixel| pixel[0] == 255),
        "the square is drawn"
    );
    assert_eq!(paged, copied, "the same picture as its copy");
    // Nearer, still at its copy's level, its cut wants the full clusters:
    // held at the page's for a frame, then drawn from the full mesh.
    let nearer = grid_at(&grid, 4.0, 1);
    let (stats, _) = settled(&mut renderer, &nearer, true);
    assert!(full_on_gpu(&renderer), "the full mesh went up");
    assert_eq!(stats.cluster_page_items, 0);
    assert_eq!((stats.clusters_drawn, stats.triangles), (4, FULL));
}

/// A cut-out (CA3) is drawn as clusters through its holes, by the camera
/// and in the sun's shadow, with the same picture as its full mesh.
#[test]
fn a_clustered_cut_out_draws_and_casts_through_its_holes() {
    let Some((device, queue)) = cluster_device() else {
        eprintln!("skipped: no GPU here draws clusters");
        return;
    };
    let grid = Arc::new(Grid::new());
    let mut renderer = renderer((&device, &queue), 64, crate::AmbientOcclusion::Off);
    // A checker of holes, four squares a side.
    let holes = super::card_set::Made::shared(0xca3, 32, |x, y| {
        let open = (x / 8 + y / 8) % 2 == 0;
        [255, 255, 255, if open { 0 } else { 255 }]
    });
    let cut_out = Material {
        base_color_texture: Some(holes),
        alpha_cutoff: 0.5,
        ..Material::default()
    };
    let mut list = list_of(vec![
        DrawItem {
            shape: Shape::Mesh(grid.clone()),
            transform: Mat4::from_translation(Vec3::new(0.0, 0.0, -2.5)),
            material: cut_out,
            id: 1,
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        },
        DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::new(5.0, 5.0, 0.1),
                glam::Quat::IDENTITY,
                Vec3::new(0.0, 0.0, -4.0),
            ),
            id: 2,
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        },
    ]);
    list.sun.direction = Vec3::new(0.3, 0.2, 1.0).normalize();
    let (stats, clustered) = settled(&mut renderer, &list, true);
    assert_eq!(stats.cluster_items, 1, "the camera draws its clusters");
    assert!(stats.shadow_clusters_drawn > 0, "the sun's views cut it");
    let (stats, plain) = settled(&mut renderer, &list, false);
    assert_eq!(stats.cluster_items, 0);
    assert_eq!(clustered, plain, "the same picture and shadow");
    // The holes show the wall: neither all the card nor all the wall.
    list.items[0].material.base_color_texture = None;
    list.items[0].material.alpha_cutoff = 0.0;
    let (_, whole) = settled(&mut renderer, &list, true);
    assert_ne!(clustered, whole, "it's cut out");
}
