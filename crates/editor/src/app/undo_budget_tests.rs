//! The undo memory budget (`undo_budget.rs`, production readiness P3.1,
//! audit EA03-2).

use std::sync::Arc;

use axcenity_mesh_edit::{ModelDoc, PrimitiveSettings, PrimitiveShape};
use axcenity_render::glam::{Mat4, Vec3};

use super::tests::{copy_of_example, part};
use super::*;
use crate::history::BlobChange;
use crate::model_studio::StudioDoc;

const MB: usize = 1024 * 1024;

fn remove_copy(app: &EditorApp) {
    if let Some(project) = &app.project {
        let _ = std::fs::remove_dir_all(&project.folder);
    }
}

/// A world step that keeps `mb` megabytes, as importing a package does.
fn import(app: &mut EditorApp, n: usize, mb: usize) {
    let blob = BlobChange {
        path: format!("assets/imported/{n}.bin"),
        before: None,
        after: Some(Arc::new(vec![n as u8; mb * MB])),
    };
    app.history
        .record_blobs(&mut app.world, format!("Import {n}.bin"), vec![blob]);
}

#[test]
fn undo_memory_stays_under_its_cap_letting_go_of_the_oldest_steps_first() {
    let folder = copy_of_example("touched", "undo-budget");
    let mut app = EditorApp::new(Some(&folder));
    app.undo_memory_mb = 16;
    assert_eq!(app.undo_budget(), 16 * MB);
    // Forty 1 MB imports, the budget kept after each as frames do.
    for n in 0..40 {
        import(&mut app, n, 1);
        app.keep_undo_in_budget();
        assert!(
            app.undo_bytes() <= app.undo_budget(),
            "{} bytes",
            app.undo_bytes()
        );
    }
    let kept = app.history.undo_labels();
    assert!((14..=16).contains(&kept.len()), "{kept:?}");
    assert_eq!(kept[0], "Import 39.bin", "the newest stay");
    assert_eq!(
        *kept.last().unwrap(),
        format!("Import {}.bin", 40 - kept.len())
    );
    // Said once, not for every step let go.
    let said = |app: &EditorApp| {
        app.output
            .lines()
            .iter()
            .filter(|line| line.text.contains("Undo keeps at most 16 MB"))
            .count()
    };
    assert_eq!(said(&app), 1);
    // Undo still works on what's kept.
    app.undo();
    assert_eq!(app.history.undo_labels()[0], "Import 38.bin");
    remove_copy(&app);
}

#[test]
fn the_newest_step_stays_even_when_it_alone_is_over_the_cap() {
    let folder = copy_of_example("touched", "undo-budget-one");
    let mut app = EditorApp::new(Some(&folder));
    app.undo_memory_mb = 1;
    import(&mut app, 0, 2);
    assert_eq!(app.keep_undo_in_budget(), 0);
    assert_eq!(app.history.undo_labels(), vec!["Import 0.bin"]);
    remove_copy(&app);
}

#[test]
fn a_deleted_part_whose_step_is_let_go_is_destroyed() {
    let folder = copy_of_example("touched", "undo-budget-delete");
    let mut app = EditorApp::new(Some(&folder));
    let pad = part(&app, "Pad");
    app.select_from_viewport(Some(pad));
    app.delete_selected();
    assert!(
        app.world.get(pad).is_some(),
        "kept out of the tree for undo"
    );
    app.undo_memory_mb = 1;
    import(&mut app, 0, 2);
    app.keep_undo_in_budget();
    assert!(
        app.world.get(pad).is_none(),
        "its undo is gone, and so is it"
    );
    remove_copy(&app);
}

#[test]
fn model_studio_steps_count_too() {
    let folder = copy_of_example("touched", "undo-budget-studio");
    let mut app = EditorApp::new(Some(&folder));
    let settings = PrimitiveSettings {
        segments: 128,
        rings: 128,
        ..PrimitiveSettings::of(PrimitiveShape::UvSphere)
    };
    app.model_studio.open(StudioDoc::new(
        String::new(),
        ModelDoc::primitive(&settings),
        false,
    ));
    let doc = app.model_studio.doc.as_mut().unwrap();
    for step in 0..12 {
        assert!(doc.transform("Move", Mat4::from_translation(Vec3::X * step as f32)));
    }
    let one = app.model_studio.doc.as_ref().unwrap().undo_bytes() / 12;
    assert!(one > 0);
    // Room for about four of its steps.
    app.undo_memory_mb = 1;
    let budget = 4 * one + one / 2;
    while app.undo_budget() < budget {
        app.undo_memory_mb += 1;
    }
    app.undo_memory_mb -= 1;
    app.keep_undo_in_budget();
    assert!(app.undo_bytes() <= app.undo_budget());
    let doc = app.model_studio.doc.as_ref().unwrap();
    assert!(doc.undo_label().is_some(), "the newest step stays");
    assert!(doc.undo_bytes() < 12 * one, "older steps went");
    remove_copy(&app);
}
