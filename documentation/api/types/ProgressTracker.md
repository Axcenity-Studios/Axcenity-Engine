---
description: "Work being done, counted out of a total or as named steps, from a ProgressBar's Track or Watch."
---

# ProgressTracker

Work being done, counted out of a total or as named steps, from a ProgressBar's `Track` or `Watch`. Every bar following it shows how far it's got by itself, and a TextLabel given to `Track` says the step: `local loading = bar:Track({"Map", "Sounds"}, status)`. Pass it to another bar's `Track` for both to follow it.

### Properties

#### Done

```luau
ProgressTracker.Done: number
```

How much is done (read-only: use Set, Advance or Begin).

#### Total

```luau
ProgressTracker.Total: number
```

How much there is to do; 0 while it isn't known, and the bars following it show an indeterminate animation (read-only).

#### Fraction

```luau
ProgressTracker.Fraction: number
```

Done over Total, from 0 to 1 (read-only).

#### Step

```luau
ProgressTracker.Step: string
```

The name of the step under way, or "" (read-only).

#### Finished

```luau
ProgressTracker.Finished: boolean
```

True once it's completed or failed; after that, Set, Advance and Begin do nothing (read-only).

#### Error

```luau
ProgressTracker.Error: string
```

Why it failed, or "" (read-only).

#### Changed

```luau
ProgressTracker.Changed: Signal
```

Fires each time it moves, with how far and the step: `function(fraction, step) ... end`.

#### Completed

```luau
ProgressTracker.Completed: Signal
```

Fires once, when Done reaches Total or Complete is called.

#### Failed

```luau
ProgressTracker.Failed: Signal
```

Fires once, when Fail is called or a step of Run errors, with why: `function(message) ... end`.

### Functions

#### Set

```luau
ProgressTracker:Set(done: number, total: number?): ()
```

Sets how much is done, and the total if given. Reaching the total completes it.

#### Advance

```luau
ProgressTracker:Advance(amount: number?): ()
```

Counts `amount` more done (1 if left out). Reaching the total completes it.

#### Begin

```luau
ProgressTracker:Begin(step: string): ()
```

Starts the step named `step`: it's shown on the label, and when it's one of the names given to Track, the steps before it count as done.

#### Complete

```luau
ProgressTracker:Complete(): ()
```

Finishes it: the bars fill, the label says Done and Completed fires. Does nothing once finished.

#### Fail

```luau
ProgressTracker:Fail(message: string?): ()
```

Stops it where it is: the label shows `message` and Failed fires. Does nothing once finished.

#### Run

```luau
ProgressTracker:Run(work: ((ProgressTracker) -> ()) | {any}): (boolean, string?)
```

Runs `work` in order, each function given the tracker, counting one step done after each: a function, a list of functions, or a list of `{name, function}` pairs whose names are shown as each starts. A step that errors fails the tracker and stops there. Returns true when every step ran, else false and why: `local ok, why = loading:Run({{"Map", loadMap}, {"Sounds", loadSounds}})`.

