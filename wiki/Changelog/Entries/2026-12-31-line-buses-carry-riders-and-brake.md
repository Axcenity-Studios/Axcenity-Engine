---
date: 2026-12-31
---
- **Line buses keep riders and stop for people** (`procedural/src/transit/buses.rs`): a line bus's Body gets `CarriesRiders`, so a rider isn't left in the road after a slow frame or a corner, and the bus brakes for a person in the road ahead (`braked`, running its timetable late by `held`) instead of shoving them onto its nose and carrying them (town walk 2026-12-31, findings 7 and 8). One ride test per vehicle that carries riders: metro, regional train, ferry round a bend, bus round a corner.
