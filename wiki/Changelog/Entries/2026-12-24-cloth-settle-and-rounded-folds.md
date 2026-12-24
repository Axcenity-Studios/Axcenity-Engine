---
date: 2026-12-24
history: Characters: clothes moving as cloth go with the body after a jump in pose or a long frame, and running folds are rounded ridges
pages: Engine-Systems/Physics
by: Claude
---
- **Clothes moving as cloth go with the body where they can't follow it** (`anim` `garment_cloth.rs`). Paul's engine check, 2026-12-24: the jeans threw spikes a leg long when the picture tool set a running pose with no time passing. With no time passing the cloth wasn't moved at all, so it stretched back to its old place; after a long update or a cut to another pose it had to catch up in one step. Now in all three the cloth is carried along with the body by each corner's own move, keeping its swing, and settles from there, and the capsules' push never throws a corner past its swing. A corner that was 74 cm past its swing after a cut to a run is now within it. [Physics](../../Engine-Systems/Physics.md)
- **Running folds are rounded ridges, not lumps.** A fold's wave was three of a garment's sides long, so on MakeHuman's few thousand corners a fold was a bump one corner wide and a running sleeve looked lumpy; it is five sides long now and fades out over more corners. How far a corner's push off the skin differs from its neighbours' average, against the push, went from 0.62 to 0.45 on the default shirt. The hump between the shoulder blades in a run is the body's own sprint pose: the shirt stays within 5 mm of the body's skin there. [Physics](../../Engine-Systems/Physics.md)
