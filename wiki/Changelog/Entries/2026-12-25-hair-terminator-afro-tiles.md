---
date: 2026-12-25
by: Claude
---
- **A softer terminator on hair, and no tile grid on the afro** (`render` `hair.wgsl` `HAIR_SHELL_WRAP` 0.05 to 0.15, `HAIR_SHELL_FULL` 0.3 to 0.5; `assets/characters/human/hair_tiles.py`): under a high sun the back of every short hairstyle showed the head's terminator as one lit-to-shaded line, about 30 px soft and up to 31 levels deep (the same with shadow maps and contact shadows off), so a shell's light now fades over almost twice as wide a band. MakeHuman's afro is a cap with 338 flat curl tiles standing off it, each lit by its own normal, which drew a grid of dark seams a tile apart over the forehead; the tiles' corners now take the cap's smooth normal under them. `docs/rendering/hair.md` "Shells" and "What a card should look like".
