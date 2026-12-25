#!/usr/bin/env python3
"""The panel gallery: a page of numbered pictures of every editor settings
panel, to review them without clicking through the editor
(docs/editor/panel-gallery.md).

It draws the pictures with the editor's ignored `panel_gallery_*` tests
(and the ribbon test), crops them, and writes `index.html` with an `img/`
folder to the gallery folder. Each picture keeps its number from one run to
the next; one that looks different from the last run is marked Changed,
with the old picture kept as Before.

Usage (from the repository root):
  python3 scripts/panel-gallery/panel-gallery.py
      Draw everything and update the gallery (default folder:
      ~/Documents/Axcenity Panel Gallery).
  python3 scripts/panel-gallery/panel-gallery.py --update
      The timer's run: fetch origin/main into this checkout, and draw only
      if the editor's files changed since the gallery was last drawn and
      the computer isn't busy (load under half the cores, 16 GB of memory
      free, no other build, editor or engine test running). Use it in a checkout kept for the gallery.
  python3 scripts/panel-gallery/panel-gallery.py --install-timer
      Make a git worktree for the gallery next to this checkout and a
      systemd user timer that runs --update in it every hour (Linux).
  --out <folder>       where the gallery goes
  --pictures <folder>  build the page from pictures already drawn there
  --force              with --update, draw even if nothing changed
  --timer-off          with --install-timer, install the timer switched off
  --jobs <n>           cargo build jobs (default 2, so the build leaves
                       room for other work on the computer)

Needs Pillow (`pip install pillow`, or `dnf install python3-pillow`).
"""

import argparse
import datetime
import hashlib
import html
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
DEFAULT_OUT = Path.home() / "Documents" / "Axcenity Panel Gallery"
# A change under any of these redraws the gallery.
WATCHED = ["crates", "assets/locales", "scripts/panel-gallery"]
JOBS = 2  # cargo build jobs; --jobs changes it
TESTS = [
    "app::panel_gallery::panel_gallery_properties",
    "app::panel_gallery::panel_gallery_panes",
    "app::panel_gallery::panel_gallery_studios",
    "app::panel_gallery::panel_gallery_settings",
    "app::panel_gallery::panel_gallery_menus",
]
RIBBON_TEST = "app::palette_tests::the_ribbon_keeps_one_height_across_tabs"
# (letter, the tests' kind, title, what the section shows)
AREAS = [
    ("P", "prop", "Properties", "The Properties panel for every object, with every section and Advanced fold opened. Rows that wait for another setting (shown only once it is on) are left out."),
    ("D", "pane", "Panels", "Each dock panel 400 points wide, the Terrain panel once per tool, and the building panels in their sample projects."),
    ("S", "studio", "Studios", "The Sketch panel with a sketch selected, and each page of the Character Studio workspace (its 3D view is left empty)."),
    ("W", "settings", "Settings window", "Every page of Settings, drawn tall enough to show the whole page."),
    ("M", "menu", "Menu bar", "The menu bar's menus, opened."),
    ("R", "ribbon", "Ribbon", "Each ribbon tab, 1920 points wide."),
]
RIBBON_ORDER = ["Create", "Build", "World", "Animate"]


def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd), flush=True)
    return subprocess.run(cmd, check=True, **kw)


def git(*args, cwd=ROOT):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


# Drawing --------------------------------------------------------------------

