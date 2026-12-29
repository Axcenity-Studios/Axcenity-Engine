# Ferries

A **Ferry** and a **FerrySlip** (Insert ▸ Ferry, Insert ▸ Ferry Slip; `procedural/src/ferry.rs`, placed by `ferry/placed.rs`) are generators: their parts are made again whenever their settings or the water under them change, and are never saved. A slip has only `Position` and `Orientation`; a ferry also has a `Destination` and its timetable (see [Sailing](#sailing)). Their length runs along their front (-Z), so a ferry and a slip turned the same way line up: the slip's ramp reaches out along its front, and a ferry in front of it lies end on to the ramp. Insert puts a ferry where the camera looks, its front toward the camera, and a slip with its ramp reaching away from the camera.

## The car ferry

`ferry/hull.rs` `car_ferry()`, a double-ended car ferry of our own design shaped from photos of real ones (no operator's colours, names or marks): 62 m long (`FERRY_LENGTH`), 15 m across (`FERRY_BEAM`), 4 m from its keel to its car deck (`FERRY_DEPTH`), floating 2.6 m deep (`FERRY_DRAUGHT`).

- Hull: a red bottom and dark sides over the boot top, the same at both ends (`hull.rs`).
- Car deck: two lanes of cars and trucks between two tall casings that slope to a point past the hull at each end, with walkways beside the lanes (`deck.rs`, `casings.rs`).
- Over it: a passenger lounge with a band of windows, a wheelhouse and masts (`upper.rs`). The lounge (`lounge.rs`, `lift.rs`, `looks.rs`) has rows of seats on steel frames with feet, tables, wheelchair spaces by the windows with a clear way from each doorway, a lift at each end down to the car deck with lift and wheelchair pictograms, a blue-grey patterned carpet, ceiling joints, vents and signs (exit, lift, life jackets), and a kiosk corner.

A Ferry floats with its keel `FERRY_DRAUGHT` under the water under its `Position`, looking for water down to 40 units below it (a WaterVolume or a Terrain's water). With no water there, its waterline is at its `Position`.

## The slip

`ferry/slip.rs` `ferry_slip(water_below)`: a 22 m steel ramp (`RAMP_LENGTH`) hinged at the quay (its `Position` is the middle of the hinge, on the quay's top). Its tip is hung between two lifting towers level with a ferry's car deck on the water there, but never steeper than 1 in 8 (`tip_drop`). It has a hinged apron at its tip, a walkway along one side, timber wingwalls with rubber-faced fenders flaring out either side of the berth, dolphins further out, bollards and a paved approach. The water is the water under the ramp's tip. With none there, the quay stands `QUAY_OVER_WATER` (1.4 m, the Coast tool's Quay) over the water, so the ramp lies level. Its piles reach the bed `BERTH_DEPTH` (5 m) under the water.

## Going aboard

A Ferry put within 30 m (`DOCK_REACH`) of a FerrySlip's berth docks there (`placed.rs` `nearest_berth`): it lies end on to the ramp, turned as the slip is, its -X end under the slip's apron (0.6 m of the apron lies on its car deck), and that end's own ramp hangs down out of the way (`hull.rs` `docked_ferry`). The water still sets its height. Put anywhere else, it stays where it is put, both ramps raised as at sea.

Both collide as their own solid pieces, never as one hull round the whole thing (`ferry/solid.rs` for the ferry, `slip.rs` `solids` for the slip): the car deck in 2 m stretches, the casings following their slopes, every stair step (each 0.2 m, under a character's step height), the passenger deck over the cars, the lounge's walls (open at each doorway) and roof, the lift houses, the railings round the open decks, and each raised ramp; the slip's approach, ramp, curbs, walkway, apron and towers. The seats, tables and wheelhouse don't collide, and the lifts don't run yet. A person walks from the quay down the ramp onto the car deck, up a stair to the passenger deck and into the lounge, and a car rests on the car deck.

## Sailing

A Ferry whose `Destination` is another FerrySlip sails between the slip it lies at (or where it was put) and that one, for good, in a game (`ferry/run.rs`, `Generators::run_ferries`, called from the script runtime's frame after the trains). Its place comes from the seconds since it set off (`Departed`, on the clock every device shares, set as the game starts), so every device shows it in the same place; while editing it stands at its first slip.

- Its route is a curve leaving the first slip straight out along its ramp's line and coming in to the other along that one's (`Route`). Being double ended it never turns round: it goes there +X end first and back -X end first.
- It stands `StopTime` seconds (60, at least 17) at each slip. Its ramp there comes down over the first 8 s (`SWING`) and goes up over the last 8; at sea both are raised. It sets off with its first slip's ramp already down, then waits `StartDelay` more.
- It speeds up and slows down at 0.12 m/s² to its `Speed` (22 km/h, about 12 knots). Its height follows the water at each end.
- It rides a little: it rises and falls up to 6 cm, rolls up to 0.7° and pitches up to 0.2°, as a few slow swings (6 to 8 s apart) summed, about its waterline; at a slip a third as much (`ride`). It's the same on every device, from the same clock.
- It leaves a wake: a V from its bow, two thin lines of foam spreading from its bow, a white and turquoise band behind its stern that widens and runs ten lengths and more as it fades, and churned water round both ends as it sets off and comes in ([architecture/water.md](../architecture/water.md)). That's only drawn; nothing in the water moves.
- Made to sail, its ramps are parts of their own (`FerryRamp1` at its -X end, `FerryRamp2` at its +X end, `hull.rs` `ferry_ramp`), swung about their hinges each frame; the hull is `ferry_with([End::Apart; 2])`.
- It sounds like a ship (`ferry/sounds.rs`, made here, nothing borrowed): its engines hum all the while it sails, quietly and low at a slip and louder and a little higher at speed (`FerryEngine` on the hull, heard to 150 m, a nine-second loop of two medium-speed diesels' firing and rumble, the second a little faster so the pair beat slowly, each swelling and fading a little on two slow swells of different lengths, so the hum never sounds like a short repeating pattern); its horn blows once as it leaves each slip (`FerryHorn`, two low notes a fifth apart, heard across the water to 2 km); and each ramp's hydraulics whine for its 8-second swing and end in a clank as it lands (`FerryRampSound` on each ramp, to 80 m). They're `:runtime/ferry-*.wav` in the project's assets, played only in a game.
- What stands on it goes with it. A character standing on it is carried by its controller, as on a train. Any loose (unanchored) part on its car deck, such as a parked car, is moved each frame by as much as the ferry moved (`carry`). Anchored parts and the ferry's own aren't.

## Making a route

Transport ▸ Ferries ▸ Ferry route (or New ferry route in the Transit panel, or Ferry route in the command palette) opens the Transit panel on the selected ferry, else the first there is, in three steps like a line's (`app/transit_ferry.rs`, reusing `transit_steps.rs`'s cards):

1. A ferry at a slip: insert buttons for a slip and a ferry while there are none, and how near it must be put (30 m, `DOCK_REACH`) to dock.
2. The slip it sails to: Pick the slip, then click the slip across the water in the Scene view. That sets the ferry's `Destination` (one undo step) and selects the ferry again.
3. Play to watch it sail.

A new slip is named Slip 1, Slip 2 and so on (the first number no slip has, `next_slip_name`), so a ferry is listed as "sails to Slip 2". Steps 1 and 2 show the slip it lies at and the one it sails to in a box (Lies at, Sails to): typing there renames that slip, one undo step for the whole name.

While the panel is on a ferry, the Scene view draws its route on the water (`placed::route_check`, sampled every 5 m): blue when it can sail it, orange when it can't, with a mark where. Step 2 says why: the far slip is the one it lies at, there's no water in front of that slip's ramp (turn it to face the water), land is in the way, or the water is too shallow (a ferry needs its draught plus 0.5 m, `DEEP_ENOUGH`). A ferry whose route is blocked stays in its slip in a game and its generator reports the same words. Its speed and stop time are under More options. The ferries are listed under the lines, each with where it sails; picking a line, or New train or bus line, takes the panel back to lines.

## Not yet

- No waves: it sails on still water (it bobs and rolls slightly of its own). Nobody drives it, and it makes no announcements.
- `carry` looks through every loose part in the Workspace each frame a ferry moves. That's fine for a scene, but slow in a world with many loose parts.

Tests: `ferry/placed_tests.rs` (`a_ferry_floats_on_the_water_under_it_its_length_along_its_front`, `a_slips_piles_reach_down_through_the_water_under_its_ramp`, `a_ferry_put_near_a_slip_lies_in_its_berth_end_on_to_the_ramp`), `ferry/solid_tests.rs` (no piece reaches along half the ship, the stairs rise a step at a time, a raised ramp is solid and a let-down one isn't, the slip's ramp drops to its apron), `ferry/run_tests.rs` (it sails there and back with its ramps down at each slip, the trip takes as long each way, it stands still while editing, a loose part on its deck goes with it, its speed rises and falls gently, its engines hum louder at sea, its horn blows as it leaves and each ramp sounds as it swings, a clear route runs slip to slip on the water, land or shallow water keeps it in its slip and says why, a far slip facing land says to turn it, it rises, rolls and pitches slightly at sea and less at a slip), editor `app/transit_ferry_tests.rs` (picking the far slip sets the Destination in one undo step and draws the route blue, land in the way draws it orange with a mark, the steps fit a 260-point panel, new slips are named Slip 1 and Slip 2 and a gap is filled first), `player` `ferry_tests.rs` (walking aboard into the lounge, the lounge's walls, a car on the deck, and a person and a parked car riding across, the person walking off up the far slip onto its approach), `ferry/sounds_tests.rs` (each sound is proper WAV, the hum loops without a click and rises and falls slowly and unevenly, the horn dies away, the ramp ends in a clank), and each part's own tests in `ferry/*.rs` (the lounge's seats stand on legs, every sitter has knee room, no handle runs through a seat, a wheelchair fits the lift, the ramp is never steeper than 1 in 8).
