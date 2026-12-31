---
description: Build ready-to-drive cars, trucks, and custom vehicles with Make Drivable, VehicleSeat presets, VehicleWheels, and Luau scripting.
icon: gauge
---

# Vehicles

Axcenity includes a ray-cast vehicle system built on Rapier physics (`VehicleSeat` + `VehicleWheel`) with multi-gear drivetrains, Ackermann steering, anti-roll bars, surface-aware grip, and automatic wheel dust, spray, mud, and snow powder.

There are three ways to add a vehicle to your game:

1. **Insert a ready-to-drive Car** in one click to test driving right away.
2. **Convert any imported 3D car or truck model** with **Make Drivable**.
3. **Assemble a custom vehicle from scratch** using `VehicleSeat` and `VehicleWheel` instances.

---

## 1. Fastest start: insert a ready-to-drive Car, Sedan, Hatchback or City Bus

**Sedan.** On the **World** ribbon tab, click **Vehicle** › **Sedan** for a detailed family car: real size, glass you can see through, lamps, mirrors and a full cabin with seats, seat belts, a dashboard with lit dials and a centre screen, and a steering wheel that turns as you steer. The driver sits on the left; the other four seats each have a **Sit** prompt. To repaint it, select its **Body** › **Paint** in the Explorer and change **Color**. The project must be saved first, because the sedan's model files and cabin textures are written into its `assets/vehicles/Sedan/` folder.

**Hatchback.** On the **World** ribbon tab, click **Vehicle** › **Hatchback** for a five-door hatchback: shorter than the sedan, with a tailgate, larger wheels and the same full cabin. It drives and repaints just as the sedan does (**Body** › **Paint** › **Color**), and its model files go into the project's `assets/vehicles/Hatchback/` folder, so save the project first.

**City Bus.** On the **World** ribbon tab, click **Vehicle** › **City Bus** for a detailed 12 m low-floor bus: real size, glass you can see through, lamps, mirrors, a headsign front, side and rear, and a whole inside you can walk through, with seats, poles, straps, a next-stop sign and a driver's cab whose steering wheel turns as you steer. Press **E** at the driver's seat to drive; every passenger seat has a **Sit** prompt. Set the bus's **DoorsOpen** attribute (None, Front, Rear or Both) to open its doors, and **Kneel** to lower its front kerb-side corner. To repaint it, select its **Body** › **Paint** (or **Livery** for the band) in the Explorer and change **Color**. The project must be saved first, because the bus's model files and textures are written into its `assets/vehicles/City Bus/` folder.

**Car.** For a simple block car to test with:

1. On the **World** ribbon tab, click **Vehicle** › **Car**.
2. Press **Play**.
3. Walk up to the car and press **E** (Interact) to climb into the driver's seat.
4. Drive with **W / S** (throttle and brake), **A / D** (steer), **Space** (handbrake), and **E** or **Jump** to step out.

The inserted `Car` is made of ordinary Instances (`Model`, `Part`, `VehicleSeat`, `VehicleWheel`, `WeldConstraint`, `InteractPrompt`). Inspect it in the Explorer and Properties panels to see how all the pieces connect.

---

## 2. Turn any imported 3D model into a vehicle (`Make Drivable`)

If you imported a `.glb`, `.gltf`, or `.fbx` car, pickup truck, van, or cart, **Make Drivable** rigs the entire vehicle in **one undo step**.

### Prepare your model

1. Keep the vehicle's parts grouped inside a **`Model`** in the Explorer.
2. Make sure each wheel is its own separate `MeshPart` or `Part` (not merged into the body mesh) with **`Wheel`**, **`Tire`**, or **`Tyre`** in its name.

How Make Drivable reads the wheels:

- Recommended wheel names: **`Wheel_FL`**, **`Wheel_FR`**, **`Wheel_RL`**, **`Wheel_RR`** (`Front`/`Rear`, `LF`/`RF`/`LB`/`RB` are also recognized).
- Parts named `SteeringWheel` or `SpareWheel` are automatically ignored as road wheels.
- If your wheel names don't say front/rear, Make Drivable checks body parts named `Headlight`, `Hood`, `Bonnet`, `Grille`, or `Windshield` to determine which way is forward.

### Run Make Drivable

Use any of these three shortcuts (while stopped, not during Play):

- **Ribbon:** select the car `Model` and click **World** › **Vehicle** › **Make Selected Model Drivable**.
- **Explorer:** right-click the car `Model` and choose **Make Drivable**.
- **Command Palette (`Ctrl+K`):** search **`Make Selected Model Drivable`**.

### What Make Drivable creates automatically

