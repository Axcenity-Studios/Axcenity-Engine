//! A transit line's trains: one Model per train ("Train 1", "Train 2", …)
//! in the TransitLine, made again with its signs and placed in a game by
//! the line's timetable on the clock every device shares, so every device
//! agrees where each train is without sending anything.
//!
//! Each train has a hidden part at its middle carrying its speakers,
//! TrainSpeaker (the chime, with the words as its caption) and TrainVoice
//! (the voice line, when the project has one), which say the line's
//! announcements (`announce::round`: welcome, next stop, arriving, doors
//! closing) as the timetable reaches them; riders and anyone close by hear
//! and read them. Its cars (a metro line's metro cars, a train line's
//! regional ones; a bus line has none yet) are made in the same Model by
//! [`crate::rail::train::make_on_route`], which runs them by the same
//! timetable.

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::DVec3;

use super::announce::{self, Announcement, Announcer};
use super::route::{Route, point_at};
use super::signs::{line_round, rail_lines};
use super::timetable::LineTimetable;
use crate::{add_instance, vector3};

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// Metres above the rails a train's speakers are, about a rider's ears.
const SPEAKERS_UP: f64 = 2.0;

/// Metres from one car's middle to the next's.
const CAR_SPACING: f64 = crate::rail::stock::CAR_SPACING;

/// One train of a line in a game: its speakers' part, which train of the
/// line it is, and what the line's trains say once round.
struct Running {
    point: InstanceId,
    train: usize,
    table: Arc<LineTimetable>,
    route: Arc<Route>,
    said: Arc<Vec<Announcement>>,
    announcer: Announcer,
    /// How far along each leg its cars' middle goes, short of the ends of
    /// their track (none: the whole leg).
    reaches: Vec<(f64, f64)>,
}

impl Running {
    /// Where its speakers are `now`.
    fn at(&self, now: f64) -> Option<DVec3> {
        let place = self.table.place(self.table.phase(self.train, now));
        let leg = self.route.legs.get(place.leg)?;
        // With its cars, which stop short of the buffers.
        let along = match self.reaches.get(place.leg) {
            Some(&(lo, hi)) if lo <= hi => place.along.clamp(lo, hi),
            _ => place.along,
        };
        Some(point_at(&leg.line, &leg.alongs, along) + DVec3::Y * u(SPEAKERS_UP))
    }
}

/// Every line's trains.
#[derive(Default)]
pub(crate) struct Services {
    lines: Vec<(InstanceId, Vec<Running>)>,
    assets: Option<Assets>,
    /// The clock when the trains last ran in a game.
    last: Option<f64>,
}

impl Services {
    pub(crate) fn use_assets(&mut self, assets: &Assets) {
        self.assets = Some(assets.clone());
    }

    pub(crate) fn forget(&mut self, line: InstanceId) {
        self.lines.retain(|(id, _)| *id != line);
    }

    /// What each train last said.
    #[cfg(test)]
    pub(crate) fn said(&self) -> Vec<String> {
        let trains = self.lines.iter().flat_map(|(_, trains)| trains);
        trains.filter_map(|t| t.announcer.said.clone()).collect()
    }

    /// Moves each train's speakers to where the timetable has it `now`
    /// and says what's due since the last frame, in a game (`playing`).
    pub(crate) fn run(&mut self, world: &mut World, now: f64, playing: bool) {
        let step = self
            .last
            .filter(|&last| playing && now > last && now - last < 10.0);
        self.last = playing.then_some(now);
        let (Some(last), Some(assets)) = (step, self.assets.clone()) else {
            return;
        };
        for (_, trains) in &mut self.lines {
            for train in trains {
                if let Some(at) = train.at(now) {
                    let _ = world.set_property(
                        train.point,
                        "Position",
                        Value::Vector3(vector3(at.as_vec3())),
                    );
                }
                train.announcer.follow(world, now);
                let due = announce::due(&train.said, &train.table, train.train, last, now).last();
                if let Some(said) = due {
                    let (chime, text) = (said.chime, said.text.clone());
                    train.announcer.say(world, &assets, chime, &text, now);
                }
            }
        }
    }
}

/// Makes line `id`'s trains, as many as its timetable runs: a Model each,
/// with its speakers where the train is now and its cars (in `trains`);
/// and what's wrong with them, in words its maker reads (a train too long
/// for the track at an end stop).
pub(crate) fn make_line_trains(
    world: &mut World,
    id: InstanceId,
    (services, trains): (&mut Services, &mut crate::rail::train::Trains),
    now: f64,
) -> (Vec<InstanceId>, Option<String>) {
    services.forget(id);
    let lines = rail_lines(world);
    let Some(k) = lines.iter().position(|l| l.id == id) else {
        return (Vec::new(), None);
    };
    let (Some(route), Some((table, said))) = (lines[k].route.route.clone(), line_round(&lines, k))
    else {
        return (Vec::new(), None);
    };
    let heard = lines[k].settings.cars as f64 * CAR_SPACING / 2.0 + 10.0;
    let (route, table, said) = (Arc::new(route), Arc::new(table), Arc::new(said));
    let mut made = Vec::new();
    let mut running = Vec::new();
    let mut problem = None;
    for train in 0..table.trains {
        let name = format!("Train {}", train + 1);
        let Some(holder) = add_instance(world, id, ClassName::Model, &name, Vec::new()) else {
            continue;
        };
        made.push(holder);
        let stock = match lines[k].settings.mode {
            super::Mode::Metro => Some(crate::rail::stock::Stock::Metro),
            super::Mode::Train => Some(crate::rail::stock::Stock::Regional),
            super::Mode::Bus => None,
        };
        let mut reaches = Vec::new();
        if let Some(stock) = stock {
            let run = crate::rail::train::RouteRun {
                table: table.clone(),
                train,
                stock,
                cars: lines[k].settings.cars,
            };
            let (_, _, short) =
                crate::rail::train::make_on_route(world, holder, &route, run, trains);
            problem = problem.or(short);
            reaches = trains.leg_reaches(holder);
        }
        let Some(point) = add_instance(
            world,
            holder,
            ClassName::Part,
            "TrainSpeakers",
            vec![
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                ("CanQuery", Value::Bool(false)),
                ("CanTouch", Value::Bool(false)),
                ("CastShadow", Value::Bool(false)),
                ("Transparency", Value::Number(1.0)),
                ("Size", Value::Vector3(vector3(glam::Vec3::splat(0.5)))),
            ],
        ) else {
            continue;
        };
        let announcer =
            announce::Announcer::new(world, point, ("TrainSpeaker", "TrainVoice"), heard);
        let train = Running {
            point,
            train,
            table: table.clone(),
            route: route.clone(),
            said: said.clone(),
            announcer,
            reaches,
        };
        if let Some(at) = train.at(now) {
            let _ = world.set_property(point, "Position", Value::Vector3(vector3(at.as_vec3())));
        }
        running.push(train);
    }
    services.lines.push((id, running));
    (made, problem)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
