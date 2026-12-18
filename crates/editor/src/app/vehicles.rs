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
