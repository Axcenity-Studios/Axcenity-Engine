//! Selected stretches of a Spline and what the segment bar does to them
//! (`viewport/segment_bar.rs`): Curve or Straight (each stretch's start
//! point's `Straight`), or Break segment, which takes the stretches out
//! and splits a road in two there, each part keeping the road's settings.
//! Each is one undo step. A road made straight where that can't be built
//! (two straights meeting at a corner, say) stays as it was, and a toast
//! says why.

use axcenity_procedural::lane_lines;

use super::*;

impl EditorApp {
    /// The selected stretches still in `editing`, by their start points.
    pub(super) fn live_segments(&self, editing: Option<InstanceId>) -> Vec<InstanceId> {
        self.spline_segments
            .iter()
            .copied()
            .filter(|&start| {
                editing.is_some()
                    && crate::splines::spline_of(&self.world, start) == editing
                    && crate::splines::stretch_ends(&self.world, start).is_some()
            })
            .collect()
    }

    /// A click on the stretch from `start`: it alone is selected, or with
    /// `add` it's added to the selection or taken from it.
    pub(super) fn pick_segment(&mut self, start: InstanceId, add: bool) {
        let editing = crate::splines::spline_of(&self.world, start);
        let mut segments = self.live_segments(editing);
        if add {
            if let Some(at) = segments.iter().position(|&id| id == start) {
                segments.remove(at);
            } else {
                segments.push(start);
            }
        } else {
            segments = vec![start];
        }
        self.spline_segments = segments;
    }

    /// Makes the selected stretches straight, or curved, as one step.
    pub(super) fn straighten_segments(&mut self, straight: bool) {
        let segments = self.live_segments(self.spline_editing());
        let Some(&first) = segments.first() else {
            return;
        };
        let road = self
            .roads_changed_by(first)
            .first()
            .and_then(|&path| super::road_reshape::ReshapeCheck::of(&self.world, path));
        let before = self.world.clone();
        let laid = self.laid_ground(&self.roads_changed_by(first));
        for &start in &segments {
            let _ = self
                .world
                .set_property(start, "Straight", Value::Bool(straight));
        }
        if let Some(problem) = road.and_then(|check| check.problem(&self.world)) {
            self.world = before;
            self.toasts.error(format!(
                "{}: {}",
                axcenity_locale::tr("Can't change the segment"),
                problem.text()
            ));
            return;
        }
        self.put_ground_back(&laid);
        let label = if straight {
            axcenity_locale::tr("Make segment straight")
        } else {
            axcenity_locale::tr("Make segment curved")
        };
        self.history
            .record_world(&mut self.world, label.to_owned(), before);
    }

    /// Takes the selected stretches out of their Spline, as one step: a
    /// closed one opens there, an open one splits in two, each part a copy
    /// of the Spline (its road and settings) with its own points. A part
    /// left with one point is deleted.
    pub(super) fn break_segments(&mut self) {
        let mut segments = self.live_segments(self.spline_editing());
        let Some(&first) = segments.first() else {
            return;
        };
        let Some(spline) = crate::splines::spline_of(&self.world, first) else {
            return;
        };
        let before = self.world.clone();
        let laid = self.laid_ground(&self.roads_changed_by(first));
        let mut parts = vec![spline];
        // The highest first, so the points before it stay where they are.
        while !segments.is_empty() {
            let index_of = |world: &World, start: InstanceId| {
                let spline = crate::splines::spline_of(world, start)?;
                let at = crate::splines::points(world, spline)
                    .iter()
                    .position(|&id| id == start)?;
                Some((spline, at))
            };
            let Some((k, (holder, at))) = segments
                .iter()
                .enumerate()
                .filter_map(|(k, &start)| Some((k, index_of(&self.world, start)?)))
                .max_by_key(|(_, (_, at))| *at)
            else {
                break;
            };
            segments.remove(k);
            if let Some(part) = break_after(&mut self.world, holder, at) {
                parts.push(part);
            }
        }
        // A part of one point lays no road.
        for part in parts {
            if crate::splines::points(&self.world, part).len() < 2 {
                let _ = self.world.destroy(part);
            }
        }
        self.spline_segments.clear();
        self.put_ground_back(&laid);
        let still = self.world.get(spline).is_some();
        self.history.record_world(
            &mut self.world,
            axcenity_locale::tr("Break segment").to_owned(),
            before,
        );
        self.select_from_viewport(still.then_some(spline));
    }
}

