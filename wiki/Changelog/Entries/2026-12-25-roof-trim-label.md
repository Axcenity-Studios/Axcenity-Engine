---
date: 2026-12-25
by: Claude
---
- **The roof's Trim setting has a name in Properties** (`crates/editor/src/properties/labels.rs`): PlanRoof's `Trim` (each part's own material, added with the gable trim work) had no section, so it fell into "Other" and the building settings test failed on main. It is now "Trim and flashing" under Advanced.
