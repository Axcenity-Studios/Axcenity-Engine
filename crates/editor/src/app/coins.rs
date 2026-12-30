//! Insert > Coin and Counter (the game jobs walk, 2026-12-30: ten coins
//! and a count on the screen needed a script). A coin is a gold part with
//! a `Pickup` (see `axcenity_gameplay::pickups`); the first coin also
//! puts a Counter on a Screen, so the count shows without another step.

use super::*;
use axcenity_locale::tr;
use axcenity_render::glam::{Vec2, Vec3};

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
        let beside = self
            .selected
            .and_then(|id| self.coin_position(id))
            .and_then(|at| self.next_coin_spot(at));
        let position = self.insert_position();
        let coin = tree::coin(&mut self.world, position);
        match beside {
            Some(next) => {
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
                .set_property(
                    counter,
                    "Class",
                    Value::String(tree::GAME_HUD_CLASS.to_owned()),
                )
                .expect("a Counter has it");
            // Solid, as the Menu button is: see-through greys over the sky.
            self.world
                .set_property(counter, "BackgroundTransparency", Value::Number(0.0))
                .expect("a Counter has it");
            self.world
                .set_parent(counter, Some(screen))
                .expect("a new Screen");
            let workspace = self.world.workspace();
            put(&mut self.world, screen, workspace);
        }
        // The Counter's box in the game screens' look.
        let texts = if first {
            self.game_screen_styles().into_iter().collect()
        } else {
            Vec::new()
        };
        self.history
            .record_files_and_tree(&mut self.world, "Insert Coin".to_owned(), texts, moves);
        self.history.seal();
        if first {
            self.output.info(tr(
                "Players collect coins by walking into them. A Counter at the top of the \
                 screen counts them: select it to choose the goal.",
            ));
        }
        self.select_from_viewport(Some(coin));
    }

    /// Where the coin after one at `at` goes, at the same height: a step
    /// to the camera's right, else (off the ground, on a spawn pad, or
    /// where a coin is) a step to its left, else a step back toward the
    /// camera to start the next row, so a row snakes over the ground
    /// instead of running off it. The steps follow the grid (the camera's
    /// turn to the nearest quarter), and when a row is boxed in (a corner
    /// of the ground) the nearest open step round `at` is used. `None` when
    /// none is open: it goes where the view is aimed.
    fn next_coin_spot(&self, at: Vector3) -> Option<Vector3> {
        let (_, turn) = self.viewport.camera_view();
        let quarter = std::f32::consts::FRAC_PI_2;
        let yaw = (turn.y.to_radians() / quarter).round() * quarter;
        let right = Vector3::new(yaw.cos().round(), 0.0, -yaw.sin().round());
        let back = Vector3::new(yaw.sin().round(), 0.0, yaw.cos().round());
        let open = |spot: Vector3| {
            let middle = Vec3::new(spot.x, spot.y, spot.z);
            crate::spawning::open_ground_for(&self.world, middle, Vec2::splat(2.4), 0.0).is_some()
                && !crate::spawning::on_a_spawn_pad(
                    &self.world,
                    Vec3::new(spot.x, spot.y - COIN_HOVER + 1.2, spot.z),
                    Vec3::new(2.4, 2.4, 2.4),
                )
        };
        let coins: Vec<Vector3> = self
            .world
            .all_of(ClassName::Pickup)
            .filter_map(|p| self.world.get(p)?.parent())
            .filter_map(|part| self.coin_position(part))
            .collect();
        let taken = |spot: Vector3| {
            coins
                .iter()
                .any(|c| (c.x - spot.x).powi(2) + (c.z - spot.z).powi(2) < 4.0)
        };
        let step = |across: f32, toward: f32| {
            Vector3::new(
                at.x + (right.x * across + back.x * toward) * COIN_STEP,
                at.y,
                at.z + (right.z * across + back.z * toward) * COIN_STEP,
            )
        };
        // Right, left, back; then every step round `at`, nearest first.
        let mut round: Vec<(f32, f32)> = (-4..=4)
            .flat_map(|i| (-4..=4).map(move |j| (i as f32, j as f32)))
            .filter(|&(i, j)| (i, j) != (0.0, 0.0))
            .collect();
        round.sort_by(|a, b| (a.0 * a.0 + a.1 * a.1).total_cmp(&(b.0 * b.0 + b.1 * b.1)));
        [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0)]
            .into_iter()
            .chain(round)
            .map(|(across, toward)| step(across, toward))
            .find(|&spot| open(spot) && !taken(spot))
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