- **Chassis selection:** picks the largest non-wheel part as the unanchored chassis and welds every other body part to it with `WeldConstraint`s.
- **Four (or more) `VehicleWheel`s:** placed under the chassis at each wheel's center with matching `Radius`, suspension rest length, steering (front wheels), drive (rear-wheel drive for trucks/vans/pickups, front-wheel drive for cars), braking, and `WheelPart` / `WheelPartOrientation` linked so your hubcaps face outward as the wheels spin and steer.
- **`DriverSeat` (`VehicleSeat`):** welded inside the cabin with an automatic `VehiclePreset` (`Truck` if the model name contains `truck`, `pickup`, `van`, `lorry`, or `jeep`; otherwise `Car`).
- **Get in / out:** an **`InteractPrompt`** (`Drive`) and an **`Exit` Attachment** beside the driver's door.

After running Make Drivable, the new `DriverSeat` is selected automatically so you can immediately tune its properties, and the **Output** panel tells you what was created (including a warning if forward direction had to be guessed).

> **Drove backwards?** Press **Ctrl+Z** to undo, rename the front wheels with `FL`/`FR` or `Front` (and rear wheels with `RL`/`RR` or `Rear`), and run **Make Drivable** again.

---

## 3. Choose a driving preset (`VehiclePreset`)

Select the vehicle's `VehicleSeat` and choose a **`VehiclePreset`** in Properties. Picking a preset writes a coordinated set of 12 driving properties (`MaxSpeed`, `Torque`, `TurnSpeed`, `SteerAngle`, `Gears`, `IdleRpm`, `RedlineRpm`, `Ackermann`, `SteerAtSpeed`, `AntiRoll`, `BodyRoll`, `BrakeStrength`). Tuning any individual property afterwards keeps your edits.

| Preset | Best for | MaxSpeed | Torque | Gears | SteerAngle | Ackermann | AntiRoll | BrakeStrength |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **`Classic`** | Arcade / simple carts | 60 | 80 | 0 (direct) | 30° | 0.0 | 0 | 0 (reverse on S) |
| **`Car`** | Everyday road cars | 90 | 90 | 5 | 35° | 1.0 | 40 | 110 |
| **`Truck`** | Pickups, vans, utility trucks | 75 | 70 | 4 | 38° | 1.0 | 30 | 90 |
| **`Sports`** | High-speed coupes & racers | 140 | 120 | 6 | 30° | 0.8 | 70 | 150 |
| **`OffRoad`** | Rough terrain & trails | 70 | 95 | 4 | 40° | 1.0 | 15 | 100 |