def test_binary():
    """Builds the editor's test binary and returns its path."""
    out = subprocess.run(
        ["cargo", "test", "-p", "axcenity-editor", "--no-run", "-j", str(JOBS),
         "--message-format=json-render-diagnostics"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True,
    ).stdout
    for line in out.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        target = msg.get("target", {})
        if (msg.get("reason") == "compiler-artifact" and msg.get("executable")
                and msg.get("profile", {}).get("test") and target.get("name") == "axcenity-editor"
                and "bin" in target.get("kind", [])):
            return msg["executable"]
    sys.exit("couldn't find the editor's test binary in cargo's output")


def draw(pictures):
    binary = test_binary()
    env = dict(os.environ, AXCENITY_GALLERY=str(pictures), RUST_MIN_STACK="67108864")
    env.pop("AXCENITY_GALLERY_ONLY", None)
    for test in TESTS:
        # One at a time: each draws hundreds of frames.
        run([binary, test, "--exact", "--ignored", "--test-threads", "1"], env=env, cwd=ROOT / "crates/editor")
    ribbon = pictures / "ribbon"
    ribbon.mkdir(exist_ok=True)
    run([binary, RIBBON_TEST, "--exact", "--test-threads", "1"],
        env=dict(env, AXCENITY_SNAPSHOTS=str(ribbon)), cwd=ROOT / "crates/editor")


# The page ----------------------------------------------------------------------

def crop(image, bottom, ppp, area):
    from PIL import Image, ImageChops
    image = image.convert("RGB")
    if area == "R":
        return image
    if area == "M":
        # Menus open from the top left; the rest is the editor behind them.
        return image.crop((0, 0, min(image.width, int(560 * ppp)), image.height))
    background = Image.new("RGB", image.size, image.getpixel((image.width - 1, image.height - 1)))
    box = ImageChops.difference(image, background).getbbox() or (0, 0, image.width, image.height)
    pad = int(8 * ppp)
    low = min(box[3] + pad, image.height)
    if bottom:
        low = min(low, int((bottom + 14) * ppp))
    if area in ("W", "S") and box:
        return image.crop((max(box[0] - pad, 0), max(box[1] - pad, 0), min(box[2] + pad, image.width), low))
    return image.crop((0, 0, image.width, low))


def status_of(rules, area, group, name):
    cls = name.rsplit("(", 1)[-1].rstrip(")") if "(" in name else name
    for rule in rules:
        if ("area" in rule and rule["area"] != area or "group" in rule and rule["group"] != group
                or "name" in rule and rule["name"] != name or "class" in rule and rule["class"] != cls
                or "prefix" in rule and not name.startswith(rule["prefix"])):
            continue
        return rule["status"]
    return "none"


def pictures_drawn(pictures):
    """(area, group, name, png path, bottom, ppp) for each picture, in order."""
    found = []
    for letter, kind, _, _ in AREAS:
        if letter == "R":
            files = sorted((pictures / "ribbon").glob("ribbon-*.png"))
            files.sort(key=lambda p: RIBBON_ORDER.index(p.stem[7:]) if p.stem[7:] in RIBBON_ORDER else 99)
            found += [("R", "Ribbon tabs", f"{p.stem[7:]} tab", p, 0, 1.0) for p in files]
            continue
        listing = pictures / f"{kind}.json"
        if listing.exists():
            for row in json.loads(listing.read_text()):
                found.append((letter, row["group"], row["name"], pictures / row["file"], row["bottom"], row["ppp"]))
    return found


def build(pictures, out, commit):
    try:
        from PIL import Image
    except ImportError:
        sys.exit("the gallery needs Pillow: pip install pillow (or dnf install python3-pillow)")
    today = datetime.date.today().isoformat()
    (out / "img" / "before").mkdir(parents=True, exist_ok=True)
    state_file = out / "state.json"
    state = json.loads(state_file.read_text()) if state_file.exists() else {}
    known = state.get("pictures", {})
    numbers = state.get("next", {})
    statuses = json.loads((HERE / "status.json").read_text())
    first_run = not known

    # In the page's order (by area, then group, the objects with only a
    # name last), so a first run numbers them as they're shown.
    drawn = pictures_drawn(pictures)
    groups = {}
    for area, group, *_ in drawn:
        groups.setdefault((area, group), len(groups))
    letters = [a for a, *_ in AREAS]
    drawn = sorted(enumerate(drawn), key=lambda e: (
        letters.index(e[1][0]), e[1][0] == "P" and e[1][4] <= 400, groups[(e[1][0], e[1][1])], e[0]))

    items, seen = [], set()
    for _, (area, group, name, png, bottom, ppp) in drawn:
        key = f"{area}|{group}|{name}"
        if key in seen:
            continue
        seen.add(key)
        image = crop(Image.open(png), bottom, ppp, area)
        digest = hashlib.sha1(image.tobytes()).hexdigest()
        old = known.get(key)
        if old is None:
            numbers[area] = numbers.get(area, 0) + 1
            old = {"id": f"{area}-{numbers[area]}", "hash": None, "changed": None, "added": today}
        ident = old["id"]
        file = out / "img" / f"{ident}.webp"
        changed = old["changed"]
        before = (out / "img" / "before" / f"{ident}.webp").exists()
        if old["hash"] != digest:
            if old["hash"] is not None and file.exists():
                shutil.move(file, out / "img" / "before" / f"{ident}.webp")
                changed, before = today, True
            image.save(file, "WEBP", quality=86, method=4)
        known[key] = {"id": ident, "hash": digest, "changed": changed, "added": old.get("added", today)}
        scale = 1 if ppp <= 1 else ppp
        items.append({
            "id": ident, "key": key, "area": area, "group": group, "name": name,
            "img": f"img/{ident}.webp", "before": f"img/before/{ident}.webp" if before else None,
            "w": int(image.width / scale), "h": int(image.height / scale),
            "status": status_of(statuses["rules"], area, group, name),
            "basic": area == "P" and bottom <= 400,
            "changed": changed, "new": not first_run and old.get("added") == today and old["hash"] is None,
        })
    gone = sorted(k for k in known if k not in seen)
    for key in gone:
        known.pop(key)
    state = {"pictures": known, "next": numbers, "commit": commit, "drawn": today}
    state_file.write_text(json.dumps(state, indent=1, sort_keys=True))

    areas = [{"key": a, "title": t, "about": d} for a, _, t, d in AREAS]
    page = (HERE / "page.html").read_text()
    for name, value in {
        "__DATA__": json.dumps(items).replace("</", "<\\/"),
        "__AREAS__": json.dumps(areas),
        "__STATUSES__": json.dumps(statuses["statuses"]),
        "__GONE__": json.dumps([k.split("|")[-1] for k in gone]),
        "__COMMIT__": html.escape(commit),
        "__DATE__": html.escape(today),
        "__COUNT__": str(len(items)),
    }.items():
        page = page.replace(name, value)
    (out / "index.html").write_text(page)
    changed_now = sum(1 for it in items if it["changed"] == today)
    print(f"{len(items)} pictures, {changed_now} changed today: {out / 'index.html'}")


# Keeping it up to date ---------------------------------------------------------

def watched_tree(ref):
    """One hash for everything under WATCHED at `ref`."""
    hashes = []
    for path in WATCHED:
        found = subprocess.run(["git", "rev-parse", f"{ref}:{path}"], cwd=ROOT, capture_output=True, text=True)
        hashes.append(found.stdout.strip() if found.returncode == 0 else "-")
    return " ".join(hashes)


BUILDS = {"cargo", "rustc", "cargo-nextest", "cc1", "cc1plus", "ld", "mold", "lld"}
FREE_MEMORY_NEEDED = 16 * 1024**3


def free_memory():
    """MemAvailable from /proc/meminfo in bytes, or None off Linux."""
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) * 1024
    except OSError:
        pass
    return None


