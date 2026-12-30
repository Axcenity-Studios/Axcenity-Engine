---
date: 2026-12-30
---
- **Faces move in their own time** (`crates/anim/src/face_play.rs`, `lip_sync.rs`, `face_world.rs`): an expression's parts now come in by time, not by a share of the transition: the brows lead, the eyes follow 30 ms later and settle quickest, the cheeks 0.1 s, the mouth and jaw 0.2 s behind and a fifth slower, and a face lets an expression go 1.5 times slower than it took it on (`ExpressionStagger` 0 keeps everything together for a flinch). While talking, the teeth nearly meet on an S, T, D or N and partly on a K or G between vowels, and a smile keeps its upper lip lifted so the upper teeth show, not only the lower. With nothing to look at, the eyes look round in steps of up to about 14 degrees and rest there; with something to look at, they stay on it.
