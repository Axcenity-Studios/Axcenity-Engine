//! Character Studio overhaul CO3 and refinement R2a: a character
//! description applied in the player (`gameplay`'s applier,
//! `docs/development/character-studio/architecture.md`). The character
//! wears the description's parts on its base meshes with its identity worn
//! live (ADR-0041: shape weights and bone changes on every pose), its eyes
//! move with the frame's bones, its body sliders are set and its material
//! values modulate. An explicit bake draws the same.

use axcenity_assets::Model;
use axcenity_avatar::{Colour, Description, MaterialValue, WornItem};
use axcenity_gameplay::description::{
    DESCRIPTION_PART, DescriptionSync, applied_instance, apply_description, description_of, library,
};
use axcenity_render::glam::Vec3;

use super::*;

const BASE: &str = "axcenity/human";
const PARTS: &str = "assets/characters/human/HumanParts.glb";
const HAIR: &str = "makehuman/hair-short02";
const BOB: &str = "makehuman/hair-bob02";
const SHIRT: &str = "makehuman/crude-male-shirt";
const SUIT: &str = "makehuman/male-casualsuit01-shirt";
const TROUSERS: &str = "makehuman/pants-wool";
const SHOES: &str = "makehuman/shoes01";
const OTHER_SHOES: &str = "makehuman/shoes04";
const HAT: &str = "makehuman/fedora";

/// The engine's character library.
fn shipped() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters")
}

/// A new Ground project whose library has the human base and what
/// these tests wear, its player spawned.
fn game(name: &str) -> Game {
    let mut game = Game::new(name);
    // These measure the body as its clips and its description pose it. A
    // new project's character reactions (breathing, looking around,
    // leaning) would move it a few millimetres, so they're off here.
    let starter = game.world.starter_player();
    game.world
        .set_property(starter, "CharacterReactions", Value::Bool(false))
        .unwrap();
    let mut all = Description::new("Everything", BASE);
    all.items = [HAIR, BOB, SHIRT, SUIT, TROUSERS, SHOES, OTHER_SHOES, HAT]
        .map(WornItem::new)
        .to_vec();
    axcenity_project::add_character_packages_for(&game.folder, &shipped(), &[&all]).unwrap();
    game.frames(5, MoveInput::default());
    game
}

/// A character of the human base wearing `items`, and after them what its
/// body type wears (the underwear its `frame` chooses).
fn described(parameters: &[(&str, f32)], items: &[&str]) -> Description {
    let mut description = Description::new("Ada", BASE);
    for (id, value) in parameters {
        description.parameters.insert((*id).to_owned(), *value);
    }
    description.items = items.iter().map(|id| WornItem::new(*id)).collect();
    let (library, _, _) = axcenity_avatar::Library::read(&shipped());
    axcenity_avatar::wear_choices(&mut description, &library);
    description
}

const OUTFIT: [&str; 5] = [HAIR, SHIRT, HAT, TROUSERS, SHOES];

fn mesh_id(game: &Game, part: InstanceId) -> String {
    game.world
        .get(part)
        .unwrap()
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned()
}

/// The MeshParts inside `body`, by name.
fn parts(game: &Game, body: InstanceId) -> Vec<String> {
    let mut names: Vec<String> = game
        .world
        .get(body)
        .unwrap()
        .children()
        .iter()
        .filter_map(|child| game.world.get(*child))
        .filter(|child| child.class() == ClassName::MeshPart)
        .map(|child| child.name().to_owned())
        .collect();
    names.sort();
    names
}

/// A model's corners in its file's space (metres), all primitives.
fn corners(model: &Model, positions: impl Fn(usize) -> Vec<[f32; 3]>) -> Vec<Vec3> {
    let unfit = model.rig.as_ref().unwrap().fit.inverse();
    (0..model.primitives.len())
        .flat_map(positions)
        .map(|corner| unfit.transform_point3(Vec3::from(corner)))
        .collect()
}

/// `part`'s corners as the game posed it last, in its file's space.
fn posed_corners(game: &Game, part: InstanceId) -> Vec<Vec3> {
    let model = game.assets.model_blocking(&mesh_id(game, part)).unwrap();
    let posed = game.animators.poses()[&part].clone();
    corners(&model, |index| {
        posed.primitive(&model, index, 0).positions.clone()
    })
}

/// The live weight of `part`'s blend shape `name` as the game posed it.
fn weight(game: &Game, part: InstanceId, name: &str) -> f32 {
    let model = game.assets.model_blocking(&mesh_id(game, part)).unwrap();
    let index = model
        .morph_targets
        .iter()
        .position(|target| target.name == name)
        .unwrap_or_else(|| panic!("no shape {name}"));
    game.animators.poses()[&part].morph_weights()[index]
}

/// Every MeshPart's `MeshId` in the Workspace, by its full name.
fn mesh_ids(game: &Game) -> Vec<(String, String)> {
    game.world
        .all_below(game.world.workspace(), |class| class == ClassName::MeshPart)
        .into_iter()
        .map(|part| {
            (
                game.world.full_name(part).unwrap_or_default(),
                mesh_id(game, part),
            )
        })
        .collect()
}

