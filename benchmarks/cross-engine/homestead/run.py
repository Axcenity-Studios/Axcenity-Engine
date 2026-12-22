#!/usr/bin/env python3
"""Times Desert Homestead in Axcenity and in its Unity HDRP, Unreal
Engine 5 and Godot 4 ports: the same views, window size, frame count and
CPU cores, one run at a time.

    run.py [--engine axcenity|unity|unreal|godot|both|all|three] [--what stills|tour|all]
           [--size 1920x1080] [--runs 3] [--frames 1800] [--only hero,truck]
           [--graphics benchmarks/features/owner-ultra.json] [--label ultra]
           [--shots]   (Unity also saves a picture of each still view)
           [--unity-set clouds=0,...]   (one feature off in Unity, for ablate.sh)
           [--unity-size 2560x1405]     (GNOME gives a window asked to be 2560x1440
                                         2560 x 1405; Unity draws the size it is told)
           [--unity-player windows]     (the DirectX 12 player with HDRP's ray tracing,
                                         through Proton: README.md, "Ray tracing")
           [--unreal-set fog=0,...]     (one feature off in Unreal: AHomesteadBench::Set)
           [--godot-set volfog=0,...]   (one feature off in Godot: bench.gd's set_look)
           [--mutter]                   (each run on its own headless mutter with a virtual
                                         monitor sized so the picture is exactly --size:
                                         README.md, "How it is timed")
           [--rt shadows|shadows-ao|reflections|full|software-gi|raster]
                                        (a matched ray traced configuration: Axcenity's
                                         --graphics file and the Unreal RT build's settings,
                                         RT_CONFIGS; results.md "Ray tracing against Unreal")

`both` is Axcenity and Unity, as before the Unreal port; `three` is
Axcenity, Unity and Unreal, as before the Godot port; `all` is the four;
`pair` is Axcenity and Unreal (the ray traced comparison: Unity traces no
rays under Linux).

Each still view is the tour's camera at one moment of a shot (VIEWS). The
tour is the sequence's first 61 seconds, the daytime shots, at a sixtieth
of a second a frame. Every run writes one JSON file in the output folder
(target/cross-engine/homestead/runs), with the frame times the engine
measured itself and what the machine's sensors read while it measured:
the card's load, power and memory, the process's CPU time and memory.

Read README.md beside this file before changing what is compared.
"""
import argparse
import csv
import json
import math
import os
import subprocess
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ENGINE = HERE.parents[2]
WORK = ENGINE / "target/cross-engine/homestead"
UNITY_PROJECT = Path(os.environ.get("HOMESTEAD_UNITY", Path.home() / "Projects/Unity Projects/Desert Homestead HDRP"))
UNITY_PLAYER = UNITY_PROJECT / "Build/DesertHomesteadHDRP.x86_64"
# The engine's dump the ports were made from (its tour.csv is the tour's camera).
DUMP = Path(os.environ.get("HOMESTEAD_DUMP", UNITY_PROJECT / "Dump"))
UNITY_WINDOWS_PLAYER = UNITY_PROJECT / "Build-Windows/DesertHomesteadHDRP.exe"
# GE-Proton (Wine with vkd3d-proton, which turns DirectX 12's ray tracing
# into Vulkan's) and the prefix the Windows player runs in.
PROTON_HOME = Path(os.environ.get("HOMESTEAD_PROTON_HOME", Path.home() / ".local/share/proton-ge"))
PROTON = Path(os.environ.get("HOMESTEAD_PROTON", PROTON_HOME / "GE-Proton11-14-x86_64/proton"))
UNREAL_PROJECT = Path(os.environ.get("HOMESTEAD_UNREAL", Path.home() / "Projects/Unreal Projects/Desert Homestead UE"))
# The packaged Shipping build (the installed engine has no Test one; the
# frame's thread times and the GPU's are kept): unreal/setup.sh package.
UNREAL_PLAYER = UNREAL_PROJECT / "Build/Linux/HomesteadUE/Binaries/Linux/HomesteadUE-Linux-Shipping"
UNREAL_WARMUP = 240
# The ray traced build (unreal/setup.sh rt): its own project, so the raster
# port's build stays as it was measured.
UNREAL_RT_PROJECT = Path(os.environ.get("HOMESTEAD_UNREAL_RT", Path.home() / "Projects/Unreal Projects/Desert Homestead UE RT"))
UNREAL_RT_PLAYER = UNREAL_RT_PROJECT / "Build/Linux/HomesteadUE/Binaries/Linux/HomesteadUE-Linux-Shipping"
# How far Axcenity's rays reach at Ultra (GraphicsSettings::ray_tracing_distance,
# 800 studs), in Unreal's centimetres: its ray traced scene keeps instances
# that far, as the engine's does.
RAY_REACH_CM = 800 * 35
# The ray traced build also has distance fields (for Lumen's cards), which
# turn on Unreal's distance field AO and shadows by default: the raster port
# has neither, so they stay off unless Lumen traces in software.
_NO_DISTANCE_FIELDS = "r.DistanceFieldAO=0;r.DistanceFieldShadowing=0"
_UNREAL_RT_BASE = f"r.RayTracing.Culling.Radius={RAY_REACH_CM};{_NO_DISTANCE_FIELDS}"
_SHADOWS = "r.RayTracing.Shadows=1"
# In 5.9 r.Lumen.HardwareRayTracing is Lumen's one switch for tracing GI and
# reflections in hardware; LightingMode 2 lights reflection hits by their
# materials (as the engine's traced reflections do) and lets Lumen's
# reflections run without Lumen GI. Traced to roughness 0.5, as the engine's High.
_REFLECTIONS = "r.Lumen.HardwareRayTracing=1;r.Lumen.HardwareRayTracing.LightingMode=2;r.Lumen.Reflections.MaxRoughnessToTrace=0.5"
# Each matched configuration: Axcenity's graphics file, then the Unreal ray
# traced build's -hs-set (rtspp: the sun's rays a pixel, as the engine's
# High; rtao: ray traced AO's rays a pixel, the engine's High being 8 at
# half size, 2 a full-size pixel; gi and refl: the look volume's methods)
# and -hs-cvars.
RT_CONFIGS = {
    # Both builds with rays available and none traced: the cost of having them.
    "raster": ("owner-ultra.json", "", _UNREAL_RT_BASE),
    "shadows": ("owner-rt-shadows.json", "rtspp=4", f"{_UNREAL_RT_BASE};{_SHADOWS}"),
    "shadows-ao": ("owner-rt-shadows-ao.json", "rtspp=4,rtao=2", f"{_UNREAL_RT_BASE};{_SHADOWS}"),
    "reflections": ("owner-rt-all.json", "rtspp=4,rtao=2,refl=1", f"{_UNREAL_RT_BASE};{_SHADOWS};{_REFLECTIONS}"),
    # Everything traced: Axcenity's probe GI and Lumen's GI in hardware.
    # Unreal never runs ray traced AO under Lumen GI: Lumen's own short-range
    # AO, traced in hardware, takes its place.
    "full": ("owner-rt-full.json", "rtspp=4,gi=1,refl=1",
             f"{_UNREAL_RT_BASE};{_SHADOWS};{_REFLECTIONS};r.Lumen.ScreenProbeGather.ShortRangeAO.HardwareRayTracing=1"),
    # Dynamic GI without ray tracing hardware: the engine's probe GI traced
    # in software (RL3; owner-ultra-gi's real-time GI needs light probe
    # volumes, which the project has none of, so it draws the raster
    # picture) and Lumen's software tracing (distance fields), shadow maps
    # in both.
    "software-gi": ("owner-sw-gi.json", "gi=1,refl=1", "r.Lumen.HardwareRayTracing=0;r.DistanceFieldShadowing=0"),
}
# The Godot port's exported release build (godot/setup.sh export).
GODOT_PROJECT = Path(os.environ.get("HOMESTEAD_GODOT", Path.home() / "Projects/Godot Projects/Desert Homestead Godot"))
GODOT_PLAYER = GODOT_PROJECT / "Build/DesertHomesteadGodot.x86_64"
GODOT_WARMUP = 240
AXCENITY_PLAYER = ENGINE / "target/release/axcenity-player"
# Cooks a project copy as opening it in the editor would (`--cook`): its
# models and textures in the formats the GPU is given, in `.axcenity`.
AXCENITY_EDITOR = ENGINE / "target/release/axcenity-editor"
# HOMESTEAD_STILL names another copy of the standing-still project, to time
# a change to the world (no clouds, no wind) the same way.
STILL_PROJECT = Path(os.environ.get("HOMESTEAD_STILL", ENGINE / "target/bench-projects/Desert Homestead (still)"))
TOUR_PROJECT = ENGINE / "target/bench-projects/Desert Homestead"
# The 9950X3D's V-cache cores under Linux (docs/benchmarks.md).
CORES = os.environ.get("HOMESTEAD_CORES", "0-7,16-23")
CARD = Path("/sys/class/drm/card1/device")

