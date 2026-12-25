//! The editor's debug views: each shows what it names, and the lit view
//! comes back unchanged with nothing kept for them.

use super::level_of_detail::Detailed;
use super::*;
use crate::DebugView;

/// A block filling most of a 64 × 64 view, its front face (facing +Z,
/// toward the camera) in the middle.
fn front_face(material: Material) -> DrawList {
    let mut list = list_of(vec![DrawItem {
        material,
        ..big_block()
    }]);
    list.ambient.intensity = 0.5;
    list
}

fn shown(renderer: &mut TextureRenderer, list: &DrawList, view: DebugView) -> Vec<u8> {
    renderer.set_debug_view(Some(view));
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

fn pixel(pixels: &[u8], x: usize, y: usize) -> [u8; 3] {
    pixels[(y * 64 + x) * 4..][..3].try_into().unwrap()
}

fn assert_near(seen: [u8; 3], expected: [u8; 3], what: &str) {
    for (seen_channel, expected_channel) in seen.iter().zip(expected) {
        assert!(
            seen_channel.abs_diff(expected_channel) <= 2,
            "{what} came back as {seen:?}, not {expected:?}"
        );
    }
}

#[test]
fn each_material_view_shows_its_own_value() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let list = front_face(Material {
        base_color: [0.5, 0.25, 0.75],
        metalness: 0.3,
        roughness: 0.6,
        ..Material::default()
    });
    let mut middle = |view| pixel(&shown(&mut renderer, &list, view), 20, 32);
    assert_near(middle(DebugView::BaseColor), [128, 64, 191], "base color");
    assert_near(middle(DebugView::Unlit), [128, 64, 191], "unlit");
    // Facing +Z: x and y at 0, z at 1.
    assert_near(middle(DebugView::Normals), [128, 128, 255], "the normal");
    assert_near(middle(DebugView::Metalness), [77; 3], "metalness");
    assert_near(middle(DebugView::Roughness), [153; 3], "roughness");
    // Nothing near the open face hides it.
    let open = middle(DebugView::AmbientOcclusion);
    assert!(open.iter().all(|&channel| channel > 240), "{open:?}");
}

#[test]
fn unlit_adds_a_surfaces_glow_to_its_color() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let list = front_face(Material {
        base_color: [0.2; 3],
        emissive: [0.8, 0.0, 0.0],
        ..Material::default()
    });
    let unlit = pixel(&shown(&mut renderer, &list, DebugView::Unlit), 20, 32);
    let base = pixel(&shown(&mut renderer, &list, DebugView::BaseColor), 20, 32);
    assert!(unlit[0] > base[0] + 50, "unlit {unlit:?}, base {base:?}");
    assert_near(
        [unlit[1], unlit[2], 0],
        [base[1], base[2], 0],
        "unlit green and blue",
    );
}

#[test]
fn the_wireframe_draws_each_triangles_edges_and_leaves_its_inside_dark() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let list = front_face(Material::default());
    let pixels = shown(&mut renderer, &list, DebugView::Wireframe);
    // The face's two triangles meet along one of its diagonals, through
    // the middle; a point off both diagonals is inside one of them.
    let bright = |at: [u8; 3]| at.iter().all(|&channel| channel > 150);
    assert!(
        bright(pixel(&pixels, 32, 32)),
        "{:?}",
        pixel(&pixels, 32, 32)
    );
    let inside = pixel(&pixels, 32, 22);
    assert!(inside.iter().all(|&channel| channel < 60), "{inside:?}");
    let face: Vec<[u8; 3]> = (8..56)
        .flat_map(|y| (8..56).map(move |x| (x, y)))
        .map(|(x, y)| pixel(&pixels, x, y))
        .collect();
    let lines = face.iter().filter(|&&at| bright(at)).count();
    assert!(
        lines > 0 && lines < face.len() / 5,
        "{lines} of {} pixels are lines",
        face.len()
    );
}

