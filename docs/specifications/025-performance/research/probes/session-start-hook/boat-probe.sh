#!/usr/bin/env bash
# Runs the session-start hook probe (probe.mjs) on one boat.dev sandbox for two
# or more Squeal refs, and copies the results back to out/<date>-<versions>-<bogomips>/.
# The refs share the sandbox, run by run in alternating order, as
# bench/boat-run.sh --ref A --ref B does. The sandbox is deleted at the end.
#
# Usage: boat-probe.sh --ref <git ref> --ref <git ref> [--shapes size-l,wt-3] [--repeat 2]
#          [--cycles 8] [--node system|<version>] [--extra "<probe.mjs args>"] [--keep]
#          [--sandbox <id>]
#        boat-probe.sh --attach <sandbox id>
#
# --node: the Node the probe, hooks and daemons run on; default `system`, the sandbox's
# own (v24.22.1 on 2026-12-11), which the benchmark this row follows ran on.
# --sandbox: reuse a sandbox this task created (after a --keep smoke run); its
# installed project templates stay, its earlier results are removed.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(git -C "$HERE" rev-parse --show-toplevel)
cd "$REPO"
REFS=()
SHAPES=size-l,wt-3
REPEAT=2
CYCLES=8
NODEV=system
ATTACH=""
SANDBOX=""
KEEP=0
EXTRA=""
while [ $# -gt 0 ]; do
  case $1 in
    --ref) REFS+=("$2"); shift 2 ;;
    --shapes) SHAPES=$2; shift 2 ;;
    --repeat) REPEAT=$2; shift 2 ;;
    --cycles) CYCLES=$2; shift 2 ;;
    --node) NODEV=$2; shift 2 ;;
    --attach) ATTACH=$2; shift 2 ;;
    --keep) KEEP=1; shift ;;
    --sandbox) SANDBOX=$2; shift 2 ;;
    --extra) EXTRA=$2; shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done

retry() {
  for _ in 1 2 3 4 5; do
    "$@" && return 0
    sleep 20
  done
  return 1
}

ID=""
STAGE=""
cleanup() {
  [ -n "$STAGE" ] && rm -rf "$STAGE"
  if [ -n "$ID" ] && [ "${DONE:-0}" = 0 ] && [ "${STARTED:-0}" = 1 ]; then
    echo "stopped before the results were fetched; the run goes on. Finish it with: $0 --attach $ID" >&2
  elif [ -n "$ID" ] && [ "$KEEP" = 0 ]; then
    boat delete "$ID" --yes >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT
trap 'exit 143' TERM INT HUP

if [ -n "$ATTACH" ]; then
  ID=$ATTACH
  STARTED=1
else
  [ ${#REFS[@]} -gt 0 ] || { echo "give --ref at least once" >&2; exit 2; }
  # Outside any git checkout: `boat push` skips what git ignores.
  STAGE=$(mktemp -d /tmp/squeal-ss-hook.XXXXXX)
  mkdir -p "$STAGE/up/probe" "$STAGE/up/bench"
  cp "$HERE"/*.mjs "$STAGE/up/probe/"
  cp bench/*.mjs "$STAGE/up/bench/"
  ARGS="--bench /home/user/up/bench --out /home/user/results --shapes $SHAPES --repeat $REPEAT --cycles $CYCLES $EXTRA"
  CHECK="test -f /home/user/up/bench/lib.mjs && test \"\$(md5sum < /home/user/up/probe/probe.mjs)\" = \"$(md5sum < "$HERE/probe.mjs")\""
  for i in "${!REFS[@]}"; do
    mkdir -p "$STAGE/up/plugin-$i"
    git archive "${REFS[$i]}" plugins/claude-code | tar x -C "$STAGE/up/plugin-$i" --strip-components=2
    ARGS="$ARGS --plugin /home/user/up/plugin-$i"
    CHECK="$CHECK && test -f /home/user/up/plugin-$i/dist/session-start.mjs"
  done
  if [ -n "$SANDBOX" ]; then
    ID=$SANDBOX
    retry boat ssh "$ID" -- 'rm -rf /home/user/up /home/user/results /home/user/probe.log' >/dev/null
  else
    ID=$(retry boat new --type default --no-env --ttl 21600 --name squeal-ss-hook --json | tail -1 | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).id')
  fi
  echo "sandbox $ID: $(boat ssh "$ID" -- 'grep -m1 bogomips /proc/cpuinfo' 2>/dev/null)"
  pushed() { boat ssh "$ID" -- "$CHECK" >/dev/null 2>&1; }
  for _ in 1 2 3 4 5; do
    pushed && break
    boat push "$ID" "$STAGE/up" --to /home/user/up >/dev/null || true
    sleep 5
  done
  pushed || { echo "push to $ID failed" >&2; exit 1; }
  if [ "$NODEV" = system ]; then
    NODE=node
  else
    retry boat ssh "$ID" -- "source ~/.nvm/nvm.sh && nvm install $NODEV >/dev/null 2>&1; test -x ~/.nvm/versions/node/v$NODEV/bin/node"
    NODE=/home/user/.nvm/versions/node/v$NODEV/bin/node
  fi
  retry boat ssh "$ID" -- "cd /home/user && { [ -e probe.log ] || (setsid nohup $NODE up/probe/probe.mjs $ARGS > probe.log 2>&1 < /dev/null &); }"
  sleep 10
  boat ssh "$ID" -- 'test -e /home/user/probe.log' >/dev/null 2>&1 || { echo "run did not start on $ID" >&2; exit 1; }
  STARTED=1
  echo "started on $ID; progress: boat ssh $ID -- tail -f /home/user/probe.log"
fi

until boat ssh "$ID" -- 'test -f /home/user/results/summary.md' >/dev/null 2>&1; do
  sleep 120
  boat ssh "$ID" -- 'tail -1 /home/user/probe.log' 2>/dev/null || true
done

LABEL=$(boat ssh "$ID" -- 'cat /home/user/results/meta.json' 2>/dev/null | node -e 'const m=JSON.parse(require("fs").readFileSync(0,"utf8")); console.log(m.plugins.map(p=>p.label).join("-vs-")+"-bogomips-"+Math.round(m.bogomips))')
DEST="$HERE/out/$(date -u +%Y-%m-%d)-$LABEL"
n=2
while [ -e "$DEST" ]; do DEST="$HERE/out/$(date -u +%Y-%m-%d)-$LABEL-$n"; n=$((n + 1)); done
mkdir -p "$DEST"
retry boat ssh "$ID" -- 'cd /home/user && cp probe.log results/ && tar czf /tmp/results.tgz --exclude=work results' >/dev/null
retry boat scp "$ID:/tmp/results.tgz" "$DEST/results.tgz" >/dev/null
tar xzf "$DEST/results.tgz" -C "$DEST" --strip-components=1 && rm "$DEST/results.tgz"
DONE=1
echo "results in $DEST"
head -60 "$DEST/summary.md"
