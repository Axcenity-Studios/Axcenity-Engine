//! Hardware ray tracing's scene (renderer/ray_tracing.rs): built only while
//! something traces rays, rebuilt only when an item changes, within the ray
//! tracing distance, and nothing at all on a GPU without ray queries.

use super::*;

fn skipped() {
    eprintln!("skipped: no GPU with hardware ray tracing on this machine");
}

#[test]
fn a_device_with_ray_queries_says_so_and_one_without_does_not() {
    if let Some((device, queue)) = test_device() {
        let renderer = TextureRenderer::new(&device, &queue, 16, 16);
        assert!(!renderer.capabilities().ray_queries);
    }
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let renderer = TextureRenderer::new(&device, &queue, 16, 16);
    assert!(renderer.capabilities().ray_queries);
    assert!(renderer.graphics().ray_queries);
}

#[test]
fn nothing_is_built_while_nothing_traces_rays() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    renderer.render(&list_of(vec![big_block()])).unwrap();
    assert_eq!(
        renderer.stats().ray_tracing,
        crate::RayTracingStats::default()
    );
}

/// A frame that traces nothing while a ray traced effect is still on (ray
/// traced shadows, with the world's shadows off for a moment, as water
/// leaving the list did for its reflections) keeps the meshes' BLASes, so
/// the next frame that traces builds none of them again: Desert Homestead
/// spent 4,026 ms building its 1,495. With every effect off they're freed.
#[test]
fn a_frame_that_traces_nothing_keeps_the_meshes_built_while_an_effect_is_on() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    let traced = crate::GraphicsSettings {
        ray_traced_shadows: Some(crate::RayTracedShadows::High),
        ..msaa_default()
    };
    renderer.set_graphics(&traced);
    let mut list = list_of(vec![
        big_block(),
        item(Shape::Sphere, Vec3::new(2.0, 0.0, -4.0), 1.0),
    ]);
    list.shadows.enabled = true;
    renderer.render(&list).unwrap();
    let first = renderer.stats().ray_tracing;
    assert_eq!((first.meshes, first.meshes_built), (2, 2), "{first:?}");

    // Nothing traces: the frame shows no ray traced scene...
    list.shadows.enabled = false;
    renderer.render(&list).unwrap();
    assert_eq!(
        renderer.stats().ray_tracing,
        crate::RayTracingStats::default()
    );
    // ...but the next one that traces has its meshes built already.
    list.shadows.enabled = true;
    renderer.render(&list).unwrap();
    let back = renderer.stats().ray_tracing;
    assert_eq!((back.meshes, back.meshes_built), (2, 0), "{back:?}");
    assert_eq!(back.instances, 2);

    // Every ray traced effect off: freed, and built afresh when one is
    // turned on again.
    renderer.set_graphics(&msaa_default());
    renderer.render(&list).unwrap();
    assert!(renderer.scene.ray_scene.is_none());
    assert!(renderer.scene.parked_ray_scene.is_none());
    renderer.set_graphics(&traced);
    renderer.render(&list).unwrap();
    let again = renderer.stats().ray_tracing;
    assert_eq!((again.meshes, again.meshes_built), (2, 2), "{again:?}");
}

#[cfg(feature = "debug-views")]
mod ray_hits {
    use super::*;
    use crate::DebugView;

    fn pixel(pixels: &[u8], size: usize, x: usize, y: usize) -> [u8; 3] {
        pixels[(y * size + x) * 4..][..3].try_into().unwrap()
    }

    /// Each mesh's BLAS is copied into a compacted one a few frames after
    /// it's built (`Compaction` in ray_tracing.rs), which takes its place
    /// in the TLAS: rays find exactly what they found before.
    #[test]
    fn meshes_blases_are_compacted_and_rays_find_the_same() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_debug_view(Some(DebugView::RayHits));
        let list = list_of(vec![
            big_block(),
            item(Shape::Sphere, Vec3::new(2.0, 0.0, -4.0), 1.0),
        ]);
        renderer.render(&list).unwrap();
        let built = renderer.read_pixels();
        assert_eq!(renderer.stats().ray_tracing.meshes_compacted, 0);
        let mut compacted = renderer.stats().ray_tracing;
        for _ in 0..8 {
            renderer.render(&list).unwrap();
            compacted = renderer.stats().ray_tracing;
            if compacted.meshes_compacted == compacted.meshes {
                break;
            }
        }
        if crate::renderer::ray_tracing::compaction_on() {
            assert_eq!(compacted.meshes_compacted, 2, "{compacted:?}");
        }
        // Once compacted, nothing is built or swapped again.
        renderer.render(&list).unwrap();
        assert!(!renderer.stats().ray_tracing.rebuilt);
        assert_eq!(renderer.read_pixels(), built);
    }

    #[test]
    fn the_scene_is_rebuilt_only_when_an_item_changes_and_freed_after() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_debug_view(Some(DebugView::RayHits));
        let mut list = list_of(vec![
            big_block(),
            item(Shape::Sphere, Vec3::new(2.0, 0.0, -4.0), 1.0),
        ]);
        renderer.render(&list).unwrap();
        let first = renderer.stats().ray_tracing;
        assert_eq!(first.instances, 2, "{first:?}");
        assert_eq!(first.meshes, 2, "a block and a ball: {first:?}");
        assert!(first.triangles > 12, "{first:?}");
        assert!(first.rebuilt);

        // The same items again: nothing to build.
        renderer.render(&list).unwrap();
        assert!(!renderer.stats().ray_tracing.rebuilt);

        // One moves: the TLAS is built again, the meshes aren't.
        list.items[1].transform = Mat4::from_translation(Vec3::new(-2.0, 0.0, -4.0));
        renderer.render(&list).unwrap();
        let moved = renderer.stats().ray_tracing;
        assert!(moved.rebuilt);
        assert_eq!((moved.instances, moved.meshes), (2, 2));

        // A see-through copy of the block shares its mesh.
        list.items
            .push(item(Shape::Block, Vec3::new(0.0, 2.0, -4.0), 0.5));
        renderer.render(&list).unwrap();
        let more = renderer.stats().ray_tracing;
        assert_eq!((more.instances, more.meshes), (3, 2));

        // Back to the lit view: everything is freed.
        renderer.set_debug_view(None);
        renderer.render(&list).unwrap();
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
    }

    /// Swaying plants bent by the wind share a BLAS and a TLAS instance:
    /// rays still tell them apart, by the geometry they hit.
    #[test]
    fn plants_bent_into_one_blas_are_still_items_of_their_own() {
        use crate::Sway;
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        const SIZE: usize = 128;
        let mut renderer = TextureRenderer::new(&device, &queue, SIZE as u32, SIZE as u32);
        renderer.set_debug_view(Some(DebugView::RayHits));
        // Three poles side by side, about 24 units from the camera (inside
        // `SWAY_DISTANCE`), in one 32-unit square of the ground.
        const ACROSS: [f32; 3] = [4.0, 10.0, 16.0];
        let poles = ACROSS
            .map(|x| DrawItem {
                transform: Mat4::from_scale_rotation_translation(
                    Vec3::new(2.0, 8.0, 2.0),
                    glam::Quat::IDENTITY,
                    Vec3::new(x, 4.0, 4.0),
                ),
                sway: Some(Sway {
                    base: 0.0,
                    height: 8.0,
                    strength: 1.0,
                    flutter: 0.0,
                }),
                ..item(Shape::Block, Vec3::ZERO, 1.0)
            })
            .to_vec();
        let mut list = list_of(poles);
        list.camera = Camera {
            position: Vec3::new(10.0, 4.0, 28.0),
            look_at: Vec3::new(10.0, 4.0, 4.0),
            fov_y_degrees: 40.0,
        };
        // Each pole's color, low on it where the wind hardly moves it.
        let mut colors = |list: &DrawList| {
            renderer.render(list).unwrap();
            let hits = renderer.read_pixels();
            let colors = ACROSS.map(|x| {
                let clip = view_projection(list, 1.0) * Vec3::new(x, 0.5, 5.0).extend(1.0);
                let ndc = clip.truncate() / clip.w;
                let at = |ndc: f32| ((ndc * 0.5 + 0.5) * SIZE as f32) as usize;
                pixel(&hits, SIZE, at(ndc.x), at(-ndc.y))
            });
            (colors, renderer.stats().ray_tracing)
        };
        let (at_rest, stats) = colors(&list);
        assert_eq!(stats.bent, 0);
        list.wind = Vec3::new(30.0, 0.0, 0.0);
        let (bent, stats) = colors(&list);
        assert_eq!((stats.bent, stats.instances), (3, 3), "{stats:?}");
        for colors in [at_rest, bent] {
            for pole in colors {
                assert!(
                    pole.iter().map(|&c| u32::from(c)).sum::<u32>() > 150,
                    "a pole came back as {pole:?} among {colors:?}"
                );
            }
            assert!(
                colors[0] != colors[1] && colors[1] != colors[2] && colors[0] != colors[2],
                "each pole has a color of its own: {colors:?}"
            );
        }
    }

    #[test]
    fn items_past_the_ray_tracing_distance_are_left_out() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&crate::GraphicsSettings {
            ray_tracing_distance: Some(60.0),
            ..msaa_default()
        });
        renderer.set_debug_view(Some(DebugView::RayHits));
        // An empty scene traces too: every ray misses.
        renderer.render(&list_of(Vec::new())).unwrap();
        assert_eq!(renderer.stats().ray_tracing.instances, 0);
        let near = big_block();
        let far = item(Shape::Block, Vec3::new(0.0, 0.0, -300.0), 1.0);
        renderer.render(&list_of(vec![near, far])).unwrap();
        assert_eq!(renderer.stats().ray_tracing.instances, 1);
    }

    #[test]
    fn ray_hits_colors_what_rays_hit_and_leaves_the_rest_dark() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        const SIZE: usize = 64;
        let mut renderer = TextureRenderer::new(&device, &queue, SIZE as u32, SIZE as u32);
        // The lit frame, before and after, to show the view leaves no trace.
        let list = list_of(vec![big_block()]);
        renderer.render(&list).unwrap();
        let lit = renderer.read_pixels();

        renderer.set_debug_view(Some(DebugView::RayHits));
        renderer.render(&list).unwrap();
        let hits = renderer.read_pixels();
        // The block fills the middle; the corner sees past it.
        let middle = pixel(&hits, SIZE, 32, 32);
        let corner = pixel(&hits, SIZE, 1, 1);
        assert!(
            middle.iter().map(|&c| u32::from(c)).sum::<u32>() > 150,
            "the block came back as {middle:?}"
        );
        assert!(
            corner.iter().all(|&c| c < 80),
            "a miss came back as {corner:?}"
        );
        assert!(corner[2] >= corner[0], "a miss is blue-grey: {corner:?}");

        renderer.set_debug_view(None);
        renderer.render(&list).unwrap();
        assert_eq!(
            renderer.read_pixels(),
            lit,
            "the lit frame came back changed"
        );
    }

    #[test]
    fn without_ray_queries_the_view_is_plain_and_builds_nothing() {
        let Some((device, queue)) = test_device() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_debug_view(Some(DebugView::RayHits));
        renderer.render(&list_of(vec![big_block()])).unwrap();
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
        let pixels = renderer.read_pixels();
        let first = pixel(&pixels, 32, 0, 0);
        assert!(pixels.chunks(4).all(|p| p[..3] == first), "one plain color");
    }
}

/// The editor's Path Traced view (LE6, renderer/path_tracer.rs).
#[cfg(feature = "debug-views")]
mod path_traced {
    use super::*;
    use crate::DebugView;

    fn red(pixels: &[u8], x: usize, y: usize) -> u8 {
        pixels[(y * 64 + x) * 4]
    }

    /// Renders `list` path traced `frames` times and gives the last picture.
    fn traced(renderer: &mut TextureRenderer, list: &DrawList, frames: u32) -> Vec<u8> {
        for _ in 0..frames {
            renderer.render(list).unwrap();
        }
        renderer.read_pixels()
    }

    /// A 16 x 16 alpha checkerboard (half cut out), white.
    struct Checker {
        key: u64,
        rgba: Vec<u8>,
    }

    impl Checker {
        fn new(key: u64) -> Self {
            let mut rgba = Vec::new();
            for y in 0..16 {
                for x in 0..16 {
                    let alpha = if (x / 2 + y / 2) % 2 == 0 { 255 } else { 0 };
                    rgba.extend_from_slice(&[255, 255, 255, alpha]);
                }
            }
            Self { key, rgba }
        }
    }

    impl crate::TextureSource for Checker {
        fn key(&self) -> u64 {
            self.key
        }
        fn size(&self) -> (u32, u32) {
            (16, 16)
        }
        fn rgba(&self) -> &[u8] {
            &self.rgba
        }
    }

