//! Pictures of the UI kit: one gallery of its components per theme, drawn
//! offscreen as the game draws its UI. Run by hand after changing the kit's
//! look:
//!
//! ```text
//! AXCENITY_SHOTS=/some/folder cargo test -p axcenity-player write_ui_kit_shots -- --ignored
//! ```
//!
//! Without `AXCENITY_SHOTS` they go to `target/ui-kit-shots`.

use axcenity_platform::fs;
use std::path::{Path, PathBuf};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, UDim2, Value, World};
use axcenity_render::Camera;
use axcenity_render::glam::Vec3;

const VIEW: (u32, u32) = (1280, 800);

/// Adds a `class` to `parent` with `classes`, at `x`, `y`, `w` × `h`
/// pixels, showing `text` (when it has Text).
fn add(
    world: &mut World,
    parent: InstanceId,
    class: ClassName,
    classes: &str,
    [x, y, w, h]: [f32; 4],
    text: &str,
) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    let mut set = |name: &str, value: Value| {
        if world.get(id).unwrap().property(name).is_some() {
            world.set_property(id, name, value).unwrap();
        }
    };
    set("Class", Value::String(classes.to_owned()));
    set("Position", Value::UDim2(UDim2::new(0.0, x, 0.0, y)));
    set("Size", Value::UDim2(UDim2::new(0.0, w, 0.0, h)));
    set("Text", Value::String(text.to_owned()));
    id
}

