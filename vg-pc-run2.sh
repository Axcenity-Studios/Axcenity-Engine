#!/usr/bin/env bash
# Second virtualized geometry run (2026-12-22): which meshes should get clusters.
# Run from a worktree at origin/claude/virtual-geometry-defaults (cluster culling is
# off by default there; AXCENITY_CLUSTER_MIN_TRIANGLES picks the threshold).
# Reuses vg-pc-run.sh's scenes in local/. Resumable: finished runs are skipped.
#   bash vg-pc-run2.sh all
set -u
ROOT="$(pwd)"
OUT="${VG_OUT:-$ROOT/local/vg-bench2}"
FRAMES=600; SIZE=1996x998; PIN="taskset -c 0-7,16-23"
mkdir -p "$OUT/runs" "$OUT/reports"
log() { echo "[$(date +%H:%M:%S)] $*" | tee -a "$OUT/progress.log"; }

mode_env() {
  case "$1" in
    off) echo "AXCENITY_NO_VIRTUAL_GEOMETRY=1" ;;
    t2k) echo "AXCENITY_CLUSTER_MIN_TRIANGLES=2048" ;;
    t16k) echo "AXCENITY_CLUSTER_MIN_TRIANGLES=16384" ;;
    t64k) echo "AXCENITY_CLUSTER_MIN_TRIANGLES=65536" ;;
  esac
}

run_one() { # name mode project graphics frames
  local name="$1" mode="$2" project="$3" graphics="$4" frames="$5"
  [ -f "$OUT/runs/$name.done" ] && return 0
  [ -d "$project" ] || { log "skip $name: no $project"; return 0; }
  log "run $name"
  local start=$(date +%s)
  env $(mode_env "$mode") timeout 900 $PIN target/release/axcenity-player \
    --bench "$frames" --bench-report "$OUT/reports/$name" --size "$SIZE" \
    --graphics "$graphics" "$project" > "$OUT/runs/$name.log" 2>&1
  local status=$?
  local json; json=$(grep '^{"host"' "$OUT/runs/$name.log" | tail -1)
  printf '{"run":"%s","mode":"%s","status":%d,"seconds":%d,"bench":%s}\n' \
    "$name" "$mode" "$status" "$(( $(date +%s) - start ))" "${json:-null}" >> "$OUT/results.jsonl"
  sync; touch "$OUT/runs/$name.done"; log "done $name (exit $status)"
}

all() {
  log "build: $(git rev-parse --short HEAD)"
  cargo build --release -p axcenity-player 2>&1 | tail -2 | tee -a "$OUT/progress.log"
  local scenes=(homestead:local/vg-homestead rocks-high:local/stress-rocks-high)
  local modes=(off t2k t16k t64k)
  # Warm-up: each threshold builds its own cooked copies once.
  for scene in "${scenes[@]}"; do for mode in "${modes[@]}"; do
    run_one "warm-${scene%%:*}-$mode" "$mode" "${scene#*:}" benchmarks/features/owner-ultra.json 60
  done; done
  for round in 1 2; do
    for scene in "${scenes[@]}"; do
      for g in ultra:benchmarks/features/owner-ultra.json rtall:benchmarks/features/owner-rt-all.json; do
        for mode in "${modes[@]}"; do
          run_one "${scene%%:*}-${g%%:*}-$mode-r$round" "$mode" "${scene#*:}" "${g#*:}" "$FRAMES"
        done
      done
    done
  done
  python3 - "$OUT/results.jsonl" <<'PY'
import json, sys
for line in open(sys.argv[1]):
    r = json.loads(line); b = r.get("bench") or {}
    gpu = b.get("gpu") or []
    c = b.get("counts") or {}
    steps = {s["name"]: s["median_ms"] for s in b.get("stages") or []}
    print(r["run"], "exit", r["status"], "shown_fps", (b.get("shown") or {}).get("average_fps"),
          "gpu_ms", gpu[-1]["median_ms"] if gpu else None, "bound", b.get("bound"),
          {k: c.get(k) for k in ("triangles","cluster items","clusters drawn","shadow clusters drawn","mesh MB","draw calls")},
          "render_ms", steps.get("Render"), "frame_ms", steps.get("frame"))
PY
  log "finished"
}
case "${1:-}" in all) all ;; *) echo "usage: $0 all"; exit 2 ;; esac
