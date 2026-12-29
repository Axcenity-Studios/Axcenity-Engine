---
date: 2026-12-29
---
- **Stations on a railway** (`procedural` `rail/station.rs`, `rail/train.rs`; `core` `class.rs`; `editor` Insert ▸ Station): a new **Station** class lays a railway's platforms where it is put, so one railway can have several stations (10 m from its ends, 30 m apart) and a Train stops at each in turn, opening its doors on that station's platform side. `stations_on`, `station_footprint` and `station_at` are what the Transit panel places stations with. **Decision:** a station is its own object beside its railway rather than more settings on the railway, so a line's stops can be many stations on one track; the railway's own `Platforms` station still stands and counts as one. `docs/architecture/splines.md`.
