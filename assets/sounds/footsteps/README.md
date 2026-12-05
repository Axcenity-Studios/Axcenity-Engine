# Footstep sounds

The takes characters' footsteps play (`sim::footsteps`, `core::sound::footsteps`). They are built into the editor and the player (`crates/audio/src/built_in.rs`) and played by sound IDs that start with `builtin:footsteps/`, so every game has them without copying files into its project. A game replaces a set with its own files: Sounds named after the set in a Folder named `Footsteps` in SoundService (`docs/scripting/api-sound.md`).

| Set | Files | What it is | From |
|---|---|---|---|
| `concrete` | 5 | Shoe on concrete | Kenney, Impact Sounds |
| `wood` | 9 | Shoe on boards | Kenney, Impact Sounds (1-5); rubberduck, 100 CC0 SFX #2 (6-9) |
| `metal` | 3 | Steps on metal | mypantsfelldown (Freesound 398937), as cut for Luanti's minetest_game |
| `grass` | 5 | Steps through grass | Kenney, Impact Sounds |
| `dirt` | 10 | Steps on earth | Kenney, RPG Audio |
| `gravel` | 5 | Gravel crunch | lolamadeus (Freesound 179341), as cut for minetest_game |
| `sand` | 3 | Steps on sand | worthahep88 (Freesound 319224), as cut for minetest_game |
| `snow` | 10 | Snow crunch | Kenney, Impact Sounds (1-5); Ryding (Freesound 94337), as cut for minetest_game (6-10) |
| `fabric` | 5 | Steps on carpet | Kenney, Impact Sounds |
| `wet` | 3 | Wet footsteps | rubberduck, 100 CC0 SFX #2 |
| `splash` | 5 | Short water splashes | rubberduck, 40 CC0 water / splash / slime SFX |
| `mud` | 5 | Squelches | rubberduck, 25 CC0 mud SFX |

## Licence

Every file is **CC0 1.0** (public domain dedication, `LICENSE.txt`), compatible with the engine's Apache-2.0 and with any game. Credit is optional; it is given here and, file by file, in `sources.json`: author, pack, the source page, the original file's name, the exact mirror commit it was fetched from and what was changed.

- Kenney's packs carry their own `License.txt` saying CC0 (kept in the mirror beside the files).
- The four Freesound recordings are listed as CC0 1.0 in minetest_game's `mods/default/README.md` (Sounds section); the other minetest_game sounds (CC BY and CC BY-SA) are not used.
- rubberduck's packs are titled and published as CC0 on OpenGameArt (his "CC0 audio" collection). OpenGameArt and Freesound were not reachable from the machine that built this folder, so those pages were not reopened then; the mirror that served the files is a CC0-only collection. Check the pages before a release if in doubt.

## Rebuilding

`./build.sh` clones both mirrors at the pinned commits, trims silence, mixes to mono 44.1 kHz, matches loudness (-20 dB mean, peaks at most -1 dBFS), fades out the last 15 ms, encodes Ogg Vorbis q5 and writes `sources.json` (with `sources.py`). Needs git, ffmpeg with libvorbis and python3. Ogg stream serial numbers differ from run to run, so rebuilt files aren't byte-identical.

A new set or take needs its file here, its line in `crates/audio/src/built_in.rs`, its count in `Bank::built_in` (`crates/core/src/sound/footsteps.rs`) and its line in `build.sh`, and its source in `sources.json`. A source must be CC0 (or public domain); `core`'s `every_bank_has_built_in_takes_that_ship` and `audio`'s `every_built_in_take_is_in_the_program_and_decodes` check the files are here and play.
