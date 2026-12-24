---
date: 2026-12-23
history: none
pages: none
by: Claude
---
- **Roof coverings** (`floor_plan/roofing.rs`, `app/roof_coverings.rs`, `assets/roofing/`): PlanRoof `Covering` picks one of ten coverings from Paul's roofing sheet (asphalt shingles, clay S tiles, concrete tiles, natural and synthetic slate, standing seam, corrugated, cedar shakes, aged copper, gravel). Their maps are generated (`make.py`, CC0), one copy 8 units with whole courses, laid per slope from its eave; seams, eave curves and the covering's own ridge and hip caps are one swept MeshPart per roof. Swept pieces with a material file are now tinted by their colour (`Mat_<material>_tint`), as Parts are.
