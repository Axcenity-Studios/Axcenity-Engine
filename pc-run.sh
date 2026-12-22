#!/usr/bin/env bash
# Upscaling measurements on the Fedora PC (thread "Add FSR and better upscaling").
# Low parallelism (Paul's rule): -j 2, one GPU test per process. Results are
# saved after every step in $OUT, so a restart loses at most one step.
set -u
export RUST_MIN_STACK=16777216
REPO="$HOME/Documents/VSCode Projects/Axcenity-Engine"
WT="$HOME/Documents/VSCode Projects/Axcenity-Engine-up"
OUT="$HOME/Projects/Axcenity Projects/_upscaling-bench"
mkdir -p "$OUT"
if [ ! -d "$WT" ]; then
  git -C "$REPO" fetch origin claude/upscaling-measurements
  git -C "$REPO" worktree add --detach "$WT" FETCH_HEAD
fi
cd "$WT"
git log -1 --format='%h %s' | tee "$OUT/commit.txt"
# Reuse the GI thread's build cache if it is there (same main, fewer crates to build).
if [ -d "$HOME/Documents/VSCode Projects/Axcenity-Engine-gi/target" ]; then
  export CARGO_TARGET_DIR="$HOME/Documents/VSCode Projects/Axcenity-Engine-gi/target"
fi

# 1. GPU tests, one per process.
cargo test -p axcenity-render --release --lib --no-run -j 2 2>&1 | tail -3
BIN=$(cargo test -p axcenity-render --release --lib --no-run -j 2 2>&1 | grep -o '(.*axcenity_render-[0-9a-f]*)' | tr -d '()' | tail -1)
echo "test binary: $BIN" | tee -a "$OUT/tests.txt"
for t in $("$BIN" --list 2>/dev/null | grep ': test$' | sed 's/: test$//' \
    | grep -E '^renderer::tests::upscaling::|^renderer::tests::light_upscale::|^renderer::fsr3::tests::|^renderer::upscaling::tests::'); do
  if timeout 900 "$BIN" --exact "$t" --test-threads 1 --nocapture > "$OUT/test-$t.log" 2>&1; then
    echo "PASS $t" | tee -a "$OUT/tests.txt"
  else
    echo "FAIL $t (see test-$t.log)" | tee -a "$OUT/tests.txt"
  fi
done

# 2. Each upscaler's own GPU cost on a field of blocks (1080p, 1440p, 4K).
timeout 1800 "$BIN" --exact renderer::tests::upscaling::bench_upscaling --ignored --nocapture --test-threads 1 > "$OUT/bench_upscaling.txt" 2>&1
echo "bench_upscaling exit $?" | tee -a "$OUT/tests.txt"

# 3. Desert Homestead's tour at the owner's Ultra settings, 2560x1440, per upscaler and mode.
cargo build --release -p axcenity-player -j 2 2>&1 | tail -2
PLAYER="${CARGO_TARGET_DIR:-$WT/target}/release/axcenity-player"
HOME_PROJECT=""
for p in "$HOME/Projects/Axcenity Projects/Desert Homestead" "$HOME/Documents/Axcenity Projects/Desert Homestead"; do
  [ -d "$p" ] && HOME_PROJECT="$p" && break
done
echo "project: $HOME_PROJECT" | tee "$OUT/bench.txt"
run() { # name scale upscaler [env...]
  local name=$1 scale=$2 upscaler=$3; shift 3
  cat > "$OUT/$name.json" <<JSON
{"quality": "Ultra", "shadow_quality": "Ultra", "shadow_distance": 300.0, "render_scale": $scale,
 "upscaler": "$upscaler", "texture_budget": 8192, "anti_aliasing": "Taa", "reflection_quality": "Ultra",
 "contact_shadows": true, "realtime_gi": false, "ray_tracing": false}
JSON
  env "$@" timeout 600 "$PLAYER" --bench 600 --size 2560x1440 --graphics "$OUT/$name.json" "$HOME_PROJECT" > "$OUT/run-$name.log" 2>&1
  echo "== $name (scale $scale, $upscaler $*) exit $?" >> "$OUT/bench.txt"
  grep -E 'as shown|GPU frame|Post-processing|TAA|Temporal|drawn at|bound|FPS average' "$OUT/run-$name.log" >> "$OUT/bench.txt"
}
for round in 1 2; do
  run native-$round 1.0 Automatic
  for up in Fsr1 Light Temporal Fsr3; do
    run quality-$up-$round 0.67 $up
    run performance-$up-$round 0.5 $up
  done
  run performance-Temporal-nomip-$round 0.5 Temporal AXCENITY_NO_MIP_BIAS=1
  run performance-Fsr1-nomip-$round 0.5 Fsr1 AXCENITY_NO_MIP_BIAS=1
done
echo DONE | tee -a "$OUT/bench.txt"