#[test]
fn overdraw_is_brighter_where_more_surfaces_are_drawn() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    // A small block in front of the big one: two faces over the middle,
    // one beside it, none in the corner past the big block.
    let mut list = front_face(Material::default());
    list.items
        .push(item(Shape::Block, Vec3::new(0.0, 0.0, -2.0), 1.0));
    let pixels = shown(&mut renderer, &list, DebugView::Overdraw);
    let [twice, once, none] = [
        pixel(&pixels, 32, 32),
        pixel(&pixels, 12, 32),
        pixel(&pixels, 0, 0),
    ];
    assert!(
        twice[0] > once[0] && once[0] > none[0],
        "twice {twice:?}, once {once:?}, none {none:?}"
    );
    assert_eq!(none, [0; 3]);
}

#[test]
fn level_colors_show_an_items_own_mesh_green_and_no_levels_grey() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let mut list = front_face(Material::default());
    let plain = pixel(&shown(&mut renderer, &list, DebugView::LodLevels), 32, 32);
    assert!(
        plain[0].abs_diff(plain[1]) <= 2 && plain[1].abs_diff(plain[2]) <= 2,
        "{plain:?}"
    );
    list.items[0].shape = Shape::Mesh(Arc::new(Detailed { level: 0 }));
    let detailed = pixel(&shown(&mut renderer, &list, DebugView::LodLevels), 32, 32);
    assert!(
        detailed[1] > detailed[0] + 60 && detailed[1] > detailed[2] + 60,
        "{detailed:?}"
    );
}

#[test]
fn switching_back_to_lit_restores_the_frame_and_keeps_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let list = front_face(Material {
        base_color: [0.6, 0.4, 0.2],
        ..Material::default()
    });
    renderer.render(&list).unwrap();
    let lit = renderer.read_pixels();
    assert!(!renderer.debug_view_alive());
    for view in DebugView::ALL {
        let debug = shown(&mut renderer, &list, view);
        assert!(renderer.debug_view_alive());
        assert_ne!(debug, lit, "{view:?} looks like the lit frame");
    }
    renderer.set_debug_view(None);
    assert!(!renderer.debug_view_alive());
    renderer.render(&list).unwrap();
    let back = renderer.read_pixels();
    let most = lit
        .iter()
        .zip(&back)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(most <= 1, "the lit frame changed by up to {most}");
}

