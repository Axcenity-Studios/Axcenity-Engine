---
date: 2026-12-30
---
- **Railways: rails on the crossovers where trains turn back** (procedural `rail/crossovers.rs`, `transit::crossovers`, `transit::route::Leg::rail_crossovers`, `level_from`): a turn-back line's trains crossed from one track to the other over bare ballast. The railway now lays two crossover rails along the train's S, starting and ending as low blades against the stock rails, with a flangeway gap in each rail they cross, a check rail opposite each gap, and long timbers across both tracks. The route starts a crossover where the tracks are level across, so it isn't laid on a canted curve; with no level place before the next station it takes the least banked one and the railway says how far off level its rails cross. The bogie test no longer skips the crossovers.
