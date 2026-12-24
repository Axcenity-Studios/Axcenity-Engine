//! Shading models: Standard, Unlit and Toon side by side in one frame,
//! each lit as its model says; toon's highlight, rim and ramp; and toon
//! taking the same shadows and lamps as everything else.

use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, Quality};
use crate::{GraphicsSettings, Shading, Toon};
use glam::Vec2;

/// The frame size, square.
const SIZE: u32 = 128;
/// How wide each sphere is, in units.
const WIDTH: f32 = 3.0;

fn sphere(x: f32, color: [f32; 3], shading: Shading) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(WIDTH),
            glam::Quat::IDENTITY,
            Vec3::new(x, 0.0, 0.0),
        ),
        material: Material {
            base_color: color,
            shading,
            ..Material::default()
        },
        ..item(Shape::Sphere, Vec3::ZERO, 1.0)
    }
}

/// Plain toon: `steps` hard-edged bands, no rim or highlight.
fn bands(steps: u32) -> Toon {
    Toon {
        steps,
        softness: 0.0,
        rim: 0.0,
        highlight: 0.0,
        ..Toon::default()
    }
}

/// `items` in the dark (no sky, no ambient light, no shadows) seen from
/// +Z, lit by a sun from the right.
fn scene(items: Vec<DrawItem>) -> DrawList {
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 0.0, 10.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(1.0, 0.2, 0.4).normalize();
    list.sun.intensity = 2.0;
    list.shadows.enabled = false;
    list
}

fn renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> TextureRenderer {
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    renderer
}

/// Where `point` is drawn in a `SIZE`-square frame of `list`, in pixels.
fn on_screen(list: &DrawList, point: Vec3) -> Vec2 {
    let clip = view_projection(list, 1.0) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * SIZE as f32
}

fn pixel(pixels: &[u8], at: Vec2) -> [u8; 4] {
    let (x, y) = (at.x as usize, at.y as usize);
    pixels[(y * SIZE as usize + x) * 4..][..4]
        .try_into()
        .unwrap()
}

/// The pixels on screen along the line from `from` to `to`.
fn along(list: &DrawList, pixels: &[u8], from: Vec3, to: Vec3) -> Vec<[u8; 4]> {
    let (start, end) = (on_screen(list, from), on_screen(list, to));
    let steps = (end - start).abs().max_element().ceil() as u32;
    (0..=steps)
        .map(|step| pixel(pixels, start.lerp(end, step as f32 / steps as f32)))
        .collect()
}

/// The pixels across the middle of the sphere at `x`, leaving out a
/// little at each edge.
fn across(list: &DrawList, pixels: &[u8], x: f32) -> Vec<[u8; 4]> {
    let reach = WIDTH / 2.0 * 0.85;
    along(
        list,
        pixels,
        Vec3::new(x - reach, 0.0, 0.0),
        Vec3::new(x + reach, 0.0, 0.0),
    )
}

fn brightness(pixel: [u8; 4]) -> i32 {
    pixel[..3].iter().map(|&c| i32::from(c)).sum()
}

/// How many different brightnesses `pixels` have, counting ones within 3
/// of each other as one.
fn levels(pixels: &[[u8; 4]]) -> usize {
    let mut values: Vec<i32> = pixels.iter().map(|&p| brightness(p)).collect();
    values.sort_unstable();
    1 + values
        .windows(2)
        .filter(|pair| pair[1] - pair[0] > 3)
        .count()
}

