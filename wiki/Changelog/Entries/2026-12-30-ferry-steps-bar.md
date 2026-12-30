---
date: 2026-12-30
---
- **Ferries get the trains' bottom bar and status words** (`editor` `app/transit_ferry_bar.rs`, `procedural` `ferry/placed.rs` `free_berth`): Insert a ferry puts it in the berth of the nearest slip no ferry lies at, else on the water under the camera's aim, else nothing with a toast saying why (never round the camera). The Ferries page with nothing selected opens the route steps; a scene pill shows the steps and the next button; one Console line per step change feeds the status bar, and `Situation::PickSlip` while picking. With no water, step 1 says so and Add water opens the Terrain Studio's Water brush (a WaterVolume without a Terrain). Tests `app/transit_ferry_bar_tests.rs`. `docs/editor/ferries.md`.
