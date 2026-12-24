//! Gutters on houses made before the sparser layout (Paul 2026-12-24,
//! "a ton of gutters placed everywhere"): a roof saved before PlanRoof's
//! `GutterLayout` loads as `AtEveryEnd`, a gutter on every eave with a
//! downspout at each end. The Floor Plan panel's Roof step offers Fewer
//! Gutters while the building has one, which sets every such roof in the
//! whole building, each level's and each wing's, to `Automatic` in one
//! undo step.

use axcenity_core::{EnumItem, Value, Vector2};
use axcenity_procedural::floor_plan::{
    GutterLayout, LaidOut, Layout, MARK_REACH, Plan, Roof, gutters_laid_out, nearest_stretch,
};
use axcenity_render::glam::Vec2;
use axcenity_scene::Ray;

use super::floor_plans::tidy;
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

/// The Roof step's Fewer Gutters button: whether it was pressed.
pub(super) fn fewer_gutters_button(ui: &mut egui::Ui) -> bool {
    ui.button(theme::with_icon(icons::DROP, "Fewer Gutters"))
        .tip("This house has a gutter on every eave with a downspout at each end, as houses were made before. Lay all its roofs' gutters out as a builder would: none over porches and other short eaves, and about one downspout every 12 m.")
        .clicked()
}

const LAYOUT: &str = "GutterLayout";
const ENUM: &str = "PlanRoofGutterLayout";

impl EditorApp {
    /// The roofs in the building `plan` is part of that still have a
    /// gutter on every eave (the layout from before Automatic).
    pub(super) fn roofs_with_every_gutter(&self, plan: InstanceId) -> Vec<InstanceId> {
        let root = self.building_of(plan);
        self.world
            .descendants(root)
            .into_iter()
            .filter(|&id| {
                self.world.get(id).is_some_and(|roof| {
                    roof.class() == ClassName::PlanRoof
                        && roof.property("Gutters") == Some(&Value::Bool(true))
                        && matches!(
                            roof.property(LAYOUT),
                            Some(Value::EnumItem(item)) if item.item == "AtEveryEnd"
                        )
                })
            })
            .collect()
    }

    /// Sets every roof in `plan`'s building that has a gutter on every
    /// eave to Automatic, as one undo step.
    pub(super) fn use_fewer_gutters(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        let roofs = self.roofs_with_every_gutter(plan);
        if roofs.is_empty() {
            return;
        }
        let automatic = Value::EnumItem(EnumItem {
            enum_name: ENUM.to_owned(),
            item: "Automatic".to_owned(),
        });
        let edits = roofs
            .into_iter()
            .map(|roof| (roof, vec![Edit::Property(LAYOUT, automatic.clone())]))
            .collect();
        let name = self
            .world
            .get(self.building_of(plan))
            .map_or(String::new(), |i| i.name().to_owned());
        self.change_many(
            Field::Property(LAYOUT),
            format!("Fewer Gutters on {name}"),
            edits,
        );
        self.generate_frame();
    }
}

/// The Roof step's gutter choice: where a roof's gutters go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GutterChoice {
    /// Laid out as a builder would (`GutterLayout::Automatic`).
    Automatic,
    /// Only where they're placed, with the Gutter and Downspout tools.
    ByHand,
    /// No gutters or downspouts at all (`Gutters` off).
    None,
}

impl GutterChoice {
    pub(super) const ALL: [GutterChoice; 3] = [
        GutterChoice::Automatic,
        GutterChoice::ByHand,
        GutterChoice::None,
    ];

    fn label(self) -> &'static str {
        match self {
            GutterChoice::Automatic => "Automatic",
            GutterChoice::ByHand => "By Hand",
            GutterChoice::None => "None",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            GutterChoice::Automatic => {
                "Gutters as a builder would hang them: none over porches and other short eaves, and about one downspout every 12 m."
            }
            GutterChoice::ByHand => {
                "Only the gutters and downspouts you place: starts from the ones the roof has now, then the Gutter tool hangs or takes off a gutter on an eave and the Downspout tool adds, moves or takes off a downspout."
            }
            GutterChoice::None => {
                "No gutters or downspouts on this roof: the rain drips off its eaves."
            }
        }
    }

    /// The choice `roof` has, if one of these (a roof saved before the
    /// choice has a gutter on every eave, which is none of them).
    pub(super) fn of(roof: &Roof) -> Option<GutterChoice> {
        if !roof.gutters {
            return Some(GutterChoice::None);
        }
        match roof.gutter_layout {
            GutterLayout::Automatic => Some(GutterChoice::Automatic),
            GutterLayout::ByHand => Some(GutterChoice::ByHand),
            GutterLayout::AtEveryEnd => None,
        }
    }
}

