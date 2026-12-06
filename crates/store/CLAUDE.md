# `store`

- Games' lasting data for `DatabaseService` (Roblox parity RP-02, ADR-0061): `Backend` (records with versions and history, leases, rankings), `Sqlite` (the default, one file many server processes share) and `Worker` (a thread per store; `submit` and `poll` never block a frame). Docs: `docs/architecture/database.md`.
- Depends on nothing of the engine's: values are JSON text, checked as they're read (a damaged row is `StoreError::Damaged`, never a crash or a silent nil).
- Every write that can race takes the version it read (`put` with `expected`), so two servers never lose an update; `Worker` callers retry.
