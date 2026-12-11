#!/usr/bin/env bash
# Runs the idle-memory probe (probe.mjs) on one boat.dev sandbox for one or more
# Squeal refs, and copies the results back to out/<date>-<versions>-<bogomips>/.
# Two refs share the sandbox, scenario by scenario in alternating order, as
# bench/boat-run.sh --ref A --ref B does.
#
# Usage: boat-probe.sh --ref <git ref> [--ref <git ref>]... [--scenarios size-l,wt-3,squeal]
#          [--repeat 1] [--steps 24] [--node 26.13.0|system] [--sandbox <id>] [--keep]
#        boat-probe.sh --attach <sandbox id>
#
# --ref: the plugin as committed at that ref (plugins/claude-code) and, for the
# squeal scenario, the repository's whole tree at that ref (git archive).
# --node: the Node the probe and the daemons run on; default the repository's
# .node-version (installed with nvm in the sandbox); `system` keeps the sandbox's.
# --sandbox: use a sandbox you created for this task instead of a new one.
# --attach: wait for and fetch a run already started on that sandbox.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(git -C "$HERE" rev-parse --show-toplevel)
cd "$REPO"
REFS=()
SCENARIOS=size-l,wt-3,squeal
REPEAT=1
STEPS=24
NODEV=$(cat .node-version)
SANDBOX=""
ATTACH=""
KEEP=0
EXTRA=""
while [ $# -gt 0 ]; do
  case $1 in
    --ref) REFS+=("$2"); shift 2 ;;
    --scenarios) SCENARIOS=$2; shift 2 ;;
    --repeat) REPEAT=$2; shift 2 ;;
    --steps) STEPS=$2; shift 2 ;;
    --node) NODEV=$2; shift 2 ;;
    --sandbox) SANDBOX=$2; shift 2 ;;
    --attach) ATTACH=$2; shift 2 ;;
    --keep) KEEP=1; shift ;;
    # Short waits for a smoke test of the probe itself: --extra "--after-gc 5000 --later 10000".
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
OWN=0
STAGE=""
cleanup() {
  [ -n "$STAGE" ] && rm -rf "$STAGE"
  if [ -n "$ID" ] && [ "$OWN" = 1 ] && [ "$KEEP" = 0 ] && [ "${DONE:-0}" = 1 ]; then
    boat delete "$ID" --yes >/dev/null 2>&1 || true
  elif [ -n "$ID" ] && [ "${DONE:-0}" = 0 ] && [ "${STARTED:-0}" = 1 ]; then
    echo "stopped before the results were fetched; the run goes on. Finish it with: $0 --attach $ID" >&2
  fi
}
trap cleanup EXIT
trap 'exit 143' TERM INT HUP

if [ -n "$ATTACH" ]; then
  ID=$ATTACH
  STARTED=1
  OWN=1
else
  [ ${#REFS[@]} -gt 0 ] || { echo "give --ref at least once" >&2; exit 2; }
  # Outside any git checkout: `boat push` skips what git ignores.
  STAGE=$(mktemp -d /tmp/squeal-idle-ram.XXXXXX)
  mkdir -p "$STAGE/up/probe" "$STAGE/up/bench" "$STAGE/up/src"
  cp "$HERE"/*.mjs "$STAGE/up/probe/"
  cp bench/*.mjs "$STAGE/up/bench/"
  ARGS="--bench /home/user/up/bench --out /home/user/results --scenarios $SCENARIOS --repeat $REPEAT --steps $STEPS $EXTRA"
  # A reused sandbox keeps an older up/; the check compares the probe's checksum, not only its presence.
  CHECK="test -f /home/user/up/bench/lib.mjs && test \"\$(md5sum < /home/user/up/probe/probe.mjs)\" = \"$(md5sum < "$HERE/probe.mjs")\""
  for i in "${!REFS[@]}"; do
    mkdir -p "$STAGE/up/plugin-$i"
    git archive "${REFS[$i]}" plugins/claude-code | tar x -C "$STAGE/up/plugin-$i" --strip-components=2
    ARGS="$ARGS --plugin /home/user/up/plugin-$i"
    CHECK="$CHECK && test -f /home/user/up/plugin-$i/dist/cli/squeal.mjs"
    if [[ ",$SCENARIOS," == *,squeal,* ]]; then
      git archive --format=tar "${REFS[$i]}" | zstd -3 -T0 -q > "$STAGE/up/src/squeal-$i.tar.zst"
      ARGS="$ARGS --source /home/user/up/src/squeal-$i.tar.zst"
      CHECK="$CHECK && test \$(stat -c %s /home/user/up/src/squeal-$i.tar.zst) = $(stat -c %s "$STAGE/up/src/squeal-$i.tar.zst")"
    fi
  done
  if [ -n "$SANDBOX" ]; then
    ID=$SANDBOX
  else
    ID=$(retry boat new --type default --no-env --ttl 28800 --name squeal-idle-ram --json | tail -1 | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).id')
    OWN=1
  fi
  echo "sandbox $ID: $(boat ssh "$ID" -- 'grep -m1 bogomips /proc/cpuinfo' 2>/dev/null)"
  pushed() { boat ssh "$ID" -- "$CHECK" >/dev/null 2>&1; }
  [ -n "$SANDBOX" ] && retry boat ssh "$ID" -- 'rm -rf /home/user/up' >/dev/null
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
cat "$DEST/summary.md" | head -80
