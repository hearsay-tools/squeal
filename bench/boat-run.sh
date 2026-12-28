#!/usr/bin/env bash
# Runs the Squeal performance benchmark on a fresh boat.dev sandbox and
# copies the results back to bench/results/<date>-<version>-<cpu>/.
#
# Usage: bench/boat-run.sh [--ref <git ref>]... [--type default] [--cpu "<model>"] [--cells ref,wt-3] [--steps 24] [--repeat N] [--keep]
#        bench/boat-run.sh --ref <ts-ref> --rust [<rust-ref>] [--profile default|oxlint] [--post-stop-idle]
#        bench/boat-run.sh --attach <sandbox id>
#
# --only ts|rust: one leg of a --rust run of used-store cells; never a pass.
# --ref: test the plugin as committed at that ref (for example squeal--v0.1.572);
# `.` is this worktree's plugins/claude-code, the default without --ref. Give
# --ref twice or more to compare versions: one sandbox runs every cell once per
# version, alternating the order, so the versions always share the machine.
# --repeat N runs each cell (and each version of it) N times; without it a
# paired run repeats 3 times, so the scorecard can tell a change from the
# run-to-run spread, and a single version runs once.
# The harness is always this worktree's bench/.
#
# --attach <id>: wait for and fetch a run already started on that sandbox. If
# this script is stopped after the run started (a signal, a closed session),
# it leaves the sandbox running and prints the --attach command to finish it.
#
# The sandbox type fixes vCPUs and RAM but not the CPU model. --cpu makes the
# script create sandboxes until one has that CPU (each try costs one start of
# the plan's hourly and daily limits) and delete the others; without it any CPU
# is taken. A paired run never needs it. It uses --no-env, so the sandbox gets
# none of the account's stored secrets; the benchmark needs none.
set -euo pipefail
cd "$(dirname "$0")/.."
export GIT_NO_REPLACE_OBJECTS=1
RUST=""
RUST_PLUGIN=""
PROFILE=default
POST_STOP=""
STAGE=""
TYPE=default
CPU=""
CELLS=""
STEPS=24
REPEAT=""
KEEP=0
REFS=()
ATTACH=""
ONLY=""
TRIES=12
TTL=21600
while [ $# -gt 0 ]; do
  case $1 in
    --rust) RUST=.; shift; if [[ $# -gt 0 && $1 != --* ]]; then RUST=$1; shift; fi ;;
    --post-stop-idle) POST_STOP=" --post-stop-idle"; shift ;;
    --profile) PROFILE=$2; shift 2 ;;
    --type) TYPE=$2; shift 2 ;;
    --cpu) CPU=$2; shift 2 ;;
    --cells) CELLS=$2; shift 2 ;;
    --steps) STEPS=$2; shift 2 ;;
    --repeat) REPEAT=$2; shift 2 ;;
    --only) ONLY=$2; shift 2 ;;
    --keep) KEEP=1; shift ;;
    --attach) ATTACH=$2; shift 2 ;;
    --ref) REFS+=("$2"); shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done