/// No MeshPart draws a derived (baked) model.
fn nothing_derived(game: &Game) {
    for (name, mesh) in mesh_ids(game) {
        assert!(
            axcenity_assets::split_derived(&mesh).1.is_none(),
            "{name} draws the derived model {mesh}"
        );
    }
}

/// The character's Animator plays nothing: it poses the body at rest,
/// with its identity, and leads its parts (as the capture tool does).
fn still(game: &mut Game, body: InstanceId) {
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    game.world
        .set_property(animator, "StateMachine", Value::String(String::new()))
        .unwrap();
}

fn middle(points: &[Vec3]) -> Vec3 {
    points.iter().copied().sum::<Vec3>() / points.len() as f32
}

#[test]
fn a_description_applied_in_the_player_wears_its_parts() {
    let mut game = game("description-parts");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let before = game.vector(body, "Position");
    let applied = apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[], &OUTFIT),
    )
    .expect("the library has the human base");
    assert!(applied.problems.is_empty(), "{:?}", applied.problems);
    assert_eq!(applied.body, body);
    assert_eq!(
        parts(&game, body),
        // (The boxer briefs aren't drawn under the trousers.)
        [
            "Brows",
            "CrudeMaleShirt",
            "Eyes",
            "Fedora",
            "HairShort02",
            "Lashes",
            "PantsWool",
            "Shoes01",
            "Teeth",
            "Tongue"
        ]
    );
    // The body is the library's own mesh, wearing its identity live (the
    // clothes hide regions of it: an identity): no derived model.
    let body_mesh = mesh_id(&game, body);
    // (With a tag for the skin its clothes hide, ADR-0045: the same
    // model, some of its triangles left out.)
    assert!(
        body_mesh.starts_with(&format!("{PARTS}#AxcenityHuman/Body")),
        "{body_mesh}"
    );
    assert!(axcenity_anim::identity_key(&game.world, body).is_some());
    nothing_derived(&game);
    // Its feet stayed where they were: the two files share a skeleton.
    game.frames(30, MoveInput::default());
    let after = game.vector(body, "Position");
    assert!((after.y - before.y).abs() < 0.2, "{before:?} → {after:?}");
    for part in &applied.parts {
        assert!(game.animators.poses().contains_key(part), "posed");
    }
    game.no_errors();

    // Another description: parts no longer worn go, new ones come, the
    // ones kept are the same Instances, and what the creator put inside
    // the body is left alone.
    let hat = game.world.create(ClassName::MeshPart).unwrap();
    game.world.set_name(hat, "MyHat").unwrap();
    game.world.set_parent(hat, Some(body)).unwrap();
    let tee = game.world.find_first_child(body, "CrudeMaleShirt").unwrap();
    let again = apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[], &[BOB, SHIRT, OTHER_SHOES]),
    )
    .unwrap();
    assert_eq!(
        parts(&game, body),
        [
            "BoxerBriefs",
            "Brows",
            "CrudeMaleShirt",
            "Eyes",
            "HairBob02",
            "Lashes",
            "MyHat",
            "Shoes04",
            "Teeth",
            "Tongue"
        ]
    );
    assert!(again.parts.contains(&tee), "the shirt is the same part");
    let marker = |part| {
        game.world
            .get(part)
            .unwrap()
            .attribute(DESCRIPTION_PART)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    assert_eq!(marker(tee).as_deref(), Some(SHIRT));
    assert_eq!(marker(hat), None);

    // What's applied is kept in the Humanoid, as the description.
    let kept = applied_instance(&game.world, character).expect("kept");
    assert_eq!(again.description, kept);
    let read = description_of(&game.world, kept, &library(&game.assets)).unwrap();
    assert_eq!(read.items.len(), 4);
    assert_eq!(read.base, BASE);
}

/// Paul, 2026-11-25: "Some clothing items have strange visual holes or
/// artifacts that appear at a distance but disappear when moving closer."
/// The loader made simpler copies of the body and of every garment from
/// their rest shapes, and a part under 30% of the picture's height was
/// drawn from one: it cut through the skin under it, and where that skin
/// is hidden left holes. A described character's models have no simpler
/// copies made for them now (`assets` `model/lod.rs`), so it is the same
/// meshes at every distance.
#[test]
fn a_described_character_has_no_simpler_copies_to_be_drawn_from_far_away() {
    let mut game = game("description-full-detail");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    still(&mut game, body);
    let dressed = described(&[], &[SUIT, SHOES, HAIR]);
    apply_description(&mut game.world, &game.assets, character, &dressed).unwrap();
    game.frames(2, MoveInput::default());
    let worn = [PARTS, "MaleCasualsuit01Shirt", "Shoes01", "HairShort02"];
    let mut seen = Vec::new();
    for (name, mesh) in mesh_ids(&game) {
        if !worn.iter().any(|part| mesh.contains(part)) {
            continue;
        }
        let model = game.assets.model_blocking(&mesh).expect("a worn model");
        for primitive in &model.primitives {
            assert!(
                primitive.lods.is_empty(),
                "{name} ({mesh}) has {} simpler copies of a primitive of {} triangles",
                primitive.lods.len(),
                primitive.indices.len() / 3
            );
        }
        seen.push(mesh);
    }
    for part in worn {
        assert!(
            seen.iter().any(|mesh| mesh.contains(part)),
            "{part} in {seen:?}"
        );
    }
}

