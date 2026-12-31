//! Insert ▸ Station, placed with a click (Paul, 2026-12-30: a new station
//! "overlaps a pre-existing station"; it should go "to a location of the
//! player's choosing ... either make it a new piece of track or if a
//! track is selected it goes on the existing piece of track"). The
//! button arms it: its platforms follow the pointer as a ghost, blue
//! where a click puts it, faint orange with the reason where it can't go.
//!
//! - With a track selected, it goes on that track, as near the pointer as
//!   it fits clear of the track's ends and of every other station on it
//!   (`transit::station_place`), so never on top of one.
//! - With none selected, on the track the pointer is by, the same way;
//!   away from every track, it comes with a straight track of its own
//!   through the pointer, across the screen, long enough for its
//!   platforms and the clearance past them.
//!
//! One undo step either way; Esc or the button again puts it away.
//! Behavior: `docs/editor/transit-lines.md`.

use axcenity_locale::{tr, tr_args};
use axcenity_procedural::PathPreset;
use axcenity_procedural::rail::station::{END_CLEAR, STATION_LENGTH, TooClose};
use axcenity_procedural::transit::{self, StationClick};
use axcenity_render::glam::{DVec3, Vec3};

use super::*;

/// The units a new station's own track runs past each end of its
/// platforms: the clearance a station keeps from a track's ends, and a
/// little more.
const OWN_TRACK_SPARE: f64 = (END_CLEAR + 5.0) / 0.35;
/// How near another track a station's own new track may come, units: no
/// nearer than two tracks' spacing and its platforms.
const OWN_TRACK_KEEP_OFF: f64 = 20.0 / 0.35;

/// A station being placed.
#[derive(Clone, Debug)]
pub(in crate::app) struct StationPlacing {
    /// The track it goes on: the one selected when it was armed.
    pub railway: Option<InstanceId>,
    /// What a track of its own is laid as: double track for a metro.
    pub track: PathPreset,
    /// What a click at the pointer does now.
    pub plan: Option<StationPlan>,
}

/// What a click places.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) enum StationPlan {
    /// On `railway`, its middle `along` it, its platforms `outline`.
    On {
        railway: InstanceId,
        along: f64,
        outline: Vec<[DVec3; 4]>,
    },
    /// With a straight track of its own from `ends[0]` to `ends[1]`, its
    /// platforms about `outline`.
    OwnTrack {
        ends: [Vec3; 2],
        outline: Vec<[DVec3; 4]>,
    },
    /// Nowhere: why, and where its platforms would have gone.
    Blocked {
        why: String,
        outline: Vec<[DVec3; 4]>,
    },
}

impl StationPlan {
    /// The words by the pointer.
    pub(in crate::app) fn words(&self, name: &str) -> String {
        match self {
            StationPlan::On { .. } => tr_args("Click to put {name} here", &[("name", &name)]),
            StationPlan::OwnTrack { .. } => tr_args(
                "Click to put {name} here, with a track of its own",
                &[("name", &name)],
            ),
            StationPlan::Blocked { why, .. } => why.clone(),
        }
    }
}

/// Why a station can't go where it was asked, in words.
fn refused(why: &TooClose) -> String {
    match why {
        // Clicked on it (their platforms would overlap): it's there
        // already, and the next one goes further along (the 2026-12-31
        // walk's click on Station 1 of an 830 m line said "Draw more
        // track").
        TooClose::NearStation { name, metres } if *metres <= 0.0 => tr_args(
            "{name} is already here. Click further along the track for a new station.",
            &[("name", name)],
        ),
        TooClose::NearStation { name, .. } => tr_args(
            "There's no room for another station on this track beside {name}. Draw more track for it.",
            &[("name", name)],
        ),
        TooClose::NearEnd { .. } | TooClose::TooShort { .. } => {
            tr("This track is too short for a station's platforms. Draw more track for it.")
                .to_owned()
        }
        TooClose::NoRailway => tr("Point at the ground to put the station there.").to_owned(),
    }
}

/// The ground (or anything solid) where `ray` meets it.
fn ground_at(world: &World, ray: axcenity_scene::Ray) -> Option<Vec3> {
    if let Some(hit) = axcenity_scene::pick_hit(world, ray, None) {
        return Some(ray.at(hit.distance));
    }
    (ray.direction.y.abs() > 1e-4)
        .then(|| -ray.origin.y / ray.direction.y)
        .filter(|&t| t > 0.0)
        .map(|t| ray.origin + ray.direction * t)
}

/// A station's own track through `at` along `way` (seen from above):
/// its ends, its platforms' outline, and whether another track comes
/// within [`OWN_TRACK_KEEP_OFF`] of it or crosses it.
fn own_track(world: &World, at: Vec3, way: Vec3) -> (StationPlan, bool) {
    let half = (STATION_LENGTH / 2.0 + OWN_TRACK_SPARE) as f32;
    let ends = [at - way * half, at + way * half];
    // The platforms, as the Station makes them on double track: either
    // side, out to about 6 m.
    let across = Vec3::new(-way.z, 0.0, way.x).as_dvec3();
    let along = way.as_dvec3();
    let middle = at.as_dvec3();
    let (inner, outer) = (2.0 / 0.35, 8.0 / 0.35);
    let long = STATION_LENGTH / 2.0;
    let outline = [1.0, -1.0]
        .map(|side: f64| {
            let near = middle + across * (side * inner);
            let far = middle + across * (side * outer);
            [
                near - along * long,
                near + along * long,
                far + along * long,
                far - along * long,
            ]
        })
        .to_vec();
    // Every 10 units along it, so one it would cross counts too.
    let steps = (half * 2.0 / 10.0).ceil() as usize;
    let crowded = (0..=steps).any(|k| {
        let p = ends[0].lerp(ends[1], k as f32 / steps as f32);
        transit::railway_within(world, p.as_dvec3(), OWN_TRACK_KEEP_OFF).is_some()
    });
    (StationPlan::OwnTrack { ends, outline }, crowded)
}

