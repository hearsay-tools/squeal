#!/usr/bin/env bash
# 52138658251 fixture, 3 x 20, AB/BA/AB. Keep uninstrumented controls.
set -euo pipefail
cd /home/user
export PATH="/home/user/node/bin:$PATH"
leg=$1 pause=$2 runner=${1#docker-}
trace=/sys/kernel/tracing/instances/edits
for round in 1 2 3; do
  labels=(stable beta)
  if [[ $round == 2 ]]; then labels=(beta stable); fi
  for v in plain trace; do
    for label in "${labels[@]}"; do
      install=/home/user/$label
      if [[ $label == stable ]]; then install=/home/user/stable/plugins/claude-code; fi
      name=$leg-$pause-$v-$label-r$round
      export PAUSE=$pause POLL=15 VARIANT=$v$round
      unset SHIM
      traced=''
      if [[ $v == trace ]]; then
        export SHIM=1
        traced=-t
        sudo bash -euo pipefail -c '
          mkdir -p "$1"; cd "$1"
          echo 0 >tracing_on; echo mono >trace_clock; echo 8192 >buffer_size_kb
          echo 1 >events/sched/sched_process_exec/enable
          echo 1 >events/sched/sched_process_exit/enable
          echo >trace; echo 1 >tracing_on' _ "$trace"
      fi
      timeout 900 node in/edits.mjs "$label" "$install" "$runner" 30 1 20 "results/$name.json" | cut -c1-450
      if [[ $v == trace ]]; then
        sudo bash -euo pipefail -c 'cd "$1"; echo 0 >tracing_on; cat trace' _ "$trace" | \
          grep -E '^#|sched_process_(exit|exec): ' >"results/$name.proc"
        mv shim/log "results/$name.docker"
      fi
      sqlite3 "work/$runner-1-$label$traced-$VARIANT/one/.git/squeal/store.sqlite" ".backup results/$name.sqlite"
      docker ps -aq --filter ancestor=squeal-bench-runners:1 | xargs -r docker rm -f >/dev/null
    done
  done
done