#[test]
fn applied_parts_wear_the_bodys_identity_live_and_follow_its_live_shapes() {
    let mut game = game("description-shapes");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    still(&mut game, body);
    let plain = described(&[], &[SUIT]);
    apply_description(&mut game.world, &game.assets, character, &plain).unwrap();
    let jacket = game
        .world
        .find_first_child(body, "MaleCasualsuit01Shirt")
        .unwrap();
    let jacket_mesh = "assets/characters/human/wardrobe/male-casualsuit01-shirt/\
                       MaleCasualsuit01Shirt.glb#AxcenityHuman/MaleCasualsuit01Shirt"
        .to_owned();
    assert_eq!(mesh_id(&game, jacket), jacket_mesh);
    game.frames(3, MoveInput::default());
    let slim_body = posed_corners(&game, body);

    let heavy = described(&[("fat", 1.0)], &[SUIT]);
    apply_description(&mut game.world, &game.assets, character, &heavy).unwrap();
    game.frames(3, MoveInput::default());
    // Still the base meshes: the build is a live weight on the body and,
    // by name, on the jacket.
    assert_eq!(mesh_id(&game, jacket), jacket_mesh);
    nothing_derived(&game);
    assert_eq!(weight(&game, body, "Masculine_Fat_Up"), 1.0);
    assert_eq!(weight(&game, jacket, "Masculine_Fat_Up"), 1.0);

    // At rest the outfit is exactly its own `Masculine_Fat_Up` shape, as
    // the converter made it.
    let base = game.assets.model_blocking(&jacket_mesh).unwrap();
    let target = base
        .morph_targets
        .iter()
        .position(|target| target.name == "Masculine_Fat_Up")
        .expect("the outfit carries the build");
    let mut leaned = base.rest_posed();
    let mut weights = vec![0.0; base.morph_targets.len()];
    weights[target] = 1.0;
    leaned.set_morph_weights(&weights);
    let expected = corners(&base, |index| {
        leaned.primitive(&base, index, 0).positions.clone()
    });
    let live = posed_corners(&game, jacket);
    assert_eq!(live.len(), expected.len());
    let worst = live
        .iter()
        .zip(&expected)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst} m from the base's shape");
    let grew = middle(&posed_corners(&game, body)).distance(middle(&slim_body));
    assert!(grew > 1e-4, "the body is heavier: {grew}");

    // A live expression shape on the body reaches the parts that have it:
    // the lashes close with the lid.
    let face = game.world.create(ClassName::FaceControls).unwrap();
    game.world.set_parent(face, Some(body)).unwrap();
    for name in ["BlinkEnabled", "ProceduralEnabled"] {
        game.world
            .set_property(face, name, Value::Bool(false))
            .unwrap();
    }
    game.world
        .set_property(face, "Blink_Left", Value::Number(1.0))
        .unwrap();
    game.frames(20, MoveInput::default());
    let blink = weight(&game, body, "Blink_Left");
    assert!(blink > 0.9, "the body blinks: {blink}");
    let lashes = game.world.find_first_child(body, "Lashes").unwrap();
    assert_eq!(
        weight(&game, lashes, "Blink_Left"),
        blink,
        "the lashes blink with the lid"
    );
    // The identity is still worn under the expression.
    assert_eq!(weight(&game, body, "Masculine_Fat_Up"), 1.0);
    game.no_errors();
}

