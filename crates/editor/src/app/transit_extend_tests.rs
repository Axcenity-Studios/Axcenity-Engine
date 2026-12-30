//! Making a railway longer rather than starting a second one (Paul,
//! 2026-12-29: "I want to extend the train track not make a new track"):
//! "Draw more track" in the Transit panel starts from the track's end and
//! grows that same track, whatever line speed it was laid for; the mouse
//! says so at an end; and two tracks drawn apart whose ends meet join into
//! one in one click, their stations kept.

use std::sync::Arc;

use axcenity_core::{FoliageInstance, FoliagePlant, FoliageSource, TerrainData};
use axcenity_procedural::{PathPreset, PathSettings, transit};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::viewport::road::RoadAction;
use crate::viewport::road_draw::Snapped;

const SAMPLES: usize = 129;

/// Flat ground 512 units across with a tree painted every four samples.
fn wooded_ground() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    let _ = app
        .world
        .set_property(terrain, "Position", Value::Vector3(Vector3::default()));
    let _ = app.world.set_property(
        terrain,
        "Size",
        Value::Vector3(Vector3::new(512.0, 100.0, 512.0)),
    );
    let mut data = TerrainData::flat(SAMPLES, SAMPLES, 0.2).unwrap();
    for z in (0..SAMPLES).step_by(4) {
        for x in (0..SAMPLES).step_by(4) {
            data.foliage_mut().push(FoliageInstance {
                source: FoliageSource::Plant(FoliagePlant::Grass),
                x: x as f32,
                z: z as f32,
                yaw: 0.0,
                scale: 1.0,
                collide: false,
                lean: 0.0,
                sink: 0.0,
                shadow: false,
            });
        }
    }
    app.world.set_terrain(terrain, Arc::new(data));
    let layer = app.world.create(ClassName::TerrainLayer).unwrap();
    app.world.set_name(layer, "Grass".to_owned()).unwrap();
    app.world.set_parent(layer, Some(terrain)).unwrap();
    app.history.seal();
    (app, terrain)
}

fn at(app: &EditorApp, terrain: InstanceId, x: f32) -> Vec3 {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    Vec3::new(x, placement.ground_y(data, x, 0.0).unwrap(), 0.0)
}

/// How many painted plants stand within 4 units of the line z = 0
/// between `from` and `to` (x).
fn plants_on(app: &EditorApp, terrain: InstanceId, from: f32, to: f32) -> usize {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    data.foliage()
        .iter()
        .map(|plant| placement.to_world_xz(data, Vec2::new(plant.x, plant.z)))
        .filter(|p| p.x > from && p.x < to && p.y.abs() < 4.0)
        .count()
}

fn railways(app: &EditorApp) -> Vec<InstanceId> {
    transit::railways(&app.world)
        .into_iter()
        .map(|(id, ..)| id)
        .collect()
}

fn spline_points(app: &EditorApp, path: InstanceId) -> Vec<Vec3> {
    let spline = app.world.get(path).unwrap().parent().unwrap();
    crate::splines::points(&app.world, spline)
        .into_iter()
        .map(|id| {
            let at = app
                .world
                .get(id)
                .unwrap()
                .property("Position")
                .and_then(Value::as_vector3)
                .unwrap();
            Vec3::new(at.x, at.y, at.z)
        })
        .collect()
}

fn stations(app: &EditorApp) -> Vec<InstanceId> {
    app.world
        .all_below(app.world.workspace(), |c| c == ClassName::Station)
}

fn railway_of(app: &EditorApp, station: InstanceId) -> Option<InstanceId> {
    match app.world.get(station)?.property("Railway") {
        Some(Value::Instance(railway)) => *railway,
        _ => None,
    }
}

/// Where the buffer stops of `path` stand (x), from its made Buffers part.
fn buffer_xs(app: &EditorApp, path: InstanceId) -> Vec<f32> {
    app.world
        .all_below(path, |c| c == ClassName::MeshPart)
        .into_iter()
        .filter(|&id| app.world.get(id).is_some_and(|p| p.name() == "Buffers"))
        .filter_map(|id| {
            let p = app.world.get(id)?.property("Position")?.as_vector3()?;
            Some(p.x)
        })
        .collect()
}

