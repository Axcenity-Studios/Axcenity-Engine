//! The welcome page shows where the documents go once the Scene is closed
//! and nothing else is open, lists the tabs closed last, and goes when a
//! document opens.

use super::tests::{copy_of_example, drawn_texts};
use super::welcome::RecentTabs;
use super::*;

fn frame(app: &mut EditorApp, ctx: &egui::Context) -> Vec<String> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1440.0, 900.0),
        )),
        ..Default::default()
    };
    let output = crate::theme::run(ctx, input, |ui| app.frame(ui, None));
    drawn_texts(&output)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn closing_the_scene_shows_the_welcome_page_with_the_tabs_closed_last() {
    let folder = copy_of_example("touched", "welcome");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let path = "scripts/pad.server.lua".to_string();
    app.open_script(&path, None);
    frame(&mut app, &ctx);
    app.request_and_go_ahead(&ctx, Discard::CloseTab(path.clone()));
    assert_eq!(app.recent_tabs.of(&folder), std::slice::from_ref(&path));

    app.pending_close_scene = true;
    let mut texts = Vec::new();
    for _ in 0..3 {
        texts = frame(&mut app, &ctx);
    }
    assert!(app.layout.is_open(Pane::Welcome));
    assert!(
        texts.iter().any(|text| text.contains("Nothing is open")),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|text| text.contains("pad.server.lua")),
        "the closed tab is listed: {texts:?}"
    );
    assert!(texts.iter().any(|text| text == "Search"), "{texts:?}");

    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("welcome-page.png");
        // The snapshot has its own context, so the logo loads again in it.
        app.brand = None;
        crate::snapshot::snapshot(
            &path,
            egui::vec2(1440.0, 900.0),
            vec![Vec::new(); 3],
            |ui| app.frame(ui, None),
        );
    }

    // Opening the script again takes the page's place.
    app.open_script(&path, None);
    frame(&mut app, &ctx);
    assert!(!app.layout.is_open(Pane::Welcome));
    assert!(app.layout.is_open(Pane::Script(app.tabs.ids()[0])));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn recent_tabs_are_kept_per_project_newest_first_and_saved() {
    let mut recent = RecentTabs::default();
    let a = std::path::Path::new("projects/a");
    let b = std::path::Path::new("projects/b");
    recent.closed(a, "scripts/one.lua");
    recent.closed(a, "scripts/two.lua");
    recent.closed(a, "scripts/one.lua");
    recent.closed(b, "scripts/other.lua");
    assert_eq!(recent.of(a), ["scripts/one.lua", "scripts/two.lua"]);
    assert_eq!(recent.of(b), ["scripts/other.lua"]);
    for n in 0..20 {
        recent.closed(a, &format!("scripts/{n}.lua"));
    }
    assert_eq!(recent.of(a).len(), 8, "only the last few");
    assert_eq!(RecentTabs::from_text(&recent.to_text()), recent);
    assert_eq!(RecentTabs::from_text("not json"), RecentTabs::default());
}

