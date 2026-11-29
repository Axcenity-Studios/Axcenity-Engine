"""refine.py <copy of Desert Homestead>: the D2 material pass (2026-11-28).

Changes material factors in a COPY of the project, never the original:
the original's materials stay as they are, so the cross-engine benchmark
compares the same scene. It keeps each changed model as it was in
`<copy>/materials-original/` (with SHA-256 sums) and writes what it
changed to `<copy>/materials-changes.json`. Run it once on a fresh copy;
cook the copy afterwards (`axcenity-editor --cook <copy>`). Why each
change: README.md beside this file.
"""
import hashlib
import io
import json
import shutil
import struct
import sys
from pathlib import Path

from PIL import Image


class Glb:
    """A glb's JSON and its buffer views, written back with new offsets."""
    def __init__(self, path):
        b = Path(path).read_bytes()
        n = struct.unpack_from("<I", b, 12)[0]
        self.json = json.loads(b[20:20 + n])
        off = 20 + n
        blen = struct.unpack_from("<I", b, off)[0]
        binary = b[off + 8: off + 8 + blen]
        self.views = []
        for bv in self.json["bufferViews"]:
            o = bv.get("byteOffset", 0)
            self.views.append(bytes(binary[o:o + bv["byteLength"]]))

    def material(self, name):
        return next(m for m in self.json["materials"] if m.get("name") == name)

    def image_index(self, texture_info):
        return self.json["textures"][texture_info["index"]]["source"]

    def image(self, index):
        im = self.json["images"][index]
        return Image.open(io.BytesIO(self.views[im["bufferView"]]))

    def set_image(self, index, img, fmt="PNG"):
        im = self.json["images"][index]
        out = io.BytesIO()
        img.save(out, format=fmt, **({"quality": 95} if fmt == "JPEG" else {}))
        self.views[im["bufferView"]] = out.getvalue()
        im["mimeType"] = "image/png" if fmt == "PNG" else "image/jpeg"

    def save(self, path):
        binary = bytearray()
        for bv, data in zip(self.json["bufferViews"], self.views):
            while len(binary) % 4:
                binary.append(0)
            bv["byteOffset"] = len(binary)
            bv["byteLength"] = len(data)
            binary += data
        while len(binary) % 4:
            binary.append(0)
        self.json["buffers"][0]["byteLength"] = len(binary)
        text = json.dumps(self.json, separators=(",", ":")).encode()
        while len(text) % 4:
            text += b" "
        total = 12 + 8 + len(text) + 8 + len(binary)
        out = struct.pack("<III", 0x46546C67, 2, total) + struct.pack("<II", len(text), 0x4E4F534A) + text
        out += struct.pack("<II", len(binary), 0x004E4942) + bytes(binary)
        Path(path).write_bytes(out)


# (model, material, factor, new value, why)
CHANGES = [
    ("truck/Truck.glb", "Glass", "roughnessFactor", 0.1,
     "glass is 0.0 to 0.05 rough; 0.35 blurred the truck's windows like frosted glass; 0.1 leaves it dusty"),
    ("house/House.glb", "Glass", "roughnessFactor", 0.5,
     "its map averages 0.21; halved to about 0.1, as the truck's"),
    ("house/House.glb", "Lantern_01_brass", "metallicFactor", 1.0,
     "its map says metal throughout, but a factor of 0 drew it as painted plastic; props/Lantern.glb, the same lantern, is metal"),
    ("house/House.glb", "brass_pan_01", "metallicFactor", 1.0,
     "the same: a metal map zeroed by its factor"),
]


def main():
    copy = Path(sys.argv[1]).resolve()
    if "Axcenity Projects" in str(copy):
        sys.exit("refine.py works on a copy, not on the project itself")
    models = copy / "assets" / "models"
    keep = copy / "materials-original"
    keep.mkdir(exist_ok=True)
    done = []
    for model in sorted({change[0] for change in CHANGES}):
        path = models / model
        kept = keep / model.replace("/", "__")
        if kept.exists():
            sys.exit(f"{kept} exists: run refine.py once, on a fresh copy")
        shutil.copy2(path, kept)
        glb = Glb(path)
        for name, material, factor, value, why in CHANGES:
            if name != model:
                continue
            pbr = glb.material(material)["pbrMetallicRoughness"]
            done.append({"model": model, "material": material, "factor": factor,
                         "was": pbr.get(factor, 1.0), "now": value, "why": why})
            pbr[factor] = value
        glb.save(path)
    sums = [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}" for p in sorted(keep.glob("*.glb"))]
    (keep / "SHA256SUMS").write_text("\n".join(sums) + "\n")
    (copy / "materials-changes.json").write_text(json.dumps(done, indent=1))
    for change in done:
        print(f"{change['model']} {change['material']}: {change['factor']} {change['was']} -> {change['now']}")


if __name__ == "__main__":
    main()
