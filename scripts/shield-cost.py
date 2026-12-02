#!/usr/bin/env python3
"""What Axcenity Shield costs a server, measured with bots (Shield Phase 11).

Runs `axcenity-server` and `axcenity-bots` on S10k and the crowd scene with
8, 32 and 64 honest players, under each Shield profile, and checks the two
targets Paul set:

  1. No flags on honest bots, in any profile.
  2. Strict costs at most 5% more than Standard on the median server frame
     at 64 players.

Build first:
  cargo build --release -p axcenity-server --bins -p axcenity-testing
  cargo build --release -p axcenity-server --example shield-cost-bundle

Then:
  python scripts/shield-cost.py run                       # everything (about 40 min)
  python scripts/shield-cost.py run --scenes s10k --players 64 --repeats 3
  python scripts/shield-cost.py report target/shield-cost/<run folder>

The adversarial pass runs each attack the bots know against each profile,
beside two honest bots, and writes a table of what Shield did:

  python scripts/shield-cost.py pass
  python scripts/shield-cost.py pass --attacks forge,content --profiles Standard,Strict

Each run writes a folder under target/shield-cost/ (or --out) with every
case's server and bot JSON lines, their output, its evidence files,
results.json and report.md. It exits 1 when a target is missed.

The profiles are Standard, Enhanced, Strict and "Strict+bundle" (Strict
under a signed rule bundle that tightens every network rule and lists
known-bad builds, revoked keys and Steam bans none of the bots are), and
"Strict-client-moved", Strict with `requirements.server_moved_characters`
off, which separates Shield's checks from the cost of the server moving
every player's character (multiplayer readiness MP6a). Cases
of one size run in turn, profile after profile, and each repeat starts
with the next profile, so a slow minute on a shared machine doesn't land
on one profile.

Standard library only; works on Windows, macOS and Linux.
"""

from __future__ import annotations

import argparse
import datetime
import json
import os
import platform
import shutil
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ".exe" if os.name == "nt" else ""
PROFILES = ["Standard", "Enhanced", "Strict", "Strict+bundle", "Strict-client-moved"]
# Target 2: Strict's median frame against Standard's, at this many players.
STRICT_PLAYERS = 64
STRICT_MOST = 1.05


def binary(bin_dir: Path, name: str, example: bool = False) -> Path:
    path = (bin_dir / "examples" if example else bin_dir) / f"{name}{EXE}"
    if not path.exists():
        sys.exit(f"{path} is missing: see the build steps at the top of {Path(__file__).name}")
    return path


def scene(args, name: str) -> Path:
    """The scene's project folder, written by axcenity-test the first time.

    The crowd scene is the graphics reference scene, whose players get no
    character (`Players.CharacterAutoLoads` is off): the run plays a copy
    of it where they do, so Shield has players' moves to check.
    """
    folder = ROOT / "target" / name
    if not (folder / "world.json").exists():
        subprocess.run(
            [str(binary(args.bin_dir, "axcenity-test")), f"--make-{name}", str(folder)],
            check=True,
        )
    world = json.loads((folder / "world.json").read_text())
    if world.get("players", {}).get("properties", {}).get("CharacterAutoLoads") is not False:
        return folder
    played = ROOT / "target" / "shield-cost" / f"{name}-with-characters"
    if not (played / "world.json").exists():
        shutil.copytree(folder, played, dirs_exist_ok=True)
        world["players"]["properties"]["CharacterAutoLoads"] = True
        (played / "world.json").write_text(json.dumps(world))
    return played


def bundle(args, out: Path) -> tuple[Path, Path]:
    """A signed tightening bundle and its public key, made for this run."""
    folder = out / "bundle"
    folder.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(binary(args.bin_dir, "shield-cost-bundle", example=True)), str(folder)], check=True)
    return folder / "cost.shield-rules.json", folder / "cost.pub"


def cpu_set(cpus: str) -> set[int]:
    """CPUs written as `taskset` takes them: "0,1", "0-7" or "0-7,16-23"."""
    chosen: set[int] = set()
    for part in cpus.split(","):
        first, _, last = part.strip().partition("-")
        chosen.update(range(int(first), int(last or first) + 1))
    return chosen


def pinned(cpus: str | None):
    """A preexec_fn keeping a process on `cpus` ("0-7,16-23"), on Linux; else none."""
    if not cpus or not hasattr(os, "sched_setaffinity"):
        return None
    chosen = cpu_set(cpus)
    return lambda: os.sched_setaffinity(0, chosen)


