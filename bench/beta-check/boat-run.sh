#!/usr/bin/env bash
# Runs the check of a fresh clone on a boat.dev sandbox of its own: `check.py run --local`. See README.md.
#
# Usage: bench/beta-check/boat-run.sh [--snapshot <name> [--trees 3|4|6|10]] <package dir> <commit> <sha256 of the archive> <new out dir> [stable version]
#
# The sandbox gets the Linux x64 package, the scripts of this folder and nothing else. It is deleted at the end,
# also after a failure or a signal. Several of these commands can run side by side.
# --snapshot: start from the private snapshot that boat-store.sh made, and check with its used store (`--store`).
# Beside the check of a fresh clone the load check runs on GitHub (load/README.md), started from this host.
# Exit: the check's code; 2 also when the sandbox was lost, 3 when the check did not start, 4 when the sandbox may be left.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
FROM=()
if [ "${1:-}" = --snapshot ]; then
  [[ ${2:-} =~ ^[a-zA-Z0-9-]+$ ]] || exit 3
  FROM=(--from "$2")
  shift 2
  TREES=3
  if [ "${1:-}" = --trees ]; then
    [[ ${2:-} =~ ^(3|4|6|10)$ ]] || exit 3
    TREES=$2; shift 2
  fi
fi
if (($# < 4 || $# > 5)); then
  sed -n '4p' "$0" >&2
  exit 3
fi
PACKAGE=$1 COMMIT=$2 DIGEST=$3 OUT=$4 STABLE=${5:-0.1.812}
if [[ ! $COMMIT =~ ^[0-9a-f]{40}$ || ! $DIGEST =~ ^[0-9a-f]{64}$ || ! $STABLE =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "needs a full commit, a sha256 and a stable version" >&2
  exit 3
fi
if [ "$(sha256sum <"$PACKAGE/squeal-linux-x64.tar.gz" | cut -d' ' -f1)" != "$DIGEST" ]; then
  echo "the archive has another digest" >&2
  exit 3
fi
mkdir "$OUT" || exit 3
OUT=$(cd "$OUT" && pwd)
NAME=beta-check-$(head -c 6 /dev/urandom | od -An -tx1 | tr -d ' \n')
STAGE=$(mktemp -d)
CREATED=""
LOAD=""
SINCE=$(date +%s)
# A lost command is tried again; a stuck one ends.
boat() { timeout --kill-after=5 90 boat "$@"; }
finish() {
  local rc=$? left=""
  trap '' TERM INT HUP
  [ -z "$LOAD" ] || kill "$LOAD" 2>/dev/null || true
  if [ -n "$CREATED" ]; then
    # By label: also a sandbox whose id never arrived.
    for _ in 1 2 3 4 5; do
      boat delete --label "run=$NAME" --yes >/dev/null 2>&1 || true
      left=$(boat list --label "run=$NAME" --json 2>/dev/null | python3 -c 'import json, sys; print(len(json.load(sys.stdin)["sandboxes"]))' 2>/dev/null) || left=unknown
      [ "$left" = 0 ] && break
      sleep 5
    done
    echo "sandbox $NAME: $(($(date +%s) - SINCE)) s, left $left" | tee -a "$OUT/sandbox.txt"
    if [ "$left" != 0 ]; then
      echo "delete it by hand: boat delete --label run=$NAME --yes" >&2
      rc=4
    fi
  fi
  rm -rf "${STAGE:?}"
  exit "$rc"
}
trap finish EXIT
trap 'exit 2' TERM INT HUP

mkdir -p "$STAGE/bc/harness" "$STAGE/bc/package"
cp "$HERE"/*.py "$HERE/boat-sandbox.sh" "$STAGE/bc/harness/"
cp "$PACKAGE/squeal-linux-x64.tar.gz" "$PACKAGE/squeal-linux-x64.sha256.json" "$STAGE/bc/package/"
tar cf "$STAGE/bc.tar" -C "$STAGE" --owner=0 --group=0 bc
SENT=$(sha256sum <"$STAGE/bc.tar" | cut -d' ' -f1)

if [ ${#FROM[@]} = 0 ]; then
  ${LOAD_CHECK:-python3 -B "$HERE/load/dispatch.py"} "$COMMIT" "$OUT/load" >"$OUT/load-check.txt" 2>&1 &
  LOAD=$!
fi

CREATED=1
ID=$(timeout 300 boat new "${FROM[@]}" --type large --no-env --no-snapshots --no-monitoring --ttl 4800 --name "$NAME" --label "run=$NAME" --json | tail -n 1 |
  python3 -c 'import json, sys; print(json.load(sys.stdin)["id"])') || exit 3
echo "$NAME started"
arrived() { boat ssh "$ID" -- 'sha256sum <bc.tar' 2>/dev/null | grep -q "$SENT"; }
for _ in 1 2 3 4 5; do
  boat ssh "$ID" -- 'cat >bc.tar' <"$STAGE/bc.tar" >/dev/null 2>&1 || true
  arrived && break
  sleep 5
done
arrived || { echo "the upload did not arrive" >&2; exit 3; }
# The folder guards a repeated start whose first answer was lost.
START="tar xf bc.tar && mkdir started && (setsid bash bc/harness/boat-sandbox.sh $COMMIT $DIGEST $STABLE ${FROM:+store $TREES} >bc/run.log 2>&1 </dev/null &)"
for _ in 1 2 3 4 5; do
  boat ssh "$ID" -- "[ -e started ] || { $START; }" >/dev/null 2>&1 && break
  sleep 5
done

CODE=""
END=$(($(date +%s) + 4200))
while [ "$(date +%s)" -lt "$END" ]; do
  CODE=$(boat ssh "$ID" -- 'cat bc/FINISHED' 2>/dev/null) && [[ $CODE =~ ^[0-9]+$ ]] && break
  CODE=""
  sleep 15
done
for _ in 1 2 3 4 5; do
  boat ssh "$ID" -- 'cd bc && tar cz $(ls -d run.log machine.txt w/result.json w/evidence 2>/dev/null)' >"$STAGE/back.tgz" 2>/dev/null &&
    tar xzf "$STAGE/back.tgz" -C "$OUT" && break
  sleep 5
done
if [ -d "$OUT/w" ]; then
  mv "$OUT"/w/* "$OUT/"
  rmdir "$OUT/w"
fi
if [ -z "$CODE" ]; then
  echo "no end of the check within 70 minutes, or the sandbox was lost" >&2
  exit 2
fi
grep VERDICT "$OUT/run.log" || tail -n 5 "$OUT/run.log"
if [ "$CODE" = 0 ] && [ ! -f "$OUT/result.json" ]; then
  echo "the result did not come back" >&2
  exit 2
fi
if [ -n "$LOAD" ]; then
  # Red is a fault of the product like any other; without a verdict of the load check there is none at all.
  RC=0
  wait "$LOAD" || RC=$?
  LOAD=""
  echo "load check: exit $RC, $OUT/load-check.txt"
  [ "$CODE" != 0 ] || CODE=$RC
fi
exit "$CODE"