/// A Metro line's first stretch of track drawn in the Transit panel, laid
/// for the line's speed (not the Double track kind's 120 km/h), and a
/// station on it, as Paul had.
fn panel_track(app: &mut EditorApp, terrain: InstanceId) -> InstanceId {
    app.insert_transit_line(transit::Mode::Metro);
    app.start_drawing_track();
    app.transit.in_properties = true;
    let (a, b) = (at(app, terrain, -230.0), at(app, terrain, 20.0));
    app.road_action(RoadAction::Lay(vec![a, b]));
    app.road_action(RoadAction::Finish(vec![a, b]));
    app.history.seal();
    app.follow_transit_steps();
    let rails = railways(app);
    assert_eq!(rails.len(), 1);
    rails[0]
}

#[test]
fn draw_more_track_starts_at_the_tracks_end_and_makes_the_same_track_longer() {
    let (mut app, terrain) = wooded_ground();
    let track = panel_track(&mut app, terrain);
    let settings = |app: &EditorApp| PathSettings::of(app.world.get(track).unwrap()).unwrap();
    let speed = settings(&app).line_speed;
    assert_ne!(
        Some(speed.round() as i64),
        PathPreset::DoubleTrack
            .properties()
            .iter()
            .find(|(n, _)| *n == "LineSpeed")
            .and_then(|(_, v)| v.as_number())
            .map(|v| v.round() as i64),
        "laid for the line's speed, as Paul's was"
    );
    let station =
        axcenity_procedural::rail::station::station_at(&mut app.world, track, 80.0, "Station 1");
    app.generate_frame();
    app.history.seal();
    let buffers_before = buffer_xs(&app, track);
    assert!(
        buffers_before.iter().any(|&x| x > 0.0),
        "buffer stops at its end: {buffers_before:?}"
    );
    assert!(
        plants_on(&app, terrain, 40.0, 220.0) > 0,
        "trees ahead of the end"
    );

    // "Draw more track": the tool starts at the end.
    app.transit.adding = false;
    app.start_drawing_track();
    let end = at(&app, terrain, 20.0);
    let start = app.viewport.road_tool.points.clone();
    assert_eq!(start.len(), 1, "{start:?}");
    assert!(
        Vec2::new(start[0].x - end.x, start[0].z - end.z).length() < 0.05,
        "{start:?}"
    );
    // The mouse says what a click there does.
    app.road_lines.refresh(&app.world, app.laying_road);
    app.road_lines
        .refresh_carry_on(&app.world, app.road_tool.unwrap(), app.laying_road);
    let drawing = app.road_draw.drawing(&app.road_options, &app.road_lines);
    assert_eq!(
        drawing.snap_words(Snapped::End, Some(end)),
        "Click to extend this track"
    );
    assert_eq!(drawing.snap_words(Snapped::Point, Some(end)), "Point");

    // One leg on from there.
    let further = at(&app, terrain, 230.0);
    app.road_action(RoadAction::Lay(vec![start[0], further]));
    app.road_action(RoadAction::Finish(vec![start[0], further]));
    app.history.seal();
    assert_eq!(railways(&app), vec![track], "one track, not a second");
    assert_eq!(spline_points(&app, track).len(), 3);
    assert_eq!(app.history.undo_label(), Some("Extend Double Track"));
    assert_eq!(settings(&app).line_speed, speed, "its settings kept");
    assert_eq!(stations(&app), vec![station]);
    assert_eq!(railway_of(&app, station), Some(track));
    let buffers = buffer_xs(&app, track);
    assert!(
        buffers.iter().all(|&x| !(0.0..40.0).contains(&x)),
        "no buffer stops where it used to end: {buffers:?}"
    );
    assert!(
        buffers.iter().any(|&x| x > 200.0),
        "buffer stops at its new end: {buffers:?}"
    );
    assert_eq!(
        plants_on(&app, terrain, 40.0, 220.0),
        0,
        "the trees on the new part cleared"
    );

    // Undo takes the leg back, one step.
    app.undo();
    app.generate_frame();
    assert_eq!(spline_points(&app, track).len(), 2);
    assert_eq!(railways(&app), vec![track]);
    let buffers = buffer_xs(&app, track);
    assert!(
        buffers.iter().any(|&x| (0.0..40.0).contains(&x)),
        "buffer stops back at the old end: {buffers:?}"
    );
    assert!(buffers.iter().all(|&x| x < 40.0), "{buffers:?}");
    assert!(plants_on(&app, terrain, 40.0, 220.0) > 0, "the trees back");
}

