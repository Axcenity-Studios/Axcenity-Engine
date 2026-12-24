---
date: 2026-12-24
history: Work zone devices: a WorkZoneDevice (cones, channelizers, tubular markers, drums, barricades, a hazard beacon, a rumble strip) with flashing warning lights
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **WorkZoneDevice** (`procedural/src/signals/work_zone.rs`, generator): Insert ▸ Work Zone Device. MUTCD Part 6 devices at their real sizes: 28 and 18 in cones, a 42 in channelizer cone, a tubular marker, a drum, Type II, Type III (with ROAD CLOSED) and folding barricades, a solar hazard beacon and a temporary rumble strip. White bands and striped rails are retroreflective; stripes slope toward `PassSide`. Drums and barricades take Flashing or Steady warning lights, switched with the signals' lens models in `Generators::run_signals`. Details: `docs/editor/traffic-control.md`.