    /// A grey floor under a green roof of leaves half cut out (letting
    /// `through` of the light behind them through), seen from under it, lit
    /// by the sun and the sky (no flat ambient light). The roof is as thin
    /// as a leaf's card, so a ray lifted off it is past its far side.
    fn under_a_leaf_roof(through: f32) -> DrawList {
        let block = |size: Vec3, at: Vec3, color: [f32; 3]| DrawItem {
            transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, at),
            material: crate::Material {
                base_color: color,
                roughness: 1.0,
                ..crate::Material::default()
            },
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        };
        let floor = block(
            Vec3::new(80.0, 1.0, 80.0),
            Vec3::new(0.0, -0.5, 0.0),
            [0.4; 3],
        );
        let mut roof = block(
            Vec3::new(60.0, 0.002, 60.0),
            Vec3::new(0.0, 8.0, 0.0),
            [0.2, 0.5, 0.1],
        );
        roof.material.alpha_cutoff = 0.5;
        roof.material.translucency = through;
        roof.material.uv_scale = [8.0, 8.0];
        roof.material.double_sided = true;
        roof.material.base_color_texture = Some(std::sync::Arc::new(Checker::new(77)));
        let mut list = list_of(vec![floor, roof]);
        list.camera = Camera {
            position: Vec3::new(0.0, 3.0, 4.0),
            look_at: Vec3::new(0.0, 0.0, -2.0),
            fov_y_degrees: 50.0,
        };
        list.sky = crate::Sky::default();
        list.sun.direction = Vec3::new(0.3, 1.0, 0.2).normalize();
        list.sun.intensity = 3.0;
        list.ambient.intensity = 0.0;
        list
    }

    /// The mean linear brightness (r, g, b) of the picture's lower half.
    fn lower_mean(pixels: &[u8]) -> [f32; 3] {
        let mut sum = [0.0f32; 3];
        let mut count = 0.0;
        for y in 32..64 {
            for x in 0..64 {
                let at = (y * 64 + x) * 4;
                let rgb =
                    [pixels[at], pixels[at + 1], pixels[at + 2]].map(|c| f32::from(c) / 255.0);
                let linear = linear_color(rgb);
                sum[0] += linear.x;
                sum[1] += linear.y;
                sum[2] += linear.z;
                count += 1.0;
            }
        }
        sum.map(|s| s / count)
    }

    /// Ray traced GI brings about the light the path tracer finds under a
    /// roof of leaves, lit by the sun through its holes and by the sky: it
    /// doesn't lose the light that bounces about under a canopy (Overgrown
    /// Street's forest shade, 2026-12-01). Measured on lavapipe: GI about
    /// 11% above the path tracer, which has no specular light.
    #[test]
    fn gi_under_a_roof_of_leaves_comes_close_to_the_path_traced_light() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let list = under_a_leaf_roof(0.0);
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&crate::GraphicsSettings {
            ray_traced_global_illumination: Some(crate::RayTracedGlobalIllumination::Medium),
            anti_aliasing: Some(crate::AntiAliasing::Off),
            ..msaa_default()
        });
        let gi = lower_mean(&traced(&mut renderer, &list, 60));
        renderer.set_debug_view(Some(DebugView::PathTraced));
        let paths = lower_mean(&traced(&mut renderer, &list, 128));
        for channel in 0..3 {
            let ratio = gi[channel] / paths[channel];
            assert!(
                (0.85..1.35).contains(&ratio),
                "GI {gi:?} against paths {paths:?}: channel {channel} at {ratio}"
            );
        }
    }

    /// Light passes through leaves for the path tracer too, so it stays a
    /// fair reference for a forest's shade: a roof of leaves that lets light
    /// through leaves the floor under it brighter, and greener.
    #[test]
    fn paths_pass_through_leaves_that_let_light_through() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let shade = |through: f32| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_debug_view(Some(DebugView::PathTraced));
            lower_mean(&traced(&mut renderer, &under_a_leaf_roof(through), 64))
        };
        let opaque = shade(0.0);
        let leaves = shade(0.6);
        let added = [0, 1, 2].map(|i| leaves[i] - opaque[i]);
        assert!(
            added[1] > 0.1 * opaque[1],
            "brighter: {leaves:?} vs {opaque:?}"
        );
        assert!(
            added[1] > added[0] && added[1] > added[2],
            "greener: {added:?}"
        );
    }

    /// Plants swaying in the wind stand still in the view (it holds the
    /// clock), so its paths add up over a forest: before 2026-12-01 each
    /// frame bent them again, which started the sums again, and Overgrown
    /// Street's forest stayed one path of speckles after 1,024 frames.
    #[test]
    fn paths_add_up_over_plants_swaying_in_the_wind() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_debug_view(Some(DebugView::PathTraced));
        let pole = DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::new(2.0, 8.0, 2.0),
                glam::Quat::IDENTITY,
                Vec3::new(0.0, 4.0, -12.0),
            ),
            sway: Some(crate::Sway {
                base: 0.0,
                height: 8.0,
                strength: 1.0,
                flutter: 0.5,
            }),
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        };
        let mut list = list_of(vec![pole]);
        list.wind = Vec3::new(30.0, 0.0, 0.0);
        for frame in 0..12 {
            list.time = frame as f32 / 30.0;
            renderer.render(&list).unwrap();
        }
        let stats = renderer.stats().ray_tracing;
        assert_eq!(stats.bent, 1, "{stats:?}");
        // A few frames while every bent copy catches up with the held clock.
        assert!(stats.path_traced_paths >= 8, "{stats:?}");
        // Something that really moves still starts it again.
        list.items[0].transform.w_axis.x += 1.0;
        renderer.render(&list).unwrap();
        assert!(renderer.stats().ray_tracing.path_traced_paths <= 1);
    }

    /// The view is shown through the frame's own exposure and tone mapping,
    /// so it's on the lit picture's scale: a Filmic world's dark shade is
    /// as crushed in the reference as in the lit picture (Overgrown
    /// Street's forest, 2026-12-01, where the reference shown as it was
    /// looked several times brighter than the same light lit).
    #[test]
    fn the_view_is_shown_through_the_frames_exposure_and_tone_mapping() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let shown = |exposure: f32, curve: crate::ToneMapping| {
            let mut list = under_a_leaf_roof(0.0);
            list.post.enabled = true;
            list.post.exposure = exposure;
            list.post.tone_mapping = curve;
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_debug_view(Some(DebugView::PathTraced));
            lower_mean(&traced(&mut renderer, &list, 32))
        };
        let classic = shown(1.0, crate::ToneMapping::Classic);
        let darker = shown(0.25, crate::ToneMapping::Classic);
        // Below the classic curve's knee, a quarter of the exposure is a
        // quarter of the light (the paths are the same: same seeds).
        for channel in 0..3 {
            let ratio = darker[channel] / classic[channel];
            assert!((0.2..0.3).contains(&ratio), "{darker:?} vs {classic:?}");
        }
        // Filmic's toe darkens the dark shade under the roof further.
        let filmic = shown(1.0, crate::ToneMapping::Filmic);
        assert!(filmic[1] < classic[1], "{filmic:?} vs {classic:?}");
    }

    /// The view's copies of the tone mapping curves are the composite's.
    #[test]
    fn the_path_traced_views_tone_curves_match_the_composites() {
        let function = |source: &'static str, name: &str| {
            let start = source.find(&format!("fn {name}(")).unwrap();
            let end = start + source[start..].find("\n}\n").unwrap();
            source[start..end].to_string()
        };
        let view = include_str!("../../path_traced_view.wgsl");
        let post = include_str!("../../post.wgsl");
        for name in [
            "tone_map_classic",
            "tone_map_neutral",
            "tone_map_filmic",
            "tone_map_agx",
        ] {
            assert_eq!(function(view, name), function(post, name), "{name}");
        }
    }

    #[test]
    fn the_view_shades_by_each_surfaces_own_normals() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_debug_view(Some(DebugView::PathTraced));
        // A big ball lit from the right: its right side faces the sun, its
        // left side away (rays would see it evenly lit without normals).
        let ball = DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::splat(4.0),
                glam::Quat::IDENTITY,
                Vec3::new(0.0, 0.0, -6.0),
            ),
            ..item(Shape::Sphere, Vec3::ZERO, 1.0)
        };
        let mut list = list_of(vec![ball]);
        list.sun.direction = Vec3::X;
        let pixels = traced(&mut renderer, &list, 4);
        let (left, right) = (red(&pixels, 22, 32), red(&pixels, 42, 32));
        assert!(right > left + 60, "left {left}, right {right}");
        assert_eq!(renderer.stats().ray_tracing.path_traced_paths, 4);
    }

    #[test]
    fn shadows_fall_only_from_items_that_cast_them_and_paths_add_up_until_something_changes() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        let mut list = shadowed_wall();
        let lit = traced(&mut renderer, &list, 1);

        renderer.set_debug_view(Some(DebugView::PathTraced));
        let shaded = traced(&mut renderer, &list, 3);
        assert_eq!(renderer.stats().ray_tracing.path_traced_paths, 3);
        // The wall's middle is in the block's shadow; its left edge isn't.
        let (shadow, sunny) = (red(&shaded, 32, 32), red(&shaded, 6, 32));
        assert!(sunny > shadow + 40, "shadow {shadow}, sunny {sunny}");

        // A block that casts no shadow: the middle is lit, and the paths so
        // far (of the old scene) are let go.
        list.items[1].casts_shadow = false;
        let unshaded = traced(&mut renderer, &list, 1);
        assert!(
            red(&unshaded, 32, 32) > shadow + 40,
            "{} vs {shadow}",
            red(&unshaded, 32, 32)
        );
        let stats = renderer.stats().ray_tracing;
        assert_eq!(stats.path_traced_paths, 1, "{stats:?}");

        // The camera moves: the sums start again too.
        traced(&mut renderer, &list, 2);
        assert_eq!(renderer.stats().ray_tracing.path_traced_paths, 3);
        list.camera.position = Vec3::new(0.5, 0.0, 0.0);
        traced(&mut renderer, &list, 1);
        assert_eq!(renderer.stats().ray_tracing.path_traced_paths, 1);

        // Back to the lit view: everything is freed, and the frame is as it
        // was.
        renderer.set_debug_view(None);
        list.camera.position = Vec3::ZERO;
        list.items[1].casts_shadow = true;
        assert_eq!(traced(&mut renderer, &list, 1), lit);
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
    }

    #[test]
    fn a_lamp_alone_lights_the_dark() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_debug_view(Some(DebugView::PathTraced));
        // A floor and a wall, no sun or sky: only a lamp near the floor.
        let block = |size: Vec3, position: Vec3| DrawItem {
            transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
            ..big_block()
        };
        let wall = block(Vec3::new(30.0, 30.0, 1.0), Vec3::new(0.0, 0.0, -10.0));
        let mut list = list_of(vec![wall]);
        list.sun.color = [0.0; 3];
        let dark = traced(&mut renderer, &list, 2);
        assert!(red(&dark, 32, 32) < 8, "{}", red(&dark, 32, 32));
        list.lights.push(crate::Light {
            position: Vec3::new(0.0, 0.0, -6.0),
            color: [1.0; 3],
            brightness: 40.0,
            range: 30.0,
            cone: None,
            rect: None,
            point_shadows: None,
            highlights: Default::default(),
            radius: 0.0,
        });
        let lamp_lit = traced(&mut renderer, &list, 2);
        assert!(
            red(&lamp_lit, 32, 32) > 60,
            "the lamp left the wall at {}",
            red(&lamp_lit, 32, 32)
        );
    }

    #[test]
    fn without_ray_queries_the_view_is_plain() {
        let Some((device, queue)) = test_device() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_debug_view(Some(DebugView::PathTraced));
        renderer.render(&list_of(vec![big_block()])).unwrap();
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
        let pixels = renderer.read_pixels();
        assert!(
            pixels.chunks(4).all(|p| p[..3] == pixels[..3]),
            "one plain color"
        );
    }
}

/// Ray traced sun shadows (RT1, renderer/ray_shadows.rs).
mod sun_shadows {
    use super::*;
    use crate::RayTracedShadows;

    fn traced(shadows: RayTracedShadows) -> crate::GraphicsSettings {
        crate::GraphicsSettings {
            // No shadow maps, so any shadow seen is ray traced.
            shadow_quality: Some(ShadowQuality::Off),
            ray_traced_shadows: Some(shadows),
            // Every pixel traced (every preset's is Half).
            ray_traced_shadow_resolution: Some(crate::RayShadowResolution::Full),
            ..msaa_default()
        }
    }

