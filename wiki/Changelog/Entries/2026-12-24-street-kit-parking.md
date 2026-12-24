---
date: 2026-12-24
---
- **Street kit parking** (`procedural` `street_kit/parking.rs`): WheelStop, CartCorral, PayStation, EvCharger, LotLight, SpeedHump, SpeedTable, ClearanceBar and PipeGuard join `street_kit::KIT` (group "Parking"). Humps are a smooth sheet (`shapes::surface`) with their paint draped over it and collide as convex slabs across. A kit piece can now shine lights (`Fixture::lights`, `KitLight`): a StreetFixture makes them as SpotLights among its children, as a road's streetlights are, so the lot light lights the lot at night. `docs/architecture/splines.md`.