/// A page of components: what a game's menus would put together.
fn gallery(theme: &str) -> World {
    use ClassName::{Frame, ProgressBar, Slider, TextBox, TextButton, TextLabel, Toggle};
    let mut world = World::new();
    let workspace = world.workspace();
    let gui = world.create(ClassName::ScreenGui).unwrap();
    world.set_parent(gui, Some(workspace)).unwrap();
    world
        .set_property(gui, "Theme", Value::String(theme.to_owned()))
        .unwrap();
    let page = add(
        &mut world,
        gui,
        Frame,
        "surface-2",
        [0.0, 0.0, 1280.0, 800.0],
        "",
    );
    let w = &mut world;

    // Navbar.
    let nav = add(w, page, Frame, "navbar", [0.0, 0.0, 1280.0, 56.0], "");
    add(w, nav, TextLabel, "heading", [0.0, 0.0, 220.0, 36.0], theme);
    add(
        w,
        nav,
        TextButton,
        "btn ghost sm",
        [0.0, 0.0, 70.0, 32.0],
        "Play",
    );
    add(
        w,
        nav,
        TextButton,
        "btn ghost sm",
        [0.0, 0.0, 90.0, 32.0],
        "Settings",
    );
    add(
        w,
        nav,
        TextLabel,
        "badge success soft",
        [0.0, 0.0, 80.0, 22.0],
        "Online",
    );

    // Buttons in each tone, then each fill.
    let tones = [
        "primary",
        "secondary",
        "accent",
        "neutral",
        "info",
        "success",
        "warning",
        "danger",
    ];
    for (i, tone) in tones.iter().enumerate() {
        let x = 24.0 + i as f32 * 120.0;
        add(
            w,
            page,
            TextButton,
            &format!("btn {tone}"),
            [x, 80.0, 110.0, 38.0],
            tone,
        );
        add(
            w,
            page,
            TextButton,
            &format!("btn soft {tone}"),
            [x, 126.0, 110.0, 34.0],
            "Soft",
        );
        add(
            w,
            page,
            TextButton,
            &format!("btn outline {tone}"),
            [x, 168.0, 110.0, 34.0],
            "Outline",
        );
        add(
            w,
            page,
            TextLabel,
            &format!("badge {tone}"),
            [x + 20.0, 214.0, 70.0, 22.0],
            "badge",
        );
    }
    add(
        w,
        page,
        TextButton,
        "btn ghost",
        [990.0, 80.0, 120.0, 38.0],
        "Ghost",
    );
    add(
        w,
        page,
        TextButton,
        "btn link primary",
        [1120.0, 80.0, 120.0, 38.0],
        "Link",
    );
    add(
        w,
        page,
        TextButton,
        "btn primary pill lg glow",
        [990.0, 126.0, 250.0, 46.0],
        "Start game",
    );
    add(
        w,
        page,
        TextButton,
        "btn xs primary",
        [990.0, 184.0, 50.0, 22.0],
        "xs",
    );
    add(
        w,
        page,
        TextButton,
        "btn sm primary",
        [1046.0, 182.0, 60.0, 28.0],
        "sm",
    );
    add(
        w,
        page,
        TextButton,
        "btn primary circle",
        [1114.0, 178.0, 36.0, 36.0],
        "+",
    );
    let off = add(
        w,
        page,
        TextButton,
        "btn primary",
        [1158.0, 178.0, 90.0, 36.0],
        "Disabled",
    );
    w.set_property(off, "Interactable", Value::Bool(false))
        .unwrap();

    // Alerts.
    let alerts = [
        ("info", "New quest available"),
        ("success", "Progress saved"),
        ("warning", "Low health"),
        ("danger", "Connection lost"),
    ];
    for (i, (tone, text)) in alerts.iter().enumerate() {
        let class = if i == 3 {
            format!("alert solid {tone}")
        } else {
            format!("alert {tone}")
        };
        let alert = add(
            w,
            page,
            Frame,
            &class,
            [24.0 + i as f32 * 310.0, 252.0, 296.0, 48.0],
            "",
        );
        add(
            w,
            alert,
            TextLabel,
            "alert-icon",
            [0.0, 0.0, 16.0, 24.0],
            "!",
        );
        add(
            w,
            alert,
            TextLabel,
            "alert-text",
            [0.0, 0.0, 220.0, 24.0],
            text,
        );
    }

    // A card.
    let card = add(w, page, Frame, "card", [24.0, 320.0, 360.0, 200.0], "");
    add(
        w,
        card,
        TextLabel,
        "card-title",
        [0.0, 0.0, 300.0, 28.0],
        "Forest Outpost",
    );
    add(
        w,
        card,
        TextLabel,
        "card-text",
        [0.0, 0.0, 300.0, 40.0],
        "A quiet camp at the edge of the woods.",
    );
    let actions = add(w, card, Frame, "card-actions", [0.0, 0.0, 318.0, 40.0], "");
    add(
        w,
        actions,
        TextButton,
        "btn ghost",
        [0.0, 0.0, 90.0, 36.0],
        "Details",
    );
    add(
        w,
        actions,
        TextButton,
        "btn primary",
        [0.0, 0.0, 90.0, 36.0],
        "Travel",
    );

    // Tabs, a menu and a field.
    let tabs = add(w, page, Frame, "tabs", [404.0, 320.0, 360.0, 44.0], "");
    for (i, name) in ["Graphics", "Sound", "Controls"].iter().enumerate() {
        let class = if i == 0 { "tab active" } else { "tab" };
        add(w, tabs, TextButton, class, [0.0, 0.0, 110.0, 36.0], name);
    }
    let line = add(w, page, Frame, "tabs line", [404.0, 376.0, 360.0, 40.0], "");
    for (i, name) in ["Items", "Quests", "Map"].iter().enumerate() {
        let class = if i == 1 { "tab active" } else { "tab" };
        add(w, line, TextButton, class, [0.0, 0.0, 90.0, 38.0], name);
    }
    add(
        w,
        page,
        TextBox,
        "field",
        [404.0, 430.0, 360.0, 40.0],
        "Player name",
    );
    let invalid = add(
        w,
        page,
        TextBox,
        "field invalid",
        [404.0, 480.0, 360.0, 40.0],
        "",
    );
    w.set_property(invalid, "Placeholder", Value::String("Required".into()))
        .unwrap();

    let menu = add(w, page, Frame, "menu", [784.0, 320.0, 220.0, 200.0], "");
    add(
        w,
        menu,
        TextLabel,
        "menu-title",
        [0.0, 0.0, 200.0, 24.0],
        "Game",
    );
    add(
        w,
        menu,
        TextButton,
        "menu-item active",
        [0.0, 0.0, 206.0, 34.0],
        "Resume",
    );
    add(
        w,
        menu,
        TextButton,
        "menu-item",
        [0.0, 0.0, 206.0, 34.0],
        "Settings",
    );
    add(
        w,
        menu,
        TextButton,
        "menu-item",
        [0.0, 0.0, 206.0, 34.0],
        "Leave",
    );

    // Stats.
    let stat = add(w, page, Frame, "stat", [1024.0, 320.0, 232.0, 120.0], "");
    add(
        w,
        stat,
        TextLabel,
        "stat-title",
        [0.0, 0.0, 200.0, 22.0],
        "Coins",
    );
    add(
        w,
        stat,
        TextLabel,
        "stat-value",
        [0.0, 0.0, 200.0, 40.0],
        "12,480",
    );
    add(
        w,
        stat,
        TextLabel,
        "stat-desc",
        [0.0, 0.0, 200.0, 20.0],
        "+320 today",
    );
    add(w, page, TextLabel, "kbd", [1024.0, 452.0, 40.0, 30.0], "E");
    add(
        w,
        page,
        TextLabel,
        "muted",
        [1072.0, 452.0, 180.0, 30.0],
        "to interact",
    );
    add(
        w,
        page,
        TextLabel,
        "chat-bubble",
        [1024.0, 486.0, 140.0, 28.0],
        "gg!",
    );
    add(
        w,
        page,
        TextLabel,
        "chat-bubble mine",
        [1110.0, 516.0, 140.0, 28.0],
        "Ready?",
    );

    // Progress, switches and sliders.
    for (i, tone) in ["primary", "success", "warning", "danger"]
        .iter()
        .enumerate()
    {
        let y = 548.0 + i as f32 * 24.0;
        let bar = add(
            w,
            page,
            ProgressBar,
            &format!("progress {tone}"),
            [24.0, y, 360.0, 12.0],
            "",
        );
        w.set_property(bar, "Value", Value::Number(25.0 + i as f64 * 20.0))
            .unwrap();
    }
    for (i, (class, on)) in [
        ("switch", true),
        ("switch accent", false),
        ("checkbox", true),
        ("radio success", true),
    ]
    .iter()
    .enumerate()
    {
        let toggle = add(
            w,
            page,
            Toggle,
            class,
            [404.0 + i as f32 * 70.0, 548.0, 52.0, 28.0],
            "",
        );
        if class.starts_with("checkbox") || class.starts_with("radio") {
            w.set_property(toggle, "Style", Value::String("Checkbox".into()))
                .unwrap();
        }
        w.set_property(toggle, "Value", Value::Bool(*on)).unwrap();
    }
    add(w, page, Slider, "range", [404.0, 596.0, 260.0, 24.0], "");
    // Rings, a spinner and a loading bar (ProgressBar Shape and Indeterminate).
    for (i, (class, value)) in [
        ("progress primary", 72.0),
        ("progress success thick", 45.0),
        ("progress warning thin", 88.0),
        ("progress danger soft", 30.0),
    ]
    .iter()
    .enumerate()
    {
        let ring = add(
            w,
            page,
            ProgressBar,
            class,
            [404.0 + i as f32 * 68.0, 684.0, 56.0, 56.0],
            "",
        );
        w.set_property(ring, "Shape", Value::String("Ring".into()))
            .unwrap();
        w.set_property(ring, "Value", Value::Number(*value))
            .unwrap();
    }
    let spinner = add(
        w,
        page,
        ProgressBar,
        "progress accent bare",
        [676.0, 690.0, 44.0, 44.0],
        "",
    );
    w.set_property(spinner, "Shape", Value::String("Ring".into()))
        .unwrap();
    w.set_property(spinner, "Indeterminate", Value::Bool(true))
        .unwrap();
    add(
        w,
        page,
        TextLabel,
        "caption",
        [24.0, 720.0, 360.0, 26.0],
        "Loading world…",
    );
    let loading = add(
        w,
        page,
        ProgressBar,
        "progress info",
        [24.0, 750.0, 360.0, 8.0],
        "",
    );
    w.set_property(loading, "Indeterminate", Value::Bool(true))
        .unwrap();
    add(
        w,
        page,
        Slider,
        "range lg secondary",
        [404.0, 630.0, 260.0, 28.0],
        "",
    );

    // Steps.
    let steps = add(w, page, Frame, "steps", [784.0, 548.0, 470.0, 32.0], "");
    for (i, name) in ["Account", "Avatar", "Server", "Play"].iter().enumerate() {
        let state = match i {
            0 | 1 => " done",
            2 => " current",
            _ => "",
        };
        add(
            w,
            steps,
            TextLabel,
            &format!("step{state}"),
            [0.0, 0.0, 90.0, 28.0],
            name,
        );
        if i < 3 {
            let class = if i < 1 { "step-line done" } else { "step-line" };
            add(w, steps, Frame, class, [0.0, 0.0, 20.0, 4.0], "");
        }
    }

    // A modal fills its parent: here a corner of the page, not the screen.
    let corner = add(w, page, Frame, "", [784.0, 592.0, 470.0, 204.0], "");
    w.set_property(corner, "BackgroundTransparency", Value::Number(1.0))
        .unwrap();
    let modal = add(w, corner, Frame, "modal", [0.0, 0.0, 470.0, 204.0], "");
    let modal_box = add(w, modal, Frame, "modal-box", [0.0, 0.0, 400.0, 190.0], "");
    add(
        w,
        modal_box,
        TextLabel,
        "modal-title",
        [0.0, 0.0, 330.0, 32.0],
        "Leave the game?",
    );
    add(
        w,
        modal_box,
        TextLabel,
        "modal-text",
        [0.0, 0.0, 330.0, 26.0],
        "Unsaved progress will be lost.",
    );
    let actions = add(
        w,
        modal_box,
        Frame,
        "modal-actions",
        [0.0, 0.0, 330.0, 38.0],
        "",
    );
    add(
        w,
        actions,
        TextButton,
        "btn ghost",
        [0.0, 0.0, 90.0, 36.0],
        "Stay",
    );
    add(
        w,
        actions,
        TextButton,
        "btn danger",
        [0.0, 0.0, 90.0, 36.0],
        "Leave",
    );

    // Avatars.
    for (i, class) in [
        "avatar-text",
        "avatar-text ring",
        "avatar-text ring success",
    ]
    .iter()
    .enumerate()
    {
        add(
            w,
            page,
            TextLabel,
            class,
            [24.0 + i as f32 * 56.0, 660.0, 44.0, 44.0],
            ["AJ", "PK", "ZM"][i],
        );
    }
    add(
        w,
        page,
        TextLabel,
        "caption",
        [200.0, 672.0, 300.0, 20.0],
        "3 friends online",
    );
    world
}