/// The Roof step's Gutters row: whether a choice was picked.
pub(super) fn gutter_row(ui: &mut egui::Ui, roof: &Roof) -> Option<GutterChoice> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.label("Gutters");
        let now = GutterChoice::of(roof);
        for choice in GutterChoice::ALL {
            if ui
                .selectable_label(now == Some(choice), choice.label())
                .tip(choice.tip())
                .clicked()
                && now != Some(choice)
            {
                picked = Some(choice);
            }
        }
    });
    picked
}

/// How near a downspout a click must be to take it (on the plan).
const GRAB: f32 = 2.0;

/// One gutter or downspout while a step changes them: one there already
/// (`id`) or a new one.
struct Mark {
    id: Option<InstanceId>,
    class: ClassName,
    at: Vec2,
    gone: bool,
}

/// The eave under a ray: the roof, its run of eaves (corners, closed),
/// which stretch of it, and the point on the plan under the ray at the
/// eave's height.
struct EaveHit {
    roof: usize,
    run: usize,
    stretch: usize,
    at: Vec2,
}

/// A plan's roofs and where each lays its eaves, gutters and downspouts.
struct Eaves {
    read: Plan,
    roofs: Vec<(Roof, LaidOut)>,
}

impl Eaves {
    fn of(world: &World, plan: InstanceId) -> Option<Eaves> {
        let read = Plan::of(world, plan)?;
        let layout = Layout::of(&read);
        let roofs = read
            .roofs
            .iter()
            .map(|roof| (roof.clone(), gutters_laid_out(&read, &layout, roof)))
            .collect();
        Some(Eaves { read, roofs })
    }

    /// The eave nearest where `ray` crosses its height, within
    /// [`MARK_REACH`] on the plan.
    fn under(&self, ray: Ray) -> Option<EaveHit> {
        let mut best: Option<(f32, EaveHit)> = None;
        for (r, (_, laid)) in self.roofs.iter().enumerate() {
            for (run, (points, closed, top)) in laid.eaves.iter().enumerate() {
                let height = self.read.to_world(Vec2::ZERO, *top).y;
                if ray.direction.y.abs() < 1e-4 {
                    continue;
                }
                let distance = (height - ray.origin.y) / ray.direction.y;
                if !(0.0..5000.0).contains(&distance) {
                    continue;
                }
                let at = self.read.to_plan(ray.at(distance));
                let Some((stretch, off)) = nearest_stretch(points, *closed, at) else {
                    continue;
                };
                if off <= MARK_REACH && best.as_ref().is_none_or(|(d, _)| off < *d) {
                    let hit = EaveHit {
                        roof: r,
                        run,
                        stretch,
                        at,
                    };
                    best = Some((off, hit));
                }
            }
        }
        best.map(|(_, hit)| hit)
    }

    /// The run of eaves `hit` is on.
    fn run(&self, hit: &EaveHit) -> (&[Vec2], bool) {
        let (points, closed, _) = &self.roofs[hit.roof].1.eaves[hit.run];
        (points, *closed)
    }

    /// Whether `at` is on stretch `hit.stretch` of `hit`'s run.
    fn on_stretch(&self, hit: &EaveHit, at: Vec2) -> bool {
        let (points, closed) = self.run(hit);
        nearest_stretch(points, closed, at)
            .is_some_and(|(k, off)| k == hit.stretch && off <= MARK_REACH)
    }
}

