---
date: 2026-12-29
history: Wake bow foam lies against the hull; its patches are uneven from high up
pages: Engine-Systems/Rendering
by: Claude
---
- **A boat's bow foam lies against its hull, and its wake's foam is uneven from high up** (the coordinator's review of the second wake pass). Before, the bow's breaking crests were thin straight dashes that stood apart from the hull, and the foam patches seen from high up were evenly spaced blobs. Now, in `water.wgsl` `water_wakes`:
  - the bow's white lies along the hull's sides, as wide as the wave piled there;
  - it peels away from the shoulder between a tenth and three quarters of the hull back (`peel`), then runs down the arms as two lines that wander a little;
  - nothing is drawn ahead of the bow;
  - the foam's patch noise is read stretched along the heading and bent by a slower noise;
  - a slower one still (`clump`) thickens the patches and lace in places and thins them in others.

  Before and after pictures: `/mnt/project-files/transit/ferry-wake-3/`. `docs/rendering/water.md`.
