# `perf-report`

- Performance reports (initiative PI-2b, `docs/research/performance-initiative/README.md`): `Report` (`lib.rs`; readings, `compare` with the initiative's thresholds, JSON, CSV, Markdown, `save`/`load_all`), the machine it ran on (`machine.rs`, read without `unsafe`: `/proc`, `reg`, `sysctl`), the GPU (`gpu.rs`, plain data; `render::gpu_report` fills it from wgpu) and `from_bench` for `core::bench::BenchRun` (`bench.rs`). Used by the editor's Profiler, the player, test runner and server (`--bench-report`) and `axcenity-bench-check --compare`.
- No GPU, window or audio dependency: the dedicated server uses it. Bump `REPORT_FORMAT` when a saved field changes meaning; older reports are skipped, not misread.