    #[test]
    fn half_resolution_traces_a_quarter_of_the_pixels_and_shades_like_full() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // The presets: one pixel of each 2 × 2 at every one, Ultra too
        // (2026-11-28); Full is an override.
        let preset = |quality| msaa_preset(quality).ray_traced_shadow_resolution();
        assert_eq!(
            preset(crate::Quality::Ultra),
            crate::RayShadowResolution::Half
        );
        assert_eq!(
            preset(crate::Quality::High),
            crate::RayShadowResolution::Half
        );
        let half = |shadows| crate::GraphicsSettings {
            ray_traced_shadow_resolution: Some(crate::RayShadowResolution::Half),
            ..traced(shadows)
        };
        let mut list = shadowed_wall();
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        for softness in [0.0, 1.0] {
            list.shadows.softness = softness;
            renderer.set_graphics(&traced(RayTracedShadows::High));
            let full = middle_row(&mut renderer, &list);
            renderer.set_graphics(&half(RayTracedShadows::High));
            let filled = middle_row(&mut renderer, &list);
            assert!(renderer.scene.ray_shadows.is_some());
            let (low, high) = (*full.iter().min().unwrap(), *full.iter().max().unwrap());
            assert!(high > low + 40, "a shadow falls across the row: {full:?}");
            // The same shadow, its edge within a pixel or two of where
            // every pixel's rays put it.
            let off = full
                .iter()
                .zip(&filled)
                .filter(|(a, b)| a.abs_diff(**b) > 24)
                .count();
            assert!(
                off <= 3,
                "softness {softness}: {off} pixels apart\nfull   {full:?}\nfilled {filled:?}"
            );
            let mean = |row: &[u8]| row.iter().map(|&v| f32::from(v)).sum::<f32>() / 64.0;
            assert!(
                (mean(&full) - mean(&filled)).abs() < 4.0,
                "softness {softness}: full {full:?}\nfilled {filled:?}"
            );
        }
        // A caster that casts nothing leaves the filled wall lit as every
        // pixel's rays do, so the fill reads what was traced this frame
        // (the caster itself is still in the row).
        list.items[1].casts_shadow = false;
        let lit = middle_row(&mut renderer, &list);
        renderer.set_graphics(&traced(RayTracedShadows::High));
        let full = middle_row(&mut renderer, &list);
        assert!(
            full.iter().zip(&lit).all(|(a, b)| a.abs_diff(*b) <= 24),
            "full {full:?}\nfilled {lit:?}"
        );
    }

    /// The red channel along the middle row of a 64 × 64 frame.
    fn middle_row(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        (0..64).map(|x| pixels[(32 * 64 + x) * 4]).collect()
    }

    #[test]
    fn ray_traced_shadows_shade_like_the_shadow_maps_without_any_map() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut list = shadowed_wall();
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        // Today's shadow maps, to compare with.
        let mapped = middle_of(&mut renderer, &list);

        renderer.set_graphics(&traced(RayTracedShadows::Low));
        let shaded = middle_of(&mut renderer, &list);
        assert!(renderer.scene.shadow_map.is_none(), "no shadow map is made");
        assert!(renderer.scene.ray_shadows.is_some());
        assert!(renderer.stats().ray_tracing.instances >= 2);
        assert!(
            shaded[0].abs_diff(mapped[0]) <= 24,
            "ray traced {shaded:?}, mapped {mapped:?}"
        );

        list.items[1].casts_shadow = false;
        let lit = middle_of(&mut renderer, &list);
        assert!(lit[0] > shaded[0] + 40, "{shaded:?} vs {lit:?}");
    }

    #[test]
    fn a_posed_character_casts_a_ray_traced_shadow_where_its_joints_put_it() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        use super::super::skinning::{skin, square};
        // The wall's blocker is a skinned square whose mesh rests 30 units
        // to the side: only posed does it stand between the wall and the sun.
        let character = |posed: bool| {
            let offset = Vec3::new(-30.0, 0.0, 0.0);
            let mut item = square(0, posed.then(|| skin(1, offset)));
            item.transform = Mat4::from_scale_rotation_translation(
                Vec3::splat(2.0),
                glam::Quat::IDENTITY,
                Vec3::new(4.0, 0.0, -6.0),
            );
            item.material = Default::default();
            item
        };
        let mut list = shadowed_wall();
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));

        list.items[1] = character(false);
        let lit = middle_of(&mut renderer, &list);
        list.items[1] = character(true);
        let shaded = middle_of(&mut renderer, &list);
        let stats = renderer.stats().ray_tracing;
        assert_eq!((stats.posed, stats.posed_left_out), (1, 0), "{stats:?}");
        assert!(
            lit[0] > shaded[0] + 40,
            "posed {shaded:?} should shade the wall, rest pose {lit:?} not"
        );

        // A new pose moves the shadow with it, the next frame.
        list.items[1] = DrawItem {
            skin: Some(skin(1, Vec3::new(-20.0, 0.0, 0.0))),
            ..character(true)
        };
        let moved = middle_of(&mut renderer, &list);
        assert!(moved[0] > shaded[0] + 40, "{moved:?} vs {shaded:?}");
    }

    #[test]
    fn a_morphed_character_casts_the_ray_traced_shadow_of_its_shapes() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        use super::super::skinning::morphed_skinned_square;
        // The blocker's mesh rests 30 units to the side, its joint is
        // still, and only its blend shape (CO8: identity and expression
        // shapes) moves it between the wall and the sun.
        let character = |weight: f32| {
            let mut item = morphed_skinned_square(weight);
            item.transform = Mat4::from_scale_rotation_translation(
                Vec3::splat(2.0),
                glam::Quat::IDENTITY,
                Vec3::new(4.0, 0.0, -6.0),
            );
            item.material = Default::default();
            item
        };
        let mut list = shadowed_wall();
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));

        list.items[1] = character(0.0);
        let lit = middle_of(&mut renderer, &list);
        list.items[1] = character(1.0);
        let shaded = middle_of(&mut renderer, &list);
        let stats = renderer.stats().ray_tracing;
        assert_eq!((stats.posed, stats.posed_left_out), (1, 0), "{stats:?}");
        assert!(
            lit[0] > shaded[0] + 40,
            "the shape's {shaded:?} should shade the wall, the rest shape's {lit:?} not"
        );
    }

    #[test]
    fn soft_ray_traced_shadows_have_soft_edges_and_hard_ones_do_not() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut list = shadowed_wall();
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::High));
        let hard = middle_row(&mut renderer, &list);
        list.shadows.softness = 1.0;
        let soft = middle_row(&mut renderer, &list);
        // Between the darkest and lightest of the row: the soft edge.
        let between = |row: &[u8]| {
            let (low, high) = (*row.iter().min().unwrap(), *row.iter().max().unwrap());
            row.iter()
                .filter(|&&value| value > low + 12 && value + 12 < high)
                .count()
        };
        assert!(
            between(&soft) > between(&hard) + 2,
            "hard {hard:?}\nsoft {soft:?}"
        );
        assert!(*soft.iter().min().unwrap() + 40 < *soft.iter().max().unwrap());
    }

    #[test]
    fn a_soft_shadow_on_a_slope_seen_side_on_is_smooth_not_dithered() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // The wall turned almost edge-on to the camera: neighbouring pixels
        // lie far apart in depth, though on one surface. (Smoothing used to
        // leave such pixels out, so sloped faces showed the rays'
        // per-pixel pattern as a dither.)
        let mut list = shadowed_wall();
        let turn = glam::Quat::from_rotation_y(80f32.to_radians());
        list.items[0].transform = Mat4::from_scale_rotation_translation(
            Vec3::new(40.0, 30.0, 1.0),
            turn,
            Vec3::new(0.0, 0.0, -12.0),
        );
        list.sun.direction = turn * Vec3::new(0.3, 0.0, 1.0);
        list.shadows.softness = 1.0;
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        let row = middle_row(&mut renderer, &list);
        let (low, high) = (*row.iter().min().unwrap(), *row.iter().max().unwrap());
        assert!(high - low > 30, "a shadow falls across the row: {row:?}");
        // A smooth soft edge goes one way across it; a dithered one turns
        // back and forth from pixel to pixel.
        let steps: Vec<i32> = row
            .windows(2)
            .map(|pair| i32::from(pair[1]) - i32::from(pair[0]))
            .filter(|step| step.abs() > 3)
            .collect();
        let turns = steps
            .windows(2)
            .filter(|pair| pair[0].signum() != pair[1].signum())
            .count();
        assert!(turns <= 6, "dithered: {turns} turns\n{row:?}");
        // And the edge is smoothed into a soft one, as on a surface facing
        // the camera (left unsmoothed it's hard, or noisy with more rays).
        let between = row
            .iter()
            .filter(|&&value| value > low + 8 && value + 8 < high)
            .count();
        assert!(between >= 4, "an unsmoothed edge: {row:?}");
    }

    #[test]
    fn a_cut_out_right_on_a_surface_shades_it_up_close_but_not_far_away() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        // Cut-outs are traced as solid cards: one farther off still shades.
        let mut list = shadowed_wall();
        list.items[1].material.alpha_cutoff = 0.5;
        let far = middle_of(&mut renderer, &list);
        list.items[1].casts_shadow = false;
        let open = middle_of(&mut renderer, &list);
        assert!(open[0] > far[0] + 40, "{far:?} vs {open:?}");

        // A thin card standing out of the wall beside the middle (a grass
        // blade at its foot), with the sun low across the wall, about a
        // fifth of a unit from the middle along the ray.
        let mut list = shadowed_wall();
        list.sun.direction = Vec3::new(1.0, 0.0, 0.2);
        list.items[1].transform = Mat4::from_scale_rotation_translation(
            Vec3::new(0.01, 4.0, 0.3),
            glam::Quat::IDENTITY,
            Vec3::new(0.25, 0.0, -9.35),
        );
        list.items[1].material.alpha_cutoff = 0.5;
        let shade = |renderer: &mut TextureRenderer, list: &DrawList| {
            let mut without = list.clone();
            without.items[1].casts_shadow = false;
            (middle_of(renderer, list), middle_of(renderer, &without))
        };
        // Up close (10 units) it shades the wall at its foot.
        let (beside, without) = shade(&mut renderer, &list);
        assert!(
            without[0] > beside[0] + 40,
            "up close a card shades its foot: {beside:?} vs {without:?}"
        );
        // On a cut-out's own pixel (a blade beside a blade), a card that
        // near isn't counted at any distance: a blade's own card and the
        // ones crossing it at its foot would speckle it.
        let mut blade = list.clone();
        blade.items[0].material.alpha_cutoff = 0.5;
        blade.items[0].material.base_color_texture =
            Some(std::sync::Arc::new(AlphaTexture::new(4, 255)));
        let (beside, without) = shade(&mut renderer, &blade);
        assert!(
            beside[0].abs_diff(without[0]) <= 4,
            "a cut-out isn't shaded by a card on it: {beside:?} vs {without:?}"
        );
        // From 70 units (through a narrow lens, so the middle stays beside
        // it), a card that near the surface is let off: depth is coarse
        // there, and a card past the bent budget is traced at rest.
        list.camera.position = Vec3::new(0.0, 0.0, 60.0);
        list.camera.fov_y_degrees = 2.0;
        let (beside, without) = shade(&mut renderer, &list);
        assert!(
            beside[0].abs_diff(without[0]) <= 4,
            "far away a card on the surface doesn't blot it: {beside:?} vs {without:?}"
        );
        // A solid block there still shades it: only cut-outs are let off.
        list.items[1].material.alpha_cutoff = 0.0;
        let solid = middle_of(&mut renderer, &list);
        assert!(without[0] > solid[0] + 40, "{solid:?} vs {without:?}");
    }

    #[test]
    fn past_their_reach_the_shadow_maps_take_over() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // The wall is 10 units away; the world's shadows reach 5.
        let mut list = shadowed_wall();
        list.shadows.distance = 5.0;
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        let far = middle_of(&mut renderer, &list);
        list.items[1].casts_shadow = false;
        let lit = middle_of(&mut renderer, &list);
        assert_eq!(far, lit, "no shadow past the reach without shadow maps");
    }

    #[test]
    fn turning_them_off_frees_them_and_draws_as_before() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let list = shadowed_wall();
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.render(&list).unwrap();
        let before = renderer.read_pixels();
        renderer.set_graphics(&traced(RayTracedShadows::Medium));
        renderer.render(&list).unwrap();
        assert!(renderer.stats().buffer_bytes > 64 * 64 * 4);
        renderer.set_graphics(&msaa_default());
        renderer.render(&list).unwrap();
        assert!(renderer.scene.ray_shadows.is_none());
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
        assert_eq!(renderer.read_pixels(), before);
    }

    #[test]
    fn a_world_without_shadows_traces_nothing() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut list = shadowed_wall();
        list.shadows.enabled = false;
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::High));
        renderer.render(&list).unwrap();
        assert!(renderer.scene.ray_shadows.is_none());
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
    }

    #[test]
    fn without_ray_queries_the_setting_is_off_with_a_note() {
        let Some((device, queue)) = test_device() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::High));
        assert_eq!(
            renderer.graphics().ray_traced_shadows,
            RayTracedShadows::Off
        );
        assert!(
            renderer
                .graphics()
                .notes
                .iter()
                .any(|note| note.contains("can't ray trace"))
        );
        renderer.render(&shadowed_wall()).unwrap();
        assert!(renderer.scene.ray_shadows.is_none());
    }

    /// A texture 4 pixels square whose alpha is `alpha` everywhere.
    pub(super) struct AlphaTexture {
        key: u64,
        rgba: Vec<u8>,
    }

    impl AlphaTexture {
        pub(super) fn new(key: u64, alpha: u8) -> Self {
            Self {
                key,
                rgba: [255, 255, 255, alpha].repeat(16),
            }
        }
    }

    impl crate::TextureSource for AlphaTexture {
        fn key(&self) -> u64 {
            self.key
        }
        fn size(&self) -> (u32, u32) {
            (4, 4)
        }
        fn rgba(&self) -> &[u8] {
            &self.rgba
        }
    }

    #[test]
    fn rays_pass_through_a_cut_outs_holes() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // The wall's blocker made a cut-out, wholly cut out (a leaf card's
        // empty corner) or not at all.
        let blocker_with = |alpha: u8, key: u64| {
            let mut list = shadowed_wall();
            let material = &mut list.items[1].material;
            material.alpha_cutoff = 0.5;
            material.base_color_texture = Some(std::sync::Arc::new(AlphaTexture::new(key, alpha)));
            list
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        let solid = middle_of(&mut renderer, &blocker_with(255, 1));
        let holes = middle_of(&mut renderer, &blocker_with(0, 2));
        let mut open = shadowed_wall();
        open.items.truncate(1);
        let lit = middle_of(&mut renderer, &open);
        assert!(
            solid[0] + 40 < lit[0],
            "where it isn't cut out it shades: {solid:?} vs {lit:?}"
        );
        assert!(
            holes[0].abs_diff(lit[0]) <= 6,
            "rays pass where it's cut out: {holes:?} vs {lit:?}"
        );
    }

    /// A renderer whose frames are shown shrinks a new texture's alpha
    /// away from the frame (`texture_jobs.rs`): its cut-out is traced
    /// solid until the alpha is in, then rays pass through its holes.
    #[test]
    fn a_shown_renderer_traces_a_cut_out_solid_until_its_alpha_is_in() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut list = shadowed_wall();
        let material = &mut list.items[1].material;
        material.alpha_cutoff = 0.5;
        material.base_color_texture = Some(std::sync::Arc::new(AlphaTexture::new(3, 0)));
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        renderer.set_one_frame_ahead(true);
        let waiting = middle_of(&mut renderer, &list);
        assert_eq!(renderer.stats().ray_tracing.textures_waiting, 1);
        let deadline = web_time::Instant::now() + std::time::Duration::from_secs(20);
        while renderer.stats().ray_tracing.textures_waiting > 0
            && web_time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
            renderer.render(&list).unwrap();
        }
        assert_eq!(renderer.stats().ray_tracing.textures_waiting, 0);
        let holes = middle_of(&mut renderer, &list);
        let mut open = shadowed_wall();
        open.items.truncate(1);
        let lit = middle_of(&mut renderer, &open);
        assert!(
            waiting[0] + 40 < lit[0],
            "traced solid while it waits: {waiting:?} vs {lit:?}"
        );
        assert!(
            holes[0].abs_diff(lit[0]) <= 6,
            "then rays pass where it's cut out: {holes:?} vs {lit:?}"
        );
    }

    /// Up close, a cut-out shades the ground right at its foot: a card
    /// standing out from the wall a third of a unit beside the pixel
    /// (nearer than the old fixed 0.35 units skipped), between it and the
    /// sun.
    #[test]
    fn a_cut_out_shades_the_ground_at_its_foot_up_close() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut list = shadowed_wall();
        let card = &mut list.items[1];
        card.transform = Mat4::from_scale_rotation_translation(
            Vec3::new(0.05, 2.0, 2.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.325, 0.0, -8.5),
        );
        card.material.alpha_cutoff = 0.5;
        card.material.base_color_texture = Some(std::sync::Arc::new(AlphaTexture::new(3, 255)));
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        let foot = middle_of(&mut renderer, &list);
        let mut open = shadowed_wall();
        open.items.truncate(1);
        let lit = middle_of(&mut renderer, &open);
        assert!(
            foot[0] + 40 < lit[0],
            "the card's foot is in its shadow: {foot:?} vs {lit:?}"
        );
    }

    /// Settings that trace sun shadows far (no shadow maps): `reach` units.
    fn traced_far(reach: f32) -> crate::GraphicsSettings {
        crate::GraphicsSettings {
            ray_tracing_distance: Some(reach),
            ..traced(RayTracedShadows::Low)
        }
    }

    /// `list` seen from `back` units in front of its wall, narrowly, so the
    /// middle pixel is still the wall's.
    fn seen_from(mut list: DrawList, back: f32) -> DrawList {
        list.camera = Camera {
            position: Vec3::new(0.0, 0.0, back),
            look_at: Vec3::new(0.0, 0.0, -10.0),
            fov_y_degrees: 6.0,
        };
        list.shadows.distance = 500.0;
        list
    }

    /// The wall's blocker as a cut-out card `size` big, wholly cut out
    /// (alpha 0) or not at all (255).
    fn card(size: Vec3, alpha: u8, key: u64) -> DrawList {
        let mut list = shadowed_wall();
        let blocker = &mut list.items[1];
        blocker.transform = Mat4::from_scale_rotation_translation(
            size,
            glam::Quat::IDENTITY,
            blocker.transform.w_axis.truncate(),
        );
        blocker.material.alpha_cutoff = 0.5;
        blocker.material.base_color_texture =
            Some(std::sync::Arc::new(AlphaTexture::new(key, alpha)));
        list
    }

    /// Past `HOLES_REACH` a cut-out's every hit counts: a card cut out
    /// wholly shades as if it weren't (a far leaf card ends a shadow ray
    /// at the first leaf), while up close rays pass through its holes.
    #[test]
    fn past_the_holes_reach_a_cut_outs_holes_stop_letting_rays_through() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced_far(500.0));
        // Bigger than a small plant (whose shadow would end first), and
        // narrow, so it isn't in front of the middle pixel itself.
        let holes = card(Vec3::new(2.5, 10.0, 0.5), 0, 11);
        let mut open = shadowed_wall();
        open.items.truncate(1);
        let near = middle_of(&mut renderer, &seen_from(holes.clone(), 20.0));
        let open_near = middle_of(&mut renderer, &seen_from(open.clone(), 20.0));
        assert!(
            near[0].abs_diff(open_near[0]) <= 6,
            "up close rays pass through its holes: {near:?} vs {open_near:?}"
        );
        let far = middle_of(&mut renderer, &seen_from(holes, 90.0));
        let open_far = middle_of(&mut renderer, &seen_from(open, 90.0));
        assert!(
            far[0] + 40 < open_far[0],
            "far off its card shades whole: {far:?} vs {open_far:?}"
        );
    }

    /// A small plant's ray traced shadow ends at `SMALL_PLANT_SHADOW_REACH`:
    /// a small whole card shades the wall up close and not from far off,
    /// where a big one still does.
    #[test]
    fn a_small_plants_ray_traced_shadow_ends_sooner_than_a_big_ones() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced_far(500.0));
        let small = card(Vec3::new(2.0, 2.0, 0.5), 255, 12);
        let big = card(Vec3::new(2.5, 10.0, 0.5), 255, 12);
        let mut open = shadowed_wall();
        open.items.truncate(1);
        let open_near = middle_of(&mut renderer, &seen_from(open.clone(), 20.0));
        let open_far = middle_of(&mut renderer, &seen_from(open, 90.0));
        let small_near = middle_of(&mut renderer, &seen_from(small.clone(), 20.0));
        let small_far = middle_of(&mut renderer, &seen_from(small, 90.0));
        let big_far = middle_of(&mut renderer, &seen_from(big, 90.0));
        assert!(
            small_near[0] + 40 < open_near[0],
            "{small_near:?} vs {open_near:?}"
        );
        assert!(
            small_far[0].abs_diff(open_far[0]) <= 6,
            "past its reach a small plant casts none: {small_far:?} vs {open_far:?}"
        );
        assert!(big_far[0] + 40 < open_far[0], "{big_far:?} vs {open_far:?}");
    }

    /// Small still items grouped into one BLAS (renderer/ray_groups.rs)
    /// shade exactly as when traced as instances of their own, and the
    /// group is built again only when one of them changes.
    #[test]
    fn a_grouped_blocker_shades_exactly_as_one_traced_on_its_own() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        // Alone the blocker is too few to group.
        let alone = shadowed_wall();
        let own = middle_of(&mut renderer, &alone);
        assert_eq!(renderer.stats().ray_tracing.groups, 0);
        // Four small blocks above it, on the same square of ground and out
        // of the middle's way to the sun, group it with them.
        let mut list = shadowed_wall();
        for up in [3.0, 6.0, 9.0, 12.0] {
            list.items.push(DrawItem {
                transform: Mat4::from_translation(Vec3::new(4.0, up, -6.0)),
                ..big_block()
            });
        }
        let grouped = middle_of(&mut renderer, &list);
        let stats = renderer.stats().ray_tracing;
        assert!(stats.groups >= 1 && stats.grouped >= 5, "{stats:?}");
        assert_eq!(
            (stats.groups_built, stats.instances),
            (stats.groups, 6),
            "{stats:?}"
        );
        assert_eq!(grouped, own, "the same shadow grouped or not");

        // Nothing changed: kept, and the TLAS too.
        renderer.render(&list).unwrap();
        let kept = renderer.stats().ray_tracing;
        assert_eq!(kept.groups_built, 0, "{kept:?}");
        assert!(!kept.rebuilt, "{kept:?}");
        // Its BLAS is compacted a few frames on (unless
        // `AXCENITY_NO_BLAS_COMPACTION` is set): rays find exactly the same.
        let before = renderer.read_pixels();
        for _ in 0..8 {
            renderer.render(&list).unwrap();
            let now = renderer.stats().ray_tracing;
            if now.groups_compacted == now.groups {
                break;
            }
        }
        if crate::renderer::ray_tracing::compaction_on() {
            let compacted = renderer.stats().ray_tracing;
            assert_eq!(
                compacted.groups_compacted, compacted.groups,
                "{compacted:?}"
            );
        }
        renderer.render(&list).unwrap();
        assert!(!renderer.stats().ray_tracing.rebuilt);
        assert_eq!(renderer.read_pixels(), before);
        // One moves a little: its group is built again.
        list.items[5].transform = Mat4::from_translation(Vec3::new(4.5, 12.0, -6.0));
        renderer.render(&list).unwrap();
        let moved = renderer.stats().ray_tracing;
        assert_eq!(moved.groups_built, 1, "{moved:?}");
        assert!(moved.rebuilt);
    }

    /// A camera flying over a field of small still blocks builds few
    /// groups again: a square of ground is chosen by its own distance, so
    /// its group changes only when the whole square is split or merged,
    /// not each time one of its blocks crosses a distance (R9's tour built
    /// 12 groups a frame).
    #[test]
    fn flying_over_still_items_builds_few_groups_again() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&traced(RayTracedShadows::Low));
        let mut items = vec![big_block()];
        for i in 0..24 {
            for j in 0..24 {
                items.push(DrawItem {
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::splat(0.5),
                        glam::Quat::IDENTITY,
                        Vec3::new(i as f32 * 2.0 - 24.0, -1.0, j as f32 * 2.0 - 40.0),
                    ),
                    ..big_block()
                });
            }
        }
        let mut list = list_of(items);
        list.shadows.enabled = true;
        let mut built = 0;
        let mut groups = 0;
        for frame in 0..40 {
            list.camera.position = Vec3::new(-20.0 + frame as f32 * 0.5, 2.0, 0.0);
            list.camera.look_at = list.camera.position + Vec3::new(0.0, -0.5, -1.0);
            renderer.render(&list).unwrap();
            let stats = renderer.stats().ray_tracing;
            if frame > 0 {
                built += stats.groups_built;
            }
            groups = stats.groups;
        }
        eprintln!("{built} groups built again in 39 frames, {groups} groups");
        assert!(groups >= 4, "{groups} groups");
        assert!(built <= 39, "{built} groups built again in 39 frames");
    }

    /// Swaying plants' bundles of bent copies are built every other frame,
    /// half of them each frame: one not due keeps the BLAS built the frame
    /// before, so in a still moment of the wind (the clock held) every
    /// frame shades exactly as building them all does, and a bundle whose
    /// plants changed is built at once.
    #[test]
    fn half_the_bent_bundles_are_built_each_frame_and_shade_the_same() {
        use crate::Sway;
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // Poles in front of the wall, about 10 units from the camera (8-unit
        // squares), across four squares, swaying in a strong wind.
        let pole = |x: f32| DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::new(0.6, 6.0, 0.6),
                glam::Quat::IDENTITY,
                Vec3::new(x, 0.0, -7.0),
            ),
            sway: Some(Sway {
                base: -3.0,
                height: 6.0,
                strength: 1.0,
                flutter: 0.0,
            }),
            ..big_block()
        };
        let mut list = shadowed_wall();
        list.items
            .extend([-13.0, -9.0, -5.0, -1.0, 3.0, 7.0, 11.0, 15.0].map(pole));
        list.wind = Vec3::new(30.0, 0.0, 0.0);
        list.time = 0.4;
        let mut half = TextureRenderer::new(&device, &queue, 64, 64);
        let mut every = TextureRenderer::new(&device, &queue, 64, 64);
        for renderer in [&mut half, &mut every] {
            renderer.set_graphics(&traced(RayTracedShadows::Low));
        }
        let frame = |list: &DrawList, renderers: [&mut TextureRenderer; 2]| {
            renderers.map(|renderer| {
                renderer.render(list).unwrap();
                (renderer.read_pixels(), renderer.stats().ray_tracing)
            })
        };
        let [(first, stats), _] = frame(&list, [&mut half, &mut every]);
        assert!(stats.bundles >= 4, "{stats:?}");
        assert_eq!(stats.bundles_built, stats.bundles, "all built at first");
        let [(without, _), _] = {
            let mut still = list.clone();
            still.items.truncate(2);
            frame(&still, [&mut half, &mut every])
        };
        assert_ne!(first, without, "the poles shade the wall");
        every
            .scene
            .ray_scene
            .as_mut()
            .expect("traced")
            .bend_every_frame = true;
        let mut built = Vec::new();
        for step in 0..6 {
            // Every pole moved a little: every bundle's copies change.
            if step == 3 {
                for pole in &mut list.items[2..] {
                    pole.transform.w_axis.z = -7.5;
                }
            }
            let [(pixels, stats), (every_pixels, every_stats)] =
                frame(&list, [&mut half, &mut every]);
            assert_eq!(pixels, every_pixels, "frame {step} shades the same");
            assert_eq!(every_stats.bundles_built, every_stats.bundles);
            assert_eq!(stats.bundles, every_stats.bundles);
            built.push((stats.bundles_built, stats.bundles));
        }
        eprintln!("bundles built a frame, of all: {built:?}");
        // The frame they all came back, and the frame they all moved, every
        // bundle is built at once; otherwise about half a frame, and two
        // frames in a row all of them.
        let all = built[0].1;
        assert_eq!([built[0].0, built[3].0], [all, all], "{built:?}");
        for steps in [[1, 2], [4, 5]] {
            let [(a, _), (b, _)] = steps.map(|step| built[step]);
            assert!(a < all && b < all && a + b >= all, "{built:?}");
        }
    }
}