/// The ramp nearest `seen` (sRGB bytes): where along it, and how far off.
fn on_the_ramp(seen: [u8; 3]) -> (f32, f32) {
    (0..=200)
        .map(|step| {
            let t = step as f32 / 200.0;
            let color = crate::heat_ramp::HeatRamp::Turbo.sample(t);
            let off = (0..3)
                .map(|i| (color[i] * 255.0 - f32::from(seen[i])).abs())
                .fold(0.0, f32::max);
            (t, off)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

#[test]
fn the_illuminance_view_colors_lux_by_the_shared_ramp_hotter_for_more_light() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    // The surface's own color doesn't count: only the light reaching it.
    // Ambient light a gives pi * a light units of irradiance, a light unit
    // being 100,000 / 3 lux: 0.02 is about 2,100 lux and 0.16 about
    // 16,800, both inside the 1 to 100,000 lux ramp (0.5, the scenes'
    // usual, is 52,000 and near its top).
    let mut dark = front_face(Material {
        base_color: [0.05, 0.05, 0.05],
        ..Material::default()
    });
    dark.ambient.intensity = 0.02;
    let mut bright = front_face(Material::default());
    bright.ambient.intensity = 0.16;
    let mut place = |list: &DrawList| {
        renderer.set_debug_view(Some(DebugView::Illuminance));
        renderer.set_illuminance(crate::Illuminance::default());
        on_the_ramp(pixel(
            &shown(&mut renderer, list, DebugView::Illuminance),
            20,
            32,
        ))
    };
    let (dim_t, dim_off) = place(&dark);
    let (bright_t, bright_off) = place(&bright);
    assert!(
        dim_off < 6.0 && bright_off < 6.0,
        "off the ramp by {dim_off} and {bright_off}"
    );
    assert!(bright_t > dim_t + 0.05, "{dim_t} then {bright_t}");
    // Eight times the light is log10(8) / 5 further along the 1 to
    // 100,000 lux ramp, whatever the surface's color.
    let mut low_light = front_face(Material::default());
    low_light.ambient.intensity = 0.02;
    let (low, _) = place(&low_light);
    assert!(
        (low - dim_t).abs() < 0.02,
        "{low} and {dim_t}: the color counted"
    );
    let expected = (std::f32::consts::PI * 0.02 * 100_000.0 / 3.0).log10() / 5.0;
    assert!((low - expected).abs() < 0.03, "{low}, not {expected}");
    assert!(
        ((bright_t - low) - 8f32.log10() / 5.0).abs() < 0.03,
        "{low} to {bright_t}"
    );
    // A host that says a light unit is more lux moves it all up the ramp.
    renderer.set_illuminance(crate::Illuminance {
        lux_per_light_unit: 1e9,
        ..Default::default()
    });
    renderer.render(&bright).unwrap();
    let (top, _) = on_the_ramp(pixel(&renderer.read_pixels(), 20, 32));
    assert!(top > 0.97, "{top}");
}

#[test]
fn the_illuminance_ramp_in_the_shader_is_the_shared_heat_ramp() {
    let source = include_str!("../../debug_views.wgsl");
    let start = source.find("const HEAT_STOPS").unwrap();
    let block = &source[start..source[start..].find(");").unwrap() + start];
    let stops: Vec<[f32; 3]> = block
        .match_indices("vec3<f32>(")
        .map(|(at, found)| {
            let rest = &block[at + found.len()..];
            let numbers: Vec<f32> = rest[..rest.find(')').unwrap()]
                .split(',')
                .map(|n| n.trim().parse().unwrap())
                .collect();
            [numbers[0], numbers[1], numbers[2]]
        })
        .collect();
    assert_eq!(stops, crate::heat_ramp::TURBO);
}

#[test]
fn a_capture_gives_each_pixels_depth_normal_and_item_lined_up_with_the_picture() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    // The block's front face is 3 units ahead, facing the camera (+Z); a
    // smaller one sits in front of its left half.
    let mut list = front_face(Material::default());
    list.items[0].id = 41;
    let mut near = big_block_at(Vec3::new(-2.0, 0.0, -2.0));
    near.transform = Mat4::from_scale_rotation_translation(
        Vec3::splat(1.0),
        glam::Quat::IDENTITY,
        Vec3::new(-0.6, 0.0, -1.5),
    );
    near.id = 7;
    list.items.push(near);
    renderer.render(&list).unwrap();
    let picture = renderer.read_pixels();
    let capture = renderer.render_capture(&list).unwrap();
    assert_eq!((capture.width, capture.height), (64, 64));
    let at = |x: u32, y: u32| (y * 64 + x) as usize;
    // The big face, right of the middle.
    let right = at(44, 32);
    assert!(
        (capture.depth[right] - 3.0).abs() < 0.02,
        "{}",
        capture.depth[right]
    );
    let n = capture.normals[right];
    assert!(
        n[2] > 0.99 && n[0].abs() < 0.02 && n[1].abs() < 0.02,
        "{n:?}"
    );
    assert_eq!(capture.id_at(44, 32), Some(41));
    // The small block in front, at its own depth.
    let left = at(16, 32);
    assert!(
        (capture.depth[left] - 1.0).abs() < 0.02,
        "{}",
        capture.depth[left]
    );
    assert_eq!(capture.id_at(16, 32), Some(7));
    // The sky in a corner: nothing, at no depth.
    assert_eq!(capture.id_at(0, 0), None);
    assert!(capture.depth[at(0, 0)].is_infinite());
    assert_eq!(capture.ids.len(), 2);
    // The lit view is back, unchanged.
    assert!(!renderer.debug_view_alive());
    renderer.render(&list).unwrap();
    let again = renderer.read_pixels();
    let most = picture
        .iter()
        .zip(&again)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(most <= 2, "the picture changed by up to {most}");
}

/// The Sketch view: white clay on paper, inked along the block's outline,
/// with each outline carried a few pixels past the block's corners.
#[test]
fn the_sketch_inks_outlines_on_white_clay_and_runs_them_past_corners() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    // A block in the middle, so its outline has paper all round it.
    let mut list = list_of(vec![big_block_at(Vec3::new(0.0, 0.0, -12.0))]);
    list.ambient.intensity = 0.5;
    renderer.set_debug_view(Some(DebugView::Sketch));
    renderer.set_sketch_style(crate::SketchStyle::WHITE);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::Path::new(&folder).join("sketch-block.rgba");
        std::fs::write(path, &pixels).unwrap();
    }
    let at = |x: u32, y: u32| -> [u8; 3] {
        pixels[((y * size + x) * 4) as usize..][..3]
            .try_into()
            .unwrap()
    };
    let brightness = |color: [u8; 3]| color.iter().map(|&c| u32::from(c)).sum::<u32>() / 3;
    // The corner is paper, the middle light clay.
    let paper = at(2, 2);
    assert!(brightness(paper) > 235, "paper came back {paper:?}");
    let clay = at(64, 64);
    assert!(brightness(clay) > 170, "clay came back {clay:?}");
    // Find the block's top edge along the middle column: the darkest pixel.
    let (top, darkest) = (0..64)
        .map(|y| (y, brightness(at(64, y))))
        .min_by_key(|&(_, b)| b)
        .unwrap();
    assert!(
        darkest < 120,
        "no ink along the top edge: darkest {darkest}"
    );
    // The same edge's left end, and a few pixels past it on the paper.
    let left = (0..64)
        .find(|&x| brightness(at(x, top)) < 200 && brightness(at(x, top + 4)) < 235)
        .expect("the block's left side");
    let past = (1..=4)
        .map(|by| brightness(at(left.saturating_sub(by), top)))
        .min()
        .unwrap();
    assert!(
        past < 225,
        "the top edge stops at its corner ({past} past it)"
    );
    // But not far beyond.
    let far = brightness(at(left.saturating_sub(16), top));
    assert!(far > 235, "the top edge runs on too far ({far})");
}