def busy():
    """Why the computer is too busy to draw now, or None. The timer skips
    its run rather than slow down a build, a test run or the editor."""
    load = os.getloadavg()[0]
    if load > (os.cpu_count() or 4) * 0.5:
        return f"the load average is {load:.1f}"
    free = free_memory()
    if free is not None and free < FREE_MEMORY_NEEDED:
        return f"only {free / 1024**3:.1f} GB of memory is free (it needs 16)"
    mine = {os.getpid(), os.getppid()}
    for proc in Path("/proc").glob("[0-9]*"):
        if int(proc.name) in mine:
            continue
        try:
            name = (proc / "comm").read_text().strip()
        except OSError:
            continue
        if name in BUILDS:
            return f"another build is running ({name})"
        # The editor (axcenity-editor), the player, or an engine test binary
        # (axcenity_editor-<hash>, ...).
        if name.startswith("axcenity"):
            return f"the editor or an engine test is running ({name})"
    return None


def update(out, force):
    git("fetch", "origin", "main")
    state_file = out / "state.json"
    last = json.loads(state_file.read_text()).get("watched") if state_file.exists() else None
    now = watched_tree("FETCH_HEAD")
    if now == last and not force:
        print("no editor changes since the gallery was drawn")
        return
    reason = busy()
    if reason and not force:
        print(f"skipped: {reason}; trying again next hour")
        return
    if git("status", "--porcelain"):
        sys.exit("this checkout has changes of its own; --update only runs in the gallery's own worktree")
    git("checkout", "--detach", "FETCH_HEAD")
    # The script may have changed with main: run main's copy from here on.
    run([sys.executable, str(ROOT / "scripts/panel-gallery/panel-gallery.py"), "--out", str(out), "--jobs", str(JOBS)])


