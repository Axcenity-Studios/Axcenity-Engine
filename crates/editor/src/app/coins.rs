//! Insert > Coin and Counter (the game jobs walk, 2026-12-30: ten coins
//! and a count on the screen needed a script). A coin is a gold part with
//! a `Pickup` (see `axcenity_gameplay::pickups`); the first coin also
//! puts a Counter on a Screen, so the count shows without another step.

use super::*;
use axcenity_locale::tr;

/// How far apart coins inserted one after another stand.
const COIN_STEP: f32 = 5.0;

/// How high above the ground a coin's middle floats: about a character's
/// waist, so walking into it collects it.
const COIN_HOVER: f32 = 2.2;

impl EditorApp {
    /// Inserts a coin as one undo step: where the view is aimed, on the
    /// ground (or a step beside the selected coin, so a row of them is a
    /// click each), and a Counter on a new Screen when the game has none.
    pub(super) fn insert_coin(&mut self, near: Option<InstanceId>) {
        let parent = tree::insert_parent(&self.world, near, Insertable::Coin);
        let beside = self.selected.and_then(|id| self.coin_position(id));
        let position = self.insert_position();
        let coin = tree::coin(&mut self.world, position);
        match beside {
            Some(at) => {
                let (_, turn) = self.viewport.camera_view();
                let yaw = turn.y.to_radians();
                let right = Vector3::new(yaw.cos(), 0.0, -yaw.sin());
                let next =
                    Vector3::new(at.x + right.x * COIN_STEP, at.y, at.z + right.z * COIN_STEP);
                let _ = self
                    .world
                    .set_property(coin, "Position", Value::Vector3(next));
            }
            None => {
                self.put_in_front_of_camera(coin);
                if let Some(at) = self.coin_position(coin) {
                    // Resting on the ground: lift it to waist height.
                    let lifted = Vector3::new(at.x, at.y - 1.2 + COIN_HOVER, at.z);
                    let _ = self
                        .world
                        .set_property(coin, "Position", Value::Vector3(lifted));
                }
            }
        }
        let mut moves = Vec::new();
        let mut put = |world: &mut World, id: InstanceId, parent: InstanceId| {
            let name = world
                .get(id)
                .map(|i| i.name().to_owned())
                .unwrap_or_default();
            let name = tree::unique_name(world, parent, &name);
            world.set_name(id, &name).expect("just made");
            let index = world.get(parent).map_or(0, |p| p.children().len());
            let place = Place { parent, index };
            if history::put(world, id, Some(place)).is_ok() {
                moves.push(Move {
                    id,
                    before: None,
                    after: Some(place),
                });
            }
        };
        put(&mut self.world, coin, parent);
        let first = self
            .world
            .all_below(self.world.root(), |class| class == ClassName::Counter)
            .is_empty();
        if first {
            let screen = tree::create(&mut self.world, Insertable::ScreenGui, Vector3::default());
            self.world.set_name(screen, "Score").expect("just made");
            let counter = tree::create(&mut self.world, Insertable::Counter, Vector3::default());
            self.world.set_name(counter, "Counter").expect("just made");
            self.world
                .set_parent(counter, Some(screen))
                .expect("a new Screen");
            let workspace = self.world.workspace();
            put(&mut self.world, screen, workspace);
        }
        self.history
            .record_tree(&mut self.world, "Insert Coin".to_owned(), moves);
        self.history.seal();
        if first {
            self.output.info(tr(
                "Players collect coins by walking into them. A Counter at the top of the \
                 screen counts them: select it to choose the goal.",
            ));
        }
        self.select_from_viewport(Some(coin));
    }

    /// Where `id` is, if it's a coin (a part with a Pickup).
    fn coin_position(&self, id: InstanceId) -> Option<Vector3> {
        let part = self.world.get(id)?;
        if !part.class().is_base_part() {
            return None;
        }
        part.children()
            .iter()
            .any(|&child| self.world.get(child).map(|c| c.class()) == Some(ClassName::Pickup))
            .then(|| part.property("Position")?.as_vector3())
            .flatten()
    }
}
