# Planes

An **Airliner** (Transport ▸ Planes ▸ Parked airliner, or Insert ▸ Airliner; `procedural/src/air.rs`, placed by `air/placed.rs`) is a generator: its parts are made again whenever its settings change, and are never saved. It's parked: nothing moves it, and it can't be flown yet. The tile's name and its tip say so.

## The airliner

`air/airliner.rs` `airliner()`: a twin jet with one aisle, of the common kind, at its real size (38 m long, `AIRLINER_LENGTH`; 35.8 m across its wings, `AIRLINER_SPAN`; 11.8 m to its fin's tip, `AIRLINER_HEIGHT`). It's shaped from photos of the type, under no airline's or maker's name or colours: a white body with a light grey belly, its nose traced from a side photo (only the windscreen slopes steeply, with a full, short dome below it), one low band of cockpit windows, cabin windows, doors and exits, gear with its braces and doors, hollow engines with fans on pylons, flap fairings and seams, and nav lights (red on the left wingtip, green on the right), strobes and beacons (`airliner_engines.rs`, `airliner_gear.rs`, `airliner_skin.rs`).

## Where it stands

Its `Position` is the ground under its middle, where its wheels stand, and its nose faces its front (-Z), turned by its `Orientation`. Its doors are on its left (-X). Insert puts it on what the camera looks at, side on, its left (its doors and stairs) toward the camera, and steps the camera back if it would be inside the plane.

It's solid as pieces of its own (`air/solid.rs`): its body in 1.5 m stretches, each wing in slabs, the tailplanes, the fin, the engines and the gear. People bump its body, engines and wheels, and walk under its wings. Its windows, lights and seams don't collide.

## Boarding

While `Stairs` is on (it is by default), a set of mobile boarding stairs of our own design stands at its front door on the left (`air/airliner_stairs.rs`): a small truck carrying a flight of steps up to a railed platform just under the door's sill, the steps climbing out square to the body. No step rises more than 0.19 m (`RISE_MOST`), under a character's step height. The steps, the platform and the railings collide; people walk up to the door, which stays closed for now.

An Attachment named `FrontDoor` (`placed::FRONT_DOOR`) inside the airliner's part marks where that door opens: the middle of its sill on the skin, looking out of the door. A script, or a jet bridge later, can meet the plane there.

## Not yet

- It can't be flown, taxied or towed, and its doors don't open.
- There's no cabin inside yet, and no jet bridge piece.

Tests: `air/airliner_tests.rs` (its size, standing on its wheels, the nose, the cockpit band, no part of the body in front of any window or door, the fin's curve, the lights' sides and places), `air/placed_tests.rs` (it stands on its wheels at its Position with its nose along its front and its FrontDoor spot at the door, the stairs climb to the door's sill a low step at a time, people bump its body but walk under its wings), editor `app/airliner_tests.rs` (Insert puts it on the ground side on to the camera, and the Planes tab's tile says it's parked).