fn draw(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

#[test]
fn standard_unlit_and_toon_parts_draw_side_by_side_each_lit_as_its_model_says() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let (standard, unlit, toon) = (-3.5, 0.0, 3.5);
    let orange = [1.0, 0.5, 0.0];
    let side_by_side = |sun: f32| {
        let mut list = scene(vec![
            sphere(standard, [0.8; 3], Shading::Standard),
            sphere(unlit, orange, Shading::Unlit),
            sphere(toon, [0.8; 3], Shading::Toon(bands(2))),
        ]);
        list.sun.intensity = sun;
        list
    };
    let list = side_by_side(2.0);
    let pixels = draw(&mut renderer, &list);

    // Standard shades smoothly from lit to dark.
    let smooth = across(&list, &pixels, standard);
    assert!(
        levels(&smooth) > 8,
        "standard shades smoothly: {} levels",
        levels(&smooth)
    );
    // Unlit is its color everywhere, lit side and dark side alike.
    for drawn in across(&list, &pixels, unlit) {
        for (channel, expected) in drawn[..3].iter().zip([255u8, 128, 0]) {
            assert!(
                channel.abs_diff(expected) <= 2,
                "unlit shows its color: {drawn:?}"
            );
        }
    }
    // Toon has the dark side and its two bands of light, and nothing between.
    let toon_pixels = across(&list, &pixels, toon);
    assert_eq!(levels(&toon_pixels), 3, "toon is banded: {toon_pixels:?}");
    let lit = *toon_pixels.last().unwrap();
    assert!(brightness(lit) > 300, "its lit side is lit: {lit:?}");
    assert_eq!(brightness(toon_pixels[0]), 0, "its dark side is dark");

    // A brighter sun brightens standard and toon, not unlit.
    let brighter = side_by_side(4.0);
    let brighter_pixels = draw(&mut renderer, &brighter);
    let middle = |pixels: &[u8], x: f32| pixel(pixels, on_screen(&list, Vec3::new(x, 0.0, 1.4)));
    assert_eq!(
        middle(&pixels, unlit),
        middle(&brighter_pixels, unlit),
        "unlit ignores the light"
    );
    for x in [standard, toon] {
        assert!(
            brightness(middle(&brighter_pixels, x)) > brightness(middle(&pixels, x)) + 30,
            "a brighter sun brightens the sphere at {x}"
        );
    }
}

#[test]
fn a_toon_highlight_and_rim_light_show_only_when_asked_for() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    // Lit from the camera's side, so the highlight is in the middle.
    let lit_from_the_front = |toon: Toon| {
        let mut list = scene(vec![sphere(0.0, [0.5, 0.2, 0.2], Shading::Toon(toon))]);
        list.sun.direction = Vec3::Z;
        list.ambient.intensity = 0.5;
        list
    };
    let mut points = |list: &DrawList| {
        let pixels = draw(&mut renderer, list);
        let radius = WIDTH / 2.0;
        // The middle, halfway out, and close to the outline.
        [0.0, 0.5, 0.95].map(|out: f32| {
            let along = out * radius;
            let depth = (radius * radius - along * along).sqrt();
            pixel(&pixels, on_screen(list, Vec3::new(along, 0.0, depth)))
        })
    };

    let [plain_middle, plain_halfway, plain_edge] = points(&lit_from_the_front(bands(2)));
    assert_eq!(
        plain_middle, plain_halfway,
        "with no highlight, the lit band is flat"
    );
    let [middle, halfway, _] = points(&lit_from_the_front(Toon {
        highlight: 0.5,
        ..bands(2)
    }));
    assert!(
        brightness(middle) > brightness(halfway) + 60,
        "a highlight brightens the middle: {middle:?} against {halfway:?}"
    );
    assert_eq!(halfway, plain_halfway, "and only there");

    let [_, rim_halfway, rim_edge] = points(&lit_from_the_front(Toon {
        rim: 1.0,
        ..bands(2)
    }));
    assert!(
        brightness(rim_edge) > brightness(plain_edge) + 60,
        "a rim light brightens the outline: {plain_edge:?} -> {rim_edge:?}"
    );
    assert_eq!(rim_halfway, plain_halfway, "and not inside it");
}

/// A ramp image, one row: red on the left, blue on the right.
struct Ramp;

impl TextureSource for Ramp {
    fn key(&self) -> u64 {
        0x7a_3b
    }
    fn size(&self) -> (u32, u32) {
        (2, 1)
    }
    fn rgba(&self) -> &[u8] {
        &[255, 0, 0, 255, 0, 0, 255, 255]
    }
}

