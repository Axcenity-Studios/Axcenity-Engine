---
date: 2026-12-30
---
- **Transit: the turn-back crossover is marked on the route** (procedural `transit::route::Leg::crossovers`; editor `viewport/line_tool.rs` `LineView::crossovers`, `crossover_middle`): the route line jumped tracks between stations where a train crosses over after turning back. It is drawn dashed white with a U-turn mark that says so under the pointer. A TransitLine's Properties no longer show the assembly inspector's "Moving parts" for its buses' doors (`properties.rs`).
