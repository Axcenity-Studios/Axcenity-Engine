---
date: 2026-12-29
---
- **Ceiling and wall lamps where people look for a light** (`editor` `app/building_lamps.rs`, `app/lights.rs`, `app/command_palette.rs`, `toast.rs`): World ▸ Lights ▾ and search list Ceiling lamp and Wall lamp beside Point Light. They select the floor plan the view is on (the house's ground floor, not the level whose roof is under the view) and pick the Floor Plan tool that makes them, and never insert an empty plan. A light put on a floor plan's roof offers a ceiling lamp instead (`OfferAction::CeilingLamp`). The second-day walk's lamp job now goes World, Lights, Ceiling lamp, a click in the room (4 clicks), with `11b-lamp-via-point-light` for the roof offer (6). `docs/editor/shell.md`, `docs/editor/floor-plans.md`.