impl EditorApp {
    /// The gutters and downspouts `roof` starts from when placed by hand:
    /// those already placed by its eaves (from an earlier time by hand),
    /// else new ones where it hangs them now. Its eaves' runs are
    /// `eaves.roofs[roof]`.
    fn by_hand_marks(&self, eaves: &Eaves, roof: usize) -> Vec<Mark> {
        let (_, laid) = &eaves.roofs[roof];
        let near = |at: Vec2| {
            laid.eaves.iter().any(|(points, closed, _)| {
                nearest_stretch(points, *closed, at).is_some_and(|(_, off)| off <= MARK_REACH)
            })
        };
        let placed = &eaves.read.by_hand;
        let mut marks: Vec<Mark> = placed
            .gutters
            .iter()
            .map(|&(id, at)| (id, ClassName::PlanGutter, at))
            .chain(
                placed
                    .downspouts
                    .iter()
                    .map(|&(id, at)| (id, ClassName::PlanDownspout, at)),
            )
            .filter(|&(_, _, at)| near(at))
            .map(|(id, class, at)| Mark {
                id: Some(id),
                class,
                at,
                gone: false,
            })
            .collect();
        let by_hand = eaves.roofs[roof].0.gutter_layout == GutterLayout::ByHand;
        if marks.is_empty() && !by_hand {
            let new = |class, at| Mark {
                id: None,
                class,
                at,
                gone: false,
            };
            marks.extend(
                laid.gutters
                    .iter()
                    .map(|&at| new(ClassName::PlanGutter, at)),
            );
            marks.extend(
                laid.downspouts
                    .iter()
                    .map(|&at| new(ClassName::PlanDownspout, at)),
            );
        }
        marks
    }

    /// Sets `roof`'s gutter choice, as one undo step. By hand starts from
    /// the gutters it has now (or those placed by hand before) and picks
    /// the Gutter tool.
    pub(super) fn choose_gutters(
        &mut self,
        plan: InstanceId,
        roof: InstanceId,
        choice: GutterChoice,
    ) {
        if self.playing() {
            return;
        }
        let Some(eaves) = Eaves::of(&self.world, plan) else {
            return;
        };
        let Some(index) = eaves.roofs.iter().position(|(r, _)| r.id == roof) else {
            return;
        };
        let marks = match choice {
            GutterChoice::ByHand => self.by_hand_marks(&eaves, index),
            _ => Vec::new(),
        };
        let (layout, on) = match choice {
            GutterChoice::Automatic => (Some("Automatic"), true),
            GutterChoice::ByHand => (Some("ByHand"), true),
            GutterChoice::None => (None, false),
        };
        let who = self
            .world
            .get(roof)
            .map_or(String::new(), |i| i.name().to_owned());
        let label = match choice {
            GutterChoice::Automatic => format!("Automatic Gutters on {who}"),
            GutterChoice::ByHand => format!("Gutters by Hand on {who}"),
            GutterChoice::None => format!("No Gutters on {who}"),
        };
        self.gutter_step(plan, roof, layout, on, marks, label);
        if choice == GutterChoice::ByHand {
            self.viewport.plan.tool = PlanTool::Gutter;
        }
    }

    /// The Gutter tool's click: hangs a gutter on the eave under `ray`
    /// (with a downspout at its end nearer the click), or takes off the
    /// one there and its downspouts, as one undo step. A roof that wasn't
    /// placed by hand is from then on, starting from the gutters it had.
    pub(super) fn gutter_click(&mut self, plan: InstanceId, ray: Ray) {
        if self.playing() {
            return;
        }
        let Some(eaves) = Eaves::of(&self.world, plan) else {
            return;
        };
        let Some(hit) = eaves.under(ray) else {
            return;
        };
        let mut marks = self.by_hand_marks(&eaves, hit.roof);
        let roof = eaves.roofs[hit.roof].0.id;
        let on: Vec<usize> = marks
            .iter()
            .enumerate()
            .filter(|(_, m)| m.class == ClassName::PlanGutter && eaves.on_stretch(&hit, m.at))
            .map(|(i, _)| i)
            .collect();
        let label = if on.is_empty() {
            let (points, closed) = eaves.run(&hit);
            let (a, b) = (
                points[hit.stretch],
                points[(hit.stretch + 1) % points.len()],
            );
            let _ = closed;
            let end = if hit.at.distance(a) < hit.at.distance(b) {
                a
            } else {
                b
            };
            for (class, at) in [
                (ClassName::PlanGutter, (a + b) / 2.0),
                (ClassName::PlanDownspout, end),
            ] {
                marks.push(Mark {
                    id: None,
                    class,
                    at,
                    gone: false,
                });
            }
            "Add Gutter".to_owned()
        } else {
            for mark in &mut marks {
                if eaves.on_stretch(&hit, mark.at) {
                    mark.gone = true;
                }
            }
            "Remove Gutter".to_owned()
        };
        self.gutter_step(plan, roof, Some("ByHand"), true, marks, label);
    }

