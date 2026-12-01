//! `game:GetService("PathService")` (engineering audit EA05-09): scripts
//! ask the game's one navigation mesh (the one NavigationAgents and
//! Humanoids' `MoveTo` walk on, roadmap M13) for a path, to plan a patrol,
//! check that a target can be reached, price a route, draw it, or move an
//! NPC of their own.
//!
//! `PathService:CreatePath()` makes a `Path`. `path:Compute(from, to)`
//! finds the walk at once on the mesh as it stands (built on the first
//! call), and `path:GetWaypoints()` lists its corners. While a computed
//! path is kept, each mesh rebuild checks it again: `path.Blocked` fires
//! when a stretch of it can't be walked any more (an anchored door slid
//! across it) and `path.Unblocked` when it can again. A path nothing
//! holds is forgotten, handlers and all; `path:Destroy()` forgets one
//! sooner.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use axcenity_core::Vector3;
use axcenity_nav::{NavMesh, PathError, SharedNavMesh};
use axcenity_script::system::{self, GameSystem, LuaVector3, type_name};
use axcenity_script::{ScriptRuntime, lent_world};
use mlua::{
    AnyUserData, FromLua, IntoLua, Lua, MetaMethod, UserData, UserDataFields, UserDataMethods,
    Value,
};

/// The kind of object a `Path`'s signals belong to.
const PATH: &str = "Path";

/// The PathService system: the service on both sides and the step that
/// checks kept paths against each rebuilt mesh.
#[derive(Default)]
pub struct PathService {
    nav: Rc<RefCell<Nav>>,
}

/// The mesh paths are found on, shared by both sides.
#[derive(Default)]
struct Nav {
    mesh: SharedNavMesh,
    /// True once the host shares the game's mesh, whose owner steps its
    /// clock. Until then this system steps the clock of its own.
    shared: bool,
    /// The game time the clock was last stepped to.
    seen: f64,
}

/// The [`Nav`] in each side's app data, for the service's methods.
#[derive(Clone)]
struct NavHandle(Rc<RefCell<Nav>>);

impl NavHandle {
    /// The mesh, brought up to date. The World must be lent.
    fn mesh(&self, lua: &Lua) -> mlua::Result<(std::sync::Arc<NavMesh>, u64)> {
        let world = lent_world(lua)?;
        let state = self.0.borrow().mesh.refresh(&world, &system::assets(lua));
        Ok((state.mesh, state.generation))
    }
}

/// Where a path stands, as `path.Status` says.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    NotComputed,
    Success,
    NoPath,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::NotComputed => "NotComputed",
            Status::Success => "Success",
            Status::NoPath => "NoPath",
        }
    }
}

struct PathData {
    /// Its number, for its signals.
    id: u64,
    status: Status,
    /// Why there's no path, when `status` is `NoPath`.
    reason: Option<PathError>,
    waypoints: Vec<Vector3>,
    /// The mesh it was last checked against.
    generation: u64,
    /// True while a stretch of it can't be walked.
    blocked: bool,
}

/// A `Path`, as scripts see it. Clones are the same path.
#[derive(Clone)]
struct LuaPath(Rc<RefCell<PathData>>);

/// The paths made on one side, which the step checks while something
/// holds them.
#[derive(Default)]
struct Paths {
    next: u64,
    /// Each path by its number.
    live: Vec<(u64, Weak<RefCell<PathData>>)>,
}

/// The service, as scripts see it.
#[derive(Clone, Copy)]
struct LuaPathService;

fn vector_arg(lua: &Lua, value: Value, call: &str) -> mlua::Result<Vector3> {
    LuaVector3::from_lua(value.clone(), lua)
        .map(|v| v.0)
        .map_err(|_| {
            mlua::Error::runtime(format!(
                "{call} needs a Vector3, not a {}",
                type_name(lua, &value)
            ))
        })
}

fn nav(lua: &Lua) -> mlua::Result<NavHandle> {
    lua.app_data_ref::<NavHandle>()
        .map(|nav| nav.clone())
        .ok_or_else(|| mlua::Error::runtime("PathService isn't available"))
}

impl UserData for LuaPathService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("CreatePath", |lua, _, ()| {
            let mut paths = lua
                .app_data_mut::<Paths>()
                .ok_or_else(|| mlua::Error::runtime("PathService isn't available"))?;
            paths.next += 1;
            let id = paths.next;
            let path = Rc::new(RefCell::new(PathData {
                id,
                status: Status::NotComputed,
                reason: None,
                waypoints: Vec::new(),
                generation: 0,
                blocked: false,
            }));
            paths.live.push((id, Rc::downgrade(&path)));
            Ok(LuaPath(path))
        });
        methods.add_method("IsReachable", |lua, _, (from, to): (Value, Value)| {
            let from = vector_arg(lua, from, "PathService:IsReachable")?;
            let to = vector_arg(lua, to, "PathService:IsReachable")?;
            let (mesh, _) = nav(lua)?.mesh(lua)?;
            Ok(mesh.connected(from, to))
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("PathService"));
    }
}

