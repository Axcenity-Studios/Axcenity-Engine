//! A face's wrinkles (`SkinShading::wrinkles`): a posed skin whose weights
//! are all 0, or that has none, draws exactly as one without a wrinkle
//! map; a region's weight tilts and darkens only that region's skin.

use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, Quality};
use crate::{GraphicsSettings, Shading, Skin, SkinShading, WRINKLE_REGIONS, Wrinkles};

/// The frame size, square.
const SIZE: u32 = 64;

/// A texture of its own key.
struct Map {
    key: u64,
    size: u32,
    rgba: Vec<u8>,
}

impl TextureSource for Map {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        (self.size, self.size)
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

fn map(key: u64, size: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> Arc<dyn TextureSource> {
    let rgba = (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .flat_map(|(x, y)| texel(x, y))
        .collect();
    Arc::new(Map { key, size, rgba })
}

/// A unit square facing +Z with one joint (so it's posed), its texture's
/// U along +X.
struct FaceSquare;

impl MeshSource for FaceSquare {
    fn key(&self) -> u64 {
        0x3a1e_f00d
    }
    fn positions(&self) -> &[[f32; 3]] {
        &[
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.5, 0.5, 0.0],
        ]
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[[0.0, 0.0, 1.0]; 4]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &[[1.0, 0.0, 0.0, 1.0]; 4]
    }
    fn indices(&self) -> &[u32] {
        &[0, 1, 2, 0, 2, 3]
    }
    fn skin_joints(&self) -> &[[u16; 4]] {
        &[[0; 4]; 4]
    }
    fn skin_weights(&self) -> &[[f32; 4]] {
        &[[1.0, 0.0, 0.0, 0.0]; 4]
    }
}

/// A wrinkle map: its left half region 0, tilted toward +X at full
/// strength with no crease; its right half region 1 (the left side's
/// partner), flat with a crease taking half the light.
fn wrinkle_map() -> Arc<dyn TextureSource> {
    map(0x3a1e_0001, 8, |x, _| {
        if x < 4 {
            [255, 128, 15, 0]
        } else {
            [128, 128, 30, 128]
        }
    })
}

/// The square filling most of the frame, skin with a flat normal map, a
/// wrinkle map if `wrinkled`, and posed with `weights`; lit by a sun from
/// the front right. Its pixels.
fn draw(
    renderer: &mut TextureRenderer,
    wrinkled: bool,
    weights: Option<[f32; WRINKLE_REGIONS]>,
) -> Vec<u8> {
    let mut skin = Skin::new(vec![Mat4::IDENTITY]);
    skin.set_wrinkles(weights.as_ref());
    let mut square = item(
        Shape::Mesh(Arc::new(FaceSquare)),
        Vec3::new(0.0, 0.0, -1.2),
        1.0,
    );
    square.casts_shadow = false;
    square.skin = Some(Arc::new(skin));
    square.material = Material {
        base_color: [0.7, 0.6, 0.55],
        roughness: 0.7,
        shading: Shading::Skin(SkinShading {
            wrinkles: wrinkled.then(|| Wrinkles {
                map: wrinkle_map(),
                slope: 1.0,
            }),
            ..SkinShading::default()
        }),
        ..Material::default()
    };
    square.material.maps.normal = Some(NormalMap {
        texture: map(0x3a1e_0002, 4, |_, _| [128, 128, 255, 255]),
        scale: 1.0,
        flip_green: false,
    });
    let mut list = list_of(vec![square]);
    list.sun.direction = Vec3::new(0.8, 0.0, 0.6);
    list.sun.intensity = 1.5;
    list.ambient.intensity = 0.3;
    list.shadows.enabled = false;
    // No glow spilling from one half onto the other.
    list.post.bloom_enabled = false;
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

/// The summed colour of the pixels in a band of columns across the middle
/// rows.
fn band(pixels: &[u8], columns: std::ops::Range<u32>) -> u32 {
    let mut sum = 0;
    for y in SIZE / 4..SIZE * 3 / 4 {
        for x in columns.clone() {
            let at = ((y * SIZE + x) * 4) as usize;
            sum += pixels[at..at + 3]
                .iter()
                .map(|&c| u32::from(c))
                .sum::<u32>();
        }
    }
    sum
}

fn same_in(a: &[u8], b: &[u8], columns: std::ops::Range<u32>) -> bool {
    (SIZE / 4..SIZE * 3 / 4).all(|y| {
        columns.clone().all(|x| {
            let at = ((y * SIZE + x) * 4) as usize;
            a[at..at + 4] == b[at..at + 4]
        })
    })
}

fn weights(region: usize) -> Option<[f32; WRINKLE_REGIONS]> {
    let mut weights = [0.0; WRINKLE_REGIONS];
    weights[region] = 1.0;
    Some(weights)
}

#[test]
fn a_faces_wrinkles_show_by_region_and_not_at_all_without_weights() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    let plain = draw(&mut renderer, false, None);
    // Away from the middle, where the regions meet, and from the square's
    // edges, where its texture coordinates run past 0 and 1 into the other
    // half (the map repeats). The square spans about 38 of the 64 columns.
    let (left, right) = (SIZE / 4..SIZE / 2 - 4, SIZE / 2 + 4..SIZE * 3 / 4);
    assert!(band(&plain, left.clone()) > 0, "the square is drawn");

    // A wrinkle map with no weights, or all at 0, changes nothing at all.
    assert_eq!(draw(&mut renderer, true, None), plain, "no weights");
    assert_eq!(
        draw(&mut renderer, true, Some([0.0; WRINKLE_REGIONS])),
        plain,
        "weights 0"
    );
    // Nor do weights on a skin without a map.
    assert_eq!(
        draw(&mut renderer, false, weights(0)),
        plain,
        "weights, no map"
    );

    // Region 0 tilts its own skin toward the sun, and only its own.
    let tilted = draw(&mut renderer, true, weights(0));
    eprintln!(
        "left {} -> {}, right {} -> {}",
        band(&plain, left.clone()),
        band(&tilted, left.clone()),
        band(&plain, right.clone()),
        band(&tilted, right.clone())
    );
    assert!(band(&tilted, left.clone()) > band(&plain, left.clone()) * 21 / 20);
    assert!(
        same_in(&tilted, &plain, right.clone()),
        "region 1 untouched"
    );

    // Region 1's crease darkens its own skin, and only its own.
    let creased = draw(&mut renderer, true, weights(1));
    eprintln!(
        "creased right {} -> {}",
        band(&plain, right.clone()),
        band(&creased, right.clone())
    );
    assert!(band(&creased, right.clone()) * 10 < band(&plain, right.clone()) * 8);
    assert!(
        same_in(&creased, &plain, left.clone()),
        "region 0 untouched"
    );

    // Half the weight, about half the darkening.
    let mut half = [0.0; WRINKLE_REGIONS];
    half[1] = 0.5;
    let halfway = band(&draw(&mut renderer, true, Some(half)), right.clone());
    assert!(halfway < band(&plain, right.clone()) && halfway > band(&creased, right.clone()));
}