/// Ray traced ambient occlusion (RT3, renderer/ray_ao.rs).
/// Lamps' ray traced shadows (LE1): point, spot and rect lights that cast
/// shadows are traced with the sun's, with no shadow map drawn.
mod lamp_shadows {
    use super::*;
    use crate::RayTracedShadows;

    fn traced() -> crate::GraphicsSettings {
        crate::GraphicsSettings {
            // No shadow maps, so any shadow seen is ray traced.
            shadow_quality: Some(ShadowQuality::Off),
            ray_traced_shadows: Some(RayTracedShadows::Low),
            ..msaa_default()
        }
    }

    /// `shadowed_wall` lit by `lamp` alone, from in front of the block, so
    /// the block's shadow falls on the wall's middle.
    fn lamp_lit_wall(lamp: Light) -> DrawList {
        let mut list = shadowed_wall();
        list.sun.intensity = 0.0;
        list.ambient.intensity = 0.0;
        list.lights.push(lamp);
        list
    }

    fn lamps() -> Vec<(&'static str, Light)> {
        let base = Light {
            position: Vec3::new(8.0, 0.0, -2.0),
            color: [1.0; 3],
            brightness: 40.0,
            range: 40.0,
            cone: None,
            rect: None,
            point_shadows: Some(crate::PointShadows { near: [0.0; 6] }),
            highlights: Default::default(),
            radius: 0.0,
        };
        // Toward the wall's middle, through the block.
        let toward = Vec3::new(0.0, 0.0, -9.5) - base.position;
        vec![
            ("point", base),
            (
                "spot",
                Light {
                    cone: Some(crate::Cone {
                        direction: toward,
                        angle_degrees: 90.0,
                        softness: 0.2,
                        shadows: Some(crate::SpotShadows { near: 0.0 }),
                    }),
                    point_shadows: None,
                    highlights: Default::default(),
                    ..base
                },
            ),
            (
                "rect",
                Light {
                    rect: Some(crate::RectArea {
                        direction: toward,
                        right: Vec3::Y.cross(toward),
                        width: 0.5,
                        height: 0.5,
                    }),
                    ..base
                },
            ),
        ]
    }

    #[test]
    fn point_spot_and_rect_lights_cast_ray_traced_shadows_without_shadow_maps() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        // Every pixel traced, and one of each 2 × 2 with the lamps' bits
        // filled in for the rest.
        for resolution in crate::RayShadowResolution::ALL {
            renderer.set_graphics(&crate::GraphicsSettings {
                ray_traced_shadow_resolution: Some(resolution),
                ..traced()
            });
            for (kind, lamp) in lamps() {
                let mut list = lamp_lit_wall(lamp);
                let shaded = middle_of(&mut renderer, &list);
                assert!(renderer.scene.spot_shadow_map.is_none());
                assert!(renderer.scene.point_shadow_map.is_none());
                list.items[1].casts_shadow = false;
                let lit = middle_of(&mut renderer, &list);
                assert!(
                    lit[0] > shaded[0] + 40,
                    "{kind} at {resolution:?}: shaded {shaded:?}, lit {lit:?}"
                );
            }
        }
    }

    #[test]
    fn a_lamp_without_shadows_traces_none_and_lights_through() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced());
        let (_, lamp) = lamps().remove(0);
        let mut list = lamp_lit_wall(Light {
            point_shadows: None,
            highlights: Default::default(),
            ..lamp
        });
        let through = middle_of(&mut renderer, &list);
        list.items[1].casts_shadow = false;
        let lit = middle_of(&mut renderer, &list);
        assert!(through[0].abs_diff(lit[0]) <= 4, "{through:?} vs {lit:?}");
    }

    #[test]
    fn a_lamps_own_part_does_not_shade_its_light() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced());
        let (_, lamp) = lamps().remove(0);
        let mut list = lamp_lit_wall(lamp);
        list.items[1].casts_shadow = false;
        let open = middle_of(&mut renderer, &list);
        // A fixture around the light, reaching under 0.9 units from it every way:
        // its shadows start past it.
        let mut fixture = list.items[1].clone();
        fixture.casts_shadow = true;
        fixture.transform = Mat4::from_scale_rotation_translation(
            Vec3::splat(1.0),
            glam::Quat::IDENTITY,
            lamp.position,
        );
        list.items.push(fixture);
        list.lights[0].point_shadows = Some(crate::PointShadows { near: [0.9; 6] });
        let fixed = middle_of(&mut renderer, &list);
        assert!(fixed[0].abs_diff(open[0]) <= 6, "{fixed:?} vs {open:?}");
    }
}

mod ambient_occlusion {
    use super::*;
    use crate::{AmbientOcclusion, RayTracedAmbientOcclusion};

    /// The floor just in front of the block's base (ambient_occlusion.rs's).
    const CORNER: Vec3 = Vec3::new(0.0, 0.0, -7.85);
    const OPEN_FLOOR: Vec3 = Vec3::new(-4.0, 0.0, -4.0);

    fn traced(
        rays: RayTracedAmbientOcclusion,
        screen_space: AmbientOcclusion,
    ) -> crate::GraphicsSettings {
        crate::GraphicsSettings {
            ambient_occlusion: Some(screen_space),
            contact_shadows: Some(false),
            ray_traced_ambient_occlusion: Some(rays),
            ..msaa_default()
        }
    }

    /// The colors `points` are drawn in, in a frame of `list` drawn by
    /// `renderer`.
    fn colors(renderer: &mut TextureRenderer, list: &DrawList, points: &[Vec3]) -> Vec<[u8; 3]> {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        points
            .iter()
            .map(|point| {
                let clip = view_projection(list, 1.0) * point.extend(1.0);
                let ndc = clip.truncate() / clip.w;
                assert!(
                    ndc.x.abs() < 1.0 && ndc.y.abs() < 1.0,
                    "{point} is on screen"
                );
                let x = ((ndc.x * 0.5 + 0.5) * PROBE_SIZE as f32) as usize;
                let y = ((0.5 - ndc.y * 0.5) * PROBE_SIZE as f32) as usize;
                let at = (y * PROBE_SIZE as usize + x) * 4;
                [pixels[at], pixels[at + 1], pixels[at + 2]]
            })
            .collect()
    }

    #[test]
    fn rays_darken_the_corner_and_leave_open_floor_alone() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let list = block_on_floor();
        let points = [CORNER, OPEN_FLOOR];
        let mut renderer = TextureRenderer::new(&device, &queue, PROBE_SIZE, PROBE_SIZE);
        renderer.set_graphics(&traced(
            RayTracedAmbientOcclusion::Off,
            AmbientOcclusion::Off,
        ));
        let off = colors(&mut renderer, &list, &points);
        for rays in [
            RayTracedAmbientOcclusion::Low,
            RayTracedAmbientOcclusion::High,
        ] {
            // With screen-space ambient occlusion off, the rays alone.
            renderer.set_graphics(&traced(rays, AmbientOcclusion::Off));
            let on = colors(&mut renderer, &list, &points);
            assert!(renderer.scene.ray_ao.is_some());
            assert!(renderer.stats().ray_tracing.instances >= 2);
            // Less than before RP1: the pale floor (0.8) gives back some of
            // it as light bouncing about the corner (`multi_bounce`).
            assert!(
                on[0][0] + 4 < off[0][0],
                "{rays:?}: the corner darkens: {on:?} vs {off:?}"
            );
            assert!(
                within(on[1], off[1], 2),
                "{rays:?}: open floor is unchanged: {on:?} vs {off:?}"
            );
        }
    }

    /// LE7: rays pass through cut-outs' holes, as they do for shadows.
    #[test]
    fn rays_pass_through_a_cut_outs_holes() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let block_with = |alpha: u8, key: u64| {
            let mut list = block_on_floor();
            let material = &mut list.items[1].material;
            material.alpha_cutoff = 0.5;
            material.base_color_texture = Some(std::sync::Arc::new(
                super::sun_shadows::AlphaTexture::new(key, alpha),
            ));
            list
        };
        let mut renderer = TextureRenderer::new(&device, &queue, PROBE_SIZE, PROBE_SIZE);
        renderer.set_graphics(&traced(
            RayTracedAmbientOcclusion::High,
            AmbientOcclusion::Off,
        ));
        let [solid] = colors(&mut renderer, &block_with(255, 1), &[CORNER])[..] else {
            unreachable!()
        };
        let [holes] = colors(&mut renderer, &block_with(0, 2), &[CORNER])[..] else {
            unreachable!()
        };
        let mut open = block_on_floor();
        open.items.truncate(1);
        let [none] = colors(&mut renderer, &open, &[CORNER])[..] else {
            unreachable!()
        };
        assert!(
            solid[0] + 6 < none[0],
            "where it isn't cut out it hides the corner: {solid:?} vs {none:?}"
        );
        assert!(
            within(holes, none, 2),
            "rays pass where it's cut out: {holes:?} vs {none:?}"
        );
    }

    #[test]
    fn rays_see_what_is_off_screen_and_screen_space_does_not() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // Looking straight down at the floor (which shows 7 units each way),
        // with a wall just past the left edge of the view and the floor
        // beside it just inside. Seen from above, the wall's top is
        // further off screen than its foot.
        let mut list = block_on_floor();
        list.items.truncate(1);
        list.camera = Camera {
            position: Vec3::new(0.0, 10.0, -10.0),
            look_at: Vec3::new(0.0, 0.0, -10.01),
            fov_y_degrees: 70.0,
        };
        let beside = Vec3::new(-6.8, 0.0, -10.0);
        let mut renderer = TextureRenderer::new(&device, &queue, PROBE_SIZE, PROBE_SIZE);
        renderer.set_graphics(&traced(
            RayTracedAmbientOcclusion::Off,
            AmbientOcclusion::Off,
        ));
        let open = colors(&mut renderer, &list, &[beside]);
        let open_frame = renderer.read_pixels();
        list.items.push(DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::new(2.0, 2.0, 8.0),
                glam::Quat::IDENTITY,
                Vec3::new(-8.3, 1.0, -10.0),
            ),
            // Darker than the floor, so it shows if it's on screen.
            material: Material {
                base_color: [0.2; 3],
                roughness: 1.0,
                ..Material::default()
            },
            ..list.items[0].clone()
        });
        let walled = colors(&mut renderer, &list, &[beside]);
        assert_eq!(
            renderer.read_pixels(),
            open_frame,
            "the wall itself is off screen"
        );
        assert_eq!(walled, open);

        // Each way of drawing ambient occlusion, without and with the wall.
        let mut with_and_without = |rays, screen_space| {
            renderer.set_graphics(&traced(rays, screen_space));
            let walled = colors(&mut renderer, &list, &[beside])[0];
            let wall = list.items.pop().unwrap();
            let open = colors(&mut renderer, &list, &[beside])[0];
            list.items.push(wall);
            (walled, open)
        };
        let (walled, open) =
            with_and_without(RayTracedAmbientOcclusion::Off, AmbientOcclusion::High);
        assert!(
            within(walled, open, 2),
            "screen-space can't see the wall: {walled:?} vs {open:?}"
        );
        let (walled, open) =
            with_and_without(RayTracedAmbientOcclusion::High, AmbientOcclusion::Off);
        // (By less since RP1's coloured bounce on the pale floor.)
        assert!(
            walled[0] + 3 < open[0],
            "the rays find it: {walled:?} vs {open:?}"
        );
    }

    #[test]
    fn past_the_ray_tracing_distance_the_rays_fade_out() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        // The block 80 units away; the rays reach 50.
        let mut list = block_on_floor();
        list.camera.position = Vec3::new(0.0, 40.0, 60.0);
        let reach = |rays| crate::GraphicsSettings {
            ray_tracing_distance: Some(50.0),
            ..traced(rays, AmbientOcclusion::Off)
        };
        let mut renderer = TextureRenderer::new(&device, &queue, PROBE_SIZE, PROBE_SIZE);
        renderer.set_graphics(&reach(RayTracedAmbientOcclusion::Off));
        renderer.render(&list).unwrap();
        let off = renderer.read_pixels();
        renderer.set_graphics(&reach(RayTracedAmbientOcclusion::High));
        renderer.render(&list).unwrap();
        assert!(renderer.scene.ray_ao.is_some());
        assert_eq!(renderer.read_pixels(), off);
    }

    #[test]
    fn turning_it_off_frees_it_and_draws_as_before() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let list = block_on_floor();
        let mut renderer = TextureRenderer::new(&device, &queue, PROBE_SIZE, PROBE_SIZE);
        renderer.render(&list).unwrap();
        let before = renderer.read_pixels();
        renderer.set_graphics(&traced(
            RayTracedAmbientOcclusion::Medium,
            AmbientOcclusion::Low,
        ));
        renderer.render(&list).unwrap();
        assert_ne!(renderer.read_pixels(), before);
        renderer.set_graphics(&msaa_default());
        renderer.render(&list).unwrap();
        assert!(renderer.scene.ray_ao.is_none());
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
        assert_eq!(renderer.read_pixels(), before);
    }
}