impl UserData for LuaPath {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("Status", |_, this| Ok(this.0.borrow().status.name()));
        fields.add_field_method_get("Reason", |_, this| {
            Ok(this.0.borrow().reason.map(|reason| match reason {
                PathError::StartOffMesh => "StartOffMesh",
                PathError::DestinationOffMesh => "DestinationOffMesh",
                PathError::NotConnected => "NotConnected",
            }))
        });
        fields.add_field_method_get("Blocked", |_, this| {
            Ok(system::object_signal(PATH, this.0.borrow().id, "Blocked"))
        });
        fields.add_field_method_get("Unblocked", |_, this| {
            Ok(system::object_signal(PATH, this.0.borrow().id, "Unblocked"))
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Compute", |lua, this, (from, to): (Value, Value)| {
            let from = vector_arg(lua, from, "path:Compute")?;
            let to = vector_arg(lua, to, "path:Compute")?;
            let (mesh, generation) = nav(lua)?.mesh(lua)?;
            let mut path = this.0.borrow_mut();
            path.generation = generation;
            path.blocked = false;
            match mesh.find_path(from, to) {
                Ok(waypoints) => {
                    path.status = Status::Success;
                    path.reason = None;
                    path.waypoints = waypoints;
                }
                Err(reason) => {
                    path.status = Status::NoPath;
                    path.reason = Some(reason);
                    path.waypoints.clear();
                }
            }
            Ok(path.status.name())
        });
        methods.add_method("GetWaypoints", |lua, this, ()| {
            let path = this.0.borrow();
            lua.create_sequence_from(path.waypoints.iter().map(|&point| LuaVector3(point)))
        });
        methods.add_method("Destroy", |lua, this, ()| {
            let id = {
                let mut path = this.0.borrow_mut();
                path.status = Status::NotComputed;
                path.reason = None;
                path.waypoints.clear();
                path.blocked = false;
                path.id
            };
            if let Some(mut paths) = lua.app_data_mut::<Paths>() {
                paths.live.retain(|(live, _)| *live != id);
            }
            system::forget_object(lua, PATH, id);
            Ok(())
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("Path"));
    }
}

impl GameSystem for PathService {
    fn services(&self) -> &'static [&'static str] {
        &["PathService"]
    }

    fn service(&self, lua: &Lua, _name: &str) -> mlua::Result<Value> {
        LuaPathService.into_lua(lua)
    }

    fn type_name(&self, data: &AnyUserData) -> Option<&'static str> {
        if data.is::<LuaPathService>() {
            Some("PathService")
        } else if data.is::<LuaPath>() {
            Some("Path")
        } else {
            None
        }
    }

    fn added(&self, lua: &Lua) {
        lua.set_app_data(NavHandle(Rc::clone(&self.nav)));
        lua.set_app_data(Paths::default());
    }

    fn step(&self, lua: &Lua) {
        self.advance(lua);
        if let Err(err) = check_paths(lua, &NavHandle(Rc::clone(&self.nav))) {
            system::report_error(lua, &err);
        }
    }
}

impl PathService {
    /// Steps the clock of a mesh of its own to the game time, once for
    /// both sides (each side's step sees the same time).
    fn advance(&self, lua: &Lua) {
        let mut nav = self.nav.borrow_mut();
        if nav.shared {
            return;
        }
        let now = system::now(lua);
        if now > nav.seen {
            nav.mesh.advance((now - nav.seen) as f32);
            nav.seen = now;
        }
    }
}

/// The 1-based number of the first waypoint that can't be reached from
/// the one before it on `mesh`, or `None` when the whole path can be
/// walked.
fn first_blocked(mesh: &NavMesh, waypoints: &[Vector3]) -> Option<usize> {
    waypoints
        .windows(2)
        .position(|pair| !mesh.walkable_line(pair[0], pair[1]))
        .map(|stretch| stretch + 2)
}

/// Forgets the paths nothing holds, then checks the computed ones against
/// a rebuilt mesh, firing `Blocked` and `Unblocked` where that changed
/// them. Looks at the mesh only while some path is waiting to be checked.
fn check_paths(lua: &Lua, nav: &NavHandle) -> mlua::Result<()> {
    let (held, gone) = {
        let Some(mut paths) = lua.app_data_mut::<Paths>() else {
            return Ok(());
        };
        let mut gone = Vec::new();
        let mut held = Vec::new();
        paths.live.retain(|(id, live)| match live.upgrade() {
            Some(path) => {
                held.push(path);
                true
            }
            None => {
                gone.push(*id);
                false
            }
        });
        (held, gone)
    };
    // A path nothing holds can't have a handler that holds it: drop the
    // rest of its handlers.
    for id in gone {
        system::forget_object(lua, PATH, id);
    }
    let watched: Vec<Rc<RefCell<PathData>>> = held
        .into_iter()
        .filter(|path| path.borrow().status == Status::Success)
        .collect();
    if watched.is_empty() {
        return Ok(());
    }
    let (mesh, generation) = nav.mesh(lua)?;
    let mut fires = Vec::new();
    for path in &watched {
        let mut path = path.borrow_mut();
        if path.generation == generation {
            continue;
        }
        path.generation = generation;
        match first_blocked(&mesh, &path.waypoints) {
            Some(index) if !path.blocked => {
                path.blocked = true;
                fires.push((path.id, "Blocked", Some(index)));
            }
            None if path.blocked => {
                path.blocked = false;
                fires.push((path.id, "Unblocked", None));
            }
            _ => {}
        }
    }
    for (id, event, index) in fires {
        system::fire_object(lua, PATH, id, event, index);
    }
    Ok(())
}

/// Has scripts' paths found on `nav`, the game's one navigation mesh,
/// whose owner steps its clock (`crate::share_nav_mesh`).
pub(crate) fn share_nav_mesh(runtime: &ScriptRuntime, nav: SharedNavMesh) {
    if let Some(system) = runtime.system::<PathService>() {
        let mut own = system.nav.borrow_mut();
        own.mesh = nav;
        own.shared = true;
    }
}
