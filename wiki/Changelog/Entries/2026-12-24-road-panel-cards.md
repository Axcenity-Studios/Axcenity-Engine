---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Roads panel cards and path-only options** (`editor` `app/road_pictures.rs`, `app/road_panel.rs`, `app/option_pictures.rs` `Scene::mark`; Paul 2026-12-24 16:44Z panel review): each kind and roadside choice is now a card in the Floor Plan panel's style, a small 3D block of ground with the road (or the barrier, light or posts beside a road's edge) on it, drawn from the kind's own settings. Concrete Path, Boardwalk, Footpath and Trail are offered only what a path has (no lanes, curbs, sidewalks, crossings, bike lanes, barriers, edge posts or tall poles). Shorter card names (Cobblestone; White, Yellow), the Wear box as wide as the length boxes, and the width in metres beside it when lengths are shown in units. `docs/architecture/splines.md`.