mod global_illumination {
    use super::super::realtime_gi::{
        PROBES, SUN_BEHIND_WALL, SUN_ON_WALL, bake, block, difference, probes_held, texels_held,
        with_volume, yard,
    };
    use super::*;
    use crate::RayTracedGlobalIllumination;
    use crate::renderer::light_probes::{CAMERA_PROBES, CAMERA_SPACINGS};

    /// How far apart the camera's finest probes stand.
    const CAMERA_SPACING: f32 = CAMERA_SPACINGS[0];

    fn traced(gi: RayTracedGlobalIllumination) -> crate::GraphicsSettings {
        crate::GraphicsSettings {
            shadow_quality: Some(crate::ShadowQuality::Medium),
            ray_traced_global_illumination: Some(gi),
            // The level named, in software too (not capped at Medium).
            software_gi_full_quality: Some(true),
            ..msaa_default()
        }
    }

    #[test]
    fn a_moving_sun_relights_the_probes_with_rays_toward_a_fresh_bake() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let lit = yard(SUN_ON_WALL);
        let moved = yard(SUN_BEHIND_WALL);
        let (before, after) = (bake(&device, &queue, &lit), bake(&device, &queue, &moved));
        let change = difference(&before, &after);
        // The world still holds the bake from before the sun moved.
        let world = with_volume(&moved, before.clone());
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
        // Medium updates 256 probes a frame, 64 of them traced: those never
        // traced first (the camera's finest 2,048 and the volume's 8 within
        // 33 frames), the rest relit from what their rays found, half
        // through the near ones; two seconds settle them.
        for _ in 0..120 {
            renderer.render(&world).unwrap();
        }
        assert_eq!(renderer.scene.probes_ray_traced(), Some(120 * 64));
        let relit = renderer.scene.probes_relit().unwrap();
        assert!(relit > 80 * 192, "relit once traced: {relit}");
        assert_eq!(renderer.scene.probes_traced(), None, "no faces drawn");
        let held = probes_held(&renderer);
        let to_after = difference(&held, &after);
        let to_before = difference(&held, &before);
        // Not all the way: rays light what they hit with the camera's
        // probes too (a further bounce off the floor and wall, which the
        // bake leaves out), so the probes come out a little brighter.
        assert!(
            to_after < 0.35 * change && to_after < 0.5 * to_before,
            "near the fresh bake ({to_after}), not the old one ({to_before}); the sun \
             moved {change}"
        );