#[test]
fn the_frames_bone_offsets_move_the_skeleton_and_carry_the_eyes() {
    let mut game = game("description-frame");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let manifest = library(&game.assets);
    let frame = manifest
        .base(BASE)
        .unwrap()
        .parameter("frame")
        .unwrap()
        .clone();
    let offset_of = |bone: &str| {
        let driver = frame
            .bones
            .iter()
            .find(|driver| driver.bone == bone)
            .unwrap();
        Vec3::from(driver.offset.unwrap_or_default())
    };
    let eye_scale = frame
        .bones
        .iter()
        .find(|driver| driver.bone == "LeftEye")
        .and_then(|driver| driver.scale)
        .unwrap_or(1.0);

    // Measured posed at rest, as the game poses it (no derived models:
    // the identity is worn live).
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let machine = game
        .world
        .get(animator)
        .unwrap()
        .property("StateMachine")
        .cloned();
    still(&mut game, body);
    let measure = |game: &mut Game, frame: f32| {
        let description = described(&[("frame", frame)], &[]);
        apply_description(&mut game.world, &game.assets, character, &description).unwrap();
        game.frames(3, MoveInput::default());
        nothing_derived(game);
        let eyes = game.world.find_first_child(body, "Eyes").unwrap();
        let body_model = game.assets.model_blocking(&mesh_id(game, body)).unwrap();
        // Where the pose puts each bone, the identity added.
        let rig = body_model.rig.clone().unwrap();
        let posed = game.animators.poses()[&body].clone();
        let unfit = rig.fit.inverse();
        let bone =
            |name: &str| unfit.transform_point3(posed.bones()[rig.bone(name).unwrap()].position);
        (
            bone("Hips"),
            bone("LeftHand"),
            bone("LeftEye"),
            posed_corners(game, eyes),
            posed_corners(game, body),
            bone("LeftEye") - bone("Head"),
        )
    };
    let (m_hips, m_hand, m_eye, m_eyes, m_body, _) = measure(&mut game, 0.0);
    let (f_hips, f_hand, f_eye, f_eyes, f_body, rest_eye) = measure(&mut game, 1.0);
    // The skeleton's joints are the feminine frame's.
    for (name, masculine, feminine) in [
        ("Hips", m_hips, f_hips),
        ("LeftHand", m_hand, f_hand),
        ("LeftEye", m_eye, f_eye),
    ] {
        let moved = feminine - masculine;
        let wanted = offset_of(name);
        assert!(moved.distance(wanted) < 1e-4, "{name}: {moved} vs {wanted}");
    }
    // The body's surface is the `Frame_Feminine` shape and nothing more:
    // moving its joints didn't drag the skin a second time. Its hands are
    // where the shape put them (the hand bone's offset is centimetres).
    let far = m_body
        .iter()
        .zip(&f_body)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max);
    assert!(
        far > 0.01 && far < 0.2,
        "the frame moves the skin by {far} m"
    );
    // The eyeballs went with their bones. (The human base's are 3%
    // smaller on the feminine frame by a shape of their own, not by the
    // bone's scale, which is 1.)
    let left =
        |corners: &[Vec3]| -> Vec<Vec3> { corners.iter().copied().filter(|c| c.x > 0.0).collect() };
    let (m_left, f_left) = (left(&m_eyes), left(&f_eyes));
    let moved = middle(&f_left) - middle(&m_left);
    assert!(
        moved.distance(offset_of("LeftEye")) < 2e-3,
        "the left eyeball moved by {moved}, its bone by {}",
        offset_of("LeftEye")
    );
    let radius = |corners: &[Vec3]| {
        let centre = middle(corners);
        corners.iter().map(|c| c.distance(centre)).sum::<f32>() / corners.len() as f32
    };
    let grew = radius(&f_left) / radius(&m_left);
    assert!((grew - eye_scale).abs() < 0.05, "{grew} vs {eye_scale}");
    // And posed by the game's Animator playing its idle, the eyes' bone
    // is where the settled skeleton has it, relative to the head (the
    // idle clip turns the head a little, so compare lengths).
    game.world
        .set_property(animator, "StateMachine", machine.unwrap())
        .unwrap();
    game.frames(10, MoveInput::default());
    let eyes = game.world.find_first_child(body, "Eyes").unwrap();
    let eyes_model = game.assets.model_blocking(&mesh_id(&game, eyes)).unwrap();
    let eye_rig = eyes_model.rig.clone().unwrap();
    let posed = game.animators.poses()[&eyes].clone();
    let unfit = eye_rig.fit.inverse();
    let at =
        |name: &str| unfit.transform_point3(posed.bones()[eye_rig.bone(name).unwrap()].position);
    let posed_eye = at("LeftEye") - at("Head");
    assert!(
        (posed_eye.length() - rest_eye.length()).abs() < 1e-3,
        "{posed_eye} vs {rest_eye}"
    );
    game.no_errors();
}

/// A character nothing animates (no state machine, or no Animator at
/// all until the applier adds one) still leads its parts: they're placed
/// on the body at rest, not left where they were made.
#[test]
fn an_applied_character_with_nothing_playing_still_wears_its_parts() {
    let mut game = game("description-still");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    game.world.destroy(animator).unwrap();
    let applied = apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[("frame", 1.0)], &OUTFIT),
    )
    .unwrap();
    let animator = game
        .world
        .find_first_child(body, "Animator")
        .expect("the applier gives the body an Animator to lead its parts");
    let machine = game.world.get(animator).unwrap().property("StateMachine");
    assert_eq!(machine.and_then(Value::as_str), Some(""));
    game.frames(3, MoveInput::default());
    for part in &applied.parts {
        assert!(
            game.animators.poses().contains_key(part),
            "{} is posed",
            game.world.get(*part).unwrap().name()
        );
    }
    // Each part sits around the body, not at the origin in a default box.
    let tee = game.world.find_first_child(body, "CrudeMaleShirt").unwrap();
    let (tee_at, body_at) = (game.vector(tee, "Position"), game.vector(body, "Position"));
    assert!(
        (tee_at.x - body_at.x).abs() < 1.0 && (tee_at.z - body_at.z).abs() < 1.0,
        "{tee_at:?} vs {body_at:?}"
    );
    assert!(tee_at.y > body_at.y, "the shirt is above the body's middle");
    game.no_errors();
}

