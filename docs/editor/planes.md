# Planes

An **Airliner** (Transport ▸ Planes ▸ Parked airliner, or Insert ▸ Airliner; `procedural/src/air.rs`, placed by `air/placed.rs`) is a generator: its parts are made again whenever its settings change, and are never saved. It's parked: nothing moves it, and it can't be flown yet. The tile's name and its tip say so.

## The airliner

`air/airliner.rs` `airliner()`: a twin jet with one aisle, of the common kind, at its real size (38 m long, `AIRLINER_LENGTH`; 35.8 m across its wings, `AIRLINER_SPAN`; 11.8 m to its fin's tip, `AIRLINER_HEIGHT`). It's shaped from photos of the type, under no airline's or maker's name or colours: a white body with a light grey belly, its nose traced from a side photo (only the windscreen slopes steeply, with a full, short dome below it), one low band of cockpit windows, cabin windows, doors and exits, gear with its braces and doors, hollow engines with fans on pylons, flap fairings and seams, and nav lights (red on the left wingtip, green on the right), strobes and beacons (`airliner_engines.rs`, `airliner_gear.rs`, `airliner_skin.rs`).

## Where it stands

Its `Position` is the ground under its middle, where its wheels stand, and its nose faces its front (-Z), turned by its `Orientation`. Its doors are on its left (-X). Insert puts it on what the camera looks at, side on, its left (its doors and stairs) toward the camera, and steps the camera back if it would be inside the plane.

It's solid as pieces of its own (`air/solid.rs`): its nose up to the cockpit's wall and its tail from the cabin's back wall in 1.5 m stretches, and between them a hollow cabin (what's under the floor, and the wall from the floor on one side over the top to the floor on the other, 0.12 m thick, `cabin::LINING`), each wing in slabs, the tailplanes, the fin, the engines and the gear. People bump its body, engines and wheels, walk under its wings, and walk about inside it. Its windows, lights and seams don't collide.

## The cabin

`air/cabin.rs` lays it out, `air/cabin_build.rs` draws it and `air/cabin_seats.rs` draws its seats, in detail beside photos of real cabins of the type. One class, six across (three either side of one aisle, 0.52 m between the armrests), 27 rows (162 seats) at a 0.81 m (32 in) pitch, the metro car's standard: a 95th-percentile sitter's knee clears the seat ahead by 5 cm (`fittings::KNEE`), and nothing stands where feet go under the seat ahead (the seats' legs are under the armrests between them). The cabin floor is level with the doors' sills (`cabin::FLOOR`).

- Between the cockpit and the front doors: a lavatory on the left and a galley on the right, a 0.76 m way to the cockpit's door between them.
- Ahead of the back doors, a lavatory either side; across the back behind them, a galley.
- The space by each door is kept clear across the cabin. One row stands between the two overwing exits (a window apart), with a 0.4 m way out to each; the rows just ahead of those ways don't lean back.
- An overhead bin over every row either side: its underside curves up from the wall to its lip over the aisle seat (`cabin::bin_under`), the lip is rounded, the door curves up and back to the ceiling, with a latch in the middle of each. Under the bins, a passenger service strip with three reading lights, three air vents and a sign over each row.
- A ceiling over the aisle 2.16 m up, and the walls inside the skin. Each window has a moulded frame standing proud of the wall round a deep reveal, its clear pane set back in it, and some shades are drawn part way or all the way down. Where no galley or lavatory stands behind a window, a square hole goes through the skin and the wall behind its glass (`air/window_holes.rs`: the sheets are laid on rows and columns along each hole's edges and the cells inside left out; on the skin a rim fills from the hole out to the window's rounded outline, under the glass), so you see out and daylight comes in. The skin's glass and the cabin's panes are Glass, which casts no shadow; the windows behind galleys and lavatories stay dark panes. Each overwing exit has a panel with a rim, a cover over its handle with the red handle showing under it, and a lit EXIT sign under the bin over it, facing the aisle.
- Each seat is in a mid blue fabric all over: a cushion rounded all round, fullest at its front edge, and a backrest lofted through rounded sections (`cabin_seats::BACKREST`) that narrows upward, bends forward at the headrest and rounds over its top, with a cloth cover over the headrest's front. On its back, a dark tray table over the lower half with its latch, and a flat pocket under it (clear of the knees behind). A lap belt with its buckle. The armrests are slim, dark and round, each on a post, and only the one by the aisle has a solid side panel under it.

The seats are parts of their own: each row's three seats either side of the aisle are one model, and every row is a copy of it (one model for the rows that lean back, one for the upright rows ahead of the exits), so the renderer draws all 162 seats as copies of a few meshes, a draw per piece of the model, and far rows as its simpler copies. Each of those models comes in two, the left of the aisle's and the right's, since the side panel is on the aisle's side: four in all. A row of three is about 3,700 triangles, so the 54 copies are under 200,000 up close; the rest of the cabin's fittings are about 40,000. The seats' parts don't collide; the airliner's own pieces do.

The cabin is lit by SpotLights inside the airliner's part (`cabin_build::cabin_lights`, none casting shadows): from inside each bin's top, a low wash up and in over the ceiling every 1.6 m; down the wall from under the bins, and a light down over the seats from the ceiling's middle, every 2.4 m (the ceiling kept from burning out, the seats and the carpet lit); and one over each door's space. About 50 in all, under the renderer's 64 lights a tile.

As solid, each row's seats are a block either side from the aisle seat's armrest out, so a person passes down the aisle above the armrests as people do, and a block for their backrests.

## Boarding

While `Stairs` is on (it is by default), a set of mobile boarding stairs of our own design stands at its front door on the left (`air/airliner_stairs.rs`): a small truck carrying a flight of steps up to a railed platform just under the door's sill, the steps climbing out square to the body. No step rises more than 0.19 m (`RISE_MOST`), under a character's step height. The steps, the platform and the railings collide. With the stairs there, the front door on the left stands open (`air/airliner_door.rs`): the skin and the cabin's wall leave its opening, a frame lines it from the skin in to the wall, its sill level with the floor, and the door lies swung out and forward against the body ahead of it, as a plug door opens. People climb the stairs and walk in. Without the stairs it's shut.

An Attachment named `FrontDoor` (`placed::FRONT_DOOR`) inside the airliner's part marks where that door opens: the middle of its sill on the skin, looking out of the door. A script, or a jet bridge later, can meet the plane there.

## Not yet

- It can't be flown, taxied or towed; only the front door on the left opens, and only for the stairs.
- Nobody sits in its seats yet, and its lights are always on. There's no jet bridge piece.

Tests: `air/airliner_tests.rs` (its size, standing on its wheels, the nose, the cockpit band, no part of the body in front of any window or door or their glass, the fin's curve, the lights' sides and places), `air/placed_tests.rs` (it stands on its wheels at its Position with its nose along its front and its FrontDoor spot at the door, its seats are 54 parts, copies of four models, on the cabin floor, the stairs climb to the door's sill a low step at a time, people bump its body but walk under its wings, its doorway is open with the stairs and shut without), `air/cabin_tests.rs` (the seat count, legroom by the knee test, clear feet, a clear aisle 2 m tall, clear door spaces and exit ways, bins over every row clear of a tall sitter's head, room at the galleys and lavatory doors, the way to the cockpit, everything inside the skin and the walls, each row a copy of one seat model within a triangle budget), player `airliner_tests.rs` (a person climbs the stairs, walks in through the door and down the aisle; the walls keep them in and the seats out of the aisle), editor `app/airliner_tests.rs` (Insert puts it on the ground side on to the camera, and the Planes tab's tile says it's parked).
