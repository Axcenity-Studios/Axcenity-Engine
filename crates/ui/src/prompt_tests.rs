//! The ProximityPrompt's default UI (Phase 44).

use super::*;

fn css(source: &str) -> Vec<Stylesheet> {
    let (sheet, warnings) = parse_stylesheet("ui.css", source);
    assert!(warnings.is_empty(), "{warnings:?}");
    vec![sheet]
}

/// A prompt "Open · Door" on a part at the origin.
fn door(world: &mut World) -> InstanceId {
    let door = world.create(ClassName::Part).unwrap();
    world.set_parent(door, Some(world.workspace())).unwrap();
    let prompt = world.create(ClassName::ProximityPrompt).unwrap();
    world.set_parent(prompt, Some(door)).unwrap();
    for (name, text) in [("ActionText", "Open"), ("ObjectText", "Door")] {
        world
            .set_property(prompt, name, Value::String(text.to_owned()))
            .unwrap();
    }
    prompt
}

/// A camera 10 units back from the origin, looking at it.
fn camera() -> Camera {
    Camera {
        position: Vec3::new(0.0, 0.0, 10.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 70.0,
    }
}

fn view(prompt: InstanceId, progress: f32, key: &str) -> PromptView {
    PromptView {
        prompt,
        position: [0.0, 0.0, 0.0],
        progress,
        key: key.to_owned(),
    }
}

fn texts(items: &[UiDrawItem]) -> Vec<&UiText> {
    items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

fn rectangles(items: &[UiDrawItem]) -> Vec<&UiRectangle> {
    items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Rectangle(rectangle) => Some(rectangle),
            _ => None,
        })
        .collect()
}

#[test]
fn a_prompt_shows_its_key_and_action_text_dot_object_text_over_its_part() {
    let mut world = World::new();
    let prompt = door(&mut world);
    let items = prompt_items(&world, &[view(prompt, 0.0, "E")], &[], &camera(), 800, 600);
    let texts = texts(&items);
    let shown: Vec<&str> = texts.iter().map(|text| text.text.as_str()).collect();
    assert_eq!(shown, ["E", "Open · Door"]);
    // Centred on the middle of the view, where the part is.
    let background = rectangles(&items)[0];
    let middle = background.position[0] + background.size[0] * 0.5;
    assert!((middle - 400.0).abs() < 0.5, "{middle}");
    assert!(background.position[1] < 300.0 && background.position[1] + background.size[1] > 300.0);

    // With no ObjectText, ActionText alone; behind the camera, nothing.
    world
        .set_property(prompt, "ObjectText", Value::String(String::new()))
        .unwrap();
    assert_eq!(prompt_text(&world, prompt), "Open");
    let behind = PromptView {
        position: [0.0, 0.0, 20.0],
        ..view(prompt, 0.0, "E")
    };
    assert!(prompt_items(&world, &[behind], &[], &camera(), 800, 600).is_empty());
}

