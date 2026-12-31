//! The Explorer's Insert menu offers only what goes inside the row
//! (`tree::FITS`). These check the rules against what inserting does: what
//! a row's menu offers really lands inside that row.

use axcenity_core::{ClassName, InstanceId, World};

use super::*;
use crate::tree::{FITS, Place, place_of};

/// Whether `id` is strictly inside `ancestor`.
fn inside(world: &World, id: InstanceId, ancestor: InstanceId) -> bool {
    let mut current = world.get(id).and_then(|instance| instance.parent());
    while let Some(parent) = current {
        if parent == ancestor {
            return true;
        }
        current = world.get(parent).and_then(|instance| instance.parent());
    }
    false
}

/// A row of `place`'s kind in `app`'s world, made with the editor's own
/// Insert where it can be.
fn row(app: &mut EditorApp, place: Place) -> Option<InstanceId> {
    let workspace = Some(app.world.workspace());
    let made = |app: &mut EditorApp, what, near| super::tests::inserted(app, what, near);
    Some(match place {
        Place::Workspace => app.world.workspace(),
        Place::Lighting => app.world.lighting(),
        Place::ReplicatedStorage => app.world.replicated_storage(),
        Place::ServerStorage => app.world.server_storage(),
        Place::ServerScripts => app.world.server_script_service(),
        Place::PlayerScripts => app.world.starter_player_scripts(),
        Place::PlayerSetup => app.world.starter_player(),
        Place::SoundService => app.world.sound_service(),
        Place::Teams => app.world.teams(),
        Place::Folder => made(app, Insertable::Folder, workspace),
        Place::Model => made(app, Insertable::Model, workspace),
        Place::Part => made(
            app,
            Insertable::Part(axcenity_core::PartType::Block),
            workspace,
        ),
        Place::MeshPart => {
            let id = app.world.create(ClassName::MeshPart).unwrap();
            app.world.set_parent(id, workspace).unwrap();
            id
        }
        Place::Attachment => {
            let part = made(
                app,
                Insertable::Part(axcenity_core::PartType::Block),
                workspace,
            );
            made(app, Insertable::Attachment, Some(part))
        }
        Place::Spline => made(app, Insertable::Spline, None),
        Place::GraphicsVolume => made(app, Insertable::GraphicsVolume, workspace),
        Place::SoundGroup => made(app, Insertable::SoundGroup, None),
        Place::Sound => made(app, Insertable::Sound, workspace),
        Place::Ui => {
            let gui = made(app, Insertable::ScreenGui, workspace);
            made(app, Insertable::Frame, Some(gui))
        }
        // Nothing is offered in these.
        Place::Other | Place::Unsaved => return None,
    })
}

#[test]
fn what_a_rows_insert_menu_offers_lands_inside_that_row() {
    let folder = super::tests::copy_of_example("touched", "insert-place-objects");
    let mut wrong = Vec::new();
    for fits in FITS {
        for &what in fits.objects.iter().flat_map(|list| list.iter()) {
            // A fresh world each time, so one insert can't change where
            // the next goes (a second controller makes a new character).
            // A Tree's recipe and model are project files.
            let mut app = if what == Insertable::Tree {
                EditorApp::new(Some(&folder))
            } else {
                EditorApp::new(None)
            };
            let Some(row) = row(&mut app, fits.place) else {
                continue;
            };
            assert_eq!(place_of(&app.world, row), fits.place);
            // A ferry goes only into a slip's berth or onto water
            // (`transit_ferry_bar.rs`): give it a slip.
            if what == Insertable::Ferry {
                let slip = app.world.create(ClassName::FerrySlip).unwrap();
                let workspace = app.world.workspace();
                app.world.set_parent(slip, Some(workspace)).unwrap();
            }
            // A right-click selects the row, then Insert ▸ acts on it.
            app.select_from_viewport(Some(row));
            app.act(Action::Insert {
                what,
                near: Some(row),
            });
            // New Sketch waits for a click on a face or the ground.
            if what == Insertable::Sketch {
                app.sketch_action(crate::viewport::sketch::SketchAction::Place {
                    origin: axcenity_render::glam::Vec3::ZERO,
                    turn: axcenity_render::glam::Quat::IDENTITY,
                    reach: 8.0,
                    host: None,
                });
            }
            // A Station waits for a click where it goes
            // (`station_place.rs`): away from any track, with its own.
            if what == Insertable::Station {
                let plan = app.station_plan(axcenity_render::glam::Vec3::ZERO);
                if let Some(placing) = app.transit.placing_station.as_mut() {
                    placing.plan = plan;
                }
                app.place_station();
            }
            let new = app.selected.filter(|&id| id != row);
            if !new.is_some_and(|id| inside(&app.world, id, row)) {
                let at = new
                    .and_then(|id| app.world.get(id))
                    .and_then(|instance| instance.parent())
                    .and_then(|parent| app.world.get(parent))
                    .map(|parent| parent.name().to_string());
                wrong.push(format!("{what:?} in {:?} went to {at:?}", fits.place));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_rows_scripts_land_inside_it_or_in_its_service() {
    let folder = super::tests::copy_of_example("touched", "insert-place-scripts");
    for fits in FITS {
        for &class in fits.scripts {
            let mut app = EditorApp::new(Some(&folder));
            let Some(row) = row(&mut app, fits.place) else {
                continue;
            };
            app.select_from_viewport(Some(row));
            app.act(Action::InsertScript(class));
            let script = app.selected.expect("a new script is selected");
            assert_eq!(app.world.get(script).unwrap().class(), class);
            assert!(
                inside(&app.world, script, row),
                "{class:?} in {:?} went elsewhere",
                fits.place
            );
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}