#[test]
fn a_descriptions_proportions_reach_the_body_sliders() {
    let mut game = game("description-sliders");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let height = |game: &Game| {
        game.world
            .get(body)
            .unwrap()
            .attribute("BodyHeight")
            .and_then(Value::as_number)
    };
    apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[], &[]),
    )
    .unwrap();
    assert_eq!(height(&game), None, "a slider at 1 isn't written");
    // (Inside the human body's ranges: `height` 0.82 to 1.13, `head_size`
    // 0.9 to 1.1.)
    let tall = described(&[("height", 1.1), ("head_size", 0.9)], &[]);
    apply_description(&mut game.world, &game.assets, character, &tall).unwrap();
    assert!((height(&game).unwrap() - 1.1).abs() < 1e-6);
    assert!(axcenity_anim::BodyShape::read(&game.world, body).is_some());
    // Back to the default: the slider is set back, not left behind.
    apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[], &[]),
    )
    .unwrap();
    assert!((height(&game).unwrap() - 1.0).abs() < 1e-6);
    assert!(axcenity_anim::BodyShape::read(&game.world, body).is_none());
}

#[test]
fn material_values_modulate_the_material_and_keep_its_maps() {
    let mut game = game("description-materials");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let draw = |game: &mut Game, part: InstanceId| -> Vec<axcenity_render::Material> {
        game.frames(2, MoveInput::default());
        let mut terrain = axcenity_scene::TerrainCache::new();
        let camera = axcenity_render::Camera {
            position: Vec3::new(0.0, 6.0, 20.0),
            look_at: Vec3::new(0.0, 3.0, 0.0),
            fov_y_degrees: 70.0,
        };
        let id = axcenity_scene::item_id(part);
        let list = axcenity_scene::build_draw_list_posed(
            &game.world,
            &game.assets,
            camera,
            game.animators.poses(),
            &mut terrain,
        );
        list.items
            .iter()
            .filter(|item| item.id == id)
            .map(|item| item.material.clone())
            .collect()
    };
    let plain = described(&[], &[SHIRT]);
    apply_description(&mut game.world, &game.assets, character, &plain).unwrap();
    let tee = game.world.find_first_child(body, "CrudeMaleShirt").unwrap();
    let authored = draw(&mut game, tee);
    assert_eq!(authored.len(), 1, "the shirt has one material");
    let skin_authored = draw(&mut game, body);

    let mut tinted = plain.clone();
    tinted.items[0].materials.insert(
        "CrudeMaleShirt".to_owned(),
        [
            (
                "tint".to_owned(),
                MaterialValue::Colour(Colour::parse("#804020").unwrap()),
            ),
            ("roughness_scale".to_owned(), MaterialValue::Number(0.5)),
        ]
        .into(),
    );
    tinted.materials.insert(
        "Skin".to_owned(),
        [(
            "tint".to_owned(),
            MaterialValue::Colour(Colour::parse("#c08060").unwrap()),
        )]
        .into(),
    );
    apply_description(&mut game.world, &game.assets, character, &tinted).unwrap();
    let drawn = draw(&mut game, tee);
    let (before, after) = (&authored[0], &drawn[0]);
    let tint = [128.0 / 255.0, 64.0 / 255.0, 32.0 / 255.0];
    for channel in 0..3 {
        let wanted = before.base_color[channel] * tint[channel];
        assert!(
            (after.base_color[channel] - wanted).abs() < 1e-5,
            "{:?} × {tint:?} isn't {:?}",
            before.base_color,
            after.base_color
        );
    }
    assert!((after.roughness - before.roughness * 0.5).abs() < 1e-5);
    // Everything else is as authored: the maps above all.
    let key = |texture: &Option<std::sync::Arc<dyn axcenity_render::TextureSource>>| {
        texture.as_ref().map(|texture| texture.key())
    };
    assert_eq!(
        key(&after.base_color_texture),
        key(&before.base_color_texture)
    );
    assert_eq!(
        after.maps.normal.as_ref().map(|map| map.texture.key()),
        before.maps.normal.as_ref().map(|map| map.texture.key())
    );
    assert_eq!(after.metalness, before.metalness);
    // The skin's tint is on the body, on its skin material only.
    let skin = draw(&mut game, body);
    assert_eq!(skin.len(), skin_authored.len());
    let changed = skin
        .iter()
        .zip(&skin_authored)
        .filter(|(now, was)| now.base_color != was.base_color)
        .count();
    assert_eq!(changed, 1, "only the Skin material is tinted");
    // Taking the values away gives the authored material back.
    apply_description(&mut game.world, &game.assets, character, &plain).unwrap();
    assert_eq!(draw(&mut game, tee)[0].base_color, before.base_color);
}

