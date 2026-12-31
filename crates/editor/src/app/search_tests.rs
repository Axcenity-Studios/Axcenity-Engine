//! Universal search (Ctrl+K): what the index lists, that it follows
//! changes without listing everything again, and that each row opens the
//! right thing.

use std::time::Instant;

use crate::command_palette::{Category, Palette};

use super::search::SearchTarget;
use super::settings::{self, SettingsPage};
use super::tests::{copy_of_example, example};
use super::*;

/// One frame of the palette alone, 1200 by 800.
fn frame(app: &mut EditorApp, ctx: &egui::Context, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        events,
        ..Default::default()
    };
    let _ = crate::theme::run(ctx, input, |ui| {
        let ctx = &ui.ctx().clone();
        app.palette_frame(ctx)
    });
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    super::ui_designer_tests::key(key, modifiers)
}

/// The titles of `category`'s rows.
fn titles(app: &EditorApp, category: Category) -> Vec<String> {
    app.search
        .rows(category)
        .into_iter()
        .map(|(entry, _)| entry.title.clone())
        .collect()
}

/// The target of the first row of `category` titled `title`.
fn target(app: &EditorApp, category: Category, title: &str) -> SearchTarget {
    app.search
        .rows(category)
        .into_iter()
        .find(|(entry, _)| entry.title == title)
        .map(|(_, target)| target.clone())
        .unwrap_or_else(|| panic!("`{title}` is listed under {category:?}"))
}

/// The best row for `query`, as the palette ranks it.
fn best(app: &EditorApp, query: &str) -> (String, Category) {
    let entries = app.search.entries();
    let hits = crate::command_palette::rank(&entries, query, None, &[]);
    let (bucket, index) = hits.first().copied().expect("something matches");
    let entry = &entries[bucket][index];
    (entry.title.clone(), entry.category)
}

/// How many times the providers listed their rows, all together.
fn listings(app: &EditorApp) -> usize {
    app.search.listings.iter().sum()
}

#[test]
fn ctrl_k_searches_every_category_and_enter_opens_the_pick() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    assert!(app.palette.open);
    assert_eq!(app.palette.query, "", "everything, not only commands");
    // Every kind of row is there.
    for category in [
        Category::Command,
        Category::Tool,
        Category::Object,
        Category::Script,
        Category::Level,
        Category::Setting,
    ] {
        assert!(
            !app.search.rows(category).is_empty(),
            "{category:?} rows are listed"
        );
    }
    frame(&mut app, &ctx, vec![egui::Event::Text("Pad".into())]);
    frame(&mut app, &ctx, Vec::new());
    assert_eq!(best(&app, "Pad"), ("Pad".to_owned(), Category::Object));
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert!(!app.palette.open);
    let selected = app.selected.and_then(|id| app.world.get(id));
    assert_eq!(selected.map(|pad| pad.name()), Some("Pad"));
    assert!(app.layout.is_open(Pane::Explorer));
    // Ctrl+K again opens it; Escape closes it.
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    assert!(app.palette.open);
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.palette.open);
}

#[test]
fn tab_narrows_the_list_to_one_category() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    app.palette.toggle();
    frame(&mut app, &ctx, Vec::new());
    frame(&mut app, &ctx, vec![egui::Event::Text("pad".into())]);
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    let scope = app.palette.scope.expect("a category is picked");
    let entries = app.search.entries();
    let hits = crate::command_palette::rank(&entries, "pad", Some(scope), &[]);
    assert!(!hits.is_empty());
    assert!(
        hits.iter()
            .all(|&(bucket, index)| entries[bucket][index].category == scope)
    );
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    assert_eq!(app.palette.scope, None, "Shift+Tab goes back to All");
}

