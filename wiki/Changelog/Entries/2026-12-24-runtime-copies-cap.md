---
date: 2026-12-24
---
- **Big runtime models skip simplified copies** (`assets` `RUNTIME_COPIES_MOST`, `Model::from_primitives_with_copies`; `docs/rendering/models.md`): after #1401, a causeway's riprap stones (192,000 triangles in one mesh) took 317 ms to make instead of 24 ms each time the road was made again. Models of more than 32,768 triangles made at runtime get no copies (about 50 ms of simplifying at most); riprap needs far copies of its own, made from its stones' simpler copies.
