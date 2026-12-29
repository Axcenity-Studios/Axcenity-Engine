#!/usr/bin/env python3
"""Lists the built-in tree recipes older editors wrote into projects
(`assets/trees/shipped-recipes.txt`: one `stem hash` a line, the hash
FNV-1a 64 of the `.axtree` file's bytes as hex).

The editor writes a species' recipe into a project's `assets/trees/` the
first time a tree of it is planted or scattered. A recipe that matches one
of these came from an older editor and nobody has changed it, so the editor
writes the current species over it and grows it again; any other recipe is
the user's own and is kept.

The editor's test `every_built_in_tree_recipe_is_listed_as_shipped` fails,
naming the lines to add, until the current recipes are listed: add those by
hand. This script rebuilds the list from history, in a spare worktree it
checks each commit out in (it is slow: one build of the generator's tests a
commit):

    git worktree add --detach ../tree-history
    python3 scripts/tree-recipe-history.py ../tree-history

Every first-parent commit of `origin/main` that changed the tree generator
or the terrain's tree variants is grown; lines already in the list are kept.
"""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/trees/shipped-recipes.txt"
WATCHED = ["crates/procedural/src/tree", "crates/editor/src/app/terrain/built_in.rs"]
VARIANT = re.compile(
    r'stem:\s*"(\w+)",\s*species:\s*Species::(\w+),\s*bark_color:\s*\[([^\]]+)\]'
)
PROBE = """
#[test]
fn zz_recipe_history() {
    use super::recipe::{Preset, TreeRecipe};
    let out = std::path::PathBuf::from(std::env::var("ZZ_OUT").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    let write = |stem: &str, recipe: &TreeRecipe| {
        std::fs::write(out.join(format!("{stem}.axtree")), recipe.to_json()).unwrap();
    };
    for preset in Preset::ALL {
        write(&preset.file_stem(), &TreeRecipe::preset(preset));
    }
    VARIANTS
}
"""


def fnv1a(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def git(cwd, *args) -> str:
    return subprocess.run(
        ["git", *args], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout


def variants(worktree: Path) -> str:
    """The terrain's tree variants at this commit, as the editor grows them
    (`built_in::TREE_VARIANTS`: the species with its bark tinted)."""
    path = worktree / WATCHED[1]
    if not path.exists():
        return ""
    code = []
    for stem, species, by in VARIANT.findall(path.read_text()):
        by = ", ".join(f"{c.strip()}_f32" for c in by.split(","))
        code.append(
            f'{{ let mut r = TreeRecipe::preset(Preset::{species}); '
            f'for (c, b) in r.bark.color.iter_mut().zip([{by}]) {{ *c *= b; }} '
            f'write("{stem}", &r); }}'
        )
    return "\n    ".join(code)


def grow(worktree: Path, commit: str, out: Path):
    git(worktree, "checkout", "-q", "--force", "--detach", commit)
    tree = worktree / "crates/procedural/src/tree"
    (tree / "zz_recipe_history.rs").write_text(PROBE.replace("VARIANTS", variants(worktree)))
    with open(tree / "mod.rs", "a") as f:
        f.write("\n#[cfg(test)]\nmod zz_recipe_history;\n")
    env = dict(os.environ, ZZ_OUT=str(out))
    env.setdefault("CARGO_TARGET_DIR", str(worktree / "target"))
    subprocess.run(
        ["cargo", "test", "-q", "-p", "axcenity-procedural", "--lib", "zz_recipe_history"],
        cwd=worktree, env=env, check=True, capture_output=True, text=True,
    )
    (tree / "zz_recipe_history.rs").unlink()
    git(worktree, "checkout", "-q", "--force", "--", "crates/procedural/src/tree/mod.rs")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    worktree = Path(sys.argv[1]).resolve()
    seen = set()
    if OUT.exists():
        for line in OUT.read_text().splitlines():
            if line and not line.startswith("#"):
                seen.add(tuple(line.split()))
    # Or only the commits named after the worktree.
    commits = sys.argv[2:] or git(
        ROOT, "rev-list", "--first-parent", "origin/main", "--", *WATCHED
    ).split()
    for commit in commits:
        with tempfile.TemporaryDirectory() as out:
            try:
                grow(worktree, commit, Path(out))
            except subprocess.CalledProcessError as error:
                print(f"{commit[:9]}: skipped ({error.stderr.strip().splitlines()[-1:]})")
                continue
            files = sorted(Path(out).glob("*.axtree"))
            for file in files:
                seen.add((file.stem, f"{fnv1a(file.read_bytes()):016x}"))
            print(f"{commit[:9]}: {len(files)} recipes", flush=True)
    lines = [f"{stem} {h}" for stem, h in sorted(seen)]
    OUT.write_text(
        "# Every built-in tree recipe older editors wrote into projects\n"
        "# (scripts/tree-recipe-history.py): stem, FNV-1a 64 of the .axtree's bytes.\n"
        + "\n".join(lines) + "\n"
    )
    print(f"{OUT.relative_to(ROOT)}: {len(lines)} versions of {len({s for s, _ in seen})} trees")


if __name__ == "__main__":
    main()