#[test]
fn typing_ranks_again_but_lists_nothing_again() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    let opened = listings(&app);
    for letter in ["P", "a", "d"] {
        frame(&mut app, &ctx, vec![egui::Event::Text(letter.into())]);
    }
    assert_eq!(app.palette.query, "Pad");
    assert_eq!(listings(&app), opened, "keystrokes list nothing again");
    // Closing and opening again lists only what has no stamp (commands,
    // levels): objects, scripts, assets and settings are as they were.
    app.palette.open = false;
    frame(&mut app, &ctx, Vec::new());
    let objects_before = app.search.rows(Category::Object).len();
    app.palette.toggle();
    frame(&mut app, &ctx, Vec::new());
    assert_eq!(app.search.rows(Category::Object).len(), objects_before);
    // Two command providers and Levels.
    assert_eq!(listings(&app), opened + 3);
}

#[test]
fn the_index_follows_creating_renaming_and_deleting_objects() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    app.refresh_search(&ctx, true);
    let listed = listings(&app);
    app.refresh_search(&ctx, false);
    assert_eq!(listings(&app), listed, "nothing changed, nothing listed");

    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Lantern").unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(part, Some(workspace)).unwrap();
    app.refresh_search(&ctx, false);
    assert!(titles(&app, Category::Object).contains(&"Lantern".to_owned()));
    assert_eq!(listings(&app), listed + 1, "only the objects again");
    assert_eq!(
        target(&app, Category::Object, "Lantern"),
        SearchTarget::Open(super::command_palette::OpenTarget::Instance(part))
    );

    app.world.set_name(part, "Torch").unwrap();
    app.refresh_search(&ctx, false);
    let objects = titles(&app, Category::Object);
    assert!(objects.contains(&"Torch".to_owned()));
    assert!(!objects.contains(&"Lantern".to_owned()));

    // Moving it changes where it says it is.
    let model = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(model, "Props").unwrap();
    app.world.set_parent(model, Some(workspace)).unwrap();
    app.world.set_parent(part, Some(model)).unwrap();
    app.refresh_search(&ctx, false);
    let row = app
        .search
        .rows(Category::Object)
        .into_iter()
        .find(|(entry, _)| entry.title == "Torch")
        .map(|(entry, _)| entry.detail.clone())
        .unwrap();
    assert!(row.ends_with("World.Props.Torch"), "{row}");

    app.world.destroy(part).unwrap();
    app.refresh_search(&ctx, false);
    assert!(!titles(&app, Category::Object).contains(&"Torch".to_owned()));
}

#[test]
fn play_searches_the_session_world_and_stop_goes_back() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    app.refresh_search(&ctx, true);
    let editing = titles(&app, Category::Object);
    app.play();
    app.refresh_search(&ctx, false);
    let playing = titles(&app, Category::Object);
    assert!(playing.contains(&"Pad".to_owned()));
    app.stop();
    app.refresh_search(&ctx, false);
    assert_eq!(titles(&app, Category::Object), editing);
}