# Each still view: its name and the tour's second it is taken from.
VIEWS = [("hero", 5.5), ("mailbox", 15.5), ("porch", 25.0), ("truck", 35.0), ("windmill", 45.0), ("crane", 58.0)]
TOUR_SECONDS = 61.0
# Axcenity's --bench warms up for 60 frames while the tour plays.
AXCENITY_WARMUP = 60


def track():
    """The tour's camera, a row a frame (the engine's own, from the dump)."""
    with open(DUMP / "tour.csv") as file:
        return [{key: float(value) for key, value in row.items()} for row in csv.DictReader(file)]


def look_of(row):
    """The engine's look vector: ahead is -Z, pitch up, yaw toward -X."""
    pitch, yaw = math.radians(max(-89.0, min(89.0, row["pitch"]))), math.radians(row["yaw"])
    return (-math.sin(yaw) * math.cos(pitch), math.sin(pitch), -math.cos(yaw) * math.cos(pitch))


class Sensors(threading.Thread):
    """Reads the card and the process five times a second."""

    def __init__(self, pid, find=None):
        super().__init__(daemon=True)
        self.pid = pid
        # Through Proton the launched process is a wrapper: the player is
        # found by its command line, and its own numbers are read.
        self.find = find
        self.samples = []
        self.stop = threading.Event()
        hwmon = sorted((CARD / "hwmon").glob("hwmon*"))
        self.hwmon = hwmon[0] if hwmon else None
        self.ticks = os.sysconf("SC_CLK_TCK")
        self.page = os.sysconf("SC_PAGE_SIZE")

    @staticmethod
    def number(path):
        try:
            return float(Path(path).read_text().split()[0])
        except (OSError, ValueError, IndexError):
            return None

    def process_vram(self):
        """The process's own memory on the card, from its DRM clients."""
        seen, total = set(), 0.0
        try:
            for entry in Path(f"/proc/{self.pid}/fdinfo").iterdir():
                fields = dict(line.split(":", 1) for line in entry.read_text().splitlines() if ":" in line)
                client = fields.get("drm-client-id")
                if client is None or client in seen or "drm-memory-vram" not in fields:
                    continue
                seen.add(client)
                total += float(fields["drm-memory-vram"].split()[0]) / 1024.0
        except OSError:
            return None
        return total if seen else None

    def follow(self):
        best = None
        for entry in Path("/proc").iterdir():
            if not entry.name.isdigit():
                continue
            try:
                command = (entry / "cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace")
                if self.find not in command or "proton run" in command:
                    continue
                rss = int((entry / "statm").read_text().split()[1])
            except (OSError, IndexError, ValueError):
                continue
            if best is None or rss > best[1]:
                best = (int(entry.name), rss)
        if best:
            self.pid = best[0]

    def run(self):
        while not self.stop.is_set():
            if self.find:
                self.follow()
            sample = {"t": time.time()}
            sample["gpu_busy"] = self.number(CARD / "gpu_busy_percent")
            vram = self.number(CARD / "mem_info_vram_used")
            sample["card_vram_mb"] = vram / 2**20 if vram is not None else None
            if self.hwmon:
                power = self.number(self.hwmon / "power1_average")
                sample["gpu_watts"] = power / 1e6 if power is not None else None
                clock = self.number(self.hwmon / "freq1_input")
                sample["gpu_mhz"] = clock / 1e6 if clock is not None else None
            try:
                stat = Path(f"/proc/{self.pid}/stat").read_text().rsplit(")", 1)[1].split()
                sample["cpu_seconds"] = (int(stat[11]) + int(stat[12])) / self.ticks
                sample["rss_mb"] = int(Path(f"/proc/{self.pid}/statm").read_text().split()[1]) * self.page / 2**20
            except (OSError, IndexError, ValueError):
                pass
            sample["process_vram_mb"] = self.process_vram()
            self.samples.append(sample)
            self.stop.wait(0.2)

    def summary(self, start, end):
        """Averages over the measured part of the run."""
        inside = [s for s in self.samples if start <= s["t"] <= end]
        if len(inside) < 2:
            return {"samples": len(inside)}
        out = {"samples": len(inside)}
        for key in ("gpu_busy", "gpu_watts", "gpu_mhz", "card_vram_mb", "process_vram_mb", "rss_mb"):
            values = [s[key] for s in inside if s.get(key) is not None]
            if values:
                out[key] = round(sum(values) / len(values), 1)
                out[key + "_max"] = round(max(values), 1)
        first, last = inside[0], inside[-1]
        if "cpu_seconds" in first and "cpu_seconds" in last and last["t"] > first["t"]:
            # Cores' worth of CPU time the process used, all its threads.
            out["cpu_cores_used"] = round((last["cpu_seconds"] - first["cpu_seconds"]) / (last["t"] - first["t"]), 2)
        return out


