//! Quick Building's houses: whole floor plan houses, each in one of the
//! floor plan styles (`floor_plan::STYLES`), with walls, rooms, doors at
//! the front and back, windows on every side, a porch, stairs up to any
//! level above and a roof. One click puts one in front of the camera, and
//! from then on it's a floor plan like any other, edited with the Floor
//! Plan tools. (The BuildingGenerator Quick Building used to insert stays
//! as it was, for scripts, saved projects and building along a Spline.)
//!
//! A house is made of plan items alone, so it opens in any editor that
//! knows them; it uses only pieces that look finished (coordinator and
//! the architecture thread, 2026-12-29): door styles, a porch lantern,
//! grilles, a chimney and a sectional garage door, but no stained glass on
//! the street side, no meter at the front and no balconies or bay windows
//! yet.
//!
//! Plans are in units (1 unit = 0.35 m): X across, Y deep. Every house's
//! front is its wall along Y = its depth, which faces +Z in the world,
//! running from X = its width back to 0, so an opening's Offset there
//! counts from the right-hand corner seen from the street.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use axcenity_locale::tr_key;
use axcenity_procedural::floor_plan::{PRESETS, Plan, STYLES, Style};

/// One of Quick Building's houses.
pub(crate) struct QuickHouse {
    /// Its name, also the plan's.
    pub(crate) name: &'static str,
    /// The floor plan style it's in (a `Style::name`).
    style: &'static str,
    /// What it is, in a sentence (its card's tip).
    pub(crate) about: &'static str,
    /// Units its floor stands over the ground, on its foundation: 0.7 m
    /// ([`FLOOR_UP`]) with steps up to its porch, or a step for a house
    /// with a garage, whose door is at the drive.
    pub(crate) floor_up: f32,
    /// Lays out its plan.
    lay_out: fn(&mut House),
}

/// Quick Building's houses, in the order its menu shows them.
pub(crate) const HOUSES: &[QuickHouse] = &[
    QuickHouse {
        name: tr_key("Brick Cottage"),
        style: "Brick Cottage",
        about: tr_key(
            "A one-storey red brick cottage with a slate gable roof, a chimney, a small porch over a Craftsman front door and a back door.",
        ),
        floor_up: FLOOR_UP,
        lay_out: brick_cottage,
    },
    QuickHouse {
        name: tr_key("Farmhouse"),
        style: "Farmhouse",
        about: tr_key(
            "A two-storey white farmhouse with a porch the width of its front, a metal gable roof, stairs inside and a back door.",
        ),
        floor_up: FLOOR_UP,
        lay_out: farmhouse,
    },
    QuickHouse {
        name: tr_key("Classic House"),
        style: "Classic",
        about: tr_key(
            "A two-storey house in pale lap siding, its windows in even rows either side of a black six-panel front door, under a hipped roof.",
        ),
        floor_up: FLOOR_UP,
        lay_out: classic,
    },
    QuickHouse {
        name: tr_key("Modern House"),
        style: "Modern",
        about: tr_key(
            "A two-storey white box with a flat roof, big windows, a garage door and a walnut front door under a concrete porch.",
        ),
        floor_up: 0.5,
        lay_out: modern,
    },
    QuickHouse {
        name: tr_key("Stone Lodge"),
        style: "Stone Lodge",
        about: tr_key(
            "A wide one-storey stone lodge with a hipped shake roof, a chimney, a deck along its front and wide windows either side of its door.",
        ),
        floor_up: FLOOR_UP,
        lay_out: stone_lodge,
    },
];