#[test]
fn a_toon_ramp_colors_the_light_from_none_to_full() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let ramp: Arc<dyn TextureSource> = Arc::new(Ramp);
    let list = scene(vec![sphere(
        0.0,
        [1.0; 3],
        Shading::Toon(Toon {
            ramp: Some(ramp),
            ..bands(2)
        }),
    )]);
    let pixels = across(&list, &draw(&mut renderer, &list), 0.0);
    // The sun is on the right: there the light is full, on the left little.
    let (shaded, lit) = (pixels[0], *pixels.last().unwrap());
    assert!(lit[2] > 100 && lit[0] < 10, "full light is blue: {lit:?}");
    assert!(
        shaded[0] > 100 && shaded[2] < 10,
        "little light is red: {shaded:?}"
    );
    let mut colors = pixels.clone();
    colors.sort_unstable();
    colors.dedup();
    assert_eq!(colors.len(), 2, "and nothing between: {pixels:?}");
}

#[test]
fn toon_surfaces_take_the_same_shadows_and_lamps() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let floor = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(20.0, 1.0, 20.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material: Material {
            base_color: [0.8; 3],
            shading: Shading::Toon(bands(1)),
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    // A block over the back of the floor, its shadow falling straight
    // down, behind the line z = -1.
    let blocker = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(4.0, 1.0, 4.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 3.0, -3.0),
        ),
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![floor, blocker]);
    list.camera = Camera {
        position: Vec3::new(0.0, 12.0, 10.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::Y;
    list.ambient.intensity = 0.3;
    list.shadows.enabled = true;
    let pixels = draw(&mut renderer, &list);
    let at = |list: &DrawList, pixels: &[u8], z: f32| {
        pixel(pixels, on_screen(list, Vec3::new(1.0, 0.0, z)))
    };
    let (shaded, lit) = (at(&list, &pixels, -3.0), at(&list, &pixels, 3.0));
    assert!(
        brightness(lit) > brightness(shaded) + 90,
        "the block shadows the toon floor: {shaded:?} under it, {lit:?} beside it"
    );
    // One band and hard-edged: the floor across the shadow's edge is lit
    // or shadowed, nothing between.
    let edge = along(
        &list,
        &pixels,
        Vec3::new(1.0, 0.0, -2.5),
        Vec3::new(1.0, 0.0, 0.5),
    );
    assert_eq!(levels(&edge), 2, "a hard shadow edge: {edge:?}");

    // A lamp lights it too.
    list.sun.intensity = 0.0;
    list.shadows.enabled = false;
    let dark = at(&list, &draw(&mut renderer, &list), 3.0);
    list.lights = vec![point_light(Vec3::new(3.0, 2.0, 0.0), 12.0)];
    let lamp_lit = at(&list, &draw(&mut renderer, &list), 3.0);
    assert!(
        brightness(lamp_lit) > brightness(dark) + 60,
        "a point light lights the toon floor: {dark:?} -> {lamp_lit:?}"
    );
}

#[test]
fn a_materials_shading_picks_its_binding_and_a_ramp_takes_the_specular_maps_place() {
    let plain = item(Shape::Block, Vec3::ZERO, 1.0);
    assert!(matches!(plain.material.shading, Shading::Standard));
    assert_eq!(
        material_key(&plain),
        MaterialKey::default(),
        "a standard material keeps the plain binding"
    );
    let shaded = |shading: Shading| DrawItem {
        material: Material {
            shading,
            ..Material::default()
        },
        ..plain.clone()
    };
    let unlit = material_key(&shaded(Shading::Unlit));
    let toon = material_key(&shaded(Shading::Toon(Toon::default())));
    assert_ne!(unlit, MaterialKey::default());
    assert_ne!(toon, unlit);
    assert_eq!(maps_uniform_of(&toon).shading, [2.0, 3.0, 0.05, 0.2]);
    assert_eq!(maps_uniform_of(&toon).toon[0], 0.3);

    let ramp: Arc<dyn TextureSource> = Arc::new(Ramp);
    let mut ramped = shaded(Shading::Toon(Toon {
        ramp: Some(ramp),
        ..Toon::default()
    }));
    ramped.material.maps.specular = Some(Arc::new(TestTexture(9)));
    let key = material_key(&ramped);
    assert_eq!(
        key.textures[7],
        Some(Ramp.key()),
        "the ramp, not the specular map"
    );
    assert_eq!(maps_uniform_of(&key).shading[1], 0.0, "read from the ramp");
    assert_eq!(maps_uniform_of(&key).specular[0], 0.0, "no specular map");
}

/// How bright the middle of a leaf facing the camera is, with the sun
/// behind it.
fn leaf_lit_from_behind(translucency: f32) -> [u8; 3] {
    let Some((device, queue)) = test_device() else {
        return [0; 3];
    };
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(8.0, 8.0, 0.1),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -5.0),
        ),
        material: Material {
            base_color: [0.3, 0.6, 0.2],
            double_sided: true,
            translucency,
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    list.sun.direction = Vec3::new(0.0, 0.0, -1.0);
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let middle = (16 * 32 + 16) * 4;
    [pixels[middle], pixels[middle + 1], pixels[middle + 2]]
}

