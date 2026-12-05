#!/usr/bin/env python3
"""Writes sources.json: each footstep take, where it came from and its licence.

Usage: sources.py MAP OUT, where MAP has one `name|source path` line a take
(build.sh writes it)."""
import json, sys, os
LAV = "f2b6264f9ab89fabc266914c3654685d68c5a39b"
LUA = "9e895af6e9feb98332fa1a778001442f5669bc20"
CC0 = {"licence": "CC0 1.0", "licence_url": "https://creativecommons.org/publicdomain/zero/1.0/"}
def src(path):
    """Where the file at `path` (in a mirror clone) came from."""
    b = os.path.basename(path)
    if "kenney_impactsounds" in path:
        return dict(author="Kenney (kenney.nl)", pack="Impact Sounds 1.0", page="https://kenney.nl/assets/impact-sounds", original=f"Audio/{b}",
                    fetched_from=f"https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds/blob/{LAV}/kenney_impactsounds/Audio/{b}", licence_file="kenney_impactsounds/License.txt (CC0)", **CC0)
    if "kenney_rpgaudio" in path:
        return dict(author="Kenney (kenney.nl)", pack="RPG Audio", page="https://kenney.nl/assets/rpg-audio", original=f"Audio/{b}",
                    fetched_from=f"https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds/blob/{LAV}/kenney_rpgaudio/Audio/{b}", licence_file="kenney_rpgaudio/License.txt (CC0)", **CC0)
    if "100-cc0-sfx-2" in path:
        return dict(author="rubberduck (OpenGameArt)", pack="100 CC0 SFX #2", page="https://opengameart.org/content/100-cc0-sfx-2", original=b,
                    fetched_from=f"https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds/blob/{LAV}/100-cc0-sfx-2/{b}", **CC0)
    if "25-CC0-mud-sfx" in path:
        return dict(author="rubberduck (OpenGameArt)", pack="25 CC0 mud SFX", page="https://opengameart.org/content/cc0-audio-uploader-rubberduck", original=b,
                    fetched_from=f"https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds/blob/{LAV}/25-CC0-mud-sfx/{b}", **CC0)
    if "40-cc0-water" in path:
        return dict(author="rubberduck (OpenGameArt)", pack="40 CC0 water / splash / slime SFX", page="https://opengameart.org/content/cc0-audio-uploader-rubberduck", original=b,
                    fetched_from=f"https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds/blob/{LAV}/40-cc0-water-splash-slime-sfx/{b}", **CC0)
    if "minetest" in path or "luanti" in path:
        who = {"snow": ("Ryding", "https://freesound.org/people/Ryding/sounds/94337/"),
               "sand": ("worthahep88", "https://freesound.org/people/worthahep88/sounds/319224/"),
               "metal": ("mypantsfelldown", "https://freesound.org/people/mypantsfelldown/sounds/398937/"),
               "gravel": ("lolamadeus", "https://freesound.org/people/lolamadeus/sounds/179341/")}
        key = next(k for k in who if f"default_{k}" in b)
        author, page = who[key]
        return dict(author=f"{author} (Freesound)", pack="Freesound recording, as cut for Luanti's minetest_game", page=page, original=f"mods/default/sounds/{b}",
                    fetched_from=f"https://github.com/luanti-org/minetest_game/blob/{LUA}/mods/default/sounds/{b}",
                    licence_file="minetest_game mods/default/README.md, Sounds section (CC0 1.0)", **CC0)
    raise SystemExit("unknown " + path)
out = {}
for line in open(sys.argv[1]):
    name, path = line.strip().split("|")
    entry = src(path)
    entry["changes"] = "trimmed leading/trailing silence, mixed to mono 44.1 kHz, level matched (-20 dB mean, -1 dBFS peak cap), 15 ms fade-out, Ogg Vorbis q5"
    out[name + ".ogg"] = entry
json.dump(dict(sorted(out.items())), open(sys.argv[2], "w"), indent=2)
print(len(out))