#[test]
fn assets_show_up_and_go_as_files_come_and_go() {
    let folder = copy_of_example("touched", "search-assets");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    app.refresh_search(&ctx, true);
    assert!(!titles(&app, Category::Asset).contains(&"lantern.ogg".to_owned()));
    let sounds = folder.join("assets/sounds");
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::write(sounds.join("lantern.ogg"), b"not really a sound").unwrap();
    // The watcher's note, as a file change arrives.
    app.asset_browser.file_changed("assets/sounds/lantern.ogg");
    app.refresh_search(&ctx, false);
    assert!(titles(&app, Category::Asset).contains(&"lantern.ogg".to_owned()));
    // Its kind finds it too.
    let entries = app.search.entries();
    let hits = crate::command_palette::rank(&entries, "sound lantern", Some(Category::Asset), &[]);
    assert_eq!(hits.len(), 1);
    let listed = listings(&app);
    app.refresh_search(&ctx, false);
    assert_eq!(listings(&app), listed, "the scan found nothing new");

    std::fs::remove_file(sounds.join("lantern.ogg")).unwrap();
    app.asset_browser.refresh();
    app.refresh_search(&ctx, false);
    assert!(!titles(&app, Category::Asset).contains(&"lantern.ogg".to_owned()));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn synonyms_and_descriptions_find_commands_and_tools() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    app.refresh_search(&ctx, true);
    assert_eq!(best(&app, "> remove").0, "Delete");
    assert!(best(&app, "> export").0.starts_with("Build Game"));
    assert_eq!(best(&app, "> preferences").0, "Settings…");
    // A beginner's words for a game's pieces (the game jobs walk,
    // 2026-12-30).
    assert_eq!(best(&app, "> music").0, "Insert Sound");
    assert!(best(&app, "> share").0.starts_with("Build Game"));
    assert!(
        ["Insert Spline Follower", "Insert Mechanism"]
            .contains(&best(&app, "> moving platform").0.as_str())
    );
    assert_eq!(best(&app, "> lava").0, "Insert Damage Zone");
    assert_eq!(best(&app, "> title").0, "Insert Label");
    assert_eq!(best(&app, "> coin").0, "Insert Coin");
    assert_eq!(best(&app, "> pickup").0, "Insert Coin");
    assert_eq!(best(&app, "> score").0, "Insert Counter");
    assert!(best(&app, "> health").0.contains("Health"));
    // Tools are their own category, and say what they do.
    let (title, category) = best(&app, "> move tool");
    assert_eq!((title.as_str(), category), ("Move Tool", Category::Tool));
    let rows = app.search.rows(Category::Tool);
    let terrain = rows
        .iter()
        .find(|(entry, _)| entry.title == "Terrain Studio")
        .unwrap();
    assert!(!terrain.0.description.is_empty());
    // Every command says what it does.
    let silent: Vec<String> = app
        .search
        .rows(Category::Command)
        .into_iter()
        .chain(app.search.rows(Category::Tool))
        .filter(|(entry, _)| entry.description.is_empty())
        .map(|(entry, _)| entry.title.clone())
        .collect();
    assert!(silent.is_empty(), "no description: {silent:?}");
}

#[test]
fn every_searchable_setting_is_found_on_its_page() {
    let ctx = theme::test_context();
    // With a project open, so the Project page has its rows.
    let mut app = EditorApp::new(Some(&example("touched")));
    let mut clock = 0.0;
    for row in settings::SEARCHABLE {
        if row.page == SettingsPage::Engine {
            continue;
        }
        ctx.data_mut(|data| data.remove::<String>(egui::Id::new("settings found")));
        app.run_search_target(&ctx, SearchTarget::Setting(row.page, row.name));
        assert!(app.settings.open);
        assert_eq!(app.settings.page, row.page);
        for _ in 0..2 {
            clock += 0.1;
            let input = egui::RawInput {
                time: Some(clock),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| {
                let ctx = &ui.ctx().clone();
                egui::CentralPanel::default().show(ui, |_| {});
                app.settings_window(ctx);
            });
        }
        let picture = match row.name {
            "Frame rate limit" => Some("settings-found.png"),
            "Show the movement guide" => Some("settings-viewport.png"),
            "Input…" => Some("settings-project.png"),
            "Your name and color" => Some("settings-team-create.png"),
            _ => None,
        };
        if let Some(picture) = picture
            && let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS")
        {
            let mut asked = false;
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join(picture),
                egui::vec2(900.0, 640.0),
                vec![Vec::new(); 3],
                |ui| {
                    let ctx = &ui.ctx().clone();
                    if !std::mem::replace(&mut asked, true) {
                        settings::find_setting(ctx, row.name);
                    }
                    egui::CentralPanel::default().show(ui, |_| {});
                    app.settings_window(ctx);
                },
            );
        }
        let found = ctx.data(|data| data.get_temp::<String>(egui::Id::new("settings found")));
        assert_eq!(
            found.as_deref(),
            Some(row.name),
            "`{}` is drawn on {:?}",
            row.name,
            row.page
        );
    }
}

