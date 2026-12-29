"""The known faces for checking the face capture solver on Humanoid: the 16
calibration prompts, 30 head-turn pictures of a still face, 60 faces with
2 to 4 random controls (two in three with the head turned) and 8 still
faces at set turns. Writes spec.json (for humanoid_render.py), truth.json
and prompts.json (for `facecap-track --calibration`) into <out dir>.

    python scripts/face-capture/humanoid_spec.py <out dir>

See docs/research/face-capture.md (C2 measurements).
"""
import json
import os
import random
import sys

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
random.seed(7)


def both(control, value=1.0):
    return {control + "_Left": value, control + "_Right": value}


# What each prompt asks of the performer, as Humanoid's controls.
PROMPTS = {
    "Neutral": {},
    "EyesClosed": both("Blink"),
    "EyesWide": both("Eye_Wide"),
    "BrowsUp": both("Brow_Raise"),
    "Frown": both("Brow_Lower"),
    "Worry": both("Brow_Inward"),
    "Smile": {**both("Mouth_Smile"), **both("Cheek_Raise"), **both("Eye_Squint")},
    "JawOpen": {"Jaw_Open": 1},
    "Pucker": {"Mouth_Pucker": 1},
    "WideMouth": {"Mouth_Wide": 1},
    "Sad": both("Mouth_Frown"),
    "MouthLeft": {"Mouth_Left": 1},
    "MouthRight": {"Mouth_Right": 1},
    "LipsPressed": {"Mouth_Press": 1},
    "CheekPuff": {"Cheek_Puff": 1},
    "Sneer": both("Nose_Sneer"),
}
SIDED = ["Blink", "Eye_Wide", "Eye_Squint", "Brow_Raise", "Brow_Lower", "Brow_Inward",
         "Mouth_Smile", "Mouth_Frown", "Cheek_Raise", "Nose_Sneer", "Upper_Lip_Raise",
         "Lower_Lip_Lower", "Lip_Corner_Pull"]
SINGLE = ["Jaw_Open", "Mouth_Pucker", "Mouth_Wide", "Mouth_Narrow", "Mouth_Left", "Mouth_Right",
          "Mouth_Press", "Cheek_Puff", "Chin_Raise", "Eye_Look_Left", "Eye_Look_Right",
          "Eye_Look_Up", "Eye_Look_Down"]
# Controls that undo each other, never drawn together.
CLASH = [{"Brow_Raise", "Brow_Lower"}, {"Mouth_Smile", "Mouth_Frown"}, {"Blink", "Eye_Wide"},
         {"Mouth_Left", "Mouth_Right"}, {"Eye_Look_Left", "Eye_Look_Right"},
         {"Eye_Look_Up", "Eye_Look_Down"}, {"Mouth_Pucker", "Mouth_Wide"},
         {"Mouth_Narrow", "Mouth_Wide"}, {"Mouth_Press", "Jaw_Open"}, {"Cheek_Puff", "Mouth_Smile"}]

spec, truth = [], {}
for prompt, controls in PROMPTS.items():
    spec.append(["p_" + prompt, controls])
    truth["p_" + prompt + ".png"] = {"controls": controls, "view": {}}
turns = []
for yaw in [-25, -15, -5, 5, 15, 25]:
    for pitch in [-12, -6, 0, 6, 12]:
        name = "t_y%+d_p%+d" % (yaw, pitch)
        spec.append([name, {}, {"yaw": yaw, "pitch": pitch}])
        turns.append(name + ".png")
for i in range(60):
    picks = []
    while len(picks) < random.randint(2, 4):
        c = random.choice(SIDED + SINGLE)
        if c in picks or any(c in s and (s - {c}) & set(picks) for s in CLASH):
            continue
        picks.append(c)
    controls = {}
    for c in picks:
        v = round(random.uniform(0.3, 1.0), 2)
        if c in SIDED:
            r = random.random()
            if r < 0.6:
                controls.update(both(c, v))
            elif r < 0.8:
                controls[c + "_Left"] = v
            else:
                controls[c + "_Right"] = v
        else:
            controls[c] = v
    view = {} if i % 3 == 0 else {
        "yaw": round(random.uniform(-25, 25), 1),
        "pitch": round(random.uniform(-12, 12), 1),
        "roll": round(random.uniform(-8, 8), 1),
    }
    name = "x_%03d" % i
    spec.append([name, controls, view])
    truth[name + ".png"] = {"controls": controls, "view": view}
for j, (yaw, pitch) in enumerate([(-25, 0), (-12, 0), (12, 0), (25, 0), (0, -12), (0, 12), (18, 8), (-18, -8)]):
    view = {"yaw": yaw, "pitch": pitch}
    spec.append(["v_%d" % j, {}, view])
    truth["v_%d.png" % j] = {"controls": {}, "view": view}

json.dump(spec, open(os.path.join(out, "spec.json"), "w"))
json.dump(truth, open(os.path.join(out, "truth.json"), "w"), indent=0)
prompts = {p: "p_" + p + ".png" for p in PROMPTS}
json.dump(prompts, open(os.path.join(out, "prompts-no-turn.json"), "w"))
json.dump({"Neutral": prompts["Neutral"]}, open(os.path.join(out, "prompts-neutral.json"), "w"))
prompts["TurnHead"] = turns
json.dump(prompts, open(os.path.join(out, "prompts.json"), "w"))
print(len(spec), "pictures")
