---
date: 2026-12-25
---
- **A roof's trim and flashing can be picked in the Floor Plan panel** (`editor` `app/roof_trim_rows.rs`; Paul 2026-12-25 "changing the color and material to wood vinyl metal etc"): the Roof step's Trim row, under Covering, sets the whole roof's fascia, rakes, soffit, gutters and flashing to painted, vinyl, metal, copper, wood, a library wood or black metal, or anything from More, with a colour and a reset; Set parts apart has the same row for each part and the ridge caps. It writes the roof's `Trim` property, one undo step a pick (a colour dragged is one step).