        // Turning it off frees it and brings the bake back.
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Off));
        renderer.render(&world).unwrap();
        assert_eq!(renderer.scene.probes_ray_traced(), None);
        assert_eq!(probes_held(&renderer), before);
        assert!(renderer.stats().pass_time(FramePass::RayTracedGi).is_none());
    }

    #[test]
    fn the_red_wall_bounces_red_light_toward_the_probes_beside_it() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        red_wall_bounces_red(&device, &queue);
    }

    #[test]
    fn traced_in_software_the_red_wall_bounces_red_light_too() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let renderer = red_wall_bounces_red(&device, &queue);
        assert!(renderer.graphics().ray_traced_gi_in_software);
        let soft = renderer
            .scene
            .soft_scene
            .as_ref()
            .expect("a software scene");
        // The yard's floor and wall, both blocks: one mesh.
        assert_eq!(
            (soft.stats.items, soft.stats.meshes),
            (2, 1),
            "{:?}",
            soft.stats
        );
        assert_eq!((soft.stats.triangles, soft.stats.meshes_waiting), (12, 0));
        assert!(renderer.scene.ray_scene.is_none(), "no hardware scene");
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default()
        );
    }

    /// Rays walking each BVH node's nearer child first (2026-12-29) find
    /// what they found walking them in their stored order: the probes of a
    /// yard full of blocks, so the BVH has many levels, hold the same light
    /// after the same frames either way.
    #[test]
    fn traced_in_software_walking_the_nearer_box_first_finds_the_same_light() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let mut list = yard(SUN_ON_WALL);
        for index in 0..48 {
            let (x, z) = (
                (index % 8) as f32 * 2.4 - 8.4,
                (index / 8) as f32 * 2.4 - 6.0,
            );
            let height = 0.5 + (index % 5) as f32 * 0.6;
            list.items.push(block(
                Vec3::new(x, height / 2.0, z),
                Vec3::new(1.0, height, 1.0),
                [0.2 + 0.1 * (index % 4) as f32, 0.4, 0.3],
            ));
        }
        let world = with_volume(&list, vec![[[0.0; 3]; 4]; PROBES as usize]);
        let held = |stored: bool| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            renderer.render(&world).unwrap();
            renderer
                .scene
                .soft_scene
                .as_mut()
                .expect("a software scene")
                .stored_order = stored;
            for _ in 0..47 {
                renderer.render(&world).unwrap();
            }
            assert!(renderer.stats().gi.items >= 49, "{:?}", renderer.stats().gi);
            probes_held(&renderer)
        };
        let (nearer, stored) = (held(false), held(true));
        assert_eq!(nearer.len(), stored.len());
        let most = nearer
            .iter()
            .zip(&stored)
            .flat_map(|(a, b)| a.iter().zip(b).flat_map(|(a, b)| a.iter().zip(b)))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(most < 1e-3, "the probes differ by up to {most}");
        let brightest = nearer
            .iter()
            .map(|probe| probe[0][0])
            .fold(0.0f32, f32::max);
        assert!(brightest > 0.02, "lit at all: {brightest}");
    }

    /// A tree of the unit box's size (scaled by its item): a trunk 0.06
    /// wide up to 0.45, and a crown of 96 leaf cards round (0, 0.2, 0),
    /// 0.3 across, each two triangles, as a caller's mesh with key `key`.
    struct LittleTree {
        key: u64,
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        indices: Vec<u32>,
    }

    impl LittleTree {
        fn new(key: u64) -> Self {
            let mut positions: Vec<[f32; 3]> = Vec::new();
            let mut indices = Vec::new();
            let mut quad = |corners: [Vec3; 4]| {
                let first = positions.len() as u32;
                positions.extend(corners.map(|c| c.to_array()));
                indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            };
            // The trunk: four sides from the foot to the crown.
            let (w, foot, top) = (0.03, -0.5, -0.05);
            for (a, b) in [
                ((-w, -w), (w, -w)),
                ((w, -w), (w, w)),
                ((w, w), (-w, w)),
                ((-w, w), (-w, -w)),
            ] {
                quad([
                    Vec3::new(a.0, foot, a.1),
                    Vec3::new(b.0, foot, b.1),
                    Vec3::new(b.0, top, b.1),
                    Vec3::new(a.0, top, a.1),
                ]);
            }
            // The crown: cards spread through a ball, turned every way, by a
            // fixed sequence so it's the same each time.
            for index in 0..96u32 {
                let f = index as f32;
                let (u, v, r) = (
                    (f * 0.618_034).fract(),
                    (f * 0.414_214).fract(),
                    (f * 0.302_776).fract().sqrt(),
                );
                let (theta, phi) = (u * std::f32::consts::TAU, (2.0 * v - 1.0).acos());
                let middle = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin())
                    * r
                    * 0.36
                    * Vec3::new(1.0, 0.75, 1.0)
                    + Vec3::new(0.0, 0.2, 0.0);
                let (a, b) = (theta * 3.0, phi * 5.0);
                let across = Vec3::new(a.cos(), 0.3 * b.sin(), a.sin()).normalize() * 0.07;
                let up = Vec3::new(-a.sin() * b.cos(), b.sin().abs() + 0.2, a.cos() * b.cos())
                    .normalize()
                    * 0.07;
                quad([
                    middle - across - up,
                    middle + across - up,
                    middle + across + up,
                    middle - across + up,
                ]);
            }
            Self {
                key,
                normals: vec![[0.0, 1.0, 0.0]; positions.len()],
                positions,
                indices,
            }
        }
    }

    impl crate::MeshSource for LittleTree {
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

    /// A plant traced by its rough stand-in when asked for (2026-12-30: a
    /// box over its crown, letting through as much light as its leaves)
    /// shades and colours the probes under it about as its own leaves do: a
    /// tree of 200 triangles over the probes, its leaves cut-outs, traced as
    /// itself and as its stand-in of 12. Small leafy plants round them are
    /// left out of the scene by default, and change the probes by little.
    #[test]
    fn traced_in_software_a_plants_stand_in_shades_like_its_leaves_and_small_plants_are_left_out() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let mut list = yard(SUN_ON_WALL);
        let mut tree = block(
            Vec3::new(0.0, 4.5, 0.0),
            Vec3::new(9.0, 9.0, 9.0),
            [0.2, 0.45, 0.15],
        );
        tree.shape = Shape::Mesh(Arc::new(LittleTree::new(7101)));
        tree.material.alpha_cutoff = 0.5;
        tree.cull_distance = 300.0;
        list.items.push(tree);
        let bare = with_volume(&list, vec![[[0.0; 3]; 4]; PROBES as usize]);
        // Sixteen leafy tufts 0.6 across round the volume, a little apart.
        for index in 0..16 {
            let turn = index as f32 / 16.0 * std::f32::consts::TAU;
            let mut tuft = block(
                Vec3::new(turn.cos() * 4.0, 0.3, turn.sin() * 4.0),
                Vec3::splat(0.6),
                [0.3, 0.5, 0.2],
            );
            tuft.cull_distance = 120.0;
            tuft.material.alpha_cutoff = 0.5;
            list.items.push(tuft);
        }
        let tufted = with_volume(&list, vec![[[0.0; 3]; 4]; PROBES as usize]);
        let held = |world: &DrawList, left_out: crate::renderer::ray_soft::LeftOut| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            renderer.render(world).unwrap();
            renderer
                .scene
                .soft_scene
                .as_mut()
                .expect("a software scene")
                .left_out = left_out;
            for _ in 0..63 {
                renderer.render(world).unwrap();
            }
            (probes_held(&renderer), renderer.stats().gi)
        };
        let exact = crate::renderer::ray_soft::LeftOut {
            small_radius: 0.0,
            ..Default::default()
        };
        let rough = crate::renderer::ray_soft::LeftOut {
            stand_ins_from: Some(0.0),
            ..Default::default()
        };
        let (as_itself, itself) = held(&bare, exact);
        let (as_stand_in, stood) = held(&bare, rough);
        let (tufts_kept, kept) = held(&tufted, exact);
        let (tufts_out, out) = held(&tufted, crate::renderer::ray_soft::LeftOut::default());
        // The yard's two blocks and the tree; with the tufts, 16 more kept
        // or 16 left out.
        assert_eq!((itself.items, itself.small_plants), (3, 0), "{itself:?}");
        // The tree's own triangles as it's traced: 200, or its stand-in's 12.
        assert_eq!(itself.scattered_triangles, 200, "{itself:?}");
        assert_eq!(
            (stood.items, stood.scattered_triangles),
            (3, 12),
            "{stood:?}"
        );
        assert_eq!((kept.items, kept.small_plants), (19, 0), "{kept:?}");
        assert_eq!((out.items, out.small_plants), (3, 16), "{out:?}");
        // The probes under the crown (the upper four) and by the ground.
        let mean = |probes: &[[[f32; 3]; 4]], upper: bool| {
            let picked: Vec<&[[f32; 3]; 4]> = probes
                .iter()
                .enumerate()
                .filter(|(index, _)| (index / 2) % 2 == usize::from(upper))
                .map(|(_, probe)| probe)
                .collect();
            let sum = picked
                .iter()
                .fold(Vec3::ZERO, |sum, probe| sum + Vec3::from(probe[0]));
            sum / picked.len() as f32
        };
        for upper in [false, true] {
            let (a, b) = (mean(&as_itself, upper), mean(&as_stand_in, upper));
            let (c, d) = (mean(&tufts_kept, upper), mean(&tufts_out, upper));
            println!(
                "upper {upper}: as itself {a}, its stand-in {b}; tufts kept {c}, left out {d}"
            );
            let off = |x: Vec3, y: Vec3| ((x - y).abs() / x.max(Vec3::splat(1e-3))).max_element();
            assert!(
                off(a, b) < 0.2,
                "the stand-in's light is within a fifth of the tree's: {a} against {b}"
            );
            assert!(
                off(c, d) < 0.05,
                "small plants change it little: {c} against {d}"
            );
        }
    }

    #[test]
    fn traced_in_software_a_mesh_is_traced_with_its_simplest_copy() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let mut world = yard(SUN_ON_WALL);
        let mut square = block(Vec3::new(0.0, 1.0, 0.0), Vec3::ONE, [0.5; 3]);
        square.shape = Shape::Mesh(Arc::new(super::super::level_of_detail::Detailed {
            level: 0,
        }));
        world.items.push(square);
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Low));
        renderer.render(&world).unwrap();
        let soft = renderer
            .scene
            .soft_scene
            .as_ref()
            .expect("a software scene");
        // The block's 12, and the square's simplest copy's 16 of its 64.
        assert_eq!(
            (soft.stats.items, soft.stats.meshes),
            (3, 2),
            "{:?}",
            soft.stats
        );
        assert_eq!(soft.stats.triangles, 12 + 16);
        // Gone with the setting.
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Off));
        renderer.render(&world).unwrap();
        assert!(renderer.scene.soft_scene.is_none());
    }

    /// A flat grid of `side` × `side` squares in the unit square, two
    /// triangles each, as a caller's mesh with key `key`.
    struct Sheet {
        key: u64,
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        indices: Vec<u32>,
    }

    impl Sheet {
        fn new(key: u64, side: u32) -> Self {
            let corners = side + 1;
            let positions = (0..corners * corners)
                .map(|at| {
                    let (x, z) = (at % corners, at / corners);
                    [
                        x as f32 / side as f32 - 0.5,
                        0.0,
                        z as f32 / side as f32 - 0.5,
                    ]
                })
                .collect::<Vec<_>>();
            let indices = (0..side * side)
                .flat_map(|at| {
                    let (x, z) = (at % side, at / side);
                    let corner = z * corners + x;
                    [
                        corner,
                        corner + corners,
                        corner + 1,
                        corner + 1,
                        corner + corners,
                        corner + corners + 1,
                    ]
                })
                .collect();
            Self {
                key,
                normals: vec![[0.0, 1.0, 0.0]; positions.len()],
                positions,
                indices,
            }
        }
    }

    impl crate::MeshSource for Sheet {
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

    fn sheet(key: u64, side: u32, at: Vec3) -> DrawItem {
        let mut item = block(at, Vec3::new(4.0, 1.0, 4.0), [0.5; 3]);
        item.shape = Shape::Mesh(Arc::new(Sheet::new(key, side)));
        item
    }

    #[test]
    fn traced_in_software_a_big_mesh_is_built_off_the_frame_and_a_new_one_is_written_alone() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        // A sheet of 20,000 triangles: more than a frame builds itself
        // (`TRIANGLES_PER_FRAME`), so rayon's pool builds it and it joins a
        // later frame. Before (2026-11-29) the frame built it, holding its
        // thread up for as long as that took.
        let mut world = yard(SUN_ON_WALL);
        world.items.push(sheet(7001, 100, Vec3::new(0.0, 0.2, 3.0)));
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Low));
        renderer.render(&world).unwrap();
        let first = renderer.scene.soft_scene.as_ref().unwrap().stats;
        assert_eq!(
            (first.items, first.meshes, first.meshes_waiting),
            (2, 1, 1),
            "{first:?}"
        );
        let mut frames = 1;
        while renderer
            .scene
            .soft_scene
            .as_ref()
            .unwrap()
            .stats
            .meshes_waiting
            > 0
        {
            assert!(frames < 600, "built within 600 frames");
            std::thread::sleep(std::time::Duration::from_millis(5));
            renderer.render(&world).unwrap();
            frames += 1;
        }
        let built = renderer.scene.soft_scene.as_ref().unwrap().stats;
        assert_eq!((built.items, built.meshes), (3, 2), "{built:?}");
        assert_eq!(built.triangles, 12 + 20_000);

        // Nothing changed: only the header is written.
        renderer.render(&world).unwrap();
        let still = renderer.scene.soft_scene.as_ref().unwrap().stats;
        assert_eq!(still.words_written, 1, "{still:?}");

        // A new small mesh: it's written after the others, with the items'
        // part, not the big sheet's BVH again.
        world.items.push(sheet(7002, 2, Vec3::new(3.0, 0.2, 3.0)));
        renderer.render(&world).unwrap();
        let added = renderer.scene.soft_scene.as_ref().unwrap().stats;
        assert_eq!(
            (added.items, added.meshes, added.holes),
            (4, 3, 0),
            "{added:?}"
        );
        assert!(
            added.words_written < 2_000,
            "the new mesh and the items, not every mesh: {added:?}"
        );

        // A camera that moves a little, within one step of the reach's grid,
        // keeps the items as they were.
        world.camera.position += Vec3::new(0.05, 0.0, 0.0);
        renderer.render(&world).unwrap();
        let moved = renderer.scene.soft_scene.as_ref().unwrap().stats;
        assert_eq!(moved.words_written, 1, "{moved:?}");
    }

    /// Traces the yard's probes from nothing with Medium, and checks the
    /// sunlit red wall's light reaches them.
    fn red_wall_bounces_red(device: &wgpu::Device, queue: &wgpu::Queue) -> TextureRenderer {
        let lit = yard(SUN_ON_WALL);
        // Starting from nothing, not a bake.
        let world = with_volume(&lit, vec![[[0.0; 3]; 4]; PROBES as usize]);
        let mut renderer = TextureRenderer::new(device, queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
        // Three times round the camera's finest probes and the volume's.
        for _ in 0..48 {
            renderer.render(&world).unwrap();
        }
        let held = probes_held(&renderer);
        for probe in &held {
            let [c0, _, _, c3] = *probe;
            assert!(
                c0.iter().all(|&c| c > 0.05),
                "lit from all around: {probe:?}"
            );
            // Band 1's X coefficient: more light from +X (the sunlit red
            // wall) than -X, and redder than it is green.
            assert!(c3[0] > 0.0 && c3[0] > c3[1], "red from the wall: {probe:?}");
        }
        renderer
    }

    /// The volume's probes' light from below (band 0 less band 1's Y
    /// coefficient), summed over them and the three colours, after 48
    /// frames of software ray traced GI over `world` from dark.
    fn light_from_below(device: &wgpu::Device, queue: &wgpu::Queue, world: &DrawList) -> f32 {
        let mut renderer = TextureRenderer::new(device, queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
        for _ in 0..48 {
            renderer.render(world).unwrap();
        }
        probes_held(&renderer)
            .iter()
            .map(|[c0, c1, _, _]| (0..3).map(|i| c0[i] - c1[i]).sum::<f32>())
            .sum()
    }

    /// Snow lying on a dark yard bounces the sun's light up as snow does,
    /// not as the dark ground under it; under a roof it lies on nothing.
    #[test]
    fn traced_in_software_lying_snow_bounces_light_and_none_under_a_roof() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        // A dark floor and the sun from -X, not too high.
        let mut bare = yard(Vec3::new(-1.0, 0.5, 0.1));
        bare.items = vec![block(
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(20.0, 0.5, 20.0),
            [0.08, 0.08, 0.08],
        )];
        let bare = with_volume(&bare, vec![[[0.0; 3]; 4]; PROBES as usize]);
        let mut snowed = bare.clone();
        snowed.weather.snow = 1.0;
        let (dark, white) = (
            light_from_below(&device, &queue, &bare),
            light_from_below(&device, &queue, &snowed),
        );
        assert!(white > dark * 3.0, "snow {white}, bare {dark}");
        // A roof 4 units over the whole yard: the sun still reaches under
        // it from the side (the floor's -X fifth), but nothing lies there.
        let roofed = |list: &DrawList| {
            let mut list = list.clone();
            list.items.push(block(
                Vec3::new(0.0, 4.1, 0.0),
                Vec3::new(20.0, 0.2, 20.0),
                [0.08, 0.08, 0.08],
            ));
            list
        };
        let (dark, white) = (
            light_from_below(&device, &queue, &roofed(&bare)),
            light_from_below(&device, &queue, &roofed(&snowed)),
        );
        assert!(
            (white - dark).abs() < dark * 0.15 + 1e-3,
            "roofed: snow {white}, bare {dark}"
        );
    }

    /// A closed dark room (walls and roof 0.2 thick) in a sunlit yard, its
    /// +X wall at x = 3 between two columns of the camera's finest probes
    /// (they stand at 1.5 and 4.5), and the camera inside, looking down at
    /// the floor from under the roof (x from about -2.7 to 2.7).
    fn dark_room_by_a_sunlit_yard() -> DrawList {
        let grey = [0.6, 0.6, 0.6];
        let mut list = yard(Vec3::new(1.0, 1.5, 0.3));
        list.items = vec![
            block(Vec3::new(0.0, -0.25, 0.0), Vec3::new(60.0, 0.5, 60.0), grey),
            // The walls: +X, -X, +Z, -Z; then the roof.
            block(Vec3::new(3.1, 1.6, 0.0), Vec3::new(0.2, 3.2, 12.4), grey),
            block(Vec3::new(-6.1, 1.6, 0.0), Vec3::new(0.2, 3.2, 12.4), grey),
            block(Vec3::new(-1.5, 1.6, 6.1), Vec3::new(9.4, 3.2, 0.2), grey),
            block(Vec3::new(-1.5, 1.6, -6.1), Vec3::new(9.4, 3.2, 0.2), grey),
            block(Vec3::new(-1.5, 3.1, 0.0), Vec3::new(9.4, 0.2, 12.4), grey),
        ];
        for floor in &mut list.items {
            floor.material.roughness = 1.0;
        }
        list.camera = Camera {
            position: Vec3::new(0.0, 2.7, 0.0),
            look_at: Vec3::new(0.0, 0.0, 0.01),
            fov_y_degrees: 90.0,
        };
        list
    }

    /// The mean brightness (0 to 255) of the floor's two strips nearest the
    /// picture's left and right edges, darker first: the room's floor by
    /// its -X wall's probes and by its +X wall, which has the sunlit yard's
    /// probes just outside it.
    fn floor_by_each_wall(renderer: &TextureRenderer) -> (f32, f32) {
        let (width, height) = renderer.size();
        let pixels = renderer.read_pixels();
        let strip = |columns: std::ops::Range<u32>| {
            let mut sum = 0.0;
            let mut count = 0.0;
            for y in height / 4..3 * height / 4 {
                for x in columns.clone() {
                    let at = 4 * (y * width + x) as usize;
                    sum += (0..3).map(|c| f32::from(pixels[at + c])).sum::<f32>() / 3.0;
                    count += 1.0;
                }
            }
            sum / count
        };
        let (left, right) = (strip(1..width / 8), strip(width - width / 8..width - 1));
        (left.min(right), left.max(right))
    }

    /// Probe visibility (DDGI-style, `probe_visibility`): a probe in the
    /// sunlit yard just outside a thin wall doesn't light the floor inside
    /// it. Without it, the floor by the wall took most of a third of its
    /// light from those probes, and glowed.
    #[test]
    fn traced_in_software_light_doesnt_leak_through_a_thin_wall_into_a_dark_room() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let world = dark_room_by_a_sunlit_yard();
        let floors = |visibility: bool| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            renderer.scene.light_probes.visibility_off = !visibility;
            for _ in 0..48 {
                renderer.render(&world).unwrap();
            }
            assert_eq!(
                renderer.scene.light_probes.visibility_first() != 0,
                visibility
            );
            floor_by_each_wall(&renderer)
        };
        let (far, near) = floors(false);
        let (far_seen, near_seen) = floors(true);
        eprintln!("without: {far} by -X, {near} by +X; with: {far_seen}, {near_seen}");
        assert!(near > far + 12.0, "it leaks without: {near} against {far}");
        assert!(
            near_seen < far_seen + 0.25 * (near - far),
            "it doesn't with: {near_seen} against {far_seen} (without: {near} against {far})"
        );
    }

    /// And it takes nothing from open ground: the yard's sunlit floor in
    /// front of its red wall, which the wall bounces red light onto, is lit
    /// about the same with it as without.
    #[test]
    fn traced_in_software_probe_visibility_leaves_open_ground_lit_as_it_was() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let mut world = yard(SUN_ON_WALL);
        world.camera = Camera {
            position: Vec3::new(-2.0, 2.5, 0.0),
            look_at: Vec3::new(2.0, 0.5, 0.0),
            fov_y_degrees: 60.0,
        };
        let lit = |visibility: bool| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            renderer.scene.light_probes.visibility_off = !visibility;
            for _ in 0..48 {
                renderer.render(&world).unwrap();
            }
            let pixels = renderer.read_pixels();
            let mean = |c: usize| {
                pixels.chunks(4).map(|p| f32::from(p[c])).sum::<f32>() / (pixels.len() / 4) as f32
            };
            [mean(0), mean(1), mean(2)]
        };
        let (without, with) = (lit(false), lit(true));
        eprintln!("without {without:?}, with {with:?}");
        for c in 0..3 {
            assert!(
                (with[c] - without[c]).abs() < 0.08 * without[c] + 2.0,
                "channel {c}: {with:?} against {without:?}"
            );
        }
    }

    /// A closed corridor (x from 1.9 to 4.1, roofed at 4.1) in a sunlit
    /// yard on thick ground, its walls and roof 1.2 thick and standing over
    /// the camera's finest probes (at 1.5 and 4.5 each way): every probe
    /// round its floor is inside a wall, the roof or the ground. The camera
    /// is inside, looking down at the floor.
    fn corridor_in_thick_walls() -> DrawList {
        let grey = [0.6, 0.6, 0.6];
        let mut list = yard(Vec3::new(1.0, 1.5, 0.3));
        list.items = vec![
            block(Vec3::new(0.0, -2.0, 0.0), Vec3::new(60.0, 4.0, 60.0), grey),
            // The walls: -X, +X, +Z, -Z; then the roof.
            block(Vec3::new(1.3, 2.65, 0.0), Vec3::new(1.2, 5.3, 14.4), grey),
            block(Vec3::new(4.7, 2.65, 0.0), Vec3::new(1.2, 5.3, 14.4), grey),
            block(Vec3::new(3.0, 2.65, 6.6), Vec3::new(4.6, 5.3, 1.2), grey),
            block(Vec3::new(3.0, 2.65, -6.6), Vec3::new(4.6, 5.3, 1.2), grey),
            block(Vec3::new(3.0, 4.7, 0.0), Vec3::new(4.6, 1.2, 14.4), grey),
        ];
        for item in &mut list.items {
            item.material.roughness = 1.0;
        }
        list.camera = Camera {
            position: Vec3::new(3.0, 3.6, 0.0),
            look_at: Vec3::new(3.0, 0.0, 0.01),
            fov_y_degrees: 90.0,
        };
        list
    }

    /// Lighting's flat ambient light fills only what the sky does
    /// (`open_ambient`): in a closed room lit by ray traced GI's probes, a
    /// stronger one leaves the floor as dark as it was, where it used to
    /// light the walls a flat blue and build up in the room's probes, its
    /// rays adding it again at each bounce. With GI off, nothing says
    /// what's around, and it still lights the floor.
    #[test]
    fn traced_in_software_a_closed_room_takes_no_flat_ambient_light() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let floor = |gi: RayTracedGlobalIllumination, ambient: f32| {
            let mut world = dark_room_by_a_sunlit_yard();
            world.ambient.intensity = ambient;
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(gi));
            let frames = if gi == RayTracedGlobalIllumination::Off {
                2
            } else {
                48
            };
            for _ in 0..frames {
                renderer.render(&world).unwrap();
            }
            let (darker, lighter) = floor_by_each_wall(&renderer);
            0.5 * (darker + lighter)
        };
        let (plain, strong) = (
            floor(RayTracedGlobalIllumination::Medium, 0.0),
            floor(RayTracedGlobalIllumination::Medium, 0.3),
        );
        let (off_plain, off_strong) = (
            floor(RayTracedGlobalIllumination::Off, 0.0),
            floor(RayTracedGlobalIllumination::Off, 0.3),
        );
        eprintln!(
            "the floor: with GI {plain} without ambient, {strong} with; GI off {off_plain}, {off_strong}"
        );
        assert!(
            off_strong > off_plain + 10.0,
            "GI off, it lights the floor: {off_strong} against {off_plain}"
        );
        // What's left comes in where the room's probes leak a little of the
        // yard's light (its walls are thinner than their spacing), and the
        // flat light with it: before, the stronger light took the floor
        // from 17 to 106 (twice what it adds with GI off), now to 31.
        assert!(
            strong - plain < 0.5 * (off_strong - off_plain),
            "with GI, the closed room takes little: {strong} against {plain} (GI off: \
             {off_strong} against {off_plain})"
        );
    }

    /// Probe relocation (DDGI-style, `gi_relocate`): the corridor's probes
    /// are moved out of its walls and roof into it, and light its floor as
    /// dark as it is. Left out where they stand, the corridor took its
    /// light from the coarser probes round it, out in the sunlit yard.
    #[test]
    fn traced_in_software_probes_in_thick_walls_move_out_and_light_the_corridor_between() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let world = corridor_in_thick_walls();
        let floor = |relocation: bool| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            renderer.scene.light_probes.relocation_off = !relocation;
            for _ in 0..48 {
                renderer.render(&world).unwrap();
            }
            assert_eq!(renderer.scene.light_probes.relocates(), relocation);
            // The floor's middle, between the walls.
            let (width, height) = renderer.size();
            let pixels = renderer.read_pixels();
            let mut sum = 0.0;
            let mut count = 0.0;
            for y in height / 4..3 * height / 4 {
                for x in width / 2 - width / 8..width / 2 + width / 8 {
                    let at = 4 * (y * width + x) as usize;
                    sum += (0..3).map(|c| f32::from(pixels[at + c])).sum::<f32>() / 3.0;
                    count += 1.0;
                }
            }
            sum / count
        };
        let (left_out, moved) = (floor(false), floor(true));
        eprintln!("the corridor's floor: {left_out} with its probes left out, {moved} moved");
        assert!(left_out > 12.0, "it's lit from outside: {left_out}");
        assert!(
            moved < 0.25 * left_out,
            "it's dark with them moved: {moved} against {left_out}"
        );
    }

    /// A grey floor under a roof of leaves (a green cut-out card with no
    /// holes, letting `through` of the light behind it through), the sun
    /// high over it, with the volume's probes under the roof starting dark.
    fn under_leaves(through: f32) -> DrawList {
        let mut roof = block(
            Vec3::new(0.0, 6.0, 0.0),
            Vec3::new(30.0, 0.05, 30.0),
            [0.25, 0.6, 0.12],
        );
        roof.material.alpha_cutoff = 0.5;
        roof.material.translucency = through;
        roof.material.base_color_texture = Some(std::sync::Arc::new(
            super::sun_shadows::AlphaTexture::new(41, 255),
        ));
        let mut list = yard(Vec3::new(0.2, 1.0, 0.1));
        list.items[1] = roof;
        with_volume(&list, vec![[[0.0; 3]; 4]; PROBES as usize])
    }

    /// Light that comes through leaves reaches the probes under them, green:
    /// a canopy is lit from above by the sun and the sky and lets some of
    /// it through, so the shade under trees isn't black and grey.
    #[test]
    fn light_through_a_roof_of_leaves_reaches_the_probes_under_it_green() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let held = |through: f32| {
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            let world = under_leaves(through);
            for _ in 0..48 {
                renderer.render(&world).unwrap();
            }
            // The probes' light from straight overhead: band 0 plus band
            // 1's Y coefficient, summed over the eight.
            probes_held(&renderer)
                .iter()
                .fold([0.0f32; 3], |sum, [c0, c1, _, _]| {
                    [0, 1, 2].map(|i| sum[i] + c0[i] * 0.282_095 + c1[i] * 0.488_603)
                })
        };
        let opaque = held(0.0);
        let leaves = held(0.42);
        assert!(
            leaves[1] > opaque[1] * 1.3,
            "more light from above through the leaves: {leaves:?} vs {opaque:?}"
        );
        let added = [0, 1, 2].map(|i| leaves[i] - opaque[i]);
        assert!(
            added[1] > added[0] && added[1] > added[2] * 2.0,
            "and what they let through is green: {added:?}"
        );
    }

    /// A leaf atlas's see-through background isn't counted in the color
    /// rays find on it: a green leaf on a black ground is green, not dark
    /// grey.
    #[test]
    fn a_textures_average_color_leaves_out_its_see_through_pixels() {
        use crate::renderer::ray_tracing::average_color;
        let mut rgba = Vec::new();
        for i in 0..64 {
            rgba.extend_from_slice(&if i % 4 == 0 {
                [60, 160, 40, 255]
            } else {
                [0, 0, 0, 0]
            });
        }
        let leaf = average_color(&rgba, 8);
        let alone = average_color(&[60, 160, 40, 255], 1);
        for (a, b) in leaf.iter().zip(alone) {
            assert!((a - b).abs() < 1e-4, "{leaf:?} vs {alone:?}");
        }
        assert_eq!(
            average_color(&[9, 9, 9, 0], 1),
            [0.5; 3],
            "nothing to see: mid grey"
        );
        // An opaque picture is averaged as it was.
        let opaque = average_color(&[0, 0, 0, 255, 255, 255, 255, 255], 2);
        assert!((opaque[0] - 0.5).abs() < 1e-4, "{opaque:?}");
    }

    /// A leaf atlas whose leaves sit in cells with see-through gaps between
    /// them (Overgrown Street's trees, 2048 × 1024, four cells across) is
    /// found leaf green, not mid grey: the samples are spread over the
    /// picture, not lined up on the gaps (before 2026-12-02 every 512th
    /// pixel of a row, so columns 0, 512, 1024 and 1536 only).
    #[test]
    fn a_leaf_atlas_with_gaps_between_its_cells_is_found_its_leaves_color() {
        use crate::renderer::ray_tracing::{average_channels, average_color};
        let (width, height) = (2048usize, 1024usize);
        let leaf = [60u8, 160, 40, 255];
        let mut rgba = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                // A see-through gap 16 pixels wide at each 512-pixel cell's
                // edge, the leaf inside.
                if x % 512 >= 16 {
                    rgba[(y * width + x) * 4..][..4].copy_from_slice(&leaf);
                }
            }
        }
        let found = average_color(&rgba, width as u32);
        let alone = average_color(&leaf, 1);
        for (a, b) in found.iter().zip(alone) {
            assert!((a - b).abs() < 1e-4, "{found:?} vs {alone:?}");
        }
        // The same spread for a terrain's weights: the opaque share, not
        // the gaps' 0.
        let alpha = average_channels(&rgba, width as u32)[3];
        assert!((alpha - 496.0 / 512.0).abs() < 0.03, "{alpha}");
    }

    /// Rays find a terrain's ground in its layers' colors, by how much of
    /// it each covers, not a material's default grey: a forest floor of
    /// brown leaf litter bounces brown light (Overgrown Street, 2026-12-01).
    #[test]
    fn rays_find_a_terrain_in_its_layers_colors() {
        use crate::renderer::ray_tracing::surface_of;
        use crate::renderer::tests::Weights;
        let layer = |color: [f32; 3]| crate::TerrainLayer {
            color,
            ..crate::renderer::terrain::tests::layer()
        };
        let terrain = |weights: [u8; 4]| crate::Material {
            terrain: Some(crate::TerrainSurface {
                layers: std::sync::Arc::new(crate::TerrainLayers {
                    id: 5,
                    key: 5,
                    layers: vec![layer([0.4, 0.25, 0.1]), layer([0.2, 0.5, 0.1])],
                    view: crate::TerrainView::Shaded,
                    height_range: [0.0, 1.0],
                    grid_origin: [0.0, 0.0],
                    grid_cell: [1.0, 1.0],
                    on_mesh: false,
                    aging: Vec::new(),
                    shore: None,
                }),
                weights: [
                    std::sync::Arc::new(Weights(u64::from(weights[0]) + 900, weights)),
                    std::sync::Arc::new(Weights(899, [0; 4])),
                ],
                ground: None,
            }),
            ..crate::Material::default()
        };
        let mut averages = Default::default();
        let litter = linear_color([0.4, 0.25, 0.1]);
        let moss = linear_color([0.2, 0.5, 0.1]);
        let found = |weights, averages: &mut crate::renderer::ray_tracing::TextureAverages| {
            Vec3::from_slice(&surface_of(&terrain(weights), averages).0[0][..3])
        };
        assert!(found([255, 0, 0, 0], &mut averages).abs_diff_eq(litter, 1e-3));
        let half = found([127, 128, 0, 0], &mut averages);
        assert!(half.abs_diff_eq((litter + moss) * 0.5, 2e-3), "{half}");
        // No weight anywhere: the material's own color, as before.
        let none = found([0; 4], &mut averages);
        assert!(none.abs_diff_eq(linear_color([0.64; 3]), 1e-3), "{none}");
    }

    /// The yard with no light probe volume, seen from `camera`, with a
    /// solid block of 4 units around `(-4.5, 4.5, 1.5)`: one of the
    /// camera's probes from (-8, 3, 0), whose grid's middle is (-9, 3, 0).
    fn yard_with_block(camera: Vec3) -> DrawList {
        let mut list = yard(SUN_ON_WALL);
        list.items.push(block(
            Vec3::new(-4.5, 4.5, 1.5),
            Vec3::splat(4.0),
            [0.5, 0.5, 0.5],
        ));
        list.camera = Camera {
            position: camera,
            look_at: Vec3::new(0.0, 1.5, 0.0),
            fov_y_degrees: 60.0,
        };
        list
    }

    /// Which of the camera's probes stands at `point`, for a grid whose
    /// middle is `middle`.
    fn camera_probe_at(middle: Vec3, point: Vec3) -> usize {
        let [nx, ny, _] = CAMERA_PROBES.map(|count| count as usize);
        let half = Vec3::from_array(CAMERA_PROBES.map(|count| count as f32)) * 0.5;
        let at = ((point - middle) / CAMERA_SPACING + half - 0.5).round();
        at.x as usize + nx * (at.y as usize + ny * at.z as usize)
    }

    /// The time budget (`ray_gi_budget.rs`): a batch that takes longer on
    /// the GPU than its budget makes the next ones smaller, down to an
    /// eighth of the setting's, and a budget it fits leaves them whole.
    #[test]
    fn traced_in_software_a_batch_over_its_time_budget_makes_the_next_smaller() {
        let instance = crate::adapters::instance();
        let Ok(adapter) = pollster::block_on(crate::adapters::adapter(&instance, None)) else {
            return skipped();
        };
        if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            eprintln!("skipped: the adapter has no timestamps");
            return;
        }
        let mut descriptor = crate::adapters::small_gpu();
        descriptor.required_features |= wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).unwrap();
        let world = yard_with_block(Vec3::new(-8.0, 3.0, 0.0));
        let traced_per_frame = |budget_ms: f32| {
            let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
            renderer.render(&world).unwrap();
            renderer.scene.ray_gi.as_mut().unwrap().budget_ms = Some(budget_ms);
            for _ in 0..8 {
                renderer.render(&world).unwrap();
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            }
            let before = renderer.scene.probes_ray_traced().unwrap();
            renderer.render(&world).unwrap();
            let gi = renderer.scene.ray_gi.as_ref().unwrap();
            (gi.probes_traced - before, gi.last_scale())
        };
        // Medium traces 64 a frame.
        assert_eq!(traced_per_frame(1e6), (64, 1.0), "a budget it fits");
        let (traced, scale) = traced_per_frame(1e-6);
        assert_eq!(scale, crate::renderer::ray_gi_budget::LEAST_SCALE);
        assert_eq!(traced, 8, "an eighth of Medium's 64");
    }

    #[test]
    fn without_a_volume_the_camera_brings_probes_and_one_inside_a_block_is_left_out() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let renderer = camera_probes_inside_a_block_are_left_out(&device, &queue);
        assert!(renderer.stats().ray_tracing.instances > 0);
    }

    #[test]
    fn traced_in_software_a_probe_inside_a_block_is_left_out_too() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let renderer = camera_probes_inside_a_block_are_left_out(&device, &queue);
        assert!(renderer.scene.soft_scene.is_some());
    }

    /// Traces the yard with a block and no volume, and checks the camera's
    /// probe inside the block is left out and one in the open is lit.
    fn camera_probes_inside_a_block_are_left_out(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> TextureRenderer {
        let world = yard_with_block(Vec3::new(-8.0, 3.0, 0.0));
        let mut renderer = TextureRenderer::new(device, queue, 32, 32);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
        // Medium traces 64 a frame, those never traced first: every one of
        // the finest 2,048 within 32.
        for _ in 0..33 {
            renderer.render(&world).unwrap();
        }
        assert_eq!(renderer.scene.probes_ray_traced(), Some(33 * 64));
        let all = texels_held(&renderer);
        assert_eq!(
            all.len(),
            4 * 2048,
            "the camera's grids out to High's 400 units and no others"
        );
        // The finest grid first.
        let held = &all[..2048];
        let middle = Vec3::new(-9.0, 3.0, 0.0);
        let inside = held[camera_probe_at(middle, Vec3::new(-4.5, 4.5, 1.5))];
        assert_eq!(inside[0][3], 2.0, "inside the block: left out: {inside:?}");
        let open = held[camera_probe_at(middle, Vec3::new(-4.5, 1.5, -4.5))];
        assert_eq!(open[0][3], 0.0, "in the open: used: {open:?}");
        assert!(open[0][..3].iter().all(|&c| c > 0.05), "and lit: {open:?}");
        let left_out = held.iter().filter(|probe| probe[0][3] > 0.5).count();
        assert!(
            left_out < 64,
            "only the few inside things are left out: {left_out}"
        );
        renderer
    }

    #[test]
    fn the_camera_probes_move_with_it_and_keep_their_light() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
        for _ in 0..17 {
            renderer
                .render(&yard_with_block(Vec3::new(-8.0, 3.0, 0.0)))
                .unwrap();
        }
        let before = texels_held(&renderer);
        // One spacing along +X: the grid's middle goes from -9 to -6.
        renderer
            .render(&yard_with_block(Vec3::new(-8.0 + CAMERA_SPACING, 3.0, 0.0)))
            .unwrap();
        assert_eq!(renderer.scene.light_probes.moves, 1);
        let after = texels_held(&renderer);
        let [nx, ny, nz] = CAMERA_PROBES.map(|count| count as usize);
        let (mut kept, mut untraced) = (0, 0);
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let index = x + nx * (y + ny * z);
                    if x + 1 < nx {
                        // Where the probe one along stood before.
                        kept += usize::from(after[index] == before[index + 1]);
                    } else {
                        untraced += usize::from(after[index][0][3] == 2.0);
                    }
                }
            }
        }
        // This frame's batch (up to 256 of the finest grid's probes) was
        // updated after the move, so those differ.
        assert!(kept >= 1920 - 256, "kept their light: {kept} of 1920");
        // Its 64 traced are those whose rays aren't kept for where they
        // stand: the new row's first (each the last of its row along X).
        assert!(
            (64..=64 + 16).contains(&untraced),
            "the new row starts untraced, then is traced first: {untraced} of 128"
        );
        // Back where it was: copied along again, not started over.
        renderer
            .render(&yard_with_block(Vec3::new(-8.0, 3.0, 0.0)))
            .unwrap();
        assert_eq!(renderer.scene.light_probes.moves, 2);
        assert_eq!(renderer.scene.light_probes.uploads, 1);
    }

    #[test]
    fn software_ray_traced_gi_stays_steady_on_a_still_scene() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let world = yard_with_block(Vec3::new(-8.0, 5.0, 8.0));
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Low));
        assert!(renderer.graphics().ray_traced_gi_in_software);
        // Warm up until every near probe has been traced multiple times.
        for _ in 0..96 {
            renderer.render(&world).unwrap();
        }
        let mut prev = renderer.read_pixels();
        let mut worst_mean_diff = 0.0f32;
        for _ in 0..40 {
            renderer.render(&world).unwrap();
            let curr = renderer.read_pixels();
            let sum: u64 = prev
                .chunks_exact(4)
                .zip(curr.chunks_exact(4))
                .map(|(a, b)| {
                    u64::from(a[0].abs_diff(b[0]))
                        + u64::from(a[1].abs_diff(b[1]))
                        + u64::from(a[2].abs_diff(b[2]))
                })
                .sum();
            let mean = sum as f32 / (3 * (prev.len() / 4)) as f32;
            worst_mean_diff = worst_mean_diff.max(mean);
            prev = curr;
        }
        assert!(
            worst_mean_diff < 1.0,
            "software ray traced GI flickered on a still scene: worst mean channel delta {worst_mean_diff}"
        );
    }

    #[test]
    fn medium_traces_fewer_probes_once_none_waits_and_all_again_as_new_ones_come() {
        // Medium traces 48 probes a frame instead of 64 once every probe in
        // reach is traced where it stands, and 64 again as soon as one
        // waits: with 48 all the time, a run into a house left its hall
        // dark for a second (2026-12-30).
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&traced(RayTracedGlobalIllumination::Medium));
        assert!(renderer.graphics().ray_traced_gi_in_software);
        let here = yard_with_block(Vec3::new(-8.0, 5.0, 8.0));
        renderer.render(&here).unwrap();
        // However slow this GPU, the whole batch (not held to a time).
        renderer.scene.ray_gi.as_mut().unwrap().budget_ms = Some(1e9);
        renderer.render(&here).unwrap();
        assert_eq!(renderer.stats().gi.traced, 64, "all waiting at first");
        let settled = (0..600)
            .find(|_| {
                renderer.render(&here).unwrap();
                renderer.stats().gi.traced == 48
            })
            .expect("48 a frame once none waits");
        println!("48 a frame after {settled} frames");
        for _ in 0..4 {
            renderer.render(&here).unwrap();
            assert_eq!(renderer.stats().gi.traced, 48, "still at rest");
        }
        // Far off: new probes come into reach and wait.
        renderer
            .render(&yard_with_block(Vec3::new(-8.0, 5.0, 200.0)))
            .unwrap();
        assert_eq!(renderer.stats().gi.traced, 64, "new ones waiting");
    }

    #[test]
    fn without_ray_queries_or_compute_shaders_nothing_is_traced() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        for world in [
            with_volume(&yard(SUN_ON_WALL), vec![[[0.0; 3]; 4]; PROBES as usize]),
            yard(SUN_ON_WALL),
        ] {
            let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
            renderer.set_graphics(&traced(RayTracedGlobalIllumination::High));
            renderer.limit_capabilities(&crate::Capabilities {
                compute_shaders: false,
                ..*renderer.capabilities()
            });
            renderer.render(&world).unwrap();
            assert_eq!(renderer.scene.probes_ray_traced(), None);
            assert!(renderer.scene.soft_scene.is_none());
            let probes = world.light_probe_volumes.len() * PROBES as usize;
            assert_eq!(
                texels_held(&renderer).len(),
                probes.max(1),
                "no camera probes"
            );
            assert!(
                renderer
                    .graphics()
                    .notes
                    .iter()
                    .any(|note| note.contains("GI is off"))
            );
        }
    }

    /// A long closed hallway (inside x -4 to 4, y 0 to 7, z -2 to 42, its
    /// walls and roof 0.4 thick) in a sunlit yard: no window, no door. Its
    /// end wall (z = 42) is past the camera's finest probes from its other
    /// end, so there it's lit by the next grid's, 12 apart, wider than the
    /// hallway.
    fn long_closed_hallway(camera_z: f32, fov: f32) -> DrawList {
        let grey = [0.7, 0.7, 0.7];
        let mut list = yard(Vec3::new(1.0, 1.5, 0.3));
        list.items = vec![
            block(
                Vec3::new(0.0, -0.25, 20.0),
                Vec3::new(120.0, 0.5, 120.0),
                grey,
            ),
            block(Vec3::new(4.2, 3.5, 20.0), Vec3::new(0.4, 7.0, 44.8), grey),
            block(Vec3::new(-4.2, 3.5, 20.0), Vec3::new(0.4, 7.0, 44.8), grey),
            block(Vec3::new(0.0, 3.5, 42.2), Vec3::new(8.8, 7.0, 0.4), grey),
            block(Vec3::new(0.0, 3.5, -2.2), Vec3::new(8.8, 7.0, 0.4), grey),
            block(Vec3::new(0.0, 7.2, 20.0), Vec3::new(8.8, 0.4, 44.8), grey),
        ];
        for item in &mut list.items {
            item.material.roughness = 1.0;
        }
        list.camera = Camera {
            position: Vec3::new(0.0, 3.5, camera_z),
            look_at: Vec3::new(0.0, 3.5, 42.0),
            fov_y_degrees: fov,
        };
        list
    }

    /// The mean brightness (0 to 255) of the picture's middle, `half`
    /// pixels to each side.
    fn middle_brightness(renderer: &TextureRenderer, half: u32) -> f32 {
        let (width, height) = renderer.size();
        let pixels = renderer.read_pixels();
        let mut sum = 0.0;
        let mut count = 0.0;
        for y in height / 2 - half..height / 2 + half {
            for x in width / 2 - half..width / 2 + half {
                let at = 4 * (y * width + x) as usize;
                sum += (0..3).map(|c| f32::from(pixels[at + c])).sum::<f32>() / 3.0;
                count += 1.0;
            }
        }
        sum / count
    }

    /// A closed hallway's end wall is about as dark seen from across the
    /// hallway, lit by the camera's coarser probes (all outside its walls,
    /// in the sunlit yard), as up close, lit by its finest. The coarser
    /// probes' light can't reach it: before, where all eight around a spot
    /// were hidden from it, the spot was handed to the open sky, and where
    /// a few were half hidden, they were scaled up into all of its light,
    /// so the far wall glowed blue in hard-edged patches (78 of 255 from
    /// across, 25 up close).
    #[test]
    fn traced_in_software_a_closed_hallways_end_wall_is_as_dark_from_across_it_as_up_close() {
        let Some((device, queue)) = test_device() else {
            return skipped();
        };
        let end_wall = |camera_z: f32, fov: f32, half: u32| {
            let world = long_closed_hallway(camera_z, fov);
            let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
            // Two of the camera's grids: the finest and the next, 12 apart.
            renderer.set_graphics(&crate::GraphicsSettings {
                ray_tracing_distance: Some(30.0),
                ..traced(RayTracedGlobalIllumination::High)
            });
            for _ in 0..48 {
                renderer.render(&world).unwrap();
            }
            middle_brightness(&renderer, half)
        };
        // From the hallway's far end (the wall 42 away, past the finest
        // grid's 24), narrowly; and from 6 away, widely.
        let (across, near) = (end_wall(0.0, 20.0, 12), end_wall(36.0, 90.0, 16));
        eprintln!("the end wall: {across} from across the hallway, {near} up close");
        assert!(across < 30.0, "no sky light through the walls: {across}");
        assert!(
            across < near + 10.0,
            "about as dark from across as up close: {across} against {near}"
        );
    }
}