- **`Gears` > 0** enables an automatic multi-gear transmission with `IdleRpm` and `RedlineRpm`, so acceleration feels weighted and `S` applies dedicated brakes (`BrakeStrength`) before shifting into reverse.
- **`Ackermann`** turns the inside front wheel sharper than the outside wheel through corners.
- **`SteerAtSpeed`** narrows the maximum steering angle at highway speed so the vehicle stays planted instead of spinning out.
- **`SteeringWheel`** turns a steering wheel in the cabin as you steer: point it at an unwelded, anchored part whose Z axis runs up the column toward the driver (as a wheel's `WheelPart` is left unwelded). **`SteeringRatio`** (14 by default) is how many times as far it turns as the wheels.
- **`AntiRoll`** reduces body lean in corners without making bumps feel harsh; **`OffRoad`** keeps it soft so every tire stays in contact on uneven terrain.

---

## 4. Build a custom vehicle from scratch

To assemble a bespoke vehicle (such as a 6-wheel rover, forklift, or kart):

1. Create a **`Model`** and add your chassis `Part` or `MeshPart` (`Anchored = false`, `CanCollide = true`).
2. Insert a **`VehicleSeat`** (`World` › `Vehicle` › `VehicleSeat`), position it upright facing **-Z** (vehicle forward), set `Anchored = false`, and weld it to the chassis with a **`WeldConstraint`**.
3. Insert **`VehicleWheel`** instances as children of the chassis (one per wheel), set up as below.
4. Optional: add an **`InteractPrompt`** inside the seat (or chassis) and an **`Exit`** `Attachment` outside the door so players dismount cleanly.

Set up each `VehicleWheel` like this:

- Set each wheel's `Position` relative to the chassis center (where the wheel hub sits at rest).
- Keep `Orientation` at `[0, 0, 0]` so the wheel rolls along `-Z`, turns around `X`, and compresses along `Y`.
- Set `Radius` to half the visual tire's height.
- Enable **`Steers`** on steerable wheels, **`Driven`** on powered wheels (FWD, RWD, or AWD), and **`Brakes`** on braked wheels.
- Link **`WheelPart`** to your visual tire mesh (make the visual tire `Anchored = true` and `CanCollide = false` so the ray-cast wheel drives its spin and steering smoothly without double-colliding).

---

## 5. Tuning suspension, grip, and surface effects

### Suspension (`VehicleWheel`)

- **`SuspensionRestLength`:** spring length above the wheel hub. Longer travel absorbs rough desert washes and curbs better; shorter travel keeps sports cars low and tight.
- **`SuspensionStiffness`:** spring force per unit of compression (independent of vehicle mass). The default `100` compresses roughly `0.5` units at rest on a 4-wheel car.
- **`SuspensionDamping`:** settles bounces after jumps or bumps. Higher values feel firmer; lower values feel floatier.

### Grip and stability

- **`Friction` (`VehicleWheel`):** tire grip baseline on Plastic. Ground surfaces automatically scale grip—`Concrete` and asphalt grip strongly, while `Ice` slides smoothly and increases braking distance.
- **`CenterOfMassOffset` (`VehicleSeat`):** lowers the vehicle's center of mass (`Y < 0`) to prevent tall trucks or SUVs from flipping during sharp turns.

### Automatic dust, spray, mud, and snow

Every rolling `VehicleWheel` with a `WheelPart` automatically reads the terrain layer or part material beneath it and the active `Weather`:

- **Dry sand / dirt / gravel:** billows trailing dust clouds behind and outward from the tires (soft-faded around the vehicle body).
- **Wet roads / wet earth:** kicks up road spray or mud.
- **Lying snow:** throws white snow powder and presses wheel ruts into the snow field.

No extra particle scripts are required.

---

## 6. Scripting vehicles in Luau

You can read driver state, throttle, steering, and speed directly from `VehicleSeat`, or seat/unseat players from a server `Script`:

```luau
-- Server Script: put a player in the driver's seat and monitor speed
local seat = world.MyTruck.DriverSeat

seat:GetPropertyChangedSignal("Occupant"):Connect(function()
	if seat.Occupant then
		print("Driver entered:", seat.Occupant.Parent.Name)
	else
		print("Driver exited")
	end
end)

-- Seat a player programmatically:
local function enterVehicle(player)
	local char = player.Character
	local ctrl = char and char:FindFirstChildOfClass("ThirdPersonController")
	if ctrl and seat.Occupant == nil then
		seat:Sit(ctrl)
	end
end
```

On the client (for a speedometer HUD, engine pitch, or brake lights):

```luau
local RunService = game:GetService("RunService")
local seat = world.MyTruck.DriverSeat
local chassis = world.MyTruck.Chassis

RunService.Update:Connect(function()
	local speed = chassis.AssemblyLinearVelocity.Magnitude
	-- Throttle (-1..1), Steer (-1..1), HandBrake (boolean)
	local braking = seat.HandBrake or (seat.Throttle < -0.1 and speed > 2)
	-- Update brake lights, engine pitch, or HUD here
end)
```

> **Multiplayer:** Vehicles use client-owned physics while a player is seated so steering and throttle respond with zero input lag, while other players receive smooth interpolated updates from the server.

---

## 7. Troubleshooting

| Symptom | Fix |
|---|---|
| **Make Drivable says "Found 0 wheels"** | Split wheels into separate mesh objects in your 3D tool and include `Wheel`, `Tire`, or `Tyre` in each wheel's name (`Wheel_FL`, `Wheel_FR`, `Wheel_RL`, `Wheel_RR`). |
| **Vehicle drives backwards** | Undo, include `FL`/`FR`/`Front` and `RL`/`RR`/`Rear` in wheel names so forward detection is unambiguous, and run Make Drivable again. |
| **Car bounces or floats high** | Lower `SuspensionStiffness` or `SuspensionRestLength` on the `VehicleWheel`s, or increase `SuspensionDamping`. |
| **Visual wheels don't spin or fight the ground** | Make sure each `VehicleWheel.WheelPart` points to its visual tire mesh, and that the visual tire has `Anchored = true` and `CanCollide = false`. |
| **Tall truck tips over in sharp turns** | Lower `CenterOfMassOffset` (for example `(0, -1.2, 0)`), increase `AntiRoll`, or reduce `SteerAtSpeed`. |
| **No driver prompt appears** | Ensure an `InteractPrompt` is enabled on the seat or chassis, or sit the player's `ThirdPersonController` via `seat:Sit(controller)`. |

---

## Related reference

- [VehicleSeat API](../api/classes/VehicleSeat.md)
- [VehicleWheel API](../api/classes/VehicleWheel.md)
- [Physics and collisions](physics.md)
