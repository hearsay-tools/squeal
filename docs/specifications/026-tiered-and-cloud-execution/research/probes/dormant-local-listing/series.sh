#!/usr/bin/env bash
# Throwaway probe for row 026-63 (see README.md). Runs listing.mjs in rounds:
# per repository each host alone, then every host of the repository at once
# (as a listing would start them), then Vitest with 20 closure() calls, then
# two worktrees' listings at once and one after the other (Q4). Appends JSON
# lines to $OUT. Skips a round while the one-minute load exceeds 24.
# usage: series.sh <squeal.mjs> <version> <squawk-root> <squeal-root> <rounds> <out.jsonl>
set -euo pipefail
CLI=$1 VERSION=$2 SQUAWK=$3 SQUEAL=$4 ROUNDS=$5 OUT=$6
HERE=$(cd "$(dirname "$0")" && pwd)
L() { timeout 150 node "$HERE/listing.mjs" --cli "$CLI" --version "$VERSION" --deadline 120000 "$@"; }
UNIT='{"name":"test:unit","cwd":"packages/cezar","argv":["--import","../../scripts/test-home-env.mjs","--import","tsx"],"env":{},"include":["test/unit/*.test.ts"]}'
ROOTU='{"name":"root:test:unit","argv":["--import","./scripts/test-home-env.mjs"],"env":{},"include":[".github/scripts/*.test.cjs","scripts/*.test.mjs",".ai/skills/*/scripts/*.test.mjs"]}'
INPUTS=$(node -e 'process.stdout.write(JSON.stringify(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).inputs ?? {}))' "$SQUAWK/squeal.config.json")
now() { date +%s%3N; }
load() { cut -d' ' -f1 /proc/loadavg; }
for round in $(seq 1 "$ROUNDS"); do
  if awk "BEGIN{exit !($(load) > 24)}"; then echo "{\"round\":$round,\"skipped\":\"load $(load)\"}" >>"$OUT"; sleep 60; continue; fi
  # Alone.
  L --root "$SQUAWK" --runner vitest --label "r$round squawk vitest alone" >>"$OUT"
  L --root "$SQUAWK" --runner node-test --project "$UNIT" --inputs "$INPUTS" --label "r$round squawk node-test test:unit alone" >>"$OUT"
  L --root "$SQUAWK" --runner node-test --project "$ROOTU" --inputs "$INPUTS" --label "r$round squawk node-test root:test:unit alone" >>"$OUT"
  L --root "$SQUEAL" --runner vitest --exclude '["test/e2e/**"]' --label "r$round squeal vitest alone" >>"$OUT"
  # Together: every host of the repository at once; the wall is from the first spawn to the last exit.
  t=$(now)
  L --root "$SQUAWK" --runner vitest --label "r$round squawk vitest together" >>"$OUT" &
  L --root "$SQUAWK" --runner node-test --project "$UNIT" --inputs "$INPUTS" --label "r$round squawk node-test test:unit together" >>"$OUT" &
  L --root "$SQUAWK" --runner node-test --project "$ROOTU" --inputs "$INPUTS" --label "r$round squawk node-test root:test:unit together" >>"$OUT" &
  wait
  echo "{\"label\":\"r$round squawk together wall\",\"wallMs\":$(($(now) - t)),\"load1\":$(load)}" >>"$OUT"
  # Closure: the same Vitest host with closure() on 20 files after the listing (Q2).
  L --root "$SQUAWK" --runner vitest --closure 20 --label "r$round squawk vitest closure20" >>"$OUT"
  L --root "$SQUEAL" --runner vitest --exclude '["test/e2e/**"]' --closure 20 --label "r$round squeal vitest closure20" >>"$OUT"
  # Q4: two worktrees' Vitest listings at once, then one after the other.
  t=$(now)
  L --root "$SQUAWK" --runner vitest --label "r$round pair concurrent squawk" >>"$OUT" &
  L --root "$SQUEAL" --runner vitest --exclude '["test/e2e/**"]' --label "r$round pair concurrent squeal" >>"$OUT" &
  wait
  echo "{\"label\":\"r$round pair concurrent wall\",\"wallMs\":$(($(now) - t)),\"load1\":$(load)}" >>"$OUT"
  t=$(now)
  L --root "$SQUAWK" --runner vitest --label "r$round pair serial squawk" >>"$OUT"
  L --root "$SQUEAL" --runner vitest --exclude '["test/e2e/**"]' --label "r$round pair serial squeal" >>"$OUT"
  echo "{\"label\":\"r$round pair serial wall\",\"wallMs\":$(($(now) - t)),\"load1\":$(load)}" >>"$OUT"
done