/// A wall facing the camera with the sun from the right and behind the
/// camera, and a block beside and behind the camera, out of its view,
/// whose shadow falls on the middle of the wall: listed on its own, or as
/// a group (a painted plant's chunk).
fn shadow_from_out_of_view(grouped: bool) -> DrawList {
    let wall = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(40.0, 30.0, 1.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -10.5),
        ),
        ..big_block()
    };
    // Its shadow lands where x is 12 less than its own: the wall's middle.
    let caster = big_block_at(Vec3::new(12.0, 0.0, 2.0));
    let mut list = list_of(vec![wall]);
    if grouped {
        list.chunks = vec![crate::ItemChunk::of(vec![caster])];
    } else {
        list.items.push(caster);
    }
    list.sun.direction = Vec3::new(1.0, 0.0, 1.0).normalize();
    list.shadows.softness = 0.0;
    list
}

/// Ray traced shadows come from whatever stands between a pixel and the
/// sun, in a view or not. Items in groups are passed over when no view of
/// the frame reaches them (`Reach`), and without shadow maps the only view
/// was the camera's: a plant beside the screen lost its shadow on what the
/// camera did see, and got it back as it was turned into view.
#[test]
fn a_grouped_item_out_of_view_still_casts_its_ray_traced_shadow_into_it() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    let size = 128;
    let middle_of = |list: &DrawList| {
        let mut renderer = TextureRenderer::new(&device, &queue, size, size);
        renderer.set_graphics(&crate::GraphicsSettings {
            shadow_quality: Some(crate::ShadowQuality::Off),
            ray_traced_shadows: Some(crate::RayTracedShadows::Low),
            anti_aliasing: Some(crate::AntiAliasing::Off),
            ..msaa_default()
        });
        for _ in 0..4 {
            renderer.render(list).unwrap();
        }
        let traced = renderer.stats().ray_tracing.instances;
        (
            super::card_set::rgb_at(&renderer.read_pixels(), size, size / 2, size / 2)[0],
            traced,
        )
    };
    let (listed, listed_traced) = middle_of(&shadow_from_out_of_view(false));
    let (grouped, grouped_traced) = middle_of(&shadow_from_out_of_view(true));
    let mut open = shadow_from_out_of_view(false);
    open.items.pop();
    let (lit, _) = middle_of(&open);
    eprintln!(
        "the wall's middle: lit {lit}, shaded by a listed block {listed}, by a grouped one {grouped}"
    );
    assert!(
        lit - listed > 40.0,
        "the listed block shades the wall: {listed} against {lit}"
    );
    assert_eq!(grouped_traced, listed_traced, "the grouped block is traced");
    assert!(
        (grouped - listed).abs() < 2.0,
        "the grouped block shades the wall as the listed one does: {grouped} against {listed}"
    );
}

