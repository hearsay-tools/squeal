#!/usr/bin/env bash
# On the runner, after sandbox.sh set the machine up: edits.sh <leg> <rounds> <label>...
# Times 20 edits to their message and the first pass, in one worktree and in two at once.
set -uo pipefail
cd /home/user
export PATH="/home/user/node/bin:$PATH"
leg=$1 rounds=$2
shift 2
if [[ $leg != docker-* ]]; then export LOCAL=1; fi
runner=${leg#docker-}
mkdir -p results
# <name>:<environment words>, e.g. "plain-0:PLAIN=1,PAUSE=0". One worktree for each.
if [ -n "${VARIANTS:-}" ]; then
  for round in $(seq 1 "$rounds"); do
    for v in $VARIANTS; do
      for label in "$@"; do
        install=/home/user/$label
        [ "$label" = stable ] && install=/home/user/stable/plugins/claude-code
        out=results/edits-$leg-${v%%:*}-$label-r$round.json
        mapfile -t words < <(tr , '\n' <<<"${v#*:}")
        : > results/trace.log
        python3 in/procs.sh "${out%.json}.procs" & sampler=$!
        env VARIANT="${v%%:*}" "${words[@]}" timeout 1200 node in/edits.mjs "$label" "$install" "$runner" 30 1 20 "$out" | cut -c1-330
        if [ -s results/trace.log ]; then mv results/trace.log "${out%.json}.trace"; node in/trace.mjs "$out" "${out%.json}.trace"; fi
        node in/phases.mjs "$runner-1-$label${LOCAL:+-l}-${v%%:*}" "$out" || true
        kill "$sampler"; wait "$sampler"; python3 in/aligned.sh "$out" "${out%.json}.procs" | tee "${out%.json}.aligned.txt"
        pkill -f '/home/user/work/' || true
        docker ps -aq | xargs -r docker rm -f >/dev/null
      done
    done
  done
  exit 0
fi
for round in $(seq 1 "$rounds"); do
  labels=("$@")
  [ $((round % 2)) -eq 0 ] && mapfile -t labels < <(printf '%s\n' "$@" | tac)
  for trees in ${TREES:-1 2}; do
    for label in "${labels[@]}"; do
      install=/home/user/$label
      [ "$label" = stable ] && install=/home/user/stable/plugins/claude-code
      out=results/edits-$leg-$trees-$label-r$round.json
      : > results/trace.log
      timeout 600 node in/edits.mjs "$label" "$install" "$runner" 30 "$trees" 20 "$out" | cut -c1-900
      if [ -s results/trace.log ]; then mv results/trace.log "${out%.json}.trace"; node in/trace.mjs "$out" "${out%.json}.trace"; fi
      node in/phases.mjs "$runner-$trees-$label${LOCAL:+-l}" "$out" || true
      pkill -f '/home/user/work/' || true
      docker ps -aq | xargs -r docker rm -f >/dev/null
    done
  done
done
