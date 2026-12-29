//! A long hall lit by many lamps, seen from one end: the far end keeps its
//! own lamps (clustered lights, `plan_lights`).

use super::*;

const WIDTH: u32 = 256;
const HEIGHT: u32 = 144;

fn block(middle: Vec3, size: Vec3) -> DrawItem {
    let mut block = item(Shape::Block, middle, 1.0);
    block.transform = Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, middle);
    block.material.base_color = [0.7; 3];
    block.material.roughness = 1.0;
    block
}

/// A hall 4 units wide, 3.5 high and 110 long down -Z, closed at the far
/// end, with a lamp each side of the ceiling every 1.5 units (144 in all,
/// reaching 6), lit by nothing else. The camera stands at the near end,
/// looking down it.
fn long_hall() -> DrawList {
    let length = 110.0;
    let middle = -length / 2.0;
    let mut list = list_of(vec![
        block(Vec3::new(0.0, -0.25, middle), Vec3::new(4.0, 0.5, length)),
        block(Vec3::new(0.0, 3.75, middle), Vec3::new(4.0, 0.5, length)),
        block(Vec3::new(-2.25, 1.75, middle), Vec3::new(0.5, 3.5, length)),
        block(Vec3::new(2.25, 1.75, middle), Vec3::new(0.5, 3.5, length)),
        block(
            Vec3::new(0.0, 1.75, -length - 0.25),
            Vec3::new(4.0, 3.5, 0.5),
        ),
    ]);
    list.sun.intensity = 0.0;
    list.lights = (1..=72)
        .flat_map(|step| {
            [-1.2, 1.2].map(|x| Light {
                brightness: 0.5,
                ..point_light(Vec3::new(x, 3.2, -1.5 * step as f32), 6.0)
            })
        })
        .collect();
    list.camera = Camera {
        position: Vec3::new(0.0, 1.7, 0.0),
        look_at: Vec3::new(0.0, 1.5, -length),
        fov_y_degrees: 70.0,
    };
    list
}

/// The mean red of the 5 pixels across where `point` is drawn.
fn red_around(list: &DrawList, pixels: &[u8], point: Vec3) -> f32 {
    let clip = view_projection(list, WIDTH as f32 / HEIGHT as f32) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    let x = ((ndc.x * 0.5 + 0.5) * WIDTH as f32) as usize;
    let y = ((0.5 - ndc.y * 0.5) * HEIGHT as f32) as usize;
    let reds: Vec<f32> = (x - 2..=x + 2)
        .map(|x| pixels[(y * WIDTH as usize + x) * 4] as f32)
        .collect();
    reds.iter().sum::<f32>() / reds.len() as f32
}

/// The hall's floor far down it is lit like the floor near the camera: its
/// screen tiles are full of the near lamps in front of it, which before
/// lights were sorted by distance too left the far end's own lamps out, and
/// it drew dark.
#[test]
fn a_long_lit_halls_far_floor_is_lit_like_its_near_floor() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, WIDTH, HEIGHT);
    let list = long_hall();
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    super::card_set::evidence("long_hall", &pixels, WIDTH, HEIGHT);
    let near = red_around(&list, &pixels, Vec3::new(0.0, 0.0, -12.0));
    let far = red_around(&list, &pixels, Vec3::new(0.0, 0.0, -90.0));
    println!("floor 12 units down the hall {near:.1}, 90 units down {far:.1}");
    assert!(near > 40.0, "the near floor is lit: {near}");
    assert!(
        far > near * 0.6,
        "the far floor is lit like the near: {far} vs {near}"
    );
}
