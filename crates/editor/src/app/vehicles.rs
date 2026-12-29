//! Make Drivable: a car Model becomes a vehicle a character can drive
//! (`editor_tools::vehicle`), as one undo step. A method of
//! [`super::EditorApp`].

use axcenity_editor_tools::vehicle::{self, MakeDrivable};

use super::*;

impl EditorApp {
    /// Makes the Model `id` drivable with the choices its name suggests
    /// (a Truck for a truck, else a Car), selects its driver's seat and
    /// says in Output what was made, or why it couldn't be.
    pub(super) fn make_drivable(&mut self, id: InstanceId) {
        let Some(name) = self.world.get(id).map(|model| model.name().to_owned()) else {
            return;
        };
        let options = MakeDrivable::for_model(&self.world, id);
        let before = self.world.clone();
        match vehicle::make_drivable(&mut self.world, id, &options) {
            Ok(made) => {
                self.history
                    .record_world(&mut self.world, format!("Make {name} Drivable"), before);
                self.history.seal();
                self.selection = vec![made.seat];
                self.selected = Some(made.seat);
                self.explorer.reveal(&self.world, made.seat);
                self.output.info(format!(
                    "{name} is drivable: a {} with {} wheels. Play, walk up to it and press \
                     Interact (E) to drive; W and S drive and brake, A and D steer, Space is \
                     the handbrake, E gets out. Its driving properties are on the DriverSeat.",
                    options.preset,
                    made.wheels.len(),
                ));
                if made.front_guessed {
                    self.output.warning(format!(
                        "Couldn't tell which end of {name} is the front, so it was taken to be \
                         -Z. If it drives backwards, undo, name the wheels with Front or Rear \
                         (Wheel_FL, Wheel_RR) and make it drivable again."
                    ));
                }
            }
            Err(why) => {
                // Nothing changed on failure, but put it back to be sure.
                self.world = before;
                self.output
                    .error(format!("Couldn't make {name} drivable. {}", why.0));
            }
        }
    }
}

/// Where a built-in vehicle's model files go in a project, by its name.
pub(crate) const VEHICLES_FOLDER: &str = "assets/vehicles";

/// The cabin's photographed maps (`assets/vehicles/textures/README.md`),
/// built in, by file name.
macro_rules! cabin_maps {
    ($($set:literal),*) => {
        &[$(
            (concat!($set, "_color.jpg"),
             include_bytes!(concat!("../../../../assets/vehicles/textures/", $set, "_color.jpg")).as_slice()),
            (concat!($set, "_normal.jpg"),
             include_bytes!(concat!("../../../../assets/vehicles/textures/", $set, "_normal.jpg")).as_slice()),
            (concat!($set, "_orm.jpg"),
             include_bytes!(concat!("../../../../assets/vehicles/textures/", $set, "_orm.jpg")).as_slice()),
        )*]
    };
}
pub(crate) const CABIN_MAPS: &[(&str, &[u8])] =
    cabin_maps!("car_carpet", "seat_fabric", "soft_grain");

/// Writes the model files of the built-in vehicle `vehicle` into
/// `project`'s `assets/vehicles/<Name>/`, its cabin's maps into the
/// `textures/` folder beside them (those it doesn't have yet: the same
/// vehicle always makes the same files), and returns that folder,
/// relative to the project.
pub(crate) fn write_vehicle_files(
    project: &std::path::Path,
    vehicle: &axcenity_procedural::vehicles::Vehicle,
) -> Result<String, String> {
    let folder = format!("{VEHICLES_FOLDER}/{}", vehicle.name);
    let full = project.join(&folder);
    std::fs::create_dir_all(&full).map_err(|e| e.to_string())?;
    for (name, bytes) in axcenity_procedural::vehicles::place::files(vehicle) {
        let path = full.join(name);
        if !path.exists() {
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        }
    }
    let maps = full.join(axcenity_procedural::vehicles::place::TEXTURES_FOLDER);
    std::fs::create_dir_all(&maps).map_err(|e| e.to_string())?;
    for name in axcenity_procedural::vehicles::place::texture_files() {
        let path = maps.join(&name);
        if path.exists() {
            continue;
        }
        let (_, bytes) = CABIN_MAPS
            .iter()
            .find(|(file, _)| *file == name)
            .ok_or_else(|| format!("the editor has no map {name}"))?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(folder)
}

impl EditorApp {
    /// Insert ▸ Vehicle ▸ a built-in vehicle (`procedural::vehicles`):
    /// writes its model files into the project, then puts the drivable
    /// Model on the ground in front of the camera, as one undo step, and
    /// selects it.
    pub(super) fn insert_vehicle_kind(&mut self, kind: &str, near: Option<InstanceId>) {
        let spot = self.viewport.spawn_spot(&self.world).point;
        let at = Vector3::new(spot.x, spot.y, spot.z);
        self.insert_vehicle_at(kind, near, at, 0.0);
    }

    /// The built-in vehicle `kind` put standing on `at` (its origin, on
    /// the ground under the middle of its wheelbase), turned `yaw` degrees
    /// about the vertical (0: its front toward -Z): its model files
    /// written into the project first, one undo step, selected. False
    /// when it isn't (in Play, no project, files not written: the Console
    /// says why).
    pub(super) fn insert_vehicle_at(
        &mut self,
        kind: &str,
        near: Option<InstanceId>,
        at: Vector3,
        yaw: f64,
    ) -> bool {
        if self.playing() {
            return false;
        }
        let Some(vehicle) = axcenity_procedural::vehicles::make(kind) else {
            return false;
        };
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(format!(
                "A {}'s model is written into the project: save the project first, then insert \
                 it again.",
                vehicle.name
            ));
            return false;
        };
        let folder = match write_vehicle_files(&project, &vehicle) {
            Ok(folder) => folder,
            Err(err) => {
                self.output.error(format!(
                    "Could not write the {}'s files: {err}",
                    vehicle.name
                ));
                return false;
            }
        };
        let car =
            axcenity_procedural::vehicles::place::build(&mut self.world, &vehicle, &folder, at);
        if yaw.rem_euclid(360.0) != 0.0 {
            super::place_vehicles::turn_about(&mut self.world, car, at, yaw);
        }
        let parent = tree::insert_parent(&self.world, near, Insertable::Vehicle);
        let name = tree::unique_name(&self.world, parent, vehicle.name);
        self.world.set_name(car, &name).expect("just made");
        let index = self.world.get(parent).map_or(0, |p| p.children().len());
        let placed = self.place(car, Some(Place { parent, index }), format!("Insert {name}"));
        if placed {
            self.select_from_viewport(Some(car));
            self.output.info(format!(
                "{name} is ready to drive: Play, walk up to its driver's door and press Interact \
                 (E). Repaint it with the Color of Body ▸ Paint; its driving settings are on the \
                 DriverSeat."
            ));
        }
        placed
    }
}