#[test]
fn a_property_row_shows_that_property_of_the_selection() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    app.refresh_search(&ctx, true);
    assert!(
        app.search.rows(Category::Property).is_empty(),
        "nothing selected, no properties"
    );
    let pad = app
        .world
        .find_first_child(app.world.workspace(), "Pad")
        .unwrap();
    app.select_from_viewport(Some(pad));
    app.refresh_search(&ctx, false);
    let transparency = target(&app, Category::Property, "Transparency");
    assert_eq!(
        transparency,
        SearchTarget::Property(pad, "Transparency".to_owned())
    );
    app.select_from_viewport(None);
    app.run_search_target(&ctx, transparency);
    assert_eq!(app.selected, Some(pad), "it selects the object again");
    assert!(app.layout.is_open(Pane::Properties));
    let filter = ctx.data(|data| data.get_temp::<String>(egui::Id::new("properties filter")));
    assert_eq!(filter.as_deref(), Some("Transparency"));
}

/// The palette over everything, drawn (with `AXCENITY_SNAPSHOTS`, as a
/// PNG): the chips, rows from several categories, and the line saying
/// what the highlighted one does.
#[test]
fn universal_search_draws_categories_and_what_the_pick_does() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let size = egui::vec2(1100.0, 700.0);
    app.palette.toggle();
    app.palette.query = "pad".to_owned();
    let mut draw = |ui: &mut egui::Ui| {
        let ctx = &ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |_| {});
        app.palette_frame(ctx);
    };
    let ctx = theme::test_context();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
    }
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let folder = std::path::PathBuf::from(snapshots);
        crate::snapshot::snapshot(
            &folder.join("universal-search.png"),
            size,
            vec![Vec::new(); 3],
            &mut draw,
        );
        app.palette.query = "> shadow".to_owned();
        crate::snapshot::snapshot(
            &folder.join("universal-search-commands.png"),
            size,
            vec![Vec::new(); 3],
            |ui| {
                let ctx = &ui.ctx().clone();
                egui::CentralPanel::default().show(ui, |_| {});
                app.palette_frame(ctx);
            },
        );
        app.palette.query = "shadow".to_owned();
        crate::snapshot::snapshot(
            &folder.join("universal-search-settings.png"),
            size,
            vec![Vec::new(); 3],
            |ui| {
                let ctx = &ui.ctx().clone();
                egui::CentralPanel::default().show(ui, |_| {});
                app.palette_frame(ctx);
            },
        );
    }
    assert!(app.palette.open);
}

/// Ranking and listing with 100 to 10,000 objects. Ignored: run it in
/// release for numbers,
/// `cargo test -p axcenity-editor --release --bins search_cost -- --ignored --nocapture`.
#[test]
#[ignore = "timing; run in release with --ignored --nocapture"]
fn search_cost_at_100_1000_and_10000_objects() {
    let ctx = theme::test_context();
    for count in [100, 1_000, 10_000] {
        let mut app = EditorApp::new(Some(&example("touched")));
        let workspace = app.world.workspace();
        let folder = app.world.create(ClassName::Folder).unwrap();
        app.world.set_parent(folder, Some(workspace)).unwrap();
        for index in 0..count {
            let part = app.world.create(ClassName::Part).unwrap();
            app.world.set_name(part, format!("Crate {index}")).unwrap();
            app.world.set_parent(part, Some(folder)).unwrap();
        }
        let start = Instant::now();
        app.refresh_search(&ctx, true);
        let list_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        app.refresh_search(&ctx, false);
        let check_ms = start.elapsed().as_secs_f64() * 1000.0;
        let entries = app.search.entries();
        let start = Instant::now();
        let mut palette = Palette::default();
        palette.toggle();
        palette.query.push_str("crate 99");
        let found = palette.ranked(&entries, 1).len();
        let rank_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let _ = palette.ranked(&entries, 1).len();
        let cached_ms = start.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{count:>6} objects: list {list_ms:.2} ms, unchanged check {check_ms:.3} ms, \
             rank \"crate 99\" {rank_ms:.2} ms ({found} rows), cached {cached_ms:.4} ms"
        );
    }
}