impl QuickHouse {
    /// Its style.
    pub(crate) fn style(&self) -> &'static Style {
        STYLES
            .iter()
            .find(|style| style.name == self.style)
            .expect("every quick house is in a floor plan style")
    }

    /// Makes it in `world`: its ground floor's plan (named as the house)
    /// with its corner nearest the world's origin over `ground` and its
    /// floor `floor_up` above it, standing on its foundation, every
    /// level above inside it, in its style. Not parented: whoever makes it
    /// puts it in the Workspace.
    pub(crate) fn make(&self, world: &mut World, ground: Vector3) -> InstanceId {
        self.make_turned(world, ground, 0.0)
    }

    /// [`make`](Self::make), turned `degrees` round its corner over
    /// `ground` (a plan's `Orientation`: 90 faces its front, +Z, to +X).
    pub(crate) fn make_turned(
        &self,
        world: &mut World,
        ground: Vector3,
        degrees: f32,
    ) -> InstanceId {
        let at = Vector3::new(ground.x, ground.y + self.floor_up, ground.z);
        let plan = world
            .create(ClassName::FloorPlan)
            .expect("FloorPlan is creatable");
        let _ = world.set_name(plan, self.name);
        let _ = world.set_property(plan, "Position", Value::Vector3(at));
        let style = self.style();
        apply(world, plan, style, &[]);
        // A house's storey (2.7 m), one storey or two, as a new plan's.
        let _ = world.set_property(
            plan,
            "WallHeight",
            Value::Number(super::floor_plans::NEW_WALL_HEIGHT),
        );
        let mut house = House {
            world,
            plan,
            style,
            at,
        };
        (self.lay_out)(&mut house);
        // Each level stands straight over the corner, so turning every
        // plan round it keeps them on one another.
        if degrees != 0.0 {
            let turn = Value::Vector3(Vector3::new(0.0, degrees, 0.0));
            for id in std::iter::once(plan).chain(world.descendants(plan)) {
                if world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::FloorPlan)
                {
                    let _ = world.set_property(id, "Orientation", turn.clone());
                }
            }
        }
        plan
    }

    /// Units it covers across and deep: its walls' (the porch reaches
    /// further out in front).
    pub(crate) fn size(&self) -> (f32, f32) {
        let mut world = World::new();
        let plan = self.make(&mut world, Vector3::new(0.0, 0.0, 0.0));
        let Some(plan) = Plan::of(&world, plan) else {
            return (0.0, 0.0);
        };
        plan.walls
            .iter()
            .flat_map(|wall| [wall.start, wall.end])
            .fold((0.0_f32, 0.0_f32), |(x, y), p| (x.max(p.x), y.max(p.y)))
    }
}

/// House `index` made alone on a lawn (an anchored slab, its top at Y =
/// 0, which the house's foundation and porch steps reach down to), as
/// Quick Building puts one on the ground: for its picture, and tests.
pub(crate) fn on_a_lawn(index: usize) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = HOUSES[index].make(&mut world, Vector3::new(0.0, 0.0, 0.0));
    let workspace = world.workspace();
    world.set_parent(plan, Some(workspace)).expect("a new plan");
    let lawn = world.create(ClassName::Part).expect("Part is creatable");
    let _ = world.set_name(lawn, "Lawn");
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ("Size", Value::Vector3(Vector3::new(2000.0, 1.0, 2000.0))),
        ("Anchored", Value::Bool(true)),
        ("CastShadow", Value::Bool(false)),
        ("Material", Value::Material(axcenity_core::Material::Fabric)),
        (
            "Color",
            Value::Color3(axcenity_core::Color3::new(0.36, 0.5, 0.26)),
        ),
    ] {
        world
            .set_property(lawn, name, value)
            .expect("a part has it");
    }
    world.set_parent(lawn, Some(workspace)).expect("a new part");
    (world, plan)
}

