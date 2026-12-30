//! Printing a floor plan (`plan_print.rs`): the sheet's scale, tags,
//! schedules and title block, imperial paper and scales, north, and the
//! sample house written as PDF and SVG.

use axcenity_core::units::LengthUnit;
use axcenity_core::{ClassName, Value};
use axcenity_editor_kit::lengths;
use axcenity_render::glam::Vec2;

use super::plan_drawing_tests::two_rooms;
use super::plan_elevations::Kind;
use super::plan_print::{
    IMPERIAL_SCALES, Job, METRIC_SCALES, PrintSettings, Scale, first_building, marks, scale_label,
};
use super::tests::copy_of_example;
use super::*;
use crate::sheets::{Item, Paper};
use axcenity_procedural::floor_plan::OpeningKind;
use axcenity_procedural::quantities::PlanQuantities;

fn texts(page: &crate::sheets::Page) -> Vec<String> {
    page.items
        .iter()
        .filter_map(|item| match item {
            Item::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect()
}

fn job(app: &EditorApp, settings: &PrintSettings, unit: LengthUnit) -> Job {
    let plan = first_building(&app.world).expect("a floor plan");
    Job::of(
        &app.world,
        &app.assets,
        plan,
        settings,
        unit,
        "2026-12-24".into(),
    )
    .expect("a building")
}

#[test]
fn two_rooms_print_on_one_a3_sheet_at_a_usual_scale_with_tags_and_schedules() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    let job = job(
        &app,
        &PrintSettings {
            drawn_by: "P. J.".into(),
            hide_elevations: true,
            hide_sections: true,
            ..PrintSettings::default()
        },
        LengthUnit::Metres,
    );
    assert_eq!(job.paper, Paper::A3);
    let printed = job.print();
    assert_eq!(printed.pages.len(), 1);
    assert!(METRIC_SCALES.contains(&printed.ratio), "{}", printed.ratio);
    assert!(printed.fits);
    let page = &printed.pages[0];
    assert_eq!(page.size, Vec2::new(420.0, 297.0));
    let (low, high) = page.extent().unwrap();
    assert!(
        low.min_element() >= 0.0 && high.x <= 420.0 && high.y <= 297.0,
        "{low} {high}"
    );

    let texts = texts(page);
    let has = |s: &str| texts.iter().any(|t| t == s);
    // The two doors differ (the front one has a transom): D1 and D2; the
    // window is W1.
    assert!(has("D1") && has("D2") && has("W1"), "{texts:?}");
    assert!(!has("D3"), "{texts:?}");
    assert!(has("DOOR AND WINDOW SCHEDULE") && has("ROOMS") && has("Total"));
    assert!(has(&format!("Scale 1:{}", printed.ratio)));
    assert!(has("P. J.") && has("2026-12-24") && has("A-101") && has("1 of 1"));
    assert!(has("N"), "north arrow");
    // Areas and dimensions in metres.
    assert!(texts.iter().any(|t| t.ends_with(" m²")), "{texts:?}");
    assert!(texts.iter().any(|t| t.ends_with(" m")), "{texts:?}");
    // Tags: a tag for each door and the window on the plan, and the
    // schedule's own D1, D2 and W1.
    assert_eq!(texts.iter().filter(|t| *t == "D1").count(), 2);
    assert_eq!(texts.iter().filter(|t| *t == "D2").count(), 2);
    assert_eq!(texts.iter().filter(|t| *t == "W1").count(), 2);
}

#[test]
fn hiding_dimensions_and_schedules_leaves_them_off() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    let settings = PrintSettings {
        hide_dimensions: true,
        hide_schedules: true,
        ..PrintSettings::default()
    };
    let printed = job(&app, &settings, LengthUnit::Metres).print();
    let texts = texts(&printed.pages[0]);
    assert!(
        !texts
            .iter()
            .any(|t| t == "DOOR AND WINDOW SCHEDULE" || t == "ROOMS")
    );
    // Without the dimensions' room round it, the plan can be bigger.
    let shown = job(&app, &PrintSettings::default(), LengthUnit::Metres).print();
    assert!(printed.ratio <= shown.ratio);
    // Only the scale bar's lengths are left.
    let turned = |page: &crate::sheets::Page| {
        page.items
            .iter()
            .filter(|item| matches!(item, Item::Text(t) if t.angle != 0.0))
            .count()
    };
    assert_eq!(turned(&printed.pages[0]), 0, "{texts:?}");
    assert!(
        turned(&shown.pages[0]) > 0,
        "the depth's dimension reads up the page"
    );
}

