#!/usr/bin/env python3
"""Turns run.py's files into tables: collect.py [<runs folder> ...]

Each folder is one of target/cross-engine/homestead/runs (ultra-1920x1080
unless given). For every view the run with the median frame rate of each
engine (Axcenity, Unity HDRP, Unreal Engine 5, Godot 4, whichever were run) is
shown. The tour is cut into its shots by where the camera is,
leaving out the first second (Axcenity's warm-up) and the half second
after each cut (both engines load what the new view shows).
"""
import csv
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ENGINE = HERE.parents[2]
RUNS = ENGINE / "target/cross-engine/homestead/runs"
TRACK = Path(os.environ.get("HOMESTEAD_DUMP", Path.home() / "Projects/Unity Projects/Desert Homestead HDRP/Dump")) / "tour.csv"
SHOTS = [("hero", 0, 11), ("mailbox", 11, 20), ("porch", 20, 30), ("truck", 30, 40), ("windmill", 40, 50), ("crane", 50, 61)]
ORDER = ["hero", "mailbox", "porch", "truck", "windmill", "crane", "tour"]
ENGINES = [("axcenity", "Axcenity"), ("unity", "Unity"), ("unreal", "Unreal"), ("godot", "Godot")]
KEYS = {"Axcenity": "axcenity", "Unity HDRP": "unity", "Unreal": "unreal", "Godot": "godot"}