#[test]
#[ignore = "draws the UI kit's pictures; run by hand after changing its look"]
fn write_ui_kit_shots() {
    use axcenity_render::TextureRenderer;
    let (device, queue) = super::tests::test_gpu().expect("a GPU to draw with");
    let out = std::env::var_os("AXCENITY_SHOTS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-kit-shots"),
        PathBuf::from,
    );
    fs::create_dir_all(&out).unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let camera = Camera {
        position: Vec3::new(0.0, 10.0, 10.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 70.0,
    };
    let mut renderer = TextureRenderer::new(&device, &queue, VIEW.0, VIEW.1);
    for theme in axcenity_ui::kit::THEMES {
        let world = gallery(theme.name);
        // The UI's clock, so the loading bar and spinner are caught mid-way.
        let mut interaction = axcenity_ui::UiInteraction::default();
        // Twice: text is laid out on the first frame.
        for _ in 0..2 {
            let (draw_list, _) = axcenity_scene::build_draw_list_with_ui_interaction(
                &world,
                &assets,
                camera,
                VIEW,
                &[],
                axcenity_scene::UiFrame {
                    interaction: &mut interaction,
                    input: axcenity_ui::UiInput::default(),
                    seconds: 0.5,
                    seen_from: None,
                },
                &axcenity_scene::Poses::new(),
                &mut axcenity_scene::TerrainCache::new(),
            );
            renderer.render(&draw_list).unwrap();
        }
        super::tests::write_png(
            &out.join(format!("{}.png", theme.name.to_lowercase())),
            &renderer.read_pixels(),
            VIEW,
        );
    }
}
