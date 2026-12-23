"""Makes `Humanoid.glb`, the default humanoid's model: what a character is
drawn as before its description is applied, and where a project has no
character library. It is the base's default body out of `HumanParts.glb`
with its face parts and the boxer briefs, on the same skeleton bone for
bone, with only the face's control shapes and the body's pose correctives
kept (339 shapes and 30 MB become 44 shapes and about 2 MB), so the
engine can carry it inside the program.

    python default_model.py            (no Blender needed)

Run `knuckles.py` on the base's files first: this refuses a body whose
knuckles are still where MakeHuman has them.
"""

import io
import json
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import knuckles  # noqa: E402
import numpy as np  # noqa: E402
from glb import Glb  # noqa: E402

PARTS = "HumanParts.glb"
BRIEFS = os.path.join("items", "boxer-briefs", "BoxerBriefs.glb")
OUT = "Humanoid.glb"
#: The largest normal map the model carries (`skin_detail.py` draws the
#: base's at 4096): it is built into the program.
NORMAL_SIZE = 2048


def shrink_normal_maps(model, size=NORMAL_SIZE):
    """Brings each material's normal map down to `size` (its vectors made
    whole again after the resize)."""
    j = model.json
    images = {j["textures"][m["normalTexture"]["index"]]["source"]
              for m in j.get("materials", []) if "normalTexture" in m}
    data = bytearray(model.bin)
    for index in images:
        image = j["images"][index]
        picture = Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB")
        if max(picture.size) <= size:
            continue
        picture = picture.resize((size, size), Image.LANCZOS)
        n = np.asarray(picture, dtype=np.float64) / 127.5 - 1.0
        n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-6)
        picture = Image.fromarray(np.round((n + 1.0) * 127.5).astype(np.uint8), "RGB")
        out = io.BytesIO()
        picture.save(out, format="PNG", optimize=True)
        data.extend(b"\0" * (-len(data) % 4))
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(data), "byteLength": out.tell()})
        data.extend(out.getvalue())
        image["bufferView"] = len(j["bufferViews"]) - 1
    model.bin = bytes(data)


def main(out=None):
    with open(os.path.join(HERE, "Human.build.json")) as file:
        data = json.load(file)
    # The face's control shapes and the pose correctives (`correctives.py`),
    # which the engine drives as the character moves.
    controls = set(data["face"]["controls"]) | set(data.get("correctives", {}))
    model = Glb(os.path.join(HERE, PARTS))
    if not any((node.get("extras") or {}).get(knuckles.MARK) == knuckles.VERSION for node in model.json["nodes"]):
        raise SystemExit(f"{PARTS} still has its knuckles at the finger webs: run knuckles.py first")
    briefs = Glb(os.path.join(HERE, BRIEFS))
    briefs.strip_targets()
    model.strip_targets(keep=controls)
    root = model.json["scenes"][0]["nodes"][0]
    model.add_meshes(briefs, under=root)
    shrink_normal_maps(model)
    size = model.write(out or os.path.join(HERE, OUT))
    kept = {model.json["nodes"][i]["name"]: len((model.json["meshes"][model.json["nodes"][i]["mesh"]].get("extras") or {})
                                                 .get("targetNames", []))
            for i in model.mesh_nodes()}
    print(f"{OUT}: {size / 1e6:.2f} MB; shapes kept: {kept}")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else None)
