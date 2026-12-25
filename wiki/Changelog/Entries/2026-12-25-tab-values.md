---
date: 2026-12-25
---
- **Tab moves to the next typed value in floor plans** (`viewport/floor_plan/tab_values.rs`, `typed_line::take_tab`; shared tool rule 8): while a wall, railing, ramp or road is drawn, Tab goes from the typed length on to its angle and Shift+Tab back; while a Select box is typed into (a corner's lengths and angles, a line's length, a wall's or opening's distances), Tab uses the value and goes on to the next box, Shift+Tab back (`docs/editor/floor-plans.md`).
