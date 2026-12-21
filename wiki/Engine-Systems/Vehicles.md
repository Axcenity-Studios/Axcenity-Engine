---
title: Vehicles
type: system
status: current
verified: 2026-12-21
source:
  - crates/physics/src/vehicles.rs
  - crates/core/src/vehicle_preset.rs
  - crates/editor-tools/src/vehicle.rs
  - crates/editor/src/app/vehicles.rs
  - crates/scene/src/particles/wheels.rs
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
  - `VehicleSeat`: extends `Seat` with `Throttle`, `Steer`, `HandBrake`, `MaxSpeed`, `Torque`, `TurnSpeed`, `SteerAngle`, `Gears`, `IdleRpm`, `RedlineRpm`, `Ackermann`, `SteerAtSpeed`, `AntiRoll`, `BodyRoll`, `BrakeStrength`, `CenterOfMassOffset`, and `VehiclePreset`.
  - `VEHICLE_PRESETS`: five coordinated presets (`Classic`, `Car`, `Truck`, `Sports`, `OffRoad`) applied atomically via `World::set_property` when `VehiclePreset` changes.
  - `VehicleWheel`: relative attachment point on the chassis (`Position`, `Orientation`), `Radius`, `SuspensionRestLength`, `SuspensionStiffness`, `SuspensionDamping`, `Friction`, `Steers`, `Driven`, `Brakes`, `WheelPart`, and `WheelPartOrientation`.
- **Physics solver (`crates/physics/src/vehicles.rs`)**:
  - Drives Rapier's `DynamicRayCastVehicleController` at fixed 60 Hz with per-wheel suspension springs, surface-scaled tire grip, Ackermann geometry, speed-sensitive steering, anti-roll bars, and multi-gear torque curves.
  - Writes visual wheel transforms back to each `VehicleWheel.WheelPart` every step and exposes suspension ground loads to the progressive fracture load system (`crates/physics/src/load.rs`).
  - Render interpolation (`crates/physics/src/blend.rs`, `crates/sim/src/lib.rs`) blends driven vehicle poses and seated camera tracking smoothly between 60 Hz physics steps.
- **Editor authoring (`crates/editor-tools/src/vehicle.rs`, `crates/editor/src/app/vehicles.rs`, `crates/editor/src/app/chrome/toolbar.rs`, `crates/editor/src/app/command_palette.rs`)**:
  - **Insert ready-to-drive Car**: `World` ▸ `Vehicle` ▸ `Car` (`Insertable::VEHICLES`).
  - **Make Selected Model Drivable**: available from **World ▸ Vehicle**, **Explorer right-click**, and **Command Palette (`Ctrl+K`)**. Detects wheels by name (`Wheel`/`Tire`/`Tyre`, skipping `Steering`/`Spare`), infers forward axis from wheel or body part names (`FL`/`FR`/`Front`/`Headlight`/`Hood`/`Windshield`), welds non-wheel parts to the largest chassis part, creates `VehicleWheel`s + `DriverSeat` (`VehicleSeat`) + `InteractPrompt` + `Exit` `Attachment`, and selects the seat in a single undo step.
- **Surface effects (`crates/scene/src/particles/wheels.rs`)**:
  - `WheelSpray` samples terrain layers, part materials, and `Weather` under each rolling `WheelPart` to emit sand/dirt/gravel dust, rain spray, mud, or snow powder (and stamps wheel ruts into lying snow).

## Creator guide

Step-by-step setup, preset comparison table, tuning advice, Luau scripting examples, and troubleshooting live in `documentation/learn/vehicles.md`.
