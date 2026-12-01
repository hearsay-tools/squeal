#!/usr/bin/env bash
# Local driver for watcher-pass-bench on a fresh boat.dev `large` sandbox.
# Usage: driver.sh <candidate-sha> <out-subdir>
set -euo pipefail
CAND_SHA="${1:-12507db377a19f6de90c4f33c596a98adc7cfc7a}"
OUT_SUBDIR="${2:-${CAND_SHA:0:10}}"
PROBE_SRC="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(git -C "$PROBE_SRC" rev-parse --show-toplevel)"
OUT_DEST="$PROBE_SRC/out/$OUT_SUBDIR"
STAGE="$(mktemp -d /tmp/sq-pass-bench.XXXXXX)"
ID=""
DELETED=0

retry() {
  for _ in 1 2 3 4 5; do
    "$@" && return 0
    sleep 20
  done
  return 1
}

cleanup() {
  if [ -n "$ID" ] && [ "$DELETED" = 0 ]; then
    echo "cleanup: capturing usage and deleting $ID" >&2
    boat usage "$ID" --json > "$OUT_DEST/boat-usage.json" 2>&1 || true
    boat delete "$ID" --yes >/dev/null 2>&1 || true
    DELETED=1
    echo "deleted_at: $(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$OUT_DEST/sandbox.txt"
  fi
  rm -rf "$STAGE"
}
trap cleanup EXIT
trap 'exit 143' TERM INT HUP

mkdir -p "$STAGE/in" "$STAGE/plugin-733" "$STAGE/plugin-735" "$STAGE/probe" "$OUT_DEST"

git -C "$REPO_ROOT" archive "$CAND_SHA" -o "$STAGE/in/repo.tgz"
git -C "$REPO_ROOT" archive squeal--v0.1.733 plugins/claude-code | tar x -C "$STAGE/plugin-733" --strip-components=2
git -C "$REPO_ROOT" archive "$CAND_SHA" plugins/claude-code | tar x -C "$STAGE/plugin-735" --strip-components=2
cp "$PROBE_SRC"/{setup.sh,env.sh,lib.sh,bench.sh,run-all.sh,count.mjs,running.mjs,mmap-write.py,analyze.mjs} "$STAGE/probe/"

ID=$(retry boat new --type large --no-env --ttl 10800 --name "squeal-pass-${OUT_SUBDIR}" --json | tail -1 | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).id')
CREATED_AT=$(date -u +%Y-%m-%dT%H:%M:%SZ)
{
  echo "id: $ID"
  echo "type: large"
  echo "candidate_sha: $CAND_SHA"
  echo "created_at: $CREATED_AT"
} > "$OUT_DEST/sandbox.txt"
echo "created probe sandbox $ID for $CAND_SHA at $CREATED_AT"

CHECK="test -f /home/user/in/repo.tgz && test -f /home/user/plugin-733/dist/cli/squeal.mjs && test -f /home/user/plugin-735/dist/cli/squeal.mjs && test -f /home/user/probe/run-all.sh"
pushed() { boat ssh "$ID" -- "$CHECK" >/dev/null 2>&1; }
for _ in 1 2 3 4 5; do
  pushed && break
  sleep 10
  boat push "$ID" "$STAGE/in" --to /home/user/in >/dev/null || true
  boat push "$ID" "$STAGE/plugin-733" --to /home/user/plugin-733 >/dev/null || true
  boat push "$ID" "$STAGE/plugin-735" --to /home/user/plugin-735 >/dev/null || true
  boat push "$ID" "$STAGE/probe" --to /home/user/probe >/dev/null || true
done
pushed || { echo "push to $ID failed" >&2; exit 1; }

retry boat ssh "$ID" -- 'mkdir -p /home/user/p && { [ -e /home/user/p/run.log ] || (setsid nohup bash /home/user/probe/run-all.sh > /home/user/p/run.log 2>&1 < /dev/null &); }'
sleep 10
boat ssh "$ID" -- 'test -e /home/user/p/run.log' >/dev/null 2>&1 || { echo "probe did not start on $ID" >&2; exit 1; }
echo "started probe on $ID"

until boat ssh "$ID" -- 'test -f /home/user/p/done.exit' >/dev/null 2>&1; do
  sleep 30
  boat ssh "$ID" -- 'tail -1 /home/user/p/run.log' 2>/dev/null || true
done

RC=$(boat ssh "$ID" -- 'cat /home/user/p/done.exit' 2>/dev/null | tr -d '[:space:]')
echo "probe finished on $ID with rc=$RC"

retry boat ssh "$ID" -- 'cd /home/user/p && tar czf /tmp/probe-out.tgz machine.txt daemon-733.out daemon-735.out out' >/dev/null
retry boat scp "$ID:/tmp/probe-out.tgz" "$STAGE/probe-out.tgz" >/dev/null
tar xzf "$STAGE/probe-out.tgz" -C "$OUT_DEST"
if [ -d "$OUT_DEST/out" ]; then
  mv "$OUT_DEST"/out/* "$OUT_DEST"/
  rmdir "$OUT_DEST/out"
fi

boat usage "$ID" --json > "$OUT_DEST/boat-usage.json" 2>&1 || true
boat delete "$ID" --yes >/dev/null 2>&1 || true
DELETED=1
echo "deleted_at: $(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$OUT_DEST/sandbox.txt"

cat "$OUT_DEST/boat-usage.json"
cat "$OUT_DEST/summary.txt" 2>/dev/null || true
cat "$OUT_DEST/lost-event.jsonl" 2>/dev/null || true
exit "${RC:-1}"