/// Cut-out surfaces (leaves) draw no lines where they lie in front of
/// one another, or a tree would be nothing but ink, but keep their
/// outline against the paper.
#[test]
fn the_sketch_draws_no_lines_among_leaves_but_their_outline() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    renderer.set_debug_view(Some(DebugView::Sketch));
    renderer.set_sketch_style(crate::SketchStyle::WHITE);
    // A block, and another in front of it to its lower right: the front
    // one's top and left edges cross the back one.
    let mut ink = |cut_out: bool| {
        let mut blocks = vec![
            big_block_at(Vec3::new(-1.0, 1.0, -14.0)),
            big_block_at(Vec3::new(0.8, -0.8, -10.0)),
        ];
        for block in &mut blocks {
            block.material.alpha_cutoff = if cut_out { 0.5 } else { 0.0 };
        }
        let mut list = list_of(blocks);
        list.ambient.intensity = 0.5;
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let name = if cut_out {
                "sketch-leaves.rgba"
            } else {
                "sketch-solid.rgba"
            };
            std::fs::write(std::path::Path::new(&folder).join(name), &pixels).unwrap();
        }
        let dark = |x: u32, y: u32| {
            let p = &pixels[((y * size + x) * 4) as usize..][..3];
            (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3 < 150
        };
        let all = (0..size)
            .flat_map(|y| (0..size).map(move |x| (x, y)))
            .filter(|&(x, y)| dark(x, y))
            .count();
        // The top edge of the back block, against the paper, along the
        // column through its middle.
        let outline = (0..64).any(|y| dark(52, y));
        (all, outline)
    };
    let (solid, solid_outline) = ink(false);
    let (leaves, leaves_outline) = ink(true);
    assert!(
        solid_outline && leaves_outline,
        "outlines against the paper"
    );
    assert!(
        leaves * 10 < solid * 9,
        "the leaves' lines over each other are still drawn ({leaves} dark pixels, {solid} solid)"
    );
}

