---
date: 2026-12-24
history: Supported formats and System dependencies list the DXF reader
pages: Asset-Pipeline/Supported-Formats, Architecture/System-Dependencies
by: Claude
---
- **DXF floor plans to trace over** (architecture plan stage 4, "plans in"; `convert` `dxf.rs` `Dxf`, `read_underlay`; core class `PlanUnderlay`; editor `app/floor_plan_underlay.rs`, `viewport/underlay.rs`): the Floor Plan panel's Import DXF lays a CAD floor plan under the edited level at its real size, faint and in its layers' colours, with layers to hide, opacity, units and Snap; wall corners snap to its lines through the plan's part-edge snapping (`PlanInput::underlay_lines`). The `dxf` crate (MIT) reads it; a broken, huge or empty file is refused with a plain reason, blocks that place themselves stop, and a reader panic is caught. A PlanUnderlay makes nothing, so `procedural` leaves it out of the plan's hash. **Decision:** DWG only through the user's own CAD program (LibreDWG is GPL). `docs/editor/floor-plans.md`.
