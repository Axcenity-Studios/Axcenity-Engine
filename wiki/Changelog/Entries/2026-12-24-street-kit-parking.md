---
date: 2026-12-24
---
- **Street kit parking** (`procedural` `street_kit/parking.rs`): WheelStop, CartCorral, PayStation, EvCharger, LotLight, SpeedHump, SpeedTable, ClearanceBar and PipeGuard join `street_kit::KIT` (group "Parking"). Humps are a smooth sheet (`shapes::surface`) with their paint draped over it and collide as convex slabs across. The lot light's heads glow but cast no light yet (a placed StreetFixture makes MeshParts only). `docs/architecture/splines.md`.