/// Specks draw no line: a row of studs a few pixels across, far off, is
/// left as clay, as the tiny sides of road paint are, while a block beside
/// them keeps its outline.
#[test]
fn the_sketch_draws_no_lines_round_specks() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    renderer.set_debug_view(Some(DebugView::Sketch));
    renderer.set_sketch_style(crate::SketchStyle::WHITE);
    let mut items = vec![big_block_at(Vec3::new(0.0, 2.0, -14.0))];
    // Studs 0.4 units across, about three pixels each, five or so apart:
    // a row of specks, not a line.
    for i in -4..=4 {
        let at = Vec3::new(i as f32 * 1.2, -2.6, -14.0);
        items.push(DrawItem {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::splat(0.4),
                glam::Quat::IDENTITY,
                at,
            ),
            ..big_block_at(at)
        });
    }
    let mut list = list_of(items);
    list.ambient.intensity = 0.5;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        std::fs::write(
            std::path::Path::new(&folder).join("sketch-specks.rgba"),
            &pixels,
        )
        .unwrap();
    }
    let brightness = |x: u32, y: u32| {
        let p = &pixels[((y * size + x) * 4) as usize..][..3];
        (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3
    };
    // The block's outline: its top edge down the middle column.
    let darkest = (0..64).map(|y| brightness(64, y)).min().unwrap();
    assert!(
        darkest < 120,
        "the block lost its outline: darkest {darkest}"
    );
    // The studs, below it: clay, never ink.
    let band = || (74..90).flat_map(|y| (16..112).map(move |x| (x, y)));
    let studs = band().map(|(x, y)| brightness(x, y)).min().unwrap();
    let clay = band().filter(|&(x, y)| brightness(x, y) < 235).count();
    assert!(
        clay > 20,
        "no studs in the picture ({clay} pixels off the paper)"
    );
    assert!(studs > 150, "the studs are inked: darkest {studs}");
}

/// A twig in front of leaves is part of the foliage and draws no outline,
/// but a solid block in front of them keeps its own.
#[test]
fn the_sketch_leaves_twigs_over_leaves_unlined_but_not_walls() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    renderer.set_debug_view(Some(DebugView::Sketch));
    renderer.set_sketch_style(crate::SketchStyle::WHITE);
    let mut leaves = big_block_at(Vec3::new(0.0, 0.0, -14.0));
    leaves.material.alpha_cutoff = 0.5;
    let scaled = |scale: Vec3, at: Vec3| DrawItem {
        transform: Mat4::from_scale_rotation_translation(scale, glam::Quat::IDENTITY, at),
        ..big_block_at(at)
    };
    // A twig three pixels wide across the leaves, and a block over their
    // right side.
    let twig = scaled(Vec3::new(0.3, 5.0, 0.3), Vec3::new(-0.5, 0.0, -10.0));
    let wall = scaled(Vec3::splat(2.0), Vec3::new(1.8, 0.0, -10.0));
    let mut list = list_of(vec![leaves, twig, wall]);
    list.ambient.intensity = 0.5;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        std::fs::write(
            std::path::Path::new(&folder).join("sketch-twig.rgba"),
            &pixels,
        )
        .unwrap();
    }
    let brightness = |x: u32, y: u32| {
        let p = &pixels[((y * size + x) * 4) as usize..][..3];
        (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3
    };
    let darkest = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .map(|(x, y)| brightness(x, y))
            .min()
            .unwrap()
    };
    let twig_ink = darkest(54..64, 56..72);
    assert!(
        twig_ink > 150,
        "the twig over the leaves is outlined: darkest {twig_ink}"
    );
    let wall_ink = darkest(68..77, 58..70);
    assert!(
        wall_ink < 120,
        "the block over the leaves lost its outline: darkest {wall_ink}"
    );
}

