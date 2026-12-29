"""Google's own Face Landmarker results for every PNG in a folder, as JSON,
for scripts/face-capture/compare.py.

    python -m venv venv && venv/bin/pip install mediapipe
    venv/bin/python scripts/face-capture/reference.py <face_landmarker.task> <pictures dir> <out.json> [--video]

--video runs Google's video mode (follows the face, 29.97 frames a second)
instead of picture mode (finds the face in each picture).
"""
import glob
import json
import os
import sys

import mediapipe as mp
from mediapipe.tasks import python as mpt
from mediapipe.tasks.python import vision

model, folder, out = sys.argv[1:4]
video = "--video" in sys.argv
mode = vision.RunningMode.VIDEO if video else vision.RunningMode.IMAGE
landmarker = vision.FaceLandmarker.create_from_options(
    vision.FaceLandmarkerOptions(
        base_options=mpt.BaseOptions(model_asset_path=model),
        running_mode=mode,
        num_faces=1,
        output_face_blendshapes=True,
        output_facial_transformation_matrixes=True,
    )
)
results = {}
for i, path in enumerate(sorted(glob.glob(os.path.join(folder, "*.png")))):
    picture = mp.Image.create_from_file(path)
    if video:
        found = landmarker.detect_for_video(picture, int(i * 1000 / 29.97))
    else:
        found = landmarker.detect(picture)
    name = os.path.basename(path)
    if not found.face_landmarks:
        results[name] = None
        continue
    results[name] = {
        "w": picture.width,
        "h": picture.height,
        "landmarks": [[p.x, p.y, p.z] for p in found.face_landmarks[0]],
        "blendshapes": {c.category_name: c.score for c in found.face_blendshapes[0]},
        "matrix": found.facial_transformation_matrixes[0].tolist(),
    }
with open(out, "w") as f:
    json.dump(results, f)
print(sum(1 for v in results.values() if v), "faces in", len(results), "pictures")
