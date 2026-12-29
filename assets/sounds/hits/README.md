# Hit sounds

The takes a Fighter's blows play (`gameplay` `combat_system.rs`, `core::sound::hits`). They are built into the editor and the player (`crates/audio/src/built_in.rs`) and played by sound IDs that start with `builtin:hits/`, so every game has them without copying files into its project. A game replaces a set with its own files: Sounds named after the set in a Folder named `Hits` in SoundService (`docs/scripting/api-combat.md`).

They aim for what a real blow sounds like on a body, a short dull thud, not a film punch's crack: each take has its top rolled off (low-passed at 2.5 to 4 kHz).

| Set | Files | Played for | From |
|---|---|---|---|
| `light` | 5 | A light blow (a jab), and a blow on a raised guard | Kenney, Impact Sounds (`impactSoft_medium`) |
| `body` | 5 | A medium blow (a cross), and a parry | Kenney, Impact Sounds (`impactPunch_medium`) |
| `heavy` | 5 | A heavy blow or a knockdown (a hook, a charge) | Kenney, Impact Sounds (`impactPunch_heavy`) |
| `fall` | 5 | A knocked-down body meeting the ground | Kenney, Impact Sounds (`impactSoft_heavy`) |

## Licence

Every file is **CC0 1.0** (public domain dedication, `LICENSE.txt`), compatible with the engine's Apache-2.0 and with any game. Credit is optional; it is given here and, file by file, in `sources.json`: author, pack, the source page, the original file's name, the exact mirror commit it was fetched from and what was changed. Kenney's pack carries its own `License.txt` saying CC0 (kept in the mirror beside the files). It is the same pack and mirror commit as some of the footsteps (`../footsteps/`).

## Rebuilding

`./build.sh` clones the mirror at the pinned commit, trims silence, mixes to mono 44.1 kHz, low-passes, matches loudness (-20 dB mean, peaks at most -1 dBFS), fades out the last 15 ms, encodes Ogg Vorbis q5 and writes `sources.json` (with `sources.py`). Needs git, ffmpeg with libvorbis and python3. Ogg stream serial numbers differ from run to run, so rebuilt files aren't byte-identical.