[[ $PROFILE == default || $PROFILE == oxlint ]] || { echo 'invalid --profile' >&2; exit 2; }
[[ $STEPS =~ ^[1-9][0-9]*$ && $REPEAT =~ ^([1-9][0-9]*)?$ && $CELLS =~ ^[a-zA-Z0-9@,.-]*$ ]] || exit 2
if [[ -n $RUST ]]; then
  umask 077
  (( ${#REFS[@]} <= 1 )) || { echo 'use one TS --ref with --rust' >&2; exit 2; }
fi
if [[ -n $ONLY ]]; then
  [[ -n $RUST && $CELLS == used* && $ONLY =~ ^(ts|rust)$ ]] || { echo '--only ts|rust needs --rust and used-store cells' >&2; exit 2; }
fi
PROFILED=""
if [[ -n $RUST || -n $POST_STOP || $PROFILE == oxlint ]]; then PROFILED=1; fi
# Refused here, before a sandbox is paid for.
if [[ -n $PROFILED || $CELLS == *used* ]]; then
  node --input-type=module -e '
    import { chosenCells } from "./bench/run-all.mjs";
    const [cells, profile, profiled] = process.argv.slice(1);
    try { chosenCells(cells, { profiled: !!profiled, profile }); }
    catch (e) { console.error(e.message); process.exitCode = 2; }
  ' -- "$CELLS" "$PROFILE" "$PROFILED" || exit 2
fi

# A stuck CLI (including an SSH connect) cannot defeat the polling bound.
boat() { timeout --kill-after=5 300 boat "$@"; }

# The Boat API sometimes times out; retry each call a few times before giving up.
retry() {
  for _ in 1 2 3 4 5; do
    "$@" && return 0
    sleep 20
  done
  return 1
}

[ ${#REFS[@]} -gt 0 ] || REFS=(.)
PLUGINS=()
for ref in "${REFS[@]}"; do
  if [[ $ref == . && -z $RUST ]]; then
    PLUGINS+=(plugins/claude-code)
  else
    if [[ $ref == . ]]; then ref=HEAD; fi
    # Outside any git checkout: `boat push` skips files git ignores, and this task's temp folder is ignored.
    dir=$(mktemp -d /tmp/squeal-bench-plugin.XXXXXX)/claude-code
    mkdir -p "$dir"
    TS_SHA=$(git rev-parse --verify --end-of-options "$ref^{commit}")
    git archive "$TS_SHA" plugins/claude-code | tar x -C "$dir" --strip-components=2
    PLUGINS+=("$dir")
  fi
done

ID=""
STARTED=0
DONE=0
cleanup() {
  if [ -n "$ID" ] && [ "$STARTED" = 1 ] && [ "$DONE" = 0 ]; then
    echo "results not fetched; if the sandbox is still available, retry with: bench/boat-run.sh --attach $ID" >&2
  elif [ -n "$ID" ] && [ "$KEEP" = 0 ]; then
    boat delete "$ID" --yes >/dev/null 2>&1 || true
  fi
  if [[ -n $STAGE ]]; then rm -rf "$STAGE"; fi
  for d in "${PLUGINS[@]}"; do
    case $d in /tmp/squeal-bench-plugin.*) rm -rf "$(dirname "$d")" ;; esac
  done
}
trap cleanup EXIT
trap 'exit 143' TERM INT HUP

if [ -n "$ATTACH" ]; then
  POLL_END=$(( $(date +%s) + TTL + 120 ))
  ID=$ATTACH
  STARTED=1
  if ! RAW=$(boat ssh "$ID" -- 'grep -m1 "model name" /proc/cpuinfo | cut -d: -f2' 2>/dev/null); then
    echo "cannot reach sandbox $ID" >&2
    ID=""
    exit 1
  fi
  MODEL=$(echo "$RAW" | tr -s ' ' | sed 's/^ //')
else
HARNESS=bench
if [[ -n $RUST ]]; then
  STAGE=$(mktemp -d /tmp/squeal-pair.XXXXXX)
  HARNESS=$STAGE/bench
  mkdir "$HARNESS"
  cp bench/*.mjs bench/*.sh "$HARNESS/"
  cp rust/shims/client/socket.mjs "$HARNESS/clone-socket.mjs"
  RUST_SHA=$(bash bench/archive-rust.sh "$RUST" "$HARNESS/source.tar.gz")
  DIGEST=$(sha256sum "$HARNESS/source.tar.gz" | cut -d' ' -f1)
  version_at() { git show "$1:plugins/claude-code/package.json" | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).version'; }
  if [[ $(version_at "$TS_SHA") != "$(version_at "$RUST_SHA")" ]]; then
    dir=$(mktemp -d /tmp/squeal-bench-plugin.XXXXXX)/claude-code
    mkdir -p "$dir"
    git archive "$RUST_SHA" plugins/claude-code | tar x -C "$dir" --strip-components=2
    PLUGINS+=("$dir")
    RUST_PLUGIN=1
  fi
fi
for try in $(seq "$TRIES"); do
  expires=$(( $(date +%s) + TTL ))
  POLL_END=$(( expires + 120 ))
  DEADLINE=$(( expires - 600 ))
  if ! ID=$(retry boat new --type "$TYPE" --no-env --ttl "$TTL" --name squeal-bench --json | tail -1 | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).id'); then
    echo "try $try: boat new failed"
    ID=""
    continue
  fi
  MODEL=$(boat ssh "$ID" -- 'grep -m1 "model name" /proc/cpuinfo | cut -d: -f2' 2>/dev/null | tr -s ' ' | sed 's/^ //')
  echo "try $try: $ID has $MODEL"
  if [ -z "$CPU" ] || [[ "$MODEL" == *"$CPU"* ]]; then break; fi
  boat delete "$ID" --yes >/dev/null 2>&1 || true
  ID=""
done
[ -n "$ID" ] || { echo "no sandbox with CPU '$CPU' after $TRIES tries" >&2; exit 1; }

# A push right after `boat new` has been lost once (2026-11-20), so push until the files are there.
CHECK="test -f /home/user/bench/run-all.mjs && test -f /home/user/bench/boat-remote.sh"
ENTRY='node bench/run-all.mjs'
ARGS="--profile $PROFILE$POST_STOP --out /home/user/results --steps $STEPS${REPEAT:+ --repeat $REPEAT}"
if [[ -n $RUST ]]; then
  ENTRY="bash bench/boat-pair.sh"
  CHECK="$CHECK && test -f /home/user/bench/boat-pair.sh && test -f /home/user/bench/clone-socket.mjs && echo '$DIGEST  /home/user/bench/source.tar.gz' | sha256sum -c -"
  ARGS="$ARGS --rust $RUST_SHA --ts-sha $TS_SHA --deadline $DEADLINE --archive /home/user/bench/source.tar.gz${ONLY:+ --only $ONLY}"
fi
for i in "${!PLUGINS[@]}"; do
  CHECK="$CHECK && test -f /home/user/plugin-$i/dist/cli/squeal.mjs"
  if [[ -n $RUST_PLUGIN && $i == 1 ]]; then
    ARGS="$ARGS --rust-plugin /home/user/plugin-$i"
  else
    ARGS="$ARGS --plugin /home/user/plugin-$i"
  fi
done
pushed() { boat ssh "$ID" -- "$CHECK" >/dev/null 2>&1; }
for _ in 1 2 3 4 5; do
  pushed && break
  sleep 10
  for i in "${!PLUGINS[@]}"; do
    boat push "$ID" "${PLUGINS[$i]}" --to "/home/user/plugin-$i" >/dev/null || true
  done
  boat push "$ID" "$HARNESS" --to /home/user/bench >/dev/null || true
done
pushed || { echo "push to $ID failed" >&2; exit 1; }
[ -n "$CELLS" ] && ARGS="$ARGS --cells $CELLS"
retry boat ssh "$ID" -- "cd /home/user && { [ -e run.log ] || (setsid bash bench/boat-remote.sh $DEADLINE $ENTRY $ARGS > run.log 2>&1 < /dev/null &); }"
sleep 10
boat ssh "$ID" -- 'test -e /home/user/run.log' >/dev/null 2>&1 || { echo "run did not start on $ID" >&2; exit 1; }
STARTED=1
echo "started on $ID; progress: boat ssh $ID -- tail -f /home/user/run.log"
fi

# A scorecard can exist before a failed report exits. Only the supervisor's
# atomic marker is terminal. An attach gets at most one full TTL plus grace.
while :; do
  left=$(( POLL_END - $(date +%s) ))
  if (( left <= 0 )); then
    echo "deadline waiting for FINISHED on $ID" >&2
    exit 124
  fi
  if RC=$(timeout --kill-after=5 "$((left < 60 ? left : 60))" boat ssh "$ID" -- 'cat /home/user/results/FINISHED' 2>/dev/null); then
    [[ $RC =~ ^(0|[1-9][0-9]{0,2})$ ]] && (( RC <= 255 )) || { echo "invalid FINISHED on $ID" >&2; exit 1; }
    break
  fi
  left=$(( POLL_END - $(date +%s) ))
  if (( left > 0 )); then sleep "$((left < 120 ? left : 120))"; fi
done

VERSION=$(boat ssh "$ID" -- 'cat /home/user/results/meta.json || echo {}' 2>/dev/null | node -e 'const m=JSON.parse(require("fs").readFileSync(0,"utf8")); console.log((m.squealVersion??"partial").replace(/ vs /g,"-vs-"))')
SLUG=$(echo "$MODEL" | tr -cs 'A-Za-z0-9' '-' | sed 's/-$//')
DEST="bench/results/$(date -u +%Y-%m-%d)-$VERSION-$TYPE-$SLUG"
n=2
while [ -e "$DEST" ]; do DEST="bench/results/$(date -u +%Y-%m-%d)-$VERSION-$TYPE-$SLUG-$n"; n=$((n + 1)); done
mkdir -p "$DEST"
retry boat ssh "$ID" -- 'cd /home/user && cp run.log results/ && tar czf /tmp/results.tgz results' >/dev/null
retry boat scp "$ID:/tmp/results.tgz" "$DEST/results.tgz" >/dev/null
tar xzf "$DEST/results.tgz" -C "$DEST" --strip-components=1 && rm "$DEST/results.tgz"
DONE=1
echo "results in $DEST"
if [[ -e $DEST/scorecard.md ]]; then cat "$DEST/scorecard.md"; fi
if [[ -e $DEST/PARTIAL ]]; then cat "$DEST/PARTIAL" >&2; fi
if (( RC )); then exit "$RC"; fi
[[ ! -e $DEST/PARTIAL && -e $DEST/scorecard.md ]] || exit 1
node bench/trend.mjs >/dev/null
