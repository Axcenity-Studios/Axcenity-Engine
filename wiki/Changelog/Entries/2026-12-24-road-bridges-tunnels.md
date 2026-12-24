---
date: 2026-12-24
---
- **Road bridges, tunnels and causeways** (`procedural` `structures.rs`, `structures/`): a TerrainPath's stretches off the ground get structures as more of its pieces. A bridge span (more than 3 units over the ground) gets a deck, parapets, abutments where the ramps' fill stops, and a Girder, Arch, Truss, Suspension or Viaduct structure (`Bridge`); a tunnel's bore (more than 18 under) a lining, walkways, portals where the cutting stops, lamps and TunnelLight lights (`Tunnel` Mountain or Box, `TunnelLights`); raised earth optional riprap (`EmbankmentSides`). Retaining walls and streetlights leave them out. `TUNNEL_COVER` is 18 (was 8) so a bore fits under the hill. The Roads panel's Height rows pick the kind. `docs/architecture/splines.md`.