#[test]
fn tracks_that_meet_end_to_end_join_into_one_track_in_one_click() {
    let (mut app, terrain) = wooded_ground();
    let first = panel_track(&mut app, terrain);
    // A second track drawn apart, from the first one's end (as Paul's
    // second track was), with the Double track kind's own settings.
    let (a, b) = (at(&app, terrain, 20.0), at(&app, terrain, 230.0));
    let second = app.draw_road(PathPreset::DoubleTrack, &[a, b]).unwrap();
    app.history.seal();
    assert_eq!(railways(&app).len(), 2);
    let station =
        axcenity_procedural::rail::station::station_at(&mut app.world, second, 80.0, "Station 2");
    app.generate_frame();
    app.history.seal();

    let meeting = app.meeting_tracks();
    assert_eq!(meeting.len(), 1, "{meeting:?}");
    let (path, other, here, theirs) = meeting[0];
    assert_eq!((path, other), (first, second));
    let join = super::roads::track_join_for(&app.world, path).expect("an offer to join");
    assert_eq!((join.other, join.at, join.theirs), (other, here, theirs));
    assert!(app.join_track_pair(join));
    app.history.seal();
    assert_eq!(railways(&app), vec![first], "one track");
    assert_eq!(spline_points(&app, first).len(), 3);
    assert_eq!(app.history.undo_label(), Some("Join tracks"));
    assert_eq!(railway_of(&app, station), Some(first), "its station kept");
    assert!(app.meeting_tracks().is_empty());
    let buffers = buffer_xs(&app, first);
    assert!(
        buffers.iter().all(|&x| !(0.0..40.0).contains(&x)),
        "no buffer stops where they met: {buffers:?}"
    );

    app.undo();
    app.generate_frame();
    assert_eq!(railways(&app).len(), 2, "one undo step puts both back");
    assert_eq!(
        railway_of(&app, station),
        Some(second),
        "its station on its own track"
    );
    let buffers: Vec<f32> = railways(&app)
        .into_iter()
        .flat_map(|r| buffer_xs(&app, r))
        .collect();
    assert!(
        buffers
            .iter()
            .filter(|&&x| (0.0..40.0).contains(&x))
            .count()
            >= 2,
        "the buffer stops back where they met: {buffers:?}"
    );
}

#[test]
fn the_end_of_a_road_of_another_kind_just_says_end() {
    let (mut app, terrain) = wooded_ground();
    let (a, b) = (at(&app, terrain, -100.0), at(&app, terrain, 0.0));
    app.draw_road(PathPreset::Street, &[a, b]).unwrap();
    app.toggle_road_tool(PathPreset::DoubleTrack);
    app.road_lines.refresh(&app.world, None);
    app.road_lines
        .refresh_carry_on(&app.world, PathPreset::DoubleTrack, None);
    let drawing = app.road_draw.drawing(&app.road_options, &app.road_lines);
    assert_eq!(drawing.snap_words(Snapped::End, Some(b)), "End");
    // And a road's own kind carries it on.
    app.toggle_road_tool(PathPreset::Street);
    app.road_lines
        .refresh_carry_on(&app.world, PathPreset::Street, None);
    let drawing = app.road_draw.drawing(&app.road_options, &app.road_lines);
    assert_eq!(
        drawing.snap_words(Snapped::End, Some(b)),
        "Click to carry this road on"
    );
}

#[test]
fn join_the_tracks_makes_two_tracks_with_a_gap_one_track() {
    let (mut app, terrain) = wooded_ground();
    let first = panel_track(&mut app, terrain);
    // A second track drawn a few metres short of the first one's end.
    let (a, b) = (at(&app, terrain, 40.0), at(&app, terrain, 230.0));
    let second = app.draw_road(PathPreset::DoubleTrack, &[a, b]).unwrap();
    app.history.seal();
    let join = super::transit_steps::join_for(&app.world, first, second).expect("near ends");
    app.join_tracks(join);
    assert_eq!(railways(&app).len(), 1, "one track");
    assert_eq!(app.history.undo_label(), Some("Join the tracks"));
    app.undo();
    assert_eq!(railways(&app).len(), 2, "one undo step");
}