# --mutter: each run gets its own headless mutter (nothing else on that
# desktop) with a virtual monitor of the window's size, plus the title bar
# Axcenity's and Unity's windows have; mutter runs on the other cores.
MUTTER = False
MUTTER_CORES = os.environ.get("HOMESTEAD_MUTTER_CORES", "8-15,24-31")
TITLE_BAR = 35


def launch(command, env, log, find=None, monitor=None):
    """Runs one benchmark pinned to CORES with the sensors read beside it.

    With --mutter, `monitor` (width, height, title bar) is the virtual
    monitor the run gets, and the sensors follow the player by name."""
    full_env = dict(os.environ, **env)
    command = [str(part) for part in command]
    if MUTTER and monitor:
        width, height, bar = monitor
        socket = f"axc-run-{os.getpid()}-{time.monotonic_ns()}"
        runtime = Path(os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}"))
        inner = (
            f"taskset -c {MUTTER_CORES} mutter --headless --wayland --no-x11 --wayland-display {socket} "
            f"--virtual-monitor {width}x{height + bar} >/dev/null 2>&1 & M=$!; "
            f"for i in $(seq 150); do [ -S '{runtime}/{socket}' ] && break; sleep 0.1; done; "
            f"WAYLAND_DISPLAY={socket} DISPLAY= taskset -c {CORES} \"$@\"; RC=$?; kill $M; wait $M 2>/dev/null; exit $RC"
        )
        find = find or Path(command[0]).name
        command = ["dbus-run-session", "--", "sh", "-c", inner, "sh", *command]
    else:
        command = ["taskset", "-c", CORES, *command]
    with open(log, "w") as out:
        started = time.time()
        process = subprocess.Popen(command, stdout=out, stderr=subprocess.STDOUT, env=full_env, start_new_session=True)
        sensors = Sensors(process.pid, find)
        sensors.start()
        try:
            process.wait(timeout=900)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, 9)
            process.wait()
            raise RuntimeError(f"timed out: see {log}")
        finally:
            sensors.stop.set()
            sensors.join()
    if process.returncode != 0:
        raise RuntimeError(f"exit {process.returncode}: see {log}")
    return started, sensors