def install_timer(out, start):
    if not sys.platform.startswith("linux"):
        sys.exit("--install-timer makes a systemd user timer, so it's Linux only; run the script by hand elsewhere")
    common = Path(git("rev-parse", "--path-format=absolute", "--git-common-dir"))
    main_checkout = common.parent
    worktree = main_checkout.with_name(main_checkout.name + "-panel-gallery")
    if not worktree.exists():
        git("fetch", "origin", "main")
        git("worktree", "add", "--detach", str(worktree), "FETCH_HEAD")
    units = Path.home() / ".config" / "systemd" / "user"
    units.mkdir(parents=True, exist_ok=True)
    script = worktree / "scripts/panel-gallery/panel-gallery.py"
    (units / "axcenity-panel-gallery.service").write_text(f"""[Unit]
Description=Redraw the Axcenity panel gallery when the editor's panels change

[Service]
Type=oneshot
WorkingDirectory={worktree}
Nice=19
IOSchedulingClass=idle
CPUWeight=10
MemoryMax=10G
ExecStart=/usr/bin/env python3 "{script}" --update --out "{out}"
""")
    (units / "axcenity-panel-gallery.timer").write_text("""[Unit]
Description=Check the Axcenity panel gallery every hour

[Timer]
OnCalendar=hourly
Persistent=true
RandomizedDelaySec=300

[Install]
WantedBy=timers.target
""")
    run(["systemctl", "--user", "daemon-reload"])
    if start:
        run(["systemctl", "--user", "enable", "--now", "axcenity-panel-gallery.timer"])
    else:
        print("timer installed but off; start it with: "
              "systemctl --user enable --now axcenity-panel-gallery.timer")
    print(f"gallery worktree: {worktree}\ngallery: {out / 'index.html'}\n"
          "log: journalctl --user -u axcenity-panel-gallery")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--pictures", type=Path)
    parser.add_argument("--update", action="store_true")
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--install-timer", action="store_true")
    parser.add_argument("--timer-off", action="store_true")
    args = parser.parse_args()
    global JOBS
    JOBS = max(1, args.jobs)
    out = args.out.expanduser()
    if args.install_timer:
        install_timer(out, start=not args.timer_off)
        return
    if args.update:
        update(out, args.force)
        return
    commit = git("rev-parse", "--short", "HEAD")
    if args.pictures:
        build(args.pictures, out, commit)
    else:
        # Drawn next to the gallery, not in /tmp (often a small RAM disk).
        out.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix=".drawing-", dir=out) as folder:
            draw(Path(folder))
            build(Path(folder), out, commit)
    # What was drawn, so --update knows when there's something new.
    state_file = out / "state.json"
    state = json.loads(state_file.read_text())
    state["watched"] = watched_tree("HEAD")
    state_file.write_text(json.dumps(state, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