#[test]
fn a_click_on_a_tracks_last_stretch_is_its_end() {
    // Pointing at a track's end lands on its ballast a little short of
    // the very end: that's the end, so the drawing carries it on.
    let (mut app, terrain) = wooded_ground();
    let track = panel_track(&mut app, terrain);
    app.road_lines.refresh(&app.world, None);
    let half = PathSettings::of(app.world.get(track).unwrap())
        .unwrap()
        .span();
    let short = at(&app, terrain, 20.0 - half * 0.8);
    let (spot, kind) = crate::viewport::road_draw::snap_to_roads_within(
        short,
        &app.road_lines.roads,
        crate::viewport::road_draw::RoadSnaps::default(),
        0.5,
    )
    .unwrap();
    assert_eq!(kind, Snapped::End);
    assert!((spot.x - 20.0).abs() < 0.05, "{spot:?}");
    // Further in, it's on the track.
    let further = at(&app, terrain, 20.0 - half * 2.0);
    let (_, kind) = crate::viewport::road_draw::snap_to_roads_within(
        further,
        &app.road_lines.roads,
        crate::viewport::road_draw::RoadSnaps::default(),
        0.5,
    )
    .unwrap();
    assert_eq!(kind, Snapped::Road);
}

/// The layout thread's job (2026-12-29): a second track beside the
/// first. Draw more track starts at the first's end, but with the pointer
/// behind that end (no track turns back on itself) the end is let go, so
/// the click starts a new track there; ahead of it, it carries on.
#[test]
fn draw_more_track_behind_the_end_starts_a_track_beside_it() {
    let (mut app, terrain) = wooded_ground();
    let _track = panel_track(&mut app, terrain);
    app.transit.adding = false;
    app.start_drawing_track();
    let tool = &mut app.viewport.road_tool;
    let end = tool.points[0];
    let (_, way) = tool.carry_on.expect("carrying on from the end");
    // Ahead of the end, a little to one side: carried on.
    tool.hover = Some(end + way * 60.0 + Vec3::new(-way.z, 0.0, way.x) * 20.0);
    tool.follow_carry_on();
    assert_eq!(tool.points, [end]);
    // Back along the track and beside it: let go.
    let beside = end - way * 200.0 + Vec3::new(-way.z, 0.0, way.x) * 80.0 / 0.35;
    tool.hover = Some(beside);
    tool.follow_carry_on();
    assert!(tool.points.is_empty(), "{:?}", tool.points);
    // Ahead again: back on the end.
    tool.hover = Some(end + way * 30.0);
    tool.follow_carry_on();
    assert_eq!(tool.points, [end]);
    // Once a point is down past it, it is settled.
    tool.points.push(end + way * 30.0);
    tool.follow_carry_on();
    assert!(tool.carry_on.is_none());
    assert_eq!(tool.points.len(), 2);
}

/// Coordinator 2026-12-29: two tracks a little apart end to end (as on
/// an older build) offer "Join these two tracks" on their own once one is
/// selected: at the gap in the Scene View, in its Properties and on the
/// Transit panel's first card. One click makes one track, the stations on
/// both kept; one undo puts both back. A track beside it isn't offered.
#[test]
fn a_selected_track_near_another_offers_join_these_two_tracks() {
    let (mut app, terrain) = wooded_ground();
    let first = panel_track(&mut app, terrain);
    let end = spline_points(&app, first).last().copied().unwrap();
    // 14 m on, a second track carrying on the same way.
    let (a, b) = (at(&app, terrain, end.x + 40.0), at(&app, terrain, 230.0));
    let second = app.draw_road(PathPreset::DoubleTrack, &[a, b]).unwrap();
    // And one beside the first, as far from its end.
    let beside = app
        .draw_road(
            PathPreset::DoubleTrack,
            &[
                at(&app, terrain, -100.0) + Vec3::new(0.0, 0.0, 40.0 / 0.35),
                at(&app, terrain, end.x) + Vec3::new(0.0, 0.0, 40.0 / 0.35),
            ],
        )
        .unwrap();
    let station_2 =
        axcenity_procedural::rail::station::station_at(&mut app.world, second, 60.0, "Station 2");
    app.generate_frame();
    app.history.seal();
    assert_eq!(railways(&app).len(), 3);

    // Nothing selected: nothing offered in the Scene View.
    app.selected = None;
    assert!(app.track_join_offer().is_none());
    // The one beside: no join (its gap runs across, not along).
    app.selected = Some(beside);
    assert!(app.track_join_offer().is_none(), "not a track beside it");
    // The first track, by its Spline as a click on it selects.
    app.selected = app.world.get(first).and_then(|p| p.parent());
    let offer = app.track_join_offer().expect("offered at the gap");
    assert_eq!((offer.path, offer.other), (first, second));
    assert!((offer.metres() - 14.0).abs() < 0.5, "{}", offer.metres());
    let middle = offer.middle();
    assert!(middle.x > end.x && middle.x < a.x, "{middle:?}");
    // Its Properties and the card find the same pair.
    assert_eq!(super::roads::track_join_for(&app.world, first), Some(offer));

    app.spline_action(crate::viewport::SplineAction::JoinTracks);
    app.history.seal();
    assert_eq!(railways(&app).len(), 2, "first and second are one");
    assert!(railways(&app).contains(&first) && !railways(&app).contains(&second));
    assert_eq!(railway_of(&app, station_2), Some(first), "its station kept");
    assert_eq!(app.history.undo_label(), Some("Join tracks"));
    assert!(app.track_join_offer().is_none(), "nothing left to join");

    app.undo();
    assert_eq!(railways(&app).len(), 3, "one undo step puts both back");
    assert_eq!(railway_of(&app, station_2), Some(second));
}

