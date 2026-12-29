---
date: 2026-12-29
---
- **Place panel: Vehicles** (`editor` `app/place_vehicles.rs`): a tile per built-in vehicle (`procedural::vehicles::KINDS`; the pictures are the editor's, by name, the plain car's for a kind with none yet). Armed like a street piece: a blueprint box the size of the body under the mouse, front toward the camera, `,` and `.` turn it; a click is `EditorApp::insert_vehicle_at` (Insert ▸ Vehicle's code, now at a spot and a turn; `place_vehicles::turn_about` turns the Model's parts). `docs/editor/place.md`.
