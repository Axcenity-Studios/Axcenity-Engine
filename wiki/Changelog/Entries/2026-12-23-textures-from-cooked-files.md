---
date: 2026-12-23
history: Textures from cooked files: Memory Architecture's texture rows say what memory holds
pages: Architecture/Memory-Architecture
by: Claude
---
- **Memory holds only a cooked texture's levels up to 1K; the rest stay in its file** (`assets` `cooked::read_held`, `LeftOut`, `HELD_SIZE`, `Image::levels_left_out`/`read_left_out`; `render` `TextureSource::levels_left_out`/`read_left_out`, `texture_budget.rs` `LevelReads`, `gpu::BlockLevels`, `TextureJobs::with_argument`, `RenderStats::texture_reads_waiting`; cinematic assets CA1, Paul 2026-12-23; `docs/rendering/textures.md`): loading seeks past a cooked texture's levels wider or taller than 1024, so an 8K BC7 map holds about 1.4 MB in memory instead of 85; the renderer uploads what's held and, when a view or the budget wants more, reads the larger levels back on a thread and uploads again once. `AXCENITY_WHOLE_TEXTURES_IN_MEMORY=1` holds every level.
