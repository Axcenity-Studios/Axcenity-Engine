#!/usr/bin/env python3
"""Pictures of the six still views in every engine, side by side (untimed):

    stills.py <output folder> [--size 2560x1440] [--engines axcenity,unity,unreal,godot]
              [--only hero,truck] [--godot-set sun=3,...] [--unity-set ...] [--unreal-set ...]

Writes <output>/<engine>/<view>.png at exactly the size asked, a 2x2 grid
<output>/grid-<view>.jpg (Axcenity, Unity, Unreal, Godot, each labelled),
and prints each picture's mean brightness against Axcenity's (what the
ports' looks are set by, README.md "The look").

Axcenity's pictures are the project's own still tool (`authoring/shot`,
the engine drawing off screen at the size asked, Ultra); the ports' are
their benchmarks' --hs-shot (the last warm-up frame), each in its own
headless mutter with a virtual monitor (nothing else on that desktop), so
its window is the size asked. Reads the dump HOMESTEAD_DUMP names.
"""
import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402  (the ports' players and the views)

from PIL import Image, ImageDraw, ImageFont, ImageStat  # noqa: E402

ENGINE_NAMES = {"axcenity": "Axcenity", "unity": "Unity HDRP", "unreal": "Unreal Engine 5", "godot": "Godot 4"}
PROJECT = Path(os.environ.get("HOMESTEAD_PROJECT", Path.home() / "Projects/Axcenity Projects/Desert Homestead"))
SHOT = PROJECT / "authoring/shot/shot.sh"
# mutter's own cores, away from the engine's (run.CORES).
MUTTER_CORES = "8-15,24-31"


def in_mutter(command, width, height, env=None, log=None, timeout=300, title_bar=35):
    """Runs a command in its own headless mutter with a virtual monitor a
    little taller than the window (room for a title bar; Godot's window has
    none, and mutter makes a borderless window smaller than its monitor
    the monitor's size)."""
    socket = f"axc-stills-{os.getpid()}-{time.monotonic_ns()}"
    runtime = Path(os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}"))
    inner = (
        f"taskset -c {MUTTER_CORES} mutter --headless --wayland --no-x11 --wayland-display {socket} "
        f"--virtual-monitor {width}x{height + title_bar} >/dev/null 2>&1 & M=$!; "
        f"for i in $(seq 150); do [ -S '{runtime}/{socket}' ] && break; sleep 0.1; done; "
        f"WAYLAND_DISPLAY={socket} DISPLAY= taskset -c {run.CORES} \"$@\"; RC=$?; kill $M; wait $M 2>/dev/null; exit $RC"
    )
    full_env = dict(os.environ, **(env or {}))
    with open(log or os.devnull, "w") as out:
        # Its own process group, so a hung player goes with its mutter.
        process = subprocess.Popen(["dbus-run-session", "--", "sh", "-c", inner, "sh", *map(str, command)],
                                   env=full_env, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, 9)
            process.wait()
            return "timed out"


def axcenity(views, size, out):
    width, height = size
    plan = {"size": [width, height], "quality": "Ultra", "frames": 16, "timing": False, "shots": []}
    for name, row in views:
        look = run.look_of(row)
        start = [row["x"], row["y"], row["z"]]
        plan["shots"].append({"out": str(out / f"{name}.png"), "from": start,
                              "at": [start[i] + look[i] for i in range(3)], "fov": row["fov"]})
    plan_path = out / "shots.json"
    plan_path.write_text(json.dumps(plan, indent=1))
    engine = run.ENGINE
    with open(out / "shot.log", "w") as log:
        subprocess.run(["taskset", "-c", run.CORES, "sh", str(SHOT), str(run.STILL_PROJECT), str(plan_path)],
                       env=dict(os.environ, AXCENITY_ENGINE=str(engine), CARGO_BUILD_JOBS="8"),
                       stdout=log, stderr=subprocess.STDOUT, check=True)


def port(engine, views, size, out, settings):
    width, height = size
    asked = f"{width}x{height}"
    for name, row in views:
        view = ",".join(str(row[key]) for key in ("x", "y", "z", "pitch", "yaw", "fov"))
        shot = out / f"{name}.png"
        result = out / f"{name}.json"
        log = out / f"{name}.log"
        if engine == "unity":
            command = [run.UNITY_PLAYER, "-logFile", out / f"{name}.player.log", "-hs-out", result, "-hs-size", asked,
                       "-hs-frames", 30, "-hs-view", view, "-hs-shot", shot] + (["-hs-set", settings] if settings else [])
            env = {"SDL_VIDEODRIVER": "wayland"}
        elif engine == "unreal":
            command = [run.UNREAL_PLAYER, f"-hs-out={result}", "-hs-frames=30", f"-hs-warmup={run.UNREAL_WARMUP}",
                       f"-hs-view={view}", f"-hs-shot={shot}", "-windowed", f"-ResX={width}", f"-ResY={height}",
                       "-nosplash", "-unattended", "-nosound", f"-abslog={out / (name + '.player.log')}"] \
                + ([f"-hs-set={settings}"] if settings else [])
            env = {"SDL_VIDEODRIVER": "wayland"}
        else:
            command = [run.GODOT_PLAYER, "--fixed-fps", "60", "--resolution", asked, "--", "--hs-out", result,
                       "--hs-size", asked, "--hs-frames", 30, "--hs-warmup", run.GODOT_WARMUP, "--hs-view", view,
                       "--hs-shot", shot] + (["--hs-set", settings] if settings else [])
            env = {}
        # Godot's and Unreal's windows have no title bar here, and a window
        # as large as its monitor is made the monitor's size.
        bar = 0 if engine in ("godot", "unreal") else 35
        shot.unlink(missing_ok=True)
        code = in_mutter(command, width, height, env, log, title_bar=bar)
        if code != 0 or not shot.exists():
            # Once more: a player now and then hangs as its desktop starts.
            print(f"  {engine} {name}: exit {code}, again", flush=True)
            shot.unlink(missing_ok=True)
            code = in_mutter(command, width, height, env, log, title_bar=bar)
        if code != 0 or not shot.exists():
            print(f"  {engine} {name}: exit {code}, picture {'saved' if shot.exists() else 'MISSING'} (see {log})")


def brightness(path):
    with Image.open(path) as image:
        return ImageStat.Stat(image.convert("L")).mean[0]


def grid(out, views, engines, size):
    width, height = size
    cell = (width // 2, height // 2)
    try:
        font = ImageFont.truetype("DejaVuSans-Bold.ttf", max(18, cell[1] // 22))
    except OSError:
        font = ImageFont.load_default()
    for name, _ in views:
        sheet = Image.new("RGB", (cell[0] * 2, cell[1] * 2), "black")
        for index, engine in enumerate(engines[:4]):
            path = out / engine / f"{name}.png"
            if not path.exists():
                continue
            with Image.open(path) as image:
                picture = image.convert("RGB").resize(cell, Image.LANCZOS)
            draw = ImageDraw.Draw(picture)
            label = f"{ENGINE_NAMES[engine]}  ({image.size[0]}x{image.size[1]})"
            draw.rectangle([0, 0, draw.textlength(label, font=font) + 24, font.size + 16], fill=(0, 0, 0))
            draw.text((12, 8), label, fill="white", font=font)
            sheet.paste(picture, ((index % 2) * cell[0], (index // 2) * cell[1]))
        sheet.save(out / f"grid-{name}.jpg", quality=92)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--size", default="2560x1440")
    parser.add_argument("--engines", default="axcenity,unity,unreal,godot")
    parser.add_argument("--only", default="")
    parser.add_argument("--unity-set", default="")
    parser.add_argument("--unreal-set", default="")
    parser.add_argument("--godot-set", default="")
    args = parser.parse_args()
    size = tuple(int(n) for n in args.size.split("x"))
    out = Path(args.out)
    rows = run.track()
    only = set(filter(None, args.only.split(",")))
    views = [(name, rows[round(seconds * 60)]) for name, seconds in run.VIEWS if not only or name in only]
    engines = args.engines.split(",")
    for engine in engines:
        folder = out / engine
        folder.mkdir(parents=True, exist_ok=True)
        print(f"{engine} …", flush=True)
        if engine == "axcenity":
            axcenity(views, size, folder)
        else:
            port(engine, views, size, folder, getattr(args, f"{engine}_set"))
    grid(out, views, ["axcenity", "unity", "unreal", "godot"], size)
    print("\nMean brightness (0-255), and each port against Axcenity:\n")
    print("| View | " + " | ".join(ENGINE_NAMES[e] for e in engines) + " |")
    print("|---|" + "---|" * len(engines))
    for name, _ in views:
        cells = []
        # Axcenity's picture of the view, taken now or before.
        base = brightness(out / "axcenity" / f"{name}.png") if (out / "axcenity" / f"{name}.png").exists() else None
        for engine in engines:
            path = out / engine / f"{name}.png"
            if not path.exists():
                cells.append("")
                continue
            value = brightness(path)
            cells.append(f"{value:.1f}" + (f" ({value / base:.2f}×)" if base and engine != "axcenity" else ""))
        print(f"| {name} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
