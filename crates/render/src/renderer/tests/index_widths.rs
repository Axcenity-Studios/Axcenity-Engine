//! Callers' meshes keep their indices 16 bits wide while every index fits
//! (up to 65,536 corners), as the built-in shapes do, which halves their
//! indices' video memory, and 32 bits wide past that: both draw the same.

use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};

use super::*;

/// A flat square facing +Z, filling the unit cube's front, cut into
/// `cuts` × `cuts` squares: `(cuts + 1)²` corners.
struct Grid {
    key: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Grid {
    fn new(key: u64, cuts: u32) -> Self {
        let side = cuts + 1;
        let mut positions = Vec::new();
        for row in 0..side {
            for column in 0..side {
                let (x, y) = (column as f32 / cuts as f32, row as f32 / cuts as f32);
                positions.push([x - 0.5, y - 0.5, 0.5]);
            }
        }
        let mut indices = Vec::new();
        for row in 0..cuts {
            for column in 0..cuts {
                let corner = row * side + column;
                let (right, up) = (corner + 1, corner + side);
                indices.extend([corner, right, up + 1, corner, up + 1, up]);
            }
        }
        Self {
            key,
            normals: vec![[0.0, 0.0, 1.0]; positions.len()],
            positions,
            indices,
        }
    }
}

impl MeshSource for Grid {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

/// `shape`, 4 studs wide, its front 3 studs ahead of the camera, lit by the
/// default sun.
fn ahead(shape: Shape) -> DrawList {
    let mut item = item(shape, Vec3::ZERO, 1.0);
    item.transform = Mat4::from_scale_rotation_translation(
        Vec3::splat(4.0),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -5.0),
    );
    list_of(vec![item])
}

#[test]
fn a_callers_mesh_has_16_bit_indices_up_to_65536_corners() {
    use wgpu::IndexFormat::{Uint16, Uint32};
    assert_eq!(gpu::index_format_for(4), Uint16);
    assert_eq!(gpu::index_format_for(65_536), Uint16);
    assert_eq!(gpu::index_format_for(65_537), Uint32);
    assert_eq!(gpu::index_bytes(&[1, 65_535], Uint16), [1, 0, 255, 255]);
    assert_eq!(
        gpu::index_bytes(&[1, 65_536], Uint32),
        [1, 0, 0, 0, 0, 0, 1, 0]
    );
}

#[test]
fn narrow_and_wide_indices_draw_the_same_and_narrow_ones_take_half() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let block = middle_of(&mut renderer, &ahead(Shape::Block));
    // 65,536 corners exactly, then one row and column more.
    let (small, large) = (Grid::new(0x16B1_7001, 255), Grid::new(0x16B1_7002, 256));
    assert_eq!(small.positions.len(), 65_536);
    let mut drawn = Vec::new();
    for (grid, wanted) in [
        (small, wgpu::IndexFormat::Uint16),
        (large, wgpu::IndexFormat::Uint32),
    ] {
        let key = grid.key;
        let corners = grid.positions.len() as u64;
        let before = renderer.stats().mesh_bytes;
        drawn.push(middle_of(
            &mut renderer,
            &ahead(Shape::Mesh(Arc::new(grid))),
        ));
        let Some(Cached { gpu: Some(gpu), .. }) = renderer.scene.custom_meshes.get(&key) else {
            panic!("mesh {key:x} wasn't uploaded");
        };
        assert_eq!(gpu.index_format, wanted);
        let width = if wanted == wgpu::IndexFormat::Uint16 {
            2
        } else {
            4
        };
        // Its corners and its indices (and its snow skirt's, after them,
        // which a flat square has along its edge), at that width.
        let (size, all) = (gpu.indices.size(), u64::from(gpu.cap_index_count));
        assert!(
            size >= all * width && size <= all * width + 2,
            "{size} bytes for {all} indices"
        );
        assert!(renderer.stats().mesh_bytes - before >= corners * 48);
    }
    assert_eq!(drawn[0], block, "16-bit indices draw the block's front");
    assert_eq!(drawn[1], block, "32-bit indices draw the block's front");
}
