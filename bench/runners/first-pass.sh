#!/usr/bin/env bash
# first-pass.sh <runner> <files> <all|start> <rounds> <label>...: the first full pass of each side, the order turned each round.
# On a machine of GitHub, HOME=/home/user, with in/, bundles/ and the stable plugin; COVERAGE=on|off comes from the caller.
set -uo pipefail
cd /home/user
runner=$1 files=$2 way=$3 rounds=$4
shift 4
export PATH="/home/user/node/bin:$PATH"
C=/sys/fs/cgroup
sudo mkdir -p $C/fp/bench
echo "+cpu +memory +pids" | sudo tee $C/cgroup.subtree_control $C/fp/cgroup.subtree_control >/dev/null
sudo chown -R "$(id -u):$(id -g)" $C/fp
echo $$ | sudo tee $C/fp/bench/cgroup.procs >/dev/null
export CGROUP=$C/fp
mkdir -p results
for round in $(seq 1 "$rounds"); do
  labels=("$@") n=$files
  # Round 0 is short: it fills the page cache with both installs and shows at once whether each side works.
  [ "$round" = 0 ] && n=40
  [ $((round % 2)) -eq 0 ] && mapfile -t labels < <(printf '%s\n' "$@" | tac)
  for label in "${labels[@]}"; do
    install=/home/user/$label
    [ "$label" = stable ] && install=/home/user/stable/plugins/claude-code
    timeout 1200 node in/first-pass.mjs "$label" "$install" "$runner" "$n" "$way" "results/$runner-${COVERAGE}-$way-$label-r$round.json"
    pkill -f '/home/user/work/' || true
    sleep 2
    rm -rf /home/user/work
  done
done
