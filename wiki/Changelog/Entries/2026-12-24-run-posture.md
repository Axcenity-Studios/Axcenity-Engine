---
date: 2026-12-24
history: Characters: the jog and the sprint no longer curl the upper back, so a shirt shows no hump between the shoulder blades
pages: Engine-Systems/Animation
by: Claude
---
- **A running character's back keeps about its standing curve** (`assets/characters/human/posture.py`, new). Paul, 2026-12-24, playing in third person behind the character: a hump between the shoulder blades when running. Measured against the body's own skin, the shirt sat within 5 mm of it there: the hump was the pose. The library's jog (our `Run`, which the default Walk state plays) bent the chest and the top of the back 35 to 45 degrees past standing and leaned 23 to 28 degrees from the hips to the neck; the sprint bent them about 30. A runner leans from the hips, about 15 degrees at an easy run. Each of the two upper back joints now keeps at most about 10 degrees past rest in `Run` and `Sprint`, the neck and collarbones keeping their turn in the world, so the head looks where it did and the arms swing as they did; the jog leans 14 to 16 degrees. The fit gate's stride is a frame of the jog, so its records were measured again: 17 fell and 15 rose, most by the armpits. [Animation](../../Engine-Systems/Animation.md)