/// Takes out the stretch of `spline` from its point `at` to the next. A
/// closed Spline opens there, its points turned to start after the gap;
/// an open one keeps the points up to `at`, and a copy of it, put beside
/// it, the rest. The copy, if one was made.
fn break_after(world: &mut World, spline: InstanceId, at: usize) -> Option<InstanceId> {
    let ids = crate::splines::points(world, spline);
    let closed = world.get(spline)?.property("Closed") == Some(&Value::Bool(true));
    if closed {
        let _ = world.set_property(spline, "Closed", Value::Bool(false));
        // From the point after the gap round to the one before it.
        for &id in ids[at + 1..].iter().chain(&ids[..=at]) {
            let _ = world.set_parent(id, Some(spline));
        }
        let count = ids.len() as f64;
        change_line_marks(world, spline, |marks| opened(marks, at as f64 + 1.0, count));
        return None;
    }
    if at + 1 >= ids.len() {
        return None;
    }
    let parent = world.get(spline)?.parent();
    let copy = world.duplicate(spline).ok()?;
    let _ = world.set_parent(copy, parent);
    // The copy keeps the points after the gap, the Spline those before it.
    let copied = crate::splines::points(world, copy);
    for &id in &copied[..=at] {
        let _ = world.destroy(id);
    }
    for &id in &ids[at + 1..] {
        let _ = world.destroy(id);
    }
    // Its road's pieces are made again from its own points.
    for child in world.descendants(copy) {
        if axcenity_core::spline::is_generated(world, child) {
            let _ = world.destroy(child);
        }
    }
    // Each part keeps the lane line changes on its own stretches.
    let at = at as f64;
    change_line_marks(world, spline, |marks| {
        lane_lines::split(marks, at)[0].clone()
    });
    change_line_marks(world, copy, |marks| {
        lane_lines::split(marks, at + 1.0)[1].clone()
    });
    Some(copy)
}

/// Gives the road on `spline` (its TerrainPath's `LineMarkings`) the lane
/// line changes `change` makes of its own.
fn change_line_marks(
    world: &mut World,
    spline: InstanceId,
    change: impl Fn(&[lane_lines::LineMark]) -> Vec<lane_lines::LineMark>,
) {
    let roads: Vec<InstanceId> = world
        .get(spline)
        .map(|s| s.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| {
            world
                .get(c)
                .is_some_and(|i| i.class() == ClassName::TerrainPath)
        })
        .collect();
    for road in roads {
        let Some(Value::String(text)) = world.get(road).and_then(|r| r.property("LineMarkings"))
        else {
            continue;
        };
        let marks = lane_lines::parse(text);
        if marks.is_empty() {
            continue;
        }
        let text = lane_lines::write(&change(&marks));
        let _ = world.set_property(road, "LineMarkings", Value::String(text));
    }
}

/// `marks` on a closed road of `count` points opened so that it starts at
/// its point `start`: each place counted on from there, the stretch taken
/// out (the one before `start`) losing its share, and a change running
/// over the old first point split in two.
pub(super) fn opened(
    marks: &[lane_lines::LineMark],
    start: f64,
    count: f64,
) -> Vec<lane_lines::LineMark> {
    // The opened road's places run from 0 to its last point, `count - 1`.
    let last = count - 1.0;
    let mut out = Vec::new();
    let mut push = |mark: &lane_lines::LineMark, a: f64, b: f64| {
        let (a, b) = (a.clamp(0.0, last), b.clamp(0.0, last));
        if b > a {
            out.push(lane_lines::LineMark {
                from: (a > 0.0).then_some(a),
                to: (b < last).then_some(b),
                ..mark.clone()
            });
        }
    };
    for mark in marks {
        // A closed road's places run round from 0 to `count`.
        let (f, t) = (mark.from.unwrap_or(0.0), mark.to.unwrap_or(count));
        if mark.from.is_none() && mark.to.is_none() {
            push(mark, 0.0, last);
        } else if f >= start {
            push(mark, f - start, t - start);
        } else if t <= start {
            push(mark, f - start + count, t - start + count);
        } else {
            push(mark, f - start + count, count);
            push(mark, 0.0, t - start);
        }
    }
    out
}