#[test]
fn the_trains_page_with_nothing_selected_shows_the_line_and_the_join() {
    let (mut app, terrain) = wooded_ground();
    let first = panel_track(&mut app, terrain);
    let line = app.edited_line().expect("the line being made");
    // Paul's state: a second track drawn apart, touching the first's end.
    let end = spline_points(&app, first).last().copied().unwrap();
    let second = app
        .draw_road(PathPreset::DoubleTrack, &[end, at(&app, terrain, 230.0)])
        .unwrap();
    app.generate_frame();
    app.history.seal();
    // Reopened, as it were: nothing picked, no line being made.
    app.select_from_viewport(None);
    app.transit.current = None;
    app.transit.adding = false;
    app.transit.drawing_track = false;
    assert!(
        !app.transit_in_use(),
        "the Home page shows no Transit panel"
    );

    app.ribbon_tabs
        .set_active_for_tour(crate::ribbon_tabs::BuiltInTab::Trains);
    assert!(app.transit_in_use(), "Transport > Trains shows it");
    app.transit.in_properties = true;
    assert_eq!(app.edited_line(), Some(line), "with the line's card");
    let join = super::roads::track_join_for(&app.world, first).expect("the join offer");
    assert_eq!(join.other, second);
    assert!(join.touching());
    let (one, other) = join.names(&app.world);
    assert!(
        !one.is_empty() && !other.is_empty() && one != other,
        "{one} {other}"
    );

    // Something picked: Properties is about that again.
    app.select_from_viewport(Some(terrain));
    assert!(!app.transit_in_use());
    app.select_from_viewport(None);
    app.ribbon_tabs
        .set_active_for_tour(crate::ribbon_tabs::BuiltInTab::Roads);
    assert!(!app.transit_in_use(), "only the train pages");
}

/// The metro walk 2026-12-30: pressing Railway again while drawing put
/// the tool away and lost the clicks. Now what's drawn is laid, as
/// Enter does, and the status bar says so; one click alone says it
/// needed a second.
#[test]
fn pressing_the_track_button_again_while_drawing_lays_what_was_drawn() {
    let (mut app, terrain) = wooded_ground();
    let newest = |app: &EditorApp| {
        app.output
            .lines()
            .last()
            .map(|l| l.text.clone())
            .unwrap_or_default()
    };
    app.toggle_road_tool(PathPreset::DoubleTrack);
    assert_eq!(app.road_tool, Some(PathPreset::DoubleTrack));
    app.viewport.road_tool.points = vec![at(&app, terrain, -200.0), at(&app, terrain, 0.0)];
    app.toggle_road_tool(PathPreset::DoubleTrack);
    assert_eq!(app.road_tool, None, "the tool is put away");
    assert_eq!(railways(&app).len(), 1, "the drawn track is laid");
    assert!(
        newest(&app).contains("the track drawn so far is laid"),
        "{}",
        newest(&app)
    );
    app.history.seal();

    // One click only: nothing to lay, and it says why.
    app.toggle_road_tool(PathPreset::DoubleTrack);
    app.viewport.road_tool.carry_on = None;
    app.viewport.road_tool.points = vec![at(&app, terrain, 100.0)];
    app.toggle_road_tool(PathPreset::DoubleTrack);
    assert_eq!(railways(&app).len(), 1);
    assert!(
        newest(&app).contains("needs a second click"),
        "{}",
        newest(&app)
    );
}