/// One whole-editor frame `size` big, with the header's search box.
fn editor_frame(
    app: &mut EditorApp,
    ctx: &egui::Context,
    clock: &mut f64,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) {
    *clock += 0.05;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        time: Some(*clock),
        ..Default::default()
    };
    let _ = crate::theme::run(ctx, input, |ui| app.frame(ui, None));
}

fn click_events(at: egui::Pos2) -> [Vec<egui::Event>; 3] {
    use super::ui_designer_tests::press;
    [
        vec![egui::Event::PointerMoved(at)],
        vec![press(at, true)],
        vec![press(at, false)],
    ]
}

const WIDE: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// The header's search box (like Visual Studio's): clicking it and typing
/// searches, the results drop down under it, and Enter runs the pick.
#[test]
fn the_header_search_box_drops_its_results_under_it_and_runs_the_pick() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    let mut clock = 0.0;
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    let rect = app
        .palette
        .header_rect(&ctx)
        .expect("the header has a search box");
    assert!(
        rect.bottom() <= crate::window_frame::HEIGHT,
        "it's in the header"
    );
    assert!(!app.palette.open);
    for events in click_events(rect.center()) {
        editor_frame(&mut app, &ctx, &mut clock, WIDE, events);
    }
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    assert!(app.palette.docked(), "it opens under the box");
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        Some(crate::command_palette::header_field_id()),
        "typing goes into the box"
    );
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        WIDE,
        vec![egui::Event::Text("New Ribbon Tab".into())],
    );
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    assert_eq!(app.palette.query, "New Ribbon Tab");
    let results = ctx
        .memory(|memory| memory.area_rect(egui::Id::new("command palette")))
        .expect("the results show");
    assert!(results.top() >= rect.bottom(), "under the box");
    assert!(
        (results.left() - rect.left()).abs() < 1.0,
        "lined up with it"
    );
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        WIDE,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert!(!app.palette.open);
    assert!(app.ribbon_tabs.is_editing(), "the command ran");
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(crate::command_palette::header_field_id()),
        "the box lets go of the keyboard"
    );
}

/// Ctrl+K puts the caret in the header's box, as Ctrl+Q does in Visual
/// Studio; picking an object selects it, and Escape closes the results.
#[test]
fn ctrl_k_focuses_the_header_box_and_an_object_can_be_picked() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    let mut clock = 0.0;
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        WIDE,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    assert!(app.palette.docked());
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        Some(crate::command_palette::header_field_id())
    );
    for text in ["P", "ad"] {
        editor_frame(
            &mut app,
            &ctx,
            &mut clock,
            WIDE,
            vec![egui::Event::Text(text.into())],
        );
    }
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        WIDE,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    let selected = app.selected.and_then(|id| app.world.get(id));
    assert_eq!(selected.map(|pad| pad.name()), Some("Pad"));
    // Ctrl+Shift+P opens the box on commands; Escape closes it.
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        WIDE,
        vec![key(
            egui::Key::P,
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        )],
    );
    assert!(app.palette.docked());
    assert!(app.palette.query.starts_with('>'));
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        WIDE,
        vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.palette.open);
    editor_frame(&mut app, &ctx, &mut clock, WIDE, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(crate::command_palette::header_field_id())
    );
}