/// What ray traced shadows leave the shadow maps and the slots to do
/// (2026-11-27).
mod reaches {
    use super::*;
    use crate::RayTracedShadows;

    #[test]
    fn a_small_plants_traced_shadow_thins_out_before_its_reach() {
        use super::super::super::ray_tracing::{
            SMALL_PLANT_SHADOW_FADE as FADE, SMALL_PLANT_SHADOW_REACH as REACH, small_plant_shadow,
        };
        assert_eq!(small_plant_shadow(0.0), 1.0);
        assert_eq!(small_plant_shadow(REACH - FADE), 1.0);
        assert!((small_plant_shadow(REACH - FADE / 2.0) - 0.5).abs() < 1e-5);
        assert_eq!(small_plant_shadow(REACH), 0.0);
        assert_eq!(small_plant_shadow(REACH + 100.0), 0.0);
    }

    /// Ultra's four cascades at a 300-unit shadow distance end about 22,
    /// 51, 110 and 300 units along the view. Traced shadows used whole to
    /// 221 units (85% of 260) make those cascades unneeded whose far
    /// corners are nearer: how far a corner is depends on the view's
    /// width.
    #[test]
    fn ray_traced_shadows_leave_out_the_cascades_wholly_within_their_reach() {
        use super::super::super::lighting::{cascades_under_rays, frame_uniform};
        let gpu = crate::Capabilities {
            ray_queries: true,
            ..crate::Capabilities::default()
        };
        let settings = |rays, reach| crate::GraphicsSettings {
            shadow_quality: Some(ShadowQuality::Ultra),
            shadow_distance: Some(300.0),
            ray_traced_shadows: Some(rays),
            ray_tracing_distance: Some(reach),
            ..msaa_default()
        };
        let mut list = list_of(Vec::new());
        list.shadows.distance = 300.0;
        list.camera.fov_y_degrees = 70.0;
        let (wide, usual) = (1996.0 / 703.0, 16.0 / 9.0);
        let on = settings(RayTracedShadows::High, 260.0).effective(&gpu);
        assert_eq!(cascades_under_rays(&list, &on, wide), 2);
        assert_eq!(cascades_under_rays(&list, &on, usual), 3);
        let short = settings(RayTracedShadows::High, 100.0).effective(&gpu);
        assert_eq!(cascades_under_rays(&list, &short, wide), 1);
        // The last cascade is always drawn.
        let long = settings(RayTracedShadows::High, 5000.0).effective(&gpu);
        assert_eq!(cascades_under_rays(&list, &long, usual), 3);
        // Without traced shadows, or a GPU that traces, every one is drawn.
        let off = settings(RayTracedShadows::Off, 260.0).effective(&gpu);
        assert_eq!(cascades_under_rays(&list, &off, wide), 0);
        let no_rays =
            settings(RayTracedShadows::High, 260.0).effective(&crate::Capabilities::default());
        assert_eq!(cascades_under_rays(&list, &no_rays, wide), 0);

        // The ones left out cover nothing, and the first drawn one covers
        // the camera's own surroundings.
        let uniform = frame_uniform(&list, wide, &on);
        let covers = |cascade: usize, point: Vec3| {
            let light = Mat4::from_cols_array_2d(&uniform.cascades[cascade]) * point.extend(1.0);
            (0.0..=1.0).contains(&light.z) && light.x.abs() <= 1.0 && light.y.abs() <= 1.0
        };
        let beside = list.camera.position + Vec3::new(0.5, -1.0, 0.0);
        assert!(!covers(0, beside) && !covers(1, beside));
        assert!(covers(2, beside));

        // Nor does the frame keep items for them: as a frustum, a view
        // that covers nothing takes in what's far behind the camera, which
        // made the frame resolve every item of Overgrown Street.
        use super::super::super::lighting::cascade_views;
        let behind = (list.camera.position + Vec3::new(0.0, 0.0, 2000.0), 15.0);
        let left_out = super::super::super::culling::Frustum::of(Mat4::from_cols_array_2d(
            &uniform.cascades[0],
        ));
        assert!(left_out.touches(behind), "the hazard");
        let views: Vec<_> = cascade_views(&uniform.cascades, 2).collect();
        assert_eq!(views.len(), 2);
        assert!(views.iter().all(|view| !view.touches(behind)));
    }

    /// Tiny ground cover that casts no shadow (a fallen leaf) isn't in the
    /// ray traced scene; one that casts a shadow is, and so is anything
    /// bigger that casts none.
    #[test]
    fn tiny_ground_cover_casting_no_shadow_is_left_out() {
        let Some((device, queue)) = ray_test_device() else {
            return skipped();
        };
        let at = |x: f32, casts_shadow: bool| DrawItem {
            casts_shadow,
            ..item(Shape::Block, Vec3::new(x, -2.0, -12.0), 1.0)
        };
        let sized = |mut item: DrawItem, size: f32| {
            item.transform = Mat4::from_scale_rotation_translation(
                Vec3::splat(size),
                glam::Quat::IDENTITY,
                item.transform.w_axis.truncate(),
            );
            item
        };
        let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
        renderer.set_graphics(&crate::GraphicsSettings {
            shadow_quality: Some(ShadowQuality::Off),
            ray_traced_shadows: Some(RayTracedShadows::Low),
            ..crate::GraphicsSettings::default()
        });
        let count = |renderer: &mut TextureRenderer, items: Vec<DrawItem>| {
            renderer.render(&list_of(items)).unwrap();
            renderer.stats().ray_tracing.instances
        };
        let leaf = sized(at(-3.0, false), 0.5);
        let pebble = sized(at(0.0, true), 0.5);
        let shrub = sized(at(3.0, false), 3.0);
        assert_eq!(count(&mut renderer, vec![leaf.clone()]), 0);
        assert_eq!(count(&mut renderer, vec![pebble.clone()]), 1);
        assert_eq!(count(&mut renderer, vec![shrub.clone()]), 1);
        assert_eq!(count(&mut renderer, vec![leaf, pebble, shrub]), 2);
    }
}

/// `AXCENITY_RAY_STEP_TIMES` builds the ray traced scene a step at a time to
/// time each step: the same structures, so the same picture, with every
/// step's time inside the acceleration structures pass.
mod build_steps {
    use super::*;
    use crate::{RayStep, RayTracedShadows, Sway};

    fn timed_ray_device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = crate::adapters::instance();
        let adapter = pollster::block_on(crate::adapters::adapter(&instance, None)).ok()?;
        if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let mut descriptor = wgpu::DeviceDescriptor::default();
        crate::adapters::want_ray_tracing(true);
        crate::adapters::with_ray_queries(&adapter, &mut descriptor);
        if !descriptor
            .required_features
            .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
        {
            return None;
        }
        descriptor.required_features |= wgpu::Features::TIMESTAMP_QUERY;
        pollster::block_on(adapter.request_device(&descriptor)).ok()
    }

    #[test]
    fn a_scene_built_step_by_step_draws_the_same_and_times_each_step() {
        let Some((device, queue)) = timed_ray_device() else {
            return skipped();
        };
        let settings = crate::GraphicsSettings {
            shadow_quality: Some(ShadowQuality::Off),
            ray_traced_shadows: Some(RayTracedShadows::High),
            ..msaa_default()
        };
        // A wall and a swaying block in the wind, so there is a bent copy
        // to build each frame and the TLAS with it.
        let mut list = shadowed_wall();
        list.items[1].sway = Some(Sway {
            base: -1.0,
            height: 2.0,
            strength: 1.0,
            flutter: 0.0,
        });
        list.wind = Vec3::new(30.0, 0.0, 0.0);
        // Soft, so ray traced shadows smooth what they trace.
        list.shadows.softness = 0.5;
        let frames = |split: bool| {
            let mut renderer = TextureRenderer::new(&device, &queue, 48, 48);
            renderer.set_graphics(&settings);
            if split {
                renderer.scene.gpu_timer.as_mut().unwrap().split_ray_steps();
            }
            let mut pictures = Vec::new();
            for frame in 0..6 {
                renderer.render(&list).unwrap();
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                pictures.push(renderer.read_pixels());
                // The bent copy built every frame, so each frame has it to
                // time (not half the bundles a frame).
                if frame == 0 {
                    let scene = renderer.scene.ray_scene.as_mut().unwrap();
                    scene.bend_every_frame = true;
                    scene.times_cpu_steps = split;
                }
            }
            (pictures, renderer.stats())
        };
        let (whole, whole_stats) = frames(false);
        let (stepped, stats) = frames(true);
        assert!(
            stats.ray_tracing.bent > 0 && stats.ray_tracing.rebuilt,
            "{stats:?}"
        );
        assert!(stats.ray_tracing.moving_triangles > 0, "{stats:?}");
        assert!(whole == stepped, "the pictures differ");

        assert_eq!(whole_stats.ray_step_times, [None; RayStep::COUNT]);
        // The frame's thread's steps too, within its Ray traced scene
        // section.
        assert_eq!(whole_stats.ray_cpu_times, [None; crate::RayCpuStep::COUNT]);
        let cpu_steps: Duration = stats.ray_cpu_times.iter().map(|time| time.unwrap()).sum();
        let section = stats.cpu_time(crate::CpuSection::RayScene);
        assert!(
            cpu_steps <= section && cpu_steps > Duration::ZERO,
            "{cpu_steps:?} of {section:?}"
        );
        let pass = stats
            .pass_time(FramePass::AccelerationStructures)
            .expect("the pass is timed");
        let steps: Vec<Duration> = stats
            .ray_step_times
            .iter()
            .map(|time| time.unwrap())
            .collect();
        assert!(
            steps.iter().sum::<Duration>() <= pass,
            "{steps:?} in {pass:?}"
        );

        // Ray traced shadows' steps: soft shadows at half resolution (the
        // default) are traced, filled and smoothed; no fog is drawn, so
        // there's no air to trace.
        assert_eq!(
            whole_stats.ray_shadow_step_times,
            [None; crate::RayShadowStep::COUNT]
        );
        let [rays, air, filling, smoothing] = stats.ray_shadow_step_times;
        assert!(
            rays.is_some() && air.is_none() && filling.is_some() && smoothing.is_some(),
            "{:?}",
            stats.ray_shadow_step_times
        );
        let pass = stats
            .pass_time(FramePass::RayTracedShadows)
            .expect("the pass is timed");
        let steps: Duration = stats.ray_shadow_step_times.iter().flatten().sum();
        assert!(steps <= pass, "{steps:?} in {pass:?}");
    }
}
