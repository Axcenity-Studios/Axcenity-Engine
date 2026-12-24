//! Drawing the player's own head only into shadows (`own_head.rs`).

use axcenity_assets::{Bone, BoneTransform, Joint};
use axcenity_render::glam::Mat4;

use super::*;

fn bone(name: &str, parent: Option<usize>, y: f32) -> Bone {
    Bone {
        name: name.to_owned(),
        parent,
        rest: BoneTransform {
            translation: Vec3::new(0.0, y, 0.0),
            ..BoneTransform::IDENTITY
        },
    }
}

/// Root, Spine, Neck, Head (with Jaw and an eye under it) and a hand off
/// the spine: one joint each, bound where they rest.
fn rig() -> Rig {
    let bones = vec![
        bone("Root", None, 0.0),
        bone("Spine", Some(0), 1.0),
        bone("Neck", Some(1), 0.5),
        bone("rig:Head", Some(2), 0.1),
        bone("Jaw", Some(3), -0.05),
        bone("LeftEye", Some(3), 0.08),
        bone("LeftHand", Some(1), 0.2),
    ];
    let mut rig = Rig {
        bones,
        joints: Vec::new(),
        fit: Mat4::from_scale(Vec3::splat(0.5)),
    };
    let world = rig.world(&rig.rest_pose());
    rig.joints = world
        .iter()
        .enumerate()
        .map(|(bone, matrix)| Joint {
            bone,
            inverse_bind: matrix.inverse(),
        })
        .collect();
    rig
}

#[test]
fn the_head_is_its_bone_and_every_bone_under_it() {
    let rig = rig();
    let head = head_of(&rig).expect("a head");
    assert_eq!(head.joints, vec![3, 4, 5]);
    // Squashed to the head bone's base, in the fitted space: 1.6 up in
    // the file, halved.
    let (joint, base) = head.base;
    assert_eq!(joint, 3);
    assert!((base - Vec3::new(0.0, 0.8, 0.0)).length() < 1e-5, "{base}");

    let headless = Rig {
        bones: rig.bones[..3].to_vec(),
        joints: rig.joints[..3].to_vec(),
        fit: rig.fit,
    };
    assert!(head_of(&headless).is_none());
    assert!(is_head_bone("Armature|head") && is_head_bone("Head"));
    assert!(!is_head_bone("HeadTop_End") && !is_head_bone("Forehead"));
}

/// Corners weighted to joints, nothing else.
struct Weighted(Vec<[u16; 4]>, Vec<[f32; 4]>);

impl MeshSource for Weighted {
    fn key(&self) -> u64 {
        1
    }
    fn positions(&self) -> &[[f32; 3]] {
        &[]
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &[]
    }
    fn skin_joints(&self) -> &[[u16; 4]] {
        &self.0
    }
    fn skin_weights(&self) -> &[[f32; 4]] {
        &self.1
    }
}

#[test]
fn a_mesh_hangs_on_the_head_the_body_or_both() {
    let head = [3, 4, 5];
    let on = |joints: &[[u16; 4]], weights: &[[f32; 4]]| {
        hangs(&Weighted(joints.to_vec(), weights.to_vec()), &head)
    };
    // The brows: the head and the jaw.
    let brows = on(
        &[[3, 0, 0, 0], [3, 4, 0, 0]],
        &[[1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]],
    );
    assert!(brows == Hangs::Head);
    // A shirt: the spine and a hand, a crumb of head left out.
    let shirt = on(
        &[[1, 3, 0, 0], [6, 0, 0, 0]],
        &[[0.995, 0.005, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
    );
    assert!(shirt == Hangs::Off);
    // The skin: some of each.
    let skin = on(
        &[[1, 0, 0, 0], [2, 3, 0, 0]],
        &[[1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]],
    );
    assert!(skin == Hangs::Both);
    // A strand's corner keeps its anchor in the high bits: the joint is
    // the low ones.
    let strand = on(&[[3 | (7 << 16) as u16, 0, 0, 0]], &[[1.0, 0.0, 0.0, 0.0]]);
    assert!(strand == Hangs::Head);
}

#[test]
fn a_squashed_skin_puts_what_the_head_moves_at_its_base() {
    let turn = Mat4::from_rotation_y(0.3) * Mat4::from_translation(Vec3::new(0.0, 0.1, 0.0));
    let mut skin = Skin::new(vec![turn; 4]);
    skin.set_morph_weights(&[0.25]);
    let base = Vec3::new(0.0, 0.8, 0.1);
    let squashed = skin.with_joints_squashed(&[2, 3, 9], base);
    let corner = Vec3::new(0.3, 0.9, 0.05);
    for joint in [2, 3] {
        assert!((squashed.joints()[joint].transform_point3(corner) - base).length() < 1e-6);
    }
    // The rest, and the blend shapes, as they were.
    assert_eq!(squashed.joints()[..2], skin.joints()[..2]);
    assert_eq!(squashed.morph_weights(), [0.25]);
}

/// A block character (a Model with a Humanoid, a `Head` and a `Torso`)
/// drawn with its head hidden, or not.
#[test]
fn a_block_characters_head_casts_its_shadow_and_the_camera_sees_the_rest() {
    use axcenity_core::{ClassName, Vector3};
    let mut world = World::new();
    let workspace = world.workspace();
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(workspace)).unwrap();
    let humanoid = world.create(ClassName::Humanoid).unwrap();
    world.set_parent(humanoid, Some(model)).unwrap();
    let mut part = |name: &str, y: f32| {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(model)).unwrap();
        world.set_name(id, name).unwrap();
        world
            .set_property(id, "Position", Value::Vector3(Vector3::new(0.0, y, 0.0)))
            .unwrap();
        id
    };
    let head = part("Head", 4.5);
    let torso = part("Torso", 3.0);
    let assets = Assets::default();
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 4.6, -0.3),
        look_at: Vec3::new(0.0, 6.0, -1.0),
        fov_y_degrees: 70.0,
    };
    let mut cache = crate::TerrainCache::new();
    let draw = |cache: &mut crate::TerrainCache| {
        crate::build_draw_list_posed(&world, &assets, camera, &crate::Poses::new(), cache)
    };
    let ids = |list: &axcenity_render::DrawList| -> Vec<u64> {
        list.items.iter().map(|item| item.id).collect()
    };
    let shown = draw(&mut cache);
    assert!(shown.shadow_only.is_empty());
    assert!(ids(&shown).contains(&crate::item_id(head)));

    cache.set_headless(Some(model));
    let headless = draw(&mut cache);
    // The head is drawn once, under another ID, only into shadows; the
    // torso as it was.
    assert_eq!(headless.shadow_only.len(), 1);
    assert!(!ids(&headless).contains(&crate::item_id(head)));
    assert!(ids(&headless).contains(&crate::item_id(torso)));
    assert_eq!(headless.items.len(), shown.items.len());
    let shadow = headless
        .items
        .iter()
        .find(|item| headless.shadow_only.contains(&item.id))
        .expect("the head's shadow");
    assert!(shadow.casts_shadow);

    cache.set_headless(None);
    assert_eq!(ids(&draw(&mut cache)), ids(&shown));
}
