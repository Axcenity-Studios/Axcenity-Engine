#!/usr/bin/env bash
# Checks this computer's platform (macOS or Linux) without GitHub: what CI
# runs, plus the game test runner on an example and the dedicated server
# with no display. Windows: scripts/check-platform.ps1. See
# docs/development.md ("Checking another platform").
#
#   scripts/check-platform.sh
#
# Every step runs even if one fails. The summary is printed at the end and
# saved to target/platform-check-<os>.txt; the exit code is 1 if any failed.

set -u
cd "$(dirname "$0")/.."

# GPU tests fail instead of skipping when they find no graphics adapter
# (EA08-3). On a machine with no GPU and no Mesa lavapipe, run with
# AXCENITY_REQUIRE_GPU=0.
export AXCENITY_REQUIRE_GPU="${AXCENITY_REQUIRE_GPU:-1}"

os="$(uname -s | tr '[:upper:]' '[:lower:]')"
summary="target/platform-check-$os.txt"
results=()
skipped=()
failed=0

step() {
    local name="$1"
    shift
    echo
    echo "==> $name"
    local before=${#skipped[@]}
    if "$@"; then
        if [ "${#skipped[@]}" -gt "$before" ]; then
            results+=("SKIP  $name")
        else
            results+=("PASS  $name")
        fi
    else
        results+=("FAIL  $name")
        failed=1
    fi
}

# The crates the player must not link: scripts/player-forbidden-deps.txt,
# shared with check-platform.ps1 and ci.yml.
no_editor_code() {
    local pattern
    pattern="^($(grep -Ev '^(#|$)' scripts/player-forbidden-deps.txt | paste -sd'|' -)) "
    ! cargo tree -p axcenity-player -e normal --prefix none --locked | grep -E "$pattern"
}

# What ci.yml's workspace-hack job runs, when cargo-hakari is installed.
workspace_hack() {
    if cargo hakari --version >/dev/null 2>&1; then
        cargo hakari generate --diff && cargo hakari manage-deps --dry-run
    else
        echo "(cargo-hakari isn't installed: skipped; cargo install cargo-hakari --locked)"
        skipped+=("Workspace hack")
    fi
}

all_tests() {
    if cargo nextest --version >/dev/null 2>&1; then
        cargo nextest run --workspace --locked
    else
        echo "(cargo-nextest isn't installed: using cargo test)"
        cargo test --workspace --locked --no-fail-fast
    fi
}

# The tests with a time budget, alone and held to it (.config/nextest.toml,
# profile `timing`). Local only: ci.yml leaves it out, since shared runners
# can't keep a frame budget.
timing_budgets() {
    if cargo nextest --version >/dev/null 2>&1; then
        cargo nextest run --workspace --locked --profile timing
    else
        echo "(cargo-nextest isn't installed: skipped)"
        skipped+=("Time budgets")
    fi
}

# The server test starts the real binary; with no display it must still run.
headless_server() {
    env -u DISPLAY -u WAYLAND_DISPLAY cargo test -p axcenity-server --test headless --locked
}

step "Format" cargo fmt --all --check
step "Workspace hack" workspace_hack
step "Build" cargo build --workspace --all-targets --locked
step "The player has no editor code" no_editor_code
step "Crate rules (crates.md, forbidden edges)" python3 scripts/check-crates.py
step "Clippy" cargo clippy --workspace --all-targets --locked -- -D warnings
step "Every test" all_tests
step "Time budgets, one test at a time" timing_budgets
step "Doc tests" cargo test --workspace --doc --locked
step "axcenity-test crates/samples/projects/character" \
    cargo run -p axcenity-testing --locked -- crates/samples/projects/character
step "axcenity-server with no display" headless_server

mkdir -p target
{
    echo "Platform check on $(uname -sm), commit $(git rev-parse --short HEAD 2>/dev/null), $(date)"
    echo "GPU tests required: AXCENITY_REQUIRE_GPU=$AXCENITY_REQUIRE_GPU"
    printf '%s\n' "${results[@]}"
} | tee "$summary"
echo "Saved to $summary"
exit $failed
