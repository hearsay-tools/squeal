#!/usr/bin/env bash
# Detached supervisor for both backends. Only this process publishes FINISHED,
# outside timeout's process group, so even a forced child kill is reportable.
set -euo pipefail
umask 077
mkdir -p results
finish() {
  local rc=$?
  trap '' TERM INT HUP
  if ((rc)); then echo "benchmark exited $rc; see run.log" >> results/PARTIAL; fi
  echo "$rc" > results/.FINISHED
  mv results/.FINISHED results/FINISHED
}
interrupted() {
  trap '' TERM INT HUP
  if [[ -n ${child:-} ]]; then
    kill -TERM "$child" 2>/dev/null || true
    wait "$child" || true
  fi
  exit "$1"
}
trap finish EXIT
trap 'interrupted 143' TERM
trap 'interrupted 130' INT
trap 'interrupted 129' HUP
remaining=$(( $1 - $(date +%s) ))
shift
((remaining > 0)) || exit 124
timeout --kill-after=60 "$remaining" "$@" &
child=$!
wait "$child"
