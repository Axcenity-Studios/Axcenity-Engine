"""Scores `facecap-track --calibration` results on the Humanoid renders
against their known controls, beside doing nothing and beside Google's own
weights through crates/anim/faces/arkit.face.json.

    python scripts/face-capture/humanoid_score.py <truth.json> <humanoid controls.txt> <result.json>...

<humanoid controls.txt>: Humanoid's face shape keys, space-separated (the
controls a render can show). Prints the table in docs/research/face-capture.md.
"""
import json
import os
import sys

truth = json.load(open(sys.argv[1]))
shown = set(open(sys.argv[2]).read().split()) | {
    "Jaw_Open", "Eye_Look_Left", "Eye_Look_Right", "Eye_Look_Up", "Eye_Look_Down"}
results = {os.path.basename(f): json.load(open(f)) for f in sys.argv[3:]}
first = next(iter(results.values()))
arkit = json.load(open(os.path.join(os.path.dirname(__file__), "../../crates/anim/faces/arkit.face.json")))["controls"]
neutral = first["p_Neutral.png"]["blendshapes"]


def mean(values):
    return sum(values) / max(len(values), 1)


def google(name):
    out = {}
    for control in first[name]["controls"]:
        shapes = arkit.get(control)
        if shapes is None:
            out[control] = 0.0
            continue
        if isinstance(shapes, str):
            shapes = [{"shape": shapes}]
        w = mean([first[name]["blendshapes"][s["shape"]] - neutral[s["shape"]] for s in shapes])
        out[control] = min(max(w, 0.0), 1.0)
    return out


methods = {"Nothing (every control 0)": lambda name: {c: 0.0 for c in first[name]["controls"]},
           "Google's weights, less neutral": google}
for file, result in results.items():
    methods[file] = lambda name, result=result: result[name]["controls"]
print("| Method | Facing | Turned | Error on a control that moved | False move on one that didn't |")
print("| --- | --- | --- | --- | --- |")
for label, solve in methods.items():
    facing, turned, hit, false = [], [], [], []
    for name, t in truth.items():
        if not name.startswith("x_"):
            continue
        c, want = solve(name), t["controls"]
        error = mean([abs(c[k] - want.get(k, 0)) for k in c if k in shown])
        (turned if t["view"] else facing).append(error)
        hit += [abs(c.get(k, 0) - v) for k, v in want.items() if k in shown]
        false += [c[k] for k in c if k in shown and k not in want]
    print("| %s | %.3f | %.3f | %.2f | %.3f |" % (label, mean(facing), mean(turned), mean(hit), mean(false)))