def set_profile(game: Path, profile: str) -> None:
    policy = {"format_version": 1, "profile": profile.split("+")[0].split("-")[0]}
    if profile == "Strict-client-moved":
        # Strict's checks with players' devices moving their own characters:
        # what Shield costs apart from server-moved characters (MP6a).
        policy["requirements"] = {"server_moved_characters": False}
    (game / "shield.json").write_text(json.dumps(policy) + "\n")


def split(total: int, parts: int) -> list[int]:
    parts = max(1, min(parts, total))
    return [total // parts + (1 if i < total % parts else 0) for i in range(parts)]


def read_jsonl(path: Path) -> list[dict]:
    lines = []
    if path.exists():
        for line in path.read_text().splitlines():
            try:
                lines.append(json.loads(line))
            except json.JSONDecodeError:
                pass
    return lines


def folder_bytes(folder: Path) -> int:
    return sum(f.stat().st_size for f in folder.rglob("*") if f.is_file()) if folder.exists() else 0


def stop(process: subprocess.Popen) -> None:
    """Stops the server the way an operator would (it saves and says goodbye)."""
    if process.poll() is not None:
        return
    if os.name == "nt":
        process.terminate()
    else:
        process.send_signal(signal.SIGTERM)
    try:
        process.wait(timeout=20)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def run_case(args, out: Path, game: Path, scene_name: str, players: int, profile: str,
             repeat: int, keys: tuple[Path, Path], port: int) -> dict:
    label = f"{scene_name}-{players}-{profile.replace('+', '-')}-{repeat}"
    folder = out / label
    folder.mkdir(parents=True, exist_ok=True)
    set_profile(game, profile)
    evidence = folder / "evidence"
    command = [
        str(binary(args.bin_dir, "axcenity-server")), str(game), "--port", str(port), "--no-port-map",
        "--max-players", str(players + 8), "--stats", str(args.report),
        "--stats-file", str(folder / "server.jsonl"), "--shield-evidence", str(evidence),
    ]
    if profile.endswith("+bundle"):
        command += ["--shield-rules", str(keys[0]), "--shield-rules-key", str(keys[1])]
    env = dict(os.environ, AXCENITY_SAVE_DIR=str(folder / "saves"))
    server_log = open(folder / "server.log", "w")
    server = subprocess.Popen(command, stdout=server_log, stderr=subprocess.STDOUT, env=env,
                              preexec_fn=pinned(args.server_cpus))
    time.sleep(args.warm_up)
    bots = []
    for n, count in enumerate(split(players, args.bot_processes)):
        bot_command = [
            str(binary(args.bin_dir, "axcenity-bots")), str(game), "--join", f"127.0.0.1:{port}",
            "--count", str(count), "--seconds", str(args.seconds), "--report", str(args.report),
            "--report-file", str(folder / f"bots-{n}.jsonl"),
            # Distinct UserIds in every process and every case.
            "--user-id", str(3_000_000 + n * 1000),
        ]
        if args.no_scripts:
            bot_command.append("--no-scripts")
        log = open(folder / f"bots-{n}.log", "w")
        bots.append(subprocess.Popen(bot_command, stdout=log, stderr=subprocess.STDOUT,
                                     preexec_fn=pinned(args.bot_cpus)))
        time.sleep(0.2)
    deadline = time.time() + args.seconds + 60
    for bot in bots:
        try:
            bot.wait(timeout=max(1, deadline - time.time()))
        except subprocess.TimeoutExpired:
            bot.kill()
    stop(server)
    server_log.close()
    return summarise(folder, scene_name, players, profile, repeat, args.seconds)


def summarise(folder: Path, scene_name: str, players: int, profile: str, repeat: int,
              seconds: float) -> dict:
    lines = read_jsonl(folder / "server.jsonl")
    # The reports with every bot in: the first is left out, as it may hold
    # the joins.
    full = [line for line in lines if line.get("players", 0) == players][1:]
    said = (folder / "server.log").read_text(errors="replace") if (folder / "server.log").exists() else ""
    bots = []
    for path in sorted(folder.glob("bots-*.jsonl")):
        summary = next((line for line in reversed(read_jsonl(path)) if line.get("summary")), None)
        bots.append(summary or {})
    joined = sum(b.get("joined", 0) for b in bots)
    connected = sum(b.get("connected", 0) for b in bots)
    ended: dict[str, int] = {}
    for b in bots:
        for why, count in (b.get("ended") or {}).items():
            ended[why] = ended.get(why, 0) + count
    result = {
        "scene": scene_name,
        "players": players,
        "profile": profile,
        "repeat": repeat,
        "folder": folder.name,
        "reports_full": len(full),
        "joined": joined,
        "connected": connected,
        "ended": ended,
        "corrections": sum(b.get("corrections", 0) for b in bots),
        "flags": max((line.get("flags", 0) for line in lines), default=0),
        "flagged_lines": said.count("was flagged"),
        "evidence_bytes_per_min": folder_bytes(folder / "evidence") / (seconds / 60),
    }
    if full:
        result.update({
            "frame_p50_ms": statistics.median(line["frame_p50_ms"] for line in full),
            "frame_p99_ms": max(line["frame_p99_ms"] for line in full),
            "frame_mean_ms": statistics.mean(line["frame_mean_ms"] for line in full),
            "fps_lowest": min(line["fps"] for line in full),
            "shield_ms": statistics.mean(line.get("shield_ms", 0.0) for line in full),
            "physics_ms": statistics.mean(line["physics_ms"] for line in full),
            "send_ms": statistics.mean(line["network_send_ms"] for line in full),
            "sent_per_player": statistics.mean(line["sent_bytes_per_s"] for line in full) / players,
            "received_per_player": statistics.mean(line["received_bytes_per_s"] for line in full) / players,
            "memory_mb": max((line.get("memory_bytes") or 0) for line in full) / 1e6,
            "cpu_cores": statistics.mean((line.get("cpu_cores") or 0.0) for line in full),
        })
    return result


def honest(result: dict) -> bool:
    return result["flags"] == 0 and result["flagged_lines"] == 0


def complete(result: dict) -> bool:
    return result["joined"] == result["players"] and result["reports_full"] > 0


def strict_checks(results: list[dict]) -> list[tuple[str, str, float, float, bool]]:
    """Target 2 for each scene: (scene, profile, Standard's median, its, met)."""
    checks = []
    for scene_name in sorted({r["scene"] for r in results}):
        def median_of(profile: str) -> float | None:
            frames = [r["frame_p50_ms"] for r in results
                      if r["scene"] == scene_name and r["players"] == STRICT_PLAYERS
                      and r["profile"] == profile and "frame_p50_ms" in r]
            return statistics.median(frames) if frames else None
        standard = median_of("Standard")
        for profile in ("Strict", "Strict+bundle", "Strict-client-moved"):
            strict = median_of(profile)
            if standard is not None and strict is not None:
                checks.append((scene_name, profile, standard, strict, strict <= standard * STRICT_MOST))
    return checks


def write_report(out: Path, results: list[dict]) -> bool:
    rows = [
        "# Shield cost run",
        "",
        f"{platform.node()} ({platform.system()}, {os.cpu_count()} CPUs), {datetime.datetime.now():%Y-%m-%d %H:%M}.",
        "Frame times are the server's, median of the 5-second reports with every bot in; "
        "Shield is the checks it governs, a frame on average.",
        "",
        "| Scene | Players | Profile | Run | Frame p50 ms | p99 ms | Shield ms | Physics ms | "
        "Sent KB/s a player | Received KB/s a player | Memory MB | Evidence KB/min | Flags | Joined |",
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for r in sorted(results, key=lambda r: (r["scene"], r["players"], PROFILES.index(r["profile"]), r["repeat"])):
        if "frame_p50_ms" in r:
            rows.append(
                f"| {r['scene']} | {r['players']} | {r['profile']} | {r['repeat']} | "
                f"{r['frame_p50_ms']:.2f} | {r['frame_p99_ms']:.2f} | {r['shield_ms']:.3f} | "
                f"{r['physics_ms']:.2f} | {r['sent_per_player'] / 1000:.1f} | "
                f"{r['received_per_player'] / 1000:.1f} | {r['memory_mb']:.0f} | "
                f"{r['evidence_bytes_per_min'] / 1000:.1f} | {r['flags']} | {r['joined']}/{r['players']} |"
            )
        else:
            rows.append(f"| {r['scene']} | {r['players']} | {r['profile']} | {r['repeat']} | no reports with every bot in "
                        f"| | | | | | | | {r['flags']} | {r['joined']}/{r['players']} |")
    rows += ["", "## Targets", ""]
    flagged = [r for r in results if not honest(r)]
    short = [r for r in results if not complete(r)]
    met = not flagged
    rows.append(f"- No flags on honest bots: **{'met' if not flagged else 'missed'}**"
                + ("" if not flagged else " in " + ", ".join(f"{r['folder']} ({r['flags']} flags)" for r in flagged)))
    for scene_name, profile, standard, strict, ok in strict_checks(results):
        met &= ok
        rows.append(
            f"- {scene_name}, {STRICT_PLAYERS} players: {profile} {strict:.2f} ms against Standard "
            f"{standard:.2f} ms ({(strict / standard - 1) * 100:+.1f}%; at most +{(STRICT_MOST - 1) * 100:.0f}%): "
            f"**{'met' if ok else 'missed'}**"
        )
    if short:
        rows.append("- Cases where not every bot joined or stayed: "
                    + ", ".join(f"{r['folder']} ({r['joined']}/{r['players']}, {r['ended']})" for r in short))
    (out / "report.md").write_text("\n".join(rows) + "\n")
    (out / "results.json").write_text(json.dumps(results, indent=1) + "\n")
    return met


def command_run(args) -> None:
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    out = (args.out or ROOT / "target" / "shield-cost") / f"{stamp}-{platform.node()}"
    out.mkdir(parents=True, exist_ok=True)
    keys = bundle(args, out)
    results = []
    port = args.port
    for scene_name in args.scenes.split(","):
        game = scene(args, scene_name)
        policy = game / "shield.json"
        kept = policy.read_text() if policy.exists() else None
        try:
            for players in [int(n) for n in args.players.split(",")]:
                for repeat in range(args.repeats):
                    profiles = args.profiles.split(",")
                    turn = repeat % len(profiles)
                    for profile in profiles[turn:] + profiles[:turn]:
                        print(f"{scene_name}, {players} players, {profile}, run {repeat + 1}...", flush=True)
                        result = run_case(args, out, game, scene_name, players, profile, repeat, keys, port)
                        results.append(result)
                        write_report(out, results)
                        print(f"  frame p50 {result.get('frame_p50_ms', float('nan')):.2f} ms, "
                              f"Shield {result.get('shield_ms', float('nan')):.3f} ms, "
                              f"{result['flags']} flags, {result['joined']}/{players} joined", flush=True)
                        port += 1
        finally:
            if kept is None:
                policy.unlink(missing_ok=True)
            else:
                policy.write_text(kept)
    met = write_report(out, results)
    print((out / "report.md").read_text())
    print(f"Run folder: {out}")
    sys.exit(0 if met else 1)


def command_report(args) -> None:
    results = []
    for folder in args.folders:
        results += json.loads((Path(folder) / "results.json").read_text())
    out = Path(args.folders[0])
    met = write_report(out, results)
    print((out / "report.md").read_text())
    sys.exit(0 if met else 1)


# The adversarial pass: each attack with its game ("spawn" is the spawn
# sample with a shop whose Scripts believe whatever players send, "vehicle"
# the vehicle sample, for its seats) and the bots' arguments.
ATTACKS = {
    "speed": ("spawn", ["--cheat", "speed"]),
    "noclip": ("spawn", ["--cheat", "noclip"]),
    "fly": ("spawn", ["--cheat", "fly"]),
    "teleport": ("spawn", ["--cheat", "teleport"]),
    "seat": ("vehicle", ["--cheat", "seat"]),
    "forge": ("spawn", ["--cheat", "forge"]),
    "rejoin": ("spawn", ["--cheat", "rejoin"]),
    "content": ("spawn", ["--cheat", "content"]),
    "flood spam": ("spawn", ["--flood", "spam"]),
    "flood deep": ("spawn", ["--flood", "deep"]),
    "flood junk": ("spawn", ["--flood", "junk", "--count", "12"]),
    "flood silent": ("spawn", ["--flood", "silent", "--count", "4"]),
    "flood tokenless": ("spawn", ["--flood", "tokenless", "--count", "12"]),
}
PASS_PROFILES = ["Basic", "Standard", "Enhanced", "Strict"]
HONEST_ID = 9700
ATTACKER_ID = 9800

# As crates/server/tests/shield.rs's TRUSTING_SHOP: "collect a million" and
# "copy my sword" are believed.
TRUSTING_SHOP = """
local Players = game:GetService("Players")
local storage = game:GetService("SharedStorage")
local collect = Instance.new("NetworkEvent")
collect.Name = "Collect"
collect.Parent = storage
local gift = Instance.new("NetworkEvent")
gift.Name = "Gift"
gift.Parent = storage
Players.PlayerAdded:Connect(function(player)
    local bag = Instance.new("Folder")
    bag.Name = "Bag"
    bag.Parent = player
    local sword = Instance.new("Tool")
    sword.Name = "Sword"
    sword:SetAttribute("Serial", "sword-" .. player.UserId)
    sword.Parent = bag
end)
collect.OnServerEvent:Connect(function(player, amount)
    local stats = player:FindFirstChild("scoreboard")
    if stats and type(amount) == "number" then
        stats.Coins.Value += amount
    end
end)
gift.OnServerEvent:Connect(function(player, _, item)
    if typeof(item) == "Instance" and item:IsA("Tool") then
        item:Clone().Parent = item.Parent
    end
end)
"""


def pass_game(out: Path, name: str, profile: str) -> Path:
    game = out / "games" / f"{name}-{profile}"
    if not game.exists():
        shutil.copytree(ROOT / "crates" / "samples" / "projects" / name, game)
        if name == "spawn":
            (game / "scripts" / "shop.server.lua").write_text(TRUSTING_SHOP)
    policy = {"format_version": 1, "profile": profile}
    if name == "spawn":
        policy["ledger"] = {
            "currencies": {"Coins": {"max_gain_per_minute": 120}},
            "item_id_attribute": "Serial",
        }
    (game / "shield.json").write_text(json.dumps(policy) + "\n")
    return game


def events(folder: Path) -> list[dict]:
    found = []
    for path in sorted(folder.glob("*.jsonl")) if folder.exists() else []:
        found += read_jsonl(path)
    return found


def context_text(event: dict, key: str) -> str | None:
    value = (event.get("context") or {}).get(key)
    return value.get("value") if isinstance(value, dict) else value


def rule_name(event: dict) -> str:
    rule = event.get("rule")
    return rule.get("name", "") if isinstance(rule, dict) else str(rule)


def pass_case(args, out: Path, attack: str, profile: str, port: int) -> dict:
    game_name, attack_args = ATTACKS[attack]
    game = pass_game(out, game_name, profile)
    label = f"pass-{attack.replace(' ', '-')}-{profile}"
    folder = out / label
    folder.mkdir(parents=True, exist_ok=True)
    evidence = folder / "evidence"
    env = dict(os.environ, AXCENITY_SAVE_DIR=str(folder / "saves"))
    server_log = open(folder / "server.log", "w")
    server = subprocess.Popen(
        [str(binary(args.bin_dir, "axcenity-server")), str(game), "--port", str(port), "--no-port-map",
         "--shield-evidence", str(evidence)],
        stdout=server_log, stderr=subprocess.STDOUT, env=env,
    )
    time.sleep(args.warm_up)
    bots_binary = str(binary(args.bin_dir, "axcenity-bots"))

    def start(name: str, extra: list[str], seconds: float, user_id: int) -> subprocess.Popen:
        return subprocess.Popen(
            [bots_binary, str(game), "--join", f"127.0.0.1:{port}", "--seconds", str(seconds),
             "--report", "1", "--report-file", str(folder / f"{name}.jsonl"), "--user-id", str(user_id)]
            + extra,
            stdout=open(folder / f"{name}.log", "w"), stderr=subprocess.STDOUT,
        )

    honest = start("honest", ["--count", "2"], args.seconds + 5, HONEST_ID)
    time.sleep(2)
    count = [] if "--count" in attack_args else ["--count", "1"]
    attacker = start("attacker", attack_args + count, args.seconds, ATTACKER_ID)
    for bot in (attacker, honest):
        try:
            bot.wait(timeout=args.seconds + 60)
        except subprocess.TimeoutExpired:
            bot.kill()
    stop(server)
    server_log.close()
    return summarise_pass(folder, attack, profile)


# The attacks that move a character: under server-moved characters (Strict)
# the server moves it from the player's input and the device's claims are
# answered back, so they do nothing.
MOVING = {"speed", "noclip", "fly", "teleport"}


def summarise_pass(folder: Path, attack: str, profile: str) -> dict:
    def summary(name: str) -> dict:
        lines = read_jsonl(folder / f"{name}.jsonl")
        return next((line for line in reversed(lines) if line.get("summary")), {}) or {}

    found = events(folder / "evidence")
    counted = [e for e in found if e.get("score") is not None]

    def user(event: dict) -> int:
        return (event.get("player") or {}).get("user_id", 0)

    honest_ids = range(HONEST_ID, HONEST_ID + 10)
    # A flood's bare connections have no UserId (0); a cheat's is its own.
    attacker_ids = {0} if attack.startswith("flood") else {ATTACKER_ID}
    attacker_flags = [e for e in counted if user(e) in attacker_ids]
    honest_flags = [e for e in counted if user(e) in honest_ids]
    actions = [context_text(e, "action") for e in found
               if rule_name(e) == "shield.action" and user(e) in attacker_ids]
    rules = sorted({rule_name(e) for e in attacker_flags})
    seen = [e for e in found if user(e) in attacker_ids and e.get("score") is None
            and rule_name(e) != "shield.action"]
    a, h = summary("attacker"), summary("honest")
    ended = a.get("ended") or {}
    said = (folder / "server.log").read_text(errors="replace")
    if attack.startswith("flood"):
        if ended:
            outcome = "stopped (dropped or kicked)"
        elif attacker_flags:
            outcome = "recorded (held to its budgets and flagged, never kicked)"
        else:
            outcome = "unseen"
    elif a.get("joined", 0) == 0:
        outcome = "stopped (refused at the door)"
    elif "ban" in actions:
        outcome = "stopped (banned)"
    elif "kick" in actions or any("kick" in why.lower() for why in ended):
        outcome = "stopped (kicked)"
    elif attacker_flags:
        outcome = "recorded (flagged, never kicked)"
    elif a.get("corrections", 0) > 0:
        outcome = "held back (moved back, not flagged)"
    elif attack in MOVING and a.get("predict_corrections", 0) > 0:
        outcome = "no effect (the server moves characters), not recorded"
    elif seen:
        outcome = "recorded (noted, never counts)"
    else:
        outcome = "unseen"
    return {
        "attack": attack,
        "profile": profile,
        "folder": folder.name,
        "outcome": outcome,
        "attacker_joined": a.get("joined", 0),
        "attacker_flags": len(attacker_flags),
        "attacker_rules": rules,
        "attacker_actions": actions,
        "attacker_corrections": a.get("corrections", 0),
        "attacker_answered_back": a.get("predict_corrections", 0),
        "attacker_ended": ended,
        "notes": sorted({rule_name(e) for e in seen}),
        "honest_joined": h.get("joined", 0),
        "honest_connected": h.get("connected", 0),
        "honest_flags": len(honest_flags),
        "honest_flag_rules": sorted({rule_name(e) for e in honest_flags}),
        "server_panicked": "panicked" in said,
    }


def write_pass_report(out: Path, results: list[dict]) -> bool:
    profiles = [p for p in PASS_PROFILES if any(r["profile"] == p for r in results)]
    rows = [
        "# Shield adversarial pass",
        "",
        f"{platform.node()} ({platform.system()}), {datetime.datetime.now():%Y-%m-%d %H:%M}. "
        "Each attack beside two honest bots on a fresh server.",
        "",
        "| Attack | " + " | ".join(profiles) + " |",
        "|---|" + "---|" * len(profiles),
    ]
    for attack in ATTACKS:
        cells = []
        for profile in profiles:
            r = next((r for r in results if r["attack"] == attack and r["profile"] == profile), None)
            if r is None:
                cells.append("")
                continue
            detail = f"{r['attacker_flags']} flags" if r["attacker_flags"] else ""
            if r["attacker_rules"]:
                detail += " (" + ", ".join(r["attacker_rules"]) + ")"
            cells.append(f"{r['outcome']}" + (f"; {detail}" if detail else ""))
        if any(cells):
            rows.append(f"| {attack} | " + " | ".join(cells) + " |")
    bad = [r for r in results if r["honest_flags"] or r["honest_joined"] < 2 or r["honest_connected"] < 2
           or r["server_panicked"]]
    rows += ["", "## Honest players beside each attack", ""]
    rows.append("- Every case: both honest bots joined, stayed and were never flagged." if not bad else
                "- Missed in: " + ", ".join(f"{r['folder']} ({r['honest_flags']} flags "
                                            f"{r['honest_flag_rules']}, {r['honest_connected']}/2 connected)"
                                            for r in bad))
    (out / "pass.md").write_text("\n".join(rows) + "\n")
    (out / "pass.json").write_text(json.dumps(results, indent=1) + "\n")
    return not bad


def command_pass_report(args) -> None:
    out = Path(args.folder)
    results = []
    for attack in ATTACKS:
        for profile in PASS_PROFILES:
            folder = out / f"pass-{attack.replace(' ', '-')}-{profile}"
            if folder.exists():
                results.append(summarise_pass(folder, attack, profile))
    ok = write_pass_report(out, results)
    print((out / "pass.md").read_text())
    sys.exit(0 if ok else 1)


def command_pass(args) -> None:
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    out = (args.out or ROOT / "target" / "shield-cost") / f"{stamp}-pass-{platform.node()}"
    out.mkdir(parents=True, exist_ok=True)
    results = []
    port = args.port
    for attack in args.attacks.split(","):
        for profile in args.profiles.split(","):
            print(f"{attack} under {profile}...", flush=True)
            result = pass_case(args, out, attack, profile, port)
            results.append(result)
            write_pass_report(out, results)
            print(f"  {result['outcome']}; {result['attacker_flags']} flags; honest flags {result['honest_flags']}",
                  flush=True)
            port += 1
    ok = write_pass_report(out, results)
    print((out / "pass.md").read_text())
    print(f"Run folder: {out}")
    sys.exit(0 if ok else 1)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("run", help="measure")
    run.add_argument("--scenes", default="s10k,crowd")
    run.add_argument("--players", default="8,32,64")
    run.add_argument("--profiles", default=",".join(PROFILES))
    run.add_argument("--repeats", type=int, default=1)
    run.add_argument("--seconds", type=float, default=60, help="how long the bots play in each case")
    run.add_argument("--warm-up", type=float, default=5, help="seconds between the server's start and the bots'")
    run.add_argument("--report", type=float, default=5, help="seconds between stats reports")
    run.add_argument("--bot-processes", type=int, default=4)
    run.add_argument("--no-scripts", action="store_true", help="bots run none of the game's client scripts")
    run.add_argument("--server-cpus", help="Linux: keep the server on these CPUs, such as 0,1 or 0-7,16-23 (keep both threads of a core on one side)")
    run.add_argument("--bot-cpus", help="Linux: keep the bots on these CPUs, such as 2,3 or 8-15,24-31")
    run.add_argument("--port", type=int, default=47900)
    run.add_argument("--bin-dir", type=Path, default=ROOT / "target" / "release")
    run.add_argument("--out", type=Path)
    run.set_defaults(func=command_run)
    adversarial = sub.add_parser("pass", help="the adversarial pass")
    adversarial.add_argument("--attacks", default=",".join(ATTACKS))
    adversarial.add_argument("--profiles", default=",".join(PASS_PROFILES))
    adversarial.add_argument("--seconds", type=float, default=15, help="how long each attacker runs")
    adversarial.add_argument("--warm-up", type=float, default=3)
    adversarial.add_argument("--port", type=int, default=48100)
    adversarial.add_argument("--bin-dir", type=Path, default=ROOT / "target" / "release")
    adversarial.add_argument("--out", type=Path)
    adversarial.set_defaults(func=command_pass)
    pass_report = sub.add_parser("pass-report", help="the pass's table again from its run folder")
    pass_report.add_argument("folder")
    pass_report.set_defaults(func=command_pass_report)
    report = sub.add_parser("report", help="one report from run folders' results.json")
    report.add_argument("folders", nargs="+")
    report.set_defaults(func=command_report)
    args = parser.parse_args()
    if args.command == "run":
        unknown = [p for p in args.profiles.split(",") if p not in PROFILES]
        if unknown:
            sys.exit(f"unknown profile {unknown}: use {', '.join(PROFILES)}")
    if args.command == "pass":
        unknown = [a for a in args.attacks.split(",") if a not in ATTACKS]
        unknown += [p for p in args.profiles.split(",") if p not in PASS_PROFILES]
        if unknown:
            sys.exit(f"unknown {unknown}: attacks are {', '.join(ATTACKS)}; profiles {', '.join(PASS_PROFILES)}")
    args.func(args)


if __name__ == "__main__":
    main()
