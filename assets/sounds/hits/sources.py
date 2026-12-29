#!/usr/bin/env python3
"""Writes sources.json: each hit take, where it came from and its licence.

Usage: sources.py MAP OUT, where MAP has one `name|source path|cutoff`
line a take (build.sh writes it)."""
import json, os, sys
LAV = "f2b6264f9ab89fabc266914c3654685d68c5a39b"
out = {}
for line in open(sys.argv[1]):
    name, path, cutoff = line.strip().split("|")
    b = os.path.basename(path)
    out[f"{name}.ogg"] = dict(
        author="Kenney (kenney.nl)", pack="Impact Sounds 1.0", page="https://kenney.nl/assets/impact-sounds", original=f"Audio/{b}",
        fetched_from=f"https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds/blob/{LAV}/kenney_impactsounds/Audio/{b}",
        licence_file="kenney_impactsounds/License.txt (CC0)", licence="CC0 1.0", licence_url="https://creativecommons.org/publicdomain/zero/1.0/",
        changes=f"trimmed leading/trailing silence, mixed to mono 44.1 kHz, low-passed at {cutoff} Hz, level matched (-20 dB mean, -1 dBFS peak cap), 15 ms fade-out, Ogg Vorbis q5")
with open(sys.argv[2], "w") as f:
    json.dump(dict(sorted(out.items())), f, indent=2)
    f.write("\n")