def median_run(records):
    return sorted(records, key=lambda r: r["fps"])[len(records) // 2]


def spread(records):
    rates = [r["fps"] for r in records]
    return f"{min(rates):.0f}–{max(rates):.0f}" if len(rates) > 1 else "one run"


def tour_seconds(frames):
    """Each of Axcenity's frames' place in the tour, by its camera."""
    with open(TRACK) as file:
        track = [(float(r["x"]), float(r["y"]), float(r["z"])) for r in csv.DictReader(file)]
    at, out = 0, []
    for frame in frames:
        best, best_distance = at, float("inf")
        for index in range(at, min(at + 8, len(track))):
            x, y, z = track[index]
            distance = (x - frame["x"]) ** 2 + (y - frame["y"]) ** 2 + (z - frame["z"]) ** 2
            if distance < best_distance:
                best, best_distance = index, distance
        at = best
        out.append(best / 60.0)
    return out


def shot_rates(folder, engine, run):
    frames = json.loads((folder / f"tour-{engine}-{run}.frames.json").read_text())
    if engine == "axcenity":
        seconds = tour_seconds(frames)
    else:
        seconds = [index / 60.0 for index in range(len(frames))]
    rates = {}
    for name, start, end in SHOTS:
        times = [f["ms"] for f, t in zip(frames, seconds) if max(start + 0.5, 1.0) <= t < end]
        if times:
            ordered = sorted(times)
            slowest = ordered[-max(1, round(len(ordered) * 0.01)):]
            rates[name] = (1000.0 * len(times) / sum(times), 1000.0 * len(slowest) / sum(slowest), len(times))
    return rates


def table(folder):
    records = {}
    for path in sorted(folder.glob("*.json")):
        if path.name.endswith((".frames.json", ".unity.json", ".unreal.json", ".godot.json")):
            continue
        record = json.loads(path.read_text())
        records.setdefault((record["view"], KEYS[record["engine"]]), []).append(record)
    present = [(key, name) for key, name in ENGINES if any(k == key for _, k in records)]
    views = [view for view in ORDER if any((view, key) in records for key, _ in present)]
    others = [(key, name) for key, name in present if key != "axcenity"]
    print(f"\n### {folder.name}\n")
    header = ["View"] + [f"{name} FPS (1% low)" for _, name in present] + [f"{name} ÷ Axcenity" for _, name in others] \
        + [f"{name} runs" for _, name in present] + ["Drawn at"]
    print("| " + " | ".join(header) + " |")
    print("|" + "---|" * len(header))
    for view in views:
        medians = {key: median_run(records[(view, key)]) for key, _ in present if (view, key) in records}
        cell = lambda m: f"{m['fps']:.1f} ({m['low_1pct_fps']:.0f})" if m else "not run"
        a = medians.get("axcenity")
        ratios = [f"{medians[key]['fps'] / a['fps']:.2f}×" if a and key in medians else "" for key, _ in others]
        runs = [spread(records[(view, key)]) if (view, key) in records else "" for key, _ in present]
        size = "×".join(str(v) for v in next(iter(medians.values()))["drawn_at"])
        print("| " + " | ".join([view] + [cell(medians.get(key)) for key, _ in present] + ratios + runs + [size]) + " |")

    print("\n| View | Engine | Frame ms | GPU ms | CPU ms (frame thread; Unity main + render; Unreal game + render + RHI; Godot render) | GPU load | GPU W | CPU cores used | Process VRAM MB | Process RAM MB | Triangles | Draw calls |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|")
    for view in views:
        for key, _ in present:
            if (view, key) not in records:
                continue
            m = median_run(records[(view, key)])
            s = m["sensors"]
            if key == "axcenity":
                cpu = f"{m['cpu_frame_thread_ms']:.2f}"
                draws = m["counts"]["draw calls"]
            elif key == "unity":
                cpu = f"{m['cpu_main_thread_ms']:.2f} + {m['cpu_render_thread_ms']:.2f}"
                draws = int(m["counts"]["draw_calls"])
            elif key == "godot":
                cpu = f"{(m['cpu_render_thread_ms'] or 0):.2f}"
                draws = int(m["counts"]["draw_calls"]) if m["counts"].get("draw_calls") else ""
            else:
                cpu = f"{m['cpu_main_thread_ms']:.2f} + {m['cpu_render_thread_ms']:.2f} + {m['cpu_rhi_thread_ms']:.2f}"
                # A Shipping build counts no draw calls.
                draws = int(m["counts"]["draw_calls"]) if m["counts"].get("draw_calls") else ""
            triangles = f"{m['triangles'] / 1e6:.1f} M" if m.get("triangles") else ""
            print(f"| {view} | {m['engine']} | {m['mean_ms']:.2f} | {(m['gpu_ms'] or 0):.2f} | {cpu} | {s.get('gpu_busy', 0):.0f}% | "
                  f"{s.get('gpu_watts', 0):.0f} | {s.get('cpu_cores_used', 0):.1f} | {s.get('process_vram_mb', 0):.0f} | "
                  f"{s.get('rss_mb', 0):.0f} | {triangles} | {draws} |")

    passes = [(view, median_run(records[(view, "axcenity")])) for view in views if (view, "axcenity") in records]
    if passes:
        names = []
        for _, m in passes:
            names += [name for name in m["gpu_passes_ms"] if name not in names]
        print("\nAxcenity's GPU time by pass, ms:\n")
        print("| View | " + " | ".join(names) + " |")
        print("|---|" + "---|" * len(names))
        for view, m in passes:
            print(f"| {view} | " + " | ".join(f"{m['gpu_passes_ms'].get(name, 0):.2f}" for name in names) + " |")

    parts = [(view, m) for view, m in passes if m.get("gpu_parts_ms")]
    if parts:
        names = []
        for _, m in parts:
            names += [name for name in m["gpu_parts_ms"] if name not in names]
        print("\nAxcenity's GPU time within the prepass, the scene pass and the shadows, by what is drawn, ms:\n")
        print("| View | " + " | ".join(names) + " |")
        print("|---|" + "---|" * len(names))
        for view, m in parts:
            print(f"| {view} | " + " | ".join(f"{m['gpu_parts_ms'].get(name, 0):.2f}" for name in names) + " |")

    touring = [(key, name) for key, name in present if (folder / f"tour-{key}-1.frames.json").exists()]
    if len(touring) > 1:
        runs = {key: len(list(folder.glob(f"tour-{key}-*.frames.json"))) for key, _ in touring}
        print("\nThe tour, shot by shot (median of the runs; FPS and 1% low):\n")
        print("| Shot | " + " | ".join(name for _, name in touring) + " | " + " | ".join(f"{name} ÷ {touring[0][1]}" for _, name in touring[1:]) + " |")
        print("|" + "---|" * (2 * len(touring)))
        per = {key: [shot_rates(folder, key, run) for run in range(1, runs[key] + 1)] for key, _ in touring}
        for name, _, _ in SHOTS:
            cells, medians = [], []
            for key, _ in touring:
                rates = sorted(r[name] for r in per[key] if name in r)
                if not rates:
                    cells.append("")
                    medians.append(None)
                    continue
                mid = rates[len(rates) // 2]
                medians.append(mid[0])
                cells.append(f"{mid[0]:.1f} ({mid[1]:.0f})")
            ratios = [f"{m / medians[0]:.2f}×" if m and medians[0] else "" for m in medians[1:]]
            print(f"| {name} | " + " | ".join(cells + ratios) + " |")


def main():
    folders = [Path(arg) for arg in sys.argv[1:]] or [RUNS / "ultra-1920x1080"]
    for folder in folders:
        table(folder if folder.is_absolute() or folder.exists() else RUNS / folder)


if __name__ == "__main__":
    main()
