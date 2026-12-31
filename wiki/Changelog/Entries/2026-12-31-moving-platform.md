---
date: 2026-12-31
---
- **Moving Platform** (`gameplay` `moving_platform.rs` `MovingPlatformSystem`, `Platforms::step`; `core` class `MovingPlatform`; `editor` `app/moving_platform.rs`, `Edit::PropertyOf`): a part with a `MovingPlatform` goes in a straight line to its `End` part and back at `Speed`, waiting `Wait` at each end, on the server; its parts get `CarriesRiders`, so riders stay aboard through late frames (ride test beside the trains' in `player` `train_ride_tests.rs`). Insert makes the platform and a see-through End the game hides. From the obstacle course walk, where a moving platform took a Spline Follower, a Spline and a path picker. `docs/scripting/api-gameplay.md#moving-platforms`.