def percentile(sorted_values, share):
    return sorted_values[min(len(sorted_values) - 1, int(len(sorted_values) * share))]


def frame_stats(times):
    """What both engines are compared by, from frame-to-frame times in ms."""
    ordered = sorted(times)
    slowest = ordered[-max(1, round(len(ordered) * 0.01)):]
    return {
        "frames": len(times),
        "fps": round(1000.0 * len(times) / sum(times), 2),
        "mean_ms": round(sum(times) / len(times), 3),
        "median_ms": round(ordered[len(ordered) // 2], 3),
        "p95_ms": round(percentile(ordered, 0.95), 3),
        "p99_ms": round(percentile(ordered, 0.99), 3),
        "worst_ms": round(ordered[-1], 3),
        "low_1pct_fps": round(1000.0 * len(slowest) / sum(slowest), 2),
    }


COOKED = set()


def cook(project):
    """Cooks a project copy once a run of this script, before it is timed.

    The player draws an uncooked project too, from its source images: every
    texture uncompressed. Desert Homestead then takes 7.0 GB of video memory
    in place of 2.9, 5.5 GB of memory in place of 2.7 and 4.3 s to its
    first frame in place of 1.1 (measured 2026-11-28 on copies made without
    cooking). `axcenity-bench-check` cooks its copies the same way.
    """
    if project in COOKED:
        return
    if not AXCENITY_EDITOR.exists():
        raise RuntimeError(f"{AXCENITY_EDITOR} is missing: cargo build --release -p axcenity-editor")
    done = subprocess.run([AXCENITY_EDITOR, "--cook", str(project)], capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"cooking {project} failed:\n{done.stdout}{done.stderr}")
    print(f"  {project.name}: {done.stdout.strip().splitlines()[-1] if done.stdout.strip() else 'cooked'}", flush=True)
    COOKED.add(project)


def axcenity_run(name, project, frames, size, graphics, out):
    cook(project)
    timeline = out / f"{name}.csv"
    log = out / f"{name}.log"
    started, sensors = launch(
        [AXCENITY_PLAYER, project, "--bench", frames, "--size", size, "--graphics", graphics],
        {"AXCENITY_BENCH_TIMELINE": str(timeline)},
        log,
        monitor=(*map(int, size.split("x")), TITLE_BAR),
    )
    # The player's report is the line starting {"host"; other lines (the GPU
    # allocator's summary) may come after it, so don't take the last line.
    result = json.loads(
        next(line for line in log.read_text().splitlines() if line.startswith('{"host"'))
    )
    with open(f"{timeline.with_suffix('')}.counts.csv") as file:
        counts = list(csv.DictReader(file))
    with open(timeline) as file:
        steps = list(csv.DictReader(file))
    # The timeline has the warm-up's frames too: the measured ones are the last.
    warmup = max(0, len(counts) - int(frames) - 1)
    all_counts, counts = counts, counts[warmup:]
    # Frame to frame, as shown: the steps' times with the wait for the display.
    ends = [float(row["seconds"]) for row in counts]
    times = [(b - a) * 1000.0 for a, b in zip(ends, ends[1:])]
    stages = {stage["name"]: stage["mean_ms"] for stage in result["stages"]}
    record = {
        "engine": "Axcenity",
        "drawn_at": result["size"],
        "bound": result.get("bound"),
        **frame_stats(times),
        "reported_fps": result["shown"]["average_fps"],
        "reported_low_1pct_fps": result["shown"]["low_1pct_fps"],
        "cpu_frame_thread_ms": round(stages["frame"] - stages.get("Present wait", 0.0), 3),
        "cpu_render_step_ms": round(stages.get("Render", 0.0), 3),
        "gpu_ms": round(next((g["mean_ms"] for g in result.get("gpu", []) if g["name"] == "frame"), 0.0), 3),
        "gpu_passes_ms": {g["name"]: round(g["mean_ms"], 3) for g in result.get("gpu", []) if g["name"] != "frame"},
        "gpu_parts_ms": {g["name"]: round(g["mean_ms"], 3) for g in result.get("gpu_parts", []) if g["name"] != "frame"},
        "cpu_sections_ms": {s["name"]: round(s["mean_ms"], 3) for s in result.get("drawing", []) if s["name"] != "frame"},
        "counts": result.get("counts"),
        "triangles": round(sum(float(row["triangles"]) for row in counts) / len(counts)),
        "startup": result.get("startup"),
        "sensors": sensors.summary(started + ends[0], started + ends[-1]),
        "focused_share": round(sum(int(row["focused"]) for row in counts) / len(counts), 3),
    }
    # Every frame of the run, the warm-up's too, each with whether it was measured.
    all_ends = [float(row["seconds"]) for row in all_counts]
    per_frame = [
        {"x": float(row["camera x"]), "y": float(row["camera y"]), "z": float(row["camera z"]),
         "ms": round((end - start) * 1000.0, 4), "measured": index >= warmup,
         "items": int(row["items drawn"]), "triangles": int(row["triangles"])}
        for index, (row, start, end) in enumerate(zip(all_counts[1:], all_ends, all_ends[1:]))
    ]
    return record, per_frame


def unity_run(name, view_args, frames, size, out, shot=None, settings="", player="linux"):
    result_file = out / f"{name}.unity.json"
    log = out / f"{name}.log"
    windows = player == "windows"
    # Wine sees the Linux file system as drive Z:.
    path = (lambda p: "Z:" + str(p).replace("/", "\\")) if windows else str
    command = ["-logFile", path(log.with_suffix(".player.log")), "-hs-out", path(result_file), "-hs-size", size,
               "-hs-frames", frames, *view_args]
    if shot:
        command += ["-hs-shot", path(shot)]
    if settings:
        command += ["-hs-set", settings]
    if windows:
        PROTON_HOME.joinpath("prefix-homestead").mkdir(parents=True, exist_ok=True)
        env = {"STEAM_COMPAT_DATA_PATH": str(PROTON_HOME / "prefix-homestead"),
               "STEAM_COMPAT_CLIENT_INSTALL_PATH": str(PROTON_HOME)}
        _, sensors = launch([PROTON, "run", UNITY_WINDOWS_PLAYER, *command], env, log, find=UNITY_WINDOWS_PLAYER.name)
    else:
        # A Wayland window like the engine's own; Unity opens an X11 one otherwise.
        _, sensors = launch([UNITY_PLAYER, *command], {"SDL_VIDEODRIVER": "wayland"}, log,
                            monitor=(*map(int, size.split("x")), TITLE_BAR))
    result = json.loads(result_file.read_text())
    times = result.pop("frame_ms")
    start = result["measure_start_unix"]
    record = {
        "engine": "Unity HDRP",
        "version": result["version"],
        "graphics_api": result["graphics_api"],
        "ray_tracing_supported": result["ray_tracing_supported"],
        "hdrp_ray_tracing": result.get("hdrp_ray_tracing"),
        "ray_traced": result.get("ray_traced"),
        "player": player,
        "drawn_at": result["drawn_at"],
        **frame_stats(times),
        "cpu_main_thread_ms": result.get("cpu_main_thread_ms"),
        "cpu_render_thread_ms": result.get("cpu_render_thread_ms"),
        "cpu_frame_ms": result.get("cpu_frame_ms"),
        "gpu_ms": result.get("gpu_ms"),
        "counts": {key: result[key] for key in ("draw_calls", "batches", "set_pass_calls", "shadow_casters") if key in result},
        "triangles": result.get("triangles"),
        "load_ms": result.get("load_ms"),
        "sensors": sensors.summary(start, start + result["seconds"]),
    }
    return record, [{"ms": ms} for ms in times]


def unreal_run(name, view_args, frames, size, out, shot=None, settings="", cvars="", player=None):
    """One run of the Unreal port's packaged player (unreal/Source/HomesteadUE/HomesteadBench.h)."""
    result_file = out / f"{name}.unreal.json"
    log = out / f"{name}.log"
    width, height = size.split("x")
    command = [player or UNREAL_PLAYER, f"-hs-out={result_file}", f"-hs-frames={frames}", f"-hs-warmup={UNREAL_WARMUP}",
               *view_args, "-windowed", f"-ResX={width}", f"-ResY={height}", "-nosplash", "-unattended", "-nosound",
               f"-abslog={log.with_suffix('.player.log')}"]
    if shot:
        command.append(f"-hs-shot={shot}")
    if settings:
        command.append(f"-hs-set={settings}")
    if cvars:
        command.append(f"-hs-cvars={cvars}")
    # A Wayland window like the engine's own (Unreal's SDL opens an X11 one otherwise).
    # Unreal's window and Godot's have no title bar here, and a window as
    # large as its monitor is made the monitor's size.
    _, sensors = launch(command, {"SDL_VIDEODRIVER": "wayland"}, log, monitor=(int(width), int(height), 0))
    result = json.loads(result_file.read_text())
    times = result.pop("frame_ms")
    start = result["measure_start_unix"]
    record = {
        "engine": "Unreal",
        "version": result["version"],
        "graphics_api": result["graphics_api"],
        "ray_tracing_supported": result["ray_tracing_supported"],
        "drawn_at": result["drawn_at"],
        # What was live, not only asked for (null: no such variable in this build).
        "cvars": result.get("cvars"),
        "cvars_asked": result.get("cvars_asked"),
        "missing": result.get("missing"),
        "gi_method": result.get("gi_method"),
        "reflection_method": result.get("reflection_method"),
        "sun_rays_per_pixel": result.get("sun_rays_per_pixel"),
        **frame_stats(times),
        "cpu_main_thread_ms": result.get("cpu_main_thread_ms"),
        "cpu_render_thread_ms": result.get("cpu_render_thread_ms"),
        "cpu_rhi_thread_ms": result.get("cpu_rhi_thread_ms"),
        "gpu_ms": result.get("gpu_ms"),
        "counts": {"draw_calls": result.get("draw_calls")},
        "triangles": result.get("triangles"),
        "load_ms": result.get("load_ms"),
        "sensors": sensors.summary(start, start + result["seconds"]),
    }
    return record, [{"ms": ms} for ms in times]


def godot_run(name, view_args, frames, size, out, shot=None, settings=""):
    """One run of the Godot port's exported release build (godot/project/homestead/bench.gd)."""
    result_file = out / f"{name}.godot.json"
    log = out / f"{name}.log"
    # --fixed-fps 60: a sixtieth of a second of game time a frame. The
    # port's own arguments come after `--`.
    command = [GODOT_PLAYER, "--fixed-fps", "60", "--resolution", size, "--",
               "--hs-out", result_file, "--hs-size", size, "--hs-frames", frames, "--hs-warmup", GODOT_WARMUP, *view_args]
    if shot:
        command += ["--hs-shot", shot]
    if settings:
        command += ["--hs-set", settings]
    _, sensors = launch(command, {}, log, monitor=(*map(int, size.split("x")), 0))
    result = json.loads(result_file.read_text())
    times = result.pop("frame_ms")
    start = result["measure_start_unix"]
    record = {
        "engine": "Godot",
        "version": result["version"],
        "renderer": result.get("renderer"),
        "graphics_api": result["graphics_api"],
        "ray_tracing_supported": result["ray_tracing_supported"],
        "drawn_at": result["drawn_at"],
        "fixed_timestep": result.get("fixed_timestep"),
        **frame_stats(times),
        "cpu_render_thread_ms": result.get("cpu_render_thread_ms"),
        "gpu_ms": result.get("gpu_ms"),
        "counts": {"draw_calls": result.get("draw_calls"), "objects": result.get("objects")},
        "triangles": result.get("triangles"),
        "load_ms": result.get("load_ms"),
        "nodes": result.get("nodes"),
        "sensors": sensors.summary(start, start + result["seconds"]),
    }
    return record, [{"ms": ms} for ms in times]


def still_project(name, row):
    """A copy of the standing-still project with its camera set by a script."""
    folder = WORK / "projects" / (name if "HOMESTEAD_STILL" not in os.environ else f"{STILL_PROJECT.name}-{name}")
    if not folder.exists():
        folder.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["cp", "-a", "--reflink=auto", str(STILL_PROJECT), str(folder)], check=True)
    look = look_of(row)
    scripts = folder / "scripts"
    scripts.mkdir(exist_ok=True)
    (scripts / "view.client.lua").write_text(
        "-- Written by benchmarks/cross-engine/homestead/run.py: one still view of the tour.\n"
        "local camera = workspace.CurrentCamera\n"
        "camera.CameraType = Enum.CameraType.Scriptable\n"
        f"camera.FieldOfView = {row['fov']}\n"
        f"camera.CFrame = CFrame.lookAt(Vector3.new({row['x']}, {row['y']}, {row['z']}), "
        f"Vector3.new({row['x'] + look[0]}, {row['y'] + look[1]}, {row['z'] + look[2]}))\n"
    )
    return folder


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", default="both", choices=["axcenity", "unity", "unreal", "godot", "both", "three", "all", "pair"])
    parser.add_argument("--what", default="all", choices=["stills", "tour", "all"])
    parser.add_argument("--size", default="1920x1080")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--frames", type=int, default=1800)
    parser.add_argument("--only", default="")
    parser.add_argument("--graphics", default=str(ENGINE / "benchmarks/features/owner-ultra.json"))
    parser.add_argument("--label", default="ultra")
    parser.add_argument("--shots", action="store_true")
    parser.add_argument("--unity-set", default="", help="look changes for Unity's runs (HomesteadBench.Set)")
    parser.add_argument("--unity-size", default="", help="Unity's size, where the desktop gives Axcenity's window another")
    parser.add_argument("--unity-player", default="linux", choices=["linux", "windows"],
                        help="windows: the DirectX 12 player (HDRP's ray tracing) through Proton")
    parser.add_argument("--unreal-set", default="", help="look changes for Unreal's runs (AHomesteadBench::Set)")
    parser.add_argument("--mutter", action="store_true", help="each run on its own headless mutter, sized to --size")
    parser.add_argument("--godot-set", default="", help="look changes for Godot's runs (bench.gd's set_look)")
    parser.add_argument("--unreal-cvars", default="", help="console variables for Unreal's runs, name=value;name=value")
    parser.add_argument("--rt", default="", choices=["", *RT_CONFIGS],
                        help="a matched ray traced configuration (RT_CONFIGS): Unreal runs its ray traced build")
    args = parser.parse_args()
    global MUTTER
    MUTTER = args.mutter
    unreal_player = None
    if args.rt:
        graphics, unreal_set, unreal_cvars = RT_CONFIGS[args.rt]
        args.graphics = str(ENGINE / "benchmarks/features" / graphics)
        args.unreal_set = ",".join(filter(None, [unreal_set, args.unreal_set]))
        args.unreal_cvars = ";".join(filter(None, [unreal_cvars, args.unreal_cvars]))
        unreal_player = UNREAL_RT_PLAYER
        if args.label == "ultra":
            args.label = f"rt-{args.rt}"

    out = WORK / "runs" / f"{args.label}-{args.size}"
    out.mkdir(parents=True, exist_ok=True)
    rows = track()
    only = set(filter(None, args.only.split(",")))
    engines = {"both": ["axcenity", "unity"], "three": ["axcenity", "unity", "unreal"],
               "all": ["axcenity", "unity", "unreal", "godot"], "pair": ["axcenity", "unreal"]}.get(args.engine, [args.engine])
    jobs = []
    if args.what in ("stills", "all"):
        jobs += [(name, rows[round(seconds * 60)]) for name, seconds in VIEWS if not only or name in only]
    if args.what in ("tour", "all") and (not only or "tour" in only):
        jobs.append(("tour", None))

    for run in range(1, args.runs + 1):
        # The engines take turns, so neither has the warmer or the busier machine.
        for name, row in jobs:
            for engine in engines:
                label = f"{name}-{engine}-{run}"
                target = out / f"{label}.json"
                if target.exists():
                    continue
                print(f"{label} …", flush=True)
                if engine == "axcenity":
                    if row is None:
                        frames = round(TOUR_SECONDS * 60) - AXCENITY_WARMUP
                        record, per_frame = axcenity_run(label, TOUR_PROJECT, frames, args.size, args.graphics, out)
                    else:
                        record, per_frame = axcenity_run(label, still_project(name, row), args.frames, args.size, args.graphics, out)
                elif engine == "godot":
                    # Godot's window is the size asked for, as Unreal's (--unity-size is passed to both).
                    if row is None:
                        record, per_frame = godot_run(label, ["--hs-tour", TOUR_SECONDS], 0, args.unity_size or args.size, out,
                                                      settings=args.godot_set)
                    else:
                        view = ",".join(str(row[key]) for key in ("x", "y", "z", "pitch", "yaw", "fov"))
                        shot = out / f"{name}-godot.png" if args.shots and run == 1 else None
                        record, per_frame = godot_run(label, ["--hs-view", view], args.frames, args.unity_size or args.size, out, shot,
                                                      args.godot_set)
                elif engine == "unreal":
                    if row is None:
                        record, per_frame = unreal_run(label, [f"-hs-tour={TOUR_SECONDS}"], 0, args.unity_size or args.size, out,
                                                       settings=args.unreal_set, cvars=args.unreal_cvars, player=unreal_player)
                    else:
                        view = ",".join(str(row[key]) for key in ("x", "y", "z", "pitch", "yaw", "fov"))
                        shot = out / f"{name}-unreal.png" if args.shots and run == 1 else None
                        record, per_frame = unreal_run(label, [f"-hs-view={view}"], args.frames, args.unity_size or args.size, out, shot,
                                                       args.unreal_set, args.unreal_cvars, unreal_player)
                else:
                    if row is None:
                        record, per_frame = unity_run(label, ["-hs-tour", TOUR_SECONDS], 0, args.unity_size or args.size, out,
                                                      settings=args.unity_set, player=args.unity_player)
                    else:
                        view = ",".join(str(row[key]) for key in ("x", "y", "z", "pitch", "yaw", "fov"))
                        shot = out / f"{name}-unity.png" if args.shots and run == 1 else None
                        record, per_frame = unity_run(label, ["-hs-view", view], args.frames, args.unity_size or args.size, out, shot,
                                                      args.unity_set, args.unity_player)
                record.update({"view": name, "run": run, "size_asked": args.size, "cores": CORES, "label": args.label})
                target.write_text(json.dumps(record, indent=1))
                (out / f"{label}.frames.json").write_text(json.dumps(per_frame))
                print(f"  {record['fps']} FPS, 1% low {record['low_1pct_fps']}, drawn at {record['drawn_at']}, "
                      f"GPU {record['sensors'].get('gpu_busy')}%, {record['sensors'].get('gpu_watts')} W", flush=True)
                time.sleep(3)


if __name__ == "__main__":
    main()
