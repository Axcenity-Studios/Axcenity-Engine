---
date: 2026-12-23
by: Claude
---
- **Render Movie's cuts and dissolves show the sky's light under roofs whole** (`scene` `WeatherState::settle`, `Particles::settle_weather`, editor `movie/job.rs`): since Lighting's `SkyOcclusion` (#1144) the weather's sky grids are kept in clear weather, but a movie holds the weather still through a cut's warm-up frames and keeps one weather state for both of a dissolve's views, so the first frames after a cut and both pictures of a dissolve drew the grids half filled (`a_dissolves_frames_are_between_its_two_shots` failed on main). Each view now fills them round its own camera before it's drawn. Play is unchanged. And a short warm-up (under 8 frames) no longer leaves a cut with no warm-up frames of its own (`cut_warm_up`): the first frame after it had no TAA history.