/// A line that ends behind something nearer (a curb behind a post) stops
/// at its outline: it doesn't run on across the post, as it does past a
/// real corner.
#[test]
fn the_sketch_runs_no_line_on_across_what_is_in_front_of_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    renderer.set_debug_view(Some(DebugView::Sketch));
    renderer.set_sketch_style(crate::SketchStyle::WHITE);
    let scaled = |scale: Vec3, at: Vec3| DrawItem {
        transform: Mat4::from_scale_rotation_translation(scale, glam::Quat::IDENTITY, at),
        ..big_block_at(at)
    };
    // A wide low wall, and a post standing in front of it, up past its top.
    let wall = scaled(Vec3::new(12.0, 4.0, 1.0), Vec3::new(0.0, 0.0, -16.0));
    let post = scaled(Vec3::new(0.6, 8.0, 0.6), Vec3::new(0.0, 0.0, -10.0));
    let mut list = list_of(vec![wall, post]);
    list.ambient.intensity = 0.5;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        std::fs::write(
            std::path::Path::new(&folder).join("sketch-post.rgba"),
            &pixels,
        )
        .unwrap();
    }
    let brightness = |x: u32, y: u32| {
        let p = &pixels[((y * size + x) * 4) as usize..][..3];
        (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3
    };
    // The wall's top edge, well left of the post: its darkest row.
    let (edge, darkest) = (20..64)
        .map(|y| (y, brightness(40, y)))
        .min_by_key(|&(_, b)| b)
        .unwrap();
    assert!(darkest < 120, "the wall has no top edge: darkest {darkest}");
    // The post's middle on that row: clay, no ink run on from the edge.
    let across = (edge - 1..=edge + 1)
        .flat_map(|y| (63..66).map(move |x| (x, y)))
        .map(|(x, y)| brightness(x, y))
        .min()
        .unwrap();
    assert!(
        across > 150,
        "the wall's edge runs on across the post: darkest {across}"
    );
}

/// Each paper is the background, its clay stands off it and its ink is
/// drawn in its own color: dark on light paper, light on blueprint and
/// dark paper.
#[test]
fn the_sketch_draws_on_each_paper_in_its_own_ink() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    renderer.set_debug_view(Some(DebugView::Sketch));
    let mut list = list_of(vec![big_block_at(Vec3::new(0.0, 0.0, -12.0))]);
    list.ambient.intensity = 0.5;
    let papers = [
        ("white", crate::SketchStyle::WHITE),
        ("warm", crate::SketchStyle::WARM),
        ("grey", crate::SketchStyle::GREY),
        ("blueprint", crate::SketchStyle::BLUEPRINT),
        ("dark", crate::SketchStyle::DARK),
    ];
    for (name, style) in papers {
        renderer.set_sketch_style(style);
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let file = format!("sketch-paper-{name}.rgba");
            std::fs::write(std::path::Path::new(&folder).join(file), &pixels).unwrap();
        }
        let at = |x: u32, y: u32| -> [f32; 3] {
            let p = &pixels[((y * size + x) * 4) as usize..][..3];
            [0, 1, 2].map(|i| f32::from(p[i]) / 255.0)
        };
        let far =
            |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
        // The corner is the paper.
        let paper = at(2, 2);
        assert!(
            far(paper, style.paper) < 0.03,
            "{name}: paper {paper:?}, not {:?}",
            style.paper
        );
        // The middle is clay, off the paper.
        let clay = at(64, 64);
        assert!(
            far(clay, style.paper) > 0.04,
            "{name}: clay {clay:?} like the paper"
        );
        // The block's top edge, down the middle column: the pixel nearest
        // the ink, and near it.
        let inked = (0..64)
            .map(|y| at(64, y))
            .min_by(|a, b| far(*a, style.ink).total_cmp(&far(*b, style.ink)))
            .unwrap();
        assert!(
            far(inked, style.ink) < 0.2,
            "{name}: line {inked:?}, ink {:?}",
            style.ink
        );
    }
}