#[test]
fn a_leaf_on_the_outside_of_its_crown_is_brighter_than_one_deep_inside() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // One flat card through the middle of its item, lit only by the sky:
    // the card's middle is deep in the crown, its edge on the outside.
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(4.4),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -5.0),
        ),
        material: Material {
            base_color: [0.3, 0.6, 0.2],
            double_sided: true,
            translucency: 0.42,
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Mesh(Arc::new(Square)), Vec3::ZERO, 1.0)
    }]);
    list.sky = Sky::default();
    list.sun.intensity = 0.0;
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let green = |x: usize| pixels[(16 * 32 + x) * 4 + 1];
    assert!(
        green(25) > green(16) + 10,
        "edge {} against middle {}",
        green(25),
        green(16)
    );
}

#[test]
fn a_translucent_leaf_glows_green_with_the_sun_behind_it() {
    if test_device().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let (solid, leaf) = (leaf_lit_from_behind(0.0), leaf_lit_from_behind(0.5));
    assert!(leaf[1] > solid[1] + 20, "{solid:?} against {leaf:?}");
    assert!(
        i32::from(leaf[1]) - i32::from(leaf[2]) > i32::from(solid[1]) - i32::from(solid[2]),
        "more green than blue comes through: {solid:?} against {leaf:?}"
    );
}

/// The green of a leaf card's crown edge (the card of
/// `a_leaf_on_the_outside_of_its_crown_is_brighter_than_one_deep_inside`)
/// lit by a sun of `intensity` from `sun`, with no shadows or sky. A leaf
/// is lit by its crown (`CANOPY_BEND`), so its light leans away from the
/// card's own normal, with no normal map.
fn crown_edge_green(renderer: &mut TextureRenderer, sun: Vec3, intensity: f32) -> u8 {
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(4.4),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -5.0),
        ),
        material: Material {
            base_color: [0.3, 0.6, 0.2],
            double_sided: true,
            translucency: 0.42,
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Mesh(Arc::new(Square)), Vec3::ZERO, 1.0)
    }]);
    list.sun.direction = sun.normalize();
    list.sun.intensity = intensity;
    list.shadows.enabled = false;
    renderer.render(&list).unwrap();
    renderer.read_pixels()[(16 * 32 + 25) * 4 + 1]
}

#[test]
fn a_leafs_sunlit_crown_edge_is_lit_whichever_side_of_its_card_the_sun_is() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    // The sun to the right, a little behind the card and a little in
    // front of it. The crown's right edge faces it either way; only the
    // card's own facing differs, and bump shadowing (for normal maps
    // only) mustn't take the light away where the card turns from it.
    let behind = crown_edge_green(&mut renderer, Vec3::new(1.0, 0.0, -0.3), 2.0);
    let in_front = crown_edge_green(&mut renderer, Vec3::new(1.0, 0.0, 0.3), 2.0);
    let dark = crown_edge_green(&mut renderer, Vec3::new(1.0, 0.0, -0.3), 0.0);
    eprintln!("crown edge green: behind {behind}, in front {in_front}, no sun {dark}");
    assert!(
        u32::from(behind) * 10 >= u32::from(in_front) * 8,
        "lit from behind {behind} against from in front {in_front}"
    );
    assert!(
        behind > dark + 30,
        "the sun lights it from behind: {behind} against {dark}"
    );
}