#[test]
fn a_kept_description_is_applied_again_where_the_world_is_loaded() {
    let mut game = game("description-sync");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let heavy = described(&[("fat", 1.0), ("frame", 1.0)], &OUTFIT);
    apply_description(&mut game.world, &game.assets, character, &heavy).unwrap();
    let mesh = mesh_id(&game, body);
    let key = axcenity_anim::identity_key(&game.world, body).expect("worn live");
    // Another run of the engine: its assets know no identities, so the
    // saved key names nothing (the plain body) until the description is
    // applied again.
    let fresh = Assets::new(&game.folder);
    assert!(fresh.identity(key).is_none());
    let mut sync = DescriptionSync::default();
    let errors = sync.step(&mut game.world, &fresh);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(mesh_id(&game, body), mesh, "the base mesh, as before");
    assert_eq!(
        axcenity_anim::identity_key(&game.world, body),
        Some(key),
        "the same identity, the same key"
    );
    assert!(fresh.identity(key).is_some(), "now this run knows it");
    assert_eq!(fresh.derived_count(), 0, "and baked nothing");
    // Stepped again, nothing is applied twice.
    let before = game.world.structure_version();
    assert!(sync.step(&mut game.world, &fresh).is_empty());
    assert_eq!(game.world.structure_version(), before);
    // A changed kept description is applied at the next step.
    let kept = applied_instance(&game.world, character).unwrap();
    let bald = described(&[], &[]);
    game.world
        .set_property(kept, "Data", Value::String(bald.to_json()))
        .unwrap();
    assert!(sync.step(&mut game.world, &fresh).is_empty());
    assert_eq!(
        parts(&game, body),
        ["BoxerBriefs", "Brows", "Eyes", "Lashes", "Teeth", "Tongue"]
    );
    // One that can't be read is said once.
    game.world
        .set_property(kept, "Data", Value::String("{ not json".to_owned()))
        .unwrap();
    assert_eq!(sync.step(&mut game.world, &fresh).len(), 1);
    assert!(sync.step(&mut game.world, &fresh).is_empty());
}

/// R2a (ADR-0041): changing a parameter of an applied character changes
/// its weights and bones only. The MeshIds stay the base models', and
/// `Assets` bakes nothing.
#[test]
fn a_parameter_change_on_an_applied_character_changes_weights_only() {
    let mut game = game("description-weights");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let heavy = described(&[("fat", 1.0), ("frame", 1.0)], &OUTFIT);
    apply_description(&mut game.world, &game.assets, character, &heavy).unwrap();
    game.frames(5, MoveInput::default());
    let meshes = mesh_ids(&game);
    let bakes = game.assets.derived_count();
    let jacket = game.world.find_first_child(body, "CrudeMaleShirt").unwrap();
    assert_eq!(weight(&game, body, "Feminine_Fat_Up"), 1.0);
    assert_eq!(weight(&game, jacket, "Feminine_Fat_Up"), 1.0);

    let lighter = described(&[("fat", 0.4), ("frame", 1.0)], &OUTFIT);
    apply_description(&mut game.world, &game.assets, character, &lighter).unwrap();
    game.frames(3, MoveInput::default());
    assert!((weight(&game, body, "Feminine_Fat_Up") - 0.4).abs() < 1e-6);
    assert!((weight(&game, jacket, "Feminine_Fat_Up") - 0.4).abs() < 1e-6);
    assert_eq!(mesh_ids(&game), meshes, "no MeshId changed");
    assert_eq!(game.assets.derived_count(), bakes, "no model baked");
    assert_eq!(bakes, 0, "nothing baked at all");
    nothing_derived(&game);
    game.no_errors();
}

/// R2a: an item's own parameters (wave 1's `ResolvedPart::shapes`) are
/// live weights on the item's part, not a bake: changing one changes the
/// weight and nothing else.
#[test]
fn an_items_own_parameters_are_live_weights_on_its_part() {
    let mut game = game("description-item-parameters");
    // The shirt gets a parameter of its own, driving one of its shapes.
    let file = game
        .folder
        .join("assets/characters/human/wardrobe/crude_male_shirt/CrudeMaleShirt.item.json");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&axcenity_platform::fs::read_to_string(&file).unwrap()).unwrap();
    manifest["parameters"] = serde_json::json!([{
        "id": "looseness",
        "label": "Looseness",
        "range": [0.0, 1.0],
        "default": 0.0,
        "shapes": [{"shape": "Masculine_Muscle_Up"}]
    }]);
    axcenity_platform::fs::write(&file, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let worn = |value: f32| {
        let mut description = described(&[], &[SHIRT]);
        description.items[0]
            .parameters
            .insert("looseness".to_owned(), value);
        description
    };
    apply_description(&mut game.world, &game.assets, character, &worn(0.6)).unwrap();
    game.frames(3, MoveInput::default());
    let tee = game.world.find_first_child(body, "CrudeMaleShirt").unwrap();
    let meshes = mesh_ids(&game);
    assert!((weight(&game, tee, "Masculine_Muscle_Up") - 0.6).abs() < 1e-6);
    assert_eq!(
        weight(&game, body, "Masculine_Muscle_Up"),
        0.0,
        "the item's alone"
    );
    apply_description(&mut game.world, &game.assets, character, &worn(0.3)).unwrap();
    game.frames(3, MoveInput::default());
    assert!((weight(&game, tee, "Masculine_Muscle_Up") - 0.3).abs() < 1e-6);
    assert_eq!(mesh_ids(&game), meshes);
    assert_eq!(game.assets.derived_count(), 0);
    game.no_errors();
}