/// A camera on the street in front of the house in `world` (one
/// [`on_a_lawn`]), a little to its left, at a person's eye height, far
/// enough back that the whole house fits a picture `size` across.
pub(crate) fn street_camera(world: &World, size: (u32, u32)) -> axcenity_render::Camera {
    use axcenity_render::glam::{Vec2, Vec3};
    let (mut low, mut high) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for id in world.descendants(world.workspace()) {
        let Some(plan) = Plan::of(world, id) else {
            continue;
        };
        for wall in &plan.walls {
            for point in [wall.start, wall.end] {
                let foot = plan.to_world(point, 0.0);
                low = low.min(foot);
                high = high.max(plan.to_world(point, wall.height));
            }
        }
    }
    // The lawn's top: the house stands on it.
    low.y = 0.0;
    let fov = 35.0_f32;
    let tan = (fov.to_radians() / 2.0).tan();
    let aspect = size.0 as f32 / size.1 as f32;
    // What has to be in the picture: the walls' corners, the porch and
    // steps along the front (9 out), and the roof's ridge over the
    // middle, up to half the depth over the walls (a steep gable).
    let middle_z = (low.z + high.z) / 2.0;
    let ridge = high.y + (high.z - low.z) * 0.5;
    let mut points = Vec::new();
    for x in [low.x, high.x] {
        for z in [low.z, high.z] {
            points.push(Vec3::new(x, 0.0, z));
            points.push(Vec3::new(x, high.y, z));
        }
        points.push(Vec3::new(x, 0.0, high.z + 9.0));
        points.push(Vec3::new(x, ridge, middle_z));
    }
    // From the front left and a little above eye height, the same angle
    // for every house, as close as lets it fill about 80% of the
    // picture's width or height, in its middle.
    let direction = Vec3::new(-0.42, 0.16, 1.0).normalize();
    // Where `points` reach across the picture (-1 to 1 each way) from an
    // eye `reach` back from `target`.
    let reach_of = |target: Vec3, reach: f32| {
        let eye = target + direction * reach;
        let forward = (target - eye).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let (mut low, mut high) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
        for &point in &points {
            let to = point - eye;
            let ahead = to.dot(forward);
            let at = Vec2::new(
                to.dot(right) / ahead / (tan * aspect),
                to.dot(up) / ahead / tan,
            );
            low = low.min(at);
            high = high.max(at);
        }
        (low, high, right, up)
    };
    let span = (high - low).length();
    let mut target = (low + high) / 2.0;
    let mut reach = span * 2.0;
    for _ in 0..4 {
        let (mut near, mut far) = (span * 0.6, span * 6.0);
        for _ in 0..40 {
            let half = (near + far) / 2.0;
            let (a, b, ..) = reach_of(target, half);
            if (b - a).max_element() / 2.0 > 0.8 {
                near = half;
            } else {
                far = half;
            }
        }
        reach = far;
        // Moved so what it shows is in the picture's middle.
        let (a, b, right, up) = reach_of(target, reach);
        let off = (a + b) / 2.0;
        target += right * off.x * tan * aspect * reach + up * off.y * tan * reach;
    }
    let middle = target;
    axcenity_render::Camera {
        position: middle + direction * reach,
        look_at: middle,
        fov_y_degrees: fov,
    }
}

/// Units a house's floor stands over the ground (0.7 m): on its
/// foundation, with its porch's deck at the floor and steps down to the
/// grass, as a house is built.
const FLOOR_UP: f32 = 2.0;

