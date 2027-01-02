#!/usr/bin/env bash
# One job of the D17 table on a GitHub runner: installs the runner, then measures stable, the beta and stable
# again, in turn. Usage: job.sh <lane> <files> <pairs> <packages folder> <results folder>
# The lane `scene` takes one scene file from run.json, with stable, the base and the version under test.
set -euo pipefail
LANE=$1 FILES=$2 PAIRS=$3 PACKAGES=$4 OUT=$5
HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT" "$HOME/deps/$LANE"
case $LANE in
  vitest-5) TOOL=vitest@5.0.3 ;;
  vitest-4) TOOL=vitest@4.1.10 ;;
  vitest-3) TOOL=vitest@3.2.4 ;;
  jest | docker-jest) TOOL=jest@30.2.0 ;;
  lint) TOOL="vitest@5.0.3 oxlint@1.90.0" ;;
  beside | writer | writes) TOOL=vitest@5.0.3 ;;
  scene)
    SCENE=$HERE/scenes/$(node -p 'require(process.argv[1]).scene' "$HERE/run.json")
    TOOL=$(node "$HERE/scene.mjs" tools "$SCENE")
    ;;
  *) TOOL="" ;;
esac
if [ -n "$TOOL" ]; then
  echo '{"name":"p","private":true}' >"$HOME/deps/$LANE/package.json"
  # shellcheck disable=SC2086 # some lanes have two packages
  (cd "$HOME/deps/$LANE" && npm install --silent --no-audit --no-fund $TOOL)
fi
if [ "$LANE" = pytest ]; then uv python install -q 3.13; fi
# A cgroup that this user owns: a child stays in the group of its parent, and the kernel counts the whole group.
export D17_CGROUP=/sys/fs/cgroup/d17
sudo mkdir -p "$D17_CGROUP/harness"
sudo chown -R "$(id -u):$(id -g)" "$D17_CGROUP"
echo $$ | sudo tee "$D17_CGROUP/harness/cgroup.procs" >/dev/null
{
  lscpu | grep -E '^(Model name|CPU\(s\)|BogoMIPS):'
  grep MemTotal /proc/meminfo
} | tee "$OUT/machine.txt"
if [[ $LANE == docker-* ]]; then
  docker build -q -t squeal-bench-runners:1 - <<'IMAGE'
FROM node:26-bookworm-slim
RUN apt-get update -qq && apt-get install -yqq python3 python3-venv git >/dev/null
RUN python3 -m venv /opt/venv && /opt/venv/bin/pip install -q pytest==9.2.0
IMAGE
fi
if [ "$LANE" = scene ]; then
  mapfile -t SIDES <"$PACKAGES/versions.txt"
  for pair in $(seq 1 "$PAIRS"); do
    for k in "${!SIDES[@]}"; do
      read -r arm tag <<<"${SIDES[$(((k + pair - 1) % ${#SIDES[@]}))]}"
      echo "== $SCENE run $pair $arm, $(date -u +%T)"
      timeout 3000 node "$HERE/scene.mjs" "$arm" "$PACKAGES/$arm" "$SCENE" "$pair" "$tag" "$OUT/$arm-$pair.json" ||
        echo "$arm $pair ended with $?"
    done
  done
  exit
fi
case $LANE in
  lint | beside | writer | writes) LEG=scenes.mjs ;;
  used) LEG=used.mjs ;;
  *) LEG=leg.mjs ;;
esac
ARMS=(stable base beta) # never merge: the version before in place of the control (032-1422)
for pair in $(seq 1 "$PAIRS"); do
  for k in 0 1 2; do
    arm=${ARMS[$(((k + pair - 1) % 3))]}
    package=$PACKAGES/$arm
    echo "== $LANE pair $pair $arm, $(date -u +%T)"
    timeout 3000 node "$HERE/$LEG" "$arm" "$package" "$LANE" "$FILES" "$OUT/$LANE-$arm-$pair.json" ||
      echo "$LANE $arm $pair ended with $?"
    if [[ $LANE == docker-* ]]; then docker ps -aq --filter ancestor=squeal-bench-runners:1 | xargs -r docker rm -f >/dev/null; fi
  done
done