    /// The Downspout tool's click (`from` and `to` the same) or drag:
    /// a click on a downspout takes it off, one on a gutter adds one
    /// there; a drag from a downspout moves it to the gutter under `to`.
    /// One undo step; a roof that wasn't placed by hand is from then on.
    pub(super) fn downspout_click(&mut self, plan: InstanceId, from: Ray, to: Ray) {
        if self.playing() {
            return;
        }
        let Some(eaves) = Eaves::of(&self.world, plan) else {
            return;
        };
        let Some(hit) = eaves.under(from) else {
            return;
        };
        let mut marks = self.by_hand_marks(&eaves, hit.roof);
        let roof = eaves.roofs[hit.roof].0.id;
        let grabbed = marks
            .iter()
            .enumerate()
            .filter(|(_, m)| m.class == ClassName::PlanDownspout)
            .map(|(i, m)| (i, m.at.distance(hit.at)))
            .filter(|&(_, d)| d <= GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let label = match (grabbed, from == to) {
            (Some(i), true) => {
                marks[i].gone = true;
                "Remove Downspout"
            }
            (Some(i), false) => {
                let Some(target) = eaves.under(to).filter(|t| t.roof == hit.roof) else {
                    return;
                };
                marks[i].at = target.at;
                "Move Downspout"
            }
            (None, true) => {
                let guttered = marks
                    .iter()
                    .any(|m| m.class == ClassName::PlanGutter && eaves.on_stretch(&hit, m.at));
                if !guttered {
                    return;
                }
                marks.push(Mark {
                    id: None,
                    class: ClassName::PlanDownspout,
                    at: hit.at,
                    gone: false,
                });
                "Add Downspout"
            }
            (None, false) => return,
        };
        self.gutter_step(plan, roof, Some("ByHand"), true, marks, label.to_owned());
    }

    /// One undo step: `roof`'s GutterLayout (if any) and Gutters set, the
    /// new `marks` put in `plan`, the gone ones taken out and the moved
    /// ones' Points set.
    fn gutter_step(
        &mut self,
        plan: InstanceId,
        roof: InstanceId,
        layout: Option<&str>,
        on: bool,
        marks: Vec<Mark>,
        label: String,
    ) {
        let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
        let mut properties = Vec::new();
        let mut set = |world: &mut World, id: InstanceId, name: &str, value: Value| {
            if world.get(id).and_then(|i| i.property(name)) == Some(&value) {
                return;
            }
            let before = history::snapshot(world, id);
            let _ = world.set_property(id, name, value);
            properties.extend(super::texture_set::property_changes(
                id,
                before,
                history::snapshot(world, id),
            ));
        };
        if let Some(layout) = layout {
            let value = Value::EnumItem(EnumItem {
                enum_name: ENUM.to_owned(),
                item: layout.to_owned(),
            });
            set(&mut self.world, roof, LAYOUT, value);
        }
        set(&mut self.world, roof, "Gutters", Value::Bool(on));
        let mut moves = Vec::new();
        for mark in marks {
            match (mark.id, mark.gone) {
                (Some(id), true) => {
                    let Some(index) = self
                        .world
                        .get(plan)
                        .and_then(|p| p.children().iter().position(|&c| c == id))
                    else {
                        continue;
                    };
                    let place = Place {
                        parent: plan,
                        index,
                    };
                    if history::put(&mut self.world, id, None).is_ok() {
                        moves.push(Move {
                            id,
                            before: Some(place),
                            after: None,
                        });
                    }
                }
                (Some(id), false) => set(&mut self.world, id, "Point", point(mark.at)),
                (None, true) => {}
                (None, false) => {
                    let base = if mark.class == ClassName::PlanGutter {
                        "Gutter"
                    } else {
                        "Downspout"
                    };
                    let name = tree::unique_name(&self.world, plan, base);
                    let id = self.new_plan_item(mark.class, &name, vec![("Point", point(mark.at))]);
                    let index = self.world.get(plan).map_or(0, |p| p.children().len());
                    let place = Place {
                        parent: plan,
                        index,
                    };
                    if history::put(&mut self.world, id, Some(place)).is_ok() {
                        moves.push(Move {
                            id,
                            before: None,
                            after: Some(place),
                        });
                    } else {
                        let _ = self.world.destroy(id);
                    }
                }
            }
        }
        if moves.is_empty() && properties.is_empty() {
            return;
        }
        self.history
            .record_tree_and_properties(&mut self.world, label, moves, properties);
        self.generate_frame();
    }
}