/// Sets `style`'s settings for it on `id`, then `own` over them.
fn apply(world: &mut World, id: InstanceId, style: &Style, own: &[(&'static str, Value)]) {
    for (name, value) in own {
        let _ = world.set_property(id, name, value.clone());
    }
    let settings = world
        .get(id)
        .map(|instance| style.settings_of(instance))
        .unwrap_or_default();
    for (name, value) in settings {
        if !own.iter().any(|(own, _)| *own == name) {
            let _ = world.set_property(id, name, value);
        }
    }
}

fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn v2(x: f32, y: f32) -> Value {
    Value::Vector2(Vector2::new(x, y))
}

/// The walls of a rectangle `width` by `depth`, by side.
#[derive(Clone, Copy)]
struct Walls {
    /// Along Y = 0, from X = 0 to `width`: the back.
    back: InstanceId,
    /// Along X = `width`, from Y = 0 to `depth`: the right side, seen
    /// from the street.
    right: InstanceId,
    /// Along Y = `depth`, from X = `width` to 0: the front.
    front: InstanceId,
    /// Along X = 0, from Y = `depth` to 0: the left side.
    left: InstanceId,
}

/// A plan being laid out: one level of a house.
struct House<'w> {
    world: &'w mut World,
    plan: InstanceId,
    style: &'static Style,
    /// Where its plan's origin is in the world.
    at: Vector3,
}

impl House<'_> {
    /// A plan item of `class` in this level, with `own` settings over its
    /// style's.
    fn item(&mut self, class: ClassName, own: &[(&'static str, Value)]) -> InstanceId {
        let id = self.world.create(class).expect("plan items are creatable");
        apply(self.world, id, self.style, own);
        let _ = self.world.set_parent(id, Some(self.plan));
        id
    }

    fn wall(&mut self, from: (f32, f32), to: (f32, f32)) -> InstanceId {
        self.item(
            ClassName::PlanWall,
            &[("Start", v2(from.0, from.1)), ("End", v2(to.0, to.1))],
        )
    }

    /// Its outside walls, `width` by `depth`.
    fn outside(&mut self, width: f32, depth: f32) -> Walls {
        Walls {
            back: self.wall((0.0, 0.0), (width, 0.0)),
            right: self.wall((width, 0.0), (width, depth)),
            front: self.wall((width, depth), (0.0, depth)),
            left: self.wall((0.0, depth), (0.0, 0.0)),
        }
    }

    fn opening(&mut self, wall: InstanceId, offset: f32, own: &[(&'static str, Value)]) {
        let mut all = vec![
            ("Wall", Value::Instance(Some(wall))),
            ("Offset", Value::Number(f64::from(offset))),
        ];
        all.extend(own.iter().cloned());
        self.item(ClassName::PlanOpening, &all);
    }

    /// A window `width` wide, its middle `offset` along `wall`, as tall
    /// and as high up as the Window tool's first (Double Hung); its style
    /// says how it opens and how its glass is split.
    fn window(&mut self, wall: InstanceId, offset: f32, width: f32) {
        let mut own = vec![
            ("Kind", enum_item("PlanOpeningKind", "Window")),
            ("Width", Value::Number(f64::from(width))),
        ];
        own.extend(
            preset("Double Hung")
                .properties()
                .into_iter()
                .filter(|(name, _)| matches!(*name, "Height" | "Sill")),
        );
        // Curtains, a blind or neither, as a lived-in house's windows.
        own.push(("Dressing", enum_item("PlanWindowDressing", "Mixed")));
        self.opening(wall, offset, &own);
    }

    /// A front door in `style` (a `PlanDoorStyle`), full height (the
    /// Panel Door preset's size, no sill), with a lantern by it and a
    /// stoop down to the ground where there's no porch. With `surround`,
    /// a Colonial door's: a transom over it, flat casing round it and a
    /// Cap over that (a style's taller crown wouldn't fit under a 2.7 m
    /// storey's top).
    fn front_door(&mut self, wall: InstanceId, offset: f32, style: &str, surround: bool) {
        let mut own = preset("Panel Door").properties();
        if surround {
            let door = preset("Panel Door");
            own.retain(|(name, _)| *name != "Height");
            own.push((
                "Height",
                Value::Number(f64::from(
                    door.height + axcenity_procedural::floor_plan::TRANSOM,
                )),
            ));
            own.push(("Transom", Value::Number(super::floor_plans::NEW_TRANSOM)));
            own.push(("Casing", enum_item("PlanCasing", "Flat")));
            own.push(("HeadStyle", enum_item("PlanOpeningHead", "Cap")));
        }
        own.push(("DoorStyle", enum_item("PlanDoorStyle", style)));
        own.push(("PorchLight", enum_item("PlanPorchLight", "Lantern")));
        own.push(("Stoop", Value::Bool(true)));
        self.opening(wall, offset, &own);
    }

    /// A plain back door, half glazed, with a lantern by it and a stoop
    /// down to the ground.
    fn back_door(&mut self, wall: InstanceId, offset: f32) {
        let glazed = preset("Glazed Door");
        let mut own = glazed.properties();
        own.push(("PorchLight", enum_item("PlanPorchLight", "Lantern")));
        own.push(("Stoop", Value::Bool(true)));
        self.opening(wall, offset, &own);
    }

    /// A single sectional garage door, with a row of windows if `windows`.
    fn garage_door(&mut self, wall: InstanceId, offset: f32, windows: bool) {
        let mut own = preset("Garage Door").properties();
        own.push(("GarageWindows", Value::Bool(windows)));
        self.opening(wall, offset, &own);
    }

    fn room(&mut self, x: f32, y: f32) {
        self.item(ClassName::PlanRoom, &[("Point", v2(x, y))]);
    }

    fn roof(&mut self) {
        self.item(ClassName::PlanRoof, &[]);
    }

    /// A porch along the front from X = `from` to `to` (`from` the
    /// larger, as the front wall runs), `depth` out from it.
    fn porch(&mut self, front_y: f32, from: f32, to: f32, depth: f32) {
        let flat_roof = self.style.roof().iter().any(|(name, value)| {
            *name == "Shape" && matches!(value, Value::EnumItem(shape) if shape.item == "Flat")
        });
        let mut own = vec![
            ("Start", v2(from, front_y)),
            ("End", v2(to, front_y)),
            ("Depth", Value::Number(f64::from(depth))),
            ("PostWidth", Value::Number(0.6)),
            ("PostSpacing", Value::Number(12.0)),
        ];
        if flat_roof {
            own.push(("RoofPitch", Value::Number(0.0)));
        }
        self.item(ClassName::PlanPorch, &own);
    }

    fn chimney(&mut self, x: f32, y: f32) {
        self.item(
            ClassName::PlanChimney,
            &super::floor_plans::new_chimney(v2(x, y)),
        );
    }

    /// A chimney in the walls' own cladding (a stone house's stone).
    fn chimney_in_walls(&mut self, x: f32, y: f32) {
        let plan = self.world.get(self.plan);
        let from = |name: &str| plan.and_then(|plan| plan.property(name).cloned());
        let mut own = super::floor_plans::new_chimney(v2(x, y));
        for (to, from_name) in [
            ("Material", "CladdingMaterial"),
            ("MaterialVariant", "CladdingMaterialVariant"),
            ("Color", "CladdingColor"),
        ] {
            if let Some(value) = from(from_name) {
                own.push((to, value));
            }
        }
        self.item(ClassName::PlanChimney, &own);
    }

    /// Straight stairs from `from` (the middle of the bottom step) up to
    /// `to`.
    fn stairs(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.item(
            ClassName::PlanStair,
            &[("Start", v2(from.0, from.1)), ("End", v2(to.0, to.1))],
        );
    }

    /// The level above: a FloorPlan inside this one, on its walls, in the
    /// same style (as the Floor Plan panel's Add Level makes one).
    fn level_above(&mut self, name: &str) -> House<'_> {
        let (height, floor) = self
            .world
            .get(self.plan)
            .map(|plan| {
                let number = |name| match plan.property(name) {
                    Some(Value::Number(n)) => *n as f32,
                    _ => 0.0,
                };
                (number("WallHeight"), number("FloorThickness"))
            })
            .unwrap_or((10.0, 1.0));
        let at = Vector3::new(self.at.x, self.at.y + height + floor, self.at.z);
        let level = self
            .world
            .create(ClassName::FloorPlan)
            .expect("FloorPlan is creatable");
        let _ = self.world.set_name(level, name);
        // On the walls below: no plinth or footing of its own, which
        // would be a band of stone or concrete round the house at its
        // floor.
        apply(
            self.world,
            level,
            self.style,
            &[
                ("Position", Value::Vector3(at)),
                ("PlinthHeight", Value::Number(0.0)),
                ("Foundation", Value::Bool(false)),
            ],
        );
        let _ = self.world.set_parent(level, Some(self.plan));
        House {
            world: self.world,
            plan: level,
            style: self.style,
            at,
        }
    }
}

/// The opening preset called `name`.
fn preset(name: &str) -> &'static axcenity_procedural::floor_plan::Preset {
    PRESETS
        .iter()
        .find(|preset| preset.name == name)
        .expect("a built-in opening preset")
}

// The layouts. Front openings are placed by X across the front (0 on
// the left seen from the street); `front` turns that into an Offset
// along the front wall, which runs from the right. A porch's posts stand
// at its ends and evenly between them, an odd number of bays, so each
// porch is centred on its door and the windows behind it sit in the
// middles of its other bays.

/// The Offset along a front wall `width` long of X across it.
fn front(width: f32, x: f32) -> f32 {
    width - x
}

/// 32 by 20, one storey: two rooms, the front door in the left-hand one
/// under a one-bay porch, a window either side of it and one in the
/// right-hand room, a chimney on the right-hand side.
fn brick_cottage(house: &mut House) {
    let (width, depth) = (32.0, 20.0);
    let walls = house.outside(width, depth);
    house.wall((21.0, 0.0), (21.0, depth));
    house.window(walls.front, front(width, 3.0), 3.5);
    house.front_door(walls.front, front(width, 9.5), "Craftsman", false);
    house.porch(depth, 13.0, 6.0, 5.0);
    // Far enough from the porch's post that the post, a porch's depth
    // in front of the wall, doesn't stand in front of it from the street.
    house.window(walls.front, front(width, 17.5), 3.5);
    house.window(walls.front, front(width, 26.5), 4.0);
    for offset in [6.0, 14.0] {
        house.window(walls.left, offset, 4.0);
    }
    house.window(walls.right, 6.0, 4.0);
    house.window(walls.back, 7.0, 4.0);
    house.back_door(walls.back, 24.5);
    house.chimney(width - 2.0, 13.0);
    house.room(9.0, 10.0);
    house.room(26.0, 10.0);
    house.roof();
}

/// 36 by 24, two storeys: a porch the width of the front in three bays,
/// the door in the middle one and a window in each of the others, three
/// windows over them, stairs up beside the inside wall.
fn farmhouse(house: &mut House) {
    let (width, depth) = (36.0, 24.0);
    let walls = house.outside(width, depth);
    house.wall((22.0, 0.0), (22.0, depth));
    // The porch's bays: 0.5 to 35.5 in three of 11.5, posts at 0.8,
    // 12.3, 23.7 and 35.2. Each window is a little right of its bay's
    // middle: seen from the front left, a post 8 in front of the wall
    // stands about 3 to the right of where it is on the wall.
    let bays = [7.5, 30.5];
    for x in bays {
        house.window(walls.front, front(width, x), 4.0);
    }
    house.front_door(walls.front, front(width, 18.0), "SixPanel", true);
    house.porch(depth, width - 0.5, 0.5, 8.0);
    for offset in [7.0, 17.0] {
        house.window(walls.left, offset, 4.0);
        house.window(walls.right, offset, 4.0);
    }
    house.window(walls.back, 8.0, 4.0);
    house.back_door(walls.back, 28.0);
    house.stairs((25.0, 4.0), (25.0, 18.0));
    house.room(10.0, 12.0);
    house.room(29.0, 12.0);
    let mut upstairs = house.level_above("Upstairs");
    let walls = upstairs.outside(width, depth);
    upstairs.wall((22.0, 0.0), (22.0, depth));
    for x in bays.into_iter().chain([18.0]) {
        upstairs.window(walls.front, front(width, x), 4.0);
    }
    for offset in [7.0, 17.0] {
        upstairs.window(walls.left, offset, 4.0);
        upstairs.window(walls.right, offset, 4.0);
    }
    upstairs.window(walls.back, 8.0, 4.0);
    upstairs.window(walls.back, 28.0, 4.0);
    upstairs.room(10.0, 12.0);
    upstairs.room(29.0, 12.0);
    upstairs.roof();
}

/// 34 by 24, two storeys, even: the door in the middle under a one-bay
/// porch, two windows either side on both floors and one over the door.
fn classic(house: &mut House) {
    let (width, depth) = (34.0, 24.0);
    let walls = house.outside(width, depth);
    house.wall((13.0, 0.0), (13.0, depth));
    house.wall((21.0, 0.0), (21.0, depth));
    let sides = [4.5, 9.5, 24.5, 29.5];
    for x in sides {
        house.window(walls.front, front(width, x), 3.5);
    }
    house.front_door(walls.front, front(width, 17.0), "SixPanel", true);
    house.porch(depth, 20.5, 13.5, 5.0);
    for offset in [7.0, 17.0] {
        house.window(walls.left, offset, 3.5);
        house.window(walls.right, offset, 3.5);
    }
    house.window(walls.back, 6.0, 3.5);
    house.window(walls.back, 28.0, 3.5);
    house.back_door(walls.back, 17.0);
    // Up the hall's left side from the back towards the front door.
    house.stairs((15.0, 4.0), (15.0, 17.0));
    house.room(6.0, 12.0);
    house.room(17.0, 12.0);
    house.room(28.0, 12.0);
    let mut upstairs = house.level_above("Upstairs");
    let walls = upstairs.outside(width, depth);
    upstairs.wall((13.0, 0.0), (13.0, depth));
    upstairs.wall((21.0, 0.0), (21.0, depth));
    for x in sides.into_iter().chain([17.0]) {
        upstairs.window(walls.front, front(width, x), 3.5);
    }
    for offset in [7.0, 17.0] {
        upstairs.window(walls.left, offset, 3.5);
        upstairs.window(walls.right, offset, 3.5);
    }
    upstairs.window(walls.back, 6.0, 3.5);
    upstairs.window(walls.back, 28.0, 3.5);
    upstairs.room(6.0, 12.0);
    upstairs.room(17.0, 12.0);
    upstairs.room(28.0, 12.0);
    upstairs.roof();
}

/// 36 by 22, two storeys, flat roofed: a single garage (2.1 m high) on
/// the right, the front door left of it under a one-bay porch clear of
/// it, a big window on the left.
fn modern(house: &mut House) {
    let (width, depth) = (36.0, 22.0);
    let walls = house.outside(width, depth);
    house.wall((24.0, 0.0), (24.0, depth));
    house.window(walls.front, front(width, 8.0), 9.0);
    house.front_door(walls.front, front(width, 19.5), "Flush", false);
    house.porch(depth, 23.0, 16.0, 5.0);
    house.garage_door(walls.front, front(width, 30.0), false);
    house.window(walls.left, 11.0, 9.0);
    house.window(walls.right, 11.0, 5.0);
    house.window(walls.back, 12.0, 9.0);
    house.back_door(walls.back, 30.0);
    house.stairs((21.0, 3.0), (21.0, 17.0));
    house.room(12.0, 11.0);
    house.room(30.0, 11.0);
    let mut upstairs = house.level_above("Upstairs");
    let walls = upstairs.outside(width, depth);
    upstairs.wall((18.0, 0.0), (18.0, depth));
    upstairs.window(walls.front, front(width, 9.0), 9.0);
    upstairs.window(walls.front, front(width, 27.0), 9.0);
    upstairs.window(walls.left, 11.0, 9.0);
    upstairs.window(walls.right, 11.0, 9.0);
    upstairs.window(walls.back, 9.0, 6.0);
    upstairs.window(walls.back, 27.0, 6.0);
    upstairs.room(9.0, 11.0);
    upstairs.room(27.0, 11.0);
    upstairs.roof();
}

/// 40 by 22, one storey: a deck along most of the front in three bays,
/// the door in the middle one and a wide window in each of the others, a
/// chimney in the walls' stone on the left.
fn stone_lodge(house: &mut House) {
    let (width, depth) = (40.0, 22.0);
    let walls = house.outside(width, depth);
    house.wall((25.0, 0.0), (25.0, depth));
    // The deck's bays: 3.5 to 36.5 in three of 10.8, posts at 3.8, 14.6,
    // 25.4 and 36.2; each window a little right of its bay's middle, as
    // the farmhouse's.
    for x in [10.2, 31.8] {
        house.window(walls.front, front(width, x), 5.0);
    }
    house.front_door(walls.front, front(width, 20.0), "Shaker", false);
    house.porch(depth, 36.5, 3.5, 7.0);
    house.window(walls.left, 6.0, 3.5);
    house.window(walls.left, 16.0, 3.5);
    house.window(walls.right, 7.0, 3.5);
    house.window(walls.right, 11.5, 3.5);
    house.window(walls.back, 10.0, 3.5);
    house.window(walls.back, 14.5, 3.5);
    house.back_door(walls.back, 32.0);
    house.chimney_in_walls(2.0, 11.0);
    house.room(11.0, 11.0);
    house.room(32.0, 11.0);
    house.roof();
}
