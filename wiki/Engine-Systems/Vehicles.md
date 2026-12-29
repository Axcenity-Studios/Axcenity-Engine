---
title: Vehicles
type: system
status: current
verified: 2026-12-25
source:
  - crates/physics/src/vehicles.rs
  - crates/core/src/vehicle_preset.rs
  - crates/editor-tools/src/vehicle.rs
  - crates/editor/src/app/vehicles.rs
  - crates/scene/src/particles/wheels.rs
  - crates/procedural/src/vehicles.rs
docs:
  - documentation/learn/vehicles.md
  - docs/architecture/physics.md
  - docs/rendering/particles.md
tags: [physics, vehicles, editor]
---

# Vehicles

Ray-cast vehicle simulation, built-in driving presets, one-click `Make Drivable` authoring, and surface-aware wheel effects.

## Architecture

- **Data model (`crates/core/src/class.rs`, `crates/core/src/vehicle_preset.rs`)**:
  - `VehicleSeat`: extends `Seat` with `Throttle`, `Steer`, `HandBrake`, `MaxSpeed`, `Torque`, `TurnSpeed`, `SteerAngle`, `Gears`, `IdleRpm`, `RedlineRpm`, `Ackermann`, `SteerAtSpeed`, `AntiRoll`, `BodyRoll`, `BrakeStrength`, `CenterOfMassOffset`, `SteeringWheel` (a part turned round its own Z as the car steers, `SteeringRatio` times the wheels' angle), and `VehiclePreset`.
  - `VEHICLE_PRESETS`: five coordinated presets (`Classic`, `Car`, `Truck`, `Sports`, `OffRoad`) applied atomically via `World::set_property` when `VehiclePreset` changes.
  - `VehicleWheel`: relative attachment point on the chassis (`Position`, `Orientation`), `Radius`, `SuspensionRestLength`, `SuspensionStiffness`, `SuspensionDamping`, `Friction`, `Steers`, `Driven`, `Brakes`, `WheelPart`, and `WheelPartOrientation`.
- **Physics solver (`crates/physics/src/vehicles.rs`)**:
  - Drives Rapier's `DynamicRayCastVehicleController` at fixed 60 Hz with per-wheel suspension springs, surface-scaled tire grip, Ackermann geometry, speed-sensitive steering, anti-roll bars, and multi-gear torque curves.
  - Writes visual wheel transforms back to each `VehicleWheel.WheelPart` every step and exposes suspension ground loads to the progressive fracture load system (`crates/physics/src/load.rs`).
  - Render interpolation (`crates/physics/src/blend.rs`, `crates/sim/src/lib.rs`) blends driven vehicle poses and seated camera tracking smoothly between 60 Hz physics steps.
- **Editor authoring (`crates/editor-tools/src/vehicle.rs`, `crates/editor/src/app/vehicles.rs`, `crates/editor/src/app/chrome/toolbar.rs`, `crates/editor/src/app/command_palette.rs`)**:
  - **Insert ready-to-drive Car**: `World` ▸ `Vehicle` ▸ `Car` (`Insertable::VEHICLES`).
  - **Make Selected Model Drivable**: available from **World ▸ Vehicle**, **Explorer right-click**, and **Search (`Ctrl+K`)**. Detects wheels by name (`Wheel`/`Tire`/`Tyre`, skipping `Steering`/`Spare`), infers forward axis from wheel or body part names (`FL`/`FR`/`Front`/`Headlight`/`Hood`/`Windshield`), welds non-wheel parts to the largest chassis part, creates `VehicleWheel`s + `DriverSeat` (`VehicleSeat`) + `InteractPrompt` + `Exit` `Attachment`, and selects the seat in a single undo step.
- **Built-in vehicles (`crates/procedural/src/vehicles/`)**:
  - Each kind (`KINDS`; so far `Sedan` and `City Bus`) is built in code in metres, our own design from reference photos. The sedan's body is a creased subdivision cage (`cage.rs`: a quad control net subdivided as a uniform cubic B-spline, i.e. Catmull-Clark on a grid, with semi-sharp creases on its feature rows; `sedan/cage_body.rs` lays out 29 stations by 17 rows, cuts the arches up into it with a flared lip, and puts lamp, grille and glass edges on its rows so they stay clean), later cars reuse it; its profile was matched to a side photograph scaled to its wheelbase (a higher, blunter nose 5 cm shorter, a higher boot whose tail leans in at the top); the bus is lofted from horizontal slices, with its lamps, louvres, mirrors and wipers as trim and `wheel::truck_wheel` (a deep steel rim with hand holes, ten nuts and a domed hub). Its livery band is the `Livery` look, recoloured by the Body's `Livery` SurfaceAppearance as `Paint` is. A `Vehicle`'s `signs` become flat MeshParts welded to the Body (the bus's `HeadsignFront`, `HeadsignSide` on the kerb side and `HeadsignRear`, each its own `<Name>.glb`), and its `attributes` start on the Model (the bus's `DoorsOpen`, `Kneel`, `PosedBy`) for scripts that run it. The bus's inside (`bus/inside.rs`) is laid out from published sizes with the seats, poles, rails and joints of `procedural/src/fittings.rs`, shared with the metro: forward doubles at a 0.81 m pitch, two wheelchair spaces (0.76 × 1.22 m, blue `WheelchairMat`) with fold-up seats along the wall, two 19 cm steps behind the rear door (yellow `StepEdge` noses) up to a raised floor over the rear axle with a pair facing in over each rear wheel, a rear bench, the driver's corner, straps on the rails, and a ceiling 1.98 m over the low floor whose side panels slope to the window tops and which steps up to 1.89 m of headroom over the raised floor; its tests check no bar passes through a seat, screen, light or wall, every bar end is fixed, and a 95th-percentile sitter's knee (0.66 m ahead of the back, 0.6 m up) clears whatever is ahead by 5 cm, and that headroom holds along the aisle and under the lights. Its detail: a deep panel over the windscreen with a dotted next-stop sign and a lit stop-requested sign (`bus/inside/cockpit.rs`, letters from `signals::work_zone::glyph`; every word made up), the dash, driver's screen and farebox, a black band along the windscreen's foot and a roller blind each side (`Look::Blind`, seen through), a driver's seat with bolsters and a headrest, curved side panels with an air grille and framed notices, moulded seats (`SeatShell` with a fabric `SeatInsert`) on wall brackets with one handle across each row (`fittings::pair_handle`, shared with the metro), and long strap loops. The bus collides as a shell people walk in (`inside::walkable`, the Body's convex pieces), each doorway with a welded stop the bus's script turns off while its door is open, and each passenger place is a Seat that stands its sitter up into the aisle (`SeatSpot::stand_at`); a test checks the doorways are open but for their stops and every sitter stands onto floor with room over it. A `Vehicle`'s `drive` settings go on its DriverSeat after its preset's: the presets accelerate any mass alike (Torque is an acceleration), so the bus, on Truck, would reach 95 km/h in 4 s; its own Torque 16, MaxSpeed 63 and BrakeStrength 14 make that 0 to 50 km/h in about 8 s, with 6 m/s² braking. Every built-in kind gets its own (the sedan's: 0 to 100 km/h in about 9 s, 190 km/h at most, 8 m/s² braking); the presets stay as they are, since games use them. A `Vehicle`'s `doors` are their own parts (skinned from the body's grid, so a shut leaf is the body's surface), each swung by a Mechanism hinged on a Body Attachment, and its `scripts` are written beside its models and run from the Model (the bus's `BusControls` works the leaves from `DoorsOpen` and kneels from `Kneel` by raising the front kerb-side VehicleWheel); physics places such a Mechanism's part on a moving car after each step (`Rider`), so it doesn't trail it. The bus's wells are closed liners (roof, inner wall and ends) set in from each tyre at its furthest turn (`bus::well_inside`, front lock 42°), and inside the bus a hollow housing over each; a test casts rays out from each tyre's outer wall (nothing may cover it) and samples every body triangle near it at full lock and a little bump (nothing within 1 cm). The sedan is left out of that test until its arches are reshaped. Either way the surface is skinned by `shell.rs` (a station-by-row grid, each cell a panel, glass, lamp or recess with real gaps and dark returns (each region's corner steps back square to its edges and mitred at corners, so a gap keeps one width), plus a faint translucent `SeamShade` band over each gap so it still reads as a line where it is thinner than a pixel on FXAA/no-AA presets; mirrored for the left), trim, a cabin (lining from the same grid, dashboard, seats, console) and one wheel. A test ray-casts every cabin vertex against the body so nothing inside pokes through it.
  - `place::files` writes `Body.glb` (collision as `_COL` convex pieces), `Wheel.glb` and `SteeringWheel.glb` in units; `place::build` makes ordinary Instances (Body MeshPart chassis with a `Paint` SurfaceAppearance, wheel MeshParts, VehicleSeat + Seats with prompts and `Exit`s, VehicleWheels as Make Drivable sets them). The editor writes the files and the CC0 cabin maps (from `assets/vehicles/textures/`, into `assets/vehicles/<Name>/textures/`) into the project on Insert ▸ Vehicle ▸ Sedan.
  - Limitation: no headlight beams yet. The steering wheel's turn is placed from where it was when the car was first seen moving (not saved), so a world saved mid-turn starts from that turn.
- **Surface effects (`crates/scene/src/particles/wheels.rs`)**:
  - `WheelSpray` samples terrain layers, part materials, and `Weather` under each rolling `WheelPart` to emit sand/dirt/gravel dust, rain spray, mud, or snow powder (and stamps wheel ruts into lying snow).

## Creator guide

Step-by-step setup, preset comparison table, tuning advice, Luau scripting examples, and troubleshooting live in `documentation/learn/vehicles.md`.