/// A narrow window has a magnifying glass instead of the box, and the
/// start screen has none: search opens in the middle there.
#[test]
fn narrow_windows_and_the_start_screen_search_in_the_middle() {
    let ctx = theme::test_context();
    let mut clock = 0.0;
    let mut app = EditorApp::new(Some(&example("touched")));
    let narrow = egui::vec2(620.0, 600.0);
    editor_frame(&mut app, &ctx, &mut clock, narrow, Vec::new());
    editor_frame(&mut app, &ctx, &mut clock, narrow, Vec::new());
    assert_eq!(app.palette.header_rect(&ctx), None, "no room for the box");
    editor_frame(
        &mut app,
        &ctx,
        &mut clock,
        narrow,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    assert!(app.palette.open);
    assert!(!app.palette.docked(), "in the middle");

    let ctx = theme::test_context();
    let mut start = EditorApp::new(None);
    editor_frame(&mut start, &ctx, &mut clock, WIDE, Vec::new());
    editor_frame(&mut start, &ctx, &mut clock, WIDE, Vec::new());
    assert_eq!(
        start.palette.header_rect(&ctx),
        None,
        "not on the start screen"
    );
    editor_frame(
        &mut start,
        &ctx,
        &mut clock,
        WIDE,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    assert!(start.palette.open && !start.palette.docked());
}

/// With `AXCENITY_SNAPSHOTS` set: the header's search with its results
/// open, in both themes, and a narrow window's magnifying glass.
#[test]
fn the_header_search_draws_in_both_themes() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    for (name, appearance, size, query) in [
        (
            "header-search-dark",
            theme::Appearance::default(),
            egui::vec2(1280.0, 720.0),
            Some("pa"),
        ),
        (
            "header-search-light",
            theme::Appearance {
                theme: theme::ThemeChoice::Light,
                ..theme::Appearance::default()
            },
            egui::vec2(1280.0, 720.0),
            Some("pa"),
        ),
        (
            "header-search-closed-dark",
            theme::Appearance::default(),
            egui::vec2(1280.0, 300.0),
            None,
        ),
        (
            "header-search-narrow-light",
            theme::Appearance {
                theme: theme::ThemeChoice::Light,
                ..theme::Appearance::default()
            },
            egui::vec2(620.0, 300.0),
            None,
        ),
    ] {
        let mut app = EditorApp::new(Some(&example("touched")));
        let mut frame = 0;
        crate::snapshot::snapshot(
            &folder.join(format!("{name}.png")),
            size,
            vec![Vec::new(); 5],
            |ui| {
                let ctx = &ui.ctx().clone();
                theme::apply(ctx, &appearance);
                if let Some(query) = query {
                    if frame == 1 {
                        app.palette.toggle();
                    }
                    if frame == 2 {
                        app.palette.query = query.to_owned();
                    }
                }
                frame += 1;
                app.frame(ui, None);
            },
        );
        assert_eq!(app.palette.docked(), query.is_some(), "{name}");
    }
}

/// Typed in search, a floor plan tool or Roof opens its step in the pill
/// with the tool picked, a new plan first when none is edited (layout A,
/// 2026-12-29: the tools left the ribbon for the pill, so search is the
/// way in from anywhere).
#[test]
fn door_or_roof_in_search_opens_its_floor_plan_step_with_no_plan_yet() {
    use super::floor_plan_panel::{Step, shown_step};
    use crate::viewport::floor_plan::PlanTool;
    for (query, step, tool) in [
        ("door", Step::Openings, PlanTool::Door),
        ("roof", Step::Roof, PlanTool::Select),
    ] {
        // A copy: picking the tool inserts a plan, which adds its trim's
        // material to the project.
        let folder = super::tests::copy_of_example("part", "search-plan-step");
        let mut app = EditorApp::new(Some(&folder));
        let ctx = theme::test_context();
        assert!(app.floor_plan_editing().is_none(), "no plan yet");
        frame(
            &mut app,
            &ctx,
            vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
        );
        frame(&mut app, &ctx, vec![egui::Event::Text(query.into())]);
        frame(&mut app, &ctx, Vec::new());
        let (title, _) = best(&app, query);
        assert!(
            title.eq_ignore_ascii_case(query),
            "{query} finds {title} first"
        );
        frame(
            &mut app,
            &ctx,
            vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(
            app.floor_plan_editing().is_some(),
            "{query}: a plan to draw on"
        );
        assert_eq!(app.viewport.plan.tool, tool, "{query}");
        // The pill follows: drawn over a view, it shows the step.
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
        let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
            app.floor_plan_panel(ui.ctx(), view);
        });
        assert_eq!(shown_step(&ctx), step, "{query}");
        assert_eq!(app.viewport.plan.tool, tool, "{query}: still picked");
    }
}