#[test]
fn css_styles_the_prompt_its_key_and_its_ring_which_fills_with_the_hold() {
    let mut world = World::new();
    let prompt = door(&mut world);
    let sheets = css(
        "InteractPrompt { background-color: #ff0000; color: #00ff00; }
         InteractPrompt::key { background-color: #0000ff; color: #ffff00; }
         InteractPrompt::ring { color: #ff00ff; background-color: #00ffff; width: 4px; }",
    );
    let colour = |items: &[UiDrawItem], rgb: [f32; 3]| {
        rectangles(items)
            .into_iter()
            .filter(|r| r.color[..3] == rgb)
            .count()
    };
    let half = prompt_items(
        &world,
        &[view(prompt, 0.5, "X")],
        &sheets,
        &camera(),
        800,
        600,
    );
    assert_eq!(colour(&half, [1.0, 0.0, 0.0]), 1, "the box");
    assert_eq!(colour(&half, [0.0, 0.0, 1.0]), 1, "the key cap");
    assert_eq!(colour(&half, [0.0, 1.0, 1.0]), 48, "the whole ring's track");
    assert_eq!(colour(&half, [1.0, 0.0, 1.0]), 24, "half the ring held");
    let ring = rectangles(&half)
        .into_iter()
        .find(|r| r.color[..3] == [1.0, 0.0, 1.0])
        .unwrap();
    assert_eq!(ring.size[1], 4.0);
    let texts = texts(&half);
    assert_eq!(texts[0].text, "X");
    assert_eq!(texts[0].color[..3], [1.0, 1.0, 0.0]);
    assert_eq!(texts[1].color[..3], [0.0, 1.0, 0.0]);

    let held = prompt_items(
        &world,
        &[view(prompt, 1.0, "X")],
        &sheets,
        &camera(),
        800,
        600,
    );
    assert_eq!(colour(&held, [1.0, 0.0, 1.0]), 48);
    let none = prompt_items(
        &world,
        &[view(prompt, 0.0, "X")],
        &sheets,
        &camera(),
        800,
        600,
    );
    assert_eq!(colour(&none, [1.0, 0.0, 1.0]), 0);
}

#[test]
fn prompts_go_beneath_the_game_ui_and_the_dialogue_box_over_it() {
    // A shop window the game opened beside a prompt covers the prompt
    // (Lumen Pier's shoot: the 3D label drew over the shop window), and the
    // engine's own HUD widgets still go over the game's Screens.
    let mut world = World::new();
    let prompt = door(&mut world);
    let window = UiDrawItem::Text(UiText {
        text: "Shop window".to_owned(),
        ..UiText::default()
    });
    let mut ui = vec![window];
    let dialogue = axcenity_core::dialogue::DialogueView {
        speaker: "Host".to_owned(),
        text: "Welcome to the pier".to_owned(),
        choices: Vec::new(),
        selected: 0,
    };
    let prompts = [view(prompt, 0.0, "E")];
    let overlays = |menu_open, cutscene| crate::OverlayView {
        inventory: None,
        abilities: &[],
        quests: &[],
        dialogue: Some(&dialogue),
        leaderboard: false,
        chat: None,
        prompts: &prompts,
        menu_open,
        cutscene,
        captions: &[],
        touch_covered: &[],
    };
    add_overlays(
        &mut ui,
        &world,
        &overlays(false, false),
        &[],
        &camera(),
        800,
        600,
    );
    let shown: Vec<&str> = texts(&ui).iter().map(|text| text.text.as_str()).collect();
    let at = |text: &str| shown.iter().position(|shown| *shown == text).unwrap();
    assert!(at("Open · Door") < at("Shop window"), "{shown:?}");
    assert!(at("Shop window") < at("Welcome to the pier"), "{shown:?}");

    // With the game menu open, nothing is added.
    let mut ui = Vec::new();
    add_overlays(
        &mut ui,
        &world,
        &overlays(true, false),
        &[],
        &camera(),
        800,
        600,
    );
    assert!(ui.is_empty());

    // In a cutscene (a Sequence that locks the player's input), only the
    // dialogue box: no prompt in the shot (Lumen Pier's Showcase shots).
    let mut ui = Vec::new();
    add_overlays(
        &mut ui,
        &world,
        &overlays(false, true),
        &[],
        &camera(),
        800,
        600,
    );
    let shown: Vec<&str> = texts(&ui).iter().map(|text| text.text.as_str()).collect();
    assert!(shown.contains(&"Welcome to the pier"), "{shown:?}");
    assert!(!shown.contains(&"Open · Door"), "{shown:?}");
}

/// Found filming Lumen Pier host and join in half-width windows
/// (2026-12-21): a 980-pixel dialogue box covered the HUD in a 1280-pixel
/// window. `width` and `max-width` take a % of the screen's width.
#[test]
fn the_dialogue_box_is_as_wide_as_its_width_but_no_wider_than_its_max_width() {
    let world = World::new();
    let view = axcenity_core::dialogue::DialogueView {
        speaker: "Host".to_owned(),
        text: "Welcome to the pier".to_owned(),
        choices: Vec::new(),
        selected: 0,
    };
    let wide = |sheets: &[Stylesheet], screen: u32| {
        rectangles(&dialogue_box_items(&world, &view, sheets, screen, 720))[0].size[0]
    };
    assert_eq!(wide(&[], 2560), 720.0, "the default");
    let sheets = css("DialogueBox { width: 980px; max-width: 60%; }");
    assert_eq!(wide(&sheets, 2560), 980.0);
    assert_eq!(wide(&sheets, 1280), 768.0);
    let sheets = css("DialogueBox { width: 50%; }");
    assert_eq!(wide(&sheets, 1000), 500.0);
}

/// A PromptStyle in the workspace with `properties`.
fn prompt_style(world: &mut World, properties: &[(&str, Value)]) -> InstanceId {
    let style = world.create(ClassName::PromptStyle).unwrap();
    world.set_parent(style, Some(world.workspace())).unwrap();
    for (name, value) in properties {
        world.set_property(style, name, value.clone()).unwrap();
    }
    style
}

fn placement(item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "PromptPlacement".to_owned(),
        item: item.to_owned(),
    })
}

/// The prompt's box: the first rectangle drawn.
fn box_of(items: &[UiDrawItem]) -> UiRectangle {
    *rectangles(items)[0]
}

#[test]
fn the_standard_prompt_is_small() {
    let mut world = World::new();
    let prompt = door(&mut world);
    let items = prompt_items(&world, &[view(prompt, 0.0, "E")], &[], &camera(), 800, 600);
    let background = box_of(&items);
    // "E  Close · Door" fits a box about 40 pixels tall and 140 wide.
    assert!(background.size[1] <= 40.0, "{:?}", background.size);
    assert!(background.size[0] <= 140.0, "{:?}", background.size);
    assert_eq!(texts(&items)[1].font_size, 13.0);
}

