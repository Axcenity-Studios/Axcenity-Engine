//! Nothing moves when the pointer goes over a button: each tool window,
//! each Settings page and the editor's docked panels, at a narrow window
//! size. Before 2026-12-25 hovering Demolish in the Phases window made its
//! row wrap and unwrap under the pointer, so the window jumped up and down
//! (an idle frameless button was 2 points narrower than a hovered one,
//! `vendor/README.md`).

use super::tests::example;
use super::*;

/// Narrow: a laptop window, where rows that just fit are most likely.
const SIZE: egui::Vec2 = egui::vec2(1100.0, 760.0);

fn frame(
    app: &mut EditorApp,
    ctx: &egui::Context,
    clock: &mut f64,
    events: Vec<egui::Event>,
) -> Vec<Node> {
    *clock += 0.05;
    ctx.enable_accesskit();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
        events,
        time: Some(*clock),
        ..Default::default()
    };
    let output = crate::theme::run(ctx, input, |ui| app.frame(ui, None));
    nodes(&output)
}

/// A widget as the accessibility tree has it: its id, where it is, whether
/// it's a button-like thing that can be used, and its label.
struct Node {
    id: egui::accesskit::NodeId,
    rect: egui::Rect,
    pressable: bool,
    label: String,
}

fn nodes(output: &egui::FullOutput) -> Vec<Node> {
    use egui::accesskit::Role;
    let Some(update) = output.platform_output.accesskit_update.as_ref() else {
        return Vec::new();
    };
    update
        .nodes
        .iter()
        .filter_map(|(id, node)| {
            let bounds = node.bounds()?;
            let rect = egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            );
            let pressable = matches!(
                node.role(),
                Role::Button
                    | Role::CheckBox
                    | Role::RadioButton
                    | Role::Switch
                    | Role::Tab
                    | Role::ComboBox
                    | Role::Link
            ) && !node.is_disabled();
            Some(Node {
                id: *id,
                rect,
                pressable,
                label: node.label().unwrap_or("(unnamed)").to_owned(),
            })
        })
        .collect()
}

/// Whether every widget in both is where it was.
fn same_places(was: &[Node], now: &[Node]) -> bool {
    let now: std::collections::HashMap<_, _> =
        now.iter().map(|node| (node.id, node.rect)).collect();
    was.iter()
        .all(|node| now.get(&node.id).is_none_or(|rect| *rect == node.rect))
}

/// Hovers each button-like widget not in `skip` (those drawn before the
/// window opened, for a window) and says what else moved, if anything.
fn hover_each(
    app: &mut EditorApp,
    ctx: &egui::Context,
    clock: &mut f64,
    what: &str,
    skip: &std::collections::HashSet<egui::accesskit::NodeId>,
) -> Vec<String> {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    // Until everything stays put: a window grows to fit what it shows
    // over its first frames, and centres itself again as it does.
    let mut before = frame(app, ctx, clock, vec![egui::Event::PointerGone]);
    let mut settled = false;
    for _ in 0..30 {
        let next = frame(app, ctx, clock, Vec::new());
        settled = same_places(&before, &next);
        before = next;
        if settled {
            break;
        }
    }
    assert!(settled, "{what}: keeps moving with nothing touched");
    let buttons: Vec<(egui::accesskit::NodeId, egui::Rect, String)> = before
        .iter()
        .filter(|node| node.pressable && !skip.contains(&node.id))
        .filter(|node| screen.contains_rect(node.rect) && node.rect.area() > 4.0)
        .map(|node| (node.id, node.rect, node.label.clone()))
        .collect();
    assert!(!buttons.is_empty(), "{what}: no buttons found");
    let mut moved = Vec::new();
    for (id, rect, label) in buttons {
        let at = rect.center();
        frame(app, ctx, clock, vec![egui::Event::PointerMoved(at)]);
        let after: std::collections::HashMap<_, _> = frame(app, ctx, clock, Vec::new())
            .into_iter()
            .map(|node| (node.id, node.rect))
            .collect();
        for other in &before {
            let Some(now) = after.get(&other.id) else {
                continue;
            };
            let was = other.rect;
            let shift = (now.min - was.min)
                .length()
                .max((now.max - was.max).length());
            if shift > 0.5 {
                let whose = if other.id == id {
                    "itself".to_owned()
                } else {
                    format!("`{}`", other.label)
                };
                moved.push(format!(
                    "{what}: hovering `{label}` moved {whose} by {shift:.1} ({was:?} -> {now:?})"
                ));
                break;
            }
        }
        frame(app, ctx, clock, vec![egui::Event::PointerGone]);
        frame(app, ctx, clock, Vec::new());
    }
    moved
}

/// What to hover over: a name, and how to open its window (none for the
/// docked panels, whose buttons are all hovered).
type Scene = (String, Option<Box<dyn Fn(&mut EditorApp, &egui::Context)>>);

fn window(name: &str, open: impl Fn(&mut EditorApp, &egui::Context) + 'static) -> Scene {
    (name.to_owned(), Some(Box::new(open)))
}

#[test]
fn hovering_a_button_moves_nothing() {
    let mut scenes: Vec<Scene> = vec![
        ("the docked panels".to_owned(), None),
        window("Phases", |app, ctx| {
            let root = app.world.workspace();
            let block = app
                .world
                .find_first_descendant(root, "Block")
                .expect("Block");
            app.selection = vec![block];
            app.selected = Some(block);
            app.toggle_phases(ctx);
        }),
        window("Input", |app, _| app.input_settings.open = true),
        window("Collision Groups", |app, _| {
            app.collision_groups.open = true
        }),
        window("Version History", |app, _| app.version_history.open = true),
        window("Find in Scripts", |app, _| app.find.show_and_focus()),
        window("New Custom Material", |app, _| {
            app.custom_material = Some(Default::default());
        }),
        window("Animator Inspector", |app, _| {
            app.animator_inspector.open = true
        }),
    ];
    for &page in settings::SettingsPage::ALL {
        scenes.push(window(
            &format!("Settings > {}", page.label()),
            move |app, _| {
                app.settings.open = true;
                app.settings.page = page;
            },
        ));
    }
    let mut moved = Vec::new();
    for (what, open) in scenes {
        let mut app = EditorApp::new(Some(&example("part")));
        let ctx = theme::test_context();
        let mut clock = 0.0;
        let mut drawn = Vec::new();
        for _ in 0..3 {
            drawn = frame(&mut app, &ctx, &mut clock, Vec::new());
        }
        // A window's own buttons are those it adds; the docked panels'
        // are all of them.
        let skip = match open {
            Some(open) => {
                open(&mut app, &ctx);
                drawn.iter().map(|node| node.id).collect()
            }
            None => Default::default(),
        };
        moved.extend(hover_each(&mut app, &ctx, &mut clock, &what, &skip));
    }
    assert!(moved.is_empty(), "{}", moved.join("\n"));
}