/// R2a: the bake stays as an explicit optimization. Baking an applied
/// character gives each of its MeshParts a derived model and stops the
/// live identity; it is drawn in the same place (0.2 mm); a kept
/// description applied again where the world is loaded keeps it baked;
/// applying a description makes it live again.
#[test]
fn an_explicit_bake_puts_every_corner_where_the_live_character_has_it() {
    let mut game = game("description-bake");
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    still(&mut game, body);
    let heavy = described(&[("build", 0.8), ("frame", 1.0)], &OUTFIT);
    apply_description(&mut game.world, &game.assets, character, &heavy).unwrap();
    game.frames(3, MoveInput::default());
    let mut owned = vec![body];
    owned.extend(
        game.world
            .get(body)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|child| game.world.get(*child).unwrap().class() == ClassName::MeshPart),
    );
    let live: Vec<Vec<Vec3>> = owned
        .iter()
        .map(|part| posed_corners(&game, *part))
        .collect();

    let baked =
        axcenity_gameplay::description::bake(&mut game.world, &game.assets, character).unwrap();
    assert_eq!(baked, owned.len(), "the body and every part");
    assert!(axcenity_gameplay::description::is_baked(
        &game.world,
        character
    ));
    for part in &owned {
        assert!(
            axcenity_assets::split_derived(&mesh_id(&game, *part))
                .1
                .is_some()
        );
        assert_eq!(axcenity_anim::identity_key(&game.world, *part), None);
    }
    game.frames(3, MoveInput::default());
    assert!(game.assets.derived_count() >= owned.len());
    for (part, live) in owned.iter().zip(&live) {
        let drawn = posed_corners(&game, *part);
        assert_eq!(drawn.len(), live.len());
        let worst = drawn
            .iter()
            .zip(live)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max);
        let name = game.world.get(*part).unwrap().name().to_owned();
        assert!(worst < 2e-4, "{name}: {worst} m from the live character");
    }

    // Loaded again elsewhere: the kept description is applied and baked.
    let baked_mesh = mesh_id(&game, body);
    let fresh = Assets::new(&game.folder);
    let mut sync = DescriptionSync::default();
    assert!(sync.step(&mut game.world, &fresh).is_empty());
    assert_eq!(
        mesh_id(&game, body),
        baked_mesh,
        "still baked, the same key"
    );

    // Applied again, it's live.
    apply_description(&mut game.world, &game.assets, character, &heavy).unwrap();
    assert!(
        mesh_id(&game, body).starts_with(&format!("{PARTS}#AxcenityHuman/Body")),
        "{}",
        mesh_id(&game, body)
    );
    assert!(axcenity_anim::identity_key(&game.world, body).is_some());
    nothing_derived(&game);
    game.no_errors();
}

