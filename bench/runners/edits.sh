#!/usr/bin/env bash
set -euo pipefail
cd /home/user
export PATH="/home/user/node/bin:$PATH"
leg=$1 pause=$2 runner=${1#docker-}
unset SHIM
for round in 1 2 3 count; do
  labels=(stable beta head)
  if [[ $round == 2 ]]; then labels=(head beta stable); fi
  if [[ $round == count ]]; then
    [[ $pause == 0 ]] || continue
    labels=(counted)
    : >results/hits.txt
  fi
  for label in "${labels[@]}"; do
    install=/home/user/$label
    if [[ $label == stable ]]; then install=/home/user/stable/plugins/claude-code; fi
    name=$leg-$pause-plain-$label-r$round
    export PAUSE=$pause POLL=15 VARIANT=plain$round
    timeout 900 node in/edits.mjs "$label" "$install" "$runner" 30 1 20 "results/$name.json" | cut -c1-450
    sqlite3 "work/$runner-1-$label-$VARIANT/one/.git/squeal/store.sqlite" ".backup results/$name.sqlite"
    docker ps -aq --filter ancestor=squeal-bench-runners:1 | xargs -r docker rm -f >/dev/null
  done
done
if [[ $pause == 0 ]]; then wc -l results/hits.txt; fi