#[test]
fn feet_print_on_tabloid_at_inch_scales() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    let job = job(&app, &PrintSettings::default(), LengthUnit::FeetAndInches);
    assert_eq!(job.paper, Paper::Tabloid);
    let printed = job.print();
    assert!(IMPERIAL_SCALES.contains(&printed.ratio));
    let label = scale_label(printed.ratio, true);
    assert!(label.ends_with(" = 1'-0\""), "{label}");
    let texts = texts(&printed.pages[0]);
    assert!(texts.contains(&format!("Scale {label}")), "{texts:?}");
    assert!(texts.iter().any(|t| t.ends_with(" ft²")), "{texts:?}");
    assert_eq!(scale_label(48, true), "1/4\" = 1'-0\"");
    assert_eq!(scale_label(100, false), "1:100");
    // The engine's own units mean nothing on paper: metres instead.
    let units = super::plan_print::print_unit(LengthUnit::Units);
    assert_eq!(units, LengthUnit::Metres);
}

#[test]
fn a_scale_too_big_for_the_paper_says_it_does_not_fit() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    let settings = PrintSettings {
        paper: Some(Paper::A4),
        scale: Scale::Ratio(20),
        ..PrintSettings::default()
    };
    let printed = job(&app, &settings, LengthUnit::Metres).print();
    assert_eq!(printed.ratio, 20);
    assert!(!printed.fits);
}

#[test]
fn north_follows_lightings_north_offset() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    let up = job(&app, &PrintSettings::default(), LengthUnit::Metres).north;
    assert!(up.distance(Vec2::NEG_Y) < 1e-4, "{up}");
    let lighting = app.world.service(ClassName::Lighting).unwrap();
    app.world
        .set_property(lighting, "NorthOffset", Value::Number(90.0))
        .unwrap();
    let east = job(&app, &PrintSettings::default(), LengthUnit::Metres).north;
    assert!(east.distance(Vec2::X) < 1e-4, "{east}");
}

#[test]
fn alike_openings_share_a_mark_doors_first() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let openings = PlanQuantities::of(&app.world, plan).unwrap().openings;
    let marks = marks(&openings);
    let labels: Vec<&str> = marks.iter().map(|m| m.label.as_str()).collect();
    // The two doors differ: the front one has a transom.
    assert_eq!(labels, ["D1", "D2", "W1"]);
    assert_eq!(marks[0].kind, OpeningKind::Door);
    assert_eq!(marks[0].ids.len(), 1);
    assert!(!marks[0].kind_text.is_empty());
}

