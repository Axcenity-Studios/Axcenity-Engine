# Ferries

A **Ferry** and a **FerrySlip** (Insert ▸ Ferry, Insert ▸ Ferry Slip; `procedural/src/ferry.rs`, placed by `ferry/placed.rs`) are generators: their parts are made again whenever their settings or the water under them change, and are never saved. Both have only `Position` and `Orientation`. Their length runs along their front (-Z), so a ferry and a slip turned the same way line up: the slip's ramp reaches out along its front, and a ferry in front of it lies end on to the ramp. Insert puts a ferry where the camera looks, its front toward the camera, and a slip with its ramp reaching away from the camera.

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

## Not yet

- A ferry stands where it is put or where it docked: a ferry line on a timetable carrying riders and cars comes later (plan: transit stage F2). Cars can stand on it but nothing holds a parked car while it moves.

Tests: `ferry/placed_tests.rs` (`a_ferry_floats_on_the_water_under_it_its_length_along_its_front`, `a_slips_piles_reach_down_through_the_water_under_its_ramp`, `a_ferry_put_near_a_slip_lies_in_its_berth_end_on_to_the_ramp`), `ferry/solid_tests.rs` (no piece reaches along half the ship, the stairs rise a step at a time, a raised ramp is solid and a let-down one isn't, the slip's ramp drops to its apron), `player` `ferry_tests.rs` (walking aboard into the lounge, the lounge's walls, a car on the deck), and each part's own tests in `ferry/*.rs` (the lounge's seats stand on legs, every sitter has knee room, no handle runs through a seat, a wheelchair fits the lift, the ramp is never steeper than 1 in 8).
