---
description: "Paths across the game's navigation mesh, the one NavigationAgents and Humanoids' MoveTo walk on, from game:GetService(\"PathService\"): plan a patrol, check that a target can be reached, or move an NPC of your own."
---

# PathService

Paths across the game's navigation mesh, the one NavigationAgents and Humanoids' `MoveTo` walk on, from `game:GetService("PathService")`: plan a patrol, check that a target can be reached, or move an NPC of your own. Both sides have it.

### Functions

#### CreatePath

```luau
PathService:CreatePath(): Path
```

A new Path, not computed yet. Call `path:Compute(from, to)` on it.

#### IsReachable

```luau
PathService:IsReachable(from: Vector3, to: Vector3): boolean
```

True when a character standing at `from` could walk to `to`: both are on walkable ground joined by a route. Cheaper than computing a path.

