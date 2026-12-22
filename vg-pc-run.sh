#!/usr/bin/env bash
# Virtualized geometry measurements on the Fedora PC (VG2-VG6, Paul's request of 2026-12-22).
# Saves each run as it finishes and skips finished runs when started again, so a restart
# loses at most the run in progress. Run from a git worktree of the engine:
#   bash vg-pc-run.sh build    # release build + scenes (once)
#   bash vg-pc-run.sh bench    # the timed runs (resumable)
#   bash vg-pc-run.sh gputests # VG render tests on the real GPU (TAA motion test etc.)
#   bash vg-pc-run.sh summary  # one line per run
set -u
ROOT="$(pwd)"
OUT="${VG_OUT:-$ROOT/local/vg-bench}"
PROJECTS="${AXCENITY_PROJECTS:-$HOME/Projects/Axcenity Projects}"
FRAMES="${VG_FRAMES:-600}"
ROUNDS="${VG_ROUNDS:-2}"
SIZE="${VG_SIZE:-1996x998}"
PIN="taskset -c 0-7,16-23"
mkdir -p "$OUT/runs" "$OUT/reports" "$ROOT/local"
log() { echo "[$(date +%H:%M:%S)] $*" | tee -a "$OUT/progress.log"; }

build() {
  log "build: $(git rev-parse --short HEAD)"
  cargo build --release -p axcenity-player -p axcenity-testing 2>&1 | tail -3 | tee -a "$OUT/progress.log"
  for level in low mainstream high; do
    [ -d "local/stress-rocks-$level" ] || target/release/axcenity-test --make-stress "local/stress-rocks-$level" --workload rocks --level "$level"
  done
  # A copy of Paul's Desert Homestead, so its caches and cooked copies stay out of his project.
  if [ ! -d local/vg-homestead ] && [ -d "$PROJECTS/Desert Homestead" ]; then
    cp -r "$PROJECTS/Desert Homestead" local/vg-homestead
  fi
  log "build done"
}

# mode -> environment
mode_env() {
  case "$1" in
    off) echo "AXCENITY_NO_VIRTUAL_GEOMETRY=1" ;;
    noculling) echo "AXCENITY_NO_CLUSTER_CULLING=1" ;;
    on) echo "" ;;
  esac
}

run_one() { # name mode project graphics frames
  local name="$1" mode="$2" project="$3" graphics="$4" frames="$5"
  local done="$OUT/runs/$name.done"
  [ -f "$done" ] && return 0
  [ -d "$project" ] || { log "skip $name: no $project"; return 0; }
  log "run $name"
  local start=$(date +%s)
  env $(mode_env "$mode") timeout 900 $PIN target/release/axcenity-player \
    --bench "$frames" --bench-report "$OUT/reports/$name" --size "$SIZE" \
    --graphics "$graphics" "$project" > "$OUT/runs/$name.log" 2>&1
  local status=$?
  local json
  json=$(grep '^{"host"' "$OUT/runs/$name.log" | tail -1)
  printf '{"run":"%s","mode":"%s","status":%d,"seconds":%d,"bench":%s}\n' \
    "$name" "$mode" "$status" "$(( $(date +%s) - start ))" "${json:-null}" >> "$OUT/results.jsonl"
  sync
  touch "$done"
  log "done $name (exit $status)"
}

bench() {
  local scenes=(rocks-low:local/stress-rocks-low rocks-mainstream:local/stress-rocks-mainstream \
                rocks-high:local/stress-rocks-high homestead:local/vg-homestead)
  local graphics=(ultra:benchmarks/features/owner-ultra.json rtall:benchmarks/features/owner-rt-all.json)
  # Warm-up: the first launch per mode builds clusters, pages and cooked copies.
  for scene in "${scenes[@]}"; do
    for mode in on off; do
      run_one "warm-${scene%%:*}-$mode" "$mode" "${scene#*:}" benchmarks/features/owner-ultra.json 60
    done
  done
  for round in $(seq 1 "$ROUNDS"); do
    for scene in "${scenes[@]}"; do
      for g in "${graphics[@]}"; do
        for mode in off noculling on; do
          run_one "${scene%%:*}-${g%%:*}-$mode-r$round" "$mode" "${scene#*:}" "${g#*:}" "$FRAMES"
        done
      done
    done
  done
  log "bench finished"
}

gputests() {
  [ -f "$OUT/gputests.done" ] && return 0
  log "gpu tests"
  RUST_MIN_STACK=16777216 cargo test --release -p axcenity-render --lib -- virtual_geometry cluster_culling \
    --test-threads 1 > "$OUT/gputests.log" 2>&1
  log "gpu tests exit $?: $(grep -E '^test result' "$OUT/gputests.log" | tail -1)"
  touch "$OUT/gputests.done"
}

summary() {
  python3 - "$OUT/results.jsonl" <<'PY'
import json, sys
for line in open(sys.argv[1]):
    r = json.loads(line); b = r.get("bench") or {}
    shown = (b.get("shown") or {}).get("average_fps")
    gpu = b.get("gpu") or []
    gpu_ms = gpu[-1]["median_ms"] if gpu else None
    passes = {g["name"]: g["median_ms"] for g in gpu[:-1] if g["median_ms"] >= 0.3}
    counts = b.get("counts") or {}
    pick = {k: counts.get(k) for k in ("triangles","clusters drawn","cluster items","cluster page items","shadow clusters drawn","mesh MB","draw calls")}
    print(r["run"], "exit", r["status"], "shown_fps", shown, "gpu_ms", gpu_ms, "bound", b.get("bound"), pick, passes)
PY
}

case "${1:-}" in
  build) build ;;
  bench) bench ;;
  gputests) gputests ;;
  summary) summary ;;
  all) build && gputests && bench && summary ;;
  *) echo "usage: $0 build|bench|gputests|summary|all"; exit 2 ;;
esac
