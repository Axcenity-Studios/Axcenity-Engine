---
date: 2026-12-30
history: Characters: a tucked shirt's hidden edge stops at the skin's surface, so no speck of skin shows by the jeans' middle belt loop
pages: Architecture/Architecture-Decisions/ADR-0045-What-Is-Worn-Over-Skin-Or-Cloth-Hides-It-By-A-Cover-Map
by: Claude
---
- **No speck of skin by the belt loop of a tucked shirt** (`crates/assets/src/model/hide.rs`, `hidden.rs`). The covered corners at the edge of what a garment over another hides sink to 2 mm off the body; how far off it they were was the distance to the body's nearest corner, which round the waist is often 2 mm or more farther than the skin itself, so they went into the body. Over the light jeans a speck of skin showed by the tucked T-shirt's middle belt loop, walking too. It is now read off the plane of the nearest corner, along its normal (`SkinNear::standoff`; ADR-0045). Drawn with the cloth running on the slim, average and heavy men, walking, running and crouching: the T-shirt's skin showing at the front 671 to 563 pixels and at the back 338 to 224, both now under main's, the shirt over the back of the waistband 251 to 302; the navy shirt's skin at the front 452 to 293, over the back of the waistband 75 to 60. The fit gate passes with no record changed.
