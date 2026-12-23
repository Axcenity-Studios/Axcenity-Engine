---
date: 2026-12-23
by: Claude
---
- **Importer interface for more formats** (engineering toolkit M10, outline; `convert` `Converter`, `converters()`, `converter_for`, `convert_with`, `ConvertOptions`, `ElementInfo`, `Underlay`): each converted format is a `Converter`, USD the first. `Converted` also carries the file's units, a geo-referenced origin shift and building elements (ID, type, storey, property sets) by `.glb` node, and `Underlay` reads 2D drawings to trace over. No new format yet: one is added only with a tested, licensed reader. `docs/editor/import.md`.