/// ADR-0048: the human base's skins. Applying a description writes the
/// skin's file on the body (`Mat_Skin_colour_map`) and the body draws it in
/// place of the model file's own colour map; the skin follows the body
/// type and the age with nothing else of the description changed, and an
/// item's part never takes it.
#[test]
fn the_human_bases_skin_is_a_colour_map_on_the_body_that_follows_its_sliders() {
    let mut game = game("description-skins");
    let shipped = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters");
    axcenity_project::add_character_packages(&game.folder, &shipped).unwrap();
    let character = game.character();
    let attribute =
        axcenity_core::material_value_attribute("Skin", axcenity_core::MATERIAL_COLOUR_MAP);
    let human = |parameters: &[(&str, f32)]| {
        let mut description = Description::new("Ada", "axcenity/human");
        for (id, value) in parameters {
            description.parameters.insert((*id).to_owned(), *value);
        }
        description
    };
    // The skin file the body names, and the texture its Skin material draws.
    let skin = |game: &mut Game, parameters: &[(&str, f32)]| -> (String, u64) {
        apply_description(&mut game.world, &game.assets, character, &human(parameters)).unwrap();
        game.frames(3, MoveInput::default());
        let body = game.world.find_first_child(character, "Body").unwrap();
        let file = game
            .world
            .get(body)
            .unwrap()
            .attribute(&attribute)
            .and_then(Value::as_str)
            .expect("the body names its skin")
            .to_owned();
        // The base's own parts read the base's maps; an item never does.
        let worn = parts(game, body);
        assert!(
            worn.len() > 5,
            "the base's parts and the underwear: {worn:?}"
        );
        for name in &worn {
            let part = game.world.find_first_child(body, name).unwrap();
            let named = game
                .world
                .get(part)
                .unwrap()
                .attribute(&attribute)
                .is_some();
            let own = ["Eyes", "Teeth", "Tongue", "Brows", "Lashes"].contains(&name.as_str());
            assert_eq!(named, own, "{name}");
        }
        let mut terrain = axcenity_scene::TerrainCache::new();
        let camera = axcenity_render::Camera {
            position: Vec3::new(0.0, 6.0, 20.0),
            look_at: Vec3::new(0.0, 3.0, 0.0),
            fov_y_degrees: 70.0,
        };
        let list = axcenity_scene::build_draw_list_posed(
            &game.world,
            &game.assets,
            camera,
            game.animators.poses(),
            &mut terrain,
        );
        let id = axcenity_scene::item_id(body);
        let drawn: Vec<u64> = list
            .items
            .iter()
            .filter(|item| item.id == id)
            .filter_map(|item| item.material.base_color_texture.as_ref().map(|t| t.key()))
            .collect();
        assert_eq!(drawn.len(), 1, "the body has one textured material");
        let errors = game.assets.take_errors();
        assert!(errors.is_empty(), "{errors:?}");
        (file, drawn[0])
    };
    let folder = "assets/characters/human/skins";
    let (file, young_male) = skin(&mut game, &[]);
    assert_eq!(file, format!("{folder}/young_caucasian_male.jpg"));
    let (file, young_female) = skin(&mut game, &[("frame", 1.0)]);
    assert_eq!(file, format!("{folder}/young_caucasian_female.jpg"));
    let (file, old_female) = skin(&mut game, &[("frame", 1.0), ("age", 1.0)]);
    assert_eq!(file, format!("{folder}/old_caucasian_female.jpg"));
    let (file, dark) = skin(&mut game, &[("frame", 1.0), ("age", 1.0), ("skin", 0.0)]);
    assert_eq!(file, format!("{folder}/old_african_female.jpg"));
    let drawn: std::collections::BTreeSet<u64> =
        [young_male, young_female, old_female, dark].into();
    assert_eq!(drawn.len(), 4, "each skin is its own texture");
    // Back to the first: the same file, read once.
    assert_eq!(skin(&mut game, &[]).1, young_male);
}

/// Paul, 2026-12-23: "the ripples and clothing need to act reactively to
/// the characters movements", on all clothing. A worn top or bottom gets
/// a ClothSimulation (`Cloth`), so it folds and swings; shoes, hats and
/// hair don't. One the game has turned off stays off when the character
/// is dressed again.
/// Each garment says how far out it is worn (`WearingOrder`), so a top's
/// cloth is kept outside the trousers' (2026-12-29).
#[test]
fn a_characters_tops_and_bottoms_move_as_cloth() {
    let mut game = game("description-cloth");
    let character = game.character();
    apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[], &OUTFIT),
    )
    .unwrap();
    game.frames(3, MoveInput::default());
    let body = game.world.find_first_child(character, "Body").unwrap();
    let cloth_in = |game: &Game, name: &str| {
        let part = game.world.find_first_child(body, name).unwrap();
        game.world
            .get(part)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|&child| {
                game.world
                    .get(child)
                    .is_some_and(|child| child.class() == ClassName::ClothSimulation)
            })
            .collect::<Vec<_>>()
    };
    for garment in ["CrudeMaleShirt", "PantsWool"] {
        let cloth = cloth_in(&game, garment);
        assert_eq!(cloth.len(), 1, "{garment}");
        assert_eq!(game.world.get(cloth[0]).unwrap().name(), "Cloth");
    }
    for other in ["Shoes01", "Fedora"] {
        assert!(cloth_in(&game, other).is_empty(), "{other}");
    }
    // How far out each is worn, so the shirt's cloth is kept outside the
    // trousers' (`anim`'s `garment_layers`); the hat isn't a garment.
    let order = |name: &str| {
        let part = game.world.find_first_child(body, name).unwrap();
        game.world
            .get(part)
            .unwrap()
            .attribute(axcenity_anim::garment_layers::WEARING_ORDER)
            .and_then(Value::as_number)
    };
    assert_eq!(order("CrudeMaleShirt"), Some(13.0), "a top on layer 1");
    assert_eq!(order("PantsWool"), Some(12.0), "a bottom on layer 1");
    assert_eq!(order("Fedora"), None);
    let shirt = cloth_in(&game, "CrudeMaleShirt")[0];
    game.world
        .set_property(shirt, "Enabled", Value::Bool(false))
        .unwrap();
    apply_description(
        &mut game.world,
        &game.assets,
        character,
        &described(&[], &OUTFIT),
    )
    .unwrap();
    let again = cloth_in(&game, "CrudeMaleShirt");
    assert_eq!(again, [shirt], "the same one, still off");
    assert_eq!(
        game.world.get(shirt).unwrap().property("Enabled"),
        Some(&Value::Bool(false))
    );
    game.frames(3, MoveInput::default());
    game.no_errors();
}
