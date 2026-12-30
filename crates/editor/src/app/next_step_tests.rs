//! The status bar's next step: a sentence for every tool and step, and the
//! one shown follows what the editor is doing.

use super::next_step::{Keys, Situation, sentence};
use super::tests::{copy_of_example, part};
use super::*;
use crate::gizmo::{Axis, Handle, Measure, Side, Tool};
use crate::terrain_studio::TerrainTool;
use crate::viewport::Dragged;
use crate::viewport::face_tool::FaceToolKind;
use crate::viewport::floor_plan::PlanTool;
use crate::viewport::guide_tool::GuideToolKind;
use crate::viewport::sketch::SketchTool;

fn keys() -> Keys {
    Keys {
        move_tool: "2".to_owned(),
        resize_tool: "3".to_owned(),
        rotate_tool: "4".to_owned(),
    }
}

/// Every situation the editor can be in.
fn every_situation() -> Vec<Situation> {
    use Situation as S;
    let measures = [
        Measure::Distance,
        Measure::Size,
        Measure::Scale,
        Measure::Angle,
    ];
    let mut all: Vec<Situation> = Vec::new();
    for measure in measures {
        all.push(S::TypingOverDrag(measure));
        all.push(S::JustDragged(measure));
    }
    for dragged in [
        Dragged::Handle(Handle::Move(Axis::X)),
        Dragged::Handle(Handle::Scale(Axis::Y, Side::Plus)),
        Dragged::Handle(Handle::ScaleUniform),
        Dragged::Handle(Handle::Rotate(Axis::Z)),
        Dragged::Body,
        Dragged::Pivot,
        Dragged::Ui,
    ] {
        all.push(S::Dragging(dragged));
    }
    for flag in [false, true] {
        all.push(S::CopyRun { typing: flag });
        all.push(S::Constraint {
            two: true,
            first_picked: flag,
        });
        all.push(S::Constraint {
            two: false,
            first_picked: flag,
        });
        all.push(S::Measure {
            started: flag,
            done: false,
        });
        all.push(S::Pull { typing: flag });
        all.push(S::FaceTool {
            kind: FaceToolKind::Offset,
            typing: flag,
        });
        all.push(S::FaceTool {
            kind: FaceToolKind::SweepAround,
            typing: flag,
        });
        all.push(S::Guide {
            kind: GuideToolKind::Line,
            typing: flag,
        });
        all.push(S::Guide {
            kind: GuideToolKind::Angle,
            typing: flag,
        });
        all.push(S::Road {
            started: flag,
            track: false,
        });
        all.push(S::Road {
            started: flag,
            track: true,
        });
        all.push(S::RoadEditing {
            point: flag,
            track: false,
        });
        all.push(S::RoadEditing {
            point: flag,
            track: true,
        });
        all.push(S::AddStops { bus: flag });
        all.push(S::PickSlip);
        for tool in SketchTool::ALL {
            all.push(S::Sketch {
                tool,
                drawing: flag,
            });
        }
        for tool in PlanTool::ALL {
            all.push(S::FloorPlan {
                tool,
                drawing: flag,
            });
        }
    }
    all.push(S::Measure {
        started: true,
        done: true,
    });
    all.extend([S::PhysicsDrop, S::SurfaceBrush, S::Scatter, S::PlaceSketch]);
    use TerrainTool as T;
    let terrain = [
        T::Raise,
        T::Smooth,
        T::Flatten,
        T::Sculpt,
        T::Stamp,
        T::Noise,
        T::Holes,
        T::Paint,
        T::Grass,
        T::Water,
        T::Auto,
        T::Generate,
        T::Erode,
        T::Masks,
    ];
    all.extend(terrain.into_iter().map(S::Terrain));
    for tool in Tool::ALL {
        for selected in [0, 2] {
            all.push(S::Tool { tool, selected });
        }
    }
    all
}

#[test]
fn every_tool_and_step_says_what_to_do_in_a_sentence() {
    for situation in every_situation() {
        let text = sentence(&situation, &keys());
        assert!(
            text.ends_with('.') && text.chars().next().is_some_and(char::is_uppercase),
            "{situation:?}: {text}"
        );
        // One line in the status bar, so it must stay short.
        assert!(text.len() <= 140, "{situation:?} is too long: {text}");
        assert!(!text.contains('{'), "{situation:?}: {text}");
    }
}

#[test]
fn the_select_tool_names_the_keys_for_the_handles() {
    let text = sentence(
        &Situation::Tool {
            tool: Tool::Select,
            selected: 1,
        },
        &keys(),
    );
    assert!(
        text.contains("press 2 to move, 3 to resize or 4 to turn"),
        "{text}"
    );
}

#[test]
fn the_next_step_follows_what_the_editor_is_doing() {
    super::tests::with_big_stack(|| {
        let folder = copy_of_example("touched", "next-step");
        let mut app = EditorApp::new(Some(&folder));
        app.selection.clear();
        app.selected = None;
        assert_eq!(
            app.situation(),
            Some(Situation::Tool {
                tool: Tool::Select,
                selected: 0
            })
        );
        let pad = part(&app, "Pad");
        app.selection = vec![pad];
        app.selected = Some(pad);
        app.tool = Tool::Rotate;
        assert_eq!(
            app.situation(),
            Some(Situation::Tool {
                tool: Tool::Rotate,
                selected: 1
            })
        );
        // A tool that takes the left button wins over the toolbar's.
        app.measure_tool = Some(Default::default());
        assert_eq!(
            app.situation(),
            Some(Situation::Measure {
                started: false,
                done: false
            })
        );
        app.measure_tool = None;
        app.pull_tool = Some(Default::default());
        app.viewport.pull.typed = "2".to_owned();
        assert_eq!(app.situation(), Some(Situation::Pull { typing: true }));
        app.pull_tool = None;
        // Turned off in Settings: nothing shown.
        let ctx = crate::theme::test_context();
        assert!(app.next_step(&ctx).is_some());
        app.appearance.next_step = false;
        assert!(app.next_step(&ctx).is_none());
        let _ = std::fs::remove_dir_all(&folder);
    });
}

/// Laying a railway, the words say track, not road (the transit walk
/// pictures showed "Enter finishes the road" and "Beside road").
#[test]
fn drawing_a_railway_says_track() {
    for started in [false, true] {
        let text = sentence(
            &Situation::Road {
                started,
                track: true,
            },
            &keys(),
        );
        assert!(text.contains("track") && !text.contains("road"), "{text}");
    }
    use crate::viewport::road_draw::Snapped;
    assert_eq!(Snapped::Parallel.label(true), "Beside track");
    assert_eq!(Snapped::Road.label(true), "On track");
    assert_eq!(Snapped::Parallel.label(false), "Beside road");
    super::tests::with_big_stack(|| {
        let folder = copy_of_example("touched", "next-step-track");
        let mut app = EditorApp::new(Some(&folder));
        app.toggle_road_tool(axcenity_procedural::PathPreset::DoubleTrack);
        assert_eq!(
            app.situation(),
            Some(Situation::Road {
                started: false,
                track: true
            })
        );
    });
}
