#!/usr/bin/env bash
# Compares a published beta with a stable release on the runners and setups
# that the other cells do not have. See "Runners, Docker and Agent37" in
# ../README.md.
#
# Usage: bench/runners/run.sh --beta <tag> --stable <tag> --out <new dir> [--files 100]
#        [--legs "vitest mixed,jest,docker-pytest"]
#        [--agent37 <pool in ~/.config/squeal/remote.json>]
#        [--measure <runs of each side>]
#
# Each comma-separated group of legs gets one boat.dev sandbox; all run at once.
# --legs none runs Agent37 alone.
# --measure times catch-up and hooks instead of the scripted session.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export GIT_NO_REPLACE_OBJECTS=1
BETA=""
STABLE=""
OUT=""
FILES=100
POOL=""
MEASURE=""
LEGS="vitest,mixed,jest,node-test,pytest,docker-jest,docker-node-test,docker-pytest"
while [ $# -gt 0 ]; do
  case $1 in
    --beta) BETA=$2 ;;
    --stable) STABLE=$2 ;;
    --out) OUT=$2 ;;
    --files) FILES=$2 ;;
    --legs) LEGS=$2 ;;
    --agent37) POOL=$2 ;;
    --measure) MEASURE=$2 ;;
    *)
      echo "unknown option $1" >&2
      exit 2
      ;;
  esac
  shift 2
done
if [ -z "$BETA" ] || [ -z "$STABLE" ] || [ -z "$OUT" ]; then
  echo "--beta, --stable and --out are required" >&2
  exit 2
fi
if [ "$FILES" -lt 60 ]; then
  echo "--files must be 60 or more" >&2
  exit 2
fi
if [[ ! $FILES =~ ^[0-9]+$ || ! $LEGS =~ ^[a-z0-9,\ -]+$ ]]; then
  echo "--files takes a number, and --legs only names, commas and spaces" >&2
  exit 2
fi
if [ -n "$MEASURE" ] && [[ ! $MEASURE =~ ^[1-9]$ || -n $POOL || $LEGS == *docker-* || $LEGS == none ]]; then
  echo "--measure takes 1 to 9 runs, and only legs on the machine itself" >&2
  exit 2
fi
if [ -e "$OUT" ]; then
  echo "$OUT exists" >&2
  exit 2
fi
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