/// The Create tab's group captions sit on one line, whatever their rows hold
/// (Snapping's two rows of fields used to push its caption lower).
#[test]
fn ribbon_captions_share_one_baseline() {
    let folder = copy_of_example("touched", "ribbon-captions");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1440.0, 900.0),
        )),
        ..Default::default()
    };
    let mut output = None;
    for _ in 0..4 {
        output = Some(crate::theme::run(&ctx, input(), |ui| app.frame(ui, None)));
    }
    // Where each text's line starts (a glyph box's middle moves with
    // descenders: Snapping's p and g).
    let texts: Vec<(String, egui::Pos2)> = output
        .unwrap()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some((text.galley.text().to_owned(), text.pos)),
            _ => None,
        })
        .collect();
    let caption = |name: &str| {
        texts
            .iter()
            // In the ribbon, not the Explorer's Game row below it.
            .filter(|(text, at)| text == name && at.y < 200.0)
            .map(|(_, at)| at.y)
            .fold(f32::MIN, f32::max)
    };
    let parts = caption("Parts");
    let architecture = caption("Architecture");
    assert!(
        (parts - architecture).abs() < 0.5,
        "Parts at {parts} but Architecture at {architecture}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Settings > Appearance > Ribbon: Centered puts the ribbon's groups in the
/// middle of the window, with as much room left of them as right of them;
/// Left starts them at the window's left edge.
#[test]
fn the_ribbon_centres_its_groups_when_asked() {
    let folder = copy_of_example("touched", "ribbon-centered");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    // Wide enough to leave room either side of Create, the widest tab.
    const WIDTH: f32 = 2800.0;
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(WIDTH, 900.0),
        )),
        ..Default::default()
    };
    // The left and right ends of the Create tab's groups, from the Block
    // button's label down to the group captions (Play, Run and Stop are
    // pinned in the tab row above).
    let mut ends = |place: theme::RibbonAlign| {
        app.appearance.ribbon = place;
        let mut output = None;
        for _ in 0..4 {
            output = Some(crate::theme::run(&ctx, input(), |ui| app.frame(ui, None)));
        }
        let texts: Vec<(String, egui::Rect)> = output
            .unwrap()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => {
                    Some((text.galley.text().to_owned(), text.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
        let at = |name: &str| {
            texts
                .iter()
                .filter(|(text, rect)| text == name && rect.top() < 200.0)
                .map(|(_, rect)| *rect)
                .next()
                .unwrap_or_else(|| panic!("{place:?}: no {name} in the ribbon"))
        };
        let (select, caption) = (at("Block"), at("Parts"));
        let band = select.top() - 1.0..=caption.bottom() + 1.0;
        texts
            .iter()
            .filter(|(_, rect)| band.contains(&rect.top()) && band.contains(&rect.bottom()))
            .fold((f32::MAX, f32::MIN), |(left, right), (_, rect)| {
                (left.min(rect.left()), right.max(rect.right()))
            })
    };
    let (left, _) = ends(theme::RibbonAlign::Left);
    assert!(left < 40.0, "Left: the groups start at {left}");
    let (left, right) = ends(theme::RibbonAlign::Centered);
    let room_after = WIDTH - right;
    assert!(left > 150.0, "Centered: the groups start at {left}");
    assert!(
        (left - room_after).abs() < 30.0,
        "Centered: {left} before the groups, {room_after} after"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// No group's caption says the same as a button in it (coordinator
/// 2026-12-29: World's "Terrain" caption sat right under the Terrain
/// button and did nothing when clicked, an easy wrong click). Every
/// built-in page, at 1920 wide so no group folds.
#[test]
fn no_ribbon_caption_repeats_a_button_above_it() {
    use crate::ribbon_tabs::ActiveTab;
    use crate::ribbon_tabs::modes::Mode;
    let folder = copy_of_example("touched", "ribbon-caption-repeats");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1920.0, 1080.0),
        )),
        ..Default::default()
    };
    let plain = |text: &str| -> String {
        text.chars()
            .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c) && *c != '▾')
            .collect::<String>()
            .trim()
            .to_lowercase()
    };
    let mut repeats = Vec::new();
    for mode in Mode::ALL {
        for &page in mode.pages() {
            app.ribbon_tabs.set_active(ActiveTab::BuiltIn(page));
            let mut output = None;
            for _ in 0..4 {
                output = Some(crate::theme::run(&ctx, input(), |ui| app.frame(ui, None)));
            }
            // The ribbon's texts, under the tab row and above the panels.
            let texts: Vec<(String, egui::Rect)> = output
                .unwrap()
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some((
                        plain(text.galley.text()),
                        text.galley.rect.translate(text.pos.to_vec2()),
                    )),
                    _ => None,
                })
                .filter(|(text, rect)| {
                    !text.is_empty() && rect.top() > 60.0 && rect.bottom() < 150.0
                })
                .collect();
            // Captions sit on the lowest line.
            let line = texts
                .iter()
                .map(|(_, r)| r.center().y)
                .fold(f32::MIN, f32::max);
            for (caption, under) in texts
                .iter()
                .filter(|(_, r)| (r.center().y - line).abs() < 2.0)
            {
                let above = texts.iter().any(|(text, r)| {
                    text == caption
                        && r.center().y < line - 6.0
                        && (r.center().x - under.center().x).abs() < 120.0
                });
                if above {
                    repeats.push(format!("{page:?}: {caption}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        repeats.is_empty(),
        "captions that repeat a button: {repeats:?}"
    );
}
