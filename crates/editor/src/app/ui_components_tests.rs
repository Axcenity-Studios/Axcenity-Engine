//! The UI Designer's Components: clicking one puts it in the selected
//! frame, themes an unthemed ScreenGui in the same undo step, and the
//! theme picker switches the look.

use axcenity_core::UDim2;

use super::tests::copy_of_example;
use super::ui_designer_tests::{act, designer_frame, drop_in, widget_named};
use super::*;

const SIZE: egui::Vec2 = egui::vec2(1400.0, 900.0);

/// A new ScreenGui designed at 1280×720.
fn new_gui(app: &mut EditorApp) -> InstanceId {
    act(app, DesignerAction::NewScreenGui);
    let gui = app.selected.unwrap();
    act(
        app,
        DesignerAction::DesignSize {
            gui,
            width: 1280,
            height: 720,
        },
    );
    gui
}

fn theme_of(app: &EditorApp, id: InstanceId) -> String {
    app.world
        .get(id)
        .and_then(|instance| instance.property("Theme"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Clicks the designer's control named `label`.
fn click(app: &mut EditorApp, ctx: &egui::Context, clock: &mut f64, label: &str) {
    let output = designer_frame(app, ctx, clock, SIZE, Vec::new());
    let at = widget_named(&output, label, ctx.pixels_per_point())
        .unwrap_or_else(|| panic!("{label} is drawn"));
    for events in [
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        Vec::new(),
    ] {
        designer_frame(app, ctx, clock, SIZE, events);
    }
    app.history.seal();
}

#[test]
fn clicking_a_component_inserts_it_themed_in_one_undo_step() {
    let folder = copy_of_example("touched", "ui-components");
    let mut app = EditorApp::new(Some(&folder));
    let gui = new_gui(&mut app);
    assert_eq!(theme_of(&app, gui), "");
    let ctx = theme::test_context();
    let mut clock = 0.0;
    for _ in 0..3 {
        designer_frame(&mut app, &ctx, &mut clock, SIZE, Vec::new());
    }

    click(&mut app, &ctx, &mut clock, "Components");
    click(&mut app, &ctx, &mut clock, "Card component");
    let card = app.selected.expect("the card is selected");
    let instance = app.world.get(card).unwrap();
    assert_eq!(instance.name(), "Card");
    assert_eq!(instance.parent(), Some(gui));
    assert_eq!(
        instance.property("Class").and_then(Value::as_str),
        Some("card")
    );
    let actions = app.world.find_first_child(card, "Actions").unwrap();
    assert!(app.world.find_first_child(actions, "Primary").is_some());
    // Nothing was themed, so the ScreenGui took the first theme with it.
    assert_eq!(theme_of(&app, gui), "Axcenity");
    assert_eq!(app.history.undo_label(), Some("Insert Card"));
    app.undo();
    assert!(app.world.get(card).and_then(|i| i.parent()).is_none());
    assert_eq!(theme_of(&app, gui), "");
    app.redo();
    assert_eq!(app.world.get(card).and_then(|i| i.parent()), Some(gui));
    assert_eq!(theme_of(&app, gui), "Axcenity");

    // Another theme picked stays when the next component goes in.
    act(
        &mut app,
        DesignerAction::Edit(gui, Edit::Property("Theme", Value::String("Ember".into()))),
    );
    act(&mut app, DesignerAction::Select(Some(gui)));
    click(&mut app, &ctx, &mut clock, "Progress bar component");
    let bar = app.selected.unwrap();
    assert_eq!(app.world.get(bar).unwrap().class(), ClassName::ProgressBar);
    assert_eq!(theme_of(&app, gui), "Ember");
    assert_eq!(app.history.undo_label(), Some("Insert Progress bar"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_loading_bars_track_steps_code_goes_in_the_screen_guis_script() {
    let folder = copy_of_example("touched", "ui-components-code");
    let mut app = EditorApp::new(Some(&folder));
    let gui = new_gui(&mut app);
    let component = crate::ui_designer::components::Component::named("Loading bar").unwrap();
    act(
        &mut app,
        DesignerAction::InsertComponent {
            parent: gui,
            name: component.name.into(),
            clipboard: component.clipboard(Default::default(), [40.0, 40.0]),
            theme: None,
        },
    );
    let loading = app.selected.unwrap();
    let bar = app.world.find_first_child(loading, "Bar").unwrap();
    let path = crate::ui_designer::links::lua_path(&app.world, bar).unwrap();
    let (_, _, code, line) = crate::ui_designer::links::progress_snippets(&app.world, bar, &path)
        .into_iter()
        .next()
        .unwrap();
    act(
        &mut app,
        DesignerAction::AddCode {
            id: bar,
            what: "\"Track steps\" code".into(),
            code,
            line,
        },
    );
    let gui_name = app.world.get(gui).unwrap().name().to_owned();
    let made = format!("scripts/{gui_name}.client.lua");
    let source = std::fs::read_to_string(folder.join(&made)).unwrap();
    assert!(
        source.contains(&format!(
            "local loading = workspace.{gui_name}.Loading.Bar:Track({{\"Map\", \"Sounds\", \"Players\"}}, workspace.{gui_name}.Loading.Status)"
        )),
        "{source}"
    );
    let tab = app.tabs.get(&made).unwrap();
    let at = tab.go_to_line().unwrap();
    assert_eq!(
        tab.text.lines().nth(at - 1).map(str::trim),
        Some("task.wait(1)")
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Every component on one page, in a theme, drawn by the game's renderer
/// on the artboard beside the Components section.
#[test]
fn snapshot_of_every_component() {
    let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    let folder = copy_of_example("touched", "ui-components-snapshot");
    let mut app = EditorApp::new(Some(&folder));
    for theme in ["Axcenity", "Daylight", "Arcade"] {
        let gui = new_gui(&mut app);
        // Tall enough for all of them, on the theme's page colour.
        act(
            &mut app,
            DesignerAction::DesignSize {
                gui,
                width: 1280,
                height: 1000,
            },
        );
        act(
            &mut app,
            DesignerAction::Edit(gui, Edit::Property("Theme", Value::String(theme.into()))),
        );
        let page = drop_in(&mut app, Insertable::Frame, gui, [0.0, 0.0]);
        for (property, value) in [
            ("Class", Value::String("surface-2".into())),
            ("Size", Value::UDim2(UDim2::new(1.0, 0.0, 1.0, 0.0))),
            ("Position", Value::UDim2(UDim2::default())),
        ] {
            act(
                &mut app,
                DesignerAction::Edit(page, Edit::Property(property, value)),
            );
        }
        let (mut x, mut y, mut row) = (24.0_f32, 24.0_f32, 0.0_f32);
        for component in crate::ui_designer::components::COMPONENTS {
            if component.name == "Modal" {
                continue;
            }
            let clipboard = component.clipboard(Default::default(), [0.0, 0.0]);
            act(
                &mut app,
                DesignerAction::InsertComponent {
                    parent: gui,
                    name: component.name.into(),
                    clipboard,
                    theme: None,
                },
            );
            let id = app.selected.unwrap();
            let Some(Value::UDim2(size)) = app.world.get(id).unwrap().property("Size").cloned()
            else {
                continue;
            };
            let (w, h) = (size.x.offset, size.y.offset);
            if x + w > 1256.0 {
                x = 24.0;
                y += row + 20.0;
                row = 0.0;
            }
            let position = Value::UDim2(UDim2::new(0.0, x, 0.0, y));
            act(
                &mut app,
                DesignerAction::Edit(id, Edit::Property("Position", position)),
            );
            x += w + 20.0;
            row = row.max(h);
        }
        act(&mut app, DesignerAction::Select(Some(gui)));
        let designer = std::mem::take(&mut app.ui_designer);
        app.ui_designer.show_components();
        crate::snapshot::snapshot_rendered(
            &snapshots.join(format!("ui-components-{}.png", theme.to_lowercase())),
            SIZE,
            vec![Vec::new(); 3],
            |ui, render_state| {
                egui::CentralPanel::default()
                    .show(ui, |ui| app.ui_designer_pane(ui, Some(render_state)));
            },
        );
        app.ui_designer = designer;
    }
    let _ = std::fs::remove_dir_all(&folder);
}