#[test]
fn the_games_prompt_style_sizes_and_colours_every_prompt_and_can_hide_the_object_text() {
    let mut world = World::new();
    let prompt = door(&mut world);
    let standard = box_of(&prompt_items(
        &world,
        &[view(prompt, 0.0, "E")],
        &[],
        &camera(),
        800,
        600,
    ));
    prompt_style(
        &mut world,
        &[
            ("Size", Value::Number(2.0)),
            ("BackgroundColor", Value::Color3(Color3::new(1.0, 0.0, 0.0))),
            ("BackgroundTransparency", Value::Number(0.0)),
            ("TextColor", Value::Color3(Color3::new(0.0, 1.0, 0.0))),
            ("KeyColor", Value::Color3(Color3::new(0.0, 0.0, 1.0))),
        ],
    );
    let items = prompt_items(&world, &[view(prompt, 0.0, "E")], &[], &camera(), 800, 600);
    let background = box_of(&items);
    assert!((background.size[1] - standard.size[1] * 2.0).abs() < 1.0);
    assert_eq!(background.color, [1.0, 0.0, 0.0, 1.0]);
    assert!(
        rectangles(&items)
            .iter()
            .any(|r| r.color[..3] == [0.0, 0.0, 1.0]),
        "the key cap"
    );
    let texts = texts(&items);
    assert_eq!(texts[1].text, "Open · Door");
    assert_eq!(texts[1].color[..3], [0.0, 1.0, 0.0]);
    assert_eq!(texts[1].font_size, 26.0);

    // A style that leaves the object's name out.
    let style = world.all_of(ClassName::PromptStyle).next().unwrap();
    world
        .set_property(style, "ShowObjectText", Value::Bool(false))
        .unwrap();
    assert_eq!(prompt_text(&world, prompt), "Open");
}

#[test]
fn a_prompts_own_style_wins_over_the_games_and_css_wins_over_both() {
    let mut world = World::new();
    let prompt = door(&mut world);
    prompt_style(&mut world, &[("Size", Value::Number(2.0))]);
    let own = prompt_style(&mut world, &[("Size", Value::Number(0.5))]);
    world
        .set_property(prompt, "PromptStyle", Value::Instance(Some(own)))
        .unwrap();
    let items = prompt_items(&world, &[view(prompt, 0.0, "E")], &[], &camera(), 800, 600);
    assert_eq!(texts(&items)[1].font_size, 6.5);

    let sheets = css("InteractPrompt { font-size: 20px; background-color: #00ff00; }");
    let items = prompt_items(
        &world,
        &[view(prompt, 0.0, "E")],
        &sheets,
        &camera(),
        800,
        600,
    );
    assert_eq!(texts(&items)[1].font_size, 20.0);
    assert_eq!(box_of(&items).color[..3], [0.0, 1.0, 0.0]);
}

#[test]
fn a_style_without_a_background_draws_the_key_and_text_alone() {
    let mut world = World::new();
    let prompt = door(&mut world);
    prompt_style(&mut world, &[("ShowBackground", Value::Bool(false))]);
    let items = prompt_items(&world, &[view(prompt, 0.0, "E")], &[], &camera(), 800, 600);
    // No box shows: the first rectangle is see-through, or the ring's.
    let first = box_of(&items);
    assert!(first.color[3] == 0.0 || first.size[1] < 10.0, "{first:?}");
    assert_eq!(texts(&items).len(), 2);
}

#[test]
fn prompts_placed_under_the_middle_of_the_screen_stack_downwards_and_offset_moves_them() {
    let mut world = World::new();
    let first = door(&mut world);
    let second = door(&mut world);
    let style = prompt_style(&mut world, &[("Placement", placement("BelowCenter"))]);
    // Behind the camera still shows: it's on the screen, not the part.
    let views = [
        PromptView {
            position: [0.0, 0.0, 20.0],
            ..view(first, 0.0, "E")
        },
        view(second, 0.0, "F"),
    ];
    let boxes = |world: &World| {
        let items = prompt_items(world, &views, &[], &camera(), 800, 600);
        let texts = texts(&items);
        // Each prompt's key, then its text.
        assert_eq!(texts.len(), 4);
        [texts[1].position, texts[3].position]
    };
    let [a, b] = boxes(&world);
    assert!(a[1] > 300.0 + 40.0 && a[1] < 300.0 + 70.0, "{a:?}");
    assert!(b[1] > a[1] + 30.0, "{a:?} {b:?}");

    world
        .set_property(
            style,
            "Offset",
            Value::Vector2(axcenity_core::Vector2::new(100.0, 20.0)),
        )
        .unwrap();
    let [moved, _] = boxes(&world);
    assert!((moved[0] - a[0] - 100.0).abs() < 0.5 && (moved[1] - a[1] - 20.0).abs() < 0.5);

    // At the bottom, the first is lowest and the next above it.
    world
        .set_property(style, "Placement", placement("Bottom"))
        .unwrap();
    world
        .set_property(
            style,
            "Offset",
            Value::Vector2(axcenity_core::Vector2::new(0.0, 0.0)),
        )
        .unwrap();
    let [low, high] = boxes(&world);
    assert!(
        low[1] > 400.0 && high[1] < low[1] - 30.0,
        "{low:?} {high:?}"
    );
}