# Outside any checkout: `boat push` skips files that git ignores.
STAGE=$(mktemp -d /tmp/squeal-bench-runners.XXXXXX)
mkdir "$STAGE/in" "$STAGE/ids"
AGENT=""
cleanup() {
  local file id
  # The Agent37 leg needs its install in the stage to give its instance back.
  touch "$STAGE/stop"
  if [ -n "$AGENT" ] && kill -0 "$AGENT" 2>/dev/null; then
    pkill -TERM -P "$AGENT" || true
    wait "$AGENT" || true
  fi
  jobs -p | xargs -r kill 2>/dev/null || true
  for file in "$STAGE"/ids/*; do
    [ -s "$file" ] || continue
    id=$(cat "$file")
    boat delete "$id" --yes >/dev/null 2>&1 || echo "delete sandbox $id by hand" >&2
  done
  rm -rf "${STAGE:?}"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# What is copied now is what runs, so its commit is read now too.
HARNESS="$(git -C "$HERE" rev-parse HEAD)$(git -C "$HERE" diff --quiet HEAD -- . || echo " with local changes")"
cp "$HERE"/*.mjs "$HERE/sandbox.sh" "$STAGE/in/"
git -C "$HERE/../.." archive --format=tar.gz "$STABLE" plugins/claude-code >"$STAGE/in/stable.tgz"
gh release download "$BETA" -R hearsay-tools/squeal -p squeal-linux-x64.tar.gz -O "$STAGE/in/beta.tar.gz"
DIGEST=$(sha256sum <"$STAGE/in/beta.tar.gz" | cut -d' ' -f1)

group() {
  local n=$1 legs=$2 id leg side state="" run runs=("")
  [ -z "$MEASURE" ] || mapfile -t runs < <(seq -f "-r%g" 1 "$MEASURE")
  id=$(boat new --no-env --ttl 14400 --name squeal-bench-runners --json | tail -1 |
    node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).id')
  echo "$id" >"$STAGE/ids/$n"
  for _ in 1 2 3 4 5; do
    boat ssh "$id" -- 'sha256sum </home/user/in/beta.tar.gz' 2>/dev/null | grep -q "$DIGEST" && break
    boat push "$id" "$STAGE/in" --to /home/user/in >/dev/null 2>&1 || sleep 5
  done
  boat ssh "$id" -- "(setsid sh -c '${MEASURE:+MEASURE=$MEASURE }bash in/sandbox.sh $FILES $legs; echo ended' >run.log 2>&1 </dev/null &)"
  for _ in $(seq 1 420); do
    sleep 30
    state=$(boat ssh "$id" -- 'tail -n 1 run.log' 2>/dev/null) || continue
    [ "$state" = ended ] && break
  done
  boat ssh "$id" -- 'cat run.log' >"$OUT/group-$n.log" 2>/dev/null || true
  for leg in $legs; do
    for side in stable beta; do
      for run in "${runs[@]}"; do
        # No file for a leg without a result, so that the report names it.
        if boat ssh "$id" -- "cat results/$leg-$side$run.json" >"$STAGE/$leg-$side" 2>/dev/null; then
          cp "$STAGE/$leg-$side" "$OUT/$leg-$side$run.json"
        fi
      done
    done
  done
  if [ -n "$MEASURE" ]; then
    boat ssh "$id" -- 'cat results/machine.txt' >"$OUT/machine-$n.txt" 2>/dev/null || true
  fi
  echo "group $n ($legs): ${state:-no answer}"
}

agent37() {
  local side install
  mkdir "$STAGE/stable" "$STAGE/beta"
  tar xzf "$STAGE/in/stable.tgz" -C "$STAGE/stable"
  tar xzf "$STAGE/in/beta.tar.gz" -C "$STAGE/beta"
  for side in stable beta; do
    install="$STAGE/beta"
    [ "$side" = stable ] && install="$STAGE/stable/plugins/claude-code"
    node "$HERE/agent37.mjs" "$side" "$install" "$POOL" "$OUT/agent37-with-pytest-$side.json" || true
    [ ! -e "$STAGE/stop" ] || break
    node "$HERE/agent37.mjs" "$side" "$install" "$POOL" "$OUT/agent37-$side.json" no-pytest || true
    [ ! -e "$STAGE/stop" ] || break
  done >"$OUT/agent37.log" 2>&1
}

if [ "$LEGS" != none ]; then
  IFS=, read -ra LEG_GROUPS <<<"$LEGS"
  for i in "${!LEG_GROUPS[@]}"; do group "$i" "${LEG_GROUPS[$i]}" & done
fi
if [ -n "$POOL" ]; then
  agent37 &
  AGENT=$!
fi
# A group or leg that fails leaves no file or an unfinished one, which the report counts.
wait
printf 'beta %s\nbeta archive sha256 %s\nstable %s\nfiles %s\n' \
  "$BETA" "$DIGEST" "$STABLE" "$FILES" >"$OUT/meta.txt"
STATUS=0
SETUPS=()
if [ -n "$MEASURE" ]; then
  {
    echo "beta commit $(tar xzOf "$STAGE/in/beta.tar.gz" bundle.json | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).commit')"
    echo "stable commit $(git -C "$HERE" rev-parse "$STABLE^{commit}")"
    echo "harness commit $HARNESS"
  } >>"$OUT/meta.txt"
  read -ra SETUPS <<<"${LEGS//,/ }"
  node "$HERE/measure-report.mjs" "$OUT" "$MEASURE" "${SETUPS[@]}" >"$OUT/report.md" || STATUS=$?
  cat "$OUT/report.md"
  exit "$STATUS"
fi
[ "$LEGS" = none ] || read -ra SETUPS <<<"${LEGS//,/ }"
[ -z "$POOL" ] || SETUPS+=(agent37 agent37-with-pytest)
node "$HERE/report.mjs" "$OUT" "${SETUPS[@]}" >"$OUT/report.md" || STATUS=$?
cat "$OUT/report.md"
exit "$STATUS"