/// Leans a surface's normal 70 degrees toward +X, with no normal map.
const LEANING: &str = "\
fn surface(input: SurfaceInput) -> Surface {
    var out = standard_surface(input);
    out.normal = normalize(input.normal + vec3<f32>(2.75, 0.0, 0.0));
    return out;
}
";

#[test]
fn a_surface_without_a_normal_map_is_lit_by_its_own_shading_normal() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // A card facing the camera whose surface shader leans its normal
    // toward the sun, which is a little behind the card: the shading
    // normal faces the sun though the card doesn't. Without a normal map
    // the sun lights it by that normal, as before bump shadowing.
    let card = |sun: f32| {
        let mut list = scene(vec![DrawItem {
            transform: Mat4::from_scale(Vec3::new(6.0, 6.0, 0.1)),
            material: Material {
                base_color: [0.8; 3],
                surface_shader: Some(crate::SurfaceShader::new("leaning", LEANING)),
                ..Material::default()
            },
            casts_shadow: false,
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        }]);
        list.sun.direction = Vec3::new(1.0, 0.0, -0.3).normalize();
        list.sun.intensity = sun;
        list
    };
    let mut renderer = renderer(&device, &queue);
    let middle = |pixels: &[u8]| pixel(pixels, Vec2::splat(SIZE as f32 / 2.0));
    let lit = middle(&draw(&mut renderer, &card(2.0)));
    let unlit = middle(&draw(&mut renderer, &card(0.0)));
    assert!(
        brightness(lit) > brightness(unlit) + 150,
        "the sun lights it: {lit:?} against {unlit:?}"
    );
}

/// A normal map of bumps leaning every way up to about 35 degrees, a
/// different way on each texel.
fn bumpy_normal_map() -> NormalMap {
    let mut seed = 0x2545_f491_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let texels: Vec<[u8; 4]> = (0..32 * 32)
        .map(|_| {
            let (x, y) = (next() * 0.6, next() * 0.6);
            let z = (1.0 - x * x - y * y).sqrt();
            let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
            [byte(x), byte(y), byte(z), 255]
        })
        .collect();
    NormalMap {
        texture: Arc::new(super::Painted::new(32, |x, y| {
            texels[(y * 32 + x) as usize]
        })),
        scale: 1.0,
        flip_green: false,
    }
}

