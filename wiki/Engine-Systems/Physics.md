---
title: Physics
type: system
status: current
implementation: implemented
crates: [physics]
source: [crates/physics/src/lib.rs, crates/physics/src/load.rs, crates/physics/src/carry.rs, crates/physics/src/blast.rs, crates/physics/src/sync.rs, crates/physics/src/assembly.rs, crates/physics/src/joints.rs, crates/physics/src/gears.rs, crates/physics/src/ropes.rs, crates/physics/src/cloths.rs, crates/core/src/rope.rs, crates/core/src/cloth.rs, crates/scene/src/ropes.rs, crates/scene/src/cloths.rs, crates/anim/src/garment_cloth.rs, crates/scene/src/garment_cloth.rs, crates/physics/src/movers.rs, crates/physics/src/vehicles.rs, crates/physics/src/fracture.rs, crates/physics/src/progressive.rs, crates/physics/src/query.rs, crates/physics/src/shapes.rs, crates/physics/src/material.rs, crates/physics/src/mass.rs, crates/physics/src/api.rs, crates/physics/src/drag.rs]
docs: [docs/architecture/physics.md, docs/architecture/fracture.md, docs/architecture/solid-modeling.md, crates/physics/CLAUDE.md]
verified: 2026-11-11
verified_commit: 19c7179d
tags: [system/physics]
---

# Physics

> [!summary]
> `physics` simulates the World's unanchored parts with **rapier3d 0.36** (feature `parallel`, on physics' **own rayon pool of at most 12 threads**) at a **fixed 60 Hz** (accumulator, at most 10 steps a frame), and hosts **draw moving parts between steps** (interpolation, G3). Welded parts are one rapier body (assemblies); joints, movers, ray-cast vehicles, ragdolls, breaking joints, shattering Fractures and Progressive ones that break a piece at a time into welded chunks (AP3b; pieces read and their shapes made when the Fracture loads, AP3c), Fractures that break under weight (`LoadStrength`, destruction D1), and blasts (`world:Blast`, D3) sit on top. It finds script changes by comparing each part with what it last read or wrote, and writes poses and velocities back once per frame. Spatial queries (`raycast`, `shapecast`, `parts_in_*`) never step or write. **Implemented.**

## Architecture

```mermaid
flowchart LR
  W[(World)] -->|"sync: parts whose revision moved<br/>(not physics' own writes), per-service<br/>structure version for reparents"| RB[rapier bodies + colliders]
  RB --> ST["substeps at 60 Hz<br/>wind, servos, movers, vehicles<br/>→ rapier step → place wheels,<br/>break overloaded joints"]
  ST --> TC[touch tracking:<br/>Touched / TouchEnded queues]
  ST -->|"write_back once per frame,<br/>awake bodies only"| W
  Q["Queries: raycast, shapecast,<br/>parts_in_box/radius/part<br/>(WorkspaceBounds kept by revision)"] -.reads.-> W
```

