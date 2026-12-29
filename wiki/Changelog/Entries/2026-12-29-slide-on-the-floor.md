---
date: 2026-12-29
---
- **A slide keeps its hands and feet on top of the floor** (`anim` `floor.rs`): while a character slides along the ground and for 0.7 s after, any hand or foot the pose puts under the floor is lifted back onto it, by its own two bones, then the knee or elbow on its hip or shoulder. A slide from a run that ends with Crouch held goes straight to `Crouch` over 0.45 s (`gameplay` `humanoid.rs`), not through a crouched walk whose blend started over and jumped. A frame strip of the default character showed the drop with both feet 18 cm in, the sliding hand 6 cm and the blend into a crouch a shoe 30 cm; after, nothing but a shoe's sole edge (as at rest). The Natural preset turns `RunSlide` on again.
