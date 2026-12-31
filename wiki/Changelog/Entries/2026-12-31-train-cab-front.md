---
date: 2026-12-31
---
- **Regional cab front** (`procedural/src/rail/stock/cab.rs`): the cab's face is its own sheet open at the windscreens, with set-back glass, a lined cab behind (desk, seat, blinds), lamps of cup, bulb and lens, parked wipers, the gangway door's handle and lock, the moulding's seams, each unit's own number (`stock::unit_for`) on the cab's lamps part, and where it's going lit amber in the leading cab's display (`cab::destination`); the cab stays dark at night (`Stock::saloon_light_reach`).