- **Layers** (cohesion pass CW6.1): backend (rapier, inside the crate) → engine-facing API (`physics::api` and the crate root, `core` types only; a test keeps rapier out of `api.rs`) → simulation (`Physics::step`) → editor properties (`core` class defaults, Properties' Physics group) → Lua (`script/src/physical.rs`). No backend trait: a second backend isn't planned. Details: `docs/architecture/physics.md`, "Layers".
- **Drag** (CW6.2, `drag.rs`): per-part `LinearDrag`, `AngularDrag` (0.5 default, the old global spin slowing) and `RollingFriction` (extra spin drag only in steps with an active contact) on the assembly's root; scripts get `ApplyForce`/`ApplyTorque(…, seconds?)` and `AssemblyLinearMomentum`.
- **Riders** (AP2a, `riders.rs`): characters standing on unanchored parts, as hosts add them each frame (`Physics::add_riders`), get rapier's pair filter on their colliders for that frame's steps, which leaves out their contacts with the ridden body, so a physics lift isn't stalled by the anchored feet on it. `riders::Hooks` answers the filter and the material weights' contact hook (`Weighted`) together; colliders with neither run no hook.
- **Bodies**: anchored → fixed collider; unanchored → dynamic body. An assembly (WeldConstraint union-find) is one body at its root part with offset colliders; it's rebuilt, not edited in place, when its parts or poses change.
- **Shapes**: built-ins; MeshParts by `CollisionFidelity` (R15.2): Default is the model's own `_COL` collision pieces when it has any (`shapes::own_pieces`), else the convex hull of their model (kept by model and size, `shapes::hull`); already-convex small models as their own triangles; UnionOperations by `CollisionFidelity`; terrain heightfields; colliding foliage.
- **Touches**: a pair with a solver contact after a step, newly, is queued; it ends after 3 steps apart. Resting contacts at the start aren't reported. Two anchored parts never touch.
- **Rest** (weapons POC E4, `rest.rs`): after each step, an awake dynamic body that has stayed within 0.025 units (half rapier's sleep speed over that time) of where it last moved for 1 s is marked still for rapier, and its sleep speed is held at 1 unit a second until it leaves that place, so one rocking in place (a MeshPart of several `_COL` pieces did, L-POC-3; the weapons blockout pistol was fast at every other step, finding 6) sleeps. Bodies still moving are left to rapier's own rule.
- **Joint springs and friction** (mechanisms M2, `joints.rs` `spring`, `friction`): a hinge, prismatic or cylindrical constraint's `ActuatorType` Spring is rapier's force-based spring toward `TargetAngle`/`TargetPosition`; with no actuator, `AngularFriction`/`Friction` is a servo-stiff position motor capped at that torque or force, its hold point moved along in `drive` once it slips 0.01 in a step. A velocity motor was tried first and crept under a steady load. A Visible prismatic is drawn as a piston (`scene/src/constraints.rs` `piston`).
- **Gears** (mechanisms M3, `gears.rs`): GearConstraint couples two joints' motion by a ratio (gears, belts, rack and pinion). rapier has no gear joint, so before each step `gears::apply` pushes the joints' bodies with equal and opposite impulses along each joint's axis to match the speeds, plus a fifth of the position drift a step. It applies once a step, outside rapier's solver: a heavy load lags a step and is caught up by the drift term.
- **Ropes** (AP6, `ropes.rs`,): a `Rope` Instance between two Attachments is a rapier soft body (particles, tension-only edges, optional bend edges and ball collision wire). Ends on unanchored parts are attached two-way, ends on anchored or held parts are pinned; tension-only tethers from pinned ends stop heavy loads stretching it. `GlobalWind` blows it per particle. Positions go to `World::set_soft_shape` and `scene/src/ropes.rs` draws a tube; the editor draws the catenary rest curve (`core::rope::rest_points`). Not replicated: each device simulates its own. A `LinkMesh` draws the rope with the developer's own model instead, as stiff links (chains) or bent along it (cables), in `scene/src/rope_links.rs`.
- **Cloth** (AP6, `cloths.rs`): a `Cloth` hangs by its top edge between two Attachments as a rapier soft-body grid (tension-only stretch and shear edges, bend edges), held all along its edge or at its corners, pinned to anchored or held parts (a cape on a character's back) or attached two-way to unanchored ones, blown along its normals by `GlobalWind`. The scene draws a two-sided sheet from `World::soft_shape`. Not replicated.
- **Clothing as cloth** (AP6, `anim` `garment_cloth.rs`): a `ClothSimulation` inside a worn garment swings its loose cloth with its own small Verlet solver (not rapier), each corner free to swing by how far it hangs off the body's own skin (else its capsules, `Animators::body_capsules`) and pushed out of the capsules, with lengths scaled to the body's height and gravity at one g at the Workspace's default `Gravity`. It writes `World::soft_shape` like a Cloth, and `scene` `garment_cloth.rs` draws the garment from it instead of the GPU skin. Since 2026-12-24 it also folds where the body squeezes the cloth (`Folds`: each side measured against its rest length along the limb, ridges across the limb whose phase runs along the skeleton), every worn top and bottom gets one from the applier (`CLOTH_SLOTS`), and only the 8 garments nearest the viewer, within 40 units, are simulated. Where no time passes, an update is long or the body jumps far in one update (a scrubbed or paused pose, a cut, a short teleport), the cloth is carried along with the body and settles from there instead of stretching back from its old place. Since then too, corners lying within 5 cm of the skin are tied to it, and drawn nearer the skin where the garment's own skinning stretches the cloth, so a loose shirt's back is pulled taut over a crouch instead of keeping its slack in lumps. Where the garment's own skinning squeezes the cloth (behind an armpit as the arm swings back), the squeezed corners are smoothed toward their neighbours so the cloth doesn't fold over on itself in sharp flaps (since 2026-12-30 never nearer skin the body draws than they lay, or than 4 mm: inside a bent elbow the smoothing took a fisherman sweater's sleeve into the forearm, which showed through it in a run); the default shirt's own weights change from back to sleeve over a wider band behind each armpit too (`armhole_weights.py`), since cloth standing off the skin folds where the skin's own sharp change doesn't. The default shirt's loose back and sides are also drawn in nearer the body (`garment_refit.py`, 2026-12-25: the back 32 to 13 mm off the skin at rest, 6 mm kept in every build), so a sprint or a landing has less slack to crease. Last, cloth that the skinning or a fold turns inside out (under a lowered arm, at the jeans' fly in a crouch) is smoothed toward its neighbours until it faces out again (`Sim::untangle`, 2026-12-25), which took away the jagged flap under the arm and the flap at the crotch in the landing. After them, no corner tied to the skin may come nearer it than 4 mm, or than it lay before it folded (`SkinFloor`, 2026-12-29): a fold pushes along the garment's own normals, which point into the arm where a stride squeezes a sleeve, and the tucked T-shirt's sleeve went up to 8 mm into the upper arm in specks. A sleeve's corners are also kept 6 mm off the drawn skin on another side of the body, the nearest of a few corners noted at rest, found again each update as posed (`Guard`, 2026-12-31): with the arms raised a sleeve slides over the side of the chest behind the armpit, which showed through the polo hanging and climbing (skin seen through the shirts in those moves 1,747 to 877 pixels, at 0.004 to 0.055 ms a shirt). As the chest bends forward (a landing, a crouch, a roll), the default shirt leans on a corrective shape of its own that pulls its back taut and flattens its modelled folds, normals too, and the folds painted into the back of its normal and colour maps are taken out (`back_bent.py`, `Corrective_Back_Bent`, 2026-12-25); the ties move with it, so the diagonal crease from the right shoulder blade in the landing is gone. The ties and the folds measure the cloth at rest on the body as its sliders shape it (`shaped_rest`, 2026-12-29): measured at the file's own rest, the shortest legs read as a third squeezed and the trousers were smoothed into the hips and thighs, with the skin showing through in holes a hand wide; a slider moved starts the cloth again. A garment's cloth is kept outside the cloth of the garments worn under it on the same body, by the items' wearing order (`WearingOrder`, written by the applier; `garment_layers.rs`, 2026-12-29): before, each garment's cloth moved on its own and the jeans came through most tops' back hems in a walk. The ties are whole within 16 units of the viewer and fade out by 24; farther they cost nothing. On the cloud container the default shirt and jeans each take about 0.3 ms an update untied and 0.55 ms tied, so a character in both costs about 0.6 ms more near the camera, and the 8 simulated garments at most about 2.4 ms more.
- **Characters are not bodies** ([ADR-0007](../Architecture/Architecture-Decisions/ADR-0007-Fixed-Step-Physics-And-Kinematic-Characters.md)): the host holds their parts kinematic before each step.
- **Determinism**: body order is deterministic (`BTreeMap`), the step is fixed; cross-machine determinism is not a goal ([ADR-0014](../Architecture/Architecture-Decisions/ADR-0014-Determinism-Not-Required.md)).

## Execution flow

Frame steps (from [Frame schedule](Frame-Schedule.md)): `physics.hold` (network-owned bodies), `physics.kinematic` (characters and agents), `physics.shatters` (scripts' `Shatter` calls), `physics.step` → `Physics::step` = `sync` → N × `substep` → `write_back` (each a profiler span), then `touches.began`, `touches.ended`, `breaks`.

## Dependencies

`core`, `assets` (MeshPart hulls). `mesh_edit` only in tests. **Never** `character` or `nav` (they query physics).

## Performance

**Measured** (details: [Optimization log](../Performance/Optimization-Log.md)):

| Change | Result |
|---|---|
| M3 sync overhaul + `parallel` (cloud, S10k) | Physics 11.32 → 8.87 ms (test runner), 9.91 → 8.15 (server); sync 1.6–1.7 → 0.7 ms; rapier's step −17% on 4 cores |
| MeshPart hulls kept by model and size (PR #21) | Biome patch Input 30.9 → 0.006 ms (the mouse ray built hulls of 2–3 M corners every frame) |
| A model's hull keeps at most 128 corners (`shapes::HULL_CORNERS`, 2026-12-23) | Textured rock stress scene (16 rocks of 250,000 triangles, hulls of 1,842 corners): the weather's sky-visibility rays every 8th frame 55 → 5 ms (cloud), 21–27 ms on the PC before; 768 rays against one hull 25 → 2.3 ms |
| L4 query bounds (PR #59) | S10k Characters 2.05 → 0.31 ms: rays no longer read every part's Position and Size by name |
| Step part 1 (#84): forces reset only on pushed bodies, sorted touch merge with a per-collider owner table (`owners.rs`), `set_known_property`, motion-only re-reads, `Changed` skip for unwatched Instances | S10k test runner Physics 6.12 → 4.73 ms, Heartbeat 1.10 → 0.54, frame 8.07 → 6.09 (container) |
| Own thread pool (#86, #93) | Desktop unpinned S10k Physics 2.71 → 2.19 ms, frame 3.37 → 2.81; rayon's global pool (32 threads) oversubscribed. Steps sharing the pool take turns (fixed a deadlock) |
| Drag properties (CP6, container, 7 alternating rounds, step medians) | 1k bodies 1.18 → 1.33 ms, 5k 5.10 → 5.37, 10k 10.56 → 10.99: within this container's ±20% swing; recheck on the PC |
| AP0 baseline (2026-12-02, `51d15fd`; `docs/research/advanced-physics/README.md` §5) | Desktop (9950X3D): S10k Physics 1.4 ms of a 2.0 ms frame; piles of 4k/10k bodies 6.4/18.6 ms a step falling, 5.9/8.1 at rest; 2,000 ball sockets 2.8 ms; raycast across 7.9 µs over 10,000 parts. Server with 8 players: Network send 1.4 ms (S10k) to 3.7 ms (4,000 bodies), as much as physics or more. Cloud container about 2.5–3.5× slower |
| What's left on S10k | Mostly rapier itself; ~0.8 µs per `World::set_property` in write-back for ~1,100 moving parts; 58% of S10k frame instructions are physics (PR #59 Callgrind) |

`parallel` costs a little in tiny scenes (`vehicle` 0.05–0.07 → 0.19 ms).

## Interpolation (G3)

Above 60 fps most frames run no step. Before a frame's last step, physics remembers each awake dynamic body's pose; `Physics::blends` then lists a `Blend` for every part that moved, worked out only when a host that draws asks (`physics/src/blend.rs`, PR #110). The draw list places those parts at `Physics::blend_alpha` between the two poses (`Sim::blends`); the World itself keeps the stepped values, so scripts and replication are unaffected. Everything moving is blended, what the camera follows too: hosts move the following camera by the followed body's drawn offset (`Sim::camera_draw_offset`, 2026-12-20), where before the followed body was drawn stepped and the world went past a driver in 60 Hz jumps.

## Solver settings

rapier keeps its defaults (4 iterations, a stabilization pass): fewer made stacks fall and chains stretch (measured in `docs/benchmarks.md`, "Physics step, part 3"). A touching pair keeps its contact points until it has moved 0.1 units (`CONTACT_RECYCLE_DISTANCE`, PR #99), which keeps short stacks standing.

## Configuration

`AXCENITY_PHYSICS_THREADS` sets the pool size (results don't depend on it). `Workspace.Gravity` (196.2 units/s²), `Workspace.GlobalWind`, collision groups (`collision-groups.json`, max 32), `PhysicalProperties` per part, `RAGDOLL_ITERATIONS`. Debug builds with `AXCENITY_PHYSICS_VERIFY` cross-check incremental sync against a full read (`sync.rs`).

## Testing

`cargo nextest run -p axcenity-physics` (128 tests: `sync_tests.rs`, `assembly_tests.rs`, `joint_tests.rs`, `break_tests.rs`, `fracture_tests.rs`, `progressive_tests.rs`, `load_tests.rs`, `blast_tests.rs`, `vehicle_tests.rs`, `vehicle_drive_tests.rs`, `query_tests.rs`, `mover_tests.rs`, `rope_tests.rs`, `cloth_tests.rs`); player tests for vehicles, ragdolls, destruction.

## Limitations

- Setting `Position` stops a part (decided in Phase 6).
- A MeshPart whose model has no `_COL` pieces collides as its convex hull by default: hollows are filled unless it's set to `PreciseConvexDecomposition` (decomposed when first needed, slow for big models) or the model gets pieces (R15.2; the Model Studio's Collision fold makes them as a box, a hull or convex pieces, R15.2b).
- Ragdolls can push a joint past its limit for a few frames on a hard landing (a light hand landed on bends back furthest: the solver can't fully hold the body's weight on it). Since 2026-12-24 a limit is pushed back at up to 30 radians a second (vendored rapier patch; rapier's 3 left fallen ragdolls' hips, wrists and elbows stuck tens of degrees past), so across 36 hard falls it's under 1% of frames and none is left past.
- Joined parts don't collide; a BallSocketConstraint's `CollideBeyond` makes them collide away from the joint (2026-12-24, `joints::Apart`, for a ragdoll's arm and chest). For two capsules the hook replaces rapier's contact with its own between the first and the far part of the second; while the pair barely moves rapier reuses that contact without asking again.
- A thin body twisted about an axis well off its length (a ball socket's frame turned away from the moved part) slides past its twist limit while it's swung against a swing limit: the swing rows' push spins it about its light long axis faster than the solver's iterations undo. Keep a twisting joint's X along the moved part, as the humanoid ragdoll does. A limb pressed under the body can also be pushed past its twist limit while lying.
- Lag compensation (Phase 81) not built.
- One friction coefficient (no separate static friction); acceleration isn't a property (CP6).
- Water holds parts up and drags them (AP1b, `physics/src/buoyancy.rs`, `docs/architecture/water.md`), and with `WavePhysics` on floats ride the drawn waves (AP1c, the CPU copy `core::water::waves` must match `water.wgsl`), and characters swim in it (AP1d, `character/src/swim.rs`: a controller mode in the character's own frame step, not the fixed step, since characters are ray-probe controllers, ADR-0007; predicted like the rest of their movement, and the server's checks count swimming as standing). Splashes (AP1e, `scene/src/particles/splashes.rs`) are cosmetic, made on each drawing device from how parts moved, never by the physics or the server; the editor's Water overlay reads the buoyancy points through `DebugView::floats` without changing them. Buoyancy samples at most 27 points a collider, so a thin long part floats by a coarse grid. There are no force volumes besides the global wind, and characters can't push or ride dynamic bodies (EA05-05). The advanced physics program's AP0 audit plans these (`docs/research/advanced-physics/README.md`).
- Vehicles (V1 driving model, `physics/src/vehicles.rs`): the gearbox is automatic with one built-in torque curve; no clutch, differential split, traction control or ABS; the tyres don't spin faster than the ground (rapier's controller turns the wheels from the ground speed), so there's no wheelspin or burnout; grip follows the ground part's material but not a Terrain's paint (terrain colliders have one friction). `BodyRoll` needs our patch to rapier (`roll_influence` made public, `vendor/README.md`).
- Ropes and cloth (AP6) use the vendored rapier soft-body solver (`vendor/rapier3d/src/dynamics/soft_body/`). They aren't replicated (each device simulates its own, so they can differ between players), don't tear, and don't collide with each other or themselves. Cloth hangs only from a top edge between two Attachments (no draped tablecloths laid flat, no image on it yet), and clothing worn on a character (`ClothSimulation`) collides only with its own body's capsules, not the world or other garments (a loose shirt worn under a jacket can swing through it). A garment's folds are made in its corners, so on MakeHuman's garments (1,000 to 5,000 corners) a fold is about five of its sides long (three looked lumpy): finer creases need a wrinkle detail in the shader. A 16 × 16 cloth costs about 1 ms a step on the cloud container. A 64-point rope adds 0.07–0.13 ms a step on the cloud container.

## Development guidance

- Preserve deterministic body order and the fixed-step accumulator. Wake bodies after external state edits. Keep touch tracking in step with collider changes.
- Queries must not step or write back.
- Keep `nav`'s `part_key` (`SHAPE_PROPERTIES`) in step with what `physics::part_solids` reads.

## Related documentation

`docs/architecture/physics.md`, `fracture.md`, `solid-modeling.md`; [Characters](Characters.md), [Navigation and AI](Navigation-and-AI.md), [Mesh editing and CSG](Mesh-Editing-and-CSG.md)
