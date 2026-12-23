#!/usr/bin/env bash
# The whole way a game goes, from a terminal, as a person would take it
# (production readiness P0.4): a new project from the Arena sample, its game
# tests, Build Game for this computer, the built game on a dedicated
# server, and bots playing it at a fast screen's frame rate, clicking.
# It fails if any step fails, or if the server flags or kicks anyone.
#
#   scripts/check-game-workflow.sh [template] [seconds]
#
# template: what --new-project --template takes: a template (ground,
# empty) or a sample's name (arena unless given); seconds: how
# long the bots play (60 unless given). BOTS (3), FPS (240), PORT (47911)
# and PROFILE (dev, or release) change the rest. Everything goes to $OUT
# (default local/game-workflow/<time>, which git ignores). Run from the
# repository root; Linux and macOS.
set -euo pipefail

TEMPLATE=${1:-arena}
SECONDS_PLAYED=${2:-60}
BOTS=${BOTS:-3}
FPS=${FPS:-240}
PORT=${PORT:-47911}
PROFILE=${PROFILE:-dev}
OUT=${OUT:-$PWD/local/game-workflow/$(date +%Y%m%d-%H%M%S)}
mkdir -p "$OUT"
say() { echo "$(date '+%H:%M:%S') $*" | tee -a "$OUT/run.log"; }
fail() { say "FAILED: $*"; exit 1; }

case "$(uname -s)" in
    Darwin) TARGET=macos ;;
    *) TARGET=linux ;;
esac
DIR=debug
[ "$PROFILE" = dev ] || DIR=$PROFILE
BIN=$PWD/target/$DIR

say "building the editor, server, bots and test runner ($PROFILE)"
start=$(date +%s)
cargo build --profile "$PROFILE" -p axcenity-editor -p axcenity-server -p axcenity-testing \
    -p axcenity-player >"$OUT/build.log" 2>&1 || fail "the build (see $OUT/build.log)"
say "built in $(( $(date +%s) - start )) s"

say "1/5 new project from $TEMPLATE"
"$BIN/axcenity-editor" --new-project "$OUT" --template "$TEMPLATE" --name "Workflow Check" \
    >"$OUT/new-project.log" 2>&1 || fail "--new-project (see $OUT/new-project.log)"
# It prints the project's folder last.
GAME=$(tail -n 1 "$OUT/new-project.log")
[ -f "$GAME/axcenity.json" ] || fail "no project at $GAME"

say "2/5 the game's tests"
"$BIN/axcenity-test" "$GAME" --junit "$OUT/tests.xml" >"$OUT/tests.log" 2>&1 \
    || fail "game tests (see $OUT/tests.log)"
tail -n 1 "$OUT/tests.log" | tee -a "$OUT/run.log"

say "3/5 Build Game for $TARGET"
"$BIN/axcenity-editor" --build-game "$GAME" "$OUT/build" --target "$TARGET" \
    >"$OUT/build-game.log" 2>&1 || fail "Build Game (see $OUT/build-game.log)"
AXGAME=$(find "$OUT/build" -name game.axgame | head -n 1)
[ -n "$AXGAME" ] || fail "Build Game wrote no game.axgame"
say "built $(du -sh "$OUT/build" | cut -f1) in $OUT/build"

say "4/5 the built game on a dedicated server, port $PORT"
"$BIN/axcenity-server" "$AXGAME" --port "$PORT" --data "$OUT/server-data" --no-port-map \
    >"$OUT/server.log" 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
for _ in $(seq 1 120); do
    grep -q '\[READY\]' "$OUT/server.log" && break
    kill -0 $SERVER 2>/dev/null || fail "the server stopped (see $OUT/server.log)"
    sleep 0.5
done
grep -q '\[READY\]' "$OUT/server.log" || fail "the server wasn't ready in 60 s"

say "5/5 $BOTS bots at $FPS fps, clicking, for $SECONDS_PLAYED s"
"$BIN/axcenity-bots" "$GAME" --join "127.0.0.1:$PORT" --count "$BOTS" --fps "$FPS" --click 0.5 \
    --seconds "$SECONDS_PLAYED" --report-file "$OUT/bots.json" >"$OUT/bots.log" 2>&1 \
    || fail "the bots (see $OUT/bots.log)"
kill $SERVER 2>/dev/null || true
wait $SERVER 2>/dev/null || true
trap - EXIT

flagged=$(grep -c 'was flagged' "$OUT/server.log" || true)
kicked=$(grep -c 'Kicked ' "$OUT/server.log" || true)
joined=$(grep -c '\[PLAYER_JOIN\]' "$OUT/server.log" || true)
say "server: $joined joined, $flagged flags, $kicked kicks"
grep -iE 'error' "$OUT/server.log" | head -n 5 | tee -a "$OUT/run.log" || true
[ "$joined" -ge "$BOTS" ] || fail "only $joined of $BOTS bots joined"
[ "$flagged" -eq 0 ] || fail "the server flagged a player (see $OUT/server.log)"
[ "$kicked" -eq 0 ] || fail "the server kicked a player (see $OUT/server.log)"
say "PASSED: $OUT"