impl EditorApp {
    /// Insert ▸ Station: arms the station to place with a click (or puts
    /// it away when it's armed already), on the track selected if one is.
    pub(in crate::app) fn arm_station(&mut self, track: PathPreset) {
        if self.transit.placing_station.take().is_some() {
            self.viewport.station_place = None;
            return;
        }
        let railway = self
            .selected
            .and_then(|id| super::roads::railway_of(&self.world, id));
        self.put_left_button_tools_away();
        self.transit.placing_station = Some(StationPlacing {
            railway,
            track,
            plan: None,
        });
        self.output.info(match railway {
            Some(_) => tr(
                "Click on the selected track where the station goes. Esc stops.",
            ),
            None => tr(
                "Click on a track where the station goes, or anywhere else for a station with a track of its own. Esc stops.",
            ),
        });
    }

    /// Each frame while a station is being placed: what a click at the
    /// pointer would do, and its ghost.
    pub(in crate::app) fn follow_station_placing(&mut self, ctx: &egui::Context) {
        if self.transit.placing_station.is_none() {
            self.viewport.station_place = None;
            return;
        }
        if self.playing() || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.transit.placing_station = None;
            self.viewport.station_place = None;
            return;
        }
        let plan = self
            .viewport
            .pointer_ray
            .and_then(|ray| ground_at(&self.world, ray))
            .and_then(|at| self.station_plan(at).map(|plan| (at, plan)));
        let name = super::transit_lines::next_station_name(&self.world);
        self.viewport.station_place = plan.as_ref().map(|(at, plan)| {
            let outline = match plan {
                StationPlan::On { outline, .. }
                | StationPlan::OwnTrack { outline, .. }
                | StationPlan::Blocked { outline, .. } => outline,
            };
            crate::viewport::line_tool::StationGhost {
                spot: *at,
                outline: outline
                    .iter()
                    .map(|quad| quad.map(|c| c.as_vec3()))
                    .collect(),
                fits: !matches!(plan, StationPlan::Blocked { .. }),
                words: plan.words(&name),
            }
        });
        if let Some(placing) = self.transit.placing_station.as_mut() {
            placing.plan = plan.map(|(_, plan)| plan);
        }
    }

    /// What a click at `at` does while a station is being placed.
    pub(in crate::app) fn station_plan(&self, at: Vec3) -> Option<StationPlan> {
        let placing = self.transit.placing_station.as_ref()?;
        let on =
            transit::station_place(&self.world, at.as_dvec3(), STATION_LENGTH, placing.railway);
        Some(match on {
            Some(StationClick::New {
                railway,
                along,
                footprint,
                ..
            }) => StationPlan::On {
                railway,
                along,
                outline: footprint.outline,
            },
            Some(StationClick::Blocked { why, outline }) => StationPlan::Blocked {
                why: refused(&why),
                outline,
            },
            Some(StationClick::At(_)) => StationPlan::Blocked {
                why: refused(&TooClose::NoRailway),
                outline: Vec::new(),
            },
            None => {
                // Its own track runs across the screen.
                let camera = self.viewport.render_camera();
                let look = camera.look_at - camera.position;
                let way = Vec3::new(-look.z, 0.0, look.x)
                    .try_normalize()
                    .unwrap_or(Vec3::X);
                let (plan, crowded) = own_track(&self.world, at, way);
                if crowded {
                    let StationPlan::OwnTrack { outline, .. } = plan else {
                        return None;
                    };
                    StationPlan::Blocked {
                        why: tr(
                            "Too close to another track for a track of its own: click on that track to put the station on it.",
                        )
                        .to_owned(),
                        outline,
                    }
                } else {
                    plan
                }
            }
        })
    }

    /// A click while a station is being placed: it goes where its ghost
    /// is, as one undo step ("Insert Station 2"), and is selected; or
    /// the Console says why it can't.
    pub(in crate::app) fn place_station(&mut self) {
        let Some(placing) = self.transit.placing_station.clone() else {
            return;
        };
        let Some(plan) = placing.plan else {
            self.output
                .info(tr("Point at the ground to put the station there."));
            return;
        };
        let name = super::transit_lines::next_station_name(&self.world);
        let before = self.world.clone();
        let (railway, along) = match plan {
            StationPlan::Blocked { why, .. } => {
                self.toasts.refused(why);
                return;
            }
            StationPlan::On { railway, along, .. } => (railway, along),
            StationPlan::OwnTrack { ends, .. } => {
                let points: Vec<Vec3> = ends
                    .iter()
                    .map(|&p| {
                        let ray = axcenity_scene::Ray {
                            origin: p + Vec3::Y * 500.0,
                            direction: Vec3::NEG_Y,
                        };
                        ground_at(&self.world, ray).unwrap_or(p)
                    })
                    .collect();
                let Some((path, ..)) = self.lay_road(placing.track, &points, false, true) else {
                    return;
                };
                let long = f64::from(points[0].distance(points[1]));
                (path, long / 2.0)
            }
        };
        let station =
            axcenity_procedural::rail::station::station_at(&mut self.world, railway, along, &name);
        self.history
            .record_world(&mut self.world, format!("Insert {name}"), before);
        self.generate_frame();
        self.select_from_viewport(Some(station));
        // Placed: the next click places nothing until it's armed again.
        self.transit.placing_station = None;
        self.viewport.station_place = None;
    }
}

#[cfg(test)]
#[path = "station_place_tests.rs"]
mod tests;
