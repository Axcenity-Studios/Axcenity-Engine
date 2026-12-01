"""The `events` sample's walking character (`crates/samples/projects/events/
assets/models/Walking/Walking.glb`): the default humanoid (`Humanoid.glb`)
with two of its starter animations, `Walk` and `Sprint`, in the same file,
as a character downloaded with its animation would be. The sample's tests
import it as an animated model (the Import dialog's clips, the Animation
tab's imported keys) and pose its bones.

Plain Python, no Blender: `python sample_walker.py` from this folder.
"""

import json
from pathlib import Path

from glb import Glb

HERE = Path(__file__).resolve().parent
OUT = HERE / "../../../crates/samples/projects/events/assets/models/Walking/Walking.glb"
TAKES = ["Walk", "Sprint"]


def main():
    model = Glb(HERE / "Humanoid.glb")
    takes = Glb(HERE / "HumanoidAnimations.glb")
    j, t = model.json, takes.json
    node_of = {node.get("name"): k for k, node in enumerate(j["nodes"])}
    data = bytearray(model.bin)
    views = {}

    def accessor(index):
        """`takes`' accessor `index`, copied into the model's buffer."""
        copied = json.loads(json.dumps(t["accessors"][index]))
        view = copied["bufferView"]
        if view not in views:
            bytes_ = takes.view(view)
            data.extend(b"\0" * (-len(data) % 4))
            made = dict(t["bufferViews"][view])
            made.update(buffer=0, byteOffset=len(data))
            data.extend(bytes_)
            j["bufferViews"].append(made)
            views[view] = len(j["bufferViews"]) - 1
        copied["bufferView"] = views[view]
        j["accessors"].append(copied)
        return len(j["accessors"]) - 1

    j["animations"] = []
    for name in TAKES:
        source = next(a for a in t["animations"] if a["name"] == name)
        samplers = [
            {**sampler, "input": accessor(sampler["input"]), "output": accessor(sampler["output"])}
            for sampler in source["samplers"]
        ]
        channels = []
        for channel in source["channels"]:
            bone = t["nodes"][channel["target"]["node"]]["name"]
            target = {**channel["target"], "node": node_of[bone]}
            channels.append({**channel, "target": target})
        j["animations"].append({"name": name, "samplers": samplers, "channels": channels})
    model.bin = bytes(data)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    model.write(OUT)
    print(f"wrote {OUT.resolve()} ({OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
