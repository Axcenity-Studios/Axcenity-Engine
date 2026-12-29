---
date: 2026-12-25
---
- **Metro trains** (`procedural` `rail/stock/metro.rs`, `rail/stock/metro/face.rs`, `rail/stock/metro/inside.rs`, `rail/stock/metro/seating.rs`, `rail/stock.rs`, `rail/train.rs`; `core` Train `Stock`, `Enum.TrainStock`): a Train's `Stock` picks its cars, `Regional` or `Metro`, checked against photos of a real metro's cars and saloon (look and feel only, no operator's marks). `stock::Stock` gives a running train each stock's sizes and models, so the runtime no longer assumes the regional car's doorways, spacing or bogies. Metro doors are pocket doors (leaves move in, then slide into the wall). Also fixes the far side's door leaves, which moved in instead of out as they opened. `docs/architecture/splines.md`.