#[test]
fn a_normal_mapped_surface_keeps_a_clean_terminator_under_a_grazing_sun() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // A bumpy ball 8 units wide, lit from straight right: its own
    // terminator is the vertical line through its middle as seen from the
    // camera, about 18 pixels a unit away.
    let radius = 4.0;
    let mut ball = sphere(0.0, [0.8; 3], Shading::Standard);
    ball.transform = Mat4::from_scale(Vec3::splat(radius * 2.0));
    ball.material.roughness = 1.0;
    ball.material.maps.normal = Some(bumpy_normal_map());
    // About 3 pixels a texel.
    ball.material.uv_scale = [16.0, 16.0];
    let mut list = scene(vec![ball]);
    list.sun.direction = Vec3::X;
    let mut renderer = renderer(&device, &queue);
    let pixels = draw(&mut renderer, &list);

    // Points on the ball's front, `side` of the way across from its middle
    // to its right edge (where the surface faces the sun), on rows through
    // its middle third.
    let at = |side: f32, row: f32| {
        let (x, y) = (side * radius, row * radius);
        let z = (radius * radius - x * x - y * y).max(0.0).sqrt();
        pixel(&pixels, on_screen(&list, Vec3::new(x, y, z)))
    };
    let rows: Vec<f32> = (-15..=15).map(|i| i as f32 * 0.02).collect();

    // Past the surface's own terminator the sun doesn't reach, whatever
    // way a bump leans.
    let past: Vec<i32> = rows
        .iter()
        .flat_map(|&row| (2..20).map(move |i| (row, -0.015 * i as f32)))
        .map(|(row, side)| brightness(at(side, row)))
        .collect();
    let speckles = past.iter().filter(|&&b| b > 6).count();

    // Across the line, where the sun grazes, how much each pixel differs
    // from the next one: the bumps' noise.
    let mut steps = Vec::new();
    for &row in &rows {
        let band: Vec<i32> = (-6..=4)
            .map(|i| brightness(at(0.015 * i as f32, row)))
            .collect();
        steps.extend(band.windows(2).map(|pair| (pair[1] - pair[0]).abs()));
    }
    let noise = steps.iter().sum::<i32>() as f32 / steps.len() as f32;
    eprintln!(
        "past the terminator: {speckles} lit of {}; noise across it: {noise}",
        past.len()
    );
    assert_eq!(speckles, 0, "{speckles} pixels lit past the terminator");
    // Measured: 25 with bump shadowing, 38 without (each bump's own n·l
    // deciding alone).
    assert!(noise < 31.0, "noise across the terminator: {noise}");
}

/// A grey square facing the camera with an ambient occlusion map of one
/// value (`open`, or none), lit by the sun alone `tilt` degrees off its
/// normal: its middle's brightness (0 to 255).
fn lit_by_the_sun_with_its_occlusion(open: Option<u8>, tilt: f32) -> u8 {
    let Some((device, queue)) = test_device() else {
        return 0;
    };
    let mut material = Material {
        base_color: [0.6; 3],
        roughness: 0.9,
        ..Material::default()
    };
    if let Some(open) = open {
        material.maps.occlusion = Some(crate::ChannelMap {
            texture: Arc::new(Pixel(0x0cc1_u64 + u64::from(open), [open, open, open, 255])),
            channel: crate::Channel::Red,
            invert: false,
        });
        material.maps.occlusion_strength = 1.0;
    }
    let mut list = list_of(vec![DrawItem {
        shape: Shape::Mesh(Arc::new(Square)),
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(6.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -4.0),
        ),
        material,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    list.sky.environment_intensity = 0.0;
    list.ambient.intensity = 0.0;
    list.shadows.enabled = false;
    list.sun.intensity = 3.0;
    let tilt = tilt.to_radians();
    list.sun.direction = Vec3::new(tilt.sin(), 0.0, tilt.cos());
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    renderer.render(&list).unwrap();
    renderer.read_pixels()[(16 * 32 + 16) * 4]
}

#[test]
fn a_surfaces_occlusion_map_shades_slanting_sunlight_in_its_cracks() {
    if test_device().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    // Micro-shadowing (`micro_shadow`): open (or with no map at all) and
    // with the sun straight on, the map changes nothing of the sun's light.
    let plain_grazing = lit_by_the_sun_with_its_occlusion(None, 78.0);
    let plain_straight = lit_by_the_sun_with_its_occlusion(None, 0.0);
    assert_eq!(
        lit_by_the_sun_with_its_occlusion(Some(255), 78.0),
        plain_grazing
    );
    let crack_straight = lit_by_the_sun_with_its_occlusion(Some(128), 0.0);
    assert!(
        crack_straight.abs_diff(plain_straight) <= 1,
        "straight on: {crack_straight} against {plain_straight}"
    );
    // In a crack, light at a slant is shaded by the relief round it.
    let crack_grazing = lit_by_the_sun_with_its_occlusion(Some(128), 78.0);
    eprintln!("grazing sun: {plain_grazing} open, {crack_grazing} in a crack");
    assert!(plain_grazing > 20, "lit at a slant: {plain_grazing}");
    assert!(
        u32::from(crack_grazing) * 2 < u32::from(plain_grazing),
        "{crack_grazing} against {plain_grazing}"
    );
}