/// The sample house (two levels) as a PDF and an SVG a level. With
/// `AXCENITY_SNAPSHOTS` set, the files are kept there to look at.
#[test]
fn the_sample_house_prints_a_page_a_level_as_pdf_and_svg() {
    let folder = copy_of_example("floor-plans", "print-floor-plan");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let settings = PrintSettings {
        drawn_by: "Axcenity".into(),
        ..PrintSettings::default()
    };
    let job = lengths::showing(LengthUnit::Metres, || {
        job(&app, &settings, LengthUnit::Metres)
    });
    let names: Vec<&str> = job.levels.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Ground Floor", "Level 2"]);
    assert_eq!(job.title, "House", "the building's name");
    let printed = job.print();
    // Two plans, the four elevations two to a page, and both sections.
    assert_eq!(
        printed.names,
        [
            "Ground Floor",
            "Level 2",
            "Elevations 1",
            "Elevations 2",
            "Sections"
        ]
    );
    assert!(printed.fits);
    let titles: Vec<&str> = job.views.iter().map(|v| v.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "North Elevation",
            "East Elevation",
            "South Elevation",
            "West Elevation",
            "Section A-A",
            "Section B-B"
        ]
    );
    for view in &job.views {
        assert!(
            view.draws.len() > 50,
            "{}: {}",
            view.title,
            view.draws.len()
        );
        let section = view.title.starts_with("Section");
        assert_eq!(!view.cuts.is_empty(), section, "{}", view.title);
        assert_eq!(view.levels.len(), 2, "both floors marked");
    }
    // Each section is marked at both ends on both plans.
    for page in &printed.pages[..2] {
        let texts = texts(page);
        assert_eq!(texts.iter().filter(|t| *t == "A").count(), 2, "{texts:?}");
    }
    for page in &printed.pages[..2] {
        let texts = texts(page);
        for room in ["Living", "Kitchen", "Bedroom"] {
            if texts.iter().any(|t| t == "1 of 2") {
                assert!(texts.iter().any(|t| t == room), "{room}: {texts:?}");
            }
        }
        assert!(texts.iter().any(|t| t.starts_with('W')), "window tags");
    }

    // The drafting rules: no text under the smallest size.
    for (page, name) in printed.pages.iter().zip(&printed.names) {
        for item in &page.items {
            if let Item::Text(text) = item {
                assert!(
                    text.size >= crate::sheets::MIN_TEXT,
                    "{name}: {:?} at {}",
                    text.text,
                    text.size
                );
            }
        }
    }
    for view in job.views.iter().filter(|v| v.kind == Kind::Section) {
        assert!(!view.cut_areas.is_empty(), "{}: cut filled", view.title);
    }
    for view in &job.views {
        let top = view.top.as_ref().map(|(name, _)| name.as_str());
        assert_eq!(top, Some("Ridge"), "{}", view.title);
    }
    // Leaving a sheet out keeps the rest, numbered as in the set.
    let some = printed.without(&["Level 2".to_owned()]);
    assert_eq!(some.names.len(), 4);
    assert!(texts(&some.pages[1]).iter().any(|t| t == "A-103"));

    let out = std::env::var_os("AXCENITY_SNAPSHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| folder.join("printed"));
    std::fs::create_dir_all(&out).unwrap();
    let pdf = out.join("floor-plan-sheet.pdf");
    app.write_printout(&job, &printed, false, &pdf);
    let bytes = std::fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.7"));
    assert_eq!(
        String::from_utf8_lossy(&bytes)
            .matches("/Type /Page ")
            .count(),
        5
    );

    app.write_printout(&job, &printed, true, &out.join("floor-plan-sheet.svg"));
    for name in [
        "Ground Floor",
        "Level 2",
        "Elevations 1",
        "Elevations 2",
        "Sections",
    ] {
        let svg = out.join(format!("floor-plan-sheet - {name}.svg"));
        let text = std::fs::read_to_string(&svg).unwrap_or_else(|e| panic!("{svg:?}: {e}"));
        assert!(text.contains("<svg"), "{svg:?}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_print_window_shows_its_choices_and_a_picture_of_the_sheet() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    let ctx = crate::theme::test_context();
    let size = egui::vec2(900.0, 800.0);
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    app.open_print_window(&ctx);
    let mut output = crate::theme::run(&ctx, input(), |ui| app.print_window(ui.ctx()));
    for _ in 0..2 {
        output = crate::theme::run(&ctx, input(), |ui| app.print_window(ui.ctx()));
    }
    let shown: Vec<String> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    for text in ["Paper", "Scale", "Drawn by", "Dimensions", "Schedules"] {
        assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
    }
    assert!(shown.iter().any(|t| t.contains("Save PDF")), "{shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("Fit (1:")), "{shown:?}");
    assert!(shown.iter().any(|t| t == "A3"), "{shown:?}");
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("print-floor-plan-window.png");
        let mut opened = false;
        crate::snapshot::snapshot(&path, egui::vec2(420.0, 640.0), vec![Vec::new(); 3], |ui| {
            if !opened {
                app.open_print_window(ui.ctx());
                opened = true;
            }
            app.print_window(ui.ctx());
        });
    }
}

#[test]
fn elevations_are_named_by_the_compass_and_turn_with_north() {
    let mut app = EditorApp::new(None);
    two_rooms(&mut app);
    app.generate_frame();
    let views = |app: &EditorApp| job(app, &PrintSettings::default(), LengthUnit::Metres).views;
    let first = views(&app);
    let titles: Vec<&str> = first.iter().map(|v| v.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "North Elevation",
            "East Elevation",
            "South Elevation",
            "West Elevation",
            "Section A-A",
            "Section B-B"
        ]
    );
    // The plan is 30 units along x and 20 along z: its north face (-z)
    // is the long one.
    let width = |view: &super::plan_elevations::View| view.high.x - view.low.x;
    assert!(
        width(&first[0]) > 29.0 && width(&first[1]) < 22.0,
        "{} {}",
        width(&first[0]),
        width(&first[1])
    );
    // A-A runs along the longer side.
    assert!(width(&first[4]) > 29.0);
    let lighting = app.world.service(ClassName::Lighting).unwrap();
    app.world
        .set_property(lighting, "NorthOffset", Value::Number(90.0))
        .unwrap();
    let turned = views(&app);
    assert!(width(&turned[0]) < 22.0, "north is now the short +x face");
}

#[test]
fn datum_heights_read_the_same_on_every_sheet() {
    let metre = LengthUnit::Metres.in_units();
    // Two sections measure the ridge 2 mm apart: both say +9.70 m.
    assert_eq!(
        super::plan_print::datum_text(9.698 * metre, LengthUnit::Metres),
        "+9.70 m"
    );
    assert_eq!(
        super::plan_print::datum_text(9.696 * metre, LengthUnit::Metres),
        "+9.70 m"
    );
    assert_eq!(
        super::plan_print::datum_text(3.85 * metre, LengthUnit::Metres),
        "+3.85 m"
    );
    assert_eq!(
        super::plan_print::datum_text(0.001 * metre, LengthUnit::Metres),
        "±0"
    );
    assert_eq!(
        super::plan_print::datum_text(-2.4 * metre, LengthUnit::Metres),
        "-2.40 m"
    );
    assert_eq!(
        super::plan_print::datum_text(9.698 * metre, LengthUnit::Millimetres),
        super::plan_print::datum_text(9.696 * metre, LengthUnit::Millimetres)
    );
}
