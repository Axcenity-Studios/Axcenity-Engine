"""Opens the upper lids of the rest face a little, so the eyes look awake.

MakeHuman's rest eye sits with the upper lid low over the iris: laid over
Paul's neutral reference (2026-12-24) ours was 1.3 mm less open, and with
any squint on top the smiles looked tired or drunk rather than happy (Paul,
2026-12-24: "these eyelids made the person either looks super tired or
drunk not awake or happy"). This moves the rest face `OPEN` of the way
`Eye_Wide_*` opens it (the upper lid up, with the skin, brows and lashes
round it), and takes as much off every shape that closes the eye
(`CLOSING`), so a blink, a held-closed eye, a sleepy or a crying face still
close all the way; every other shape keeps its own move, so expressions
start from the awake eye. It also sets the rest mouth back and the chin a
little forward (`PROFILE`).

    python awake.py            (no Blender needed)
    python awake.py --check

Run it after `face_shapes.py` (whose `Eye_Wide_*` it uses) and before
`default_model.py`. It rewrites `HumanParts.glb` in place and marks the
armature (`extras.axcenity_awake`); it refuses a file it has changed.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from brows import write_positions  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_awake", 2
#: The share of `Eye_Wide_*`'s move the rest face takes: at 1 it opens the
#: lids 10 % of the eye's width (about 3 mm), so 0.45 is the 1.3 mm ours
#: was short of Paul's neutral. 0.33 since 2026-12-25: measured from the
#: eyeball's middle (the tracker's iris point drifts with the lids), 0.45
#: left the iris's top uncovered, which read as a stare.
OPEN = 0.16
#: The rest lips (2026-12-25, beside Paul's Neutral and his smiles: our
#: upper lip read thin and flat, the lower one heavy): the rest face takes
#: these shares of the lip-thickness shapes, which keep their own moves.
#: The upper lip's share 0.2 since the evening of 2026-12-25 (0.35): turned
#: out, its border stood as a ledge over the skin (Paul: "not as seamless
#: as it should").
#: The lower lip's 0.5 (0.3): it read fuller than his on most faces (the
#: coordinator, late on 2026-12-25).
LIPS = (("Upper_Lip_Full", 0.2), ("Lower_Lip_Thin", 0.5))
#: The rest mouth set back and the chin a little forward, with MakeHuman's
#: own controls (version 2; Paul, 2026-12-25: "the mouth also looks like it
#: is coming out rather than in"): the lips sat on the line from the nose's
#: tip to the chin, where an adult's upper lip is 4 to 6 mm behind it and
#: the lower lip 2 to 4 mm (Ricketts' E-line). Now 4.0 and 2.9 mm. The
#: teeth and tongue carry the same mouth move, so they keep their place
#: behind the lips.
PROFILE = (("Face_Mouth_Trans_Backward", 0.35), ("Face_Mouth_Scale_Depth_Decr", 0.4),
           ("Face_Chin_Prominent_Incr", 0.15))
#: The meshes that move with the lids.
MESHES = ("Body", "Lashes", "Brows")
#: And with the mouth.
MOUTH_MESHES = ("Body", "Teeth", "Tongue")
#: The shapes that close each eye, which take the opening off their move.
CLOSING = ("Blink_{Side}", "Eye_Closed_{Side}")


def opened(model, report):
    writer_jobs = []
    for mesh in model.json["meshes"]:
        if mesh.get("name") not in MESHES:
            continue
        names = (mesh.get("extras") or {}).get("targetNames") or []
        if "Eye_Wide_Left" not in names:
            continue
        primitive = mesh["primitives"][0]
        targets = primitive["targets"]
        wide = {side: read(model, targets[names.index(f"Eye_Wide_{side}")]["POSITION"]).astype(np.float64)
                for side in ("Left", "Right")}
        rest = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
        lips = sum((share * read(model, targets[names.index(name)]["POSITION"]).astype(np.float64)
                    for name, share in LIPS if name in names), np.zeros_like(rest))
        write_positions(model, primitive["attributes"]["POSITION"], rest + OPEN * (wide["Left"] + wide["Right"]) + lips)
        report[mesh["name"]] = round(float(np.linalg.norm(OPEN * (wide["Left"] + wide["Right"]), axis=1).max() * 1000), 2)
        writer_jobs.append((names, targets, wide))
    for mesh in model.json["meshes"]:
        if mesh.get("name") not in MOUTH_MESHES:
            continue
        names = (mesh.get("extras") or {}).get("targetNames") or []
        primitive = mesh["primitives"][0]
        moves = [(share, primitive["targets"][names.index(name)]["POSITION"])
                 for name, share in PROFILE if name in names]
        if not moves:
            continue
        rest = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
        moved = sum((share * read(model, target).astype(np.float64) for share, target in moves),
                    np.zeros_like(rest))
        write_positions(model, primitive["attributes"]["POSITION"], rest + moved)
        report[mesh["name"] + " mouth"] = round(float(np.linalg.norm(moved, axis=1).max() * 1000), 2)
    writer = Writer(model)
    for names, targets, wide in writer_jobs:
        for side in ("Left", "Right"):
            for pattern in CLOSING:
                name = pattern.format(Side=side)
                if name not in names:
                    continue
                target = targets[names.index(name)]
                moves = read(model, target["POSITION"]).astype(np.float64) - OPEN * wide[side]
                target["POSITION"] = writer.delta(moves, bounds=True)
    writer.done()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the rest face isn't opened yet")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has awake version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done:
        raise SystemExit(f"{PARTS} already has its eyes opened (version {done}): build it again first")
    report = {}
    opened(model, report)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"awake: rest face opened {OPEN} of Eye_Wide; most moved (mm): {report}")


if __name__ == "__main__":
    main()
