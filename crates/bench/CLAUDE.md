# `bench`

- Frame-stage timing for every host's benchmarks (`Laps`, `StageSamples`, pacing, run reports; roadmap I1). Moved out of `core` (engineering audit EA01-5) so `perf-report`, and through it `render`, don't link `core`; `core` re-exports it as `axcenity_core::bench`, so existing paths still work. Docs: `docs/benchmarks.md`.
- Standard library only, and no engine crate.