/// The words a new person types for six first jobs find the tool for it
/// first (fresh-eyes check 2026-12-29: "evening", "sunset" and "time of
/// day" found nothing, "road" listed 43 crack decals before Road, "house"
/// a panel, "lighting" the light themes).
#[test]
fn first_jobs_in_plain_words_find_their_tool_first() {
    let mut app = EditorApp::new(Some(&example("part")));
    let ctx = theme::test_context();
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    frame(&mut app, &ctx, Vec::new());
    for (query, wanted) in [
        ("house", "Insert Floor Plan"),
        ("road", "Road"),
        ("street", "Street"),
        ("train line", "Train line"),
        ("landscape", "Show Terrain Panel"),
        ("hill", "Show Terrain Panel"),
        ("npc", "Insert Character"),
        ("evening", "Evening"),
        ("sunset", "Time of Day and Weather"),
        ("time of day", "Time of Day and Weather"),
        ("lighting", "Lighting"),
    ] {
        let entries = app.search.entries();
        let hits = crate::command_palette::rank(&entries, query, None, &[]);
        let top: Vec<&str> = hits
            .iter()
            .take(2)
            .map(|&(bucket, index)| entries[bucket][index].title.as_str())
            .collect();
        assert!(top.contains(&wanted), "{query}: {top:?}");
    }
}

/// Searching the time of day selects nothing and shows Properties, where
/// the scene's settings are; an environment preset applies.
#[test]
fn the_time_of_day_and_evening_run_from_search() {
    let folder = copy_of_example("cutscene", "time-of-day-search");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let lighting = app.world.lighting();
    app.select_from_viewport(Some(lighting));
    if app.layout.is_open(Pane::Properties) {
        app.layout.toggle(Pane::Properties);
    }
    app.run_command(&ctx, super::command_palette::Command::SceneSettings);
    assert_eq!(app.selected, None);
    assert!(app.layout.is_open(Pane::Properties));
    let before = app.history.undo_labels().len();
    app.run_command(
        &ctx,
        super::command_palette::Command::EnvironmentPreset("Evening"),
    );
    assert_eq!(app.history.undo_labels().len(), before + 1, "one undo step");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The first-game walk (2026-12-30): "coin" listed Insert Coin, then Insert
/// Counter, then ten Constraint Tool rows ("COnstraINt"). A word the query
/// only skips through comes after the rows that say it.
#[test]
fn coin_finds_the_coin_and_counter_before_scattered_letters() {
    let mut app = EditorApp::new(Some(&example("part")));
    let ctx = theme::test_context();
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    frame(&mut app, &ctx, Vec::new());
    let entries = app.search.entries();
    let hits = crate::command_palette::rank(&entries, "coin", None, &[]);
    let top: Vec<&str> = hits
        .iter()
        .map(|&(bucket, index)| entries[bucket][index].title.as_str())
        .collect();
    assert_eq!(top.first(), Some(&"Insert Coin"), "{top:?}");
    assert!(top.contains(&"Insert Counter"), "{top:?}");
    assert!(
        !top.iter().any(|title| title.starts_with("Constraint Tool")),
        "{top:?}"
    );
    // Letters in order still find what nothing says: "ckas", Check Assets.
    let hits = crate::command_palette::rank(&entries, "ckas", None, &[]);
    assert!(!hits.is_empty());
}
